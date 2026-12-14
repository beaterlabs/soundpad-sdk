//! Safe Windows named-pipe exchange engine running on a dedicated OS owner thread.

#![forbid(unsafe_code)]

use core::future::poll_fn;
use core::ops::ControlFlow;
use core::pin::Pin;
#[cfg(test)]
use core::sync::atomic::AtomicUsize;
use core::task::Poll;
use core::time::Duration;
use std::future::Future;
use std::sync::mpsc::{self, RecvTimeoutError, SyncSender, TrySendError};
use std::sync::{Arc, Weak};
use std::time::Instant;

use tokio::sync::{oneshot, watch};

use crate::client::state::RequestSlot;
use crate::error::{
    AvailabilityKind, DeliveryCertainty, FrameDisposition, FramingFailureKind, InputArgumentKind,
    InputError, TransportError, TransportStage, UnsupportedInputKind,
};
use crate::protocol::command::Command;
use crate::protocol::encode::encode_command;
use crate::protocol::response::parse_response_with_control;
use crate::protocol::xml::FnControl;
use crate::transport::policy::{
    DEFAULT_CHANNEL_DELIVERY_GRACE, DEFAULT_PIPE_NAME, ExchangeMemoryMetrics, ExchangeResult,
    PipeObservedInfo, ResponseAccumulator, TransportConfig, checked_deadline, deadline_to_win32_ms,
};
use crate::transport::windows::ffi::{
    DualWaitOutcome, ManualResetEvent, NativeIoSession, OpenPipeError, OverlappedCompletion,
    PipeHandle, ReadStep, WaitOutcome, WidePipeName, WidePipeNameError, WriteStep,
    is_broken_pipe_error, is_file_not_found_error, is_pipe_readmode_message,
    is_pipe_termination_error, is_pipe_type_message, wait_named_pipe,
};
use crate::transport::windows::retirement::{
    GenerationCancelToken, OwnerSettlementTicket, PreSpawnReservation, RetirementCoordinator,
};

#[cfg(test)]
pub(crate) type TestChunkHook = (SyncSender<usize>, Arc<std::sync::Mutex<mpsc::Receiver<()>>>);
#[cfg(test)]
pub(crate) type TestPauseHook = (SyncSender<()>, Arc<std::sync::Mutex<mpsc::Receiver<()>>>);

#[cfg(test)]
pub(crate) type TestBoundaryHook = Arc<dyn Fn(&GenerationCancelToken) + Send + Sync>;

#[cfg(test)]
#[derive(Clone, Default)]
pub(crate) struct TestOwnerHooks {
    pub(crate) on_busy_open: Option<TestBoundaryHook>,
    pub(crate) write_prepare_error: Option<u32>,
    pub(crate) force_fail_handshake: bool,
    pub(crate) panic_on_write: bool,
    pub(crate) panic_when_read_pending: bool,
    pub(crate) panic_on_completion_processing: bool,
    pub(crate) force_uncertain_settlement: bool,
    pub(crate) force_wait_failed: bool,
    pub(crate) write_call_counter: Option<Arc<AtomicUsize>>,
    pub(crate) on_more_data_chunk: Option<TestChunkHook>,
    pub(crate) on_read_pending: Option<SyncSender<()>>,
    pub(crate) on_cancel_before_drain: Option<TestPauseHook>,
    pub(crate) on_after_prepare_before_write: Option<TestBoundaryHook>,
    pub(crate) on_before_native_submission: Option<TestBoundaryHook>,
    pub(crate) on_after_session_attached_before_startup_reply: Option<TestPauseHook>,
    pub(crate) on_after_prepare_before_read: Option<TestBoundaryHook>,
    pub(crate) on_after_parse_before_commit: Option<TestBoundaryHook>,
}

#[cfg(not(test))]
#[derive(Clone, Default)]
struct TestOwnerHooks {}

enum ReplyChannel<T> {
    Sync(SyncSender<T>),
    Async(oneshot::Sender<T>),
}

impl<T> ReplyChannel<T> {
    fn send(self, value: T) -> Result<(), ()> {
        match self {
            Self::Sync(tx) => tx.send(value).map_err(|_| ()),
            Self::Async(tx) => tx.send(value).map_err(|_| ()),
        }
    }
}

enum OwnerCommand {
    Exchange {
        command_id: crate::protocol::command::CommandId,
        request_bytes: Vec<u8>,
        deadline: Instant,
        reply: ReplyChannel<Result<ExchangeResult, TransportError>>,
        submission: Option<Arc<RequestSlot>>,
    },
    Shutdown,
}

/// Non-blocking handle allowing shared client drop/shutdown paths to cancel
/// native pipe I/O and wake an idle native owner thread without polling Tokio.
#[derive(Clone)]
pub(crate) struct ActivePipeControl {
    coordinator: Arc<RetirementCoordinator>,
    gen_id: u64,
    // A stale hook may outlive its failed startup, but must not retain the
    // native event after the connection and owner have let go of the token.
    cancel_token: Weak<GenerationCancelToken>,
    cmd_tx: SyncSender<OwnerCommand>,
}

impl ActivePipeControl {
    pub(crate) fn trigger_retire_nonblocking(&self) {
        if let Some(token) = self.cancel_token.upgrade() {
            token.cancel();
        }
        self.coordinator.begin_retire(self.gen_id);
        let _ = self.cmd_tx.try_send(OwnerCommand::Shutdown);
    }

    #[cfg(test)]
    pub(crate) fn has_live_cancel_token(&self) -> bool {
        self.cancel_token.strong_count() != 0
    }
}

/// Safe Windows named-pipe connection wrapping a dedicated OS owner thread and
/// bounded generation lifecycle.
pub(crate) struct PipeConnection {
    coordinator: Arc<RetirementCoordinator>,
    gen_id: u64,
    cancel_token: Arc<GenerationCancelToken>,
    cmd_tx: Option<SyncSender<OwnerCommand>>,
    join_handle: Option<std::thread::JoinHandle<()>>,
    config: TransportConfig,
    retire_signaled: bool,
    retired_settled: bool,
}

impl PipeConnection {
    #[allow(dead_code)]
    pub(crate) fn connect_default(config: TransportConfig) -> Result<Self, TransportError> {
        let coordinator = RetirementCoordinator::new();
        Self::connect_with_coordinator(config, &coordinator)
    }

    /// Connects strictly to the documented fixed local Soundpad named-pipe
    /// endpoint (`DEFAULT_PIPE_NAME`) using a shared `RetirementCoordinator`.
    /// Arbitrary test pipe endpoints are intentionally excluded from non-test builds.
    pub(crate) fn connect_with_coordinator(
        config: TransportConfig,
        coordinator: &Arc<RetirementCoordinator>,
    ) -> Result<Self, TransportError> {
        Self::connect_internal(
            DEFAULT_PIPE_NAME,
            config,
            coordinator,
            None,
            TestOwnerHooks::default(),
        )
    }

    #[cfg(test)]
    pub(super) fn connect_to_test_pipe(
        pipe_name: &str,
        config: TransportConfig,
        coordinator: &Arc<RetirementCoordinator>,
    ) -> Result<Self, TransportError> {
        Self::connect_internal(
            pipe_name,
            config,
            coordinator,
            None,
            TestOwnerHooks::default(),
        )
    }

    #[cfg(test)]
    pub(super) fn connect_for_test(
        pipe_name: &str,
        config: TransportConfig,
        coordinator: &Arc<RetirementCoordinator>,
        external_cancel: Option<&GenerationCancelToken>,
        hooks: TestOwnerHooks,
    ) -> Result<Self, TransportError> {
        Self::connect_internal(pipe_name, config, coordinator, external_cancel, hooks)
    }

