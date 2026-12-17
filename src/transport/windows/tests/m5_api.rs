//! Public M5 calls over isolated message-mode Windows pipes.

#![forbid(unsafe_code)]

use std::fmt::Write as _;
use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::task::{Context, Waker};
use std::time::Duration;

use tokio::sync::oneshot;

use crate::client::tests::lifecycle_epoch::{gate_config, reply_gate};
use crate::error::TransportError;
use crate::transport::policy::{DEFAULT_READ_CHUNK_BYTES, TransportConfig};
use crate::transport::windows::engine::TestOwnerHooks;
use crate::transport::windows::ffi::{ManualResetEvent, is_pipe_termination_error};
use crate::transport::windows::retirement::RetirementCoordinator;
use crate::transport::{AsyncTransportBackend, CancelSignal, TransportSession};
use crate::{
    Client, ClientConfig, DeliveryCertainty, ErrorKind, ErrorStage, FramingKind,
    ProtocolFailureKind, Volume,
};

use super::fake_server::{
    RecordedServerObservation, TestPipeTransportBackend, spawn_fake_server,
    spawn_pending_read_fake_server,
};
use super::ffi::{ServerPipeSpec, TestPipeServer};

const WATCHDOG_MS: u32 = 10_000;
const WATCHDOG: Duration = Duration::from_millis(WATCHDOG_MS as u64);

fn record_request(
    pipe: &mut TestPipeServer,
    cancel: &ManualResetEvent,
    observations: &Mutex<RecordedServerObservation>,
) -> Vec<u8> {
    let message = pipe
        .read_single_message(cancel, 4096, WATCHDOG_MS)
        .expect("fake pipe read")
        .expect("complete request message");
    observations
        .lock()
        .unwrap()
        .received_messages
        .push(message.clone());
    message
}

struct SettlementCheckedBackend {
    pipe: TestPipeTransportBackend,
    retirement: Arc<RetirementCoordinator>,
    connects: AtomicUsize,
}

impl AsyncTransportBackend for SettlementCheckedBackend {
    fn connect_with_deadline<'a>(
        &'a self,
        config: &'a TransportConfig,
        deadline: tokio::time::Instant,
        cancel: &'a CancelSignal,
    ) -> Pin<Box<dyn Future<Output = Result<Box<dyn TransportSession>, TransportError>> + Send + 'a>>
    {
        assert_eq!(
            self.retirement.snapshot().unwrap(),
            (None, None, false),
            "the old generation must settle before the next native connect attempt"
        );
        self.connects.fetch_add(1, Ordering::Relaxed);
        self.pipe.connect_with_deadline(config, deadline, cancel)
    }

    fn wait_until_settled_by(
        &self,
        deadline: tokio::time::Instant,
    ) -> Pin<Box<dyn Future<Output = Result<(), TransportError>> + Send + '_>> {
        self.pipe.wait_until_settled_by(deadline)
    }
}

