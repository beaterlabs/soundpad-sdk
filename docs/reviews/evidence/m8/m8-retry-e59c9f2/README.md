# Steam paid fixture retry and continuation

The maintainer reported that All Sounds contained zero clips and that the original library had not been restored. The maintainer authorized preparing the disposable library and a targeted I-23/normal retry. Windows desktop automation was unavailable. The maintainer loaded and verified the three generated clips in Soundpad before granting any case. [Operator setup record](setup.json)

The session used SDK commit `e59c9f284084dcd35e27d07787cdd45b6f794e3c`, tree `93602ffda6a559f14a49916a5bf4bd6b5e0479c4`, Rust 1.100.1, and fixture `f118ee12a3c8ea37`. The launcher reverified Steam paid App ID 629520, build 25351065, product 4.0.35 and the approved executable digest for each grant. The retry process has a distinct pseudonym from the initial campaign. [Original first-failure record](../m8-live-62ad28c/case-005-list.json)

| Exact case | Outcome | Native settlement |
| --- | --- | --- |
| [I-23/normal](case-001-list-retry.json) | Passed. Actual decoded count was 3. | Confirmed |
| [I-24/from-two](case-002-from-two.json) | Passed. Returned the expected two-entry suffix. | Confirmed |
| [I-25/two-through-three](case-003-range.json) | Passed. Returned the expected two entries. | Confirmed |
| [I-25/singleton](case-004-singleton.json) | Passed. Returned the expected single entry. | Confirmed |
| [I-31/unicode-path](case-005-add-unicode.json) | First failure of this session. The SDK harness recorded its `query` error marker and possibly executed mutation delivery. | Confirmed |

The operator's empty-list observation and the decoded count after loading the three verified fixture clips support a setup explanation for the original failure. The original SDK response count was not retained. I-23/normal contributes one small-list observation. Full structured XML framing and large responses remain open.

I-31 combines an initial fixture read, the selected add, and a follow-up read. The retained stage cannot identify which SDK call returned the error or establish whether the add took effect. The generated WAV digests matched before any restoration. This verifies the files on disk. The Soundpad list and original library still require operator reconciliation. The supervisor retained the first-failure seal and stopped the campaign. No mutation was replayed.

[SHA256SUMS](SHA256SUMS) covers all retained files in this directory except itself. [Source digests](source-digests.csv) account for each invocation, the setup record, and the duplicate first-failure seal. Hashes normalize CRLF to LF and remove the setup record's UTF-8 BOM. Only sanitized records are retained.
