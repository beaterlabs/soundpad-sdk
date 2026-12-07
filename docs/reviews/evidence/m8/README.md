# M8 qualification evidence

The M8.2 records cover one version-only preflight and eight exact read-only invocations on SDK commit a4ca8056328bd850dac25a0a79a1d36fa823dcd4, tree bc7f53a28868fe7e07efff578ba153434f383ab6. The [accepted CI run](https://github.com/beaterlabs/soundpad-rs/actions/runs/47668526356) is a separate hosted record.

## M8.2 scope

The [readiness report](m82/M8.2_READINESS_REPORT.md) records the initial block before authorization for a version-only query. The [preflight](m82/m82-preflight.json) passed before any of the eight [qualification invocations](m82/m82-qualification.json). The [completed report](m82/M8.2_QUALIFICATION_REPORT.md) links each invocation. The observations apply to Steam paid, App ID 629520, build 25351065, product 4.0.35 and RC 1.1.2. They include the strict false trial result, both QoS checks and version-response framing. Full P01, XML framing, and the two standalone profiles remain open.

The [historical M4.3 observations](../../../../PLANS.md#m43-staged-acceptance-record) apply to SDK commit 5d96f777ccbf4f5e27b4fd426e24d0230c7381d2. They remain a separate run with a separate invocation count.

## Integrity

- [Original anchors](original-anchors.csv) hash retained inputs as raw bytes. Compiler and test binary digests were verified against those executables. The helper and supervisor digests matched the run records. The driver anchor describes the retained copy at preservation time. Steam binary identity is recorded session provenance.
- [Source digest map](source-digests.csv) maps all 15 original evidence records to the retained files, with both digests. Process IDs, process start identifiers, and Windows session IDs use consistent aliases. Event times and chronological relationships are retained.
- [SHA256SUMS](SHA256SUMS) covers each retained text file except the manifest. Hash UTF-8 bytes after normalizing CRLF to LF, preserving any final newline. Executables, raw child output, and the original temporary evidence stay outside the checkout.
