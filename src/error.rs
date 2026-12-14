//! Crate-private typed validation and protocol errors.
//!
//! All error types in this module are strictly redacted by construction: they carry
//! only static command/parameter identifiers, bounded numeric metadata, and typed
//! failure classifications. User paths, titles, search terms, category names, raw
//! command frames, raw response bytes, XML fragments, and icon payloads are never
//! stored or formatted in `Debug`, `Display`, or `Error::source`.

#![forbid(unsafe_code)]

use core::fmt;
use std::error::Error as StdError;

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
    UnrepresentableText,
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
            Self::UnrepresentableText => "text cannot be encoded in Windows-1252",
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
                "encoded request for command {command} requires at least {encoded_bytes} bytes, exceeding limit of {max_bytes} bytes"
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

impl StdError for InputError {}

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

impl StdError for ProtocolError {}

/// Dispatch and execution certainty for SDK failures without an attributable valid reply.
///
/// # Scope across operations
/// - **Command RPCs** (`Client::ping`, `Client::product_version`, etc.):
///   - [`DeliveryCertainty::NotSent`] guarantees the failure occurred strictly
///     before native pipe write submission (`CreateFileW` / connect / queue /
///     validation / `PreflightPeek` / pre-submit `WriteFile`), so Soundpad
///     could not have received or acted on the command.
///   - [`DeliveryCertainty::MayHaveExecuted`] indicates native write submission
///     was entered or response framing/completion became uncertain. Callers must
///     **never** automatically replay mutating commands in this state without
///     application-level state reconciliation.
/// - **Non-command lifecycle operations** (such as `ClientConfig` builders,
///   `Client::connect`, `Client::connect_with_config`, and `Client::shutdown`):
///   `DeliveryCertainty::NotSent` strictly applies, because no command payload
///   was encoded or transmitted to Soundpad for those configuration, setup,
///   or teardown calls.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DeliveryCertainty {
    /// Failure occurred strictly prior to submitting request bytes to Soundpad.
    NotSent,
    /// Native write submission was entered or reply/worker completion became
    /// uncertain; callers must never automatically replay mutating commands.
    MayHaveExecuted,
}

impl DeliveryCertainty {
    const fn label(self) -> &'static str {
        match self {
            Self::NotSent => "definitely not sent",
            Self::MayHaveExecuted => "may have executed",
        }
    }
}

/// Transport exchange stage where a failure occurred.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum TransportStage {
    #[cfg_attr(
        all(not(windows), not(test)),
        expect(dead_code, reason = "Windows transport stages used on cfg(windows)")
    )]
    Coordination,
    Connect,
    #[cfg_attr(
        all(not(windows), not(test)),
        expect(dead_code, reason = "Windows transport stages used on cfg(windows)")
    )]
    PipeSetup,
    #[cfg_attr(
        all(not(windows), not(test)),
        expect(dead_code, reason = "Windows transport stages used on cfg(windows)")
    )]
    PreflightPeek,
    Write,
    Read,
    #[cfg_attr(
        all(not(windows), not(test)),
        expect(dead_code, reason = "Windows transport stages used on cfg(windows)")
    )]
    Parse,
    #[cfg_attr(
        all(not(windows), not(test)),
        expect(dead_code, reason = "Windows transport stages used on cfg(windows)")
    )]
    Cleanup,
}

impl TransportStage {
    const fn label(self) -> &'static str {
        match self {
            Self::Coordination => "coordination",
            Self::Connect => "connect",
            Self::PipeSetup => "pipe setup",
            Self::PreflightPeek => "preflight peek",
            Self::Write => "write",
            Self::Read => "read",
            Self::Parse => "parse",
            Self::Cleanup => "cleanup",
        }
    }
}

/// Endpoint availability failure classifications.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[cfg_attr(
    all(not(windows), not(test)),
    expect(
        dead_code,
        reason = "Windows availability failures used on cfg(windows)"
    )
)]
pub(crate) enum AvailabilityKind {
    Absent,
    Busy,
    AccessDenied,
    UnsupportedPipeMode,
    ServerClosed,
}

impl AvailabilityKind {
    const fn description(self) -> &'static str {
        match self {
            Self::Absent => "named pipe endpoint is not available",
            Self::Busy => "all named pipe instances are busy",
            Self::AccessDenied => "access denied opening named pipe",
            Self::UnsupportedPipeMode => "named pipe does not operate in message mode",
            Self::ServerClosed => "named pipe closed or disconnected",
        }
    }
}

