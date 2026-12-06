//! Portable scripted async `TransportBackend` with explicit phase barriers,
//! fault/delay injection, generation tracking, and zero OS clock leakage.

#![forbid(unsafe_code)]

use core::future::{Future, poll_fn};
use core::pin::Pin;
use core::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use core::task::{Context, Poll};
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use tokio::sync::{Notify, oneshot, watch};
use tokio::time::Instant;

use crate::client::state::RequestSlot;
use crate::error::{DeliveryCertainty, TransportError, TransportStage};
use crate::model::{ProductVersion, RemoteControlVersion};
use crate::protocol::command::CommandId;
use crate::protocol::response::ParsedResponse;
use crate::transport::policy::{
    ExchangeMemoryMetrics, ExchangeResult, PipeObservedInfo, SecurityQosMode, TransportConfig,
};
use crate::transport::{AsyncTransportBackend, CancelSignal, NativeCancelHook, TransportSession};

#[derive(Clone)]
pub(crate) struct BarrierPair {
    reached_tx: Arc<Mutex<Option<oneshot::Sender<()>>>>,
    release_tx: Arc<Notify>,
    released: Arc<AtomicBool>,
}

pub(crate) struct BarrierController {
    reached_rx: oneshot::Receiver<()>,
    release_tx: Arc<Notify>,
    released: Arc<AtomicBool>,
}

impl BarrierController {
    pub(crate) async fn wait_reached(&mut self) {
        self.reached()
            .await
            .expect("phase barrier closed before it was reached");
    }

    pub(crate) async fn reached(&mut self) -> Result<(), oneshot::error::RecvError> {
        (&mut self.reached_rx).await
    }

    pub(crate) fn release(&self) {
        self.released.store(true, Ordering::Release);
        self.release_tx.notify_waiters();
    }
}

pub(crate) fn phase_barrier() -> (BarrierPair, BarrierController) {
    let (reached_tx, reached_rx) = oneshot::channel();
    let release_tx = Arc::new(Notify::new());
    let released = Arc::new(AtomicBool::new(false));
    (
        BarrierPair {
            reached_tx: Arc::new(Mutex::new(Some(reached_tx))),
            release_tx: Arc::clone(&release_tx),
            released: Arc::clone(&released),
        },
        BarrierController {
            reached_rx,
            release_tx,
            released,
        },
    )
}

impl BarrierPair {
    fn signal_reached(&self) {
        if let Ok(mut g) = self.reached_tx.lock()
            && let Some(tx) = g.take()
        {
            let _ = tx.send(());
        }
    }

    async fn wait_release_or_cancel(
        &self,
        deadline: Option<Instant>,
        cancel: Option<&CancelSignal>,
    ) -> Result<(), &'static str> {
        self.signal_reached();
        let mut cancel_rx = cancel.map(|c| c.receiver().clone());
        let mut cancel_fut = cancel_rx.as_mut().map(|rx| Box::pin(rx.wait_for(|v| *v)));
        let mut sleep_fut = deadline.map(|d| Box::pin(tokio::time::sleep_until(d)));
        let mut released_fut = Box::pin(self.release_tx.notified());

        poll_fn(|cx: &mut Context<'_>| {
            if self.released.load(Ordering::Acquire) {
                return Poll::Ready(Ok(()));
            }
            if released_fut.as_mut().poll(cx).is_ready() {
                if self.released.load(Ordering::Acquire) {
                    return Poll::Ready(Ok(()));
                }
                released_fut = Box::pin(self.release_tx.notified());
            }
            if let Some(ref mut cf) = cancel_fut
                && matches!(cf.as_mut().poll(cx), Poll::Ready(Ok(_)))
            {
                return Poll::Ready(Err("cancelled"));
            }
            if let Some(ref mut sf) = sleep_fut
                && sf.as_mut().poll(cx).is_ready()
            {
                return Poll::Ready(Err("timed_out"));
            }
            Poll::Pending
        })
        .await
    }
}

#[allow(dead_code)]
pub(crate) enum ConnectStep {
    Ok,
    Err(TransportError),
    HoldThenOk(BarrierPair),
    BeforePublishHookHold {
        barrier: BarrierPair,
        result: Result<(), TransportError>,
    },
    HoldIgnoringCancelThenOk(BarrierPair),
    PanicAfterHold(BarrierPair),
}

