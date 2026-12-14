//! Non-allocating preflight validation and bounded command serialization.
//!
//! Preflight length calculation and byte encoding share a single emission
//! traversal (`visit_command`) so validation, argument order, delimiters, and
//! byte counts cannot diverge.

use core::fmt::Write as _;

use crate::error::{InputError, UnsupportedInputKind};
use crate::protocol::command::Command;
use crate::protocol::limits::ProtocolLimits;
use crate::protocol::validate::{validate_audio_path, validate_quoted_text};

/// Only RC-11 and RC-45 accept configurable text. Paths never use this codec.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum TextEncoding {
    Utf8,
    Windows1252,
}

/// Validates a typed command and computes its exact UTF-8 wire byte length
/// without allocating heap memory.
pub(crate) fn preflight_encoded_len(
    command: &Command<'_>,
    limits: &ProtocolLimits,
) -> Result<usize, InputError> {
    preflight_with_text(command, limits, TextEncoding::Utf8)
}

pub(crate) fn preflight_with_text(
    command: &Command<'_>,
    limits: &ProtocolLimits,
    encoding: TextEncoding,
) -> Result<usize, InputError> {
    let wire_name = command.descriptor().wire_name;
    let mut counter = LengthSink {
        len: 0,
        command: wire_name,
        max_bytes: limits.max_request_bytes,
    };
    visit_command(command, &mut counter, encoding)?;
    if counter.len > limits.max_request_bytes {
        return Err(InputError::RequestTooLarge {
            encoded_bytes: counter.len,
            max_bytes: limits.max_request_bytes,
            command: wire_name,
        });
    }
    Ok(counter.len)
}

/// Validates, checks the request byte cap before allocating, and encodes a
/// typed command into a newly allocated buffer of exact capacity.
pub(crate) fn encode_command(
    command: &Command<'_>,
    limits: &ProtocolLimits,
) -> Result<Vec<u8>, InputError> {
    encode_with_text(command, limits, TextEncoding::Utf8)
}

pub(crate) fn encode_with_text(
    command: &Command<'_>,
    limits: &ProtocolLimits,
    encoding: TextEncoding,
) -> Result<Vec<u8>, InputError> {
    let exact_len = preflight_with_text(command, limits, encoding)?;
    let mut out = Vec::new();
    encode_validated_into(
        command,
        exact_len,
        limits.max_request_bytes,
        &mut out,
        encoding,
    )?;
    Ok(out)
}

/// Validates, checks the request byte cap, reserves exact capacity on an empty
/// destination buffer `out`, and writes one complete encoded wire command.
///
/// Rejects non-empty destination buffers with
/// [`InputError::OutputBufferNotEmpty`] without modifying existing contents so
/// one buffer can never accumulate multiple commands. Cleared buffers with
/// existing capacity (`out.is_empty()`, e.g. after `out.clear()`) are reused.
pub(crate) fn encode_command_into(
    command: &Command<'_>,
    limits: &ProtocolLimits,
    out: &mut Vec<u8>,
) -> Result<usize, InputError> {
    if !out.is_empty() {
        return Err(InputError::OutputBufferNotEmpty {
            existing_bytes: out.len(),
            command: command.descriptor().wire_name,
        });
    }
    let exact_len = preflight_encoded_len(command, limits)?;
    encode_validated_into(
        command,
        exact_len,
        limits.max_request_bytes,
        out,
        TextEncoding::Utf8,
    )?;
    Ok(exact_len)
}

fn encode_validated_into(
    command: &Command<'_>,
    exact_len: usize,
    max_bytes: usize,
    out: &mut Vec<u8>,
    encoding: TextEncoding,
) -> Result<(), InputError> {
    let wire_name = command.descriptor().wire_name;
    if !out.is_empty() {
        return Err(InputError::OutputBufferNotEmpty {
            existing_bytes: out.len(),
            command: wire_name,
        });
    }
    if exact_len > max_bytes {
        return Err(InputError::RequestTooLarge {
            encoded_bytes: exact_len,
            max_bytes,
            command: wire_name,
        });
    }
    if out.try_reserve_exact(exact_len).is_err() {
        return Err(InputError::BufferReservationFailed {
            requested_bytes: exact_len,
            command: wire_name,
        });
    }
    let mut writer = ByteSink { buf: out };
    if let Err(err) = visit_command(command, &mut writer, encoding) {
        out.clear();
        return Err(err);
    }
    if out.len() != exact_len || out.len() > max_bytes {
        out.clear();
        debug_assert!(
            false,
            "encoded command output violated preflight or request-budget invariant"
        );
        return Err(InputError::RequestTooLarge {
            encoded_bytes: exact_len,
            max_bytes,
            command: wire_name,
        });
    }
    Ok(())
}