#[test]
fn m5_native_mixed_calls_use_message_framing_and_bounded_structured_parsing() {
    let (oversized_observed, wait_for_oversized) = mpsc::sync_channel(1);
    let (reaccepting, ready) = oneshot::channel();
    let server = spawn_fake_server(
        "m5_wrappers",
        ServerPipeSpec::default(),
        move |pipe, cancel, _, observations| {
            if !pipe.accept_overlapped(cancel, 3000).unwrap_or(false) {
                return;
            }
            for response in [
                b"<Soundlist><Sound index=\"3\" title=\"fixture\"/></Soundlist>".as_slice(),
                b"R-200",
                b"<Soundlist><Sound index=\"x\"/></Soundlist>",
                b"37",
                "<Soundlist><Sound index='1' title='private-fixture < 🎵'/></Soundlist>".as_bytes(),
                "<Soundlist><Sound index='2' title='café &lt; 🎵'/></Soundlist>".as_bytes(),
                &[b'x'; 129],
            ] {
                let Ok(Some(command)) = pipe.read_single_message(cancel, 4096, 3000) else {
                    return;
                };
                observations.lock().unwrap().received_messages.push(command);
                if pipe.write_single_message(cancel, response, 3000).is_err() {
                    return;
                }
            }
            // Let the client consume the oversized message before explicitly
            // disconnecting and listening on the same name again.
            wait_for_oversized.recv_timeout(WATCHDOG).unwrap();
            pipe.disconnect();
            reaccepting.send(()).unwrap();
            assert!(pipe.accept_overlapped(cancel, WATCHDOG_MS).unwrap());
            assert_eq!(record_request(pipe, cancel, observations), b"IsAlive()");
            pipe.write_single_message(cancel, b"R-200", WATCHDOG_MS)
                .unwrap();
            let _ = cancel.wait_bounded(WATCHDOG_MS);
        },
    )
    .unwrap();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let retirement = RetirementCoordinator::new();
    let backend = Arc::new(TestPipeTransportBackend::new(
        server.pipe_name(),
        retirement.clone(),
    ));
    runtime.block_on(async {
        let config = ClientConfig::default()
            .with_max_response_bytes(128)
            .unwrap();
        let client = Client::connect_with_backend(config, backend).await.unwrap();
        let initial_generation = retirement.snapshot().unwrap().0.unwrap();
        let list = client.sound_list().await.unwrap();
        assert_eq!(list.sounds()[0].index().get(), 3);
        assert_eq!(list.sounds()[0].title(), Some("fixture"));
        client
            .set_volume(Volume::try_new(37).unwrap())
            .await
            .unwrap();
        let malformed = client.sound_list().await.unwrap_err();
        assert_eq!(
            malformed.kind(),
            &ErrorKind::Protocol(ProtocolFailureKind::InvalidXml)
        );
        assert_eq!(
            malformed.delivery_certainty(),
            DeliveryCertainty::MayHaveExecuted
        );
        assert_eq!(client.volume().await.unwrap().get(), 37);
        // A malformed attribute in a complete message must not consume, replay
        // or retire the next distinct reply. The escaped form remains valid.
        let bad_title = client.sound_list().await.unwrap_err();
        assert_eq!(
            bad_title.kind(),
            &ErrorKind::Protocol(ProtocolFailureKind::InvalidXml)
        );
        assert_eq!(bad_title.stage(), ErrorStage::Parse);
        assert_eq!(
            bad_title.delivery_certainty(),
            DeliveryCertainty::MayHaveExecuted
        );
        assert!(!format!("{bad_title:?} {bad_title}").contains("private-fixture"));
        let valid = client.sound_list().await.unwrap();
        assert_eq!(valid.sounds().len(), 1);
        assert_eq!(valid.sounds()[0].index().get(), 2);
        assert_eq!(valid.sounds()[0].title(), Some("café < 🎵"));
        assert_eq!(
            retirement.snapshot().unwrap(),
            (Some(initial_generation), None, false)
        );
        let oversized = client.sound_list().await.unwrap_err();
        assert_eq!(
            oversized.kind(),
            &ErrorKind::Protocol(ProtocolFailureKind::ResponseTooLarge)
        );
        assert_eq!(
            oversized.delivery_certainty(),
            DeliveryCertainty::MayHaveExecuted
        );
        oversized_observed.send(()).unwrap();
        tokio::time::timeout(WATCHDOG, ready)
            .await
            .unwrap()
            .unwrap();
        client.ping().await.unwrap();
        assert_eq!(
            retirement.snapshot().unwrap(),
            (Some(initial_generation + 1), None, false)
        );
        client.shutdown().await.unwrap();
    });
    assert_eq!(retirement.snapshot().unwrap(), (None, None, false));
    assert_eq!(
        server.observation().received_messages,
        [
            b"GetSoundlist()".as_slice(),
            b"SetVolume(37)",
            b"GetSoundlist()",
            b"GetVolume()",
            b"GetSoundlist()",
            b"GetSoundlist()",
            b"GetSoundlist()",
            b"IsAlive()"
        ]
    );
    server.stop_and_join();
}

