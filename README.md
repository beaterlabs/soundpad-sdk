# Soundpad Rust SDK

Control [Leppsoft Soundpad](https://www.leppsoft.com/soundpad/en/rc/) from Rust on Windows. Use one asynchronous client to browse the sound library, query playback status and control audio. The SDK handles Windows named pipes, command encoding and XML replies without tying your app to a desktop UI framework.

**Pre-release** · [MIT license](LICENSE) · [API coverage](https://github.com/beaterplayz/soundpad-sdk/blob/main/docs/API_COVERAGE.md) · [Changelog](CHANGELOG.md)

This independent SDK is under compatibility testing. The `soundpad-sdk` crate is unpublished, and its API and response types may change. No Soundpad build has passed all release checks.

## Compatibility

| Scope | Current evidence |
| --- | --- |
| Rust API | All 58 documented argument forms have typed methods and offline tests. |
| Live testing | On the paid Steam edition 4.0.35, testing has covered 19 queries and 19 mutations, including failed and inconclusive attempts. |
| Remaining work | 20 audio operations still need live testing. Both standalone editions are deferred. |

The [first release target](https://github.com/beaterplayz/soundpad-sdk/pull/12) is one paid Steam build on Windows 11 x64. See the [live test report](https://github.com/beaterplayz/soundpad-sdk/blob/main/docs/M8_LIVE.md) for observed behavior and the [compatibility checklist](https://github.com/beaterplayz/soundpad-sdk/blob/main/docs/M8_COMPATIBILITY.md) for remaining work.

> [!WARNING]
> **Use ASCII paths for file insertion, including every directory name.** Soundpad 4.0.35 acknowledged a UTF-8 path but added a different file during [live testing](https://github.com/beaterplayz/soundpad-sdk/blob/main/docs/M8_LIVE.md#wrong-file-insertion). All three insertion methods reject non-ASCII paths by default.
>
> Only use `ClientConfig::with_verified_utf8_audio_paths()` after independently verifying request decoding on every peer the client or its clones could reach, including after reconnect. UTF-8 replies alone cannot establish this.

## Check a connection on Windows

With Soundpad running, call this function from a Tokio runtime with timers enabled. It reads the Remote Control version without changing playback or the sound library.

```rust
use soundpad_sdk::{Client, ClientConfig};

async fn check_connection() -> Result<(), soundpad_sdk::Error> {
    let config = ClientConfig::default();
    let client = Client::connect_with_config(config).await?;
    client.ping().await?;
    let rc = client.remote_control_version().await?;
    println!("Soundpad RC {rc}");
    client.shutdown().await?;
    Ok(())
}
```

If you build the runtime manually, call `.enable_time()`. On other platforms, connecting returns `ErrorKind::UnsupportedPlatform`. The protocol logic, models and offline tests are portable.

The client validates requests and reports typed, redacted errors. If delivery is uncertain, check Soundpad's state before retrying a command that changes it. See [error handling](https://github.com/beaterplayz/soundpad-sdk/blob/main/docs/ERROR_HANDLING.md) and the [connection lifecycle](https://github.com/beaterplayz/soundpad-sdk/blob/main/docs/CONNECTION_LIFECYCLE.md).

### Installation discovery and session capabilities

Registry discovery is disabled pending live verification. On Windows, pass up to eight borrowed `ExplicitInstallation` paths to `discover_installations`. The call can block the current thread, and results can become stale immediately.

Call `client.refresh_capabilities().await` to query the connected session’s product version, Remote Control version and edition where available. Use `client.capability_snapshot()` to read the cached result without another request. The client rejects a command locally only when the refreshed capabilities establish that the command is unsupported. [Public contract](https://github.com/beaterplayz/soundpad-sdk/blob/main/docs/PUBLIC_API.md#m6-discovery-and-capabilities)

## Development

The crate (`soundpad-sdk` 0.1.0) uses Rust 2024 and requires Rust 1.88.0 or newer. From the checkout root, use rustup and Cargo. `rust-toolchain.toml` selects Rust 1.100.1 with rustfmt and Clippy. These commands work without Soundpad. The integration target keeps live operations disabled by default.

```sh
cargo check --locked --all-targets --all-features
cargo test --locked --lib m8
cargo test --locked --test soundpad_live
cargo test --locked --doc --all-features
```

To check for identity changes after reconnect, run `cargo test --locked --lib replacement_identity_mismatch_stops_recovery`. For the minimum supported Rust version, install `rustup toolchain install 1.88.0 --profile minimal` and run the [local verification commands](https://github.com/beaterplayz/soundpad-sdk/blob/main/docs/QUALITY_GATES.md#m1-local-verification) before review.

The repository retains `Cargo.lock` for verification with `--locked`. Downstream library consumers resolve dependencies through their own manifests and lockfiles. The [dependency policy](https://github.com/beaterplayz/soundpad-sdk/blob/main/docs/DEPENDENCIES.md#m1-scanner-and-policy) records the pinned scanner and its configuration.

## Documentation

- **Integrate the SDK** · [Public API](https://github.com/beaterplayz/soundpad-sdk/blob/main/docs/PUBLIC_API.md) · [Platform support](https://github.com/beaterplayz/soundpad-sdk/blob/main/docs/PLATFORM_SUPPORT.md) · [API coverage](https://github.com/beaterplayz/soundpad-sdk/blob/main/docs/API_COVERAGE.md)
- **Understand the implementation** · [Architecture](https://github.com/beaterplayz/soundpad-sdk/blob/main/docs/ARCHITECTURE.md) · [Protocol and open questions](https://github.com/beaterplayz/soundpad-sdk/blob/main/docs/PROTOCOL.md) · [Research](https://github.com/beaterplayz/soundpad-sdk/blob/main/docs/RESEARCH.md) · [Upstream audit](https://github.com/beaterplayz/soundpad-sdk/blob/main/docs/UPSTREAM_AUDIT.md) · [License review](https://github.com/beaterplayz/soundpad-sdk/blob/main/docs/LICENSE_REVIEW.md)
- **Contribute** · [Repository instructions](https://github.com/beaterplayz/soundpad-sdk/blob/main/AGENTS.md) · [Testing](https://github.com/beaterplayz/soundpad-sdk/blob/main/docs/TESTING.md) · [Quality gates](https://github.com/beaterplayz/soundpad-sdk/blob/main/docs/QUALITY_GATES.md) · [Roadmap](https://github.com/beaterplayz/soundpad-sdk/blob/main/docs/ROADMAP.md) · [Milestone evidence](https://github.com/beaterplayz/soundpad-sdk/blob/main/PLANS.md) · [Security policy](https://github.com/beaterplayz/soundpad-sdk/blob/main/SECURITY.md)

Soundpad is a Leppsoft product. Consult [Leppsoft](https://www.leppsoft.com/soundpad/en/rc/) for Soundpad downloads and licensing.
