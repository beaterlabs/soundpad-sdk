//! Command-specific portable response parsing for complete candidate frames.

use core::{fmt, ops::ControlFlow};

use crate::error::{
    ApplicationStatus, InvalidStatusKind, MalformedKind, ProtocolError, UnknownValueKind,
};
use crate::model::{
    CategoryNode, PlayStatus, PlaybackTime, ProductVersion, RecordingPeak, RecordingTime,
    RemoteControlVersion, SoundList, Volume,
};
use crate::protocol::command::{CommandId, ResponseShape};
use crate::protocol::limits::ProtocolLimits;
use crate::protocol::xml::{
    NoDeadline, ParseControl, parse_category_tree, parse_single_category, parse_sound_list,
};

const MAX_PRODUCT_VERSION_BYTES: usize = 64;

/// Typed parsed outcome corresponding to a command's expected [`ResponseShape`].
#[derive(Clone, PartialEq, Eq)]
pub(crate) enum ParsedResponse {
    Ack,
    UnsignedU64(u64),
    PlaybackTime(PlaybackTime),
    RecordingTime(RecordingTime),
    RecordingPeak(RecordingPeak),
    SoundList(SoundList),
    FreeText(String),
    PlayStatus(PlayStatus),
    ProductVersion(ProductVersion),
    RemoteControlVersion(RemoteControlVersion),
    Volume(Volume),
    Flag(bool),
    CategoryTree(Vec<CategoryNode>),
    Category(CategoryNode),
}

impl fmt::Debug for ParsedResponse {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // An internal diagnostic can describe a response without formatting
        // any of the untrusted data in that response.
        f.write_str(match self {
            Self::Ack => "Ack",
            Self::UnsignedU64(_) => "UnsignedU64",
            Self::PlaybackTime(_) => "PlaybackTime",
            Self::RecordingTime(_) => "RecordingTime",
            Self::RecordingPeak(_) => "RecordingPeak",
            Self::SoundList(_) => "SoundList",
            Self::FreeText(_) => "FreeText",
            Self::PlayStatus(_) => "PlayStatus",
            Self::ProductVersion(_) => "ProductVersion",
            Self::RemoteControlVersion(_) => "RemoteControlVersion",
            Self::Volume(_) => "Volume",
            Self::Flag(_) => "Flag",
            Self::CategoryTree(_) => "CategoryTree",
            Self::Category(_) => "Category",
        })
    }
}

/// Parses a complete candidate response frame supplied by the caller without
/// assuming any transport framing boundaries.
pub(crate) fn parse_response(
    command_id: CommandId,
    frame: &[u8],
    limits: &ProtocolLimits,
) -> Result<ParsedResponse, ProtocolError> {
    let mut no_deadline = NoDeadline;
    parse_response_with_control(command_id, frame, limits, &mut no_deadline)
}