/// Native ownership, boundary, and framing integrity failure classifications.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum FramingFailureKind {
    #[cfg_attr(
        all(not(windows), not(test)),
        expect(dead_code, reason = "Windows framing failures used on cfg(windows)")
    )]
    UnexpectedUnsolicitedMessage,
    ResponseTooLarge,
    AllocationBudgetExceeded,
    AllocationFailed,
    #[cfg_attr(
        all(not(windows), not(test)),
        expect(dead_code, reason = "Windows framing failures used on cfg(windows)")
    )]
    IncompleteMessage,
    #[cfg_attr(
        all(not(windows), not(test)),
        expect(dead_code, reason = "Windows framing failures used on cfg(windows)")
    )]
    ShortWrite,
    #[cfg_attr(
        all(not(windows), not(test)),
        expect(dead_code, reason = "Windows framing failures used on cfg(windows)")
    )]
    InvalidByteCount,
    #[cfg_attr(
        all(not(windows), not(test)),
        expect(dead_code, reason = "Windows framing failures used on cfg(windows)")
    )]
    OwnerThreadPanicked,
    #[cfg_attr(
        all(not(windows), not(test)),
        expect(dead_code, reason = "Windows framing failures used on cfg(windows)")
    )]
    CompletionUncertain,
    #[cfg_attr(
        all(not(windows), not(test)),
        expect(dead_code, reason = "Windows framing failures used on cfg(windows)")
    )]
    CoordinatorPoisoned,
    #[cfg_attr(
        all(not(windows), not(test)),
        expect(dead_code, reason = "Windows framing failures used on cfg(windows)")
    )]
    PreviousGenerationRetiring,
    #[cfg_attr(
        all(not(windows), not(test)),
        expect(dead_code, reason = "Windows framing failures used on cfg(windows)")
    )]
    ActiveGenerationBusy,
    #[cfg_attr(
        all(not(windows), not(test)),
        expect(dead_code, reason = "Windows framing failures used on cfg(windows)")
    )]
    GenerationExhausted,
    #[cfg_attr(
        all(not(windows), not(test)),
        expect(dead_code, reason = "Windows framing failures used on cfg(windows)")
    )]
    ThreadSpawnFailed,
    #[cfg_attr(
        all(not(windows), not(test)),
        expect(dead_code, reason = "Windows framing failures used on cfg(windows)")
    )]
    HandshakeDisconnected,
    #[cfg_attr(
        all(not(windows), not(test)),
        expect(dead_code, reason = "Windows framing failures used on cfg(windows)")
    )]
    CleanupTimedOut,
    #[cfg_attr(
        all(not(windows), not(test)),
        expect(dead_code, reason = "Windows framing failures used on cfg(windows)")
    )]
    UnexpectedWaitFailure,
}

impl FramingFailureKind {
    const fn description(self) -> &'static str {
        match self {
            Self::UnexpectedUnsolicitedMessage => {
                "unexpected pre-existing data observed on pipe before dispatch"
            }
            Self::ResponseTooLarge => "peer reply exceeds configured response byte budget",
            Self::AllocationBudgetExceeded => {
                "response allocation capacity exceeded configured budget"
            }
            Self::AllocationFailed => "failed to reserve bounded buffer capacity",
            Self::IncompleteMessage => "pipe closed before message completion",
            Self::ShortWrite => "native write transferred fewer bytes than the full request",
            Self::InvalidByteCount => "native API returned invalid byte count exceeding DMA buffer",
            Self::OwnerThreadPanicked => "native I/O owner thread panicked during exchange",
            Self::CompletionUncertain => {
                "terminal native completion could not be established; generation poisoned"
            }
            Self::CoordinatorPoisoned => {
                "transport generation coordinator is poisoned and cannot accept new connections"
            }
            Self::PreviousGenerationRetiring => {
                "previous transport generation is still draining native completion"
            }
            Self::ActiveGenerationBusy => {
                "logical transport connection already has an active generation"
            }
            Self::GenerationExhausted => "transport generation counter exhausted",
            Self::ThreadSpawnFailed => "failed to spawn dedicated native owner thread",
            Self::HandshakeDisconnected => {
                "native owner thread handshake disconnected before startup completion"
            }
            Self::CleanupTimedOut => {
                "caller cleanup wait expired while native retirement continues draining"
            }
            Self::UnexpectedWaitFailure => "native wait primitive failed unexpectedly",
        }
    }
}

/// Connection framing disposition after a protocol-level response failure.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[cfg_attr(
    all(not(windows), not(test)),
    expect(dead_code, reason = "protocol disposition used on cfg(windows)")
)]
pub(crate) enum FrameDisposition {
    /// Peer delivered a complete, reliably delimited message whose payload was
    /// rejected or malformed; no unsolicited bytes were corrupted.
    CompleteFrame,
    /// Framing or pipe stream boundaries can no longer be trusted.
    InvalidateConnection,
}

/// Crate-private redacted transport and exchange errors.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum TransportError {
    InvalidInput(InputError),
    #[cfg_attr(
        all(windows, not(test)),
        expect(dead_code, reason = "constructed by non-Windows stub transport")
    )]
    UnsupportedPlatform {
        stage: TransportStage,
    },
    #[cfg_attr(
        all(not(windows), not(test)),
        expect(dead_code, reason = "constructed by Windows transport backend")
    )]
    Unavailable {
        stage: TransportStage,
        kind: AvailabilityKind,
        win32_code: Option<u32>,
        certainty: DeliveryCertainty,
    },
    DeadlineExceeded {
        stage: TransportStage,
        certainty: DeliveryCertainty,
    },
    #[cfg_attr(
        all(not(windows), not(test)),
        expect(dead_code, reason = "constructed by Windows transport backend")
    )]
    Cancelled {
        stage: TransportStage,
        certainty: DeliveryCertainty,
    },
    #[cfg_attr(
        all(not(windows), not(test)),
        expect(dead_code, reason = "constructed by Windows transport backend")
    )]
    Io {
        stage: TransportStage,
        win32_code: Option<u32>,
        certainty: DeliveryCertainty,
    },
    Framing {
        stage: TransportStage,
        kind: FramingFailureKind,
        win32_code: Option<u32>,
        certainty: DeliveryCertainty,
    },
    #[cfg_attr(
        all(not(windows), not(test)),
        expect(dead_code, reason = "constructed by Windows transport backend")
    )]
    Protocol {
        error: ProtocolError,
        disposition: FrameDisposition,
        certainty: DeliveryCertainty,
    },
}

