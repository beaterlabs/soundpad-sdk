//! Native counterpart of the portable 1,000-call workload.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::client::tests::m7_workload::{M7_SCHEDULES, assert_wire, response, run_mix};
use crate::test_support::watchdog::{NATIVE_BUDGET, event, isolated};
use crate::transport::windows::{engine::TestOwnerHooks, retirement::RetirementCoordinator};
use crate::{Client, ClientConfig};

use super::fake_server::{
    TestPipeTransportBackend, process_handle_count, spawn_fake_server, wait_handle_baseline,
};
use super::ffi::ServerPipeSpec;

#[test]
fn m7_workload_native_mixed_calls() {
    const CHILD: &str = "SOUNDPAD_M7_NATIVE_MIX";
    if crate::test_support::watchdog::child_mode(CHILD).is_none() {
        isolated(
            "transport::windows::tests::m7_workload::m7_workload_native_mixed_calls",
            (CHILD, "1"),
            NATIVE_BUDGET,
        );
        return;
    }
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    runtime.block_on(async {
        for schedule in M7_SCHEDULES {
            let server = spawn_fake_server(
                "m7_mix",
                ServerPipeSpec::default(),
                |pipe, cancel, stop, obs| {
                    assert!(pipe.accept_overlapped(cancel, 5_000).unwrap());
                    let titles = AtomicUsize::new(0);
                    for _ in 0..1_100 {
                        let req = pipe
                            .read_single_message(cancel, 4_096, 5_000)
                            .unwrap()
                            .unwrap();
                        let reply = response(&req, &titles);
                        obs.lock().unwrap().received_messages.push(req);
                        pipe.write_single_message(cancel, &reply, 5_000).unwrap();
                    }
                    while !stop.load(Ordering::Acquire) {
                        let _ = cancel.wait_bounded(50);
                    }
                },
            )
            .unwrap();
            let coordinator = RetirementCoordinator::new();
            let writes = Arc::new(AtomicUsize::new(0));
            let peak_handles = Arc::new(AtomicUsize::new(0));
            let sampled = peak_handles.clone();
            let backend = TestPipeTransportBackend::new_with_hooks(
                server.pipe_name(),
                coordinator.clone(),
                TestOwnerHooks {
                    write_call_counter: Some(writes.clone()),
                    on_before_native_submission: Some(Arc::new(move |_| {
                        sampled
                            .fetch_max(process_handle_count().unwrap() as usize, Ordering::Relaxed);
                    })),
                    ..TestOwnerHooks::default()
                },
            );
            let baseline = process_handle_count().unwrap();
            assert_eq!(coordinator.snapshot(), Ok((None, None, false)));
            let (client, worker, _) =
                Client::connect_for_abort_test(ClientConfig::default(), Arc::new(backend))
                    .await
                    .unwrap();
            assert!(coordinator.snapshot().unwrap().0.is_some());
            event(42, u64::from(process_handle_count().unwrap()));
            run_mix(&client, schedule).await;
            worker.await.unwrap();
            assert_eq!(coordinator.snapshot(), Ok((None, None, false)));
            // The fake peer stays alive at both samples.
            wait_handle_baseline(baseline);
            let settled = process_handle_count().unwrap();
            event(43, u64::from(baseline));
            event(44, u64::from(settled));
            let peak = peak_handles.load(Ordering::Relaxed);
            assert!(peak > baseline as usize);
            event(45, peak as u64);
            assert_eq!(settled, baseline);
            assert_eq!(writes.load(Ordering::Acquire), 1_100);
            assert_wire(server.observation().received_messages);
            server.stop_and_join();
        }
    });
}
