//! Exact wire and typed-response coverage of all 58 public command forms.

#![forbid(unsafe_code)]

use std::future::Future;
use std::path::Path;
use std::sync::Arc;
use std::task::{Context, Waker};
use std::time::Duration;

use super::mock_transport::{ExchangeStep, MockTransport, phase_barrier};
use crate::error::{FrameDisposition, TransportError, TransportStage};
use crate::protocol::command::CommandId;
use crate::protocol::limits::ProtocolLimits;
use crate::protocol::response::{ParsedResponse, parse_response};
use crate::{
    Category, CategoryFields, CategoryIndex, CategoryParent, CategoryPosition, CategorySelector,
    CategoryTree, CategoryView, Client, ClientConfig, DeliveryCertainty, Error, ErrorKind,
    ErrorStage, InputFailureKind, MillisecondOffset, OutputLines, PlayStatus, PlaybackTime,
    ProductVersion, ProtocolFailureKind, RecordingPeak, RecordingTime, RemoteControlVersion,
    RemovalMode, SeekPosition, SoundIndex, SoundList, SoundRange, SoundRow, Volume,
};

const PRIVATE_MARKER: &str = "private-fixture";
const SOUND_REPLY: &[u8] =
    br#"<Soundlist><Sound index="7" title="private-fixture" artist=""/><Sound index="2"/></Soundlist>"#;
const TREE_REPLY: &[u8] = br#"<Categories><Category index="2" name="private-fixture" icon="">
    <Category index="4" name=""/><Sound index="1" title="private-fixture"/>
</Category><Category index="1"/></Categories>"#;
const CATEGORY_REPLY: &[u8] =
    br#"<Category index="2" name="private-fixture"><Sound index="7"/></Category>"#;

fn si(index: i32) -> SoundIndex {
    SoundIndex::try_new(index).unwrap()
}

fn ci(index: i32) -> CategoryIndex {
    CategoryIndex::try_new(index).unwrap()
}

fn pos(position: i32) -> CategoryPosition {
    CategoryPosition::try_new(position).unwrap()
}

fn simple_path() -> &'static Path {
    Path::new(r"C:\mysounds\sound.mp3")
}

fn unicode_path() -> &'static Path {
    Path::new(r"D:\Audio Clips\café 日本語 🎵.flac")
}

fn assert_sound_list(result: &SoundList) {
    let sounds = result.sounds();
    assert_eq!(sounds.len(), 2);
    assert_eq!(sounds[0].index(), si(7));
    assert_eq!(sounds[0].title(), Some(PRIVATE_MARKER));
    assert_eq!(sounds[0].artist(), Some(""));
    assert_eq!(sounds[1].index(), si(2));
    assert_eq!(sounds[1].artist(), None);
    assert!(!format!("{result:?}").contains(PRIVATE_MARKER));
    assert!(!format!("{:?}", sounds[0]).contains(PRIVATE_MARKER));
}

fn assert_category_tree(result: &CategoryTree) {
    let mut roots = result.categories();
    let root = roots.next().unwrap();
    assert_eq!(root.index(), ci(2));
    assert_eq!(root.name(), Some(PRIVATE_MARKER));
    assert_eq!(root.icon_text().present(), Some(""));
    assert!(root.icon_text().was_requested());
    assert_eq!(root.sounds().present().unwrap()[0].index(), si(1));
    let child = root.subcategories().next().unwrap();
    assert_eq!(child.index(), ci(4));
    assert_eq!(child.name(), Some(""));
    assert!(child.sounds().present().is_none());
    assert!(child.sounds().was_requested());
    let second_root = roots.next().unwrap();
    assert_eq!(second_root.index(), ci(1));
    assert_eq!(second_root.name(), None);
    assert!(roots.next().is_none());
    for debug in [
        format!("{result:?}"),
        format!("{root:?}"),
        format!("{:?}", root.sounds()),
    ] {
        assert!(!debug.contains(PRIVATE_MARKER));
    }
}

fn assert_category(result: &Category) {
    let view = result.as_view();
    assert_eq!(view.index(), ci(2));
    assert_eq!(view.name(), Some(PRIVATE_MARKER));
    assert!(view.icon_text().was_requested());
    assert_eq!(view.icon_text().present(), None);
    assert!(!view.sounds().was_requested());
    assert_eq!(view.sounds().present().unwrap()[0].index(), si(7));
    assert!(!format!("{result:?}").contains(PRIVATE_MARKER));
}

#[test]
fn category_field_combinations_preserve_intent_and_observed_presence() {
    const CATEGORY: &str = r#"<Category index="2" name="" icon="">
        <Sound index="7" title="synthetic clip" artist=""/>
        <Category index="4">
            <Category index="6" name="leaf" icon="synthetic icon">
                <Sound index="9"/>
            </Category>
        </Category>
    </Category>"#;
    let tree_response = format!("<Categories>{CATEGORY}</Categories>");
    let cases = [
        (
            CategoryFields::METADATA_ONLY,
            (false, false),
            b"GetCategories(false, false)".as_slice(),
            b"GetCategory(2, false, false)".as_slice(),
        ),
        (
            CategoryFields::WITH_SOUNDS,
            (true, false),
            b"GetCategories(true, false)",
            b"GetCategory(2, true, false)",
        ),
        (
            CategoryFields::WITH_ICONS,
            (false, true),
            b"GetCategories(false, true)",
            b"GetCategory(2, false, true)",
        ),
        (
            CategoryFields::WITH_SOUNDS_AND_ICONS,
            (true, true),
            b"GetCategories(true, true)",
            b"GetCategory(2, true, true)",
        ),
    ];
    runtime().block_on(async {
        let mock = Arc::new(MockTransport::new());
        let client = Client::connect_with_backend(ClientConfig::default(), mock.clone())
            .await
            .unwrap();
        let mut expected_sends = Vec::new();
        for (fields, requested, tree_bytes, single_bytes) in cases {
            mock.push_exchange(reply(CommandId::Rc53, tree_response.as_bytes()));
            let tree = client.categories(fields).await.unwrap();
            let mut roots = tree.categories();
            assert_eq!(roots.len(), 1);
            assert_nested_category_presence(roots.next().unwrap(), requested);

            mock.push_exchange(reply(CommandId::Rc54, CATEGORY.as_bytes()));
            let category = client.category(ci(2), fields).await.unwrap();
            assert_nested_category_presence(category.as_view(), requested);

            expected_sends.push((CommandId::Rc53, tree_bytes.to_vec()));
            expected_sends.push((CommandId::Rc54, single_bytes.to_vec()));
            let snapshot = mock.snapshot();
            assert_eq!(snapshot.connect_calls, 1);
            assert_eq!(snapshot.sent_commands, expected_sends);
        }
        client.shutdown().await.unwrap();
    });
}

