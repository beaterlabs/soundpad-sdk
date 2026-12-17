//! Sustained recovery through real Win32 I/O against isolated synthetic peers.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use crate::client::tests::m7_recovery::{COHORTS, CYCLES, Fault, assert_failure};
use crate::test_support::watchdog::{NATIVE_BUDGET, event, isolated};
use crate::transport::policy::DEFAULT_READ_CHUNK_BYTES;
use crate::transport::windows::{engine::TestOwnerHooks, retirement::RetirementCoordinator};
use crate::{Client, ClientConfig, Evidence};

use super::fake_server::{
    TestPipeTransportBackend, process_handle_count, spawn_fake_server, wait_handle_baseline,
};
use super::ffi::ServerPipeSpec;

const PIPE_WAIT: u32 = 5_000;
const WAIT: Duration = Duration::from_secs(3);
const CAP: usize = 8_192;
pub(super) const REFRESH: [(&[u8], &[u8]); 3] = [
    (b"GetRemoteControlVersion()", b"1.1.2"),
    (b"GetVersion()", b"4.0.35"),
    (b"IsTrial()", b"0"),
];

pub(super) async fn wait_quiescent_handle_baseline(expected: u32) {
    // Native settlement releases I/O storage first. The worker must still be
    // polled to finish retirement and clear its cancellation hook. A blocking
    // wait on this current-thread runtime would retain those handles itself.
    let deadline = tokio::time::Instant::now() + Duration::from_secs(1);
    let first = process_handle_count().unwrap();
    let mut observed = first;
    while observed != expected && tokio::time::Instant::now() < deadline {
        tokio::time::sleep(Duration::from_millis(5)).await;
        observed = process_handle_count().unwrap();
    }
    if first != expected {
        event(55, u64::from(expected));
        event(56, u64::from(first));
    }
    assert_eq!(observed, expected);
}

