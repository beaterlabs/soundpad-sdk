//! Panic-safe, bounded fake Win32 named-pipe test server (`#![forbid(unsafe_code)]`).

#![forbid(unsafe_code)]

use core::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use core::time::Duration;
use std::sync::{Arc, Mutex};

use crate::transport::windows::ffi::ManualResetEvent;
use crate::transport::windows::tests::ffi::{
    ObservedImpersonation, ServerPipeSpec, TestPipeServer,
};

static NEXT_PIPE_SEQ: AtomicU64 = AtomicU64::new(1);

pub(super) fn unique_test_pipe_name(tag: &str) -> String {
    let seq = NEXT_PIPE_SEQ.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    format!(r"\\.\pipe\soundpad-sdk-test-{pid}-{seq}-{tag}")
}

#[derive(Clone, Default)]
pub(super) struct RecordedServerObservation {
    pub(super) received_messages: Vec<Vec<u8>>,
    pub(super) impersonation_outcome: Option<Result<ObservedImpersonation, u32>>,
}

pub(super) struct FakeServerHandle {
    pipe_name: String,
    cancel_ev: Arc<ManualResetEvent>,
    stop_flag: Arc<AtomicBool>,
    join: Option<std::thread::JoinHandle<()>>,
    obs: Arc<Mutex<RecordedServerObservation>>,
}

impl FakeServerHandle {
    pub(super) fn pipe_name(&self) -> &str {
        &self.pipe_name
    }

    pub(super) fn observation(&self) -> RecordedServerObservation {
        self.obs.lock().map(|g| g.clone()).unwrap_or_default()
    }

    /// Signals server shutdown cleanly without deadlocking even if a test assertion panics.
    pub(super) fn stop_and_join(mut self) {
        self.signal_stop();
        if let Some(j) = self.join.take() {
            let _ = j.join();
        }
    }

    fn signal_stop(&self) {
        self.stop_flag.store(true, Ordering::Release);
        let _ = self.cancel_ev.signal();
    }
}

impl Drop for FakeServerHandle {
    fn drop(&mut self) {
        self.signal_stop();
        if let Some(j) = self.join.take() {
            let _ = j.join();
        }
    }
}

/// Spawns an isolated fake named-pipe server running a deterministic handler.
/// Server creation completes synchronously before returning so tests never race
/// `ERROR_FILE_NOT_FOUND` against thread startup.
pub(super) fn spawn_fake_server<F>(
    tag: &str,
    spec: ServerPipeSpec,
    behavior: F,
) -> Result<FakeServerHandle, u32>
where
    F: FnOnce(
            &mut TestPipeServer,
            &ManualResetEvent,
            &AtomicBool,
            &Mutex<RecordedServerObservation>,
        ) + Send
        + 'static,
{
    let pipe_name = unique_test_pipe_name(tag);
    let mut server = TestPipeServer::create(&pipe_name, spec)?;
    let cancel_ev = Arc::new(ManualResetEvent::new_unsignaled()?);
    let stop_flag = Arc::new(AtomicBool::new(false));
    let obs = Arc::new(Mutex::new(RecordedServerObservation::default()));

    let cancel_clone = Arc::clone(&cancel_ev);
    let stop_clone = Arc::clone(&stop_flag);
    let obs_clone = Arc::clone(&obs);

    let join = std::thread::Builder::new()
        .name(format!("sp-fake-srv-{tag}"))
        .spawn(move || {
            behavior(&mut server, &cancel_clone, &stop_clone, &obs_clone);
            server.disconnect();
        })
        .expect("spawn fake pipe server thread");

    Ok(FakeServerHandle {
        pipe_name,
        cancel_ev,
        stop_flag,
        join: Some(join),
        obs,
    })
}

/// Helper waiting boundedly on a standard `mpsc::Receiver` without infinite hangs
/// on caller assertion failure.
pub(super) fn recv_bounded<T>(rx: &std::sync::mpsc::Receiver<T>, max_wait: Duration) -> Option<T> {
    rx.recv_timeout(max_wait).ok()
}
