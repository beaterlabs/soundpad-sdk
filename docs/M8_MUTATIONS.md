# M8 mutation cases

The [dedicated Steam grant](M8_LAB.md#current-authorization) covers synthetic additions, list-only removals, creating test categories and disposable UI changes. Each ID names one form. Record each argument variant separately. All other profiles and operations remain withheld. [Live outcomes](M8_LIVE.md) distinguish effects, rejections and unverified observations. Never treat a row or an acknowledgement as authority or proof of an effect. See the [controlled lab procedure](M8_LAB.md) and the [wire and version matrix](API_COVERAGE.md).

## Prerequisites, risk and reversibility

The [P03 I-46 pair](M8_LIVE.md#wrong-file-insertion) failed on file identity after acknowledgement. Retain the 1,202-entry `latin-alternate` state and both files. The earlier 1,201-entry preconditions no longer hold. No retry, encoding substitution, undo or cleanup is part of this case. The live harness uses the default client. Non-ASCII I-31, I-32 and I-46 cases are blocked by default and remain qualification obligations. Never enable the exception to probe an unverified peer.

I-52 had a separate one-use authorization. [Removal of one empty test root](M8_LIVE.md#scratch-category-and-stale-index) succeeded and the stale lookup returned R-204. The grant is spent. No populated category was removed. The [I-11 punctuation case](M8_LIVE.md#search-observation) stopped without independent confirmation. Keep I-11 length and accent variants and the corresponding I-12 reset blocked on this sequence.

| Group | Required isolation and evidence | Risk and return to baseline |
| --- | --- | --- |
| UI | Disposable list, recorded focus, search, visible rows, scroll position and categories. No activation by double click. | Local UI state can be restored by the operator. Verify focus and view. |
| Edit | Dedicated scratch profile, verified synthetic paths and list identity, known selection and the specific prior action for history cases. | Persistent changes can alter history or autosave. Keep a verified synthetic baseline. Exact history restoration is unnecessary on the dedicated profile. |
| Save | Edit prerequisites, new private scratch destination, modal observer and exit plan. | Persistent file or blocked modal. Never overwrite an existing destination. Preserve the original, dispose of the copy after review. |
| Level | Isolated silent devices, no playing or recording, recorded volume and mute state. | Potentially loud output. Keep devices disconnected from people and calls. Restore both controls before reconnecting. |
| Play | Isolated output and virtual microphone sinks, recorded route and level, no physical output or communications apps, independent signal observer and stop plan. | Audio exposure and changed history. Stop by the agreed safety procedure and restore the snapshot. |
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
| I-44 | Play | Established history A then B, previous played. | Identify A independently of list order. |
| I-55 | Play | Explicit nested or current category −1, position 2. | Identify A, distinguish global B and verify route. |
| I-56 | Play | Only approved clips present, random on one isolated line. | Confirm corpus membership and route. No distribution claim. |
| I-57 | Play | Disjoint explicit and current categories, random on one isolated line. | Verify chosen set membership and line. |
| I-09 | Capture | Independently verified default synthetic source, start. | Signal and advancing I-21, I-22, timed safety stop. |
| I-10 | Capture | Authorized synthetic capture active, stop. | Verify idle state, elapsed time and output inventory. |
| I-47 | Capture | Synthetic speakers only, start speaker capture. | Confirm source, level and timing. Separately approve any conflict case. |
| I-48 | Capture | Virtual synthetic input only, start microphone capture. | Confirm input identity, level and timing. Separately approve any conflict case. |