fn assert_nested_category_presence(root: CategoryView<'_>, requested: (bool, bool)) {
    assert_eq!(root.index(), ci(2));
    assert_eq!(root.name(), Some(""));
    assert_eq!(root.icon_text().present(), Some(""));
    let [sound] = root.sounds().present().unwrap() else {
        panic!("expected exactly one direct sound");
    };
    assert_eq!(sound.index(), si(7));
    assert_eq!(sound.title(), Some("synthetic clip"));
    assert_eq!(sound.artist(), Some(""));

    let mut children = root.subcategories();
    assert_eq!(children.len(), 1);
    let child = children.next().unwrap();
    assert_eq!(child.index(), ci(4));
    assert_eq!(child.name(), None);
    assert_eq!(child.icon_text().present(), None);
    assert!(child.sounds().present().is_none());

    let mut grandchildren = child.subcategories();
    assert_eq!(grandchildren.len(), 1);
    let leaf = grandchildren.next().unwrap();
    assert_eq!(leaf.index(), ci(6));
    assert_eq!(leaf.name(), Some("leaf"));
    assert_eq!(leaf.icon_text().present(), Some("synthetic icon"));
    let [sound] = leaf.sounds().present().unwrap() else {
        panic!("expected exactly one leaf sound");
    };
    assert_eq!(sound.index(), si(9));
    assert_eq!(sound.title(), None);
    assert_eq!(sound.artist(), None);
    assert_eq!(leaf.subcategories().len(), 0);

    for view in [root, child, leaf] {
        assert_eq!(
            (
                view.sounds().was_requested(),
                view.icon_text().was_requested()
            ),
            requested
        );
    }
}

fn reply(id: CommandId, frame: &[u8]) -> ExchangeStep {
    let parsed = parse_response(id, frame, &ProtocolLimits::default_provisional());
    ExchangeStep::Response(parsed.map_err(|error| TransportError::Protocol {
        error,
        disposition: FrameDisposition::CompleteFrame,
        certainty: DeliveryCertainty::MayHaveExecuted,
    }))
}

fn assert_sends(mock: &MockTransport, id: CommandId, wire: &str, count: usize) {
    let snapshot = mock.snapshot();
    assert_eq!(snapshot.connect_calls, 1);
    assert_eq!(snapshot.sent_commands.len(), count);
    for (sent_id, sent_bytes) in snapshot.sent_commands {
        assert_eq!(sent_id, id);
        assert_eq!(sent_bytes, wire.as_bytes());
    }
}

fn assert_error(error: &Error, id: CommandId, stage: ErrorStage, certainty: DeliveryCertainty) {
    assert_eq!(error.stage(), stage);
    assert_eq!(error.delivery_certainty(), certainty);
    assert_eq!(error.command(), Some(id.descriptor().wire_name));
    assert!(!format!("{error}").contains(PRIVATE_MARKER));
    assert!(!format!("{error:?}").contains(PRIVATE_MARKER));
    assert!(std::error::Error::source(error).is_none());
}

fn runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
}

#[test]
fn m8_verified_text_is_strict_and_never_selects_a_file_encoding() {
    runtime().block_on(async {
        let default = ClientConfig::new();
        assert!(!default.uses_windows_1252_text());
        let config = default.with_verified_windows_1252_text();
        assert!(config.uses_windows_1252_text());
        assert!(!config.allows_non_ascii_audio_paths());
        let mock = Arc::new(MockTransport::new());
        let client = Client::connect_with_backend(config, mock.clone())
            .await
            .unwrap();
        let path = Path::new(r"C:\private-fixture\M8-é.wav");
        for (id, err) in [
            (
                CommandId::Rc11,
                client.search("private-fixture🎵").await.unwrap_err(),
            ),
            (
                CommandId::Rc45,
                client
                    .add_category("e\u{301}", CategoryParent::Root)
                    .await
                    .unwrap_err(),
            ),
            (CommandId::Rc31, client.add_sound(path).await.unwrap_err()),
            (
                CommandId::Rc32,
                client.insert_sound(path, si(4)).await.unwrap_err(),
            ),
            (
                CommandId::Rc46,
                client
                    .insert_sound_in_category(path, ci(6), pos(1))
                    .await
                    .unwrap_err(),
            ),
        ] {
            assert_eq!(
                err.kind(),
                &ErrorKind::InvalidInput(InputFailureKind::UnsupportedRepresentation)
            );
            assert_error(&err, id, ErrorStage::Validation, DeliveryCertainty::NotSent);
        }
        assert!(mock.snapshot().sent_commands.is_empty());
        for id in [CommandId::Rc45, CommandId::Rc11, CommandId::Rc54] {
            let frame = if id == CommandId::Rc54 {
                "<Category index=\"4\" name=\"M8 € café\"/>".as_bytes()
            } else {
                b"R-200"
            };
            mock.push_exchange(reply(id, frame));
        }
        client
            .clone()
            .add_category("M8 € café", CategoryParent::Root)
            .await
            .unwrap();
        client.search("Œuvre — café").await.unwrap();
        let category = client
            .category(ci(4), CategoryFields::new(false, false))
            .await
            .unwrap();
        assert_eq!(category.as_view().name(), Some("M8 € café"));
        let sent = mock.snapshot().sent_commands;
        assert_eq!(sent.len(), 3);
        assert_eq!(sent[0].1, b"DoAddCategory(\"M8 \x80 caf\xe9\", -1)");
        assert_eq!(sent[1].1, b"DoSearch(\"\x8cuvre \x97 caf\xe9\")");
        client.shutdown().await.unwrap();
    });
}

