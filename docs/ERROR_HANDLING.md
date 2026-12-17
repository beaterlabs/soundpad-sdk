# Error handling

Proposed error categories are stable enough for callers to branch on without parsing a message. Exact variants and types are finalized after the protocol and transport probes. Include the command identifier and stage where useful. Expose safe OS codes and meaningful source errors.

| Category | Examples | Dispatch certainty |
| --- | --- | --- |
| Input | Invalid index/range, string or path rejected, time out of wire range, oversized encoded request, invalid configuration | Definitely unsent |
| Platform and configuration | Unsupported platform, unavailable runtime for Windows, invalid adapter configuration | Definitely unsent |
| Availability and contention | Absent pipe, busy pipe, access denied, unsupported capability confirmed before issuing a command, queue full, client shut down | Definitely unsent for a request that has not entered dispatch |
| Transport | Open/setup failures, disconnect, incomplete write or read, deadline, cancellation, worker loss | Distinguish failure proven before submission from an operation that may have reached Soundpad |
| Protocol | Response exceeds limit, malformed frame, invalid UTF-8, XML, numeric or enum values, ambiguous status | Request may have executed. Invalidate the connection on incomplete, oversized, or otherwise untrustworthy framing. A complete, reliably delimited payload shape error can keep the connection. |
| Application | Command response contains a recognized Soundpad error status | A server response was observed. Side-effect outcome follows the documented or verified semantics of that status. |

## Delivery and status handling

During async connect, the latest busy open on that generation can establish `PipeBusy` even if its owner has not published the terminal error by the deadline. A subsequent non-busy open clears that evidence. Without a busy observation a timer expiry remains `Timeout`. Local queue invalidation can report `ServerClosed / NotSent` without a peer disconnect.

Before native submission, a preparation failure reports `Io / Write / NotSent` with the OS code. A deadline that cancels the owner stays `Timeout` if the owner proves cancellation before submission within the original delivery grace. After possible submission, retain `MayHaveExecuted`. No automatic replay. Unsupported Windows-1252 text reports `InvalidInput(UnsupportedRepresentation)` at validation with `NotSent` within the input budget.

Use two delivery outcomes on failures without an attributable valid reply, `NotSent` and `MayHaveExecuted`. The worker marks the dispatch boundary before issuing the OS write. A native result proving zero submission can justify `NotSent`. A timeout, cancellation, broken pipe, incomplete write, or malformed reply after dispatch is conservative until the transport can establish stronger evidence. Application errors retain the verified numeric code and a sanitized classification. Unknown codes retain a numeric indication when the envelope is valid and use an unknown application status.

Parse a status only in a command-specific context with verified token boundaries from P07. Inputs such as unexpected numeric tails, invalid UTF-8, or future enum values must have deterministic results. A standalone `R-404` in a text field can be ambiguous. Let the probes define a safe public outcome. App messages, raw responses, paths, and XML snippets remain excluded from default `Debug`, `Display`, error chaining, and event output.

Fallible model constructors report `InvalidInput` at `Validation` with `NotSent` and no command name. Wrapper preflight errors include the static command name. Rejected application status replies expose only the numeric code. A complete but invalid response or an unexpected parsed shape returns a redacted typed error. Recovery still follows the accepted M4 framing and retirement policy. Reconcile `MayHaveExecuted` mutations before explicit reissue. [Lifecycle](CONNECTION_LIFECYCLE.md)

## Recovery and caller action

The worker advances the admission epoch before it publishes a connection-invalidating outcome. Old queued work settles as unsent. A fresh request can reserve in the new epoch while native retirement is pending. It remains subject to capacity, deadlines, shutdown, poison and endpoint availability, and replacement submission remains fenced by native settlement. The caller may issue a new read-only query after availability recovers, or reconcile a possibly executed mutation through read-only queries or UI observation. Queued mutations never cross a broken connection automatically. An unsupported-platform outcome requires a caller fallback. An application rejection prompts the documented corrective action for that code when applicable. [Connection lifecycle](CONNECTION_LIFECYCLE.md) · [Coverage matrix](API_COVERAGE.md)

## M2 portable error implementation

M2 implements the crate-private portable split in `src/error.rs` without external error-macro or parser types:

