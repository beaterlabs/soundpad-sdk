//! Crate-private typed validation and protocol errors.
//!
//! All error types in this module are strictly redacted by construction: they carry
//! only static command/parameter identifiers, bounded numeric metadata, and typed
//! failure classifications. User paths, titles, search terms, category names, raw
//! command frames, raw response bytes, XML fragments, and icon payloads are never
//! stored or formatted in `Debug`, `Display`, or `Error::source`.

use core::fmt;
use std::error::Error;

/// Failures detected while validating typed arguments or preflighting a command
/// before allocation or submission.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum InputError {
    /// A command argument violates a semantic or domain invariant (for example,
    /// an empty category name or reversed sound range).
    InvalidArgument {
        kind: InputArgumentKind,
        command: &'static str,
        parameter: &'static str,
    },
    /// A string or path argument uses an unsupported encoding or lexical form
    /// (for example, NUL, control characters, literal quotes, or non-drive paths).
    UnsupportedRepresentation {
        kind: UnsupportedInputKind,
        command: &'static str,
        parameter: &'static str,
    },
    /// A numeric value falls outside the documented or verified wire bounds.
    NumericRange {
        expected: &'static str,
        command: Option<&'static str>,
        parameter: &'static str,
    },
    /// The encoded wire command exceeds the configured request byte budget.
    RequestTooLarge {
        encoded_bytes: usize,
        max_bytes: usize,
        command: &'static str,
    },
    /// Caller supplied a non-empty destination buffer to an encoder expecting a
    /// cleared single-command buffer.
    OutputBufferNotEmpty {
        existing_bytes: usize,
        command: &'static str,
    },
    /// Dynamic capacity reservation failed while preparing a command buffer
    /// within `max_request_bytes` without exposing allocator internals.
    BufferReservationFailed {
        requested_bytes: usize,
        command: &'static str,
    },
}

/// Specific semantic argument validation failure kinds.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum InputArgumentKind {
    EmptyValue,
    ReversedRange,
    InvalidIndex,
    InvalidRow,
    InvalidPosition,
}

impl InputArgumentKind {
    const fn description(self) -> &'static str {
        match self {
            Self::EmptyValue => "value must not be empty",
            Self::ReversedRange => "range start exceeds range end",
            Self::InvalidIndex => "index outside valid domain",
            Self::InvalidRow => "row outside valid domain",
            Self::InvalidPosition => "position outside valid domain",
        }
    }
}

/// Specific unsupported input representation failure kinds.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum UnsupportedInputKind {
    InvalidUtf8,
    EmbeddedNul,
    ControlCharacter,
    LiteralQuote,
    TrailingBackslash,
    InvalidPathSyntax,
    NonAbsoluteDrivePath,
    UnsupportedPathPrefix,
    ForwardSlashInPath,
    PathTraversalSegment,
    DosReservedDeviceName,
    AlternateDataStream,
    TrailingPathNoise,
}

impl UnsupportedInputKind {
    const fn description(self) -> &'static str {
        match self {
            Self::InvalidUtf8 => "path is not valid UTF-8",
            Self::EmbeddedNul => "input contains an embedded NUL character",
            Self::ControlCharacter => "input contains an unsupported control character",
            Self::LiteralQuote => "input contains an unsupported literal double quote",
            Self::TrailingBackslash => "quoted input ends with an ambiguous trailing backslash",
            Self::InvalidPathSyntax => "path syntax is malformed",
            Self::NonAbsoluteDrivePath => "path is not an explicit Windows drive-letter path",
            Self::UnsupportedPathPrefix => "path uses an unsupported UNC or device prefix",
            Self::ForwardSlashInPath => "path uses unsupported forward slashes",
            Self::PathTraversalSegment => "path contains '.' or '..' traversal components",
            Self::DosReservedDeviceName => "path contains a reserved Windows DOS device name",
            Self::AlternateDataStream => "path contains alternate data stream syntax",
            Self::TrailingPathNoise => "path component ends with trailing spaces or dots",
        }
    }
}

