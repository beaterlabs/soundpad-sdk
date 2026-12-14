//! Public asynchronous Soundpad Remote Control client (`Client`).

#![forbid(unsafe_code)]

use core::fmt;
use std::sync::Arc;

use tokio::sync::oneshot;
use tokio::time::Instant;

use crate::capabilities::EstablishedSessionId;
use crate::client::state::{
    ClientShared, ExchangeObservation, ExternalGuard, LifecycleStatus, RequestSlot,
};
use crate::client::worker::WorkerTaskFuture;
use crate::error::{DeliveryCertainty, Error, ErrorKind, ErrorStage, InputError, InputFailureKind};
use crate::model::{ProductVersion, RemoteControlVersion};
use crate::protocol::command::Command;
use crate::protocol::encode::{encode_with_text, preflight_with_text};
use crate::protocol::response::ParsedResponse;
use crate::transport::{AsyncTransportBackend, DefaultTransportBackend};

pub(crate) mod config;
pub(crate) mod state;
pub(crate) mod worker;

mod capabilities;
mod categories;
mod library;
mod playback;
mod recording;
mod selection;
mod status;
mod volume;

#[cfg(test)]
pub(crate) mod tests;

pub use config::ClientConfig;

// Each shutdown caller owns its registration. Keep a bad receiver wake from
// unwinding through the watch broadcast and skipping other waiters.
struct ShutdownWake(std::task::Waker);

impl std::task::Wake for ShutdownWake {
    fn wake(self: Arc<Self>) {
        state::isolate_wake(|| self.0.wake_by_ref());
    }
}

impl Drop for ShutdownWake {
    fn drop(&mut self) {
        // The caller's last reference may be released by the broadcasting
        // worker, even if the wake itself already unwound.
        let waker = std::mem::replace(&mut self.0, std::task::Waker::noop().clone());
        state::isolate_wake(|| drop(waker));
    }
}

enum RequestDeadline {
    Relative(core::time::Duration),
    Absolute(Instant),
}

struct ConnectDropGuard {
    shared: Option<Arc<ClientShared>>,
}

impl Drop for ConnectDropGuard {
    fn drop(&mut self) {
        if let Some(shared) = self.shared.take() {
            let _ = shared.initiate_shutdown(ErrorKind::Cancelled);
        }
    }
}

struct RpcCallGuard<'a> {
    slot: Arc<RequestSlot>,
    shared: &'a ClientShared,
    disarmed: bool,
}

impl RpcCallGuard<'_> {
    fn disarm(&mut self) {
        self.disarmed = true;
    }
}

impl Drop for RpcCallGuard<'_> {
    fn drop(&mut self) {
        if !self.disarmed {
            let (_pre_dispatch, wake_sweep) = self.slot.on_caller_drop();
            if wake_sweep {
                self.shared.work_notify.notify_one();
            }
        }
    }
}

/// Cloneable, thread-safe asynchronous client for Soundpad's Remote Control API.
///
/// Every clone shares the same serialized session worker, bounded FIFO queue,
/// and active pipe generation without lock contention between callers after
/// queue admission.
///
/// # Runtime requirements
/// Constructing a client with [`Client::connect`] or
/// [`Client::connect_with_config`] requires an active Tokio runtime with its
/// timer driver enabled (`#[tokio::main]` or `tokio::runtime::Builder::enable_time` /
/// `enable_all`). Calling `connect` outside an active Tokio runtime returns
/// [`ErrorKind::RuntimeUnavailable`] with [`DeliveryCertainty::NotSent`].
/// Note that [`tokio::runtime::Handle::try_current`] cannot inspect whether
/// the timer driver was enabled on a custom builder; constructing a runtime
/// without `.enable_time()` will panic in Tokio when timers are initialized,
/// including under `panic = "abort"`.
///
/// Async shutdown and background cleanup progress require the owning runtime
/// to remain driven; call [`Client::shutdown`] before tearing down the
/// runtime to observe a bounded cleanup result cleanly. Dropping the final
/// external `Client` handle triggers non-blocking native pipe cancellation
/// immediately without requiring a worker poll.
#[derive(Clone)]
pub struct Client {
    external: Arc<ExternalGuard>,
}

impl Client {
    /// Connects eagerly to the fixed local Soundpad Remote Control named pipe
    /// using [`ClientConfig::default()`].
    ///
    /// Returns [`ErrorKind::UnsupportedPlatform`] (`NotSent`) on non-Windows
    /// platforms and [`ErrorKind::RuntimeUnavailable`] (`NotSent`) when called
    /// outside an active Tokio runtime. Requires the active Tokio runtime to
    /// have `.enable_time()` enabled.
    pub async fn connect() -> Result<Self, Error> {
        Self::connect_with_config(ClientConfig::default()).await
    }

