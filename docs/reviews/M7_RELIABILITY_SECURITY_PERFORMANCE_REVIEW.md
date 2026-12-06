# M7 reliability, security and performance review

Baseline `972a7bcf206d83946f70ec9fc44ada795b490374`. Scope is local synthetic engineering. The public API, limits, dependency graph and workflow inherit M6.

## Risk register

| Risk | Evidence and disposition |
| --- | --- |
| L48 reconnect stall | Earlier logs lack the trigger epoch and typed outcome needed to attribute the stall to the independently reproduced M5.4 admission race. L48 now runs as a supervised child and reports typed early outcomes, admission epoch, queue and connector counts, and terminal phases. The original stage watches and exact assertions remain. |
| Historical `t17` 76-to-75 change | Sampling points, exact equality, and the 148 post-warm-up cycles remain intact. The idle control and phase samples help distinguish fixture lifetime. The earlier busy-pipe failure remains separate. |
| Stalled runtime and native owner | The parent clock supervises direct children. Native tests cover shutdown before and after caller expiry and hold an owner across destruction of either runtime flavor. Existing L/T cases retain timestamp and uncertain-settlement checks. |
| Cross-talk and replay | Three schedules exercise 3,000 logical operations on each synthetic backend. Fault cohorts exercise 100 cycles on each backend. A single Windows fake-pipe client also runs through 100 replacements. Exact transcripts cover lost committed mutations and revoked refreshes. |
| Resource reliability | Queue high-water, capacity, worker join, coordinator state, and native process-handle high-water and exact return are recorded separately. Net process totals can mask offsetting handle changes. Per-class external profiling and sustained production workload evidence remain open. |
| Malformed input and trust | Existing cap checks remain. Added properties cover byte sizing, malformed encoding, duplicate XML attributes, extra frames, and registry fixtures. The fixed endpoint and SQOS policy carry over. A local pipe exchange and reported capabilities confer no vendor authentication or license entitlement. |
| Performance variation | The benchmark verifies complete sample counts and reports latency distributions. Runner load and timer resolution affect measurements. Keep the 15% p95 investigation gate open for controlled comparisons. |

## Independent source findings

Separate reviewers examined watchdog/native ownership and lifecycle/workload methodology. They found and rechecked late exit acceptance, loss of typed L48 evidence, unwind cleanup, and benchmark zero-test selection. The watchdog now checks when exit was observed, retains bounded structured diagnostics, and attempts bounded fake-peer joins during unwind. The benchmark script requires one test and every expected sample row.

An independent native recovery run reproduced a `+2` handle sample. The sample waited synchronously on the same current-thread runtime that needed to poll retirement and clear the cancellation hook after native settlement. Both native recovery paths now allow that worker to progress during bounded polling before permitting the peer to accept a replacement. The peer is held between accepts during the observation. Exact equality and the original `t17` gate remain. All four focused recovery cases passed independent verification after the correction. The historic `t17` cause remains open.

The audited pipe test FFI changes are confined to safe child-selection and supervision glue. The unsafe operations, returned-length handling, ownership and release paths are unchanged. Both production FFI boundaries, native owner and coordinator retain the accepted source. The two reviewers reported no open Critical, High, or material Medium source findings in their scope. [ADR 0003](../adr/0003-unsafe-win32-boundary.md)

## M7.1 hosted fixture finding

The first M7.1 hosted run failed on Windows Rust 1.100.1 in `native_retirement_replacement_and_no_replay` after the second-generation mutation. The client received `Io / MayHaveExecuted` at read with Win32 233. The fake-server closure returned after its final successful write. Its standard teardown immediately disconnected the pipe and could discard the unread acknowledgement. The affected fixture and its sibling successful capability fixture now keep the pipe open until the bounded test stop signal. The intentional first-generation disconnect, exact wire transcript, capability revocation and no-replay assertions remain. Production transport and FFI are unchanged. [First hosted Windows job](https://github.com/beaterlabs/soundpad-rs/actions/runs/47659280552/job/146112841792) · [Win32 disconnect semantics](https://learn.microsoft.com/en-us/windows/win32/api/namedpipeapi/nf-namedpipeapi-disconnectnamedpipe)

## Outstanding evidence

Nightly fuzz tooling, external profiling, hosted qualification, later sustained stress monitoring, and any production correction or workflow change require separate approval. Live qualification retains P02–P14, including P10, P12 and P14, I-01–I-58, standalone paid and trial compatibility, large real responses, live recovery and sustained resources. Four production registry sources remain disabled. ADR 0002 remains provisional. [M7 gates](../QUALITY_GATES.md#m7-synthetic-engineering-gates) · [Roadmap](../ROADMAP.md)