#[test]
fn audio_path_policy_preserves_validation_and_exact_wire_bytes() {
    runtime().block_on(async {
        let path = Path::new(r"C:\private-fixture\M8-é.wav");
        let oversized = format!(r"C:\private-fixture\é{}.wav", "a".repeat(65_536));
        let default = ClientConfig::new();
        assert_eq!(default, ClientConfig::default());
        assert!(!default.allows_non_ascii_audio_paths());
        let verified = default.with_verified_utf8_audio_paths();
        assert!(verified.allows_non_ascii_audio_paths());
        for config in [default, verified] {
            let mock = Arc::new(MockTransport::new());
            let client = Client::connect_with_backend(config, mock.clone())
                .await
                .unwrap();
            for (bad, kind) in [
                (Path::new(&oversized), InputFailureKind::RequestTooLarge),
                (
                    Path::new(r"C:\private-fixture\..\é.wav"),
                    InputFailureKind::UnsupportedRepresentation,
                ),
            ] {
                let error = client.add_sound(bad).await.unwrap_err();
                assert_eq!(error.kind(), &ErrorKind::InvalidInput(kind));
                assert_error(
                    &error,
                    CommandId::Rc31,
                    ErrorStage::Validation,
                    DeliveryCertainty::NotSent,
                );
            }
            assert!(mock.snapshot().sent_commands.is_empty());
            if config == default {
                mock.push_exchange(reply(CommandId::Rc32, b"R-200"));
                client.insert_sound(simple_path(), si(4)).await.unwrap();
                assert_sends(
                    &mock,
                    CommandId::Rc32,
                    r#"DoAddSound("C:\mysounds\sound.mp3", 4)"#,
                    1,
                );
            } else {
                for id in [CommandId::Rc31, CommandId::Rc32, CommandId::Rc46] {
                    mock.push_exchange(reply(id, b"R-200"));
                }
                client.clone().add_sound(path).await.unwrap();
                client.insert_sound(path, si(4)).await.unwrap();
                client
                    .insert_sound_in_category(path, ci(6), pos(1))
                    .await
                    .unwrap();
                assert_eq!(
                    mock.snapshot().sent_commands,
                    [
                        (
                            CommandId::Rc31,
                            r#"DoAddSound("C:\private-fixture\M8-é.wav")"#.as_bytes().to_vec()
                        ),
                        (
                            CommandId::Rc32,
                            r#"DoAddSound("C:\private-fixture\M8-é.wav", 4)"#.as_bytes().to_vec()
                        ),
                        (
                            CommandId::Rc46,
                            r#"DoAddSound("C:\private-fixture\M8-é.wav", 6, 1)"#
                                .as_bytes()
                                .to_vec()
                        ),
                    ]
                );
            }
            client.shutdown().await.unwrap();
        }
    });
}

