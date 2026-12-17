//! P08/P09. Interrupt a large reply repeatedly without counting the peer's handles.
#![forbid(unsafe_code)]

use std::sync::{Mutex, mpsc};
use std::task::{Context, Poll, Waker};
use std::time::{Duration, Instant};

use tokio::sync::Notify;
use tokio::task::JoinSet;

use super::*;
use crate::protocol::command::Command;
use crate::protocol::limits::ProtocolLimits;
use crate::protocol::response::ParsedResponse;
use crate::test_support::m8_tests::recovery::read_disconnect;
use crate::transport::policy::{DEFAULT_READ_CHUNK_BYTES, TransportConfig};
use crate::transport::windows::engine::PipeConnection;
use crate::transport::windows::tests::fake_server::unique_test_pipe_name;
use crate::transport::windows::tests::m5_api::synthetic_list;
use crate::transport::windows::tests::m7_recovery::{REFRESH, wait_quiescent_handle_baseline};
use crate::{DeliveryCertainty, Error, ErrorKind, ErrorStage, Evidence, FramingKind, SoundIndex};

const SELECTOR: &str = "SOUNDPAD_M8_RESOURCE_RECOVERY";
const CYCLES: usize = 100;
// Each cycle also has one interrupted list and one explicit replacement getter.
const WRITES_PER_CYCLE: usize = REFRESH.len() + GETTERS.len() + 2;
const CHUNKS: usize = 16;
const ENTRIES: u32 = 1200;
const WAIT_MS: u32 = 5_000;
const QUEUE_WAIT: Duration = Duration::from_secs(5);
const QUEUE_SLOTS: usize = 32;

#[derive(Clone, Copy)]
enum Load {
    NoBacklog,
    FullQueue,
}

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

fn assert_unsent(error: Error, kind: ErrorKind, command: &str) {
    assert_eq!(*error.kind(), kind);
    assert_eq!(error.stage(), ErrorStage::Queue);
    assert_eq!(error.delivery_certainty(), DeliveryCertainty::NotSent);
    assert_eq!(error.command(), Some(command));
    assert_eq!(error.win32_code(), None);
}

async fn interrupt_with_full_queue(
    client: &Client,
    paused: &Notify,
    resume: &mpsc::SyncSender<()>,
) -> (Error, usize) {
    const TERM_BYTES: usize = 4096;
    let shared = client.shared_for_test();
    let epoch = shared.accounting_snapshot().accepting_epoch;
    let reader = client.clone();
    let active = tokio::spawn(async move { reader.sound_list().await });
    paused.notified().await;

    // Keep all callers live through the disconnect. Neither queued command
    // appears in the peer's script, including on the replacement connection.
    let mut callers = JoinSet::new();
    for slot in 0..QUEUE_SLOTS {
        let caller = client.clone();
        callers.spawn(async move {
            if slot % 2 == 0 {
                (
                    "DoSearch",
                    caller.search(&"x".repeat(TERM_BYTES)).await.unwrap_err(),
                )
            } else {
                ("GetVolume", caller.volume().await.unwrap_err())
            }
        });
    }
    // Wait for actual admission under the enclosing timeout. Each task
    // registers its own waker while the native owner holds the next read.
    let full = loop {
        let state = shared.accounting_snapshot();
        if state.queued_len == QUEUE_SLOTS {
            break state;
        }
        tokio::task::yield_now().await;
    };
    assert_eq!(full.accepting_epoch, epoch);
    assert!(full.active_in_flight);
    assert_eq!(full.active_bytes, b"GetSoundlist()".len());
    assert!(
        (full.active_bytes..=ProtocolLimits::DEFAULT_MAX_REQUEST_BYTES)
            .contains(&full.active_capacity_bytes)
    );
    assert_eq!(full.reserved_slots, 0);
    assert_eq!(full.reserved_bytes, 0);
    assert_eq!(full.abandoned_in_queue, 0);
    let pair_bytes = br#"DoSearch("")"#.len() + TERM_BYTES + b"GetVolume()".len();
    assert_eq!(full.queued_bytes, (QUEUE_SLOTS / 2) * pair_bytes);
    let queue_limit = QUEUE_SLOTS * ProtocolLimits::DEFAULT_MAX_REQUEST_BYTES;
    assert!((full.queued_bytes..=queue_limit).contains(&full.queued_capacity_bytes));

    let mut extra = std::pin::pin!(client.sound_file_count());
    let Poll::Ready(Err(error)) = extra.as_mut().poll(&mut Context::from_waker(Waker::noop()))
    else {
        panic!("overflow must fail on the first poll");
    };
    assert_unsent(error, ErrorKind::QueueFull, "GetSoundFileCount");
    assert_eq!(shared.accounting_snapshot(), full);
    resume.try_send(()).unwrap();

    let loss = active.await.unwrap().unwrap_err();
    let mut drained = 0;
    while let Some(result) = callers.join_next().await {
        let (command, error) = result.unwrap();
        assert_unsent(error, ErrorKind::ServerClosed, command);
        drained += 1;
    }
    assert_eq!(drained, QUEUE_SLOTS);
    assert_eq!(shared.accounting_snapshot().accepting_epoch, epoch + 1);
    (loss, drained)
}

