//! Read-only message-boundary and second-open qualification on the fixed endpoint.
#![forbid(unsafe_code)]

mod interrupted_list;
mod resource_ownership;

use std::time::{Duration, Instant};

use crate::error::{AvailabilityKind, TransportError, TransportStage};
use crate::protocol::command::{Command, SideEffect};
use crate::protocol::response::ParsedResponse;
use crate::test_support::m8::{Plan, Scope};
use crate::transport::policy::TransportConfig;
use crate::transport::windows::engine::PipeConnection;
use crate::{DeliveryCertainty, RemoteControlVersion, SessionEdition};

fn unavailable_case(value: Option<&str>) -> Option<(AvailabilityKind, u32)> {
    // Independent expected Win32 outcomes for an operator-provisioned condition.
    match value? {
        "absent" => Some((AvailabilityKind::Absent, 2)),
        "denied" => Some((AvailabilityKind::AccessDenied, 5)),
        "busy" => Some((AvailabilityKind::Busy, 231)),
        _ => None,
    }
}

fn unavailable_result(error: TransportError) -> Option<(AvailabilityKind, u32)> {
    match error {
        TransportError::Unavailable {
            kind,
            stage: TransportStage::Connect,
            certainty: DeliveryCertainty::NotSent,
            win32_code: Some(code),
        } => Some((kind, code)),
        _ => None,
    }
}

#[test]
fn unavailable_classification_requires_an_exact_open_failure() {
    for invalid in [None, Some(""), Some("busy "), Some("unknown")] {
        assert!(unavailable_case(invalid).is_none());
    }
    for name in ["absent", "busy", "denied"] {
        let (kind, code) = unavailable_case(Some(name)).unwrap();
        let failure = |stage, win32_code| TransportError::Unavailable {
            kind,
            stage,
            win32_code,
            certainty: DeliveryCertainty::NotSent,
        };
        let expected = Some((kind, code));
        assert_eq!(
            unavailable_result(failure(TransportStage::Connect, Some(code))),
            expected
        );
        assert_ne!(
            unavailable_result(failure(TransportStage::Connect, Some(0))),
            expected
        );
        assert!(unavailable_result(failure(TransportStage::Connect, None)).is_none());
        assert!(unavailable_result(failure(TransportStage::Read, Some(code))).is_none());
        assert!(
            unavailable_result(TransportError::Unavailable {
                kind,
                stage: TransportStage::Connect,
                win32_code: Some(code),
                certainty: DeliveryCertainty::MayHaveExecuted,
            })
            .is_none()
        );
    }
}

#[test]
#[ignore = "requires a separately provisioned unavailable endpoint"]
fn unavailable_open_only() {
    let plan = Plan::from_settings(|name| std::env::var_os(name)).unwrap();
    assert_eq!(plan.scope, Scope::Identity);
    let expected = unavailable_case(std::env::var("SOUNDPAD_M8_P02").ok().as_deref())
        .expect("explicit P02 selection required");
    let start = Instant::now();
    let result = PipeConnection::connect_default(TransportConfig::default_provisional());
    let micros = start.elapsed().as_micros();
    match result {
        Ok(connection) => {
            eprintln!("P02 open_us={micros} unexpected open, no request sent");
            if let Err(error) = connection.shutdown() {
                eprintln!("P02 shutdown also failed {error:?}");
            }
            panic!("P02 unexpected open, no request sent");
        }
        Err(error) => {
            println!("P02 open_us={micros} error={error:?}");
            assert_eq!(unavailable_result(error), Some(expected));
        }
    }
}