pub(crate) enum ExchangeStep {
    AutoOk,
    Response(Result<ParsedResponse, TransportError>),
    Hold {
        barrier: BarrierPair,
        outcome: Result<ParsedResponse, TransportError>,
        respect_deadline: bool,
        respect_cancel: bool,
        late_ok_past_deadline: bool,
    },
}

#[allow(dead_code)]
pub(crate) enum RetireStep {
    ImmediateOk,
    ImmediateErr(TransportError),
    SettleThenHold(BarrierPair),
    Hold {
        barrier: BarrierPair,
        result: Result<(), TransportError>,
    },
    SleepThenOk(core::time::Duration),
    DetachedSleepThenSettle(core::time::Duration),
}

struct MockHook {
    canceled: Arc<AtomicBool>,
    tx: watch::Sender<bool>,
}

impl NativeCancelHook for MockHook {
    fn cancel_nonblocking(&self) {
        self.canceled.store(true, Ordering::Release);
        let _ = self.tx.send_replace(true);
    }
}

#[derive(Default)]
pub(crate) struct MockTransportState {
    pub(crate) connect_calls: usize,
    pub(crate) connect_deadlines: Vec<Instant>,
    pub(crate) sent_commands: Vec<(CommandId, Vec<u8>)>,
    pub(crate) retire_calls: usize,
    pub(crate) completed_retires: usize,
    pub(crate) live_or_retiring_sessions: isize,
    pub(crate) max_concurrent_sessions: isize,
    pub(crate) hook_canceled_count: usize,
    pub(crate) connect_script: VecDeque<ConnectStep>,
    pub(crate) exchange_script: VecDeque<ExchangeStep>,
    pub(crate) retire_script: VecDeque<RetireStep>,
    pub(crate) uncertain_retirement: bool,
    pub(crate) last_settled_at: Option<Instant>,
}

#[derive(Clone)]
pub(crate) struct MockTransport {
    state: Arc<Mutex<MockTransportState>>,
    is_trial_flag: Arc<AtomicBool>,
    retire_drop_counter: Arc<AtomicUsize>,
    settled_tx: watch::Sender<bool>,
    responder: Option<Arc<TestResponder>>,
}

type TestResponder = dyn Fn(CommandId, &[u8]) -> ParsedResponse + Send + Sync;

impl MockTransport {
    pub(crate) fn new() -> Self {
        let (settled_tx, _) = watch::channel(true);
        Self {
            state: Arc::new(Mutex::new(MockTransportState::default())),
            is_trial_flag: Arc::new(AtomicBool::new(false)),
            retire_drop_counter: Arc::new(AtomicUsize::new(0)),
            settled_tx,
            responder: None,
        }
    }

    pub(crate) fn with_responder(
        mut self,
        responder: impl Fn(CommandId, &[u8]) -> ParsedResponse + Send + Sync + 'static,
    ) -> Self {
        self.responder = Some(Arc::new(responder));
        self
    }

    pub(crate) fn set_is_trial(&self, val: bool) {
        self.is_trial_flag.store(val, Ordering::Release);
    }

    pub(crate) fn push_connect(&self, step: ConnectStep) {
        self.state.lock().unwrap().connect_script.push_back(step);
    }

    pub(crate) fn push_exchange(&self, step: ExchangeStep) {
        self.state.lock().unwrap().exchange_script.push_back(step);
    }

    pub(crate) fn push_retire(&self, step: RetireStep) {
        self.state.lock().unwrap().retire_script.push_back(step);
    }

    async fn wait_for_previous_retirement(&self) -> Result<(), TransportError> {
        let mut settled = self.settled_tx.subscribe();
        loop {
            let (is_settled, uncertain) = {
                let state = self.state.lock().unwrap();
                (
                    state.live_or_retiring_sessions == 0,
                    state.uncertain_retirement,
                )
            };
            if uncertain {
                return Err(TransportError::Framing {
                    stage: TransportStage::Coordination,
                    kind: crate::error::FramingFailureKind::CompletionUncertain,
                    win32_code: None,
                    certainty: DeliveryCertainty::NotSent,
                });
            }
            if is_settled {
                return Ok(());
            }
            if settled.changed().await.is_err() {
                return Err(TransportError::Framing {
                    stage: TransportStage::Coordination,
                    kind: crate::error::FramingFailureKind::CoordinatorPoisoned,
                    win32_code: None,
                    certainty: DeliveryCertainty::NotSent,
                });
            }
        }
    }

