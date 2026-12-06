# M5 public API implementation and review

M5 extends the accepted M4 tree at `6a2383370d2699627ef608f102d43458704df149` on `feat/m5-complete-api`. The local checkout and `origin/main` tracking reference matched that baseline before branching. The repository was verified private. M4 merge `90d5298785f891c8d8e351c313386b15cdd82de8` is the parent of the baseline. All four hosted jobs on the M4 baseline succeeded. Final staged M5 acceptance remains pending. [M4 baseline CI](https://github.com/beaterlabs/soundpad-rs/actions/runs/47587131054) · [Draft PR #4](https://github.com/beaterlabs/soundpad-rs/pull/4)

## API and fixture evidence

- 54 additional methods plus the four M4 operations expose 58 argument forms and 53 wire names. The descriptor split is 19 queries and 39 mutations. The [API matrix](../API_COVERAGE.md#wire-forms) reconciles every Rust method with its exact wire form, version, edition note, U/W/I cases and probe.
- W-01 through W-58 call public methods with explicit scripted responses. Each checks the independent reference-derived wire bytes and exact command IDs and send counts, typed success, rejected or ambiguous status, malformed encoding, a wrong parsed shape, and pre-send cancellation. W-57 uses a publicly supported route. Its U-57 codec fixture retains the private empty-route variant.
- Four initial supplementary portable cases cover scalar constructor boundaries and redaction, borrowed input and preflight before saturated admission with drop-based queue release, FIFO order and old-generation drain with no mutation replay, and structured replies with storage transfer, deep clone, redaction, response size and malformed XML checks. The portable recovery case uses a simulated post-submission transport failure.
- Two initial supplementary Windows cases use unique fake message-mode pipes. The mixed-call case checks complete malformed XML reuse, oversized response handling, observed wire order and native settlement. The submission-boundary case drops a mutation at the pre-commit hook and checks that no native write reached the pipe.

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

## Initial M5 local verification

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

Actionlint 1.7.12 and Git diff whitespace checks passed. The first Clippy run found no-effect unit assertions generated by the W macro. The corrected macro type-checks the assertion result, and both warning-denied Clippy runs passed. The accepted format gate uses the pinned 1.100.1 component. M5.1 hosted CI qualified head `0b45f682d77fbd1207215b15bdc96a0baa431b01` and tree `6b48a160c8568f3148e6012d3043590abbf91673`, with 181 passed and four ignored on Windows, 142 passed on Ubuntu and macOS, and three doctests per platform and toolchain. [M5.1 hosted CI](https://github.com/beaterlabs/soundpad-rs/actions/runs/47628193433)

## M5.2 targeted qualification

| Scenario | Evidence |
| --- | --- |
| Native recovery after mutation submission | The isolated message-mode server receives `SetVolume(37)` and waits for two old-epoch requests to queue before disconnecting without a reply. The mutation returns a typed read-side termination failure with `MayHaveExecuted`. Both queued calls return `ServerClosed / Queue / NotSent`. The test backend checks the shared coordinator before invoking the real connector, and the server confirms only the replacement generation is active at native accept. The explicitly issued `GetVolume()` returns 37. Two connection attempts, two native write submissions and the two exact wire frames account for the complete exchange. Both shutdown futures are pending together before they complete, and the coordinator reports native settlement. |
| Native multi-chunk structured reply | One 11,525-byte message yields two observed 4,096-byte continuation reads and a final 3,333-byte remainder. All 96 public `Sound` values preserve ordered indexes, title, artist, URL, play count, duration and the absent color attribute. The count query succeeds on the same generation, followed by settled shutdown. |
| Malformed and oversized native replies | Retained malformed XML and oversized-frame checks. A complete malformed reply leaves the session reusable. The oversized frame is followed by a successful explicit ping through the next native generation. |
| Portable category fields | RC-53 and RC-54 each exercise all four flag combinations through the public wrappers with independent byte expectations. Every level of a synthetic tree preserves caller intent, unexpectedly supplied fields, requested but absent fields, and absent versus explicitly empty text. Direct sound entries are preserved and a category with no direct sounds has absent collection evidence. All original RC/U/W/I mappings remain intact. |

The initial native mutation test expected only an incomplete-message framing error. Explicit pipe disconnection also produced a native I/O termination error. The final test checks a recognized Win32 pipe-termination code, the read stage, command, and `MayHaveExecuted` for either supported error shape. Independent test review replaced timing-window settlement checks with observation at connector entry and required the native write counter to back the server wire trace. The reviewer cleared all material findings. Production source, both FFI files, resource limits, dependencies and CI match the reviewed M5.1 checkpoint.

On local Windows x86-64, both Rust 1.100.1 and 1.88.0 ran 184 tests successfully with four ignored, including 63 portable M5 cases and four isolated native M5 cases. Protocol, transport, lifecycle and unsafe source filters passed 38, 35, 48 and two tests respectively. Three explicit doctests passed per toolchain. Warning-denied check, Clippy and Rustdoc, locked metadata and dependency checks, the pinned formatting gate, Actionlint and Git whitespace checks passed. The 56-file offline package inventory and verification passed for both toolchains. [Hosted results in draft PR #4](https://github.com/beaterlabs/soundpad-rs/pull/4)

## Remaining qualification

The M4 Steam 4.0.35 read-only evidence remains attached to its exact tested implementation. M5 live commands were outside this qualification. P07 and P11 still cover sentinel, status and effect behavior. P10 still gates a stable structured schema, index and insertion compatibility. Other P02–P14 obligations, complete I-01 through I-58 release qualification, standalone paid/trial, large real payloads, M7–M10 gates, and the historical L48 stall and T17 handle-count observation carry forward. ADR 0002 stays provisional. [M4 staged acceptance](../../PLANS.md#m4-staged-acceptance-on-main) · [Probe register](../PROTOCOL.md#open-questions-and-probes) · [Roadmap](../ROADMAP.md)
