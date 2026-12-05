# Execution and evidence

## M0 execution record

1. Inspect the repository. Pin and review the vendor sources, Java examples, Node client, Windows IPC and Rust documentation, and relevant published libraries.
2. Inventory wire forms, reconcile evidence, assign tests to unresolved behaviors, and document the SDK architecture and roadmap.
3. Cross-check files, anchors, matrix IDs, and the error and lifecycle contracts. Obtain a separate architecture review and close its findings.
4. Hand M0 to the user. M1 begins only after human approval.

The user selected current Soundpad 4.x as the release target and a separate Codex agent for the independent M0 architecture review.

## Evidence and milestone handoff

Static evidence lives in [RESEARCH.md](docs/RESEARCH.md) and [UPSTREAM_AUDIT.md](docs/UPSTREAM_AUDIT.md). Matrix counts and test references live in [API_COVERAGE.md](docs/API_COVERAGE.md). The [roadmap](docs/ROADMAP.md) defines milestone exit gates, and [quality gates](docs/QUALITY_GATES.md) defines the required evidence.

Use **verified**, **pending**, **blocked**, and **planned** for checks. Record the revision or document set, date, test or command, result, and limitations. Real-Soundpad testing starts with the framing gate and expands to the full matrix later. Benchmarks and production-readiness checks remain planned.

### M0 checks on 2026-12-05

| Check | Status and evidence |
| --- | --- |
| Workspace scope | Verified with `git status --short --untracked-files=all` and `rg --files --hidden -g '!.git'`. The delivery contains 18 requested documents and two ADRs. |
| Markdown and traceability | Verified with a Python stdlib check run as `python -` from the workspace. It checked the required file set, UTF-8, headings, local links and anchors, table widths, trailing whitespace, matrix IDs and probe references. |
| Java and Node inventory | Verified with `rg --no-filename` on matrix rows and a JavaScript comparison of the retrieved upstream source. Java and Node matched the matrix on all 58 name-and-arity combinations, with 53 unique names. Java version sections matched the minimum RC column. Purpose, parameter and response labels also received a static source review. |
| Independent critical review | Verified by a separate Codex agent. Findings and dispositions are below. The reviewer rechecked the amendments and closed the review with no remaining M0 documentation blockers. |
| Windows IPC, Soundpad and benchmarks | Planned. No SDK code or runtime fixtures were executed. Native framing and cleanup remain M3 gates and release compatibility remains an M8 gate. |
| M1 authorization | Pending human review. Recommended M1 task is to create the standalone Cargo library foundation, confirm metadata and MSRV, and establish platform CI and review gates. |

### Independent review dispositions

- M3 now requires native ownership to survive runtime teardown, worker abort, and panic. P09 separates completion-safety checks from the M4 client dispatch and replay tests. [Framing decision](docs/adr/0002-response-framing.md)
- Admission now reserves queue capacity before allocating a command buffer. The worker rechecks the deadline before dispatch. [Lifecycle](docs/CONNECTION_LIFECYCLE.md)
- The transport now requires explicit Windows QoS and specifies what to do with observable unsolicited replies. Possible local endpoint impersonation and reply ambiguity remain part of the tested threat boundary. [Security policy](SECURITY.md) · [Framing decision](docs/adr/0002-response-framing.md)
- The review clarified lexical path validation and the separate icon limit, and corrected the disk-removal and numeric-flag evidence in the matrix. M7 now exits on its own reliability and safety gates. [Platform](docs/PLATFORM_SUPPORT.md) · [Architecture](docs/ARCHITECTURE.md) · [Matrix](docs/API_COVERAGE.md) · [Roadmap](docs/ROADMAP.md)

## M1 execution plan

The user approved M0 at the documentation level and approved this milestone's implementation. Before editing, copy the 20-file M0 baseline into a temporary directory and verify each copy by SHA-256. Keep the copy outside the repository for an accurate independent diff.

1. Create the standalone, unpublished `soundpad-sdk` 0.1.0 package, MIT license, pinned toolchain, versioned lockfile, and minimal documented library.
2. Install the approved exact Rust toolchains and cargo-deny. Configure the dependency policy and native CI matrix.
3. Verify locally with the pinned development toolchain and MSRV. Inspect the package inventory, M0 documentation counts and links, and changed files against the baseline.
4. Obtain the independent engineering review, resolve findings, repeat affected checks, and report implementation, local verification, and CI acceptance independently.

