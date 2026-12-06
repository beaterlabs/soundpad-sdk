# M7 synthetic engineering evidence

The bundle records qualification through M7.3 and the actual M7.5 merge. All executions used synthetic fixtures. The detached comparisons and diagnostics did not alter the reviewed feature source.

| Checkpoint | Revision | Tree or role |
| --- | --- | --- |
| Accepted M6 main | `972a7bcf206d83946f70ec9fc44ada795b490374` | `32e8e7dc23d012fc92a095d092fd01b6be533be3` |
| Initial M7 implementation | `9f2f676fef68a44e4455442309ed7566f2f841c0` | `2c4b8a80d5606c76606c15ad0acbdf939ddc4b42` |
| M7.1 review follow-up | `8a9d5f9edc0373a92a0239be5e38d2183dc9acab` | `4aaf7ee85a2c45bf9ccc6a609166c645eafeb439` |
| Corrected and approved M7 HEAD | `601968306c76b84289a7e843d35b76142b597b4b` | `aa05d0746f3480303a117a9878261ad49ea6de63` |
| Qualified PR synthetic merge | `b8160380e58ab7cf4dd50d941a8d1ef1ed50170d` | Same approved tree |
| Actual two-parent merge | `3b6995f04ce5237527a0c5df933311a09a87a899` | Same approved tree, accepted M6 main first and approved feature HEAD second |

## Integrity and provenance

- [Original anchors](original-anchors.csv) are the 16 reported SHA-256 checks confirmed against originals. A `raw` hash covers the original bytes. An `lf` hash covers the original text with CRLF converted to LF. Two rows check the same benchmark input in both modes.
- [Source digest map](source-digests.csv) records the SHA-256 of retained original inputs and identifies their sanitized destinations. The original names are provenance labels. [Prior series ledger](benchmarks/m73-previous-series-checksums.csv) contains 130 verified original hashes with local paths removed. The M7.3 executable hashes were checked against the actual executables. Their [hashes, sizes and revisions](benchmarks/m73-release-builds.json) are retained separately from the [shared build inputs](harness/m73-shared-source-hashes.json).
- [Bundle manifest](SHA256SUMS) covers each retained file except the manifest itself. Hash the UTF-8 bytes after normalizing CRLF to LF, preserving any final newline. The manifest covers the sanitized copies. The original, overlay and sanitized hashes can differ because of redaction and line-ending handling. In the overlay diffs, replace a line containing only `␠` with a single ASCII space to recover blank unified-diff context. Executables, raw host data and raw diagnostic logs are outside the bundle.

## Qualification

The [retained local test summaries](qualification/local-test-counts.txt) refer to the unchanged feature on Windows. Both Rust 1.100.1 and 1.88.0 passed 242 all-target tests with five ignored, 55 lifecycle tests with one ignored, and three doctests. The extra ignored test is the benchmark, run separately through the optimized opt-in driver. Both toolchains passed locked metadata and dependency graph checks, warning-denied check, Clippy and Rustdoc, pinned formatting, Actionlint, the native unsafe source audit and offline package verification. The package had 76 entries, including 69 Rust files. The dependency-policy command initially hit a cache-lock restriction. All four policy classes passed once it could use the existing cache offline. [Review and verification scope](../../M7_RELIABILITY_SECURITY_PERFORMANCE_REVIEW.md)