#[cfg(test)]
pub(super) fn test_encode_validated_into(
    command: &Command<'_>,
    exact_len: usize,
    max_bytes: usize,
    out: &mut Vec<u8>,
) -> Result<(), InputError> {
    encode_validated_into(command, exact_len, max_bytes, out, TextEncoding::Utf8)
}

trait CommandSink {
    fn max_bytes(&self) -> Option<usize>;
    fn push_str(&mut self, s: &str) -> Result<(), InputError>;
    fn push_i32(&mut self, value: i32) -> Result<(), InputError>;
    fn push_bool(&mut self, value: bool) -> Result<(), InputError>;
    fn push_quoted(&mut self, s: &str) -> Result<(), InputError>;
    fn push_byte(&mut self, byte: u8) -> Result<(), InputError>;
}

struct LengthSink {
    len: usize,
    command: &'static str,
    max_bytes: usize,
}

impl LengthSink {
    fn add(&mut self, extra: usize) -> Result<(), InputError> {
        self.len = self
            .len
            .checked_add(extra)
            .ok_or(InputError::RequestTooLarge {
                encoded_bytes: usize::MAX,
                max_bytes: self.max_bytes,
                command: self.command,
            })?;
        Ok(())
    }
}

impl CommandSink for LengthSink {
    fn push_byte(&mut self, _: u8) -> Result<(), InputError> {
        self.add(1)
    }

    fn max_bytes(&self) -> Option<usize> {
        Some(self.max_bytes)
    }

    fn push_str(&mut self, s: &str) -> Result<(), InputError> {
        self.add(s.len())
    }

    fn push_i32(&mut self, value: i32) -> Result<(), InputError> {
        self.add(decimal_i32_len(value))
    }

    fn push_bool(&mut self, value: bool) -> Result<(), InputError> {
        self.add(if value { 4 } else { 5 })
    }

    fn push_quoted(&mut self, s: &str) -> Result<(), InputError> {
        // 1 byte for opening '"' + payload bytes + 1 byte for closing '"'
        let quoted_len = s.len().checked_add(2).ok_or(InputError::RequestTooLarge {
            encoded_bytes: usize::MAX,
            max_bytes: self.max_bytes,
            command: self.command,
        })?;
        self.add(quoted_len)
    }
}

struct ByteSink<'a> {
    buf: &'a mut Vec<u8>,
}

impl CommandSink for ByteSink<'_> {
    fn push_byte(&mut self, byte: u8) -> Result<(), InputError> {
        self.buf.push(byte);
        Ok(())
    }

    fn max_bytes(&self) -> Option<usize> {
        None
    }

    fn push_str(&mut self, s: &str) -> Result<(), InputError> {
        self.buf.extend_from_slice(s.as_bytes());
        Ok(())
    }

    fn push_i32(&mut self, value: i32) -> Result<(), InputError> {
        // Writing into String/Vec UTF-8 formatter for i32 cannot fail.
        let mut scratch = I32FmtBuf {
            bytes: [0u8; 16],
            len: 0,
        };
        let _ = write!(&mut scratch, "{value}");
        self.buf.extend_from_slice(&scratch.bytes[..scratch.len]);
        Ok(())
    }

    fn push_bool(&mut self, value: bool) -> Result<(), InputError> {
        self.buf
            .extend_from_slice(if value { b"true" } else { b"false" });
        Ok(())
    }

    fn push_quoted(&mut self, s: &str) -> Result<(), InputError> {
        self.buf.push(b'"');
        self.buf.extend_from_slice(s.as_bytes());
        self.buf.push(b'"');
        Ok(())
    }
}

struct I32FmtBuf {
    bytes: [u8; 16],
    len: usize,
}

impl core::fmt::Write for I32FmtBuf {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        let src = s.as_bytes();
        let next = self.len + src.len();
        if next > self.bytes.len() {
            return Err(core::fmt::Error);
        }
        self.bytes[self.len..next].copy_from_slice(src);
        self.len = next;
        Ok(())
    }
}

const fn decimal_i32_len(value: i32) -> usize {
    let mut mag = value.unsigned_abs();
    let mut digits = 1usize;
    while mag >= 10 {
        mag /= 10;
        digits += 1;
    }
    if value < 0 { digits + 1 } else { digits }
}