#[test]
fn m5_native_disconnect_after_mutation_recovers_without_replaying() {
    let retirement = RetirementCoordinator::new();
    let server_retirement = retirement.clone();
    let (mutation_seen, mutation) = oneshot::channel();
    let (disconnect, wait_for_backlog) = mpsc::sync_channel(1);
    let (replacement_seen, replacement) = oneshot::channel();
    let server = spawn_fake_server(
        "m5_mutation_reconnect",
        ServerPipeSpec::default(),
        move |pipe, cancel, _, observations| {
            assert!(pipe.accept_overlapped(cancel, WATCHDOG_MS).unwrap());
            mutation_seen
                .send(record_request(pipe, cancel, observations))
                .unwrap();
            wait_for_backlog.recv_timeout(WATCHDOG).unwrap();
            pipe.disconnect();

            assert!(pipe.accept_overlapped(cancel, WATCHDOG_MS).unwrap());
            replacement_seen
                .send(server_retirement.snapshot().unwrap())
                .unwrap();
            assert_eq!(record_request(pipe, cancel, observations), b"GetVolume()");
            pipe.write_single_message(cancel, b"37", WATCHDOG_MS)
                .unwrap();
            let _ = cancel.wait_bounded(WATCHDOG_MS);
        },
    )
    .unwrap();
    let writes = Arc::new(AtomicUsize::new(0));
    let backend = Arc::new(SettlementCheckedBackend {
        pipe: TestPipeTransportBackend::new_with_hooks(
            server.pipe_name(),
            retirement.clone(),
            TestOwnerHooks {
                write_call_counter: Some(writes.clone()),
                ..TestOwnerHooks::default()
            },
        ),
        retirement: retirement.clone(),
        connects: AtomicUsize::new(0),
    });
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    runtime.block_on(async {
        tokio::time::timeout(WATCHDOG, async {
            let config = ClientConfig::default()
                .with_request_timeout(WATCHDOG)
                .unwrap()
                .with_cleanup_timeout(Duration::from_secs(5))
                .unwrap();
            let client = Client::connect_with_backend(config, backend.clone())
                .await
                .unwrap();
            let first_generation = retirement.snapshot().unwrap().0.unwrap();
            let original_epoch = client
                .shared_for_test()
                .accounting_snapshot()
                .accepting_epoch;
            let other = client.clone();
            let sent =
                tokio::spawn(async move { other.set_volume(Volume::try_new(37).unwrap()).await });
            assert_eq!(mutation.await.unwrap(), b"SetVolume(37)");

            // Keep both futures alive and explicitly poll them into the old
            // epoch while the server withholds its reply.
            let mut stale_ping = Box::pin(client.ping());
            let mut stale_version = Box::pin(client.product_version());
            let mut context = Context::from_waker(Waker::noop());
            assert!(stale_ping.as_mut().poll(&mut context).is_pending());
            assert!(stale_version.as_mut().poll(&mut context).is_pending());
            let backlog = client.shared_for_test().accounting_snapshot();
            assert_eq!(backlog.accepting_epoch, original_epoch);
            assert_eq!(backlog.queued_len, 2);
            assert!(backlog.active_in_flight);
            disconnect.send(()).unwrap();

            let interrupted = sent.await.unwrap().unwrap_err();
            // DisconnectNamedPipe and a broken pipe can report different
            // terminal Win32 statuses before any reply bytes arrive.
            assert!(
                matches!(
                    interrupted.kind(),
                    ErrorKind::Io | ErrorKind::Framing(FramingKind::IncompleteMessage)
                ) && interrupted
                    .win32_code()
                    .is_some_and(is_pipe_termination_error),
                "{interrupted:?}"
            );
            assert_eq!(interrupted.stage(), ErrorStage::Read);
            assert_eq!(interrupted.command(), Some("SetVolume"));
            assert_eq!(
                interrupted.delivery_certainty(),
                DeliveryCertainty::MayHaveExecuted
            );
            for error in [
                stale_ping.await.unwrap_err(),
                stale_version.await.unwrap_err(),
            ] {
                assert_eq!(error.kind(), &ErrorKind::ServerClosed);
                assert_eq!(error.stage(), ErrorStage::Queue);
                assert_eq!(error.delivery_certainty(), DeliveryCertainty::NotSent);
            }
            assert_eq!(client.shared_for_test().accounting_snapshot().queued_len, 0);
            assert!(
                client
                    .shared_for_test()
                    .accounting_snapshot()
                    .accepting_epoch
                    > original_epoch
            );
            assert_eq!(backend.connects.load(Ordering::Relaxed), 1);
            assert_eq!(client.volume().await.unwrap().get(), 37);
            assert_eq!(
                replacement.await.unwrap(),
                (Some(first_generation + 1), None, false)
            );

            let other = client.clone();
            let mut shutdown = Box::pin(client.shutdown());
            let mut shared_shutdown = Box::pin(other.shutdown());
            assert!(shutdown.as_mut().poll(&mut context).is_pending());
            assert!(shared_shutdown.as_mut().poll(&mut context).is_pending());
            shutdown.await.unwrap();
            shared_shutdown.await.unwrap();
            assert_eq!(retirement.snapshot().unwrap(), (None, None, false));
        })
        .await
        .expect("native mutation recovery and shared shutdown");
    });
    assert_eq!(backend.connects.load(Ordering::Relaxed), 2);
    assert_eq!(writes.load(Ordering::Acquire), 2);
    assert_eq!(
        server.observation().received_messages,
        [b"SetVolume(37)".as_slice(), b"GetVolume()"]
    );
    server.stop_and_join();
}