    /// Connects eagerly to the fixed local Soundpad Remote Control named pipe
    /// using a validated [`ClientConfig`].
    ///
    /// Fails fast with [`DeliveryCertainty::NotSent`] if `config` is invalid,
    /// the host platform is not Windows, or no active Tokio runtime is entered.
    pub async fn connect_with_config(config: ClientConfig) -> Result<Self, Error> {
        config.validate()?;
        if !cfg!(windows) {
            return Err(Error::new(
                ErrorKind::UnsupportedPlatform,
                DeliveryCertainty::NotSent,
                ErrorStage::Platform,
                None,
                None,
            ));
        }
        Self::connect_with_backend(config, Arc::new(DefaultTransportBackend::new())).await
    }

    pub(crate) async fn connect_with_backend(
        config: ClientConfig,
        backend: Arc<dyn AsyncTransportBackend>,
    ) -> Result<Self, Error> {
        config.validate()?;
        let handle = tokio::runtime::Handle::try_current().map_err(|_| {
            Error::new(
                ErrorKind::RuntimeUnavailable,
                DeliveryCertainty::NotSent,
                ErrorStage::Platform,
                None,
                None,
            )
        })?;

        // Exercise Tokio's required timer driver before spawning the worker or
        // allowing its connector to acquire native owner resources. Tokio keeps
        // the documented panic when a custom runtime omits `.enable_time()`.
        drop(tokio::time::sleep(core::time::Duration::ZERO));

        let shared = ClientShared::new(config);
        let mut connect_guard = ConnectDropGuard {
            shared: Some(Arc::clone(&shared)),
        };

        let (startup_tx, startup_rx) = oneshot::channel();
        let _worker_handle =
            WorkerTaskFuture::spawn_with_backend(&handle, Arc::clone(&shared), backend, startup_tx);

        match startup_rx.await {
            Ok(Ok(())) => {
                connect_guard.shared = None;
                Ok(Self {
                    external: Arc::new(ExternalGuard { shared }),
                })
            }
            Ok(Err(err)) => {
                connect_guard.shared = None;
                Err(err)
            }
            Err(_) => {
                // Worker dropped before sending startup verdict (runtime teardown / abort).
                connect_guard.shared = None;
                let _ = shared.initiate_shutdown(ErrorKind::RuntimeUnavailable);
                Err(Error::new(
                    ErrorKind::RuntimeUnavailable,
                    DeliveryCertainty::NotSent,
                    ErrorStage::Platform,
                    None,
                    None,
                ))
            }
        }
    }

    #[cfg(test)]
    pub(crate) async fn connect_for_abort_test(
        config: ClientConfig,
        backend: Arc<dyn AsyncTransportBackend>,
    ) -> Result<(Self, tokio::task::JoinHandle<()>, Arc<ClientShared>), Error> {
        config.validate()?;
        let handle = tokio::runtime::Handle::try_current().map_err(|_| {
            Error::new(
                ErrorKind::RuntimeUnavailable,
                DeliveryCertainty::NotSent,
                ErrorStage::Platform,
                None,
                None,
            )
        })?;

        let shared = ClientShared::new(config);
        let mut connect_guard = ConnectDropGuard {
            shared: Some(Arc::clone(&shared)),
        };

        let (startup_tx, startup_rx) = oneshot::channel();
        let worker_handle =
            WorkerTaskFuture::spawn_with_backend(&handle, Arc::clone(&shared), backend, startup_tx);

        match startup_rx.await {
            Ok(Ok(())) => {
                connect_guard.shared = None;
                Ok((
                    Self {
                        external: Arc::new(ExternalGuard {
                            shared: Arc::clone(&shared),
                        }),
                    },
                    worker_handle,
                    shared,
                ))
            }
            Ok(Err(err)) => {
                connect_guard.shared = None;
                Err(err)
            }
            Err(_) => {
                connect_guard.shared = None;
                let _ = shared.initiate_shutdown(ErrorKind::RuntimeUnavailable);
                Err(Error::new(
                    ErrorKind::RuntimeUnavailable,
                    DeliveryCertainty::NotSent,
                    ErrorStage::Platform,
                    None,
                    None,
                ))
            }
        }
    }

