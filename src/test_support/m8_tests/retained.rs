//! Read-only P04/P10 projections through the real client worker and parser.
#![forbid(unsafe_code)]

use super::*;
use crate::CategoryFields;
use crate::client::tests::mock_transport::ExchangeStep;
use crate::test_support::m8::{Failure, retained};

fn sound(i: usize) -> String {
    let title = match i {
        2 | 1201 => "duplicate",
        1202 => "M8-Ã©",
        _ => "fixture",
    };
    format!(r#"<Sound index="{i}" title="{title}" artist=""/>"#)
}

fn list(indexes: impl IntoIterator<Item = usize>) -> String {
    let body: String = indexes.into_iter().map(sound).collect();
    format!("<Soundlist>{body}</Soundlist>")
}

fn category_pair(sounds: bool, icons: bool) -> (String, String) {
    let node = |index, body: &str| {
        let icon = if icons { r#" icon="YWJj""# } else { "" };
        format!(r#"<Category index="{index}" name="node-{index}"{icon}>{body}</Category>"#)
    };
    let mut default = String::new();
    let mut child = String::new();
    if sounds {
        default = [3, 1, 2].into_iter().chain(4..=1200).map(sound).collect();
        child = sound(1202) + &sound(1201);
    }
    let parent = node(4, &(node(5, "") + &node(6, &child)));
    let mut tree = node(1, "") + &node(2, &default) + &node(3, "") + &parent;
    for i in 7..=12 {
        tree.push_str(&node(i, ""));
    }
    (
        format!("<Categories>{tree}</Categories>"),
        format!("<Categories>{parent}</Categories>"),
    )
}

fn script() -> Vec<(CommandId, String, String)> {
    use CommandId::*;
    let mut rows = vec![
        (Rc23, "GetSoundlist()".into(), list(1..=1202)),
        (Rc25, "GetSoundlist(1,1202)".into(), list(1..=1202)),
        (Rc24, "GetSoundlist(1200)".into(), list(1200..=1202)),
        (Rc25, "GetSoundlist(1200,1202)".into(), list(1200..=1202)),
        (Rc25, "GetSoundlist(1201,1201)".into(), list([1201])),
        (Rc24, "GetSoundlist(1202)".into(), list([1202])),
        (Rc25, "GetSoundlist(1202,1202)".into(), list([1202])),
        (Rc24, "GetSoundlist(1203)".into(), list([])),
        (Rc25, "GetSoundlist(1203,1203)".into(), list([])),
        (Rc25, "GetSoundlist(1201,1203)".into(), list([1201, 1202])),
    ];
    for (sounds, icons) in [(false, false), (true, false), (false, true), (true, true)] {
        let (tree, parent) = category_pair(sounds, icons);
        rows.push((Rc53, format!("GetCategories({sounds}, {icons})"), tree));
        rows.push((Rc54, format!("GetCategory(4, {sounds}, {icons})"), parent));
    }
    rows
}

async fn exercise(client: &Client) -> Result<(), Failure> {
    let all = client.sound_list().await?;
    retained::ranges(client, all.sounds()).await?;
    let mut projection = retained::Projection::default();
    for fields in [
        CategoryFields::METADATA_ONLY,
        CategoryFields::WITH_SOUNDS,
        CategoryFields::WITH_ICONS,
        CategoryFields::WITH_SOUNDS_AND_ICONS,
    ] {
        let tree = client.categories(fields).await?;
        projection
            .check(client, fields, &tree, all.sounds())
            .await?;
    }
    Ok(())
}

#[test]
fn retained_slices_and_wrapped_parent_stop_at_first_inconsistency() {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let script = script();
    let cases = [
        (script.len(), String::new(), ""),
        (4, list([2]), "P10 retained range mismatch"),
        (
            6,
            list([1202]).replace("Ã©", "é"),
            "P10 retained range mismatch",
        ),
        (7, list([1202]), "P10 retained range mismatch"),
        (9, list([1201]), "P10 retained range mismatch"),
        (
            10,
            script[10].2.replace("index=\"12\"", "index=\"11\""),
            "P10 category order or depth",
        ),
        (
            11,
            script[11].2.replace("node-5", "other"),
            "P10 direct parent or child mismatch",
        ),
        (
            12,
            script[12].2.replace(&sound(3), &sound(1)),
            "P10 retained members",
        ),
        (
            13,
            script[13].2.replace(&sound(1201), &sound(2)),
            "P10 direct parent or child mismatch",
        ),
        (
            14,
            script[14].2.replacen("YWJj", "", 1),
            "P10 retained icon presence",
        ),
        (
            15,
            script[15].2.replace("YWJj", "eHl6"),
            "P10 direct parent or child mismatch",
        ),
        (
            16,
            script[16].2.replace("node-12", "other"),
            "P10 category metadata changed",
        ),
        (
            16,
            script[16].2.replacen("YWJj", "eHl6", 1),
            "P10 category icon changed",
        ),
        (
            17,
            script[17].2.replace(&sound(1202), ""),
            "P10 direct parent or child mismatch",
        ),
    ];
    for (fault, alternate, expected) in cases {
        let backend = Arc::new(MockTransport::new());
        let mut ledger = Vec::new();
        for (i, (id, wire, xml)) in script.iter().enumerate().take(fault + 1) {
            assert_eq!(id.descriptor().side_effect, SideEffect::ReadOnly);
            let frame = if i == fault { &alternate } else { xml };
            let reply = parse_response(*id, frame.as_bytes(), &ProtocolLimits::default()).unwrap();
            backend.push_exchange(ExchangeStep::Response(Ok(reply)));
            ledger.push((*id, wire.as_bytes().to_vec()));
        }
        runtime.block_on(async {
            let client = Client::connect_with_backend(ClientConfig::default(), backend.clone())
                .await
                .unwrap();
            let result = exercise(&client).await;
            client.shutdown().await.unwrap();
            if expected.is_empty() {
                result.unwrap();
            } else {
                assert!(matches!(result, Err(Failure::Check(check)) if check == expected));
            }
        });
        let state = backend.snapshot();
        assert_eq!(state.connect_calls, 1);
        assert_eq!(state.sent_commands, ledger);
        assert_eq!(state.live_or_retiring_sessions, 0);
    }
}