    fn connect_internal(
        pipe_name: &str,
        config: TransportConfig,
        coordinator: &Arc<RetirementCoordinator>,
        external_cancel: Option<&GenerationCancelToken>,
        hooks: TestOwnerHooks,
    ) -> Result<Self, TransportError> {
        let config = config.validate()?;
        let wide_name = WidePipeName::from_str(pipe_name).map_err(|err| {
            TransportError::InvalidInput(match err {
                WidePipeNameError::Empty => InputError::InvalidArgument {
                    kind: InputArgumentKind::EmptyValue,
                    command: "connect",
                    parameter: "pipe_name",
                },
                WidePipeNameError::EmbeddedNul | WidePipeNameError::MissingNulTerminator => {
                    InputError::UnsupportedRepresentation {
                        kind: UnsupportedInputKind::EmbeddedNul,
                        command: "connect",
                        parameter: "pipe_name",
                    }
                }
            })
        })?;

        let now = Instant::now();
        let connect_deadline =
            checked_deadline(now, config.connect_timeout, TransportStage::Connect)?;
        let cleanup_deadline_budget = config.cleanup_timeout;

        let reservation = coordinator.reserve_generation(connect_deadline, external_cancel)?;
        let gen_id = reservation.gen_id();

        let cancel_token =
            GenerationCancelToken::new(gen_id).map_err(|gle| TransportError::Io {
                stage: TransportStage::PipeSetup,
                win32_code: Some(gle),
                certainty: DeliveryCertainty::NotSent,
            })?;

        let (startup_tx, startup_rx) = mpsc::sync_channel::<Result<(), TransportError>>(1);
        let (cmd_tx, cmd_rx) = mpsc::sync_channel::<OwnerCommand>(2);

        let owner_cancel = cancel_token.clone();
        let spawn_result = std::thread::Builder::new()
            .name(format!("sp-pipe-owner-{gen_id}"))
            .spawn(move || {
                owner_thread_entry(
                    reservation,
                    wide_name,
                    config,
                    owner_cancel,
                    connect_deadline,
                    ReplyChannel::Sync(startup_tx),
                    cmd_rx,
                    hooks,
                );
            });

        let join_handle = match spawn_result {
            Ok(h) => h,
            Err(_) => {
                // `reservation` was consumed into the unexecuted closure and dropped cleanly,
                // releasing `active_gen` immediately before returning.
                return Err(TransportError::Framing {
                    stage: TransportStage::Coordination,
                    kind: FramingFailureKind::ThreadSpawnFailed,
                    win32_code: None,
                    certainty: DeliveryCertainty::NotSent,
                });
            }
        };

        let mut conn = Self {
            coordinator: Arc::clone(coordinator),
            gen_id,
            cancel_token,
            cmd_tx: Some(cmd_tx),
            join_handle: Some(join_handle),
            config,
            retire_signaled: false,
            retired_settled: false,
        };

        // Owner thread strictly enforces `connect_deadline`; give caller a small
        // channel-delivery grace (`DEFAULT_CHANNEL_DELIVERY_GRACE`) distinct from
        // `connect_timeout` and `cleanup_timeout` so owner's `Busy`/`Timeout` reply
        // isn't preempted on exact deadline boundaries.
        let caller_startup_deadline = connect_deadline
            .checked_add(DEFAULT_CHANNEL_DELIVERY_GRACE)
            .unwrap_or(connect_deadline);
        let startup_res = loop {
            if external_cancel.is_some_and(GenerationCancelToken::is_canceled) {
                conn.cancel_token.cancel();
                let cleanup_res = conn.retire_with_timeout(cleanup_deadline_budget);
                if let Err(
                    err @ TransportError::Framing {
                        kind:
                            FramingFailureKind::CompletionUncertain
                            | FramingFailureKind::CoordinatorPoisoned
                            | FramingFailureKind::CleanupTimedOut,
                        ..
                    },
                ) = cleanup_res
                {
                    return Err(with_stage_and_certainty(
                        err,
                        TransportStage::Connect,
                        DeliveryCertainty::NotSent,
                    ));
                }
                return Err(TransportError::Cancelled {
                    stage: TransportStage::Connect,
                    certainty: DeliveryCertainty::NotSent,
                });
            }
            let Some(rem_ms) = deadline_to_win32_ms(Instant::now(), caller_startup_deadline) else {
                conn.cancel_token.cancel();
                let cleanup_res = conn.retire_with_timeout(cleanup_deadline_budget);
                if let Err(
                    err @ TransportError::Framing {
                        kind:
                            FramingFailureKind::CompletionUncertain
                            | FramingFailureKind::CoordinatorPoisoned
                            | FramingFailureKind::CleanupTimedOut,
                        ..
                    },
                ) = cleanup_res
                {
                    return Err(with_stage_and_certainty(
                        err,
                        TransportStage::Connect,
                        DeliveryCertainty::NotSent,
                    ));
                }
                return Err(TransportError::DeadlineExceeded {
                    stage: TransportStage::Connect,
                    certainty: DeliveryCertainty::NotSent,
                });
            };
            let slice = Duration::from_millis(u64::from(rem_ms.min(25)));
            match startup_rx.recv_timeout(slice) {
                Ok(res) => break res,
                Err(RecvTimeoutError::Timeout) => continue,
                Err(RecvTimeoutError::Disconnected) => {
                    let cleanup_res = conn.retire_with_timeout(cleanup_deadline_budget);
                    return match cleanup_res {
                        Err(
                            err @ TransportError::Framing {
                                kind:
                                    FramingFailureKind::CompletionUncertain
                                    | FramingFailureKind::CoordinatorPoisoned
                                    | FramingFailureKind::CleanupTimedOut,
                                ..
                            },
                        ) => Err(with_stage_and_certainty(
                            err,
                            TransportStage::Connect,
                            DeliveryCertainty::NotSent,
                        )),
                        _ => Err(TransportError::Framing {
                            stage: TransportStage::Connect,
                            kind: FramingFailureKind::HandshakeDisconnected,
                            win32_code: None,
                            certainty: DeliveryCertainty::NotSent,
                        }),
                    };
                }
            }
        };

        match startup_res {
            Ok(()) => Ok(conn),
            Err(err) => {
                // Reap owner cleanup cleanly before returning connect failure; surface
                // CompletionUncertain/CleanupTimedOut if cleanup itself failed to settle.
                if let Err(c_err) = conn.retire_with_timeout(cleanup_deadline_budget)
                    && matches!(
                        c_err,
                        TransportError::Framing {
                            kind: FramingFailureKind::CompletionUncertain
                                | FramingFailureKind::CoordinatorPoisoned
                                | FramingFailureKind::CleanupTimedOut,
                            ..
                        }
                    )
                {
                    return Err(with_stage_and_certainty(
                        c_err,
                        TransportStage::Connect,
                        DeliveryCertainty::NotSent,
                    ));
                }
                Err(err)
            }
        }
    }

    pub(crate) fn cancel_token(&self) -> Arc<GenerationCancelToken> {
        self.cancel_token.clone()
    }

    /// Executes a single serialized request/response exchange on this connection.
    pub(crate) fn exchange(
        &mut self,
        command: &Command<'_>,
    ) -> Result<ExchangeResult, TransportError> {
        if self.retire_signaled || self.retired_settled {
            return Err(TransportError::Unavailable {
                stage: TransportStage::Write,
                kind: AvailabilityKind::ServerClosed,
                win32_code: None,
                certainty: DeliveryCertainty::NotSent,
            });
        }
        if self.cancel_token.is_canceled() {
            let retire_res = self.retire_with_timeout(self.config.cleanup_timeout);
            if let Err(
                err @ TransportError::Framing {
                    kind:
                        FramingFailureKind::CompletionUncertain
                        | FramingFailureKind::CoordinatorPoisoned
                        | FramingFailureKind::CleanupTimedOut,
                    ..
                },
            ) = retire_res
            {
                return Err(with_stage_and_certainty(
                    err,
                    TransportStage::Write,
                    DeliveryCertainty::NotSent,
                ));
            }
            return Err(TransportError::Cancelled {
                stage: TransportStage::Write,
                certainty: DeliveryCertainty::NotSent,
            });
        }

        let start = Instant::now();
        let deadline = checked_deadline(start, self.config.request_timeout, TransportStage::Write)?;

        // M2 checked preflight & single allocation transferred by value to native owner.
        let request_bytes = encode_command(command, &self.config.limits)?;
        let command_id = command.id();

        let (reply_tx, reply_rx) = mpsc::sync_channel::<Result<ExchangeResult, TransportError>>(1);
        let Some(cmd_tx) = &self.cmd_tx else {
            return Err(TransportError::Unavailable {
                stage: TransportStage::Write,
                kind: AvailabilityKind::ServerClosed,
                win32_code: None,
                certainty: DeliveryCertainty::NotSent,
            });
        };

        if cmd_tx
            .send(OwnerCommand::Exchange {
                command_id,
                request_bytes,
                deadline,
                reply: ReplyChannel::Sync(reply_tx),
                submission: None,
            })
            .is_err()
        {
            let retire_res = self.retire_with_timeout(self.config.cleanup_timeout);
            if let Err(
                err @ TransportError::Framing {
                    kind:
                        FramingFailureKind::CompletionUncertain
                        | FramingFailureKind::CoordinatorPoisoned
                        | FramingFailureKind::CleanupTimedOut,
                    ..
                },
            ) = retire_res
            {
                return Err(with_stage_and_certainty(
                    err,
                    TransportStage::Write,
                    DeliveryCertainty::NotSent,
                ));
            }
            return Err(TransportError::Framing {
                stage: TransportStage::Write,
                kind: FramingFailureKind::OwnerThreadPanicked,
                win32_code: None,
                certainty: DeliveryCertainty::NotSent,
            });
        }

        // Wait boundedly for the owner thread to complete (owner drives `deadline` + `cancel`).
        // Keep `request_timeout`, `DEFAULT_CHANNEL_DELIVERY_GRACE`, and `cleanup_timeout` strictly distinct.
        let caller_deadline = deadline
            .checked_add(DEFAULT_CHANNEL_DELIVERY_GRACE)
            .unwrap_or(deadline);
        let result = loop {
            let now = Instant::now();
            if now >= caller_deadline {
                self.cancel_token.cancel();
                self.retire_with_timeout(self.config.cleanup_timeout)?;
                return Err(TransportError::DeadlineExceeded {
                    stage: TransportStage::Read,
                    certainty: DeliveryCertainty::MayHaveExecuted,
                });
            }
            let slice = caller_deadline
                .saturating_duration_since(now)
                .min(Duration::from_millis(50));
            match reply_rx.recv_timeout(slice) {
                Ok(res) => break res,
                Err(RecvTimeoutError::Timeout) => continue,
                Err(RecvTimeoutError::Disconnected) => {
                    // Owner exited unexpectedly (e.g., owner panic!)
                    self.cancel_token.cancel();
                    let retire_res = self.retire_with_timeout(self.config.cleanup_timeout);
                    if let Err(
                        err @ TransportError::Framing {
                            kind:
                                FramingFailureKind::CompletionUncertain
                                | FramingFailureKind::CoordinatorPoisoned
                                | FramingFailureKind::CleanupTimedOut,
                            ..
                        },
                    ) = retire_res
                    {
                        return Err(err);
                    }
                    return Err(TransportError::Framing {
                        stage: TransportStage::Read,
                        kind: FramingFailureKind::OwnerThreadPanicked,
                        win32_code: None,
                        certainty: DeliveryCertainty::MayHaveExecuted,
                    });
                }
            }
        };

        if let Err(ref err) = result
            && err.invalidates_connection()
        {
            let _ = self.retire_with_timeout(self.config.cleanup_timeout);
        }
        result
    }