#[test]
#[ignore = "requires an independently identified Soundpad profile with an empty disposable list"]
fn empty_library_framing_and_second_open() {
    use Command::*;
    let plan = Plan::from_settings(|name| std::env::var_os(name)).unwrap();
    // Limit byte-at-a-time reads to the empty fixture.
    assert_eq!(plan.scope, Scope::Disposable { sounds: 0 });
    for chunk in [1, 32, 4096] {
        let mut config = TransportConfig::default_provisional();
        config.read_chunk_bytes = chunk;
        // Bound byte-at-a-time work even if the list changes after the count.
        config.limits.max_response_bytes = 4096;
        let start = Instant::now();
        let mut first = PipeConnection::connect_default(config).unwrap();
        println!("P02 open_us={}", start.elapsed().as_micros());
        let mut query = |cmd: Command<'_>| {
            let desc = cmd.descriptor();
            assert_eq!(desc.side_effect, SideEffect::ReadOnly);
            let result = first.exchange(&cmd).unwrap();
            let bytes = result.metrics.logical_response_len;
            let info = result.pipe_info;
            println!(
                "P01 {} chunk={chunk} bytes={bytes} reads={} flags={} mode={}",
                desc.matrix_id, info.read_chunks, info.pipe_flags, info.read_mode_flags
            );
            assert_eq!(info.pipe_flags & 0x4, 0x4);
            assert_eq!(info.read_mode_flags & 0x2, 0x2);
            assert_eq!(info.read_chunks, bytes.div_ceil(chunk));
            result.parsed
        };
        let ParsedResponse::RemoteControlVersion(rc) = query(GetRemoteControlVersion) else {
            panic!("RC version missing");
        };
        assert!(rc >= RemoteControlVersion::new(1, 1, 2));
        assert!(
            matches!(query(GetVersion), ParsedResponse::ProductVersion(v) if v.as_str() == plan.build)
        );
        assert!(
            matches!(query(IsTrial), ParsedResponse::Flag(t) if t == (plan.edition == SessionEdition::Trial))
        );
        assert!(matches!(query(IsAlive), ParsedResponse::Ack));
        assert!(matches!(
            query(GetSoundFileCount),
            ParsedResponse::UnsignedU64(0)
        ));
        assert!(
            matches!(query(GetSoundlist), ParsedResponse::SoundList(list) if list.sounds().is_empty())
        );
        assert!(
            matches!(query(GetVersion), ParsedResponse::ProductVersion(v) if v.as_str() == plan.build)
        );

        if chunk == 4096 {
            config.connect_timeout = Duration::from_millis(250);
            let start = Instant::now();
            match PipeConnection::connect_default(config) {
                Ok(mut second) => {
                    println!("P02 second_open_us={}", start.elapsed().as_micros());
                    assert!(
                        matches!(second.exchange(&GetRemoteControlVersion).unwrap().parsed, ParsedResponse::RemoteControlVersion(v) if v == rc)
                    );
                    assert!(
                        matches!(second.exchange(&GetVersion).unwrap().parsed, ParsedResponse::ProductVersion(v) if v.as_str() == plan.build)
                    );
                    assert!(
                        matches!(second.exchange(&IsTrial).unwrap().parsed, ParsedResponse::Flag(v) if v == (plan.edition == SessionEdition::Trial))
                    );
                    for gap in [0, 1, 10] {
                        let start = Instant::now();
                        for i in 0..24 {
                            if i != 0 && gap != 0 {
                                std::thread::sleep(Duration::from_millis(gap));
                            }
                            if i % 2 == 0 {
                                assert!(
                                    matches!(first.exchange(&GetVersion).unwrap().parsed, ParsedResponse::ProductVersion(v) if v.as_str() == plan.build)
                                );
                            } else {
                                assert!(
                                    matches!(second.exchange(&GetRemoteControlVersion).unwrap().parsed, ParsedResponse::RemoteControlVersion(v) if v == rc)
                                );
                            }
                        }
                        println!(
                            "P08 two_pipes gap_ms={gap} calls=24 elapsed_us={}",
                            start.elapsed().as_micros()
                        );
                    }
                    second.shutdown().unwrap();
                }
                Err(TransportError::Unavailable {
                    kind: AvailabilityKind::Busy,
                    certainty: DeliveryCertainty::NotSent,
                    win32_code,
                    ..
                }) => println!(
                    "P02 busy NotSent code={win32_code:?} elapsed_us={}",
                    start.elapsed().as_micros()
                ),
                Err(error) => panic!("unexpected second open: {error:?}"),
            }
            assert!(matches!(
                first.exchange(&IsAlive).unwrap().parsed,
                ParsedResponse::Ack
            ));
        }
        first.shutdown().unwrap();
    }
}

#[test]
fn native_read_disconnect_matches_recovery_precondition() {
    use super::fake_server::{
        TestPipeTransportBackend, spawn_disconnect_during_second_ping_fake_server,
    };
    use crate::transport::windows::retirement::RetirementCoordinator;
    let server = spawn_disconnect_during_second_ping_fake_server("m8_read_loss").unwrap();
    let backend = std::sync::Arc::new(TestPipeTransportBackend::new(
        server.pipe_name(),
        RetirementCoordinator::new(),
    ));
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(async {
            let client =
                crate::Client::connect_with_backend(crate::ClientConfig::default(), backend)
                    .await
                    .unwrap();
            client.ping().await.unwrap();
            let loss = client.ping().await.unwrap_err();
            assert!(
                crate::test_support::m8_tests::recovery::read_disconnect(&loss),
                "{loss:?}"
            );
            assert!(client.capability_snapshot().is_none());
            client.shutdown().await.unwrap();
        });
    assert_eq!(
        server.observation().received_messages,
        [b"IsAlive()", b"IsAlive()"]
    );
    server.stop_and_join();
}

