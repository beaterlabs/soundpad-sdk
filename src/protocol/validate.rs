//! Portable validation for quoted command strings and lexical Windows audio paths.

use std::path::Path;

use crate::error::{InputArgumentKind, InputError, UnsupportedInputKind};

/// Validates a quoted wire string payload without inventing an escaping convention.
///
/// Rejects embedded NUL, all control characters (`char::is_control`), literal
/// double quotes (`"`), and trailing backslashes (`\`) which remain ambiguous
/// until P05 confirms Soundpad's quote-parsing rules.
pub(crate) fn validate_quoted_text<'a>(
    input: &'a str,
    command: &'static str,
    parameter: &'static str,
    allow_empty: bool,
) -> Result<&'a str, InputError> {
    if !allow_empty && input.is_empty() {
        return Err(InputError::InvalidArgument {
            kind: InputArgumentKind::EmptyValue,
            command,
            parameter,
        });
    }

    for ch in input.chars() {
        if ch == '\0' {
            return Err(InputError::UnsupportedRepresentation {
                kind: UnsupportedInputKind::EmbeddedNul,
                command,
                parameter,
            });
        }
        if ch.is_control() || matches!(ch, '\u{2028}' | '\u{2029}') {
            return Err(InputError::UnsupportedRepresentation {
                kind: UnsupportedInputKind::ControlCharacter,
                command,
                parameter,
            });
        }
        if ch == '"' {
            return Err(InputError::UnsupportedRepresentation {
                kind: UnsupportedInputKind::LiteralQuote,
                command,
                parameter,
            });
        }
    }

    if input.ends_with('\\') {
        return Err(InputError::UnsupportedRepresentation {
            kind: UnsupportedInputKind::TrailingBackslash,
            command,
            parameter,
        });
    }

    Ok(input)
}

/// Validates a local audio file path portably according to the lexical policy in
/// `docs/PLATFORM_SUPPORT.md`.
///
/// Operates on UTF-8 bytes/scalars directly rather than host `std::path::Path`
/// semantics so Windows drive-letter validation behaves identically on Linux,
/// macOS, and Windows.
pub(crate) fn validate_audio_path<'a>(
    path: &'a Path,
    command: &'static str,
    parameter: &'static str,
) -> Result<&'a str, InputError> {
    let raw = path.to_str().ok_or(InputError::UnsupportedRepresentation {
        kind: UnsupportedInputKind::InvalidUtf8,
        command,
        parameter,
    })?;
    validate_audio_path_str(raw, command, parameter)
}

