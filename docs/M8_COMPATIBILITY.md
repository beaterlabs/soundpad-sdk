# M8 compatibility qualification

**In progress, 2026-12-13.** No build is fully qualified for release. The accepted baseline is [M7 main](https://github.com/beaterlabs/soundpad-sdk/commit/096dbd7ca2ec3b923a5cff7090f7718f52e325a7) at `096dbd7ca2ec3b923a5cff7090f7718f52e325a7`. The local test code is identified below. Final-revision qualification remains open.

The operator identified Steam paid and authorized read-only library and UI queries on a disposable list. One running instance had file and product version 4.0.35. The client reported product 4.0.35, RC 1.1.2 and non-trial on Windows 11 Pro 10.0.26300 x64, ordinary user context. The endpoint and trial flag cannot authenticate the peer or establish distribution. An initial count query supplied the zero-count expectation, so the list checks establish consistency only. No private text, paths, icon data or raw frames are retained here.

## Live form coverage

Each range is inclusive. A result applies only to the stated condition. The [API matrix](API_COVERAGE.md) defines the additional scenarios for each row. Both standalone builds require separately identified, pre-provisioned environments.

| Cases | Steam paid 4.0.35 | Standalone paid | Standalone trial | Still needed on Steam |
| --- | --- | --- | --- | --- |
| I-18 | Count 0 | Unavailable | Unavailable | Compare a subset with All sounds |
| I-19–I-22 | Idle position, duration, recording position and peak all 0 | Unavailable | Unavailable | Active playback, pause, seek, timed capture and signal level |
| I-23–I-25 | Empty full list, suffix from 2, ranges 2–2 and 2–3 | Unavailable | Unavailable | Singleton, populated order and endpoints, independent contents and large responses |
| I-26–I-28 | Title 8 bytes, status bar 0 bytes, stopped | Unavailable | Unavailable | Changing and status-like text, playing, paused and seeking states |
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

The Windows target was `x86_64-pc-windows-msvc`. Cargo.lock, dependencies and production SDK files stayed at the accepted baseline. The local source snapshot has Git tree `0f6fb475e696c6ed5a5ba8baf8ce87bb849fb67f`. To reproduce that identifier in a temporary Git index, read the accepted merge with `git read-tree 096dbd7`, add only the following seven paths and run `git write-tree`. This excludes later evidence edits, the optional clip generator and the diagnostic copy. It is a tree identifier, separate from a commit or CI result.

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

Keep M8 open. The Steam subset supplies no basis for changing production framing, status classification, discovery enablement, trial policy or claimed platform support. Keep [ADR 0002](adr/0002-response-framing.md) provisional. Obtain explicit approval before live state changes or a subsequent merge. Repeat qualification on a final candidate and retain all [M7 historical findings and release obligations](ROADMAP.md#m7-staged-engineering-scope-and-remaining-release-work), including monitoring ownership, L48/L49/t17 attribution, unresolved XML performance, the greater-than-15% p95 review threshold, fuzzing and profiling. This local branch has no M8 hosted or independent release qualification.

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