#[test]
fn l63_native_lifecycle_reply_wake_admits_new_epoch_before_reconnect() {
    let (seen, mutation) = oneshot::channel();
    let (disconnect, permission) = mpsc::channel();
    let server = spawn_fake_server(
        "m54_reply_epoch",
        ServerPipeSpec::default(),
        move |pipe, cancel, _, observations| {
            assert!(pipe.accept_overlapped(cancel, WATCHDOG_MS).unwrap());
            seen.send(record_request(pipe, cancel, observations))
                .unwrap();
            permission.recv_timeout(WATCHDOG).unwrap();
            pipe.disconnect();
            assert!(pipe.accept_overlapped(cancel, WATCHDOG_MS).unwrap());
            assert_eq!(record_request(pipe, cancel, observations), b"GetVolume()");
            pipe.write_single_message(cancel, b"37", WATCHDOG_MS)
                .unwrap();
            let _ = cancel.wait_bounded(WATCHDOG_MS);
        },
    )
    .unwrap();
    let retirement = RetirementCoordinator::new();
    let writes = Arc::new(AtomicUsize::new(0));
    let backend = Arc::new(SettlementCheckedBackend {
        pipe: TestPipeTransportBackend::new_with_hooks(
            server.pipe_name(),
            retirement.clone(),
            TestOwnerHooks {
                write_call_counter: Some(writes.clone()),
                ..TestOwnerHooks::default()
            },
        ),
        retirement: retirement.clone(),
        connects: AtomicUsize::new(0),
    });
    tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .unwrap()
        .block_on(async {
            tokio::time::timeout(WATCHDOG, async {
                let client = Client::connect_with_backend(gate_config(), backend.clone())
                    .await
                    .unwrap();
                let first_snapshot = client.capability_snapshot().unwrap();
                let shared = client.shared_for_test();
                let old_epoch = shared.accounting_snapshot().accepting_epoch;
                let (waker, observed, resume) = reply_gate();
                let mut sent = Box::pin(client.set_volume(Volume::try_new(37).unwrap()));
                assert!(
                    sent.as_mut()
                        .poll(&mut Context::from_waker(&waker))
                        .is_pending()
                );
                assert_eq!(mutation.await.unwrap(), b"SetVolume(37)");
                disconnect.send(()).unwrap();
                observed.await.unwrap();
                assert!(client.capability_snapshot().is_none());
                let error = sent.await.unwrap_err();
                assert_eq!(error.stage(), ErrorStage::Read);
                assert_eq!(
                    error.delivery_certainty(),
                    DeliveryCertainty::MayHaveExecuted
                );
                assert!(error.win32_code().is_some_and(is_pipe_termination_error));
                let mut fresh = Box::pin(client.volume());
                assert!(
                    fresh
                        .as_mut()
                        .poll(&mut Context::from_waker(Waker::noop()))
                        .is_pending()
                );
                let queued = shared.accounting_snapshot();
                assert_eq!(queued.accepting_epoch, old_epoch + 1);
                assert_eq!(queued.queued_len, 1);
                assert!(queued.active_in_flight);
                assert_eq!(backend.connects.load(Ordering::Relaxed), 1);
                assert_eq!(writes.load(Ordering::Acquire), 1);
                resume.send(()).unwrap();
                assert_eq!(fresh.await.unwrap().get(), 37);
                assert!(!client.is_current_capability_snapshot(&first_snapshot));
                assert_eq!(
                    client
                        .capability_snapshot()
                        .unwrap()
                        .remote_control_version(),
                    crate::Evidence::Unknown
                );
                client.shutdown().await.unwrap();
            })
            .await
            .expect("native response and replacement settle");
        });
    assert_eq!(retirement.snapshot().unwrap(), (None, None, false));
    assert_eq!(backend.connects.load(Ordering::Relaxed), 2);
    assert_eq!(writes.load(Ordering::Acquire), 2);
    assert_eq!(
        server.observation().received_messages,
        [b"SetVolume(37)".as_slice(), b"GetVolume()"]
    );
    server.stop_and_join();
}