    pub(crate) fn snapshot(&self) -> MockTransportSnapshot {
        let g = self.state.lock().unwrap();
        MockTransportSnapshot {
            connect_calls: g.connect_calls,
            connect_deadlines: g.connect_deadlines.clone(),
            sent_commands: g.sent_commands.clone(),
            retire_calls: g.retire_calls,
            completed_retires: g.completed_retires,
            live_or_retiring_sessions: g.live_or_retiring_sessions,
            max_concurrent_sessions: g.max_concurrent_sessions,
            hook_canceled_count: g.hook_canceled_count,
            dropped_sessions: self.retire_drop_counter.load(Ordering::Acquire),
        }
    }

    fn default_reply_for(&self, id: CommandId) -> ParsedResponse {
        match id {
            CommandId::Rc41 => ParsedResponse::Ack,
            CommandId::Rc29 => {
                ParsedResponse::ProductVersion(ProductVersion::new("4.0.35".to_string()))
            }
            CommandId::Rc30 => {
                ParsedResponse::RemoteControlVersion(RemoteControlVersion::new(1, 1, 2))
            }
            CommandId::Rc58 => ParsedResponse::Flag(self.is_trial_flag.load(Ordering::Acquire)),
            _ => ParsedResponse::Ack,
        }
    }
}

#[allow(dead_code)]
#[derive(Clone, Debug)]
pub(crate) struct MockTransportSnapshot {
    pub(crate) connect_calls: usize,
    pub(crate) connect_deadlines: Vec<Instant>,
    pub(crate) sent_commands: Vec<(CommandId, Vec<u8>)>,
    pub(crate) retire_calls: usize,
    pub(crate) completed_retires: usize,
    pub(crate) live_or_retiring_sessions: isize,
    pub(crate) max_concurrent_sessions: isize,
    pub(crate) hook_canceled_count: usize,
    pub(crate) dropped_sessions: usize,
}

struct MockSession {
    transport: MockTransport,
    hook_canceled: Arc<AtomicBool>,
    retired: bool,
    retirement_started: bool,
    detached_owner: bool,
    cleanup_timeout: core::time::Duration,
}

impl Drop for MockSession {
    fn drop(&mut self) {
        self.transport
            .retire_drop_counter
            .fetch_add(1, Ordering::AcqRel);
        if !self.retired && !self.detached_owner {
            let mut g = self.transport.state.lock().unwrap();
            if self.retirement_started {
                // A dropped in-session retirement wait is uncertain unless the mock
                // explicitly transferred the owner to a detached task.
                g.uncertain_retirement = true;
            } else {
                g.live_or_retiring_sessions -= 1;
                if self.hook_canceled.load(Ordering::Acquire) {
                    g.hook_canceled_count += 1;
                }
            }
            self.transport
                .settled_tx
                .send_replace(g.live_or_retiring_sessions == 0 && !g.uncertain_retirement);
        }
    }
}