#[test]
fn borrowed_validation_precedes_reservation_and_abandonment_releases_capacity() {
    runtime().block_on(async {
        let mock = Arc::new(MockTransport::new());
        let config = ClientConfig::default().with_max_queued_requests(1).unwrap();
        let client = Client::connect_with_backend(config, mock.clone())
            .await
            .unwrap();
        let (barrier, mut controller) = phase_barrier();
        mock.push_exchange(ExchangeStep::Hold {
            barrier,
            outcome: Ok(ParsedResponse::UnsignedU64(7)),
            respect_deadline: true,
            respect_cancel: true,
            late_ok_past_deadline: false,
        });
        let active = client.clone();
        let query = tokio::spawn(async move { active.sound_file_count().await });
        controller.wait_reached().await;

        let mut borrowed = String::from("private-fixture");
        drop(client.search(&borrowed));
        assert_eq!(client.shared_for_test().accounting_snapshot().queued_len, 0);
        let mut queued = Box::pin(client.search(&borrowed));
        let mut context = Context::from_waker(Waker::noop());
        assert!(queued.as_mut().poll(&mut context).is_pending());
        let shared = client.shared_for_test();
        let snapshot = shared.accounting_snapshot();
        assert_eq!(snapshot.queued_len, 1);
        assert_eq!(
            snapshot.queued_bytes,
            br#"DoSearch("private-fixture")"#.len()
        );
        assert_eq!(snapshot.reserved_slots, 0);
        assert_eq!(snapshot.reserved_bytes, 0);

        let sent = mock.snapshot().sent_commands;
        for path in [
            Path::new(r"C:\private-fixture\M8-é.wav"),
            Path::new(r"C:\private-fixture\日本語\M8.wav"),
            Path::new(r"C:\private-fixture\nUl .wav"),
            Path::new(r"C:\COM1 .txt\sound.wav"),
            Path::new(r"C:\private-fixture\CONOUT$"),
        ] {
            for (id, error) in [
                (CommandId::Rc31, client.add_sound(path).await.unwrap_err()),
                (
                    CommandId::Rc32,
                    client.insert_sound(path, si(1)).await.unwrap_err(),
                ),
                (
                    CommandId::Rc46,
                    client
                        .insert_sound_in_category(path, ci(6), pos(1))
                        .await
                        .unwrap_err(),
                ),
            ] {
                assert_eq!(
                    error.kind(),
                    &ErrorKind::InvalidInput(InputFailureKind::UnsupportedRepresentation)
                );
                assert_error(
                    &error,
                    id,
                    ErrorStage::Validation,
                    DeliveryCertainty::NotSent,
                );
                assert_eq!(shared.accounting_snapshot(), snapshot);
                assert_eq!(mock.snapshot().sent_commands, sent);
            }
        }
        let invalid_path = Path::new("private-fixture.mp3");
        let oversized = "x".repeat(65_536);
        for (id, error) in [
            (
                CommandId::Rc11,
                client.search("private-fixture\"").await.unwrap_err(),
            ),
            (
                CommandId::Rc11,
                client.search(&oversized).await.unwrap_err(),
            ),
            (
                CommandId::Rc31,
                client.add_sound(invalid_path).await.unwrap_err(),
            ),
            (
                CommandId::Rc32,
                client.insert_sound(invalid_path, si(1)).await.unwrap_err(),
            ),
            (
                CommandId::Rc45,
                client
                    .add_category("private-fixture\n", CategoryParent::Root)
                    .await
                    .unwrap_err(),
            ),
            (
                CommandId::Rc46,
                client
                    .insert_sound_in_category(invalid_path, ci(1), pos(1))
                    .await
                    .unwrap_err(),
            ),
        ] {
            assert!(matches!(error.kind(), ErrorKind::InvalidInput(_)));
            assert_error(
                &error,
                id,
                ErrorStage::Validation,
                DeliveryCertainty::NotSent,
            );
        }
        let full = client.toggle_mute().await.unwrap_err();
        assert_eq!(full.kind(), &ErrorKind::QueueFull);
        assert_eq!(full.delivery_certainty(), DeliveryCertainty::NotSent);
        assert_eq!(
            shared.accounting_snapshot().queued_bytes,
            snapshot.queued_bytes
        );
        drop(queued);
        borrowed.clear();
        tokio::time::timeout(Duration::from_secs(2), async {
            while shared.accounting_snapshot().queued_len != 0 {
                tokio::task::yield_now().await;
            }
        })
        .await
        .unwrap();
        let released = shared.accounting_snapshot();
        assert_eq!(
            (
                released.queued_bytes,
                released.queued_capacity_bytes,
                released.reserved_slots
            ),
            (0, 0, 0)
        );
        mock.push_exchange(reply(CommandId::Rc40, b"R-200"));
        controller.release();
        assert_eq!(query.await.unwrap().unwrap(), 7);
        client.toggle_mute().await.unwrap();
        assert_eq!(
            mock.snapshot().sent_commands,
            [
                (CommandId::Rc18, b"GetSoundFileCount()".to_vec()),
                (CommandId::Rc40, b"DoToggleMute()".to_vec())
            ]
        );
        client.shutdown().await.unwrap();
    });
}

#[test]
fn scalar_constructors_enforce_domains_with_redacted_unsent_errors() {
    for error in [
        SoundIndex::try_new(0).unwrap_err(),
        SoundRow::try_new(-1).unwrap_err(),
        SoundRange::try_new(si(2), si(1)).unwrap_err(),
        CategoryIndex::try_new(-1).unwrap_err(),
        CategoryPosition::try_new(0).unwrap_err(),
        OutputLines::try_new(false, false).unwrap_err(),
        Volume::try_new(255).unwrap_err(),
        MillisecondOffset::try_forward(2_147_483_648).unwrap_err(),
        MillisecondOffset::try_backward(2_147_483_649).unwrap_err(),
        SeekPosition::try_from_millis(-1).unwrap_err(),
    ] {
        assert!(matches!(error.kind(), ErrorKind::InvalidInput(_)));
        assert_eq!(error.stage(), ErrorStage::Validation);
        assert_eq!(error.delivery_certainty(), DeliveryCertainty::NotSent);
        assert_eq!(error.command(), None);
        assert!(!format!("{error:?} {error}").contains("255"));
        assert!(!format!("{error:?} {error}").contains("214748364"));
    }
    assert_eq!(SoundIndex::try_new(i32::MAX).unwrap().get(), i32::MAX);
    assert_eq!(SoundRow::try_new(0).unwrap().get(), 0);
    assert_eq!(CategoryIndex::try_new(0).unwrap().get(), 0);
    assert_eq!(pos(1).get(), 1);
    assert_eq!(SoundRange::try_new(si(1), si(1)).unwrap().through(), si(1));
    assert_eq!(u8::from(Volume::try_from(100).unwrap()), 100);
    assert_eq!(Volume::try_new(0).unwrap().get(), 0);
    assert_eq!(
        SeekPosition::try_from_millis(i32::MAX).unwrap().as_millis(),
        i32::MAX
    );
    assert_eq!(SeekPosition::try_from_millis(0).unwrap().as_millis(), 0);
    assert_eq!(
        MillisecondOffset::try_forward(i32::MAX as u32)
            .unwrap()
            .as_millis(),
        i32::MAX
    );
    assert_eq!(
        MillisecondOffset::try_backward(2_147_483_648)
            .unwrap()
            .as_millis(),
        i32::MIN
    );
    assert_eq!(OutputLines::try_new(true, true).unwrap(), OutputLines::BOTH);
    assert_eq!(
        OutputLines::try_new(false, true).unwrap(),
        OutputLines::MICROPHONE
    );
    assert_eq!(
        OutputLines::try_new(true, false).unwrap(),
        OutputLines::SPEAKERS
    );
}

