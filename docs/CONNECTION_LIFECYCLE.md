# Connection lifecycle

## States and ownership

| State | Behavior |
| --- | --- |
| Opening | Open the fixed local pipe with an absolute deadline. Retry an observed busy instance on a bounded, sleeping backoff. If `WaitNamedPipeW` fails after `CreateFileW` reported busy, re-probe with `CreateFileW` before classifying the current endpoint. Report missing and denied endpoints separately. Native options and frame mode checks complete before accepting requests. |
| Ready | One worker owns the handle. Cloned clients submit to a bounded FIFO queue. The worker processes in admission order. Simultaneous calls have no ordering guarantee until admitted. |
| Exchanging | A worker takes one live request, submits it, and consumes one complete reply under the verified server ordering contract. A race with cancellation has an explicit dispatch commitment point. Invalidate on extra or unsolicited messages the backend can observe before submitting another command. |
| Invalidated | Close or cancel the tainted handle and settle the in-flight call with the applicable delivery outcome. Fail queued work as definitely unsent, invalidate cached capabilities, and permit a fresh call to connect within its deadline. |
| Closing and closed | Stop admission, fail queued work as unsent, settle or cancel the active exchange, release resources, and wake shutdown waiters. Shutdown stays closed even if reconnect policy would otherwise allow a fresh connection. |

Use one state owner to coordinate reconnect and queue invalidation. Advance the admission epoch before publishing an invalidating outcome to the active caller. A fresh request issued after observing that outcome can only reserve in the new epoch or receive the applicable admission failure. Reservations acquired before invalidation retain their epoch and global capacity charge until released. The worker rejects stale FIFO entries as unsent and waits for native settlement before dispatching a replacement. Caller-visible failure can be delivered while retirement is still pending. Transport loss cannot roll back a server-side effect. [Connection ownership ADR](adr/0001-connection-ownership.md)

## Budgets