The qualified PR logs are retained as sanitized excerpts for [Windows](qualification/pr-windows.txt), [Ubuntu](qualification/pr-ubuntu.txt), [macOS](qualification/pr-macos.txt) and [dependency policy](qualification/pr-policy.txt). The [actual merge verification](qualification/merge-ci.json) records job IDs, confirmed checkouts, all-targets and lifecycle counts, explicit doctests, dependency categories, and applicable regression and M7 selections. Merge and PR qualification each used attempt one. [Qualified PR CI](https://github.com/beaterlabs/soundpad-rs/actions/runs/47659815949) · [Actual merge CI](https://github.com/beaterlabs/soundpad-rs/actions/runs/47667154650)

## Reliability and FIFO

- [Historical first failures](reliability/first-failures.md), [local stress record](reliability/local-stress.txt), and [native sampling failures](reliability/recovery-first-failures.txt) retain the separate historical and demonstrated failures. Process-wide counts and ownership checks cover the sampled test processes. Per-class handles and tasks, CPU, allocation and retained-memory evidence remain open.
- [L49 phase ledger](reliability/m72-l49-phase-ledger.csv) retains 448 arm rows from 100 quiet and 12 separate CPU-pressure repetitions per toolchain. Microseconds are measured from scheduling in each arm. Outcome 2 is connect `DeadlineExceeded / NotSent` and 3 is connect `Cancelled / NotSent`. Blank fields were unobserved. The retirement phase records observed coordinator state. An explicit cancellation event exists only in the cancellation arm. [Phase summary](reliability/m72-l49-phase-summary.md)
- The [detached FIFO results](reliability/m72-fifo.txt) are separate from the committed `m7_workload` test outcomes. The overlay observes first admissions after their initial pending poll and checks unsorted first-exchange order against that ledger, in addition to the existing sorted full-transcript multiplicity checks. Each later refresh step has its own enqueue order. There were 3,000 successful scripted and 3,000 successful Windows logical calls per toolchain, with 1,100 messages per 1,000 calls. Recovery retained 100 scripted and 100 native injected cycles, plus 100 consecutive replacement sessions on one Windows client. The scripted and native fault cohorts each observed 480 writes. The native single-client series observed 101 writes over its initial generation and 100 replacements.
- The [applied FIFO and L49 diff](harness/m72-applied-fifo-l49.diff.txt), [applied phase module](harness/m72-l49-applied.rs.txt), [phase input](harness/m72-l49-phase-input.rs.txt), [overlay generator](harness/m72-diagnostic-generator.py.txt) and [diagnostic runner](harness/m72-run-diagnostics.ps1.txt) preserve the reviewed inputs. Files in `harness/` are text evidence. Relative source paths identify the detached changes. Host-specific roots in retained runner source are placeholders.

## Performance

The six [initial and M7.1 benchmark series](benchmarks/m7-local-series.csv) retain 150 numeric rows. M7.2 retains the ten [unpaired preflight rows](benchmarks/m72-preflight-unpaired.csv), plus 200 rows each for the [primary comparison](benchmarks/m72-paired-benchmark.csv), [reversed comparison](benchmarks/m72-reversed-benchmark.csv) and [same-binary control](benchmarks/m72-same-binary-benchmark.csv). Each comparison summary preserves absolute percentiles, sample counts, rates and paired interpretation under its own Rust toolchain. The M7.2 preflight parser missed a libtest line prefix. The measured rows remain recorded as preflight.

M7.3 used optimized, prebuilt Rust 1.100.1 binaries, the same Windows host, a fixed four-logical-processor affinity and identical locked dependencies and fixtures. Compilation was complete before samples. The [preregistered protocol](benchmarks/m73-protocol.md) set 16 balanced baseline/candidate pairs and 16 same-binary control pairs. All 64 planned invocations produced all 640 measurement rows. Primary cases each used 32 warm-ups and 1,000 timed observations per invocation. The bundle retains the [execution plan](benchmarks/m73-execution-plan.csv), [conditions](benchmarks/m73-conditions.txt), [quantile and throughput rows](benchmarks/m73-measurements.csv), [paired effects](benchmarks/m73-paired-effects.csv) and [absolute, paired and control analysis](benchmarks/m73-analysis.md). The archived comparison overlay diff and input hashes capture the observably different test executables and the shared fixture source. They are pinned to the two comparison revisions in the table above.

| Rust 1.100.1 case | Earlier pooled flag | M7.3 median paired p95 | Nominal 97.9% sign interval | M7.3 same-binary median p95 | Disposition |
| --- | --- | --- | --- | --- | --- |
| Native fake-pipe ping | +16.8% | −1.8% | −6.4% to +14.0% | −0.9% | Measurement variability within the tested conditions |
| Structured XML parse | +16.5% | +7.6% | −15.4% to +27.9% | −3.9% | Inconclusive |

The interval uses the fourth and thirteenth ordered paired changes and assumes independent continuous pairs. Host variation and binary layout remain possible influences. The greater-than-15% p95 review gate stays in force. [Independent review and remaining qualification](../../M7_RELIABILITY_SECURITY_PERFORMANCE_REVIEW.md)
