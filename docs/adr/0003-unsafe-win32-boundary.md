# ADR 0003 · Narrowly audited Windows unsafe FFI boundary and native ownership

**Status** Accepted for M3 local transport implementation (independent review recorded). **Date** 2026-12-05.

## Context

`soundpad-sdk` 0.1.0 is structured as a single unpublished Rust library crate targeting edition 2024 with MSRV 1.88.0 (`pub(crate)` internal layers in M2/M3). M3 framing requirements under [ADR 0002](0002-response-framing.md) cannot be met cleanly with byte-oriented wrappers such as `tokio::net::windows::named_pipe`, which collapse Win32 `ERROR_MORE_DATA` message framing into byte read lengths and tie I/O completion to caller runtime lifetimes. Direct Win32 overlapped named-pipe calls (`CreateFileW`, `ReadFile`, `WriteFile`, `CancelIoEx`, `GetOverlappedResult`, `PeekNamedPipe`, `WaitForMultipleObjects`) require `unsafe` FFI bindings.

At M1–M2, `src/lib.rs` enforced `#![forbid(unsafe_code)]`. Rust does not permit descendant modules to relax `#![forbid(unsafe_code)]`, so placing FFI code inside the single crate requires shifting the root and intermediate aggregator modules from `forbid` to `deny` while preserving `forbid(unsafe_code)` on portable and safe state-machine sibling modules, or splitting a separate FFI crate.

## Decision

Retain the single-crate package (`Option U2`) with a compiler-enforced lint hierarchy and strict ownership invariants:

1. **Lint hierarchy:**
   - Crate root [`src/lib.rs`](../../src/lib.rs) and intermediate aggregator modules (`src/transport/mod.rs`, `src/transport/windows/mod.rs`, `src/transport/windows/tests/mod.rs`) declare `#![deny(unsafe_code)]` with zero `unsafe` blocks or relaxations.
   - All portable modules and safe sibling native logic (`src/error.rs`, `src/model.rs`, `src/protocol/mod.rs`, `src/transport/policy.rs`, `src/transport/audit.rs`, `src/transport/stub.rs`, `src/transport/windows/engine.rs`, `src/transport/windows/retirement.rs`, `policy_audit.rs`, `fake_server.rs`, `pipe_exchange.rs`, `probes.rs`) declare `#![forbid(unsafe_code)]`.
   - Only `src/transport/windows/ffi.rs` (production) and `src/transport/windows/tests/ffi.rs` (fake-server, handle count, and subprocess-isolated impersonation test helpers) may declare `#![allow(unsafe_code, reason = ...)]` alongside `#![deny(unsafe_op_in_unsafe_fn)]`.