### M1 version policy

The earliest Rust 2024 toolchain is 1.85.0. M1 declares Rust **1.88.0** to leave room for the dependency candidates considered in M0. The reviewed versions of Tokio and Windows bindings list 1.85, quick-xml lists 1.86, and the planned proptest dev tooling lists 1.88. The crate is dependency-free at M1. This floor accommodates current library plans while keeping downstream applications free to select their framework and compiler. [Rust 2024 edition guide](https://doc.rust-lang.org/stable/edition-guide/rust-2024/index.html) · [Cargo MSRV guidance](https://doc.rust-lang.org/cargo/reference/rust-version.html) · [crates.io index](https://github.com/rust-lang/crates.io-index)

Development and CI use exact stable Rust **1.100.1**. The MSRV remains a separate compatibility promise that compilation and tests exercise explicitly on 1.88.0. Check downstream and target impact before raising it, document the change and its SemVer implications, and prefer a compatible dependency update when it meets security and feature needs. The scanner runs independently of the SDK's MSRV. [Rust 1.100.1 release](https://blog.rust-lang.org/2026/11/27/Rust-1.100.1/)

### M1 verification on 2026-12-05

Host is Windows 11 Pro 25H2 x64, build 26200.9974, with MSVC toolchain installation 17.14.37906.3. Development used rustc 1.100.1 (`20ddd0171`), Cargo 1.100.1 (`3acc79c0c`), rustfmt 1.11.0-stable and Clippy 0.1.100. The independent MSRV checks used rustc 1.88.0 (`6b00bc388`) and Cargo 1.88.0 (`873a06493`). Rustup still lists `stable-x86_64-pc-windows-msvc` as the global default and selects 1.100.1 in this repository. GitHub CLI 2.106.0 is installed. The repository has no commits and no remotes.

| Check | Status and evidence |
| --- | --- |
| Lockfile | Passed. Generated v4 with `cargo +1.88.0 generate-lockfile --offline`. Both toolchains accepted the same file under `--locked`. The entire graph is one package and zero dependencies. |
| Development checks | Passed. Ran `cargo metadata --no-deps --format-version 1`, `cargo fmt --all -- --check`, `cargo check --locked --all-targets --all-features`, `cargo clippy --locked --all-targets --all-features -- -D warnings`, `cargo test --locked --all-targets --all-features`, `cargo test --locked --doc` and `cargo doc --locked --no-deps --all-features`. Rustdoc used `RUSTDOCFLAGS=-D warnings`. The unit and doctest harnesses ran zero cases. |
| MSRV checks | Passed. Ran `cargo +1.88.0 check --locked --all-targets --all-features`, `cargo +1.88.0 test --locked --all-targets --all-features` and `cargo +1.88.0 test --locked --doc` with an isolated target directory and rustdoc warnings denied. The two test harnesses ran zero cases. |
| Dependency policy | Passed with an expected warning. `cargo deny --version` confirmed 0.22.3. `cargo deny --locked check` passed advisories, bans, licenses, and sources against RustSec revision `7720381ba9643c278c87f0a39c94c5e129d1522d`. The approved Apache-2.0 allowance is unused by the current MIT-only graph. |
| Package contents | `cargo package --list` rejected the uncommitted package files. `cargo package --list --allow-dirty --locked` passed. `cargo package --allow-dirty --locked --offline` built the local archive and verified it by compiling the unpacked crate. Both successful commands warned that origin URLs are absent. Python's `tarfile` inspection confirmed the actual archive contains exactly `CHANGELOG.md`, `Cargo.lock`, `Cargo.toml`, generated `Cargo.toml.orig`, `LICENSE`, `README.md`, and `src/lib.rs`. Publication is disabled in both archived manifests. |
| Git and M0 | Passed. `git diff --check` returned zero. With everything untracked, also used Git no-index whitespace checks for eight changed and ten new files against the recovered baseline or `/dev/null`. Verified 20 original documents, 53 wire command names, 58 argument forms, 116 command test IDs, 14 probes, and 112 local documentation links and anchors. |
| Workflow | Passed static validation with Actionlint 1.7.12. Execution on GitHub-hosted Windows, macOS, and Linux runners remains pending. |
| Independent review | Completed. No Critical, High or Medium findings. The source allowlist finding was resolved and the package list and unpacked build passed again. [M1 engineering review](docs/reviews/M1_ENGINEERING_FOUNDATION_REVIEW.md) |

The initial pre-edit copy was verified against all 20 source files by SHA-256. That shell's isolated temporary directory became inaccessible to later shells, including an escalated relocation attempt. Restored the 14 previously captured documents from the original read-only text and copied the six untouched documents into the ignored `target/m1-review-baseline` directory for review. The comparison therefore verifies pre-edit text and scoped changes. The original byte snapshot is unavailable.

**M1 implementation is complete.** Local verification and independent review are complete with the outcomes above. Hosted CI execution and the full M1 exit gate remain pending. M2 requires explicit human approval.

## M1.1 repository and hosted CI qualification

The maintainer accepted the M1 implementation and independent review and selected `beaterlabs` as the owner of the private repository. The local `main` branch was unborn with no remote at preflight, and its repository-local author configuration used the selected account's GitHub noreply identity.

### Pre-commit audit

The initial inventory contains 30 reviewed UTF-8 text files. The credential and personal-path scan flagged no candidates. The inventory review found no raw protocol captures, private configuration, downloaded third-party source or binaries, editor residue, unexpectedly large files, or build outputs among the intended paths. The ignored `target/` contains the preserved review baseline, pinned verification tools, and local packages. The M0 sources and attributions remain intact. Verified all 20 original Markdown documents, 53 wire command names, 58 argument forms, 116 command test IDs, and 14 probe IDs. The API matrix, protocol register, and ADRs still match the recovered M0 baseline.

On the local Windows x64 host, the M1 development checks, explicit Rust 1.88.0 checks, cargo-deny 0.22.3, and Actionlint 1.7.12 passed again. The crate remains dependency-free and publication is disabled. Cargo-deny reported the existing unused Apache-2.0 allowance warning. The initial package check built and verified the seven-file archive and identified 19 README links to files outside the archive. These now point to the matching source paths in the private repository. The package still includes the license and changelog referenced by relative links.

GitHub verified the owner, private visibility, and `main` default branch for [beaterlabs/soundpad-rs](https://github.com/beaterlabs/soundpad-rs). Cargo repository metadata and local `origin` use the verified URL. The hosted acceptance gate requires a completed CI run with results for all three runner environments.

### Local verification and package inventory

The checks in the [M1 verification record](#m1-verification-on-2026-12-05) were repeated on 2026-12-05. Metadata, rustfmt, development compilation, Clippy, test and doctest commands, and Rustdoc passed on Rust 1.100.1. Explicit locked compilation, tests, and doctests also passed on Rust 1.88.0. Rustdoc warnings were denied. cargo-deny 0.22.3 passed advisories, bans, licenses, and sources. Actionlint 1.7.12 passed. Each of the 30 staged blobs matched its audited working file and `git diff --cached --check` passed.

After committing, `cargo package --list --locked` and `cargo package --locked --offline` passed. The unpacked package compiled. The inspected archive contains `Cargo.toml`, `Cargo.toml.orig`, `Cargo.lock`, `LICENSE`, `README.md`, `CHANGELOG.md`, `src/lib.rs`, and Cargo's generated `.cargo_vcs_info.json`. Package metadata uses the verified repository URL, both manifests set `publish = false`, and the archive contains zero runtime dependencies. The README's source-only links use canonical GitHub paths, and its relative license and changelog links resolve inside the archive.

### Hosted qualification

GitHub confirmed that `main` pointed to the reviewed root commit `5f7ff14d261a0d75239e7a2eb5e781b678e3b986` after the push. CI run 47521286238 tested that SHA and concluded **success** on 2026-12-05. Runner setup logs supplied the operating systems and image versions below. The Rust compiler host output supplied the architectures. [Baseline commit](https://github.com/beaterlabs/soundpad-rs/commit/5f7ff14d261a0d75239e7a2eb5e781b678e3b986) · [Completed baseline run](https://github.com/beaterlabs/soundpad-rs/actions/runs/47521286238)

| Job | Observed runner | Result |
| --- | --- | --- |
| Windows | Windows Server 2025 Datacenter 10.0.26100, `x86_64-pc-windows-msvc`, image `windows-2025-vs2026` version `20261129.326.1` | Development and MSRV checks passed. [Job](https://github.com/beaterlabs/soundpad-rs/actions/runs/47521286238/job/145678012977) |
| Linux | Ubuntu 24.04.5 LTS, `x86_64-unknown-linux-gnu`, image `ubuntu-24.04` version `20261129.29.1` | Development and MSRV checks passed. [Job](https://github.com/beaterlabs/soundpad-rs/actions/runs/47521286238/job/145678012885) |
| macOS | macOS 15.8.2 build `24H232`, `aarch64-apple-darwin`, image `macos-15-arm64` version `20261130.0572.1` | Development and MSRV checks passed. [Job](https://github.com/beaterlabs/soundpad-rs/actions/runs/47521286238/job/145678012870) |
| Dependency policy | Ubuntu 24.04.5 LTS, image `ubuntu-24.04` version `20261129.29.1` | Pinned cargo-deny 0.22.3 passed advisories, bans, licenses, and sources. The approved Apache-2.0 allowance was unused on the current graph. [Job](https://github.com/beaterlabs/soundpad-rs/actions/runs/47521286238/job/145678012691) |

All three Rust jobs reported rustc 1.100.1 (`20ddd0171`) and Cargo 1.100.1 (`3acc79c0c`) for development, and rustc 1.88.0 (`6b00bc388`) and Cargo 1.88.0 (`873a06493`) for the MSRV. Metadata, formatting, compilation, Clippy, unit and doc test commands, and Rustdoc succeeded. The test harnesses ran zero cases. The workflow used checkout revision `3d3c42e5aac5ba805825da76410c181273ba90b1` with credential persistence disabled. All setup logs reported read-only contents and metadata permissions.

### Repository protection and acceptance

GitHub reports `main` as unprotected. The protection and ruleset APIs returned HTTP 403 with a plan restriction. Private vulnerability reporting was unavailable. Repository defaults grant read-only workflow permissions and disallow workflow PR approvals. Use pull requests with independent review, check all four CI jobs before merging, prohibit force pushes and deletion of `main` by policy, and use the maintainer's private reporting channel. If branch protection becomes available, enforce those merge and branch safeguards on GitHub. [GitHub branch protection availability](https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/managing-protected-branches/about-protected-branches)

**M1 acceptance passed on the reviewed baseline.** The existing independent review has no unresolved Critical or High findings. The hosted jobs required no corrective implementation changes. The evidence update contains documentation only and uses the same CI on `main`. M2 requires separate authorization. [Independent M1 review](docs/reviews/M1_ENGINEERING_FOUNDATION_REVIEW.md) · [Main branch CI history](https://github.com/beaterlabs/soundpad-rs/actions/workflows/ci.yml?query=branch%3Amain)

## M2 execution and verification

Branch `feat/m2-protocol` implements the portable M2 protocol core, domain models, redacted protocol errors, bounded event-based XML parser, and test/property harness (`36` suites at `39189cf`, expanded to `37` suites for the maintainer remediation) starting from accepted baseline `8c35a5d582efb734987e1a7cc8fe2a2ae6b6106e` (`main`, CI run `47521722124`). Public exports remain unchanged (`src/lib.rs` exposes zero `pub` items during M2); protocol, model, and error modules stay crate-private under `#![forbid(unsafe_code)]`, `#![warn(missing_docs)]`, and `publish = false`.

- **Command and schema coverage:** Implemented all 53 unique wire names and 58 documented argument forms (`RC-01`..`RC-58`, `U-01`..`U-58`), exact reference casing and delimiters (including comma-without-space formatting in `GetSoundlist(from,to)`), shared non-allocating request preflight/encoding (`64 KiB` default cap), command-specific response parsing (`16 MiB` default cap), and `quick-xml` streaming XML validation with depth (`64`), element (`100_000`), attribute (`32`), cumulative decoded logical field (`64 KiB`), decoded icon payload (`2 MiB`), model memory (`32 MiB` checked budget, not process RSS), and cooperative deadline checks (`ParseControl`). Unresolved vendor questions remain governed by `P01`..`P14` and `I-01`..`I-58` without fabricating live Soundpad fixtures.
- **Dependencies verified:** Added normal `quick-xml` `0.42.0` (`default-features = false`, resolving transitive `memchr` `2.8.3`) and dev-only `proptest` `1.12.0` (`default-features = false`, `std`, resolving 15 transitive test-graph crates; 19 total packages in `Cargo.lock` including `soundpad-sdk` with zero duplicate crate versions). All resolved packages satisfy `MIT` licensing with zero exemptions in [deny.toml](deny.toml).
- **Independent review:** Recorded in [M2 independent protocol implementation review](docs/reviews/M2_PROTOCOL_REVIEW.md). Initial findings (0 Critical, 0 High, 3 Medium, 2 Low, 5 Informational) and M2.1 pre-push follow-up (`ApplicationStatusKind::Unknown` plus all 12 security/resource bounds and verification wording) were verified by isolated reviewer `faebe258-7ea6-447e-988a-d1e5bfe3e2cb` with zero remaining Critical, High, Medium, or Low defects. External Codex CLI was unavailable in the workspace sandbox (`Access is denied`).
- **Local verification (2026-12-05 on Windows x64, revision `39189cf4422fdd9cc49555504ed2d28df230a56b`):**
  - **Development toolchain (`rustc 1.100.1` / `cargo 1.100.1`, `RUSTFLAGS="-D warnings"`, `RUSTDOCFLAGS="-D warnings"`):** Passed `cargo metadata --locked --format-version 1`, `cargo fmt --all -- --check`, `cargo check --locked --all-features`, `cargo clippy --locked --lib -- -D warnings`, `cargo clippy --locked --all-targets --all-features -- -D warnings`, `cargo test --locked protocol` (`36 passed; 0 failed; 0 ignored`), `cargo test --locked --all-targets --all-features` (`36 passed; 0 failed; 0 ignored`), `cargo test --locked --doc --all-features` (`0` doctests), and `cargo doc --locked --no-deps --all-features`.
  - **MSRV toolchain (`rustc 1.88.0` / `cargo 1.88.0`, `RUSTFLAGS="-D warnings"`):** Passed `cargo +1.88.0 check --locked --all-targets --all-features`, `cargo +1.88.0 test --locked --all-targets --all-features` (`36 passed; 0 failed; 0 ignored`), and `cargo +1.88.0 test --locked --doc --all-features` (`0` doctests). Clippy and Rustdoc gates execute on development Rust `1.100.1` matching `.github/workflows/ci.yml`; `cargo-clippy` is unavailable on the local `1.88.0` toolchain.
  - **Policy, workflow, and packaging checks:** `cargo-deny 0.22.3` (`--locked check`: `advisories ok, bans ok, licenses ok, sources ok`, retaining the `Apache-2.0` unmatched-allowance warning in `deny.toml`), `actionlint 1.7.12` (workflow runners remain `ubuntu-24.04`, `windows-2025`, and `macos-15`), `git diff --check`, and `cargo package --locked --offline` (`24 files, 251.3KiB (45.6KiB compressed)`).
- **Hosted PR CI qualification ([Pull request #1](https://github.com/beaterlabs/soundpad-rs/pull/1) · [Run `47530124391`](https://github.com/beaterlabs/soundpad-rs/actions/runs/47530124391)):** Qualified full implementation commit `39189cf4422fdd9cc49555504ed2d28df230a56b` (building on initial M2 commit `fb09332a19d7372a567efbf130cf7988dea4867c`) on 2026-12-05 with all four required jobs concluding **success** and identical `36 passed; 0 failed; 0 ignored` unit/property results + `0` doctests across both Rust `1.100.1` (`20ddd0171` / Cargo `3acc79c0c`) and MSRV Rust `1.88.0` (`6b00bc388` / Cargo `873a06493`):

| Job | Observed runner and architecture | Observed result |
| --- | --- | --- |
| `Rust (windows-2025)` | Microsoft Windows Server 2025 `10.0.26100` Datacenter, `x86_64-pc-windows-msvc`, image `windows-2025-vs2026` (`20261129.326.1`) | Passed dev (`1.100.1`: `metadata`, `fmt`, `check`, `clippy`, `36/36` tests, `0` doctests, `rustdoc`) and MSRV (`1.88.0`: `check`, `36/36` tests, `0` doctests) in `1m19s`. [Job](https://github.com/beaterlabs/soundpad-rs/actions/runs/47530124391/job/145705200928) |
| `Rust (ubuntu-24.04)` | Ubuntu `24.04.5` LTS, `x86_64-unknown-linux-gnu`, image `ubuntu-24.04` (`20261129.29.1`) | Passed dev (`1.100.1`: `metadata`, `fmt`, `check`, `clippy`, `36/36` tests, `0` doctests, `rustdoc`) and MSRV (`1.88.0`: `check`, `36/36` tests, `0` doctests) in `58s`. [Job](https://github.com/beaterlabs/soundpad-rs/actions/runs/47530124391/job/145705200916) |
| `Rust (macos-15)` | macOS `15.8.2` build `24H232`, `aarch64-apple-darwin`, image `macos-15-arm64` (`20261130.0572.1`) | Passed dev (`1.100.1`: `metadata`, `fmt`, `check`, `clippy`, `36/36` tests, `0` doctests, `rustdoc`) and MSRV (`1.88.0`: `check`, `36/36` tests, `0` doctests) in `50s`. [Job](https://github.com/beaterlabs/soundpad-rs/actions/runs/47530124391/job/145705200651) |
| `Dependency policy` | Ubuntu `24.04.5` LTS, image `ubuntu-24.04` (`20261129.29.1`) | Verified `cargo-deny 0.22.3` SHA-256 and ran `cargo +1.100.1 deny --locked check`: `advisories ok, bans ok, licenses ok, sources ok` (`Apache-2.0` unused allowance warning in `deny.toml`) in `19s`. [Job](https://github.com/beaterlabs/soundpad-rs/actions/runs/47530124391/job/145705200994) |

- **Maintainer remediation & final verification (2026-12-05):** Following maintainer inspection of `0bb1686e646f9a12e818cbcd33439570666bc3b5` (`47530520953`), `encode_command_into` and `encode_validated_into` were corrected to reject non-empty buffers with redacted `InputError::OutputBufferNotEmpty` and map `try_reserve_exact` failures to redacted `InputError::BufferReservationFailed`, independently verified with zero remaining defects by `faebe258-7ea6-447e-988a-d1e5bfe3e2cb` in [M2 independent protocol implementation review](docs/reviews/M2_PROTOCOL_REVIEW.md#m21-maintainer-inspection-remediation). Local verification re-passed across Rust `1.100.1` (`metadata`, `fmt --check`, `check`, `clippy --lib`, `clippy --all-targets` with `-D warnings`, `protocol` and `--all-targets` `37 passed; 0 failed; 0 ignored`, `0` doctests, `doc` with `RUSTDOCFLAGS="-D warnings"`), Rust `1.88.0` MSRV (`check`, `37 passed; 0 failed; 0 ignored`, `0` doctests with `RUSTFLAGS="-D warnings"`), `cargo-deny 0.22.3 --locked check`, `actionlint 1.7.12`, `git diff --check`, and `cargo package --locked --offline` (`24 files, 261.1KiB (47.5KiB compressed)`). Hosted CI verification for the resulting remediation commit is recorded on [Pull request #1](https://github.com/beaterlabs/soundpad-rs/pull/1).
- **Remaining limitations:** All protocol codecs pass synthetic `U-01`..`U-58` and bounded parser suites only; live Soundpad runtime behavior (`I-01`..`I-58` and probes `P01`–`P14` covering quoting/Unicode escaping, pipe modes, idle sentinels, status codes beyond `R-200`, XML schemas, negative seek, and trial caps) remains unverified until M3–M8. Named pipes, Tokio, FFI, and async `Client` APIs remain outside M2.
- **Acceptance status:** Local M2 implementation, maintainer remediation, independent protocol review, and hosted PR CI qualification are complete on `feat/m2-protocol`. Human acceptance and explicit merge authorization are required before merging PR #1 or beginning M3.
