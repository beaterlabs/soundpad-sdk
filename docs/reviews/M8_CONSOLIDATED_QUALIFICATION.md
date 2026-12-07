# Consolidated M8 qualification record

The engineering work starts from feature checkpoint `c0c05d2bd260da71524cc75adcf5283ed8153560`. Its accepted main is `a4ca8056328bd850dac25a0a79a1d36fa823dcd4`, tree `bc7f53a28868fe7e07efff578ba153434f383ab6`. The responsible Windows qualification maintainer is the Beaterlabs maintainer who approved the session.

## Engineering scope

- The scenario catalog accounts for I-01 through I-58. It has 111 exact case/subcase entries, including four identity cases, 90 selectable fixture cases and 17 prerequisite holds. The fixture cases use public SDK operations and separate read-only and mutation entry points. Availability means the case can be selected after its prerequisites are met. It conveys no live result.
- The ledger preserves the original 174 edition/form entries and adds 58 entries for Steam demo. The demo is listed separately on the Steam storefront. The vendor distinguishes Steam and standalone licenses. Standalone paid, standalone trial, and the Steam demo lack live evidence for this campaign. [Scenario catalog](../../tests/fixtures/m8-scenarios.tsv), [coverage ledger](../../tests/fixtures/m8-coverage.csv), [Steam storefront](https://store.steampowered.com/app/629520/Soundpad/), [vendor distribution FAQ](https://www.leppsoft.com/soundpad/en/help/faq/steam-and-standalone)
- Fixture cases check generated-media paths and file digests. A mutation requires an exact operator grant and case-specific independent observation. Generated-media verification runs before and after manual restoration. Application state restoration is a separate operator attestation. The supervisor retains only a bounded in-memory output buffer. A failed attempt or unresolved campaign seal requires maintainer disposition before another case.
- Source review identified unsafe assumptions about application targets, recording duration, and playback history. The launcher and Rust gate hold disk-confirmed removal, save, undo/redo, history-based playback and active recording cases until dedicated prerequisites can be verified. Review also prompted a retained campaign seal after an escaped failure, fixture-ID-scoped category targets, and media digest checks before restoration. The catalog and protocol register retain outstanding large response size, current-category, route, boundary and error observations. [Operator procedure](../TESTING.md#disposable-fixture-session), [protocol probes](../PROTOCOL.md#open-questions-and-probes)

## Evidence and fixture status

The M8.2 bundle retains the accepted Steam paid build 25351065 observations for app 629520, product 4.0.35, RC 1.1.2 and strict false trial status. Its version-only preflight and eight existing probes are separate from this revision and from M4.3. All 18 manifest entries, 15 original-to-retained mappings, and 26 original anchors were verified against the retained scratch evidence and binaries. The M8.2 version-response evidence leaves full P01 and XML framing open. [M8.2 evidence](evidence/m8/README.md)

A four-clip fixture was generated in user-local scratch. Fixture ID `f118ee12a3c8ea37`, manifest SHA-256 `e391d5c56fa8f02937e13cb6b59dbe37fc71a550833fff983d777e75820199d1`. No fixture operation, app mutation, or restoration was performed while preparing this record. Live observations for this revision require separate invocation records.

## Local engineering checks

Windows qualification used the pinned Rust 1.100.1 and 1.88.0 toolchains with locked offline dependencies. The command families were `cargo metadata`, `cargo check --all-targets --all-features`, `cargo clippy --all-targets --all-features -- -D warnings`, `cargo test --all-targets --all-features`, filtered lifecycle and transport suites, doc tests, `cargo doc --no-deps --all-features` with warnings denied, and package listing and verification. Formatting was checked with Rust 1.100.1.

On each toolchain the unfiltered run passed 246 library tests and seven integration tests, with five library and six integration tests ignored. The separate lifecycle and transport filters passed 55 and 45 tests respectively, and three doctests passed. The full run included the explicitly approved native registry open/close cleanup test. The Python 3.13.17 suite exercised all ten live selectors using interlocked test binaries, and tested supervisor bounds, the first-failure seal, generated-media integrity and the ledger. Ordinary synthetic runs carried no live grant and made no contact with Soundpad.

The package inventory remains 77 entries. Cargo excludes the integration driver, fixture catalog, scripts and review records under the existing package include rules. The changed gate under `src/test_support/` remains packaged as test-only source. Production behavior, dependencies, Cargo.lock, public exports, Windows FFI and hosted CI configuration are unchanged. Local cargo-deny, Actionlint and PowerShell Core remain unavailable. Windows PowerShell is available.

## Release gates

Remaining M7–M10 gates stay in force, including the inconclusive XML performance result, greater-than-15% p95 review gate, historical L48/L49/t17 attribution, manual reliability monitoring, deferred fuzzing and external profiling, real large responses, live recovery and sustained resource qualification, and remaining P02–P14 evidence. Full I-01–I-58 coverage and the standalone release matrix remain open. P14 requires separate approval, and all four registry sources remain `SourceUnqualified`. ADR 0002 remains provisional. [Roadmap](../ROADMAP.md), [ADR 0002](../adr/0002-response-framing.md)