fn check_quoted_budget(
    command: &'static str,
    arg_len: usize,
    tail_len: usize,
    max_bytes: Option<usize>,
) -> Result<(), InputError> {
    let Some(max) = max_bytes else {
        return Ok(());
    };
    // Total encoded length = wire_name + '(' + '"' + arg + '"' + tail + ')'
    let fixed = command.len().saturating_add(4).saturating_add(tail_len);
    let total = fixed.saturating_add(arg_len);
    if total > max {
        return Err(InputError::RequestTooLarge {
            encoded_bytes: total,
            max_bytes: max,
            command,
        });
    }
    Ok(())
}

fn check_path_budget(
    command: &'static str,
    path: &std::path::Path,
    tail_len: usize,
    max_bytes: Option<usize>,
) -> Result<(), InputError> {
    let Some(max) = max_bytes else {
        return Ok(());
    };
    // Bounded fast precheck on OsStr byte length before running UTF-8/path walks.
    let raw_os_len = path.as_os_str().len();
    if raw_os_len > max.saturating_mul(3) {
        let fixed = command.len().saturating_add(4).saturating_add(tail_len);
        return Err(InputError::RequestTooLarge {
            encoded_bytes: fixed.saturating_add(raw_os_len),
            max_bytes: max,
            command,
        });
    }
    if let Some(s) = path.to_str() {
        check_quoted_budget(command, s.len(), tail_len, Some(max))?;
    }
    Ok(())
}

// Unicode's Microsoft CP1252.TXT, bytes 80..9F. Undefined slots are
// placeholders only. No best-fit substitutions or Unicode normalization.
fn windows_1252(ch: char) -> Option<u8> {
    match ch {
        '\0'..='\u{7f}' | '\u{a0}'..='ÿ' => Some(ch as u8),
        _ => "€\0‚ƒ„…†‡ˆ‰Š‹Œ\0Ž\0\0‘’“”•–—˜™š›œ\0žŸ"
            .chars()
            .position(|mapped| mapped == ch)
            .map(|index| 0x80 + index as u8),
    }
}

fn push_text(
    sink: &mut impl CommandSink,
    encoding: TextEncoding,
    command: &'static str,
    parameter: &'static str,
    text: &str,
    allow_empty: bool,
    tail_len: usize,
) -> Result<(), InputError> {
    if encoding == TextEncoding::Utf8 {
        check_quoted_budget(command, text.len(), tail_len, sink.max_bytes())?;
        return sink.push_quoted(validate_quoted_text(text, command, parameter, allow_empty)?);
    }

    // At most three UTF-8 bytes per representable scalar. Bound both walks
    // before scanning caller text, then charge exactly one byte per scalar.
    check_quoted_budget(command, text.len().div_ceil(3), tail_len, sink.max_bytes())?;
    validate_quoted_text(text, command, parameter, allow_empty)?;
    sink.push_byte(b'"')?;
    for ch in text.chars() {
        let byte = windows_1252(ch).ok_or(InputError::UnsupportedRepresentation {
            kind: UnsupportedInputKind::UnrepresentableText,
            command,
            parameter,
        })?;
        sink.push_byte(byte)?;
    }
    sink.push_byte(b'"')
}

