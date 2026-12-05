# Repository instructions

## Mission and sources

- Build an independent, typed Rust SDK for Soundpad's documented Remote Control API. Keep the desktop UI, process management, audio engine, drivers, and licensing automation outside the SDK.
- Read [PLANS.md](PLANS.md) and the active milestone in [ROADMAP.md](docs/ROADMAP.md) first. Before changing behavior, read the relevant specifications and ADRs from [ARCHITECTURE.md](docs/ARCHITECTURE.md).
- Use Leppsoft's API page, reference Javadoc, and changelog as the protocol authority. Cite source observations and runtime evidence distinctly. Record conflicts and open questions in the owning specification.

## Engineering and review

- Prefer idiomatic Rust, explicit resource ownership, narrow visibility, and typed errors. Document public errors and cancellation. Handle fallible input without panicking.
- Use the pinned stable toolchain, rustfmt and default Clippy with warnings denied. Keep public docs warning-free. Test the documented MSRV separately and review compatibility before raising it.
- Keep the codec and models portable and the Windows transport private. Follow the dispatch, limit, and replay contracts in [CONNECTION_LIFECYCLE.md](docs/CONNECTION_LIFECYCLE.md). Justify dependency additions in [DEPENDENCIES.md](docs/DEPENDENCIES.md).
- Validate command arguments, bound queued and received data, and redact diagnostics. Document the safety contract for any FFI and obtain independent review. Follow [SECURITY.md](SECURITY.md).
- Add tests for new behavior and regressions that existing tests would miss. Run the applicable [quality gates](docs/QUALITY_GATES.md) and record actual commands and outcomes. Report tests that require Soundpad separately.
- Keep code, matrix rows, tests, and docs aligned when protocol behavior changes. Cite primary sources and label provisional conclusions.
- Inspect status and the diff, preserve user changes, and avoid destructive Git operations. Commit, push, publish, and change release state only with authorization. Obtain independent review for release and framing, cancellation, or unsafe-code changes.

## Definition of done

Every deliverable, applicable gate, and review finding has evidence or an identified blocker. Report the milestone and outcome, changed files, verification executed and results, and open decisions or remaining risks. Stop at the authorized milestone.