    pub(crate) fn shutdown(mut self) -> Result<(), TransportError> {
        let res = self.retire_with_timeout(self.config.cleanup_timeout);
        if res.is_ok()
            && self.retired_settled
            && let Some(jh) = self.join_handle.take()
        {
            let _ = jh.join();
        }
        res
    }

    fn signal_retire_nonblocking(&mut self) {
        if !self.retire_signaled {
            self.retire_signaled = true;
            self.cancel_token.cancel();
            self.coordinator.begin_retire(self.gen_id);
            if let Some(tx) = self.cmd_tx.take() {
                let _ = tx.try_send(OwnerCommand::Shutdown);
            }
        }
    }

    fn retire_with_timeout(&mut self, cleanup_timeout: Duration) -> Result<(), TransportError> {
        if self.retired_settled {
            return Ok(());
        }
        self.signal_retire_nonblocking();
        let deadline = checked_deadline(Instant::now(), cleanup_timeout, TransportStage::Cleanup)
            .unwrap_or_else(|_| Instant::now());
        self.coordinator.wait_until_retired(self.gen_id, deadline)?;
        self.retired_settled = true;
        Ok(())
    }

    async fn retire_async(&mut self) -> Result<(), TransportError> {
        if self.retired_settled {
            return Ok(());
        }
        self.signal_retire_nonblocking();
        let deadline = checked_deadline(
            Instant::now(),
            self.config.cleanup_timeout,
            TransportStage::Cleanup,
        )
        .unwrap_or_else(|_| Instant::now());
        self.coordinator
            .wait_until_retired_async(self.gen_id, deadline)
            .await?;
        self.retired_settled = true;
        Ok(())
    }
}

impl Drop for PipeConnection {
    fn drop(&mut self) {
        self.signal_retire_nonblocking();
        // Last-handle drop signals owner non-blockingly per CONNECTION_LIFECYCLE.md;
        // `JoinHandle` detaches safely while owner thread preserves all native
        // resources until kernel completion and clears `retiring_gen` via
        // `OwnerSettlementTicket`.
    }
}

/// Asynchronous handle over M3's dedicated native owner thread without
/// blocking Tokio executor threads on synchronous `recv`, `Condvar`, or joins.
pub(crate) struct AsyncPipeConnection {
    inner: PipeConnection,
}

impl AsyncPipeConnection {
    pub(crate) async fn connect_default_with_deadline(
        config: TransportConfig,
        coordinator: &Arc<RetirementCoordinator>,
        connect_deadline: Instant,
        cancel_watch: Option<&watch::Receiver<bool>>,
        on_control: impl FnOnce(ActivePipeControl) -> bool,
    ) -> Result<Self, TransportError> {
        Self::connect_internal_async(
            DEFAULT_PIPE_NAME,
            config,
            coordinator,
            connect_deadline,
            cancel_watch,
            TestOwnerHooks::default(),
            on_control,
        )
        .await
    }

    #[cfg(test)]
    #[allow(clippy::too_many_arguments)]
    pub(crate) async fn connect_for_test_async(
        pipe_name: &str,
        config: TransportConfig,
        coordinator: &Arc<RetirementCoordinator>,
        connect_deadline: Instant,
        cancel_watch: Option<&watch::Receiver<bool>>,
        hooks: TestOwnerHooks,
        on_control: impl FnOnce(ActivePipeControl) -> bool,
    ) -> Result<Self, TransportError> {
        Self::connect_internal_async(
            pipe_name,
            config,
            coordinator,
            connect_deadline,
            cancel_watch,
            hooks,
            on_control,
        )
        .await
    }

    #[allow(clippy::too_many_arguments)]
    async fn connect_internal_async(
        pipe_name: &str,
        config: TransportConfig,
        coordinator: &Arc<RetirementCoordinator>,
        connect_deadline: Instant,
        cancel_watch: Option<&watch::Receiver<bool>>,
        hooks: TestOwnerHooks,
        on_control: impl FnOnce(ActivePipeControl) -> bool,
    ) -> Result<Self, TransportError> {
        let config = config.validate()?;
        let wide_name = WidePipeName::from_str(pipe_name).map_err(|err| {
            TransportError::InvalidInput(match err {
                WidePipeNameError::Empty => InputError::InvalidArgument {
                    kind: InputArgumentKind::EmptyValue,
                    command: "connect",
                    parameter: "pipe_name",
                },
                WidePipeNameError::EmbeddedNul | WidePipeNameError::MissingNulTerminator => {
                    InputError::UnsupportedRepresentation {
                        kind: UnsupportedInputKind::EmbeddedNul,
                        command: "connect",
                        parameter: "pipe_name",
                    }
                }
            })
        })?;

        if cancel_watch.is_some_and(|w| *w.borrow()) {
            return Err(TransportError::Cancelled {
                stage: TransportStage::Connect,
                certainty: DeliveryCertainty::NotSent,
            });
        }
        if Instant::now() >= connect_deadline {
            return Err(TransportError::DeadlineExceeded {
                stage: TransportStage::Connect,
                certainty: DeliveryCertainty::NotSent,
            });
        }

        // Initialize Tokio's required timer before taking a generation or
        // creating its cancellation event and owner thread.
        let mut startup_timer = core::pin::pin!(tokio::time::sleep_until(
            tokio::time::Instant::from_std(connect_deadline),
        ));
        let reservation = coordinator
            .reserve_generation_async(connect_deadline, cancel_watch)
            .await?;
        let gen_id = reservation.gen_id();

        let cancel_token =
            GenerationCancelToken::new(gen_id).map_err(|gle| TransportError::Io {
                stage: TransportStage::PipeSetup,
                win32_code: Some(gle),
                certainty: DeliveryCertainty::NotSent,
            })?;

        let (startup_tx, startup_rx) = oneshot::channel::<Result<(), TransportError>>();
        let (cmd_tx, cmd_rx) = mpsc::sync_channel::<OwnerCommand>(2);

        // Publish cancellation hook atomically BEFORE spawning native owner thread.
        let control = ActivePipeControl {
            coordinator: Arc::clone(coordinator),
            gen_id,
            cancel_token: Arc::downgrade(&cancel_token),
            cmd_tx: cmd_tx.clone(),
        };
        if !on_control(control) {
            return Err(TransportError::Cancelled {
                stage: TransportStage::Connect,
                certainty: DeliveryCertainty::NotSent,
            });
        }

        let owner_cancel = cancel_token.clone();
        let spawn_result = std::thread::Builder::new()
            .name(format!("sp-pipe-owner-{gen_id}"))
            .spawn(move || {
                owner_thread_entry(
                    reservation,
                    wide_name,
                    config,
                    owner_cancel,
                    connect_deadline,
                    ReplyChannel::Async(startup_tx),
                    cmd_rx,
                    hooks,
                );
            });

        let join_handle = match spawn_result {
            Ok(h) => h,
            Err(_) => {
                return Err(TransportError::Framing {
                    stage: TransportStage::Coordination,
                    kind: FramingFailureKind::ThreadSpawnFailed,
                    win32_code: None,
                    certainty: DeliveryCertainty::NotSent,
                });
            }
        };

        // Construct `PipeConnection` immediately so dropping this future at any
        // `.await` triggers non-blocking native cancel + retirement.
        let conn = Self {
            inner: PipeConnection {
                coordinator: Arc::clone(coordinator),
                gen_id,
                cancel_token,
                cmd_tx: Some(cmd_tx),
                join_handle: Some(join_handle),
                config,
                retire_signaled: false,
                retired_settled: false,
            },
        };

        let mut startup_rx = startup_rx;
        let outcome = await_oneshot_bounded(
            &mut startup_rx,
            startup_timer.as_mut(),
            connect_deadline,
            cancel_watch,
        )
        .await;
        // Returning an error drops conn and signals native retirement. The
        // coordinator keeps the generation fenced while its owner settles.
        match outcome {
            AwaitOutcome::Value(Err(err)) => Err(err),
            AwaitOutcome::Value(Ok(()))
                if cancel_watch.is_some_and(|w| *w.borrow())
                    || conn.inner.cancel_token.is_canceled() =>
            {
                Err(TransportError::Cancelled {
                    stage: TransportStage::Connect,
                    certainty: DeliveryCertainty::NotSent,
                })
            }
            AwaitOutcome::Value(Ok(())) if Instant::now() < connect_deadline => Ok(conn),
            AwaitOutcome::Value(Ok(())) | AwaitOutcome::TimedOut => {
                if let Some(code) = conn.inner.cancel_token.open_busy_code() {
                    return Err(TransportError::Unavailable {
                        stage: TransportStage::Connect,
                        kind: AvailabilityKind::Busy,
                        win32_code: Some(code),
                        certainty: DeliveryCertainty::NotSent,
                    });
                }
                Err(TransportError::DeadlineExceeded {
                    stage: TransportStage::Connect,
                    certainty: DeliveryCertainty::NotSent,
                })
            }
            AwaitOutcome::Cancelled => Err(TransportError::Cancelled {
                stage: TransportStage::Connect,
                certainty: DeliveryCertainty::NotSent,
            }),
            AwaitOutcome::Disconnected => Err(TransportError::Framing {
                stage: TransportStage::Connect,
                kind: FramingFailureKind::HandshakeDisconnected,
                win32_code: None,
                certainty: DeliveryCertainty::NotSent,
            }),
        }
    }