impl TransportError {
    #[cfg_attr(
        all(not(windows), not(test)),
        expect(
            dead_code,
            reason = "consumed by cfg(windows) engine and portable tests"
        )
    )]
    pub(crate) const fn delivery_certainty(&self) -> DeliveryCertainty {
        match self {
            Self::InvalidInput(_) | Self::UnsupportedPlatform { .. } => DeliveryCertainty::NotSent,
            Self::Unavailable { certainty, .. }
            | Self::DeadlineExceeded { certainty, .. }
            | Self::Cancelled { certainty, .. }
            | Self::Io { certainty, .. }
            | Self::Framing { certainty, .. }
            | Self::Protocol { certainty, .. } => *certainty,
        }
    }

    pub(crate) const fn invalidates_connection(&self) -> bool {
        match self {
            Self::InvalidInput(_) => false,
            Self::UnsupportedPlatform { .. }
            | Self::Unavailable { .. }
            | Self::DeadlineExceeded { .. }
            | Self::Cancelled { .. }
            | Self::Io { .. }
            | Self::Framing { .. } => true,
            Self::Protocol { disposition, .. } => {
                matches!(disposition, FrameDisposition::InvalidateConnection)
            }
        }
    }
}

impl From<InputError> for TransportError {
    fn from(err: InputError) -> Self {
        Self::InvalidInput(err)
    }
}

impl fmt::Debug for TransportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidInput(err) => f.debug_tuple("InvalidInput").field(err).finish(),
            Self::UnsupportedPlatform { stage } => f
                .debug_struct("UnsupportedPlatform")
                .field("stage", stage)
                .finish(),
            Self::Unavailable {
                stage,
                kind,
                win32_code,
                certainty,
            } => f
                .debug_struct("Unavailable")
                .field("stage", stage)
                .field("kind", kind)
                .field("win32_code", win32_code)
                .field("certainty", certainty)
                .finish(),
            Self::DeadlineExceeded { stage, certainty } => f
                .debug_struct("DeadlineExceeded")
                .field("stage", stage)
                .field("certainty", certainty)
                .finish(),
            Self::Cancelled { stage, certainty } => f
                .debug_struct("Cancelled")
                .field("stage", stage)
                .field("certainty", certainty)
                .finish(),
            Self::Io {
                stage,
                win32_code,
                certainty,
            } => f
                .debug_struct("Io")
                .field("stage", stage)
                .field("win32_code", win32_code)
                .field("certainty", certainty)
                .finish(),
            Self::Framing {
                stage,
                kind,
                win32_code,
                certainty,
            } => f
                .debug_struct("Framing")
                .field("stage", stage)
                .field("kind", kind)
                .field("win32_code", win32_code)
                .field("certainty", certainty)
                .finish(),
            Self::Protocol {
                error,
                disposition,
                certainty,
            } => f
                .debug_struct("Protocol")
                .field("error", error)
                .field("disposition", disposition)
                .field("certainty", certainty)
                .finish(),
        }
    }
}

impl fmt::Display for TransportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidInput(err) => write!(f, "{err}"),
            Self::UnsupportedPlatform { stage } => write!(
                f,
                "Windows named-pipe transport is unsupported on this platform (stage: {})",
                stage.label()
            ),
            Self::Unavailable {
                stage,
                kind,
                win32_code: Some(code),
                certainty,
            } => write!(
                f,
                "{} during {} (win32 error {}, {})",
                kind.description(),
                stage.label(),
                code,
                certainty.label()
            ),
            Self::Unavailable {
                stage,
                kind,
                win32_code: None,
                certainty,
            } => write!(
                f,
                "{} during {} ({})",
                kind.description(),
                stage.label(),
                certainty.label()
            ),
            Self::DeadlineExceeded { stage, certainty } => write!(
                f,
                "transport deadline exceeded during {} ({})",
                stage.label(),
                certainty.label()
            ),
            Self::Cancelled { stage, certainty } => write!(
                f,
                "transport operation cancelled during {} ({})",
                stage.label(),
                certainty.label()
            ),
            Self::Io {
                stage,
                win32_code: Some(code),
                certainty,
            } => write!(
                f,
                "transport I/O error during {} (win32 error {}, {})",
                stage.label(),
                code,
                certainty.label()
            ),
            Self::Io {
                stage,
                win32_code: None,
                certainty,
            } => write!(
                f,
                "transport I/O error during {} ({})",
                stage.label(),
                certainty.label()
            ),
            Self::Framing {
                stage,
                kind,
                win32_code: Some(code),
                certainty,
            } => write!(
                f,
                "{} during {} (win32 error {}, {})",
                kind.description(),
                stage.label(),
                code,
                certainty.label()
            ),
            Self::Framing {
                stage,
                kind,
                win32_code: None,
                certainty,
            } => write!(
                f,
                "{} during {} ({})",
                kind.description(),
                stage.label(),
                certainty.label()
            ),
            Self::Protocol {
                error, certainty, ..
            } => {
                write!(f, "{error} ({})", certainty.label())
            }
        }
    }
}

