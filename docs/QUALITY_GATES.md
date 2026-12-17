# Quality gates

Status for M0 and later milestones is recorded in [PLANS.md](../PLANS.md) and [ROADMAP.md](ROADMAP.md). Release criteria below are proposed engineering gates. Commands referring to a Cargo package or test target apply when the owning milestone introduces it.

## M0 gates

- **Inventory and scope.** All 18 requested Markdown files exist plus the two ADRs. Confirm the baseline contains documentation only.
- **Provenance and coverage.** Trace vendor claims to primary sources, label source observations, and reconcile 53 wire names and 58 forms against the Java reference. Check unique form and test IDs, JS coverage, and all related probe references. Log unsupported or unknown facts.
- **Architecture.** Review the lifecycle, transport boundary, security and discovery assumptions, and model/error consistency. Record independent reviewer findings and disposition. Verify links, Markdown tables, whitespace, and cross-document references.
- **Handoff.** Record actual verification commands, unexecuted tests and acceptance status. Human approval gates M1.

## M1 local verification

Use the Rust toolchain pinned in [rust-toolchain.toml](../rust-toolchain.toml) or pass `+1.100.1` explicitly to Cargo. In the shell used for rustdoc and documentation tests, set `RUSTDOCFLAGS` to `-D warnings`.

```text
cargo metadata --no-deps --format-version 1
cargo fmt --all -- --check
cargo check --locked --all-targets --all-features
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo test --locked --all-targets --all-features
cargo test --locked --doc
cargo doc --locked --no-deps --all-features
cargo package --list
git diff --check
cargo +1.88.0 check --locked --all-targets --all-features
cargo +1.88.0 test --locked --all-targets --all-features
cargo +1.88.0 test --locked --doc
cargo deny --locked check
```

Record the package listing and inspect it for credentials, build outputs, temporary material, and unnecessary files. For an authorized review of local uncommitted changes, use `cargo package --list --allow-dirty --locked` if the ordinary listing rejects the dirty tree. When Git has no usable comparison base, supplement `git diff --check` with a read-only comparison against a preserved pre-edit baseline, including all new files. Phases before the first public API can legitimately have zero unit or doc test cases.

## M1 GitHub Actions gates

