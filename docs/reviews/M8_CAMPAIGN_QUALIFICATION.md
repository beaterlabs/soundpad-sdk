# Steam paid campaign and I-31 investigation

## Evidence and disposition

The retained I-31 invocation recorded one connection, a generic SDK `query` marker, possible mutation delivery, and confirmed native settlement. The maintainer subsequently observed no Unicode clip in All Sounds and reported no manual changes or restoration after the failed test. That observation concerns the visible list. The retained output omits the typed error, so the failing call and command delivery remain unresolved. The three possible SDK call sites are the initial list read, `DoAddSound`, and the follow-up list read. [Original invocation](evidence/m8/m8-retry-e59c9f2/case-005-add-unicode.json), [Maintainer observation](evidence/m8/m8-i31-disposition.json)

The retained Unicode WAV and manifest digests match. The launcher-equivalent path uses an ordinary Windows drive-letter path and the SDK accepts the path shape and the fixture leaf's accent, Japanese characters and emoji in the synthetic encoding regression. The public wrapper writes a quoted path as UTF-8 with unchanged separators. The vendor Java example likewise quotes the full path. Its request uses the Java default charset and its response decoder explicitly uses UTF-8, so it does not establish which non-ASCII requests this Soundpad build accepts. The vendor documents `DoAddSound` denial on trial. No evidence attributes this Steam paid failure specifically to the file, SDK encoder, or vendor. The confirmed harness defect was diagnostic loss. [Java reference](https://www.leppsoft.com/soundpad/files/rc/SoundpadRemoteControl.java), [Vendor manual](https://www.leppsoft.com/soundpad/en/help/manual/complete/#remote-control-interface)

Future exact I-31 failures retain the SDK command, phase, error kind, lifecycle stage, numeric status codes, and delivery certainty. Overall mutation certainty remains separate from individual request certainty. A failed follow-up with a definitely unsent read can still follow an acknowledged append. The archived first-failure receipt stays immutable. The initial automated campaign excludes I-31. Further attribution requires a separately approved controlled comparison of equivalent ASCII and Unicode paths, with typed evidence and a verified disposable baseline.

## First approved scope

The launcher prepares the whole plan without contacting the Soundpad pipe. The plan binds the reviewed commit and tree, both test binaries and their pinned compilers, Steam app 629520 build 25351065 and the running process, the exact original failure digest, ordered inventory, fixture and manifest, and execution limits. The maintainer approves the resulting SHA-256 once. A different plan must receive fresh approval. The launcher still gives each child one exact case and the existing PID-bound, short-lived grant. Ordinary CI remains denied.

On each of Rust 1.100.1 and 1.88.0, the campaign runs the following cases in order:

1. I-23/campaign-baseline, checking the exact ordered three-clip library and the independent total count.
2. I-29/product-version, I-30/remote-control-version, I-41/responsive, and I-58/trial-status.
3. I-23/normal, I-24/from-two, I-25/two-through-three, I-25/singleton, and I-28/stopped.
4. I-37/campaign-volume-baseline, durably recording the prior nonzero volume while stopped and unmuted.
5. I-39/campaign-restore-mid. Recheck that volume immediately before setting it to 37, verify the result, restore the prior value and verify again. No playback or capture is triggered.
6. I-23/campaign-baseline again to verify the three-clip list.

The shared fixture guard requires the same ordered generated-media list before every fixture child. The existing disposable library uses `01-anchor.wav`, `02-middle.wav`, and `03-final.wav`. The launcher uses only that library. Keep it loaded and avoid concurrent edits or playback. The SDK has no reliable way to identify and switch an arbitrary active library, or read the current selected rows before removing entries. Automated setup and restoration cover generated-media verification and the tested volume affordance. Library additions, insertions, removal, playback and recording remain outside this first plan while their destination, independent effect, or safe restoration is unverified. Manual exact-case authorization remains available with its existing safeguards.

One deterministic evidence root per fixture prevents a fresh output directory from discarding the current run's hold. The launcher checks the previous failure digest and records the maintainer's disposition in the new approval scope. It retains the first new failure, stops on the first unexpected outcome and does not replay mutations. The campaign starts one child at a time, reserves 60 seconds plus a five-second reap budget per child, caps diagnostics at 32 KiB per child, and admits work within a 25-minute monotonic campaign budget. The `STOP` file in that root prevents another child from starting. Ctrl+C interrupts the active invocation and leaves a hold for disposition. If a mutation fails or its delivery becomes uncertain, inspect and reconcile Soundpad locally before any other live action.

## Launch

Build both exact test binaries in user-local scratch from the committed reviewed revision. Run the planner with `python -B scripts/m8_campaign.py --fixture-root <fixture> --rust-1-100-1-exe <exe> --rust-1-88-0-exe <exe>`. Present the printed scope digest and inventory for review. After the maintainer approves that exact digest, run the same command with `--approve <digest>`. Replanning verifies the process and every artifact before creating the approval record. The repository and toolchain builds also remain subject to the existing release gates.

On both pinned Windows toolchains, locked offline qualification passed 247 library tests, eight integration tests, and three doctests. All 19 Python authorization and supervisor tests passed against each synthetic-only binary pair. Clippy, rustdoc and package verification passed, with 77 package entries. Independent review verified the namespace binding, exact-case denials, durable volume preflight and restoration checks. Live execution requires approval of the exact scope.

## Windows fixture correction

The first hosted PR Windows run failed while waiting for the M7 cancel-before-drain hook. Its feature-only comparison passed the same test with the same source tree. A deterministic control shows that the peer can receive the command before the client posts the read. Cancelling during that interval legitimately bypasses the pending-read hook. The test fixture now awaits the native owner's pending-read signal before shutdown or runtime drop. The before- and after-deadline assertions and deadlines are preserved. The original trace does not establish the historical interleaving. [First-failure archive](evidence/m8/m8-windows-146646036028/first-failure.md)

The correction only changes test code and evidence. The 26-invocation scope, generated-media ownership checks, automation approval, and failure holds remain as defined above. The new checkout and rebuilt binary hashes require a fresh plan digest. I-31 remains on hold.

## Approved campaign attempt

Both corrected hosted Windows jobs passed on the approved feature revision and its same-tree synthetic merge. The live campaign then verified the ordered three-clip fixture. Eleven live cases passed on Rust 1.100.1. I-39 stopped the campaign at the first observation mismatch after a successful temporary-write acknowledgment. Native settlement and generated WAV integrity were verified. The failed check and final Soundpad volume remain unresolved. The remaining fourteen invocations were held, including the entire live Rust 1.88.0 sequence. [Approved attempt and first failure](evidence/m8/m8-campaign-7405403/README.md)

The follow-up test diagnostics record each acknowledged volume write and its matching volume and mute readback, plus the final playback and list checks when reached. These observations do not satisfy the restoration gate on their own. The existing comparison order, stop behavior, deadlines, and restoration marker are preserved. Eight Rust integration tests and 20 Python interlock tests passed on each pinned toolchain. The diagnostic change has not been exercised live.