    /// Gracefully shuts down the shared client across all clones without
    /// waiting on saturated request queues.
    ///
    /// Idempotent across concurrent or repeated callers: establishes a single
    /// shared initiation instant and `cleanup_timeout` deadline, rejects new
    /// requests and drains queued work with [`ErrorKind::ClientClosed`]
    /// (`NotSent`), cancels any active pipe exchange immediately, and waits
    /// boundedly for worker and native pipe settlement.
    ///
    /// Calling `shutdown()` returns [`DeliveryCertainty::NotSent`] on any
    /// failure because `shutdown()` sends no Soundpad command.
    pub async fn shutdown(&self) -> Result<(), Error> {
        let mut rx = self
            .external
            .shared
            .initiate_shutdown(ErrorKind::ClientClosed);
        if let Some(res) = rx.borrow().clone() {
            return res;
        }
        loop {
            let changed = {
                let mut changed = std::pin::pin!(rx.changed());
                std::future::poll_fn(|cx| {
                    let waker = std::task::Waker::from(Arc::new(ShutdownWake(cx.waker().clone())));
                    changed
                        .as_mut()
                        .poll(&mut std::task::Context::from_waker(&waker))
                })
                .await
            };
            if changed.is_err() {
                return Err(Error::new(
                    ErrorKind::WorkerLost,
                    DeliveryCertainty::NotSent,
                    ErrorStage::Shutdown,
                    None,
                    None,
                ));
            }
            if let Some(res) = rx.borrow().clone() {
                return res;
            }
        }
    }

    /// Checks Remote Control API responsiveness via `IsAlive()` (`RC-41`, min RC `1.0.0`).
    ///
    /// Read-only query. Uses the single monotonic `request_timeout` across
    /// queue admission, lazy reconnect (if previously invalidated), pipe I/O,
    /// and bounded reply validation. Does not automatically retry after dispatch.
    pub async fn ping(&self) -> Result<(), Error> {
        self.execute_ack(Command::IsAlive).await
    }

    /// Queries the running Soundpad product version via `GetVersion()` (`RC-29`, min RC `1.0.0`).
    pub async fn product_version(&self) -> Result<ProductVersion, Error> {
        self.execute(Command::GetVersion, |resp| match resp {
            ParsedResponse::ProductVersion(v) => Ok(v),
            _ => Err(unexpected_shape("GetVersion")),
        })
        .await
    }

    /// Queries the Soundpad Remote Control API version via
    /// `GetRemoteControlVersion()` (`RC-30`, min RC `1.0.0`).
    pub async fn remote_control_version(&self) -> Result<RemoteControlVersion, Error> {
        self.execute(Command::GetRemoteControlVersion, |resp| match resp {
            ParsedResponse::RemoteControlVersion(v) => Ok(v),
            _ => Err(unexpected_shape("GetRemoteControlVersion")),
        })
        .await
    }

    /// Queries whether Soundpad is running in trial mode via `IsTrial()` (`RC-58`, **min RC `1.1.2`**).
    ///
    /// # Version & capability caveat
    /// This explicit query is sent even when a previously observed RC version
    /// predates `1.1.2`. Older peers may reject it.
    ///
    /// # Errors
    /// Returns a typed error on admission, transport or reply failure.
    /// Callers must treat any failure or rejection as **unknown / unverified**
    /// trial status and must never infer paid entitlement or paid capabilities
    /// from an unsuccessful `is_trial()` query.
    pub async fn is_trial(&self) -> Result<bool, Error> {
        self.execute(Command::IsTrial, |resp| match resp {
            ParsedResponse::Flag(flag) => Ok(flag),
            _ => Err(unexpected_shape("IsTrial")),
        })
        .await
    }

    async fn execute_ack(&self, command: Command<'_>) -> Result<(), Error> {
        let wire_name = command.descriptor().wire_name;
        self.execute(command, |response| match response {
            ParsedResponse::Ack => Ok(()),
            _ => Err(unexpected_shape(wire_name)),
        })
        .await
    }

