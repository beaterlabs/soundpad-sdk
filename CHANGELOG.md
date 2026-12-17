# Changelog

## Unreleased

- Preserve busy-pipe evidence at async deadline expiry, report timeout when the deadline causes pre-write cancellation, and report failed write preparation as definitely unsent. Isolate a panicking receiver wake during interruption so other requests still settle.
- Redact product versions in `Debug`. Explicit display and text access still reveal peer text. Restrict attribute entities to XML even if another dependency enables HTML entities.
- Add `ClientConfig::with_verified_windows_1252_text()` for independently verified search and category-name decoders. Reject unrepresentable input locally. File paths, default UTF-8 encoding and reply decoding are unchanged.

- Reject malformed XML replies containing adjacent attributes, literal `<` in attribute values or character references outside the root. Valid Unicode metadata and escaped characters remain supported.

- **Behavior change** for `add_sound`, `insert_sound` and `insert_sound_in_category`. Reject non-ASCII paths by default before sending. A Steam paid 4.0.35 installation acknowledged one insertion but listed a different file. Callers who have independently verified UTF-8 request handling for every possible peer can explicitly use `ClientConfig::with_verified_utf8_audio_paths()`. The wire encoding and reply decoding are unchanged.

- Add synchronous Windows explicit-path installation discovery, with advisory metadata, redacted provenance and a portable unsupported-platform error. The four fixture-backed association slots remain unqualified pending P14.
- Add immutable capability snapshots for established pipe sessions. Explicit refresh shares a deadline across its typed queries. Proven unsupported ordinary forms can return a typed, definitely-unsent error. All 58 command signatures and the three evidence queries remain available.

- Expose all 58 documented command forms through typed asynchronous methods on the shared `Client`. Add validated selectors, explicit routing and removal types, scalar responses, provisional sound and category views, and W-01 through W-58 scripted qualification. Structured models separate requested fields from response presence and redact payloads in `Debug`. Full Soundpad release qualification remains open.

- Establish the unpublished `soundpad-sdk` 0.1.0 library package under the MIT license.
- Pin Rust 1.100.1 for development and declare Rust 1.88.0 as the minimum supported release.
- Configure native CI for Windows, macOS, and Linux plus locked dependency checks with cargo-deny 0.22.3.
- Implement the crate-private (`pub(crate)`) M2 portable protocol layer: typed commands and descriptors for all 58 wire forms (`53` unique names), validated models, non-allocating preflight checks, bounded command serialization, command-specific response parsing, bounded `quick-xml` (`0.42.0`) parsing with aggregate memory and cooperative deadline checks, redacted errors, and unit/property (`proptest` `1.12.0`) suites.
- Implement the crate-private (`pub(crate)`) M3 Windows overlapped named-pipe transport layer behind `cfg(windows)` (`windows-sys` `0.101.0` / `windows-link` `0.101.0`), portable `UnsupportedPlatform` stub, `RetirementCoordinator`, bounded allocation checks, redacted `TransportError` / `DeliveryCertainty` reporting, `policy_audit`, and deterministic fake-pipe qualification suites (`cargo test --locked transport`), documented under ADRs `0002` and `0003`.
- Implement the public M4 typed asynchronous `Client` (`Clone + Send + Sync + Debug`), validated `ClientConfig`, redacted `Error` / `ErrorKind` / `ErrorStage` / `DeliveryCertainty::{NotSent, MayHaveExecuted}`, promoted `ProductVersion` / `RemoteControlVersion`, single-worker multiplexed `poll_fn` session loop (`tokio` `1.54.1` with minimal `rt`, `sync`, `time`), independent queued deadline scheduler, atomic `RequestSlot` arbitration, zero-lost-wakeup `RetirementCoordinator` async waiters, non-blocking final handle drop cleanup, starter queries (`ping`, `product_version`, `remote_control_version`, `is_trial`, `shutdown`), and `cargo test --locked lifecycle` portable + Windows teardown suites ([ADR 0004](docs/adr/0004-async-client-ownership-and-commitment.md)).
