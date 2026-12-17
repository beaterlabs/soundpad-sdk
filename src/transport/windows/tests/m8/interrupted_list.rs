//! P09 qualification at a settled continuation, before the next native read.
//! Only the operator controls Soundpad. No new FFI or production hooks.
#![forbid(unsafe_code)]

mod category_limit;

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use super::super::fake_server::{TestPipeTransportBackend, spawn_fake_server};
use super::super::ffi::ServerPipeSpec;
use crate::test_support::m8::{Failure, Plan, verify};
use crate::test_support::m8_tests::recovery::read_disconnect;
use crate::transport::policy::DEFAULT_PIPE_NAME;
use crate::transport::windows::engine::TestOwnerHooks;
use crate::transport::windows::retirement::{GenerationCancelToken, RetirementCoordinator};
use crate::{
    Client, ClientConfig, ErrorKind, Evidence, FramingKind, PlayStatus, RemoteControlVersion,
};

const WAIT: Duration = Duration::from_secs(3);
const ENTRIES: u64 = 1201;

fn require(ok: bool, message: &'static str) -> Result<(), Failure> {
    ok.then_some(()).ok_or(Failure::Check(message))
}

enum Experiment {
    OperatorList(Box<dyn Fn(&GenerationCancelToken) -> bool + Send + Sync>),
    CategoryLimit,
}

async fn probe(
    endpoint: &str,
    hold: impl Fn(&GenerationCancelToken) -> bool + Send + Sync + 'static,
    replacement: impl Future<Output = bool>,
) -> Result<(), Failure> {
    exercise(
        endpoint,
        Experiment::OperatorList(Box::new(hold)),
        replacement,
    )
    .await
}

