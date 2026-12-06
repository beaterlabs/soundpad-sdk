# M6 independent discovery and lifecycle review

**Date** 2026-12-06. **Scope** Local feature-branch source and synthetic qualification against accepted M5 `cf579b28712093b0eb02cf91ffd6818d736fcbe3`. **Disposition** No open Critical, High, or material Medium findings after re-inspection by the independent reviewer.

| Finding | Severity | Remediation and independent disposition |
| --- | --- | --- |
| A common handoff initially checked sticky poison before the expired queued budget. M5 had already given a claimed queued deadline precedence. | Medium | Preserve the queued deadline boundary inside synchronized arbitration. A deterministic handoff fixture tests expiry with concurrent terminal conditions and checks exact certainty and accounting. Closed. |
| Normalized DOS device spellings with a space before an extension could reach native metadata checks. | Medium | Normalize only the device stem for discovery checks and reject aliases before native access. Retain the existing audio command path behavior. Closed. |
| Initial fixture coverage lacked native handle-count, returned metadata and exact reparse cutoff evidence. | Medium | Compare isolated HKEY handle counts over 64 read-only opens/closes. Exercise the production status/type/length classifier with synthetic replies. Inject a reparse point and assert no descendant probe, test 33 prefixes and the twelve-candidate report maximum. Closed. |
| A single yield did not prove that the refresh step committed, and the first concurrency test exercised only one order. | Medium | Await deterministic reply wakes. Execute all 24 orders across four actual concurrent refresh attempts, including repeated reports and a complete-frame partial failure. Closed. |
| Escaped punctuation in one API documentation comment. | Low | Corrected and included in warning-denied Rustdoc. Closed. |

The independent reviewer verified that the approved seven Win32 call sites are confined to the discovery FFI module, its registry handles have one owner, buffer capacities and lengths use correct units, and production sources are disabled. Both existing pipe FFI files, the pipe engine, the retirement coordinator and the lockfile match the approved baseline. Read-only drive and attribute checks are advisory across filesystem races.

The reviewer traced startup and reconnect publication, admission fencing and revocation before an invalidating reply, healthy complete-frame reuse, stale pins before connector construction, cancellation, absolute deadline, poison and worker-loss ordering. The revised merge retains bounded historical flags through scalar conflicts.

Independent reruns passed 20 capability, eight discovery, three native fake-pipe tests, L57, isolated HKEY cleanup and the reparse cutoff test. Actionlint and the four offline dependency checks passed. Initial sandbox access denial from `QueryDosDeviceW` was independently identified as Win32 error 5 and correctly classified as `AccessLimited`. Host-permission fixture verification exercised the normal fixed-drive path. No live Soundpad probe ran.

Maintainer source review, hosted CI, and explicit live P12/P14 qualification remain separate. [Local verification](../../PLANS.md#m6-local-implementation-and-verification) · [Native contract](../adr/0003-unsafe-win32-boundary.md#m6-read-only-discovery-boundary) · [Lifecycle contract](../CONNECTION_LIFECYCLE.md#m6-established-sessions-and-refresh)

## M6.1 cancellation follow-up

**Finding** Medium. The inherited caller-drop path destroyed a Tokio reply sender while it held the request-slot mutex. A registered receiver waker could run synchronously before abandonment was committed. An added L31 boundary assertion observed the locked slot on the original revision. The correction commits caller-drop flags and slot phase, releases the mutex, then drops the owned sender. Local L31 passed on both toolchains after the correction. [Pinned Tokio oneshot implementation](https://github.com/tokio-rs/tokio/blob/tokio-1.54.1/tokio/src/sync/oneshot.rs)

**Independent disposition** Closed. The reviewer verified the exact state visible in the wake, unchanged queue-sweep flags and active exchange semantics, and no equivalent material issue in handoff, completion, interruption, startup, shutdown or worker-loss delivery. Independent Windows L31, L57 and Git diff checks passed. No Critical, High or material Medium findings remain. No live Soundpad probes ran.
