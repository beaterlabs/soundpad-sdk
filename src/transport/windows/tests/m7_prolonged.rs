//! Native owner holds independent of the worker and caller cleanup deadlines.

use std::future::Future;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::task::{Context, Waker};
use std::time::{Duration, Instant};

use crate::error::{TransportError, TransportStage};
use crate::protocol::command::Command;
use crate::test_support::watchdog::{NATIVE_BUDGET, event, isolated};
use crate::transport::policy::TransportConfig;
use crate::transport::windows::{
    PipeConnection, engine::TestOwnerHooks, retirement::RetirementCoordinator,
};
use crate::{Client, ClientConfig, DeliveryCertainty, ErrorKind};

use super::fake_server::{
    TestPipeTransportBackend, process_handle_count, spawn_fake_server,
    spawn_pending_read_fake_server, wait_handle_baseline,
};
use super::ffi::ServerPipeSpec;

const WAIT: Duration = Duration::from_secs(3);

#[test]
fn m7_prolonged_peer_receipt_can_precede_native_read() {
    let (server, seen) = spawn_pending_read_fake_server("m7_pre_read").unwrap();
    let seen = Mutex::new(seen);
    let (pending, read_pending) = mpsc::sync_channel(1);
    let (blocked, entered) = mpsc::sync_channel(1);
    let (release, drain) = mpsc::sync_channel(1);
    release.send(()).unwrap();
    let coordinator = RetirementCoordinator::new();
    let mut connection = PipeConnection::connect_for_test(
        server.pipe_name(),
        TransportConfig::default_provisional(),
        &coordinator,
        None,
        TestOwnerHooks {
            on_after_prepare_before_read: Some(Arc::new(move |token| {
                assert_eq!(
                    seen.lock().unwrap().recv_timeout(WAIT).unwrap(),
                    b"IsAlive()"
                );
                token.cancel();
            })),
            on_read_pending: Some(pending),
            on_cancel_before_drain: Some((blocked, Arc::new(Mutex::new(drain)))),
            ..TestOwnerHooks::default()
        },
    )
    .unwrap();
    assert!(matches!(
        connection.exchange(&Command::IsAlive),
        Err(TransportError::Cancelled {
            stage: TransportStage::Read,
            certainty: DeliveryCertainty::MayHaveExecuted,
        })
    ));
    connection.shutdown().unwrap();
    assert_eq!(coordinator.snapshot(), Ok((None, None, false)));
    assert!(read_pending.try_recv().is_err());
    assert!(entered.try_recv().is_err());
    server.stop_and_join();
}

#[test]
fn m7_prolonged_owner_outlives_both_runtime_flavors() {
    const CHILD: &str = "SOUNDPAD_M7_ABANDONED_OWNER";
    if crate::test_support::watchdog::child_mode(CHILD).is_none() {
        isolated(
            "transport::windows::tests::m7_prolonged::m7_prolonged_owner_outlives_both_runtime_flavors",
            (CHILD, "1"),
            NATIVE_BUDGET,
        );
        return;
    }
    let observer = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    for multithread in [false, true] {
        let baseline = process_handle_count().unwrap();
        let mut builder = if multithread {
            let mut builder = tokio::runtime::Builder::new_multi_thread();
            builder.worker_threads(2);
            builder
        } else {
            tokio::runtime::Builder::new_current_thread()
        };
        let runtime = builder.enable_all().build().unwrap();
        let (server, seen) = spawn_pending_read_fake_server("m7_abandoned").unwrap();
        let coordinator = RetirementCoordinator::new();
        let writes = Arc::new(AtomicUsize::new(0));
        let (pending, read_pending) = mpsc::sync_channel(1);
        let (blocked, entered) = mpsc::sync_channel(1);
        let (release, drain) = mpsc::sync_channel(1);
        let backend = TestPipeTransportBackend::new_with_hooks(
            server.pipe_name(),
            coordinator.clone(),
            TestOwnerHooks {
                write_call_counter: Some(writes.clone()),
                on_read_pending: Some(pending),
                on_cancel_before_drain: Some((blocked, Arc::new(Mutex::new(drain)))),
                ..TestOwnerHooks::default()
            },
        );
        let client = runtime
            .block_on(Client::connect_with_backend(
                ClientConfig::default(),
                Arc::new(backend),
            ))
            .unwrap();
        let mut request = Box::pin(client.ping());
        runtime.block_on(async {
            assert!(
                request
                    .as_mut()
                    .poll(&mut Context::from_waker(Waker::noop()))
                    .is_pending()
            );
            let bytes = tokio::time::timeout(WAIT, async {
                loop {
                    if let Ok(bytes) = seen.try_recv() {
                        return bytes;
                    }
                    tokio::time::sleep(Duration::from_millis(1)).await;
                }
            })
            .await
            .unwrap();
            assert_eq!(bytes, b"IsAlive()");
        });
        read_pending
            .recv_timeout(WAIT)
            .expect("native read pending before runtime drop");
        drop(runtime);
        entered.recv_timeout(WAIT).unwrap();
        let (active, retiring, poisoned) = coordinator.snapshot().unwrap();
        assert!(active.is_some() || retiring.is_some());
        assert!(!poisoned);
        assert!(client.capability_snapshot().is_none());
        let terminal = observer
            .block_on(async { tokio::time::timeout(WAIT, request).await.unwrap() })
            .unwrap_err();
        assert_eq!(*terminal.kind(), ErrorKind::WorkerLost);
        assert_eq!(
            terminal.delivery_certainty(),
            DeliveryCertainty::MayHaveExecuted
        );
        release.send(()).unwrap();
        observer
            .block_on(coordinator.wait_until_settled_by(Instant::now() + WAIT))
            .unwrap();
        assert_eq!(coordinator.snapshot(), Ok((None, None, false)));
        assert_eq!(writes.load(Ordering::Acquire), 1);
        assert!(seen.try_recv().is_err());
        server.stop_and_join();
        wait_handle_baseline(baseline);
    }
}

