# Proposed public API

This is a design contract for early implementation. The [API matrix](API_COVERAGE.md) owns methods by wire form. Model shapes remain provisional until [the protocol probes](PROTOCOL.md#open-questions-and-probes) establish values and wire semantics.

## Client and configuration

- Provide a cloneable `Client` with an async `connect` entry point and an immutable configuration with validated limits. Use a small configuration API with defaults. Introduce a builder only if M4 finds validation across options needs one. The application supplies an active Tokio runtime for Windows operations.
- Methods borrow `&self` and return `Result<T, Error>`. Each clone shares the same worker and ordering. Independent client instances have independent connections, and the server can reject a busy endpoint. Queue capacity is exposed through the typed busy error. There is no user-supplied raw command or arbitrary pipe name for the initial SDK.
- Expose an async `shutdown` operation that closes the shared client for all clones and waits for owned work to stop according to the [shutdown contract](CONNECTION_LIFECYCLE.md#shutdown). The last client handle triggers cleanup on drop. Call shutdown before tearing down the application's runtime to observe a cleanup result. Native ownership must still make runtime teardown safe. Connect contacts the pipe, and capability queries are explicit.
- Expose `ping`, product version, RC version, and a typed trial query. A capability snapshot holds evidence and can report an unknown or rejected capability. Distinguish confirmed trial, confirmed paid, and unknown. Any cache is scoped to the connection generation and cleared on reconnect. Avoid inferring feature presence from a product version heuristic.

## Models and intent

| Types | Contract and open points |
| --- | --- |
| `SoundIndex`, `CategoryIndex`, `SoundRow`, `CategoryPosition`, `SoundRange` | Distinguish selectors by command. Check documented origins and range order, then verify remaining boundaries in P10. Values reference mutable list state and should be refreshed after relevant UI, SDK, or external edits. |
| `CategorySelector`, `CategoryParent`, `OutputLines`, `CategoryFields`, `RemovalMode` | Use named choices for per-command sentinels, audio routes, optional payload fields, and list-only versus explicit disk removal. Keep wire flags internal. P10 and P11 determine remaining value combinations and dialog behavior. |
| `Volume`, `MillisecondOffset`, `SeekPosition` | Enforce 0–100 for speaker volume and use a signed, checked wire conversion for relative time. Resolve accepted absolute seek boundaries with P07 and P11 before finalizing the public domain. |
| `PlaybackTime`, `RecordingTime`, `RecordingPeak` | Use `Duration` for verified nonnegative millisecond values. Represent absent readings only after verifying an idle sentinel. Preserve recording peak as an integer in the verified domain until its unit and range are established. |
| `PlayStatus`, `ProductVersion`, `RemoteControlVersion` | Distinguish the four vendor states, product version strings and RC comparison values. Retain unfamiliar values only when their representation can remain bounded and unambiguous. Unknown states never imply playback stopped. |
| `SoundList`, `Sound`, `CategoryTree`, `Category` | Preserve order and mutable indexes. Validate optional fields with P10 evidence and distinguish omitted sound and icon fields from present empty fields. Publish stable timestamp, tag, icon, and path schemas only after verification. |

Callers retain authority over scarce or destructive operations. Make recording, speaker/microphone routing, and disk removal explicit in types and docs. Treat an acknowledgement as the verified application response. Any guarantee about a subsequent observable effect requires P11.

## Compatibility and documentation

Use constructors for validated values and non-exhaustive public enums where future cases are plausible. Avoid exposing parser, Windows, runtime, or dependency types in model and error signatures. Document units, capabilities, errors, state effects, retries, and cancellation for every method. Changes to these contracts and to stable support require a SemVer review. [Rust API Guidelines](https://rust-lang.github.io/api-guidelines/) · [Quality gates](QUALITY_GATES.md)

## M2 visibility boundary

During M2, the crate exposes **no public operations, models, or error types** (`src/error.rs`, `src/model.rs`, and `src/protocol/` are compiled unconditionally in library builds as `pub(crate)`). Even verified domain types (`Volume`, `MillisecondOffset`, `OutputLines`, `CategoryFields`, `RemovalMode`, `PlayStatus`) remain crate-private until client/API milestones wire transport and verify remaining semantics (`OutputLines` empty combination, `CategoryFields` schema, `RemovalMode` dialog timing, `PlayStatus` runtime transitions). Narrow, documented `#[expect(dead_code, reason = ...)]` annotations guard intentionally unconnected M2 internal surfaces without artificial public exports.