impl fmt::Debug for InputError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidArgument {
                kind,
                command,
                parameter,
            } => f
                .debug_struct("InvalidArgument")
                .field("kind", kind)
                .field("command", command)
                .field("parameter", parameter)
                .finish(),
            Self::UnsupportedRepresentation {
                kind,
                command,
                parameter,
            } => f
                .debug_struct("UnsupportedRepresentation")
                .field("kind", kind)
                .field("command", command)
                .field("parameter", parameter)
                .finish(),
            Self::NumericRange {
                expected,
                command,
                parameter,
            } => f
                .debug_struct("NumericRange")
                .field("expected", expected)
                .field("command", command)
                .field("parameter", parameter)
                .finish(),
            Self::RequestTooLarge {
                encoded_bytes,
                max_bytes,
                command,
            } => f
                .debug_struct("RequestTooLarge")
                .field("encoded_bytes", encoded_bytes)
                .field("max_bytes", max_bytes)
                .field("command", command)
                .finish(),
            Self::OutputBufferNotEmpty {
                existing_bytes,
                command,
            } => f
                .debug_struct("OutputBufferNotEmpty")
                .field("existing_bytes", existing_bytes)
                .field("command", command)
                .finish(),
            Self::BufferReservationFailed {
                requested_bytes,
                command,
            } => f
                .debug_struct("BufferReservationFailed")
                .field("requested_bytes", requested_bytes)
                .field("command", command)
                .finish(),
        }
    }
}

impl fmt::Display for InputError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidArgument {
                kind,
                command,
                parameter,
            } => write!(
                f,
                "invalid argument '{parameter}' for command {command}: {}",
                kind.description()
            ),
            Self::UnsupportedRepresentation {
                kind,
                command,
                parameter,
            } => write!(
                f,
                "unsupported representation for '{parameter}' in command {command}: {}",
                kind.description()
            ),
            Self::NumericRange {
                expected,
                command: Some(command),
                parameter,
            } => write!(
                f,
                "numeric range violation for '{parameter}' in command {command}: expected {expected}"
            ),
            Self::NumericRange {
                expected,
                command: None,
                parameter,
            } => write!(
                f,
                "numeric range violation for '{parameter}': expected {expected}"
            ),
            Self::RequestTooLarge {
                encoded_bytes,
                max_bytes,
                command,
            } => write!(
                f,
                "encoded request for command {command} requires {encoded_bytes} bytes, exceeding limit of {max_bytes} bytes"
            ),
            Self::OutputBufferNotEmpty {
                existing_bytes,
                command,
            } => write!(
                f,
                "destination buffer for command {command} must be empty (found {existing_bytes} existing bytes)"
            ),
            Self::BufferReservationFailed {
                requested_bytes,
                command,
            } => write!(
                f,
                "failed to reserve {requested_bytes} bytes for command {command} output buffer"
            ),
        }
    }
}

impl Error for InputError {}

/// Failures detected while validating or decoding a complete response frame.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum ProtocolError {
    /// The supplied response frame exceeds the configured response byte budget.
    ResponseTooLarge {
        actual_bytes: usize,
        max_bytes: usize,
        command: &'static str,
    },
    /// The response frame bytes are not valid UTF-8 (or XML declared a non-UTF-8 encoding).
    InvalidEncoding {
        command: &'static str,
        valid_up_to: usize,
    },
    /// The response payload does not match the command's expected grammar or type.
    MalformedResponse {
        command: &'static str,
        kind: MalformedKind,
    },
    /// A response in status position does not conform to the recognized status token syntax.
    InvalidStatus {
        command: &'static str,
        kind: InvalidStatusKind,
    },
    /// A free-text response matches status-reply syntax and cannot be disambiguated safely.
    AmbiguousResponse { command: &'static str },
    /// A response contains a structurally valid value outside the currently verified domain.
    UnknownValue {
        command: &'static str,
        kind: UnknownValueKind,
    },
    /// An XML response violated well-formedness, schema rules, or entity/DTD restrictions.
    InvalidXml {
        command: &'static str,
        kind: XmlErrorKind,
        offset: Option<usize>,
    },
    /// An XML response exceeded a configured structural or memory resource budget.
    XmlLimitExceeded {
        command: &'static str,
        kind: XmlLimitKind,
        limit: usize,
        observed: Option<usize>,
    },
    /// Cooperative deadline or cancellation check expired during bounded parsing.
    DeadlineExceeded {
        command: &'static str,
        events_processed: usize,
    },
    /// Soundpad returned a recognized non-success application status code.
    ApplicationRejected {
        command: &'static str,
        status: ApplicationStatus,
    },
}

/// Specific malformed response failure kinds.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum MalformedKind {
    EmptyResponse,
    UnexpectedStatusReply,
    InvalidInteger,
    IntegerOverflow,
    NumericOutOfRange,
    InvalidVersionFormat,
}

impl MalformedKind {
    const fn description(self) -> &'static str {
        match self {
            Self::EmptyResponse => "empty response where a value was expected",
            Self::UnexpectedStatusReply => "unexpected status reply for non-status response",
            Self::InvalidInteger => "malformed decimal integer or unexpected trailing characters",
            Self::IntegerOverflow => "decimal integer overflows target range",
            Self::NumericOutOfRange => "integer value outside documented response range",
            Self::InvalidVersionFormat => "malformed version format",
        }
    }
}

