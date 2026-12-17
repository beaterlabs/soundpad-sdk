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

pub(crate) mod recovery;
mod retained;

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

fn corpus_plan(count: &str, name: Option<&str>, profile: &str) -> Result<Plan, &'static str> {
    Plan::from_settings(|key| match key {
        "SOUNDPAD_M8_PROFILE" => Some(profile.into()),
        "SOUNDPAD_M8_BUILD" => Some("4.0.35".into()),
        "SOUNDPAD_M8_SCOPE" => Some("disposable".into()),
        "SOUNDPAD_M8_COUNT" => Some(count.into()),
        "SOUNDPAD_M8_CLIPS" => name.map(Into::into),
        _ => unreachable!(),
    })
}

const CORPUS: &str = "m8-clips-abcdefgh";

#[test]
fn populated_preflight_requires_a_local_corpus_and_limits_trial() {
    for name in [
        None,
        Some(""),
        Some("m8-clips-abc/defg"),
        Some("../clips"),
        Some("m8-clips-123456789"),
    ] {
        assert!(corpus_plan("3", name, "steam-paid").is_err());
    }
    for count in ["0", "5", "1200"] {
        assert!(corpus_plan(count, Some(CORPUS), "standalone-trial").is_err());
    }
    assert!(corpus_plan("3", Some(CORPUS), "standalone-trial").is_ok());
}

fn sound_xml(i: usize) -> String {
    let (folder, title) = match i {
        1 => ("set 1".to_owned(), "café 日本語 🎵".to_owned()),
        2 | 3 => (format!("set {i}"), "duplicate".to_owned()),
        _ => ("bulk".to_owned(), format!("clip-{i:04}")),
    };
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("target")
        .join(CORPUS)
        .join(folder)
        .join(format!("{title}.wav"));
    let url = path
        .to_str()
        .unwrap()
        .replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;");
    let duration = if i <= 3 { "0:08" } else { "0:00.250" };
    format!(
        r#"<Sound index="{i}" url="{url}" title="{title}" artist="" tag="x &amp; y" duration="{duration}" playCount="0"/>"#
    )
}

