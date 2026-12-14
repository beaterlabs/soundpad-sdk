//! Windows native overlapped fake-pipe runtime teardown, dormant handle
//! drop, worker abort, controlled panic, startup destruction tests
//! (`L19`, `L20`, `L21a`, `L32`, `L35`, `L44`, `L46`, `L49`–`L53`), and opt-in public `Client` live smoke probe.

#![forbid(unsafe_code)]

use core::sync::atomic::{AtomicUsize, Ordering};
use core::task::{Context, Poll, Waker};
use core::time::Duration;
use std::sync::{Arc, Mutex, mpsc};
use std::time::Instant;

use tokio::runtime::Builder;

use crate::client::state::{ClientShared, LifecycleStatus, RequestSlot};
use crate::client::worker::WorkerTaskFuture;
use crate::error::{DeliveryCertainty, ErrorKind, ErrorStage, TransportError, TransportStage};
use crate::protocol::command::{Command, CommandId};
use crate::protocol::encode::encode_command;
use crate::transport::policy::{DEFAULT_CHANNEL_DELIVERY_GRACE, TransportConfig};
use crate::transport::windows::engine::{AsyncPipeConnection, TestOwnerHooks};
use crate::transport::windows::retirement::RetirementCoordinator;
use crate::transport::windows::tests::fake_server::{
    TestPipeTransportBackend, process_handle_count, spawn_busy_connect_fake_server,
    spawn_disconnect_during_second_ping_fake_server, spawn_lifecycle_fake_server,
    spawn_pending_read_fake_server,
};
use crate::transport::{AsyncTransportBackend, CancelSignal};
use crate::{Client, ClientConfig};

pub(crate) const CHILD_ENV: &str = "SOUNDPAD_SDK_CLIENT_CHILD";

fn pause_after_startup_hooks() -> (TestOwnerHooks, mpsc::Receiver<()>, mpsc::SyncSender<()>) {
    let (entered_tx, entered_rx) = mpsc::sync_channel(1);
    let (release_tx, release_rx) = mpsc::sync_channel(1);
    (
        TestOwnerHooks {
            on_after_session_attached_before_startup_reply: Some((
                entered_tx,
                Arc::new(Mutex::new(release_rx)),
            )),
            ..TestOwnerHooks::default()
        },
        entered_rx,
        release_tx,
    )
}

fn wait_native_settlement(runtime: &tokio::runtime::Runtime, coordinator: &RetirementCoordinator) {
    runtime.block_on(async {
        let deadline = tokio::time::Instant::now() + Duration::from_secs(2);
        tokio::time::timeout(
            Duration::from_secs(2),
            coordinator.wait_until_settled_by(crate::transport::native_deadline(deadline)),
        )
        .await
        .expect("native settlement wait is bounded")
        .expect("native owner eventually settles cleanly");
    });
}

pub(crate) fn run_in_isolated_subprocess(test_full_name: &str, child_id: &str) {
    if crate::test_support::watchdog::child_mode(CHILD_ENV).is_some() {
        return;
    }
    let trimmed = test_full_name
        .strip_prefix("soundpad_sdk::")
        .unwrap_or(test_full_name);
    crate::test_support::watchdog::isolated(
        trimmed,
        (CHILD_ENV, child_id),
        crate::test_support::watchdog::NATIVE_BUDGET,
    );
}