pub(crate) fn validate_audio_path_str<'a>(
    raw: &'a str,
    command: &'static str,
    parameter: &'static str,
) -> Result<&'a str, InputError> {
    if raw.is_empty() {
        return Err(InputError::InvalidArgument {
            kind: InputArgumentKind::EmptyValue,
            command,
            parameter,
        });
    }

    for ch in raw.chars() {
        if ch == '\0' {
            return Err(InputError::UnsupportedRepresentation {
                kind: UnsupportedInputKind::EmbeddedNul,
                command,
                parameter,
            });
        }
        if ch.is_control() || matches!(ch, '\u{2028}' | '\u{2029}') {
            return Err(InputError::UnsupportedRepresentation {
                kind: UnsupportedInputKind::ControlCharacter,
                command,
                parameter,
            });
        }
        if ch == '"' {
            return Err(InputError::UnsupportedRepresentation {
                kind: UnsupportedInputKind::LiteralQuote,
                command,
                parameter,
            });
        }
        if ch == '/' {
            return Err(InputError::UnsupportedRepresentation {
                kind: UnsupportedInputKind::ForwardSlashInPath,
                command,
                parameter,
            });
        }
    }

    if raw.starts_with("\\\\") || raw.starts_with("\\??\\") {
        return Err(InputError::UnsupportedRepresentation {
            kind: UnsupportedInputKind::UnsupportedPathPrefix,
            command,
            parameter,
        });
    }

    let bytes = raw.as_bytes();
    if bytes.len() < 4 || !bytes[0].is_ascii_alphabetic() || bytes[1] != b':' || bytes[2] != b'\\' {
        return Err(InputError::UnsupportedRepresentation {
            kind: UnsupportedInputKind::NonAbsoluteDrivePath,
            command,
            parameter,
        });
    }

    if raw.ends_with('\\') {
        return Err(InputError::UnsupportedRepresentation {
            kind: UnsupportedInputKind::TrailingBackslash,
            command,
            parameter,
        });
    }

    let rest = &raw[3..];
    for component in rest.split('\\') {
        if component.is_empty() {
            return Err(InputError::UnsupportedRepresentation {
                kind: UnsupportedInputKind::InvalidPathSyntax,
                command,
                parameter,
            });
        }
        if component == "." || component == ".." {
            return Err(InputError::UnsupportedRepresentation {
                kind: UnsupportedInputKind::PathTraversalSegment,
                command,
                parameter,
            });
        }
        if component.contains(':') {
            return Err(InputError::UnsupportedRepresentation {
                kind: UnsupportedInputKind::AlternateDataStream,
                command,
                parameter,
            });
        }
        if component
            .chars()
            .any(|c| matches!(c, '<' | '>' | ':' | '"' | '/' | '|' | '?' | '*'))
        {
            return Err(InputError::UnsupportedRepresentation {
                kind: UnsupportedInputKind::InvalidPathSyntax,
                command,
                parameter,
            });
        }
        if component.ends_with(' ') || component.ends_with('.') {
            return Err(InputError::UnsupportedRepresentation {
                kind: UnsupportedInputKind::TrailingPathNoise,
                command,
                parameter,
            });
        }
        if is_dos_reserved_device(component) {
            return Err(InputError::UnsupportedRepresentation {
                kind: UnsupportedInputKind::DosReservedDeviceName,
                command,
                parameter,
            });
        }
    }

    Ok(raw)
}

pub(super) fn is_dos_reserved_device(component: &str) -> bool {
    // Apply discovery's conservative alias policy to every insertion form.
    let stem = component
        .split('.')
        .next()
        .unwrap_or(component)
        .trim_end_matches(' ');
    matches_ascii_ci(stem, "CON")
        || matches_ascii_ci(stem, "CONIN$")
        || matches_ascii_ci(stem, "CONOUT$")
        || matches_ascii_ci(stem, "PRN")
        || matches_ascii_ci(stem, "AUX")
        || matches_ascii_ci(stem, "NUL")
        || matches_ascii_ci(stem, "COM0")
        || matches_ascii_ci(stem, "COM1")
        || matches_ascii_ci(stem, "COM2")
        || matches_ascii_ci(stem, "COM3")
        || matches_ascii_ci(stem, "COM4")
        || matches_ascii_ci(stem, "COM5")
        || matches_ascii_ci(stem, "COM6")
        || matches_ascii_ci(stem, "COM7")
        || matches_ascii_ci(stem, "COM8")
        || matches_ascii_ci(stem, "COM9")
        || matches_ascii_ci(stem, "COM\u{00B9}")
        || matches_ascii_ci(stem, "COM\u{00B2}")
        || matches_ascii_ci(stem, "COM\u{00B3}")
        || matches_ascii_ci(stem, "LPT0")
        || matches_ascii_ci(stem, "LPT1")
        || matches_ascii_ci(stem, "LPT2")
        || matches_ascii_ci(stem, "LPT3")
        || matches_ascii_ci(stem, "LPT4")
        || matches_ascii_ci(stem, "LPT5")
        || matches_ascii_ci(stem, "LPT6")
        || matches_ascii_ci(stem, "LPT7")
        || matches_ascii_ci(stem, "LPT8")
        || matches_ascii_ci(stem, "LPT9")
        || matches_ascii_ci(stem, "LPT\u{00B9}")
        || matches_ascii_ci(stem, "LPT\u{00B2}")
        || matches_ascii_ci(stem, "LPT\u{00B3}")
}

fn matches_ascii_ci(value: &str, upper_target: &str) -> bool {
    value.eq_ignore_ascii_case(upper_target)
}
