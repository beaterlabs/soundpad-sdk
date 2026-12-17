# Public API

M5 locally implements 58 documented argument forms on one `Client`. The [API matrix](API_COVERAGE.md#wire-forms) lists the Rust methods, input and reply types, minimum RC versions, edition notes, and RC/U/W/I traceability. Structured response shapes are provisional until the relevant [protocol probes](PROTOCOL.md#open-questions-and-probes) establish the live contract.

## Client and configuration

- `Client` is cloneable, with async `connect` and `connect_with_config` entry points and a validated configuration. The application supplies an active Tokio runtime with a timer driver for Windows operations.
- Methods borrow `&self` and return `Result<T, Error>`. Each clone shares the same worker and ordering. Independent client instances have independent connections, and the server can reject a busy endpoint. Queue capacity is exposed through the typed busy error. There is no user-supplied raw command or arbitrary pipe name for the initial SDK.
- Expose an async `shutdown` operation that closes the shared client for all clones and waits for owned work to stop according to the [shutdown contract](CONNECTION_LIFECYCLE.md#shutdown). The last client handle triggers cleanup on drop. Call shutdown before tearing down the application's runtime to observe a cleanup result. Native ownership must still make runtime teardown safe. Connect contacts the pipe, and capability queries are explicit.
- `ping`, `product_version`, `remote_control_version`, and `is_trial` retain their M4 contracts. Ordinary queries issue only their own request and leave the M6 capability cache unchanged. A failed trial query leaves the attempt's edition unverified.

## Search terms and category names

The default is UTF-8. `ClientConfig::with_verified_windows_1252_text()` selects strict Windows-1252 for `search` and `add_category` only. `uses_windows_1252_text()` reports that choice. All clones and later connections share it. Use it only with independent evidence for each operation and every reachable peer. Neither locale nor a successful response establishes the encoding. Incorrect selection can corrupt stored names or search results. Verify actual effects. [Evidence and limits](PROTOCOL.md#p03-file-insertion-policy)

The encoder rejects unrepresentable text, including decomposed sequences with unmappable combining marks, before reservation. It makes no substitutions, normalization, fallback or second attempt. The wire byte cap still applies. Replies always require strict UTF-8. The setting supplies no evidence for enabling Unicode file paths.

## Audio paths

All three insertion methods reject device aliases in any path component before queue admission. This includes a stem followed by spaces before an extension, such as `NUL .wav`, and the [additional aliases excluded by discovery](PROTOCOL.md#p03-file-insertion-policy). Valid names such as `NUL mix.wav` retain their exact spelling. A lexical check cannot establish which file a peer opens.

`add_sound`, `insert_sound` and `insert_sound_in_category` require an ASCII path by default, including directory names. Existing callers supplying other paths now get a [local validation error](ERROR_HANDLING.md#file-insertion). This limits the [risk of adding a different file](M8_LIVE.md#wrong-file-insertion). No file checks or extra requests occur.

`ClientConfig::with_verified_utf8_audio_paths()` returns a configuration allowing non-ASCII paths. Use it only if the caller has independently verified UTF-8 request handling for every peer the client may encounter. The setting applies to all clones and survives session replacement. Leave the default in place when that guarantee is unavailable. `allows_non_ascii_audio_paths()` reports the caller's choice. No client capability, edition or response proves request encoding. All other validation and trial checks remain in effect.

## Models and intent

| Types | Contract and open points |
| --- | --- |
| `SoundIndex`, `CategoryPosition` | `try_new(i32) -> Result<Self, Error>` and `get() -> i32`. Values start at one under the current policy. |
| `CategoryIndex`, `SoundRow` | `try_new(i32) -> Result<Self, Error>` and `get() -> i32`. Values start at zero under the current policy. |
| `SoundRange` | `try_new(from: SoundIndex, through: SoundIndex) -> Result<Self, Error>` with `from()` and `through()`. Both endpoints are included and a singleton is valid. |
| `CategorySelector`, `CategoryParent` | `Index(CategoryIndex)` or command-specific `Current` and `Root` respectively. `as_index() -> Option<CategoryIndex>` exposes an explicit index. |
| `OutputLines` | `SPEAKERS`, `MICROPHONE` and `BOTH` plus `try_new(speakers: bool, microphone: bool) -> Result<Self, Error>` and Boolean accessors `speakers()` and `microphone()`. Rejecting both flags false is an SDK policy. Live behavior of empty routing remains unverified. |
| `CategoryFields` | `new(with_sounds: bool, with_icons: bool) -> Self`, accessors `with_sounds()` and `with_icons()`, and the constants `METADATA_ONLY`, `WITH_SOUNDS`, `WITH_ICONS` and `WITH_SOUNDS_AND_ICONS`. |
| `RemovalMode` | `ListOnly` and `ListAndDiskWithConfirmation`. Disk removal is an explicit choice. |
| `Volume` | `try_new(u8) -> Result<Self, Error>`, `get() -> u8`, `TryFrom<u8>` and `TryFrom<i32>`, and `From<Volume> for u8`. Accepts 0 through 100. |
| `MillisecondOffset` | `from_millis(i32) -> Self`, `try_forward(u32)` and `try_backward(u32)` returning `Result<Self, Error>`, and `as_millis() -> i32`. Supports the full signed wire range. |
| `SeekPosition` | `try_from_millis(i32) -> Result<Self, Error>` and `as_millis() -> i32`. Accepts zero through `i32::MAX` under the provisional absolute seek policy. |
| `PlaybackTime`, `RecordingTime` | Parsed nonnegative milliseconds. Each exposes `as_duration() -> Duration` and converts into `Duration` via `From`. Negative readings return a typed error until idle sentinel semantics are verified. |
| `RecordingPeak`, `PlayStatus` | `RecordingPeak::raw() -> i64` has unspecified units. `PlayStatus` supports `Stopped`, `Playing`, `Paused` and `Seeking`. Unknown states return a typed error. |
| `ProductVersion`, `RemoteControlVersion` | `ProductVersion::as_str() -> &str` is the reported product version. `RemoteControlVersion::new(u16, u16, u16)` constructs a comparable protocol version with `major()`, `minor()` and `patch()` accessors. |

Indexes and positions refer to mutable UI or library state. Refresh selectors after relevant changes. P10 still covers index origins, insertion endpoints and stale selectors. P07 and P11 cover idle values and seek behavior. All fallible scalar constructors return redacted `InvalidInput` errors at `Validation` with `NotSent` and no command name.

## Structured results

| Type | Accessors |
| --- | --- |
| `SoundList` | `sounds(&self) -> &[Sound]` in reply order. A recognized empty top-level list returns an empty slice. |
| `Sound` | `index(&self) -> SoundIndex`, `play_count(&self) -> Option<u64>`, and optional `&str` accessors `url_text`, `artist`, `title`, `duration_text`, `added_on_text`, `color_text`, `tag_text` and `last_played_on_text`. |
| `CategoryTree` | `categories(&self) -> impl ExactSizeIterator<Item = CategoryView<'_>> + '_` in reply order. |
| `Category` | `as_view(&self) -> CategoryView<'_>`. |
| `CategoryView<'a>` | `index() -> CategoryIndex`, `name() -> Option<&'a str>`, `category_type_raw() -> Option<i32>`, `hidden() -> Option<bool>`, `sounds() -> CategoryField<'a, [Sound]>`, `icon_text() -> CategoryField<'a, str>`, and `subcategories() -> impl ExactSizeIterator<Item = CategoryView<'a>> + 'a`. |
| `CategoryField<'a, T>` | `was_requested(&self) -> bool` exposes caller intent. `present(&self) -> Option<&'a T>` exposes only values established by the parsed reply. |

Absent text and explicit empty text remain distinct. Category descendants inherit the original request flags. Unexpectedly supplied icons and sounds remain observable. With the current fixture-derived grammar, a category with no direct `Sound` children has `present() == None` even if sounds were requested. The grammar has no verified empty category-sound collection marker. An explicit empty icon attribute gives `Some("")`. URL, timestamp, duration, color, tag, category type and icon contents retain their opaque meanings. P10 still covers field and wrapper shapes, optional field combinations and any established explicit empty collection shape.

Structured models redact payloads in `Debug`. Their accessors intentionally expose the returned data. Owning types support `Clone` and `Eq`. Cloning those types deep-copies their allocated data outside the SDK's per-exchange budget. Borrowed views and fields are `Copy + Clone` and allocate nothing. Field accessors and iterators borrow the parser's original storage.

## Mutation and edition behavior

Ordinary dispatched commands use one shared worker and a single deadline for one exchange. Local rejection sends nothing. A capability refresh can send up to three queries under its shared deadline. A mutation acknowledgement establishes a recognized successful server response. Modal dialog completion and playback, capture, UI or filesystem effects require independent observation. After a failure with `MayHaveExecuted`, reconcile the outcome before explicitly reissuing. The SDK automatically replays no commands. Running action or effect validation is tracked in P11. [Connection lifecycle](CONNECTION_LIFECYCLE.md) · [Error handling](ERROR_HANDLING.md)

Leppsoft documents that the trial edition rejects all `DoAddSound` forms and `DoRemoveSelectedEntries`. P12 will verify edition- and build-specific outcomes, including relevant play limits. The SDK preserves server rejection codes and performs no edition override. [Vendor Remote Control manual](https://www.leppsoft.com/soundpad/help/manual/tutorial/rc/)

## Accepted M4 runtime contract

Worker guards perform fail-closed cleanup when a Tokio task is dropped or unwinds. A process abort does not run those destructors, including when a worker panics in a `panic = "abort"` build.

M4 established the public client, configuration and typed errors. M5 extends the same client. Protocol, transport and Tokio/Win32 implementation types remain private.

The following export and method lists are the accepted M4 subset. The [current command inventory](API_COVERAGE.md#wire-forms) covers all 58 forms, and [models](#models-and-intent) and [structured results](#structured-results) cover the additional M5 types.

- **M4 exports** include `Client`, `ClientConfig`, `Error`, `ErrorKind` (`#[non_exhaustive]`), `ErrorStage` (`#[non_exhaustive]`), `DeliveryCertainty::{NotSent, MayHaveExecuted}`, `FramingKind` (`#[non_exhaustive]`), `InputFailureKind` (`#[non_exhaustive]`), `ProtocolFailureKind` (`#[non_exhaustive]`), `ApplicationError`, `ProductVersion`, and `RemoteControlVersion`.
- **M4 client methods** include `connect()`, `connect_with_config(ClientConfig)`, `shutdown()`, `ping()` (`RC-41`), `product_version()` (`RC-29`), `remote_control_version()` (`RC-30`), and `is_trial()` (`RC-58`, RC `1.1.2+`). A failed trial query establishes no entitlement.
- **Runtime & timer-driver prerequisite:** On Windows, `Client::connect` / `Client::connect_with_config` requires an active Tokio runtime (`Handle::try_current()`) with its timer driver enabled (`#[tokio::main]` or `Builder::enable_time()`). Missing active runtime fails fast with `ErrorKind::RuntimeUnavailable` (`DeliveryCertainty::NotSent`, zero panic). Startup initializes a Tokio timer before spawning the worker or acquiring native owner resources. If a custom runtime omits `.enable_time()`, Tokio's documented timer-construction panic is preserved (including under `panic = "abort"`). Async progress requires the owning runtime to continue being driven; call `Client::shutdown` before runtime teardown to observe cleanup settlement cleanly. Non-Windows builds return `ErrorKind::UnsupportedPlatform` (`NotSent`). [ADR 0004](adr/0004-async-client-ownership-and-commitment.md)

## M6 discovery and capabilities

- `discover_installations(&[ExplicitInstallation<'_>]) -> Result<DiscoveryReport, DiscoveryError>` borrows explicit paths and returns owned candidate and source observations. Absence, staleness, access limits, malformed data, and disagreement are distinguishable. Discovery blocks on the caller's thread and has no runtime dependency, cancellation or OS-call deadline. Linux and macOS return `UnsupportedPlatform` before inspecting inputs.
- `Client::endpoint_status()` reports pipe evidence independently of installation and process data. `Error::endpoint_status()` classifies related open, setup and coordinator errors. `Opened` means a handshake succeeded and `Reachable` means a successful typed exchange committed. `ProcessStatus` stays `Unverified` in M6.
- `Client::capability_snapshot()` returns `Option<Arc<CapabilitySnapshot>>`. A new session starts with unknown fields. `is_current_capability_snapshot` checks the exact publication on the same client. Old objects are historical evidence. Snapshot access performs zero I/O.
- `Client::refresh_capabilities()` explicitly reads RC version, product version and trial state in that order on the established pipe. It skips trial after observing RC below 1.1.2 and tries the query after a reusable RC error. A failed trial response contributes unknown. A successful false contributes `NonTrial` with no entitlement conclusion. An independent success on the same session can remain in the merged snapshot. The report includes each query's status. Dropping before publication contributes no evidence. A stale session, shutdown, or terminal error can abort the attempt. An aggregate error does not describe delivery for earlier queries.
- `CapabilitySnapshot::evaluate(CommandForm)` applies documented prerequisites. RC-31, RC-32, RC-33 and RC-46 also require edition evidence. Dynamic trial usage ceilings remain server-managed. The worker enforces proven unsupported findings for the selected session. Unknown or conflicting relevant evidence permits ordinary dispatch. Explicit RC-29, RC-30 and RC-58 queries are exempt even when their advisory result shows an unmet prerequisite.
- The additive API preserves both existing version types and all 58 method signatures. Downlevel or trial-restricted calls can receive `UnsupportedCapability` with delivery `NotSent` after explicit refresh. Default diagnostics omit candidate paths and product-version payloads.

See [platform behavior](PLATFORM_SUPPORT.md#installation-discovery-and-paths), [lifecycle and lock order](CONNECTION_LIFECYCLE.md#m6-established-sessions-and-refresh), and the [form rules](API_COVERAGE.md#m6-capability-policy).