async fn exercise(
    endpoint: &str,
    experiment: Experiment,
    replacement: impl Future<Output = bool>,
) -> Result<(), Failure> {
    let plan = Plan::parse("steam-paid", "4.0.35", "identity", None).map_err(Failure::Check)?;
    let coordinator = RetirementCoordinator::new();
    let writes = Arc::new(AtomicUsize::new(0));
    let armed = Arc::new(AtomicBool::new(false));
    let stopped = Arc::new(AtomicBool::new(false));
    let reads = Arc::new(AtomicUsize::new(0));
    let limited = matches!(experiment, Experiment::CategoryLimit);
    let hooks = TestOwnerHooks {
        write_call_counter: Some(writes.clone()),
        on_after_prepare_before_read: Some({
            let armed = armed.clone();
            let stopped = stopped.clone();
            let reads = reads.clone();
            Arc::new(move |cancel| {
                // A second start_read within this one serialized exchange
                // requires a settled non-final first chunk. No IRP is pending.
                if armed.load(Ordering::Acquire)
                    && reads.fetch_add(1, Ordering::Relaxed) == 1
                    && let Experiment::OperatorList(hold) = &experiment
                {
                    stopped.store(hold(cancel), Ordering::Release);
                }
            })
        }),
        ..TestOwnerHooks::default()
    };
    let backend = TestPipeTransportBackend::new_with_hooks(endpoint, coordinator.clone(), hooks);
    let config = if limited {
        ClientConfig::default().with_max_response_bytes(category_limit::CAP)?
    } else {
        // The deliberate operator hold fits inside this probe's request budget.
        ClientConfig::default().with_request_timeout(Duration::from_secs(25))?
    };
    let client = Client::connect_with_backend(config, Arc::new(backend)).await?;
    let outcome = async {
        verify(&client, &plan).await?;
        let old = client
            .capability_snapshot()
            .ok_or(Failure::Check("no evidence"))?;
        let generation = coordinator
            .snapshot()
            .ok()
            .and_then(|s| s.0)
            .ok_or(Failure::Check("no generation"))?;
        require(
            old.remote_control_version() == Evidence::Observed(RemoteControlVersion::new(1, 1, 2))
                && client.play_status().await? == PlayStatus::Stopped
                && client.recording_position().await?.as_duration().is_zero()
                && client.sound_file_count().await? == ENTRIES
                && client.is_current_capability_snapshot(&old)
                && writes.load(Ordering::Acquire) == 10,
            "P09 baseline changed",
        )?;
        armed.store(true, Ordering::Release);
        let loss = if limited {
            let result = client
                .categories(crate::CategoryFields::WITH_SOUNDS_AND_ICONS)
                .await;
            armed.store(false, Ordering::Release);
            category_limit::check(result, reads.load(Ordering::Acquire))?
        } else {
            let result = client.sound_list().await;
            armed.store(false, Ordering::Release);
            let loss = result
                .err()
                .ok_or(Failure::Check("list completed without read loss"))?;
            println!("P09 list loss={loss}");
            if !stopped.load(Ordering::Acquire)
                || !read_disconnect(&loss)
                || !matches!(
                    loss.kind(),
                    ErrorKind::Framing(FramingKind::IncompleteMessage)
                )
                || loss.command() != Some("GetSoundlist")
            {
                return Err(Failure::Query(loss));
            }
            loss
        };
        if client.is_current_capability_snapshot(&old)
            || client.capability_snapshot().is_some()
            || writes.load(Ordering::Acquire) != 11
        {
            return Err(Failure::Query(loss));
        }
        coordinator
            .wait_until_settled_by(Instant::now() + WAIT)
            .await
            .map_err(|_| Failure::Check("retirement failed"))?;
        require(
            coordinator.snapshot() == Ok((None, None, false)),
            "owner still active",
        )?;
        require(replacement.await, "replacement unverified")?;
        // One distinct call. Never issue the interrupted request again.
        require(
            client.product_version().await?.as_str() == plan.build,
            "replacement build",
        )?;
        require(
            coordinator
                .snapshot()
                .is_ok_and(|s| s.0.is_some_and(|id| id > generation))
                && !client.is_current_capability_snapshot(&old)
                && writes.load(Ordering::Acquire) == 12,
            "reconnect or replay",
        )?;
        verify(&client, &plan).await?;
        require(
            client.sound_file_count().await? == ENTRIES
                && client.capability_snapshot().is_some_and(|fresh| {
                    fresh.remote_control_version() == old.remote_control_version()
                })
                && !client.is_current_capability_snapshot(&old)
                && writes.load(Ordering::Acquire) == 20,
            "replacement inventory or attribution",
        )
    }
    .await;
    // Expected probe errors must never mask a second cleanup failure.
    let shutdown = client.shutdown().await;
    let settled = coordinator.snapshot();
    assert!(
        shutdown.is_ok() && settled == Ok((None, None, false)),
        "P09 outcome={outcome:?} shutdown={shutdown:?} settlement={settled:?}"
    );
    outcome
}

fn runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Scenario {
    Interrupted,
    Complete,
    MissingStop,
    MissingReplacement,
    ChangedBuild,
    WrongCount,
}

const IDENTITY: [(&[u8], &[u8]); 7] = [
    (b"GetRemoteControlVersion()", b"1.1.2"),
    (b"GetVersion()", b"4.0.35"),
    (b"IsTrial()", b"0"),
    (b"IsAlive()", b"R-200"),
    (b"GetRemoteControlVersion()", b"1.1.2"),
    (b"GetVersion()", b"4.0.35"),
    (b"IsTrial()", b"0"),
];

