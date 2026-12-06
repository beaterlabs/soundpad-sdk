# SDK architecture

The SDK is a single Rust library with an async typed client and one private Windows transport implementation. Applications own the async runtime, application UI, and policy for responding to Soundpad availability. See the [public API](PUBLIC_API.md) and [platform policy](PLATFORM_SUPPORT.md).

## Responsibilities and dependency direction

| Area | Responsibilities and dependencies |
| --- | --- |
| Public client and configuration | Preflight typed input without allocating, reserve bounded session capacity, then encode and submit the owned request. Receive the command-specific bounded model or error from the session. Depends on protocol, session, models, and errors. |
| Session worker | Own the transport, queue, deadlines, and per-connection state. Read/write one exchange at a time, apply shutdown, and report delivery certainty. Uses the protocol response parser and the private transport boundary. |
| Protocol | Encode commands and verify command-specific reply shapes. Parse bytes into models using checked conversion and bounded XML parsing. Depends only on portable models, errors, and the selected XML reader. |
| Models and errors | Represent Soundpad data and caller-visible outcomes without taking a dependency on an async runtime or Windows types. |
| Platform transport | Open and configure the fixed local pipe, preserve message boundaries, report bytes plus completion, and own OS resources. Windows-specific dependencies and unsafe operations live here. Test-only fakes supply scripted I/O outcomes and phase barriers. |
| Windows discovery | Inspect installed candidates and their provenance. Report evidence independently of pipe availability. Capability checks belong to the client and use the documented queries. |

Keep the seam at the level needed for the worker to exercise transport outcomes in tests. An internal trait is warranted only if the Windows backend and mock need the same interface. No public transport plugin API is required. Keep connection policy in the session worker and handle/wait mechanics in the platform backend. [Connection ownership ADR](adr/0001-connection-ownership.md) · [Framing ADR](adr/0002-response-framing.md)

## Protocol and model boundaries

- Check typed input and calculate the bounded encoded length before taking a queue permit. Encode into an owned buffer only after capacity is reserved. A command descriptor supplies reply shape and side-effect classification to the worker. Reuse descriptors with matrix-form tests to keep casing, arity, and types consistent.
- Collect a complete bounded frame, decode UTF-8 once the probe confirms it, and parse based on the command's expected response. Never guess a reply boundary from successful XML parsing. Keep transport metadata separate from application status and typed values.
- Use an event reader for XML so the SDK can enforce depth, counts, attributes, and field length before inserting into the model. Initial probe budgets are depth 64, 100,000 elements, 32 attributes per element, and 64 KiB per text/attribute value. The encoded icon field alone has a 2 MiB field cap. Apply the total response budget to every frame. Reject DTDs, external references and structural corruption. Interpret verified schema extensions explicitly and retain exact string metadata where normalization would alter meaning. Re-evaluate defaults with P04/P10 before publishing.
- Retain icon payloads as bounded encoded data with no image decoding in the SDK. Keep filenames, tags, or titles out of default diagnostics. Test empty, singleton, and nested fixtures, plus cap boundaries and delayed Windows completions.

## Decision status

