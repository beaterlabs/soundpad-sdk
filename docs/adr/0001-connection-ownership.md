# ADR 0001 · One connection owner and bounded admission

**Status** Proposed for M4. **Date** 2026-12-05.

The official command set exposes no documented request IDs or replay semantics. Java serializes on the client instance, while the audited Node query path attributes a data event to whichever listeners are waiting. Multiple asynchronous callers need one place to own the pipe, pending work and dispatch certainty. [Upstream audit](../UPSTREAM_AUDIT.md)

Use one worker per client and allow clones to submit to its bounded queue. Keep one exchange in flight. Fail fast at capacity. Commit dispatch atomically against cancellation. Reopen only for fresh work after invalidation, and never automatically replay a dispatched command.

A mutex-held exchange is viable for simple serialization. The worker is preferred because it gives one owner responsibility for cleanup after caller cancellation and for queue admission, shutdown and connection generations. An unbounded actor would make resource use depend on producer load. The worker requires a runtime and concentrates IPC throughput at one exchange per connection. Verify cleanup, queue pressure and fairness under load with deterministic barriers. [Lifecycle](../CONNECTION_LIFECYCLE.md) · [Testing](../TESTING.md)
