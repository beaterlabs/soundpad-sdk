# Structured XML qualification on Windows

## Defect and scope

On the [1743b29 baseline](https://github.com/beaterlabs/soundpad-sdk/commit/1743b29b33c57dca3751217d99f23842b9f7f389), an offline probe showed the SDK accepting six malformed replies. The cases covered a literal less-than sign in a Unicode title and an unknown field, adjacent attributes on a sound and in the XML declaration, and a whitespace reference on each side of the root. A declaration reference and a plus-prefixed hexadecimal reference were already rejected. The initial failure log SHA-256 was `12438be052eed2ae8bc602c391dc91b39ebefbc4a649cbcbe1c0b0df8941a097`. No claim that a real Soundpad build sent malformed XML follows.

The regression-only input tree was `8d9a28dfb792c1325c1c424965170a37b9e98ca8`. A first Cargo invocation placed two selectors before the harness delimiter and stopped at argument parsing on both pins. With `cargo "+$rust" test --locked --offline --lib -- m8_xml_ m5_native_mixed_calls` both pins exited 101. The portable rejection and Windows fake-pipe assertions failed. Escaped Unicode passed. Preserve those failures.

The first fix, tree `67fd2988e7465ca3733b1de5ff6563c7b3c68f46`, checked each bounded tag in a second pass. The revised fix, tree `c2188f76d6ed780af4a95851333d97d299c7a1c0`, instead checks one separator before each borrowed key and the bounded raw attribute value before normalization. Both defer an invalid exterior whitespace reference until the end of the fragment run to retain cumulative field-limit precedence. On each tree and pin, [12 focused cases](../../../TESTING.md#xml-reply-regressions) passed. Both inputs passed stable Clippy. The reviewer confirmed the pinned quick-xml 0.42.0 borrow contract, checked arithmetic, MSRV and unchanged budget and replay behavior. No unsafe access or additional dependency.

This covers [XML syntax](../../../PROTOCOL.md#xml-reply-syntax) and complete-message recovery. A malformed title returned a redacted parse failure with possible execution. The next request on the same pipe generation received exactly the escaped Unicode title and its own index. A subsequent oversized response still retired the session before replacement. This does not qualify live P09 interruption. The [request-side substitution](../../../M8_LIVE.md#wrong-file-insertion), truncated and corrupted categories, the first operator Load stop and other live findings remain open. No Soundpad endpoint, device or audio was used here.

## Timing method

Windows 11 Pro x64 on the same development PC. Initial builds and ordinary runs for the parent and first fix were on 2026-12-13 UTC. The paired studies and revised fix were on 2026-12-14 UTC. Each series uses the exact same saved parent executable per compiler. The two comparisons share the parent ordinary rows. Timing on a shared desktop is susceptible to load, binary layout and timer quantization.

Use PowerShell 7 from the checkout. In each input tree set `RUSTFLAGS` and `RUSTDOCFLAGS` to `-D warnings`. For each `$rust` in `1.100.1`, `1.88.0` set `CARGO_TARGET_DIR=target/m7-verified-$rust`. Use `cargo "+$rust" test --locked --offline --release --lib --no-run --message-format=json`. Copy the single executable with compiler-artifact target `soundpad_sdk` and test profile to a distinct private path before building another input. For each ordinary run use `& $exe --ignored --exact test_support::benchmark::m7_bench_samples --nocapture`.

For each comparison the private driver supplied the copied paths as `$executables = @{M6=$parent; M7=$candidate}` and used [m8-compare.ps1](../../../../scripts/m8-compare.ps1) unchanged from `$plan = Import-Csv` onward. In a new PowerShell process per compiler run the [64-row schedule](../m7/benchmarks/m73-execution-plan.csv) serially with affinity 15 and a 250 ms interval. Require all 25 rows, one passing benchmark and exact process handle recovery for every invocation. Compare each five-sample set and median with the original child output. Retain same-binary controls, timeouts and failed runs.

| Rust | Input | Executable SHA-256 |
| --- | --- | --- |
| 1.100.1 | 1743b29 | `D0D3AF3BAE3029C7D0C2D611511B835DA8B48BF5B1A344287D60A4B861EDDE65` |
| 1.100.1 | Whole-tag pass | `AEE87B67011BCA23442F1C8958852E703FB0575B0E22C721E69D92951EA1AE2A` |
| 1.100.1 | Attribute checks | `CFA8E263830176546C384A1EF2AD9598A6177E1F947B887489A1DE094E170220` |
| 1.88.0 | 1743b29 | `8DBD845BC174C2CED78E167484E3046F8B11CC959E5081491D24883A31E2816E` |
| 1.88.0 | Whole-tag pass | `2F99D08205C85605CE4289B39512D6489C5F1AB20FCC22066AF31C523E4B4A58` |
| 1.88.0 | Attribute checks | `1640618D04B6AE099BE2F5F38AC969E90087AFF6331BB11044512B9126065D6E` |

Each table follows the [existing paired analysis](README.md#analysis-and-threshold-review). The ordinary and paired p95 columns show medians in nanoseconds. For each of 16 blocks compute 100 × (M7-labeled median / M6-labeled median − 1) separately for the treatment and same-binary pair. Report median percent and fourth to thirteenth sorted effects, median treatment effects in each order, and counts strictly above +15%. Treat intervals as descriptive. Zero change at the 100 ns scalar resolution has limited meaning.

## First implementation

[First p95 series](xml-scan-p95.csv) with SHA-256 `d44076e434550e8a44d596f023b6c6a1507a497d85b06dbd8e491358413faeaa`.

| Rust | Case | Ordinary p95 | Paired p95 | Change [% interval] | Parent first / candidate first, % | Control [% interval] | Flags, treatment / control |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 1.100.1 | parse_scalar | 100 to 100 (+0.00%) | 100 to 100 | +0.00 [+0.00, +0.00] | +0.00 / +0.00 | +0.00 [+0.00, +0.00] | 0 / 0 |
| 1.100.1 | parse_structured | 90000 to 108300 (+20.33%) | 86850 to 97750 | +15.20 [+6.61, +27.25] | +21.11 / +13.40 | -2.96 [-13.75, +1.50] | 8 / 2 |
| 1.100.1 | parse_cap_adjacent | 3807900 to 3904700 (+2.54%) | 4072200 to 4062650 | -0.14 [-2.75, +2.22] | -0.52 / -0.01 | +0.61 [-2.73, +4.28] | 0 / 0 |
| 1.100.1 | queue_admission_batch_to_responder | 19300 to 17800 (-7.77%) | 17250 to 18100 | +5.24 [+0.00, +11.66] | +3.49 / +7.12 | +0.57 [-5.38, +6.32] | 2 / 1 |
| 1.100.1 | native_fake_round_trip | 46100 to 39000 (-15.40%) | 40400 to 39650 | -0.62 [-6.65, +3.45] | -0.62 / -2.16 | +2.47 [-3.10, +9.78] | 0 / 0 |
| 1.88.0 | parse_scalar | 100 to 100 (+0.00%) | 100 to 100 | +0.00 [+0.00, +0.00] | +0.00 / +0.00 | +0.00 [+0.00, +0.00] | 0 / 0 |
| 1.88.0 | parse_structured | 84400 to 101700 (+20.50%) | 96650 to 107750 | +13.57 [+6.08, +16.98] | +15.98 / +9.93 | +0.89 [-6.15, +7.08] | 5 / 1 |
| 1.88.0 | parse_cap_adjacent | 3963300 to 3794000 (-4.27%) | 4148500 to 4099150 | -1.40 [-4.60, +1.18] | -1.40 / -1.81 | +1.57 [-3.43, +4.34] | 1 / 0 |
| 1.88.0 | queue_admission_batch_to_responder | 16800 to 17900 (+6.55%) | 17900 to 18450 | +4.11 [-0.55, +16.28] | +11.18 / +1.97 | -1.08 [-4.35, +7.14] | 4 / 3 |
| 1.88.0 | native_fake_round_trip | 46200 to 44300 (-4.11%) | 42750 to 41800 | -1.17 [-9.29, +3.74] | -0.73 / -1.17 | -0.01 [-3.70, +4.53] | 0 / 0 |

Structured XML crossed the greater-than-15% review threshold in both ordinary comparisons. The paired median exceeded it on stable, with eight flagged treatment pairs and two flagged controls. On MSRV the median was +13.57% and the parent-first order exceeded the threshold. The candidate rescanned every attribute byte after parsing. The revised implementation removes that pass and preserves the same rejection cases.

## Revised implementation

[Revised p95 series](xml-checked-p95.csv) with SHA-256 `b6311f1407881cb991c0e0f187ba90c459aa70fd2af936c0bc1301f27d948f8a`.

| Rust | Case | Ordinary p95 | Paired p95 | Change [% interval] | Parent first / candidate first, % | Control [% interval] | Flags, treatment / control |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 1.100.1 | parse_scalar | 100 to 100 (+0.00%) | 100 to 100 | +0.00 [+0.00, +0.00] | +0.00 / +0.00 | +0.00 [+0.00, +0.00] | 0 / 0 |
| 1.100.1 | parse_structured | 90000 to 98700 (+9.67%) | 88550 to 95100 | +7.72 [+1.14, +16.10] | +8.57 / +1.73 | -2.89 [-6.38, +4.52] | 4 / 1 |
| 1.100.1 | parse_cap_adjacent | 3807900 to 4046500 (+6.27%) | 4187550 to 4192950 | -0.83 [-3.65, +5.87] | +3.37 / -1.61 | -1.66 [-5.08, +1.32] | 0 / 0 |
| 1.100.1 | queue_admission_batch_to_responder | 19300 to 17400 (-9.84%) | 18050 to 17800 | +0.86 [-5.41, +7.47] | +0.29 / +2.61 | +4.26 [-9.89, +15.70] | 1 / 4 |
| 1.100.1 | native_fake_round_trip | 46100 to 41200 (-10.63%) | 42800 to 43650 | +1.28 [-2.09, +3.41] | +1.15 / +1.28 | +4.68 [-2.36, +14.86] | 0 / 3 |
| 1.88.0 | parse_scalar | 100 to 100 (+0.00%) | 100 to 100 | +0.00 [+0.00, +0.00] | +0.00 / +0.00 | +0.00 [+0.00, +0.00] | 0 / 0 |
| 1.88.0 | parse_structured | 84400 to 105900 (+25.47%) | 97650 to 106600 | +7.69 [-2.33, +15.62] | +9.53 / +7.55 | -4.83 [-13.58, +2.07] | 4 / 1 |
| 1.88.0 | parse_cap_adjacent | 3963300 to 4147100 (+4.64%) | 4200950 to 4192250 | +1.16 [-3.67, +4.45] | -0.34 / +1.68 | +2.96 [-2.31, +5.58] | 0 / 0 |
| 1.88.0 | queue_admission_batch_to_responder | 16800 to 17900 (+6.55%) | 18700 to 18400 | -1.49 [-6.95, +9.57] | -1.24 / -2.20 | +0.36 [-4.52, +8.94] | 2 / 2 |
| 1.88.0 | native_fake_round_trip | 46200 to 44100 (-4.55%) | 42850 to 41350 | -2.92 [-5.52, -0.49] | -2.70 / -3.07 | -0.94 [-4.48, +1.44] | 0 / 1 |

The revised XML paired medians are +7.72% on stable and +7.69% on MSRV. Both orders were below +15% on both pins. Four treatment pairs per compiler exceeded it, versus one control each. The upper endpoints still extend past +15%. Preserve the revised ordinary MSRV +25.47% flag. The comparison is compatible with a real cost of validation and cannot exclude a sustained regression above the review threshold. The revised checks avoid the per-tag rescan, preserve correctness and merit draft review. Keep the historical [P10 results](P10.md), desktop variability, controlled release measurements and external profiling open. No performance exception or acceptance follows.

Both series passed all child checks including native handle return. Each CSV has 660 rows and 3,300 p95 samples including the shared ordinary parent observations. There were 256 paired invocations overall. Neither a native timing sample nor the structured microbenchmark measures live Soundpad latency.

## Qualification

Windows x64, 2026-12-14 UTC. Local gate input was the executable subset of `c2188f76d6ed780af4a95851333d97d299c7a1c0`. The documentation, timing data and this record do not change those inputs. Run from the checkout in PowerShell 7 using the two pinned toolchains, target directories and warning flags above. Stop on any failed command. For each compiler the executed checks were

```powershell
cargo "+$rust" metadata --locked --no-deps --format-version 1
cargo "+$rust" check --locked --offline --all-targets --all-features
cargo "+$rust" doc --locked --offline --no-deps --all-features
cargo "+$rust" test --locked --offline --all-targets --all-features --no-run
cargo "+$rust" test --locked --offline --all-targets --all-features
cargo "+$rust" test --locked --offline --doc --all-features
pwsh -NoProfile -File scripts/m8-windows-filters.ps1 -Toolchain $rust
cargo "+$rust" test --locked --offline --test soundpad_live authorization:: -- --test-threads=1
foreach ($case in 'mutate_encoder','mutate_parser') {
    cargo "+$rust" test --locked --offline --release --lib "protocol::tests::m8_corpus::$case" -- --exact --ignored --test-threads=1
}
pwsh -NoProfile -File scripts/m7-history.ps1 -Toolchain $rust
```

Both pins passed compilation and documentation, 271 library tests, 17 integration tests, three doctests, all 16 filters and eight authorization tests. The ordinary suite ignored 18 library and three live integration programs. Each deterministic campaign passed 100,000 generated cases on each pin. The history gate passed 100 L48, 20 lifecycle suites and ten isolated t17 runs per compiler. No live selector was invoked.

Pinned `cargo +1.100.1 fmt --all -- --check`, `cargo +1.100.1 clippy --locked --offline --all-targets --all-features -- -D warnings`, `cargo +1.100.1 deny --locked check` and `actionlint .github/workflows/ci.yml` passed. The [Apple cross-checks](../../../M8_LIVE.md#windows-preparation-gates) passed with the same check, doc and stable Clippy arguments. Both pins require native hosted checks at the final revision.

The four [PowerShell self-tests](../../../M8_LIVE.md#windows-preparation-gates), previously built endpoint helper with `--self-test` only and both `python -I scripts/m8-fixtures.py --verify-observer <basename>` controls passed. `cargo +1.100.1 package --locked --list --allow-dirty` and `cargo +1.100.1 package --locked --allow-dirty --offline` passed, with the expected repository-only test exclusion. The initial private archive checker treated its directory argument as a literal and stopped before reading the archive. Corrected that checker and verified all 87 paths and 80 source hashes on the same archive. Extracted metadata exposed only the library and benchmark. No dependency, lockfile, CI or registration policy change.

Independent review covered both implementations, including the [native test](../../../../src/transport/windows/tests/m5_api.rs), local gate counts, all six executable hashes, both datasets, all 20 timing rows and the [audio deferral](../../../M8_WINDOWS_AUDIO.md). The final record corrects a checklist table delimiter. Retain the earlier Windows timing and recovery failures. PR #12 remains a draft.