#[test]
fn mixed_calls_are_serialized_and_a_disconnected_mutation_is_never_replayed() {
    runtime().block_on(async {
        let mock = Arc::new(MockTransport::new());
        let client = Client::connect_with_backend(ClientConfig::default(), mock.clone())
            .await
            .unwrap();
        let (first, mut first_control) = phase_barrier();
        let (second, mut second_control) = phase_barrier();
        mock.push_exchange(ExchangeStep::Hold {
            barrier: first,
            outcome: Ok(ParsedResponse::Flag(false)),
            respect_deadline: true,
            respect_cancel: true,
            late_ok_past_deadline: false,
        });
        mock.push_exchange(ExchangeStep::Hold {
            barrier: second,
            outcome: Err(TransportError::Io {
                stage: TransportStage::Read,
                win32_code: Some(109),
                certainty: DeliveryCertainty::MayHaveExecuted,
            }),
            respect_deadline: true,
            respect_cancel: true,
            late_ok_past_deadline: false,
        });
        let other = client.clone();
        let read = tokio::spawn(async move { other.is_muted().await });
        first_control.wait_reached().await;
        let mut mutation = Box::pin(client.set_volume(Volume::try_new(37).unwrap()));
        let mut stale = Box::pin(client.sound_file_count());
        let mut context = Context::from_waker(Waker::noop());
        assert!(mutation.as_mut().poll(&mut context).is_pending());
        assert!(stale.as_mut().poll(&mut context).is_pending());
        assert_eq!(
            mock.snapshot().sent_commands,
            [(CommandId::Rc38, b"IsMuted()".to_vec())]
        );
        first_control.release();
        assert!(!read.await.unwrap().unwrap());
        second_control.wait_reached().await;
        assert_eq!(mock.snapshot().sent_commands.len(), 2);
        second_control.release();
        let interrupted = mutation.await.unwrap_err();
        assert_eq!(interrupted.kind(), &ErrorKind::Io);
        assert_error(
            &interrupted,
            CommandId::Rc39,
            ErrorStage::Read,
            DeliveryCertainty::MayHaveExecuted,
        );
        let invalidated = stale.await.unwrap_err();
        assert_eq!(invalidated.kind(), &ErrorKind::ServerClosed);
        assert_eq!(invalidated.delivery_certainty(), DeliveryCertainty::NotSent);

        mock.push_exchange(reply(CommandId::Rc18, b"19"));
        assert_eq!(client.sound_file_count().await.unwrap(), 19);
        let snapshot = mock.snapshot();
        assert_eq!(snapshot.connect_calls, 2);
        assert_eq!(snapshot.max_concurrent_sessions, 1);
        assert_eq!(
            snapshot.sent_commands,
            [
                (CommandId::Rc38, b"IsMuted()".to_vec()),
                (CommandId::Rc39, b"SetVolume(37)".to_vec()),
                (CommandId::Rc18, b"GetSoundFileCount()".to_vec()),
            ]
        );
        let clone = client.clone();
        let shared_shutdown = tokio::spawn(async move { clone.shutdown().await });
        client.shutdown().await.unwrap();
        shared_shutdown.await.unwrap().unwrap();
        assert_eq!(mock.snapshot().live_or_retiring_sessions, 0);
    });
}

#[test]
fn structured_results_transfer_storage_and_reject_bounded_malformed_frames() {
    runtime().block_on(async {
        let id = CommandId::Rc23;
        let mock = Arc::new(MockTransport::new());
        let client = Client::connect_with_backend(ClientConfig::default(), mock.clone())
            .await
            .unwrap();
        let mut limits = ProtocolLimits::default_provisional();
        let ParsedResponse::SoundList(parsed) = parse_response(id, SOUND_REPLY, &limits).unwrap()
        else {
            panic!("expected fixture sound list");
        };
        let list_ptr = parsed.sounds().as_ptr();
        let text_ptr = parsed.sounds()[0].title().unwrap().as_ptr();
        mock.push_exchange(ExchangeStep::Response(Ok(ParsedResponse::SoundList(
            parsed,
        ))));
        let result = client.sound_list().await.unwrap();
        assert_eq!(result.sounds().as_ptr(), list_ptr);
        assert_eq!(result.sounds()[0].title().unwrap().as_ptr(), text_ptr);
        let cloned = result.clone();
        assert_eq!(result, cloned);
        assert_ne!(cloned.sounds().as_ptr(), list_ptr);
        assert_ne!(cloned.sounds()[0].title().unwrap().as_ptr(), text_ptr);

        limits.max_response_bytes = SOUND_REPLY.len() - 1;
        let oversized = parse_response(id, SOUND_REPLY, &limits).unwrap_err();
        mock.push_exchange(ExchangeStep::Response(Err(TransportError::Protocol {
            error: oversized,
            disposition: FrameDisposition::CompleteFrame,
            certainty: DeliveryCertainty::MayHaveExecuted,
        })));
        let overflow = client.sound_list().await.unwrap_err();
        assert_eq!(
            overflow.kind(),
            &ErrorKind::Protocol(ProtocolFailureKind::ResponseTooLarge)
        );
        assert_error(
            &overflow,
            id,
            ErrorStage::Read,
            DeliveryCertainty::MayHaveExecuted,
        );
        mock.push_exchange(reply(
            id,
            br#"<Soundlist><Sound index="private-fixture"/></Soundlist>"#,
        ));
        let malformed = client.sound_list().await.unwrap_err();
        assert_eq!(
            malformed.kind(),
            &ErrorKind::Protocol(ProtocolFailureKind::InvalidXml)
        );
        assert_error(
            &malformed,
            id,
            ErrorStage::Parse,
            DeliveryCertainty::MayHaveExecuted,
        );
        mock.push_exchange(reply(id, b"<Soundlist/>"));
        assert!(client.sound_list().await.unwrap().sounds().is_empty());
        assert_sends(&mock, id, "GetSoundlist()", 4);
        client.shutdown().await.unwrap();
    });
}

