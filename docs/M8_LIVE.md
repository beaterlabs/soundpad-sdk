# M8 populated Steam qualification

**Partial, 2026-12-13.** The operator identified this dedicated Steam paid 4.0.35 installation and visibly empty All sounds view before inspection. The [grant](M8_LAB.md#current-authorization) permits synthetic list edits, category creation and disposable UI changes. No backup drill is needed on this profile. No playback, recording, device, volume, license, registry, personal file or physical deletion changes were made. Both the [ping restart](#operator-recovery-windows) and the [later restoration](#operator-list-window) were separately authorized. Keep the corpus, both controls and receipts in place. **Do not run `cargo clean` on their containing directory** while Soundpad references the media.

| Profile | Queries attempted | Mutations attempted | Qualification |
| --- | ---: | ---: | --- |
| Steam paid 4.0.35, RC 1.1.2 | 19/19 | 17/39 | 36/58 forms have observations. Several failed or have incomplete effects. |
| Standalone paid | 0/19 | 0/39 | Separate provisioned session required |
| Standalone trial | 0/19 | 0/39 | Separate provisioned session required. Retain all four SDK trial denials. |

The [empty checkpoint](M8_COMPATIBILITY.md#live-form-coverage) records the 19 queries. The mutation IDs attempted here were I-11–17, I-31–35, I-45, I-46 and I-49–51. The remaining 22 are I-01–10, I-36, I-39–40, I-42–44, I-47–48, I-52 and I-55–57. Preserve every untested variant in the [register](M8_MUTATIONS.md), including the original Unicode and icon scenarios. No release or merge approval follows from this coverage.

## Independent baseline and methods

Windows 11 Pro 10.0.26300 x64, ordinary account, PowerShell 7.7.1. The single session started at 21:45:39 IST. Private PID, start ticks, image and window checks distinguished it from the earlier session. File/product 4.0.35, non-trial, RC 1.1.2, stopped, recording position zero. The [empty observation](M8_COMPATIBILITY.md#independent-count-and-read-only-observations) agreed with the visible count. Independent inspection found a 52-byte empty list, two root categories and no sound nodes. Hidden All sounds (1, type 1) and the ordinary default (2) were distinct. No personal list or saved backup was opened.

- `python -I scripts/m8-fixtures.py --verify m8-clips-gwh2_2ve` checked 1,200 files against manifest SHA-256 `93e992a077d5a8b25c7ea9d3b3c82f7eba186014272edc14024d07ad21f3930b`. A is row 1, `café 日本語 🎵.wav`, SHA-256 `308c8729016f5b148f5d559a6ddb840c8775ac238325b13f808e137eca36572e`. `ffprobe -v error -select_streams a:0 -show_entries stream=codec_name,sample_rate,channels,duration,nb_frames -of json "$($f.FullName)"` on A confirmed mono 16 kHz PCM s16le, eight seconds. B and C are rows 2 and 3, distinct paths and hashes for `duplicate.wav`. Rows 4–1,200 have 4,000 frames each.
- After the first two edits, `python -I scripts/m8-fixtures.py --make-controls m8-clips-gwh2_2ve` created two copies of A under the sibling controls directory. `python -I scripts/m8-fixtures.py --verify-controls m8-clips-gwh2_2ve` checked both byte for byte and rechecked the corpus. Internal fixture IDs 1201 (`café 日本語.wav`) and 1202 (D, `control.wav`) are independent of Soundpad indexes.
- An independent PowerShell observer used .NET `NamedPipeClientStream('.', 'sp_remote_control', 'InOut', 'Asynchronous', 'Anonymous')` with 1,000 ms connect, message mode, a five-second cancellation source per getter, 4,096-byte reads until `IsMessageComplete`, 4 MiB cap and strict UTF-8. XML used a null resolver, prohibited DTDs and a 4 MiB character bound. The sequence checked `GetRemoteControlVersion()`, `GetVersion()`, `IsTrial()`, `GetPlayStatus()`, `GetRecordingPositionInMs()`, `GetSoundFileCount()`, `GetSoundlist()`, `GetCategories(true, false)` and the following version. File identities came from the local manifest and control mapping. Never open returned URLs. A second decoder can check the SDK independently but both observe the same server.
- Separate UI observations used a reviewed temporary PowerShell child with a ten-second bound. It sampled only the two identified Soundpad `wxDataView` client areas in memory via `PrintWindow`, checking process, window ownership and class. No desktop capture or images were saved. The helper SHA-256 was `ff56b0d2447712692bd981218aa38a3dbd17a6b6ede353129e46db0172a1ffc4`. Comparisons used scanline fingerprints of alternate green samples and highlighting bands. They establish layout changes, with limited evidence for focus, hit identity or panel state.

## Commands and source identity

The SDK writes used [995ff0f](https://github.com/beaterlabs/soundpad-sdk/commit/995ff0f820a1d790669af85f4b92689daf1b8d8a), Rust 1.100.1 only. Test sources evolved between distinct cases. The local Git trees below use that commit as base with `tests/soundpad_live.rs` and `tests/lab/steam.rs`, plus `scripts/m8-fixtures.py` from the third row and `src/transport/windows/tests/m8.rs` from the sixth. These local input identifiers were recorded during the experiments. They are separate from the published commits. The draft harness has further guards. Preserve the 32 exclusive journals, including the independent encoding experiment. Never replay this sequence.

| Local input tree | Case or read-only control |
| --- | --- |
| `615232604b9dff785a1380ede8047090d4442be7` | `singleton` |
| `7a9b5b265f91ebb19a7705fc10a6fb2751fb8807` | `ascii-control` |
| `6da60393b9788ef2df53d245f2a6cbc7a50ba9d8` | `b`, `duplicate`, `bc`, `bmp`, `plain` |
| `6afb6b1abecedb74164b9bbf7eeb03985a6335e3` | `category-first`, `fourth`, `four` on pinned Rust |
| `7b8ae83797c7c67ab2da98ee6b012b20987e85f3` | `four` on MSRV, `undo-fourth`, `redo-fourth`, `append-0005-to-1200`, `large` |
| `60c5c047644280bc4e91370f9fca956df43b9320` | Native large control on both compilers |
| `ec0c10e5290786dedc0aa044a731208ec0f2c483` | `root` |
| `8defa098acedaadbea2709bdc18339ba2948e94a` | `empty`, `child` |
| `ec08a36d1857452725d3fa24462ce2f375d522ef` | `member-c` |
| `30bc2afb13cb3e8c01beafbac1b073b56598670f` | `member`, `prepend-control`, `nested` |
| `c0b45f59f71b86b8fdeee6f03a6fe961807742ee` | Ten UI steps |
| `648ec48e070ae15d68cbdf6543905dd53e17f4ba` | `remove-control-list-only` |
| `7370613a7c717a3e9878da54d47387700d71d82c` | Six grammar cases |

Use the [same warning and target settings](M8_COMPATIBILITY.md#synthetic-and-engineering-checks) for each compiler. The process-local settings below omit the `SOUNDPAD_M8_` prefix. All used `PROFILE=steam-paid`, `BUILD=4.0.35` and `CLIPS=m8-clips-gwh2_2ve`. Never run an unfiltered ignored suite.

- Individual edits used `SCOPE=synthetic-list-only`, `APPROVAL=dedicated-steam-4.0.35-no-audio`, `SESSION` equal to the independently checked process UTC start ticks and a single `STEP`. Only removal used `SELECTION=subset-first-1202-only`. Count and layout absent. Command was `cargo "+$rust" test --locked --test soundpad_live steam::disposable_step -- --exact --ignored --nocapture --test-threads=1`.
- Each listed read-only layout used `SCOPE=control-inventory`, `LAYOUT` set to its name, approval and count absent. Command was `cargo "+$rust" test --locked --test soundpad_live steam::control_inventory -- --exact --ignored --nocapture --test-threads=1`. Each of `b`, `bc`, `category-first`, `four`, `large`, `member` and `nested` passed on 1.100.1 and 1.88.0 in its respective window.
- At exactly 1,200, `SCOPE=disposable`, `COUNT=1200`, `LAYOUT=large`, approval absent. Both passed `cargo "+$rust" test --locked --lib m8 --quiet` and `cargo "+$rust" test --locked --lib transport::windows::tests::m8::control_message_size_and_following_reply -- --exact --ignored --nocapture --test-threads=1`. This is a distinct control. The original manifest-order probes retain their strict assertions.

## Observations and first failures

Times are UTC on 2026-12-13, from the journal close times. A mismatch ended that experiment. Independent reads reconciled the state before any different case. No uncertain command was replayed. New cases used distinct arguments or separately identified actions. A later successful observation does not erase the failed check.

| UTC | Form and step | Result |
| --- | --- | --- |
| 16:48:37 | I-31 `singleton` | **Failed.** A returned R-204 at parse, `MayHaveExecuted`. Two independent observations still showed zero. |
| 16:49:51 | I-31 `ascii-control` | **Failed immediate count check** after acknowledgement. Later B alone, exact URL, title and 0:08. Full list 277 bytes. Suffix from 2 and ranges 2–2 and 2–3 each empty, 52 bytes. |
| 16:52:22 | I-31 `duplicate` | C appended. Two count observations, 24,591 µs. Full B,C 490 bytes. Suffix and both ranges returned only C. |
| 16:52:28 | I-32 `bmp` | **Failed.** The byte-identical copy of A without the emoji, inserted at 1, returned R-204, `MayHaveExecuted`. No change observed. |
| 16:52:41 | I-32 `plain` | **Failed global order.** D at 1 acknowledged. Count three after 28,359 µs. The expected D,B,C failed the identity assertion. Actual global B,C,D, category 2 D,B,C (3,1,2). Independent full list 700 bytes, suffix 487, 2–2 C 277, 2–3 C,D 487. Separate `category-first` checks passed. |
| 16:53:36 | I-31 `fourth` | Row 4 appended after two observations, 25,359 µs. Four entries, 912 bytes. The 250 ms clip showed 0:00. |
| 16:54:26–31 | I-34 `undo-fourth`, I-35 `redo-fourth` | Only the just-verified synthetic edit changed. Count three then four after 86 and 144 µs respectively. Exact identities verified. |
| 16:55:22 | I-31 `append-0005-to-1200` | 1,196 serial additions in 37,018 ms. Verified all 3,592 journal lines for the ordered submit, acknowledge and verify triples plus header and completion. Each row checked by range. Full global and local orders matched the control. |
| 16:56:54 | I-45 `root` | **Failed Unicode.** UTF-8 `M8 café` with parent −1 was acknowledged but stored as `M8 cafÃ©`, root 3. |
| 16:57:41 | Independent I-45 encoding experiment | One distinct request `DoAddCategory("M8 € café", -1)` in strict Windows-1252, SHA-256 `84e3541e7d0b59af0ed43a10666d82cb7747b5eaca650a412d9f2807e5261b01`. Five-byte R-200. Strict UTF-8 XML contained the exact new name at root 4. This separate .NET experiment is outside the SDK. |
| 16:58:06–16 | I-45 `empty`, `child` | Under root 4, child 5 Empty matched. **First check failed** for Subset, later verified as child 6. Earlier category journals for root and child reached post-ack checks before logging the acknowledgement. Current code logs it first and only polls while the previous metadata is unchanged. |
| 16:59:00 | I-46 `member-c` | **Failed reuse hypothesis.** Position 1 in Subset created a new global entry 1201 for C, not the original index 2. Full list 257,173 bytes. Independent comparison found only the index differed in the checked fields. |
| 17:00:27 | I-46 `prepend-control` | D at position 1 created global 1202. Subset order 1202,1201. Full list 257,386 bytes. |
| 17:02:30–48 | I-49 `default-category`, I-17 `scroll-to`, I-16 `scroll-by` | Long list and category 2 highlight observed. Scrolling to 100 changed viewport, absolute origin unresolved. Scrolling by +2 shifted 162/162 sampled content lines by 44 pixels, consistent with two 22-pixel rows. |
| 17:02:58–17:03:30 | I-11 `search`, I-13 `previous-hit`, I-14 `next-hit`, I-12 `reset-search` | ASCII `duplicate` highlighted the second Subset row. Previous changed to the long view. Next reproduced the earlier 444 list and 526 category scanlines. Reset changed highlighting. Panel closure, wrap semantics and Unicode search remain unverified. |
| 17:03:37–17:04:01 | I-50 `previous-category`, I-51 `next-category`, I-15 `select-row` | Previous highlighted Empty (y 60–79). The generic observer rejected the uniform blank list. A separate category observation confirmed the band. Next restored Subset (y 80–99) and the earlier 444/526 lines. Row 1 moved the highlight to the first band. |
| 17:05:18 | I-33 `remove-control-list-only` | Fresh pane comparison and full preflight before `DoRemoveSelectedEntries(false)`. Exactly global 1202 disappeared. Original D at 3 survived. Subset retained only C at 1201. Corpus and control hashes intact. |
| 17:06:53–17:07:04 | I-45 `comma`, `parentheses`, `backslash`, `length64` | Exact `M8,comma`, `M8(parentheses)`, `M8\slash` and `M8-` plus 61 a characters. |
| 17:07:06 | I-45 `length256` | **Failed.** Acknowledged `M8-` plus 253 b characters. Stored only the first 200 ASCII characters. Stopped the length sequence. |
| 17:07:19 | I-45 `spaces` | Separate punctuation case stored both outside spaces in the 11-character name. |

### List and category verification

P04/P10 at 1,200 control entries established a 256,957-byte full list across 63 native 4,096-byte reads on both compilers. Message type flag 4, read mode flag 2, then the distinct six-byte I-29 response. Suffix from 2 returned 1,199 entries (256,744 bytes). Ranges 2–2 and 2–3 returned one and two entries respectively (277 and 487 bytes). Global order B,C,D,4…1200, category 2 order D,B,C,4…1200. The hidden first root omitted its sound nodes. The full list supplied the global indexes.

The independent comparison checked every control path, index, title, duration, tag, play count and corresponding default-category node. The SDK also checked empty artist and last-played fields, nonempty date added, no color, tag equal to title, play count zero and durations 0:08 for the long controls and 0:00 for short clips. Full, suffix and range models agreed. Each of the four sound/icon flag pairs was checked across tree and direct lookups for both baseline categories and, once populated, Subset. Configured icon contents remain open. Empty child presence is distinct from a reported empty sound collection.

After removal and the grammar cases, independent XML found 1,201 entries, 10 roots, two nested categories, all nine specified root names and both expected child names. `GetSoundlist(1201)` and `GetSoundlist(1201,1201)` each returned the exact final entry in 280 bytes. `GetSoundlist(1202)` and `GetSoundlist(1202,1202)` each returned 52-byte empty lists. The next product reply was correct. This is the **retained synthetic baseline**. No exact application-history restoration is needed.

The Windows system locale reported ANSI code page 1252. That setting and this single explicit encoding experiment cannot establish the application's request encoding across installations. Keep [P03 open](PROTOCOL.md#populated-steam-observations-on-2026-12-13), retain strict response decoding and avoid automatic fallback or a second delivery. The ASCII control passes do not qualify the Unicode singleton or the planned Unicode three-entry scenario.

## Engineering qualification and known failures

The pre-correction code and test input tree was `029838d976bb19b317849e59f9389bced0498fa7`. The final code and test input tree is `71112abcfde1a2a5325c34a2a41c10ace1c021d6`. Both use commit `995ff0f820a1d790669af85f4b92689daf1b8d8a` with only the files below, omitting the final path for the earlier tree. To reproduce from the reviewed checkout, use a fresh temporary Git index, verify its path differs from the real index, run `git read-tree 995ff0f820a1d790669af85f4b92689daf1b8d8a`, `git add --` with the listed paths and `git write-tree`. Do not run these commands in the normal index.

```text
scripts/m8-fixtures.py
src/client/categories.rs
src/client/library.rs
src/client/selection.rs
src/test_support/m8.rs
src/transport/windows/tests/m8.rs
tests/soundpad_live.rs
tests/lab/steam.rs
src/transport/windows/tests/pipe_exchange.rs
```

The identifiers above cover code, scripts and tests. The integration binary also embeds `docs/API_COVERAGE.md` and `docs/M8_MUTATIONS.md` via `include_str!` for offline matrix checks. Their descriptive text changed during qualification. The embedded command and mutation rows are unchanged. The independent reviewer approved the 19-path draft at tree `4f2c93bf3df82bb6037d7d971a79674e49a13f0c` and identified this distinction. The only subsequent change was to this report. With both documents included alongside the nine paths, the final integration input tree is `e679e22a705cfd27c6cdc64dd1190dd6ce61fa07`. A separate `cargo "+$rust" test --locked --test soundpad_live` rerun passed eight ordinary checks with three ignored on each compiler. No live cases were repeated for this documentation check.

### Windows handle sampling

At the earlier input tree on 1.100.1, `pwsh -NoProfile -File scripts/m7-history.ps1 -Toolchain 1.100.1` stopped at isolated t17 repetition 2. A second complete script invocation reproduced the same failure at repetition 7. Both watchdog children exited 101. Phases 20–25 were **73, 78, 77, 77, 77, 73**. Event 900 recorded 6403796238345 five times (expected owner panics) and 4398046511113 once (the original exact equality assertion at line 1024). The first 77 was observed after 100 healthy exchanges, before fault churn. The child returned to 73 after peer teardown. The [historical 76-to-75 observation and separate setup failure](reviews/evidence/m7/reliability/first-failures.md) remain open.

Before correction, isolated diagnostic batches on each compiler passed 10 idle controls and 30 full runs. With `SOUNDPAD_M7_TRACE=1`, select the unique test executable from `cargo "+$rust" test --locked --lib --no-run --message-format=json`. Use `& $exe m7_prolonged_t17_idle_control --nocapture` and `& $exe t17_isolated_subprocess_handle_count --nocapture`. These batches do not supersede either failure.

Shutdown joins the client owner. The healthy test peer could still be reading, disconnecting or preparing its next accept during a process sample. The peer now signals after disconnect on verified round trips 5 and 105 and holds its resources through the corresponding samples. A bounded release channel drops before the server join on unwind. New event 26 identifies each boundary. All five warmups, 100 healthy, 25 absent, 18 fault and five panic cycles, single count samples, exact equality, coordinator assertions and watchdogs remain. The change makes the sampling phase comparable. The extra handle has not been identified. No production transport change or count tolerance is justified.

### Local commands and review

On each of 1.100.1 and 1.88.0, Windows x64, the [exact local commands and 16 filters](M8_COMPATIBILITY.md#synthetic-and-engineering-checks) passed at the final input tree. Both warning flags were `-D warnings`, with separate `target/m7-verified-$rust` directories. Pinned fmt and Clippy passed. Each compiler passed 258 library tests (16 ignored), eight integration tests (three ignored), three doctests and all 16 filters with nonzero execution, including 55 lifecycle and 16 M8 library cases. The read-only `member` control passed again on both with 1,201 entries, including the strengthened category and metadata checks. No mutations were repeated.

- The historical script passed 100 L48, 20 full lifecycle and 10 isolated t17 repetitions per compiler. The benchmark script produced 25 rows per compiler with native fake process handles 80 → 88 → 80. Both [bounded campaigns and the five-child profile](TESTING.md#bounded-synthetic-campaigns) completed per compiler, 100,000 generated cases per campaign. Sampled peak private bytes for the text workload were 34,549,760 and 34,590,720 respectively. Preserve the [historical matched performance analysis](reviews/evidence/m8/README.md). These runs do not establish a new p95 comparison or allocation attribution.
- Actionlint 1.7.12 and cargo-deny 0.22.3 passed with RustSec `9af89d8dc6de67777f9d58b78106c8add835ea2b`. Both manifest inventories and control copies verified. Both compilers passed the [archive allowlist and extracted checks](M8_COMPATIBILITY.md#synthetic-and-packaging-evidence), including `cargo "+$rust" package --locked --list --allow-dirty` and `cargo "+$rust" package --locked --allow-dirty --offline`. Exactly 81 entries, 74 matching Rust source hashes, library and benchmark only. Cargo correctly warns about the excluded checkout integration target.
- Both [Apple Silicon cross-checks](M8_COMPATIBILITY.md#synthetic-and-packaging-evidence) passed with docs and pinned Clippy. Native macOS remains required. The [previous run](https://github.com/beaterlabs/soundpad-sdk/actions/runs/49135898328) used merge `81a6c79fda380096bf1a281edd4566831881ae7a` matching tree `ba8d665a8c8e8a84ae5e7ebe845ea75a1b2fd1c8`. Windows, Ubuntu and policy passed. Attempt 3 macOS job 151152760439 reported ARM64 capacity and no runner. The earlier push superseded an independently queued attempt 6 of [49125407196](https://github.com/beaterlabs/soundpad-sdk/actions/runs/49125407196) through workflow concurrency. Further external attempts overlapped. No retries were requested during this increment.
- A separate reviewer inspected the lab harness, generator, native control and public documentation, the temporary UI observation boundary and the sampling change. Findings led to exact predecessor receipts, post-failure fixture verification, earlier acknowledgement logging and independent treatment of the two Unicode roots. The reviewer approved the code for the draft. Session and selection attestations require independent observation. Receipt exclusivity depends on retaining the journals in the same trusted checkout. Gates and live observations were run by the implementing agent.

Two additional full history runs passed per toolchain. Across all three post-change script runs per compiler, 300 L48 cases, 60 complete lifecycle suites and 30 isolated t17 comparisons passed. In-memory negative controls via `python -I -` and `unittest.mock.patch.object` simulated a changed control byte in `Path.read_bytes`, then an extra and a missing control in `Path.iterdir`. The verifier rejected each and passed after the mocks were removed. No stored media was edited.

## Populated resource window

With the same 1,201-entry session, the final input tree ran the [ten-session P08 series](M8_COMPATIBILITY.md#extended-read-only-measurements) on both compilers. Use `SCOPE=sustained`, `SERIES=10x1000`, count, layout and clips absent, same profile and build. The exact selector was `cargo "+$rust" test --locked --lib transport::windows::tests::m8::repeated_public_client_handles -- --exact --ignored --nocapture --test-threads=1`. Each session exercised four concurrent getters over one serialized client. Each series was followed by one separate `member` inventory and fixture check. No loss or misattribution was observed.

| UTC | Rust | 1,000 calls per session, µs | Client process handles before / connected / settled | Soundpad handles before → after | Soundpad private bytes before → after |
| --- | --- | --- | --- | --- | --- |
| 17:43:15–54 | 1.100.1 | 3,857,183–3,898,431 | 75 / 79 / 75 all ten | 1366 → 1396 | 101326848 → 101326848 |
| 17:43:55–17:44:34 | 1.88.0 | 3,850,753–3,884,958 | 75 / 79 / 75 all ten | 1399 → 1429 | 96632832 → 96976896 |

**Open P08 finding.** An independent check sampled `(Get-Process Soundpad).HandleCount` on the same PID with start time, image and version checks. It held at 1432 from 17:44:59 through four ten-second idle intervals. The separate .NET observer opened three new connections to the same named pipe in message mode with Anonymous QoS. It sent only `GetVersion()`, respectively 1, 20 and 1 times. Each response was the complete six-byte expected value. The observer disposed each connection before sampling two seconds later. Counts were 1435, 1438 and 1441. There were eight threads throughout those measurements. During the next six ten-second idle intervals, the count was 1445 with nine threads, so unrelated activity can affect the count. The control stopped at the scheduled limit, below its 1450-handle stop threshold.

The similar increases across both SDK compilers and a separate client are associated with connection count on this build. The experiment does not establish object type, long-term retention, ownership or an application leak. Avoid repeated live opens to investigate this session. No restart occurred during that resource window. The separate synthetic t17 result concerns a different process.

## Operator recovery windows

Both separately authorized ping windows used [2b9002b](https://github.com/beaterlabs/soundpad-sdk/commit/2b9002b3e90a4056e31437be2edbd300ebeb0c62) on the same Windows host, PowerShell 7.7.1 and Rust 1.100.1. Both receipts are preserved, the authorizations are spent and the **live read-stage interruption remains open**. Only the operator controlled Soundpad. These cases were read-only from the SDK. Neither attempted playback, recording, routing, file deletion or library edits.

The [member settings and checks](#commands-and-source-identity) confirmed the retained 1,201 entries before each case. For the ping probe use the original `PROFILE` and `BUILD`, `SCOPE=identity`, `P09=operator-stop-and-restart` with count, layout and clips absent. The actual launcher selected the single library test executable from `cargo +1.100.1 test --locked --lib --no-run --message-format=json` and invoked `& $exe test_support::m8_tests::recovery::operator_interruption --exact --ignored --nocapture --test-threads=1`. Both cases observed RC 1.1.2, 4.0.35 and non-trial.

| UTC on 2026-12-13 | First outcome | Independent observations |
| --- | --- | --- |
| 17:57:44.463–17:58:04.420 | **Failed**, exit 101 after 20.02 s. No disconnect in the observation window. | Operator confirmed Soundpad was never closed. The same PID remained responsive without a prompt. No restart cue. No evidence for recovery. |
| 18:02:56.550–18:03:01.743 | **Failed**, exit 101 after 5.30 s. The next `IsAlive` failed with `ServerClosed`, `PreflightPeek`, Win32 233 and `NotSent`. No read was outstanding. | The local console observed the original process exit. The separate restoration cue was issued at 18:03:02.039, after the probe ended. A new PID, later start, same image path, SHA-256 and product build were checked. A fresh client verified identity, all 1,201 entries and metadata by 18:03:13.156. The corpus and both control hashes matched. |

The later operator-managed restart establishes persistence. It cannot demonstrate automatic recovery on the interrupted client. The planned 30-second reconnect path did not run. No failed ping was retried. Soundpad handles numbered 1,447 before the second preflight, then 697 and 699 around the new inventory check. Different processes cannot establish a leak or a fix. Process observations cannot authenticate a pipe peer. The independent reviewer checked the temporary console's one-shot behavior. The libtest child exited and none remained in the subsequent process check.

| Private artifact | SHA-256 |
| --- | --- |
| First journal | `ca6842fa34eb34cf602298a0b5830dbd744c82a77c2d0973ccd2da99229ca5d8` |
| Local console used in the second window | `2cf859a308738853666d4e00795d0297ca997c8cbbf689d0475d40a105fa93fa` |
| Second journal | `ed71d1898c837f661c5569d4438fdee21573deda72e84d897d1d9ebd71afb466` |

The previous [hosted run](https://github.com/beaterlabs/soundpad-sdk/actions/runs/49143171368) tested merge `89a27cb16ddae29cac9836d3e0a2024136a2191e` with accepted main and 2b9002b, tree `d4f68d4c4dfa8fa20afbbb939e8fb389929a4701`. Each compiler passed Windows 258 library and 55 lifecycle, Ubuntu 201 library and 40 lifecycle, plus eight integration and three doc tests per OS. Policy passed. [macOS job 151172574208](https://github.com/beaterlabs/soundpad-sdk/actions/runs/49143171368/job/151172574208) never acquired a hosted ARM64 runner. The run concluded failure. No retry requested.

## Partial-list probe qualification

The [Windows test and controller](M8_LAB.md#partial-list-recovery) initially had only synthetic evidence. The scripted ping test injects Win32 233 at preflight (`NotSent`) and as a read-stage I/O error before any chunk (`MayHaveExecuted`). In the separate native fake experiment, one non-final list chunk settled and the peer disconnected before the next read. The SDK reported incomplete framing at Read with `MayHaveExecuted`. The native test accepts Win32 109, 230, 232 or 233. The retained test summary does not identify which code occurred. The client revoked stale capabilities and the owner settled before the first fresh getter. The exact command ledger showed 20 writes across both generations including only one list request. This tests an incomplete response between native reads, separate from the pending-I/O cancellation tests.

The final code input tree is `536660a1f6dbc5df48c9d1a8999678c16af6bf56`, computed in a private temporary index from 2b9002b with just the five paths below. The two embedded matrix documents are unchanged from that commit.

```text
scripts/m8-recovery.ps1
src/test_support/m8.rs
src/test_support/m8_tests/recovery.rs
src/transport/windows/tests/m8.rs
src/transport/windows/tests/m8/interrupted_list.rs
```

- A first build reported E0603 for two shared test helpers. Only identity verification now requires crate-level visibility inside the test program. Review found that a negative experiment could mask a shutdown failure. Each scenario now checks both shutdown and final owner settlement even when the primary result is an expected error. A second finding concerned stale operator cues. Both prompts check child liveness and timestamp age before display. The independent reviewer approved the corrected code tree. No production logic, FFI, default timeouts, workflows or release gates changed.
- Both compilers passed the [offline cases](M8_LAB.md#offline-checks), 50 native batches and four M7 recovery cases each. PowerShell 7.7.1 passed the controller self-test. For repetition, select the test executable as above for each compiler and run `& $exe transport::windows::tests::m8::interrupted_list::native_list_recovery_requires_a_partial_reply_and_new_generation --exact --test-threads=1` 50 times. Require exactly one pass per invocation. Each exercises interruption, successful buffered completion, missing stop, missing replacement, changed build and wrong initial count. Only the first scenario permits a recovery pass. The separate scripted test and `cargo "+$rust" test --locked --lib m7_recovery` also check recovery behavior.
- The controller self-test covers ordered and invalid phase changes, changed process attributes, unsuccessful completion, expired and future cues, the one-second age boundary and an exited child. The later [live attempt](#operator-list-window) exercised only the stop portion of the interactive controller. No controller self-test opens Soundpad.

### Local gates for the continuation probe

Both pinned compilers passed the [Windows commands](M8_COMPATIBILITY.md#synthetic-and-engineering-checks) at the five-file input tree. Each passed 260 library cases (17 ignored), eight integration cases (three ignored), three doctests, all 16 named filters including 50 transport and 18 M8 tests, and 100 L48, 20 lifecycle and 10 t17 script repetitions. Pinned fmt and Clippy, metadata, warning-denied docs, Actionlint 1.7.12 and cargo-deny 0.22.3 passed with RustSec `9af89d8dc6de67777f9d58b78106c8add835ea2b`. Both [Apple Silicon cross-checks](M8_COMPATIBILITY.md#synthetic-and-packaging-evidence) passed. These cannot substitute for hosted native execution.

The [archive commands](M8_COMPATIBILITY.md#synthetic-and-packaging-evidence) passed on both compilers. The allowlist now contains 82 files, including 75 Rust sources after adding one in-source test module. Every source hash matched. The unpacked metadata and offline all-target checks found only the library and benchmark. The warning for excluding the checkout-only integration target remains expected. Neither the controller nor any files under `tests/` or any lab artifacts were shipped.

Both [bounded campaigns and sampled workloads](TESTING.md#bounded-synthetic-campaigns) passed per compiler, with 100,000 generated inputs per encoder and parser campaign, five profile rows and 25 benchmark rows. The benchmark rerun is a smoke check. Historical p95 and memory attribution obligations remain open.

## Operator list window

**Failed, exit 101.** A separate approval covered one operator exit and restart on the dedicated Steam paid profile. Windows 11 x64, PowerShell 7.7.1, Rust 1.100.1 and [7c8a8a7](https://github.com/beaterlabs/soundpad-sdk/commit/7c8a8a7a54d7c71f640061c1b8a9e07a551489bd) with tree `1c9dcbb5c380f2016fdbb0878af5c43fe1383079`. The [controller](M8_LAB.md#partial-list-recovery) ran in a new visible console. Keep these arguments as historical evidence only. Do not rerun.

```text
pwsh -NoLogo -NoProfile -NoExit -File scripts/m8-recovery.ps1 -ApproveOperatorInterruption -Revision 7c8a8a7a54d7c71f640061c1b8a9e07a551489bd -Clips m8-clips-gwh2_2ve
```

All times below are UTC on 2026-12-13. The controller invoked the exact [member inventory](#commands-and-source-identity), then `& $exe transport::windows::tests::m8::interrupted_list::operator_list_interruption --exact --ignored --nocapture --test-threads=1`. The client reported 4.0.35, RC 1.1.2, non-trial, stopped, zero recording position and 1,201 entries.

| Time | Evidence |
| --- | --- |
| 18:27:39.595–40.366 | Reserved the session after operator confirmation. Initial process sample 686 handles. All 1,201 entries passed preflight. |
| 18:27:40.590 | The stop cue appeared after a non-final list chunk had settled, before another read was submitted. |
| 18:27:57.863 | The controller observed process absence and created `closed`. No `ready` receipt. |
| 18:27:57.930–58.009 | The SDK returned a complete list. The probe rejected this with `list completed without read loss` after 17.48 seconds. No retirement signal, in-test restart cue, recovery getter or retry. The test child exited. |
| By 18:28:26.946 | The operator restarted once on a separate restoration cue. A new PID, later start, same image path, SHA-256, build and responsive window were verified. |
| 18:28:48.806–49.900 | A fresh client passed the member inventory once, including all entries, metadata, ranges, suffix and categories. The corpus and both controls verified. The replacement process had 690 and 692 handles around that check. |

The operator grant is spent. The list response reached the success branch. The interruption probe does not compare that response's fields. The separate post-restart check establishes persistence. It cannot establish recovery on the original client or how Soundpad buffered the message.

| Private artifact | SHA-256 |
| --- | --- |
| Operator journal | `70233de6bc4acdde5646560aededcfb4b9077fd15e268faae23bc5407ec818fe` |
| Restoration log | `d7aee33b52b1129d77df21bd66e1b50a388b626dc689e4918cc001a17b3622c3` |

At the same clean commit, both compilers passed `cargo "+$rust" test --locked --lib transport::windows::tests::m8::interrupted_list::native_list_recovery_requires_a_partial_reply_and_new_generation -- --exact --nocapture --test-threads=1`. Each new fake-pipe trace recorded four incomplete reads with Win32 233 across the six scenarios. Each UTF-8 stdout digest was `ab9ec5a26a82fb6166162bb21aff306425e46980a47d656e9f99135bd266a9b3`. The [supplemental L49 checks](TESTING.md#m7-manual-reliability-monitoring) passed 100 exact repetitions, two workload and four recovery cases per compiler without concurrent compilation. This desktop run leaves the isolated four-week requirement open.

The [hosted run](https://github.com/beaterlabs/soundpad-sdk/actions/runs/49146456317) checked `de737497ecdbc5d3ef951177e30a37d0d1d6db24` against accepted main. The tree and 37 files matched. Both compilers on Windows passed 260 library and 55 lifecycle cases each. Ubuntu passed 201 library and 40 lifecycle each. Both systems passed eight integration and three documentation cases per compiler. Dependency policy passed. [Native macOS](https://github.com/beaterlabs/soundpad-sdk/actions/runs/49146456317/job/151183156877) ended without acquiring an ARM64 runner at 18:38:08 UTC. No steps ran. GitHub reported capacity constraints, the job was cancelled and the run concluded failure. No retry requested.

## Buffered reply regression

The isolated diagnostic at local tree `ce54fe46cf4be55ba8deec6c976808bdf9b39c3f` added one test to `src/transport/windows/tests/m8/interrupted_list.rs` over 7c8a8a7. Both toolchains reproduced complete delivery on a private pipe after its server handle closed. Independent review identified unbounded joins and missing command and error-kind assertions. The retained test uses the existing watchdog child and verifies both fields. A first build failed E0277 comparing a borrowed kind to a value. The corrected code compares references. Its code input tree is `0cbeca79f2b0a2c94d33b62e1f0a50aa36db3875` over the same base and path. Independent review approved that correction.

The server finishes writing a 258,332-byte synthetic message into a pipe with a 524,288-byte output buffer. After the first non-final read it drops its handle and signals completion before the second read. The test compares all 1,201 indexes and titles. The next `IsAlive` fails at preflight with `ServerClosed` and `NotSent`. The write count stays at eight. The client revokes the old evidence and the owner settles. Only then does the second peer start. The same client sends a distinct product getter on a newer generation, verifies identity and shuts down with 16 total writes. The synthetic server parameters are deliberate controls. They are unknown for Soundpad.

Use the [offline checks](M8_LAB.md#offline-checks) with both toolchains, then the selected libtest executable and the following commands. Event 91 reports bytes, 92 reports the Win32 code and 93 reports total writes. The watchdog checks child success. Inspect the trace values separately.

```powershell
$env:SOUNDPAD_M7_TRACE = '1'
$case = 'transport::windows::tests::m8::interrupted_list::buffered_close_then_distinct_recovery'
foreach ($i in 1..100) {
    $r = & $exe $case --exact --nocapture --test-threads=1
    if ($LASTEXITCODE -or @($r -match '^test result: ok\. 1 passed; 0 failed;').Count -ne 1 -or
        @($r -match '\(91, 258332\), \(92, (109|230|232|233)\), \(93, 16\)').Count -ne 1) {
        $r
        throw "Stopped at repetition $i"
    }
}
```

The new watchdog case passed all 100 repetitions per compiler at the corrected code tree. Every retained trace reported 258,332 bytes, Win32 109 and 16 writes. Both also passed 50 repetitions of the original six-scenario native case, the scripted case and all four M7 recovery cases. Each passed the [Windows gates](M8_COMPATIBILITY.md#synthetic-and-engineering-checks) with 261 library tests (17 ignored), eight integration tests (three ignored), three doctests and 16 nonempty filters including 51 transport and 19 M8 cases. Both passed 100 L48, 20 lifecycle and 10 t17 runs. Both [package and Apple Silicon cross-checks](M8_COMPATIBILITY.md#synthetic-and-packaging-evidence) passed with 82 archive files, 75 matching Rust sources and only library and benchmark targets. Pinned fmt and Clippy, docs, Actionlint, the controller self-test, both corpora, control hashes and dependency policy passed with the same versions and RustSec revision as above.

Both compilers passed 25 benchmark rows, five profile workloads and the [two deterministic campaigns](TESTING.md#bounded-synthetic-campaigns) of 100,000 inputs each. Both fake-pipe benchmarks observed 80 handles before connection, 88 connected and 80 settled. These are smoke checks. The historical performance and live resource findings remain open.

## Remaining work

Carry forward the [earlier probe findings](M8_COMPATIBILITY.md#probe-evidence-and-limits). P02 live unavailable windows, P03 request encoding, P04 icons, P05/P06 search and other grammar variants, P07 active states, P08 retention and attribution, P09 live recovery, P10 stale selectors and origins, P11 audio and modal effects, P12 standalone editions, P13 older-build context and P14 registration provenance are incomplete. Production registry sources remain disabled. Native macOS, final-revision testing, Unix nightly fuzzing, sustained resource and comparative performance obligations remain open.

All three P09 grants are spent. No further stop or restart is authorized. Preserve the current session and fixtures. Any distinct experiment needs independent synthetic checks, a separately reviewed procedure and explicit approval for one operator exit and restart. Do not retry the failed procedure or infer recovery from a complete response.
