# M8 native Windows heap analysis

**2026-12-17 UTC.** Offline Windows 11 Pro x64, build 26300, Core i5-12400F, PowerShell 7.7.0. Both pinned compilers used `x86_64-pc-windows-msvc`. The [earlier allocation study](ALLOCATIONS.md) found a rise in private memory with little change in outstanding Rust requests. This study used the normal allocator and observed the Windows default process heap directly.

## Recovery

The [first series](heap-checkpoints.csv) included 13 observations in each process. The [second series](heap-list.csv) included 17, adding an immediate second baseline and three readings around the final list. The empty case interrupts the active list with no waiting callers. The full case has 32 additional callers. Each row below shows the median of **four within-process differences** from settled cycle 100 to settled cycle 1,000. KiB use 1,024 bytes. A negative value means the later total was smaller.

| Series | Rust | Waiting | Private KiB | Heap committed KiB | Heap allocated bytes |
| --- | --- | ---: | ---: | ---: | ---: |
| First | 1.100.1 | 0 | +336 | +270 | 0 |
| First | 1.100.1 | 32 | −12 | +4 | +96 |
| First | 1.88.0 | 0 | +16 | 0 | 0 |
| First | 1.88.0 | 32 | +162 | +136 | +96 |
| Second | 1.100.1 | 0 | +248 | +268 | 0 |
| Second | 1.100.1 | 32 | +140 | +70 | +48 |
| Second | 1.88.0 | 0 | +88 | 0 | +48 |
| Second | 1.88.0 | 32 | +184 | +202 | +96 |

In all 32 processes the default heap reported either **zero or 96 additional allocated bytes** over these 900 cycles. Allocated bytes were nearly flat while committed capacity grew by as much as 408 KiB. Process private memory sometimes fell. The earlier increase in every full-queue run did not repeat consistently with this instrumentation. Even on the same compiler and host, neither the direction nor the size of the private-memory change was fixed.

Each test completed 1,000 interruptions, 9,001 data writes and a final ordered list of 1,200 entries. Each full queue drained 32,000 callers without replay. The tests asserted idle request accounting and handle recovery before replacement. The bounded trace retains the last 256 events. All tails confirmed the last settlement, write count and shutdown at 76 handles. The process had five threads at all settled samples.

## Isolating the final list

The first series held the final list through shutdown. Its committed heap grew between the last interruption and shutdown even as allocated bytes fell. In a fresh second series, the scratch test explicitly dropped the validated list before shutting down. This let us measure its lifetime separately.

| Second series phase | Observation across 16 processes |
| --- | --- |
| `before` and `warm` | Two readings before runtime startup bracket the first marker handshake. |
| `settled` | No connection or backlog. Samples at cycles 1, 10, 25, 50, 75, 100, 250, 500, 750 and 1,000. |
| `connected` → `list` | The 1,200-entry reply added **500,370 allocated bytes** in every run. Committed capacity rose by 920–1,056 KiB. |
| `list` → `released` | Dropping the list returned allocated bytes to the exact pre-list value. Committed capacity stayed unchanged. |
| `released` → `shutdown` | The client and runtime dropped, and the thread count went from six to five. Committed capacity stayed unchanged. |
| `shutdown` → `idle` | After one second there was no change in allocated, committed or reserved bytes. |

All 32 shutdown readings were 848 allocated bytes above the pre-runtime reading. The [standalone runtime control](heap-runtime.rs) reproduced **+848 bytes** on each pin with no SDK linked. In [eight fresh processes](heap-runtime.csv), starting and joining one named thread, then another 999 sequentially, produced no further change in allocated or committed bytes. This supports a one-time setup cost. Identical counts do not establish allocation identity.