/// Specific status-token syntax failure kinds.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum InvalidStatusKind {
    MissingCode,
    MalformedCode,
    UnexpectedSuffix,
}

impl InvalidStatusKind {
    const fn description(self) -> &'static str {
        match self {
            Self::MissingCode => "status reply missing numeric code",
            Self::MalformedCode => "status reply has malformed or out-of-range status code",
            Self::UnexpectedSuffix => "status reply contains an unexpected suffix after R-200",
        }
    }
}

/// Unknown or unverified response value classifications.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum UnknownValueKind {
    PlayStatus,
    NumericFlag,
    NegativeTimeReading,
}

impl UnknownValueKind {
    const fn description(self) -> &'static str {
        match self {
            Self::PlayStatus => "unrecognized playback status token",
            Self::NumericFlag => {
                "unrecognized numeric boolean flag (only 1 and provisional 0 supported)"
            }
            Self::NegativeTimeReading => {
                "negative time reading has no verified idle sentinel contract"
            }
        }
    }
}

/// Specific XML validation failure kinds (free of underlying parser types).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum XmlErrorKind {
    Syntax,
    DtdNotAllowed,
    ProcessingInstructionNotAllowed,
    UnsupportedEncoding,
    UnsupportedEntity,
    InvalidCharacterReference,
    DuplicateAttribute,
    MismatchedEndTag,
    UnexpectedElement,
    UnexpectedText,
    MissingRoot,
    MultipleRoots,
    TrailingContent,
    MissingRequiredAttribute,
    InvalidAttributeValue,
    UnexpectedCategoryCount,
}

impl XmlErrorKind {
    const fn description(self) -> &'static str {
        match self {
            Self::Syntax => "malformed XML syntax",
            Self::DtdNotAllowed => "DOCTYPE and DTD declarations are forbidden",
            Self::ProcessingInstructionNotAllowed => "XML processing instructions are forbidden",
            Self::UnsupportedEncoding => {
                "XML declaration specifies an unsupported non-UTF-8 encoding"
            }
            Self::UnsupportedEntity => "unsupported or unknown XML entity reference",
            Self::InvalidCharacterReference => "invalid or disallowed XML 1.0 character reference",
            Self::DuplicateAttribute => "duplicate attribute on XML element",
            Self::MismatchedEndTag => "mismatched or unclosed XML element",
            Self::UnexpectedElement => "unexpected XML element tag",
            Self::UnexpectedText => "unexpected character data or CDATA inside XML container",
            Self::MissingRoot => "XML document has no root element",
            Self::MultipleRoots => "XML document contains multiple root elements",
            Self::TrailingContent => "unexpected trailing content after XML root element",
            Self::MissingRequiredAttribute => "required XML attribute is missing",
            Self::InvalidAttributeValue => "XML attribute value failed typed parsing",
            Self::UnexpectedCategoryCount => {
                "single-category response did not contain exactly one category"
            }
        }
    }
}

/// Resource limits enforced during streaming XML parsing.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum XmlLimitKind {
    Depth,
    ElementCount,
    AttributeCount,
    FieldBytes,
    IconBytes,
    ModelBytes,
}

impl XmlLimitKind {
    const fn description(self) -> &'static str {
        match self {
            Self::Depth => "XML nesting depth",
            Self::ElementCount => "XML element count",
            Self::AttributeCount => "XML attributes per element",
            Self::FieldBytes => "XML text or attribute field byte length",
            Self::IconBytes => "XML encoded icon field byte length",
            Self::ModelBytes => "XML aggregate model memory budget",
        }
    }
}

/// Sanitized representation of a recognized non-200 Soundpad application status.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct ApplicationStatus {
    code: u16,
    kind: ApplicationStatusKind,
}

impl ApplicationStatus {
    pub(crate) const fn new(code: u16) -> Self {
        Self {
            code,
            kind: ApplicationStatusKind::Unknown,
        }
    }

    pub(crate) const fn code(self) -> u16 {
        self.code
    }

    pub(crate) const fn kind(self) -> ApplicationStatusKind {
        self.kind
    }
}

/// Sanitized classification for non-200 Soundpad status codes.
///
/// Numeric status codes are retained in [`ApplicationStatus::code`]; semantic
/// classification beyond the vendor-documented `R-200` acknowledgement remains
/// unverified pending protocol probes P07 and P12 (no HTTP-style assumptions).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum ApplicationStatusKind {
    /// Provisional non-200 application status awaiting P07/P12 qualification.
    Unknown,
}

