# Connection lifecycle

## States and ownership

| State | Behavior |
| --- | --- |
| Opening | Open the fixed local pipe with an absolute deadline. Retry an observed busy instance on a bounded, sleeping backoff. Report missing and denied endpoints separately. Native options and frame mode checks complete before accepting requests. |
| Ready | One worker owns the handle. Cloned clients submit to a bounded FIFO queue. The worker processes in admission order. Simultaneous calls have no ordering guarantee until admitted. |
| Exchanging | A worker takes one live request, submits it, and consumes one complete reply under the verified server ordering contract. A race with cancellation has an explicit dispatch commitment point. Invalidate on extra or unsolicited messages the backend can observe before submitting another command. |
| Invalidated | Close or cancel the tainted handle and settle the in-flight call with the applicable delivery outcome. Fail queued work as definitely unsent, invalidate cached capabilities, and permit a fresh call to connect within its deadline. |
| Closing and closed | Stop admission, fail queued work as unsent, settle or cancel the active exchange, release resources, and wake shutdown waiters. Shutdown stays closed even if reconnect policy would otherwise allow a fresh connection. |

Use one state owner to coordinate reconnect and queue invalidation. Close admission for the invalidated generation before draining its queue so that a concurrent caller can receive a definitely-unsent failure or join a new generation. Do not carry an old-generation request across reconnect. Transport loss cannot roll back a server-side effect. [Connection ownership ADR](adr/0001-connection-ownership.md)

## Budgets

Initial lab targets are 32 queued or reserved requests plus one active exchange, 64 KiB per encoded request, 16 MiB per response, a 2-second connect budget, and a 5-second total request budget. Validate configuration and use checked arithmetic. Before allocation, validate and count encoded bytes with a bounded walk of the borrowed input. Take a non-waiting capacity reservation for the current generation, encode, and enqueue while holding it. Release it on cancellation, validation failure, or invalidation. The per-client retained encoded request payload at these defaults is at most 33 × 64 KiB, excluding transport-owned buffers, which have their own cap. Keep one bounded buffer set per active exchange and avoid retaining response buffers after delivery. Measure parser and model memory separately. These defaults depend on P04 and hardening evidence.

Measure one monotonic request deadline from capacity reservation through response delivery, with stage information for queue, reconnect, write, read, and parsing. Reconnect uses the earlier of its own deadline and the request deadline. Use the remaining budget in each I/O wait. Check the deadline during bounded parsing and between stages. Caller configuration may allow extra time for commands involving UI, and a timed-out modal operation can still complete in Soundpad.

## Dispatch, cancellation, and timeout

The queued request and caller share an atomic dispatch state. A deadline or explicit pre-dispatch cancellation atomically abandons a queued entry. Only a successful worker commitment allows submission. The worker checks the monotonic deadline itself before commitment and again before actual OS submission, even if the caller has never polled its timeout. A queued requester can time out as definitely unsent while the worker is busy. Worker shutdown or loss uses the last commitment state when stronger native evidence is unavailable.

After commitment, if the caller drops the future, let the worker consume a response only within the existing deadline. If the worker cannot establish a complete reply or the deadline expires, invalidate the connection. A completed reply can be discarded when the caller has gone. A caller-side timeout after commitment reports possible execution and prevents replay. The worker remains responsible for settling native I/O, dropping the handle when framing is uncertain, and rejecting stale queued work. Use fake-transport barriers to test both sides of the commitment race and the deadline versus completion race.

## Shutdown

Shutdown is idempotent for the shared client. Signal it over a control path independent of mailbox capacity. Reject new admission and fail queued work, cancel the active I/O, and wait for worker termination and native completion. Settle the active caller conservatively. If the cleanup deadline expires, report a cleanup timeout while a runtime-independent owner retains the native resources through completion. Caller runtime teardown, worker abort, or panic cannot free in-flight storage. Give a last-handle drop the same shutdown signal without blocking the dropping thread. Prevent reconnect from accumulating retired operations. [Framing ADR](adr/0002-response-framing.md) · [Async ownership ADR](adr/0004-async-client-ownership-and-commitment.md)

## M4 implementation contracts

- **Pre-poll & runtime teardown ownership:** Spawned worker task uses `WorkerTaskFuture` holding `WorkerGuard` outside the coroutine body (`fail_closed_on_worker_loss` on drop/abort/panic even before first poll). Caller `Client` clones wrap `Arc<ExternalGuard>` separately from worker `Arc<ClientShared>`, so final handle drop calls `initiate_shutdown` synchronously — draining queued calls (`ClientClosed / NotSent`), signaling `GenerationCancelToken::cancel()` (`ManualResetEvent`), calling `RetirementCoordinator::begin_retire`, and calling `try_send(OwnerCommand::Shutdown)` so even an idle native owner exits on a dormant `current_thread` runtime without waiting for a worker poll. Async completion waits require the owning runtime to remain driven; unbounded instantaneous teardown or panic-free `panic = "abort"` runtime drop is not promised.
- **Independent queued timeouts & reservation continuity:** Worker runs one `std::future::poll_fn` loop multiplexing the active transport future with `WorkNotify`, `ShutdownWatch`, and a reusable `tokio::time::sleep_until` armed to the earliest queued/shutdown deadline — sweeping expired and abandoned queue items (`Vec<u8>` capacity released immediately) independently of blocked active pipe I/O. Old-generation `QueueReservation` guards continue counting toward global `max_queued_requests` across invalidations until dropped or enqueued, preventing counter underflow or old-epoch enqueue. `RequestSlot` serializes terminal result delivery once without extending success deadlines by channel grace or cleanup timeout.