**Conclusion.** The list experiment and calibration demonstrate that Windows can keep heap capacity after the corresponding blocks are freed. There is no evidence that successive reconnects retained a growing set of blocks on this heap. No queue limit, timeout or heap policy change is warranted. The amount of process-wide growth attributable to this heap remains unresolved. Some reported heap commitments even exceeded the separate process private-byte sample. A native leak outside the default heap or over a longer session remains possible. Keep [live and release qualification](../../../M8_ASSESSMENT.md#mandatory-open-gates) open.

## Method and limits

From the current checkout with the pinned toolchains and cached crate inputs, run this in a dedicated Windows PowerShell 7 process.

```powershell
pwsh -NoProfile -File docs/reviews/evidence/m8/measure-recovery.ps1 -Cycles 1000 -NativeHeap
```

Use the directory printed at startup. Compare its `heap-checkpoints.csv` with [heap-list.csv](heap-list.csv), the second series. The checked-in [heap-checkpoints.csv](heap-checkpoints.csv) preserves the earlier run with fewer checkpoints. For the second calibration dataset, combine `control-1.100.1.csv` and `control-1.88.0.csv` in that order. Each row contains the phase, allocated, committed and reserved bytes. The published CSV adds the compiler version as the first column.

The [driver](measure-recovery.ps1) reproduces the second series. It archives local commit `9a6d59d3f7ffb96b9b85a8f9ffb1a32242475af4` under ignored `target` and builds both optimized test executables with Cargo offline, lockfile enforced and warnings denied. The [observer](native-heap.rs) is a separate Rust library compiled with `rustc` and linked into the scratch tests only. The mode excludes `-Allocations` to preserve the default allocator. The driver leaves SDK sources and dependencies unchanged. It requires no system tracing, heap tuning or live Soundpad instance.

Each series used four sequential rounds in stable/MSRV, MSRV/stable, MSRV/stable, stable/MSRV order. Each compiler ran the empty and then the full workload in fresh processes. The SDK child samples its own heap before writing a marker. PowerShell checks its executable and process ID, reads the Windows process counters and acknowledges the checkpoint. The synthetic peer stays in the parent. The file handshake, test harness, thread scheduling and other desktop activity can affect the readings.

The heap columns in the CSVs are bytes reported by `HeapSummary`. Allocated is a heap-wide occupancy indicator. Committed is capacity reported by the heap. Reserved describes address space. The process private bytes and working set are separate OS measurements taken slightly later. Do not subtract the counters to estimate fragmentation or live SDK objects. Other heaps and direct virtual memory allocations are outside this probe.

### Calibration and safety

The [standalone control](heap-control.rs) holds 256 blocks of 8 KiB, drops them, then repeats with a single 2 MiB buffer. The [first calibration](heap-calibration.csv) and [second calibration](heap-list-calibration.csv) record both compilers. In each process the allocated total returned to the initial byte value after each drop. The committed total remained above the starting value after release. This demonstrates that the counters distinguish occupancy and retained capacity on this host.

Independent offline review approved the lab-only FFI in Git blob `c00d3147ad0daedd5cc72ed9f9d946a74ba12a66` before execution. The reviewer compared `GetProcessHeap`, `HeapSummary` and the 40-byte, 8-byte-aligned `HEAP_SUMMARY` with the installed Windows SDK 10.0.26100.0 `um/heapapi.h` and cached `windows-sys` 0.61 bindings. The handle belongs to the process. The function uses zero flags and an initialized, exclusively held output buffer valid for the synchronous call. It checks failures and exports only aggregate numbers. The observer never walks, compacts or destroys a heap.

| Series | Rust | Optimized test executable SHA-256 |
| --- | --- | --- |
| First | 1.100.1 | `FAFECAD24F610343CC365F235DE666EFB643C600FDDB03A0735FEDC65331261C` |
| First | 1.88.0 | `84C98BCE35AB9B5BD81C280848236BA6A4ABE9F22CCB183801C088917EE77BD6` |
| Second | 1.100.1 | `8F080BCBFA7243900FCFA1A55AD2CFB910FF633BCFA9CB51675DB9B627708304` |
| Second | 1.88.0 | `DE6B6E255533B2FC19C90DCB7A00DD93F751E3C4F7F668EAEDF11A6E88A6712C` |

To repeat the separate thread control, set `$root` to the second series output directory and run from the repository root. The four fresh test processes per pin emit phase, allocated, committed and reserved bytes. The saved CSV adds the compiler and round.

```powershell
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
foreach ($rust in '1.100.1','1.88.0') {
    $libs = Get-ChildItem "$root/build-$rust/release" -Recurse -File -Filter '*.rlib'
    $tokio = @($libs | Where-Object Name -Like 'libtokio-*.rlib')
    $pin = @($libs | Where-Object Name -Like 'libpin_project_lite-*.rlib')
    if ($tokio.Count -ne 1 -or $pin.Count -ne 1) { throw 'Ambiguous runtime artifacts' }
    $exe = "$root/thread-control-$rust.exe"
    rustc "+$rust" --edition 2024 --test -O -D warnings docs/reviews/evidence/m8/heap-runtime.rs -o $exe `
        --extern "native_heap=$root/libnative_heap-$rust.rlib" --extern "tokio=$($tokio[0].FullName)" `
        -L "dependency=$($pin[0].DirectoryName)"
    foreach ($round in 1..4) {
        & $exe --exact control --nocapture --test-threads=1
    }
}
```
