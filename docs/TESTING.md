# Testing strategy

Every command form maps to a portable case `U-nn` and a real-Soundpad case `I-nn` in [API coverage](API_COVERAGE.md). Label cases planned until they execute. Store results with the tested SDK revision, toolchain, OS architecture, package versions, fixture revision and sanitized observations.

## Unit and command coverage

- Encode every form against independently authored fixtures with exact casing, argument order, delimiters and numeric bounds. Include omitted and explicit arguments, current/root sentinels, signed offsets, Unicode, and rejected path and text inputs. Cover input rejection before queue or transport activity.
- Parse expected success and failure shapes for each form. Exercise status boundaries, invalid UTF-8, overflow, out-of-range values, enum variations, ordinary text beginning with `R`, empty lists, singletons, deep category trees, multiplicity, icons and missing fields. Track evidence for every exceptional mapping.
- Property-test eligible argument encodings and invalid/control Unicode, response budgets, chunk partitions, and worker state transitions. Assert no panics, no additional command frames from a valid input, no out-of-bounds allocations, and consistent typed outcomes across legal read chunkings.
- Fuzz the bounded command encoder and typed response parser in separate harnesses using synthetic UTF-8, status and XML seeds. Retain minimized cases and regression tests. Fuzz transports through deterministic input models outside any real Soundpad session. Use bounded runs and record exact invocation, corpus revision, time and memory.

## Ordinary CI and transport harness

| Tier | Setup and assertions | Planned command |
| --- | --- | --- |
| Portable CI | Windows, macOS and Linux native jobs. Test models and codecs, scripted transport failures, queue capacity, cancellation races, caller order, wrong-response prevention and lifecycle. Use fake transport phase barriers and paused time where possible. | `cargo test --locked --all-features --all-targets` |
| Windows CI without Soundpad | Unique local pipe names per case. Implement a fake server that can withhold reads, split buffers, return exact and oversized lengths, fail mode changes, terminate mid-response, or flood replies. Test transmitted bytes, submitted write count, message completion, busy/absent/errors, shutdown, canceled completion safety and reconnection. | `cargo test --locked --test windows_pipe` |
| Discovery lab fixtures | Use temporary Windows registry keys or injected fixture sources, plus fake accessible, missing and malformed paths. Verify key precedence, view coverage, symlinks/reparse behavior where applicable, simultaneous distribution candidates, and redacted diagnostics. | `cargo test --locked --test discovery` |
| Fuzz job | Use pinned Unix-like nightly and sanitize the fuzz corpus. Run encoder and parser targets with the same program/resource caps as unit tests. | `cargo +nightly fuzz run encode_command -- -max_total_time=300` and `cargo +nightly fuzz run parse_response -- -max_total_time=300` |

In worker tests, synchronize just before dispatch, just after write submission, while reading, and just before response delivery. Exercise timeout and caller drop at each checkpoint. Keep two independent replies distinct under overlap, ensure busy queues reject promptly, and shut down while the queue is full. Check that every sender settles and the SDK-owned handle/task counters return to baseline after repeated failures. Use real OS handle sampling as a corroborating measurement on Windows.

Measure retained buffers under more simultaneous callers than there are permits. Use a caller that stops polling past its deadline and verify the worker skips expired dispatch. On Windows, hold a fake-pipe read pending, destroy the disposable application runtime, and wait on a native cleanup observation outside it. Repeat for worker abort and a controlled panic. Check completion status, buffer lifetime, handle release, and rejection of replacement I/O before cleanup.

## Real Soundpad qualification

Run opt-in suites on Windows 11 x64 for current Steam paid, standalone paid, and standalone trial. Record exact Soundpad and RC builds. Use ordinary operator actions to start and license each installation, disposable profiles or test lists, generated clips, and an isolated playback and capture route. Back up or isolate any list used for save/remove cases. Use a controlled device or a lab VM with sufficient audio support for meaningful output and input assertions.

1. Prepare fixture libraries with distinct titles and indexes, plus empty and nested categories, Unicode filenames, a paid large-list fixture, and a standard trial fixture. Begin with `IsAlive`, product/RC version and trial checks, then run P01/P04 before committing the framing backend.
2. Execute all `I-nn` cases against the relevant supported profiles and record an observed outcome per form and profile. For trial limits, record actual denied operations or changed results, and keep within the vendor's trial flow.
3. Exercise Soundpad restart, a busy endpoint where available, lost replies, and recovery. Verify selected/output sound, timing, and capture with observable fixture behavior and test-run evidence. A command returning an acknowledgement alone is insufficient to assert its application side effect.
4. Restore Soundpad settings and remove owned fixtures. Retain details such as real versions, results by case, duration, evidence type, and limitations in the qualification report. Mark any unavailable edition or audio route blocked with the missing prerequisite.

Planned invocation after the suite exists is `cargo test --locked --test soundpad_live -- --ignored --test-threads=1`. Finer procedures and criteria are assigned in the [protocol probe register](PROTOCOL.md#open-questions-and-probes).

## Performance and resource measurements

Use `cargo bench --locked --bench sdk` once the harness exists. Benchmark protocol parse throughput at small, typical and cap-adjacent sizes, Tokio queue wait under concurrent load, the Windows fake-pipe round trip, and optional real-Soundpad latency. Record p50/p95/p99, throughput, peak bytes/allocations, CPU, live handles/tasks, run length, concurrency, hardware, OS, and exact fixture sizes. Use warm-up and multiple samples under the same workload for release comparisons. Separate application server latency from SDK costs. Baselines and results are pending implementation.

## M2 portable protocol test suite

M2 adds 37 deterministic unit and `proptest` suites inside `src/protocol/tests/` (`descriptors`, `encoding`, `response`, `xml`, `redaction`, and `properties`), executed by `cargo test --locked protocol` and `cargo test --locked --all-targets --all-features` on Rust `1.100.1` and Rust `1.88.0`. Tests verify all 58 `U-01`..`U-58` byte-level command fixtures, non-allocating preflight parity, empty single-command destination buffer and reservation error contracts, control/quote/path rejections, request (`64 KiB`) and response (`16 MiB`) limits, ambiguous status/text handling, XML depth/element/attribute/cumulative-field/icon/model-memory bounds, cooperative deadline expiry, diagnostic redaction, and bounded property invariants. Real-Soundpad `I-01`..`I-58` suites and Windows fake-pipe tests remain planned for M3–M8.
