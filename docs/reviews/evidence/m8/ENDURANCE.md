# M8 one-hour offline endurance test

**Both Rust versions passed 60 minutes of full-queue recovery.** Each Windows client kept the same process, runtime and SDK client throughout its run. The two clients completed 6,969,801 recoveries and drained 223,033,632 waiting calls with no replay. All cleanup checks returned to 74 process handles. The final cleanup matched the 30-second allocation reading on each default heap. Process private memory increased modestly.

## Recovery under load

| Rust | Active seconds at last cleanup | Recoveries | Waiting calls drained | Data writes | Mean client CPU¹ |
| --- | ---: | ---: | ---: | ---: | ---: |
| 1.100.1 | 3,600.001 | 3,579,144 | 114,532,608 | 32,212,297 | 95.31% |
| 1.88.0 | 3,600.001 | 3,390,657 | 108,501,024 | 30,515,914 | 95.60% |

¹ CPU is the change in client process CPU time divided by elapsed wall time between the first and last cleanup observations, including measurement pauses. One fully occupied logical processor is 100%. The synthetic peer and sampler run in separate processes. Both clients ran concurrently on one host. The counts describe the workload and do not establish a performance difference between compilers.

Every cycle used the existing [full-queue recovery assertions](../../../../src/transport/windows/tests/m8/resource_ownership/recovery.rs). While a 1,200-entry list reply was paused after 64 KiB, 32 calls filled the queue with 65,904 encoded bytes. The next call had to fail immediately. On disconnect, every queued caller had to report `ServerClosed` and `NotSent`. The client discarded stale capabilities, cleared request accounting and returned to its handle baseline before a fresh getter opened the next connection. Both clients then read a complete final list in order and shut down successfully.

The test checked each cycle in process. The watchdog retained the last 256 trace events. The driver verified both successful test summaries and matched the final cycle, handle counts, drained calls and writes against the last pair of observations. Each run had nine data writes per cycle plus one final list request.

## Memory and resources

![Windows default heap allocations and private memory after cleanup over 60 minutes](endurance-memory.svg)

The [486 measurements](endurance.csv) contain 121 matched pairs per compiler, starting at cycle one and continuing every 30 active seconds through the hour, plus one reading each after shutdown. The chart and table start at 30 seconds to separate startup. The last column covers the 60 cleanup samples after minute 30.

| Rust | Heap allocated, 30 s → 60 min (bytes) | Heap committed (KiB) | Private memory (KiB) | Second-half private range (KiB) |
| --- | ---: | ---: | ---: | ---: |
| 1.100.1 | 109,270 → 109,270 | 1,384 → 1,536 | 1,984 → 2,248 | 2,208–2,264 |
| 1.88.0 | 108,408 → 108,408 | 1,356 → 1,552 | 1,944 → 2,288 | 2,256–2,288 |

- **Allocation and threads.** At minutes five and ten, extra threads coincided with temporary increases in allocated bytes. Both readings returned to the earlier level by minutes seven and 11½ respectively. All 98 cleanup samples from minute 11½ through minute 60 showed two threads and identical allocated bytes within each run. At full queue, the last samples showed three threads and 356,379 and 355,508 allocated bytes respectively.
- **Handles.** All 242 full-queue samples had 78 handles. All 242 cleanup samples and both shutdown readings had 74. A preliminary six-second trial exposed a one-handle difference between the external process counter and the test's internal count. The recorded runs and their fresh smoke tests used the existing in-process counter before publishing each marker. The baseline assertion was unchanged.
- **Process memory.** Private bytes rose by 264 and 344 KiB from 30 seconds to the last cleanup. Windows also increased committed heap capacity. The process working set peaked at 7.47 and 7.76 MiB through the last cleanup. After the final list read and shutdown, peak working sets were 8.38 and 8.53 MiB, private memory was 3.24 and 3.33 MiB and default-heap allocation had fallen to 91,310 and 90,376 bytes.

The samples show no accumulating default-heap allocation after cleanup in this hour. The source of the private memory changes and transient thread increases remains undetermined. The default heap covers only part of process memory. Snapshots can miss short peaks. This single run per compiler does not establish leak freedom, longer-term stability or compatibility with live Soundpad.

## Reproduction

Runs finished on 2026-12-18 UTC on Windows 11 x64 (10.0.26300), Core i5-12400F, 12 logical processors, PowerShell 7.7.0, `x86_64-pc-windows-msvc`. From the checkout root with both Rust toolchains, dependencies and the Git revision cached locally, run the [driver](measure-endurance.ps1) in a dedicated PowerShell process.

```powershell
pwsh -NoProfile -File docs/reviews/evidence/m8/measure-endurance.ps1
```

The driver exports `167d6b9065ad7e8701d5f10ee9b846703ec03014` under ignored `target` and applies the [timed test patch](endurance.patch) only to the archived test. It builds both optimized harnesses with Cargo locked and offline. It verifies the [reviewed heap probe](NATIVE_HEAP.md) by Git blob and [calibrates it](endurance-calibration.csv) with 256 small blocks and a separate 2 MiB allocation. Both controls returned to the original allocated byte count after each release. The six-second smoke tests passed 5,942 and 5,626 cycles before fresh processes started the hour. Use `-SmokeOnly` to run just the calibration and short tests.

The driver prints the evidence directory. Each synthetic client publishes a marker at full queue and again after cleanup on the same cycle. The observer records client CPU, threads, working set and private memory before acknowledging. The client measures handles and default-heap bytes before file I/O. Its monotonic clock excludes the observation pauses, about 5.6 seconds per run. The timer extends only the archived test's outer watchdog by the requested duration. The three-second marker deadline, native wait bounds, request limits and cleanup assertions remain in effect.

The published CSV groups `checkpoints-3600.csv` by Rust version and scheduled time. `active_ms`, `pause_ms` and `cpu_ms` are cumulative. Memory columns are bytes. The `shutdown` row follows the final list and runtime drop. Raw marker files and process identifiers stay local. See the [10,000-cycle study](STRESS.md) for the shorter empty-queue and full-queue runs.
