# Approved Steam paid campaign at 7405403

The maintainer approved scope `839bae8c7767f8d405801144acfcbe75a6d8bc37e7bd338a0e941f1c5f9432ce` conditional on both corrected hosted Windows jobs passing. Before the first invocation, the jobs and their original logs were checked. The feature job checked out `74054032554779974f97b011bae8732f60373b9a`. The PR job checked out its synthetic merge `f541eaf666c6b680c79c682670e8b4af7ee1ae73` with the same tree `158102626b22791b58bb5ffc827d2586457d2f90`. Both passed the corrected M7 test and the 248-test library suite on both Rust toolchains. [Windows anchors](hosted-windows.json), [PR Windows](https://github.com/beaterlabs/soundpad-rs/actions/runs/47828860996/job/146663337742), [Feature Windows](https://github.com/beaterlabs/soundpad-rs/actions/runs/47828947914/job/146663487593)

The retained plan matched the reviewed executable and compiler identities, Steam paid App ID 629520 build 25351065, running process, and fixture manifest. The first read-only invocation verified the ordered three-clip library and independently corroborated its decoded count of three. [Exact approved scope](approved.json), [active fixture baseline](case-01.json)

| Ordinals | Result |
| --- | --- |
| 01–05 | Ordered fixture baseline, product 4.0.35, RC 1.1.2, responsive ping, and strict false trial status passed. |
| 06–10 | Normal list, suffix from index two, both inclusive range cases, and stopped playback passed. |
| 11 | Read-only volume baseline passed with original Soundpad volume 100. [Receipt](case-11.json) |
| 12 | I-39 reversible volume case failed on an observation mismatch. Native settlement was confirmed. [First-failure seal](first-failure.json) |
| 13–26 | Held by the first-failure stop. This includes the final Rust 1.100.1 fixture check and every planned Rust 1.88.0 live invocation. |

The source at the tested revision reaches this I-39 observation marker only after the temporary volume write returns an SDK acknowledgment. The record does not establish which subsequent volume, mute, playback, or list check failed, or whether the restore write was issued. The supervisor retained the conservative possible-execution status. The four generated WAV digests were unchanged. Soundpad's current volume and restoration remain unverified in this record. No additional live query or replay was made after the failure. I-31 remains on its separate hold.

[SHA256SUMS](SHA256SUMS) covers the retained sanitized receipts, plan, summary, first-failure seal, hosted anchors, and this record. The failed invocation and its first-failure seal matched byte for byte at the source. Hashes normalize CRLF to LF. No executables, audio, raw live output, or personal paths are included.
