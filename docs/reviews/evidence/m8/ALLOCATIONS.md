# M8 allocation analysis during recovery

**2026-12-17 UTC, Windows x64.** All eight full-queue processes reproduced the [increase in Windows private bytes](PERFORMANCE.md#extended-run). The change in live Rust allocation requests between cycles 100 and 1,000 was **0 to 179 bytes** per process. Even the smallest private memory increase was 32 KiB. Retained Rust requests therefore do not explain most of the increase in these runs.

Keep the existing queue limits and cleanup behavior. There is no evidence here of a growing backlog of request payloads. Windows heap capacity, fragmentation, thread resources and allocations outside Rust's global allocator are possible contributors. These measurements cannot identify which accounts for the growth or rule out a native leak.

## Private memory and live Rust bytes

Each cell is the median of four independent processes at the specified cycle. Windows private memory is measured in **KiB**. The Rust counter measures outstanding **bytes** requested through the global allocator. It includes the runtime and test harness, including 24,000 bytes of fixed sample storage. Compare readings within a process. The two columns use different units and scopes.

| Rust | Waiting callers | Private KiB, 100 → 1,000 | Live Rust bytes, 100 → 1,000 | Within-process change in live bytes, four rounds |
| --- | ---: | ---: | ---: | ---: |
| 1.100.1 | 0 | 1,044 → 1,436 | 42,984 → 43,080 | +96, 0, +96, +96 |
| 1.100.1 | 32 | 1,516 → 1,810 | 45,043 → 45,043 | 0, 0, +67, +96 |
| 1.88.0 | 0 | 1,460 → 1,460 | 43,362 → 43,363 | 0, 0, 0, +96 |
| 1.88.0 | 32 | 1,536 → 1,802 | 45,232 → 45,328 | +96, +96, +96, +179 |

The [paired samples](allocation-checkpoints.csv) cover ten checkpoints per run. The child reads the Rust counter after each disconnect settles, with an idle queue and the handle count back at baseline. PowerShell reads the same child's Windows counters immediately afterwards while it waits for acknowledgement. Small temporary allocations for the handshake can affect the Windows sample. The fake server runs in the parent.

The [complete cycle record](allocation-summary.csv) combines consecutive identical readings into inclusive ranges. Expanding the 122 ranges reproduces all 16,000 cycles. Zeroes in the paused and full columns for the empty case indicate phases that were skipped. The corresponding checkpoint fields are blank.

### What happened to queued work

- The first reading in a full-queue cycle occurs while the active list is paused after 64 KiB. The second occurs with all 32 callers queued, after the overflow check and before resuming the read.
- The difference was 168,040 or 168,136 bytes on the first cycle of each process. It was **166,184 bytes in all 7,992 subsequent full-queue cycles**. This includes waiting tasks, test inputs and SDK state. Only 65,904 bytes were encoded requests.
- After draining, total live bytes across all full-queue cycles ranged from 44,946 to 46,606 on stable and 45,230 to 45,507 on MSRV. Each run delivered 32,000 queued errors without replay, observed 9,001 data writes and read all 1,200 ordered entries on the final connection. No cycle had outstanding request reservations or payload capacity after cleanup.

### Runtime and counter controls

Every recovery process ended **32 bytes** above its own pre-runtime reading after the client, worker, final list and runtime had dropped. Both samples include the fixed observation buffer. Every [standalone control](allocation-controls.csv) showed the same 32-byte difference after a single empty Tokio runtime, unchanged after 1,000 runtimes. The control used the same Rust test runner, counter and Tokio build with no SDK linked. This makes a one-time runtime or test setup cost plausible. Equal totals alone cannot identify the allocation.

Two positive controls checked sensitivity. Each recovery child allocated and freed 262,144 bytes before creating the runtime and verified both changes. In each standalone process a preallocated vector held 256 additional bytes per iteration. All 1,000 increments were detected and dropping the vector restored the preceding total.

## Reproduction

Use the [same Windows host settings and revision](PERFORMANCE.md#reproduction), with Git, PowerShell 7, both Rust versions and cached build inputs. Run from the repository root in a dedicated process.

```powershell
pwsh -NoProfile -File docs/reviews/evidence/m8/measure-recovery.ps1 -Cycles 1000 -Allocations
```

The [driver](measure-recovery.ps1) archives commit `9a6d59d3f7ffb96b9b85a8f9ffb1a32242475af4` under ignored `target`. The [optional probe](allocation-probe.ps1) uses the existing counter from the locally cached `crossbeam-channel 0.5.17/tests/golang.rs`. The required source SHA-256 is `7B2EF219BA8A21841C133512F3A540F8279A2458304E9BBED7DA81D6091ECD82`. A missing or different input stops the measurement. No retrieval or installation is attempted.

The probe compiles the unchanged counter with a read accessor as a separate local rlib for each compiler. The lab build passes it via `--extern`. The counter delegates allocation and deallocation to `System` and adjusts an atomic byte total for successful allocations and corresponding frees. The default reallocation path can allocate, copy and free, changing heap behavior relative to the original run. Counts exclude allocator overhead and native allocations that bypass the counter. No new SDK dependency, unsafe implementation or production behavior was introduced.

The optimized harness SHA-256 values were `A962168AEB3AF38A4E494814664C67B6D0709A5F7A9E4D7E8B81766146A1D35C` on 1.100.1 and `2C61C86D5140171152939628EDCD3BB9EEA240751D5EEA3787CE9B8021063368` on 1.88.0. The four rounds used stable first, MSRV first, MSRV first and stable first. Each pin ran the empty case then the full queue in separate processes. The standalone controls and range export were added after these 16 runs and executed against the same local build artifacts and original logs.

A separate end-to-end check of the final driver with `-Cycles 100 -Allocations` passed on both pins. All 16 shorter runs also ended 32 bytes above their starting values. Python expanded the 53 ranges and matched all 1,600 cycles and 96 checkpoint totals. These shorter runs are excluded from the tables above.

The [follow-up Windows heap study](NATIVE_HEAP.md) measured allocated and committed bytes separately and checked the effect of repeated thread creation. These offline results give no live Soundpad or release qualification.
