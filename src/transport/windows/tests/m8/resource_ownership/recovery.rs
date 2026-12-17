//! P08/P09. Interrupt a large reply repeatedly without counting the peer's handles.
#![forbid(unsafe_code)]

use std::sync::{Mutex, mpsc};
use std::time::{Duration, Instant};

use super::*;
use crate::protocol::command::Command;
use crate::protocol::response::ParsedResponse;
use crate::test_support::m8_tests::recovery::read_disconnect;
use crate::transport::policy::{DEFAULT_READ_CHUNK_BYTES, TransportConfig};
use crate::transport::windows::engine::PipeConnection;
use crate::transport::windows::tests::fake_server::unique_test_pipe_name;
use crate::transport::windows::tests::m5_api::synthetic_list;
use crate::transport::windows::tests::m7_recovery::{REFRESH, wait_quiescent_handle_baseline};
use crate::{ErrorKind, Evidence, FramingKind, SoundIndex};

const SELECTOR: &str = "SOUNDPAD_M8_RESOURCE_RECOVERY";
const CYCLES: usize = 100;
// Each cycle also has one interrupted list and one explicit replacement getter.
const WRITES_PER_CYCLE: usize = REFRESH.len() + GETTERS.len() + 2;
const CHUNKS: usize = 16;
const ENTRIES: u32 = 1200;
const WAIT_MS: u32 = 5_000;

fn expect_request(pipe: &mut TestPipeServer, cancel: &ManualResetEvent, expected: &[u8]) {
    let actual = pipe
        .read_single_message(cancel, 128, WAIT_MS)
        .unwrap()
        .unwrap();
    assert_eq!(actual, expected);
}

// The read owner pauses between native submissions. A separate, short-lived
// test pipe lets the parent acknowledge the disconnect before the next read.
fn interrupt(control: &str) {
    let mut signal = PipeConnection::connect_to_test_pipe(
        control,
        TransportConfig::default_provisional(),
        &RetirementCoordinator::new(),
    )
    .unwrap();
    assert_eq!(
        signal.exchange(&Command::IsAlive).unwrap().parsed,
        ParsedResponse::Ack
    );
    signal.shutdown().unwrap();
}

async fn exercise(name: String, control: String) {
    let coordinator = RetirementCoordinator::new();
    let writes = Arc::new(AtomicUsize::new(0));
    let countdown = Arc::new(AtomicUsize::new(0));
    // Record settled continuations without blocking the owner on the observation channel.
    let (record, chunks) =
        mpsc::sync_channel(synthetic_list(ENTRIES).len() / DEFAULT_READ_CHUNK_BYTES);
    let (release, released) = mpsc::channel();
    drop(release);
    let hooks = TestOwnerHooks {
        write_call_counter: Some(writes.clone()),
        on_more_data_chunk: Some((record, Arc::new(Mutex::new(released)))),
        on_after_prepare_before_read: Some({
            let countdown = countdown.clone();
            Arc::new(move |_| {
                // Only the serialized owner decrements this counter.
                if countdown.load(Ordering::Acquire) != 0
                    && countdown.fetch_sub(1, Ordering::AcqRel) == 1
                {
                    interrupt(&control);
                }
            })
        }),
        ..TestOwnerHooks::default()
    };
    let backend = TestPipeTransportBackend::new_with_hooks(name, coordinator.clone(), hooks);
    let plan = Plan::parse("steam-paid", "4.0.35", "sustained", None).unwrap();
    let rc = RemoteControlVersion::new(1, 1, 2);
    let baseline = process_handle_count().unwrap();
    event(115, u64::from(baseline));
    let (client, worker, shared) =
        Client::connect_for_abort_test(ClientConfig::default(), Arc::new(backend))
            .await
            .unwrap();
    for cycle in 1..=CYCLES {
        event(116, cycle as u64);
        assert_eq!(
            coordinator.snapshot(),
            Ok((Some(cycle as u64), None, false))
        );
        let old = client.refresh_capabilities().await.unwrap();
        assert_eq!(
            old.snapshot().remote_control_version(),
            Evidence::Observed(rc)
        );
        assert_eq!(old.snapshot().edition(), Evidence::Observed(plan.edition));
        assert!(
            matches!(old.snapshot().product_version(), Evidence::Observed(v) if v.as_str() == plan.build)
        );
        sustained_batch(&client, &plan, rc).await.unwrap();
        assert!(client.is_current_capability_snapshot(old.snapshot()));
        assert!(process_handle_count().unwrap() > baseline);

        countdown.store(CHUNKS + 1, Ordering::Release);
        let loss = client.sound_list().await.unwrap_err();
        assert_eq!(countdown.load(Ordering::Acquire), 0);
        assert!(chunks.try_iter().eq([DEFAULT_READ_CHUNK_BYTES; CHUNKS]));
        assert!(read_disconnect(&loss));
        assert_eq!(
            loss.kind(),
            &ErrorKind::Framing(FramingKind::IncompleteMessage)
        );
        assert_eq!(loss.command(), Some("GetSoundlist"));
        assert!(!client.is_current_capability_snapshot(old.snapshot()));
        assert!(client.capability_snapshot().is_none());
        coordinator
            .wait_until_settled_by(Instant::now() + Duration::from_secs(3))
            .await
            .unwrap();
        assert_eq!(coordinator.snapshot(), Ok((None, None, false)));
        wait_quiescent_handle_baseline(baseline).await;
        assert_idle(shared.accounting_snapshot());
        assert_eq!(writes.load(Ordering::Acquire), cycle * WRITES_PER_CYCLE - 1);
        let settled = process_handle_count().unwrap();
        event(117, u64::from(settled));
        assert_eq!(settled, baseline);

        // Only this distinct getter may open the replacement generation.
        assert_eq!(client.product_version().await.unwrap().as_str(), plan.build);
        assert_eq!(
            coordinator.snapshot(),
            Ok((Some(cycle as u64 + 1), None, false))
        );
        assert!(!client.is_current_capability_snapshot(old.snapshot()));
        let fresh = client.capability_snapshot().unwrap();
        assert_eq!(fresh.remote_control_version(), Evidence::Unknown);
        assert_eq!(fresh.product_version(), Evidence::Unknown);
        assert_eq!(fresh.edition(), Evidence::Unknown);
        assert_eq!(writes.load(Ordering::Acquire), cycle * WRITES_PER_CYCLE);
    }

    // A different list command must still deliver the whole message on generation 101.
    drop(chunks);
    let list = client
        .sound_list_from(SoundIndex::try_new(1).unwrap())
        .await
        .unwrap();
    assert_eq!(list.sounds().len(), ENTRIES as usize);
    for (index, sound) in list.sounds().iter().enumerate() {
        assert_eq!(sound.index().get() as usize, index + 1);
    }
    assert_eq!(
        coordinator.snapshot(),
        Ok((Some(CYCLES as u64 + 1), None, false))
    );
    client.shutdown().await.unwrap();
    worker.await.unwrap();
    assert_eq!(coordinator.snapshot(), Ok((None, None, false)));
    assert_idle(shared.accounting_snapshot());
    wait_handle_baseline(baseline);
    let count = writes.load(Ordering::Acquire);
    assert_eq!(count, CYCLES * WRITES_PER_CYCLE + 1);
    event(118, count as u64);
    let settled = process_handle_count().unwrap();
    event(119, u64::from(settled));
    assert_eq!(settled, baseline);
}