#[test]
fn native_list_recovery_requires_a_partial_reply_and_new_generation() {
    use Scenario::*;
    for scenario in [
        Interrupted,
        Complete,
        MissingStop,
        MissingReplacement,
        ChangedBuild,
        WrongCount,
    ] {
        let (paused, pause) = mpsc::sync_channel(1);
        let (resume, resumed) = mpsc::sync_channel(1);
        let resumed = Mutex::new(resumed);
        let server = spawn_fake_server(
            "p09_list",
            ServerPipeSpec::default(),
            move |pipe, cancel, stop, obs| {
                assert!(pipe.accept_overlapped(cancel, 5000).unwrap());
                let mut exchange = |request: &[u8], response: &[u8]| {
                    let got = pipe
                        .read_single_message(cancel, 4096, 5000)
                        .unwrap()
                        .unwrap();
                    assert_eq!(got, request);
                    obs.lock().unwrap().received_messages.push(got);
                    pipe.write_single_message(cancel, response, 5000).unwrap();
                };
                for (request, reply) in IDENTITY {
                    exchange(request, reply);
                }
                exchange(b"GetPlayStatus()", b"STOPPED");
                exchange(b"GetRecordingPositionInMs()", b"0");
                exchange(
                    b"GetSoundFileCount()",
                    if scenario == WrongCount {
                        b"1200"
                    } else {
                        b"1201"
                    },
                );
                if scenario != WrongCount {
                    let list = format!(
                        "<Soundlist><Sound index=\"1\" title=\"{}\"/></Soundlist>",
                        "a".repeat(6000)
                    );
                    exchange(b"GetSoundlist()", list.as_bytes());
                    pause.recv_timeout(WAIT).unwrap();
                    if scenario != Complete {
                        pipe.disconnect();
                    }
                    resume.try_send(()).unwrap();
                    if matches!(scenario, Interrupted | ChangedBuild) {
                        assert!(pipe.accept_overlapped(cancel, 5000).unwrap());
                        for (request, reply) in
                            std::iter::once((&b"GetVersion()"[..], &b"4.0.35"[..]))
                                .chain(IDENTITY)
                                .chain(std::iter::once((&b"GetSoundFileCount()"[..], &b"1201"[..])))
                        {
                            let got = pipe
                                .read_single_message(cancel, 4096, 5000)
                                .unwrap()
                                .unwrap();
                            assert_eq!(got, request);
                            obs.lock().unwrap().received_messages.push(got);
                            if scenario == ChangedBuild {
                                pipe.write_single_message(cancel, b"4.0.36", 5000).unwrap();
                                break;
                            }
                            pipe.write_single_message(cancel, reply, 5000).unwrap();
                        }
                    }
                }
                while !stop.load(Ordering::Acquire) {
                    let _ = cancel.wait_bounded(50);
                }
            },
        )
        .unwrap();
        let outcome = runtime().block_on(probe(
            server.pipe_name(),
            move |_| {
                paused.try_send(()).unwrap();
                resumed.lock().unwrap().recv_timeout(WAIT).unwrap();
                scenario != MissingStop
            },
            async move { scenario != MissingReplacement },
        ));
        let ledger = server.observation().received_messages;
        server.stop_and_join();
        match scenario {
            Interrupted => outcome.unwrap(),
            Complete => assert!(matches!(
                outcome,
                Err(Failure::Check("list completed without read loss"))
            )),
            MissingStop => {
                assert!(matches!(outcome, Err(Failure::Query(ref loss)) if read_disconnect(loss)))
            }
            MissingReplacement => assert!(matches!(
                outcome,
                Err(Failure::Check("replacement unverified"))
            )),
            ChangedBuild => assert!(matches!(outcome, Err(Failure::Check("replacement build")))),
            WrongCount => assert!(matches!(
                outcome,
                Err(Failure::Check("P09 baseline changed"))
            )),
        }
        assert_eq!(
            ledger.len(),
            match scenario {
                Interrupted => 20,
                ChangedBuild => 12,
                WrongCount => 10,
                _ => 11,
            }
        );
        assert_eq!(
            ledger
                .iter()
                .filter(|x| x.as_slice() == b"GetSoundlist()")
                .count(),
            usize::from(scenario != WrongCount)
        );
    }
}

