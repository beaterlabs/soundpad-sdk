# First Windows failure in the M8 campaign PR

The Windows job ran Rust 1.100.1 on GitHub's synthetic merge `5fc48d4728aa9be007f2f271a4695848188bd269` with tree `053710d90874800e0bc5091ba4d32bcbf3f77df4`. The two parents were accepted main `a4ca8056328bd850dac25a0a79a1d36fa823dcd4` and feature revision `583cd62021941884c7b260ae174c12e910981f40`. The Windows feature job checked out that feature revision with the identical tree and passed this test on both pinned compilers. [Failed PR job](https://github.com/beaterlabs/soundpad-rs/actions/runs/47824164644/job/146646036028), [Passing feature job](https://github.com/beaterlabs/soundpad-rs/actions/runs/47824195846/job/146646149659)

## Original observations

| Original CI UTC | Sanitized observation |
| --- | --- |
| 2026-12-07 12:52:10.6339813 | `m7_prolonged_native_cleanup_both_sides_of_deadline` failed |
| 2026-12-07 12:52:17.0059648 | Isolated child exited 101 with `Trace { started: true, completed: false, events: [(60, 0), (900, 841813590052)] }` |
| 2026-12-07 12:52:17.0066500 | Library run reported 246 passed, one failed and five ignored. |
| 2026-12-07 12:52:17.0204317 | The test step exited 101 before the PR Windows MSRV step. |

Event 60 with value zero denotes the early branch. The packed panic location in event 900 decodes to source line 196, column 36. That line waits for the cancel-before-drain hook after asserting that the fake peer saw the `IsAlive()` request. The trace does not include the receiver error variant or observed native submission order. [Original fixture source](https://github.com/beaterlabs/soundpad-rs/blob/583cd62021941884c7b260ae174c12e910981f40/src/transport/windows/tests/m7_prolonged.rs#L190-L201)

The fake peer's receipt is possible before Windows reports a pending client read. If shutdown wins that interval, the engine can legitimately return a read cancellation with possible command delivery without entering the pending-read drain hook. The existing T28 control checks cancellation before submission. The new focused fixture case additionally enforces peer receipt before that cancellation and checks both native notifications remain absent. This establishes a test-fixture ordering defect consistent with the hosted trace. The original trace alone cannot identify the exact interleaving, and it does not establish an SDK cleanup or deadline defect. [Original read path](https://github.com/beaterlabs/soundpad-rs/blob/583cd62021941884c7b260ae174c12e910981f40/src/transport/windows/engine.rs#L1715-L1849)

The correction makes the two M7 fixtures await the native owner's buffered `ReadStep::Pending` notification before initiating shutdown or dropping the runtime. It retains the separate wire receipt check and the existing before/after-deadline, worker, settlement, and handle-count assertions.

## Retention

| GitHub job | API log bytes | SHA-256 of raw response |
| --- | ---: | --- |
| 146646036028 | 68625 | `df54b4c3527d022311f555d0f83863209f14a314f1e5bd892eda43b3dc390c10` |
| 146646149659 | 116489 | `61343faf36a77eeb32b30522e48a9f5fdce2b0208b023c28c6f77fdc8fe1c9e4` |

The full API responses are retained in the user-local scratch archive named `soundpad-m8-native-failure-146646036028`. The repository retains the sanitized facts and digest references.