2. **Supplementary source audit:** `src/transport/audit.rs` tokenizes Rust comments, doc comments, raw/regular string literals, and byte/char literals and fails `cargo test --locked transport` if any `unsafe` token or unapproved `unsafe_code` attribute appears outside the two audited FFI files. Both compiler lints and this tokenizer are supplementary checks and never replace independent review.
3. **Operation state & raw pointer provenance:** `ffi::NativeIoSession` owns heap-pinned raw `NonNull` pointers (`NonNull<OVERLAPPED>` and fallibly allocated `NonNull<[u8]>` via `Box::into_raw`, plus zero-copy `ManuallyDrop<Vec<u8>>` write ownership) and manual-reset Win32 events + `OwnedHandle`s exclusively on one dedicated OS thread. In tests, `TestOverlappedGuard` (`src/transport/windows/tests/ffi.rs`) holds exclusive `&mut TestPipeServer` ownership and moved `ManualResetEvent` ownership (preventing concurrent operations from sharing or resetting the same completion event), owns heap-pinned `OVERLAPPED` and `TestPinnedBuffer` allocations (`Box::into_raw`), delegates classification/wait/drain to production's shared `classify_overlapped_result`, `query_overlapped_raw`, `cancel_and_drain_overlapped_raw`, and `wait_io_or_cancel_raw` helpers, verifies fake-server written byte counts against the intended message length, and retains `OVERLAPPED`, active buffer, `io_event`, and `pipe` handle fail-closed while poisoning `TestPipeServer` on `CompletionUncertain` so callers never free native buffers after uncertain settlement. Win32 endpoint paths (`WidePipeName`), SDDL strings, and finite timeouts (`validate_finite_timeout_ms`) are unconditionally validated in release and debug builds before crossing FFI; unused raw `CloseHandle` / constant anchors are forbidden. No Rust `&`/`&mut` references into `OVERLAPPED` or DMA slices exist across `PotentiallySubmitted` or `Pending` states. Every manual-reset event is reset explicitly prior to checking cancellation/deadline cleanly and arming `PotentiallySubmitted` directly before `ReadFile`/`WriteFile` with `lpNumberOfBytes* = NULL`.
4. **Settlement & unwind fallback:** Neither `CancelIoEx` success nor `ERROR_NOT_FOUND` proves buffer settlement. Only verified terminal Win32 `GetOverlappedResult` states (`TRUE`, `ERROR_MORE_DATA` partial chunk, `ERROR_OPERATION_ABORTED`, or pipe termination errors) release buffers; `ERROR_IO_INCOMPLETE` stays pending; arbitrary failed `GetOverlappedResult` results enter `CompletionUncertain`. Both `NativeIoSession::drop` and `OwnerSettlementTicket::drop` execute unwind cancellation/settlement on owner panics and fail closed into bounded resource retention + sticky `RetirementCoordinator` poisoning if completion remains unverified. An indefinitely blocked Win32 kernel drain keeps the owner thread and native resources pinned cleanly without running post-drain fallback code.

## Consequences

- Non-Windows targets (`ubuntu-24.04`, `macos-15`) compile zero `windows-sys` crates and zero `unsafe` files.
- A second helper crate is avoided prior to M4–M10 public stabilization.
- Any modification to `src/transport/windows/ffi.rs` or `src/transport/windows/tests/ffi.rs` requires independent safety review ([M3 review](../reviews/M3_WINDOWS_TRANSPORT_REVIEW.md)).

## M6 read-only discovery boundary

M6 extends the exact M3 FFI allowlist by `src/discovery/windows/ffi.rs`. The crate and ancestor discovery modules deny unsafe code and safe discovery leaves forbid it. The source audit checks these paths. Caller-owned discovery stays outside session ownership and pipe cleanup.

| Calls | Safety contract |
| --- | --- |
| `RegOpenKeyExW` | Borrow predefined hives. Supply a nonempty terminated path, options zero, `KEY_QUERY_VALUE` and one view selector. The output is initialized and uniquely borrowed. Only a successfully opened, non-predefined handle becomes owned. |
| `RegQueryValueExW` | Borrow the key. Null name and reserved pointers select the default value. Pass one initialized 4,096-byte buffer with disjoint type and length outputs. Discard data on failure and validate successful lengths and type before use. |
| `RegCloseKey` | One non-cloneable thread-bound owner closes an opened HKEY exactly once. Drop never panics and discards close diagnostics. |
| `QueryDosDeviceW` and `GetDriveTypeW` | Use terminated drive forms and keep them live through each call. The mapping output holds 4,096 initialized UTF-16 units. Validate the observed count and multi-string termination before using the current target. |
| `GetFileAttributesW` and `GetLastError` | Use one live terminated path or prefix per call. Stop at a reparse point before issuing any descendant check. Read last error immediately on the same thread after relevant failure and return a bounded typed observation. |

Native file/drive fixtures and isolated handle cleanup checks qualify this boundary separately from synthetic registry length/type fixtures. Production registry slots await individual P14 authorization. Both pipe FFI files retain the M3 contract. [Independent review](../reviews/M6_DISCOVERY_CAPABILITIES_REVIEW.md)
