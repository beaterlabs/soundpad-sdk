# M8.3 local implementation and qualification

Evidence-only commit `198afc19e985c21747728be0fdd3238415347d11` preserves the accepted M8.2 records from main `a4ca8056328bd850dac25a0a79a1d36fa823dcd4`. It contains 15 retained records, 26 original anchors, 15 source mappings, and 18 manifest checksums across 19 files. The staged manifest and original hashes were verified. Temporary evidence remains outside the repository. [Bundle](evidence/m8/README.md)

The harness implements I-29 product version, I-30 RC version, I-41 responsive ping, and I-58 trial status for the approved Steam paid build. All other profiles or subcases remain blocked, disabled, or unimplemented as shown in the 174-entry ledger. The four legacy selectors use the same grant check. Production client and transport code, FFI, public exports, dependency graph, and the CI workflow retain the accepted implementation. [Harness procedure](../TESTING.md#m83-live-integration-target) · [Ledger](../../tests/fixtures/m8-coverage.csv)

## Local qualification

Windows x64 used Rust `1.100.1` and `1.88.0` in separate target directories and Python `3.13.17`. Cargo checks ran locked and offline. `RUSTDOCFLAGS=-D warnings` applied to the documentation gates.

| Gate | Actual result |
| --- | --- |
| `cargo +1.100.1 fmt --all -- --check` and `git diff --check` | Passed. |
| `cargo +<toolchain> check --locked --offline --all-targets --all-features` and `clippy --locked --offline --all-targets --all-features -- -D warnings` | Passed on both toolchains. |
| `cargo +<toolchain> test --locked --offline --all-targets --all-features -- --skip discovery::windows::ffi::tests::native_registry_read_and_key_cleanup` | Both passed 245 library tests and five integration tests. Nine tests remained ignored and one native registry test was explicitly filtered. |
| `cargo +<toolchain> test --locked --offline lifecycle` and `transport` | Both passed 55 lifecycle tests with one ignored and 45 transport tests with three ignored. |
| `cargo +<toolchain> test --locked --offline --lib <filter>` | Both passed protocol 41, M5 wrappers 63, M5 native four, M6 native capability three, and M7 watchdog/workload/recovery/prolonged/limits 3/2/4/3/5. The discovery filter with the registry test excluded passed 12 and the capability filter passed 21. |
| `cargo +<toolchain> test --locked --offline --doc --all-features` and `doc --locked --offline --no-deps --all-features` | Three doctests and warning-denied Rustdoc passed on each toolchain. |
| Synthetic launcher and guard checks | With `SOUNDPAD_M8_SYNTHETIC_ONLY=1` and the bound build revision and toolchain, built the two test targets using `test --locked --offline --no-run --lib --test soundpad_live --message-format=json`. `python -B scripts/test_m8_live.py --integration <exe> --legacy <exe> --toolchain <version>` passed eight tests on each toolchain. This includes seven denied subprocess scenarios for each of eight selectors and attestation of both synthetic binaries before supplying a grant. No live connector marker was observed. |
| `cargo +<toolchain> package --list --locked --offline --allow-dirty` and `package --locked --offline --allow-dirty` | Both passed. The package contains 77 entries and 70 Rust files. The only new entry is `src/test_support/live_gate.rs`, linked by the library under test configuration. The integration target, launcher, fixtures, and evidence are outside the existing include set. Cargo reports the integration target is excluded from the archive. |

Earlier unfiltered all-targets invocations ran the existing HKEY cleanup test before its native calls were identified. That test opens and closes read-only HKCU test keys. It performs no registry writes and makes no Soundpad association checks. The final all-targets and discovery commands exclude that test to respect the registry-operation boundary. Full unfiltered qualification remains outstanding within that boundary. No Soundpad connection, registry mutation, installation, or monitoring run occurred.

The local `cargo-deny`, Actionlint, and PowerShell 7 commands were unavailable. Their gates and the historical monitoring procedure remain in force. No substitute scanner or linter was used.

## Independent review

The independent local reviewer inspected all eight connector entry points, exact-argument and grant checks, mutation separation, bounded child lifecycle, diagnostic privacy, the evidence commit, and package and production scope. The reviewer independently checked the 18 evidence checksums, 26 anchors, 15 source mappings, and the aliased process and chronology across preflight and invocation records.

The review found a settlement attribution gap. A child could emit a settlement marker without evidence that its one authorized test had run. The launcher now requires a complete bounded capture, delivered grant, the exact single selector, and the cleanup marker. Synthetic fixtures cover zero and wrong selectors, correctly selected post-error shutdown, and termination without settlement. The review also identified exceptional metadata-process drain risk and a toolchain attribution ambiguity. Git and PowerShell metadata use bounded supervision, and the docs describe the embedded toolchain label as a build declaration. The legacy probe cross-reference now points to the gated launcher. The reviewer rechecked those corrections and the compile-time synthetic-only interlock. No material finding remained open.

## Hosted qualification and remaining scope

After separate authorization, push the exact local harness head and open a draft PR against main. Run the unchanged Windows, Ubuntu, macOS, and dependency-policy jobs, record head and tree, and retain the Windows denied-only supervisor and artifact checks with the reviewed head. The hosted jobs receive no live grant. A new live run, merge, publication, or registry action requires its own authorization.

Full P01 and XML framing, P02–P14, the remaining I-case and profile subcases, both standalone profiles, large real responses, live recovery and sustained resource qualification remain open. M7 XML performance remains inconclusive and the greater-than-15% p95 review threshold applies. Retain the L48, L49 and t17 attribution investigations, manual monitoring, deferred fuzzing and external profiling, and all M7–M10 gates. All four registry sources remain `SourceUnqualified`. ADR 0002 remains provisional.
