# M5.4 lifecycle epoch ordering review

Local corrective branch `fix/m54-lifecycle-epoch-ordering` starts at `138065cfa9000b92b03677072aa3dab2dac20076`. The M5 merge `1ebb84f949c0520b44480a080c55da7a411ae5d8` incorporated PR head `a6f0b9e740f02f37ea9f23c8894bd49bf2369d37`, matched the approved tree `0eaaac799c37d0102549ce9ee2ce4ece2fea2cdd` and passed all four merge jobs. The documentation-only main follow-up failed the Windows job. This correction awaits maintainer review and hosted qualification. [M5 merge qualification](https://github.com/beaterlabs/soundpad-rs/actions/runs/47632902504) · [M5 acceptance evidence](../../PLANS.md#m5-staged-engineering-acceptance-record)

## Hosted history

| Checkpoint | Observed Windows failure |
| --- | --- |
| [M4 hosted run 47579469767](https://github.com/beaterlabs/soundpad-rs/actions/runs/47579469767) | Rust 1.88.0 reported L48 still running after 60 seconds. The job was canceled at its timeout. Subsequent per-stage watchdogs identified which wait can stall. |
| [M5.2 job 146019111132](https://github.com/beaterlabs/soundpad-rs/actions/runs/47629686523/job/146019111132) | Rust 1.88.0 lifecycle filter had 47 passed, one failed and one ignored. At `matrix.rs:1807`, L48 timed out at `lazy reconnect should reach the held connect step: Elapsed(())` before the worker abort. [Windows-only retry 146020363055](https://github.com/beaterlabs/soundpad-rs/actions/runs/47629686523/job/146020363055) passed on identical source and gates. |
| [Final main job 146030761896](https://github.com/beaterlabs/soundpad-rs/actions/runs/47633354565/job/146030761896) | Rust 1.100.1 lifecycle filter again had 47 passed, one failed and one ignored with the same reconnect-barrier timeout before the abort. Windows skipped the remaining gates. Ubuntu, macOS and dependency policy passed. No hosted retry was made. |

The hosted failures show the reconnect barrier was never observed. They do not capture the trigger's admission epoch or its typed terminal outcome. Their cause therefore remains unconfirmed.

## Confirmed local ordering defect

In the baseline, the worker sent the invalidating exchange error before advancing `accepting_epoch`. Once the caller could read that error, another thread could successfully reserve and enqueue in the old epoch. The worker would then advance the epoch and drain that new request along with the previous backlog. L48 issues its trigger immediately after seeing the invalidating error, so this interleaving can produce the observed barrier symptom. A late parsed response could also publish before the epoch advanced, since `commit_response` delivered first and left invalidation to its caller.

L57 runs the actual public futures and scripted transport with a caller waker that pauses terminal delivery after the oneshot stores its value. An independent caller observes the error and polls a fresh query while the worker is still at that boundary. An exchange barrier ensures the waker is registered before completion. A separate retirement barrier holds settlement while the test checks the stale work and connector count. The baseline was tested with the new regression and unchanged production source. No timing sleep or probabilistic scheduler race is required.

| Observation | Original ordering on both toolchains | Corrected ordering on both toolchains |
| --- | --- | --- |
| Error seen by the mutation caller | `ServerClosed / Read / MayHaveExecuted` for `SetVolume`, native status fixture 109 | Same |
| State at the caller wake | Accepting epoch 1, queued RC-29 and fresh RC-37 both `Enqueued` in epoch 1. One existing reservation for nine bytes, two buffered requests totaling 23 bytes. The active record was already cleared. | Accepting epoch 2. RC-29 remains in epoch 1 and fresh RC-37 is `Enqueued` in epoch 2. The reservation and byte accounting are retained. The active record remains registered at publication. |
| State with retirement held | The fresh query returns `ServerClosed / Queue / NotSent`. Both stale entries are gone and queue occupancy is zero. | The old queued request and old reservation return `ServerClosed / Queue / NotSent`. The fresh query remains pending with one 11-byte queued entry in epoch 2. |
| Transport at the held retirement | One connector call and one scripted submission, `SetVolume(37)`. One retirement started and zero completed. | Same counts while held. Releasing settlement allows one replacement connector call and a successful `GetVolume()`. Exact wire trace contains only the original mutation and the explicit fresh query. |
| Regression result | Expected failure, Cargo exit 101 with the fresh query's typed stale error | Pass |

This reproduces a production ordering defect using a test synchronization mechanism. It establishes a possible cause of the historical L48 timeouts without proving that those runs took the same path.

## Correction and preserved boundaries

Active completion prepares the terminal reply under the shared-state mutex using the existing shared-state-then-request-slot order. It checks the response deadline at slot commitment and changes admission before any caller can observe the reply. A poisoning completion marks the state poisoned under that same mutex. Ordinary, non-poisoning reconnect failures retain their epoch since they did not invalidate an established session. Per-call and shared shutdown behavior retain their existing typed failures and certainty.

The reply is delivered after unlocking, before any retirement wait. Stale entries are removed from the FIFO prefix one at a time and their bytes are dropped before releasing capacity. Reservations preserve epoch and charge. The active record remains registered across delivery and draining. A waking caller that panics leaves remaining live slots reachable by `WorkerGuard`, and the unique terminal result already committed for the active call remains observable. Queue work has no path to replacement submission while native retirement remains pending or the coordinator fences replacement. The worker, transport ownership, limits and absolute deadlines retain their existing architecture.

L48 still issues its trigger immediately after observing the first error. It watches both the barrier and the trigger, reporting a premature terminal result and the queue and transport snapshots. A closed barrier reports failure, and all original worker-loss, exact submission count, no replay and termination assertions remain. L29 now drives a real scripted invalidation rather than calling the old epoch-drain helper directly. L43 still verifies both outcomes of shutdown versus response commitment.

## Regression cases

| Case | Assertion |
| --- | --- |
| L57 | Admission at the invalidating caller wake, stale queue and reservation rejection, capacity retention, retirement fence, exact two-frame recovery without mutation replay. |
| L58 | A parsed reply past its deadline publishes `Timeout / Read / MayHaveExecuted` after epoch advancement. The new request survives held retirement and reconnects. |
| L59 | Poison is sticky and admission is fenced before publication for both an exchange error and a reconnect failure. |
| L60 | Shutdown races with invalidating error delivery, drains newly admitted work as unsent, prevents reconnect, and awaits authoritative settlement. |
| L61 | A controlled caller-wake panic during delivery leaves the committed active result intact and settles both old- and new-epoch requests as `WorkerLost / Queue / NotSent`. |
| L62 | A complete framed protocol error leaves the epoch and connection reusable. |
| L63 | An isolated Windows fake pipe observes one mutation and later one explicit query. The caller admits the new epoch after the native read failure is observable, while the worker is still delivering it. The backend verifies settlement at replacement connect and the native write count is exactly two. |

## Local verification

The final source passed on Windows with Rust 1.100.1 and Rust 1.88.0. The test filters overlap. The four all-target ignores remain the live Soundpad cases.

| Gate | Rust 1.100.1 | Rust 1.88.0 |
| --- | ---: | ---: |
| Locked offline all-target, all-feature tests | 191 passed, four ignored | 191 passed, four ignored |
| Protocol filter | 38 passed | 38 passed |
| Transport filter | 36 passed, three ignored | 36 passed, three ignored |
| Lifecycle filter | 55 passed, one ignored | 55 passed, one ignored |
| M5 wrappers | 63 passed | 63 passed |
| Existing M5 native tests | Four passed | Four passed |
| Unsafe source audit | Two passed | Two passed |
| Explicit doctests | Three passed | Three passed |
| Focused L48 repetitions | 100/100 passed | 100/100 passed |
| Full lifecycle repetitions, 16 test threads | 20/20 passed | 20/20 passed |
| Offline package verification | 57 files, passed | 57 files, passed |

Each stress iteration used `cargo +<toolchain> test --locked --offline --all-features` with warnings denied. The focused filter was `l48_worker_abort_during_lazy_reconnect_settles_trigger_once_not_sent`. Each `lifecycle` repetition ran with `--test-threads=16` and reported 55 passed and one ignored. There were no failures in these repetitions. They supplement the controlled L57 reproduction and leave the cause of the historical hosted failures open.

Locked offline metadata and dependency tree, warning-denied `cargo check --all-targets --all-features`, Clippy and Rustdoc passed on both toolchains. The pinned Rust 1.100.1 formatter, `cargo-deny` 0.22.3 (advisories, bans, licenses and sources), Actionlint 1.7.12 and Git diff checks passed. The 57-file package inventory adds `src/client/tests/lifecycle_epoch.rs` to the previous package. The 58 public forms, all W-01–W-58 traceability, and package publication disabled were checked separately. The two FFI files, native engine and retirement coordinator, configuration and protocol limits, manifests and lockfile, and CI workflow match the baseline.

## Independent adversarial review

The reviewer found a material Medium test scheduling issue. Immediate completion could precede waker registration in the new publication tests. Explicit completion barriers now protect L59, L60, L62 and L63. L63 joins the lifecycle filter, and the operation budgets in the gated tests leave the bounded test watchdog in control. On re-inspection of the final diff the reviewer found no open Critical, High or material Medium findings. The review covered the before-and-after reproduction evidence, lock order, unlocked replies, worker-loss ownership, queue and reservation accounting and native retirement fencing. The reviewer independently checked the restricted files and diff cleanliness. The local test runs were executed separately from that source review.

## Remaining qualification

The t17 handle-count investigation remains separate. The P10 schema and index evidence, remaining P02–P14 probes, I-01–I-58 live qualification, standalone paid and trial coverage, large real responses, and all remaining M7–M10 gates carry forward. ADR 0002 remains provisional. No live Soundpad actions or hosted retries were used for M5.4.