impl StdError for TransportError {
    fn source(&self) -> Option<&(dyn StdError + 'static)> {
        match self {
            Self::InvalidInput(err) => Some(err),
            Self::Protocol { error, .. } => Some(error),
            _ => None,
        }
    }
}

use crate::capabilities::{CommandForm, EndpointStatus, UnsupportedCapability};

/// Lifecycle stage at which a public SDK [`Error`] occurred.
#[non_exhaustive]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ErrorStage {
    /// Failed validating caller-supplied [`ClientConfig`](crate::ClientConfig).
    Configuration,
    /// Failed preflighting or encoding typed command arguments prior to queueing.
    Validation,
    /// Failed verifying platform or active async runtime requirements.
    Platform,
    /// Failed coordinating exclusive native pipe generation ownership.
    Coordination,
    /// Failed opening the local Soundpad named-pipe endpoint.
    Connect,
    /// Failed querying or configuring named-pipe message mode.
    PipeSetup,
    /// Failed reserving capacity, waiting in queue, or timing out prior to dispatch.
    Queue,
    /// Failed during pre-write pipe cleanliness check (`PeekNamedPipe`).
    PreflightPeek,
    /// Proven unsupported after session selection and before native submission.
    CapabilityCheck,
    /// Failed before or during pipe request write submission.
    Write,
    /// Failed while waiting for or reading response frame chunks.
    Read,
    /// Failed validating or decoding a delimited response payload.
    Parse,
    /// Failed draining native cancellation or retiring a pipe generation.
    Cleanup,
    /// Failed executing or awaiting shared client shutdown.
    Shutdown,
}

impl ErrorStage {
    const fn label(self) -> &'static str {
        match self {
            Self::Configuration => "configuration",
            Self::Validation => "validation",
            Self::Platform => "platform",
            Self::Coordination => "coordination",
            Self::Connect => "connect",
            Self::PipeSetup => "pipe setup",
            Self::Queue => "queue",
            Self::PreflightPeek => "preflight peek",
            Self::CapabilityCheck => "capability check",
            Self::Write => "write",
            Self::Read => "read",
            Self::Parse => "parse",
            Self::Cleanup => "cleanup",
            Self::Shutdown => "shutdown",
        }
    }
}

/// Sanitized reason for pre-submission input or configuration validation failures.
#[non_exhaustive]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum InputFailureKind {
    /// A domain invariant failed (empty string, out-of-domain index/range).
    InvalidArgument,
    /// Text or path input violated syntax or encoding policy, including a
    /// non-ASCII audio path under the default client configuration.
    UnsupportedRepresentation,
    /// A numeric parameter fell outside verified wire or configuration bounds.
    NumericRange,
    /// Encoded wire request exceeds the configured request byte cap.
    RequestTooLarge,
    /// Internal encoding buffer capacity reservation failed.
    InternalBuffer,
}

impl InputFailureKind {
    const fn description(self) -> &'static str {
        match self {
            Self::InvalidArgument => "invalid argument invariant",
            Self::UnsupportedRepresentation => "unsupported text or path representation",
            Self::NumericRange => "numeric value outside allowed bounds",
            Self::RequestTooLarge => "encoded request exceeds size limit",
            Self::InternalBuffer => "internal command buffer allocation error",
        }
    }
}

/// Sanitized classification for pipe framing, byte-count, or native owner lifecycle errors.
#[non_exhaustive]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FramingKind {
    /// Pipe already contained unread unsolicited bytes prior to dispatch.
    UnsolicitedData,
    /// Response allocation capacity exceeded configured memory safety budget.
    AllocationBudgetExceeded,
    /// Internal buffer reservation failed without OOM panic.
    AllocationFailed,
    /// Pipe closed before a complete delimited message arrived.
    IncompleteMessage,
    /// Native write wrote fewer bytes than the encoded frame.
    ShortWrite,
    /// Native I/O reported a byte count exceeding the DMA read chunk capacity.
    InvalidByteCount,
    /// Dedicated native pipe owner thread panicked unexpectedly.
    OwnerPanicked,
    /// Terminal native completion could not be verified; generation permanently poisoned.
    CompletionUncertain,
    /// Previous generation was still retiring when replacement deadline expired.
    PreviousGenerationRetiring,
    /// Logical connection already held an active generation slot.
    ActiveGenerationBusy,
    /// Generation counter exhausted cleanly without wrapping.
    GenerationExhausted,
    /// Operating system failed to spawn dedicated native pipe owner thread.
    ThreadSpawnFailed,
    /// Owner thread exited before completing startup handshake.
    HandshakeDisconnected,
    /// Native wait primitive returned an unexpected failure.
    UnexpectedWaitFailure,
}