macro_rules! wrapper {
    (
        $test:ident, $id:ident, $wire:expr, $reply:expr, $wrong_shape:expr,
        |$client:ident| $call:expr, |$value:ident: $result:ty| $check:expr
        $(, $configure:ident)?
    ) => {
        #[test]
        fn $test() {
            runtime().block_on(async {
                let id = CommandId::$id;
                let mock = Arc::new(MockTransport::new());
                let config = ClientConfig::default()$(.$configure())?;
                let $client = Client::connect_with_backend(config, mock.clone())
                    .await
                    .unwrap();

                mock.push_exchange(reply(id, $reply));
                let $value: $result = $call.await.unwrap();
                let () = $check;
                assert_sends(&mock, id, $wire, 1);

                mock.push_exchange(reply(id, b"R-404: private-fixture"));
                let rejected = $call.await.unwrap_err();
                if matches!(id, CommandId::Rc26 | CommandId::Rc27) {
                    assert_eq!(
                        rejected.kind(),
                        &ErrorKind::Protocol(ProtocolFailureKind::AmbiguousResponse),
                    );
                } else {
                    assert_eq!(rejected.application_code(), Some(404));
                }
                assert_error(
                    &rejected,
                    id,
                    ErrorStage::Parse,
                    DeliveryCertainty::MayHaveExecuted,
                );
                assert_sends(&mock, id, $wire, 2);

                mock.push_exchange(reply(id, b"\xffprivate-fixture"));
                let malformed = $call.await.unwrap_err();
                assert_eq!(
                    malformed.kind(),
                    &ErrorKind::Protocol(ProtocolFailureKind::InvalidEncoding),
                );
                assert_error(
                    &malformed,
                    id,
                    ErrorStage::Parse,
                    DeliveryCertainty::MayHaveExecuted,
                );
                assert_sends(&mock, id, $wire, 3);

                mock.push_exchange(ExchangeStep::Response(Ok($wrong_shape)));
                let mismatch = $call.await.unwrap_err();
                assert_eq!(
                    mismatch.kind(),
                    &ErrorKind::Protocol(ProtocolFailureKind::MalformedResponse),
                );
                assert_error(
                    &mismatch,
                    id,
                    ErrorStage::Parse,
                    DeliveryCertainty::MayHaveExecuted,
                );
                assert_sends(&mock, id, $wire, 4);

                mock.push_exchange(ExchangeStep::Response(Err(TransportError::Cancelled {
                    stage: TransportStage::Write,
                    certainty: DeliveryCertainty::NotSent,
                })));
                let cancelled = $call.await.unwrap_err();
                assert_eq!(cancelled.kind(), &ErrorKind::Cancelled);
                assert_error(
                    &cancelled,
                    id,
                    ErrorStage::Write,
                    DeliveryCertainty::NotSent,
                );
                assert_sends(&mock, id, $wire, 4);

                $client.shutdown().await.unwrap();
            });
        }
    };
}