    #[cfg(test)]
    #[allow(dead_code)]
    pub(crate) fn active_control(&self) -> Option<ActivePipeControl> {
        self.inner.cmd_tx.as_ref().map(|tx| ActivePipeControl {
            coordinator: Arc::clone(&self.inner.coordinator),
            gen_id: self.inner.gen_id,
            cancel_token: Arc::downgrade(&self.inner.cancel_token),
            cmd_tx: tx.clone(),
        })
    }

    pub(crate) async fn exchange_encoded_with_deadline(
        &mut self,
        command_id: crate::protocol::command::CommandId,
        request_bytes: Vec<u8>,
        deadline: Instant,
        cancel_watch: Option<&watch::Receiver<bool>>,
        submission: Arc<RequestSlot>,
    ) -> Result<ExchangeResult, TransportError> {
        if self.inner.retire_signaled || self.inner.retired_settled {
            return Err(TransportError::Unavailable {
                stage: TransportStage::Write,
                kind: AvailabilityKind::ServerClosed,
                win32_code: None,
                certainty: DeliveryCertainty::NotSent,
            });
        }
        if cancel_watch.is_some_and(|w| *w.borrow()) || self.inner.cancel_token.is_canceled() {
            self.inner.signal_retire_nonblocking();
            self.inner
                .coordinator
                .check_poisoned(TransportStage::Write, DeliveryCertainty::NotSent)?;
            return Err(TransportError::Cancelled {
                stage: TransportStage::Write,
                certainty: DeliveryCertainty::NotSent,
            });
        }
        if Instant::now() >= deadline {
            self.inner.signal_retire_nonblocking();
            self.inner
                .coordinator
                .check_poisoned(TransportStage::Write, DeliveryCertainty::NotSent)?;
            return Err(TransportError::DeadlineExceeded {
                stage: TransportStage::Write,
                certainty: DeliveryCertainty::NotSent,
            });
        }

        let Some(cmd_tx) = &self.inner.cmd_tx else {
            return Err(TransportError::Unavailable {
                stage: TransportStage::Write,
                kind: AvailabilityKind::ServerClosed,
                win32_code: None,
                certainty: DeliveryCertainty::NotSent,
            });
        };

        let (reply_tx, mut reply_rx) = oneshot::channel::<Result<ExchangeResult, TransportError>>();
        match cmd_tx.try_send(OwnerCommand::Exchange {
            command_id,
            request_bytes,
            deadline,
            reply: ReplyChannel::Async(reply_tx),
            submission: Some(Arc::clone(&submission)),
        }) {
            Ok(()) => {}
            Err(TrySendError::Disconnected(_)) => {
                self.inner.signal_retire_nonblocking();
                self.inner
                    .coordinator
                    .check_poisoned(TransportStage::Write, DeliveryCertainty::NotSent)?;
                return Err(TransportError::Framing {
                    stage: TransportStage::Write,
                    kind: FramingFailureKind::OwnerThreadPanicked,
                    win32_code: None,
                    certainty: DeliveryCertainty::NotSent,
                });
            }
            Err(TrySendError::Full(_)) => {
                self.inner.signal_retire_nonblocking();
                return Err(TransportError::Framing {
                    stage: TransportStage::Write,
                    kind: FramingFailureKind::ActiveGenerationBusy,
                    win32_code: None,
                    certainty: DeliveryCertainty::NotSent,
                });
            }
        }

        // Await owner completion up to `deadline` (no grace extension for `Ok`).
        // Retirement settlement (`retire_async`) is delegated to the session
        // worker's `PhaseState::Retiring` so invalidating failures settle callers
        // immediately without double `cleanup_timeout` waits or error masking.
        let outcome = await_oneshot_bounded_mut(&mut reply_rx, deadline, cancel_watch).await;
        match outcome {
            AwaitOutcome::Value(Ok(res)) => {
                if Instant::now() >= deadline {
                    self.inner.signal_retire_nonblocking();
                    return Err(TransportError::DeadlineExceeded {
                        stage: TransportStage::Read,
                        certainty: DeliveryCertainty::MayHaveExecuted,
                    });
                }
                Ok(res)
            }
            AwaitOutcome::Value(Err(err)) => {
                if err.invalidates_connection() {
                    self.inner.signal_retire_nonblocking();
                }
                Err(err)
            }
            AwaitOutcome::Disconnected => {
                self.inner.signal_retire_nonblocking();
                let certainty = submission.interruption_certainty();
                self.inner
                    .coordinator
                    .check_poisoned(TransportStage::Read, certainty)?;
                Err(TransportError::Framing {
                    stage: TransportStage::Read,
                    kind: FramingFailureKind::OwnerThreadPanicked,
                    win32_code: None,
                    certainty,
                })
            }
            AwaitOutcome::Cancelled | AwaitOutcome::TimedOut => {
                let timed_out = matches!(outcome, AwaitOutcome::TimedOut);
                self.inner.cancel_token.cancel();
                self.inner.signal_retire_nonblocking();
                // Allow brief internal delivery grace STRICTLY to observe an owner-side
                // proven pre-write `NotSent` error; never return `Ok` after abort/expiry.
                // A delayed poll cannot start a new delivery window after
                // the request deadline. Early cancellation can shorten it.
                let grace_start = Instant::now().min(deadline);
                let grace_deadline = grace_start
                    .checked_add(DEFAULT_CHANNEL_DELIVERY_GRACE)
                    .unwrap_or(grace_start);
                let late_owner =
                    await_oneshot_bounded_mut(&mut reply_rx, grace_deadline, None).await;
                if let AwaitOutcome::Value(Err(owner_err)) = late_owner
                    && owner_err.delivery_certainty() == DeliveryCertainty::NotSent
                {
                    // Our own deadline cancellation can be the reason the
                    // owner stopped. Keep its stronger proof of non-delivery.
                    if timed_out && let TransportError::Cancelled { stage, certainty } = owner_err {
                        return Err(TransportError::DeadlineExceeded { stage, certainty });
                    }
                    return Err(owner_err);
                }
                let certainty = submission.interruption_certainty();
                self.inner
                    .coordinator
                    .check_poisoned(TransportStage::Read, certainty)?;
                Err(if timed_out {
                    TransportError::DeadlineExceeded {
                        stage: TransportStage::Read,
                        certainty,
                    }
                } else {
                    TransportError::Cancelled {
                        stage: TransportStage::Read,
                        certainty,
                    }
                })
            }
        }
    }

    pub(crate) async fn retire_async(mut self) -> Result<(), TransportError> {
        self.inner.retire_async().await
    }
}

enum AwaitOutcome<T> {
    Value(T),
    Disconnected,
    Cancelled,
    TimedOut,
}

async fn await_oneshot_bounded_mut<T>(
    rx: &mut oneshot::Receiver<T>,
    deadline: Instant,
    cancel_watch: Option<&watch::Receiver<bool>>,
) -> AwaitOutcome<T> {
    let sleep = core::pin::pin!(tokio::time::sleep_until(tokio::time::Instant::from_std(
        deadline
    )));
    await_oneshot_bounded(rx, sleep, deadline, cancel_watch).await
}

async fn await_oneshot_bounded<T>(
    rx: &mut oneshot::Receiver<T>,
    mut sleep: Pin<&mut tokio::time::Sleep>,
    deadline: Instant,
    cancel_watch: Option<&watch::Receiver<bool>>,
) -> AwaitOutcome<T> {
    let mut rx_pin = Pin::new(rx);
    let mut cancel_rx = cancel_watch.cloned();
    let mut cancel_fut = cancel_rx.as_mut().map(|w| Box::pin(w.wait_for(|v| *v)));

    poll_fn(|cx| {
        if let Poll::Ready(res) = rx_pin.as_mut().poll(cx) {
            return Poll::Ready(match res {
                Ok(v) => AwaitOutcome::Value(v),
                Err(_) => AwaitOutcome::Disconnected,
            });
        }
        if let Some(ref mut cf) = cancel_fut
            && let Poll::Ready(Ok(_)) = cf.as_mut().poll(cx)
        {
            return Poll::Ready(AwaitOutcome::Cancelled);
        }
        if Instant::now() >= deadline {
            return Poll::Ready(AwaitOutcome::TimedOut);
        }
        if sleep.as_mut().poll(cx).is_ready() {
            cx.waker().wake_by_ref();
        }
        Poll::Pending
    })
    .await
}

struct OwnerLifecycle {
    session: Option<NativeIoSession>,
    ticket: Option<OwnerSettlementTicket>,
}

