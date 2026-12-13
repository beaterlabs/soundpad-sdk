//! Exercise the live program through the serialized worker with synthetic replies.
#![forbid(unsafe_code)]

use std::sync::Arc;

use super::m8::{Plan, run};
use crate::client::tests::mock_transport::MockTransport;
use crate::protocol::{
    command::{COMMAND_DESCRIPTORS, CommandId, SideEffect},
    limits::ProtocolLimits,
    response::{ParsedResponse, parse_response},
};
use crate::{Client, ClientConfig};

#[test]
fn shutdown_errors_fail_successful_runs_and_preserve_the_first_failure() {
    use super::m8::{Failure, finish};
    let cleanup_error = || crate::SoundIndex::try_new(0).map(|_| ());
    assert!(matches!(
        finish(Ok(()), cleanup_error()),
        Err(Failure::Query(_))
    ));
    assert!(matches!(
        finish(Err(Failure::Check("first")), cleanup_error()),
        Err(Failure::Check("first"))
    ));
}

#[test]
fn pacing_uses_one_session_and_preserves_reply_attribution() {
    use CommandId::{Rc29, Rc30};
    assert!(Plan::from_settings(|_| None).is_err());
    let plan = Plan::from_settings(|name| {
        Some(
            match name {
                "SOUNDPAD_M8_PROFILE" => "steam-paid",
                "SOUNDPAD_M8_BUILD" => "4.0.35",
                "SOUNDPAD_M8_SCOPE" => "pacing",
                "SOUNDPAD_M8_COUNT" => return None,
                _ => panic!("unexpected setting"),
            }
            .into(),
        )
    })
    .unwrap();
    let backend = Arc::new(MockTransport::new());
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .start_paused(true)
        .build()
        .unwrap()
        .block_on(async {
            let client = Client::connect_with_backend(ClientConfig::default(), backend.clone())
                .await
                .unwrap();
            let start = tokio::time::Instant::now();
            run(client, &plan).await.unwrap();
            assert!(start.elapsed() >= std::time::Duration::from_millis(23 * 11));
        });
    let state = backend.snapshot();
    assert_eq!(state.connect_calls, 1);
    assert_eq!(state.live_or_retiring_sessions, 0);
    assert_eq!(state.sent_commands.len(), 7 + 72);
    for pair in state.sent_commands[7..].as_chunks::<2>().0 {
        assert_eq!([pair[0].0, pair[1].0], [Rc29, Rc30]);
    }
}

#[test]
fn sustained_readers_share_one_session_and_send_exactly_four_getters_per_batch() {
    use CommandId::{Rc29, Rc30, Rc41, Rc58};
    let plan = Plan::parse("standalone-trial", "4.0.35", "sustained", None).unwrap();
    let backend = Arc::new(MockTransport::new());
    backend.set_is_trial(true);
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .start_paused(true)
        .build()
        .unwrap()
        .block_on(async {
            let client = Client::connect_with_backend(ClientConfig::default(), backend.clone())
                .await
                .unwrap();
            run(client, &plan).await.unwrap();
        });
    let state = backend.snapshot();
    assert_eq!(state.connect_calls, 1);
    assert_eq!(state.live_or_retiring_sessions, 0);
    assert_eq!(state.sent_commands.len(), 7 + 1000);
    for batch in state.sent_commands[7..].as_chunks::<4>().0 {
        for id in [Rc29, Rc30, Rc41, Rc58] {
            assert_eq!(batch.iter().filter(|(actual, _)| *actual == id).count(), 1);
        }
    }
}

#[test]
fn fails_closed_on_older_rc_changed_count_or_wrong_range() {
    use CommandId::*;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    for (bad, last, reason) in [
        (Rc30, Rc29, "P12 incomplete identity"),
        (Rc18, Rc18, "I-18 fixture count"),
        (Rc25, Rc25, "I-25 inclusive range"),
    ] {
        let backend = Arc::new(MockTransport::new().with_responder(move |id, wire| {
            if id == bad {
                return match id {
                    Rc30 => ParsedResponse::RemoteControlVersion(crate::RemoteControlVersion::new(
                        1, 1, 1,
                    )),
                    Rc18 => ParsedResponse::UnsignedU64(2),
                    Rc25 => reply(id, b"GetSoundlist(2,3)", 3),
                    _ => unreachable!(),
                };
            }
            reply(id, wire, 3)
        }));
        let plan = Plan::parse("steam-paid", "4.0.35", "disposable", Some("3")).unwrap();
        runtime.block_on(async {
            let client = Client::connect_with_backend(ClientConfig::default(), backend.clone())
                .await
                .unwrap();
            let error = run(client, &plan).await.unwrap_err();
            assert_eq!(error.to_string(), reason);
            assert!(!format!("{error:?}").contains("private marker"));
        });
        let state = backend.snapshot();
        assert_eq!(state.connect_calls, 1);
        assert_eq!(state.live_or_retiring_sessions, 0);
        assert_eq!(state.sent_commands.last().unwrap().0, last);
        if bad == Rc18 {
            assert_eq!(
                state
                    .sent_commands
                    .iter()
                    .map(|(id, _)| *id)
                    .collect::<Vec<_>>(),
                [Rc30, Rc29, Rc58, Rc41, Rc30, Rc29, Rc58, Rc18]
            );
        }
        assert_eq!(
            state
                .sent_commands
                .iter()
                .filter(|(id, _)| *id == bad)
                .count(),
            1
        );
    }
}

