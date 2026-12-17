# M8 extended offline recovery stress test

**All four 10,000-cycle runs passed.** On each compiler, one SDK child recovered with no waiting callers and another recovered with a full queue. Each child stayed alive for its entire run. The Windows default heap reported the same allocated byte count at every sampled cleanup from cycle 1,000 through 10,000 within each process.

## Recovery and cleanup

The [run summaries](stress-runs.csv) cover 40,000 interrupted synthetic list replies. Each [recovery test](../../../../src/transport/windows/tests/m8/resource_ownership/recovery.rs) checked the interruption after 64 KiB, cleared the old connection and capability state, verified idle request accounting and required the exact handle baseline before reconnecting. Each peer observed 90,001 data writes with no replay. The final connection delivered all 1,200 entries in order.

Each full-queue run admitted 32 waiting callers per cycle holding 65,904 encoded bytes. All 10,000 extra requests were rejected immediately. All 320,000 waiting callers per run received `ServerClosed` and `NotSent`. The full queue added no writes to the peer's transcript.

All four clients returned to 76 handles before each replacement and after shutdown. The in-process assertions covered every cycle. The watchdog retained only the final 256 events of each run. In the retained MSRV trace with no waiting callers, cycle 9,896 initially had 78 handles. The count settled at 76 within the existing bound. All 184 sampled recovery checkpoints had five threads.

## Memory stability

![Windows process and heap memory during all four runs](stress-memory.svg)

The [212 observations](stress-10000.csv) include 46 measurements after cleanup per process and seven around startup, the final connection, list retrieval and shutdown. The allocated column shows the single value reported in all 37 samples from cycle 1,000 onward. The next two columns compare cycles 1,000 and 10,000. The last column covers every sampled cleanup from cycle 5,000 onward.

| Rust | Waiting | Heap allocated, bytes | Heap committed, KiB | Process private, KiB | Late private range, KiB |
| --- | ---: | ---: | ---: | ---: | ---: |
| 1.100.1 | 0 | 110,294 | 836 → 840 | 1,432 → 1,552 | 1,552–1,652 |
| 1.100.1 | 32 | 112,274 | 1,240 → 1,376 | 1,848 → 2,184 | 1,920–2,184 |
| 1.88.0 | 0 | 109,444 | 548 → 824 | 1,152 → 1,632 | 1,628–1,632 |
| 1.88.0 | 32 | 111,424 | 1,220 → 1,352 | 1,792 → 2,164 | 1,972–2,164 |

In both full-queue runs the committed heap stopped growing at the cycle 2,000 sample. Private bytes rose earlier and fluctuated later. The process working set across all sampled cleanups peaked at 7,432 KiB. These samples show no accumulating heap allocation after cleanup. Windows private bytes and committed heap capacity have different scopes and can change independently.

In every run, dropping the final list released exactly 500,370 allocated bytes. Shutdown left 848 allocated bytes above the warm pre-runtime reading, matching the [earlier empty-runtime control](NATIVE_HEAP.md#isolating-the-final-list). Private bytes, working set and heap readings stayed unchanged through the one-second idle check.

This is one short, accelerated run per combination. Sampling can miss temporary spikes. Other heaps, long-duration sessions and live Soundpad behavior remain open. No queue, timeout or heap policy change is indicated.

## Reproduction

Windows 11 Pro 10.0.26300, Core i5-12400F, 12 logical processors, PowerShell 7.7.0, `x86_64-pc-windows-msvc`. Run from the checkout with both Rust pins and dependencies cached locally.

```powershell
pwsh -NoProfile -File docs/reviews/evidence/m8/measure-recovery.ps1 -Cycles 10000 -NativeHeap
```

The [driver](measure-recovery.ps1) builds an ignored archive of `66305e1a27d316e1dc8b182e2019acf8079eae6b` with Cargo locked and offline. It extends the cycle count only in the archive. The reviewed [heap observer](native-heap.rs), fake peer and native watchdog are unchanged. The parent allows 180 seconds for the extended series per child. Checkpoints retain the three-second acknowledgement bound. Rust 1.100.1 ran first, followed by 1.88.0, with the empty case before the full case on each pin. Run times include instrumentation and the idle check.

The driver prints its output directory. The saved observations correspond to `heap-checkpoints.csv`. The [calibration data](stress-calibration.csv) combine `control-1.100.1.csv` and `control-1.88.0.csv` with the compiler version added. Both the 256 small blocks and a single 2 MiB allocation returned to the original allocated byte count when released. The summary records the test duration and validated trace totals from each `test.log`. No local paths or process IDs are included.

| Rust | Optimized test executable SHA-256 |
| --- | --- |
| 1.100.1 | `642464102AFEB94FA9EE948F6C23B4E178AFD9166BDDAEA455674EC6E12EDBE0` |
| 1.88.0 | `A3CBC04522E02A40E245AC4B0C1928A5D52EC2D6C54722F4A96B678F525E300C` |