fn visit_command(
    command: &Command<'_>,
    sink: &mut impl CommandSink,
    encoding: TextEncoding,
) -> Result<(), InputError> {
    let desc = command.descriptor();
    let sep = desc.multi_arg_separator;
    let name = desc.wire_name;

    sink.push_str(name)?;
    sink.push_str("(")?;

    match command {
        Command::PlaySound(index) => {
            sink.push_i32(index.get())?;
        }
        Command::PlaySoundOn { index, lines } => {
            sink.push_i32(index.get())?;
            sink.push_str(sep)?;
            sink.push_bool(lines.speakers())?;
            sink.push_str(sep)?;
            sink.push_bool(lines.microphone())?;
        }
        Command::PlayPreviousSound
        | Command::PlayNextSound
        | Command::StopSound
        | Command::TogglePause
        | Command::StartRecording
        | Command::StopRecording
        | Command::ResetSearch
        | Command::SelectPreviousHit
        | Command::SelectNextHit
        | Command::GetSoundFileCount
        | Command::GetPlaybackPositionInMs
        | Command::GetPlaybackDurationInMs
        | Command::GetRecordingPositionInMs
        | Command::GetRecordingPeak
        | Command::GetSoundlist
        | Command::GetTitleText
        | Command::GetStatusBarText
        | Command::GetPlayStatus
        | Command::GetVersion
        | Command::GetRemoteControlVersion
        | Command::Undo
        | Command::Redo
        | Command::SaveSoundlist
        | Command::GetVolume
        | Command::IsMuted
        | Command::ToggleMute
        | Command::IsAlive
        | Command::PlaySelectedSound
        | Command::PlayCurrentSoundAgain
        | Command::PlayPreviouslyPlayedSound
        | Command::StartRecordingSpeakers
        | Command::StartRecordingMicrophone
        | Command::SelectPreviousCategory
        | Command::SelectNextCategory
        | Command::IsTrial => {}
        Command::JumpMs(offset) => {
            sink.push_i32(offset.as_millis())?;
        }
        Command::SeekMs(position) => {
            sink.push_i32(position.as_millis())?;
        }
        Command::Search { term } => {
            push_text(sink, encoding, name, "term", term, true, 0)?;
        }
        Command::SelectRow(row) | Command::ScrollTo(row) => {
            sink.push_i32(row.get())?;
        }
        Command::ScrollBy(rows) => {
            sink.push_i32(*rows)?;
        }
        Command::GetSoundlistFrom(from) => {
            sink.push_i32(from.get())?;
        }
        Command::GetSoundlistRange(range) => {
            sink.push_i32(range.from().get())?;
            sink.push_str(sep)?;
            sink.push_i32(range.to().get())?;
        }
        Command::AddSound { path } => {
            check_path_budget(name, path, 0, sink.max_bytes())?;
            let valid = validate_audio_path(path, name, "path")?;
            sink.push_quoted(valid)?;
        }
        Command::AddSoundAt { path, index } => {
            let tail_len = sep.len() + decimal_i32_len(index.get());
            check_path_budget(name, path, tail_len, sink.max_bytes())?;
            let valid = validate_audio_path(path, name, "path")?;
            sink.push_quoted(valid)?;
            sink.push_str(sep)?;
            sink.push_i32(index.get())?;
        }
        Command::RemoveSelectedEntries(mode) => {
            sink.push_bool(mode.as_wire_bool())?;
        }
        Command::SetVolume(volume) => {
            sink.push_i32(volume.as_i32())?;
        }
        Command::AddCategory {
            name: cat_name,
            parent,
        } => {
            let tail_len = sep.len() + decimal_i32_len(parent.as_wire_i32());
            push_text(sink, encoding, name, "name", cat_name, false, tail_len)?;
            sink.push_str(sep)?;
            sink.push_i32(parent.as_wire_i32())?;
        }
        Command::AddSoundInCategory {
            path,
            category,
            position,
        } => {
            let tail_len = sep.len()
                + decimal_i32_len(category.get())
                + sep.len()
                + decimal_i32_len(position.get());
            check_path_budget(name, path, tail_len, sink.max_bytes())?;
            let valid = validate_audio_path(path, name, "path")?;
            sink.push_quoted(valid)?;
            sink.push_str(sep)?;
            sink.push_i32(category.get())?;
            sink.push_str(sep)?;
            sink.push_i32(position.get())?;
        }
        Command::SelectCategory(category) | Command::RemoveCategory(category) => {
            sink.push_i32(category.get())?;
        }
        Command::GetCategories(fields) => {
            sink.push_bool(fields.with_sounds())?;
            sink.push_str(sep)?;
            sink.push_bool(fields.with_icons())?;
        }
        Command::GetCategory { category, fields } => {
            sink.push_i32(category.get())?;
            sink.push_str(sep)?;
            sink.push_bool(fields.with_sounds())?;
            sink.push_str(sep)?;
            sink.push_bool(fields.with_icons())?;
        }
        Command::PlaySoundFromCategory {
            category,
            position,
            lines,
        } => {
            sink.push_i32(category.as_wire_i32())?;
            sink.push_str(sep)?;
            sink.push_i32(position.get())?;
            sink.push_str(sep)?;
            sink.push_bool(lines.speakers())?;
            sink.push_str(sep)?;
            sink.push_bool(lines.microphone())?;
        }
        Command::PlayRandomSound(lines) => {
            sink.push_bool(lines.speakers())?;
            sink.push_str(sep)?;
            sink.push_bool(lines.microphone())?;
        }
        Command::PlayRandomSoundFromCategory { category, lines } => {
            sink.push_i32(category.as_wire_i32())?;
            sink.push_str(sep)?;
            sink.push_bool(lines.speakers())?;
            sink.push_str(sep)?;
            sink.push_bool(lines.microphone())?;
        }
    }

    sink.push_str(")")?;
    Ok(())
}