impl TransportSession for MockSession {
    fn exchange_encoded<'a>(
        &'a mut self,
        command_id: CommandId,
        request_bytes: Vec<u8>,
        deadline: Instant,
        cancel: &'a CancelSignal,
        submission: Arc<RequestSlot>,
    ) -> Pin<Box<dyn Future<Output = Result<ExchangeResult, TransportError>> + Send + 'a>> {
        Box::pin(async move {
            if Instant::now() >= deadline {
                return Err(TransportError::DeadlineExceeded {
                    stage: TransportStage::Write,
                    certainty: DeliveryCertainty::NotSent,
                });
            }

            let responder_bytes = self
                .transport
                .responder
                .as_ref()
                .map(|_| request_bytes.clone());
            let step = {
                let mut g = self.transport.state.lock().unwrap();
                let step = g
                    .exchange_script
                    .pop_front()
                    .unwrap_or(ExchangeStep::AutoOk);
                // Pre-write simulated abort errors must not record a pipe write!
                let is_pre_write_err = matches!(
                    &step,
                    ExchangeStep::Response(Err(err))
                        if err.delivery_certainty() == DeliveryCertainty::NotSent
                );
                if !is_pre_write_err {
                    if !submission.try_enter_native_submission() {
                        return Err(TransportError::Cancelled {
                            stage: TransportStage::Write,
                            certainty: DeliveryCertainty::NotSent,
                        });
                    }
                    g.sent_commands.push((command_id, request_bytes));
                }
                step
            };

            let res: Result<ParsedResponse, TransportError> = match step {
                ExchangeStep::AutoOk => Ok(match &self.transport.responder {
                    Some(respond) => respond(command_id, responder_bytes.as_deref().unwrap()),
                    None => self.transport.default_reply_for(command_id),
                }),
                ExchangeStep::Response(r) => r,
                ExchangeStep::Hold {
                    barrier,
                    outcome,
                    respect_deadline,
                    respect_cancel,
                    late_ok_past_deadline: _late_ok_past_deadline,
                } => {
                    let dl = if respect_deadline {
                        Some(deadline)
                    } else {
                        None
                    };
                    let cs = if respect_cancel { Some(cancel) } else { None };
                    match barrier.wait_release_or_cancel(dl, cs).await {
                        Ok(()) => {
                            // `respect_deadline: false` tests (`l31`) intentionally advance
                            // virtual time past deadline before releasing the barrier.
                            outcome
                        }
                        Err("cancelled") => Err(TransportError::Cancelled {
                            stage: TransportStage::Read,
                            certainty: DeliveryCertainty::MayHaveExecuted,
                        }),
                        Err(_) => Err(TransportError::DeadlineExceeded {
                            stage: TransportStage::Read,
                            certainty: DeliveryCertainty::MayHaveExecuted,
                        }),
                    }
                }
            };

            let parsed = res?;
            Ok(ExchangeResult {
                command_id,
                parsed,
                metrics: ExchangeMemoryMetrics {
                    request_bytes: 0,
                    logical_response_len: 0,
                    requested_response_capacity: 0,
                    actual_response_capacity: 0,
                    peak_response_capacity: 0,
                    read_dma_bytes: 0,
                },
                pipe_info: PipeObservedInfo {
                    pipe_flags: 0,
                    server_out_buffer_size: 0,
                    server_in_buffer_size: 0,
                    max_instances: 1,
                    read_mode_flags: 0,
                    current_instances: 1,
                    read_chunks: 1,
                    qos_used: SecurityQosMode::Identification,
                },
            })
        })
    }

    fn retire(
        mut self: Box<Self>,
    ) -> Pin<Box<dyn Future<Output = Result<(), TransportError>> + Send>> {
        self.retirement_started = true;
        Box::pin(async move {
            let step = {
                let mut g = self.transport.state.lock().unwrap();
                g.retire_calls += 1;
                g.retire_script
                    .pop_front()
                    .unwrap_or(RetireStep::ImmediateOk)
            };

            let settled_before_return = matches!(&step, RetireStep::SettleThenHold(_));
            let res = match step {
                RetireStep::ImmediateOk => Ok(()),
                RetireStep::ImmediateErr(e) => Err(e),
                RetireStep::SettleThenHold(barrier) => {
                    self.retired = true;
                    {
                        let mut g = self.transport.state.lock().unwrap();
                        g.live_or_retiring_sessions -= 1;
                        g.last_settled_at = Some(Instant::now());
                        g.completed_retires += 1;
                        if self.hook_canceled.load(Ordering::Acquire) {
                            g.hook_canceled_count += 1;
                        }
                        self.transport.settled_tx.send_replace(true);
                    }
                    let _ = barrier.wait_release_or_cancel(None, None).await;
                    Ok(())
                }
                RetireStep::Hold { barrier, result } => {
                    self.detached_owner = true;
                    let transport = self.transport.clone();
                    let hook_canceled = Arc::clone(&self.hook_canceled);
                    let owner = tokio::spawn(async move {
                        let _ = barrier.wait_release_or_cancel(None, None).await;
                        let mut g = transport.state.lock().unwrap();
                        // A failed retirement result does not prove that the
                        // detached owner released its native resources.
                        let uncertain = result.is_err();
                        if uncertain {
                            g.uncertain_retirement = true;
                        } else {
                            g.live_or_retiring_sessions -= 1;
                            if g.live_or_retiring_sessions == 0 {
                                g.last_settled_at = Some(Instant::now());
                            }
                            if result.is_ok() {
                                g.completed_retires += 1;
                            }
                        }
                        if hook_canceled.load(Ordering::Acquire) {
                            g.hook_canceled_count += 1;
                        }
                        transport.settled_tx.send_replace(
                            g.live_or_retiring_sessions == 0 && !g.uncertain_retirement,
                        );
                        result
                    });
                    match tokio::time::timeout(self.cleanup_timeout, owner).await {
                        Ok(Ok(result)) => result,
                        Ok(Err(_)) => Err(TransportError::Framing {
                            stage: TransportStage::Cleanup,
                            kind: crate::error::FramingFailureKind::CompletionUncertain,
                            win32_code: None,
                            certainty: DeliveryCertainty::MayHaveExecuted,
                        }),
                        Err(_) => Err(TransportError::Framing {
                            stage: TransportStage::Cleanup,
                            kind: crate::error::FramingFailureKind::CleanupTimedOut,
                            win32_code: None,
                            certainty: DeliveryCertainty::MayHaveExecuted,
                        }),
                    }
                }
                RetireStep::SleepThenOk(d) => {
                    tokio::time::sleep(d).await;
                    Ok(())
                }
                RetireStep::DetachedSleepThenSettle(d) => {
                    self.detached_owner = true;
                    let transport = self.transport.clone();
                    let hook_canceled = Arc::clone(&self.hook_canceled);
                    let owner = tokio::spawn(async move {
                        tokio::time::sleep(d).await;
                        let mut g = transport.state.lock().unwrap();
                        g.live_or_retiring_sessions -= 1;
                        if g.live_or_retiring_sessions == 0 {
                            g.last_settled_at = Some(Instant::now());
                        }
                        g.completed_retires += 1;
                        if hook_canceled.load(Ordering::Acquire) {
                            g.hook_canceled_count += 1;
                        }
                        transport.settled_tx.send_replace(
                            g.live_or_retiring_sessions == 0 && !g.uncertain_retirement,
                        );
                    });
                    match tokio::time::timeout(self.cleanup_timeout, owner).await {
                        Ok(Ok(())) => Ok(()),
                        Ok(Err(_)) => Err(TransportError::Framing {
                            stage: TransportStage::Cleanup,
                            kind: crate::error::FramingFailureKind::CompletionUncertain,
                            win32_code: None,
                            certainty: DeliveryCertainty::MayHaveExecuted,
                        }),
                        Err(_) => Err(TransportError::Framing {
                            stage: TransportStage::Cleanup,
                            kind: crate::error::FramingFailureKind::CleanupTimedOut,
                            win32_code: None,
                            certainty: DeliveryCertainty::MayHaveExecuted,
                        }),
                    }
                }
            };

            if !self.detached_owner && !settled_before_return {
                self.retired = true;
                let mut g = self.transport.state.lock().unwrap();
                let uncertain = matches!(
                    &res,
                    Err(TransportError::Framing {
                        kind: crate::error::FramingFailureKind::CompletionUncertain
                            | crate::error::FramingFailureKind::CoordinatorPoisoned,
                        ..
                    })
                );
                if uncertain {
                    g.uncertain_retirement = true;
                } else {
                    g.live_or_retiring_sessions -= 1;
                    if g.live_or_retiring_sessions == 0 {
                        g.last_settled_at = Some(Instant::now());
                    }
                }
                if self.hook_canceled.load(Ordering::Acquire) {
                    g.hook_canceled_count += 1;
                }
                if res.is_ok() && !uncertain {
                    g.completed_retires += 1;
                }
                self.transport
                    .settled_tx
                    .send_replace(g.live_or_retiring_sessions == 0 && !g.uncertain_retirement);
            }
            res
        })
    }
}

