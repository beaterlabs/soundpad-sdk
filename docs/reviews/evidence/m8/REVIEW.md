# M8 engineering follow-up

Windows 11 Pro x64, 2026-12-14 UTC. The reviewed input is [aa9ce84](https://github.com/beaterlabs/soundpad-sdk/commit/aa9ce846caf218e655e95042af455455a57f2dce), tree `8ef084e41c189e079a5938779434274cfc181caa`, over [ead8bab](https://github.com/beaterlabs/soundpad-sdk/commit/ead8bab4511b2851d5046b9d91a62b95f38345f1). This follow-up adds evidence only. See the [assessment](../../../M8_ASSESSMENT.md) for the gate decisions. No live endpoint or audio action was performed.

## Reproduction and independent review

Use `RUSTFLAGS` and `RUSTDOCFLAGS` set to `-D warnings`, `CARGO_TARGET_DIR=target/m7-verified-$rust` per compiler. The stable baseline with new assertions, before the associated corrections, failed the first three and then the next three cases below. The Windows test overlay added the busy hold, deadline cancellation observer and synthetic preparation failure. Each regression used ordinary public client calls, a private fixture or the internal boundary under test.

```powershell
cargo "+$rust" test --locked --offline --lib --features quick-xml/escape-html -- rejects_dtd_external l64_detached support_denial_error_redaction l65_busy l66_deadline t28_post l67_panicking
```

| Selector | Original failure or additional coverage |
| --- | --- |
| L64 | A wake panic escaped the interruption loop. Later coverage also forces the panic payload destructor to unwind. |
| Product redaction | Direct and wrapped Debug leaked the server marker. Explicit access and Display preserve it. |
| XML | A downstream feature admitted an HTML entity. Extra cases cover category names and discarded fields. |
| L65 | Timeout instead of PipeBusy when publication was held. No extra grace period was added. |
| L66 | Cancelled instead of Timeout after the deadline signalled the native token. Require the hook to observe cancellation and return Write with zero submissions. |
| T28 | Io at Write, code 6, MayHaveExecuted despite no WriteFile call. Prep failure now yields NotSent. |
| L67 | Added after second review. A worker unwinds while shutdown waiters are registered. Check an ordinary waiter, panicking wake, panicking final waker destructor and repeated shutdown. No deliberate process abort on a vulnerable build. |

Independent Codex review identified these issues, reconciled all 58 forms, checked the special-character mapping against .NET and verified all twelve external fuzz dependency checksums. A second pass required independent wake and destructor isolation, a stronger L66 assertion, an exact fuzz oracle and separate policy checks. The reviewer signed off on the final implementation, including FFI reclamation, delivery certainty, cancellation, ownership and the final L67 wake/drop bits. No approval of release or of the live compatibility gaps follows.

During development, two new tests initially used incorrect category accessors and an unqualified error type. The test sources were corrected before reproductions. The first fuzz check needed the locked crate downloads and an explicit structured model module path. The first fuzz policy check rejected NCSA and an absent harness license. See the [isolated license record](../../../DEPENDENCIES.md#checkout-only-fuzz-workspace). The advisory scanner required a writable advisory lock and global configuration arguments. Apple Clippy rejected a no-op test waker on the intermediate input. Its replacement verifies that both wake and destruction ran. Comparing a previous archive against newer sources correctly reported changed Rust hashes. Only matching clean archives count.

The [text regression](../../../../src/client/tests/m5_wrappers.rs) asserts the exact 30-byte RC-45 Windows-1252 frame. Independent Python strict encoding reproduced SHA-256 `84e3541e7d0b59af0ed43a10666d82cb7747b5eaca650a412d9f2807e5261b01` from the earlier independent request and verified all 27 special bytes. This is a byte comparison only. No inference about RC-11 or path decoding follows.

## Historical interpretation

On both pins the [manual monitoring](../../../TESTING.md#m7-manual-reliability-monitoring) step 2 command with `SOUNDPAD_M7_TRACE=1` passed 100/100 on each prebuilt debug executable listed below. Require exactly one passing test per process. Both preserved the two-second barrier, 150 ms connect deadline, strict caller return before 225 ms, 250 ms retirement delay and cancellation arm. No other local compilation during those series. The Windows fake-pipe tests still check ready signals, retirement fences, exact no-replay ledgers and return to the same handle count.

L65 demonstrates that a busy open can be reported as a timeout at the async deadline. L66 demonstrates that an internally cancelled submission can have the wrong error kind. Neither mechanism explains an elapsed-time assertion in L49, and the old replacement ping trace lacks the error kind, delivery evidence and write count needed to implicate either. The controlled holds change one ordering at a time. They do not reconstruct hosted scheduling.

Keep the [L48, L49 and t17 first failures](../m7/reliability/first-failures.md), separate [hosted caller elapsed and cycle-four ping failures](../../../M8_LIVE.md#windows-first-failures-at-5e16d73) and [MSRV filter exit](../../../M8_LIVE.md#windows-filter-failure-and-capture-correction). No broad retries, timing changes, tolerance for handle drift or replacement commands were added. Local repetition cannot substitute for the named owner's four weekly windows or disposition.

## Timing protocol

Use the [XML study](XML.md#timing-method) procedure and identical benchmark blob `5f688d44a0328bcfd9efbee54e16e6d028e3ed89`. Substitute the previously hashed **attribute checks** executables for the parent. Compare against the new release-mode test executables. This tests the incremental changes including the resolver, queue and native transport paths. It does not repeat the discarded whole-tag implementation or the historical M6 experiment.

On the same i5-12400F desktop, run each ordinary parent and candidate once per pin, then the [64-invocation plan](../m7/benchmarks/m73-execution-plan.csv) in a fresh PowerShell 7 process per pin with affinity mask 15. Use the [driver](../../../../scripts/m8-compare.ps1) from the plan import onward with M6 and M7 labels mapped to the saved parent and new candidate respectively. No simultaneous builds. Stop on failed tests, changed affinity, missing samples or handle mismatch. Treat the shared desktop, scheduling and executable layout as confounders.

| Compiler | Debug harness SHA-256 for focused L49 | Candidate release harness SHA-256 |
| --- | --- | --- |
| 1.100.1 | `F0FE8E77EEA38104462A093DF95DB45E059E5DFCC7EFA7EF47D17BDE74C96E87` | `6021B166D90312C9905ED5C45AEE097445B74267DD3D9AAD9ABCCAA8DD3E733D` |
| 1.88.0 | `4900D5A116CDBD3E7B22277B8620905613E18519BE024F6A8220C56B6570DAB9` | `AAD2D79680A6C1934F571163C3CF758B4ADB52ED0B59FFF65FC0279A2646C2E4` |

## Gate record

The Windows review checkpoint before the final L67 destructor assertions passed 277 library cases, 17 checkout-only integration cases and three explicit doctests per pin. Eighteen library and three live integration cases were ignored. The 16 filters include 46 protocol, 55 transport, 59 lifecycle, 65 wrapper, four native API, both unsafe-source audits and 28 M8 tests. The workload and recovery checks include both backends, three 1,000-call schedules, the 100-cycle cohorts and the single-client generation test. Both pins passed the eight authorization controls and both 100,000-case mutation campaigns. The stress script passed 100 L48, 20 lifecycle suites and ten isolated t17 per compiler. The four PowerShell self-tests and two offline observer controls from the [prior gate list](XML.md#qualification) passed. The dedicated Apple cross-target check exposed the subsequent L67 lint above.

The final head and synthetic merge results belong on [draft #12](https://github.com/beaterlabs/soundpad-sdk/pull/12). Verify exact head, base, tree and changed files. Distinguish native Ubuntu, Windows and macOS, both dependency scans and each [bounded fuzz job](../../../TESTING.md#bounded-synthetic-campaigns). A successful CI run covers neither live testing nor release acceptance.

Use the same warning flags and target directories for the final local checks. Run the [regression selection](#reproduction-and-independent-review) as well as the following for each pin in PowerShell 7.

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

Stable fmt, default Clippy with warnings denied, Actionlint, `cargo +1.100.1 deny --locked check` and `cargo +1.100.1 deny --manifest-path fuzz/Cargo.toml --config fuzz/deny.toml --locked --offline check` passed during review. The fuzz workspace passed its own locked check, fmt and Clippy on Windows. The SDK graph, lock and deny policy are unchanged. Repeat the [Apple cross-checks](../../../M8_LIVE.md#windows-preparation-gates) and stable `cargo package --locked --list` and `cargo package --locked --offline` on clean HEAD. Verify archive membership, VCS revision, source hashes and extracted metadata. Do not include the fuzz crate, integration suite or live fixtures.

## Final local verification

The first MSRV compilation log ended during `test --no-run` without a result. The complete rerun on Rust 1.88.0 passed. On the final SDK inputs at `aa9ce84`, both pins passed metadata, compilation, the same 277 library, 17 integration and three documentation tests per pin, seven focused regressions, all 16 filters, eight authorization checks, both 100,000-case synthetic campaigns and the 100/20/10 stress series above. The same 18 library and three integration tests remained ignored in ordinary runs. Both Apple ARM64 cross-checks and documentation builds passed, as did stable Apple Clippy. Cross-compilation leaves the native gate in place.

The extended stable all-target check of the auxiliary workspace failed because Cargo built an implicit library benchmark with `cfg(test)`. That imported the SDK property tests without their SDK-only `proptest` dependency. An isolated manifest pointing at the same three source paths compiled with `bench = false` on the auxiliary library. [f6fec7c](https://github.com/beaterlabs/soundpad-sdk/commit/f6fec7c6d34e0f643190d8f71bfcb4be9d32c87b) makes that separation explicit and adds the stable Linux compile and lint checks. SDK property tests, benchmark, both nightly targets and both lockfiles are unchanged. The following passed on the corrected inputs.

```powershell
actionlint .github/workflows/ci.yml
cargo +1.100.1 fmt --manifest-path fuzz/Cargo.toml --all -- --check
cargo +1.100.1 check --manifest-path fuzz/Cargo.toml --locked --offline --all-targets
cargo +1.100.1 clippy --manifest-path fuzz/Cargo.toml --locked --offline --all-targets -- -D warnings
cargo +1.100.1 deny --manifest-path fuzz/Cargo.toml --config fuzz/deny.toml --locked --offline check
cargo +1.88.0 check --manifest-path fuzz/Cargo.toml --locked --offline --all-targets
git diff --exit-code -- Cargo.lock fuzz/Cargo.lock
```

A fresh independent review approved the implementation and auxiliary correction. The reviewer checked all 3,300 values against 132 child logs, handle returns, ten timing summaries and both 100-run L49 series. The plan now distinguishes the choice of Linux CI jobs from the operator's authorization to update the draft. No live qualification or release approval follows from that review.

## Results

The [sample file](review-p95.csv) has 660 rows, each containing all five child p95 samples in nanoseconds and their median. SHA-256 is `7337ef1c07d80ae666ba226c3e1b57a82106451a602ea0873f84d4b4d8b0d1e8`. All 132 processes passed with exact handle return. Verified each CSV row against the child logs. For each block and case use 100 × (M7 / M6 − 1) on the two run medians. Report the median of 16 changes and the fourth to thirteenth sorted changes. The order split uses the parent-first and candidate-first subsets. The final column counts individual changes strictly above +15% in treatment and control.

| Rust | Case | Ordinary p95 | Paired p95 | Change [% interval] | Parent first / candidate first, % | Same-binary control [% interval] | Flags |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 1.100.1 | parse_scalar | 100 to 100 (+0.00%) | 100 to 100 | +0.00 [+0.00, +0.00] | +0.00 / +0.00 | +0.00 [+0.00, +0.00] | 0 / 0 |
| 1.100.1 | parse_structured | 135700 to 91500 (-32.57%) | 97650 to 98650 | -2.17 [-6.63, +4.57] | -0.20 / -4.48 | -2.20 [-11.84, +0.61] | 1 / 0 |
| 1.100.1 | parse_cap_adjacent | 4203200 to 4191500 (-0.28%) | 4128950 to 4085700 | +1.59 [-4.17, +7.99] | -2.03 / +6.97 | -0.53 [-4.43, +2.25] | 1 / 0 |
| 1.100.1 | queue_admission_batch_to_responder | 17000 to 17500 (+2.94%) | 18150 to 17750 | -3.75 [-8.84, +3.98] | -1.89 / -4.34 | -1.07 [-14.42, +4.76] | 2 / 2 |
| 1.100.1 | native_fake_round_trip | 42000 to 43400 (+3.33%) | 42550 to 44300 | +2.38 [+0.47, +8.40] | +6.15 / +0.77 | -0.24 [-4.63, +4.36] | 1 / 0 |
| 1.88.0 | parse_scalar | 100 to 100 (+0.00%) | 100 to 100 | +0.00 [+0.00, +0.00] | +0.00 / +0.00 | +0.00 [+0.00, +0.00] | 0 / 0 |
| 1.88.0 | parse_structured | 103500 to 94500 (-8.70%) | 102500 to 103950 | +0.48 [-1.74, +3.04] | +0.05 / +0.76 | -1.43 [-8.29, +9.01] | 1 / 0 |
| 1.88.0 | parse_cap_adjacent | 4151900 to 3885200 (-6.42%) | 4252450 to 4245000 | +1.98 [-3.90, +6.57] | -2.33 / +4.44 | +2.34 [-5.57, +5.73] | 0 / 0 |
| 1.88.0 | queue_admission_batch_to_responder | 18000 to 22900 (+27.22%) | 18000 to 18100 | -0.83 [-4.58, +5.81] | +0.01 / -3.27 | +1.67 [-5.67, +4.19] | 3 / 1 |
| 1.88.0 | native_fake_round_trip | 45500 to 45100 (-0.88%) | 43200 to 42550 | -1.77 [-6.94, +3.59] | -0.26 / -2.77 | -1.65 [-4.34, +2.38] | 0 / 0 |

**Investigated MSRV queue flag.** The ordinary +27.22% change did not persist across the preplanned paired measurements. The median was −0.83%, both orders were within 3.3% of zero and three treatment pairs exceeded +15% versus one control. Retain that tail risk. The stable queue also varied, with two flags in each group. The measured path uses ping, so these timings cannot characterize encoding long names. No pacing, timeout or queue change follows.

The ordinary stable XML decrease of 32.57% also shrank in paired measurements. XML changes of −2.17% and +0.48% provide no evidence of a sustained incremental regression above 15% in this series. Stable native ping rose 2.38% with a positive descriptive interval. MSRV native ping fell 1.77%. The stable cap-adjacent and native cases each retained a single flag. No paired median, order median or upper treatment endpoint crossed +15%. This comparison cannot resolve historical XML attribution, quantify scalar deltas below timer resolution, establish allocation counts, replace controlled release profiling or show live Soundpad latency.
