# M8 populated Steam qualification

## Restart and status recovery

**2026-12-18 UTC, Windows 11 x64 build 26300, Steam 4.0.35, RC 1.1.2, non-trial.** Both Rust pins detected a closed endpoint, then connected successfully after a single operator restart. Separate instrumented clients recovered from an intentionally small response limit on the running application. No SDK client was connected during the operator exit. Loss during a live reply remains unverified.

### Process and endpoint observations

The operator confirmed the dedicated Steam session and approved one normal exit and restart. The original process had 990 handles, above the lab stop of 845. Its image and path matched the private pins. The plain window title did not establish the earlier saved-list association. We observed one responsive enabled window and one exact `sp_remote_control` pipe name, without connecting to that process. The SDK sent no library, file, audio or settings commands. Only the operator controlled the application. The retained corpus passed its offline check. Its contents were not assumed to be loaded.

After the operator confirmed normal exit, the process and exact pipe name were absent at 01:23:10.042 and on both sides of each P02 test. On the restart cue the operator opened the same installation once and confirmed an idle session with no prompts. The replacement had a distinct PID, later start, matching image and path digests, matching product and file versions, the same Windows session and one responsive enabled main window. The first check at 01:23:33.694 found 707 handles and one matching pipe. The observer checked this process, window, pipe name and 1–845 handle bound before and after each active stage, including between the two connections of each limit test.

At 01:24:39 a separate anonymous .NET message-mode reader checked five complete replies on one connection. It confirmed RC 1.1.2, build 4.0.35, non-trial, stopped playback and recording position zero. The version occupied six bytes and the stopped status occupied seven. The reader made no inventory requests. Each ordinary SDK check then used one fresh client in identity scope.

| Rust | Closed interval, UTC | P02 open time | Identity after restart, UTC | Status recovery, UTC |
| --- | --- | ---: | --- | --- |
| 1.100.1 | 01:23:10.058–10.180 | 342 µs | 01:24:46.052–46.213 | 01:26:42.710–42.857 |
| 1.88.0 | 01:23:10.206–10.293 | 381 µs | 01:24:46.239–46.366 | 01:26:42.912–43.029 |

Both P02 opens returned `Connect`, `Absent`, Win32 2 and `NotSent`. Both identity tests confirmed build, RC and non-trial, including capability refresh, ping and direct getter checks. Timings are individual observations. Process checks cannot authenticate a pipe peer.

### Same-client recovery

An [archived test module](reviews/evidence/m8/status_limit.rs) used the fixed endpoint, normal deadlines, the existing native test backend and a six-byte client response limit. Both pins produced the same sequence.

1. Verify identity, current capabilities and zero recording position in eight writes.
2. Issue one `GetPlayStatus()`. Write nine returned `ResponseTooLarge` at `Read` with `MayHaveExecuted` and no Win32 code. Check the old snapshot is stale, cached evidence is absent and the old owner has retired.
3. After the external session check, issue a distinct version getter on the same client. Write ten returned 4.0.35 on a newer generation. No intervening replay occurred.
4. Verify fresh identity, continued rejection of the stale snapshot and zero recording position. Both tests ended at 18 writes with successful shutdown and no active or retiring owner.

The instrumented cases observed SDK write counts. The separate synthetic controls also verified the exact peer transcript. Only the independent reader decoded the live status. The limit case intentionally rejects it. A local response limit cannot establish server-side interruption, startup or shutdown behavior, or full P09 qualification.

### Server resources and disposition

The [passive sampler](../scripts/m8-handle-window.ps1) reported 700, 700, 700, 700, 700, 697 and 699 handles five seconds apart before the first read. The independent check went from 699 to 702. Ordinary 1.100.1 and 1.88.0 windows went from 702 to 705 and 705 to 708. The later limit tests measured 705 → 708 → 711 and 711 → 714 → 717 before, between and after connections. All seven final passive samples were 717 with eight threads, ending at 01:27:16.663. These are Soundpad process handles. Attribution remains open. The lab cutoff is a local stop rule.

