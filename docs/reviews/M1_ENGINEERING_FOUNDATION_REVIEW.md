# M1 independent engineering foundation review

**Review date** 2026-12-05. **Reviewer** Separate Codex agent. **Disposition** Review complete. No Critical, High, or Medium findings. Hosted execution remains pending.

## Evidence inspected

- The actual manifest, lockfile, minimal Rust library, MIT license, rustup pin, scanner policy, workflow, and package file listing. The reviewer used `git diff --no-index` for new files and compared existing M0 paths with the recovered pre-edit baseline using `--ignore-cr-at-eol`.
- Under both Cargo 1.100.1 and 1.88.0, `cargo metadata --offline --locked --format-version 1` resolved one package, zero dependencies, and a disabled publication registry list. The reviewer checked the GitHub checkout commit and Linux cargo-deny artifact digest against upstream release metadata.
- The reviewer compared all 20 M0 paths. Twelve were unchanged, seven received M1 additions only, and the roadmap changed only its opening status paragraph. The matrix, probe register, and ADRs matched the recovered baseline byte for byte. The matrix retains 53 command names, 58 argument forms, 116 command test IDs, and 14 protocol probes. [Baseline recovery](../../PLANS.md#m1-verification-on-2026-12-05)

## Findings and resolutions

| Severity | Evidence and impact | Recommendation and disposition |
| --- | --- | --- |
| Low | The initial allowlist named only `/src/lib.rs`. Future Rust modules could compile in the checkout yet be omitted from the archive. | Resolved. The manifest allows `/src/**/*.rs`. The reviewer reran the locked package listing and observed the same seven current paths. The maintainer reran local package creation and verified the unpacked build. |
| Low | cargo-deny 0.22.3 reported that Apache-2.0 was unused on the current MIT-only graph. The four dependency checks passed. | Accepted. This is the approved license policy for later reviewed dependencies. Retain the warning as evidence, revisit license allowances when changing policy, and continue reviewing the actual resolved graph. |
| Informational | The ordinary package listing rejected uncommitted files. Cargo warned that documentation, homepage and repository URLs were missing. | Recorded. The locked, allow-dirty list and package build succeeded. Keep the real URL fields absent until there is an authorized origin or documentation URL. |
| Informational | The initial Windows temporary snapshot could not be accessed by later shells. | Recorded. The second comparison used the recovered pre-edit text and preserved M0 content. It cannot certify the exact bytes of the unavailable snapshot. |
| Informational | Workflow configuration and static lint are available. The workspace has no authorized remote or runner execution evidence. | Pending at the full milestone gate. Require actual Windows, macOS, and Linux job results before closing M1 acceptance. |

The independent review, local check results, and CI acceptance are separate outcomes. The authoritative command results and open gate are recorded in [PLANS.md](../../PLANS.md#m1-verification-on-2026-12-05).