impl FramingKind {
    const fn description(self) -> &'static str {
        match self {
            Self::UnsolicitedData => "unexpected unread bytes present on pipe before dispatch",
            Self::AllocationBudgetExceeded => {
                "response buffer allocation exceeded configured budget"
            }
            Self::AllocationFailed => "failed to reserve bounded response buffer capacity",
            Self::IncompleteMessage => "pipe closed prior to message completion",
            Self::ShortWrite => "native write transferred fewer bytes than full request",
            Self::InvalidByteCount => "native API returned invalid byte count",
            Self::OwnerPanicked => "native pipe owner thread panicked",
            Self::CompletionUncertain => {
                "terminal native completion uncertain; generation poisoned"
            }
            Self::PreviousGenerationRetiring => {
                "previous pipe generation still draining retirement"
            }
            Self::ActiveGenerationBusy => "pipe generation already active",
            Self::GenerationExhausted => "pipe generation counter exhausted",
            Self::ThreadSpawnFailed => "failed to spawn native pipe owner thread",
            Self::HandshakeDisconnected => "native pipe startup handshake disconnected",
            Self::UnexpectedWaitFailure => "native wait primitive failed unexpectedly",
        }
    }
}

/// Sanitized classification for decoded wire payload or protocol framing errors.
#[non_exhaustive]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ProtocolFailureKind {
    /// Peer reply exceeded configured `max_response_bytes`.
    ResponseTooLarge,
    /// Reply payload is not valid UTF-8.
    InvalidEncoding,
    /// Reply did not conform to expected command response shape.
    MalformedResponse,
    /// Status-position response did not match recognized status token grammar.
    InvalidStatus,
    /// Free-text response collided ambiguously with status token grammar.
    AmbiguousResponse,
    /// Structurally valid value fell outside verified SDK enum/flag domain.
    UnknownValue,
    /// XML payload violated well-formedness, DTD, entity, or schema constraints.
    InvalidXml,
    /// XML payload exceeded structural depth, element, attribute, field, icon, or model cap.
    XmlLimitExceeded,
}

impl ProtocolFailureKind {
    const fn description(self) -> &'static str {
        match self {
            Self::ResponseTooLarge => "peer response exceeded configured maximum response size",
            Self::InvalidEncoding => "response bytes are not valid UTF-8",
            Self::MalformedResponse => "response payload did not match command format",
            Self::InvalidStatus => "invalid response status token",
            Self::AmbiguousResponse => "free-text payload matches status token syntax",
            Self::UnknownValue => "unknown or unverified response value",
            Self::InvalidXml => "invalid or disallowed XML payload",
            Self::XmlLimitExceeded => "XML structural or memory limit exceeded",
        }
    }
}

/// Sanitized Soundpad server application rejection status (for example `R-404`).
///
/// Retains the parsed numeric code without speculative HTTP-style status
/// labels pending upstream probe verification.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct ApplicationError {
    code: u16,
}

impl ApplicationError {
    pub(crate) const fn new(code: u16) -> Self {
        Self { code }
    }

    /// Returns the numeric Soundpad status code returned in `R-<code>`.
    pub const fn code(self) -> u16 {
        self.code
    }
}

impl fmt::Debug for ApplicationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ApplicationError")
            .field("code", &self.code)
            .finish()
    }
}

impl fmt::Display for ApplicationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "R-{:03}", self.code)
    }
}

/// Stable public failure classification for [`Error`].
///
/// Matches the SDK's six error domains (`Input/Config`, `Platform/Runtime`,
/// `Availability/Contention`, `Transport/Lifecycle`, `Protocol`, and
/// `Application`).
#[non_exhaustive]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ErrorKind {
    /// Invalid caller [`ClientConfig`](crate::ClientConfig) limit (`DeliveryCertainty::NotSent`).
    InvalidConfig,
    /// Invalid typed command input or oversized encoded request (`DeliveryCertainty::NotSent`).
    InvalidInput(InputFailureKind),
    /// SDK called on an unsupported non-Windows platform (`DeliveryCertainty::NotSent`).
    UnsupportedPlatform,
    /// Required Tokio runtime context is absent or torn down during startup (`DeliveryCertainty::NotSent`).
    RuntimeUnavailable,
    /// Local Soundpad named-pipe endpoint was not found.
    PipeAbsent,
    /// All local Soundpad pipe instances remained busy past connect deadline.
    PipeBusy,
    /// OS denied access opening the local Soundpad named pipe.
    AccessDenied,
    /// Named pipe was not configured in Windows message mode (`PIPE_TYPE_MESSAGE`).
    UnsupportedPipeMode,
    /// The selected session's refreshed evidence rules out a documented command form.
    UnsupportedCapability {
        /// Static identity of the form that was rejected.
        form: CommandForm,
        /// Documented prerequisite that was not met.
        reason: UnsupportedCapability,
    },
    /// The pipe closed or a queued request lost its session during invalidation.
    ServerClosed,
    /// Bounded client request/reservation queue is full (`DeliveryCertainty::NotSent`, active connection stays healthy).
    QueueFull,
    /// Client has closed via shutdown or final handle drop (`DeliveryCertainty::NotSent`).
    ClientClosed,
    /// Deadline expired during connect, queue wait, exchange, or bounded parsing.
    Timeout,
    /// Operation was cancelled via shutdown or cancellation signal.
    Cancelled,
    /// Underlying operating system pipe I/O failure.
    Io,
    /// Pipe framing integrity or native owner failure.
    Framing(FramingKind),
    /// Async session worker terminated unexpectedly (aborted, panicked, or runtime dropped).
    WorkerLost,
    /// Native generation coordinator entered permanent fail-closed poison after uncertain completion.
    CoordinatorPoisoned,
    /// Bounded shutdown/retirement wait expired; OS owner thread retains storage safely until kernel drain completes.
    CleanupTimedOut,
    /// Delimited response payload validation or decode failure.
    Protocol(ProtocolFailureKind),
    /// Soundpad returned a recognized non-200 application rejection code.
    Application(ApplicationError),
}