impl AsyncTransportBackend for MockTransport {
    fn connect_with_deadline<'a>(
        &'a self,
        config: &'a TransportConfig,
        connect_deadline: Instant,
        cancel: &'a CancelSignal,
    ) -> Pin<Box<dyn Future<Output = Result<Box<dyn TransportSession>, TransportError>> + Send + 'a>>
    {
        Box::pin(async move {
            let step = {
                let mut g = self.state.lock().unwrap();
                g.connect_calls += 1;
                g.connect_deadlines.push(connect_deadline);
                g.connect_script.pop_front().unwrap_or(ConnectStep::Ok)
            };

            let remaining = connect_deadline.saturating_duration_since(Instant::now());
            match tokio::time::timeout(remaining, self.wait_for_previous_retirement()).await {
                Ok(Ok(())) => {}
                Ok(Err(err)) => return Err(err),
                Err(_) => {
                    return Err(TransportError::Framing {
                        stage: TransportStage::Coordination,
                        kind: crate::error::FramingFailureKind::PreviousGenerationRetiring,
                        win32_code: None,
                        certainty: DeliveryCertainty::NotSent,
                    });
                }
            }

            let canceled = Arc::new(AtomicBool::new(false));
            let (tx, _rx) = watch::channel(false);
            let hook = Arc::new(MockHook {
                canceled: Arc::clone(&canceled),
                tx,
            });

            match step {
                ConnectStep::BeforePublishHookHold { barrier, result } => {
                    let _ = barrier
                        .wait_release_or_cancel(Some(connect_deadline), None)
                        .await;
                    if !cancel.publish_hook(hook) {
                        return Err(TransportError::Cancelled {
                            stage: TransportStage::Connect,
                            certainty: DeliveryCertainty::NotSent,
                        });
                    }
                    result?;
                }
                other => {
                    if !cancel.publish_hook(hook) {
                        return Err(TransportError::Cancelled {
                            stage: TransportStage::Connect,
                            certainty: DeliveryCertainty::NotSent,
                        });
                    }
                    match other {
                        ConnectStep::Ok => {}
                        ConnectStep::Err(e) => return Err(e),
                        ConnectStep::HoldThenOk(barrier) => {
                            if let Err(reason) = barrier
                                .wait_release_or_cancel(Some(connect_deadline), Some(cancel))
                                .await
                            {
                                return Err(if reason == "cancelled" {
                                    TransportError::Cancelled {
                                        stage: TransportStage::Connect,
                                        certainty: DeliveryCertainty::NotSent,
                                    }
                                } else {
                                    TransportError::DeadlineExceeded {
                                        stage: TransportStage::Connect,
                                        certainty: DeliveryCertainty::NotSent,
                                    }
                                });
                            }
                        }
                        ConnectStep::HoldIgnoringCancelThenOk(barrier) => {
                            let _ = barrier.wait_release_or_cancel(None, None).await;
                        }
                        ConnectStep::PanicAfterHold(barrier) => {
                            let _ = barrier.wait_release_or_cancel(None, None).await;
                            panic!("intentional worker panic during reconnect");
                        }
                        ConnectStep::BeforePublishHookHold { .. } => unreachable!(),
                    }
                }
            }

            {
                let mut g = self.state.lock().unwrap();
                g.live_or_retiring_sessions += 1;
                g.last_settled_at = None;
                if g.live_or_retiring_sessions > g.max_concurrent_sessions {
                    g.max_concurrent_sessions = g.live_or_retiring_sessions;
                }
                self.settled_tx.send_replace(false);
            }

            Ok(Box::new(MockSession {
                transport: self.clone(),
                hook_canceled: canceled,
                retired: false,
                retirement_started: false,
                detached_owner: false,
                cleanup_timeout: config.cleanup_timeout,
            }) as Box<dyn TransportSession>)
        })
    }

    fn wait_until_settled_by(
        &self,
        deadline: Instant,
    ) -> Pin<Box<dyn Future<Output = Result<(), TransportError>> + Send + '_>> {
        let mut settled = self.settled_tx.subscribe();
        Box::pin(async move {
            loop {
                let (is_settled, uncertain, settled_at) = {
                    let state = self.state.lock().unwrap();
                    (
                        state.live_or_retiring_sessions == 0,
                        state.uncertain_retirement,
                        state.last_settled_at,
                    )
                };
                if uncertain {
                    return Err(TransportError::Framing {
                        stage: TransportStage::Cleanup,
                        kind: crate::error::FramingFailureKind::CompletionUncertain,
                        win32_code: None,
                        certainty: DeliveryCertainty::NotSent,
                    });
                }
                if is_settled {
                    return if settled_at.is_some_and(|at| at > deadline) {
                        Err(TransportError::Framing {
                            stage: TransportStage::Cleanup,
                            kind: crate::error::FramingFailureKind::CleanupTimedOut,
                            win32_code: None,
                            certainty: DeliveryCertainty::NotSent,
                        })
                    } else {
                        Ok(())
                    };
                }
                if Instant::now() >= deadline {
                    return Err(TransportError::Framing {
                        stage: TransportStage::Cleanup,
                        kind: crate::error::FramingFailureKind::CleanupTimedOut,
                        win32_code: None,
                        certainty: DeliveryCertainty::NotSent,
                    });
                }
                match tokio::time::timeout_at(deadline, settled.changed()).await {
                    Ok(Ok(())) | Err(_) => {}
                    Ok(Err(_)) => {
                        return Err(TransportError::Framing {
                            stage: TransportStage::Cleanup,
                            kind: crate::error::FramingFailureKind::CoordinatorPoisoned,
                            win32_code: None,
                            certainty: DeliveryCertainty::NotSent,
                        });
                    }
                }
            }
        })
    }
}
