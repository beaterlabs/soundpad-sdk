//! Single-owner async session worker task, multiplexed independent queued
//! deadline scheduler, fail-closed `WorkerTaskFuture` drop guard, and generation
//! invalidation/recovery state machine.

#![forbid(unsafe_code)]

use core::future::{Future, poll_fn};
use core::pin::Pin;
use core::task::{Context, Poll};
use std::sync::{Arc, Mutex};

use tokio::sync::oneshot;
use tokio::time::Instant;

use crate::client::state::{ClientShared, LifecycleStatus, QueuedEntry};
use crate::error::{DeliveryCertainty, Error, ErrorKind, ErrorStage};
use crate::transport::policy::TransportConfig;
use crate::transport::{AsyncTransportBackend, CancelSignal, TransportSession};

type StartupSlot = Arc<Mutex<Option<oneshot::Sender<Result<(), Error>>>>>;
type BoxFuture<T> = Pin<Box<dyn Future<Output = T> + Send>>;

/// Drop guard stored as a field on [`WorkerTaskFuture`] BEFORE entering the
/// async coroutine body so dropping or aborting the task before its first poll
/// still fail-closes shared state and delivers startup error diagnostics.
pub(crate) struct WorkerGuard {
    shared: Arc<ClientShared>,
    startup_tx: StartupSlot,
    disarmed: bool,
}

impl WorkerGuard {
    pub(crate) fn new(shared: Arc<ClientShared>, startup_tx: StartupSlot) -> Self {
        Self {
            shared,
            startup_tx,
            disarmed: false,
        }
    }

    fn disarm(&mut self) {
        self.disarmed = true;
    }
}

impl Drop for WorkerGuard {
    fn drop(&mut self) {
        if !self.disarmed {
            self.disarmed = true;
            if let Ok(mut guard) = self.startup_tx.lock()
                && let Some(tx) = guard.take()
            {
                let _ = tx.send(Err(Error::new(
                    ErrorKind::RuntimeUnavailable,
                    DeliveryCertainty::NotSent,
                    ErrorStage::Platform,
                    None,
                    None,
                )));
            }
            self.shared.fail_closed_on_worker_loss();
        }
    }
}

/// Concrete spawned worker future keeping cleanup ownership outside the async
/// coroutine frame so pre-first-poll task drop / runtime destruction executes
/// `WorkerGuard::drop` deterministically.
///
/// Field declaration order matters: `inner` is declared before `guard` so any
/// held `TransportSession` drops first (cancelling/detaching native pipe
/// storage) before `WorkerGuard` fail-closes callers.
pub(crate) struct WorkerTaskFuture {
    inner: Pin<Box<dyn Future<Output = ()> + Send>>,
    #[allow(dead_code)]
    guard: WorkerGuard,
}

impl WorkerTaskFuture {
    pub(crate) fn spawn_with_backend(
        handle: &tokio::runtime::Handle,
        shared: Arc<ClientShared>,
        backend: Arc<dyn AsyncTransportBackend>,
        startup_tx: oneshot::Sender<Result<(), Error>>,
    ) -> tokio::task::JoinHandle<()> {
        let shared_for_loop = Arc::clone(&shared);
        let shared_for_guard = Arc::clone(&shared);
        let startup_cell = Arc::new(Mutex::new(Some(startup_tx)));
        let startup_for_loop = Arc::clone(&startup_cell);
        let guard = WorkerGuard::new(shared_for_guard, startup_cell);

        let fut = WorkerTaskFuture {
            inner: Box::pin(async move {
                let mut loop_guard =
                    WorkerGuard::new(Arc::clone(&shared_for_loop), Arc::clone(&startup_for_loop));
                let result =
                    run_worker_lifecycle(Arc::clone(&shared_for_loop), backend, startup_for_loop)
                        .await;
                if result.is_ok() {
                    loop_guard.disarm();
                }
            }),
            guard,
        };

        handle.spawn(fut)
    }
}

impl Future for WorkerTaskFuture {
    type Output = ();

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        match self.inner.as_mut().poll(cx) {
            Poll::Ready(()) => {
                // Inner finished cleanly (`loop_guard` handled normal or controlled exit);
                // disarm outer pre-poll guard so clean termination does not mark `WorkerLost`.
                self.guard.disarm();
                Poll::Ready(())
            }
            Poll::Pending => Poll::Pending,
        }
    }
}

