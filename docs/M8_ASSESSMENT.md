# M8 completion assessment

**2026-12-14 UTC · Draft [#12](https://github.com/beaterlabs/soundpad-sdk/pull/12) · Hold M8 and release.** There is no fully qualified build. The approved scope still covers current 4.x Steam paid, standalone paid and standalone trial on Windows. The [roadmap](ROADMAP.md) and [release gates](QUALITY_GATES.md#release-gates) govern acceptance. Neither the support list nor any exception has been approved.

## What the evidence covers

Portable fixtures exercise 58 typed forms across 53 wire names. Independent review reconciled public signatures, descriptors, minimum RC versions, trial restrictions and wrapper mappings. The [matrix](API_COVERAGE.md) and [mutation register](M8_MUTATIONS.md#case-register) define the variants. The following partitions account for all 58. Attempt counts include failed and inconclusive outcomes.

| Steam paid 4.0.35, RC 1.1.2 | Count | Evidence and outstanding work |
| --- | ---: | --- |
| Queries I-18–30, 37–38, 41, 53–54, 58 | 19 | [Initial](M8_COMPATIBILITY.md#live-form-coverage) and [populated](M8_LIVE.md#retained-range-and-subtree-checks) checks. Active states, changing text, signal and level correlation, custom icons, stale selectors and final revision remain unqualified. |
| UI I-11–17, 49–51 | 10 | Highlighting and viewport observations. The [corrected search observation](M8_LIVE.md#search-observation) leaves punctuation effects unresolved. Need exact hit, wrap, row, anchor and focus identities. |
| Library I-31–35, 45–46, 52 | 8 | [Synthetic list](M8_LIVE.md#observations-and-first-failures), list-only removal, undo/redo, nested membership and [empty category removal](M8_LIVE.md#scratch-category-and-stale-index). Unicode, ordering, stale and destructive variants remain open. |
| Save I-36 | 1 | One guarded Save. The marked inventory matched and the destination changed file identity. [Load stopped](M8_LIVE.md#load-verification) before verification of the pre-edit inventory. No second Load. Reopen, never-saved, modal and timeout variants remain open. |
| Audio I-01–10, 39–40, 42–44, 47–48, 55–57 | 20 | No live attempts. Offline authorization and signal controls cannot establish routing, capture, mute or playback effects. |
| **Total** | **58** | **19/19 queries and 19/39 mutations attempted. 20 mutations unattempted.** |

Standalone paid and standalone trial each have **0/58** live observations. Three-profile offline rehearsal and local trial denials are separate evidence. Preserve capability enforcement for I-31, 32, 33 and 46. Respect trial limits. Vendor-confirmed restrictions require explicit documentation under the existing gate.

## SDK defects and engineering findings

The [engineering report](reviews/evidence/m8/REVIEW.md) binds the source, regressions, independent sign-off, historical investigation and paired performance checks. [Draft checks](https://github.com/beaterlabs/soundpad-sdk/pull/12/checks) supply the head-specific CI status. Use only results matching the reviewed head and merge tree.

All entries here are **SDK defects** unless explicitly identified as test or documentation issues. Results refer to offline reproductions. No live failure is attributed to one of these changes without a matching trace.

| Finding | Resolution and check |
| --- | --- |
| Caller wake panic during a detached drain could prevent later settlement | Isolate the interrupted notification outside both locks. L64 verifies two retained senders through expiry, shutdown and worker loss, including a panic payload whose destructor panics. L61 retains ordinary worker failure and epoch settlement. |
| A shutdown waiter could panic during worker cleanup | Forward shutdown notifications through isolated wakers. Protect startup error delivery during worker drop. L67 supervises worker failure with concurrent waiters, including panics both in a wake and in final waker destruction. [Ownership limits](CONNECTION_LIFECYCLE.md#shutdown) include secondary panic payload retention. |
| Busy connect could become generic timeout | Retain current-generation busy evidence and clear it on a non-busy open. L65 holds the owner until the async deadline. Require PipeBusy, Win32 231 and NotSent. |
| Deadline cancellation could surface as caller cancellation | Preserve timeout and the owner's stronger pre-write evidence. L66 requires the cancellation hook, Write, NotSent and zero writes. L56 still bounds delivery grace. |
| Failed native write preparation incorrectly implied possible delivery | T28 injects preparation error 6 and verifies Io, Write, NotSent and zero writes. The new buffer is reclaimed before submission. Post-submission uncertainty, cancellation and settlement remain conservative. No new unsafe block or Win32 operation. |
| Product-version debug output exposed peer data | Direct and wrapped Debug redact. Explicit Display and accessors retain validated text including spaces. |
| Downstream XML features could silently admit HTML entities | Explicit XML resolver in all attribute paths. Reject non-XML entities even with escape-html enabled. Keep [earlier malformed XML fixes](reviews/evidence/m8/XML.md) and UTF-8 recovery. |
| Earlier default path policy allowed silent alternate-file insertion | [All three insertion forms](PUBLIC_API.md#audio-paths) reject non-ASCII paths before reservation by default. No code page guessing or retry. The independent text opt-in never changes those checks. |

Documentation corrections cover direct trial queries, invalidated queues, ordinary versus refresh exchanges, version exposure and packaged README links. The corrected Save helper's mixed separators, capture of failed filters, prior admission-order and pending-read races and fake-peer teardown fixes are harness or historical engineering issues. Their fixes have regression coverage. The earlier failed observations remain in [M7 evidence](reviews/evidence/m7/reliability/first-failures.md) and [M8 history](M8_LIVE.md#windows-filter-failure-and-capture-correction).

## Mandatory open gates

Each row names the outstanding issue class. An upstream observation is scoped to the observed build. Unqualified means the evidence does not support a claim, including where attribution remains uncertain.

| Class | Scope | Blocking evidence still needed |
| --- | --- | --- |
| External blocker | Lab access and authorization | Both standalone sessions and an eligible isolated audio lab. The [current stop](M8_LAB.md#current-authorization) bars even a new Steam pipe open. No further restart, Load, mutation, disk action or operator intervention. The [audio decision](M8_WINDOWS_AUDIO.md) stands. |
| Unqualified functionality | P01, P02, P04, P09 | Final-revision read-only and framing on every claimed build. Steam has [message evidence](M8_COMPATIBILITY.md#message-boundaries-opening-and-recovery), absence, split UTF-8, large frames and same-client recovery after a local cap. Live busy, denied, transitions, large icon variants and actual interruption during a response remain open. Preflight loss and a complete buffered reply after exit do not qualify recovery. Close [ADR 0002](adr/0002-response-framing.md) only with the required evidence. |
| Upstream limitation | P03, P05, P06 | Two R-204 insertions, acknowledged [wrong-file selection](M8_LIVE.md#wrong-file-insertion), corrupted category and 256 ASCII characters shortened to 200. Establish safe representation and actual effects on each supported peer or obtain a scope decision. Do not infer a general decoder or length limit from one profile. |
| Unqualified functionality | P03, P05–07, P10–11 | Verify text encoding for each claimed command, punctuation, request ceilings, partial writes, status-like text, flags, active state and sentinel values, index origins, stale targets, field presence, UI effects, persistence, dialogs, destructive variants and the 20 unattempted forms. An acknowledgement alone never closes an effect case. |
| Unqualified functionality | P08 | Earlier independent opens coincided with three more server handles per open. Separate windows exceeded the 845 guard, including [seven readings of 939](M8_LIVE.md#passive-follow-up-after-load). The post-Load sample of 983 was separate from the composite guard failure. No component or leak attribution. Require bounded sustained resource and pacing evidence with independently attributable counters. |
| Unqualified functionality | P12–14 | Independent edition, RC and build evidence, trial denials and ceilings, supported spelling and source-specific registry/path provenance. The [single installation](M8_COMPATIBILITY.md#p14-registration-evidence) cannot establish all registry views, overrides or multi-install behavior. |
| Unqualified functionality | Windows reliability | Preserve [historical L48, L49 and t17](reviews/evidence/m7/reliability/first-failures.md), [hosted L49 and replacement ping](M8_LIVE.md#windows-first-failures-at-5e16d73) and [unidentified MSRV recovery exit](M8_LIVE.md#windows-filter-failure-and-capture-correction). No recovered trace identifies a common cause. Require maintainer disposition, [monitoring](TESTING.md#m7-manual-reliability-monitoring) and candidate evidence. |
| External blocker | Time, ownership and instrumentation | Named maintainer and four weekly quiet Windows sessions plus candidate run. Controlled release measurements and authorized per-class CPU, allocation, retained-memory, handle and task profiling are outstanding. A desktop sample cannot supply these. |
| Unqualified functionality | Release evidence | Exact build list, all required form/profile variants, final native CI, candidate concurrency and cleanup, performance review, zero unresolved critical/high defects, dependency and unsafe-path review. Subsequent package reproducibility, release documentation, naming, licensing, security contact, distribution and approval gates remain in their assigned milestones. |

## Documented limitations

- **Upstream limitation.** Visibility can lag acknowledgement. Global and category order differed, category insertion created new global entries, stale lookup returned R-204, and Save replaced a file. Re-read relevant identities under a deadline. Never blindly replay. These observations alone establish no guarantee of timing, order, durability or atomicity.
- **Unqualified functionality.** Use ASCII for all insertion path components. The [strict Windows-1252 option](PUBLIC_API.md#search-terms-and-category-names) reproduces a separate category experiment synthetically. It cannot cover arbitrary Unicode or repair existing data. Leave it off without verification. Neither this option nor product versions authorize a path exception.
- **Unqualified functionality.** Older versions are optional historical context under P13. Maintain vendor spelling. Registry sources stay disabled and explicit paths remain advisory. There is no authenticated endpoint, automatic installation, process control, audio management or entitlement inference. The SDK's resource caps and unambiguous parsing rules are local policy.
- **Unqualified functionality.** A p95 excursion above 15% requires investigation. A flag alone does not establish a sustained regression. Preserve the [MSRV controls](reviews/evidence/m8/README.md#supplemental-msrv-investigation), [P03](reviews/evidence/m8/P03.md), [P10](reviews/evidence/m8/P10.md) and [XML study](reviews/evidence/m8/XML.md). A safe workaround or caveat does not waive required qualification.

## Restricted initial release

**Do not release now.** A technically plausible future evaluation would expose only read-only identity and health on an explicitly verified Steam paid build and tested Windows architecture. Start with I-29, I-30, I-41 and I-58, bounded sessions, the existing fixed local pipe and no implicit retry. Retain version redaction and treat trial as advisory. This avoids audio, file insertion and UI effects but still depends on safe opening, framing, resource lifetime and reconnect behavior.

The present crate exposes all mutations and all profiles share a client. A README warning cannot enforce a read-only surface. Such a proposal would need explicit approval of revised scope and criteria, enforceable public surface restrictions, compatibility review, an independently reviewed test matrix and fresh live evidence, including recovery and resource disposition. Even a restricted build cannot clear the current lab stop. No restriction, exception, milestone transition or release action is implemented here.
