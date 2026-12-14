//! Synthetic seed replay and bounded byte mutations. No live input or I/O.
#![forbid(unsafe_code)]

use crate::error::ProtocolError;
use crate::model::CategoryParent;
use crate::protocol::command::{COMMAND_DESCRIPTORS, Command, CommandId};
use crate::protocol::encode::{
    TextEncoding, encode_command, encode_command_into, encode_with_text, preflight_encoded_len,
    preflight_with_text,
};
use crate::protocol::limits::ProtocolLimits;
use crate::protocol::response::parse_response;

const SEEDS: &[&str] = &[
    "",
    "a",
    " café 日本語 🎵 ",
    "a\\b",
    "a\\",
    "(x), y",
    "\"",
    "\u{2028}",
    "\0",
    "R-200",
    "R-404 ",
    "18446744073709551616",
    "1.1.2",
    "STOPPED",
    r#"<Soundlist><Sound index="1" title="café 🎵" artist="" tag="&amp;"/></Soundlist>"#,
    r#"<Categories><Category index="0" icon="YWJj"><Category index="1"/></Category></Categories>"#,
    r#"<Soundlist><Sound index="1" index="1"/></Soundlist>"#,
    "<!DOCTYPE x><Categories/>",
];

// Independent oracle indexed by assigned code points only, omitting holes.
fn reference_byte(ch: char) -> Option<u8> {
    const SPECIAL: &str = "€‚ƒ„…†‡ˆ‰Š‹ŒŽ‘’“”•–—˜™š›œžŸ";
    if ch.is_ascii() || ('\u{a0}'..='ÿ').contains(&ch) {
        return Some(ch as u8);
    }
    SPECIAL
        .chars()
        .zip((0x80..=0x9f).filter(|n| !matches!(n, 0x81 | 0x8d | 0x8f | 0x90 | 0x9d)))
        .find_map(|(c, byte)| (c == ch).then_some(byte))
}

pub(crate) fn encode_input(bytes: &[u8]) {
    let text = String::from_utf8_lossy(bytes);
    let term = text.as_ref();
    let representable = !term.ends_with('\\')
        && !term
            .chars()
            .any(|ch| ch.is_control() || matches!(ch, '"' | '\u{2028}' | '\u{2029}'));
    for (command, expected, valid) in [
        (
            Command::Search { term },
            format!("DoSearch(\"{term}\")"),
            representable,
        ),
        (
            Command::AddCategory {
                name: term,
                parent: CategoryParent::Root,
            },
            format!("DoAddCategory(\"{term}\", -1)"),
            representable && !term.is_empty(),
        ),
    ] {
        let encoding = TextEncoding::Windows1252;
        let reference: Option<Vec<_>> = expected.chars().map(reference_byte).collect();
        let n = expected.chars().count();
        for max_request_bytes in [(n - 1).min(65_536), n.min(65_536)] {
            let limits = ProtocolLimits {
                max_request_bytes,
                ..Default::default()
            };
            let size = preflight_with_text(&command, &limits, encoding);
            let encoded = encode_with_text(&command, &limits, encoding);
            assert_eq!(size, encoded.as_ref().map(Vec::len).map_err(Clone::clone));
            assert_eq!(
                size.is_ok(),
                valid && reference.is_some() && n <= max_request_bytes
            );
            if let Ok(bytes) = encoded {
                assert!(Some(&bytes) == reference.as_ref());
            }
        }
        for max_request_bytes in [(expected.len() - 1).min(65_536), expected.len().min(65_536)] {
            let limits = ProtocolLimits {
                max_request_bytes,
                ..Default::default()
            };
            let can_encode = valid && expected.len() <= max_request_bytes;
            let size = preflight_encoded_len(&command, &limits);
            let owned = encode_command(&command, &limits);
            let mut out = Vec::new();
            let into = encode_command_into(&command, &limits, &mut out);
            assert_eq!(can_encode, size.is_ok());
            assert_eq!(size, into);
            assert_eq!(size, owned.as_ref().map(Vec::len).map_err(Clone::clone));
            if can_encode {
                assert_eq!(size.unwrap(), expected.len());
                assert!(owned.unwrap() == expected.as_bytes() && out == expected.as_bytes());
                assert!(encode_command_into(&command, &limits, &mut out).is_err());
                assert!(out == expected.as_bytes());
            } else {
                assert!(out.is_empty());
            }
        }
    }
}

pub(crate) fn parse_input(id: CommandId, bytes: &[u8]) {
    let limits = ProtocolLimits {
        max_response_bytes: bytes.len().max(1),
        ..Default::default()
    };
    let result = parse_response(id, bytes, &limits);
    if std::str::from_utf8(bytes).is_err() {
        assert!(matches!(result, Err(ProtocolError::InvalidEncoding { .. })));
    }
    assert_eq!(
        result,
        parse_response(id, bytes, &ProtocolLimits::default())
    );
    if bytes.len() > 1 {
        let smaller = ProtocolLimits {
            max_response_bytes: bytes.len() - 1,
            ..limits
        };
        assert!(matches!(parse_response(id, bytes, &smaller),
            Err(ProtocolError::ResponseTooLarge { actual_bytes, .. }) if actual_bytes == bytes.len()));
    }
}

#[test]
fn synthetic_seed_replay() {
    for seed in SEEDS {
        encode_input(seed.as_bytes());
        for desc in COMMAND_DESCRIPTORS {
            parse_input(desc.id, seed.as_bytes());
        }
    }
    for size in [64, 256, 1024, 4096, 16_384, 65_522, 65_523, 65_524, 65_536] {
        encode_input(&vec![b'a'; size]);
    }
}

fn mutate(mut consume: impl FnMut(CommandId, &[u8])) {
    // Fixed xorshift32 stream. At most eight edits of a short literal seed.
    const PUNCTUATION: &[u8] = b"<>&;=\"',()\\ \r\n\0";
    let mut state = 0x4d38_0001_u32;
    let mut next = || {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        state as usize
    };
    for index in 0..100_000 {
        let mut value = SEEDS[next() % SEEDS.len()].as_bytes().to_vec();
        for _ in 0..=next() % 8 {
            let at = next() % (value.len() + 1);
            match next() % 4 {
                0 if at < value.len() => {
                    value.remove(at);
                }
                1 if at < value.len() => value[at] ^= 1 << (next() % 8),
                2 => value.insert(at, next() as u8),
                _ => value.insert(at, PUNCTUATION[next() % PUNCTUATION.len()]),
            }
        }
        let id = COMMAND_DESCRIPTORS[index % COMMAND_DESCRIPTORS.len()].id;
        consume(id, &value);
    }
}

#[test]
#[ignore = "bounded offline encoder campaign"]
fn mutate_encoder() {
    mutate(|_, bytes| encode_input(bytes));
}

#[test]
#[ignore = "bounded offline parser campaign"]
fn mutate_parser() {
    mutate(|id, bytes| {
        parse_input(id, bytes);
        for xml in [CommandId::Rc23, CommandId::Rc53, CommandId::Rc54] {
            parse_input(xml, bytes);
        }
    });
}