#[test]
fn buffered_close_then_distinct_recovery() {
    use super::super::fake_server::unique_test_pipe_name;
    use super::super::ffi::TestPipeServer;
    use crate::transport::windows::ffi::ManualResetEvent;
    use crate::{DeliveryCertainty, ErrorStage};

    use crate::test_support::watchdog::{NATIVE_BUDGET, child_mode, event, isolated};

    // A bounded child owns both peer threads, even if either endpoint panics.
    const CHILD: &str = "SOUNDPAD_M8_BUFFERED_CLOSE";
    if child_mode(CHILD).is_none() {
        isolated(
            "transport::windows::tests::m8::interrupted_list::buffered_close_then_distinct_recovery",
            (CHILD, "1"),
            NATIVE_BUDGET,
        );
        return;
    }

    let name = unique_test_pipe_name("buffered_close");
    let serve = |last: bool| {
        let mut pipe = TestPipeServer::create(
            &name,
            ServerPipeSpec {
                out_buffer_bytes: 524_288,
                ..ServerPipeSpec::default()
            },
        )
        .unwrap();
        let (send, recv) = mpsc::sync_channel(1);
        let (ack, done) = mpsc::sync_channel(1);
        let task = std::thread::spawn(move || {
            let cancel = ManualResetEvent::new_unsignaled().unwrap();
            assert!(pipe.accept_overlapped(&cancel, 5000).unwrap());
            let mut exchange = |req: &[u8], rep: &[u8]| {
                let actual = pipe
                    .read_single_message(&cancel, 4096, 5000)
                    .unwrap()
                    .unwrap();
                assert_eq!(actual, req);
                pipe.write_single_message(&cancel, rep, 5000).unwrap();
            };
            if last {
                exchange(b"GetVersion()", b"4.0.35");
            }
            for (q, a) in IDENTITY {
                exchange(q, a);
            }
            if !last {
                let mut xml = String::from("<Soundlist>");
                for i in 1..=1201 {
                    xml.push_str(&format!(
                        "<Sound index=\"{i}\" title=\"{}\"/>",
                        "a".repeat(186)
                    ));
                }
                xml.push_str("</Soundlist>");
                assert_eq!(xml.len(), 258_332);
                event(91, xml.len() as u64);
                exchange(b"GetSoundlist()", xml.as_bytes());
            }
            recv.recv_timeout(WAIT).unwrap();
            // Close the owned handle after the write and first read settle.
            // Explicit disconnect would discard the unread remainder here.
            drop(pipe);
            ack.try_send(()).unwrap();
        });
        (send, done, task)
    };
    let (close, closed, first) = serve(false);
    let closed = Mutex::new(closed);
    let writes = Arc::new(AtomicUsize::new(0));
    let armed = Arc::new(AtomicBool::new(false));
    let hooks = TestOwnerHooks {
        write_call_counter: Some(writes.clone()),
        on_after_prepare_before_read: Some({
            let armed = armed.clone();
            let reads = AtomicUsize::new(0);
            Arc::new(move |_| {
                if armed.load(Ordering::Acquire) && reads.fetch_add(1, Ordering::Relaxed) == 1 {
                    close.try_send(()).unwrap();
                    closed.lock().unwrap().recv_timeout(WAIT).unwrap();
                }
            })
        }),
        ..TestOwnerHooks::default()
    };
    let coordinator = RetirementCoordinator::new();
    let backend = TestPipeTransportBackend::new_with_hooks(&name, coordinator.clone(), hooks);
    let plan = Plan::parse("steam-paid", "4.0.35", "identity", None).unwrap();
    runtime().block_on(async {
        let client = Client::connect_with_backend(ClientConfig::default(), Arc::new(backend))
            .await
            .unwrap();
        verify(&client, &plan).await.unwrap();
        let old = client.capability_snapshot().unwrap();
        let generation = coordinator.snapshot().unwrap().0.unwrap();
        armed.store(true, Ordering::Release);
        let list = client.sound_list().await.unwrap();
        armed.store(false, Ordering::Release);
        first.join().unwrap();
        assert_eq!(list.sounds().len(), 1201);
        let title = "a".repeat(186);
        for (i, sound) in list.sounds().iter().enumerate() {
            assert_eq!(sound.index().get() as usize, i + 1);
            assert_eq!(sound.title(), Some(title.as_str()));
        }
        assert!(client.is_current_capability_snapshot(&old));
        assert_eq!(writes.load(Ordering::Acquire), 8);
        let loss = client.ping().await.unwrap_err();
        event(92, u64::from(loss.win32_code().unwrap()));
        assert_eq!(loss.kind(), &ErrorKind::ServerClosed);
        assert_eq!(loss.command(), Some("IsAlive"));
        assert_eq!(loss.stage(), ErrorStage::PreflightPeek);
        assert_eq!(loss.delivery_certainty(), DeliveryCertainty::NotSent);
        assert!(matches!(loss.win32_code(), Some(109 | 230 | 232 | 233)));
        assert!(!client.is_current_capability_snapshot(&old));
        assert!(client.capability_snapshot().is_none());
        assert_eq!(writes.load(Ordering::Acquire), 8);
        coordinator
            .wait_until_settled_by(Instant::now() + WAIT)
            .await
            .unwrap();
        assert_eq!(coordinator.snapshot(), Ok((None, None, false)));
        let (finish, done, second) = serve(true);
        assert_eq!(client.product_version().await.unwrap().as_str(), "4.0.35");
        assert!(coordinator.snapshot().unwrap().0.unwrap() > generation);
        verify(&client, &plan).await.unwrap();
        assert!(!client.is_current_capability_snapshot(&old));
        assert_eq!(writes.load(Ordering::Acquire), 16);
        client.shutdown().await.unwrap();
        assert_eq!(coordinator.snapshot(), Ok((None, None, false)));
        finish.try_send(()).unwrap();
        done.recv_timeout(WAIT).unwrap();
        second.join().unwrap();
        event(93, writes.load(Ordering::Acquire) as u64);
    });
}

