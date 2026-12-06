use std::path::Path;

use proptest::prelude::*;

use crate::error::{InputError, ProtocolError};
use crate::model::{
    CategoryFields, CategoryIndex, CategoryParent, CategoryPosition, CategorySelector,
    MillisecondOffset, OutputLines, RemovalMode, SeekPosition, SoundIndex, SoundRange, SoundRow,
    Volume,
};
use crate::protocol::command::{COMMAND_DESCRIPTORS, Command, CommandId};
use crate::protocol::encode::{encode_command, encode_command_into, preflight_encoded_len};
use crate::protocol::limits::ProtocolLimits;
use crate::protocol::response::parse_response;

use proptest::test_runner::Config as ProptestConfig;

fn safe_text_strategy() -> impl Strategy<Value = String> {
    proptest::collection::vec(
        prop_oneof![
            prop::char::range('a', 'z'),
            prop::char::range('A', 'Z'),
            prop::char::range('0', '9'),
            Just(' '),
            Just('-'),
            Just('_'),
            Just('.'),
            Just('('),
            Just(')'),
            Just(','),
            Just('\''),
            Just('é'),
            Just('日'),
            Just('🎵'),
        ],
        0..48,
    )
    .prop_map(|chars| chars.into_iter().collect())
}

fn safe_path_strategy() -> impl Strategy<Value = String> {
    (
        prop::char::range('A', 'Z'),
        "[a-zA-Z0-9][a-zA-Z0-9 _-]{0,10}[a-zA-Z0-9]",
        "[a-zA-Z0-9][a-zA-Z0-9_-]{0,10}[a-zA-Z0-9]",
    )
        .prop_filter("avoid DOS reserved stems", |(_, dir, file)| {
            !matches!(
                dir.to_ascii_uppercase().as_str(),
                "CON" | "PRN" | "AUX" | "NUL"
            ) && !matches!(
                file.to_ascii_uppercase().as_str(),
                "CON" | "PRN" | "AUX" | "NUL"
            )
        })
        .prop_map(|(drive, dir, file)| format!(r"{drive}:\{dir}\{file}.mp3"))
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 128,
        failure_persistence: None,
        ..ProptestConfig::default()
    })]

    #[test]
    fn m7_limits_utf8_wire_budget_is_in_bytes(
        prefix in "[a-zA-Z]{0,16}",
        symbols in 1usize..20,
        offset in -1isize..=1,
    ) {
        let term = format!("{prefix}{}", "🎵".repeat(symbols));
        let expected = format!("DoSearch(\"{term}\")");
        let limits = ProtocolLimits {
            max_request_bytes: expected.len().checked_add_signed(offset).unwrap(),
            ..ProtocolLimits::default()
        };
        let command = Command::Search { term: &term };
        let result = encode_command(&command, &limits);
        if offset < 0 {
            prop_assert!(result.is_err());
        } else {
            prop_assert_eq!(result.unwrap(), expected.into_bytes());
        }
    }

    #[test]
    fn m7_limits_xml_duplicate_attributes_never_succeed(
        title in "[a-zA-Z]{1,32}",
        index in 1u16..=1000,
        same in any::<bool>(),
    ) {
        let other = if same { title.as_str() } else { "other" };
        let frame = format!("<Soundlist><Sound index=\"{index}\" title=\"{title}\" title=\"{other}\"/></Soundlist>");
        let parsed = parse_response(CommandId::Rc23, frame.as_bytes(), &ProtocolLimits::default());
        prop_assert!(parsed.is_err());
    }

    #[test]
    fn m7_limits_invalid_utf8_and_appended_frame_remain_errors(
        title in "[a-zA-Z0-9]{1,40}",
        high in 0xc0u8..=0xff,
    ) {
        let mut illegal = title.as_bytes().to_vec();
        illegal.extend([high, b'!']);
        prop_assert!(parse_response(CommandId::Rc26, &illegal, &ProtocolLimits::default()).is_err());
        let a = format!("<Soundlist><Sound index=\"1\" title=\"{title}\"/></Soundlist>");
        let extra = format!("{a}<Soundlist/>");
        prop_assert!(parse_response(CommandId::Rc23, extra.as_bytes(), &ProtocolLimits::default()).is_err());
    }

    #[test]
    fn prop_valid_search_and_paths_produce_single_balanced_frame_matching_preflight(
        term in safe_text_strategy(),
        cat_name in safe_text_strategy().prop_filter("non-empty", |s| !s.is_empty()),
        path_str in safe_path_strategy(),
        delta in any::<i32>(),
        vol in 0u8..=100,
    ) {
        let limits = ProtocolLimits::default_provisional();

        let cmds = [
            Command::Search { term: &term },
            Command::AddCategory { name: &cat_name, parent: CategoryParent::Root },
            Command::AddSound { path: Path::new(&path_str) },
            Command::JumpMs(MillisecondOffset::from_millis(delta)),
            Command::SetVolume(Volume::new(vol).unwrap()),
        ];

        let mut reusable = Vec::new();
        for cmd in &cmds {
            let expected_len = preflight_encoded_len(cmd, &limits).unwrap();
            prop_assert!(expected_len <= limits.max_request_bytes);

            let encoded = encode_command(cmd, &limits).unwrap();
            prop_assert_eq!(expected_len, encoded.len());

            reusable.clear();
            let written = encode_command_into(cmd, &limits, &mut reusable).unwrap();
            prop_assert_eq!(written, expected_len);
            prop_assert_eq!(&reusable, &encoded);
            prop_assert!(reusable.len() <= limits.max_request_bytes);

            // Second encode without clearing must be rejected without mutating buffer
            let second = encode_command_into(cmd, &limits, &mut reusable);
            prop_assert_eq!(
                second,
                Err(InputError::OutputBufferNotEmpty {
                    existing_bytes: expected_len,
                    command: cmd.descriptor().wire_name,
                })
            );
            prop_assert_eq!(&reusable, &encoded);

            let wire = std::str::from_utf8(&encoded).unwrap();
            prop_assert!(wire.starts_with(cmd.descriptor().wire_name));
            prop_assert!(wire.ends_with(')'));
            prop_assert!(!wire.contains('\0'));
            prop_assert!(!wire.chars().any(|c| c.is_control()));
        }
    }

    #[test]
    fn prop_unvalidated_strings_with_controls_or_quotes_fail_deterministically(
        prefix in "[a-zA-Z0-9]{0,16}",
        suffix in "[a-zA-Z0-9]{0,16}",
        bad in prop_oneof![
            Just('\0'),
            Just('\x07'),
            Just('\x1f'),
            Just('\x7f'),
            Just('\u{0085}'),
            Just('\u{2028}'),
            Just('\u{2029}'),
            Just('\n'),
            Just('\r'),
            Just('\t'),
            Just('"'),
        ],
        trailing_bs in any::<bool>(),
    ) {
        let limits = ProtocolLimits::default_provisional();
        let bad_term = if trailing_bs {
            format!("{prefix}{suffix}\\")
        } else {
            format!("{prefix}{bad}{suffix}")
        };
        let cmd = Command::Search { term: &bad_term };
        let pre = preflight_encoded_len(&cmd, &limits);
        let enc = encode_command(&cmd, &limits);
        prop_assert!(pre.is_err());
        prop_assert_eq!(pre, enc.map(|v| v.len()));
    }

    #[test]
    fn prop_oversized_requests_fail_before_allocation(extra in 1usize..512) {
        let mut limits = ProtocolLimits::default_provisional();
        limits.max_request_bytes = 64;
        let term = "x".repeat(64 + extra);
        let cmd = Command::Search { term: &term };
        prop_assert!(preflight_encoded_len(&cmd, &limits).is_err());
        prop_assert!(encode_command(&cmd, &limits).is_err());
    }

    #[test]
    fn prop_arbitrary_bounded_frames_never_panic_in_any_command_parser(
        cmd_idx in 0usize..58,
        frame in proptest::collection::vec(any::<u8>(), 0..512),
    ) {
        let mut limits = ProtocolLimits::default_provisional();
        limits.max_response_bytes = 256;
        let id = COMMAND_DESCRIPTORS[cmd_idx].id;

        let res = parse_response(id, &frame, &limits);
        if frame.len() > limits.max_response_bytes {
            let is_too_large = matches!(res, Err(ProtocolError::ResponseTooLarge { .. }));
            prop_assert!(is_too_large);
        }
    }

    #[test]
    fn prop_numeric_parsers_reject_tails_and_overflows_without_panicking(
        val in any::<i64>(),
        tail in "[a-zA-Z!@#]{1,8}",
    ) {
        let limits = ProtocolLimits::default_provisional();

        // Valid u64 round-trip for GetSoundFileCount
        if val >= 0 {
            let s = val.to_string();
            let parsed = parse_response(CommandId::Rc18, s.as_bytes(), &limits).unwrap();
            prop_assert_eq!(parsed, crate::protocol::response::ParsedResponse::UnsignedU64(val as u64));
        }

        // Trailing non-digit garbage always fails cleanly
        let bad = format!("{val}{tail}");
        prop_assert!(parse_response(CommandId::Rc18, bad.as_bytes(), &limits).is_err());
        prop_assert!(parse_response(CommandId::Rc19, bad.as_bytes(), &limits).is_err());
        prop_assert!(parse_response(CommandId::Rc22, bad.as_bytes(), &limits).is_err());
    }

    #[test]
    fn prop_bounded_xml_fuzzing_never_panics_and_enforces_limits(
        chunks in proptest::collection::vec(
            prop_oneof![
                Just("<Soundlist>"),
                Just("</Soundlist>"),
                Just("<Categories>"),
                Just("</Categories>"),
                Just(r#"<Category index="1" name="x">"#),
                Just("</Category>"),
                Just(r#"<Sound index="1" title="t"/>"#),
                Just(r#"<Sound index="0"/>"#),
                Just("<!DOCTYPE x>"),
                Just("&amp;"),
                Just("&bogus;"),
                Just("   "),
                Just("text"),
            ],
            0..40,
        ),
        over_elem_count in 10usize..30,
    ) {
        let mut limits = ProtocolLimits::default_provisional();
        limits.max_xml_depth = 8;
        limits.max_xml_elements = 24;
        limits.max_xml_model_bytes = 4096;

        let payload: String = chunks.concat();
        for id in [CommandId::Rc23, CommandId::Rc53, CommandId::Rc54] {
            if let Ok(parsed) = parse_response(id, payload.as_bytes(), &limits) {
                match parsed {
                    crate::protocol::response::ParsedResponse::SoundList(list) => {
                        prop_assert!(list.sounds().len() < limits.max_xml_elements);
                    }
                    crate::protocol::response::ParsedResponse::CategoryTree(tree) => {
                        prop_assert!(tree.len() < limits.max_xml_elements);
                    }
                    crate::protocol::response::ParsedResponse::Category(_) => {}
                    other => prop_assert!(false, "unexpected parsed shape {other:?}"),
                }
            }
        }

        // Valid-structure Soundlist exceeding element cap must return XmlLimitExceeded(ElementCount)
        let mut strict_elem_limits = limits;
        strict_elem_limits.max_xml_elements = 8;
        let mut over = String::from("<Soundlist>");
        for i in 1..=over_elem_count {
            over.push_str(&format!(r#"<Sound index="{i}"/>"#));
        }
        over.push_str("</Soundlist>");
        let res = parse_response(CommandId::Rc23, over.as_bytes(), &strict_elem_limits);
        let is_limit_err = matches!(
            res,
            Err(ProtocolError::XmlLimitExceeded {
                kind: crate::error::XmlLimitKind::ElementCount
                    | crate::error::XmlLimitKind::ModelBytes,
                ..
            })
        );
        prop_assert!(is_limit_err);
    }

    #[test]
    fn prop_typed_models_enforce_checked_domains(
        raw_i32 in any::<i32>(),
        raw_u8 in any::<u8>(),
        raw_u32 in any::<u32>(),
        a in 1i32..=1000,
        b in 1i32..=1000,
    ) {
        prop_assert_eq!(Volume::new(raw_u8).is_ok(), raw_u8 <= 100);
        prop_assert_eq!(Volume::try_from_i32(raw_i32).is_ok(), (0..=100).contains(&raw_i32));
        prop_assert_eq!(SoundIndex::new(raw_i32).is_ok(), raw_i32 >= 1);
        prop_assert_eq!(CategoryIndex::new(raw_i32).is_ok(), raw_i32 >= 0);
        prop_assert_eq!(SoundRow::new(raw_i32).is_ok(), raw_i32 >= 0);
        prop_assert_eq!(CategoryPosition::new(raw_i32).is_ok(), raw_i32 >= 1);
        prop_assert_eq!(SeekPosition::from_millis(raw_i32).is_ok(), raw_i32 >= 0);
        prop_assert_eq!(SeekPosition::from_u32(raw_u32).is_ok(), raw_u32 <= i32::MAX as u32);
        prop_assert_eq!(MillisecondOffset::forward(raw_u32).is_ok(), raw_u32 <= i32::MAX as u32);
        prop_assert_eq!(MillisecondOffset::backward(raw_u32).is_ok(), raw_u32 <= (i32::MAX as u32) + 1);

        let sa = SoundIndex::new(a).unwrap();
        let sb = SoundIndex::new(b).unwrap();
        prop_assert_eq!(SoundRange::new(sa, sb).is_ok(), a <= b);

        // Smoke-check copy/wire helpers
        let _ = OutputLines::new(true, false);
        let _ = CategoryFields::new(true, true);
        let _ = RemovalMode::ListOnly.as_wire_bool();
        let _ = CategorySelector::Current.as_wire_i32();
    }
}
