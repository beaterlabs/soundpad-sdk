# M8 compatibility qualification

**In progress, 2026-12-14 UTC.** No build is fully qualified for release. The accepted baseline is [M7 main](https://github.com/beaterlabs/soundpad-sdk/commit/096dbd7ca2ec3b923a5cff7090f7718f52e325a7) at `096dbd7ca2ec3b923a5cff7090f7718f52e325a7`. The [checkpoint](https://github.com/beaterlabs/soundpad-sdk/pull/12) and later evidence are identified by revision below. Final-revision qualification remains open.

**Latest evidence** is in [the populated Steam report](M8_LIVE.md). Its [dedicated-profile authorization](M8_LAB.md#current-authorization) supersedes the earlier read-only and saved-list conditions for that session. The rest of this document preserves the earlier checkpoints, their original limitations and reusable commands.

The operator identified Steam paid and authorized read-only library and UI queries on a disposable list. One running instance had file and product version 4.0.35. The client reported product 4.0.35, RC 1.1.2 and non-trial on Windows 11 Pro 10.0.26300 x64, ordinary user context. The endpoint and trial flag cannot authenticate the peer or establish distribution. An initial count query supplied the zero-count expectation, so those first checks establish consistency only. The [later session](#independent-count-and-read-only-observations) had an operator-confirmed visible count before RC inspection. No private text, paths, icon data or raw frames are retained here.

## Completion checklist

On 2026-12-18 both Rust versions passed [closed-endpoint checks, identity after an operator restart and recovery after a local status response limit](M8_LIVE.md#restart-and-status-recovery). This window did not test an in-flight server exit, library persistence or playback.

See the [completion assessment](M8_ASSESSMENT.md) for the current engineering and release decisions. Historical tables retain their original test conditions.

| Status | Evidence and outstanding work |
| --- | --- |
| Passed for the tested cases | [Steam paid 4.0.35, RC 1.1.2](M8_LIVE.md) including [fresh retained inventory and sustained checks](M8_LIVE.md#fresh-steam-baseline-and-handle-classes), the 1,200-entry control, split UTF-8 response, nested projections, P02 absence and persistence of 1,202 entries after restart. The SDK child [returned to baseline](M8_LIVE.md#p08-resource-attribution) in ten synthetic sessions per pin. [XML reply and next-message checks](TESTING.md#xml-reply-regressions) passed on synthetic data. |
| Failed or stopped | [Wrong file after acknowledgement](M8_LIVE.md#wrong-file-insertion), Unicode path rejections, category corruption and truncation, initial order and timing assumptions, unverified search effect, live interruption attempts, [handle cutoff](M8_LIVE.md#scratch-copy-and-handle-stop) and [Windows filter failure](M8_LIVE.md#windows-filter-failure-and-capture-correction). The [I-36 comparison](M8_LIVE.md#load-verification) matched the marked inventory. File replacement and the guard stop after the first Load leave reopening unresolved. The [passive window](M8_LIVE.md#passive-follow-up-after-load) stayed at 939 handles against the 845 ceiling. Preserve the earlier [hosted failures](M8_LIVE.md#windows-first-failures-at-5e16d73). |
| Pending | Steam attempted 19/19 queries and 19/39 mutations, including [I-36](M8_LIVE.md#saved-list-trial). [20 audio forms](M8_MUTATIONS.md#isolated-audio-qualification) await live qualification. Keep never-saved and modal variants separate. Reconcile failed variants, finish P02–P14 and final-revision checks, resolve resource and p95 findings, qualify builds and close ADR 0002. |
| Externally blocked | Need an [isolated audio lab](M8_WINDOWS_AUDIO.md) with both lines independently verified under current criteria. Registry sources remain disabled. [Draft CI](https://github.com/beaterlabs/soundpad-sdk/pull/12/checks) records native macOS and the bounded Unix nightly fuzz results separately from live qualification. |
| Deferred | Standalone paid and trial each have 0/58 live observations. Both need independently provisioned sessions before any future support claim. The [first release target](M8_ASSESSMENT.md#staged-engineering-decision) covers one paid Steam build. |

## Live form coverage

This table records the **empty, read-only checkpoint**. Each range is inclusive. A result applies only to the stated condition. The [API matrix](API_COVERAGE.md) defines the additional scenarios for each row. Both standalone builds require separately identified, pre-provisioned environments.

| Cases | Steam paid 4.0.35 | Standalone paid | Standalone trial | Still needed on Steam |
| --- | --- | --- | --- | --- |
| I-18 | Count 0 | Unavailable | Unavailable | Compare a subset with All sounds |
| I-19–I-22 | Idle position, duration, recording position and peak all 0 | Unavailable | Unavailable | Active playback, pause, seek, timed capture and signal level |
| I-23–I-25 | Empty full list, suffix from 2, ranges 2–2 and 2–3 | Unavailable | Unavailable | Singleton, populated order and endpoints, independent contents and large responses |
| I-26–I-28 | Title 8 bytes, status bar initially 0 bytes and later 0 or 16 bytes, stopped | Unavailable | Unavailable | Changing and status-like text, playing, paused and seeking states |
| I-29, I-30, I-41, I-58 | Product and RC matched, ping acknowledged, trial flag 0. Refresh and direct queries agreed. | Unavailable | Unavailable | Final candidate repeat, loss and recovery |
| I-37, I-38 | Volume 29, mute flag 0 | Unavailable | Unavailable | Levels 0, 37 and 100, explicit mute vs zero |
| I-53, I-54 | Two roots. First root and direct category agreed for all four flag pairs. | Unavailable | Unavailable | Nested and populated categories, optional fields and stale indexes |
| I-01–I-17, I-31–I-36, I-39–I-40, I-42–I-52, I-55–I-57 | All 39 mutations withheld | Unavailable and withheld | Unavailable and withheld | Explicit authorization, protected fixtures, observable effects, isolated routes and cleanup |

The integration target reconciles the 58 U/W/I mappings and 19 Q identifiers. The scripted client checks the exact read-only descriptor set and all four direct category requests. These checks do not imply that any mutation was executed live. For trial I-31–I-33 and I-46, preserve SDK enforcement and distinguish a local denial from an observed server rejection. See the [source observations and provisional rules](PROTOCOL.md#m8-preliminary-observations-on-2026-12-13).

## Probe evidence and limits

### Message boundaries, opening and recovery

P01 used message type `0x4`, message-read mode `0x2`, 262,144-byte inbound and outbound server buffers and one instance observed on the initial open. Identification and Anonymous QoS both succeeded. The following sequence passed on each toolchain. The native probe checked total bytes and read counts. A separate instrumented run recorded each completion. **M** means a partial read with more data, **F** means a final read. Numbers are bytes per completion.

| Sequence | 1-byte buffer | 32-byte buffer | 4,096-byte buffer |
| --- | --- | --- | --- |
| RC-30 | 4 × 1 M, 1 F | 5 F | 5 F |
| RC-29 | 5 × 1 M, 1 F | 6 F | 6 F |
| RC-58 | 1 F | 1 F | 1 F |
| RC-41 | 4 × 1 M, 1 F | 5 F | 5 F |
| RC-18 | 1 F | 1 F | 1 F |
| RC-23 | 51 × 1 M, 1 F | 32 M, 20 F | 52 F |
| RC-29 immediately after XML | 5 × 1 M, 1 F | 6 F | 6 F |

P02 initial opens in buffer order took 380/215/200 µs on Rust 1.100.1 and 390/157/168 µs on 1.88.0. A second connection while the first remained open succeeded in 183 and 179 µs respectively. The first still answered ping after the second retired. An initial absence of a running process is insufficient evidence of an absent pipe. Busy, denied, absent, startup and termination transitions remain live gaps. P09 restart, loss and recovery require a controlled interruption and authorization. Synthetic failure and recovery results remain separate.

### Grammar, data and versions

- **P03, P05 and P06** have synthetic coverage. Quoted input, actual Unicode round trips, search and category length ramps require controlled data or state changes. Keep the existing quoting, path and size rules.
- **P04 and P10** returned a 52-byte `Soundlist` for full, suffix and 2–3 range queries. Both category getters returned `Categories` with `Category` elements. First category fields included `index`, `type`, `name`, `hidden` and, on request, `icon`. With icons off/on, tree sizes were 172/2,804 bytes and category 1 was 131/1,303 bytes. The first icon had 1,164 characters, a base64 alphabet and PNG-like prefix. Contents were neither decoded nor logged. Requesting sounds produced no sound children. Preserve unknown presence for this case. Real payloads above 4 KiB and 64 KiB, 1,200 paid entries, nesting, join keys, origins and reorder/remove behavior remain open.
- **P07** observed decimal zero for the idle time and peak readings, false flags, a seven-byte stopped state and a complete empty status-bar response. In a separate lab copy, category 0 returned code 204 with all four field pairs (26 bytes), and a deliberately misspelled version getter returned 404 (25 bytes). Both used a colon after the code and no trailing whitespace. Each was a reusable complete frame with unknown application status kind. Subsequent valid queries succeeded. Keep HTTP meanings unassigned. Active sentinels, ambiguous text and operator log correlation remain open.
- **P11** requires independent observation of effects and acknowledgement timing, including modal, recording and playback scenarios. No UI operation, playback, recording, launch, restart or settings change was performed.
- **P12 and P13** observed strict RC, product and trial replies of 5, 6 and 1 byte. The first-letter lowercase spelling of the product getter also returned the same version in the diagnostic copy. Retain vendor spelling. There is no standalone or historical-build result here. Trial denials and ceilings remain open.

### P08 attribution and bounded resource sample

Each cell shows elapsed microseconds and observed calls per second for 24 alternating product and RC queries. Gaps are requested delays. The shared worker used Tokio timers and two independent pipes used thread sleeps. Actual rates include scheduler delay. These short bursts do not establish throughput guarantees or a required pacing rule.

| Rust and setup | 0 ms | 1 ms | 10 ms |
| --- | --- | --- | --- |
| 1.100.1 shared worker | 1,271 / 18,882.8 | 350,449 / 68.5 | 357,544 / 67.1 |
| 1.88.0 shared worker | 1,326 / 18,099.5 | 345,928 / 69.4 | 358,832 / 66.9 |
| 1.100.1 two pipes | 1,018 / 23,575.6 | 35,650 / 673.2 | 243,140 / 98.7 |
| 1.88.0 two pipes | 1,433 / 16,748.1 | 35,952 / 667.6 | 239,423 / 100.2 |

The sustained case used 250 groups of four concurrent callers on one public client, requesting ping, product, RC and trial. A 10 ms sleep separated groups. Excluding the identity prelude, 1,000 replies passed in 3,882,265 µs and 3,875,784 µs respectively. The snapshot remained current. Both isolated test processes measured 74 handles before connection, 78 connected and 74 after shutdown. No misattribution or disconnection was observed. This measures the client process only. Longer runs, simultaneous operator UI reads, faults and per-class resource profiling remain open.

### P14 registration evidence

Only the unnamed value of `Software\Classes\Soundpad\shell\open\command` was inspected in HKCU and HKLM. The corresponding HKCR cross-check used `Soundpad\shell\open\command`. The ordinary discovery API validated the explicitly supplied spaced ASCII path, reported process status unverified and returned four `SourceUnqualified` observations. The lab copy queried the existing bounded registry adapter directly and compared the token in memory to the running executable. It never followed registry-provided paths.

| Selected views | Sanitized observation |
| --- | --- |
| HKCU 32 and 64 | REG_SZ, 156 bytes including terminator. Quoted executable, suffix classified as `other`. Exact path match and lexical validation passed. |
| HKLM 32 and 64 | Missing registration |
| HKCR 32 and 64 | String, 154 decoded UTF-16 bytes excluding terminator. Quoted executable, switch and quoted single-file placeholder. Exact executable match. |

Logical views may alias. One installation cannot identify the writer or establish override precedence. Clean, standalone, stale, both-installed, alternate-library, override, Unicode, mapped-drive and reparse profiles are outstanding. No association is enabled. Steam metadata remains deferred.

## Reproduction and local results

The Windows target was `x86_64-pc-windows-msvc`. Cargo.lock, dependencies and production SDK files stayed at the accepted baseline. The initial local source snapshot had Git tree `0f6fb475e696c6ed5a5ba8baf8ce87bb849fb67f`. To reproduce that identifier in a temporary Git index, read the accepted merge with `git read-tree 096dbd7`, add only the following seven paths and run `git write-tree`. This excludes later evidence edits, the optional clip generator and the diagnostic copy. It is a tree identifier, separate from a commit or CI result.

```text
src/test_support/m8.rs
src/test_support/m8_tests.rs
src/test_support/mod.rs
src/transport/windows/tests/m5_api.rs
src/transport/windows/tests/m8.rs
src/transport/windows/tests/mod.rs
tests/soundpad_live.rs
```

Set `$env:RUSTFLAGS = '-D warnings'` and `$env:RUSTDOCFLAGS = '-D warnings'`. For each `$rust` in `'1.100.1','1.88.0'`, use `$env:CARGO_TARGET_DIR = Join-Path (Resolve-Path target).Path "m7-verified-$rust"`. All results below are per toolchain unless specified.

### Synthetic and engineering checks

| Commands | Windows results |
| --- | --- |
| `cargo "+$rust" metadata --locked --no-deps --format-version 1`, `cargo "+$rust" check --locked --all-targets --all-features --quiet`, `cargo "+$rust" doc --locked --no-deps --all-features --quiet` | Passed. Pinned `cargo fmt --all -- --check` and `cargo +1.100.1 clippy --locked --all-targets --all-features --quiet -- -D warnings` passed after replacing constant-size iteration with `as_chunks`. |
| `cargo "+$rust" test --locked --all-targets --all-features --no-run --quiet`, `cargo "+$rust" test --locked --all-targets --all-features --quiet`, `cargo "+$rust" test --locked --doc --all-features --quiet` | 248 library passes, seven ignored. Two integration passes, one ignored. Three doctests passed. |
| `cargo "+$rust" test --locked --lib --quiet $filter -- --list`, then `cargo "+$rust" test --locked --lib --quiet $filter` | `protocol` 41, `transport` 46, `lifecycle` 55, `m5_wrappers` 63, `m5_native` 4, `discovery::tests::` 10, `discovery::windows::ffi::tests::` 3, `client::tests::capabilities::` 21, `m6_capabilities::` 3, `transport::audit::` 2, `m7_watchdog` 3, `m7_limits` 5, `m7_workload` 2, `m7_recovery` 4, `m7_prolonged` 3 and `m8` 6 passed. |
| `pwsh -NoProfile -File scripts/m7-history.ps1 -Toolchain $rust`, `pwsh -NoProfile -File scripts/m7-bench.ps1 -Toolchain $rust` | 100 L48, 20 complete lifecycle and 10 isolated t17 runs passed. Benchmarks completed 25 rows with fake-pipe process handles 79 → 87 → 79. No comparative performance conclusion. |
| `actionlint .github/workflows/ci.yml`, `cargo deny --locked check` | Actionlint 1.7.12 and all four cargo-deny 0.22.3 checks passed with RustSec `9af89d8dc6de67777f9d58b78106c8add835ea2b`. |
| `cargo package --locked --list --allow-dirty`, `cargo package --locked --allow-dirty --offline` | Rust 1.100.1 package verification and archive comparison passed, 79 files including 72 Rust sources. Cargo warned that the existing include list excludes the repository-only integration target. Run it from the checkout. No publication or release-state change. |

The portable mock exercised empty, one-, three- and 1,200-entry lists, Unicode, nested XML, older RC, wrong build or edition, wrong counts, range mismatches, pacing and all four sustained callers. The Windows fake pipe retained the 96-entry case and checked 1,200 entries, continuation sizes, all fields and the following count on the same generation. Synthetic UTF-8 XML digests for 1,200 entries follow.

| Data | Bytes | SHA-256 |
| --- | ---: | --- |
| Portable | 101,009 | `a98e1dc21273ffc8cfa794ea1e063874ac643cc442eba8490d8c9656b7954644` |
| Windows | 147,011 | `8f7254963954ac630f50f9cf6ff664fd4612d3083219d3026aaad480926e552f` |

### Offline audio preparation

`python -I scripts/m8-fixtures.py` uses only the Python standard library. It writes a fresh ignored `target/m8-clips-*` folder and a UTF-8 manifest of order, relative names, frame counts and file hashes. It never registers or plays clips. Two Python 3.14.11 runs produced identical manifest SHA-256 `93e992a077d5a8b25c7ea9d3b3c82f7eba186014272edc14024d07ad21f3930b`. Both sets passed PCM readback and independent PowerShell RIFF, size, index and SHA-256 checks for all 1,200 entries.

The first three mono 16 kHz clips last eight seconds and include a spaced Unicode name and two duplicate leaf names with different signals. The remainder last 250 ms. For separately authorized setup use the first entry for the singleton, the first three for range and nested fixtures and the complete manifest for the large paid library. Confirm actual UI order, names and contents against the manifest before relying on a range comparison. No populated library has been tested live.

### Opt-in live commands

The [lab procedure](TESTING.md#real-soundpad-qualification) applies to each invocation. The four original smoke cases passed once each on the clean accepted merge and again on the local test revision, after `cargo "+$rust" test --locked --lib transport --quiet`. In each case use `cargo "+$rust" test --locked --lib $case -- --exact --ignored --nocapture --test-threads=1`. Check the exit code and exactly one passing test before advancing.

```text
transport::windows::tests::probes::live_tier2_readonly_steam_framing_and_version_identification
transport::windows::tests::probes::live_tier2_readonly_steam_framing_and_version_anonymous
transport::windows::tests::probes::live_tier2_p01_small_read_buffer_checks
client::tests::win_lifecycle::live_tier2_public_client_readonly_smoke
```

For the M8 run, `cargo "+$rust" test --locked --lib m8 --quiet` and `cargo "+$rust" test --locked --test soundpad_live --quiet` passed offline. The public target then passed once each with `$env:SOUNDPAD_M8_SCOPE` set to `identity`, `pacing` and `disposable`. Before each invocation the shell checked exactly one running Soundpad with the independently expected file product version. The command below shows the last scope. Clear the count with `$env:SOUNDPAD_M8_COUNT = $null` for other scopes.

```powershell
$env:SOUNDPAD_M8_PROFILE = 'steam-paid'
$env:SOUNDPAD_M8_BUILD = '4.0.35'
$env:SOUNDPAD_M8_SCOPE = 'disposable'
$env:SOUNDPAD_M8_COUNT = '0'
cargo "+$rust" test --locked --test soundpad_live -- --ignored --nocapture --test-threads=1
```

The following native cases each passed once on both toolchains using the same exact library selection command as the smoke probes.

| `$case` | Scope and count |
| --- | --- |
| `transport::windows::tests::m8::empty_library_framing_and_second_open` | `disposable`, 0 |
| `transport::windows::tests::m8::sustained_public_client_handles` | `sustained`, count unset |

### Supplemental observations outside the checkout sources

The exploratory measurements used a local, instrumented copy of the accepted merge under ignored `target/m8-shapes`, separate from the reviewed SDK. These diagnostics are unavailable in a clean checkout. Only the reusable typed and native tests above count as branch regression checks. The temporary changes recorded allowlisted field names, frame lengths, completion flags, numeric statuses and a one-shot spelling variation for the version getter. No general raw command facility was added to the SDK.

With `$env:CARGO_TARGET_DIR` pointing to `target/m8-shapes-build` and `$env:M8_SHAPES = 'steam-paid-4.0.35-disposable'`, the command was `cargo +1.100.1 test --manifest-path target/m8-shapes/Cargo.toml --locked --lib $case -- --exact --ignored --nocapture --test-threads=1`.

- `transport::windows::tests::probes::diagnostic_readonly` captured XML shapes, numeric and text lengths and the category 0 rejection. Category 1 succeeded across all four flag pairs.
- `transport::windows::tests::probes::diagnostic_p01` with `M8_READS=1` recorded the completion ledger. `transport::windows::tests::probes::diagnostic_p13` used the lowercase initial, then separately a fixed one-character spelling error with `M8_MISSPELLED_GETTER=1`. Both were followed by a successful ping.
- `discovery::parse::diagnostic_p14` used a private process-local `M8_PATH` from the single running image for the literal comparison. The HKCR cross-check used read-only `RegistryKey.OpenBaseKey` for both logical views, `OpenSubKey` with writes disabled and `GetValue` on the unnamed string with expansion disabled.

## Remaining decision

Keep M8 open. The Steam subset supplies no basis for changing production framing, status classification, discovery enablement, trial policy or claimed platform support. Keep [ADR 0002](adr/0002-response-framing.md) provisional. Obtain explicit approval before live state changes or a subsequent merge. Repeat qualification on a final candidate and retain all [M7 historical findings and release obligations](ROADMAP.md#m7-staged-engineering-scope-and-remaining-release-work), including monitoring ownership, L48/L49/t17 attribution, unresolved XML performance, the greater-than-15% p95 review threshold, fuzzing and profiling. Draft CI and test review leave independent release qualification open.

## Independent checkpoint review

The first snapshot was Git tree `7b6df353cf0bc2ad993567d99098544ea6bcf14a` relative to accepted main. A separate Codex reviewer inspected all 15 paths including the six new files. The reviewer checked the source snapshot, coverage and probe IDs, package inventory, XML hashes, manifests, WAV lengths and hashes, and rate calculations. Live observations and test execution belong to the implementing agent.

| Finding | Disposition |
| --- | --- |
| Medium, a mismatched count allowed status and UI reads before failure | Check RC-18 immediately after identity. The mock requires exactly seven identity calls and RC-18 on mismatch. A matching count alone cannot identify a library. |
| Low, the second pipe checked only RC in the original timing sample | The timing table above retains that limitation. Verify product, RC and trial independently on pipe two before pacing. Both sessions still need operator provenance. |
| Low, HKCU suffix evidence | Report the adapter's actual `other` classification separately from the HKCR observation. |

The corrected seven-source tree is `b1896c3bff7b28b813140112c1e072a091bbce5b`, using the same temporary-index recipe. The harness also preserves the original failure if shutdown fails and reports the secondary error. The empty-list native probe checks mode bits and limits each response to 4,096 bytes even if the list changes between requests. Production limits are unchanged. The original timing and frame samples above apply to the initial tree only.

The independent re-review of `9a5f580de7e177ed3a9ffed9fd9d317e9e96a8db` closed all three findings and approved a draft. This paragraph and the following results were added after review.

### Corrected checkpoint results

On the same Windows host, the [synthetic commands](#synthetic-and-engineering-checks) passed again, including both toolchains, all filters, pinned Clippy, fmt, policy, lint and stress repetitions. Each Rust version passed 249 library cases (seven ignored), two integration cases (one ignored), three doctests and seven runnable M8 library tests. Other filter counts and the advisory revision were unchanged. Each benchmark produced 25 rows, 79 → 87 → 79 handles. The M8 timing samples overlapped some other build work. They cannot be used for a controlled comparison. Two fresh sets from `python -I scripts/m8-fixtures.py` matched the pinned manifest and all 2,400 file checks.

The pinned archive again matched the allowlist and the listing exactly. Compare `tar.exe -tf "$env:CARGO_TARGET_DIR/package/soundpad-sdk-0.1.0.crate"` with the 72 source files, README, LICENSE, CHANGELOG, both manifests, lock and Cargo VCS file. All source hashes matched. With `$pkg = Join-Path $env:CARGO_TARGET_DIR 'package/soundpad-sdk-0.1.0'`, `cargo +1.100.1 metadata --manifest-path "$pkg/Cargo.toml" --no-deps --format-version 1 --offline --locked` reported only the library and SDK benchmark. `cargo +1.100.1 check --manifest-path "$pkg/Cargo.toml" --locked --offline --all-targets --all-features` passed. The packaging warning correctly describes the checkout-only integration test. No repository tests under `tests/`, scripts, lab data or qualification docs were packaged. In-source test modules remain covered by the existing source allowlist.

The [opt-in procedure](#opt-in-live-commands) passed on the same running process and empty fixture. The exact public selection was `cargo "+$rust" test --locked --test soundpad_live read_only -- --exact --ignored --nocapture --test-threads=1` for identity, pacing and disposable 0. Each native M8 case passed once with its exact selection above. All 19 idle/empty forms agreed, with two roots, XML 52 bytes in 52/2/1 reads, and both pipes checked. Each row gives elapsed microseconds in 0/1/10 ms gap order, excluding the identity prelude.

| Rust | Shared 24 | Two pipes 24 | Second open | Shared 1,000 | Handles |
| --- | --- | --- | ---: | ---: | --- |
| 1.100.1 | 1768/353999/358943 | 1289/37022/242687 | 2998 | 3894187 | 74 → 78 → 74 |
| 1.88.0 | 3825/351277/360062 | 1168/37053/240724 | 283 | 3875032 | 74 → 78 → 74 |

## Draft and additional compatibility work

[Draft #12](https://github.com/beaterlabs/soundpad-sdk/pull/12) opened at `ee0cb621c22973455c93a6b810bed1f1f6696912`. [Run 49123062499](https://github.com/beaterlabs/soundpad-sdk/actions/runs/49123062499) passed all four jobs on attempt one. Each job log showed `8b5084f2bcac27e8935cf05230302009bc70e286`, with parents accepted main and that checkpoint, and the same tree `9e5358bd85846786e6fed3b118329e91975f9f51`. Per pinned compiler, Windows passed 249 library tests with seven ignored and 55 lifecycle with one ignored. Ubuntu and macOS each passed 195 library tests with one ignored and 40 lifecycle. All platforms additionally passed two integration checks with one ignored and three doctests. All dependency checks passed.

```powershell
gh run watch 49123062499 --repo beaterlabs/soundpad-sdk --exit-status --interval 20 --compact
gh run view 49123062499 --repo beaterlabs/soundpad-sdk --log
git fetch --no-tags origin refs/pull/12/merge
git show -s --format='%H %P %T' FETCH_HEAD
git diff --exit-code ee0cb62 FETCH_HEAD
```

### Source binding and review

The subsequent local code uses the checkpoint as its base. To reconstruct the tested tree, run the commands below in a temporary index from the follow-up checkout. The register is an integration test input. Evidence-only prose, the comparison script and CSV are separate.

```powershell
New-Item -ItemType Directory -Path target -Force -ErrorAction Stop
$env:GIT_INDEX_FILE = Join-Path (Resolve-Path target).Path ('m8-index-' + [guid]::NewGuid().ToString('N'))
git read-tree ee0cb621c22973455c93a6b810bed1f1f6696912
git add -- src/test_support/mod.rs scripts/m8-fixtures.py src/discovery/tests.rs src/test_support/m8.rs src/test_support/m8_tests.rs src/test_support/m8_tests/recovery.rs src/transport/windows/tests/m8.rs tests/soundpad_live.rs tests/lab/authorization.rs docs/M8_MUTATIONS.md
git write-tree
$env:GIT_INDEX_FILE = $null
```

The independent reviewer approved the ten-path increment at tree `82849a4862314232871081d49fc1a02941a58590` and reviewed the [lab guide](M8_LAB.md). All findings were addressed before the follow-up push.

| Finding | Change and verification |
| --- | --- |
| High, the scripted P09 result could not occur on the native read path | Require read-stage pipe termination, uncertain delivery and revocation before any restart window. Test native-shaped errors, unrelated failure, preflight loss, replacement drift and the actual error from a disconnecting Windows fake pipe. No production change. |
| Medium, the same grant could supply a different journal | Bind each grant to a fixed location before preflight. All 39 offline cases test alternate-directory and same-directory reuse. |
| Medium, matching counts could still conceal the wrong library | Check full manifest identities before UI reads. A duplicate-path mismatch sends exactly the identity prelude, RC-18 and RC-23. |
| Low, malformed P14 and P08 variables could reach diagnostics | Reject using static messages. Require an alphanumeric character in the switch token. The guide distinguishes singleton layout and the automatic post-window getter. |

### Local engineering and probe results

On Windows 11 Pro 10.0.26300 x64, repeat the [synthetic commands](#synthetic-and-engineering-checks) with the same flags and per-toolchain target directories. Both 1.100.1 and 1.88.0 passed metadata, checks, documentation, all-target builds and tests (254 library passed, 11 ignored, five integration passed, one ignored), and three explicit doctests. Of the named filters, `transport` now passes 47, `discovery::tests::` 11 and `m8` 12, with six M8 opt-ins ignored. Other runnable counts are unchanged. Both history runs passed 100 L48, 20 lifecycle and 10 isolated t17 repetitions. Each benchmark passed 25 rows with handles 79 → 87 → 79. Pinned fmt and Clippy, Actionlint and all four dependency checks passed, with the same advisory revision.

The [archive checks](#corrected-checkpoint-results) passed for 80 entries including 73 Rust files. The added in-source recovery test is included. Neither `tests/soundpad_live.rs` nor `tests/lab/authorization.rs` is present. The extracted library and benchmark checked offline with no other targets. Cargo still reports the intentional integration exclusion. No public API, production source, FFI, lockfile, workflow, license or publication setting changed.

The [39-case register](M8_MUTATIONS.md) has 10 UI, eight editing, one save, two level, 14 playback and four capture cases. Run `cargo "+$rust" test --locked --test soundpad_live --quiet` for the ordinary checks. The ledger rehearses rejected, uncertain, unobserved-effect and restoration failures. It has no live dispatcher. The shared program exercises singleton, three and 1,200-entry XML and wrong path, hierarchy and direct-category controls through a scripted client. No populated result or restoration claim is live.

`python -I scripts/m8-fixtures.py --verify m8-clips-gwh2_2ve`, the same command for `m8-clips-lk3xklrv`, and a fresh `python -I scripts/m8-fixtures.py` passed with the pinned manifest. A deliberately invalid basename `../m8-clips-gwh2_2ve` failed before selecting a fixture. Directory names here identify generated local copies only. Use a fresh verified directory in a different checkout.

### Extended read-only measurements

The initial extended series used temporary tree `0a64518aa9690f2fe66a690f26d70da951886db8` before the final review corrections, with the same profile and build. These observations cover only P08 and P14. P09 was never invoked live. Check one unchanged process and product and file versions before and after each exact selection. Use the [same shell and build flags](#reproduction-and-local-results), Steam paid profile, build 4.0.35, count and corpus unset. Run the offline M8 and integration filters before proceeding.

```powershell
$env:SOUNDPAD_M8_SCOPE = 'identity'
$env:SOUNDPAD_M8_P14 = 'compare-only'
$env:SOUNDPAD_M8_IMAGE = (Get-Process -Name Soundpad).MainModule.FileName
$case = 'discovery::tests::m8::steam_registration_comparison'
cargo "+$rust" test --locked --lib $case -- --exact --ignored --nocapture --test-threads=1
$env:SOUNDPAD_M8_P14 = $null
$env:SOUNDPAD_M8_IMAGE = $null
$env:SOUNDPAD_M8_SCOPE = 'sustained'
$env:SOUNDPAD_M8_SERIES = '10x1000'
$case = 'transport::windows::tests::m8::repeated_public_client_handles'
cargo "+$rust" test --locked --lib $case -- --exact --ignored --nocapture --test-threads=1
```

The bounded registry comparison independently confirmed a quoted matching executable, a switch and a quoted `%1` token in 156-byte HKCU REG_SZ values in both logical views. HKLM was missing in both. The HKCR read-only .NET cross-check returned matching strings of 154 decoded bytes. Only the separately supplied running-image path was used for filesystem checks. Explicit discovery validated it, process evidence stayed unverified and all four association sources stayed disabled. Writer, override and alternate installation evidence is still missing.

Each toolchain completed ten sessions with 1,000 calls per session, excluding identity. All 20 handle triples were 74 → 78 → 74. Session times ranged from 3,867,830 to 3,882,593 µs on 1.100.1 and 3,856,267 to 3,892,717 µs on 1.88.0. No observed loss or misattribution. These are bounded per-process observations, with no per-class CPU, allocation or long-term leak claim.

### Repetition on the reviewed follow-up

At tree `82849a4862314232871081d49fc1a02941a58590` the exact [checkpoint selections](#corrected-checkpoint-results) and [extended selections](#extended-read-only-measurements) passed again. The same independently identified Steam paid 4.0.35 instance remained running with RC 1.1.2. The 19 getter forms agreed with the empty profile, including two roots and the 52-byte list in 52/2/1 reads. The P14 observations repeated with stricter switch validation. There was no profile change, lost response or observed misattribution. All 22 client handle triples were 74 → 78 → 74. Times below are microseconds, in 0/1/10 ms gap order where applicable.

| Rust | Shared 24 | Two pipes 24 | Second open | Single 1,000 | Ten additional sessions of 1,000, min–max |
| --- | --- | --- | ---: | ---: | ---: |
| 1.100.1 | 2005/349456/356799 | 1207/36403/241843 | 179 | 3892063 | 3861470–3881359 |
| 1.88.0 | 1424/343967/358290 | 854/36009/237831 | 208 | 3880044 | 3861231–3884437 |

The [controlled synthetic comparison](reviews/evidence/m8/README.md) used 16 treatment and 16 same-binary control pairs per case. Structured XML median paired p95 changed +0.82% against accepted main. Three individual XML pairs crossed +15%, as did two controls. Retain the entire comparison, all threshold reviews, and the separate inconclusive historical M7 XML finding.

### Authorization boundary

Live work remains read-only at the operator's direction. The [controlled procedure](M8_LAB.md) requires independent evidence of a restorable empty disposable copy before any import. There is no such verified restore point on record. The next request after that evidence is limited to one operator import of manifest row 1 into the isolated Steam paid 4.0.35 copy, read-only singleton checks and operator restoration of that copy. Exclude SDK mutations, other imports, playback, recording, restarts and changes to unrelated settings. A separately approved stop or restart would require its own scope. The [other cases](M8_MUTATIONS.md), standalone profiles, final-revision repeat and release obligations remain open.

## Empty baseline and bounded qualification on 2026-12-13

### Source and previous hosted runs

The preceding reviewed follow-up was `70104336c1525da7d64d9f0dd548c4683eb1e583`, Git tree `dc497f2dc69f825380408caaf516e890b18673d4`, against unchanged main `096dbd7ca2ec3b923a5cff7090f7718f52e325a7`. [Run 49125407196](https://github.com/beaterlabs/soundpad-sdk/actions/runs/49125407196) tested synthetic merge `42a152c455a664f3ac8ec7043ec6feab1852ac5f`. Windows, Ubuntu and policy passed. Native macOS 15 was never assigned on attempts 1–5. The [fourth](https://github.com/beaterlabs/soundpad-sdk/actions/runs/49125407196/job/151134792390) and [fifth](https://github.com/beaterlabs/soundpad-sdk/actions/runs/49125407196/job/151140168921) jobs reported hosted ARM64 capacity constraints. Attempt 5 ended at 16:31:33 UTC with zero steps. Its other three jobs passed. No retry was requested in this increment. Keep the earlier native [checkpoint success](https://github.com/beaterlabs/soundpad-sdk/actions/runs/49123062499) and the later blocked results separate. Native macOS remains mandatory.

Recreate the verification inputs from the incremental commit using a fresh temporary index and these commands. Tree `d7c04f85e919399ea4230da20e6c0e3a077f2831` includes the ten changed test and script paths. Tree `df62f445da5e0bb70133778a37ae0c70a16b4419` additionally includes the updated register embedded by the integration target. Only explanatory text above its table changed. The ordinary tests were repeated with the latter inputs. The remaining changes are reporting and instructions. See [draft #12](https://github.com/beaterlabs/soundpad-sdk/pull/12) for the pushed commit, final tree and its own hosted run.

```powershell
& {
    $ErrorActionPreference = 'Stop'
    $previous = $env:GIT_INDEX_FILE
    $index = [IO.Path]::Combine([IO.Path]::GetTempPath(), "m8-index-" + [Guid]::NewGuid().ToString('N'))
    if (Test-Path -LiteralPath $index) { throw 'Index path occupied' }
    try {
        $env:GIT_INDEX_FILE = $index
        if ($env:GIT_INDEX_FILE -cne $index) { throw 'Temporary index unavailable' }
        git read-tree 70104336c1525da7d64d9f0dd548c4683eb1e583
        if ($LASTEXITCODE) { throw 'Missing baseline' }
        git add -- scripts/m8-baseline.ps1 scripts/m8-profile.ps1 src/protocol/tests/mod.rs src/protocol/tests/m8_corpus.rs src/test_support/benchmark.rs src/test_support/m8.rs src/test_support/m8_tests.rs src/transport/windows/tests/m8.rs src/transport/windows/tests/pipe_exchange.rs tests/lab/authorization.rs
        if ($LASTEXITCODE) { throw 'Missing source inputs' }
        git write-tree
        if ($LASTEXITCODE) { throw 'Source tree failed' }
        git add -- docs/M8_MUTATIONS.md
        if ($LASTEXITCODE) { throw 'Missing register' }
        git write-tree
        if ($LASTEXITCODE) { throw 'Test tree failed' }
    }
    finally { $env:GIT_INDEX_FILE = $previous }
}
```

### Independent count and read-only observations

For a new single process started at 21:45:39 IST, the operator identified Steam paid and **visibly empty All sounds before these SDK checks**. Product and file versions were 4.0.35. The Steam installation layout corroborated the operator report. PID, start time, binary and working-list SHA-256 values stayed stable across observations. The working list measured 262 bytes with no visible unsaved marker. Keep private inventory values outside Git. There is no separately observed About dialog, complete settings inventory or proof of in-memory recoverability. The operator confirmed a known empty saved list and disposable session, superseding the earlier tentative snapshot identification. No verified full snapshot or clone exists. [Saved-list recovery](M8_LAB.md#saved-list-drill) is pending. No live mutation, restart, playback, recording or import was performed.

At the preceding clean commit the first identity selection stopped **before connection** because PowerShell 7.7.1 `[Environment]::SetEnvironmentVariable('SOUNDPAD_M8_COUNT',$null)` left an empty value. Reproduced with `Test-Path Env:SOUNDPAD_M8_COUNT`. Direct assignment of `$null` removed it. No guard was bypassed. The corrected identity and empty checks passed on both compilers. At the new test-input tree the following checks passed on both. Use the [same flags, target directories and environment](#reproduction-and-local-results), one dedicated shell for the approved session, and check the private baseline before and after each selection. Run offline filters first. Verify one pass per ignored selection.

```powershell
# Execute one command at a time. Stop on any failure, sample drift or unexpected count.
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$env:SOUNDPAD_M8_PROFILE = 'steam-paid'
$env:SOUNDPAD_M8_BUILD = '4.0.35'
$env:SOUNDPAD_M8_CLIPS = $null
cargo "+$rust" test --locked --lib m8 --quiet
cargo "+$rust" test --locked --test soundpad_live --quiet
$sample = & ./scripts/m8-baseline.ps1 -EmptyDisposable -ProfileName steam-paid -Build 4.0.35
$env:SOUNDPAD_M8_SCOPE = 'identity'
$env:SOUNDPAD_M8_COUNT = $null
if (Test-Path Env:SOUNDPAD_M8_COUNT) { throw 'Unexpected count' }
cargo "+$rust" test --locked --test soundpad_live read_only -- --exact --ignored --nocapture --test-threads=1
$env:SOUNDPAD_M8_SCOPE = 'disposable'
$env:SOUNDPAD_M8_COUNT = '0'
cargo "+$rust" test --locked --test soundpad_live read_only -- --exact --ignored --nocapture --test-threads=1
$case = 'transport::windows::tests::m8::empty_library_framing_and_second_open'
cargo "+$rust" test --locked --lib $case -- --exact --ignored --nocapture --test-threads=1
```

All 19 getter forms agreed with the empty fixture. RC 1.1.2, non-trial, stopped, idle times and peak zero, volume 29 and unmuted. Title length stayed eight bytes. Status-bar lengths were 0 and 16 bytes respectively. This is variable UI text, with no inferred cause or fixed length requirement. Two roots, no sound children on the selected root and nonempty icon only when requested. Full list 52 bytes in 52/2/1 reads, followed by a distinct version response. P02 and P08 timings in µs follow.

| Rust | P02 first opens with 1/32/4096-byte reads | Second open | Two pipes, 24 calls at 0/1/10 ms gaps |
| --- | --- | ---: | --- |
| 1.100.1 | 311/131/136 | 138 | 970/36400/239728 |
| 1.88.0 | 385/143/303 | 287 | 1402/35471/240752 |

### Synthetic and packaging evidence

Repeat the [synthetic commands](#synthetic-and-engineering-checks) on Windows 11 Pro 10.0.26300 x64 with warnings denied. Both toolchains passed metadata, check, docs, no-run, 258 library and six integration tests, and three doctests. Fifteen library and one integration opt-ins stayed ignored in ordinary runs. Filters now pass 42 protocol, 48 transport and 16 M8 tests. Other named runnable counts are unchanged. Both history scripts passed 100 L48, 20 lifecycle and 10 isolated t17 repetitions. Both benchmark scripts produced 25 rows, handles 79 → 87 → 79. Pinned fmt and Clippy, Actionlint 1.7.12 and cargo-deny 0.22.3 passed with the earlier advisory revision. The two original fixture directories again passed `python -I scripts/m8-fixtures.py --verify <basename>` with 1,200 clips each and the pinned digest.

The [archive comparison](#corrected-checkpoint-results) passed on both compilers using `cargo "+$rust" package --locked --list --allow-dirty` and `cargo "+$rust" package --locked --allow-dirty --offline`. The first comparison correctly stopped on different slash conventions in Cargo's Windows listing and tar. After normalizing only the listing separators with `$_.Replace('\','/')`, the exact case-sensitive allowlist matched all 81 entries. SHA-256 matched for all 74 Rust sources. Offline extracted metadata and all-target check passed with only the library and benchmark on both compilers. The deliberate checkout-only target warning remains. No files under `tests/`, scripts or lab records were packaged.

Use the isolated rustup home `target/m8-apple-rustup` and target directories `target/m8-apple-$rust`. Both passed `cargo "+$rust" check --locked --all-targets --all-features --target aarch64-apple-darwin` and `cargo "+$rust" doc --locked --no-deps --all-features --target aarch64-apple-darwin`. Pinned `cargo +1.100.1 clippy --locked --all-targets --all-features --target aarch64-apple-darwin -- -D warnings` passed. Cross-compilation gives no native test result.

`pwsh -NoProfile -File scripts/m8-baseline.ps1 -SelfTest` passed, including digest drift, bounds and linked-parent rejection. In a new ignored scratch directory, `& ./scripts/m8-baseline.ps1 -SavedList $path` on four synthetic UTF-8 files compared the hashes of `synthetic-A`, `synthetic-B`, `synthetic-` and a separate `synthetic-A`. Only the exact copy matched. Wrong extension, alternate stream, traversal, reserved name and UNC controls failed closed. These are byte tests only. The offline authorization suite exercised all 117 profile/form combinations. Four trial cases stopped locally. All 39 live forms per profile remain withheld.

### Bounded campaigns and external sampling

The [exact campaign and profile commands](TESTING.md#bounded-synthetic-campaigns) passed on each toolchain at the ten-path input tree. Each of the two offline campaigns completed 100,000 generated cases. Both five-child profiles completed on the Windows desktop, Core i5-12400F, 12 logical processors, with no control over background activity. Sizes are sampled bytes. CPU sums all threads and may exceed elapsed time.

| Rust | Class | Samples | Wall ms | CPU ms | Private max | Working set max | Handles max | Threads max |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1.100.1 | scalar | 14 | 279 | 265.625 | 925696 | 5304320 | 71 | 5 |
| 1.100.1 | xml | 27 | 727 | 703.125 | 1925120 | 6152192 | 71 | 5 |
| 1.100.1 | text | 62 | 994 | 968.75 | 34570240 | 38866944 | 71 | 5 |
| 1.100.1 | queue | 23 | 369 | 343.75 | 1871872 | 6537216 | 71 | 5 |
| 1.100.1 | pipe | 49 | 843 | 968.75 | 1941504 | 6971392 | 80 | 7 |
| 1.88.0 | scalar | 14 | 257 | 234.375 | 970752 | 5349376 | 71 | 5 |
| 1.88.0 | xml | 52 | 819 | 750 | 1937408 | 6148096 | 71 | 4 |
| 1.88.0 | text | 61 | 964 | 921.875 | 34598912 | 38916096 | 71 | 5 |
| 1.88.0 | queue | 23 | 376 | 359.375 | 2142208 | 6881280 | 71 | 5 |
| 1.88.0 | pipe | 51 | 813 | 937.5 | 1945600 | 6856704 | 80 | 7 |

These are process observations. Per-allocation and retained-memory attribution, longer task and resource qualification, controlled p95 findings and approved nightly coverage-guided runs remain open. This Windows host lacks a provisioned Unix nightly fuzz runner. The deterministic campaigns add no dependency or license exception. Retain the historical M7 findings, previous p95 review and all acceptance obligations.

### Increment review

The independent reviewer found a path check performed too late, P10 cross-flag membership and icon evidence gaps, a P02 cleanup path that could hide the first failure and a stale historical benchmark reference. Fixes validate components before descending, check the image before reading version data, reject spurious or changing membership before the next direct query, classify absent, empty and nonempty icons, report the original open result before cleanup and bind the earlier benchmark to its exact blob. Regression tests include inactive-session checks, category drift and P02 certainty, stage and Win32 codes. Fake missing, denied and busy connections asserted 2, 5 and 231 respectively. No live unavailable window was induced. The reviewer approved the code increment for the draft. A final documentation pass identified the need to guard the temporary index and distinguish the two sessions. The guarded script reproduced both tree IDs without changing the real index. Full M8 and release review remain separate.
