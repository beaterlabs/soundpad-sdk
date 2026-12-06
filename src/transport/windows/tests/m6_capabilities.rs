//! Native capability regressions with unique synthetic pipe endpoints.
#![forbid(unsafe_code)]

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::sync::oneshot;

use crate::transport::windows::engine::TestOwnerHooks;
use crate::transport::windows::ffi::{ManualResetEvent, WaitOutcome};
use crate::transport::windows::retirement::RetirementCoordinator;
use crate::{
    Client, ClientConfig, CommandForm, ErrorKind, Evidence, RemovalMode, SessionEdition, Volume,
};

use super::fake_server::{RecordedServerObservation, TestPipeTransportBackend, spawn_fake_server};
use super::ffi::{ServerPipeSpec, TestPipeServer};

const WATCHDOG: Duration = Duration::from_secs(10);
const WATCHDOG_MS: u32 = 10_000;

fn receive(
    pipe: &mut TestPipeServer,
    cancel: &ManualResetEvent,
    obs: &Mutex<RecordedServerObservation>,
) -> Vec<u8> {
    let request = pipe
        .read_single_message(cancel, 4096, WATCHDOG_MS)
        .unwrap()
        .unwrap();
    obs.lock().unwrap().received_messages.push(request.clone());
    request
}

fn refresh(
    pipe: &mut TestPipeServer,
    cancel: &ManualResetEvent,
    obs: &Mutex<RecordedServerObservation>,
) {
    for (request, reply) in [
        (b"GetRemoteControlVersion()".as_slice(), b"1.1.2".as_slice()),
        (b"GetVersion()", b"4.0.35"),
        (b"IsTrial()", b"1"),
    ] {
        assert_eq!(receive(pipe, cancel, obs), request);
        pipe.write_single_message(cancel, reply, WATCHDOG_MS)
            .unwrap();
    }
}

fn runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
}

#[test]
fn native_zero_writes_for_unsupported() {
    let server = spawn_fake_server(
        "m6_denial",
        ServerPipeSpec::default(),
        |pipe, cancel, _, obs| {
            assert!(pipe.accept_overlapped(cancel, WATCHDOG_MS).unwrap());
            refresh(pipe, cancel, obs);
            assert_eq!(receive(pipe, cancel, obs), b"GetVolume()");
            pipe.write_single_message(cancel, b"37", WATCHDOG_MS)
                .unwrap();
            // A successful server write can leave unread bytes in the pipe.
            // Wait for the fixture stop signal after client shutdown.
            assert!(matches!(
                cancel.wait_bounded(WATCHDOG_MS),
                WaitOutcome::Signaled
            ));
        },
    )
    .unwrap();
    let coordinator = RetirementCoordinator::new();
    let writes = Arc::new(AtomicUsize::new(0));
    let backend = Arc::new(TestPipeTransportBackend::new_with_hooks(
        server.pipe_name(),
        coordinator.clone(),
        TestOwnerHooks {
            write_call_counter: Some(writes.clone()),
            ..TestOwnerHooks::default()
        },
    ));
    runtime().block_on(async {
        tokio::time::timeout(WATCHDOG, async {
            let client = Client::connect_with_backend(ClientConfig::default(), backend)
                .await
                .unwrap();
            assert_eq!(writes.load(Ordering::Acquire), 0);
            let refreshed = client.refresh_capabilities().await.unwrap();
            assert_eq!(
                refreshed.snapshot().edition(),
                Evidence::Observed(SessionEdition::Trial)
            );
            let error = client
                .remove_selected_entries(RemovalMode::ListOnly)
                .await
                .unwrap_err();
            assert!(matches!(
                error.kind(),
                ErrorKind::UnsupportedCapability {
                    form: CommandForm::Rc33,
                    ..
                }
            ));
            assert_eq!(writes.load(Ordering::Acquire), 3);
            assert_eq!(client.volume().await.unwrap().get(), 37);
            client.shutdown().await.unwrap();
        })
        .await
        .unwrap();
    });
    assert_eq!(writes.load(Ordering::Acquire), 4);
    assert_eq!(coordinator.snapshot().unwrap(), (None, None, false));
    assert_eq!(
        server.observation().received_messages,
        [
            b"GetRemoteControlVersion()".as_slice(),
            b"GetVersion()",
            b"IsTrial()",
            b"GetVolume()"
        ]
    );
    server.stop_and_join();
}