#[test]
fn m5_native_multi_chunk_sound_list_preserves_structured_fields() {
    check_multi_chunk_list::<96>();
}

#[test]
fn m8_native_large_sound_list_preserves_structured_fields() {
    check_multi_chunk_list::<1200>();
}

pub(super) fn synthetic_list(entries: u32) -> String {
    let mut xml = String::from("<Soundlist>");
    for index in 1..=entries {
        write!(
            xml,
            r#"<Sound index="{index}" title="synthetic-clip-{index:03}" artist="" url="C:\Synthetic\clip-{index:03}.wav" playCount="{index}" duration="00:02"/>"#,
        )
        .unwrap();
    }
    xml.push_str("</Soundlist>");
    xml
}

#[test]
#[ignore = "synthetic Windows XML latency measurement, release builds only"]
fn native_xml_round_trip_samples() {
    const WARMUP: usize = 12;
    const N: usize = 100;
    let xml = synthetic_list(1200);
    let bytes = xml.len();
    let server = spawn_fake_server(
        "xml_round_trip",
        ServerPipeSpec::default(),
        move |pipe, cancel, _, observations| {
            assert!(pipe.accept_overlapped(cancel, WATCHDOG_MS).unwrap());
            for _ in 0..WARMUP + N {
                assert_eq!(
                    record_request(pipe, cancel, observations),
                    b"GetSoundlist()"
                );
                pipe.write_single_message(cancel, xml.as_bytes(), WATCHDOG_MS)
                    .unwrap();
            }
            let _ = cancel.wait_bounded(WATCHDOG_MS);
        },
    )
    .unwrap();
    let retirement = RetirementCoordinator::new();
    let backend = TestPipeTransportBackend::new_with_hooks(
        server.pipe_name(),
        retirement.clone(),
        TestOwnerHooks::default(),
    );
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let mut samples = Vec::with_capacity(N);
    runtime.block_on(async {
        let client = Client::connect_with_backend(ClientConfig::default(), Arc::new(backend))
            .await
            .unwrap();
        let generation = retirement.snapshot().unwrap();
        for i in 0..WARMUP + N {
            let start = std::time::Instant::now();
            let list = client.sound_list().await.unwrap();
            let elapsed = start.elapsed().as_nanos();
            assert_eq!(list.sounds().len(), 1200);
            assert_eq!(list.sounds()[1199].index().get(), 1200);
            if i >= WARMUP {
                samples.push(elapsed);
            }
        }
        assert_eq!(retirement.snapshot().unwrap(), generation);
        client.shutdown().await.unwrap();
    });
    server.stop_and_join();
    assert_eq!(retirement.snapshot().unwrap(), (None, None, false));
    samples.sort_unstable();
    println!(
        "native_xml bytes={bytes} n={N} p50_ns={} p95_ns={} p99_ns={}",
        samples[49], samples[94], samples[98]
    );
}