impl ErrorKind {
    const fn description(self) -> &'static str {
        match self {
            Self::InvalidConfig => "invalid client configuration",
            Self::InvalidInput(kind) => kind.description(),
            Self::UnsupportedPlatform => {
                "Soundpad Windows named-pipe transport is unsupported on this platform"
            }
            Self::RuntimeUnavailable => "active Tokio runtime unavailable for Soundpad client",
            Self::PipeAbsent => "Soundpad named-pipe endpoint is not available",
            Self::PipeBusy => "all Soundpad named-pipe instances are busy",
            Self::AccessDenied => "access denied opening Soundpad named pipe",
            Self::UnsupportedPipeMode => "named pipe does not operate in message mode",
            Self::UnsupportedCapability { .. } => {
                "selected session does not meet a documented prerequisite"
            }
            Self::ServerClosed => "Soundpad named pipe closed or session invalidated",
            Self::QueueFull => "client request queue capacity is full",
            Self::ClientClosed => "client has shut down or closed",
            Self::Timeout => "operation deadline exceeded",
            Self::Cancelled => "operation cancelled",
            Self::Io => "named-pipe I/O error",
            Self::Framing(kind) => kind.description(),
            Self::WorkerLost => "client session worker terminated unexpectedly",
            Self::CoordinatorPoisoned => "native pipe coordinator is permanently poisoned",
            Self::CleanupTimedOut => {
                "cleanup deadline exceeded while native drain continues safely"
            }
            Self::Protocol(kind) => kind.description(),
            Self::Application(_) => "Soundpad rejected the command",
        }
    }
}

/// Public, strictly redacted SDK error returned by [`Client`](crate::Client)
/// and [`ClientConfig`](crate::ClientConfig).
///
/// Never exposes file paths, sound titles, category names, search terms,
/// named-pipe paths, OS error message localization strings, or raw protocol bytes
/// in `Debug`, `Display`, or error chaining (`Error::source()` is always `None`).
#[derive(Clone, PartialEq, Eq)]
pub struct Error {
    kind: ErrorKind,
    certainty: DeliveryCertainty,
    stage: ErrorStage,
    command: Option<&'static str>,
    win32_code: Option<u32>,
}

impl Error {
    pub(crate) const fn new(
        kind: ErrorKind,
        certainty: DeliveryCertainty,
        stage: ErrorStage,
        command: Option<&'static str>,
        win32_code: Option<u32>,
    ) -> Self {
        Self {
            kind,
            certainty,
            stage,
            command,
            win32_code,
        }
    }

    /// Returns the structured public failure category for branching without string parsing.
    pub const fn kind(&self) -> &ErrorKind {
        &self.kind
    }

    /// Returns whether this failure happened strictly before request submission or
    /// after possible execution. For non-command errors (`command()` is `None`),
    /// always returns [`DeliveryCertainty::NotSent`].
    pub const fn delivery_certainty(&self) -> DeliveryCertainty {
        self.certainty
    }

    /// Returns the lifecycle stage where this failure occurred.
    pub const fn stage(&self) -> ErrorStage {
        self.stage
    }

