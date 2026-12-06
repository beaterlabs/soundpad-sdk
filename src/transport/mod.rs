//! Crate-private transport policy, error certainty, and OS pipe backend.

#![deny(unsafe_code)]

use core::future::Future;
use core::pin::Pin;
use std::sync::{Arc, Mutex};

use tokio::sync::watch;

use crate::client::state::RequestSlot;
use crate::error::TransportError;
use crate::protocol::command::CommandId;
use crate::transport::policy::{ExchangeResult, TransportConfig};

pub(crate) mod policy;

#[cfg(test)]
mod audit;

#[cfg(not(windows))]
pub(crate) mod stub;
#[cfg(windows)]
pub(crate) mod windows;

#[cfg(not(windows))]
#[allow(unused_imports)]
pub(crate) use stub::PipeConnection;
#[cfg(windows)]
#[allow(unused_imports)]
pub(crate) use windows::PipeConnection;

/// Non-blocking native/transport cancellation hook registered atomically before
/// spawning OS work so dormant-runtime drops or shutdown can wake/cancel I/O.
pub(crate) trait NativeCancelHook: Send + Sync {
    fn cancel_nonblocking(&self);
}

#[cfg(windows)]
impl NativeCancelHook for windows::ActivePipeControl {
    fn cancel_nonblocking(&self) {
        self.trigger_retire_nonblocking();
    }
}

#[derive(Default)]
struct CancelSignalInner {
    canceled: bool,
    hook: Option<Arc<dyn NativeCancelHook>>,
}

/// Shared non-blocking cancellation signal and active-generation hook slot.
#[derive(Clone)]
pub(crate) struct CancelSignal {
    tx: watch::Sender<bool>,
    rx: watch::Receiver<bool>,
    inner: Arc<Mutex<CancelSignalInner>>,
}

impl CancelSignal {
    pub(crate) fn new() -> Self {
        let (tx, rx) = watch::channel(false);
        Self {
            tx,
            rx,
            inner: Arc::new(Mutex::new(CancelSignalInner::default())),
        }
    }

    pub(crate) fn receiver(&self) -> &watch::Receiver<bool> {
        &self.rx
    }

    pub(crate) fn is_canceled(&self) -> bool {
        self.inner.lock().map_or(true, |guard| guard.canceled)
    }

    /// Publishes an active cancellation hook atomically under mutex.
    /// Returns `false` if cancellation has already fired so callers abort
    /// before launching background work or OS threads.
    pub(crate) fn publish_hook(&self, hook: Arc<dyn NativeCancelHook>) -> bool {
        let Ok(mut guard) = self.inner.lock() else {
            return false;
        };
        if guard.canceled {
            return false;
        }
        guard.hook = Some(hook);
        true
    }

    pub(crate) fn clear_hook(&self) {
        if let Ok(mut guard) = self.inner.lock() {
            guard.hook = None;
        }
    }

    /// Signals cancellation and invokes any attached native/transport hook
    /// synchronously without blocking the caller or waiting for Tokio polls.
    pub(crate) fn cancel_nonblocking(&self) {
        let hook = match self.inner.lock() {
            Ok(mut guard) => {
                guard.canceled = true;
                guard.hook.clone()
            }
            Err(poisoned) => {
                let mut guard = poisoned.into_inner();
                guard.canceled = true;
                guard.hook.clone()
            }
        };
        let _ = self.tx.send_if_modified(|v| {
            if !*v {
                *v = true;
                true
            } else {
                false
            }
        });
        if let Some(h) = hook {
            h.cancel_nonblocking();
        }
    }
}

type TransportFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// Converts Tokio's absolute monotonic deadline into the native clock domain
/// without sampling a second clock or rebuilding a relative timeout.
pub(crate) fn native_deadline(deadline: tokio::time::Instant) -> std::time::Instant {
    deadline.into_std()
}

/// Object-safe crate-private async transport session owned exclusively by the
/// session worker task.
pub(crate) trait TransportSession: Send {
    fn exchange_encoded<'a>(
        &'a mut self,
        command_id: CommandId,
        request_bytes: Vec<u8>,
        deadline: tokio::time::Instant,
        cancel: &'a CancelSignal,
        submission: Arc<RequestSlot>,
    ) -> TransportFuture<'a, Result<ExchangeResult, TransportError>>;

    fn retire(self: Box<Self>) -> TransportFuture<'static, Result<(), TransportError>>;
}