fn populated(id: CommandId, wire: &[u8], count: usize, fault: Option<CommandId>) -> ParsedResponse {
    use CommandId::*;
    let xml = match id {
        Rc23 | Rc24 | Rc25 => {
            let (start, end) = match wire {
                b"GetSoundlist()" => (1, count),
                b"GetSoundlist(2)" => (2, count),
                b"GetSoundlist(2,2)" => (2, count.min(2)),
                b"GetSoundlist(2,3)" => (2, count.min(3)),
                _ => unreachable!(),
            };
            let body = (start..=end).map(sound_xml).collect::<String>();
            let mut xml = format!("<Soundlist>{body}</Soundlist>");
            if id == Rc23 && count == 1200 {
                assert!(xml.len() > 65_536);
            }
            if fault == Some(id) {
                xml = xml.replace("set 2", "set 3");
            }
            xml
        }
        Rc53 | Rc54 if count >= 3 => {
            let flags = std::str::from_utf8(wire).unwrap();
            let sounds = if flags.contains("true, ") {
                sound_xml(3) + &sound_xml(1)
            } else {
                String::new()
            };
            let icon = if flags.ends_with(", true)") {
                r#" icon="YWJj""#
            } else {
                ""
            };
            let child = format!(r#"<Category index="9" name="子 🎵"{icon}>{sounds}</Category>"#);
            if id == Rc53 {
                let empty = if fault == Some(id) { "wrong" } else { "Empty" };
                format!(
                    r#"<Categories><Category index="1"/><Category index="7" name="M8 café"><Category index="8" name="{empty}"/>{child}</Category></Categories>"#
                )
            } else {
                assert!(flags.starts_with("GetCategory(9, "));
                let child = if fault == Some(id) {
                    child.replace("子 🎵", "wrong")
                } else {
                    child
                };
                format!("<Categories>{child}</Categories>")
            }
        }
        _ => return reply(id, wire, count),
    };
    parse_response(id, xml.as_bytes(), &ProtocolLimits::default_provisional()).unwrap()
}

#[test]
fn populated_oracle_checks_paths_order_nested_fields_and_first_failure() {
    use CommandId::*;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    for (count, fault) in [
        (1, None),
        (3, None),
        (1200, None),
        (3, Some(Rc23)),
        (3, Some(Rc53)),
        (3, Some(Rc54)),
    ] {
        let plan = corpus_plan(&count.to_string(), Some(CORPUS), "steam-paid").unwrap();
        let backend = Arc::new(
            MockTransport::new().with_responder(move |id, wire| populated(id, wire, count, fault)),
        );
        runtime.block_on(async {
            let client = Client::connect_with_backend(ClientConfig::default(), backend.clone())
                .await
                .unwrap();
            let result = run(client, &plan).await;
            assert_eq!(result.is_err(), fault.is_some());
            if let Err(error) = result {
                assert!(!error.to_string().contains(CORPUS));
            }
        });
        let state = backend.snapshot();
        assert_eq!(state.live_or_retiring_sessions, 0);
        assert_eq!(state.sent_commands.last().unwrap().0, fault.unwrap_or(Rc41));
        if fault == Some(Rc23) {
            assert_eq!(
                state
                    .sent_commands
                    .iter()
                    .map(|(id, _)| *id)
                    .collect::<Vec<_>>(),
                [Rc30, Rc29, Rc58, Rc41, Rc30, Rc29, Rc58, Rc18, Rc23]
            );
        }
        assert!(
            state
                .sent_commands
                .iter()
                .all(|(id, _)| id.descriptor().side_effect == SideEffect::ReadOnly)
        );
    }
}

#[test]
fn changing_root_count_metadata_or_icon_stops_before_the_next_direct_query() {
    use CommandId::*;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    for (change, reason) in [
        (
            r#"<Category index="7" name="private marker" icon="YWJj"><Sound index="1"/></Category>"#,
            "P10 unexpected membership",
        ),
        (
            r#"<Category index="7"/><Category index="8"/>"#,
            "P10 changed root count",
        ),
        (
            r#"<Category index="7" name="changed"/>"#,
            "P10 changed category metadata",
        ),
        (
            r#"<Category index="7" name="private marker" icon="eHl6"/>"#,
            "P10 changed icon",
        ),
    ] {
        let backend = Arc::new(MockTransport::new().with_responder(move |id, wire| {
            if id == Rc53 && wire.ends_with(b"(true, true)") {
                let xml = format!("<Categories>{change}</Categories>");
                parse_response(id, xml.as_bytes(), &ProtocolLimits::default()).unwrap()
            } else {
                reply(id, wire, 0)
            }
        }));
        let plan = Plan::parse("steam-paid", "4.0.35", "disposable", Some("0")).unwrap();
        runtime.block_on(async {
            let client = Client::connect_with_backend(ClientConfig::default(), backend.clone())
                .await
                .unwrap();
            assert_eq!(run(client, &plan).await.unwrap_err().to_string(), reason);
        });
        let state = backend.snapshot();
        assert_eq!(state.live_or_retiring_sessions, 0);
        assert_eq!(state.sent_commands.last().unwrap().0, Rc53);
        assert_eq!(
            state
                .sent_commands
                .iter()
                .filter(|(id, _)| *id == Rc54)
                .count(),
            3
        );
    }
}

#[test]
fn singleton_membership_must_survive_an_icon_flag_change() {
    use CommandId::*;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let backend = Arc::new(MockTransport::new().with_responder(|id, wire| {
        if id == Rc53 && wire.ends_with(b"(true, true)") {
            let xml = format!(r#"<Categories><Category index="7" name="private marker" icon="YWJj">{}</Category></Categories>"#, sound_xml(1));
            parse_response(id, xml.as_bytes(), &ProtocolLimits::default()).unwrap()
        } else {
            populated(id, wire, 1, None)
        }
    }));
    let plan = corpus_plan("1", Some(CORPUS), "steam-paid").unwrap();
    runtime.block_on(async {
        let client = Client::connect_with_backend(ClientConfig::default(), backend.clone())
            .await
            .unwrap();
        assert_eq!(
            run(client, &plan).await.unwrap_err().to_string(),
            "P10 changed membership"
        );
    });
    let state = backend.snapshot();
    assert_eq!(state.live_or_retiring_sessions, 0);
    assert_eq!(state.sent_commands.last().unwrap().0, Rc53);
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
                "SOUNDPAD_M8_COUNT" | "SOUNDPAD_M8_CLIPS" => return None,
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
        (Rc28, Rc28, "P07 playback not stopped"),
        (Rc21, Rc21, "P07 recording not idle"),
        (Rc25, Rc25, "I-25 inclusive range"),
    ] {
        let backend = Arc::new(MockTransport::new().with_responder(move |id, wire| {
            if id == bad {
                return match id {
                    Rc30 => ParsedResponse::RemoteControlVersion(crate::RemoteControlVersion::new(
                        1, 1, 1,
                    )),
                    Rc18 => ParsedResponse::UnsignedU64(2),
                    Rc28 => ParsedResponse::PlayStatus(crate::PlayStatus::Playing),
                    Rc21 => parse_response(id, b"1", &ProtocolLimits::default()).unwrap(),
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