The [CI workflow](../.github/workflows/ci.yml) configures Ubuntu 24.04 x64, Windows Server 2025 x64, and macOS 15 ARM64 native jobs. Each runs metadata, formatting, compilation, Clippy, unit/test targets, doc tests and Rustdoc on Rust 1.100.1, then compilation and test commands with Rust 1.88.0. The Linux audit job runs cargo-deny 0.22.3 against the locked dependency graph. [GitHub-hosted runners](https://docs.github.com/en/actions/reference/runners/github-hosted-runners)

The workflow grants read-only repository contents, pins checkout to its full commit, disables credential persistence, and cancels superseded runs. The M1 implementation gate requires local evidence and independent review. Full M1 acceptance also requires actual native-runner logs from all three platforms. [Milestone evidence](../PLANS.md)

## M2 local verification

M2 retains all M1 local gates (`cargo metadata`, `cargo fmt --all -- --check`, `cargo check`, `cargo clippy -- -D warnings`, `cargo doc` with `RUSTDOCFLAGS=-D warnings`, Rust `1.88.0` MSRV checks, `cargo deny --locked check`, `cargo package --list --locked`, `actionlint`, and `git diff --check`) and adds non-zero verification of `cargo test --locked protocol` alongside `cargo test --locked --all-targets --all-features` and `cargo test --locked --doc`. Actual M2 run outputs are recorded in [PLANS.md](../PLANS.md) and [M2 protocol review](reviews/M2_PROTOCOL_REVIEW.md).

## M3 local verification

M3 retains all M1/M2 local gates across Rust `1.100.1` and MSRV Rust `1.88.0`, adds `cargo test --locked transport` (covering portable source-policy lexical auditing, checked monotonic deadlines, `ResponseAccumulator` budget checks, redacted `TransportError` tests, and Windows fake-pipe tests including subprocess-isolated handle baseline and impersonation checks), enforces zero warnings with `RUSTFLAGS="-D warnings"` and `RUSTDOCFLAGS="-D warnings"`, verifies zero dependency-policy exceptions on `windows-sys` `0.101.0` via `cargo-deny 0.22.3 --locked check`, and records an independent review of all `unsafe` Win32 FFI, ownership, cancellation, and framing paths in [M3 Windows transport review](reviews/M3_WINDOWS_TRANSPORT_REVIEW.md).

## M4 local verification

M4 retains all M1–M3 local gates across Rust `1.100.1` and MSRV Rust `1.88.0` (`RUSTFLAGS="-D warnings"`, `RUSTDOCFLAGS="-D warnings"`), verifies explicit nonzero execution of `cargo test --locked lifecycle` (`48` runnable plus `1` ignored test on Windows, and `34` portable tests on Linux/macOS) alongside `cargo test --locked --doc --all-features` (`3` doctests) and `cargo test --locked --all-targets --all-features`, verifies zero dependency-policy exceptions on `tokio` `1.54.1` via `cargo-deny 0.22.3 --locked check`, preserves zero `unsafe` edits outside M3's audited FFI boundary ([ADR 0003](adr/0003-unsafe-win32-boundary.md) / [ADR 0004](adr/0004-async-client-ownership-and-commitment.md)), and records independent concurrency, teardown, cancellation, deadline, response-commitment, and native-settlement review findings in [M4 client lifecycle review](reviews/M4_CLIENT_LIFECYCLE_REVIEW.md). New lifecycle regressions are `L41`–`L56`. Windows transport scenario `T29` and two absolute-deadline conversion tests cover settlement and native clock boundaries.

## M5 local and hosted verification

Retain the M1–M4 gates. Run `cargo test --locked m5_wrappers` with a nonzero suite on every supported platform and verify W-01 through W-58. Windows also runs `cargo test --locked m5_native` over isolated message-mode pipes. Keep existing lifecycle and unsafe-source audit cases. Record both toolchains, explicit doctests, warning-denied compile/Clippy/Rustdoc, pinned formatting, dependency policy, Actionlint, package inventory and offline package verification, and Git diff checks. Retain the current workflow and verify its native platform jobs during later hosted qualification. Independent review covers method mapping, version and edition contracts, redaction, memory bounds, and M4 ownership and lifecycle preservation. [M5 review](reviews/M5_PUBLIC_API_REVIEW.md)

## Release gates

| Gate | Measurable requirement | Evidence |
| --- | --- | --- |
| API and platform | All 58 documented forms implemented and passing their portable fixtures. All I-cases have qualified evidence or documented vendor-confirmed edition restrictions. Every claimed OS/architecture has passing build and test evidence at the supported Rust/toolchain floor. | Matrix reconciliation, portable CI, Windows CI and real-Soundpad support table |
| Framing, recovery and concurrency | Fake-pipe tests pass boundary, partial, cancellation, and disconnect cases. A repeated 1,000-call mix across clones produces zero misattributed responses. In 100 injected disconnect/recovery cycles, zero dispatched mutations replay and SDK-owned handles/tasks return to baseline before the next recovery epoch. | Deterministic CI results and release-candidate run logs |
| Resource bounds | Request, queue, response and XML limits tested below, at, and beyond their caps. Confirm queued payload limits, bounded parser/model use, and that over-budget input stops processing without panic. Record baseline benchmarks and require a review of any >15% p95 regression on the same harness. | Cap tests, allocation/handle evidence, benchmark reports |
| Safety, advisories and license | Zero known critical/high defects and zero unresolved exploitable security vulnerabilities. Review resolved dependencies and license notices, and independently approve every unsafe I/O path. Preserve results and rejected exceptions. | `cargo deny check`, manual RustSec triage, license manifest, and independent code review record |
| Docs and SemVer | Every public item documented. Examples executed or explicitly gated by platform. Review behavior compatibility, edition limitations, and the warning-free public docs build. | `cargo test --locked --doc` and `cargo doc --locked --no-deps --all-features` with rustdoc warnings treated as errors |
| Reproducible release | Build and package the same clean revision twice from pinned inputs on a declared reference target, with documented path normalization. Compare archive inventory and content hashes and comparable built artifact hashes. Resolve mismatches before calling the release reproducible. | Toolchain versions and dependency lock record, `cargo package --list`, `cargo package --locked`, `cargo publish --dry-run --locked`, and SHA-256 comparison |
| Release authorization | Verify maintainer approval, publication route, current name availability and executable integration evidence. Publish only with explicit authorization. | Maintainer approval, final version and tag, registry confirmation after authorized publication |

Run `cargo fmt --all -- --check`, `cargo clippy --locked --all-targets --all-features -- -D warnings`, `cargo check --locked --all-targets --all-features` and the relevant [test commands](TESTING.md). Treat a missing runner, ready-to-test paid edition, or untested boundary condition as evidence still owed for a supported claim. Document known lower-severity limitations with workaround and follow-up where appropriate.

## M6 local verification

Retain all M5 gates and current CI platforms. Run the [named M6 filters](TESTING.md#m6-discovery-and-capability-suites), locked all-target check and tests, explicit doctests and warning-denied Rustdoc on both toolchains. Preserve pinned fmt, default Clippy with warnings denied, protocol, transport, lifecycle and M5 filters, unsafe source audit, cargo-deny, Actionlint, locked package inventory and offline package verification. Inspect the final changes and verify the existing pipe FFI files and dependency lockfile. Keep fixture, hosted and live evidence separate. Any L48 occurrence requires investigation and maintainer disposition. [Independent review](reviews/M6_DISCOVERY_CAPABILITIES_REVIEW.md)

## M7 synthetic engineering gates

Retain the full M6 gates. Execute the five M7 filters on their supported platforms and both accepted toolchains. Require all three 1,000-call mixes with exact reply and write ledgers, successful 100-cycle recovery and exact owned lifecycle quiescence and native process-handle baseline before replacement. Preserve every L48, `t17`, L31 and L57–L63 assertion. Run the historical stress script and confirm each suite and iteration count. Review sanitizer and profiling evidence separately when those tools receive authorization. Retain the existing performance threshold and all live release gates. [M7 test commands](TESTING.md#m7-synthetic-qualification)

## M8 compatibility qualification

Retain all M7 and earlier gates. Run the offline M8 library and integration targets on both toolchains. Check every query ID and each mutation group against the [matrix](API_COVERAGE.md). Verify package contents and build the extracted package separately from repository-only integration tests. Keep Python fixtures and live probes out of ordinary CI. Verify the offline manifest and the [independent baseline and cleanup plan for the authorized profile](M8_LAB.md) before any authorized populated run. Bind each observation to its exact source and profile. Stop on the first unexpected result. Hosted draft CI, synthetic controls and the [limited Steam observations](M8_COMPATIBILITY.md) do not establish full M8 or release acceptance.