async fn exercise(fault: Fault, cycle: usize) {
    let (unsolicited_tx, unsolicited_rx) = mpsc::sync_channel(1);
    let (chunk_tx, chunk_rx) = mpsc::sync_channel(1);
    let (continue_tx, continue_rx) = mpsc::sync_channel(1);
    let (fault_seen_tx, fault_seen_rx) = mpsc::sync_channel(1);
    let (start_tx, start_rx) = mpsc::sync_channel(1);
    let (ready_tx, ready_rx) = mpsc::sync_channel(1);
    let (replacement_tx, replacement_rx) = mpsc::sync_channel(1);
    let mutation = format!("fault-{cycle}");
    let command = format!("DoSearch(\"{mutation}\")").into_bytes();
    let expected = command.clone();
    let server = spawn_fake_server(
        "m7_recovery",
        ServerPipeSpec::default(),
        move |pipe, cancel, stop, obs| {
            let receive = |pipe: &mut super::ffi::TestPipeServer, expected: &[u8]| {
                let got = pipe.read_single_message(cancel, 4_096, PIPE_WAIT).unwrap();
                if got.is_none() {
                    // A cancelled read during unwind can be secondary to a client failure.
                    event(106, u64::from(stop.load(Ordering::Acquire)));
                }
                let got = got.unwrap();
                assert_eq!(got, expected);
                obs.lock().unwrap().received_messages.push(got);
            };
            start_rx.recv_timeout(WAIT).unwrap();
            assert!(pipe.accept_overlapped(cancel, PIPE_WAIT).unwrap());
            for (request, reply) in REFRESH {
                receive(pipe, request);
                pipe.write_single_message(cancel, reply, PIPE_WAIT).unwrap();
            }
            if fault != Fault::BeforeWrite {
                receive(pipe, &expected);
            }
            match fault {
                Fault::BeforeWrite => {
                    pipe.write_single_message(cancel, b"unsolicited", PIPE_WAIT)
                        .unwrap();
                    unsolicited_tx.send(()).unwrap();
                    fault_seen_rx.recv_timeout(WAIT).unwrap();
                }
                Fault::AfterWrite => {}
                Fault::Partial => {
                    pipe.write_single_message(cancel, &vec![b'x'; CAP - 1], PIPE_WAIT)
                        .unwrap();
                    assert_eq!(
                        chunk_rx.recv_timeout(WAIT).unwrap(),
                        DEFAULT_READ_CHUNK_BYTES
                    );
                }
                Fault::Deadline => fault_seen_rx.recv_timeout(WAIT).unwrap(),
                Fault::OverCap => {
                    pipe.write_single_message(cancel, &vec![b'x'; CAP + 1], PIPE_WAIT)
                        .unwrap();
                    fault_seen_rx.recv_timeout(WAIT).unwrap();
                }
            }
            pipe.disconnect();
            if fault == Fault::Partial {
                continue_tx.send(()).unwrap();
            }
            ready_tx.send(()).unwrap();
            replacement_rx.recv_timeout(WAIT).unwrap();
            assert!(pipe.accept_overlapped(cancel, PIPE_WAIT).unwrap());
            receive(pipe, b"IsAlive()");
            pipe.write_single_message(cancel, b"R-200", PIPE_WAIT)
                .unwrap();
            while !stop.load(Ordering::Acquire) {
                let _ = cancel.wait_bounded(50);
            }
        },
    )
    .unwrap();
    let coordinator = RetirementCoordinator::new();
    let writes = Arc::new(AtomicUsize::new(0));
    let config = ClientConfig::default()
        .with_max_response_bytes(CAP)
        .unwrap()
        .with_request_timeout(if fault == Fault::Deadline {
            Duration::from_millis(200)
        } else {
            WAIT
        })
        .unwrap();
    let backend = TestPipeTransportBackend::new_with_hooks(
        server.pipe_name(),
        coordinator.clone(),
        TestOwnerHooks {
            write_call_counter: Some(writes.clone()),
            on_more_data_chunk: (fault == Fault::Partial)
                .then(|| (chunk_tx, Arc::new(Mutex::new(continue_rx)))),
            ..TestOwnerHooks::default()
        },
    );
    let baseline = process_handle_count().unwrap();
    start_tx.send(()).unwrap();
    let (client, worker, shared) = Client::connect_for_abort_test(config, Arc::new(backend))
        .await
        .unwrap();
    let initial = coordinator.snapshot().unwrap().0.unwrap();
    let caps = client.refresh_capabilities().await.unwrap();
    if fault == Fault::BeforeWrite {
        unsolicited_rx.recv_timeout(WAIT).unwrap();
    }
    event(52, cycle as u64);
    let err = client.search(&mutation).await.unwrap_err();
    assert_failure(fault, &err);
    if matches!(fault, Fault::BeforeWrite | Fault::Deadline | Fault::OverCap) {
        fault_seen_tx.send(()).unwrap();
    }
    assert!(client.capability_snapshot().is_none());
    assert!(!client.is_current_capability_snapshot(caps.snapshot()));
    coordinator
        .wait_until_settled_by(Instant::now() + WAIT)
        .await
        .unwrap();
    assert_eq!(coordinator.snapshot(), Ok((None, None, false)));
    ready_rx.recv_timeout(WAIT).unwrap();
    wait_quiescent_handle_baseline(baseline).await;
    replacement_tx.send(()).unwrap();
    let ping_started = Instant::now();
    client
        .ping()
        .await
        .inspect_err(|error| {
            for (phase, value) in super::recovery_trace::ping_failure(
                error,
                ping_started.elapsed(),
                writes.load(Ordering::Acquire),
            ) {
                event(phase, value);
            }
        })
        .unwrap();
    assert!(coordinator.snapshot().unwrap().0.unwrap() > initial);
    let fresh = client.capability_snapshot().unwrap();
    assert_eq!(fresh.remote_control_version(), Evidence::Unknown);
    assert_eq!(fresh.edition(), Evidence::Unknown);
    client.shutdown().await.unwrap();
    worker.await.unwrap();
    let queue = shared.accounting_snapshot();
    assert_eq!(
        (
            queue.reserved_slots,
            queue.queued_len,
            queue.active_capacity_bytes
        ),
        (0, 0, 0)
    );
    assert_eq!(coordinator.snapshot(), Ok((None, None, false)));
    wait_handle_baseline(baseline);
    let mut wire: Vec<_> = REFRESH.iter().map(|(req, _)| req.to_vec()).collect();
    if fault != Fault::BeforeWrite {
        wire.push(command);
    }
    wire.push(b"IsAlive()".to_vec());
    assert_eq!(server.observation().received_messages, wire);
    assert_eq!(writes.load(Ordering::Acquire), wire.len());
    server.stop_and_join();
}