Connection ownership and conservative dispatch/replay policy are design decisions. Message-mode interoperability, strict encoding, text and status disambiguation, and stable model field sets depend on [Windows probes](PROTOCOL.md#open-questions-and-probes). Provisional queue and I/O defaults are described in [budgets](CONNECTION_LIFECYCLE.md#budgets).

## M2 portable protocol layout

M2 implements the crate-private (`pub(crate)`) protocol foundation in `src/error.rs`, `src/model.rs`, and `src/protocol/`:

- `protocol::command`: 58 typed `Command<'a>` variants, `CommandId`, `COMMAND_DESCRIPTORS`, and per-form `ResponseShape` / `SideEffect` metadata.
- `protocol::limits`: `ProtocolLimits` enforcing provisional caps (`64 KiB` request, `16 MiB` response, depth `64`, `100,000` elements, `32` attributes/element, `64 KiB` field, `2 MiB` encoded `icon`, `32 MiB` aggregate model budget).
- `protocol::validate` and `protocol::encode`: shared traversal (`visit_command`) guaranteeing zero divergence between zero-allocation `preflight_encoded_len` and `encode_command` / `encode_command_into`.
- `protocol::response` and `protocol::xml`: command-specific response parsing and `quick-xml` streaming parsing with `MemoryBudget` (separating borrowed raw frame bytes, bounded parser stack, and accounted model/string/icon allocations without claiming OS RSS guarantees) and cooperative `ParseControl` deadline checks (non-real-time bounded work checks without Tokio).

## M3 Windows transport layout

M3 adds the crate-private (`pub(crate)`) synchronous transport layer in `src/transport/` (compiling `src/transport/stub.rs` on Linux/macOS without `windows-sys` and compiling `src/transport/windows/` exclusively under `cfg(windows)`):

- `transport::policy`: portable `TransportConfig`, `SecurityQosMode`, monotonic `checked_deadline` / `deadline_to_win32_ms` clamping (`1..=u32::MAX - 1`), and `ResponseAccumulator` enforcing logical payload budgets and explicit allocator capacity limits (`try_reserve_exact` relative to `len()`).
- `transport::windows::retirement`: `#![forbid(unsafe_code)]` atomic `RetirementCoordinator` and generation-scoped `GenerationCancelToken` ensuring at most one active or retiring native generation and sticky fail-closed poison handling.
- `transport::windows::engine` & `ffi`: `#![forbid(unsafe_code)]` exchange state machine running on one dedicated OS owner thread over the audited `windows/ffi.rs` Win32 overlapped pipe/event/handle boundary ([ADR 0003](adr/0003-unsafe-win32-boundary.md)), extended in M4 with non-blocking `tokio::sync::oneshot` / `try_send` (`AsyncPipeConnection`, `ActivePipeControl`) and `RetirementCoordinator` lock-protected `Waker` waiters.

## M4 client & async lifecycle layout

M4 exports the first public SDK surface strictly through `src/lib.rs` (keeping `protocol`, `transport`, and `client` internals crate-private under `#![deny(unsafe_code)]` on `src/lib.rs`, `src/transport/mod.rs`, `windows/mod.rs`, `windows/tests/mod.rs` and `#![forbid(unsafe_code)]` on all new safe `src/client/*` modules per [ADR 0004](adr/0004-async-client-ownership-and-commitment.md)):

- `client::config`: immutable validated `ClientConfig` (`1ns..=86_400s` timeouts, `1..=256` queue capacity defaulting to `32`, `1..=16 MiB` response ceiling defaulting to `16 MiB`).
- `client::state`: `ExternalGuard` handle separation (triggering non-blocking native shutdown on final user clone drop even when a `current_thread` runtime sits dormant), `ClientShared` FIFO `VecDeque` + `QueueReservation` continuous global capacity tracking across epochs, `RequestSlot` single terminal-result arbiter, and `O(1)` shutdown control signaling.
- `client::worker`: `WorkerTaskFuture` (`WorkerGuard` held directly on outer spawned future for pre-first-poll safety) and single `std::future::poll_fn` multiplexed worker loop executing at most `1` active transport operation while independently expiring/sweeping queued requests without `tokio/macros` or `spawn_blocking`.
- `client::mod`: typed async `Client` (`Clone + Send + Sync + Debug` redacted) exposing eager `connect`/`connect_with_config`, `ping` (`RC-41`), `product_version` (`RC-29`), `remote_control_version` (`RC-30`), `is_trial` (`RC-58`, RC `1.1.2+`), and idempotent `shutdown`.

## M5 typed wrappers and model ownership

The playback, library, categories, recording, selection, volume, and status modules add inherent methods to `Client`. They reuse preflight, reservation, encoding, dispatch and terminal-result commitment through `Client::execute`. Mutations share acknowledgement conversion. Category wrappers attach two intent flags by value. The parser moves each response model into the worker reply, and the wrapper moves the owned result to the caller.

Count request reservations and encoded requests under the existing queue policy. The borrowed async input remains borrowed until its future completes or is dropped. Encoding creates the worker's owned payload after admission. Native DMA storage and the bounded wire frame have separate limits from the 32 MiB XML budget. The parser charges admitted vector capacities at their actual element size, including `Sound` and `CategoryNode`, along with owned field storage and modeled parser storage. Cooperative deadline checks continue throughout parsing. Caller-retained results and explicit deep clones live outside the exchange budget. [Lifecycle budgets](CONNECTION_LIFECYCLE.md#budgets) · [Structured results](PUBLIC_API.md#structured-results)

## M6 discovery and capabilities

`discovery` owns synchronous bounded scanning, with Windows registry and metadata calls in a separate private adapter. The caller owns blocking work. `capabilities` holds portable model and descriptor policy. The serialized `client` worker owns the established session token and performs capability arbitration. The public snapshot is immutable advisory evidence. The existing FIFO, codecs, named-pipe engine and native owner retain their responsibilities. [Platform](PLATFORM_SUPPORT.md#installation-discovery-and-paths) · [Lifecycle](CONNECTION_LIFECYCLE.md#m6-established-sessions-and-refresh)