/// Parses a complete candidate response frame while consulting a cooperative
/// deadline/cancellation hook before and after all response shapes (including
/// non-XML replies) as well as between bounded XML parser events.
pub(crate) fn parse_response_with_control(
    command_id: CommandId,
    frame: &[u8],
    limits: &ProtocolLimits,
    control: &mut dyn ParseControl,
) -> Result<ParsedResponse, ProtocolError> {
    let desc = command_id.descriptor();
    let command = desc.wire_name;

    if matches!(control.check(), ControlFlow::Break(())) {
        return Err(ProtocolError::DeadlineExceeded {
            command,
            events_processed: 0,
        });
    }

    if frame.len() > limits.max_response_bytes {
        return Err(ProtocolError::ResponseTooLarge {
            actual_bytes: frame.len(),
            max_bytes: limits.max_response_bytes,
            command,
        });
    }

    let text = core::str::from_utf8(frame).map_err(|err| ProtocolError::InvalidEncoding {
        command,
        valid_up_to: err.valid_up_to(),
    })?;

    let parsed = match desc.response_shape {
        ResponseShape::Ack => parse_ack_response(command, text),
        ResponseShape::FreeText => parse_free_text_response(command, text),
        ResponseShape::UnsignedU64 => {
            reject_status_on_non_ack(command, text)?;
            let count = parse_strict_u64(command, text)?;
            Ok(ParsedResponse::UnsignedU64(count))
        }
        ResponseShape::PlaybackTime => {
            reject_status_on_non_ack(command, text)?;
            let ms = parse_strict_i64(command, text)?;
            if ms < 0 {
                return Err(ProtocolError::UnknownValue {
                    command,
                    kind: UnknownValueKind::NegativeTimeReading,
                });
            }
            Ok(ParsedResponse::PlaybackTime(PlaybackTime::from_millis(
                ms as u64,
            )))
        }
        ResponseShape::RecordingTime => {
            reject_status_on_non_ack(command, text)?;
            let ms = parse_strict_i64(command, text)?;
            if ms < 0 {
                return Err(ProtocolError::UnknownValue {
                    command,
                    kind: UnknownValueKind::NegativeTimeReading,
                });
            }
            Ok(ParsedResponse::RecordingTime(RecordingTime::from_millis(
                ms as u64,
            )))
        }
        ResponseShape::RecordingPeak => {
            reject_status_on_non_ack(command, text)?;
            let peak = parse_strict_i64(command, text)?;
            Ok(ParsedResponse::RecordingPeak(RecordingPeak::from_raw(peak)))
        }
        ResponseShape::Volume => {
            reject_status_on_non_ack(command, text)?;
            let raw = parse_strict_i64(command, text)?;
            let vol = u8::try_from(raw)
                .ok()
                .and_then(|v| Volume::new(v).ok())
                .ok_or(ProtocolError::MalformedResponse {
                    command,
                    kind: MalformedKind::NumericOutOfRange,
                })?;
            Ok(ParsedResponse::Volume(vol))
        }
        ResponseShape::NumericFlagBool => {
            reject_status_on_non_ack(command, text)?;
            parse_numeric_flag(command, text)
        }
        ResponseShape::PlayStatus => {
            reject_status_on_non_ack(command, text)?;
            parse_play_status(command, text)
        }
        ResponseShape::RemoteControlVersion => {
            reject_status_on_non_ack(command, text)?;
            parse_remote_control_version(command, text)
        }
        ResponseShape::ProductVersion => {
            reject_status_on_non_ack(command, text)?;
            parse_product_version(command, text)
        }
        ResponseShape::SoundListXml => {
            if text.is_empty() {
                return Err(ProtocolError::MalformedResponse {
                    command,
                    kind: MalformedKind::EmptyResponse,
                });
            }
            reject_status_on_non_ack(command, text)?;
            let list = parse_sound_list(command, text, limits, control)?;
            Ok(ParsedResponse::SoundList(list))
        }
        ResponseShape::CategoryTreeXml => {
            if text.is_empty() {
                return Err(ProtocolError::MalformedResponse {
                    command,
                    kind: MalformedKind::EmptyResponse,
                });
            }
            reject_status_on_non_ack(command, text)?;
            let tree = parse_category_tree(command, text, limits, control)?;
            Ok(ParsedResponse::CategoryTree(tree))
        }
        ResponseShape::CategoryXml => {
            if text.is_empty() {
                return Err(ProtocolError::MalformedResponse {
                    command,
                    kind: MalformedKind::EmptyResponse,
                });
            }
            reject_status_on_non_ack(command, text)?;
            let cat = parse_single_category(command, text, limits, control)?;
            Ok(ParsedResponse::Category(cat))
        }
    }?;

    if matches!(control.check(), ControlFlow::Break(())) {
        return Err(ProtocolError::DeadlineExceeded {
            command,
            events_processed: 0,
        });
    }

    Ok(parsed)
}

enum StatusTokenOutcome {
    Ok200,
    Rejected(ApplicationStatus),
}

