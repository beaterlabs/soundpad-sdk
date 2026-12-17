# M8 offline memory and latency profile

**Windows x64, 2026-12-17 UTC.** Tested `9a6d59d3f7ffb96b9b85a8f9ffb1a32242475af4` on Rust 1.100.1 and MSRV 1.88.0. The largest sampled private footprint was **33.04 MiB** for a 16 MiB minus one byte text reply. See [recovery memory](#memory-between-reconnects) and the [queue review](#matched-queue-review) before interpreting the results. All workloads used local synthetic fixtures and fake pipes.

## Whole processes

Values in each cell follow **1.100.1 / 1.88.0** order. Each workload ran in four fresh optimized processes per compiler. Memory columns show the largest sample across those processes. Times are medians of four totals. [Process samples](performance-process.csv) include the per-process handle and thread maxima, sample counts and byte values.

| Work per process | Private MiB | Working set MiB | CPU ms | Wall ms |
| --- | ---: | ---: | ---: | ---: |
| 10 million scalar parses | 0.94 / 1.00 | 5.57 / 5.66 | 242.2 / 218.8 | 266.5 / 245.0 |
| 1,000 XML parses of 1,200 entries | 1.88 / 1.93 | 17.13 / 17.22 | 789.1 / 812.5 | 818.0 / 852.0 |
| 250 near-limit text parses | 32.98 / 33.04 | 37.10 / 37.20 | 992.2 / 1,007.8 | 1,026.5 / 1,027.5 |
| 50 scripted queue sessions | 1.79 / 2.30 | 6.31 / 6.64 | 359.4 / 359.4 | 377.5 / 381.5 |
| Five fake-pipe sessions | 1.74 / 1.75 | 6.62 / 6.65 | 992.2 / 976.6 | 928.5 / 834.0 |

Each session includes 32 warmups and 5,000 measured calls. The [profiler](../../../../scripts/m8-profile.ps1) polls at nominal 10 ms waits. It includes the test harness, fixture, setup and teardown. CPU sums all threads. Private bytes count committed private memory. The working set includes resident shared pages. Independent maxima can occur at different times and brief peaks can escape sampling.

The first scalar process on each pin took 1,383 / 1,579 ms wall time with 250 / 218.75 ms CPU. The first XML working sets exceeded 17 MiB on both pins. Each subsequent XML working set stayed below 6.1 MiB. All observations are retained. These counters cannot attribute the difference to individual allocations.

## Latency

The [latency rows](performance-latency.csv) cover 162,800 timed operations. For each of four sessions take the middle of five p95 values for each ordinary benchmark, then the median across sessions. Native XML has one p95 value per session. The comparison uses the [previous checkpoint](STAGE.md#ordinary-benchmarks-and-resources) on each compiler. These are historical differences on a shared host.

| Workload | 1.100.1 p95 µs | Change | 1.88.0 p95 µs | Change |
| --- | ---: | ---: | ---: | ---: |
| Scalar, five bytes | 0.1 | 0% | 0.1 | 0% |
| Structured XML, 9,115 bytes | 105.75 | +12.38% | 92.85 | −12.82% |
| Near-limit text | 4,158.90 | +5.83% | 4,074.20 | +6.39% |
| Batch start to scripted responder, up to 16 callers | 23.55 | +38.53% | 18.40 | −8.91% |
| Fake-pipe ping | 47.50 | +10.98% | 46.45 | +14.13% |
| Fake-pipe XML, 1,200 entries | 2,028.10 | +3.11% | 1,833.00 | −8.62% |

Each ordinary run measures 1,000 calls after case warmup, or 50 for near-limit text. Native XML uses 12 warmups and 100 calls with a 147,011-byte response. Its reference is the rounded optimized B result in the [native comparison](STAGE.md#native-xml-measurement). Fourteen scalar p50 values were zero, consistent with timer quantization. The dataset retains them. All eight ordinary handle checks measured 80 before setup, 88 connected and 80 after cleanup.

All four stable queue session medians exceeded the historical 17 µs by over 15%. Individual session medians also crossed that threshold for stable structured XML (two), stable native XML (one), MSRV near-limit text (one) and fake-pipe ping (two on each pin). The historical screen prompted the matched check below.

## Matched queue review

The [historical checkpoint](STAGE.md) at `32a914242affef21bec0814579da43f6679b7a37` and this branch share benchmark blob `5f688d44a0328bcfd9efbee54e16e6d028e3ed89`. Only test code changed under `src`. To follow up the stable queue flag, the [comparison driver](../../../../scripts/m8-compare.ps1) ran 64 optimized children on 1.100.1, at affinity 0xF with a 250 ms quiet interval and no concurrent build.

Use the offline environment below. Archive `Cargo.toml Cargo.lock src README.md` at the historical commit into a new directory under `target`. In a temporary copy of the driver, replace `target/m8-perf-096dbd7` with this directory and `target/m7-verified-1.100.1` with `target/m8-dev-1.100.1`. Create the archive's empty `target` directory before running the copy from the checkout root. Run `pwsh -NoProfile -File <copy.ps1>`. The earlier executable SHA-256 was `A1A5C56F428FABA522AAE30B8EBA801E08B866CAFC6AC56EDB9DAF4CCD3FC3A4`.

Join [all 1,600 p95 values](performance-matched.csv) to the [schedule](../m7/benchmarks/m73-execution-plan.csv) by one-based row number. M6 denotes the earlier revision and M7 this branch. In each block compare the two labeled medians as 100 × (M7 / M6 − 1). The control uses the same binary twice. The table reports the median effect for each set of 16 pairs, with the fourth and thirteenth ordered effects in brackets. Shared load and timer ties limit interpretation. Flags count pairs above +15%.

| Case | Earlier / current p95, ns | Paired change, % | Control change, % | Flags, paired / control |
| --- | ---: | ---: | ---: | ---: |
| Scalar | 100 / 100 | 0 [0, 0] | 0 [0, 0] | 0 / 0 |
| Structured XML | 97,100 / 95,100 | −0.61 [−8.03, +11.30] | −6.33 [−15.97, +3.39] | 2 / 2 |
| Near-limit text | 3,942,450 / 4,112,350 | +4.14 [−9.88, +11.68] | +1.09 [−4.98, +6.08] | 2 / 2 |
| Queue | 18,100 / 18,550 | −0.57 [−11.30, +5.14] | +1.66 [−8.78, +9.88] | 1 / 2 |
| Fake-pipe ping | 43,900 / 44,450 | +2.64 [−2.82, +6.65] | +7.39 [−0.90, +13.76] | 0 / 2 |

The first column of timings summarizes each binary separately. The change column preserves pairing, which can reverse the sign. Queue effects were −4.38% with the earlier revision first and +0.59% in reverse order. All 64 children restored their own handle baseline. The matched run did **not** reproduce a sustained queue regression. Retain the individual flags and historical findings. The evidence gives no reason to change queue limits or timeouts.

## Memory between reconnects

First, the **unmodified** release tests ran both [recovery workloads](../../../TESTING.md#recovery-with-a-full-queue) four times per compiler. Each test completed 100 disconnects, observed 901 data writes and read 1,200 ordered entries after reconnecting. All 1,600 cycle checks returned to zero request accounting and 72 process handles before replacement. In the [session log](performance-sessions.csv), transient columns use `cycle=handles` for initial readings above baseline. There were 27 initial readings of 74, all settled within the existing bound. Each full-queue test drained 3,200 callers with no replay.

A separate [measurement script](measure-recovery.ps1) places a checkpoint in an ignored archive of the pinned test source, after the handle and idle assertions and before the next connection. The SDK child writes its process ID, then waits up to three seconds for acknowledgement. PowerShell checks its executable and samples private bytes and working set. The fake server is in a different process. The original peer timeout and test assertions remain active. The pauses and files affect timing and memory, so the latency table uses only unmodified binaries.

The [100-cycle samples](recovery-memory.csv) showed early growth under load. Median private memory from cycles 1 to 100 rose from 1,084 to 1,786 KiB on stable and 1,158 to 1,814 KiB on MSRV. With no waiting callers the corresponding medians went from 1,370 to 1,268 KiB and 1,350 to 1,242 KiB. One instrumented stable run without a backlog filled the 256-event buffer and dropped the opening handle record. All 100 settlement records and the final count of 76 remained.

The initial sampler rejected Cargo's mixed path separators and withheld acknowledgement. The scratch child timed out at its first checkpoint. Normalizing the executable path fixed the identity check. The corrected 100-cycle run reused those binaries in fresh output directories. The longer run rebuilt from a fresh archive.

### Extended run

In fresh processes, the [1,000-cycle experiment](recovery-extended.csv) repeated each combination four times. Values below are medians of four private byte readings in KiB, after the failed connection had settled. Each full queue held 32 callers and 65,904 encoded bytes before interruption.

| Rust | Waiting callers | Cycle 1 | 100 | 250 | 500 | 750 | 1,000 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1.100.1 | 0 | 1,368 | 1,366 | 1,260 | 1,490 | 1,490 | 1,394 |
| 1.100.1 | 32 | 1,136 | 1,736 | 1,844 | 1,856 | 1,838 | 1,924 |
| 1.88.0 | 0 | 1,172 | 1,124 | 1,244 | 1,250 | 1,156 | 1,156 |
| 1.88.0 | 32 | 1,150 | 1,494 | 1,650 | 1,854 | 1,814 | 1,906 |

**All eight full-queue processes used more private memory at cycle 1,000 than at cycle 100.** Individual increases ranged from 56 to 432 KiB on stable and 304 to 524 KiB on MSRV. The differences between checkpoint medians were +188 and +412 KiB respectively. Median working sets rose by 210 and 218 KiB. No sampled private footprint in this experiment exceeded 1,976 KiB.

All 16 tests passed their in-process checks on every cycle. The bounded trace retains only the last 256 events. Each tail confirmed cycle 1,000, 9,001 data writes and 76 handles after shutdown, plus 32,000 drained calls in each full-queue run. These handle counts depend on how the harness starts.

The measurements show continued growth between the two checkpoints, with some decreases in between. The [follow-up allocation study](ALLOCATIONS.md) found only a 0–179 byte increase in outstanding Rust requests across individual full-queue runs. Native memory attribution, a plateau and leak freedom remain unproven. Keep [live qualification and release gates](../../../M8_ASSESSMENT.md#mandatory-open-gates) open.

## Reproduction

Windows 11 Pro 10.0.26300, Core i5-12400F, six cores and twelve logical processors, 15.86 GiB visible RAM, PowerShell 7.7.0, `x86_64-pc-windows-msvc`. Shared desktop with uncontrolled background activity. The eight pre-session CPU load readings ranged from 11% to 37%. Ordinary affinity was 0xFFF. The optimized test executable SHA-256 values were `144E2F6E16C3C81DE29E2D17DE5A63A44CE3BEA2A234FED9EAC3B35167A09F23` and `79B0BD14C9CF702BAE004475669F8B0AEB0C5637B0FF14EBA526A254704D7BC2`.

From the tested checkout with cached dependencies, use the following settings and build both pins first. Use separate target directories. Stop on any failure. Run one process at a time, in four rounds ordered AB, BA, BA, AB with A for stable and B for MSRV.

```powershell
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$env:CARGO_NET_OFFLINE = 'true'
$env:RUSTFLAGS = '-D warnings'
$env:RUSTDOCFLAGS = '-D warnings'
foreach ($rust in '1.100.1','1.88.0') {
    $env:CARGO_TARGET_DIR = "target/m8-dev-$rust"
    cargo "+$rust" test --offline --locked --release --lib --no-run --message-format=json
    cargo "+$rust" bench --offline --locked --bench sdk --no-run
}
```

For each session set `$rust` to the corresponding version. Start with tracing unset.

```powershell
$env:CARGO_TARGET_DIR = "target/m8-dev-$rust"
$json = cargo "+$rust" test --offline --locked --release --lib --no-run --message-format=json
$tests = @($json | ForEach-Object { $_ | ConvertFrom-Json } | Where-Object {
    $_.reason -eq 'compiler-artifact' -and $_.target.name -eq 'soundpad_sdk' -and
    $_.profile.test -and $_.executable
})
if ($tests.Count -ne 1) { throw 'Expected one optimized harness' }
$exe = $tests[0].executable
pwsh -NoProfile -File scripts/m8-profile.ps1 -Toolchain $rust
pwsh -NoProfile -File scripts/m7-bench.ps1 -Toolchain $rust
& $exe transport::windows::tests::m5_api::native_xml_round_trip_samples --exact --ignored --nocapture --test-threads=1
$env:SOUNDPAD_M7_TRACE = '1'
foreach ($case in 'interrupted_lists_release_resources_before_reconnect','full_queue_drains_without_replay_after_interrupted_lists') {
    & $exe "transport::windows::tests::m8::resource_ownership::recovery::$case" --exact --nocapture --test-threads=1
}
Remove-Item Env:SOUNDPAD_M7_TRACE
```

For the separate memory experiments, run the script in its own PowerShell process. It builds both pins offline and prints the output directory containing `recovery-memory.csv` and local logs.

```powershell
pwsh -NoProfile -File docs/reviews/evidence/m8/measure-recovery.ps1 -Cycles 100
pwsh -NoProfile -File docs/reviews/evidence/m8/measure-recovery.ps1 -Cycles 1000
```
