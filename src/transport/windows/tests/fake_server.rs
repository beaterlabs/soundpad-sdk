//! Panic-safe, bounded fake Win32 named-pipe test server (`#![forbid(unsafe_code)]`).

#![forbid(unsafe_code)]

use core::future::Future;
use core::pin::Pin;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use core::time::Duration;
use std::sync::{Arc, Mutex, mpsc};
use std::time::Instant;

use crate::error::TransportError;
use crate::transport::policy::TransportConfig;
use crate::transport::windows::engine::{AsyncPipeConnection, TestOwnerHooks};
use crate::transport::windows::ffi::ManualResetEvent;
use crate::transport::windows::retirement::RetirementCoordinator;
use crate::transport::windows::tests::ffi::{
    ObservedImpersonation, ServerPipeSpec, TestPipeServer, current_process_handle_count,
};
use crate::transport::{AsyncTransportBackend, CancelSignal, TransportSession};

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

pub(crate) struct FakeServerHandle {
    pipe_name: String,
    cancel_ev: Arc<ManualResetEvent>,
    stop_flag: Arc<AtomicBool>,
    join: Option<std::thread::JoinHandle<()>>,
    obs: Arc<Mutex<RecordedServerObservation>>,
}

impl FakeServerHandle {
    pub(crate) fn pipe_name(&self) -> &str {
        &self.pipe_name
    }

    pub(super) fn observation(&self) -> RecordedServerObservation {
        self.obs.lock().map(|g| g.clone()).unwrap_or_default()
    }

    /// Signals server shutdown cleanly without deadlocking even if a test assertion panics.
    pub(crate) fn stop_and_join(mut self) {
        self.signal_stop();
        self.join_bounded().expect("synthetic peer cleanup");
    }

    fn join_bounded(&mut self) -> Result<(), &'static str> {
        let Some(join) = self.join.take() else {
            return Ok(());
        };
        let deadline = Instant::now() + Duration::from_secs(5);
        while !join.is_finished() {
            if Instant::now() >= deadline {
                return Err("synthetic peer did not stop");
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        join.join().map_err(|_| "synthetic peer panicked")
    }

    fn signal_stop(&self) {
        self.stop_flag.store(true, Ordering::Release);
        let _ = self.cancel_ev.signal();
    }
}

impl Drop for FakeServerHandle {
    fn drop(&mut self) {
        self.signal_stop();
        let cleanup = self.join_bounded();
        if !std::thread::panicking() {
            cleanup.expect("synthetic peer cleanup");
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

pub(crate) fn process_handle_count() -> Result<u32, u32> {
    current_process_handle_count()
}

/// Used only by the isolated watchdog self-test.
pub(crate) fn exercise_watchdog_peer(stalled: bool) {
    let (tx, entered) = mpsc::sync_channel(1);
    let server = spawn_fake_server(
        "m7_watchdog",
        ServerPipeSpec::default(),
        move |_, _, _, _| {
            if stalled {
                crate::test_support::watchdog::event(3, 2);
                tx.send(()).unwrap();
                loop {
                    std::thread::park();
                }
            }
            tx.send(()).unwrap();
            panic!("intentional synthetic peer panic");
        },
    )
    .unwrap();
    entered.recv_timeout(Duration::from_secs(2)).unwrap();
    if stalled {
        crate::test_support::watchdog::event(3, 3);
    }
    server.stop_and_join();
}

/// The coordinator fences the I/O storage. A process sample can still include
/// the exiting thread's final handle while its frame unwinds.
pub(crate) fn wait_handle_baseline(expected: u32) {
    let deadline = Instant::now() + Duration::from_secs(1);
    let first = process_handle_count().unwrap();
    let mut observed = first;
    while observed != expected && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(5));
        observed = process_handle_count().unwrap();
    }
    if first != expected {
        crate::test_support::watchdog::event(55, u64::from(expected));
        crate::test_support::watchdog::event(56, u64::from(first));
    }
    assert_eq!(
        observed, expected,
        "synthetic owned-process handle baseline"
    );
}

/// Async transport test backend pointing at a deterministic `TestPipeServer`
/// endpoint rather than production `DEFAULT_PIPE_NAME`.
pub(crate) struct TestPipeTransportBackend {
    pipe_name: String,
    coordinator: Arc<RetirementCoordinator>,
    hooks: TestOwnerHooks,
}

impl TestPipeTransportBackend {
    pub(crate) fn new(
        pipe_name: impl Into<String>,
        coordinator: Arc<RetirementCoordinator>,
    ) -> Self {
        Self {
            pipe_name: pipe_name.into(),
            coordinator,
            hooks: TestOwnerHooks::default(),
        }
    }

    pub(crate) fn new_with_hooks(
        pipe_name: impl Into<String>,
        coordinator: Arc<RetirementCoordinator>,
        hooks: TestOwnerHooks,
    ) -> Self {
        Self {
            pipe_name: pipe_name.into(),
            coordinator,
            hooks,
        }
    }
}

impl AsyncTransportBackend for TestPipeTransportBackend {
    fn connect_with_deadline<'a>(
        &'a self,
        config: &'a TransportConfig,
        connect_deadline: tokio::time::Instant,
        cancel: &'a CancelSignal,
    ) -> Pin<Box<dyn Future<Output = Result<Box<dyn TransportSession>, TransportError>> + Send + 'a>>
    {
        Box::pin(async move {
            let conn = AsyncPipeConnection::connect_for_test_async(
                &self.pipe_name,
                *config,
                &self.coordinator,
                crate::transport::native_deadline(connect_deadline),
                Some(cancel.receiver()),
                self.hooks.clone(),
                |ctrl| cancel.publish_hook(Arc::new(ctrl)),
            )
            .await?;
            Ok(Box::new(conn) as Box<dyn TransportSession>)
        })
    }