For file insertion, check the [audio path policy](PUBLIC_API.md#audio-paths) on bounded input after exact encoded-length preflight and before deadline capture, reservation, encoding or dispatch. No I/O occurs at this step. The client configuration remains shared across clones and sessions.

Initial lab targets are 32 queued or reserved requests plus one active exchange, 64 KiB per encoded request, 16 MiB per response, a 2-second connect budget, and a 5-second total request budget. Validate configuration and use checked arithmetic. Before allocation, validate and count encoded bytes with a bounded walk of the borrowed input. Take a non-waiting capacity reservation for the current generation, encode, and enqueue while holding it. Release it on cancellation, validation failure, or invalidation. The per-client retained encoded request payload at these defaults is at most 33 × 64 KiB, excluding transport-owned buffers, which have their own cap. Keep one bounded buffer set per active exchange and avoid retaining response buffers after delivery. Measure parser and model memory separately. These defaults depend on P04 and hardening evidence.

Measure one monotonic request deadline from capacity reservation through response delivery, with stage information for queue, reconnect, write, read, and parsing. Reconnect uses the earlier of its own deadline and the request deadline. Use the remaining budget in each I/O wait. Check the deadline during bounded parsing and between stages. Caller configuration may allow extra time for commands involving UI, and a timed-out modal operation can still complete in Soundpad.

## Dispatch, cancellation, and timeout

The queued request and caller share an atomic dispatch state. A deadline or explicit pre-dispatch cancellation atomically abandons a queued entry. Only a successful worker commitment allows submission. The worker checks the monotonic deadline itself before commitment and again before actual OS submission, even if the caller has never polled its timeout. A queued requester can time out as definitely unsent while the worker is busy. Worker shutdown or loss uses the last commitment state when stronger native evidence is unavailable.

After commitment, if the caller drops the future, let the worker consume a response only within the existing deadline. If the worker cannot establish a complete reply or the deadline expires, invalidate the connection. A completed reply can be discarded when the caller has gone. A caller-side timeout after commitment reports possible execution and prevents replay. The worker remains responsible for settling native I/O, dropping the handle when framing is uncertain, and rejecting stale queued work. Use fake-transport barriers to test both sides of the commitment race and the deadline versus completion race.

## Shutdown

On Windows, a generation reservation fences replacement before its owner thread starts. Dropping an untransferred reservation records settlement under the coordinator mutex, including after retirement begins. The same deadline rule applies to that release and to owner exit.

The generation cancellation flag is sticky. The cancelling thread sets it before signaling the event used to interrupt native waits. Each cooperative parser checkpoint reads that flag and checks the monotonic deadline while work continues. Parsing needs no kernel wait. The owner checks cancellation including the event before parsing and at the result boundary. Shutdown and delivery arbitration remain separate.

Each pending shutdown poll registers a forwarding waker owned by that waiter. Notify each receiver independently even if a shutdown waker unwinds during worker teardown. Startup error delivery in the worker guard uses the same isolation. With unwinding enabled, drop a caught panic payload under a second guard. If its destructor also panics, abandon only that second panic payload to avoid recursive unwinding. This exceptional retention is confined to hostile caller code.

Expiry, shutdown and worker-loss drains detach bounded batches. Each interrupted request commits under its slot lock, then sends outside the locks. Isolate an unwinding receiver wake at that send so subsequent callers cannot retain their own unanswered senders. This does not contain aborts or guarantee progress for a blocking waker. Ordinary active reply publication retains the L61 fail-closed worker-loss path.

Shutdown is idempotent for the shared client. Signal it over a control path independent of mailbox capacity. Reject new admission and fail queued work, cancel the active I/O, and wait for worker termination and native completion. Settle the active caller conservatively. If the cleanup deadline expires, report a cleanup timeout while a runtime-independent owner retains the native resources through completion. Caller runtime teardown, worker abort, or panic cannot free in-flight storage. Give a last-handle drop the same shutdown signal without blocking the dropping thread. Prevent reconnect from accumulating retired operations. [Framing ADR](adr/0002-response-framing.md) · [Async ownership ADR](adr/0004-async-client-ownership-and-commitment.md)

## M4 implementation contracts

`Disconnected` describes only the worker's session handle; it does not prove that a prior native generation has settled. Before returning shutdown success, the worker queries the backend's authoritative retirement coordinator and waits within the one shared shutdown deadline. The coordinator records settlement at its mutex-protected ownership release: settlement at or before the deadline remains success even if the worker polls late, while settlement after the deadline remains `CleanupTimedOut`. A prior retirement timeout remains pending; a permanently uncertain coordinator remains poisoned. Replacement connections remain fenced until the coordinator confirms settlement.

Shutdown initiation and successful response commitment arbitrate under the shared-state mutex. If response commitment wins first, its success remains valid. If shutdown initiation wins first, an uncommitted successful exchange is settled as `Cancelled / MayHaveExecuted`, and the session is retired. The lock order is shared state followed by request slot; neither lock is held while awaiting or sending to a caller.

Exchange completion prepares the unique terminal reply and advances the admission epoch for an invalidating result under the same shared-state mutex. This includes parsed responses rejected at their deadline. Poisoning failures establish sticky poison before publication, including during reconnect. Ordinary non-poisoning connect failures leave the current admission epoch available for fresh work. Reliably framed application or payload errors can preserve the connection. The active record stays registered through terminal delivery, and stale entries remain in the queue until the worker removes them individually. Worker-loss cleanup can therefore settle pending requests if a caller wake unwinds during delivery. [M5.4 review](reviews/M54_LIFECYCLE_EPOCH_ORDERING.md)

Queue occupancy bounds request buffers still retained by the FIFO. A claimed reconnect trigger moves to the single active slot before it leaves that queue, so reconnect payload memory remains separately visible as active work and worker loss can settle it. Sweeps and generation drains release encoded payloads while removing their queue entries; only small request-slot references outlive the queue lock.

Windows async exchange delivery grace ends no later than the original request deadline plus the configured internal grace. An earlier cancellation can shorten that window. A worker polled after the window closes can use a reply already available to establish delivery certainty. Success still requires commitment before the original request deadline, and owner settlement uses the separate cleanup deadline.

The Windows cancellation hook can signal the native event for as long as the connection or owner holds the generation token. The hook holds a weak reference so a failed startup can leave it registered without keeping the native event alive after settlement.

- **Pre-poll & runtime teardown ownership:** Spawned worker task uses `WorkerTaskFuture` holding `WorkerGuard` outside the coroutine body (`fail_closed_on_worker_loss` on drop/abort/panic even before first poll). Caller `Client` clones wrap `Arc<ExternalGuard>` separately from worker `Arc<ClientShared>`, so final handle drop calls `initiate_shutdown` synchronously — draining queued calls (`ClientClosed / NotSent`), signaling `GenerationCancelToken::cancel()` (`ManualResetEvent`), calling `RetirementCoordinator::begin_retire`, and calling `try_send(OwnerCommand::Shutdown)` so even an idle native owner exits on a dormant `current_thread` runtime without waiting for a worker poll. Async completion waits require the owning runtime to remain driven; unbounded instantaneous teardown or panic-free `panic = "abort"` runtime drop is not promised.
- **Independent queued timeouts & reservation continuity:** Worker runs one `std::future::poll_fn` loop multiplexing the active transport future with `WorkNotify`, `ShutdownWatch`, and a reusable `tokio::time::sleep_until` armed to the earliest queued/shutdown deadline — sweeping expired and abandoned queue items (`Vec<u8>` capacity released immediately) independently of blocked active pipe I/O. Old-generation `QueueReservation` guards continue counting toward global `max_queued_requests` across invalidations until dropped or enqueued, preventing counter underflow or old-epoch enqueue. `RequestSlot` serializes terminal result delivery once without extending success deadlines by channel grace or cleanup timeout.

## M6 established sessions and refresh

The worker publishes an established token when a usable initial or lazy connection wins shared lifecycle arbitration. Its initial snapshot is unknown. Advancing the admission epoch during retirement creates no replacement identity. On invalidation the completion transition revokes the token and snapshot under the shared mutex before the terminal reply. Shutdown, worker loss, and poison revoke before notifications. Healthy complete-frame errors preserve the token and snapshot.

    Successful usable handshake -> state [publish token and snapshot] -> unlock -> reply or dispatch
    Exchange completion -> state -> slot [prepare terminal] -> release slot -> revoke/fence under state
                        -> unlock -> send reply -> drain stale FIFO and clear active -> native retirement
    Shutdown or worker loss -> state [revoke and update status] -> unlock -> notify and settle

Lock order is shared state then request slot. Delivery and native work happen outside those locks. The corrected M5 active ownership, stale drain, reservation accounting and native settlement fence still apply.

Refresh pins one established token through reservation, enqueue, claim, committed exchange disposition and publication. A stale pin cannot construct a reconnect future. Every step uses the ordinary FIFO and original absolute deadline. Reusable complete-frame disposition permits partial observations. Publication merges successes atomically. Unknown cannot erase evidence. Contradictory values and older-RC/trial-flag history stay sticky until replacement.

Worker enforcement uses the selected token and current snapshot at handoff. Queue deadline, cancellation, lifecycle and poison arbitration precede proven denial. Native submission checks still govern writes. Initial, replacement and ordinary dispatch send only caller-requested commands. [ADR 0004](adr/0004-async-client-ownership-and-commitment.md)