#[test]
fn m7_recovery_native_one_hundred_cycles() {
    const CHILD: &str = "SOUNDPAD_M7_NATIVE_RECOVERY";
    if crate::test_support::watchdog::child_mode(CHILD).is_none() {
        isolated(
            "transport::windows::tests::m7_recovery::m7_recovery_native_one_hundred_cycles",
            (CHILD, "1"),
            NATIVE_BUDGET,
        );
        return;
    }
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(async {
            for (cycle, fault) in COHORTS
                .into_iter()
                .flat_map(|fault| std::iter::repeat_n(fault, CYCLES))
                .enumerate()
            {
                event(51, cycle as u64);
                exercise(fault, cycle).await;
            }
        });
}

#[test]
fn m7_recovery_native_reuses_one_client_through_one_hundred_generations() {
    const CHILD: &str = "SOUNDPAD_M7_NATIVE_GENERATIONS";
    if crate::test_support::watchdog::child_mode(CHILD).is_none() {
        isolated(
            "transport::windows::tests::m7_recovery::m7_recovery_native_reuses_one_client_through_one_hundred_generations",
            (CHILD, "1"),
            NATIVE_BUDGET,
        );
        return;
    }
    const COUNT: usize = CYCLES * COHORTS.len();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let (permit, allowed) = mpsc::sync_channel(1);
    let (done, ready) = mpsc::sync_channel(1);
    let server = spawn_fake_server(
        "m7_generations",
        ServerPipeSpec::default(),
        move |pipe, cancel, stop, obs| {
            for i in 0..=COUNT {
                allowed.recv_timeout(WAIT).unwrap();
                assert!(pipe.accept_overlapped(cancel, PIPE_WAIT).unwrap());
                let msg = pipe
                    .read_single_message(cancel, 4_096, PIPE_WAIT)
                    .unwrap()
                    .unwrap();
                obs.lock().unwrap().received_messages.push(msg);
                if i < COUNT {
                    pipe.disconnect();
                    done.send(()).unwrap();
                } else {
                    pipe.write_single_message(cancel, b"R-200", PIPE_WAIT)
                        .unwrap();
                }
            }
            while !stop.load(Ordering::Acquire) {
                let _ = cancel.wait_bounded(50);
            }
        },
    )
    .unwrap();
    let coordinator = RetirementCoordinator::new();
    let writes = Arc::new(AtomicUsize::new(0));
    let backend = TestPipeTransportBackend::new_with_hooks(
        server.pipe_name(),
        coordinator.clone(),
        TestOwnerHooks {
            write_call_counter: Some(writes.clone()),
            ..TestOwnerHooks::default()
        },
    );
    let baseline = process_handle_count().unwrap();
    permit.send(()).unwrap();
    runtime.block_on(async {
        let (client, worker, _) =
            Client::connect_for_abort_test(ClientConfig::default(), Arc::new(backend))
                .await
                .unwrap();
        assert_eq!(coordinator.snapshot().unwrap().0, Some(1));
        for i in 0..COUNT {
            event(57, i as u64);
            assert_failure(
                Fault::AfterWrite,
                &client
                    .search(&format!("m7-generation-{i}"))
                    .await
                    .unwrap_err(),
            );
            assert!(client.capability_snapshot().is_none());
            coordinator
                .wait_until_settled_by(Instant::now() + WAIT)
                .await
                .unwrap();
            assert_eq!(coordinator.snapshot(), Ok((None, None, false)));
            ready.recv_timeout(WAIT).unwrap();
            wait_quiescent_handle_baseline(baseline).await;
            assert_eq!(writes.load(Ordering::Acquire), i + 1);
            permit.send(()).unwrap();
        }
        client.ping().await.unwrap();
        assert_eq!(coordinator.snapshot().unwrap().0, Some(101));
        assert_eq!(
            client.capability_snapshot().unwrap().edition(),
            Evidence::Unknown
        );
        client.shutdown().await.unwrap();
        worker.await.unwrap();
        assert_eq!(coordinator.snapshot(), Ok((None, None, false)));
        wait_handle_baseline(baseline);
        assert_eq!(writes.load(Ordering::Acquire), COUNT + 1);
        let expected: Vec<_> = (0..COUNT)
            .map(|i| format!("DoSearch(\"m7-generation-{i}\")").into_bytes())
            .chain([b"IsAlive()".to_vec()])
            .collect();
        assert_eq!(server.observation().received_messages, expected);
    });
    server.stop_and_join();
}
