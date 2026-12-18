//! Manual Windows lab module. Install only in an archived copy of the P09 tests.
#![forbid(unsafe_code)]

use super::*;
use crate::{DeliveryCertainty, ErrorStage, ProtocolFailureKind};

const CAP: usize = 6; // "4.0.35" fits. "STOPPED" does not.

async fn measure(endpoint: &str, replacement: impl Future<Output = bool>) -> Result<(), Failure> {
    let plan = Plan::parse("steam-paid", "4.0.35", "identity", None).map_err(Failure::Check)?;
    let coordinator = RetirementCoordinator::new();
    let writes = Arc::new(AtomicUsize::new(0));
    let hooks = TestOwnerHooks {
        write_call_counter: Some(writes.clone()),
        ..TestOwnerHooks::default()
    };
    let backend = TestPipeTransportBackend::new_with_hooks(endpoint, coordinator.clone(), hooks);
    let config = ClientConfig::default().with_max_response_bytes(CAP)?;
    let client = Client::connect_with_backend(config, Arc::new(backend)).await?;
    let outcome = async {
        verify(&client, &plan).await?;
        let old = client
            .capability_snapshot()
            .ok_or(Failure::Check("missing identity"))?;
        let generation = coordinator
            .snapshot()
            .ok()
            .and_then(|s| s.0)
            .ok_or(Failure::Check("missing generation"))?;
        require(
            old.remote_control_version() == Evidence::Observed(RemoteControlVersion::new(1, 1, 2))
                && client.recording_position().await?.as_duration().is_zero()
                && client.is_current_capability_snapshot(&old)
                && writes.load(Ordering::Acquire) == 8,
            "unexpected baseline",
        )?;
        let loss = client
            .play_status()
            .await
            .err()
            .ok_or(Failure::Check("status fit"))?;
        if loss.kind() != &ErrorKind::Protocol(ProtocolFailureKind::ResponseTooLarge)
            || loss.command() != Some("GetPlayStatus")
            || loss.stage() != ErrorStage::Read
            || loss.delivery_certainty() != DeliveryCertainty::MayHaveExecuted
            || loss.win32_code().is_some()
        {
            return Err(Failure::Query(loss));
        }
        require(
            !client.is_current_capability_snapshot(&old)
                && client.capability_snapshot().is_none()
                && writes.load(Ordering::Acquire) == 9,
            "stale identity or unexpected write",
        )?;
        coordinator
            .wait_until_settled_by(Instant::now() + WAIT)
            .await
            .map_err(|_| Failure::Check("retirement failed"))?;
        require(
            coordinator.snapshot() == Ok((None, None, false)),
            "owner retained",
        )?;
        println!("status cap={CAP} read=ResponseTooLarge retired writes=9");
        require(replacement.await, "replacement not cleared")?;
        require(
            client.product_version().await?.as_str() == plan.build
                && coordinator
                    .snapshot()
                    .is_ok_and(|s| s.0.is_some_and(|n| n > generation))
                && !client.is_current_capability_snapshot(&old)
                && writes.load(Ordering::Acquire) == 10,
            "reconnect or replay",
        )?;
        verify(&client, &plan).await?;
        require(
            client
                .capability_snapshot()
                .is_some_and(|s| s.remote_control_version() == old.remote_control_version())
                && !client.is_current_capability_snapshot(&old)
                && client.recording_position().await?.as_duration().is_zero()
                && writes.load(Ordering::Acquire) == 18,
            "replacement identity or write count",
        )
    }
    .await;
    let shutdown = client.shutdown().await;
    assert!(
        shutdown.is_ok() && coordinator.snapshot() == Ok((None, None, false)),
        "outcome={outcome:?} shutdown={shutdown:?}"
    );
    outcome
}

#[test]
fn status_limit_controls() {
    for (reply, exceeds) in [(&b"STOPPED"[..], true), (b"PAUSED", false)] {
        let (retired, wait) = mpsc::sync_channel(1);
        let (ready, resume) = tokio::sync::oneshot::channel();
        let peer = spawn_fake_server(
            "status_cap",
            ServerPipeSpec::default(),
            move |pipe, cancel, stop, obs| {
                let mut serve = |fresh| {
                    assert!(pipe.accept_overlapped(cancel, 5000).unwrap());
                    let mut exchange = |request: &[u8], response: &[u8]| {
                        let got = pipe
                            .read_single_message(cancel, 128, 5000)
                            .unwrap()
                            .unwrap();
                        assert_eq!(got, request);
                        obs.lock().unwrap().received_messages.push(got);
                        pipe.write_single_message(cancel, response, 5000).unwrap();
                    };
                    if fresh {
                        exchange(b"GetVersion()", b"4.0.35");
                    }
                    for (command, response) in IDENTITY {
                        exchange(command, response);
                    }
                    exchange(b"GetRecordingPositionInMs()", b"0");
                    if !fresh {
                        exchange(b"GetPlayStatus()", reply);
                        if exceeds {
                            wait.recv_timeout(WAIT).unwrap();
                            pipe.disconnect();
                        }
                    }
                };
                serve(false);
                if exceeds {
                    ready.send(()).unwrap();
                    serve(true);
                }
                while !stop.load(Ordering::Acquire) {
                    let _ = cancel.wait_bounded(50);
                }
            },
        )
        .unwrap();
        let result = runtime().block_on(measure(peer.pipe_name(), async move {
            retired.try_send(()).is_ok()
                && matches!(tokio::time::timeout(WAIT, resume).await, Ok(Ok(())))
        }));
        let ledger = peer.observation().received_messages;
        peer.stop_and_join();
        if exceeds {
            result.unwrap();
            assert_eq!(ledger.len(), 18);
        } else {
            assert!(matches!(result, Err(Failure::Check("status fit"))));
            assert_eq!(ledger.len(), 9);
        }
        assert_eq!(
            ledger
                .iter()
                .filter(|r| r.as_slice() == b"GetPlayStatus()")
                .count(),
            1
        );
    }
}

#[test]
#[ignore = "dedicated idle Steam lab, one external controller per compiler"]
fn live_status_limit() {
    use std::fs::File;
    use std::path::Path;
    for (key, value) in [
        ("PROFILE", "steam-paid"),
        ("BUILD", "4.0.35"),
        ("SCOPE", "identity"),
        ("LIMIT", "status-once"),
    ] {
        assert_eq!(
            std::env::var(format!("SOUNDPAD_M8_{key}")).as_deref(),
            Ok(value)
        );
    }
    assert_eq!(
        std::env::vars_os()
            .filter(|(key, _)| key
                .to_string_lossy()
                .to_ascii_uppercase()
                .starts_with("SOUNDPAD_M8_"))
            .count(),
        4
    );
    assert!(Path::new("approved").is_file() && !Path::new("continue").exists());
    File::create_new("begun").unwrap();
    runtime()
        .block_on(measure(DEFAULT_PIPE_NAME, async {
            File::create_new("retired").unwrap();
            let until = Instant::now() + Duration::from_secs(5);
            while Instant::now() < until {
                if Path::new("continue").is_file() {
                    return true;
                }
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
            false
        }))
        .unwrap();
    println!("status recovered fresh identity writes=18 shutdown=settled");
}
