# M8 matched synthetic p95 comparison

This additional Windows x64 comparison uses the unchanged [benchmark at the preceding checkpoint](https://github.com/beaterlabs/soundpad-sdk/blob/70104336c1525da7d64d9f0dd548c4683eb1e583/src/test_support/benchmark.rs) (Git blob `307ed9510c014e1ff5cc06ee988fe0d786325560`) at accepted main `096dbd7ca2ec3b923a5cff7090f7718f52e325a7` and [tested M8 source tree](../../../M8_COMPATIBILITY.md#source-binding-and-review) `82849a4862314232871081d49fc1a02941a58590`. It tests for a change relative to current main. It cannot resolve the earlier M6/M7 comparison on a detached harness. The original [measurements](../m7/benchmarks/m73-analysis.md) and >15% p95 review rule remain in force.

## Execution

Windows 11 Pro 10.0.26300, Core i5-12400F, 12 logical processors, x86_64-pc-windows-msvc Rust 1.100.1, PowerShell 7.7.1. The wrapper runs a fresh child at normal priority, inherited affinity 0xF and a 250 ms quiet interval. One process runs at a time after compilation. No build tools were detected at the start. This is a shared desktop and background activity was uncontrolled. Each warmed case uses five runs with 1,000 observations per run except the cap-adjacent case with 50. The full harness ran 64 times. All children passed, with exact process-handle recovery. Scripts and dataset supplement the ordinary benchmark gate.

From a checkout of `70104336c1525da7d64d9f0dd548c4683eb1e583` with an unused baseline directory, run the following in PowerShell. The [comparison driver](../../../../scripts/m8-compare.ps1) also builds or selects the exact optimized test executable from Cargo JSON. The measurement revision of the driver had the redundant `-NoTypeInformation` on Export-Csv (Git blob `72aa35a764339feb13f0d6c68a5f15f73154ef3b`). PowerShell reported it obsolete. The checked-in driver removes only this no-op. Syntax and identical CSV serialization were checked after removal.

```powershell
$env:RUSTFLAGS = '-D warnings'
$env:RUSTDOCFLAGS = '-D warnings'
New-Item -ItemType Directory -Path 'target/m7-verified-1.100.1' -Force -ErrorAction Stop
$basePath = Join-Path (Resolve-Path target).Path 'm8-perf-096dbd7'
New-Item -ItemType Directory -Path $basePath -ErrorAction Stop
git archive --format=tar -o "$basePath/base.tar" 096dbd7ca2ec3b923a5cff7090f7718f52e325a7
tar.exe -xf "$basePath/base.tar" -C $basePath
$env:CARGO_TARGET_DIR = Join-Path $basePath 'target'
cargo +1.100.1 test --manifest-path "$basePath/Cargo.toml" --locked --offline --release --lib --no-run --message-format=json
pwsh -NoProfile -File scripts/m8-compare.ps1
```

| Input | Recorded SHA-256 |
| --- | --- |
| Main test executable | `1E07BE2D71B8629D9D78C965CD0DFD8FD11808DE5E8557B9CD43C11FA881EC40` |
| M8 test executable | `0C39F366284EC73BF5F5DC3282213DC31FAA5DDCBD10F78770CD872C0BF43D03` |
| [All p95 samples](p95.csv), original UTF-8 CSV with CRLF | `3D31DA2F77471A8BCAEAF1987DD92A68C0D71D5D5BF47B7314CFD7A4B0D3DFBA` |
| Same CSV with LF as stored by Git | `78946807F38C39CFC2FA24A82688FDAB5DBFD1DABE2DAF6CFA303BAA7F5749A5` |

## Analysis and threshold review

Use the one-based invocation row from the fixed [64-row balanced schedule](../m7/benchmarks/m73-execution-plan.csv) excluding the header. In this comparison the schedule's M6 label denotes accepted main and M7 denotes the M8 candidate. The binary column selects the actual executable. All 1,600 p95 samples and 320 medians were checked against the child logs. Use the middle of each five p95 values. Group by block, case and pair, preserving the 16 treatment and 16 same-binary control pairs. For each pair compute 100 × (candidate-labeled median / main-labeled median − 1). Take the midpoint of the eighth and ninth ordered effects as the median and the fourth and thirteenth as the sign interval, nominally 97.9% for independent continuous pairs. Shared host drift and timer ties limit that interpretation.

| Case | Median main → M8 p95, ns | Paired change and interval, % | Main first / M8 first, % | Control median and interval, % | Pairs over +15%, treatment / control |
| --- | ---: | --- | --- | --- | --- |
| Scalar | 100 → 100 | 0.00 [0.00, 0.00] | 0.00 / 0.00 | 0.00 [0.00, 0.00] | 0 / 0 |
| Structured XML | 104250 → 104150 | +0.82 [−5.54, +9.46] | +1.94 / −0.68 | −3.71 [−7.34, +3.96] | 3 / 2 |
| Cap-adjacent | 4249050 → 4216350 | −0.34 [−3.89, +7.34] | −0.34 / +3.27 | −0.23 [−2.72, +5.11] | 0 / 1 |
| Queue | 19350 → 19650 | +1.20 [−9.43, +10.56] | +1.00 / +1.20 | +1.22 [−9.74, +15.05] | 3 / 4 |
| Native fake pipe | 47200 → 49200 | +5.69 [−3.76, +13.52] | +0.93 / +9.38 | +3.00 [−7.48, +14.98] | 3 / 3 |

Individual flags occurred for XML, queue and native ping, with comparable excursions in controls. The differences between median run values were −0.10%, +1.55% and +4.24% respectively. The unchanged production implementation, identical benchmark code, overlapping control intervals and both orders below the threshold provide no evidence of a sustained >15% regression in this comparison. Retain the flags. Queue control dispersion reached +15.05% at the upper endpoint. Scalar quantization precludes a precision claim. External profiling, allocation evidence, historic XML attribution, monitoring ownership and release-candidate verification stay open.

A separate reviewer reconciled all sample values, medians, intervals, order splits and threshold counts with the published schedule and dataset. The review identified an omitted directory prerequisite. The recipe now creates the candidate target from a clean checkout. The implementing agent checked the revised setup in an empty directory and reproduced the original CSV hash after reserialization. The reviewer checked PowerShell syntax and the dataset. The implementing agent ran the children and compared their logs.

## Supplemental MSRV investigation

On 2026-12-13 UTC, two ordinary Rust 1.88.0 runs of `pwsh -NoProfile -File scripts/m7-bench.ps1 -Toolchain 1.88.0` on the same Windows desktop flagged XML and the native fake pipe. The tested Rust paths correspond to [5e16d73](https://github.com/beaterlabs/soundpad-sdk/commit/5e16d7359578d6be1794fa808f90adbc84d5c49a), benchmark blob `5f688d44a0328bcfd9efbee54e16e6d028e3ed89`. These checks use the current harness and normal desktop scheduling. They are separate from the balanced main comparison above.

B began at 19:36:57, built the optimized harness and finished at 19:37:32. C began at 19:40:39, reused the build and ended at 19:40:45. The investigation retained both. From 19:45:39 UTC, run the same script 16 more times (R01–R16), with `Start-Sleep -Milliseconds 250` before each call. Verify the SHA-256 of the executable selected by `cargo +1.88.0 test --locked --release --lib --no-run --message-format=json` before the series and after each call. It stayed `232197aab4a6c1c66f04b06b1cc957cb42b696a948d095d97dd858225d403316` with a modification time of 19:37:25.791 UTC. B and C did not individually hash the binary at invocation. Each of 18 processes reported 80 → 88 → 80 handles.

The [90 rows](msrv-p95.csv) contain all 450 p95 samples in nanoseconds. Take the median of each five, compute the change as 100 × (C / B − 1) and count repeat medians strictly above 1.15 × B. The repeat midpoint is the mean of sorted positions eight and nine. An independent reviewer verified the numbers against all 18 session logs.

| Case | B → C, ns | Change | Repeat median [min, max], ns | Repeats above B by >15% |
| --- | ---: | ---: | ---: | ---: |
| Scalar | 100 → 100 | 0.00% | 100 [100, 100] | 0 |
| XML | 97,300 → 116,600 | +19.84% | 106,400 [89,000, 128,300] | 5 |
| Cap-adjacent | 3,952,300 → 4,171,000 | +5.53% | 4,219,900 [3,964,600, 5,286,900] | 3 |
| Queue | 21,500 → 18,400 | −14.42% | 22,000 [17,300, 30,600] | 3 |
| Native fake pipe | 45,200 → 52,300 | +15.71% | 46,950 [42,200, 61,100] | 2 |

XML and pipe repeat medians were 9.35% and 3.87% above B. Both original flags stand. The repeat series demonstrates variability with the same harness. It cannot establish or exclude a revision-specific regression. Keep the greater-than-15% investigation rule, historical XML finding, isolated measurement and release obligations open.
