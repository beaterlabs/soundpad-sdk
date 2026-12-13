//! Read-only message-boundary and second-open qualification on the fixed endpoint.
#![forbid(unsafe_code)]

use std::time::{Duration, Instant};

use crate::error::{AvailabilityKind, TransportError};
use crate::protocol::command::{Command, SideEffect};
use crate::protocol::response::ParsedResponse;
use crate::test_support::m8::{Plan, Scope};
use crate::transport::policy::TransportConfig;
use crate::transport::windows::engine::PipeConnection;
use crate::{DeliveryCertainty, RemoteControlVersion, SessionEdition};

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
#[ignore = "requires an identified Windows lab profile and isolated handle measurement"]
fn sustained_public_client_handles() {
    use super::fake_server::{process_handle_count, wait_handle_baseline};
    let plan = Plan::from_settings(|name| std::env::var_os(name)).unwrap();
    assert_eq!(plan.scope, Scope::Sustained);
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(async {
            let baseline = process_handle_count().unwrap();
            let client = crate::Client::connect().await.unwrap();
            let connected = process_handle_count().unwrap();
            crate::test_support::m8::run(client, &plan).await.unwrap();
            wait_handle_baseline(baseline);
            let settled = process_handle_count().unwrap();
            println!("P08 process_handles={baseline}/{connected}/{settled}");
            assert_eq!(settled, baseline);
        });
}