#[test]
fn interrupted_lists_release_resources_before_reconnect() {
    if let Some(tokens) = child_mode(SELECTOR) {
        let (data, control) = tokens.to_str().unwrap().split_once(';').unwrap();
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
            .block_on(exercise(
                endpoint(data).unwrap(),
                endpoint(control).unwrap(),
            ));
        return;
    }

    let control_name = unique_test_pipe_name("p08");
    let mut control = TestPipeServer::create(&control_name, ServerPipeSpec::default()).unwrap();
    let xml = synthetic_list(ENTRIES);
    assert!(xml.len() > CHUNKS * DEFAULT_READ_CHUNK_BYTES);
    // The complete message must fit while the client holds the continuation.
    let spec = ServerPipeSpec {
        out_buffer_bytes: xml.len().try_into().unwrap(),
        ..ServerPipeSpec::default()
    };
    let peer = spawn_fake_server("p08", spec, move |pipe, cancel, stop, _| {
        assert!(pipe.accept_overlapped(cancel, 180_000).unwrap());
        for _ in 0..CYCLES {
            for (request, reply) in REFRESH {
                expect_request(pipe, cancel, request);
                pipe.write_single_message(cancel, reply, WAIT_MS).unwrap();
            }
            serve_batch(pipe, cancel);
            expect_request(pipe, cancel, b"GetSoundlist()");
            pipe.write_single_message(cancel, xml.as_bytes(), WAIT_MS)
                .unwrap();
            assert!(control.accept_overlapped(cancel, WAIT_MS).unwrap());
            expect_request(&mut control, cancel, b"IsAlive()");
            pipe.disconnect();
            control
                .write_single_message(cancel, b"R-200", WAIT_MS)
                .unwrap();
            assert!(pipe.accept_overlapped(cancel, WAIT_MS).unwrap());
            expect_request(pipe, cancel, b"GetVersion()");
            // The client has consumed the acknowledgement and closed the control pipe.
            control.disconnect();
            pipe.write_single_message(cancel, b"4.0.35", WAIT_MS)
                .unwrap();
        }
        expect_request(pipe, cancel, b"GetSoundlist(1)");
        pipe.write_single_message(cancel, xml.as_bytes(), WAIT_MS)
            .unwrap();
        while !stop.load(Ordering::Acquire) {
            let _ = cancel.wait_bounded(50);
        }
    })
    .unwrap();
    let tokens = format!("{};{}", token(peer.pipe_name()), token(&control_name));
    isolated(
        "transport::windows::tests::m8::resource_ownership::recovery::interrupted_lists_release_resources_before_reconnect",
        (SELECTOR, &tokens),
        NATIVE_BUDGET,
    );
    peer.stop_and_join();
}