// The controller supplies fresh, single-session receipts in a trusted local
// checkout. The marker prevents accidental reuse, not a malicious controller.
fn session_key(value: &str) -> Option<u64> {
    let ticks = value.parse::<u64>().ok()?;
    (ticks > 0 && ticks.to_string() == value).then_some(ticks)
}

#[test]
fn list_probe_session_key_is_one_canonical_path_component() {
    for invalid in [
        "",
        "0",
        "01",
        "-1",
        "+1",
        "1 ",
        "../1",
        "18446744073709551616",
    ] {
        assert!(session_key(invalid).is_none());
    }
    assert_eq!(session_key("12345"), Some(12345));
}

// UTC is only for detecting stale console output. The actual waits use Instant.
fn signal_window(phase: &str, seconds: u64) -> Instant {
    let sent = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis();
    let deadline = Instant::now() + Duration::from_secs(seconds);
    println!("P09 window {phase} {sent}");
    deadline
}

#[test]
#[ignore = "one separately authorized Steam interruption during a verified synthetic list"]
fn operator_list_interruption() {
    let setting = |key| std::env::var(key).expect("missing dedicated lab setting");
    assert!(setting("SOUNDPAD_M8_PROFILE") == "steam-paid");
    assert!(setting("SOUNDPAD_M8_BUILD") == "4.0.35");
    assert!(setting("SOUNDPAD_M8_SCOPE") == "control-inventory");
    assert!(setting("SOUNDPAD_M8_LAYOUT") == "member");
    assert!(setting("SOUNDPAD_M8_P09") == "operator-partial-list-once");
    assert!(crate::test_support::m8::valid_corpus(&setting(
        "SOUNDPAD_M8_CLIPS"
    )));
    for absent in [
        "SOUNDPAD_M8_APPROVAL",
        "SOUNDPAD_M8_STEP",
        "SOUNDPAD_M8_COUNT",
    ] {
        assert!(std::env::var_os(absent).is_none());
    }
    let id = session_key(&setting("SOUNDPAD_M8_SESSION")).expect("session ticks required");
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("target")
        .join(format!("m8-p09-{id}"));
    std::fs::create_dir(&dir).expect("spent session or unavailable receipt directory");
    let closed = dir.join("closed");
    let ready = dir.join("ready");
    runtime()
        .block_on(probe(
            DEFAULT_PIPE_NAME,
            move |cancel| {
                if closed.exists() {
                    return false;
                }
                let deadline = signal_window("partial", 20);
                while !cancel.is_canceled() && Instant::now() < deadline {
                    if closed.is_file() {
                        return true;
                    }
                    std::thread::sleep(Duration::from_millis(25));
                }
                false
            },
            async move {
                if ready.exists() {
                    return false;
                }
                let deadline = signal_window("retired", 30);
                while Instant::now() < deadline {
                    if ready.is_file() {
                        return true;
                    }
                    tokio::time::sleep(Duration::from_millis(25)).await;
                }
                false
            },
        ))
        .unwrap();
}