// The expected command bytes are reference-derived fixtures, independent of the
// encoder and dispatch mapping exercised by these tests.
wrapper!(
    w01_play_sound,
    Rc01,
    "DoPlaySound(15)",
    b"R-200",
    ParsedResponse::Flag(false),
    |client| client.play_sound(si(15)),
    |_value: ()| ()
);
wrapper!(
    w02_play_sound_on,
    Rc02,
    "DoPlaySound(2, true, false)",
    b"R-200",
    ParsedResponse::Flag(false),
    |client| client.play_sound_on(si(2), OutputLines::SPEAKERS),
    |_value: ()| ()
);
wrapper!(
    w03_play_previous_sound,
    Rc03,
    "DoPlayPreviousSound()",
    b"R-200",
    ParsedResponse::Flag(false),
    |client| client.play_previous_sound(),
    |_value: ()| ()
);
wrapper!(
    w04_play_next_sound,
    Rc04,
    "DoPlayNextSound()",
    b"R-200",
    ParsedResponse::Flag(false),
    |client| client.play_next_sound(),
    |_value: ()| ()
);
wrapper!(
    w05_stop_sound,
    Rc05,
    "DoStopSound()",
    b"R-200",
    ParsedResponse::Flag(false),
    |client| client.stop_sound(),
    |_value: ()| ()
);
wrapper!(
    w06_toggle_pause,
    Rc06,
    "DoTogglePause()",
    b"R-200",
    ParsedResponse::Flag(false),
    |client| client.toggle_pause(),
    |_value: ()| ()
);
wrapper!(
    w07_jump_by,
    Rc07,
    "DoJumpMs(-100)",
    b"R-200",
    ParsedResponse::Flag(false),
    |client| client.jump_by(MillisecondOffset::from_millis(-100)),
    |_value: ()| ()
);
wrapper!(
    w08_seek_to,
    Rc08,
    "DoSeekMs(5000)",
    b"R-200",
    ParsedResponse::Flag(false),
    |client| client.seek_to(SeekPosition::try_from_millis(5000).unwrap()),
    |_value: ()| ()
);
wrapper!(
    w09_start_recording,
    Rc09,
    "DoStartRecording()",
    b"R-200",
    ParsedResponse::Flag(false),
    |client| client.start_recording(),
    |_value: ()| ()
);
wrapper!(
    w10_stop_recording,
    Rc10,
    "DoStopRecording()",
    b"R-200",
    ParsedResponse::Flag(false),
    |client| client.stop_recording(),
    |_value: ()| ()
);
wrapper!(
    w11_search,
    Rc11,
    r#"DoSearch("airhorn")"#,
    b"R-200",
    ParsedResponse::Flag(false),
    |client| client.search("airhorn"),
    |_value: ()| ()
);
wrapper!(
    w12_reset_search,
    Rc12,
    "DoResetSearch()",
    b"R-200",
    ParsedResponse::Flag(false),
    |client| client.reset_search(),
    |_value: ()| ()
);
wrapper!(
    w13_select_previous_hit,
    Rc13,
    "DoSelectPreviousHit()",
    b"R-200",
    ParsedResponse::Flag(false),
    |client| client.select_previous_hit(),
    |_value: ()| ()
);
wrapper!(
    w14_select_next_hit,
    Rc14,
    "DoSelectNextHit()",
    b"R-200",
    ParsedResponse::Flag(false),
    |client| client.select_next_hit(),
    |_value: ()| ()
);
wrapper!(
    w15_select_row,
    Rc15,
    "DoSelectIndex(0)",
    b"R-200",
    ParsedResponse::Flag(false),
    |client| client.select_row(SoundRow::try_new(0).unwrap()),
    |_value: ()| ()
);
wrapper!(
    w16_scroll_by,
    Rc16,
    "DoScrollBy(-2)",
    b"R-200",
    ParsedResponse::Flag(false),
    |client| client.scroll_by(-2),
    |_value: ()| ()
);
wrapper!(
    w17_scroll_to,
    Rc17,
    "DoScrollTo(7)",
    b"R-200",
    ParsedResponse::Flag(false),
    |client| client.scroll_to(SoundRow::try_new(7).unwrap()),
    |_value: ()| ()
);
wrapper!(
    w18_sound_file_count,
    Rc18,
    "GetSoundFileCount()",
    b"17",
    ParsedResponse::Ack,
    |client| client.sound_file_count(),
    |value: u64| assert_eq!(value, 17)
);
wrapper!(
    w19_playback_position,
    Rc19,
    "GetPlaybackPositionInMs()",
    b"125",
    ParsedResponse::Ack,
    |client| client.playback_position(),
    |value: PlaybackTime| assert_eq!(value.as_duration(), Duration::from_millis(125))
);
wrapper!(
    w20_playback_duration,
    Rc20,
    "GetPlaybackDurationInMs()",
    b"2400",
    ParsedResponse::Ack,
    |client| client.playback_duration(),
    |value: PlaybackTime| assert_eq!(value.as_duration(), Duration::from_millis(2400))
);
wrapper!(
    w21_recording_position,
    Rc21,
    "GetRecordingPositionInMs()",
    b"713",
    ParsedResponse::Ack,
    |client| client.recording_position(),
    |value: RecordingTime| assert_eq!(value.as_duration(), Duration::from_millis(713))
);
wrapper!(
    w22_recording_peak,
    Rc22,
    "GetRecordingPeak()",
    b"-23",
    ParsedResponse::Ack,
    |client| client.recording_peak(),
    |value: RecordingPeak| assert_eq!(value.raw(), -23)
);
wrapper!(
    w23_sound_list,
    Rc23,
    "GetSoundlist()",
    SOUND_REPLY,
    ParsedResponse::Ack,
    |client| client.sound_list(),
    |value: SoundList| assert_sound_list(&value)
);
wrapper!(
    w24_sound_list_from,
    Rc24,
    "GetSoundlist(2)",
    SOUND_REPLY,
    ParsedResponse::Ack,
    |client| client.sound_list_from(si(2)),
    |value: SoundList| assert_sound_list(&value)
);
wrapper!(
    w25_sound_list_range,
    Rc25,
    "GetSoundlist(2,3)",
    SOUND_REPLY,
    ParsedResponse::Ack,
    |client| client.sound_list_range(SoundRange::try_new(si(2), si(3)).unwrap()),
    |value: SoundList| assert_sound_list(&value)
);
wrapper!(
    w26_title_text,
    Rc26,
    "GetTitleText()",
    b"Ready: fixture title",
    ParsedResponse::Ack,
    |client| client.title_text(),
    |value: String| assert_eq!(value, "Ready: fixture title")
);
wrapper!(
    w27_status_bar_text,
    Rc27,
    "GetStatusBarText()",
    b"",
    ParsedResponse::Ack,
    |client| client.status_bar_text(),
    |value: String| assert_eq!(value, "")
);
wrapper!(
    w28_play_status,
    Rc28,
    "GetPlayStatus()",
    b"PAUSED",
    ParsedResponse::Ack,
    |client| client.play_status(),
    |value: PlayStatus| assert_eq!(value, PlayStatus::Paused)
);
wrapper!(
    w29_product_version,
    Rc29,
    "GetVersion()",
    b"4.0.35",
    ParsedResponse::Ack,
    |client| client.product_version(),
    |value: ProductVersion| assert_eq!(value.as_str(), "4.0.35")
);
wrapper!(
    w30_remote_control_version,
    Rc30,
    "GetRemoteControlVersion()",
    b"1.1.2",
    ParsedResponse::Ack,
    |client| client.remote_control_version(),
    |value: RemoteControlVersion| assert_eq!(value, RemoteControlVersion::new(1, 1, 2))
);
wrapper!(
    w31_add_sound,
    Rc31,
    r#"DoAddSound("C:\mysounds\sound.mp3")"#,
    b"R-200",
    ParsedResponse::Flag(false),
    |client| client.add_sound(simple_path()),
    |_value: ()| ()
);
wrapper!(
    w32_insert_sound,
    Rc32,
    r#"DoAddSound("D:\Audio Clips\café 日本語 🎵.flac", 4)"#,
    b"R-200",
    ParsedResponse::Flag(false),
    |client| client.insert_sound(unicode_path(), si(4)),
    |_value: ()| (),
    with_verified_utf8_audio_paths
);
wrapper!(
    w33_remove_selected_entries,
    Rc33,
    "DoRemoveSelectedEntries(false)",
    b"R-200",
    ParsedResponse::Flag(false),
    |client| client.remove_selected_entries(RemovalMode::ListOnly),
    |_value: ()| ()
);
wrapper!(
    w34_undo,
    Rc34,
    "DoUndo()",
    b"R-200",
    ParsedResponse::Flag(false),
    |client| client.undo(),
    |_value: ()| ()
);
wrapper!(
    w35_redo,
    Rc35,
    "DoRedo()",
    b"R-200",
    ParsedResponse::Flag(false),
    |client| client.redo(),
    |_value: ()| ()
);
wrapper!(
    w36_save_sound_list,
    Rc36,
    "DoSaveSoundlist()",
    b"R-200",
    ParsedResponse::Flag(false),
    |client| client.save_sound_list(),
    |_value: ()| ()
);
wrapper!(
    w37_volume,
    Rc37,
    "GetVolume()",
    b"37",
    ParsedResponse::Ack,
    |client| client.volume(),
    |value: Volume| assert_eq!(value.get(), 37)
);
wrapper!(
    w38_is_muted,
    Rc38,
    "IsMuted()",
    b"1",
    ParsedResponse::Ack,
    |client| client.is_muted(),
    |value: bool| assert!(value)
);
wrapper!(
    w39_set_volume,
    Rc39,
    "SetVolume(37)",
    b"R-200",
    ParsedResponse::Flag(false),
    |client| client.set_volume(Volume::try_new(37).unwrap()),
    |_value: ()| ()
);
wrapper!(
    w40_toggle_mute,
    Rc40,
    "DoToggleMute()",
    b"R-200",
    ParsedResponse::Flag(false),
    |client| client.toggle_mute(),
    |_value: ()| ()
);
wrapper!(
    w41_ping,
    Rc41,
    "IsAlive()",
    b"R-200",
    ParsedResponse::Flag(false),
    |client| client.ping(),
    |_value: ()| ()
);
wrapper!(
    w42_play_selected_sound,
    Rc42,
    "DoPlaySelectedSound()",
    b"R-200",
    ParsedResponse::Flag(false),
    |client| client.play_selected_sound(),
    |_value: ()| ()
);
wrapper!(
    w43_play_current_sound_again,
    Rc43,
    "DoPlayCurrentSoundAgain()",
    b"R-200",
    ParsedResponse::Flag(false),
    |client| client.play_current_sound_again(),
    |_value: ()| ()
);
wrapper!(
    w44_play_previously_played_sound,
    Rc44,
    "DoPlayPreviouslyPlayedSound()",
    b"R-200",
    ParsedResponse::Flag(false),
    |client| client.play_previously_played_sound(),
    |_value: ()| ()
);
wrapper!(
    w45_add_category,
    Rc45,
    r#"DoAddCategory("Memes", -1)"#,
    b"R-200",
    ParsedResponse::Flag(false),
    |client| client.add_category("Memes", CategoryParent::Root),
    |_value: ()| ()
);
wrapper!(
    w46_insert_sound_in_category,
    Rc46,
    r#"DoAddSound("C:\mysounds\sound.mp3", 3, 1)"#,
    b"R-200",
    ParsedResponse::Flag(false),
    |client| client.insert_sound_in_category(simple_path(), ci(3), pos(1)),
    |_value: ()| ()
);
wrapper!(
    w47_start_recording_speakers,
    Rc47,
    "DoStartRecordingSpeakers()",
    b"R-200",
    ParsedResponse::Flag(false),
    |client| client.start_recording_speakers(),
    |_value: ()| ()
);
wrapper!(
    w48_start_recording_microphone,
    Rc48,
    "DoStartRecordingMicrophone()",
    b"R-200",
    ParsedResponse::Flag(false),
    |client| client.start_recording_microphone(),
    |_value: ()| ()
);
wrapper!(
    w49_select_category,
    Rc49,
    "DoSelectCategory(2)",
    b"R-200",
    ParsedResponse::Flag(false),
    |client| client.select_category(ci(2)),
    |_value: ()| ()
);
wrapper!(
    w50_select_previous_category,
    Rc50,
    "DoSelectPreviousCategory()",
    b"R-200",
    ParsedResponse::Flag(false),
    |client| client.select_previous_category(),
    |_value: ()| ()
);
wrapper!(
    w51_select_next_category,
    Rc51,
    "DoSelectNextCategory()",
    b"R-200",
    ParsedResponse::Flag(false),
    |client| client.select_next_category(),
    |_value: ()| ()
);
wrapper!(
    w52_remove_category,
    Rc52,
    "DoRemoveCategory(5)",
    b"R-200",
    ParsedResponse::Flag(false),
    |client| client.remove_category(ci(5)),
    |_value: ()| ()
);
wrapper!(
    w53_categories,
    Rc53,
    "GetCategories(true, true)",
    TREE_REPLY,
    ParsedResponse::Ack,
    |client| client.categories(CategoryFields::WITH_SOUNDS_AND_ICONS),
    |value: CategoryTree| assert_category_tree(&value)
);
wrapper!(
    w54_category,
    Rc54,
    "GetCategory(2, false, true)",
    CATEGORY_REPLY,
    ParsedResponse::Ack,
    |client| client.category(ci(2), CategoryFields::WITH_ICONS),
    |value: Category| assert_category(&value)
);
wrapper!(
    w55_play_sound_from_category,
    Rc55,
    "DoPlaySoundFromCategory(-1, 5, false, true)",
    b"R-200",
    ParsedResponse::Flag(false),
    |client| client.play_sound_from_category(
        CategorySelector::Current,
        pos(5),
        OutputLines::MICROPHONE
    ),
    |_value: ()| ()
);
wrapper!(
    w56_play_random_sound,
    Rc56,
    "DoPlayRandomSound(true, true)",
    b"R-200",
    ParsedResponse::Flag(false),
    |client| client.play_random_sound(OutputLines::BOTH),
    |_value: ()| ()
);
wrapper!(
    w57_play_random_sound_from_category,
    Rc57,
    "DoPlayRandomSoundFromCategory(4, true, false)",
    b"R-200",
    ParsedResponse::Flag(false),
    |client| client
        .play_random_sound_from_category(CategorySelector::Index(ci(4)), OutputLines::SPEAKERS),
    |_value: ()| ()
);
wrapper!(
    w58_is_trial,
    Rc58,
    "IsTrial()",
    b"0",
    ParsedResponse::Ack,
    |client| client.is_trial(),
    |value: bool| assert!(!value)
);
