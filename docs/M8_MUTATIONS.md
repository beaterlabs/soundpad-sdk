# M8 mutation cases

The [dedicated Steam grant](M8_LAB.md#current-authorization) now uses standing authorization within the approved safeguards. The reviewed read-only windows have ended. Its scope covers synthetic additions, list-only removals, creating test categories and disposable UI changes. Each ID names one form. Record each argument variant separately. All other profiles and operations remain withheld. [Live outcomes](M8_LIVE.md) distinguish effects, rejections and unverified observations. Never treat a row or an acknowledgement as authority or proof of an effect. See the [controlled lab procedure](M8_LAB.md) and the [wire and version matrix](API_COVERAGE.md).

## Prerequisites, risk and reversibility

The [P03 I-46 pair](M8_LIVE.md#wrong-file-insertion) failed on file identity after acknowledgement. Retain the 1,202-entry `latin-alternate` state and both files. The earlier 1,201-entry preconditions no longer hold. No retry, encoding substitution, undo or cleanup is part of this case. The live harness uses the default client. Non-ASCII I-31, I-32 and I-46 cases are blocked by default and remain qualification obligations. Never enable the exception to probe an unverified peer.

I-52 had a separate one-use authorization. [Removal of one empty test root](M8_LIVE.md#scratch-category-and-stale-index) succeeded and the stale lookup returned R-204. The grant is spent. No populated category was removed. The [I-11 punctuation case](M8_LIVE.md#search-observation) stopped without independent confirmation. Keep I-11 length and accent variants and the corresponding I-12 reset blocked on this sequence.

| Group | Required isolation and evidence | Risk and return to baseline |
| --- | --- | --- |
| UI | Disposable list, recorded focus, search, visible rows, scroll position and categories. No activation by double click. | Local UI state can be restored by the operator. Verify focus and view. |
| Edit | Dedicated scratch profile, verified synthetic paths and list identity, known selection and the specific prior action for history cases. | Persistent changes can alter history or autosave. Keep a verified synthetic baseline. Exact history restoration is unnecessary on the dedicated profile. |
| Save | Edit prerequisites, independently verified private scratch destination, modal observer and exit plan. | Persistent file or blocked modal. Never overwrite an existing destination under the current grant. Preserve all copies until separate cleanup approval. |
| Level | Isolated silent devices, no playing or recording, recorded volume and mute state. | Potentially loud output. Keep devices disconnected from people and calls. Restore both controls before reconnecting. |
| Play | Isolated output and virtual microphone sinks, recorded route and level, no physical output or communications apps, independent signal observer and stop plan. | Audio exposure and changed history. Stop by the agreed safety procedure and verify return to the approved idle state and controls. |
| Capture | Play isolation plus synthetic input only, no physical microphone or other audio, private output directory, hard duration limit and operator stop. | Recording and retained files. Verify capture stops, inventory output and restore the isolated environment. |

Use a separate case record for the profile, exact build, RC, revision, ID, argument variant, preconditions, approved limits, wire disposition, elapsed time, observable effect, evidence class, restoration and outcome. Local capability rejection and an actual server rejection are different observations. Preserve SDK enforcement on trial for I-31, I-32, I-33 and I-46. Do not circumvent it to obtain a server result.

## Case register

The [offline guard](../tests/lab/authorization.rs) rehearses all 117 form/profile combinations against the independent matrix. It requires an effect observer, sync isolation and successful restoration rehearsal for every case. Save adds destination verification and a safe modal exit. Capture adds an enforced time bound. These conditions are synthetic inputs. No test verifies actual operator authority, devices or rollback. The [live list runner](../tests/lab/steam.rs) separately enforces the limited Steam operations. The historical snapshot rehearsal is not a prerequisite for this operator-approved disposable profile. Preserve a separate private record for each variant, including rejected or interrupted ones.

Use the first three clips in manifest order as A, B and C. The nested category contains C then A. Never infer indexes from display order. Resolve selectors immediately before use and stop on drift. Each cell describing several variants represents separate attempts subject to fresh preflight.

| Case | Group | Starting condition and action | Independent check |
| --- | --- | --- | --- |
| I-11 | UI | Small list, search for an exact Unicode fragment. Separate P05 punctuation and P06 length variants. | Highlight set, scalar sequence, boundary or local rejection. |
| I-12 | UI | Search visible, reset. | Search panel closes and highlights disappear. |
| I-13 | UI | First duplicate hit, previous hit. | Wrap to last match using path identity. |
| I-14 | UI | Last duplicate hit, next hit. | Wrap to first match. |
| I-15 | UI | Nested view, select visible row 2. | Distinguish A from global B, verify actual row origin. |
| I-16 | UI | Interior of large list, scroll by −2 or +2. | Compare visible anchors and signed displacement. |
| I-17 | UI | Interior, scroll to first row or separately out of range. | Observe top anchor, bounds and errors. |
| I-49 | UI | Parent selected, select nested child. | Verify focus and C,A order. |
| I-50 | UI | Middle sibling selected, previous. | Focus moves to known preceding category. |
| I-51 | UI | Middle sibling selected, next. | Focus moves to known following category. |
| I-31 | Edit | Empty copy, append A using its exact Unicode path. | Count one, last path, tags and original hash. Check trial restriction. |
| I-32 | Edit | A,C present, insert B before C. | Global order A,B,C and exact duplicate paths. Check trial restriction. |
| I-33 | Edit | Only B selected in a scratch copy, list-only removal. | A,C remain and all files retain their hashes. Disk deletion and its confirmation require separate review and permission. |
| I-34 | Edit | Sole previous edit was adding B, undo. | Compare complete pre-add order and counts. |
| I-35 | Edit | Just undid adding B, redo. | B returns once at the original position. |
| I-45 | Edit | Add unique synthetic name under root sentinel −1 or known parent. | Verify parent, name, index, P05 grammar and separately bounded P06 ramp. |
| I-46 | Edit | Populated child, insert B at a verified position. | Compare category order and global list independently. Check trial restriction. |
| I-52 | Edit | Disposable scratch category only, remove it. | Check descendants, global entries, files and stale read-only lookup. |
| I-36 | Save | Separately use an owned saved copy and a never-saved list. | Observe prompt, completion, file identity and reopened copy. A held prompt and timeout need their own approval. |
| I-39 | Level | Stopped, set 0, 37 or 100 separately. | Compare UI, I-37 and I-38 at each value. |
| I-40 | Level | Known nonzero volume, toggle mute in each direction separately. | Check UI, mute and retained level, distinguish zero. |
| I-01 | Play | Verified default lines, play global 2. | Identify B signal on each expected line. |
| I-02 | Play | Play B on speakers only or microphone only. | Signal on selected sink, silence on the other. |
| I-03 | Play | B active, previous. | Verify A and inherited route. |
| I-04 | Play | B active, next. | Verify C and inherited route. |
| I-05 | Play | A active, stop. | Both sinks silent and stopped state. |
| I-06 | Play | Active then paused in distinct attempts, toggle. | Observe signal, position and state in each direction. |
| I-07 | Play | Paused in mid-clip, jump −100 or +100 ms. | Compare measured position delta and pause status. |
| I-08 | Play | Known clip, seek to zero or positive offset. | Position and signal offset. Retain local negative rejection. |
| I-42 | Play | Select C, play selection. | Identify C on expected lines. |
| I-43 | Play | A current, replay. | Confirm A restarts and elapsed time resets. |
| I-44 | Play | Established history A then B, previous played. | Verify A. Also run C then B with the same A,B,C list and require C, distinct from the previous list entry A. |
| I-55 | Play | Explicit nested or current category −1, position 2. | Identify A, distinguish global B and verify route. |
| I-56 | Play | Only approved clips present, random on one isolated line. | Confirm corpus membership and route. No distribution claim. |
| I-57 | Play | Disjoint explicit and current categories, random on one isolated line. | Verify chosen set membership and line. |
| I-09 | Capture | Independently verified default synthetic source, start. | Signal and advancing I-21, I-22, timed safety stop. |
| I-10 | Capture | Authorized synthetic capture active, stop. | Verify idle state, elapsed time and output inventory. |
| I-47 | Capture | Synthetic speakers only, start speaker capture. | Confirm source, level and timing. Separately approve any conflict case. |
| I-48 | Capture | Virtual synthetic input only, start microphone capture. | Confirm input identity, level and timing. Separately approve any conflict case. |

## Remaining Steam qualification

Steam has 20 unattempted forms. The [I-36 trial](M8_LIVE.md#saved-list-trial) covered an associated copy only. Keep both the [resource stop](M8_LIVE.md#scratch-copy-and-handle-stop) and the separate file identity stop. The one-time Save As and SDK Save grants are spent. The [fresh-session result](M8_LIVE.md#fresh-steam-baseline-and-handle-classes) covers a separate read-only comparison. The file-dialog prerequisite and separate file decision remain.

### Common preflight and stop rules

1. Bind each group to the applicable standing grant or a separately approved change of scope. List the exact revision, profile, cases, argument variants, setup actions, limits, recovery actions and expiry. Keep one receipt per variant. Approval of a group never authorizes a different command, extra run or automatic replay.
2. Before a new live window, reconcile the earlier stop and check a fresh independent session baseline, single responsive enabled window, image and edition. Verify a known handle count in 1–845 before connecting and between cases. Do not start a case if unavailable, above the ceiling, or still under a prior stop. Recheck identity, idle state, inventory, intended selection, private paths, hashes and observer before each setup. Require no unrelated writer, sync, prompt or pending action.
3. Use only independently verified synthetic content in an authorized scratch scenario. Preserve the retained 1,202-entry layout. For the A/B/C scenarios use [manifest](M8_COMPATIBILITY.md#offline-audio-preparation) order with distinct paths and signals. Do not assume the current list has that order. A byte-identical ASCII control can stand in for A only in a separately identified control case. Preserve Unicode failures. Resolve fresh global indexes, local positions and selection separately.
4. Record monotonic times for submission, reply, first observed effect and cessation. Compare independent UI, file or signal evidence to the specified getters. Bound observations by the approved case deadline without extending SDK deadlines. Halt the group on the first drift, missing evidence, timeout, ambiguous delivery, discrepancy or failed restoration. Preserve both primary and cleanup errors. Only separately agreed safety stops may proceed. Never issue a second command to find out whether the first ran.

### Approval groups and order

| Group | Individual cases and preparation | Independent completion and restoration |
| --- | --- | --- |
| Save, one form | **I-36** only. Distinguish a newly provisioned unsaved scratch list from an already associated disposable copy. Verify private destination and ownership independently of the title. Require explicit permission before updating even a disposable existing file. Exclude the earlier backup. | An operator observes any prompt. Stop on an unexpected destination or overwrite request. Verify the intended change with known before/after content and file identity. A separate approved reopen must match the complete inventory. No reopening, held modal, timeout or overwrite is covered by the earlier Save As. |
| Level, two forms | **I-39** separately at 0, 37 and 100. **I-40** in both directions at a known nonzero level. Require stopped playback, no recording, silent isolated devices and independently observed starting volume and mute. | Compare I-37 and I-38 with the UI for each case. Distinguish explicit mute from zero. Verify both controls restored while still isolated. A stale reading or unknown effect blocks the next case. |
| Playback, fourteen forms | From stopped, **I-01, I-02, I-42, I-55** with known selectors and lines. **I-56, I-57** with known candidate sets. Establish current and prior history explicitly before **I-43, I-44**. With authorized playback active, **I-03, I-04, I-05** and the playing direction of **I-06**. From paused, the other **I-06** direction and **I-07, I-08**. Set up each start independently. | Use the per-row signals above. Sample both isolated sinks for expected presence and unintended output. Compare I-19 position, I-20 duration and I-28 status with the observed timeline, including pause, seek and completion. Require silence and stopped status after each window. Keep output isolated until controls are restored. |
| Capture, four forms | **I-09, I-47, I-48** start separately from idle. Identify the synthetic input and independent private output directory. Pair the approved **I-10** stop with a known active synthetic recording. Require an independent hard cutoff and operator fallback before any start. | Compare I-21 and I-22 against synthetic signal and elapsed time. Verify stopped state, output inventory and bounded duration independently. No physical microphone, unrelated inputs, rerun, file overwrite or deletion. Keep outputs private. |

The [offline tests](../tests/lab/authorization.rs) bind approval to observed starting state and a nonzero destination digest for the saved-copy case. They rehearse 22 starts across 21 IDs including both I-06 directions, reject swapped approvals, unsafe or missing samples and retained stops, and never dispatch to Soundpad. The paused I-08 and stopped I-43 scenarios are lab choices. No never-saved modal runner is enabled. For all 20 audio forms require a separate binding to four distinct nonzero endpoint ID digests in role order, the approved topology record and the calibration record. Compare independently obtained digests before entry. Include the driver and build, default roles, active devices, formats, permitted routes and monitor settings in the topology. Bind observer, thresholds, timing and safety controls in calibration. Neither label matching nor the offline guard supplies these records.

Use `python -I scripts/m8-fixtures.py --verify-observer <basename>` to check the independent offline signal classifier. The three eight-second signals have 440, 660 and 880 Hz fundamentals. On exact 16 kHz mono PCM, require at least 95% of window energy at the expected frequency over 100 ms. Only a zero window counts as digital silence. The synthetic controls cover gain and phase changes, the 904 Hz alternate, an equal mixture, a constant, a single nonzero sample, truncation and separate line assignments. The classifier rejects a second reference fundamental at or above 0.1% of window energy. It cannot exclude all quieter interference or identify an exact seek offset. Independently qualify the actual observer, route, silence threshold and time base before any audio approval.

The same frequency and rejection rules apply to standalone 100 ms stereo test windows at 48 kHz. Require independently verified signed little-endian PCM16, interleaved L/R, exactly 19,200 bytes. Test each channel before any mixing. Controls reject missing or different tones, inverted pairs, rail samples, wrong lengths and symmetric or one-sided 1:25 mixtures. Agreement and positive correlation do not prove gain balance, calibrated phase or routing. These tests repeat each original sample three times to preserve duration. No actual resampler, file decoder for recordings or live observer is qualified.

## Isolated audio qualification

**Plan only.** These twenty forms are separate from I-36. No routing, volume, mute, playback or recording authorization follows from a saved-list grant. Keep the retained profile and the operator's backup out of the audio cases. Never test random playback on the retained library. [Audio qualification is deferred on this PC](M8_WINDOWS_AUDIO.md). Keep the following gates for any independently provisioned, separately authorized environment.

### Entry and evidence

- Use a dedicated operator-provisioned Windows lab. Identify build, distribution, session, SDK revision and idle state again. Obtain separate approval for any setup, including virtual routing, test-list changes, calibration and restoration. Never install drivers or alter system defaults in the SDK. If an independent observer cannot demonstrate isolation, defer the entire group.
- Disconnect physical playback and physical capture from the test graph. Exclude calls, streaming, monitoring, loopback to people, unrelated applications, input passthrough, hotkeys and automatic actions. Use two independently metered silent virtual sinks for speaker and microphone injection. Feed synthetic input from a third isolated source. Prove that default, muted, explicit and inherited routes have no physical fallback, including on a device failure. Freeze the topology and stop on any change.
- Before recording or playing anything, obtain one itemized grant per group covering setup, controls, observation of both sinks, any calibration, exact start states, limits and named emergency stops. Bind a new receipt per variant including prerequisite starts. Each receipt is spent on first entry and expires with the group. No prior SDK acknowledgement or operator action permits an extra attempt.
- Prepare a separate A/B/C-only list in manifest order using approved ASCII aliases for the pinned signals. Verify hashes, titles, frames and real global positions independently. Distinguish the two duplicate filenames by full path. For category tests use verified local order C,A and a separate B-only selection. Recompute global entries and both candidate sets after any setup. Category insertion can append globally. A single random outcome demonstrates membership only.
- Calibrate each observer against known active, quiet, swapped and mixed windows. Preserve sample rate, gain, clock skew, latency, independent silence and leakage bounds before testing. The offline 100 ms tone check is a fixture control. A pure periodic tone cannot prove absolute seek position. Require an independently readable timeline or separately verified time-coded source for seek claims. A missing channel, clipped or ambiguous window blocks the case.
- Check [common stop rules](#common-preflight-and-stop-rules) including 1–845 Soundpad handles before each stage. Log monotonic send, reply and effect times, both line observations, getter values, restoration and cleanup independently. Retain redacted evidence and any private outputs. Use a separate hard stop outside the SDK. If intervention is necessary preserve the original failure and halt the group. Never toggle again to learn whether a command ran.

### Group order and proposed bounds

Each group needs a fresh preflight. A 15-minute upper limit per group also bounds setup and observation. Use the normal five-second SDK command deadline. Stop at the first discrepancy or expired grant. Bound each playback setup and case to 20 seconds total, each capture to five seconds with an independent cutoff, and level-only observation to ten seconds per variant. The operator must be able to maintain isolation indefinitely after a failed restoration.

| Group | IDs | Actions and independent pass criteria |
| --- | --- | --- |
| Levels | I-39, I-40 | Stopped and silent. Record the starting UI volume and mute indicator separately. Test 0, 37 and 100 individually. At 37 observe both explicit mute directions with known prior state. Compare I-37 and I-38 with UI after each effect. Verify restoration of both controls before continuing. |
| Playback selectors | I-01, I-02, I-42, I-55, I-56, I-57 | Compare default B, B speakers only, B microphone only, selected C, explicit and current category position 2 and isolated random cases. Verify the intended signal and absence on every unintended line. Include disjoint explicit and current category sets. |
| Playback state and history | I-03, I-04, I-05, I-06, I-07, I-08, I-43, I-44 | Separate active B starts for previous A and next C, active A for stop, distinct playing and paused starts for toggles. Test −100 and +100 ms from paused middle and seek to zero and 2,000 ms. Establish A for replay. Preserve A then B for history and add an independent C then B history control to distinguish I-44 from I-03. Compare I-19, I-20, I-26–28, observed timeline, inherited lines and final silence. |
| Capture | I-09, I-47, I-48, I-10 | Start default, speaker and microphone cases independently with distinguishable isolated sources. Pair each with an explicitly approved stop while known active. Verify I-21, I-22, duration, source identity, independent cutoff, final silence and new private output only. Withhold conflicts, overwrite, export and deletion. |

The two playback rows form one 14-form group. If the time budget cannot cover every start, stop at the boundary and retain the remaining cases as pending. Keep devices isolated until all observers confirm idle, no live recording, unchanged routes and restored controls. Authorization to reconnect devices or remove outputs is separate.