    async fn execute<T, F>(&self, command: Command<'_>, convert: F) -> Result<T, Error>
    where
        F: FnOnce(ParsedResponse) -> Result<T, Error>,
    {
        self.execute_with_timeout_inner(
            command,
            self.external.shared.config.request_timeout(),
            convert,
        )
        .await
    }

    #[cfg(test)]
    pub(crate) async fn ping_with_custom_timeout_for_test(
        &self,
        timeout: core::time::Duration,
    ) -> Result<(), Error> {
        self.execute_with_timeout_inner(Command::IsAlive, timeout, |resp| match resp {
            ParsedResponse::Ack => Ok(()),
            _ => Err(unexpected_shape("IsAlive")),
        })
        .await
    }

    async fn execute_with_timeout_inner<T, F>(
        &self,
        command: Command<'_>,
        request_timeout: core::time::Duration,
        convert: F,
    ) -> Result<T, Error>
    where
        F: FnOnce(ParsedResponse) -> Result<T, Error>,
    {
        let (outcome, _) = self
            .exchange_command(command, RequestDeadline::Relative(request_timeout), None)
            .await?;
        outcome.and_then(convert)
    }

    async fn exchange_command(
        &self,
        command: Command<'_>,
        deadline: RequestDeadline,
        target: Option<&EstablishedSessionId>,
    ) -> Result<(Result<ParsedResponse, Error>, Option<ExchangeObservation>), Error> {
        let shared = &self.external.shared;
        let cmd_id = command.id();
        let cmd_name = cmd_id.descriptor().wire_name;
        let transport_cfg = shared.config.to_transport_config()?;

        // 1. Zero-allocation input validation & exact wire length preflight.
        let preflight_len =
            preflight_with_text(&command, &transport_cfg.limits, shared.config.text_encoding)
                .map_err(|err| Error::from_input(err, ErrorStage::Validation, Some(cmd_name)))?;

        // P03: a peer acknowledged a UTF-8 request but listed a different file.
        // Check the whole bounded path before reservation, including directories.
        if !shared.config.allows_non_ascii_audio_paths()
            && matches!(
                &command,
                Command::AddSound { path }
                    | Command::AddSoundAt { path, .. }
                    | Command::AddSoundInCategory { path, .. }
                    if !path.as_os_str().is_ascii()
            )
        {
            return Err(Error::new(
                ErrorKind::InvalidInput(InputFailureKind::UnsupportedRepresentation),
                DeliveryCertainty::NotSent,
                ErrorStage::Validation,
                Some(cmd_name),
                None,
            ));
        }

        // 2. Capture single monotonic deadline from capacity reservation point.
        let deadline = match deadline {
            RequestDeadline::Absolute(deadline) => deadline,
            RequestDeadline::Relative(timeout) => {
                Instant::now().checked_add(timeout).ok_or_else(|| {
                    Error::from_input(
                        InputError::NumericRange {
                            expected: "non-overflowing Instant + Duration",
                            command: Some(cmd_name),
                            parameter: "request_timeout",
                        },
                        ErrorStage::Queue,
                        Some(cmd_name),
                    )
                })?
            }
        };

        // 3. Non-waiting capacity reservation across active generations.
        let reservation = shared
            .try_reserve_with_target(preflight_len, target)
            .map_err(|e| {
                Error::new(
                    *e.kind(),
                    e.delivery_certainty(),
                    e.stage(),
                    Some(cmd_name),
                    e.win32_code(),
                )
            })?;

        // 4. Single command allocation + wire encoding under held reservation.
        let encoded =
            encode_with_text(&command, &transport_cfg.limits, shared.config.text_encoding)
                .map_err(|err| Error::from_input(err, ErrorStage::Validation, Some(cmd_name)))?;

        // 5. Linearize into bounded FIFO queue under matching generation epoch.
        let (reply_tx, reply_rx) = oneshot::channel();
        let slot = RequestSlot::new_with_target(cmd_name, reply_tx, target.cloned());
        shared.enqueue_reserved(reservation, cmd_id, encoded, deadline, Arc::clone(&slot))?;

        let mut call_guard = RpcCallGuard {
            slot: Arc::clone(&slot),
            shared,
            disarmed: false,
        };

        match reply_rx.await {
            Ok(outcome) => {
                call_guard.disarm();
                Ok((outcome, target.and_then(|_| slot.take_observation())))
            }
            Err(_) => {
                call_guard.disarm();
                let cert = slot.interruption_certainty();
                let stage = if cert == DeliveryCertainty::NotSent {
                    ErrorStage::Queue
                } else {
                    ErrorStage::Read
                };
                Err(Error::new(
                    ErrorKind::WorkerLost,
                    cert,
                    stage,
                    Some(cmd_name),
                    None,
                ))
            }
        }
    }

    #[cfg(test)]
    pub(crate) fn shared_for_test(&self) -> &Arc<ClientShared> {
        &self.external.shared
    }
}

fn unexpected_shape(command: &'static str) -> Error {
    Error::new(
        ErrorKind::Protocol(crate::error::ProtocolFailureKind::MalformedResponse),
        DeliveryCertainty::MayHaveExecuted,
        ErrorStage::Parse,
        Some(command),
        None,
    )
}

impl fmt::Debug for Client {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let status = match self.external.shared.lifecycle_status() {
            LifecycleStatus::Starting => "starting",
            LifecycleStatus::Running => "running",
            LifecycleStatus::Closing => "closing",
            LifecycleStatus::Closed => "closed",
            LifecycleStatus::WorkerLost => "worker_lost",
            LifecycleStatus::Poisoned => "poisoned",
        };
        f.debug_struct("Client")
            .field("status", &status)
            .field("epoch", &self.external.shared.epoch_for_debug())
            .finish()
    }
}
