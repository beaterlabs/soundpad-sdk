# ADR 0004 · Asynchronous client ownership, commitment boundary, and runtime teardown

**Status** Accepted for M4 local implementation (independent review recorded). **Date** 2026-12-06.

## Context

M4 introduces the SDK's first public asynchronous API (`Client`, `ClientConfig`, `Error`, `ProductVersion`, `RemoteControlVersion`) atop M2's portable protocol core and M3's dedicated-OS-thread Windows named-pipe transport ([ADR 0003](0003-unsafe-win32-boundary.md)).

Key constraints from [the connection lifecycle contract](../CONNECTION_LIFECYCLE.md) and maintainer review:

1. Callers supply an active Tokio runtime (`rt` + `time`) and hold cloneable `Client` handles sharing one serialized FIFO queue (`32` queued/reserved slots + `1` active exchange) and at most one active or retiring native generation.
2. Tokio executor threads must never block on Win32 pipe handshakes, `Condvar` waits, OS thread joins, or bounded `sync_channel` sends.
3. Queue timeouts, caller abandonments, and explicit `shutdown()` signals must settle independently of blocked active exchanges without per-request background tasks or `tokio::select!` proc-macro dependencies.
4. Destroying the application Tokio runtime, aborting/panicking the worker task (even before its first poll), cancelling `Client::connect()` mid-handshake, or dropping the final external `Client` handle while a `current_thread` runtime sits dormant must safely cancel and retire native resources outside Tokio.

## Decision

1. **Tokio worker task (`tokio::spawn`) without `spawn_blocking` or `macros`:**
   - Each `Client` connection spawns one Tokio worker task wrapped in `WorkerTaskFuture { inner, guard: WorkerGuard }` (`src/client/worker.rs`). Placing `WorkerGuard` on the outer future struct guarantees fail-closed cleanup even if the task is dropped before its first poll.
   - Inside `worker_event_loop`, one single `std::future::poll_fn` multiplexes the active transport future (`Connecting` / `Exchanging` / `Retiring`), `WorkNotify`, `ShutdownWatch`, and a single reusable `tokio::time::sleep_until` armed to the earliest queued/shutdown deadline — enabling independent queued deadline settlement and abandoned-slot payload reclamation while any active exchange stays busy without adding `tokio/macros`.
   - M3's `RetirementCoordinator` (`src/transport/windows/retirement.rs`) adds lock-protected `Waker` registration under `CoordinatorState` (`reserve_generation_async`, `wait_until_retired_async`) so exit notifications can never be lost between state inspection and waiter registration. `AsyncPipeConnection` (`src/transport/windows/engine.rs`) uses non-blocking `try_send` (`sync_channel(2)`) and `tokio::sync::oneshot` rather than `tokio::task::spawn_blocking`, avoiding `Runtime::drop` stalls on kernel drain threads.

2. **External handle lifetime vs worker lifetime (`ExternalGuard`):**
   - Caller `Client` clones hold `Arc<ExternalGuard>`, while workers hold `Arc<ClientShared>` internally. When the last external `Client` drops, `ExternalGuard::drop` initiates shared shutdown synchronously without waiting for future Tokio polls: draining queued callers (`ClientClosed / NotSent`), signalling `GenerationCancelToken::cancel()`, calling `RetirementCoordinator::begin_retire`, and calling `try_send(OwnerCommand::Shutdown)` so even an idle `"sp-pipe-owner"` OS thread exits cleanly on a dormant `current_thread` runtime.

3. **Single `RequestSlot` arbitration, reservation continuity, and deadlines:**
   - Preflight runs zero-allocation before capacity reservation; `QueueReservation` holds global capacity (`reserved_slots + queued.len() <= max_queued_requests`) across generation invalidation until enqueue or drop (no reset, underflow, or old-epoch enqueue).
   - `RequestSlot` serializes terminal settlement (`Reserved -> Enqueued -> ClaimedForDispatch -> NativeSubmissionEntered -> Settled`) under one short mutex so cancellation, timeout, shutdown, and completion can never settle the same request twice.
   - Pre-dispatch or pre-write aborts prove `DeliveryCertainty::NotSent`; single-caller abandonment *after* dispatch lets the active exchange complete within its original deadline and keeps healthy `Ready` connections alive (`CONNECTION_LIFECYCLE.md:25`); post-submit failures and incomplete frames report `MayHaveExecuted`, rotate the generation epoch, drain stale backlog `NotSent`, retire the tainted handle, and never auto-replay.
   - Worker checks `now < deadline` strictly before committing `Ok` to `RequestSlot` without adding channel grace or cleanup delays to success deadlines.

4. **Timer-driver & unsafe-boundary discipline:**
   - `Client::connect*` validates config, platform (`UnsupportedPlatform` on non-Windows), and `Handle::try_current()` (`RuntimeUnavailable / NotSent`) before spawning tasks or native threads. It initializes a Tokio timer first; a custom runtime without `.enable_time()` preserves Tokio's documented panic without `catch_unwind` probing or native owner acquisition. The worker and native owner still require the timer driver for bounded startup and cleanup. The path preserves `#![deny(unsafe_code)]` on `src/lib.rs`, `src/transport/mod.rs`, `windows/mod.rs`, and `windows/tests/mod.rs` while enforcing `#![forbid(unsafe_code)]` on all new `src/client/*` modules (`src/transport/audit.rs`).

5. **Native settlement and shutdown arbitration:** The backend retains authoritative access to `RetirementCoordinator` independently of `TransportSession`. Worker `Disconnected` is not settlement evidence. Shutdown waits through the shared cleanup deadline and publishes success only after the coordinator reports no active or retiring generation and no sticky poison. The coordinator records settlement at its mutex-protected ownership release, so a late worker poll preserves settlement that occurred by the deadline and rejects settlement after it. Response success and shutdown initiation use the shared-state mutex as their arbitration boundary; the winner determines whether the response remains successful or becomes `Cancelled / MayHaveExecuted`.

## Consequences

- `tokio` `1.54.1` (`rt`, `sync`, `time`; dev `rt-multi-thread`, `test-util`) joins `[dependencies]` / `[dev-dependencies]` resolving only `tokio 1.54.1` and `pin-project-lite 0.2.19` cleanly under `deny.toml` and MSRV `1.88.0`.
- `cargo test --locked lifecycle` executes deterministic portable lifecycle suites across Windows, Linux, and macOS alongside Windows fake-pipe native teardown/abort/dormant-drop/startup-destruction tests.
- [ADR 0002](0002-response-framing.md) remains provisional pending full P01–P14 live Soundpad qualification, and M3's `ffi.rs` boundary ([ADR 0003](0003-unsafe-win32-boundary.md)) remains untouched (`0` new unsafe modules).

## M6 established session evidence

Retain M4 native commitment and M5 admission fencing. Publish the distinct established token only when a usable handshake wins shared lifecycle arbitration. Revoke it in the invalidation transition before caller wake. Preserve shared-state then slot lock order, active ownership during terminal delivery, one-at-a-time stale queue drain and runtime-independent settlement.

Explicit refresh uses the typed FIFO and shares one deadline across up to three exchanges. A queued pin cannot connect. A matching committed reusable-frame classification permits partial observations. Publication rechecks the target and merges atomically. Sticky conflicts belong to the session. Authoritative enforcement uses the selected session at handoff to the original transport. [Lifecycle](../CONNECTION_LIFECYCLE.md#m6-established-sessions-and-refresh)