enum PhaseState {
    Ready(Box<dyn TransportSession>),
    Disconnected,
    Connecting {
        trigger: Option<QueuedEntry>,
        epoch_at_connect: u64,
        fut: BoxFuture<Result<Box<dyn TransportSession>, crate::error::TransportError>>,
    },
    Exchanging {
        entry: QueuedEntry,
        epoch_at_dispatch: u64,
        fut: BoxFuture<(
            Box<dyn TransportSession>,
            Result<crate::transport::policy::ExchangeResult, crate::error::TransportError>,
        )>,
    },
    Retiring {
        poison_after_retire: bool,
        fut: BoxFuture<Result<(), crate::error::TransportError>>,
    },
}

fn send_startup_once(startup_tx: &StartupSlot, val: Result<(), Error>) -> bool {
    if let Ok(mut guard) = startup_tx.lock()
        && let Some(tx) = guard.take()
    {
        return tx.send(val).is_ok();
    }
    false
}

async fn run_worker_lifecycle(
    shared: Arc<ClientShared>,
    backend: Arc<dyn AsyncTransportBackend>,
    startup_tx: StartupSlot,
) -> Result<(), ()> {
    let transport_config = match shared.config.to_transport_config() {
        Ok(cfg) => cfg,
        Err(err) => {
            let _ = send_startup_once(&startup_tx, Err(err));
            shared.publish_shutdown_result(LifecycleStatus::Closed, Ok(()));
            return Ok(());
        }
    };

    // Phase 1: Eager connection establishment for generation 1.
    let now = Instant::now();
    let connect_deadline = now
        .checked_add(shared.config.connect_timeout())
        .unwrap_or(now);

    if *shared.shutdown_watch_rx.borrow() {
        let err = Error::new(
            ErrorKind::Cancelled,
            DeliveryCertainty::NotSent,
            ErrorStage::Connect,
            None,
            None,
        );
        let _ = send_startup_once(&startup_tx, Err(err));
        shared.publish_shutdown_result(LifecycleStatus::Closed, Ok(()));
        return Ok(());
    }

    let init_res = backend
        .connect_with_deadline(&transport_config, connect_deadline, &shared.active_cancel)
        .await;

    let initial_session = match init_res {
        Ok(session) => {
            // Check whether connect caller dropped `Client::connect()` or shutdown
            // fired concurrently right as the pipe opened.
            if *shared.shutdown_watch_rx.borrow() || shared.active_cancel.is_canceled() {
                let _ = send_startup_once(
                    &startup_tx,
                    Err(Error::new(
                        ErrorKind::Cancelled,
                        DeliveryCertainty::NotSent,
                        ErrorStage::Connect,
                        None,
                        None,
                    )),
                );
                let _ = session.retire().await;
                shared.active_cancel.clear_hook();
                shared.publish_shutdown_result(LifecycleStatus::Closed, Ok(()));
                return Ok(());
            }

            if !send_startup_once(&startup_tx, Ok(())) {
                // Caller dropped `Client::connect()` before consuming the handle:
                // cleanly retire opened native resources, never orphan.
                let _ = session.retire().await;
                shared.active_cancel.clear_hook();
                shared.publish_shutdown_result(LifecycleStatus::Closed, Ok(()));
                return Ok(());
            }

            session
        }
        Err(err) => {
            let public_err = map_connect_error(err, None, *shared.shutdown_watch_rx.borrow());
            shared.active_cancel.clear_hook();
            let _ = send_startup_once(&startup_tx, Err(public_err));
            shared.publish_shutdown_result(LifecycleStatus::Closed, Ok(()));
            return Ok(());
        }
    };

    if let Ok(mut guard) = shared.state.lock() {
        guard.startup_completed = true;
        if guard.status == LifecycleStatus::Starting {
            guard.status = LifecycleStatus::Running;
        }
    }

    #[cfg(test)]
    if shared
        .panic_worker_on_start
        .swap(false, core::sync::atomic::Ordering::AcqRel)
    {
        drop(initial_session);
        panic!("intentional controlled worker panic test");
    }

    run_multiplexed_loop(shared, backend, transport_config, initial_session).await;
    Ok(())
}