fn check_multi_chunk_list<const ENTRIES: u32>() {
    let xml = synthetic_list(ENTRIES);
    assert_eq!(DEFAULT_READ_CHUNK_BYTES, 4096);
    assert!(xml.len() > DEFAULT_READ_CHUNK_BYTES);
    if ENTRIES == 1200 {
        assert!(xml.len() > 65_536);
    }
    let expected_continuations = (xml.len() - 1) / DEFAULT_READ_CHUNK_BYTES;
    let (chunk_seen, chunks) = mpsc::sync_channel(expected_continuations + 1);
    let (release, continue_reading) = mpsc::channel::<()>();
    // An already closed release channel lets every continuation proceed after
    // the hook records the exact byte count.
    drop(release);
    let hooks = TestOwnerHooks {
        on_more_data_chunk: Some((chunk_seen, Arc::new(Mutex::new(continue_reading)))),
        ..TestOwnerHooks::default()
    };
    let server = spawn_fake_server(
        "m5_chunked_sound_list",
        ServerPipeSpec::default(),
        move |pipe, cancel, _, observations| {
            assert!(pipe.accept_overlapped(cancel, WATCHDOG_MS).unwrap());
            assert_eq!(
                record_request(pipe, cancel, observations),
                b"GetSoundlist()"
            );
            pipe.write_single_message(cancel, xml.as_bytes(), WATCHDOG_MS)
                .unwrap();
            assert_eq!(
                record_request(pipe, cancel, observations),
                b"GetSoundFileCount()"
            );
            pipe.write_single_message(cancel, ENTRIES.to_string().as_bytes(), WATCHDOG_MS)
                .unwrap();
            let _ = cancel.wait_bounded(WATCHDOG_MS);
        },
    )
    .unwrap();
    let retirement = RetirementCoordinator::new();
    let backend = Arc::new(TestPipeTransportBackend::new_with_hooks(
        server.pipe_name(),
        retirement.clone(),
        hooks,
    ));
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    runtime.block_on(async {
        tokio::time::timeout(WATCHDOG, async {
            let client = Client::connect_with_backend(ClientConfig::default(), backend)
                .await
                .unwrap();
            let generation = retirement.snapshot().unwrap();
            let list = client.sound_list().await.unwrap();
            assert_eq!(list.sounds().len(), ENTRIES as usize);
            for (entry, index) in list.sounds().iter().zip(1..=ENTRIES) {
                assert_eq!(entry.index().get(), index as i32);
                assert_eq!(
                    entry.title(),
                    Some(format!("synthetic-clip-{index:03}").as_str())
                );
                assert_eq!(entry.artist(), Some(""));
                assert_eq!(
                    entry.url_text(),
                    Some(format!(r"C:\Synthetic\clip-{index:03}.wav").as_str())
                );
                assert_eq!(entry.play_count(), Some(u64::from(index)));
                assert_eq!(entry.duration_text(), Some("00:02"));
                assert_eq!(entry.color_text(), None);
            }
            assert_eq!(client.sound_file_count().await.unwrap(), u64::from(ENTRIES));
            assert_eq!(retirement.snapshot().unwrap(), generation);
            assert_eq!(
                chunks.try_iter().collect::<Vec<_>>(),
                vec![DEFAULT_READ_CHUNK_BYTES; expected_continuations]
            );
            client.shutdown().await.unwrap();
            assert_eq!(retirement.snapshot().unwrap(), (None, None, false));
        })
        .await
        .expect("native multi-chunk reply and shutdown");
    });
    assert_eq!(
        server.observation().received_messages,
        [b"GetSoundlist()".as_slice(), b"GetSoundFileCount()"]
    );
    server.stop_and_join();
}

#[test]
fn m5_native_dropped_mutation_before_submission_does_not_write() {
    let (server, received) = spawn_pending_read_fake_server("m5_cancel_mutation").unwrap();
    let retirement = RetirementCoordinator::new();
    let (entered_tx, entered_rx) = mpsc::sync_channel(1);
    let (release_tx, release_rx) = mpsc::sync_channel(1);
    let release_rx = std::sync::Mutex::new(release_rx);
    let writes = Arc::new(AtomicUsize::new(0));
    let hooks = TestOwnerHooks {
        write_call_counter: Some(writes.clone()),
        on_before_native_submission: Some(Arc::new(move |_| {
            let _ = entered_tx.send(());
            let _ = release_rx
                .lock()
                .unwrap()
                .recv_timeout(Duration::from_secs(5));
        })),
        ..TestOwnerHooks::default()
    };
    let backend = Arc::new(TestPipeTransportBackend::new_with_hooks(
        server.pipe_name(),
        retirement.clone(),
        hooks,
    ));
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .unwrap();
    let client = runtime
        .block_on(Client::connect_with_backend(
            ClientConfig::default(),
            backend,
        ))
        .unwrap();
    let other = client.clone();
    let mutation = runtime.spawn(async move { other.toggle_mute().await });
    entered_rx.recv_timeout(Duration::from_secs(3)).unwrap();
    mutation.abort();
    assert!(runtime.block_on(mutation).unwrap_err().is_cancelled());
    release_tx.send(()).unwrap();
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
        .expect("worker settles the aborted mutation before shutdown");
    });
    assert_eq!(writes.load(Ordering::Acquire), 0);
    assert!(received.try_recv().is_err());
    runtime.block_on(client.shutdown()).unwrap();
    assert_eq!(retirement.snapshot().unwrap(), (None, None, false));
    server.stop_and_join();
}