/// Object-safe crate-private transport connector factory.
pub(crate) trait AsyncTransportBackend: Send + Sync + 'static {
    fn connect_with_deadline<'a>(
        &'a self,
        config: &'a TransportConfig,
        connect_deadline: tokio::time::Instant,
        cancel: &'a CancelSignal,
    ) -> TransportFuture<'a, Result<Box<dyn TransportSession>, TransportError>>;

    /// Observes all native ownership for this client, including failed startup
    /// and retirements whose earlier wait expired. The worker bounds this wait.
    fn wait_until_settled_by(
        &self,
        deadline: tokio::time::Instant,
    ) -> TransportFuture<'_, Result<(), TransportError>>;
}

#[cfg(windows)]
impl TransportSession for windows::AsyncPipeConnection {
    fn exchange_encoded<'a>(
        &'a mut self,
        command_id: CommandId,
        request_bytes: Vec<u8>,
        deadline: tokio::time::Instant,
        cancel: &'a CancelSignal,
        submission: Arc<RequestSlot>,
    ) -> TransportFuture<'a, Result<ExchangeResult, TransportError>> {
        Box::pin(async move {
            self.exchange_encoded_with_deadline(
                command_id,
                request_bytes,
                native_deadline(deadline),
                Some(cancel.receiver()),
                submission,
            )
            .await
        })
    }

    fn retire(self: Box<Self>) -> TransportFuture<'static, Result<(), TransportError>> {
        Box::pin(async move { (*self).retire_async().await })
    }
}

/// Production Windows pipe backend backed by `RetirementCoordinator` + overlapped pipe I/O.
#[cfg(windows)]
pub(crate) struct DefaultTransportBackend {
    coordinator: Arc<windows::RetirementCoordinator>,
}

#[cfg(windows)]
impl DefaultTransportBackend {
    pub(crate) fn new() -> Self {
        Self {
            coordinator: windows::RetirementCoordinator::new(),
        }
    }
}

#[cfg(windows)]
impl AsyncTransportBackend for DefaultTransportBackend {
    fn connect_with_deadline<'a>(
        &'a self,
        config: &'a TransportConfig,
        connect_deadline: tokio::time::Instant,
        cancel: &'a CancelSignal,
    ) -> TransportFuture<'a, Result<Box<dyn TransportSession>, TransportError>> {
        Box::pin(async move {
            let conn = windows::AsyncPipeConnection::connect_default_with_deadline(
                *config,
                &self.coordinator,
                // Preserve the absolute timestamp. Native Windows I/O uses real
                // monotonic time; paused Tokio clocks are for portable tests only.
                native_deadline(connect_deadline),
                Some(cancel.receiver()),
                |ctrl| cancel.publish_hook(Arc::new(ctrl)),
            )
            .await?;
            Ok(Box::new(conn) as Box<dyn TransportSession>)
        })
    }

    fn wait_until_settled_by(
        &self,
        deadline: tokio::time::Instant,
    ) -> TransportFuture<'_, Result<(), TransportError>> {
        Box::pin(
            self.coordinator
                .wait_until_settled_by(native_deadline(deadline)),
        )
    }
}

#[cfg(not(windows))]
pub(crate) use stub::DefaultTransportBackend;

#[cfg(test)]
mod deadline_conversion_tests {
    use core::time::Duration;
    use std::time::Instant;

    use super::native_deadline;

    #[test]
    fn tokio_deadline_conversion_preserves_expired_and_small_absolute_budgets() {
        let expired = Instant::now() - Duration::from_millis(1);
        assert_eq!(
            native_deadline(tokio::time::Instant::from_std(expired)),
            expired
        );

        let small_budget = Instant::now() + Duration::from_nanos(1);
        assert_eq!(
            native_deadline(tokio::time::Instant::from_std(small_budget)),
            small_budget
        );
    }

    #[test]
    fn delayed_native_adapter_does_not_restart_the_deadline() {
        let deadline = Instant::now() + Duration::from_millis(5);
        std::thread::sleep(Duration::from_millis(10));
        let converted = native_deadline(tokio::time::Instant::from_std(deadline));
        assert_eq!(converted, deadline);
        assert!(Instant::now() >= converted);
    }
}
