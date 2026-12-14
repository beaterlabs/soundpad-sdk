# M8 engineering qualification on Windows

**2026-12-14 UTC.** Inputs at [32a9142](https://github.com/beaterlabs/soundpad-sdk/commit/32a914242affef21bec0814579da43f6679b7a37), tree `fda3ef7efa6e4b2f6a540d8c0ad9190c975e442a`, over the [previous checkpoint](REVIEW.md). Windows 11 x64 build 26300. The [Steam report](../../../M8_LIVE.md#fresh-steam-baseline-and-handle-classes) is separate. The [proposal](../../../M8_ASSESSMENT.md#staged-engineering-decision) keeps the release gates open.

## Defects and review

An independent review compared [Leppsoft's API](https://www.leppsoft.com/soundpad/en/rc/), [reference implementation and Javadoc](https://www.leppsoft.com/soundpad/files/rc/SoundpadRemoteControl.java) and [changelog](https://www.leppsoft.com/soundpad/en/changelog/) with the descriptors, method signatures, wrapper IDs, argument order, version sections, trial flags and matrix. All 58 forms across 53 wire names agreed. This is a static comparison. No new interpretation of path encoding, category truncation, search, UI focus, reply order or delivered mutations follows.

On the original implementation at `6d96a5c` with the new assertions, `cargo +1.100.1 test --locked --offline --lib -- pre_spawn_release borrowed_validation_precedes protocol::tests::encoding --test-threads=1` yielded ten passes and three failures. An earlier invocation placed the additional filters before the argument separator and Cargo ran no tests. The corrected selection passed all 13 after the fixes.

- **DOS device aliases.** The encoder produced a frame for `NUL .wav`. The public wrapper reached a full queue and returned QueueFull. The shared lexical validator now applies discovery's stricter alias set before admission to all three insertion forms. Verified typed validation, definitely unsent, zero queue change and unchanged mock transcript. Added near-miss names and excluded reserved components from generated valid paths. Percent handling remains discovery-specific. This deliberately rejects additional spellings. ASCII remains the default. No alias was submitted to a live application.
- **Pre-spawn settlement.** Dropping a generation reservation after a cleanup deadline cleared ownership without a timestamp. A late poll returned success after timeout. The same locked release records both reservation drop and owner exit, including a retiring reservation. Both paths preserve the earlier deadline error and allow a later deadline after release. Sticky poison still takes precedence. This deterministic coordinator regression does not explain historical timing failures.
- **Metadata.** Corrected the Cargo repository and packaged README links to the canonical private repository. No dependency, lock, public method, FFI, registry enablement, release state or workflow change.

Independent review approved these changes, the native parser optimization, the measurement harness, the specifications, the exact 56-test transport filter and all 48 timing summaries. A separate reviewer approved the private guarded observations after the corrections recorded in the live report.

## Native XML measurement

The Windows owner polled a native event at every parser checkpoint, including field processing. The sole production signal sets the generation's sticky flag first. Inside the parser the owner now checks that atomic flag and the deadline at the same checkpoints. Event checks remain on both sides of parsing and in native I/O. The existing post-parse cancellation, deadline, malformed frame, retirement, queue and no-replay tests remain enabled. The portable XML parser and validation budgets did not change.

[Measurements](native-xml.csv) use the [dedicated test](../../../TESTING.md#retained-steam-projections) and identical 147,011-byte replies. Build both release test executables with `cargo "+$rust" test --locked --offline --release --lib --no-run --message-format=json`. A used the same source with the previous event check in the inner closure. B used the committed implementation. The respective engine blobs start with `1ad54cd` and `82898d6`. The four harness SHA-256 prefixes in stable A/B then MSRV A/B order were `d933b0b1`, `d71a58cd`, `ccb9a5b4`, `d0a17449`. One stable A smoke run preceded the fixed comparison.

Run each prebuilt executable once per letter with the exact ignored test selector. One connection per process, 12 warmups, then 100 samples. The order on each compiler was AB, AA, BA, BA, AA, AB, BA, AA, AB, AB, AA, BA. Each change below is the median of paired percentage changes, B relative to A, or second relative to first for AA. The two latency columns are medians of the eight treatment summaries per variant.

| Rust | A p95 ms | B p95 ms | Paired p95 | A first | B first | AA control |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1.100.1 | 3.500 | 1.967 | −43.30% | −48.25% | −41.67% | +1.64% |
| 1.88.0 | 3.232 | 2.006 | −41.78% | −43.17% | −39.84% | −4.62% |

All sixteen treatment pairs improved. This measures a 1,200-entry fake-pipe round trip on this desktop. It does not measure Soundpad latency, ordinary scalar calls or a general improvement in portable XML parsing.

## Ordinary benchmarks and resources

Run `pwsh -NoProfile -File scripts/m7-bench.ps1 -Toolchain $rust` and `pwsh -NoProfile -File scripts/m8-profile.ps1 -Toolchain $rust` separately. Each pin passed all 25 rows and five whole-child workloads. Both benchmark processes had 81 handles before, 89 connected and 81 settled. The [samples](stage-samples.csv) preserve the ordinary p95 values in nanoseconds. The table shows medians against the [prior ordinary checkpoint](REVIEW.md#results).

| Case | Stable prior → now | MSRV prior → now |
| --- | ---: | ---: |
| Scalar | 100 → 100 | 100 → 100 |
| Structured | 91,500 → 94,100 | 94,500 → 106,500 |
| Cap adjacent | 4,191,500 → 3,929,700 | 3,885,200 → 3,829,400 |
| Queue | 17,500 → 17,000 | 22,900 → 20,200 |
| Native ping | 43,400 → 42,800 | 45,100 → 40,700 |

No updated five-run median crossed +15%. Individual tails did, including the 26,600 ns MSRV queue sample. Its other four rows ranged from 17,600 to 23,000 ns. The prior [paired controls](REVIEW.md#results) and this unchanged queue workload support retaining the investigation without changing admission or timeouts. There is no sustained queue improvement claim. Retain all older flags and candidate profiling requirements.

| Child | CPU ms stable / MSRV | Maximum sampled private bytes stable / MSRV | Peak sampled handles stable / MSRV |
| --- | ---: | ---: | ---: |
| Scalar | 218.75 / 187.5 | 958464 / 1007616 | 73 / 73 |
| XML | 796.875 / 843.75 | 1970176 / 2002944 | 73 / 74 |
| Large text | 937.5 / 937.5 | 34582528 / 34623488 | 73 / 73 |
| Queue | 343.75 / 343.75 | 1880064 / 1851392 | 73 / 73 |
| Pipe | 1046.875 / 1062.5 | 1814528 / 1970176 | 82 / 82 |

These include the harness and teardown. Process snapshots can miss peaks. They cannot identify allocations or prove the lifetime of a particular resource.

## Windows monitoring

The requesting Beaterlabs maintainer accepted responsibility for the series and first-failure disposition. The first [weekly session](../../../TESTING.md#m7-manual-reliability-monitoring) ran from 07:56:02 to 07:59:21 UTC on the reviewed source. Both test executables were prebuilt in separate targets. No concurrent compilation, live calls or pressure workloads. Initial whole-host CPU readings were 17% and 8%. Synthetic pipes were isolated. Lifecycle retained ordinary parallelism.

For each pin, `pwsh -NoProfile -File scripts/m7-history.ps1 -Toolchain $rust` passed 100 L48, 20 lifecycle suites of 59 and ten isolated t17 executions. With `SOUNDPAD_M7_TRACE=1`, the documented exact L49 selection passed 100 times per pin, one pass per invocation. The same prebuilt harness passed two `m7_workload` and four `m7_recovery --show-output` tests per pin. The harness SHA-256 prefixes were `13291a0e` and `1dbca3c4`. The private trace SHA-256 was `736d65ff7bdce040abab0c2ad629dde2adddeca2c829ced7001affbe7ab68fb4f`.

Weeks two through four are scheduled locally for December 21 and 28, 2026 and January 4, 2027, subject to device availability and quiet conditions. Preserve the first failure and wait for maintainer disposition. No compressed catch-up. The candidate session remains separate. A clean run cannot attribute historical L48, L49, t17, replacement ping or MSRV filter failures.

## Local gate record

Set `RUSTFLAGS` and `RUSTDOCFLAGS` to `-D warnings`, separate target directories per compiler and use both Rust 1.100.1 and 1.88.0. All checks below passed on the executable inputs of the reviewed source.

- Run the [previous gate commands](REVIEW.md#gate-record) for metadata, locked offline all-target check, documentation, all-target no-run and execution, explicit doctests, 16 Windows filters, authorization controls and the two ignored release corpus selections. Each pin passed 278 library tests, 17 integration tests, three doctests, eight authorization controls and 100,000 mutations per corpus. Ordinary library and integration runs ignored 19 and three tests respectively. The additional ignored case is the synthetic timing test. Filter counts were 46 protocol, 56 transport, 59 lifecycle, 65 wrapper, four M5 native, 11 discovery, three discovery FFI, 22 capability, three M6 native, two source audits, three watchdog, five limit, two workload, four recovery, three prolonged and 28 M8.
- Both pins passed the [three exact projections](../../../TESTING.md#retained-steam-projections), `cargo "+$rust" test --locked --offline --lib --features quick-xml/escape-html rejects_dtd_external` and the [Apple cross-checks](../../../M8_LIVE.md#windows-preparation-gates) without installing anything. Pinned fmt and Clippy passed with warnings denied. The cross-build does not qualify a native runner.
- Stable passed the [auxiliary fmt, compilation and Clippy checks](REVIEW.md#final-local-verification) and Actionlint. Cargo initially could not find the scanner. Using the existing cargo-deny 0.22.3 on PATH, `cargo +1.100.1 deny --locked check` and `cargo +1.100.1 deny --manifest-path fuzz/Cargo.toml --config fuzz/deny.toml --locked --offline check` passed all four categories.
- The five PowerShell self-tests used `pwsh -NoProfile -File scripts/$name.ps1 -SelfTest` for m8-baseline, m8-saved-list, m8-windows-filters, m8-handle-window and m8-recovery. The pinned endpoint helper's offline self-test and `python -I scripts/m8-fixtures.py` with `--verify-observer` and `--verify-latin-pair` on the retained corpus passed. No new audio stream.
- On clean 32a9142 both pins passed `cargo "+$rust" package --locked --list`, `cargo "+$rust" package --locked --offline` and locked offline metadata on the extracted manifests. Both archives had 87 entries, exact revision, 80 matching Rust file hashes, canonical repository, publishing disabled and only library and benchmark targets. The expected warning records exclusion of the checkout-only integration test. `git diff --check` passed. The [draft checks](https://github.com/beaterlabs/soundpad-sdk/pull/12/checks) track hosted runs separately.