#[test]
#[ignore = "requires an independently verified, populated disposable fixture"]
fn populated_message_size_and_following_reply() {
    measure_populated(false);
}

#[test]
#[ignore = "requires the verified 1200-row Steam control layout"]
fn control_message_size_and_following_reply() {
    assert!(std::env::var("SOUNDPAD_M8_LAYOUT").as_deref() == Ok("large"));
    assert!(std::env::var("SOUNDPAD_M8_PROFILE").as_deref() == Ok("steam-paid"));
    measure_populated(true);
}

fn measure_populated(control: bool) {
    use Command::*;
    let plan = Plan::from_settings(|name| std::env::var_os(name)).unwrap();
    let Scope::Disposable { sounds } = plan.scope else {
        panic!("disposable fixture required")
    };
    let clips = plan.clips.as_deref().expect("populated fixture required");
    if control {
        assert_eq!(sounds, 1200);
        assert_eq!(plan.build, "4.0.35");
    }
    let config = TransportConfig::default_provisional();
    let mut pipe = PipeConnection::connect_default(config).unwrap();
    let mut query = |cmd: Command<'_>| {
        assert_eq!(cmd.descriptor().side_effect, SideEffect::ReadOnly);
        let response = pipe.exchange(&cmd).unwrap();
        let bytes = response.metrics.logical_response_len;
        assert_eq!(response.pipe_info.pipe_flags & 4, 4);
        assert_eq!(response.pipe_info.read_mode_flags & 2, 2);
        assert_eq!(
            response.pipe_info.read_chunks,
            bytes.div_ceil(config.read_chunk_bytes)
        );
        println!(
            "P04 {} bytes={bytes} reads={}",
            cmd.descriptor().matrix_id,
            response.pipe_info.read_chunks
        );
        (response.parsed, bytes)
    };
    assert!(
        matches!(query(GetRemoteControlVersion).0, ParsedResponse::RemoteControlVersion(rc) if rc >= RemoteControlVersion::new(1,1,2))
    );
    assert!(
        matches!(query(GetVersion).0, ParsedResponse::ProductVersion(v) if v.as_str() == plan.build)
    );
    assert!(
        matches!(query(IsTrial).0, ParsedResponse::Flag(v) if v == (plan.edition == SessionEdition::Trial))
    );
    assert!(
        matches!(query(GetSoundFileCount).0,ParsedResponse::UnsignedU64(n) if n == sounds as u64)
    );
    let (ParsedResponse::SoundList(list), bytes) = query(GetSoundlist) else {
        panic!("missing list")
    };
    if control {
        let target = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target");
        let root = target.join(clips);
        assert_eq!(list.sounds().len(), 1200);
        for (offset, item) in list.sounds().iter().enumerate() {
            let index = offset + 1;
            let path = match index {
                1 | 2 => root
                    .join(format!("set {}", index + 1))
                    .join("duplicate.wav"),
                3 => target.join(format!("{clips}-controls")).join("control.wav"),
                _ => root.join("bulk").join(format!("clip-{index:04}.wav")),
            };
            assert!(
                item.index().get() as usize == index
                    && item.url_text().is_some()
                    && item.url_text() == path.to_str()
                    && item.title() == path.file_stem().and_then(|v| v.to_str())
            );
        }
    } else {
        crate::test_support::m8::verify_manifest_order(list.sounds(), clips, sounds).unwrap();
    }
    if sounds == 1200 {
        assert!(bytes > 65_536);
    }
    assert!(
        matches!(query(GetVersion).0, ParsedResponse::ProductVersion(v) if v.as_str() == plan.build)
    );
    pipe.shutdown().unwrap();
}

#[test]
#[ignore = "requires an identified Windows lab profile and isolated handle measurement"]
fn sustained_public_client_handles() {
    measure_sessions(1);
}

#[test]
#[ignore = "requires permission for ten sustained read-only sessions"]
fn repeated_public_client_handles() {
    assert!(std::env::var("SOUNDPAD_M8_SERIES").as_deref() == Ok("10x1000"));
    measure_sessions(10);
}

fn measure_sessions(count: usize) {
    use super::fake_server::{process_handle_count, wait_handle_baseline};
    let plan = Plan::from_settings(|name| std::env::var_os(name)).unwrap();
    assert_eq!(plan.scope, Scope::Sustained);
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(async {
            let baseline = process_handle_count().unwrap();
            for epoch in 1..=count {
                let client = crate::Client::connect().await.unwrap();
                let connected = process_handle_count().unwrap();
                crate::test_support::m8::run(client, &plan).await.unwrap();
                wait_handle_baseline(baseline);
                let settled = process_handle_count().unwrap();
                println!("P08 epoch={epoch} process_handles={baseline}/{connected}/{settled}");
                assert_eq!(settled, baseline);
            }
        });
}