- `InputError`: `InvalidArgument`, `UnsupportedRepresentation`, `NumericRange`, `RequestTooLarge`, `OutputBufferNotEmpty`, and `BufferReservationFailed`.
- `ProtocolError`: `ResponseTooLarge`, `InvalidEncoding`, `MalformedResponse`, `InvalidStatus`, `AmbiguousResponse`, `UnknownValue`, `InvalidXml`, `XmlLimitExceeded`, `DeadlineExceeded`, and `ApplicationRejected` (with sanitized `ApplicationStatus` preserving the numeric code and `ApplicationStatusKind::Unknown` without unverified HTTP-style classifications).

Both types implement manual `Debug`, `Display`, and `std::error::Error` and store only static `&'static str` identifiers, numeric metadata, and typed reason enums so raw paths, titles, category names, search terms, raw frames, XML snippets, and icon payloads cannot appear in diagnostics.

## File insertion

For a syntactically valid, in-budget path containing non-ASCII characters, the default client returns `InvalidInput(UnsupportedRepresentation)` at `Validation`, with `NotSent` and command `DoAddSound`. No path is included. A request size or lexical error still takes precedence. Preserve actual R-204 responses and wrong-file acknowledgements as separate historical observations. [P03](PROTOCOL.md#p03-file-insertion-policy)

## M3 transport error implementation

M3 extends `src/error.rs` (`#![forbid(unsafe_code)]`) with crate-private redacted transport outcome metadata (`DeliveryCertainty::{NotSent, MayHaveExecuted}`, `TransportStage`, `AvailabilityKind`, `FramingFailureKind`, `FrameDisposition::{CompleteFrame, InvalidateConnection}`, and `TransportError`). Errors expose only numeric Win32 codes (`Option<u32>`), stages, static failure kinds, and certainty without unredacted OS message localization, pipe paths, or wire bytes.

## M4 public error contract

M4 promotes `DeliveryCertainty` (exhaustive binary `{ NotSent, MayHaveExecuted }`) and adds public redacted `Error`, `ErrorKind` (`#[non_exhaustive]`), `ErrorStage` (`#[non_exhaustive]`), `InputFailureKind` (`#[non_exhaustive]`), `FramingKind` (`#[non_exhaustive]`), `ProtocolFailureKind` (`#[non_exhaustive]`), and `ApplicationError` (`code(&self) -> u16`) without exposing internal `InputError`, `ProtocolError`, `TransportError`, `quick_xml`, Win32, or Tokio types:

- **Non-command lifecycle errors:** `ClientConfig` validation (`InvalidConfig`), platform/runtime checks (`UnsupportedPlatform`, `RuntimeUnavailable`), initial `Client::connect` failures, and `Client::shutdown` errors (`CleanupTimedOut`, `WorkerLost`) report `command() == None` and `DeliveryCertainty::NotSent`.
- **Per-command certainty & redaction:** Pre-dispatch queue, invalidation-drain, pre-write peek/cancel failures, and pre-write timeouts report `DeliveryCertainty::NotSent`; post-write I/O, framing loss, worker abort mid-exchange, late timeout, and `CompleteFrame` protocol/application errors report `DeliveryCertainty::MayHaveExecuted`. `Error::source()` always returns `None` and `Debug`/`Display` carry only static command names, kinds, stages, and numeric codes.

## M6 discovery and capability errors

`DiscoveryError` covers platform, input count and resource failures. A report preserves individual source outcomes and candidate validation. `CapabilityRefreshError::Query` preserves the original step error and certainty. `SessionChanged`, `NoEstablishedSession`, `DeadlineElapsed` and `Lifecycle` describe an attempt that published no evidence. A reusable complete-frame protocol or application error can appear as a per-query failure inside a completed report.

`UnsupportedCapability { form, reason }` is a local `CapabilityCheck` result after serialized session selection. `Error::command()` retains the static wire name, and `form` disambiguates overloads. Delivery is `NotSent` with no Win32 or application code. Queue admission and existing terminal arbitration still apply. `Error::endpoint_status()` independently classifies endpoint setup failures. Both new error types have redacted formatting and no underlying error source.
