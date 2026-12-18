# Testing strategy

Every command form maps to a portable codec case `U-nn`, a portable public-wrapper case `W-nn`, and a real-Soundpad case `I-nn` in [API coverage](API_COVERAGE.md). Label cases planned until they execute. Store results with the tested SDK revision, toolchain, OS architecture, package versions, fixture revision and sanitized observations.

## Unit and command coverage

For [P03](M8_LIVE.md#wrong-file-insertion), the private RC-46 encoder must distinguish both names byte for byte. W-32 uses a scripted peer with verified UTF-8 input. Check all three forms with the default and opt-in configurations. Include non-ASCII directories, full queues, unchanged accounting, redaction, exact sends, byte caps, lexical errors and verified trial restrictions. Preserve the failed live request separately from read-only checks on the resulting library.

W-01 through W-58 use scripted replies and the actual public methods. Each verifies its `CommandId`, reference-derived bytes, exact sends, typed success, and redacted errors from rejection or ambiguity, malformed encoding, mismatched response shape and cancellation before send. Constructor and borrowed-input cases cover public validation. The focused suite also verifies dropped-future accounting, FIFO ordering across mutations and queries, generation invalidation and no replay, clone shutdown, and structured result presence, storage transfer and limits. Windows `m5_native` cases exercise the same public path against isolated fake pipes. [API coverage](API_COVERAGE.md) · [Verification evidence](reviews/M5_PUBLIC_API_REVIEW.md)

- Encode every form against independently authored fixtures with exact casing, argument order, delimiters and numeric bounds. Include omitted and explicit arguments, current/root sentinels, signed offsets, Unicode, and rejected path and text inputs. Cover input rejection before queue or transport activity.
- Parse expected success and failure shapes for each form. Exercise status boundaries, invalid UTF-8, overflow, out-of-range values, enum variations, ordinary text beginning with `R`, empty lists, singletons, deep category trees, multiplicity, icons and missing fields. Track evidence for every exceptional mapping.
- Property-test eligible argument encodings and invalid/control Unicode, response budgets, chunk partitions, and worker state transitions. Assert no panics, no additional command frames from a valid input, no out-of-bounds allocations, and consistent typed outcomes across legal read chunkings.
- Fuzz the bounded command encoder and typed response parser in separate harnesses using synthetic UTF-8, status and XML seeds. Retain minimized cases and regression tests. Fuzz transports through deterministic input models outside any real Soundpad session. Use bounded runs and record exact invocation, corpus revision, time and memory.

## Ordinary CI and transport harness

| Tier | Setup and assertions | Planned command |
| --- | --- | --- |
| Portable CI | Windows, macOS and Linux native jobs. Test models and codecs, scripted transport failures, queue capacity, cancellation races, caller order, wrong-response prevention and lifecycle. Use fake transport phase barriers and paused time where possible. | `cargo test --locked --all-features --all-targets` |
| Windows CI without Soundpad | Unique local pipe names per case. Implement a fake server that reads one message and emits bounded single message replies for `1`-/`32`-/`4096`-byte chunks, `cap - 1`/`cap`/`cap + 1` boundaries, `ERROR_MORE_DATA` disconnects, busy/absent/ACL errors, byte-mode rejections, unsolicited pre-write bytes, owner panics, `CancelIoEx` races, and subprocess handle-count/impersonation checks. | `cargo test --locked transport` |
| Discovery fixtures | Inject logical hive/view data and exercise native metadata and handle cases. Qualify actual Soundpad registration separately under P14. | See [M6 suites](#m6-discovery-and-capability-suites). |
| Fuzz job | Use pinned Unix-like nightly and synthetic input. Run the encoder and parser with bounded inputs, memory and execution time. | [Pinned tools and commands](#bounded-synthetic-campaigns) |

In worker tests, synchronize just before dispatch, just after write submission, while reading, and just before response delivery. Exercise timeout and caller drop at each checkpoint. Keep two independent replies distinct under overlap, ensure busy queues reject promptly, and shut down while the queue is full. Check that every sender settles and the SDK-owned handle/task counters return to baseline after repeated failures. Use real OS handle sampling as a corroborating measurement on Windows.

Measure retained buffers under more simultaneous callers than there are permits. Use a caller that stops polling past its deadline and verify the worker skips expired dispatch. On Windows, hold a fake-pipe read pending, destroy the disposable application runtime, and wait on a native cleanup observation outside it. Repeat for worker abort and a controlled panic. Check completion status, buffer lifetime, handle release, and rejection of replacement I/O before cleanup.

### XML reply regressions

Run `cargo "+$rust" test --locked --offline --lib -- protocol::tests::xml m5_native_mixed_calls` with the [Windows configuration](#p08-process-isolation). The two [portable M8 tests](../src/protocol/tests/xml.rs) cover literal versus escaped less-than, adjacent attributes, outer character references, XML whitespace, emoji, composed and decomposed text and both quote styles. Preserve the original cumulative cap and deadline tests. The [native fake pipe](../src/transport/windows/tests/m5_api.rs) requires a redacted parse failure with possible execution, the exact next title and index on the original generation, the original oversized-response retirement and exact request ledger. No peer restart or command replay. Expect 12 focused passes on Windows and 11 portable passes. The two new portable checks increase the Windows protocol and M8 filters to 45 and 26.

## Real Soundpad qualification

### Windows lab controls

From the checkout in an x64 MSVC Developer PowerShell with an existing private `target` directory, the following commands exercise synthetic input only. Use PowerShell 7.4+ and Python 3.10+ for the observer. Supply the verified generated directory basename.

```powershell
$ErrorActionPreference = 'Stop'
pwsh -NoProfile -File scripts/m8-handle-window.ps1 -SelfTest
if ($LASTEXITCODE) { throw 'Sampler controls failed' }
cl.exe /nologo /std:c++20 /EHsc /W4 /WX /permissive- /O2 /Fo:target\m8-endpoints.obj /Fe:target\m8-endpoints.exe scripts\m8-endpoints.cpp ole32.lib
if ($LASTEXITCODE) { throw 'Endpoint build failed' }
& ./target/m8-endpoints.exe --self-test
if ($LASTEXITCODE) { throw 'Endpoint controls failed' }
python -I scripts/m8-fixtures.py --verify-observer $basename
if ($LASTEXITCODE) { throw 'Fixture controls failed' }
```

The following metadata example documents the original A+B assessment. The [operator decision](M8_WINDOWS_AUDIO.md) defers all audio work on this PC. Do not repeat the check here. It enumerates only active endpoints twice, with a 64-device cap per direction, and reads each default role. A change between passes, unexpected label, nonunique ID, missing default, additional endpoint or query error blocks the preflight. Exit 1 indicates invalid or unavailable evidence. Exit 2 means a measured mismatch. Zero would indicate a candidate label and role match only. Friendly names can be forged. No streams are opened. Keep results private.

```powershell
$ErrorActionPreference = 'Stop'
$freshLog = Join-Path (Resolve-Path -LiteralPath target).Path ("m8-endpoints-" + [guid]::NewGuid().ToString('N') + ".log")
if (Test-Path -LiteralPath $freshLog) { throw 'Refusing to overwrite' }
$probe = Start-Process -FilePath (Resolve-Path target/m8-endpoints.exe).Path -ArgumentList '--inventory' -WindowStyle Hidden -RedirectStandardOutput $freshLog -PassThru
if (!$probe.WaitForExit(10000)) { $probe.Kill(); throw 'Inventory timed out' }
if ($probe.ExitCode -ne 0) { throw 'Audio topology blocked' }
```

Use a new private log path under a quiescent, unlinked directory. The timeout targets only the observer. Never run either diagnostic in a retry loop. The [passive sampling contract and spent window](M8_LIVE.md#passive-follow-up-after-load) are separate. Neither helper clears a resource stop.

On both Rust pins run `cargo "+$rust" test --locked --offline --test soundpad_live`. The offline guard cross-checks the 20 grouped IDs against the register, including route order, absent or duplicate IDs, changed topology, calibration drift and failure on re-entry. These synthetic digests do not authenticate a device.

### I-36 read-only comparisons

Run `pwsh -NoProfile -File scripts/m8-saved-list.ps1 -SelfTest` on synthetic data. The [comparator](../scripts/m8-saved-list.ps1) accepts only the observed XML shape for this fixture. It bounds local input, rejects DTDs, forbids external resolution and compares XML children ordinally. It does not establish file ownership, the active application, save authority or disk durability.

On Windows, after a separate operator grant and [lab checks](M8_LAB.md#saved-copy-procedure), pass `-Original $copy -OriginalHash $pinnedHash -Destination $scratch -Phase Associated` to the script. Supply trusted, previously checked paths and a private uppercase SHA-256 of the pre-edit file. This compares the original, exact destination and persisted working copy at rest. `-Phase Saved` checks the disk delta only. It requires exactly one additional named empty category as the last root and identical remaining XML. The caller must separately enforce identity, ACLs, directory inventory, UI and process state, time, prior receipts and load evidence. Never resolve a returned URL or treat a content match as permission to accept a replacement.

On each pin run `cargo "+$rust" test --locked --offline --lib w36_save_sound_list`, `cargo "+$rust" test --locked --offline --test soundpad_live` and the [retained layout controls](#retained-steam-projections). Checkout tests cover exact native path separators, grant binding to the saved destination and failure retention. There is no generic live I-36 selector.

### Offline recovery check

Run `cargo test --locked --lib replacement_identity_mismatch_stops_recovery` without Soundpad. The [scripted P09 test](../src/test_support/m8_tests/recovery.rs) uses a mock transport and a paused clock. After a lost ping, the replacement can return the expected product but report a trial edition during refresh or contradict the refreshed RC version, product version or trial flag on a direct query. Each case checks the exact failure, the command sequence through the first mismatch and retirement of both sessions. Live interruption remains open.

### Status limit recovery

The [live status limit observation](M8_LIVE.md#restart-and-status-recovery) used a test module in a disposable archive. The following PowerShell 7 commands run only the synthetic Windows controls on both Rust versions. Use a clean shell at the repository root with the revision and dependencies cached locally.

```powershell
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$env:CARGO_NET_OFFLINE = 'true'
$env:RUSTUP_AUTO_INSTALL = '0'
$env:RUSTFLAGS = '-D warnings'
$revision = 'a4158be938a248f5eba2211ea7ef8d6a59fcb7e5'
$dir = (New-Item -ItemType Directory -Path "target/status-$([guid]::NewGuid())").FullName
git archive --format=tar -o "$dir/source.tar" $revision Cargo.toml Cargo.lock src README.md
tar.exe -xf "$dir/source.tar" -C $dir
$module = "$dir/src/transport/windows/tests/m8/interrupted_list"
Copy-Item -LiteralPath docs/reviews/evidence/m8/status_limit.rs -Destination "$module/status_limit.rs"
[IO.File]::AppendAllText("$module.rs", "`nmod status_limit;`n")
$case = 'transport::windows::tests::m8::interrupted_list::status_limit::status_limit_controls'
foreach ($rust in '1.100.1','1.88.0') {
    $env:CARGO_TARGET_DIR = "$dir/build-$rust"
    $log = cargo "+$rust" test --manifest-path "$dir/Cargo.toml" --locked --offline --lib $case -- --exact --test-threads=1
    if (@($log -match '^test result: ok\. 1 passed; 0 failed; 0 ignored;').Count -ne 1) { throw 'Missing control' }
    $log
}
```

A scripted peer returns `STOPPED` (seven bytes) or `PAUSED` (six bytes). With a six-byte cap only the longer reply triggers retirement. Check the exact 18- and nine-write sequences respectively, each containing one status request. Keep this manual study outside the package and ordinary CI.

The live selection was `live_status_limit` in the same module, using the exact ignored selector, one test thread and a separate private working directory per compiler. It requires the independent session checks in the report. The external controller pinned the compiled executable by hash and set only four M8 variables in its child, with suffixes `PROFILE=steam-paid`, `BUILD=4.0.35`, `SCOPE=identity` and `LIMIT=status-once`. After a fresh guard it reserved `approved`. The child exclusively created `begun` and then `retired` after checking invalidation and settlement. The controller repeated its identity and handle checks before creating `continue`. The child allowed five seconds for that signal. The controller bounded each side at 20 seconds, checked exit code, empty stderr, two identities, both write counts, exact success summary and final process state. Only its own test child could be terminated. These are local coordination files. They do not authorize another live run.

### Lab entry points

The [first release target](M8_ASSESSMENT.md#staged-engineering-decision) is one paid Steam build on Windows 11 x64. Retain the standalone procedures for deferred work. Record exact Soundpad and RC builds. Use ordinary operator actions to start and license each installation, disposable profiles or test lists, generated clips, and an isolated playback and capture route. Back up or isolate any list used for save/remove cases. Use a controlled device or a lab VM with sufficient audio support for meaningful output and input assertions.

1. Prepare fixture libraries with distinct titles and indexes, plus empty and nested categories, Unicode filenames, a paid large-list fixture, and a standard trial fixture. Begin with `IsAlive`, product/RC version and trial checks, then run P01/P04 before committing the framing backend.
2. Execute all `I-nn` cases against the relevant supported profiles and record an observed outcome per form and profile. For trial limits, record actual denied operations or changed results, and keep within the vendor's trial flow.
3. Exercise Soundpad restart, a busy endpoint where available, lost replies, and recovery. Verify selected/output sound, timing, and capture with observable fixture behavior and test-run evidence. A command returning an acknowledgement alone is insufficient to assert its application side effect.
4. Restore any separately authorized settings and follow the [profile cleanup plan](M8_LAB.md#independent-baseline-and-restoration). Retain the dedicated Steam corpus while referenced. Physical deletion requires separate approval. Retain versions, results by case, duration, evidence type and limitations in the qualification report. Mark any unavailable edition or audio route blocked with the missing prerequisite.

The [integration target](../tests/soundpad_live.rs) has seventeen ordinary checks and three ignored programs. The general read-only program uses the settings below. The [Steam controls](M8_LIVE.md#commands-and-source-identity) have distinct settings for a read-only inventory and an explicitly authorized edit. Never select the whole ignored suite. The [current Steam stop](M8_LAB.md#current-authorization) takes precedence over these instructions. Check the [per-case register](M8_MUTATIONS.md) for the offline guard tests. Run `cargo test --locked --test soundpad_live` and `cargo test --locked --lib m8` first. Follow the [protocol probe register](PROTOCOL.md#open-questions-and-probes). Select one independently identified running profile. A false trial flag cannot distinguish Steam from standalone paid. Set these process-local variables in a dedicated shell and close it after the run.

| Variable | Required value |
| --- | --- |
| `SOUNDPAD_M8_PROFILE` | `steam-paid`, `standalone-paid` or `standalone-trial` |
| `SOUNDPAD_M8_BUILD` | Expected numeric product version `4.x.y` from the installation |
| `SOUNDPAD_M8_SCOPE` | `identity` checks refresh, endpoint, versions and edition. `pacing` adds 72 serialized version queries. `sustained` adds 250 groups of four concurrent read-only callers. `disposable` adds library, category, UI and status checks and requires explicit permission to inspect disposable data. |
| `SOUNDPAD_M8_COUNT` | Set only for `disposable`. Use 0, 1, 3 or 1200 from the fixture. Reserve 1200 for paid. Protocol limits still apply. |
| `SOUNDPAD_M8_CLIPS` | Only for positive counts. Exact generated basename after independent verification. Never pass an absolute path. |

Run `cargo test --locked --test soundpad_live read_only -- --exact --ignored --test-threads=1` once per selected scope and check that exactly one case ran. Use `--nocapture` for sanitized evidence. Each run requires observed RC ≥ 1.1.2, product and trial evidence before proceeding. A count comparison checks consistency with the planned fixture. For populated runs also compare against an independently prepared list. The suite cannot establish provenance or verify an audio effect. The `read_only` test never dispatches mutations. Each ignored native probe requires separate exact selection. Use an empty list for byte-at-a-time reads. Each P09 stop/restart case requires separate approval. Run the [offline controller and native interruption checks](M8_LAB.md#partial-list-recovery) before proposing a partial-list window. The [additional buffered reply case](M8_LIVE.md#buffered-reply-regression) uses a watchdog child and only synthetic endpoints. See [commands and results](M8_COMPATIBILITY.md). Never run unfiltered ignored library tests against a live endpoint.

### P08 process isolation

Use a clean Windows shell with no previous lab or watchdog settings. Set `RUSTFLAGS` and `RUSTDOCFLAGS` to `-D warnings`. Set `CARGO_TARGET_DIR` separately to `target/m7-verified-$rust` for each of 1.100.1 and 1.88.0. Run each command individually and stop on any failure.

```powershell
pwsh -NoProfile -File scripts/m8-windows-filters.ps1 -SelfTest
pwsh -NoProfile -File scripts/m8-windows-filters.ps1 -Toolchain $rust
$env:SOUNDPAD_M7_TRACE = '1'
$case = 'transport::windows::tests::m8::resource_ownership::sdk_child_returns_to_baseline_with_peers_in_parent'
cargo "+$rust" test --locked --offline --lib $case -- --exact --nocapture --test-threads=1
cargo "+$rust" test --locked --offline --test soundpad_live authorization:: -- --test-threads=1
```

The [filter runner](../scripts/m8-windows-filters.ps1) checks 16 Windows filters on a prebuilt executable. Keep the private log in ignored `target`. It records the binary digest, selectors, counts and both output streams before evaluating exit status. Require one matching summary per selection and zero exit code. The recovery filter includes captured success output. `-RecoveryOnly` selects only that diagnostic. The runner adds no retries or time limits to the existing watchdog. Preserve failures before any investigation.

The [P08 regression](../src/transport/windows/tests/m8/resource_ownership.rs) creates ten distinct synthetic pipes in the parent. Numeric tokens identify only generated test names. The supervised child uses the private test backend. Every session runs the same four callers as the live steady workload for 250 batches with no added gap or live identity prelude. Each peer checks all four distinct requests once per batch and remains in the parent until child exit. The child verifies typed responses, write-call count, unchanged generation, shutdown, worker join, queue accounting, settlement and exact handle baseline. Trace events 110–114 give initial handles, session number, connected handles, writes and settled handles. Require one exact pass, ten session records and eight separate authorization tests. Run the [offline signal controls](M8_MUTATIONS.md#approval-groups-and-order) separately. None of these checks needs the Soundpad process.

### Repeated interruption and resource cleanup

Use the [P08 Windows setup](#p08-process-isolation) on each toolchain. The [combined P08/P09 regression](../src/transport/windows/tests/m8/resource_ownership/recovery.rs) uses two synthetic local pipes. The parent hosts both servers. The watchdog child owns one SDK client and opens a short-lived control connection for each interruption. No live endpoint or operator action is involved.

```powershell
$env:CARGO_NET_OFFLINE = 'true'
$env:SOUNDPAD_M7_TRACE = '1'
$case = 'transport::windows::tests::m8::resource_ownership::recovery::interrupted_lists_release_resources_before_reconnect'
cargo "+$rust" test --locked --offline --lib $case -- --exact --nocapture --test-threads=1
```

Each cycle refreshes identity and runs the four concurrent P08 getters. After 16 settled 4,096-byte chunks of a 1,200-entry list, the parent discards the unread remainder and acknowledges the disconnect over the control pipe. The client must report an incomplete message at read time with uncertain delivery, discard the old identity and retire the connection. Require zero outstanding work, zero reserved or active request capacity and the original process handle count before a distinct `GetVersion()` opens the next connection. The new session starts with unknown capabilities.

Require one pass covering 100 cycles and a complete, ordered `GetSoundlist(1)` on connection 101. Trace events 115–119 record the initial handle count, cycle number, settled handles, total data writes (901, excluding control signals) and handles after shutdown and worker join. Events 55 and 56 can record the expected and first observed counts while cleanup finishes. The exact baseline must still hold before every reconnect. This test measures client-side Windows handles and request accounting. Live resource use and recovery need separate evidence.

### Recovery with a full queue

Use the same [offline Windows setup](#repeated-interruption-and-resource-cleanup) on Rust 1.100.1 and 1.88.0. Keep the original test as the comparison with no waiting callers.

```powershell
$case = 'transport::windows::tests::m8::resource_ownership::recovery::full_queue_drains_without_replay_after_interrupted_lists'
cargo "+$rust" test --locked --offline --lib $case -- --exact --nocapture --test-threads=1
```

In each of 100 cycles the [test](../src/transport/windows/tests/m8/resource_ownership/recovery.rs) pauses the active list after 64 KiB. It waits for all 32 default queue slots to fill with 16 searches using 4,096-byte ASCII terms and 16 volume queries. These synthetic calls occupy 65,904 encoded bytes. One extra count query must return `QueueFull` and `NotSent` on the first poll without changing queue accounting.

Only then does the peer disconnect. The active list must report `IncompleteMessage` and `MayHaveExecuted`. Each waiting caller must report its own command, `ServerClosed` at the queue stage and `NotSent`. Require all 3,200 waiting calls to finish (trace event 120), exactly one admission epoch change per interruption, and the same 901 data writes as the original test. Any queued request reaching either connection fails the check. Verify empty request accounting and the original handle count before every reconnect and after shutdown.

### Retained Steam projections

Before live work, run the 58 Windows transport tests, including `pre_spawn_release_preserves_cleanup_deadline_on_late_poll`. It exercises active and retiring reservations without creating a native owner. The protocol test `additional_encoding_boundaries_and_dos_device_components` checks reserved and adjacent valid spellings. The wrapper test `borrowed_validation_precedes_reservation_and_abandonment_releases_capacity` checks all three insertion forms with a full FIFO.

For a separate synthetic Windows latency sample, run `cargo "+$rust" test --locked --offline --release --lib transport::windows::tests::m5_api::native_xml_round_trip_samples -- --exact --ignored --nocapture --test-threads=1`. This uses the same 1,200-row fixture as the large-message test, one fake pipe, 12 warmups and 100 timed public list calls. It measures through receipt of the model and excludes the subsequent assertions and drop. Keep the original portable parser and queue benchmarks separate.

The [read-only inventory](M8_LAB.md#retained-range-and-category-checks) exercises the same [range and parent checks](../src/test_support/m8/retained.rs) as the [scripted regression](../src/test_support/m8_tests/retained.rs). Run the following separately on both Windows toolchains. Require exactly one passing selection each.

```powershell
foreach ($case in 'test_support::m8_tests::retained::retained_slices_and_wrapped_parent_stop_at_first_inconsistency',
                  'transport::windows::tests::pipe_exchange::t03_single_large_server_message_read_in_tiny_client_chunks_with_multibyte_utf8',
                  'transport::windows::tests::m5_api::m8_native_large_sound_list_preserves_structured_fields') {
    cargo "+$rust" test --locked --lib $case -- --exact --test-threads=1
    if ($LASTEXITCODE) { throw 'retained projection check failed' }
}
```

The first selection is portable. It runs eighteen getter requests through the worker in the success case, checks the exact ledger and verifies retirement. Thirteen corrupted fixtures require a prefix ending at the first discrepancy. Keep the original trial, identity, one-use and integration guards. The two native tests cover fragmented UTF-8 and large structured response handling on fake pipes. The independent [live split](M8_LIVE.md#retained-range-and-subtree-checks) used a separate reader.

## Bounded synthetic campaigns

Check the auxiliary library and both binaries on stable before running the nightly campaigns. The library has no benchmark target of its own. The SDK workspace runs the property tests and the SDK benchmark. The Linux compilation job checks this separation even when the nightly jobs are skipped.

```sh
cargo +1.100.1 check --manifest-path fuzz/Cargo.toml --locked --all-targets
cargo +1.100.1 clippy --manifest-path fuzz/Cargo.toml --locked --all-targets -- -D warnings
```

The [checkout-only fuzz crate](../fuzz/Cargo.toml) imports the private production modules and the portable seed oracles. The [M8 CI jobs](../.github/workflows/ci.yml) select Ubuntu 24.04 for this draft branch only. With nightly-2026-11-15 and cargo-fuzz 0.13.2, run from the root after seeding each target's separate corpus with the four synthetic literals from CI.

```sh
cargo +nightly-2026-11-15 fetch --locked --manifest-path fuzz/Cargo.toml
for target in encode_command parse_response
do
  cargo +nightly-2026-11-15 fuzz run "$target" -- -max_total_time=300 -max_len=65536 -rss_limit_mb=2048 -timeout=10 -print_final_stats=1 || exit 1
done
git diff --exit-code -- fuzz/Cargo.lock
```

The parser feeds each raw input to three XML forms plus a first-byte-selected descriptor over the remainder. Both targets stop at 64 KiB per input. Larger reply and model caps remain separate deterministic tests. Keep failing inputs private, record the digest and replay before minimizing. No live payloads, peer access, customer data or generated corpus in Git.

The ordinary portable `protocol::tests::m8_corpus::synthetic_seed_replay` uses 18 synthetic seeds across all descriptors, exact and undersized byte budgets, Unicode, status and XML variants. Two additional ignored campaigns use the same seed table and deterministic xorshift32 stream starting at `0x4d380001`, 100,000 cases each. Each case edits a seed one to eight times. The encoder compares UTF-8 wire bytes, representability, preflight, output reuse and cap handling for search and root category creation. Invalid byte sequences become replacement characters only on the typed string input path. The parser receives raw bytes against a rotating descriptor and three structured response shapes (RC-23, RC-53 and RC-54). It checks encoding rejection, cap precedence and equality of typed outcomes under sufficient budgets. These cases supplement the coverage-guided Unix nightly jobs. Both encoder campaigns also check strict Windows-1252 preflight and encoding agreement, ASCII syntax and the byte cap. Preserve any failing seed and index before minimizing.

```powershell
foreach ($case in 'mutate_encoder','mutate_parser') {
    $selector = "protocol::tests::m8_corpus::$case"
    cargo "+$rust" test --locked --release --lib $selector -- --exact --ignored --test-threads=1
    if ($LASTEXITCODE) { throw 'Campaign failed' }
}
pwsh -NoProfile -File scripts/m8-profile.ps1 -Toolchain $rust
```

Require one pass per campaign. Profile on an idle Windows lab host. The profile script starts five private synthetic test children serially, each with a 120-second limit and a five-second shutdown check. The target loops through ten million scalar parses, 1,000 parses of 1,200-entry XML, 250 near-cap text parses, 50 scripted queue sessions or five fake-pipe sessions. Each queue or pipe session includes 32 warmups and 5,000 measured calls. The parent reports process CPU and wall milliseconds and observed maxima of private bytes, working set, handles and threads at nominal 10 ms waits. Sampling misses short peaks, includes setup and teardown and cannot establish allocation counts or leak freedom. Keep the ordinary M7 benchmark, historical stress and 15% p95 review gates separate.

## Performance and resource measurements

The [M8 offline profile](reviews/evidence/m8/PERFORMANCE.md) records both Rust versions, the matched latency comparison and memory between reconnects. Its [checkpoint script](reviews/evidence/m8/measure-recovery.ps1) rebuilds a pinned local Git archive under `target` and pauses only the synthetic client. Use the unmodified benchmark below for latency.

For the [offline allocation analysis](reviews/evidence/m8/ALLOCATIONS.md), add `-Allocations` to the checkpoint script. This opt-in mode requires the exact cached counter source listed in the report. It measures outstanding Rust allocation requests separately from Windows private bytes. It also tests the counter against known allocations and an empty runtime.

For [native Windows heap analysis](reviews/evidence/m8/NATIVE_HEAP.md), run `pwsh -NoProfile -File docs/reviews/evidence/m8/measure-recovery.ps1 -Cycles 1000 -NativeHeap` on Windows x64. This independent mode keeps the default allocator and records heap usage before and after recovery, list release and shutdown. Run each mode in a separate process.

For the [extended offline recovery test](reviews/evidence/m8/STRESS.md), run `pwsh -NoProfile -File docs/reviews/evidence/m8/measure-recovery.ps1 -Cycles 10000 -NativeHeap`. This mode runs one continuous 10,000-cycle process per workload on each Rust pin. It samples after cleanup every 250 cycles plus six early checkpoints. Both shorter modes retain their four-round schedules.

For the [one-hour offline endurance test](reviews/evidence/m8/ENDURANCE.md), run `pwsh -NoProfile -File docs/reviews/evidence/m8/measure-endurance.ps1` on Windows x64. The two optimized clients run concurrently against separate synthetic pipes. Each keeps the same client for 3,600 seconds of full-queue recovery, excluding sampling pauses. The driver records paired measurements every 30 seconds and one after shutdown. Use `-SmokeOnly` for a six-second check of both clients and the sampler.

Run `pwsh -File scripts/m7-bench.ps1 -Toolchain 1.100.1` and repeat for `1.88.0`. The script builds the optimized private test harness, passes its exact executable to `cargo bench --locked --bench sdk`, and verifies one completed test and every expected sample row. The custom target skips measurement during ordinary all-target runs. Each case has 32 warm-up operations and five runs. Each run uses 1,000 samples, or 50 for the 16 MiB minus one byte fixture. It reports nearest-rank p50/p95/p99 in nanoseconds and batch throughput.

The suite samples five-byte numeric parsing, a 9,115-byte structured fixture, cap-adjacent text parsing, 16-lane scripted batch admission to responder, and the Windows fake-pipe round trip. Windows counts process handles before fixture creation, while connected, and after worker join and fixture teardown. The sustained workloads record queue capacity and native pre-submission process-handle high-water separately. Record hardware, OS, toolchain, fixture and runner load for comparisons. Use the identical harness and controlled runner for the existing greater-than-15% p95 review gate. Per-class allocation and CPU profiling and real Soundpad measurements require separate authorization.

## M2 & M3.2 portable protocol test suite

M2 adds 37 deterministic unit and `proptest` suites inside `src/protocol/tests/` (`descriptors`, `encoding`, `response`, `xml`, `redaction`, and `properties`), plus 1 M3.2 cooperative control boundary test covering non-XML shapes (`non_xml_shapes_check_cooperative_control_before_and_after_parsing` — **`38` runnable tests total**), executed by `cargo test --locked protocol` and `cargo test --locked --all-targets --all-features` on Rust `1.100.1` and Rust `1.88.0`. Tests verify all 58 `U-01`..`U-58` byte-level command fixtures, non-allocating preflight parity, empty single-command destination buffer and reservation error contracts, control/quote/path rejections, request (`64 KiB`) and response (`16 MiB`) limits, ambiguous status/text handling, XML depth/element/attribute/cumulative-field/icon/model-memory bounds, cooperative deadline/cancel checks across XML and non-XML shapes, diagnostic redaction, and bounded property invariants. Real-Soundpad `I-01`..`I-58` suites remain planned for M5–M8.

## M3 Windows transport test suite

M3 places portable transport policy/source-audit tests inside `src/transport/` and Windows fake-pipe tests inside `src/transport/windows/tests/`, executed via `cargo test --locked transport` (preserves zero `pub` items in `src/lib.rs` during M3 instead of an external `--test windows_pipe` seam):

- **Portable transport tests (`5` runnable tests on Windows; `6` on Linux and macOS):** Verify checked monotonic deadline rounding (including sub-millisecond ceiling to `1` ms and clamping strictly below `INFINITE`/`NMPWAIT_WAIT_FOREVER`), `24`-hour timeout validation (`1ns..=86400s`), `DEFAULT_CHANNEL_DELIVERY_GRACE` (`75ms`) vs `cleanup_timeout` (`1s`), `ResponseAccumulator` logical `len` vs requested/actual capacity checks, diagnostic redaction and all `TransportError` / `FramingFailureKind` / `AvailabilityKind` / `TransportStage` / `FrameDisposition` classifications, `UnsupportedPlatform` on non-Windows hosts (`stub.rs`), and comment/literal-aware Rust source-policy lexical auditing (`src/transport/audit.rs`).
- **Windows fake-pipe, FFI-invariant, and policy suite (`24` runnable Windows cases covering planned scenarios `T01`–`T26`, review scenario `T27`, M3.2 boundary `T28`, coordinator timestamp scenario `T29`, and inline `ffi` / `tests::ffi` settlement invariants and isolated uncertain-retention tests):** Verify release-enforced `WidePipeName` / `validate_nul_terminated_utf16` / `validate_finite_timeout_ms` / `RawReadBuffer::try_new` / `classify_overlapped_result` preconditions without Win32 calls (`ffi.rs`), exclusive `&mut TestPipeServer` ownership and `TestOverlappedGuard` settlement/fail-closed buffer retention and exact write byte-count checks (`tests/ffi.rs`), single-message chunking via `1`-/`32`-/`4096`-byte reads, exact buffer boundary completion, `cap` bounds, partial `ERROR_MORE_DATA` disconnects, absent/busy-timeout/busy-recovery/SDDL `AccessDenied` endpoints, subprocess-isolated `SECURITY_IDENTIFICATION` vs `SECURITY_ANONYMOUS` impersonation checks (fail-closed `RevertToSelf` with `abort()` on unwind error), `PIPE_TYPE_BYTE` rejection, `SetNamedPipeHandleState(PIPE_READMODE_MESSAGE)`, pre-write `PeekNamedPipe`, blocked/timeout/delayed-recovery `WriteStep::Pending`, read cancel drains, post-`prepare_submission` pre-submit cancel/expiry (`NotSent` pre-write & `MayHaveExecuted` pre-read), post-parse pre-commit cancel/expiry guarantees (`Ok(ExchangeResult)` never reported past deadline/cancel), `WAIT_FAILED` handling, `PipeConnection::drop` non-blocking retirement and `CleanupTimedOut` `shutdown()` re-wait bounds, `InputError` preservation without connection invalidation, natural completion racing `CancelIoEx` (`ERROR_NOT_FOUND`), intentional native owner-thread panics (pre-write, pending read IRP, completion processing), atomic `RetirementCoordinator` poisoning/overflow/timeout barriers, before-deadline settlement observed after the deadline vs after-deadline settlement (`T29`), complete malformed vs lost framing, and isolated `150+`-cycle mixed healthy/fault/timeout/cancel/oversize/panic-drain `GetProcessHandleCount` baseline parity. The Windows `transport` filter currently runs `31` tests with `3` ignored live probes; this includes the `24` Windows cases and `2` portable absolute-deadline conversion tests. Linux and macOS run the portable transport cases only. Filtered Tier 2 live read-only probes (`live_tier2_readonly_steam_framing_and_version_identification`, `live_tier2_readonly_steam_framing_and_version_anonymous`, and `live_tier2_p01_small_read_buffer_checks` in `src/transport/windows/tests/probes.rs`, run strictly via `--exact --ignored --nocapture --test-threads=1` against production `DEFAULT_PIPE_NAME`) passed against manually launched Steam Soundpad `4.0.35` (`RC 1.1.2`, `IsTrial = false`) on both Rust `1.100.1` and `1.88.0`.

## M4 client lifecycle test suite

M4 places portable deterministic `MockTransport` phase-barrier tests (`src/client/tests/matrix.rs`, `34` portable tests across Windows/Linux/macOS + `1` `#[cfg(windows)]` `RetirementCoordinator` wakeup stress test) and Windows overlapped fake-pipe teardown/abort/dormant-drop/panic/startup-destruction/timerless-runtime/submission-boundary tests + `1` opt-in `#[ignore]` public `Client` read-only live smoke probe (`src/client/tests/win_teardown.rs`, `13` runnable + `1` `#[ignore]` Windows tests) under canonical `lifecycle` module paths (`cargo test --locked lifecycle`: **`48` runnable + `1` `#[ignore]` tests on Windows; `34` runnable tests compiled cleanly for Linux/macOS**, plus `3` doctests via `cargo test --locked --doc --all-features`):

- **Portable lifecycle suite (`34` runnable across Windows/Linux/macOS):** Covers `ClientConfig` bounds and absent-runtime checks (`RuntimeUnavailable` without panic), non-Windows `UnsupportedPlatform` rules, `RemoteControlVersion` / `ProductVersion` formatting & `Ord`, `ping` / `product_version` / `remote_control_version` / `is_trial` happy paths and `RC-58` `IsTrial` rejection (`L01`–`L04`), `16`-clone FIFO ordering & zero cross-talk (`L05`), `32+1` saturation (`QueueFull` `NotSent`) and zero-alloc oversized preflight (`L06`–`L07`), unpolled queued timeout & pre-dispatch abandonment (`L08`–`L09`), `RequestSlot` CAS tie & pre-write abort (`L10`–`L11`), mid-flight deadline expiry `MayHaveExecuted` without replay (`L12`), post-commit single-caller drop preservation vs timeout invalidation (`L13`–`L14`), `CompleteFrame` preservation vs invalidation epoch rotation & backlog drain (`L15`), reconnect deadline clamping (`L16`), idempotent queue-bypassing `shutdown()` & final drop cleanup (`L17`–`L18`), sticky poison (`L21b`), static `Send`/`Sync`/`Clone` & redaction (`L22`), independent queued timeout and prompt abandoned-entry reclamation while active exchange stays blocked (`L23`–`L25`), worker dropped before first poll & mid-connect drop retirement (`L26`–`L27`), shutdown racing active-cancel-token publication (`L28`), continuous old-generation reservation capacity accounting across epochs (`L29`), single `RequestSlot` arbitration & strict success deadline (`L31`), shared single-initiation `cleanup_timeout` across staggered concurrent `shutdown()` callers (`L33`), documented missing-timer-driver panic before worker/native startup (`L34`, no speculative production `catch_unwind`), initial/lazy connect failure recovery (`L36`), pre-write caller abandonment during lazy `Connecting` keeping healthy sessions without dispatch (`L37`), coordinator poison status survival and settled retirement winning ties on `shutdown_deadline` (`L38`–`L39`), prompt invalidating-exchange error delivery (`L40`), prior-retirement timeout followed by delayed shutdown settlement/cleanup outcomes (`L41`–`L42`), both shutdown/response commitment winners (`L43`), lazy reconnect consuming only the original request deadline (`L45`), shutdown settlement timestamp arbitration across delayed worker polls (`L47`), worker abort during a held reconnect (`L48`), shutdown notification and cancellation of a held reconnect (`L54`), and worker panic or runtime destruction during a held reconnect (`L55`).
- **Windows native overlapped & wakeup-race suite (`13` runnable + `1` `#[ignore]` on Windows):** Covers `RetirementCoordinator` `150`-cycle concurrent `wait_until_retired_async` / `reserve_generation_async` wakeup race stress (`L30`), subprocess-isolated `TestPipeServer` `ReadFile`-pending disposable `Runtime::drop` (`L19`), `JoinHandle::abort` (`L20`), controlled worker panic (`L21a`), dormant `current_thread` runtime final external `Client` drop closing an idle `"sp-pipe-owner"` handle cleanly without polling (`L32`), runtime destruction mid-`WaitNamedPipeW` connection retry (`L35`), timerless Windows startup without native owner acquisition (`L44`), caller cancellation at the native submission boundary (`L46`), delayed retirement covering initial connect timeout/cancellation (`L49`), failed async startup handshake (`L50`), shutdown during connection startup (`L51`), lazy reconnect timeout with old generation still coordinator-owned (`L52`), worker loss during native submission commitment (`L53`), and a late async Windows exchange poll with the delivery grace already expired (`L56`). `live_tier2_public_client_readonly_smoke` remains `#[ignore]` and opt-in.

### M8 lifecycle regressions

The M4 counts above describe the historical suite. M8 adds L64 for expiry, closing and worker-loss batches with panicking wake and payload destructors, L65 for held busy startup, L66 for timeout-triggered pre-write cancellation, and isolated L67 for shutdown notification during worker loss. Require 59 Windows and 42 portable lifecycle passes. T28 adds a failed native preparation and checks zero writes. Also run `cargo test --locked --lib --features quick-xml/escape-html rejects_dtd_external` for downstream feature unification.

## M6 discovery and capability suites

Run `cargo test --locked --lib` with each filter. Confirm selection using `-- --list`. These gates leave the ignored live probes disabled.

| Filter | Evidence |
| --- | --- |
| `discovery::tests::` | Portable registry and path fixtures, hive/view provenance, both caller-declared distributions, duplicates, staleness, access limits, malformed data, bounds and redaction. Linux and macOS additionally exercise runtime-free UnsupportedPlatform. |
| `discovery::windows::ffi::tests::` | Windows native file metadata, isolated HKEY cleanup, native return classification fixtures and bounded prefix walk. |
| `client::tests::capabilities::` | All 58 descriptor rows, four version floors, trial denials, 24 completion orders, cancellation/deadline, stale pins, endpoint states and worker loss. |
| `m6_capabilities::` | Windows isolated fake pipes with native write counts, no mutation replay, replacement state, and runtime destruction in a subprocess. |
| `lifecycle` | Existing lifecycle cases including L48 and augmented L57–L63. Verify before-reply revocation, retirement fencing and healthy frame reuse. |

The four ignored live smoke tests preserve their exact opt-in invocations. The [M8 qualification record](M8_COMPATIBILITY.md) tracks the integration target and separate native and operator probes. P12 and P14 require authorization. [Read-only procedures](PROTOCOL.md#m6-read-only-p12-and-p14-qualification)

## M7 synthetic qualification

| Filter | Evidence |
| --- | --- |
| `m7_watchdog` | Exact libtest selection, bounded output, failed child, timeout and reap, and late observation. |
| `m7_workload` | Three 1,000-call schedules across 16 clones, with 1,100 exchanges per schedule. Scripted transport on every platform and a unique local Windows fake pipe. |
| `m7_recovery` | Two concurrent pinned refreshes across an invalidating mutation, five 20-cycle scripted and Windows fault cohorts, and 100 consecutive replacements on one native-backed client. |
| `m7_prolonged` | Windows cleanup before and after caller expiry, abandonment by both Tokio runtime flavors, and the idle handle-count control for `t17`. |
| `m7_limits` | Bounded properties for byte-size accounting, malformed UTF-8 and XML, and UTF-16 registry fixtures. |

The two `m7_prolonged` teardown tests hold the owner immediately before read submission while the fake server receives the ping. They check that the pending notification is still absent, release submission and wait for the owner to report `ReadStep::Pending`. Only then do they drop the runtime or start shutdown. The separate pre-drain pause keeps native ownership observable during cancellation. The idle control uses neither hook.

Run each non-empty platform filter with `cargo test --locked --lib <filter>`. Linux and macOS have scripted workload, recovery, watchdog, and limit suites. Windows additionally exercises native workload, recovery, and prolonged cleanup. Run `pwsh -File scripts/m7-history.ps1 -Toolchain 1.100.1` and repeat for `1.88.0` on Windows. It runs 100 focused L48 cases, 20 full lifecycle suites with normal parallelism, and 10 isolated `t17` repetitions. Keep the first unexpected result and stop for investigation before repeating qualification.

The watchdog supervises direct synthetic children without descendants. It observes process status with a monotonic clock, with separate 75-second L48 and 180-second native budgets and five seconds to confirm reap. Its bounded trace keeps only 256 numeric events and no raw output, paths or panic payloads. Native settlement is verified by the coordinator and the live resource checks within successful children. Handle measurement before recovery also allows the worker to finish retirement and release its cancellation hook.

### Windows failure diagnostics

[Two hosted failures](M8_LIVE.md#windows-first-failures-at-5e16d73) require separate investigation. Preserve the first result and the exact compiler, executable, selector, scheduling conditions and trace before considering a fresh qualification.

- L49 samples monotonic offsets from the original start. The first poll and task return bracket the connector work. The caller's barrier observation can lag the actual owner signal. The caller's final elapsed sample still includes the join and classification. The failure message reports all four. Keep the 150 ms deadline, strict <225 ms caller return, 250 ms retirement delay and cancellation arm intact.
- For the native recovery cohorts, 51 and 52 retain the zero-based cycle before setup and before the mutation. A failed replacement ping adds events 100–105 only on error. In order they record elapsed microseconds, [stage and kind codes](../src/transport/windows/tests/recovery_trace.rs), definitely unsent (1 for yes), Win32 code (maximum u64 when absent) and cumulative native write calls in that cycle. Stage or kind zero means unclassified. A write call cannot establish receipt. Event 106 reports the peer stop flag on a read returning no message. It can follow teardown. Preserve all error, generation, count, transcript and quiescence assertions.
- Run `cargo "+$rust" test --locked --lib transport::windows::tests::recovery_trace::distinguishes_unsent_connect_from_uncertain_io_without_payloads -- --exact --test-threads=1` on Windows. This compares a synthetic unsent connect timeout and uncertain I/O error. The existing watchdog still retains at most 256 numeric events. No additional locks or string payloads are needed.

### M7 manual reliability monitoring

Run on a quiet isolated Windows runner weekly for four weeks and once per release candidate. Record the actual responsible Beaterlabs Windows qualification maintainer before activation. Pin the source SHA, build with Rust `1.100.1` and `1.88.0` in separate target directories, then run qualification without concurrent compilation. Keep ordinary lifecycle parallelism. For each toolchain and session:

1. Use `scripts/m7-history.ps1` for 100 focused L48, 20 complete lifecycle and 10 isolated `t17` executions. Retain the exact selected executable and case counts.
2. Run the pinned toolchain's prebuilt libtest executable 100 times with `--exact client::tests::win_lifecycle::l49_async_connect_timeout_and_cancellation_return_before_native_settlement --nocapture`. Require exactly one passing test on every execution. Preserve L49's 150 ms deadline, less-than-225 ms return assertion, 250 ms retirement delay and settlement checks.
3. Use the prebuilt harness with `m7_workload` and `m7_recovery`. Require two and four passing tests respectively. Preserve all three 1,000-call schedules per backend and the exact transcript checks, the native fault cohorts and the single-client recovery suite. Record separately any authorized detached FIFO or pressure diagnostics.

Retain source and toolchain, exact commands and counts, runner conditions, bounded redacted traces, and the first unexpected outcome. Stop immediately on an unexpected result. The responsible maintainer must record the disposition before any retry. This schedule is manual. Bounded synthetic runs leave future reliability and real Soundpad qualification open. [Historical and detached evidence](reviews/evidence/m7/README.md)