    /// Returns the static Soundpad command wire name (`"IsAlive"`, `"GetVersion"`, etc.)
    /// when the failure occurred on a command invocation, or `None` for config,
    /// connect, or shutdown operations.
    pub const fn command(&self) -> Option<&'static str> {
        self.command
    }

    /// Classifies endpoint availability evidence from a connect or setup error.
    ///
    /// Returns no observation for errors unrelated to endpoint availability.
    pub const fn endpoint_status(&self) -> Option<EndpointStatus> {
        if !matches!(
            self.stage,
            ErrorStage::Connect | ErrorStage::PipeSetup | ErrorStage::Coordination
        ) {
            return None;
        }
        match self.kind {
            ErrorKind::PipeAbsent => Some(EndpointStatus::Missing),
            ErrorKind::PipeBusy => Some(EndpointStatus::Busy),
            ErrorKind::AccessDenied => Some(EndpointStatus::Denied),
            ErrorKind::UnsupportedPipeMode
            | ErrorKind::ServerClosed
            | ErrorKind::Timeout
            | ErrorKind::Io
            | ErrorKind::Framing(_)
            | ErrorKind::CoordinatorPoisoned
            | ErrorKind::CleanupTimedOut => Some(EndpointStatus::Unavailable),
            _ => None,
        }
    }

    /// Returns the raw numeric Win32 error code when reported by native pipe I/O.
    pub const fn win32_code(&self) -> Option<u32> {
        self.win32_code
    }

    /// Returns the numeric application status code if Soundpad rejected the command.
    pub const fn application_code(&self) -> Option<u16> {
        match self.kind {
            ErrorKind::Application(app) => Some(app.code()),
            _ => None,
        }
    }

    /// Returns `true` iff `self.delivery_certainty() == DeliveryCertainty::NotSent`.
    pub const fn is_definitely_not_sent(&self) -> bool {
        matches!(self.certainty, DeliveryCertainty::NotSent)
    }

    /// Returns `true` iff `self.delivery_certainty() == DeliveryCertainty::MayHaveExecuted`.
    pub const fn may_have_executed(&self) -> bool {
        matches!(self.certainty, DeliveryCertainty::MayHaveExecuted)
    }

    /// Returns `true` for deadline expirations (`ErrorKind::Timeout` or `ErrorKind::CleanupTimedOut`).
    pub const fn is_timeout(&self) -> bool {
        matches!(self.kind, ErrorKind::Timeout | ErrorKind::CleanupTimedOut)
    }

    /// Returns `true` if the operation was cancelled (`ErrorKind::Cancelled`).
    pub const fn is_cancelled(&self) -> bool {
        matches!(self.kind, ErrorKind::Cancelled)
    }

    /// Returns `true` if admission rejected the call due to queue saturation (`ErrorKind::QueueFull`).
    pub const fn is_queue_full(&self) -> bool {
        matches!(self.kind, ErrorKind::QueueFull)
    }

    /// Returns `true` if the client/server channel or worker is closed or poisoned.
    pub const fn is_closed(&self) -> bool {
        matches!(
            self.kind,
            ErrorKind::ClientClosed
                | ErrorKind::ServerClosed
                | ErrorKind::WorkerLost
                | ErrorKind::CoordinatorPoisoned
        )
    }

    pub(crate) fn from_input(
        err: InputError,
        stage: ErrorStage,
        command: Option<&'static str>,
    ) -> Self {
        let (kind, cmd) = match err {
            InputError::InvalidArgument { command, .. } => {
                (InputFailureKind::InvalidArgument, Some(command))
            }
            InputError::UnsupportedRepresentation { command, .. } => {
                (InputFailureKind::UnsupportedRepresentation, Some(command))
            }
            InputError::NumericRange { command, .. } => (InputFailureKind::NumericRange, command),
            InputError::RequestTooLarge { command, .. } => {
                (InputFailureKind::RequestTooLarge, Some(command))
            }
            InputError::OutputBufferNotEmpty { command, .. }
            | InputError::BufferReservationFailed { command, .. } => {
                (InputFailureKind::InternalBuffer, Some(command))
            }
        };
        Self {
            kind: ErrorKind::InvalidInput(kind),
            certainty: DeliveryCertainty::NotSent,
            stage,
            command: command.or(cmd),
            win32_code: None,
        }
    }

    pub(crate) fn from_model_input(err: InputError) -> Self {
        let mut out = Self::from_input(err, ErrorStage::Validation, None);
        out.command = None;
        out
    }

    pub(crate) fn from_config_input(err: InputError) -> Self {
        let mut out = Self::from_input(err, ErrorStage::Configuration, None);
        out.kind = ErrorKind::InvalidConfig;
        out.command = None;
        out
    }

    pub(crate) fn from_transport(err: TransportError, command: Option<&'static str>) -> Self {
        match err {
            TransportError::InvalidInput(input) => {
                Self::from_input(input, ErrorStage::Validation, command)
            }
            TransportError::UnsupportedPlatform { stage } => Self {
                kind: ErrorKind::UnsupportedPlatform,
                certainty: DeliveryCertainty::NotSent,
                stage: map_stage(stage),
                command,
                win32_code: None,
            },
            TransportError::Unavailable {
                stage,
                kind,
                win32_code,
                certainty,
            } => Self {
                kind: match kind {
                    AvailabilityKind::Absent => ErrorKind::PipeAbsent,
                    AvailabilityKind::Busy => ErrorKind::PipeBusy,
                    AvailabilityKind::AccessDenied => ErrorKind::AccessDenied,
                    AvailabilityKind::UnsupportedPipeMode => ErrorKind::UnsupportedPipeMode,
                    AvailabilityKind::ServerClosed => ErrorKind::ServerClosed,
                },
                certainty,
                stage: map_stage(stage),
                command,
                win32_code,
            },
            TransportError::DeadlineExceeded { stage, certainty } => Self {
                kind: ErrorKind::Timeout,
                certainty,
                stage: map_stage(stage),
                command,
                win32_code: None,
            },
            TransportError::Cancelled { stage, certainty } => Self {
                kind: ErrorKind::Cancelled,
                certainty,
                stage: map_stage(stage),
                command,
                win32_code: None,
            },
            TransportError::Io {
                stage,
                win32_code,
                certainty,
            } => Self {
                kind: ErrorKind::Io,
                certainty,
                stage: map_stage(stage),
                command,
                win32_code,
            },
            TransportError::Framing {
                stage,
                kind,
                win32_code,
                certainty,
            } => {
                let mapped_kind = match kind {
                    FramingFailureKind::UnexpectedUnsolicitedMessage => {
                        ErrorKind::Framing(FramingKind::UnsolicitedData)
                    }
                    FramingFailureKind::ResponseTooLarge => {
                        ErrorKind::Protocol(ProtocolFailureKind::ResponseTooLarge)
                    }
                    FramingFailureKind::AllocationBudgetExceeded => {
                        ErrorKind::Framing(FramingKind::AllocationBudgetExceeded)
                    }
                    FramingFailureKind::AllocationFailed => {
                        ErrorKind::Framing(FramingKind::AllocationFailed)
                    }
                    FramingFailureKind::IncompleteMessage => {
                        ErrorKind::Framing(FramingKind::IncompleteMessage)
                    }
                    FramingFailureKind::ShortWrite => ErrorKind::Framing(FramingKind::ShortWrite),
                    FramingFailureKind::InvalidByteCount => {
                        ErrorKind::Framing(FramingKind::InvalidByteCount)
                    }
                    FramingFailureKind::OwnerThreadPanicked => {
                        ErrorKind::Framing(FramingKind::OwnerPanicked)
                    }
                    FramingFailureKind::CompletionUncertain => {
                        ErrorKind::Framing(FramingKind::CompletionUncertain)
                    }
                    FramingFailureKind::CoordinatorPoisoned => ErrorKind::CoordinatorPoisoned,
                    FramingFailureKind::PreviousGenerationRetiring => {
                        ErrorKind::Framing(FramingKind::PreviousGenerationRetiring)
                    }
                    FramingFailureKind::ActiveGenerationBusy => {
                        ErrorKind::Framing(FramingKind::ActiveGenerationBusy)
                    }
                    FramingFailureKind::GenerationExhausted => {
                        ErrorKind::Framing(FramingKind::GenerationExhausted)
                    }
                    FramingFailureKind::ThreadSpawnFailed => {
                        ErrorKind::Framing(FramingKind::ThreadSpawnFailed)
                    }
                    FramingFailureKind::HandshakeDisconnected => {
                        ErrorKind::Framing(FramingKind::HandshakeDisconnected)
                    }
                    FramingFailureKind::CleanupTimedOut => ErrorKind::CleanupTimedOut,
                    FramingFailureKind::UnexpectedWaitFailure => {
                        ErrorKind::Framing(FramingKind::UnexpectedWaitFailure)
                    }
                };
                Self {
                    kind: mapped_kind,
                    certainty,
                    stage: map_stage(stage),
                    command,
                    win32_code,
                }
            }
            TransportError::Protocol {
                error,
                disposition: _,
                certainty,
            } => {
                let (kind, stage) = match error {
                    ProtocolError::ResponseTooLarge { .. } => (
                        ErrorKind::Protocol(ProtocolFailureKind::ResponseTooLarge),
                        ErrorStage::Read,
                    ),
                    ProtocolError::InvalidEncoding { .. } => (
                        ErrorKind::Protocol(ProtocolFailureKind::InvalidEncoding),
                        ErrorStage::Parse,
                    ),
                    ProtocolError::MalformedResponse { .. } => (
                        ErrorKind::Protocol(ProtocolFailureKind::MalformedResponse),
                        ErrorStage::Parse,
                    ),
                    ProtocolError::InvalidStatus { .. } => (
                        ErrorKind::Protocol(ProtocolFailureKind::InvalidStatus),
                        ErrorStage::Parse,
                    ),
                    ProtocolError::AmbiguousResponse { .. } => (
                        ErrorKind::Protocol(ProtocolFailureKind::AmbiguousResponse),
                        ErrorStage::Parse,
                    ),
                    ProtocolError::UnknownValue { .. } => (
                        ErrorKind::Protocol(ProtocolFailureKind::UnknownValue),
                        ErrorStage::Parse,
                    ),
                    ProtocolError::InvalidXml { .. } => (
                        ErrorKind::Protocol(ProtocolFailureKind::InvalidXml),
                        ErrorStage::Parse,
                    ),
                    ProtocolError::XmlLimitExceeded { .. } => (
                        ErrorKind::Protocol(ProtocolFailureKind::XmlLimitExceeded),
                        ErrorStage::Parse,
                    ),
                    ProtocolError::DeadlineExceeded { .. } => {
                        (ErrorKind::Timeout, ErrorStage::Parse)
                    }
                    ProtocolError::ApplicationRejected { status, .. } => (
                        ErrorKind::Application(ApplicationError::new(status.code())),
                        ErrorStage::Parse,
                    ),
                };
                Self {
                    kind,
                    certainty,
                    stage,
                    command,
                    win32_code: None,
                }
            }
        }
    }
}