impl ApplicationStatusKind {
    const fn label(self) -> &'static str {
        match self {
            Self::Unknown => "unverified application status",
        }
    }
}

impl fmt::Debug for ProtocolError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ResponseTooLarge {
                actual_bytes,
                max_bytes,
                command,
            } => f
                .debug_struct("ResponseTooLarge")
                .field("actual_bytes", actual_bytes)
                .field("max_bytes", max_bytes)
                .field("command", command)
                .finish(),
            Self::InvalidEncoding {
                command,
                valid_up_to,
            } => f
                .debug_struct("InvalidEncoding")
                .field("command", command)
                .field("valid_up_to", valid_up_to)
                .finish(),
            Self::MalformedResponse { command, kind } => f
                .debug_struct("MalformedResponse")
                .field("command", command)
                .field("kind", kind)
                .finish(),
            Self::InvalidStatus { command, kind } => f
                .debug_struct("InvalidStatus")
                .field("command", command)
                .field("kind", kind)
                .finish(),
            Self::AmbiguousResponse { command } => f
                .debug_struct("AmbiguousResponse")
                .field("command", command)
                .finish(),
            Self::UnknownValue { command, kind } => f
                .debug_struct("UnknownValue")
                .field("command", command)
                .field("kind", kind)
                .finish(),
            Self::InvalidXml {
                command,
                kind,
                offset,
            } => f
                .debug_struct("InvalidXml")
                .field("command", command)
                .field("kind", kind)
                .field("offset", offset)
                .finish(),
            Self::XmlLimitExceeded {
                command,
                kind,
                limit,
                observed,
            } => f
                .debug_struct("XmlLimitExceeded")
                .field("command", command)
                .field("kind", kind)
                .field("limit", limit)
                .field("observed", observed)
                .finish(),
            Self::DeadlineExceeded {
                command,
                events_processed,
            } => f
                .debug_struct("DeadlineExceeded")
                .field("command", command)
                .field("events_processed", events_processed)
                .finish(),
            Self::ApplicationRejected { command, status } => f
                .debug_struct("ApplicationRejected")
                .field("command", command)
                .field("status", status)
                .finish(),
        }
    }
}

impl fmt::Display for ProtocolError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ResponseTooLarge {
                actual_bytes,
                max_bytes,
                command,
            } => write!(
                f,
                "response for command {command} has {actual_bytes} bytes, exceeding limit of {max_bytes} bytes"
            ),
            Self::InvalidEncoding {
                command,
                valid_up_to,
            } => write!(
                f,
                "response for command {command} contains invalid UTF-8 at byte offset {valid_up_to}"
            ),
            Self::MalformedResponse { command, kind } => {
                write!(
                    f,
                    "malformed response for command {command}: {}",
                    kind.description()
                )
            }
            Self::InvalidStatus { command, kind } => {
                write!(
                    f,
                    "invalid status representation for command {command}: {}",
                    kind.description()
                )
            }
            Self::AmbiguousResponse { command } => write!(
                f,
                "ambiguous response for command {command}: free-text payload matches status token syntax"
            ),
            Self::UnknownValue { command, kind } => {
                write!(
                    f,
                    "unknown or unsupported response value for command {command}: {}",
                    kind.description()
                )
            }
            Self::InvalidXml {
                command,
                kind,
                offset: Some(offset),
            } => write!(
                f,
                "invalid XML in response for command {command} at byte offset {offset}: {}",
                kind.description()
            ),
            Self::InvalidXml {
                command,
                kind,
                offset: None,
            } => write!(
                f,
                "invalid XML in response for command {command}: {}",
                kind.description()
            ),
            Self::XmlLimitExceeded {
                command,
                kind,
                limit,
                observed: Some(observed),
            } => write!(
                f,
                "XML resource limit exceeded for command {command} ({}): observed {observed}, limit {limit}",
                kind.description()
            ),
            Self::XmlLimitExceeded {
                command,
                kind,
                limit,
                observed: None,
            } => write!(
                f,
                "XML resource limit exceeded for command {command} ({}): limit {limit}",
                kind.description()
            ),
            Self::DeadlineExceeded {
                command,
                events_processed,
            } => write!(
                f,
                "parsing deadline exceeded for command {command} after {events_processed} XML events"
            ),
            Self::ApplicationRejected { command, status } => write!(
                f,
                "Soundpad rejected command {command} with status R-{:03} ({})",
                status.code(),
                status.kind().label()
            ),
        }
    }
}

impl Error for ProtocolError {}