fn reply(id: CommandId, wire: &[u8], count: usize) -> ParsedResponse {
    use CommandId::*;
    assert_eq!(id.descriptor().side_effect, SideEffect::ReadOnly);
    let text = match id {
        Rc30 => "1.1.2".to_owned(),
        Rc29 => "4.0.35".to_owned(),
        Rc41 => "R-200".to_owned(),
        Rc18 => count.to_string(),
        Rc19 | Rc20 | Rc21 | Rc22 | Rc38 | Rc58 => "0".to_owned(),
        Rc26 => "Ready private marker".to_owned(),
        Rc27 => String::new(),
        Rc28 => "STOPPED".to_owned(),
        Rc37 => "37".to_owned(),
        Rc23 | Rc24 | Rc25 => {
            use std::fmt::Write;
            let (first, last) = match wire {
                b"GetSoundlist()" => (1, count),
                b"GetSoundlist(2)" => (2, count),
                b"GetSoundlist(2,2)" => (2, count.min(2)),
                b"GetSoundlist(2,3)" => (2, count.min(3)),
                _ => panic!("unexpected range"),
            };
            let mut xml = String::from("<Soundlist>");
            for i in first..=last {
                write!(xml, r#"<Sound index="{i}" title="café 日本語 🎵" artist="synthetic" playCount="{i}"/>"#).unwrap();
            }
            xml.push_str("</Soundlist>");
            if id == Rc23 && count == 1200 {
                assert!(xml.len() > 65_536);
            }
            xml
        }
        Rc53 | Rc54 => {
            let icon = if wire.ends_with(b", true)") {
                r#" icon="YWJj""#
            } else {
                ""
            };
            format!(
                r#"<Categories><Category index="7" name="private marker"{icon}><Category index="9"/></Category></Categories>"#
            )
        }
        _ => panic!("unexpected command"),
    };
    parse_response(id, text.as_bytes(), &ProtocolLimits::default_provisional()).unwrap()
}

#[test]
fn all_and_only_queries_across_empty_singleton_and_large_fixtures() {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    for count in [0, 1, 3, 1200] {
        let backend =
            Arc::new(MockTransport::new().with_responder(move |id, wire| reply(id, wire, count)));
        runtime.block_on(async {
            let plan = Plan::parse(
                "steam-paid",
                "4.0.35",
                "disposable",
                Some(&count.to_string()),
            )
            .unwrap();
            let client = Client::connect_with_backend(ClientConfig::default(), backend.clone())
                .await
                .unwrap();
            run(client, &plan).await.unwrap();
        });
        let state = backend.snapshot();
        assert_eq!(state.connect_calls, 1);
        assert_eq!(state.live_or_retiring_sessions, 0);
        let sent = &state.sent_commands;
        for descriptor in COMMAND_DESCRIPTORS {
            assert_eq!(
                sent.iter().any(|(id, _)| *id == descriptor.id),
                descriptor.side_effect == SideEffect::ReadOnly,
                "{}",
                descriptor.matrix_id
            );
        }
        let categories: Vec<_> = sent
            .iter()
            .filter(|(id, _)| *id == CommandId::Rc54)
            .map(|(_, wire)| std::str::from_utf8(wire).unwrap())
            .collect();
        assert_eq!(
            categories,
            [
                "GetCategory(7, false, false)",
                "GetCategory(7, true, false)",
                "GetCategory(7, false, true)",
                "GetCategory(7, true, true)"
            ]
        );
    }
}

#[test]
fn identity_failures_stop_before_fixture_queries_and_always_retire() {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    for (profile, build, trial, ok) in [
        ("steam-paid", "4.0.35", true, false),
        ("standalone-paid", "4.0.34", false, false),
        ("standalone-trial", "4.0.35", false, false),
        ("standalone-trial", "4.0.35", true, true),
        ("standalone-paid", "4.0.35", false, true),
    ] {
        let backend = Arc::new(MockTransport::new());
        backend.set_is_trial(trial);
        runtime.block_on(async {
            let plan = if ok {
                Plan::parse(profile, build, "identity", None)
            } else {
                Plan::parse(profile, build, "disposable", Some("0"))
            }
            .unwrap();
            let client = Client::connect_with_backend(ClientConfig::default(), backend.clone())
                .await
                .unwrap();
            assert_eq!(run(client, &plan).await.is_ok(), ok);
        });
        let state = backend.snapshot();
        assert_eq!(state.live_or_retiring_sessions, 0);
        use CommandId::*;
        let mut expected = vec![Rc30, Rc29, Rc58];
        if ok {
            expected.extend([Rc41, Rc30, Rc29, Rc58]);
        }
        assert_eq!(
            state
                .sent_commands
                .iter()
                .map(|(id, _)| *id)
                .collect::<Vec<_>>(),
            expected
        );
    }
}