impl OwnerLifecycle {
    fn new(ticket: OwnerSettlementTicket) -> Self {
        Self {
            session: None,
            ticket: Some(ticket),
        }
    }

    fn attach_session(&mut self, session: NativeIoSession) {
        self.session = Some(session);
    }
}

impl Drop for OwnerLifecycle {
    fn drop(&mut self) {
        let settled_cleanly = match self.session.take() {
            Some(sess) => sess.settle_and_dispose(),
            None => true,
        };
        if let Some(ticket) = self.ticket.take() {
            ticket.finish(settled_cleanly);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn owner_thread_entry(
    reservation: PreSpawnReservation,
    wide_name: WidePipeName,
    config: TransportConfig,
    owner_cancel: Arc<GenerationCancelToken>,
    connect_deadline: Instant,
    startup_tx: ReplyChannel<Result<(), TransportError>>,
    cmd_rx: mpsc::Receiver<OwnerCommand>,
    hooks: TestOwnerHooks,
) {
    // Line 1 of spawned thread: transfer generation settlement ownership strictly to owner!
    let ticket = reservation.enter_owner_thread();
    let mut lifecycle = OwnerLifecycle::new(ticket);
    // Drop the owner's token before publishing settlement through lifecycle.
    let cancel_token = owner_cancel;

    #[cfg(test)]
    if hooks.force_fail_handshake {
        drop(startup_tx);
        return;
    }

    let (pipe, pipe_info) = match connect_and_configure_pipe(
        &wide_name,
        config,
        &cancel_token,
        connect_deadline,
        &hooks,
    ) {
        Ok(pair) => pair,
        Err(err) => {
            let _ = startup_tx.send(Err(err));
            return;
        }
    };

    let io_event = match ManualResetEvent::new_unsignaled() {
        Ok(ev) => ev,
        Err(gle) => {
            drop(pipe);
            let _ = startup_tx.send(Err(TransportError::Io {
                stage: TransportStage::PipeSetup,
                win32_code: Some(gle),
                certainty: DeliveryCertainty::NotSent,
            }));
            return;
        }
    };

    #[cfg(test)]
    let write_counter = hooks.write_call_counter.clone();
    #[cfg(test)]
    let session_res = NativeIoSession::try_new(
        pipe,
        io_event,
        cancel_token.ctrl_event_arc(),
        config.read_chunk_bytes,
        write_counter,
    );
    #[cfg(not(test))]
    let session_res = NativeIoSession::try_new(
        pipe,
        io_event,
        cancel_token.ctrl_event_arc(),
        config.read_chunk_bytes,
    );
    #[cfg(test)]
    let mut session = match session_res {
        Ok(sess) => sess,
        Err(()) => {
            let _ = startup_tx.send(Err(TransportError::Framing {
                stage: TransportStage::PipeSetup,
                kind: FramingFailureKind::AllocationFailed,
                win32_code: None,
                certainty: DeliveryCertainty::NotSent,
            }));
            return;
        }
    };
    #[cfg(not(test))]
    let session = match session_res {
        Ok(sess) => sess,
        Err(()) => {
            let _ = startup_tx.send(Err(TransportError::Framing {
                stage: TransportStage::PipeSetup,
                kind: FramingFailureKind::AllocationFailed,
                win32_code: None,
                certainty: DeliveryCertainty::NotSent,
            }));
            return;
        }
    };
    #[cfg(test)]
    {
        session.set_test_force_uncertain_settlement(hooks.force_uncertain_settlement);
        session.set_test_force_wait_failed(hooks.force_wait_failed);
        session.test_write_prepare_error = hooks.write_prepare_error;
        let write_hook = hooks.on_after_prepare_before_write.clone().map(|h| {
            let tok = cancel_token.clone();
            Arc::new(move || h(&tok)) as Arc<dyn Fn() + Send + Sync>
        });
        let read_hook = hooks.on_after_prepare_before_read.clone().map(|h| {
            let tok = cancel_token.clone();
            Arc::new(move || h(&tok)) as Arc<dyn Fn() + Send + Sync>
        });
        session.set_test_post_prepare_hooks(write_hook, read_hook);
    }

    lifecycle.attach_session(session);

    #[cfg(test)]
    if let Some((tx, rx)) = &hooks.on_after_session_attached_before_startup_reply {
        let _ = tx.send(());
        if let Ok(release) = rx.lock() {
            let _ = release.recv_timeout(Duration::from_secs(5));
        }
    }

    if startup_tx.send(Ok(())).is_err() {
        // Caller dropped startup receiver early; `lifecycle` still drains/retires safely on drop.
        return;
    }

    while let Ok(cmd) = cmd_rx.recv() {
        match cmd {
            OwnerCommand::Shutdown => break,
            OwnerCommand::Exchange {
                command_id,
                request_bytes,
                deadline,
                reply,
                submission,
            } => {
                let res = {
                    let sess = lifecycle.session.as_mut().expect("attached session");
                    run_single_exchange(
                        sess,
                        &pipe_info,
                        &config,
                        &cancel_token,
                        command_id,
                        request_bytes,
                        deadline,
                        &hooks,
                        submission.as_deref(),
                    )
                };
                let invalidate = match &res {
                    Ok(_) => false,
                    Err(e) => e.invalidates_connection(),
                };
                if reply.send(res).is_err() || invalidate || cancel_token.is_canceled() {
                    break;
                }
            }
        }
    }
}

fn connect_and_configure_pipe(
    wide_name: &WidePipeName,
    config: TransportConfig,
    cancel_token: &GenerationCancelToken,
    connect_deadline: Instant,
    _hooks: &TestOwnerHooks,
) -> Result<(PipeHandle, PipeObservedInfo), TransportError> {
    let mut backoff_ms: u32 = 10;
    let mut last_busy_gle: Option<u32> = None;

    let pipe = loop {
        if cancel_token.is_canceled() || cancel_token.ctrl_event_signaled().unwrap_or(false) {
            return Err(TransportError::Cancelled {
                stage: TransportStage::Connect,
                certainty: DeliveryCertainty::NotSent,
            });
        }
        let Some(rem_ms) = deadline_to_win32_ms(Instant::now(), connect_deadline) else {
            return Err(if let Some(gle) = last_busy_gle {
                TransportError::Unavailable {
                    stage: TransportStage::Connect,
                    kind: AvailabilityKind::Busy,
                    win32_code: Some(gle),
                    certainty: DeliveryCertainty::NotSent,
                }
            } else {
                TransportError::DeadlineExceeded {
                    stage: TransportStage::Connect,
                    certainty: DeliveryCertainty::NotSent,
                }
            });
        };

        let opened = PipeHandle::open(wide_name, config.qos);
        cancel_token.record_open_busy(match &opened {
            Err(OpenPipeError::Busy(code)) => Some(*code),
            _ => None,
        });
        match opened {
            Ok(p) => break p,
            Err(OpenPipeError::Absent(gle)) => {
                return Err(TransportError::Unavailable {
                    stage: TransportStage::Connect,
                    kind: AvailabilityKind::Absent,
                    win32_code: Some(gle),
                    certainty: DeliveryCertainty::NotSent,
                });
            }
            Err(OpenPipeError::AccessDenied(gle)) => {
                return Err(TransportError::Unavailable {
                    stage: TransportStage::Connect,
                    kind: AvailabilityKind::AccessDenied,
                    win32_code: Some(gle),
                    certainty: DeliveryCertainty::NotSent,
                });
            }
            Err(OpenPipeError::Other(gle)) => {
                return Err(TransportError::Io {
                    stage: TransportStage::Connect,
                    win32_code: Some(gle),
                    certainty: DeliveryCertainty::NotSent,
                });
            }
            Err(OpenPipeError::Busy(busy_gle)) => {
                last_busy_gle = Some(busy_gle);
                #[cfg(test)]
                if let Some(hook) = &_hooks.on_busy_open {
                    hook(cancel_token);
                }
                let wait_slice = rem_ms.clamp(1, 50);
                match wait_named_pipe(wide_name, wait_slice) {
                    Ok(()) => {
                        // Recheck cancel/deadline immediately upon waking
                        if cancel_token.is_canceled() {
                            return Err(TransportError::Cancelled {
                                stage: TransportStage::Connect,
                                certainty: DeliveryCertainty::NotSent,
                            });
                        }
                        if Instant::now() >= connect_deadline {
                            return Err(TransportError::Unavailable {
                                stage: TransportStage::Connect,
                                kind: AvailabilityKind::Busy,
                                win32_code: Some(busy_gle),
                                certainty: DeliveryCertainty::NotSent,
                            });
                        }
                        continue;
                    }
                    Err(wait_gle) => {
                        // The pipe can disappear (or lose its last instance) after the
                        // preceding `CreateFileW` reported `ERROR_PIPE_BUSY`. Retry
                        // `CreateFileW` to classify the current state instead of letting
                        // a stale `WaitNamedPipeW` observation override that result.
                        let Some(after_ms) = deadline_to_win32_ms(Instant::now(), connect_deadline)
                        else {
                            return Err(TransportError::Unavailable {
                                stage: TransportStage::Connect,
                                kind: AvailabilityKind::Busy,
                                win32_code: Some(busy_gle),
                                certainty: DeliveryCertainty::NotSent,
                            });
                        };
                        let retry_backoff_ms = if is_file_not_found_error(wait_gle) {
                            1
                        } else {
                            backoff_ms
                        };
                        let sleep_ms = retry_backoff_ms.min(after_ms).max(1);
                        let cancel_ev = cancel_token.ctrl_event_arc();
                        match cancel_ev.wait_bounded(sleep_ms) {
                            WaitOutcome::Signaled => {
                                return Err(TransportError::Cancelled {
                                    stage: TransportStage::Connect,
                                    certainty: DeliveryCertainty::NotSent,
                                });
                            }
                            WaitOutcome::Timeout => {
                                backoff_ms = (backoff_ms.saturating_mul(2)).min(50);
                            }
                            WaitOutcome::Failed(gle) => {
                                return Err(TransportError::Framing {
                                    stage: TransportStage::Connect,
                                    kind: FramingFailureKind::UnexpectedWaitFailure,
                                    win32_code: Some(gle),
                                    certainty: DeliveryCertainty::NotSent,
                                });
                            }
                        }
                        if Instant::now() >= connect_deadline {
                            return Err(TransportError::Unavailable {
                                stage: TransportStage::Connect,
                                kind: AvailabilityKind::Busy,
                                win32_code: Some(busy_gle),
                                certainty: DeliveryCertainty::NotSent,
                            });
                        }
                    }
                }
            }
        }
    };

    // Recheck cancellation and deadline cleanly across PipeSetup
    if cancel_token.is_canceled() || cancel_token.ctrl_event_signaled().unwrap_or(false) {
        return Err(TransportError::Cancelled {
            stage: TransportStage::PipeSetup,
            certainty: DeliveryCertainty::NotSent,
        });
    }
    if Instant::now() >= connect_deadline {
        return Err(TransportError::DeadlineExceeded {
            stage: TransportStage::PipeSetup,
            certainty: DeliveryCertainty::NotSent,
        });
    }

    // Query and verify pipe type == PIPE_TYPE_MESSAGE strictly before submitting writes
    let (pipe_flags, server_out_buffer_size, server_in_buffer_size, max_instances) =
        pipe.query_info().map_err(|gle| TransportError::Io {
            stage: TransportStage::PipeSetup,
            win32_code: Some(gle),
            certainty: DeliveryCertainty::NotSent,
        })?;

    if !is_pipe_type_message(pipe_flags) {
        return Err(TransportError::Unavailable {
            stage: TransportStage::PipeSetup,
            kind: AvailabilityKind::UnsupportedPipeMode,
            win32_code: None,
            certainty: DeliveryCertainty::NotSent,
        });
    }

    if cancel_token.is_canceled() || cancel_token.ctrl_event_signaled().unwrap_or(false) {
        return Err(TransportError::Cancelled {
            stage: TransportStage::PipeSetup,
            certainty: DeliveryCertainty::NotSent,
        });
    }
    if Instant::now() >= connect_deadline {
        return Err(TransportError::DeadlineExceeded {
            stage: TransportStage::PipeSetup,
            certainty: DeliveryCertainty::NotSent,
        });
    }

    let (read_mode_flags, current_instances) =
        pipe.set_message_wait_mode()
            .map_err(|gle| TransportError::Io {
                stage: TransportStage::PipeSetup,
                win32_code: Some(gle),
                certainty: DeliveryCertainty::NotSent,
            })?;

    if !is_pipe_readmode_message(read_mode_flags) {
        return Err(TransportError::Unavailable {
            stage: TransportStage::PipeSetup,
            kind: AvailabilityKind::UnsupportedPipeMode,
            win32_code: None,
            certainty: DeliveryCertainty::NotSent,
        });
    }

    Ok((
        pipe,
        PipeObservedInfo {
            pipe_flags,
            server_out_buffer_size,
            server_in_buffer_size,
            max_instances,
            read_mode_flags,
            current_instances,
            read_chunks: 0,
            qos_used: config.qos,
        },
    ))
}

#[allow(clippy::too_many_arguments)]
fn run_single_exchange(
    session: &mut NativeIoSession,
    base_info: &PipeObservedInfo,
    config: &TransportConfig,
    cancel_token: &GenerationCancelToken,
    command_id: crate::protocol::command::CommandId,
    request_bytes: Vec<u8>,
    deadline: Instant,
    hooks: &TestOwnerHooks,
    submission: Option<&RequestSlot>,
) -> Result<ExchangeResult, TransportError> {
    let request_len = request_bytes.len();
    let _ = hooks;

    // Step 1: Pre-write cancel/deadline + observational PeekNamedPipe
    if cancel_token.is_canceled() || cancel_token.ctrl_event_signaled().unwrap_or(false) {
        return Err(TransportError::Cancelled {
            stage: TransportStage::PreflightPeek,
            certainty: DeliveryCertainty::NotSent,
        });
    }
    if Instant::now() >= deadline {
        return Err(TransportError::DeadlineExceeded {
            stage: TransportStage::PreflightPeek,
            certainty: DeliveryCertainty::NotSent,
        });
    }

    {
        let pipe = session.pipe().expect("live pipe");
        match pipe.peek_available() {
            Ok((total_avail, bytes_left)) if total_avail > 0 || bytes_left > 0 => {
                return Err(TransportError::Framing {
                    stage: TransportStage::PreflightPeek,
                    kind: FramingFailureKind::UnexpectedUnsolicitedMessage,
                    win32_code: None,
                    certainty: DeliveryCertainty::NotSent,
                });
            }
            Ok(_) => {}
            Err(gle) if is_pipe_termination_error(gle) => {
                return Err(TransportError::Unavailable {
                    stage: TransportStage::PreflightPeek,
                    kind: AvailabilityKind::ServerClosed,
                    win32_code: Some(gle),
                    certainty: DeliveryCertainty::NotSent,
                });
            }
            Err(gle) => {
                return Err(TransportError::Io {
                    stage: TransportStage::PreflightPeek,
                    win32_code: Some(gle),
                    certainty: DeliveryCertainty::NotSent,
                });
            }
        }
    }

    // Step 2: Mandatory immediate pre-submission recheck of both cancel and deadline
    if cancel_token.is_canceled() || cancel_token.ctrl_event_signaled().unwrap_or(false) {
        return Err(TransportError::Cancelled {
            stage: TransportStage::Write,
            certainty: DeliveryCertainty::NotSent,
        });
    }
    if Instant::now() >= deadline {
        return Err(TransportError::DeadlineExceeded {
            stage: TransportStage::Write,
            certainty: DeliveryCertainty::NotSent,
        });
    }

    #[cfg(test)]
    if hooks.panic_on_write {
        panic!("intentional owner panic at pre-write checkpoint");
    }

    #[cfg(test)]
    if let Some(hook) = &hooks.on_before_native_submission {
        hook(cancel_token);
    }

    if submission.is_some_and(|slot| !slot.try_enter_native_submission()) {
        return Err(TransportError::Cancelled {
            stage: TransportStage::Write,
            certainty: DeliveryCertainty::NotSent,
        });
    }

    // Step 3: Single native WriteFile submission
    match session.start_write(request_bytes, cancel_token.canceled_flag(), deadline) {
        WriteStep::Complete(n) => {
            if n != request_len {
                return Err(TransportError::Framing {
                    stage: TransportStage::Write,
                    kind: FramingFailureKind::ShortWrite,
                    win32_code: None,
                    certainty: DeliveryCertainty::MayHaveExecuted,
                });
            }
        }
        WriteStep::CancelledBeforeSubmit => {
            return Err(TransportError::Cancelled {
                stage: TransportStage::Write,
                certainty: DeliveryCertainty::NotSent,
            });
        }
        WriteStep::DeadlineBeforeSubmit => {
            return Err(TransportError::DeadlineExceeded {
                stage: TransportStage::Write,
                certainty: DeliveryCertainty::NotSent,
            });
        }
        WriteStep::RequestLengthInvalid => {
            return Err(TransportError::Framing {
                stage: TransportStage::Write,
                kind: FramingFailureKind::InvalidByteCount,
                win32_code: None,
                certainty: DeliveryCertainty::NotSent,
            });
        }
        WriteStep::InvalidByteCount => {
            return Err(TransportError::Framing {
                stage: TransportStage::Write,
                kind: FramingFailureKind::InvalidByteCount,
                win32_code: None,
                certainty: DeliveryCertainty::MayHaveExecuted,
            });
        }
        WriteStep::Aborted => {
            return Err(TransportError::Cancelled {
                stage: TransportStage::Write,
                certainty: DeliveryCertainty::MayHaveExecuted,
            });
        }
        WriteStep::Uncertain(gle) => {
            return Err(TransportError::Framing {
                stage: TransportStage::Write,
                kind: FramingFailureKind::CompletionUncertain,
                win32_code: (gle != 0).then_some(gle),
                certainty: DeliveryCertainty::MayHaveExecuted,
            });
        }
        WriteStep::BrokenOrDisconnected(gle) => {
            return Err(TransportError::Io {
                stage: TransportStage::Write,
                win32_code: Some(gle),
                certainty: DeliveryCertainty::MayHaveExecuted,
            });
        }
        WriteStep::PreparationFailed(gle) => {
            return Err(TransportError::Io {
                stage: TransportStage::Write,
                win32_code: Some(gle),
                certainty: DeliveryCertainty::NotSent,
            });
        }
        WriteStep::Failed(gle) => {
            return Err(TransportError::Io {
                stage: TransportStage::Write,
                win32_code: Some(gle),
                certainty: DeliveryCertainty::MayHaveExecuted,
            });
        }
        WriteStep::Pending => loop {
            let Some(rem_ms) = deadline_to_win32_ms(Instant::now(), deadline) else {
                let outcome = session.cancel_and_drain(request_len);
                session.release_active_write_after_settlement();
                return match outcome {
                    OverlappedCompletion::Uncertain(gle) => Err(TransportError::Framing {
                        stage: TransportStage::Write,
                        kind: FramingFailureKind::CompletionUncertain,
                        win32_code: Some(gle),
                        certainty: DeliveryCertainty::MayHaveExecuted,
                    }),
                    _ => Err(TransportError::DeadlineExceeded {
                        stage: TransportStage::Write,
                        certainty: DeliveryCertainty::MayHaveExecuted,
                    }),
                };
            };

            match session.wait_io_or_cancel(rem_ms) {
                DualWaitOutcome::IoReady => {
                    match session.query_nonblocking_completion(request_len) {
                        OverlappedCompletion::StillPending => continue,
                        OverlappedCompletion::Complete(n) => {
                            session.release_active_write_after_settlement();
                            if n != request_len {
                                return Err(TransportError::Framing {
                                    stage: TransportStage::Write,
                                    kind: FramingFailureKind::ShortWrite,
                                    win32_code: None,
                                    certainty: DeliveryCertainty::MayHaveExecuted,
                                });
                            }
                            break;
                        }
                        OverlappedCompletion::InvalidByteCount => {
                            session.release_active_write_after_settlement();
                            return Err(TransportError::Framing {
                                stage: TransportStage::Write,
                                kind: FramingFailureKind::InvalidByteCount,
                                win32_code: None,
                                certainty: DeliveryCertainty::MayHaveExecuted,
                            });
                        }
                        OverlappedCompletion::Aborted => {
                            session.release_active_write_after_settlement();
                            return Err(TransportError::Cancelled {
                                stage: TransportStage::Write,
                                certainty: DeliveryCertainty::MayHaveExecuted,
                            });
                        }
                        OverlappedCompletion::BrokenOrDisconnected(gle) => {
                            session.release_active_write_after_settlement();
                            return Err(TransportError::Io {
                                stage: TransportStage::Write,
                                win32_code: Some(gle),
                                certainty: DeliveryCertainty::MayHaveExecuted,
                            });
                        }
                        OverlappedCompletion::MoreData(_) | OverlappedCompletion::Uncertain(0) => {
                            return Err(TransportError::Framing {
                                stage: TransportStage::Write,
                                kind: FramingFailureKind::CompletionUncertain,
                                win32_code: None,
                                certainty: DeliveryCertainty::MayHaveExecuted,
                            });
                        }
                        OverlappedCompletion::Uncertain(gle) => {
                            return Err(TransportError::Framing {
                                stage: TransportStage::Write,
                                kind: FramingFailureKind::CompletionUncertain,
                                win32_code: Some(gle),
                                certainty: DeliveryCertainty::MayHaveExecuted,
                            });
                        }
                    }
                }
                DualWaitOutcome::Cancelled => {
                    let outcome = session.cancel_and_drain(request_len);
                    session.release_active_write_after_settlement();
                    return match outcome {
                        OverlappedCompletion::Uncertain(gle) => Err(TransportError::Framing {
                            stage: TransportStage::Write,
                            kind: FramingFailureKind::CompletionUncertain,
                            win32_code: Some(gle),
                            certainty: DeliveryCertainty::MayHaveExecuted,
                        }),
                        _ => Err(TransportError::Cancelled {
                            stage: TransportStage::Write,
                            certainty: DeliveryCertainty::MayHaveExecuted,
                        }),
                    };
                }
                DualWaitOutcome::Timeout => {
                    let outcome = session.cancel_and_drain(request_len);
                    session.release_active_write_after_settlement();
                    return match outcome {
                        OverlappedCompletion::Uncertain(gle) => Err(TransportError::Framing {
                            stage: TransportStage::Write,
                            kind: FramingFailureKind::CompletionUncertain,
                            win32_code: Some(gle),
                            certainty: DeliveryCertainty::MayHaveExecuted,
                        }),
                        _ => Err(TransportError::DeadlineExceeded {
                            stage: TransportStage::Write,
                            certainty: DeliveryCertainty::MayHaveExecuted,
                        }),
                    };
                }
                DualWaitOutcome::Failed(gle) => {
                    let drain = session.cancel_and_drain(request_len);
                    session.release_active_write_after_settlement();
                    if let OverlappedCompletion::Uncertain(u_gle) = drain {
                        return Err(TransportError::Framing {
                            stage: TransportStage::Write,
                            kind: FramingFailureKind::CompletionUncertain,
                            win32_code: (u_gle != 0).then_some(u_gle),
                            certainty: DeliveryCertainty::MayHaveExecuted,
                        });
                    }
                    return Err(TransportError::Framing {
                        stage: TransportStage::Write,
                        kind: FramingFailureKind::UnexpectedWaitFailure,
                        win32_code: Some(gle),
                        certainty: DeliveryCertainty::MayHaveExecuted,
                    });
                }
            }
        },
    }

    // Step 4: Message-mode read loop bounded strictly by `max_response_bytes`,
    // `max_response_capacity_bytes`, and monotonic deadline.
    let dma_len = session.read_dma_len();
    let mut accum = ResponseAccumulator::new(
        config.limits.max_response_bytes,
        config.max_response_capacity_bytes,
        dma_len,
    );
    let mut read_chunks = 0usize;

    loop {
        if cancel_token.is_canceled() || cancel_token.ctrl_event_signaled().unwrap_or(false) {
            return Err(TransportError::Cancelled {
                stage: TransportStage::Read,
                certainty: DeliveryCertainty::MayHaveExecuted,
            });
        }
        if Instant::now() >= deadline {
            return Err(TransportError::DeadlineExceeded {
                stage: TransportStage::Read,
                certainty: DeliveryCertainty::MayHaveExecuted,
            });
        }

        let chunk_outcome = match session.start_read(cancel_token.canceled_flag(), deadline) {
            ReadStep::Complete(n) => (n, true),
            ReadStep::MoreData(n) => (n, false),
            ReadStep::CancelledBeforeSubmit => {
                accum.release();
                return Err(TransportError::Cancelled {
                    stage: TransportStage::Read,
                    certainty: DeliveryCertainty::MayHaveExecuted,
                });
            }
            ReadStep::DeadlineBeforeSubmit => {
                accum.release();
                return Err(TransportError::DeadlineExceeded {
                    stage: TransportStage::Read,
                    certainty: DeliveryCertainty::MayHaveExecuted,
                });
            }
            ReadStep::BrokenOrDisconnected(gle) => {
                accum.release();
                return Err(broken_pipe_read_error(read_chunks, gle));
            }
            ReadStep::InvalidByteCount => {
                accum.release();
                return Err(TransportError::Framing {
                    stage: TransportStage::Read,
                    kind: FramingFailureKind::InvalidByteCount,
                    win32_code: None,
                    certainty: DeliveryCertainty::MayHaveExecuted,
                });
            }
            ReadStep::Aborted => {
                accum.release();
                return Err(TransportError::Cancelled {
                    stage: TransportStage::Read,
                    certainty: DeliveryCertainty::MayHaveExecuted,
                });
            }
            ReadStep::Uncertain(gle) => {
                accum.release();
                return Err(TransportError::Framing {
                    stage: TransportStage::Read,
                    kind: FramingFailureKind::CompletionUncertain,
                    win32_code: (gle != 0).then_some(gle),
                    certainty: DeliveryCertainty::MayHaveExecuted,
                });
            }
            ReadStep::Failed(gle) => {
                accum.release();
                return Err(TransportError::Io {
                    stage: TransportStage::Read,
                    win32_code: Some(gle),
                    certainty: DeliveryCertainty::MayHaveExecuted,
                });
            }
            ReadStep::Pending => {
                #[cfg(test)]
                if let Some(tx) = &hooks.on_read_pending {
                    // Observing a pending read must never park the I/O owner.
                    let _ = tx.try_send(());
                }
                #[cfg(test)]
                if hooks.panic_when_read_pending {
                    panic!("intentional owner panic while Win32 ReadFile IRP is pending");
                }

                loop {
                    let Some(rem_ms) = deadline_to_win32_ms(Instant::now(), deadline) else {
                        accum.release();
                        return match session.cancel_and_drain(dma_len) {
                            OverlappedCompletion::Uncertain(gle) => Err(TransportError::Framing {
                                stage: TransportStage::Read,
                                kind: FramingFailureKind::CompletionUncertain,
                                win32_code: Some(gle),
                                certainty: DeliveryCertainty::MayHaveExecuted,
                            }),
                            _ => Err(TransportError::DeadlineExceeded {
                                stage: TransportStage::Read,
                                certainty: DeliveryCertainty::MayHaveExecuted,
                            }),
                        };
                    };

                    match session.wait_io_or_cancel(rem_ms) {
                        DualWaitOutcome::IoReady => {
                            match session.query_nonblocking_completion(dma_len) {
                                OverlappedCompletion::StillPending => continue,
                                OverlappedCompletion::Complete(n) => break (n, true),
                                OverlappedCompletion::MoreData(n) => break (n, false),
                                OverlappedCompletion::InvalidByteCount => {
                                    accum.release();
                                    return Err(TransportError::Framing {
                                        stage: TransportStage::Read,
                                        kind: FramingFailureKind::InvalidByteCount,
                                        win32_code: None,
                                        certainty: DeliveryCertainty::MayHaveExecuted,
                                    });
                                }
                                OverlappedCompletion::Aborted => {
                                    accum.release();
                                    return Err(TransportError::Cancelled {
                                        stage: TransportStage::Read,
                                        certainty: DeliveryCertainty::MayHaveExecuted,
                                    });
                                }
                                OverlappedCompletion::BrokenOrDisconnected(gle) => {
                                    accum.release();
                                    return Err(broken_pipe_read_error(read_chunks, gle));
                                }
                                OverlappedCompletion::Uncertain(gle) => {
                                    accum.release();
                                    return Err(TransportError::Framing {
                                        stage: TransportStage::Read,
                                        kind: FramingFailureKind::CompletionUncertain,
                                        win32_code: Some(gle),
                                        certainty: DeliveryCertainty::MayHaveExecuted,
                                    });
                                }
                            }
                        }
                        DualWaitOutcome::Cancelled => {
                            accum.release();
                            #[cfg(test)]
                            if let Some((tx, rx)) = &hooks.on_cancel_before_drain {
                                let _ = tx.send(());
                                if let Ok(guard) = rx.lock() {
                                    let _ = guard.recv_timeout(Duration::from_secs(2));
                                }
                            }
                            return match session.cancel_and_drain(dma_len) {
                                OverlappedCompletion::Uncertain(gle) => {
                                    Err(TransportError::Framing {
                                        stage: TransportStage::Read,
                                        kind: FramingFailureKind::CompletionUncertain,
                                        win32_code: Some(gle),
                                        certainty: DeliveryCertainty::MayHaveExecuted,
                                    })
                                }
                                _ => Err(TransportError::Cancelled {
                                    stage: TransportStage::Read,
                                    certainty: DeliveryCertainty::MayHaveExecuted,
                                }),
                            };
                        }
                        DualWaitOutcome::Timeout => {
                            accum.release();
                            return match session.cancel_and_drain(dma_len) {
                                OverlappedCompletion::Uncertain(gle) => {
                                    Err(TransportError::Framing {
                                        stage: TransportStage::Read,
                                        kind: FramingFailureKind::CompletionUncertain,
                                        win32_code: Some(gle),
                                        certainty: DeliveryCertainty::MayHaveExecuted,
                                    })
                                }
                                _ => Err(TransportError::DeadlineExceeded {
                                    stage: TransportStage::Read,
                                    certainty: DeliveryCertainty::MayHaveExecuted,
                                }),
                            };
                        }
                        DualWaitOutcome::Failed(gle) => {
                            accum.release();
                            let drain = session.cancel_and_drain(dma_len);
                            if let OverlappedCompletion::Uncertain(u_gle) = drain {
                                return Err(TransportError::Framing {
                                    stage: TransportStage::Read,
                                    kind: FramingFailureKind::CompletionUncertain,
                                    win32_code: (u_gle != 0).then_some(u_gle),
                                    certainty: DeliveryCertainty::MayHaveExecuted,
                                });
                            }
                            return Err(TransportError::Framing {
                                stage: TransportStage::Read,
                                kind: FramingFailureKind::UnexpectedWaitFailure,
                                win32_code: Some(gle),
                                certainty: DeliveryCertainty::MayHaveExecuted,
                            });
                        }
                    }
                }
            }
        };

        let (transferred, is_final) = chunk_outcome;
        read_chunks += 1;

        #[cfg(test)]
        if hooks.panic_on_completion_processing {
            panic!("intentional owner panic while processing settled native completion");
        }

        session.read_settled_chunk(transferred, |chunk| accum.push_chunk(chunk))?;

        #[cfg(test)]
        if !is_final && let Some((tx, rx)) = &hooks.on_more_data_chunk {
            let _ = tx.send(transferred);
            if let Ok(guard) = rx.lock() {
                let _ = guard.recv_timeout(Duration::from_secs(2));
            }
        }

        if !is_final {
            // Exact-cap rule: if `accum.logical_len() == max_response_bytes` while Win32
            // still reports `ERROR_MORE_DATA`, fail immediately without issuing another read.
            if accum.logical_len() >= config.limits.max_response_bytes {
                accum.release();
                return Err(TransportError::Framing {
                    stage: TransportStage::Read,
                    kind: FramingFailureKind::ResponseTooLarge,
                    win32_code: None,
                    certainty: DeliveryCertainty::MayHaveExecuted,
                });
            }
            continue;
        }

        // Complete message received cleanly! Recheck cancellation and deadline BEFORE
        // parsing, during parsing across all response shapes, AND at the owner's
        // success-commit boundary after parsing so expired/cancelled exchanges never
        // report `Ok(ExchangeResult)`.
        if cancel_token.is_canceled() || cancel_token.ctrl_event_signaled().unwrap_or(false) {
            accum.release();
            return Err(TransportError::Cancelled {
                stage: TransportStage::Parse,
                certainty: DeliveryCertainty::MayHaveExecuted,
            });
        }
        if Instant::now() >= deadline {
            accum.release();
            return Err(TransportError::DeadlineExceeded {
                stage: TransportStage::Parse,
                certainty: DeliveryCertainty::MayHaveExecuted,
            });
        }

        // cancel() stores the sticky flag before signaling the I/O wake event.
        // Parsing never waits on I/O. Poll the flag at every checkpoint and
        // retain the event checks on both sides of the parser.
        let mut parse_ctrl = FnControl(|| {
            if cancel_token.is_canceled() || Instant::now() >= deadline {
                ControlFlow::Break(())
            } else {
                ControlFlow::Continue(())
            }
        });
        let parsed_res = parse_response_with_control(
            command_id,
            accum.as_slice(),
            &config.limits,
            &mut parse_ctrl,
        );

        let metrics = ExchangeMemoryMetrics {
            request_bytes: request_len,
            logical_response_len: accum.logical_len(),
            requested_response_capacity: accum.requested_capacity(),
            actual_response_capacity: accum.actual_capacity(),
            peak_response_capacity: accum.peak_capacity(),
            read_dma_bytes: dma_len,
        };
        accum.release();

        let mut final_info = *base_info;
        final_info.read_chunks = read_chunks;

        #[cfg(test)]
        if let Some(hook) = &hooks.on_after_parse_before_commit {
            hook(cancel_token);
        }

        return match parsed_res {
            Ok(parsed) => {
                if cancel_token.is_canceled() || cancel_token.ctrl_event_signaled().unwrap_or(false)
                {
                    return Err(TransportError::Cancelled {
                        stage: TransportStage::Parse,
                        certainty: DeliveryCertainty::MayHaveExecuted,
                    });
                }
                if Instant::now() >= deadline {
                    return Err(TransportError::DeadlineExceeded {
                        stage: TransportStage::Parse,
                        certainty: DeliveryCertainty::MayHaveExecuted,
                    });
                }
                Ok(ExchangeResult {
                    command_id,
                    parsed,
                    metrics,
                    pipe_info: final_info,
                })
            }
            Err(error) => {
                if cancel_token.is_canceled() || cancel_token.ctrl_event_signaled().unwrap_or(false)
                {
                    return Err(TransportError::Cancelled {
                        stage: TransportStage::Parse,
                        certainty: DeliveryCertainty::MayHaveExecuted,
                    });
                }
                if matches!(error, crate::error::ProtocolError::DeadlineExceeded { .. })
                    || Instant::now() >= deadline
                {
                    return Err(TransportError::DeadlineExceeded {
                        stage: TransportStage::Parse,
                        certainty: DeliveryCertainty::MayHaveExecuted,
                    });
                }
                // Complete delimited response frame was malformed or application-rejected;
                // distinguish cleanly from lost framing (`IncompleteMessage` / `ResponseTooLarge`).
                let disposition = match &error {
                    crate::error::ProtocolError::ResponseTooLarge { .. } => {
                        FrameDisposition::InvalidateConnection
                    }
                    _ => FrameDisposition::CompleteFrame,
                };
                Err(TransportError::Protocol {
                    error,
                    disposition,
                    certainty: DeliveryCertainty::MayHaveExecuted,
                })
            }
        };
    }
}

const fn with_stage_and_certainty(
    err: TransportError,
    stage: TransportStage,
    certainty: DeliveryCertainty,
) -> TransportError {
    match err {
        TransportError::Framing {
            kind, win32_code, ..
        } => TransportError::Framing {
            stage,
            kind,
            win32_code,
            certainty,
        },
        other => other,
    }
}

fn broken_pipe_read_error(chunks_already_read: usize, gle: u32) -> TransportError {
    if chunks_already_read > 0 || is_broken_pipe_error(gle) {
        TransportError::Framing {
            stage: TransportStage::Read,
            kind: FramingFailureKind::IncompleteMessage,
            win32_code: Some(gle),
            certainty: DeliveryCertainty::MayHaveExecuted,
        }
    } else {
        TransportError::Io {
            stage: TransportStage::Read,
            win32_code: Some(gle),
            certainty: DeliveryCertainty::MayHaveExecuted,
        }
    }
}