fn map_connect_error(
    err: crate::error::TransportError,
    command: Option<&'static str>,
    shutdown_cancelled: bool,
) -> Error {
    let public_err = Error::from_transport(err, command);
    if shutdown_cancelled && matches!(public_err.kind(), ErrorKind::Cancelled) {
        return Error::new(
            ErrorKind::Cancelled,
            DeliveryCertainty::NotSent,
            ErrorStage::Connect,
            command,
            None,
        );
    }
    // Connect failures strictly precede any request write transmission -> NotSent.
    if public_err.may_have_executed() {
        return Error::new(
            *public_err.kind(),
            DeliveryCertainty::NotSent,
            public_err.stage(),
            command,
            public_err.win32_code(),
        );
    }
    public_err
}

async fn run_multiplexed_loop(
    shared: Arc<ClientShared>,
    backend: Arc<dyn AsyncTransportBackend>,
    transport_config: TransportConfig,
    initial_session: Box<dyn TransportSession>,
) {
    let mut phase = PhaseState::Ready(initial_session);
    let mut shutdown_result_error: Option<Error> = None;
    let mut terminal_poisoned = false;

    let mut work_fut = Box::pin(shared.work_notify.notified());
    let shutdown_watch_check = shared.shutdown_watch_rx.clone();
    let mut shutdown_watch_wait = shared.shutdown_watch_rx.clone();
    let mut shutdown_fut = Box::pin(shutdown_watch_wait.wait_for(|v| *v));
    let mut sleep_state: Option<(Instant, Pin<Box<tokio::time::Sleep>>)> = None;

    poll_fn(|cx: &mut Context<'_>| {
        loop {
            let now = Instant::now();

            // Drain any wakeups cleanly while keeping Notified future armed across polls.
            if work_fut.as_mut().poll(cx).is_ready() {
                work_fut = Box::pin(shared.work_notify.notified());
            }

            let shutting_down = *shutdown_watch_check.borrow()
                || matches!(shutdown_fut.as_mut().poll(cx), Poll::Ready(Ok(_)));

            // Always sweep expired and abandoned queued entries independently of active pipe state.
            let expired_queued = shared.sweep_queued(now);
            for entry in expired_queued {
                let cmd = entry.slot.command_name();
                entry.slot.commit_terminal(Err(Error::new(
                    ErrorKind::Timeout,
                    DeliveryCertainty::NotSent,
                    ErrorStage::Queue,
                    Some(cmd),
                    None,
                )));
            }

            if shutting_down {
                // Drain any remaining queued backlog cleanly without notifying ourselves.
                shared.drain_queued_on_shutdown(ErrorKind::ClientClosed);
            }

            // Progress active transport state future BEFORE checking `shutdown_deadline`
            // so settled completions / retirements win ties cleanly while still
            // enforcing strict monotonic request deadlines.
            match &mut phase {
                PhaseState::Exchanging { fut, .. } => {
                    if let Poll::Ready((session, ex_res)) = fut.as_mut().poll(cx) {
                        let prev = core::mem::replace(&mut phase, PhaseState::Disconnected);
                        let PhaseState::Exchanging {
                            entry,
                            epoch_at_dispatch,
                            ..
                        } = prev
                        else {
                            unreachable!();
                        };
                        shared.clear_active_exchange();

                        let cmd_name = entry.slot.command_name();
                        let post_now = Instant::now();
                        let mut invalidate = false;
                        let mut poison_coord = false;

                        match ex_res {
                            Ok(ex) => {
                                if post_now >= entry.deadline {
                                    // Strict monotonic deadline: never return Ok past deadline via grace or lag.
                                    invalidate = true;
                                    entry.slot.commit_terminal(Err(Error::new(
                                        ErrorKind::Timeout,
                                        DeliveryCertainty::MayHaveExecuted,
                                        ErrorStage::Read,
                                        Some(cmd_name),
                                        None,
                                    )));
                                } else {
                                    entry.slot.commit_terminal(Ok(ex.parsed));
                                }
                            }
                            Err(err) => {
                                invalidate = err.invalidates_connection();
                                poison_coord = is_poisoning_transport_error(&err);
                                entry.slot.commit_terminal(Err(Error::from_transport(
                                    err,
                                    Some(cmd_name),
                                )));
                            }
                        }

                        if invalidate || shutting_down || poison_coord {
                            if !shutting_down {
                                let old_backlog =
                                    shared.close_epoch_and_drain_old_generation(epoch_at_dispatch);
                                let drain_kind = if poison_coord {
                                    ErrorKind::CoordinatorPoisoned
                                } else {
                                    ErrorKind::ServerClosed
                                };
                                for stale in old_backlog {
                                    let scmd = stale.slot.command_name();
                                    stale.slot.commit_terminal(Err(Error::new(
                                        drain_kind,
                                        DeliveryCertainty::NotSent,
                                        ErrorStage::Queue,
                                        Some(scmd),
                                        None,
                                    )));
                                }
                            }
                            if poison_coord {
                                terminal_poisoned = true;
                            }
                            phase = PhaseState::Retiring {
                                poison_after_retire: poison_coord,
                                fut: session.retire(),
                            };
                        } else {
                            phase = PhaseState::Ready(session);
                        }
                        continue;
                    }
                }
                PhaseState::Connecting { fut, .. } => {
                    if let Poll::Ready(conn_res) = fut.as_mut().poll(cx) {
                        let prev = core::mem::replace(&mut phase, PhaseState::Disconnected);
                        let PhaseState::Connecting {
                            trigger,
                            epoch_at_connect,
                            ..
                        } = prev
                        else {
                            unreachable!();
                        };

                        match conn_res {
                            Ok(session) => {
                                if shutting_down {
                                    if let Some(entry) = trigger {
                                        let cmd = entry.slot.command_name();
                                        entry.slot.commit_terminal(Err(Error::new(
                                            ErrorKind::ClientClosed,
                                            DeliveryCertainty::NotSent,
                                            ErrorStage::Connect,
                                            Some(cmd),
                                            None,
                                        )));
                                    }
                                    phase = PhaseState::Retiring {
                                        poison_after_retire: false,
                                        fut: session.retire(),
                                    };
                                    continue;
                                }

                                if let Some(entry) = trigger {
                                    let post_now = Instant::now();
                                    if entry.slot.abandon_if_caller_dropped_pre_write() {
                                        // Trigger caller abandoned pre-write while pipe connected cleanly: keep healthy session.
                                        phase = PhaseState::Ready(session);
                                    } else if post_now >= entry.deadline {
                                        let cmd = entry.slot.command_name();
                                        entry.slot.commit_terminal(Err(Error::new(
                                            ErrorKind::Timeout,
                                            DeliveryCertainty::NotSent,
                                            ErrorStage::Connect,
                                            Some(cmd),
                                            None,
                                        )));
                                        phase = PhaseState::Ready(session);
                                    } else if !entry
                                        .slot
                                        .try_enter_native_submission_or_abandon_dropped()
                                    {
                                        // Caller dropped right before native write submission: keep healthy session.
                                        phase = PhaseState::Ready(session);
                                    } else {
                                        if let Ok(mut g) = shared.state.lock() {
                                            g.active =
                                                Some(crate::client::state::ActiveExchangeRecord {
                                                    slot: Arc::clone(&entry.slot),
                                                    #[cfg(test)]
                                                    bytes_len: entry.request_bytes.len(),
                                                    #[cfg(test)]
                                                    capacity_len: entry.request_bytes.capacity(),
                                                });
                                        }
                                        phase = build_exchanging_state(
                                            session,
                                            entry,
                                            epoch_at_connect,
                                            shared.active_cancel.clone(),
                                        );
                                    }
                                } else {
                                    phase = PhaseState::Ready(session);
                                }
                                continue;
                            }
                            Err(err) => {
                                shared.active_cancel.clear_hook();
                                let poison = is_poisoning_transport_error(&err);
                                if poison {
                                    terminal_poisoned = true;
                                    if let Ok(mut g) = shared.state.lock() {
                                        g.status = LifecycleStatus::Poisoned;
                                    }
                                }
                                if let Some(entry) = trigger {
                                    let cmd = entry.slot.command_name();
                                    let pub_err = map_connect_error(err, Some(cmd), false);
                                    entry.slot.commit_terminal(Err(pub_err));
                                }
                                if poison && !shutting_down {
                                    let old = shared
                                        .close_epoch_and_drain_old_generation(epoch_at_connect);
                                    for stale in old {
                                        let scmd = stale.slot.command_name();
                                        stale.slot.commit_terminal(Err(Error::new(
                                            ErrorKind::CoordinatorPoisoned,
                                            DeliveryCertainty::NotSent,
                                            ErrorStage::Queue,
                                            Some(scmd),
                                            None,
                                        )));
                                    }
                                }
                                phase = PhaseState::Disconnected;
                                continue;
                            }
                        }
                    }
                }
                PhaseState::Retiring { fut, .. } => {
                    if let Poll::Ready(retire_res) = fut.as_mut().poll(cx) {
                        let prev = core::mem::replace(&mut phase, PhaseState::Disconnected);
                        let PhaseState::Retiring {
                            poison_after_retire,
                            ..
                        } = prev
                        else {
                            unreachable!();
                        };
                        shared.active_cancel.clear_hook();
                        let poison_err = match retire_res {
                            Ok(()) => false,
                            Err(err) => {
                                let p = is_poisoning_transport_error(&err);
                                let base = Error::from_transport(err, None);
                                let mapped = Error::new(
                                    *base.kind(),
                                    DeliveryCertainty::NotSent,
                                    ErrorStage::Shutdown,
                                    None,
                                    base.win32_code(),
                                );
                                if shutting_down {
                                    shutdown_result_error = Some(mapped);
                                }
                                p
                            }
                        };
                        if poison_after_retire || poison_err {
                            terminal_poisoned = true;
                            if let Ok(mut g) = shared.state.lock() {
                                g.status = LifecycleStatus::Poisoned;
                            }
                        }
                        continue;
                    }
                }
                PhaseState::Ready(_) | PhaseState::Disconnected => {}
            }

            // Shutdown completion or bounded cleanup timeout once pending transport states remain.
            if shutting_down {
                match phase {
                    PhaseState::Disconnected => {
                        shared.active_cancel.clear_hook();
                        let term_status = if terminal_poisoned {
                            LifecycleStatus::Poisoned
                        } else {
                            LifecycleStatus::Closed
                        };
                        let outcome = match shutdown_result_error.take() {
                            Some(err) => Err(err),
                            None => Ok(()),
                        };
                        shared.publish_shutdown_result(term_status, outcome);
                        return Poll::Ready(());
                    }
                    PhaseState::Ready(_) => {
                        let PhaseState::Ready(session) =
                            core::mem::replace(&mut phase, PhaseState::Disconnected)
                        else {
                            unreachable!();
                        };
                        phase = PhaseState::Retiring {
                            poison_after_retire: terminal_poisoned,
                            fut: session.retire(),
                        };
                        continue;
                    }
                    PhaseState::Connecting { .. }
                    | PhaseState::Exchanging { .. }
                    | PhaseState::Retiring { .. } => {
                        if Instant::now() >= shared.shutdown_deadline() {
                            let expired_phase =
                                core::mem::replace(&mut phase, PhaseState::Disconnected);
                            let mut expired_poisoned = terminal_poisoned;
                            match expired_phase {
                                PhaseState::Exchanging { entry, .. } => {
                                    shared.clear_active_exchange();
                                    let cmd = entry.slot.command_name();
                                    let cert = entry.slot.worker_loss_certainty();
                                    let stage = if cert == DeliveryCertainty::NotSent {
                                        ErrorStage::Write
                                    } else {
                                        ErrorStage::Read
                                    };
                                    entry.slot.commit_terminal(Err(Error::new(
                                        ErrorKind::CleanupTimedOut,
                                        cert,
                                        stage,
                                        Some(cmd),
                                        None,
                                    )));
                                }
                                PhaseState::Connecting {
                                    trigger: Some(entry),
                                    ..
                                } => {
                                    let cmd = entry.slot.command_name();
                                    entry.slot.commit_terminal(Err(Error::new(
                                        ErrorKind::ClientClosed,
                                        DeliveryCertainty::NotSent,
                                        ErrorStage::Connect,
                                        Some(cmd),
                                        None,
                                    )));
                                }
                                PhaseState::Retiring {
                                    poison_after_retire,
                                    ..
                                } => {
                                    expired_poisoned |= poison_after_retire;
                                }
                                _ => {}
                            }
                            shared.active_cancel.clear_hook();
                            let term_status = if expired_poisoned {
                                LifecycleStatus::Poisoned
                            } else {
                                LifecycleStatus::Closed
                            };
                            shared.publish_shutdown_result(
                                term_status,
                                Err(Error::new(
                                    ErrorKind::CleanupTimedOut,
                                    DeliveryCertainty::NotSent,
                                    ErrorStage::Shutdown,
                                    None,
                                    None,
                                )),
                            );
                            return Poll::Ready(());
                        }
                    }
                }
            } else if matches!(phase, PhaseState::Ready(_) | PhaseState::Disconnected) {
                let mark_active = matches!(phase, PhaseState::Ready(_)) && !terminal_poisoned;
                let (next_entry, popped_expired) = shared.pop_next_dispatchable(now, mark_active);
                for exp in popped_expired {
                    let cmd = exp.slot.command_name();
                    exp.slot.commit_terminal(Err(Error::new(
                        ErrorKind::Timeout,
                        DeliveryCertainty::NotSent,
                        ErrorStage::Queue,
                        Some(cmd),
                        None,
                    )));
                }

                if let Some((entry, epoch)) = next_entry {
                    if terminal_poisoned {
                        shared.clear_active_exchange();
                        let cmd = entry.slot.command_name();
                        entry.slot.commit_terminal(Err(Error::new(
                            ErrorKind::CoordinatorPoisoned,
                            DeliveryCertainty::NotSent,
                            ErrorStage::Queue,
                            Some(cmd),
                            None,
                        )));
                        continue;
                    }

                    match core::mem::replace(&mut phase, PhaseState::Disconnected) {
                        PhaseState::Ready(session) => {
                            entry.slot.mark_native_submission_entered();
                            phase = build_exchanging_state(
                                session,
                                entry,
                                epoch,
                                shared.active_cancel.clone(),
                            );
                            continue;
                        }
                        PhaseState::Disconnected => {
                            let max_conn = now
                                .checked_add(shared.config.connect_timeout())
                                .unwrap_or(entry.deadline);
                            let connect_deadline = max_conn.min(entry.deadline);
                            let cancel = shared.active_cancel.clone();
                            let b = Arc::clone(&backend);
                            let cfg = transport_config;
                            let fut = Box::pin(async move {
                                b.connect_with_deadline(&cfg, connect_deadline, &cancel)
                                    .await
                            });
                            phase = PhaseState::Connecting {
                                trigger: Some(entry),
                                epoch_at_connect: epoch,
                                fut,
                            };
                            continue;
                        }
                        _ => unreachable!(),
                    }
                }
            }

            // Compute nearest wake deadline across queued timeouts and shutdown cleanup deadline.
            let mut nearest = shared.earliest_queued_deadline();
            if shutting_down {
                let sd = shared.shutdown_deadline();
                nearest = Some(match nearest {
                    Some(q) => q.min(sd),
                    None => sd,
                });
            }

            if let Some(target_deadline) = nearest {
                if Instant::now() >= target_deadline {
                    continue;
                }
                let arm_new = match &sleep_state {
                    Some((cur, _)) => *cur != target_deadline,
                    None => true,
                };
                if arm_new {
                    sleep_state = Some((
                        target_deadline,
                        Box::pin(tokio::time::sleep_until(target_deadline)),
                    ));
                }
                if let Some((_, ref mut s)) = sleep_state
                    && s.as_mut().poll(cx).is_ready()
                {
                    sleep_state = None;
                    continue;
                }
            } else {
                sleep_state = None;
            }

            // Last-chance check on `work_fut` before yielding `Pending` prevents lost permits.
            if work_fut.as_mut().poll(cx).is_ready() {
                work_fut = Box::pin(shared.work_notify.notified());
                continue;
            }
            return Poll::Pending;
        }
    })
    .await;
}

fn build_exchanging_state(
    mut session: Box<dyn TransportSession>,
    mut entry: QueuedEntry,
    epoch_at_dispatch: u64,
    cancel: CancelSignal,
) -> PhaseState {
    let cmd_id = entry.command_id;
    let deadline = entry.deadline;
    let owned_bytes = core::mem::take(&mut entry.request_bytes);
    let fut = Box::pin(async move {
        let res = session
            .exchange_encoded(cmd_id, owned_bytes, deadline, &cancel)
            .await;
        (session, res)
    });
    PhaseState::Exchanging {
        entry,
        epoch_at_dispatch,
        fut,
    }
}

fn is_poisoning_transport_error(err: &crate::error::TransportError) -> bool {
    matches!(
        err,
        crate::error::TransportError::Framing {
            kind: FramingKindHelper::CompletionUncertain
                | FramingKindHelper::CoordinatorPoisoned
                | FramingKindHelper::GenerationExhausted,
            ..
        }
    )
}

use crate::error::FramingFailureKind as FramingKindHelper;
