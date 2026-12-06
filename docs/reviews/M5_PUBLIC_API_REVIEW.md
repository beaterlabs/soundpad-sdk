# M5 public API implementation and review

M5 extends the accepted M4 tree at `6a2383370d2699627ef608f102d43458704df149` on `feat/m5-complete-api`. The local checkout and `origin/main` tracking reference matched that baseline before branching. The repository was verified private. M4 merge `90d5298785f891c8d8e351c313386b15cdd82de8` is the parent of the baseline. All four hosted jobs on the M4 baseline succeeded. M5 remains pending hosted qualification and maintainer acceptance. [M4 baseline CI](https://github.com/beaterlabs/soundpad-rs/actions/runs/47587131054)

## API and fixture evidence

- 54 additional methods plus the four M4 operations expose 58 argument forms and 53 wire names. The descriptor split is 19 queries and 39 mutations. The [API matrix](../API_COVERAGE.md#wire-forms) reconciles every Rust method with its exact wire form, version, edition note, U/W/I cases and probe.
- W-01 through W-58 call public methods with explicit scripted responses. Each checks the independent reference-derived wire bytes and exact command IDs and send counts, typed success, rejected or ambiguous status, malformed encoding, a wrong parsed shape, and pre-send cancellation. W-57 uses a publicly supported route. Its U-57 codec fixture retains the private empty-route variant.
- Four additional portable cases cover scalar constructor boundaries and redaction, borrowed input and preflight before saturated admission with drop-based queue release, FIFO order and old-generation drain with no mutation replay, and structured replies with storage transfer, deep clone, redaction, response size and malformed XML checks.
- Two additional Windows cases use unique fake message-mode pipes. The mixed-call case checks complete malformed XML reuse, oversized response handling, observed wire order and native settlement. The submission-boundary case drops a mutation at the pre-commit hook and checks that no native write reached the pipe.

## Memory, privacy and preserved boundaries

- Borrowed strings and paths follow the existing nonallocating preflight before reservation, including lexical Windows path validation. The queue owns encoded bytes. The caller's borrow remains tied to the future. Existing limits remain 64 KiB per encoded request, 16 MiB per response, and 32 MiB for XML model/parser accounting. Queue defaults remain 32 queued or reserved plus one active exchange.
- The parser charges actual vector capacities using promoted model element sizes and retains the existing field, icon, element, depth and cooperative deadline checks. Models and strings move into replies. A category wrapper adds its copyable field request at the root. Borrowed views traverse the original storage, and cloning owning results explicitly deep-copies at the caller's expense.
- `CategoryField` records requested flags independently of observed presence. A category with no direct `Sound` children yields unknown/absent presence under the provisional grammar. A present empty text attribute preserves its empty value. Unrequested fields that appear in the reply are still returned.
- SDK errors, parsed reply diagnostics and structured `Debug` expose no text, path, icon, raw XML or other private payload. Text results and model accessors intentionally expose caller-requested data.
- Both audited FFI files compare equal to the staged M3 baseline `2af6719ec4ca9c797d995c3bff72aaa126e9f47c`. The M4 worker, client state and configuration, native transport and retirement, protocol limits, command descriptors, encoder and validators compare equal to the accepted M4 baseline. The only common client changes are module declarations and the shared acknowledgement converter, which also serves the existing `ping`. The dependency lock, manifest, policy and workflow are unchanged.

## Independent findings and remediation

The independent review checked source and reference behavior. Finding dispositions are recorded here together with actions taken.

- **Material Medium, trial policy.** The pre-existing matrix treated sound insertion solely as a list limit and omitted the trial restriction on selected-entry removal. The vendor manual states that Remote Control rejects `DoAddSound` and `DoRemoveSelectedEntries` in trial. The coverage matrix, method docs and P12 procedure now reflect this for RC-31, RC-32, RC-33 and RC-46. No hidden trial checks or client-side edition inference were added. [Vendor Remote Control manual](https://www.leppsoft.com/soundpad/help/manual/tutorial/rc/)
- **Low, command documentation.** Corrected `redo` documentation. Documented recording notification sounds and possible conflicting capture rejection. Documented that the mute predicate also covers zero speaker volume. [Vendor Java RC 1.1.2 reference](https://www.leppsoft.com/soundpad/files/rc/SoundpadRemoteControl.java)

The reviewer reconciled all 58 public methods with command IDs, minimum RC versions, response variants and the coverage matrix. The independent byte comparison matched the W and U goldens across the inventory, with the documented speakers-only W-57 variation. Review also covered model allocation and ownership, the redaction path, scripted send assertions, isolated Windows integration and unchanged M4 and FFI files. The reviewer reported zero remaining Critical, High or material Medium findings.

## Local verification

Environment Windows x86-64, build 26200. All test invocations used locked offline dependencies. The four opt-in tests remained ignored.

| Gate | Rust 1.100.1 | Rust 1.88.0 |
| --- | --- | --- |
| `cargo metadata --offline --locked --format-version 1 --no-deps` and `cargo tree --offline --locked` | Pass | Pass |
| `cargo fmt --all -- --check` | Pass, pinned formatter | Pinned formatter gate applies |
| `cargo check --offline --locked --all-targets --all-features` with `RUSTFLAGS=-D warnings` | Pass | Pass |
| `cargo clippy --offline --locked --all-targets --all-features -- -D warnings` | Pass | Pass |
| `cargo test --offline --locked --all-features protocol` | 38 pass | 38 pass |
| Same test command, `transport` filter | 33 pass, 3 ignored | 33 pass, 3 ignored |
| Same test command, `lifecycle` filter | 48 pass, 1 ignored | 48 pass, 1 ignored |
| Same test command, `m5_wrappers` filter | 62 pass | 62 pass |
| Same test command, `m5_native` filter | 2 pass | 2 pass |
| Same test command, `source_policy` filter | 2 pass | 2 pass |
| `cargo test --offline --locked --all-targets --all-features` | 181 pass, 4 ignored | 181 pass, 4 ignored |
| `cargo test --offline --locked --doc --all-features` | 3 pass | 3 pass |
| `cargo doc --offline --locked --no-deps --all-features` with `RUSTDOCFLAGS=-D warnings` | Pass | Pass |
| `cargo deny --locked check` with cargo-deny 0.22.3 | Advisories, bans, licenses, sources pass | Advisories, bans, licenses, sources pass |
| `cargo package --offline --locked --allow-dirty --list` and `cargo package --offline --locked --allow-dirty` | 56-file inventory reviewed, offline build passes | Same inventory, offline build passes |

Actionlint 1.7.12 and Git diff whitespace checks passed. The first Clippy run found no-effect unit assertions generated by the W macro. The corrected macro type-checks the assertion result, and both warning-denied Clippy runs passed. The checkout has no Rust 1.88.0 rustfmt component. The accepted format gate uses the pinned 1.100.1 component. Cross-platform M5 test results require subsequent native hosted jobs.

## Remaining qualification

The M4 Steam 4.0.35 read-only evidence remains attached to its exact tested implementation. M5 live commands were outside this qualification. P07 and P11 still cover sentinel, status and effect behavior. P10 still gates a stable structured schema, index and insertion compatibility. Other P02–P14 obligations, complete I-01 through I-58 release qualification, standalone paid/trial, large real payloads, M7–M10 gates, and the historical L48 stall and T17 handle-count observation carry forward. ADR 0002 stays provisional. [M4 staged acceptance](../../PLANS.md#m4-staged-acceptance-on-main) · [Probe register](../PROTOCOL.md#open-questions-and-probes) · [Roadmap](../ROADMAP.md)