    fn wait_until_settled_by(
        &self,
        deadline: tokio::time::Instant,
    ) -> Pin<Box<dyn Future<Output = Result<(), TransportError>> + Send + '_>> {
        Box::pin(
            self.coordinator
                .wait_until_settled_by(crate::transport::native_deadline(deadline)),
        )
    }
}

/// Spawns a standard message-mode fake server replying to M4 starter commands.
pub(crate) fn spawn_lifecycle_fake_server(tag: &str) -> Result<FakeServerHandle, u32> {
    spawn_fake_server(tag, ServerPipeSpec::default(), |s, cancel, stop, obs| {
        if !s.accept_overlapped(cancel, 3000).unwrap_or(false) {
            return;
        }
        while !stop.load(Ordering::Acquire) {
            let Ok(Some(req)) = s.read_single_message(cancel, 65_536, 3000) else {
                break;
            };
            let reply: &[u8] = if req == b"GetRemoteControlVersion()" {
                b"1.1.2"
            } else if req == b"GetVersion()" {
                b"4.0.35"
            } else if req == b"IsTrial()" {
                b"0"
            } else {
                b"R-200"
            };
            if let Ok(mut g) = obs.lock() {
                g.received_messages.push(req);
            }
            if s.write_single_message(cancel, reply, 3000).is_err() {
                break;
            }
        }
    })
}

/// Sends one successful ping reply and closes the named-pipe instance so the
/// client can exercise a deterministic lazy reconnect against a retired owner.
pub(crate) fn spawn_disconnect_during_second_ping_fake_server(
    tag: &str,
) -> Result<FakeServerHandle, u32> {
    spawn_fake_server(tag, ServerPipeSpec::default(), |s, cancel, _, obs| {
        if !s.accept_overlapped(cancel, 3000).unwrap_or(false) {
            return;
        }
        if let Ok(Some(req)) = s.read_single_message(cancel, 4096, 3000) {
            if let Ok(mut g) = obs.lock() {
                g.received_messages.push(req.clone());
            }
            if req == b"IsAlive()" {
                let _ = s.write_single_message(cancel, b"R-200", 3000);
            }
        }
        if let Ok(Some(req)) = s.read_single_message(cancel, 4096, 3000)
            && let Ok(mut g) = obs.lock()
        {
            g.received_messages.push(req);
        }
        s.disconnect();
    })
}

/// Spawns a fake server that accepts, notifies when a single request arrives,
/// and withholds the reply until stopped. The notification
/// establishes peer receipt. Use an owner hook to observe pending client I/O.
pub(crate) fn spawn_pending_read_fake_server(
    tag: &str,
) -> Result<(FakeServerHandle, mpsc::Receiver<Vec<u8>>), u32> {
    let (seen_tx, seen_rx) = mpsc::sync_channel::<Vec<u8>>(4);
    let srv = spawn_fake_server(
        tag,
        ServerPipeSpec::default(),
        move |s, cancel, stop, obs| {
            if !s.accept_overlapped(cancel, 3000).unwrap_or(false) {
                return;
            }
            if let Ok(Some(req)) = s.read_single_message(cancel, 65_536, 3000) {
                if let Ok(mut g) = obs.lock() {
                    g.received_messages.push(req.clone());
                }
                let _ = seen_tx.try_send(req);
                // Hold pipe open without replying until server handle is signaled to stop.
                while !stop.load(Ordering::Acquire) {
                    let _ = cancel.wait_bounded(20);
                }
            }
        },
    )?;
    Ok((srv, seen_rx))
}

/// Spawns a single-instance server held busy by one connected `PipeConnection`
/// so a second client enters genuine Win32 `ERROR_PIPE_BUSY` retry loops.
pub(crate) fn spawn_busy_connect_fake_server(
    tag: &str,
) -> Result<(FakeServerHandle, crate::transport::windows::PipeConnection), u32> {
    let (accepted_tx, accepted_rx) = mpsc::sync_channel::<()>(1);
    let spec = ServerPipeSpec {
        max_instances: 1,
        ..ServerPipeSpec::default()
    };
    let srv = spawn_fake_server(tag, spec, move |s, cancel, stop, _obs| {
        if s.accept_overlapped(cancel, 3000).unwrap_or(false) {
            let _ = accepted_tx.try_send(());
            while !stop.load(Ordering::Acquire) {
                let _ = cancel.wait_bounded(20);
            }
        }
    })?;
    let holder_coord = RetirementCoordinator::new();
    let holder = crate::transport::windows::PipeConnection::connect_to_test_pipe(
        srv.pipe_name(),
        TransportConfig::default_provisional(),
        &holder_coord,
    )
    .map_err(|_| 1u32)?;
    let _ = recv_bounded(&accepted_rx, Duration::from_secs(2));
    Ok((srv, holder))
}