fn poll_coordinator_settled_within(
    coord: &RetirementCoordinator,
    max_wait: Duration,
) -> (Option<u64>, Option<u64>, bool) {
    let deadline = Instant::now() + max_wait;
    loop {
        if let Ok(snap @ (None, None, false)) = coord.snapshot() {
            return snap;
        }
        if Instant::now() >= deadline {
            return coord.snapshot().expect("coordinator snapshot");
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn poll_handles_returned(baseline: u32, max_delta: u32, max_wait: Duration) -> u32 {
    let deadline = Instant::now() + max_wait;
    loop {
        let cur = process_handle_count().expect("query handle count");
        if cur <= baseline.saturating_add(max_delta) || Instant::now() >= deadline {
            return cur;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn l19_fake_pipe_runtime_teardown_completes_native_cleanup_and_releases_handles() {
    let test_name = concat!(
        module_path!(),
        "::l19_fake_pipe_runtime_teardown_completes_native_cleanup_and_releases_handles"
    );
    if crate::test_support::watchdog::child_mode(CHILD_ENV).is_none() {
        run_in_isolated_subprocess(test_name, "l19");
        return;
    }

    let (srv, seen_rx) = spawn_pending_read_fake_server("l19_rt_drop").expect("spawn fake server");
    let coord = RetirementCoordinator::new();
    let backend = Arc::new(TestPipeTransportBackend::new(
        srv.pipe_name(),
        Arc::clone(&coord),
    ));

    // Warm up one dummy Tokio runtime first to avoid measuring process-wide lazy CRT/Winsock handles.
    {
        let warm_rt = Builder::new_multi_thread().enable_all().build().unwrap();
        drop(warm_rt);
    }
    let baseline_handles = process_handle_count().expect("baseline handles");

    let rt = Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .unwrap();

    let client = rt
        .block_on(Client::connect_with_backend(
            ClientConfig::default(),
            backend,
        ))
        .expect("connect to fake server");

    let c2 = client.clone();
    let _req_task = rt.spawn(async move {
        let _ = c2.ping().await;
    });

    // Wait until native pipe client has transmitted and is blocked on pending overlapped `ReadFile`.
    let seen = seen_rx
        .recv_timeout(Duration::from_secs(3))
        .expect("server must receive ping before runtime drop");
    assert_eq!(seen, b"IsAlive()");
    assert_eq!(coord.snapshot().unwrap(), (Some(1), None, false));

    // Destroy disposable application Tokio runtime and external client handle abruptly.
    drop(client);
    drop(rt);

    // Observe OUTSIDE destroyed runtime that native owner finished CancelIoEx + GetOverlappedResult.
    assert_eq!(
        poll_coordinator_settled_within(&coord, Duration::from_secs(2)),
        (None, None, false),
        "native RetirementCoordinator must settle cleanly outside destroyed runtime"
    );

    let after_handles = poll_handles_returned(baseline_handles, 2, Duration::from_secs(2));
    assert!(
        after_handles <= baseline_handles + 2,
        "handle count must return near baseline: before={baseline_handles}, after={after_handles}"
    );
    srv.stop_and_join();
}

#[test]
fn l20_worker_abort_while_fake_pipe_read_pending_fails_closed_and_settles() {
    let test_name = concat!(
        module_path!(),
        "::l20_worker_abort_while_fake_pipe_read_pending_fails_closed_and_settles"
    );
    if crate::test_support::watchdog::child_mode(CHILD_ENV).is_none() {
        run_in_isolated_subprocess(test_name, "l20");
        return;
    }

    let (srv, seen_rx) = spawn_pending_read_fake_server("l20_abort").expect("spawn fake server");
    let coord = RetirementCoordinator::new();
    let backend = Arc::new(TestPipeTransportBackend::new(
        srv.pipe_name(),
        Arc::clone(&coord),
    ));

    let rt = Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .unwrap();

    let (client, worker_handle, _shared) = rt
        .block_on(Client::connect_for_abort_test(
            ClientConfig::default(),
            backend,
        ))
        .expect("connect");

    let c1 = client.clone();
    let j1 = rt.spawn(async move { c1.ping().await });
    let seen = seen_rx
        .recv_timeout(Duration::from_secs(3))
        .expect("req1 seen");
    assert_eq!(seen, b"IsAlive()");

    // Enqueue a second queued call while req1 is parked on pending ReadFile.
    let c2 = client.clone();
    let j2 = rt.spawn(async move { c2.ping().await });
    let dl = Instant::now() + Duration::from_secs(2);
    while client.shared_for_test().accounting_snapshot().queued_len == 0 && Instant::now() < dl {
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(client.shared_for_test().accounting_snapshot().queued_len, 1);

    // Abort worker task while native ReadFile is pending.
    worker_handle.abort();
    let _ = rt.block_on(worker_handle);

    let r1 = rt.block_on(j1).unwrap().unwrap_err();
    assert_eq!(*r1.kind(), ErrorKind::WorkerLost);
    assert_eq!(r1.delivery_certainty(), DeliveryCertainty::MayHaveExecuted);

    let r2 = rt.block_on(j2).unwrap().unwrap_err();
    assert_eq!(*r2.kind(), ErrorKind::WorkerLost);
    assert_eq!(r2.delivery_certainty(), DeliveryCertainty::NotSent);

    // Subsequent calls fail closed without spawning replacement threads.
    let r3 = rt.block_on(client.ping()).unwrap_err();
    assert_eq!(*r3.kind(), ErrorKind::WorkerLost);
    assert_eq!(r3.delivery_certainty(), DeliveryCertainty::NotSent);

    assert_eq!(
        poll_coordinator_settled_within(&coord, Duration::from_secs(2)),
        (None, None, false)
    );
    drop(client);
    drop(rt);
    srv.stop_and_join();
}

#[test]
fn l21a_controlled_worker_panic_closes_native_pipe_cleanly() {
    let srv = spawn_lifecycle_fake_server("l21_raw_panic").expect("spawn fake server");
    let coord = RetirementCoordinator::new();
    let backend = Arc::new(TestPipeTransportBackend::new(
        srv.pipe_name(),
        Arc::clone(&coord),
    ));
    let rt = Builder::new_current_thread().enable_all().build().unwrap();
    let shared = ClientShared::new(ClientConfig::default());
    shared.panic_worker_on_start.store(true, Ordering::Release);
    let (tx, rx) = tokio::sync::oneshot::channel();
    let jh = WorkerTaskFuture::spawn_with_backend(rt.handle(), Arc::clone(&shared), backend, tx);
    let _ = rt.block_on(rx);
    let join_res = rt.block_on(jh);
    assert!(join_res.is_err(), "worker task must report panic cleanly");
    assert_eq!(shared.lifecycle_status(), LifecycleStatus::WorkerLost);
    let sd_err = rt.block_on(async {
        let srx = shared.initiate_shutdown(ErrorKind::ClientClosed);
        srx.borrow().clone()
    });
    assert!(matches!(sd_err, Some(Err(e)) if *e.kind() == ErrorKind::WorkerLost));
    assert_eq!(
        poll_coordinator_settled_within(&coord, Duration::from_secs(2)),
        (None, None, false)
    );
    srv.stop_and_join();
}

#[test]
fn l32_dormant_current_thread_drop_of_final_client_closes_idle_native_owner() {
    let test_name = concat!(
        module_path!(),
        "::l32_dormant_current_thread_drop_of_final_client_closes_idle_native_owner"
    );
    if crate::test_support::watchdog::child_mode(CHILD_ENV).is_none() {
        run_in_isolated_subprocess(test_name, "l32");
        return;
    }

    let srv = spawn_lifecycle_fake_server("l32_dormant").expect("spawn server");
    let coord = RetirementCoordinator::new();
    let backend = Arc::new(TestPipeTransportBackend::new(
        srv.pipe_name(),
        Arc::clone(&coord),
    ));

    let rt = Builder::new_current_thread().enable_all().build().unwrap();
    let baseline = process_handle_count().expect("baseline handles");

    let client = rt
        .block_on(Client::connect_with_backend(
            ClientConfig::default(),
            backend,
        ))
        .expect("connect");
    rt.block_on(client.ping()).expect("healthy ping");
    assert_eq!(coord.snapshot().unwrap(), (Some(1), None, false));

    // Exit `rt.block_on`: runtime `rt` stays alive AND COMPLETELY DORMANT (never polled again).
    drop(client);

    // Without ever driving `rt` again, idle native pipe owner must wake via `OwnerCommand::Shutdown`
    // triggered inside `ExternalGuard::drop`, close pipe handle, and settle coordinator cleanly!
    assert_eq!(
        poll_coordinator_settled_within(&coord, Duration::from_secs(2)),
        (None, None, false),
        "idle native owner must exit cleanly even on dormant current_thread runtime"
    );

    let after = poll_handles_returned(baseline, 2, Duration::from_secs(2));
    assert!(
        after <= baseline + 2,
        "dormant runtime drop must release pipe handle: before={baseline}, after={after}"
    );
    drop(rt);
    srv.stop_and_join();
}

#[test]
fn l35_runtime_destruction_during_native_connection_establishment_settles() {
    let test_name = concat!(
        module_path!(),
        "::l35_runtime_destruction_during_native_connection_establishment_settles"
    );
    if crate::test_support::watchdog::child_mode(CHILD_ENV).is_none() {
        run_in_isolated_subprocess(test_name, "l35");
        return;
    }

    let (srv, holder) = spawn_busy_connect_fake_server("l35_busy").expect("spawn busy pipe");
    let coord = RetirementCoordinator::new();
    let backend = Arc::new(TestPipeTransportBackend::new(
        srv.pipe_name(),
        Arc::clone(&coord),
    ));

    let baseline = process_handle_count().expect("baseline");
    let cfg = ClientConfig::default()
        .with_connect_timeout(Duration::from_secs(10))
        .unwrap();

    let rt = Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .unwrap();

    let b2 = Arc::clone(&backend);
    let _conn_task = rt.spawn(async move {
        let _ = Client::connect_with_backend(cfg, b2).await;
    });

    // Wait deterministically until generation 1 enters native `WaitNamedPipeW` retry loop.
    let dl = Instant::now() + Duration::from_secs(2);
    loop {
        if matches!(coord.snapshot(), Ok((Some(1), None, false))) {
            break;
        }
        assert!(
            Instant::now() < dl,
            "timed out waiting for active connect generation 1"
        );
        std::thread::sleep(Duration::from_millis(5));
    }

    // Destroy disposable runtime while Win32 connection establishment is retrying busy pipe.
    drop(rt);

    assert_eq!(
        poll_coordinator_settled_within(&coord, Duration::from_secs(2)),
        (None, None, false),
        "native connect owner must cancel and settle cleanly after runtime destruction"
    );
    let after = poll_handles_returned(baseline, 2, Duration::from_secs(2));
    assert!(after <= baseline + 2);
    drop(holder);
    srv.stop_and_join();
}

#[test]
fn l44_timerless_runtime_panics_before_windows_pipe_owner_resources_start() {
    const TEST_NAME: &str = "soundpad_sdk::client::tests::win_lifecycle::l44_timerless_runtime_panics_before_windows_pipe_owner_resources_start";
    if crate::test_support::watchdog::child_mode(CHILD_ENV).is_none() {
        run_in_isolated_subprocess(TEST_NAME, "l44_timerless");
        return;
    }

    let (server, _holder) = spawn_busy_connect_fake_server("l44_timerless").unwrap();
    let coordinator = RetirementCoordinator::new();
    let backend = Arc::new(TestPipeTransportBackend::new(
        server.pipe_name(),
        Arc::clone(&coordinator),
    ));
    let baseline = process_handle_count().expect("handle baseline");
    let runtime = Builder::new_current_thread()
        .build()
        .expect("timerless runtime");

    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let _ = runtime.block_on(Client::connect_with_backend(
            ClientConfig::default(),
            backend,
        ));
    }));
    assert!(
        outcome.is_err(),
        "the documented timer-driver panic is preserved"
    );
    assert_eq!(
        coordinator.snapshot().unwrap(),
        (None, None, false),
        "the Windows connector must not reserve a generation without a timer driver"
    );
    assert!(
        process_handle_count().expect("handle count after timerless startup") <= baseline + 2,
        "timerless startup must not strand client native owner handles"
    );

    drop(runtime);
    drop(_holder);
    server.stop_and_join();
}

#[test]
fn l46_caller_drop_at_native_submission_boundary_prevents_write() {
    let (server, seen_rx) =
        spawn_pending_read_fake_server("l46_submit_drop").expect("spawn fake pipe server");
    let coordinator = RetirementCoordinator::new();
    let (entered_tx, entered_rx) = mpsc::sync_channel(1);
    let (release_tx, release_rx) = mpsc::sync_channel(1);
    let release_rx = Arc::new(Mutex::new(release_rx));
    let write_calls = Arc::new(AtomicUsize::new(0));
    let hook_release = Arc::clone(&release_rx);
    let hooks = TestOwnerHooks {
        write_call_counter: Some(Arc::clone(&write_calls)),
        on_before_native_submission: Some(Arc::new(move |_| {
            let _ = entered_tx.send(());
            let _ = hook_release
                .lock()
                .expect("submission hook receiver")
                .recv_timeout(Duration::from_secs(5));
        })),
        ..TestOwnerHooks::default()
    };
    let backend = Arc::new(TestPipeTransportBackend::new_with_hooks(
        server.pipe_name(),
        Arc::clone(&coordinator),
        hooks,
    ));
    let runtime = Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .expect("build Tokio runtime");
    let client = runtime
        .block_on(Client::connect_with_backend(
            ClientConfig::default(),
            backend,
        ))
        .expect("connect to isolated fake pipe");

    let request_client = client.clone();
    let request = runtime.spawn(async move { request_client.ping().await });
    entered_rx
        .recv_timeout(Duration::from_secs(3))
        .expect("owner reaches the pre-commit submission barrier");

    // Drop the caller after the earlier worker check but before the atomic
    // native submission commitment, then let the owner continue.
    request.abort();
    assert!(runtime.block_on(request).unwrap_err().is_cancelled());
    release_tx.send(()).expect("release submission barrier");

    runtime.block_on(async {
        tokio::time::timeout(Duration::from_secs(2), async {
            while client
                .shared_for_test()
                .accounting_snapshot()
                .active_in_flight
            {
                tokio::task::yield_now().await;
            }
        })
        .await
        .expect("worker settles the abandoned request");
    });
    assert_eq!(write_calls.load(Ordering::Acquire), 0);
    assert!(
        seen_rx.try_recv().is_err(),
        "the fake server must receive no command before native commitment"
    );
    wait_native_settlement(&runtime, &coordinator);
    assert_eq!(coordinator.snapshot().unwrap(), (None, None, false));

    runtime
        .block_on(client.shutdown())
        .expect("shutdown settles the remaining native generation");
    assert_eq!(coordinator.snapshot().unwrap(), (None, None, false));
    drop(client);
    drop(runtime);
    server.stop_and_join();
}

#[test]
fn l49_async_connect_timeout_and_cancellation_return_before_native_settlement() {
    // Initial startup timeout: the owner has attached a real fake-pipe session,
    // but the connector returns at its original deadline while that owner is held.
    let server = spawn_lifecycle_fake_server("l48_timeout").expect("spawn fake pipe");
    let coordinator = RetirementCoordinator::new();
    coordinator.set_test_retirement_delay(Some(Duration::from_millis(250)));
    let (hooks, entered_rx, release_tx) = pause_after_startup_hooks();
    let backend = Arc::new(TestPipeTransportBackend::new_with_hooks(
        server.pipe_name(),
        Arc::clone(&coordinator),
        hooks,
    ));
    let runtime = Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .unwrap();
    let cancel = CancelSignal::new();
    let connect_backend = Arc::clone(&backend);
    let connect_cancel = cancel.clone();
    let connect_deadline = tokio::time::Instant::now() + Duration::from_millis(150);
    let started = Instant::now();
    let connect = runtime.spawn(async move {
        let polled = started.elapsed();
        let config = TransportConfig::default_provisional();
        let result = connect_backend
            .connect_with_deadline(&config, connect_deadline, &connect_cancel)
            .await;
        (result, polled, started.elapsed())
    });
    entered_rx
        .recv_timeout(Duration::from_secs(2))
        .expect("owner reached startup barrier");
    let barrier_observed = started.elapsed();
    let (connect_result, polled, returned) =
        runtime.block_on(connect).expect("connect task completed");
    let timeout_error = match connect_result {
        Err(err) => err,
        Ok(_) => panic!("connection must time out while startup reply is held"),
    };
    assert!(matches!(
        timeout_error,
        TransportError::DeadlineExceeded {
            stage: TransportStage::Connect,
            certainty: DeliveryCertainty::NotSent,
        }
    ));
    // Keep the original end-to-end bound, including scheduling and join.
    let elapsed = started.elapsed();
    assert!(
        elapsed < Duration::from_millis(225),
        "L49 first_poll={polled:?} caller_saw_barrier={barrier_observed:?} task_return={returned:?} caller_elapsed={elapsed:?}"
    );
    assert!(matches!(
        coordinator.snapshot().unwrap(),
        (None, Some(1), false)
    ));
    release_tx.send(()).unwrap();
    std::thread::sleep(Duration::from_millis(30));
    assert!(matches!(
        coordinator.snapshot().unwrap(),
        (None, Some(1), false)
    ));
    wait_native_settlement(&runtime, &coordinator);
    drop(runtime);
    server.stop_and_join();

    // Explicit connection cancellation follows the same prompt-return rule.
    let server = spawn_lifecycle_fake_server("l48_cancel").expect("spawn fake pipe");
    let coordinator = RetirementCoordinator::new();
    coordinator.set_test_retirement_delay(Some(Duration::from_millis(250)));
    let (hooks, entered_rx, release_tx) = pause_after_startup_hooks();
    let backend = Arc::new(TestPipeTransportBackend::new_with_hooks(
        server.pipe_name(),
        Arc::clone(&coordinator),
        hooks,
    ));
    let runtime = Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .unwrap();
    let cancel = CancelSignal::new();
    let connect_backend = Arc::clone(&backend);
    let connect_cancel = cancel.clone();
    let connect_deadline = tokio::time::Instant::now() + Duration::from_secs(2);
    let connect = runtime.spawn(async move {
        let config = TransportConfig::default_provisional();
        connect_backend
            .connect_with_deadline(&config, connect_deadline, &connect_cancel)
            .await
    });
    entered_rx
        .recv_timeout(Duration::from_secs(2))
        .expect("owner reached startup barrier");
    let started = Instant::now();
    cancel.cancel_nonblocking();
    let connect_result = runtime.block_on(connect).expect("connect task completed");
    let cancel_error = match connect_result {
        Err(err) => err,
        Ok(_) => panic!("connection must cancel while startup reply is held"),
    };
    assert!(matches!(
        cancel_error,
        TransportError::Cancelled {
            stage: TransportStage::Connect,
            certainty: DeliveryCertainty::NotSent,
        }
    ));
    assert!(started.elapsed() < Duration::from_millis(150));
    assert!(matches!(
        coordinator.snapshot().unwrap(),
        (None, Some(1), false)
    ));
    release_tx.send(()).unwrap();
    std::thread::sleep(Duration::from_millis(30));
    assert!(matches!(
        coordinator.snapshot().unwrap(),
        (None, Some(1), false)
    ));
    wait_native_settlement(&runtime, &coordinator);
    drop(runtime);
    server.stop_and_join();
}

#[test]
fn l50_failed_async_startup_handshake_preserves_error_during_delayed_owner_exit() {
    let server = spawn_lifecycle_fake_server("l49_handshake").expect("spawn fake pipe");
    let coordinator = RetirementCoordinator::new();
    coordinator.set_test_retirement_delay(Some(Duration::from_millis(250)));
    let runtime = Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .unwrap();
    let connect_deadline = Instant::now() + Duration::from_secs(2);
    let started = Instant::now();
    let mut retained_control = None;
    let connect_result = runtime.block_on(AsyncPipeConnection::connect_for_test_async(
        server.pipe_name(),
        TransportConfig::default_provisional(),
        &coordinator,
        connect_deadline,
        None,
        TestOwnerHooks {
            force_fail_handshake: true,
            ..TestOwnerHooks::default()
        },
        |control| {
            retained_control = Some(control);
            true
        },
    ));
    let handshake_error = match connect_result {
        Err(err) => err,
        Ok(_) => panic!("forced startup handshake failure must be returned"),
    };
    assert!(matches!(
        handshake_error,
        TransportError::Framing {
            kind: crate::error::FramingFailureKind::HandshakeDisconnected,
            stage: TransportStage::Connect,
            certainty: DeliveryCertainty::NotSent,
            ..
        }
    ));
    assert!(started.elapsed() < Duration::from_millis(150));
    assert!(matches!(
        coordinator.snapshot().unwrap(),
        (Some(1), None, false) | (None, Some(1), false)
    ));
    wait_native_settlement(&runtime, &coordinator);
    let retained_control = retained_control.expect("startup must publish a cancellation hook");
    assert!(
        !retained_control.has_live_cancel_token(),
        "a stale hook must not retain the failed generation's native event"
    );
    retained_control.trigger_retire_nonblocking();
    assert_eq!(coordinator.snapshot().unwrap(), (None, None, false));
    drop(runtime);
    server.stop_and_join();
}

#[test]
fn l51_shutdown_during_connection_startup_reports_cleanup_separately() {
    let server = spawn_lifecycle_fake_server("l50_shutdown_connect").expect("spawn fake pipe");
    let coordinator = RetirementCoordinator::new();
    coordinator.set_test_retirement_delay(Some(Duration::from_millis(250)));
    let (hooks, entered_rx, release_tx) = pause_after_startup_hooks();
    let backend = Arc::new(TestPipeTransportBackend::new_with_hooks(
        server.pipe_name(),
        Arc::clone(&coordinator),
        hooks,
    ));
    let config = ClientConfig::default()
        .with_cleanup_timeout(Duration::from_millis(100))
        .unwrap();
    let runtime = Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .unwrap();
    let shared = ClientShared::new(config);
    let (startup_tx, startup_rx) = tokio::sync::oneshot::channel();
    let worker = WorkerTaskFuture::spawn_with_backend(
        runtime.handle(),
        Arc::clone(&shared),
        backend,
        startup_tx,
    );

    entered_rx
        .recv_timeout(Duration::from_secs(2))
        .expect("connection owner reached startup barrier");
    let mut shutdown_rx = shared.initiate_shutdown(ErrorKind::ClientClosed);
    let startup_error = runtime
        .block_on(startup_rx)
        .expect("worker must return the startup outcome")
        .unwrap_err();
    assert_eq!(*startup_error.kind(), ErrorKind::Cancelled);
    assert_eq!(
        startup_error.delivery_certainty(),
        DeliveryCertainty::NotSent
    );
    assert_eq!(startup_error.stage(), ErrorStage::Connect);

    let shutdown_result = runtime.block_on(async {
        loop {
            if let Some(result) = { shutdown_rx.borrow().clone() } {
                break result;
            }
            shutdown_rx
                .changed()
                .await
                .expect("worker publishes shutdown result");
        }
    });
    let shutdown_error = shutdown_result.unwrap_err();
    assert_eq!(*shutdown_error.kind(), ErrorKind::CleanupTimedOut);
    assert_eq!(shutdown_error.stage(), ErrorStage::Shutdown);
    assert!(matches!(
        coordinator.snapshot().unwrap(),
        (None, Some(1), false)
    ));

    release_tx.send(()).unwrap();
    assert!(runtime.block_on(worker).is_ok());
    wait_native_settlement(&runtime, &coordinator);
    drop(runtime);
    server.stop_and_join();
}

#[test]
fn l52_lazy_reconnect_timeout_keeps_old_native_generation_owned() {
    let server =
        spawn_disconnect_during_second_ping_fake_server("l51_reconnect").expect("spawn fake pipe");
    let coordinator = RetirementCoordinator::new();
    coordinator.set_test_retirement_delay(Some(Duration::from_millis(450)));
    let backend = Arc::new(TestPipeTransportBackend::new(
        server.pipe_name(),
        Arc::clone(&coordinator),
    ));
    let config = ClientConfig::default()
        .with_request_timeout(Duration::from_millis(180))
        .unwrap()
        .with_cleanup_timeout(Duration::from_millis(40))
        .unwrap();
    let runtime = Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .unwrap();
    let client = runtime
        .block_on(Client::connect_with_backend(config, backend))
        .expect("initial fake-pipe connection");

    runtime.block_on(client.ping()).unwrap();
    let disconnected = runtime.block_on(client.ping()).unwrap_err();
    assert_eq!(
        disconnected.delivery_certainty(),
        DeliveryCertainty::MayHaveExecuted
    );

    let retiring_deadline = Instant::now() + Duration::from_secs(2);
    loop {
        if matches!(coordinator.snapshot().unwrap(), (None, Some(_), false)) {
            break;
        }
        assert!(
            Instant::now() < retiring_deadline,
            "old generation must retire"
        );
        std::thread::sleep(Duration::from_millis(5));
    }

    let started = Instant::now();
    let reconnect_error = runtime.block_on(client.ping()).unwrap_err();
    assert_eq!(
        reconnect_error.delivery_certainty(),
        DeliveryCertainty::NotSent
    );
    assert!(
        started.elapsed() < Duration::from_millis(300),
        "reconnect must not add cleanup_timeout after the request deadline"
    );
    assert!(matches!(
        coordinator.snapshot().unwrap(),
        (None, Some(_), false)
    ));

    wait_native_settlement(&runtime, &coordinator);
    runtime
        .block_on(client.shutdown())
        .expect("shutdown after actual retirement settles");
    drop(client);
    drop(runtime);
    server.stop_and_join();
}

#[test]
fn l53_worker_loss_at_native_submission_boundary_stays_not_sent() {
    let (server, seen_rx) =
        spawn_pending_read_fake_server("l52_worker_submission").expect("spawn fake pipe");
    let coordinator = RetirementCoordinator::new();
    let (entered_tx, entered_rx) = mpsc::sync_channel(1);
    let (release_tx, release_rx) = mpsc::sync_channel(1);
    let release_rx = Arc::new(Mutex::new(release_rx));
    let write_calls = Arc::new(AtomicUsize::new(0));
    let hook_release = Arc::clone(&release_rx);
    let hooks = TestOwnerHooks {
        write_call_counter: Some(Arc::clone(&write_calls)),
        on_before_native_submission: Some(Arc::new(move |_| {
            let _ = entered_tx.send(());
            let _ = hook_release
                .lock()
                .expect("submission hook receiver")
                .recv_timeout(Duration::from_secs(5));
        })),
        ..TestOwnerHooks::default()
    };
    let backend = Arc::new(TestPipeTransportBackend::new_with_hooks(
        server.pipe_name(),
        Arc::clone(&coordinator),
        hooks,
    ));
    let runtime = Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .expect("build Tokio runtime");
    let (client, worker, shared) = runtime
        .block_on(Client::connect_for_abort_test(
            ClientConfig::default(),
            backend,
        ))
        .expect("connect to isolated fake pipe");

    let request_client = client.clone();
    let request = runtime.spawn(async move { request_client.ping().await });
    entered_rx
        .recv_timeout(Duration::from_secs(3))
        .expect("native owner reaches pre-commit submission barrier");

    worker.abort();
    assert!(runtime.block_on(worker).unwrap_err().is_cancelled());
    let request_error = runtime.block_on(request).unwrap().unwrap_err();
    assert_eq!(*request_error.kind(), ErrorKind::WorkerLost);
    assert_eq!(
        request_error.delivery_certainty(),
        DeliveryCertainty::NotSent
    );
    assert_eq!(shared.lifecycle_status(), LifecycleStatus::WorkerLost);

    release_tx
        .send(())
        .expect("release native submission barrier");
    assert_eq!(write_calls.load(Ordering::Acquire), 0);
    assert!(
        seen_rx.try_recv().is_err(),
        "worker loss before commitment must submit no native command"
    );
    wait_native_settlement(&runtime, &coordinator);
    assert_eq!(coordinator.snapshot().unwrap(), (None, None, false));
    drop(client);
    drop(runtime);
    server.stop_and_join();
}

#[test]
fn l65_busy_observation_survives_async_startup_timeout() {
    let (srv, holder) = spawn_busy_connect_fake_server("l65_busy").unwrap();
    let coordinator = RetirementCoordinator::new();
    let backend = TestPipeTransportBackend::new_with_hooks(
        srv.pipe_name(),
        coordinator.clone(),
        TestOwnerHooks {
            on_busy_open: Some(Arc::new(|token| {
                // Hold publication until the async deadline wins.
                let stop = Instant::now() + Duration::from_secs(3);
                while !token.is_canceled() && Instant::now() < stop {
                    std::thread::sleep(Duration::from_millis(1));
                }
            })),
            ..Default::default()
        },
    );
    let rt = Builder::new_current_thread().enable_all().build().unwrap();
    let err = rt
        .block_on(Client::connect_with_backend(
            ClientConfig::new()
                .with_connect_timeout(Duration::from_millis(500))
                .unwrap(),
            Arc::new(backend),
        ))
        .unwrap_err();
    wait_native_settlement(&rt, &coordinator);
    drop(holder);
    srv.stop_and_join();
    assert_eq!(err.kind(), &ErrorKind::PipeBusy);
    assert_eq!(err.stage(), ErrorStage::Connect);
    assert_eq!(err.win32_code(), Some(231));
    assert_eq!(err.delivery_certainty(), DeliveryCertainty::NotSent);
}

#[test]
fn l66_deadline_triggered_prewrite_cancellation_preserves_timeout() {
    let (cancel_tx, cancel_rx) = mpsc::sync_channel(1);
    let (server, _) = spawn_pending_read_fake_server("l66_timeout").unwrap();
    let coordinator = RetirementCoordinator::new();
    let calls = Arc::new(AtomicUsize::new(0));
    let backend = TestPipeTransportBackend::new_with_hooks(
        server.pipe_name(),
        coordinator.clone(),
        TestOwnerHooks {
            write_call_counter: Some(calls.clone()),
            on_before_native_submission: Some(Arc::new(move |token| {
                let stop = Instant::now() + Duration::from_secs(3);
                while !token.is_canceled() && Instant::now() < stop {
                    std::thread::sleep(Duration::from_millis(1));
                }
                cancel_tx.send(token.is_canceled()).unwrap();
            })),
            ..Default::default()
        },
    );
    let rt = Builder::new_current_thread().enable_all().build().unwrap();
    let err = rt.block_on(async {
        let client = Client::connect_with_backend(
            ClientConfig::new()
                .with_request_timeout(Duration::from_millis(500))
                .unwrap(),
            Arc::new(backend),
        )
        .await
        .unwrap();
        let err = client.ping().await.unwrap_err();
        client.shutdown().await.unwrap();
        err
    });
    wait_native_settlement(&rt, &coordinator);
    server.stop_and_join();
    assert_eq!(calls.load(Ordering::Acquire), 0);
    assert!(cancel_rx.try_recv().unwrap());
    assert_eq!(err.stage(), ErrorStage::Write);
    assert_eq!(err.kind(), &ErrorKind::Timeout);
    assert_eq!(err.delivery_certainty(), DeliveryCertainty::NotSent);
}

#[test]
fn l56_late_native_exchange_poll_does_not_restart_delivery_grace() {
    let (server, _) = spawn_pending_read_fake_server("l56_delivery_grace").unwrap();
    let coordinator = RetirementCoordinator::new();
    let (entered_tx, entered_rx) = mpsc::sync_channel(1);
    let (release_tx, release_rx) = mpsc::sync_channel(1);
    let release_rx = Mutex::new(release_rx);
    let hooks = TestOwnerHooks {
        on_before_native_submission: Some(Arc::new(move |_| {
            let _ = entered_tx.send(());
            let _ = release_rx
                .lock()
                .unwrap()
                .recv_timeout(Duration::from_secs(5));
        })),
        ..TestOwnerHooks::default()
    };
    let backend = TestPipeTransportBackend::new_with_hooks(
        server.pipe_name(),
        Arc::clone(&coordinator),
        hooks,
    );
    let runtime = Builder::new_current_thread().enable_all().build().unwrap();
    let config = TransportConfig::default_provisional();
    let cancel = CancelSignal::new();
    runtime.block_on(async {
        let mut session = backend
            .connect_with_deadline(
                &config,
                tokio::time::Instant::now() + Duration::from_secs(2),
                &cancel,
            )
            .await
            .unwrap();
        let (reply_tx, _reply_rx) = tokio::sync::oneshot::channel();
        let slot = RequestSlot::new("IsAlive", reply_tx);
        assert!(slot.mark_enqueued());
        assert!(slot.try_claim_for_dispatch());
        let deadline = tokio::time::Instant::now() + Duration::from_millis(500);
        let request = encode_command(&Command::IsAlive, &config.limits).unwrap();
        let mut exchange =
            session.exchange_encoded(CommandId::Rc41, request, deadline, &cancel, slot);
        let mut cx = Context::from_waker(Waker::noop());
        assert!(exchange.as_mut().poll(&mut cx).is_pending());
        entered_rx.recv_timeout(Duration::from_secs(2)).unwrap();

        tokio::time::sleep_until(deadline + DEFAULT_CHANNEL_DELIVERY_GRACE).await;
        let Poll::Ready(Err(TransportError::DeadlineExceeded { certainty, .. })) =
            exchange.as_mut().poll(&mut cx)
        else {
            panic!(
                "late poll must return the original timeout without starting another grace wait"
            );
        };
        assert_eq!(certainty, DeliveryCertainty::NotSent);
        drop(exchange);
        release_tx.send(()).unwrap();
        session.retire().await.unwrap();
    });
    assert_eq!(coordinator.snapshot().unwrap(), (None, None, false));
    server.stop_and_join();
}

#[test]
#[ignore = "Opt-in Tier 2 public Client read-only smoke probe requiring an authorized running Soundpad instance"]
fn live_tier2_public_client_readonly_smoke() {
    let rt = Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("build current_thread Tokio runtime with timer driver");
    rt.block_on(async {
        let client = Client::connect()
            .await
            .expect("Client::connect() must succeed against authorized running Soundpad");
        client
            .ping()
            .await
            .expect("Client::ping() must succeed");
        let product_version = client
            .product_version()
            .await
            .expect("Client::product_version() must succeed");
        let rc_version = client
            .remote_control_version()
            .await
            .expect("Client::remote_control_version() must succeed");
        let is_trial = client
            .is_trial()
            .await
            .expect("Client::is_trial() must succeed on RC 1.1.2+ Soundpad");
        println!(
            "LIVE_M4_CLIENT_SMOKE product_version={product_version} rc_version={rc_version} is_trial={is_trial}"
        );
        client
            .shutdown()
            .await
            .expect("Client::shutdown() must cleanly settle");
    });
}