/// Parses a status token when the frame uses `R-<code>` syntax.
///
/// Exact `"R-200"` indicates success; any trailing characters on `"R-200"` fail
/// with `InvalidStatus` rather than silently succeeding (`SoundpadRemoteControl.java`
/// enforces `.equals("R-200")` on strict commands).
///
/// Non-200 codes (`100..=599`) either match standalone `"R-XXX"` or provisionally
/// `"R-XXX: <detail>"` / `"R-XXX <detail>"` (pending P07) without leaking the
/// detail text.
fn parse_status_token(
    command: &'static str,
    text: &str,
) -> Result<StatusTokenOutcome, ProtocolError> {
    let Some(rest) = text.strip_prefix("R-") else {
        if text.is_empty() {
            return Err(ProtocolError::MalformedResponse {
                command,
                kind: MalformedKind::EmptyResponse,
            });
        }
        return Err(ProtocolError::InvalidStatus {
            command,
            kind: InvalidStatusKind::MalformedCode,
        });
    };

    if rest.is_empty() {
        return Err(ProtocolError::InvalidStatus {
            command,
            kind: InvalidStatusKind::MissingCode,
        });
    }

    let bytes = rest.as_bytes();
    if bytes.len() < 3 || !bytes[0..3].iter().all(|b| b.is_ascii_digit()) {
        return Err(ProtocolError::InvalidStatus {
            command,
            kind: InvalidStatusKind::MalformedCode,
        });
    }

    let code_str = &rest[0..3];
    let code: u16 = code_str.parse().map_err(|_| ProtocolError::InvalidStatus {
        command,
        kind: InvalidStatusKind::MalformedCode,
    })?;
    if !(100..=599).contains(&code) {
        return Err(ProtocolError::InvalidStatus {
            command,
            kind: InvalidStatusKind::MalformedCode,
        });
    }

    let tail = &rest[3..];
    if code == 200 {
        if tail.is_empty() {
            return Ok(StatusTokenOutcome::Ok200);
        }
        if tail.as_bytes()[0].is_ascii_digit() {
            return Err(ProtocolError::InvalidStatus {
                command,
                kind: InvalidStatusKind::MalformedCode,
            });
        }
        return Err(ProtocolError::InvalidStatus {
            command,
            kind: InvalidStatusKind::UnexpectedSuffix,
        });
    }

    if tail.is_empty() {
        return Ok(StatusTokenOutcome::Rejected(ApplicationStatus::new(code)));
    }

    if tail.as_bytes()[0].is_ascii_digit() {
        return Err(ProtocolError::InvalidStatus {
            command,
            kind: InvalidStatusKind::MalformedCode,
        });
    }

    // Provisional status detail boundary pending P07: allow separator ':' or ' '
    // followed by non-empty detail, while keeping detail strictly redacted.
    let detail = tail.strip_prefix(':').or_else(|| tail.strip_prefix(' '));
    if matches!(detail, Some(d) if !d.trim().is_empty()) {
        return Ok(StatusTokenOutcome::Rejected(ApplicationStatus::new(code)));
    }

    Err(ProtocolError::InvalidStatus {
        command,
        kind: InvalidStatusKind::UnexpectedSuffix,
    })
}

fn parse_ack_response(command: &'static str, text: &str) -> Result<ParsedResponse, ProtocolError> {
    match parse_status_token(command, text)? {
        StatusTokenOutcome::Ok200 => Ok(ParsedResponse::Ack),
        StatusTokenOutcome::Rejected(status) => {
            Err(ProtocolError::ApplicationRejected { command, status })
        }
    }
}

fn reject_status_on_non_ack(command: &'static str, text: &str) -> Result<(), ProtocolError> {
    if !text.starts_with("R-") {
        return Ok(());
    }
    match parse_status_token(command, text)? {
        StatusTokenOutcome::Ok200 => Err(ProtocolError::MalformedResponse {
            command,
            kind: MalformedKind::UnexpectedStatusReply,
        }),
        StatusTokenOutcome::Rejected(status) => {
            Err(ProtocolError::ApplicationRejected { command, status })
        }
    }
}

fn parse_free_text_response(
    command: &'static str,
    text: &str,
) -> Result<ParsedResponse, ProtocolError> {
    if is_status_shaped_free_text(text) {
        return Err(ProtocolError::AmbiguousResponse { command });
    }
    Ok(ParsedResponse::FreeText(text.to_owned()))
}

fn is_status_shaped_free_text(text: &str) -> bool {
    let Some(rest) = text.strip_prefix("R-") else {
        return false;
    };
    let bytes = rest.as_bytes();
    if bytes.len() < 3 || !bytes[0..3].iter().all(|b| b.is_ascii_digit()) {
        return false;
    }
    let Ok(code) = rest[0..3].parse::<u16>() else {
        return false;
    };
    if !(100..=599).contains(&code) {
        return false;
    }
    let tail = &rest[3..];
    tail.is_empty() || tail.starts_with(':') || tail.starts_with(' ') || tail.starts_with('\t')
}

fn parse_strict_u64(command: &'static str, text: &str) -> Result<u64, ProtocolError> {
    if text.is_empty() {
        return Err(ProtocolError::MalformedResponse {
            command,
            kind: MalformedKind::EmptyResponse,
        });
    }
    if !text.bytes().all(|b| b.is_ascii_digit()) {
        return Err(ProtocolError::MalformedResponse {
            command,
            kind: MalformedKind::InvalidInteger,
        });
    }
    text.parse::<u64>()
        .map_err(|_| ProtocolError::MalformedResponse {
            command,
            kind: MalformedKind::IntegerOverflow,
        })
}