#[test]
fn m7_prolonged_t17_idle_control() {
    const CHILD: &str = "SOUNDPAD_M7_T17_CONTROL";
    if crate::test_support::watchdog::child_mode(CHILD).is_none() {
        isolated(
            "transport::windows::tests::m7_prolonged::m7_prolonged_t17_idle_control",
            (CHILD, "1"),
            NATIVE_BUDGET,
        );
        return;
    }
    let before_server = process_handle_count().unwrap();
    let (tx, parked) = mpsc::sync_channel(1);
    let server = spawn_fake_server(
        "m7_idle",
        ServerPipeSpec::default(),
        move |_, cancel, stop, _| {
            tx.send(()).unwrap();
            while !stop.load(Ordering::Acquire) {
                let _ = cancel.wait_bounded(50);
            }
        },
    )
    .unwrap();
    parked.recv_timeout(WAIT).unwrap();
    let idle = process_handle_count().unwrap();
    event(63, u64::from(idle));
    for _ in 0..20 {
        std::thread::sleep(Duration::from_millis(10));
        assert_eq!(process_handle_count().unwrap(), idle);
    }
    server.stop_and_join();
    event(64, u64::from(before_server));
    wait_handle_baseline(before_server);
}

#[test]
fn m7_prolonged_native_cleanup_both_sides_of_deadline() {
    const CHILD: &str = "SOUNDPAD_M7_PROLONGED";
    if crate::test_support::watchdog::child_mode(CHILD).is_none() {
        isolated(
            "transport::windows::tests::m7_prolonged::m7_prolonged_native_cleanup_both_sides_of_deadline",
            (CHILD, "1"),
            NATIVE_BUDGET,
        );
        return;
    }
    for late in [false, true] {
        event(60, u64::from(late));
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .unwrap();
        let baseline = process_handle_count().unwrap();
        let (server, seen) = spawn_pending_read_fake_server("m7_prolonged").unwrap();
        let coordinator = RetirementCoordinator::new();
        let (pending, read_pending) = mpsc::sync_channel(1);
        let (blocked, entered) = mpsc::sync_channel(1);
        let (release, drain) = mpsc::sync_channel(1);
        let writes = Arc::new(AtomicUsize::new(0));
        let backend = TestPipeTransportBackend::new_with_hooks(
            server.pipe_name(),
            coordinator.clone(),
            TestOwnerHooks {
                write_call_counter: Some(writes.clone()),
                on_read_pending: Some(pending),
                on_cancel_before_drain: Some((blocked, Arc::new(Mutex::new(drain)))),
                ..TestOwnerHooks::default()
            },
        );
        let config = ClientConfig::default()
            .with_cleanup_timeout(if late {
                Duration::from_millis(300)
            } else {
                WAIT
            })
            .unwrap();
        let (client, worker, _) = runtime
            .block_on(Client::connect_for_abort_test(config, Arc::new(backend)))
            .unwrap();
        let command = client.clone();
        let active = runtime.spawn(async move { command.ping().await });
        assert_eq!(seen.recv_timeout(WAIT).unwrap(), b"IsAlive()");
        read_pending
            .recv_timeout(WAIT)
            .expect("native read pending before shutdown");
        event(65, u64::from(late));
        let caller = client.clone();
        let shutdown = runtime.spawn(async move { caller.shutdown().await });
        entered.recv_timeout(WAIT).unwrap();
        event(61, u64::from(late));
        let (active_gen, retiring_gen, poisoned) = coordinator.snapshot().unwrap();
        assert!(active_gen.is_some() || retiring_gen.is_some());
        assert!(!poisoned);
        assert!(client.capability_snapshot().is_none());
        if late {
            let timeout = runtime.block_on(shutdown).unwrap().unwrap_err();
            assert_eq!(*timeout.kind(), ErrorKind::CleanupTimedOut);
            assert_eq!(
                *runtime.block_on(client.shutdown()).unwrap_err().kind(),
                ErrorKind::CleanupTimedOut
            );
            let (active_gen, retiring_gen, _) = coordinator.snapshot().unwrap();
            assert!(
                active_gen.is_some() || retiring_gen.is_some(),
                "late shutdown must leave outstanding owner fenced"
            );
            event(62, 1);
            release.send(()).unwrap();
        } else {
            release.send(()).unwrap();
            runtime.block_on(shutdown).unwrap().unwrap();
        }
        let request = runtime.block_on(active).unwrap().unwrap_err();
        assert_eq!(
            request.delivery_certainty(),
            DeliveryCertainty::MayHaveExecuted
        );
        assert_eq!(*request.kind(), ErrorKind::Cancelled);
        runtime.block_on(worker).unwrap();
        runtime
            .block_on(coordinator.wait_until_settled_by(Instant::now() + WAIT))
            .unwrap();
        assert_eq!(coordinator.snapshot(), Ok((None, None, false)));
        assert_eq!(writes.load(Ordering::Acquire), 1);
        assert!(seen.try_recv().is_err());
        server.stop_and_join();
        wait_handle_baseline(baseline);
    }
}
