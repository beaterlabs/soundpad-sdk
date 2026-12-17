# Soundpad Rust SDK

An independent Rust SDK for Leppsoft Soundpad's official Remote Control API. The SDK is intended for Windows desktop clients, with portable models, protocol logic, and tests. Applications can use it without depending on any desktop framework.

## Project status

**M8 compatibility testing is in progress.** All 58 documented forms have typed methods and offline tests. On Steam paid 4.0.35, the team has attempted 19 queries and 19 mutations, including failed and inconclusive cases. The 20 audio operations still need live testing. [Draft PR #12](https://github.com/beaterlabs/soundpad-sdk/pull/12) records the first release target of one paid Steam build on Windows 11 x64. Both standalone editions are deferred. No build is qualified for release.

**Use ASCII paths for file insertion**, including all directories. A Steam paid 4.0.35 test acknowledged a UTF-8 path but listed a different existing file. By default the three insertion methods reject non-ASCII paths locally. Only use `ClientConfig::with_verified_utf8_audio_paths()` after independently verifying request decoding on every peer the client or its clones could reach, including after reconnect. UTF-8 replies alone cannot establish this. [Live evidence](https://github.com/beaterlabs/soundpad-sdk/blob/d866a063a6d0c0022f5fc475ce30421a8a7ed147/docs/M8_LIVE.md#wrong-file-insertion)

The unpublished Cargo crate is `soundpad-sdk` 0.1.0, imported as `soundpad_sdk`. It uses Rust edition 2024, targets Rust 1.88.0 or newer (`1.100.1` pinned for development), and exposes a typed asynchronous `Client` with all 58 documented Remote Control forms, validated request types, redacted typed errors, and provisional structured results. The [API inventory](https://github.com/beaterlabs/soundpad-sdk/blob/main/docs/API_COVERAGE.md) lists every form, its minimum Remote Control version, and the evidence still needed for release. M6 adds explicit-path installation discovery and session capability snapshots. Registry discovery is fixture-backed and all four production sources remain disabled pending P14. Release hardening and full Soundpad qualification remain open. Normal dependencies are `quick-xml` (`0.42.0`), `tokio` (`1.54.1` with `rt`, `sync`, `time` — callers must supply an active Tokio runtime with `.enable_time()` enabled on Windows), and Windows-only `windows-sys` (`0.101.0`), plus dev-only `proptest` (`1.12.0`). [MIT license](LICENSE) · [Changelog](CHANGELOG.md)

## Development

From the checkout root, use rustup and Cargo. `rust-toolchain.toml` selects Rust 1.100.1 with rustfmt and Clippy. These commands work without Soundpad. The integration target keeps live operations disabled by default.

```sh
cargo check --locked --all-targets --all-features
cargo test --locked --lib m8
cargo test --locked --test soundpad_live
cargo test --locked --doc --all-features
```

To check for identity changes after reconnect, run `cargo test --locked --lib replacement_identity_mismatch_stops_recovery`. For the minimum supported Rust version, install `rustup toolchain install 1.88.0 --profile minimal` and run the [local verification commands](https://github.com/beaterlabs/soundpad-sdk/blob/main/docs/QUALITY_GATES.md#m1-local-verification) before review.

The repository retains `Cargo.lock` for verification with `--locked`. Downstream library consumers resolve dependencies through their own manifests and lockfiles. The [dependency policy](https://github.com/beaterlabs/soundpad-sdk/blob/main/docs/DEPENDENCIES.md#m1-scanner-and-policy) records the pinned scanner and its configuration.

## Documentation

The engineering documentation is available to collaborators in the [private source repository](https://github.com/beaterlabs/soundpad-sdk). The crate package contains the library, package metadata, license, readme, and changelog.

- Start with the [protocol and open questions](https://github.com/beaterlabs/soundpad-sdk/blob/main/docs/PROTOCOL.md), [58-form API matrix](https://github.com/beaterlabs/soundpad-sdk/blob/main/docs/API_COVERAGE.md), and [architecture](https://github.com/beaterlabs/soundpad-sdk/blob/main/docs/ARCHITECTURE.md).
- For sources and comparisons, see [research](https://github.com/beaterlabs/soundpad-sdk/blob/main/docs/RESEARCH.md), [upstream audit](https://github.com/beaterlabs/soundpad-sdk/blob/main/docs/UPSTREAM_AUDIT.md), and [license review](https://github.com/beaterlabs/soundpad-sdk/blob/main/docs/LICENSE_REVIEW.md).
- For caller and implementation contracts, see the [public API](https://github.com/beaterlabs/soundpad-sdk/blob/main/docs/PUBLIC_API.md), [errors](https://github.com/beaterlabs/soundpad-sdk/blob/main/docs/ERROR_HANDLING.md), [connection lifecycle](https://github.com/beaterlabs/soundpad-sdk/blob/main/docs/CONNECTION_LIFECYCLE.md), and [platform support](https://github.com/beaterlabs/soundpad-sdk/blob/main/docs/PLATFORM_SUPPORT.md).
- For development and release, see [dependencies](https://github.com/beaterlabs/soundpad-sdk/blob/main/docs/DEPENDENCIES.md), [testing](https://github.com/beaterlabs/soundpad-sdk/blob/main/docs/TESTING.md), [quality gates](https://github.com/beaterlabs/soundpad-sdk/blob/main/docs/QUALITY_GATES.md), and the [roadmap](https://github.com/beaterlabs/soundpad-sdk/blob/main/docs/ROADMAP.md).
- See [repository instructions](https://github.com/beaterlabs/soundpad-sdk/blob/main/AGENTS.md), [milestone evidence and handoff](https://github.com/beaterlabs/soundpad-sdk/blob/main/PLANS.md), and the [security policy](https://github.com/beaterlabs/soundpad-sdk/blob/main/SECURITY.md).

Soundpad is a Leppsoft product. Consult Leppsoft for Soundpad downloads and licensing. [Leppsoft Remote Control API](https://www.leppsoft.com/soundpad/en/rc/)

## Discover or refresh explicitly

On Windows, call `discover_installations` with zero to eight borrowed `ExplicitInstallation` paths. It runs synchronously on your thread and may block in Windows. Its results can become stale immediately.

Use `Client::refresh_capabilities().await` to observe the established session's product version, Remote Control version and edition when applicable. `Client::capability_snapshot()` reads the immutable evidence without traffic. After explicit refresh, the worker can reject a proven unsupported command before sending it. Uncertain or contradictory evidence permits normal dispatch. [Public contract](https://github.com/beaterlabs/soundpad-sdk/blob/main/docs/PUBLIC_API.md#m6-discovery-and-capabilities)