fn parse_strict_i64(command: &'static str, text: &str) -> Result<i64, ProtocolError> {
    if text.is_empty() {
        return Err(ProtocolError::MalformedResponse {
            command,
            kind: MalformedKind::EmptyResponse,
        });
    }
    if text.starts_with('+') {
        return Err(ProtocolError::MalformedResponse {
            command,
            kind: MalformedKind::InvalidInteger,
        });
    }
    let digits = text.strip_prefix('-').unwrap_or(text);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return Err(ProtocolError::MalformedResponse {
            command,
            kind: MalformedKind::InvalidInteger,
        });
    }
    text.parse::<i64>()
        .map_err(|_| ProtocolError::MalformedResponse {
            command,
            kind: MalformedKind::IntegerOverflow,
        })
}

fn parse_numeric_flag(command: &'static str, text: &str) -> Result<ParsedResponse, ProtocolError> {
    if text.is_empty() {
        return Err(ProtocolError::MalformedResponse {
            command,
            kind: MalformedKind::EmptyResponse,
        });
    }
    match text {
        "1" => Ok(ParsedResponse::Flag(true)),
        // Provisional false value pending P07/P12 verification: do not infer every
        // non-1 integer is false.
        "0" => Ok(ParsedResponse::Flag(false)),
        _ => {
            let _ = parse_strict_i64(command, text)?;
            Err(ProtocolError::UnknownValue {
                command,
                kind: UnknownValueKind::NumericFlag,
            })
        }
    }
}

fn parse_play_status(command: &'static str, text: &str) -> Result<ParsedResponse, ProtocolError> {
    if text.is_empty() {
        return Err(ProtocolError::MalformedResponse {
            command,
            kind: MalformedKind::EmptyResponse,
        });
    }
    match text {
        "STOPPED" => Ok(ParsedResponse::PlayStatus(PlayStatus::Stopped)),
        "PLAYING" => Ok(ParsedResponse::PlayStatus(PlayStatus::Playing)),
        "PAUSED" => Ok(ParsedResponse::PlayStatus(PlayStatus::Paused)),
        "SEEKING" => Ok(ParsedResponse::PlayStatus(PlayStatus::Seeking)),
        _ => Err(ProtocolError::UnknownValue {
            command,
            kind: UnknownValueKind::PlayStatus,
        }),
    }
}

fn parse_remote_control_version(
    command: &'static str,
    text: &str,
) -> Result<ParsedResponse, ProtocolError> {
    if text.is_empty() {
        return Err(ProtocolError::MalformedResponse {
            command,
            kind: MalformedKind::EmptyResponse,
        });
    }
    let mut parts = text.split('.');
    let Some(maj) = parts.next() else {
        return Err(ProtocolError::MalformedResponse {
            command,
            kind: MalformedKind::InvalidVersionFormat,
        });
    };
    let Some(min) = parts.next() else {
        return Err(ProtocolError::MalformedResponse {
            command,
            kind: MalformedKind::InvalidVersionFormat,
        });
    };
    let Some(pat) = parts.next() else {
        return Err(ProtocolError::MalformedResponse {
            command,
            kind: MalformedKind::InvalidVersionFormat,
        });
    };
    if parts.next().is_some() {
        return Err(ProtocolError::MalformedResponse {
            command,
            kind: MalformedKind::InvalidVersionFormat,
        });
    }

    let parse_part = |s: &str| -> Result<u16, ProtocolError> {
        if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
            return Err(ProtocolError::MalformedResponse {
                command,
                kind: MalformedKind::InvalidVersionFormat,
            });
        }
        s.parse::<u16>()
            .map_err(|_| ProtocolError::MalformedResponse {
                command,
                kind: MalformedKind::InvalidVersionFormat,
            })
    };

    let major = parse_part(maj)?;
    let minor = parse_part(min)?;
    let patch = parse_part(pat)?;

    Ok(ParsedResponse::RemoteControlVersion(
        RemoteControlVersion::new(major, minor, patch),
    ))
}

fn parse_product_version(
    command: &'static str,
    text: &str,
) -> Result<ParsedResponse, ProtocolError> {
    if text.is_empty() {
        return Err(ProtocolError::MalformedResponse {
            command,
            kind: MalformedKind::EmptyResponse,
        });
    }
    if text.len() > MAX_PRODUCT_VERSION_BYTES
        || !text.bytes().any(|b| b.is_ascii_digit())
        || text
            .chars()
            .any(|c| c.is_control() || matches!(c, '\u{2028}' | '\u{2029}'))
    {
        return Err(ProtocolError::MalformedResponse {
            command,
            kind: MalformedKind::InvalidVersionFormat,
        });
    }
    Ok(ParsedResponse::ProductVersion(ProductVersion::new(
        text.to_owned(),
    )))
}