const fn map_stage(stage: TransportStage) -> ErrorStage {
    match stage {
        TransportStage::Coordination => ErrorStage::Coordination,
        TransportStage::Connect => ErrorStage::Connect,
        TransportStage::PipeSetup => ErrorStage::PipeSetup,
        TransportStage::PreflightPeek => ErrorStage::PreflightPeek,
        TransportStage::Write => ErrorStage::Write,
        TransportStage::Read => ErrorStage::Read,
        TransportStage::Parse => ErrorStage::Parse,
        TransportStage::Cleanup => ErrorStage::Cleanup,
    }
}

impl fmt::Debug for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Error")
            .field("kind", &self.kind)
            .field("certainty", &self.certainty)
            .field("stage", &self.stage)
            .field("command", &self.command)
            .field("win32_code", &self.win32_code)
            .finish()
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(cmd) = self.command {
            write!(f, "command {cmd} failed: ")?;
        }
        match self.kind {
            ErrorKind::Application(app) => write!(f, "Soundpad rejected request with {app}")?,
            other => write!(f, "{}", other.description())?,
        }
        write!(f, " (stage: {}", self.stage.label())?;
        if let Some(code) = self.win32_code {
            write!(f, ", win32 error {code}")?;
        }
        write!(f, ", {})", self.certainty.label())
    }
}

impl StdError for Error {}