async fn exercise(name: String, control: String, load: Load) {
    let coordinator = RetirementCoordinator::new();
    let writes = Arc::new(AtomicUsize::new(0));
    let countdown = Arc::new(AtomicUsize::new(0));
    // Record settled continuations without blocking the owner on the observation channel.
    let (record, chunks) =
        mpsc::sync_channel(synthetic_list(ENTRIES).len() / DEFAULT_READ_CHUNK_BYTES);
    let (release, released) = mpsc::channel();
    drop(release);
    let paused = Arc::new(Notify::new());
    let (resume, wait) = mpsc::sync_channel(1);
    let hooks = TestOwnerHooks {
        write_call_counter: Some(writes.clone()),
        on_more_data_chunk: Some((record, Arc::new(Mutex::new(released)))),
        on_after_prepare_before_read: Some({
            let countdown = countdown.clone();
            let paused = paused.clone();
            let wait = Mutex::new(wait);
            Arc::new(move |_| {
                // Only the serialized owner decrements this counter.
                if countdown.load(Ordering::Acquire) != 0
                    && countdown.fetch_sub(1, Ordering::AcqRel) == 1
                {
                    if let Load::FullQueue = load {
                        // Only the dedicated pipe owner waits. Tokio must keep
                        // polling the client tasks that fill the queue.
                        paused.notify_one();
                        wait.lock().unwrap().recv_timeout(QUEUE_WAIT).unwrap();
                    }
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
    let mut drained = 0;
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
        let loss = match load {
            Load::NoBacklog => client.sound_list().await.unwrap_err(),
            Load::FullQueue => {
                let (loss, count) = tokio::time::timeout(
                    QUEUE_WAIT,
                    interrupt_with_full_queue(&client, &paused, &resume),
                )
                .await
                .expect("full queue did not settle");
                drained += count;
                loss
            }
        };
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

    if let Load::FullQueue = load {
        event(120, drained as u64);
        assert_eq!(drained, CYCLES * QUEUE_SLOTS);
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
    run_case(
        "transport::windows::tests::m8::resource_ownership::recovery::interrupted_lists_release_resources_before_reconnect",
        Load::NoBacklog,
    );
}

#[test]
fn full_queue_drains_without_replay_after_interrupted_lists() {
    run_case(
        "transport::windows::tests::m8::resource_ownership::recovery::full_queue_drains_without_replay_after_interrupted_lists",
        Load::FullQueue,
    );
}

fn run_case(name: &str, load: Load) {
    if let Some(tokens) = child_mode(SELECTOR) {
        let (data, control) = tokens.to_str().unwrap().split_once(';').unwrap();
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
            .block_on(exercise(
                endpoint(data).unwrap(),
                endpoint(control).unwrap(),
                load,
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
    isolated(name, (SELECTOR, &tokens), NATIVE_BUDGET);
    peer.stop_and_join();
}
