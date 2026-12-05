//! Windows native overlapped fake-pipe runtime teardown, dormant handle
//! drop, worker abort, controlled panic, startup destruction tests
//! (`L19`, `L20`, `L21a`, `L32`, `L35`), and opt-in public `Client` live smoke probe.

#![forbid(unsafe_code)]

use core::sync::atomic::Ordering;
use core::time::Duration;
use std::sync::Arc;
use std::time::Instant;

use tokio::runtime::Builder;

use crate::client::state::{ClientShared, LifecycleStatus};
use crate::client::worker::WorkerTaskFuture;
use crate::error::{DeliveryCertainty, ErrorKind};
use crate::transport::windows::retirement::RetirementCoordinator;
use crate::transport::windows::tests::fake_server::{
    TestPipeTransportBackend, process_handle_count, spawn_busy_connect_fake_server,
    spawn_lifecycle_fake_server, spawn_pending_read_fake_server,
};
use crate::{Client, ClientConfig};

const CHILD_ENV: &str = "SOUNDPAD_SDK_CLIENT_CHILD";

fn run_in_isolated_subprocess(test_full_name: &str, child_id: &str) {
    if std::env::var_os(CHILD_ENV).is_some() {
        return;
    }
    let trimmed = test_full_name
        .strip_prefix("soundpad_sdk::")
        .unwrap_or(test_full_name);
    let exe = std::env::current_exe().expect("locate current test executable");
    let out = std::process::Command::new(exe)
        .env(CHILD_ENV, child_id)
        .arg("--exact")
        .arg(trimmed)
        .arg("--nocapture")
        .output()
        .expect("spawn isolated client child process");
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        out.status.success(),
        "isolated client child {child_id} failed (status: {:?})\nstdout:\n{stdout}\nstderr:\n{stderr}",
        out.status
    );
    assert!(
        stdout.contains("running 1 test"),
        "isolated child {child_id} did not execute `--exact {trimmed}` cleanly\nstdout:\n{stdout}\nstderr:\n{stderr}"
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
    if std::env::var_os(CHILD_ENV).is_none() {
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
    if std::env::var_os(CHILD_ENV).is_none() {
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
    if std::env::var_os(CHILD_ENV).is_none() {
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
    if std::env::var_os(CHILD_ENV).is_none() {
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
