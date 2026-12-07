# Steam paid live qualification through the M8 harness

On 2026-12-07, five exact read-only invocations ran with the maintainer's individual grants on SDK commit `62ad28cdc5264e3dbecb101f1f516b3c9593d37a`, tree `a94c8d90828384049b1173a66bd3c79975206278`, and Rust 1.100.1. Every record refers to the same independently verified Steam paid process, App ID 629520, build 25351065. This campaign is separate from [M8.2](../README.md) and historical M4.3.

| Invocation | Result | SDK settlement |
| --- | --- | --- |
| [I-30 Remote Control version](case-001-rc.json) | Pass, 1.1.2 | Confirmed |
| [I-29 product version](case-002-product.json) | Pass, 4.0.35 | Confirmed |
| [I-41 responsive ping](case-003-ping.json) | Pass, acknowledged | Confirmed |
| [I-58 trial status](case-004-trial.json) | Pass, strict false | Confirmed |
| [I-23 normal sound list](case-005-list.json) | First failure, observation mismatch, test exit 101 | Confirmed |

I-23 expected three generated clips. The test reached the decoded list count check and failed. It emitted a count only on success, so the retained evidence cannot establish the actual count or the cause of the mismatch. The supervisor observed one connection, no timeout, and confirmed native settlement by the SDK's marker. The launcher sealed the first failure and stopped the remaining fixture cases before dispatch. The Rust 1.88.0 qualification for this revision remains synthetic.

The harness issued read-only commands only. A [generated fixture manifest](fixture-manifest.json) identifies the scratch media. All four source WAV digests were verified again after the failure. Operator setup and restoration of the original library are separate application actions. This record does not establish restoration. No full P01, XML framing, large response size, or mutation outcome follows from this campaign.

[SHA256SUMS](SHA256SUMS) covers every retained file in this directory except itself, with CRLF normalized to LF. The [source digest map](source-digests.csv) records the raw source digests and normalized retained digests. The source first-failure seal and I-23 result matched byte for byte. No executable, raw child output, personal path, license data, or audio is included.