#[test]
fn native_retirement_replacement_and_no_replay() {
    let server = spawn_fake_server(
        "m6_replacement",
        ServerPipeSpec::default(),
        |pipe, cancel, _, obs| {
            assert!(pipe.accept_overlapped(cancel, WATCHDOG_MS).unwrap());
            refresh(pipe, cancel, obs);
            assert_eq!(receive(pipe, cancel, obs), b"SetVolume(37)");
            pipe.disconnect();
            assert!(pipe.accept_overlapped(cancel, WATCHDOG_MS).unwrap());
            assert_eq!(
                receive(pipe, cancel, obs),
                b"DoRemoveSelectedEntries(false)"
            );
            pipe.write_single_message(cancel, b"R-200", WATCHDOG_MS)
                .unwrap();
            assert!(matches!(
                cancel.wait_bounded(WATCHDOG_MS),
                WaitOutcome::Signaled
            ));
        },
    )
    .unwrap();
    let coordinator = RetirementCoordinator::new();
    let backend = Arc::new(TestPipeTransportBackend::new(
        server.pipe_name(),
        coordinator.clone(),
    ));
    runtime().block_on(async {
        tokio::time::timeout(WATCHDOG, async {
            let client = Client::connect_with_backend(ClientConfig::default(), backend)
                .await
                .unwrap();
            let report = client.refresh_capabilities().await.unwrap();
            let error = client
                .set_volume(Volume::try_new(37).unwrap())
                .await
                .unwrap_err();
            assert!(error.may_have_executed());
            assert!(client.capability_snapshot().is_none());
            client
                .remove_selected_entries(RemovalMode::ListOnly)
                .await
                .unwrap();
            assert!(!client.is_current_capability_snapshot(report.snapshot()));
            assert_eq!(
                client.capability_snapshot().unwrap().edition(),
                Evidence::Unknown
            );
            client.shutdown().await.unwrap();
        })
        .await
        .unwrap();
    });
    assert_eq!(coordinator.snapshot().unwrap(), (None, None, false));
    assert_eq!(
        server.observation().received_messages,
        [
            b"GetRemoteControlVersion()".as_slice(),
            b"GetVersion()",
            b"IsTrial()",
            b"SetVolume(37)",
            b"DoRemoveSelectedEntries(false)"
        ]
    );
    server.stop_and_join();
}

#[test]
fn native_worker_loss_revokes_before_reply() {
    use crate::client::tests::win_lifecycle::{CHILD_ENV, run_in_isolated_subprocess};
    if crate::test_support::watchdog::child_mode(CHILD_ENV).is_none() {
        run_in_isolated_subprocess(
            "transport::windows::tests::m6_capabilities::native_worker_loss_revokes_before_reply",
            "m6_worker_loss",
        );
        return;
    }
    let (sent, received) = oneshot::channel();
    let server = spawn_fake_server(
        "m6_worker_loss",
        ServerPipeSpec::default(),
        move |pipe, cancel, _, obs| {
            assert!(pipe.accept_overlapped(cancel, WATCHDOG_MS).unwrap());
            refresh(pipe, cancel, obs);
            assert_eq!(receive(pipe, cancel, obs), b"GetVolume()");
            sent.send(()).unwrap();
            let _ = cancel.wait_bounded(WATCHDOG_MS);
        },
    )
    .unwrap();
    let coordinator = RetirementCoordinator::new();
    let backend = Arc::new(TestPipeTransportBackend::new(
        server.pipe_name(),
        coordinator.clone(),
    ));
    let rt = runtime();
    let (client, request) = rt.block_on(async {
        tokio::time::timeout(WATCHDOG, async {
            let client = Client::connect_with_backend(ClientConfig::default(), backend)
                .await
                .unwrap();
            client.refresh_capabilities().await.unwrap();
            let mut request = Box::pin({
                let client = client.clone();
                async move { client.volume().await }
            });
            assert!(
                std::future::Future::poll(
                    request.as_mut(),
                    &mut std::task::Context::from_waker(std::task::Waker::noop())
                )
                .is_pending()
            );
            received.await.unwrap();
            (client, request)
        })
        .await
        .unwrap()
    });
    drop(rt);
    assert!(client.capability_snapshot().is_none());
    let error = runtime().block_on(request).unwrap_err();
    assert_eq!(*error.kind(), ErrorKind::WorkerLost);
    assert!(error.may_have_executed());
    runtime().block_on(async {
        let deadline = std::time::Instant::now() + WATCHDOG;
        coordinator.wait_until_settled_by(deadline).await.unwrap();
    });
    assert_eq!(coordinator.snapshot().unwrap(), (None, None, false));
    server.stop_and_join();
}