The one restart and this read-only window are spent. The operator left Soundpad running. Preserve all private receipts. No saved-list comparison, edit, playback, capture, settings change or further connection is part of this window. See [test controls](TESTING.md#status-limit-recovery) for offline reproduction.

## Fresh Steam baseline and handle classes

**2026-12-14 UTC, Windows 11 x64 build 26300, Steam paid 4.0.35, RC 1.1.2.** The [reviewed procedure](M8_LAB.md#fresh-read-only-window) ran on clean [32a9142](https://github.com/beaterlabs/soundpad-sdk/commit/32a914242affef21bec0814579da43f6679b7a37). The consolidated grant and a different, later process allowed a separate comparison. Neither historical stop was released by a lower count. The earlier Load remains incomplete. No restart, file dialog, library edit, playback, capture, mute, volume or settings change.

### Independent observations

The single responsive window, session, path and binary pins and both version resources matched. The private pre-edit copy's exact clean title was visible with 0:00, no selection, the expected 1,200-member category and no prompt. The 1,202 global entries require independent inventory. The [file comparisons](TESTING.md#i-36-read-only-comparisons) checked the unmarked copy against the working association and the marked replacement against the pre-edit bytes. Both passed, including the expected marker delta. Checked the private directory, owner ACLs, both pinned file IDs and digests, window timestamps, spent receipts and all 1,204 media files before and after each connection. No original backup access.

- At 07:54:56 an independent .NET message-mode reader with anonymous QoS checked the non-trial identity, stopped state and zero recording position before and after the comparison. All paths, titles, order, category structure, memberships, ranges and the four wrapped parent projections agreed with the retained alternate layout. The list was 257,383 bytes in 63 reads. The full category tree was 276,510 bytes in 68 reads. All twelve requested icons matched the prior PNG structural checks. The 274-byte last range split inside a UTF-8 scalar after byte 143, then decoded correctly. Later distinct replies matched.
- The exact prebuilt `steam::control_inventory --exact --ignored --nocapture --test-threads=1` passed once per pin with the [five retained settings](M8_LAB.md#retained-range-and-category-checks), Rust 1.100.1 at 07:55:04 and 1.88.0 at 07:55:13. Each used one public client including shutdown. Both independently confirmed the 1,202-entry unmarked layout and twelve categories. The earlier alternate file and corrupt category spelling remain visible. This is fresh-session persistence evidence. The source of startup state and the effect at the failed Load checkpoint remain unknown.
- A separate P14 consumer of each build used `discover_installations` with one independently pinned literal executable path. Both returned one matching validated candidate, process unverified and four unqualified registry sources. The stricter shared input check did not reject the actual path. No association was enabled or followed. Single-install results cannot settle ownership or precedence across installations.

### P08 observations

Counts belong to Soundpad. The endpoint observations in this table use a single type snapshot per indicated point. Totals from adjacent process samples can differ. File means the broad kernel object class, including non-disk uses.

| Observation | Total | Thread handles | Event handles | File | Unclassified |
| --- | ---: | ---: | ---: | ---: | ---: |
| Start of passive window | 794 | 17 | 131 | 35 | 534 |
| Before independent reader | 788 | 16 | 128 | 35 | 532 |
| After reader | 791 | 17 | 130 | 35 | 532 |
| After stable SDK | 794 | 18 | 132 | 35 | 532 |
| After MSRV SDK | 797 | 19 | 134 | 35 | 532 |
| End of passive window | 797 | 19 | 134 | 35 | 532 |

Process, mutex and semaphore handle counts were 0, 50 and 27 throughout these snapshots. Before the SDK connections separate instantaneous type counts reached 792 and 796, including transient file-class changes. The first ordinary post-MSRV sample was 799. The seven initial five-second observations fell from 794 to 788. All seven final samples were 797, ending at 07:55:50. The live thread count fell from nine to seven across the latter window. A thread handle does not establish that the thread is still running. The largest observation was below 845.

The type-only private x64 observer used query access to the pinned process, checked its creation time and bounded the reply to 845 entries. It calibrated six class indices against live handles in its own process on each invocation. No system-wide dump, duplication of target handles, object-name resolution or raw handle log. The [Windows function](https://learn.microsoft.com/en-us/windows/win32/api/winternl/nf-winternl-ntqueryinformationprocess) is subject to change. The [class 51 layout](https://ntdoc.m417z.com/process_handle_snapshot_information) and [entry fields](https://ntdoc.m417z.com/process_handle_table_entry_info) are implementation observations. Reject unknown sizes and failed controls. This observer is outside the SDK. Its self-test initially compared different time epochs, corrected to FILETIME before target access.

The pattern appeared with both an unrelated client implementation and the SDK. Each completed inventory coincided with one additional thread handle and two event handles in the server. This reproduces short-term retention. It cannot establish unbounded growth, ownership by a specific internal component, the identity of objects between samples, or the cause of the much larger file-dialog spikes. Keep the original failures, 845 limit and independent SDK settlement gates.

Private PowerShell 7 invocations used `pwsh -NoProfile -File target/stage-launch.ps1 <stage> <policy-digest>` in order idle, peer, dev, floor, tail. A ten-minute policy bound 19 inputs. Every stage passed with empty stderr. Review tightened expiry checks, XML structure limits, icon expectations and singleton comparisons before opening the pipe. SHA-256 prefixes for the four reviewed private helpers were `93c207f1` (guard), `ec6f4ee4` (reader), `d42ba03c` (types) and `99d20237` (launcher). Retain the private records and spent one-shot receipts.

### Sustained comparison

A new single passive observation at 08:05:52.912, over ten minutes after the tail, used the same pinned identity and type observer under a ten-second outer limit. Soundpad had 801 handles including 19 thread, 133 event and 34 file handles. Other classes changed too. This does not track the same objects across time.

A separately reviewed P08 window on the same clean commit measured a thousand reads on each connection. A fresh five-minute policy pinned the previous baseline, observer and binaries. Required the same responsive session, idle visible pane, prior inventory checks, unmodified title, file associations, media and 1–845 checks. The private `p08-launch.ps1` used a 45-second outer limit per stage and the inner controller allowed 12 seconds for the test child. Sampled after each 800 ms wait while the child ran. Independent review tightened the deadline after exit and required a valid child observation before acceptance. Both cases passed once with no stderr. No retries.

Use the verified profile and build with `SOUNDPAD_M8_SCOPE=sustained` only, no count, clips, layout or series. The stable integration selector was `read_only`. The MSRV library selector was `transport::windows::tests::m8::sustained_public_client_handles`. Each ran from the prebuilt test executable with `--exact --ignored --nocapture --test-threads=1`. Each used seven initial identity calls and 250 batches of four concurrent getters, checking the capability snapshot and shutdown.

| UTC start | Pin | 1,000 calls in µs | Server before / four in-run samples / after | Server thread / event handles before → after | Client handles |
| --- | --- | ---: | --- | --- | --- |
| 08:06:31 | 1.100.1 | 4,034,397 | 805 / 809 each / 808 | 19 / 135 → 20 / 137 | 73 at all four samples, no internal baseline in this selector |
| 08:06:50 | 1.88.0 | 4,079,601 | 808 / 812 each / 811 | 20 / 137 → 21 / 139 | 75 / 79 / 75 internally, 79 at all four samples |

The table uses type snapshots. One adjacent pre-MSRV aggregate reading was 809. The file class changed from 35 to 36 while connected and back to 35 on each close. The server's live thread count went from nine to ten to nine each time. The post-close totals remained at 808 and 811 respectively after another five seconds. Both clients attributed every response correctly. No visible pane drift or disk or media discrepancy. Only idle UI and persisted files were rechecked here, without another full live XML query.

This supports a per-connection retention hypothesis more strongly than growth proportional to the number of commands. Prefer one shared client and explicit shutdown. Do not introduce a pool, automatic retry, higher threshold or more connection churn. The unchanged ceiling leaves little headroom for unrelated activity. Both windows have ended. No dialog experiment followed because the earlier manual operations exceeded the limit, leaving inadequate evidence for safe file work. Preserve that distinct open question and the original stops.

## Historical windows

**Stopped after the first operator Load.** [I-36](#saved-list-trial) was acknowledged once. The scratch destination changed identity and contains one additional empty category. [Load verification](#load-verification) matched the marked state before the operator loaded the pre-edit copy. The title then matched that copy. The live inventory at that time was unverified. A passive sample measured 983 handles. [Seven later samples](#passive-follow-up-after-load) remained above 845. [Audio qualification](M8_WINDOWS_AUDIO.md) is deferred on this PC. The stop ended that session’s authorized work. Keep both private files, the earlier backup, all synthetic media and journals intact.

**Partial, 2026-12-13.** The operator identified this dedicated Steam paid 4.0.35 installation and visibly empty All sounds view before inspection. Prior to the stop the [grant](M8_LAB.md#current-authorization) permitted synthetic list edits, category creation and disposable UI changes. No backup drill is needed on this profile. No playback, recording, device, volume, license, registry, personal file or physical deletion changes were made. Both the [ping restart](#operator-recovery-windows) and the [later restoration](#operator-list-window) were separately authorized. The [single empty category removal](#scratch-category-and-stale-index) had separate approval, now spent. Keep the corpus, both controls and receipts in place. **Do not run `cargo clean` on their containing directory** while Soundpad references the media.

| Profile | Queries attempted | Mutations attempted | Qualification |
| --- | ---: | ---: | --- |
| Steam paid 4.0.35, RC 1.1.2 | 19/19 | 19/39 | 38/58 forms have observations. Several failed or have incomplete effects. |
| Standalone paid | 0/19 | 0/39 | Unavailable in this lab. Separate provisioned session required. |
| Standalone trial | 0/19 | 0/39 | Unavailable in this lab. Retain all four SDK trial denials. |

The [empty checkpoint](M8_COMPATIBILITY.md#live-form-coverage) records the 19 queries. The mutation IDs attempted here were I-11–17, I-31–36, I-45, I-46 and I-49–52. The [remaining 20](M8_MUTATIONS.md#isolated-audio-qualification) are I-01–10, I-39–40, I-42–44, I-47–48 and I-55–57. Preserve every untested variant in the [register](M8_MUTATIONS.md), including the original Unicode and icon scenarios. No release or merge approval follows from this coverage.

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

After removal and the grammar cases, independent XML found 1,201 entries, 10 roots, two nested categories, all nine specified root names and both expected child names. `GetSoundlist(1201)` and `GetSoundlist(1201,1201)` each returned the exact final entry in 280 bytes. `GetSoundlist(1202)` and `GetSoundlist(1202,1202)` each returned 52-byte empty lists. The next product reply was correct. This was the retained synthetic baseline at that checkpoint. The [P03 result](#wrong-file-insertion) supersedes it. No exact application-history restoration is needed.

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

## Retained inventory follow-up

All times in this section are UTC on 2026-12-13. The base was [80faaf4](https://github.com/beaterlabs/soundpad-sdk/commit/80faaf402907e29774e62cc8dc0ec5c8a3cd5fff). Its [CI](https://github.com/beaterlabs/soundpad-sdk/actions/runs/49148153553) used merge `e623059e14a371b7eae1ff467f4a5b19b5ac72b8`. Windows passed 261 library and 55 lifecycle cases per toolchain, Ubuntu 201 and 40. Both passed eight integration and three doc cases per compiler. Dependency policy passed. [Native macOS](https://github.com/beaterlabs/soundpad-sdk/actions/runs/49148153553/job/151188587684) ended unassigned at 18:54:15 with zero steps. The run failed. No retry requested.

The live probes used Rust 1.100.1, the [same shell, profile, corpus and exact selectors](#commands-and-source-identity) and the same Steam paid 4.0.35 process as the last restoration. Checked start time, image path and SHA-256, responsive enabled window and build. The local Git input trees below use the temporary index method above. The first two replace only `tests/lab/steam.rs` and `tests/lab/steam/scratch.rs`. The others also replace `src/transport/windows/tests/m8/interrupted_list.rs` and its child `interrupted_list/category_limit.rs`. No live operations were repeated to update evidence.

The independent [bounded observer](#independent-baseline-and-methods) now used both category flags, compared the manifest paths, titles and indexes in order B,C,D,4…1200,C, checked ten roots and both children, compared all default members in order 3,1,2,4…1200 and Subset member 1201 with the corresponding global XML nodes, then verified the next product reply. At 19:22:47.620 the list was 257,173 bytes in 63 reads and the categories were 276,296 bytes in 68 reads. The SDK `member` inventory passed at 19:22:55–56. Kept a private SHA-256 of the UTF-8 serialization of the two XML documents separated by a space. Independent comparisons used the same XML reader and serialization throughout. File verification used `python -I scripts/m8-fixtures.py --verify-controls m8-clips-gwh2_2ve`.

### Scratch category and stale index

The operator separately authorized removal of exactly one new empty root named `M8-index-check`. The following cases used the individual `steam::disposable_step` command with the recorded session and the indicated `STEP` and `SCRATCH` values. The first build needed an explicit child module path. At 19:23:21.878 missing `APPROVAL` stopped setup before reservation or connection. No command was sent.

| Time | Local tree and settings | Result |
| --- | --- | --- |
| 19:23:31.799–32.572 | `b358b61703a12741dc0a2955a4b495d33d103b06`, `create-index-check`, `create-new-root-once` | I-45 acknowledged once. **Failed** the postcondition `unsafe scratch target`. The test expected explicit type zero. Stopped without replay or removal. |
| 19:23:45.401 | Independent read-only comparison | New root 13 had no children, sounds, type or hidden attribute. Direct `GetCategory(13, true, true)` returned 1,585 bytes. The node matched the one in the 277,815-byte tree. Excluding only this node in memory reproduced the baseline digest. |
| 19:24:51.180–51.885 | `470e48aeceb280f94b408ed630297736d14d1c4e`, `inspect-index-check`, `independent-xml-matched-root-13` | Independent review cleared a read-only reconciliation. The revised fixture requires absence of both attributes and rejects explicit zero or false. Exact direct and tree comparison passed. |
| 19:24:58.985–59.923 | Same revised tree, `remove-index-check`, `remove-verified-empty-root-13-once` | I-52 submitted once after verifying both receipts, the target and the retained layout again. Acknowledged. Existing nodes and membership unchanged. Stale direct lookup returned R-204, `Parse`, `MayHaveExecuted`. Full list checks on that client and fixture verification passed. |
| 19:25:04.249 | Independent comparison | Original normalized digest restored, with all 1,201 entries and twelve original category nodes. |

The [vendor API](https://www.leppsoft.com/soundpad/en/rc/) and [Java reference](https://www.leppsoft.com/soundpad/files/rc/SoundpadRemoteControl.java) describe indexed removal. This one observation cannot establish general stale-index semantics, reuse rules or effects on a populated subtree. The authorization is spent.

### Category response limit

At 19:27:59.188 the independent inventory again matched the baseline. At 19:27:59.595–59.750 tree `b6172a21b46c46205cc41c96f0910b8ecfd227e4` passed one read-only instrumented case with the `member` settings, `LIMIT=category-once`, no edit approval and no operator interruption.

```powershell
cargo +1.100.1 test --locked --lib transport::windows::tests::m8::interrupted_list::category_limit::member_response_limit -- --exact --ignored --nocapture --test-threads=1
```

A test client capped at 262,144 bytes made 64 read preparations for `GetCategories(true, true)` and failed with `ResponseTooLarge` at `Read`, `MayHaveExecuted`, without a Win32 error. The old capability snapshot was revoked after 11 writes. After retirement settled, the same client sent a distinct version getter on a newer generation, verified build, RC, edition and count, and settled at shutdown after 20 writes. No replay. Soundpad process handle samples were 756 and 762 around the two connections. Keep P08 attribution open. This qualifies local limit recovery on this fixture only. A live read interrupted by process exit remains outstanding.

### Search observation

At 19:32:18.685 the independent inventory matched. At 19:32:29.444–30.315 tree `0915edfae61341aa1e13706cc2a97fe110ad7a38` ran `steam::disposable_step` with `STEP=term-punctuation` and `SEARCH_VIEW=closed`. I-11 acknowledged `M8,(q)` once and the inventory and media checks passed. The earlier journal's submission line recorded intent before the category precheck. The subsequent acknowledgement establishes a reply.

**UI effect unverified.** Windows UI Automation exposed no readable Edit control before or after, including a check of same-process top-level windows after submission. Using absence of such a control as evidence of a closed field was insufficient. The operator initially indicated an exact match and then explicitly corrected that answer to **No**. Neither the displayed text nor the reason for the discrepancy is established. Stopped without any length, accent, reset or repeat call. The reviewed guard now requires an explicit operator attestation of the visible precondition and stores that attestation before submission. It rejects the old receipt even with a new assertion. No production grammar or encoding change follows.

| Private journal | SHA-256 |
| --- | --- |
| Scratch creation | `b72eefc201d3604b64db5be372276ae5ee0e64817500be3c36b69b60ebdeb6ed` |
| Read-only inspection | `663e688e4712467659e6661e9fc461e5a1de7a2e47a054698c1b5c90f024e882` |
| Empty root removal | `ffc339990d9b2c8410739b1aced415dc31bc00bf344bdd32e676109b78547449` |
| Response limit | `a23db4c20795360786a0b2c556da86a69ed5b2e082aa54c20de4a4c2f0b83799` |
| Punctuation search | `90cdfb67349f3874c9e108443b2d0980dfb6534e04e5ff87c9ef317743309917` |

### Follow-up verification

An initial category limit build failed E0271/E0308 on the test hook return type. The corrected hook retains the original operator pause and boolean result. Independent review approved the scratch controls, revised inspection, synthetic limit tests and search preconditions in separate steps. Review also flagged the distinction between intent and dispatch and required stopping on an unobservable or mismatched field. The final four-file Rust tree `53d79ab434747da3e4916efa1d7d0aebaf7ed1e7` passed independent review. Including the embedded matrix and register yields test input tree `c6930a132718cd202f6b6165c794f311075269c7`. The guard regressions reject an old or failed receipt, stale flags, malformed session ticks and nonempty or ambiguous targets. Runtime logic, FFI, deadlines and default limits are unchanged.

Both Windows toolchains (1.100.1 and 1.88.0) passed the [exact engineering commands](M8_COMPATIBILITY.md#synthetic-and-engineering-checks), with warnings denied. Each passed 262 library cases (18 ignored), 11 integration cases (three ignored), three doctests and all 16 nonempty filters including 52 transport, 55 lifecycle and 20 M8 cases. Pinned fmt and Clippy passed. [Packaging and Apple Silicon cross-checks](M8_COMPATIBILITY.md#synthetic-and-packaging-evidence) passed with 83 files, including 76 matching Rust source hashes. Only the library and benchmark appeared in extracted metadata. The checkout-only warning is expected. No `tests/`, scripts, receipts or media shipped. Actionlint 1.7.12, cargo-deny 0.22.3 with RustSec `9af89d8dc6de67777f9d58b78106c8add835ea2b`, the offline controller and both fixture corpora passed.

Run the [offline checks](M8_LAB.md#offline-checks), then use the [selected test executable](#buffered-reply-regression) with `SOUNDPAD_M7_TRACE=1`. Run `& $exe $case --exact --nocapture --test-threads=1` 50 times per selector below. Check exactly one pass per invocation. Both compilers passed before the live limit experiment and again on the final input.

- Prefix each case with `transport::windows::tests::m8::interrupted_list::`.
- `category_limit::native_category_limit_recovery` exercised 262,143, 262,144, 262,145 and 276,296 bytes. Only the larger two triggered recovery with 64 preparations. Exactly one category request in every ledger.
- `native_list_recovery_requires_a_partial_reply_and_new_generation` retained all six scenarios and rejected successful completion as interruption.
- `buffered_close_then_distinct_recovery` retained the watchdog and required the three trace fields above.

Each compiler passed 100 L48, 20 lifecycle and ten isolated t17 executions. Each produced 25 benchmark rows with fake-pipe process handles 80 → 88 → 80. The [two deterministic campaigns and five child workloads](TESTING.md#bounded-synthetic-campaigns) completed on both compilers, 100,000 inputs per campaign. The largest sampled private memory was in the text case, 34,562,048 bytes on 1.100.1 and 34,603,008 on 1.88.0. The pipe workloads peaked at 81 process handles and seven threads. Keep the historical p95 findings and allocation attribution open.

For P08, a passive PowerShell 7.7.1 sample used `Get-Process Soundpad` once per iteration, 13 observations with `Start-Sleep -Seconds 10` between them. Checked one responsive PID and matching start time throughout. From 19:39:23.200 through 19:40:23.268 the seven samples reported 768 handles, seven threads, 66,048,000 private bytes and 89,485,312 working set bytes. From 19:40:33.283 through 19:41:23.337 the six samples reported 772 handles, eight threads, 66,134,016 private bytes and 89,542,656 working set bytes. Total processor time increased by 1,140.625 ms across the window. The observer opened no pipe. This demonstrates baseline variation during local engineering work. It cannot explain the earlier increases per connection or attribute activity to specific components.

## Windows first failures at 5e16d73

The reviewer approved the twelve-path increment at tree `48d3ff6d1cf28563b36547aafe861b2b77d9e48b`. Both [clean package checks](M8_COMPATIBILITY.md#synthetic-and-packaging-evidence) without `--allow-dirty` recorded [5e16d7359578d6be1794fa808f90adbc84d5c49a](https://github.com/beaterlabs/soundpad-sdk/commit/5e16d7359578d6be1794fa808f90adbc84d5c49a) with the same 83 files and 76 source hashes. Both passed the [supplemental desktop checks](TESTING.md#m7-manual-reliability-monitoring) with 100 exact L49 repetitions, two workload and four recovery cases. Retain the [two MSRV p95 flags and follow-up measurements](reviews/evidence/m8/README.md#supplemental-msrv-investigation).

[Hosted attempt 1](https://github.com/beaterlabs/soundpad-sdk/actions/runs/49155030846) checked merge `16411a25d859932d609b51013848666aac666b0d` against accepted main. Its tree and all 39 paths matched. [Dependency policy](https://github.com/beaterlabs/soundpad-sdk/actions/runs/49155030846/job/151210465385) passed. [Ubuntu](https://github.com/beaterlabs/soundpad-sdk/actions/runs/49155030846/job/151210465159) passed 201 library, 40 lifecycle, 11 integration and three doc cases on each compiler. The [Windows job](https://github.com/beaterlabs/soundpad-sdk/actions/runs/49155030846/job/151210465552) passed 55 lifecycle tests including L49. During `cargo +1.100.1 test --locked --all-targets --all-features`, 260 library tests passed, two failed and 18 were ignored. Exit 101 prevented later steps including MSRV. The new M8 native boundary test passed. No rerun requested.

To inspect the original record use `gh api repos/beaterlabs/soundpad-sdk/actions/jobs/151210465552/logs --allow-escape-sequences`. Preserve the following evidence beyond the hosted log retention period.

- At 19:45:51 UTC L49 failed at [win_teardown.rs line 553](https://github.com/beaterlabs/soundpad-sdk/blob/5e16d7359578d6be1794fa808f90adbc84d5c49a/src/client/tests/win_teardown.rs#L553). The startup barrier was reached. The connect deadline expired with the required `NotSent` outcome. The test thread observed at least 225 ms before its timing assertion. Task return time and scheduling latency were unavailable. The [historical L49 incident](reviews/evidence/m7/reliability/first-failures.md#historical-l49) failed at the earlier two-second barrier.
- At 19:46:12 UTC `m7_recovery_native_one_hundred_cycles` reported child exit 101, started true, completed false. The complete numeric trace was `[(51,0),(52,0),(51,1),(52,1),(51,2),(52,2),(51,3),(52,3),(51,4),(52,4),(900,700079669273),(900,274877906966)]`. Event 900 encodes line in the high 32 bits and column in the low 32. No file or panic payload is included.
- Cycle 4 was the fifth `BeforeWrite` case. The locations match the [replacement ping](https://github.com/beaterlabs/soundpad-sdk/blob/5e16d7359578d6be1794fa808f90adbc84d5c49a/src/transport/windows/tests/m7_recovery.rs#L163) at 163:25 and [peer receive](https://github.com/beaterlabs/soundpad-sdk/blob/5e16d7359578d6be1794fa808f90adbc84d5c49a/src/transport/windows/tests/m7_recovery.rs#L64) at 64:22. The former follows the required unsent rejection, revocation, retirement, ready signal and handle equality. The latter matches the second unwrap on `Ok(None)`. A disconnect, abort or cancellation during unwind can yield that result. The order of panic records cannot establish cause, error type or whether the ping was submitted. The single-client hundred-generation case passed.
- The all-target library suite took 29.78 seconds versus 9.35 seconds at the [preceding Windows job](https://github.com/beaterlabs/soundpad-sdk/actions/runs/49148153553/job/151188588232). Both affected tests and the relevant transport paths were unchanged from main. Runner delay is possible. No evidence isolates a scheduler, SDK or fixture defect. Keep both failures open regardless of subsequent passes.

### Failure diagnostics

Independent review confirmed the trace interpretation and approved test-only diagnostics at local tree `6986e9b9cabf5b67dcfff06cb6aca1831e73734b` over 5e16d73. The four paths are `src/client/tests/win_teardown.rs` and `m7_recovery.rs`, `mod.rs`, `recovery_trace.rs` in `src/transport/windows/tests/`. The [diagnostic contract](TESTING.md#windows-failure-diagnostics) preserves the original caller timing, delivery, resource, synchronization and no-replay checks. No operation was added to the SDK.

On the diagnostic input, each pinned compiler passed the [Windows commands](M8_COMPATIBILITY.md#synthetic-and-engineering-checks), 263 library cases (18 ignored), 11 integration cases (three ignored), three doctests and 16 filters including 53 transport and 55 lifecycle tests. Both passed the exact [numeric trace test](TESTING.md#windows-failure-diagnostics), the [three native batches](#follow-up-verification) 50 times each, the history script (100 L48, 20 lifecycle and ten t17), 100 exact L49 runs and the two workload and four recovery checks. This shared desktop run is supplemental. The isolated monitoring schedule and maintainer disposition requirements remain in effect.

Both [packages and Apple Silicon cross-checks](M8_COMPATIBILITY.md#synthetic-and-packaging-evidence) passed, with 84 entries, all 77 Rust hashes matching, and only library and benchmark targets after extraction. Pinned fmt and Clippy, warning-denied documentation, Actionlint, dependency policy (same versions and advisory revision), controller self-test and offline corpus verification passed. Each compiler also completed [two 100,000-input campaigns and five profiles](TESTING.md#bounded-synthetic-campaigns) and 25 benchmark rows. No release performance conclusion.

### Isolated failure controls

To verify failure visibility without changing the submitted cases, export the diagnostic tree with `git archive --format=tar -o "$dir/input.tar" 6986e9b9cabf5b67dcfff06cb6aca1831e73734b` and extract it into a fresh ignored directory using `tar.exe -xf "$dir/input.tar" -C $dir`. The first overlay preparation stopped on CRLF before editing. Verified the two original files against the local tree after LF normalization. In this separate copy only, insert a 250 ms sleep just before the elapsed sample in the first L49 arm. In mixed native recovery inject a synthetic `Timeout / Connect / NotSent` result with no Win32 code in place of the cycle-zero replacement ping, before the same error observer and unwrap. Keep the existing assertions and use separate target directories. LF SHA-256 for the diagnostic copies was `e554a245a808bd24bf2a0398d0aee4e8c5cbcbb8169b7476849e067dc2737908` and `4a38fb8b3bea9f23e70242d6a2756ea29a51730d305c1ebe6be3544448655615` respectively.

```powershell
cargo "+$rust" test --manifest-path "$dir/Cargo.toml" --locked --offline --lib --no-run --message-format=json
# Select only the test executable for soundpad_sdk from this build.
& $exe --exact client::tests::win_lifecycle::l49_async_connect_timeout_and_cancellation_return_before_native_settlement --test-threads=1
& $exe --exact transport::windows::tests::m7_recovery::m7_recovery_native_one_hundred_cycles --test-threads=1
```

**Expected failures in both isolated copies.** Each exact selection exited 101 with zero passes and one failure. L49 reported task return and elapsed at the caller of 158.878 and 409.1783 ms on 1.100.1, then 156.2345 and 406.7465 ms on 1.88.0. Both recovery traces preserved `(100,0),(101,2),(102,1),(103,1),(104,18446744073709551615),(105,3)` before panic events. No cycle 1. The injected error produced the intended unsent connect timeout, three previous writes and no Win32 code. These controls establish diagnostic visibility and failure propagation only. They do not reproduce or explain the hosted causes. No live operations were used.

## Wrong-file insertion

P03, I-46, Windows x64, Steam paid 4.0.35, RC 1.1.2, UTC 2026-12-13. **Failed after acknowledgement.** The pre-guard SDK asked for an eight-second file. Soundpad listed a different existing quarter-second file. No playback, content read through Soundpad, cleanup, reset, undo or second attempt. The [I-11 correction](#search-observation) stands. This experiment addressed a specific category directly without using search, focus or selection.

### Two independent file identities

The reviewed live source was Git tree `db9f8131a3b73a18995b7c4cb3492092d720121a` on `dcca65beb404ff7b931fa08e18b0eb4a5a2ead3b`. Reconstruct in a separate Git index with `git read-tree dcca65beb404ff7b931fa08e18b0eb4a5a2ead3b`, stage just the five paths below from this checkpoint, then `git write-tree`. No client or production change in this projection.

```text
scripts/m8-fixtures.py
src/protocol/tests/encoding.rs
tests/lab/steam.rs
tests/lab/steam/latin.rs
tests/lab/steam/scratch.rs
```

The [original corpus and controls](#independent-baseline-and-methods) passed `python -I scripts/m8-fixtures.py --verify-controls m8-clips-gwh2_2ve`. Once only, `python -I scripts/m8-fixtures.py --make-latin-pair m8-clips-gwh2_2ve` created two files in an exclusive sibling directory with an ASCII prefix. `python -I scripts/m8-fixtures.py --verify-latin-pair m8-clips-gwh2_2ve` checked the entire set. Separately, PowerShell checked lengths, RIFF/WAVE fields, sample rate, data lengths, SHA-256 against the manifest and ordinal spelling. Decoding the UTF-8 bytes of the first path using .NET encoding 1252 yielded the second path.

| File | Distinguishing scalars | Manifest row and mono PCM frames at 16 kHz | SHA-256 |
| --- | --- | --- | --- |
| Requested `M8-é.wav` | U+00E9 | 1, 128,000 | `308c8729016f5b148f5d559a6ddb840c8775ac238325b13f808e137eca36572e` |
| Never submitted `M8-Ã©.wav` | U+00C3 U+00A9 | 4, 4,000 | `89e042eeb0e54e5a11ccfeb9a642393feb1d87d07a8f8efc4800a3cc0be40123` |

Six offline negative controls passed. Using `python -I -`, load the generator with `runpy.run_path` and call `latin_pair(root, False)`. With `unittest.mock.patch.object` separately hide one entry or add an unexpected name in `Path.iterdir`, flip the last byte of each file via `Path.read_bytes`, or report two links or a reparse point on the requested path via `Path.lstat`. All six raised `ValueError`. Unpatched verification passed. No real files were altered. Before the live action each pin passed `cargo "+$rust" test --locked --test soundpad_live --quiet` (12 passed, three ignored) and `cargo "+$rust" test --locked --lib m8 --quiet` (21 passed, 13 ignored). The exact private UTF-8 encoding test checks the two distinct spellings. There was no live wire tap.

### One spent insertion

Same operator-restored process as the [list window](#operator-list-window), with verified image, start and visible enabled window. No other visible Soundpad window, stopped and zero recording position. At 20:16:17.463 the independent [bounded .NET observer](#independent-baseline-and-methods) matched all 1,201 prior indexes, paths, titles and the original normalized list and category digest including ten roots and two children. Default category order was global indexes 3, 1, 2, then 4 through 1200. Subset 6 held 1201. Direct Subset and tree agreed.

Historical input only. Prefix settings with `SOUNDPAD_M8_`. Use `PROFILE=steam-paid`, `BUILD=4.0.35`, `CLIPS=m8-clips-gwh2_2ve`, `SCOPE=synthetic-list-only`, `APPROVAL=dedicated-steam-4.0.35-no-audio`, `SESSION` set privately to the verified UTC start ticks, `STEP=latin-path` and `P03=verified-pair-subset-6-first-once`. The exact command was `cargo +1.100.1 test --locked --test soundpad_live steam::disposable_step -- --exact --ignored --nocapture --test-threads=1`.

20:16:17.488–18.457. One RC-46 at position 1 of category 6. Acknowledged. Count reached 1,202 on poll three after 56,347 µs. The requested identity assertion failed with `unexpected sound identity`, exit 101. The single-use LatinPath journal remains spent (SHA-256 `27a603be0df907380026a39f26eba9af831f9f3b685ac68ab9d246ebad78adf0`). Do not issue this command again.

| Independent read | Before, bytes / reads | After, bytes / reads |
| --- | ---: | ---: |
| `GetSoundlist()` | 257173 / 63 | 257383 / 63 |
| `GetCategories(true, true)` | 276296 / 68 | 276510 / 68 |
| `GetCategory(6, true, true)` | 1787 / 1 | 1999 / 1 |
| `GetSoundlist(1202)` and `GetSoundlist(1202,1202)` | Unissued | 274 / 1 each |

At 20:16:24.127 the independent reader found the exact alternate URL and stem, duration `0:00`, global index 1202 and Subset order 1202, 1201. Both short list replies matched the new node and the direct category agreed with the tree. Excluding only the two new sound nodes in memory reproduced the prior normalized digest. The following version reply was correct. This establishes the listed identity on this installation. It cannot identify a unique character set or prove how every build handles requests. See the [client decision](PROTOCOL.md#p03-file-insertion-policy).

### Read-only confirmation

The independently reviewed correction and qualification input tree is `7aef8c0ad1e49684ae5cac358190b06dc1423c49`. Reconstruct over the same parent with the five paths above plus `src/client/config.rs`, `src/client/mod.rs`, `src/client/library.rs`, `src/error.rs`, `src/client/tests/m5_wrappers.rs`, `src/client/tests/capabilities.rs`, `docs/API_COVERAGE.md`, `docs/M8_MUTATIONS.md`, `README.md` and `CHANGELOG.md`. Other changes are engineering records. The production client now defaults to ASCII for all three insertion forms. Neither live probe enables the exception. No change to reply decoding, trial checks, transport, registry or timing limits.

Use a fresh process environment, the verified pair, the exact same session and only these `SOUNDPAD_M8_` settings. Specify `PROFILE=steam-paid`, `BUILD=4.0.35`, `CLIPS=m8-clips-gwh2_2ve`, `SCOPE=control-inventory` and `LAYOUT=latin-alternate`. The separate `latin-requested` layout would require independent evidence of the long file. Neither layout is selected automatically.

```powershell
cargo "+$rust" test --locked --test soundpad_live steam::control_inventory -- --exact --ignored --nocapture --test-threads=1
```

Rust 1.100.1 passed at 20:22:24.361–25.145 and Rust 1.88.0 at 20:22:25.185–25.976 UTC. One case per selection. Both confirmed exact indexes, paths, titles, metadata, durations, suffix, ranges, category membership and direct lookups under all four field combinations. The observed state agrees with the independent reader. It still fails the original requested identity. Preserve all 1,202 entries. The two checks sampled 803 → 806 → 809 server handles around the calls. Retain [P08 attribution](M8_COMPATIBILITY.md#p08-attribution-and-bounded-resource-sample).

For a passive follow-up, PowerShell sampled `Get-Process -Name Soundpad` 19 times with `Start-Sleep -Seconds 10` between samples, verifying the same responsive process throughout. No new pipe access by this observer. At 20:22:42.873 the server had 813 handles, nine threads, 66,564,096 private bytes and 91,168,768 working set bytes. The eleventh observation still had 813 handles and seven threads. The last eight, from 20:24:33.002 to 20:25:43.119, had 809 handles, six threads, 66,342,912 private bytes and 91,009,024 working set bytes. Total processor time increased by 1,843.75 ms during the 180-second window. Background variation on this shared desktop leaves the earlier per-connection increases unexplained.

### P03 engineering gates

The independent reviewer approved the five-path experiment before the write, the 15-path qualification input and the resulting 26-path checkpoint against its parent. They verified that the experiment paths were unchanged, matched the spent receipt digest and independently derived both WAV hashes from the PCM recipe. The review covered preflight ordering, configuration across reconnects, the retained W-32 assertions and trial denials. Clarified two historical 1,201-entry instructions following review. The later comparison adds only performance records.

Windows 11 x64, PowerShell 7.7.1. Set `RUSTFLAGS` and `RUSTDOCFLAGS` to `-D warnings` and `CARGO_TARGET_DIR` to `target/m7-verified-$rust` per compiler. For each of Rust 1.100.1 and 1.88.0 on the [correction input](#read-only-confirmation), the following passed.

- `cargo "+$rust" test --locked --lib --quiet -- audio_path borrowed_validation w32_insert_sound` selected four tests. The [full Windows commands](M8_COMPATIBILITY.md#synthetic-and-engineering-checks) passed 266 library (18 ignored), 12 repository integration (three ignored) and three doctests. All 16 library filters passed with 43, 53, 55, 64, 4, 11, 3, 22, 3, 2, 3, 5, 2, 4, 3 and 21 runnable cases respectively in the linked order. Pinned formatting, Clippy and both warning-denied doc builds passed.
- Each [history and supplemental series](TESTING.md#m7-manual-reliability-monitoring) completed 100 L48, 20 lifecycle, ten t17 and 100 L49 runs plus two workload and four recovery tests. Also passed the [numeric diagnostic selector](TESTING.md#windows-failure-diagnostics), the [three native batches](#follow-up-verification) at 50 each with trace checks, `cargo "+$rust" test --locked --lib interrupted_list -- --test-threads=1` and the [scripted interruption](#partial-list-probe-qualification). The shared desktop cannot replace scheduled isolated runs.
- Both [package and Apple Silicon cross-checks](M8_COMPATIBILITY.md#synthetic-and-packaging-evidence) passed. The archive and Cargo listing matched all 84 names. All 77 Rust hashes matched. Extracted metadata showed only the library and benchmark and offline all-target checks passed. Cargo warned that the repository integration target is excluded as intended. No tests directory, scripts, journal or media in the archive. Native macOS remains required.
- Actionlint 1.7.12 and cargo-deny 0.22.3 passed with RustSec `9af89d8dc6de67777f9d58b78106c8add835ea2b`. Both [fixture corpora](M8_COMPATIBILITY.md#synthetic-and-packaging-evidence), controls and pair verified. PowerShell parsed all four M8 scripts. Both `pwsh -NoProfile -File scripts/m8-baseline.ps1 -SelfTest` and `pwsh -NoProfile -File scripts/m8-recovery.ps1 -SelfTest` passed.
- Both [deterministic campaigns and five workloads](TESTING.md#bounded-synthetic-campaigns) completed on each pin, 100,000 inputs per campaign. Peak sampled private memory in the text workload was 34,566,144 and 34,635,776 bytes respectively. Pipe workloads sampled up to 81 handles and seven threads. Each benchmark completed 25 rows with process handles 80 → 88 → 80. See [the three p95 flags and paired comparison](reviews/evidence/m8/P03.md).

### Hosted diagnostic checkpoint

[CI for dcca65b](https://github.com/beaterlabs/soundpad-sdk/actions/runs/49156615011) tested merge `b0537e0d9390a674f747db29366417bc2c93a09d`, tree `f57b39e0a10e8ab40614c7eadb54cb7cc147fa71`. Windows passed 263 library and 55 lifecycle cases per pin. Ubuntu passed 201 and 40 respectively. Each passed 11 integration tests and three doctests per pin. Policy passed. [macOS 15 ARM64](https://github.com/beaterlabs/soundpad-sdk/actions/runs/49156615011/job/151215571251) ended unassigned at 20:14 UTC with zero steps. Overall failure, no rerun. The earlier Windows failures remain unexplained.

## Retained range and subtree checks

P03/P04/P10, 2026-12-13 UTC, same Windows x64 Steam paid 4.0.35 process and RC 1.1.2 as the [wrong-file observation](#wrong-file-insertion). The library remained at 1,202 entries in the `latin-alternate` layout throughout these checks. No edit, UI action, playback, recording, restart, fallback or cleanup of media. These checks extend I-23–25 and I-53–54. They leave the 37/58 attempted form count and failed insertion unchanged.

### Independent reader and first failure

The parent was [d866a063a6d0c0022f5fc475ce30421a8a7ed147](https://github.com/beaterlabs/soundpad-sdk/commit/d866a063a6d0c0022f5fc475ce30421a8a7ed147). The independent [PowerShell 7.7.1 reader](#independent-baseline-and-methods) opened the named pipe in message mode with anonymous impersonation. The one-second connection timeout and five-second cancellation per getter apply to pipe I/O. The reader capped replies at 4 MiB, decoded strict UTF-8 after completion and prohibited DTDs in bounded XML parsing. Private start and image checks, one responsive enabled visible main window, matching journal hash, no pre-set M8 settings, below 846 handles and `python -I scripts/m8-fixtures.py --verify-latin-pair m8-clips-gwh2_2ve` preceded both observations. The handle cutoff was an extra local limit for this window. No installation paths, icon text or raw XML are published.

Each local helper ran once via `pwsh -NoProfile -File $f`. Each issued only getters on one connection. Check RC, product, trial, stopped status, zero recording position and count before reading the full list (257,383 bytes, 63 reads). Compare decimal index strings using `-cne` and URLs and stems using ordinal equality against manifest rows 2, 3, the ASCII control, 4 through 1200, row 3 again and the alternate short file. Require the ten roots, two children, all ten known test names and the existing member order. Compare the complete normalized XML of each category member to the corresponding global node. Never dereference returned URLs.

- **Stopped at the first parent comparison**, 21:03:01.966–02.385. Helper SHA-256 `a7f29ff883e68ddd36d055fdc0232eb2d86c65981e21c4958d3cf2e5150eedc5`. After the full sound and icon tree, `GetCategory(4, true, true)` returned 4,419 bytes in two reads. Comparing the document root to the tree's category failed. The bare-root XPath found zero children. No further getter on that connection. Earlier synthetic controls had covered a bare parent, swapped members, a substituted parent and incorrect nonempty results beyond the tail. The bare fixture missed the wrapper.
- The [existing parser](../src/protocol/xml.rs) accepts either a direct category or exactly one category under `Categories`. The second observer counted `/Category|/Categories/Category`, required one match, classified its wrapper and compared the entire selected node including descendants. Bare and wrapped controls passed. A second wrapped category and a changed child failed. A shell preparation error stopped before writing the second helper or connecting. No additional live action resulted.
- **Separate read-only structure observation**, 21:03:49.865–50.533. Helper SHA-256 `ff4cab8dc6a751ab0b672d959ce1b6cb19c7a8eb0f86175045e843fab60a657d`. The four direct lookups each returned one wrapped category with two children, no local sounds and exact equality to root 4 in the matching tree. The following identity, activity and count checks passed. This accounts for the failed bare-root expectation. No change to the SDK decoder.

| Sounds, icons | Tree bytes / reads | Parent 4 bytes / reads | Sound nodes in tree | Nonempty icons in tree |
| --- | ---: | ---: | ---: | ---: |
| false, false | 851 / 1 | 202 / 1 | 0 | 0 |
| true, false | 260606 / 64 | 651 / 1 | 1202 | 0 |
| false, true | 16755 / 5 | 3970 / 1 | 0 | 12 |
| true, true | 276510 / 68 | 4419 / 2 | 1202 | 12 |

Icons were absent when omitted. When requested, twelve base64 values decoded in memory to 873, 1089, 1098, 1098, 626, 1082, 1098, 1098, 1098, 1098, 1098 and 498 bytes in preorder under both sound flags. Each had the PNG signature, 13-byte IHDR prefix and standard zero-length IEND trailer. This is a structural observation only. No image rendering, integrity validation, configured custom icon or general format guarantee. The SDK preserves opaque text.

| `GetSoundlist` arguments in observation order | Bytes / reads | Verified global indexes |
| --- | ---: | --- |
| `(1202)` | 274 / 1 | Used to locate the non-ASCII prefix for the next read |
| `(1202,1202)` | 274 / 2 | 1202 |
| `(1,1202)` | 257383 / 63 | 1 through 1202 |
| `(1200)`, `(1200,1202)` | 705 / 1 each | 1200, 1201, 1202 |
| `(1201,1201)` | 280 / 1 | 1201 |
| `(1203)`, `(1203,1203)` | 52 / 1 each | Empty |
| `(1201,1203)` | 490 / 1 | 1201, 1202 |

The singleton range deliberately capped the first read at 143 bytes in a 4,096-byte buffer. The first read was non-final and ended with `C3`. Strict decoding of that prefix failed. The next read began with `83` and completed the 274-byte reply. Strict decoding of the assembled bytes succeeded. Its only sound matched the last global node including metadata. Other reads used 4,096-byte buffers. This split was observed by the independent reader. No production chunk size changed.

### SDK comparison

The live SDK and synthetic input was tree `907815fba2a48d4b7c9cb25d7db4517dd3b6ebcd` over d866a06. Reproduce with the [temporary index procedure](#engineering-qualification-and-known-failures) and these five paths.

```text
src/test_support/m8.rs
src/test_support/m8/retained.rs
src/test_support/m8_tests.rs
src/test_support/m8_tests/retained.rs
tests/lab/steam.rs
```

The first compile stopped at E0515 in the proposed test iterator. Borrowing the verified parent for the child iteration fixed it without changing the model API. Each pin passed `cargo "+$rust" test --locked --lib --quiet retained_slices` and `cargo "+$rust" test --locked --test soundpad_live --quiet`. Pinned Clippy passed. Independent review approved these five paths for read-only use. The script covers the full ledger and all thirteen early exits. It checks only the shared comparisons. The live harness separately enforces the manifest, names, identity and idle checks.

With a clean environment and the [exact five settings and inventory selector](#read-only-confirmation), Rust 1.100.1 passed at 21:07:21.532–22.446 and 1.88.0 at 21:07:22.487–23.322 UTC. One case each. Each compared all nine suffix and range responses, including the singleton suffix, with the verified full list. The original metadata, suffix, small range, two root and Subset checks remain. Each flag pair additionally verified the parent with both children, metadata across requests, requested field intent, exact membership and opaque icon equality. The session snapshot remained current. Corpus, controls and pair verified again afterward.

Server handle samples were 809 → 812 and 812 → 815 around the two independent readers, then 833 → 836 → 839 across the SDK runs. Thread counts were six in the first window and nine in the second. Intervening desktop activity was uncontrolled. Keep [P08 attribution](#populated-resource-window) open and avoid additional connections solely for sampling.

A separate PowerShell window used `Get-Process -Name Soundpad` 25 times, with `Start-Sleep -Seconds 10` between observations. It checked the product and original start, then the same responsive process throughout. No pipe was opened for this sample. From 21:11:49.334 to 21:15:49.667 UTC, handles started at 835, peaked at 839 and ended at 827. Threads went from ten to six. The final fourteen samples held at 827 handles and six threads. Private bytes went from 66,830,336 to 66,551,808, working set from 97,198,080 to 97,038,336 and total processor time increased by 3,031.25 ms. This window overlapped synthetic benchmark work. It does not isolate the source or lifetime of the extra handles.

### Retained inventory engineering checks

On the [five-path input](#sdk-comparison) both compilers passed the [full Windows commands](M8_COMPATIBILITY.md#synthetic-and-engineering-checks) with warnings denied, 267 library cases (18 ignored), 12 integration checks (three ignored), three doctests and all 16 nonempty filters including 53 transport, 55 lifecycle and 22 M8 cases. Each passed 100 L48, 20 complete lifecycle and ten isolated t17 runs. The shared desktop does not meet the separate scheduled monitoring conditions. Pinned formatting and Clippy, both warning-denied Rustdoc builds, [Apple Silicon cross-checks](M8_COMPATIBILITY.md#synthetic-and-packaging-evidence), Actionlint 1.7.12 and cargo-deny 0.22.3 with RustSec `9af89d8dc6de67777f9d58b78106c8add835ea2b` passed.

Each Cargo listing and archive matched exactly 86 entries and all 79 Rust source hashes. The two new shared test modules are under `src/test_support` and used only in tests. The [package checks](M8_COMPATIBILITY.md#synthetic-and-packaging-evidence) verified only library and benchmark targets in the extracted package. Cargo's warning about the absent repository integration target was expected. The `tests/` directory, scripts, private evidence and fixtures remain excluded.

The non-table note in the embedded `docs/API_COVERAGE.md` gives input tree `d0b836372b0b4fb9d8852645cce2cfce95c47a08` when added to the five paths. The remaining changes are external engineering records. Both pins passed all-target checks, the M8 library filter and the offline integration target again. Pinned formatting and Clippy passed. Each [exact selector](TESTING.md#retained-steam-projections) passed once through Cargo per pin and 20 further times via `& $exe --exact $case --test-threads=1`, using the [prebuilt test executable](#buffered-reply-regression) with `SOUNDPAD_M7_TRACE=1`. The initial local compiler diagnostic and observer stop remain recorded.

Both [100,000-input campaigns and all five profiles](TESTING.md#bounded-synthetic-campaigns) completed on each compiler. The text cases peaked at 34,553,856 and 34,627,584 sampled private bytes on 1.100.1 and 1.88.0. Both pipe cases peaked at 81 handles and seven threads. Each ordinary benchmark produced 25 rows and process handles 80 → 88 → 80. See [the p95 review](reviews/evidence/m8/P10.md). Both corpus checks, the pair, controls and the two [offline script tests](#p03-engineering-gates) passed.

### Hosted P03 checkpoint

[CI on d866a06](https://github.com/beaterlabs/soundpad-sdk/actions/runs/49161333162) used test merge `cd4bd82aaa0702eebc47d3f0175c751f7a005035` with accepted main. All 59 paths and tree `3275584ffc233be4b3e0f0b4208a60c9062057b5` matched. Windows passed 266 library and 55 lifecycle tests per compiler, Ubuntu 204 and 40. Both passed 12 integration checks and three doctests per compiler. Policy passed. [macOS 15 ARM64](https://github.com/beaterlabs/soundpad-sdk/actions/runs/49161333162/job/151230691360) ended unassigned at 20:57:46 UTC with zero steps. Overall failure. No retry.

## Closed endpoint and restart

P02, Windows x64, 2026-12-13 UTC. The operator authorized one normal exit and one restart of the dedicated Steam paid 4.0.35 installation. This grant is spent. The SDK issued no application command during the closed interval. Both Rust toolchains used clean revision [960674252f200e882ff289a80171f65d34206c0d](https://github.com/beaterlabs/soundpad-sdk/commit/960674252f200e882ff289a80171f65d34206c0d), tree `d86c8beda09d8cbfcc6cd7baaa23235fe247737a`, with the live test binaries under `target/debug`. No production behavior changed. The tests made no changes to settings, playback, recording or library entries. We did not remeasure volume or mute after restart.

### Displayed volume

Before the exit the operator independently reported 100 in Soundpad. Windows UI Automation found no slider control in the main window's descendants. With no independent mute observation or confirmed audio isolation, no level or mute change was attempted.

At 21:42:01.523–01.916 the [independent reader](#independent-reader-and-first-failure) used one connection and 16 getters. The private PowerShell helper SHA-256 was `6d95b1e00a704902b322bc92fba34e56b33a079dd49808ad741034fa3dc5373a`. The six opening and closing checks covered RC 1.1.2, product 4.0.35, non-trial, stopped, zero recording position and count 1,202. The full list and `GetCategories(true, false)` matched the expected paths, indexes, titles, tree and membership. Between inventory and closing checks, `IsMuted()` returned raw `0` and `GetVolume()` returned `100`. Only the latter had an independent UI comparison. This adds a wire observation to I-37 and I-38. It leaves typed SDK behavior at 100 and all I-39 and I-40 transitions open.

Before connecting, five synthetic pairs checked the helper's exact getter order and stop behavior. With the display expectation fixed at 100, `(0,100)` and `(1,100)` passed. `(2,100)` stopped at the mute flag. `(1,29)` and `(0,100x)` stopped at the level. Independent review confirmed the distinction between observed flag and verified display.

### Absent endpoint

In PowerShell with `RUSTFLAGS` and `RUSTDOCFLAGS` set to `-D warnings`, use `$rust` equal to `1.100.1` then `1.88.0`. Each exact classification test passed once. With no M8 settings, both `--list` commands selected exactly one ignored test each. They did not execute it.

```powershell
$case = 'transport::windows::tests::m8::unavailable_open_only'
cargo "+$rust" test --locked --offline --lib transport::windows::tests::m8::unavailable_classification_requires_an_exact_open_failure -- --exact --test-threads=1
cargo "+$rust" test --locked --offline --lib $case -- --exact --ignored --list
cargo "+$rust" test --locked --offline --test soundpad_live steam::control_inventory -- --exact --ignored --list
```

Before exit we checked the original session, enabled window, spent P03 receipt and verified corpus. `Get-Process -Name Soundpad` and exact-name enumeration of `sp_remote_control` under `\\.\pipe\` each found one match. After the operator confirmed exit, both counts were zero at 21:44:51.369 and immediately before and after each invocation below. No discovery result supplied the expected connection outcome. The only `SOUNDPAD_M8_` settings were `PROFILE=steam-paid`, `BUILD=4.0.35`, `SCOPE=identity` and `P02=absent`.

```powershell
cargo "+$rust" test --locked --offline --lib $case -- --exact --ignored --nocapture --test-threads=1
```

| Rust | UTC absence checks | Open time | One exact test per pin |
| --- | --- | ---: | --- |
| 1.100.1 | 21:44:54.379–54.541 | 975 µs | Passed, Connect, Absent, Win32 2, NotSent |
| 1.88.0 | 21:44:54.544–54.699 | 555 µs | Passed, Connect, Absent, Win32 2, NotSent |

These are single open durations. Neither case attempted a write. The endpoint was already absent. No inference about busy or denied access, the startup or shutdown transition, identity of a peer, or P09 interrupted reads follows.

### Replacement inventory

The operator confirmed one restart of the same disposable installation and an idle window. A different PID started after the last absence check. The original executable digest, path digest and versions matched. The single responsive, enabled window, replacement start time and single endpoint passed independent checks. Before and after restart, the local working list contained all 1,199 expected distinct manifest paths, the repeated path twice, the ASCII control and the alternate file. The requested long file's path was absent. These bounded UTF-8 string searches only corroborate presence. The separate saved backup was untouched.

At 21:45:30.053–30.440 the independent reader repeated the six preconditions, full list and sound-bearing tree checks, then all six closing checks. Helper SHA-256 `5eb9553a82a6ac1ed91c15f7a3a23ed1182865aac1212e2f27e7509b9e6b1ee6`. Both readers ran via `pwsh -NoProfile -File $f` with a one-second open limit, five-second I/O cancellation per getter, 4 MiB reply cap, strict UTF-8 and DTDs prohibited. Both sessions returned 257,383 list bytes in 63 reads and 260,606 tree bytes in 64 reads. Ten roots and two children matched. The P03 alternate file remained at 1,202.

In a fresh shell with only the [five retained inventory settings](#read-only-confirmation) and `LAYOUT=latin-alternate`, each pin ran one fresh SDK client. The read-only command was `cargo "+$rust" test --locked --offline --test soundpad_live steam::control_inventory -- --exact --ignored --nocapture --test-threads=1`. Rust 1.100.1 passed at 21:45:48.774–49.744 and 1.88.0 at 21:45:49.745–50.729. Both matched all 1,202 entries, metadata, ranges, membership and the nested parent under all four flag pairs. `python -I scripts/m8-fixtures.py --verify-latin-pair m8-clips-gwh2_2ve` verified all 1,204 files before exit and in the replacement session before and after the inventory. No retries.

The new server had 697 → 699 handles around the independent read and 692 → 695 → 698 around the SDK checks. This cannot explain the earlier P08 growth. Persistence across processes leaves [live P09 recovery](#operator-list-window) open.

### P02 evidence checks

Independent review compared the two reader sources, saved results, live selectors, absence samples and replacement inventory. It confirmed the scope of both observations. The review clarified the build directories and the limits of the settings observation. The first local document inventory looked only in the populated report for all probe IDs. The [P01 framing evidence](M8_COMPATIBILITY.md#message-boundaries-opening-and-recovery) remains in the earlier qualification record.

This documentation update leaves the SDK, tests, package inputs and workflows at the observed revision. With `CARGO_TARGET_DIR=target/m7-verified-$rust`, both pins passed the [Windows checks](M8_COMPATIBILITY.md#synthetic-and-engineering-checks), including 267 library, 12 integration and three doc tests, all 16 filters, 100 L48, 20 lifecycle and ten isolated t17 runs per pin. The classification test above and `cargo "+$rust" test --locked --offline --test soundpad_live --quiet` passed again offline. Pinned formatting and Clippy, both warning-denied Rustdoc builds, [Apple Silicon cross-checks](M8_COMPATIBILITY.md#synthetic-and-packaging-evidence), Actionlint 1.7.12, cargo-deny 0.22.3 at RustSec `9af89d8dc6de67777f9d58b78106c8add835ea2b`, both fixture sets and the two script self-tests passed.

Both `cargo "+$rust" package --locked --allow-dirty --list` and `cargo "+$rust" package --locked --allow-dirty --offline` matched all 86 expected entries and 79 Rust source hashes. Cargo reported the expected exclusion of the checkout-only integration test. Extracted offline metadata and all-target checks confirmed only library and benchmark targets. The earlier [performance](reviews/evidence/m8/P10.md) and [historical Windows findings](#windows-first-failures-at-5e16d73) remain open.

### Hosted retained-inventory checkpoint

[CI on 9606742](https://github.com/beaterlabs/soundpad-sdk/actions/runs/49165257587) tested merge `7fdba68b5308d2eac5ef2a4b826959fe2b458188` with the same tree. All 64 paths matched the accepted-main comparison. Windows passed 267 library and 55 lifecycle tests per compiler, Ubuntu 205 and 40. Both passed 12 integration checks and three doctests per compiler. Policy passed. GitHub reported capacity constraints for [macOS ARM64](https://github.com/beaterlabs/soundpad-sdk/actions/runs/49165257587/job/151243185478). It cancelled the unassigned job at 21:34:23 UTC after 15 minutes with zero steps. The workflow failed. No retry.

## Scratch copy and handle stop

Windows x64, Steam paid 4.0.35, RC 1.1.2, [4e85c5a6cc61b23d00129e12e5b81dbeba0c50fa](https://github.com/beaterlabs/soundpad-sdk/commit/4e85c5a6cc61b23d00129e12e5b81dbeba0c50fa), 2026-12-13 UTC. The operator authorized one new private folder and one manual **Save sound list as**. Both are spent. The prior saved destination was unknown. The [vendor manual](https://www.leppsoft.com/soundpad/en/help/manual/tutorial/soundlists/) distinguishes a working copy from a saved list. It describes the path in the title and the unsaved-change marker.

The independent reader verified the replacement session, 1,204 files and spent receipt, idle state, all 1,202 entries and the sound-bearing category tree at 21:56:26.756–27.132. The one connection used the [replacement inventory checks](#replacement-inventory). Process handles were 697 → 700. The main window title was the plain application name. The new folder under ignored `target` was empty, unlinked and restricted to the current account. The operator confirmed one save to the new file, then independently reported the exact new title path without an asterisk. The earlier backup remained untouched.

**First stop.** The process check exceeded the 845-handle cutoff before automated title classification or any post-save getter. The check did not record an exact number at the stop. A subsequent passive observation at 21:58:22.230 saw 1,016 handles and 17 threads. The proposed verifier using title substring matching was discarded unused following review. There was no SDK I-36 attempt, ordinary Save, overwrite, reload, replay or file cleanup. The title observation cannot authorize a write.

The separate offline check verified one unlinked, privately owned 254,800-byte file with stable timestamp and SHA-256 using `& ./scripts/m8-baseline.ps1 -SavedList $dest` before and after bounded reading. An in-memory hash matched. `python -I scripts/m8-fixtures.py --verify-latin-pair m8-clips-gwh2_2ve` passed. Literal UTF-8 path searches counted 1,202 expected occurrences, including row 3 twice, the control and the alternate file once each. The requested long file path was absent. This cannot prove a reloadable file, exclude other data, identify the SDK save destination or establish the post-save live inventory. Private preparation and disk-only helper SHA-256 values were `7df676033354958b7f4ec9afe4b7ec455d93d0854cef72b47773f278c35d8313` and `ff9618debdbfa9df0901c39b81d8222c3a92c2a766f80d2a53b9ee5c0bef7614`.

### P08 resource attribution

Each window sampled `Get-Process -Name Soundpad` with ten seconds between samples, requiring the same single responsive process, PID and start, and matching image and path digests at both ends. No pipe opened for sampling. The final seven observations were the pre-bounded follow-up. All exceeded 845. Defer further live investigation on this session.

| UTC | Samples | Handles | Threads | Private bytes, first → last |
| --- | ---: | --- | --- | --- |
| 21:51:39–21:53:40, before preparation | 13 | 695 → 687 | 8 → 5 | 62,365,696 → 62,136,320 |
| 21:58:59–22:00:59, after stop | 13 | 1,012 → 977 | 15 → 9 | 72,589,312 → 71,589,888 |
| 22:05:05–22:06:06, follow-up | 7 | 975 → 970, minimum 969 | 9 → 7 | 71,516,160 → 71,393,280 |

The high count belongs to Soundpad's process. The change spans UI activity and uncontrolled desktop work. The object types, allocating component and lifetimes are unknown. It cannot establish a Soundpad leak or a per-save increase. The [earlier connection series](#populated-resource-window) observed three additional server handles per open with independent clients while the SDK test process returned to baseline. Keep the two effects separate.

The [new synthetic control](TESTING.md#p08-process-isolation) put all ten peer pipes in the parent and isolated SDK resources in a supervised child. On each Rust version, each of ten sessions had 78 child handles before connection, 82 connected and 78 after settlement. Each had 1,000 native writes, 250 complete four-getter batches, one unchanged active generation, a joined worker and empty retirement and queue accounting at shutdown. These results cover a finite healthy workload. They do not explain retention inside Soundpad or prove absence of other leaks. No SDK lifetime change follows from these samples.

### Windows filter failure and capture correction

Over 4e85c5a, staged Git tree `5f60586460c6e878c85a802761dbc67970d8b652` contains only the four Rust test paths listed below. With `CARGO_TARGET_DIR=target/m7-verified-1.88.0` and both warning flags set to `-D warnings`, the ordinary Windows filter pass stopped at 22:11:48.764 UTC. Rust 1.88.0 (6b00bc388) had already passed 269 library tests, 14 integration checks, three doctests and 13 filters including transport and lifecycle. The command `cargo +1.88.0 test --locked --lib --quiet m7_recovery` exited **101** under normal libtest parallelism. The original ad hoc PowerShell assignment buffered stdout and threw before recording the failing case. The partial log digest is `574d21cc0f2387892225cf6e7569d2d2d931a41296587c9b7138195e2bb14474`. The four candidates were the overlapping refresh, scripted cycles, native cycles and repeated native generations tests. No individual failure, timing cause or link to the historical Windows failures can be inferred.

After inspecting the filter and capture path, one diagnostic used the same `soundpad_sdk-172f21b7405dc1b1.exe`, SHA-256 `4a052f9e4c1e7e71c5b07c1c55d48909b3ec14f1fd4d3b28ede507b3aace20af`. With `SOUNDPAD_M7_TRACE=1`, `& $exe m7_recovery --show-output` passed all four in 4.91 s at 22:13:35 UTC. Numeric traces were retained. This was an unscheduled local diagnostic. Preserve the first failure and leave attribution open. No timeout, scheduling assertion or acceptance criterion changed.

### Resource and guard qualification

Reconstruct the four-path input with the [temporary index procedure](#engineering-qualification-and-known-failures) against 4e85c5a using the following paths. For the first input use the earlier `tests/lab/authorization.rs` before the final two review controls. The Windows library and P08 test are identical across these inputs.

```text
src/test_support/m8.rs
src/transport/windows/tests/m8.rs
src/transport/windows/tests/m8/resource_ownership.rs
tests/lab/authorization.rs
```

Tree `c24bd8349c652fc1cf0c1fef87724352643a2009` contains those four paths plus `scripts/m8-fixtures.py` and `scripts/m8-windows-filters.ps1`. Adding the embedded register `docs/M8_MUTATIONS.md` gives `202ff9d66871ceb735075b08969b0bcd4753bd26`. Other edits are external engineering records. To reproduce the earlier four-path input, omit the I-06 direction-swap check and restore the destination loop to `for destination in [None, Some([0; 32])]` with `rehearsal(36)`. Its authorization blob was `cd2bfbc46b34af41e0e5ca45407daac38f77074d`. The [offline runbook](TESTING.md#p08-process-isolation) gives the selectors and prerequisites.

The first review approved the separated client and peer processes. We added both suggested negative controls for swapped pause directions and an extraneous destination on I-39. Review of the first runner found a false pass. In tree `6d938f0ae2a1f78bf1541509d443fd1cd78572d4`, a fabricated successful four-test summary followed by a zero-test summary and exit zero counted as one match. The final runner checks both total and matching summaries, records the requested selection and count and rejects inherited supervised-child mode. Its self-test rejected the original mixed input, exit 101 with a matching summary, no summary and zero passes. Both streams were retained.

On Windows x64 with the [two compiler settings](TESTING.md#p08-process-isolation), tree `6d938f0` passed the [build, all-target, doc and history commands](M8_COMPATIBILITY.md#synthetic-and-engineering-checks) on both compilers. Each passed 269 library tests, 14 integration checks, three doctests, 100 L48, 20 lifecycle and ten t17 runs. The final runner at `c24bd83` passed all 16 filters per pin with exactly one matching summary per filter, including 55 transport, 55 lifecycle, four recovery and 24 M8 cases. The same MSRV library executable digest matched the first failure. The cause remains open.

With the updated register at `202ff9d`, both pins passed `cargo "+$rust" check --locked --offline --all-targets --all-features`, `cargo "+$rust" test --locked --offline --test soundpad_live` (14 passed, three ignored) and `cargo "+$rust" test --locked --offline --lib m8 --quiet` (24 passed, 13 ignored). Pinned formatting and Clippy, both warning-denied Rustdoc and [Apple Silicon checks](M8_COMPATIBILITY.md#synthetic-and-packaging-evidence), Actionlint 1.7.12, cargo-deny 0.22.3 at RustSec `9af89d8dc6de67777f9d58b78106c8add835ea2b`, baseline and controller self-tests passed. The archive checks using `--allow-dirty` matched 87 entries and 80 Rust sources with only library and benchmark targets. The checkout-only integration target remained excluded as expected.

The [two deterministic 100,000-case campaigns and five profiles](TESTING.md#bounded-synthetic-campaigns) passed per pin. Text peaked at 34,549,760 and 34,611,200 sampled private bytes respectively. Pipe profiles peaked at 81 handles and seven threads each. `pwsh -NoProfile -File scripts/m7-bench.ps1 -Toolchain $rust` produced 25 rows per pin with handles 80 → 88 → 80. These shared-host runs leave [comparative p95 evidence](reviews/evidence/m8/P10.md) open. Both pinned corpora passed `python -I scripts/m8-fixtures.py --verify-observer <basename>` using `m8-clips-gwh2_2ve` and `m8-clips-lk3xklrv`. No audio device, live pipe or state-changing command was used in this investigation.

### Hosted P02 checkpoint

[Attempt 1](https://github.com/beaterlabs/soundpad-sdk/actions/runs/49168624174) on 4e85c5a tested merge `eb8e2610a6dc74d20231f7fef13361d6273dc1bf`, tree `9d6bb8b9f887b48722dbbe87c2c8e69ab263df9c`. All 64 paths, blob IDs and line counts matched. Windows passed 267 library and 55 lifecycle cases per pin, Ubuntu 205 and 40. Both passed 12 integration and three doc tests per pin. Policy passed. GitHub reported a capacity constraint and cancelled [native macOS ARM64](https://github.com/beaterlabs/soundpad-sdk/actions/runs/49168624174/job/151253931993) unassigned at 22:05:59 UTC after 15 minutes, with zero steps. Workflow failed. No retry.

### I-36 destination and clean baseline

Windows x64, Steam paid 4.0.35, RC 1.1.2. Times in this section are UTC on 2026-12-13 at [77323ea057968a0f1d633fa1e46342b7d46d18ec](https://github.com/beaterlabs/soundpad-sdk/commit/77323ea057968a0f1d633fa1e46342b7d46d18ec), tree `677c59589454c65f2fad3c92885b2e1e2111bd74`.

1. Following the [handle stop](#scratch-copy-and-handle-stop) the operator approved one normal exit and silent restart for a read-only check. The process and endpoint were absent at 22:36:59. A new process using the same executable had 699 handles. At 22:38:12–13 the comparison below passed with handles 689 → 693. Scratch bytes, hash, timestamp and all 1,204 files matched across restart. This does not identify the startup source, establish reloadability or explain the original stop.
2. A different process started at 22:46:34. The operator separately confirmed the dedicated idle session and authorized comparison. Checked the image and path digests, build, exact clean window title, single enabled window, unchanged scratch SHA-256 and timestamp, private owner ACL, no links, and sole file in the protected folder. The disposable 254,889-byte working XML had exactly two root attributes. The literal `url` matched the independently known full destination, `saved` was `1`, and all XML children matched the 254,800-byte scratch copy. A working copy can lag. Never let a reported path choose the file to inspect or authorize Save.
3. Counted 1,202 ordered URLs and titles against the manifest and earlier control placement, checked duration, artist, added-on presence, ten roots, two children and every local member ID. Disk references in this copy were zero-based. Default order was 2, 0, 1, 3 through 1199. Subset order was 1201, 1200. The previously misdecoded category, 200-character prefix of the long ASCII name and wrong final short clip were present on disk as well. The damaged category is consistent with UTF-8 bytes interpreted as Windows-1252. Keep the P03 failure. This is not a general encoding rule.
4. At 22:53:35–37 the single read-only comparison passed, handles 687 → 689. The disk checks matched before and after. No live write under either read-only grant.

Each read window used the [three offline controls](M8_LAB.md#retained-range-and-category-checks) on both compilers. With only `PROFILE=steam-paid`, `BUILD=4.0.35`, `SCOPE=control-inventory`, the original `CLIPS` and `LAYOUT=latin-alternate` under the usual prefix, ran `cargo +1.100.1 test --locked --offline --test soundpad_live steam::control_inventory -- --exact --ignored --nocapture --test-threads=1`. The second preflight also ran the ordinary integration and M8 suites on both pins (14 and 24 passes). The read-only preflight script SHA-256 was `49aff029f7917477c2687718e611e7c37df15fc1acd93b00cb32e2853488971b`.

### Saved-list trial

The operator separately approved a supervised ten-minute I-36 window and two conditional operator Loads. The reviewed private supervisor pinned a one-use Rust test executable linked against the exact SDK and Tokio artifacts from `cargo +1.100.1 test --locked --offline --test soundpad_live --no-run --message-format=json`. The private test used the checkout's Steam checks and the public API. No general Save runner is enabled in the checkout. Both pins passed `cargo "+$rust" test --locked --offline --lib w36_save_sound_list`. The supervisor used only the stable executable for live actions. It limited the test to 45 seconds, checked the 845 ceiling and required a fresh receipt, exact process, destination, state, file identities, private ACLs and hashes before submission. Keep the SDK's own five-second request deadline.

**First failure at 23:01:34.** `pwsh -NoProfile -File target/i36-supervise.ps1 start` made one new private pre-edit copy without replacement. The independent association and copy checks passed. `steam::qualified_window --exact --ignored --nocapture --test-threads=1` exited 101 during inventory. The only journal events were reservation, start and `unexpected sound identity`. Neither the category nor Save was submitted, and no Load followed. The journal SHA-256 is `e58d62e7a56811f3493f94e7b0817c315852aaa84415e64e2bed2b190e45f376`. Both file hashes and timestamps still matched.

The private helper joined a compound relative string with a forward slash. Both compilers reproduced a one-byte difference in the first expected URL even though Windows path components compared equal. Rebuilt using separate native joins and checked all 1,202 expected strings offline in order against the protected file on both pins. The exact comparison stayed in place. The [checkout regression](../tests/lab/steam.rs) covers that distinction. The original checkout harness had already used separate joins. No SDK correction was warranted.

**New window and second stop.** Under fresh operator approval, `pwsh -NoProfile -File target/i36b-supervise.ps1 start` required the exact first failed receipt and reused the verified pre-edit file. It could not make another copy. All four category projections and 1,202 entries passed again. Independent review required a pinned supervisor, predecessor successes, enough remaining time, full typed inventory fingerprints and a distinction between persisted XML and current dirty state. The guarded helper met those requirements. It recorded one marker submission, one marker acknowledgement, a verified dirty title with the identical destination and only the expected empty root appended at index 13. The persisted working file still matched the clean baseline. No autosave change was allowed during that interval.

The journal records **one** `Client::save_sound_list()` submission at 4,878,635 µs and acknowledgement at 4,879,272 µs from test start. These offsets include local journal work. At 23:04:10.594 the title was clean and the process had 693 handles (684 before the window). The next file ID check **failed**. Exit 101, no operator Load, retry or cleanup. Journal SHA-256 `fdd7c08407b2676469177d110cb35c8461117ae2c0819adb0cd2f5d40b6cf747`. The two intended commands were acknowledged. The post-Save SDK inventory inside this trial never ran.

The subsequent disk-only investigation found exactly two unlinked private files. The pre-edit copy retained its original ID, 254,800 bytes, timestamp and digest. The destination had a distinct new NTFS file ID and 254,850 bytes with timestamp 23:04:10.137. The [read-only XML comparator](../scripts/m8-saved-list.ps1) accepted the sole new empty root. A stricter line pattern did not match the serialization. An independent byte-line comparison (`difflib.SequenceMatcher` with `autojunk=False`) found only one 50-byte insertion at zero-based line 2422 containing the marker. All 1,204 synthetic files verified again. This is evidence of replacement at the same path on this build. It establishes neither atomicity nor crash durability. Keep the identity stop and require a separate assessment before opening any replacement.

### Load verification

A separate Load-only grant covered the same process and operator. The independently reviewed comparator required the exact failed Save journal, original pre-edit identity and separately pinned replacement ID, hash and timestamp. It required a successful receipt before each subsequent cue. It could not submit a category or Save command through the selected test. The grant covered two conditional File → Load sound list actions. Only the pre-edit copy was cued and loaded.

The two private reference fingerprints came from the corrected Save trial, before the edit and after the marker but **before** Save. Each SHA-256 covered all 1,202 ordered sound indexes, paths, titles, artist, tag, duration, added-on, color, last-played and play-count fields, root and child ordering, names, indexes, types, hidden flags, opaque icons and ordered member indexes. Membership was also compared directly to full sound models. Private values and digests remain outside Git.

The two initiated stages used `pwsh -NoProfile -File target/i36c-supervise.ps1 <stage>` with the same exact selector, normal SDK deadlines, a 45-second watchdog and a 20-second post-check limit. Only the initial stage reached its post-check. `start` passed at 23:08:12–16 with handles 691 → 694. It confirmed the marked inventory in the active session against the pre-Save fingerprint.

**Stop after the first Load.** The operator reported loading the pre-edit copy once without a prompt. At 23:09:43 the `preimage` stage exited 101 in the initial session guard. Its journal contained only the reservation. No connection was opened. The guard reported a composite failure without a count. At 23:09:49 a separate passive observation confirmed the same process, the exact clean pre-edit title and **983 handles**, over the unchanged 845 ceiling. Do not attribute a count or a single cause to the failed guard. The operator was told to stop. The pre-edit live contents are unverified. **No second Load.** A later disk-only check confirmed both pinned files, the expected XML delta and all 1,204 media files. The earlier backup was never opened or targeted.

The marked comparison and the disk change are verified. Reopening the saved list and verifying the unmarked inventory remain pending. No grant remains. Keep both distinct resource stops and the file replacement. No claim of SDK or application leakage, atomic Save, a reloadable file or an established recovery time follows. Defer further operator windows. A new lower sample alone cannot release either stop.

| Private evidence at 77323ea | SHA-256 |
| --- | --- |
| First supervisor | `25d72542b986cdd39d79ff007528c2cd11d70fca0ff38a20de689458893fb42d` |
| Corrected supervisor | `de08d0154d1829532cfde1de0c556c7cbbefdcccece726cbb44b6d0ae1d7fe17` |
| Corrected Rust test source | `4edbbfbd0990afe3ef809d9f69d2cf604850c846a42121a8eb22765a28ef5e05` |
| Load-only supervisor | `4be374e308f080474e95bd029af0e047bbc433788b62383d8bb43748f1e1d46c` |
| Load-only Rust test source | `9d39b9469e15845a1aed2ab7f6d5b03d22994c0c035c6934bc703c45a31a79f1` |
| Original XML comparator used in the window | `1ae224f891e0baf670a0b3acfb1544725749f59260e06604b53635cc5a8af5dd` |
| Stopped Load stderr | `f57bce3ba148aa5dc348a87c13090e01a04b36e8fff3731c6c723e359b399497` |

The comparator now checks the XML root and saved flag ordinally as well as the URL. Test the committed version offline. The private helpers and their spent one-shot records are not general reproduction commands. For any future approved window, bind both the revision and the helper hashes again.

### Hosted resource checkpoint

[CI attempt 1](https://github.com/beaterlabs/soundpad-sdk/actions/runs/49173277245) on 77323ea tested merge `762a85fb4d7ce85db9936aeb9bee8bce6a78462e` with the reviewed tree. All 66 paths, blob IDs and line counts matched the accepted-main comparison. Policy passed. Windows passed 269 library and 55 lifecycle tests per pin. Ubuntu and native macOS 15 each passed 205 and 40. Each platform passed 14 integration and three doc tests per pin. Both macOS host triples were `aarch64-apple-darwin`. Preserve the earlier capacity failures. Native CI remains required for each final revision.

### Save and audio preparation gates

The prepared Windows x64 input over 77323ea was tree `14bc0366240fce5ac4d9482214fefc65db0bd6af`. The [first gate commands](M8_COMPATIBILITY.md#synthetic-and-engineering-checks) used the same separate target directories, Rust 1.100.1 and 1.88.0, both warning flags and `--offline` for builds, tests and docs. Each passed metadata, check, Rustdoc, all-target compilation, 269 library tests, 16 integration tests, three doctests and all 16 filters via `pwsh -NoProfile -File scripts/m8-windows-filters.ps1 -Toolchain $rust`. Pinned fmt, Clippy, both [Apple Silicon cross-checks](M8_COMPATIBILITY.md#synthetic-and-packaging-evidence), Actionlint, cargo-deny and the baseline, filter and [saved-list self-tests](TESTING.md#i-36-read-only-comparisons) passed. Package commands with `--allow-dirty` verified an 87-entry archive including 80 matching Rust sources. Extracted metadata reported library and benchmark only. The checkout integration target exclusion warning is expected.

`python -I scripts/m8-fixtures.py --verify-observer <basename>` passed for both pinned corpora. The earlier classifier identified A with a B component at one tenth amplitude as A. The new classifier rejects a second fundamental at 0.1% of window energy or above. It rejected every ordered A/B/C mixture at amplitude ratios 1:10 and 1:25. No physical route, device or recording was used. The [group plan](M8_MUTATIONS.md#isolated-audio-qualification) still requires independent isolation and observer calibration.

Independent review of the private helpers required clear evidence of pending edits, full ordered fingerprints, script and executable pins, bounded successful predecessors and post-checks. Further review covered the separator correction, Load-only comparator, ordinal XML checks, mixed-signal controls, coverage counts, actual versus authorized Loads and the distinguishing I-44 history control. With those corrections, tree `c26d98ef2e85d471211a923a061e0e1b211f6069` also passed the final XML comparison of the saved scratch file against the pre-edit copy. No production SDK, dependencies or workflow changed.

On the corrected input, repeated `cargo "+$rust" check --locked --offline --all-targets --all-features`, `cargo "+$rust" test --locked --offline --all-targets --all-features`, pinned fmt and Clippy, both Apple target checks and pinned Apple Clippy. Both pins again passed 269 library and 16 integration tests. `pwsh -NoProfile -File scripts/m7-history.ps1 -Toolchain $rust` passed 100 L48 runs, 20 lifecycle suites and ten isolated t17 repetitions on each compiler. Only this external evidence section followed. Keep all previous unexplained Windows failures open.

### Hosted Save checkpoint

[CI attempt 1](https://github.com/beaterlabs/soundpad-sdk/actions/runs/49177496008) at `ec1da12733e89f1ce66b000dae5f4b25787639c1` verified merge `67887fcc72fb5097f199ac18a902df92b631d0ab`, tree `61ac901d1c493ea09a1688e4b86dded97b52d56f`. All 67 paths, blobs and line counts matched accepted main plus the reviewed changes. Policy passed. Each pin passed 269 library and 55 lifecycle checks on Windows, 205 and 40 on both Ubuntu and native Apple Silicon, and 16 integration and three doc tests per platform.

### Passive follow-up after Load

Windows 11 x64, 2026-12-13 UTC, Steam paid 4.0.35. No new Soundpad command, dialog, Load or restart. One bounded, process-only observation used the same process as [Load verification](#load-verification). The [sampler](../scripts/m8-handle-window.ps1) and [endpoint tool](../scripts/m8-endpoints.cpp) were reviewed local additions over ec1da12. The hashes below identify their actual input bytes.

| Observation | Soundpad handles | What the comparison establishes |
| --- | --- | --- |
| Earlier [manual Save As](#p08-resource-attribution), different session | 697 → 700 at the prior inventory, then 1,016 after the stop, later 975 → 970 | The high count persisted after the manual action. The measurement gap includes other work. |
| [SDK Save](#saved-list-trial), later session | 684 before the window, 693 at the clean title, 691 → 694 in the separate marked comparison | The marker persisted on disk. No comparable increase was observed in these samples. Replacement of the file still stopped that run. |
| Operator Load of the unmarked copy | 983 at 23:09:49, 943 at 23:22:50 | The failed post-Load guard made no SDK connection. Neither number is a reading at the guard itself. |
| 23:27:52.907–23:28:23.096, seven samples five seconds apart | 939 every time, 94 above the ceiling | Each sample also reported 347 GDI objects, 254 USER objects, six threads and 75,722,752 private bytes. No trend within this window. |

The two manual file operations were followed by elevated **Soundpad process** counts. A lower plateau is compatible with some resources being released. The results cannot distinguish dialog or shell work, caching, other application activity or a leak. There is no before/after GUI-object series around the actions. USER and GDI counts are separate measures. Do not sum or subtract them to infer kernel handle types. The SDK child returned to its own baseline in the [isolated control](#p08-resource-attribution). Neither that finite result nor these observations establish a new SDK defect. No production lifetime change is justified.

The one-shot private wrapper reserved an exclusive marker and checked the sampler SHA-256 before execution. It used PowerShell 7 with `-NoProfile`, `& ./scripts/m8-handle-window.ps1 -StartTicks $ticks -ImageHash $id[0] -PathHash $id[1] | Export-Csv -NoTypeInformation -NoClobber -LiteralPath "$prefix.csv"`. The start time, path and binary digests were independently pinned. The observer required one matching instance, stable PID and positive counters. It checked 40 seconds internally with a 50-second outer timeout on its own child. It classified the breach without permitting a live operation. Process enumeration, handle lookup and the separate counter calls are not atomic. A changed identity, incomplete window or zero sample invalidates the comparison. The original 845 limit and both stops stand.

**Deferred diagnostic.** Do not retry the prior procedure. Only with a fresh grant, reviewed identity checks and a healthy baseline, preassign an idle observation and a separate operator file-dialog open/cancel control with no Save or Load. Bracket each event with the same monotonic clock and fixed sample cadence. Record the exact failing predicate and count before any connection and stop on the first breach. Compare resource classes using a privacy-reviewed type-only observer if needed. Require an informative control and a separate decision before any file operation. Preserve spent receipts, both files, the original backup and the incomplete reopen. A later low count cannot release a stop.

### Windows audio readiness

On the same PC at 23:29:50 UTC, the [metadata-only inventory](TESTING.md#windows-lab-controls) ran once with a ten-second child deadline. MSVC 19.52.37032 x64 and Windows SDK 10.0.26100.0 built the helper with warnings denied. The offline controls passed before enumeration. Two matching Core Audio passes reported two active render and two active capture endpoints. All four candidate endpoint labels had zero exact matches. The helper reports 0/3 for each default comparison when the matching endpoint is missing. This does not identify the actual defaults. Exit **2**, blocked. A separate present-device inventory (`Get-PnpDevice -Class AudioEndpoint -PresentOnly`) was consistent with no active A+B pair. No device activation, monitoring, playback, recording, settings or driver changes. These checks cannot establish driver absence, inactive endpoint inventory or future compatibility.

| Local evidence over ec1da12 | SHA-256 |
| --- | --- |
| Passive sampler source | `d4806c94587fb51f28d84db30543e37d7ad697449a478688e51835d542c1c76b` |
| Passive CSV | `4aad9cf4d50ac875070713806ea2aba53f22688ecbadad4cabe9c3da3789fdb1` |
| Endpoint source | `eba18f22ae6c2782246232026f6e32ca7d06de5235f3e38881d99b8ccd5dac55` |
| Endpoint executable | `fd7c4760109f1ff8488472715b350dd2e8c1f2cd2baca2552f85c2756814beaa` |
| Aggregate inventory output | `86f4be6e8a5233665a396e3bd31cd1b211e3087cbeec54fe2353f53f6e1433d7` |

The operator declined the proposed setup. See the [current audio decision](M8_WINDOWS_AUDIO.md). All 20 audio forms remain unattempted. No new endpoint or document can authorize a command.

### Windows preparation gates

Windows 11 x64, PowerShell 7.7.1, Python 3.14.11. Tree `9d7857b34c5dc56ff33b4595587d477737bd78d0` over ec1da12 contained the reviewed executable inputs and initial documentation. Use `RUSTFLAGS` and `RUSTDOCFLAGS` set to `-D warnings`. Run the following Cargo commands for each of Rust 1.100.1 and 1.88.0 with separate `CARGO_TARGET_DIR=target/m7-verified-$rust`. Every command passed. Preserve the historical [Windows failures](#windows-first-failures-at-5e16d73) and [filter failure](#windows-filter-failure-and-capture-correction).

| Command with each pin | Result per compiler |
| --- | --- |
| `cargo "+$rust" metadata --locked --no-deps --format-version 1`, `cargo "+$rust" check --locked --offline --all-targets --all-features`, `cargo "+$rust" doc --locked --offline --no-deps --all-features` | Passed |
| `cargo "+$rust" test --locked --offline --all-targets --all-features --no-run` then the same command without `--no-run` | 269 library, 17 integration passed. 18 library and three live integration programs ignored. Includes isolated SDK resource ownership and all 20 audio approvals. |
| `cargo "+$rust" test --locked --offline --doc --all-features` | Three passed |
| `pwsh -NoProfile -File scripts/m8-windows-filters.ps1 -Toolchain $rust` | All 16 filters including 55 lifecycle and 24 M8 tests |
| `pwsh -NoProfile -File scripts/m7-history.ps1 -Toolchain $rust` | 100 L48, 20 lifecycle suites and ten isolated t17 runs |

Stable-only `cargo +1.100.1 fmt --all -- --check`, `cargo +1.100.1 clippy --locked --offline --all-targets --all-features -- -D warnings`, `cargo +1.100.1 deny --locked check` and `actionlint .github/workflows/ci.yml` passed. Both compilers repeated check and doc with `--target aarch64-apple-darwin` in separate `target/m8-apple-$rust` directories using the dedicated cross toolchains. Stable Clippy passed for that target. Native hosted CI is still required.

`cargo +1.100.1 package --locked --list --allow-dirty` and `cargo +1.100.1 package --locked --allow-dirty --offline` passed. Checked archive membership against tracked Rust sources plus seven package files and verified all 80 source hashes. The integration exclusion warning was expected. `cargo +1.100.1 metadata --offline --locked --no-deps --format-version 1 --manifest-path target/m7-verified-1.100.1/package/soundpad-sdk-0.1.0/Cargo.toml` reported library and benchmark only.

The [Windows lab controls](TESTING.md#windows-lab-controls) passed, including the observer for both pinned corpora. `python -I scripts/m8-fixtures.py --verify-controls m8-clips-gwh2_2ve` also passed. `pwsh -NoProfile -File scripts/$name.ps1 -SelfTest` passed for m8-baseline, m8-saved-list, m8-windows-filters and m8-handle-window. The separate metadata mismatch remains a live prerequisite failure.

Independent review covered both native boundaries before the observations, then all 13 changed paths. Review added stereo alternate, unsupported-rate and symmetric mixture controls. The documentation follow-up distinguishes missing labels from default-role evidence, preserves all three roles, guards against automatic relaunch, restores in-app preferences before exit and halts on failed helper commands. No production SDK, dependencies, lockfile or workflow changes in this follow-up.

## Remaining work

Carry forward the [earlier probe findings](M8_COMPATIBILITY.md#probe-evidence-and-limits). P02 busy, denied and transition windows, P03 request encoding, P04 icons, P05/P06 search and other grammar variants, P07 active states, P08 retention and attribution, P09 live recovery, P10 stale selectors and origins, P11 audio and modal effects, P12 standalone editions, P13 older-build context and P14 registration provenance are incomplete. Production registry sources remain disabled. Final-revision testing including native macOS, Unix nightly fuzzing, sustained resource and comparative performance obligations remain open.

All three historical P09 grants and both P02 exit and restart windows are spent. No further stop or restart is authorized. Preserve the current session and fixtures. Any distinct restart experiment needs independent synthetic checks, a separately reviewed procedure and explicit approval for one operator exit and restart. Do not retry the failed procedure or infer recovery from a complete response.
