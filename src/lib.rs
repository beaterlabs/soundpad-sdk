//! Typed asynchronous Rust SDK for Leppsoft Soundpad's Remote Control API.
//!
//! # Public API
//! - [`Client`]: cloneable, thread-safe asynchronous client owning a single
//!   serialized session worker and bounded FIFO queue (`32` queued/reserved
//!   requests plus `1` active exchange by default).
//! - [`ClientConfig`]: immutable validated configuration with lab defaults.
//! - [`Error`], [`ErrorKind`], [`ErrorStage`], [`DeliveryCertainty`]: strictly
//!   redacted error model distinguishing proven [`DeliveryCertainty::NotSent`]
//!   failures from conservative [`DeliveryCertainty::MayHaveExecuted`] states.
//! - [`ProductVersion`], [`RemoteControlVersion`]: typed version responses.
//! - Typed methods for all 58 documented Remote Control argument forms.
//!   Their API and structured response schemas are pre-release.
//!
//! Mutations share the same request path as queries. An acknowledgement
//! recognizes the server's reply. Reconcile any possibly executed mutation
//! against application state before reissuing it explicitly.
//!
//! # Platform & Runtime Requirements
//! Soundpad's Remote Control interface runs exclusively over a fixed local
//! Windows named pipe. Calling [`Client::connect`] or
//! [`Client::connect_with_config`] on non-Windows hosts returns
//! [`ErrorKind::UnsupportedPlatform`] with [`DeliveryCertainty::NotSent`].
//!
//! On Windows, `Client::connect` requires an active Tokio runtime with its timer
//! driver enabled (`#[tokio::main]` or `tokio::runtime::Builder::enable_time`).
//! Calling `connect` outside a Tokio runtime returns
//! [`ErrorKind::RuntimeUnavailable`] (`NotSent`). Missing `.enable_time()` on a
//! manually constructed builder cannot be probed safely via `try_current()` and
//! will panic Tokio when timers execute.
//!
//! ```no_run
//! use soundpad_sdk::{Client, ClientConfig};
//!
//! # async fn example() -> Result<(), soundpad_sdk::Error> {
//! let config = ClientConfig::default();
//! let client = Client::connect_with_config(config).await?;
//! client.ping().await?;
//! let rc = client.remote_control_version().await?;
//! println!("Soundpad RC {rc}");
//! client.shutdown().await?;
//! # Ok(())
//! # }
//! ```

#![deny(unsafe_code)]
#![warn(missing_docs)]

mod capabilities;
mod client;
mod discovery;
mod error;

mod model;

#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "Portable builds and the private codec retain test and native-only entry points"
    )
)]
mod protocol;

#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "M3 low-level pipe adapter stays crate-private behind Client"
    )
)]
mod transport;

#[cfg(test)]
mod test_support;

pub use client::{Client, ClientConfig};
pub use error::{
    ApplicationError, DeliveryCertainty, Error, ErrorKind, ErrorStage, FramingKind,
    InputFailureKind, ProtocolFailureKind,
};
pub use model::{
    Category, CategoryField, CategoryFields, CategoryIndex, CategoryParent, CategoryPosition,
    CategorySelector, CategoryTree, CategoryView, MillisecondOffset, OutputLines, PlayStatus,
    PlaybackTime, ProductVersion, RecordingPeak, RecordingTime, RemoteControlVersion, RemovalMode,
    SeekPosition, Sound, SoundIndex, SoundList, SoundRange, SoundRow, Volume,
};

pub use capabilities::{
    CapabilityQuery, CapabilityQueryStatus, CapabilityRefresh, CapabilityRefreshError,
    CapabilitySnapshot, CommandForm, CommandSupport, EndpointStatus, Evidence, SessionEdition,
    UnsupportedCapability,
};
pub use discovery::{
    AssociationHive, DiscoveryError, DiscoveryObservation, DiscoveryOutcome,
    DiscoveryPathRejection, DiscoveryReport, DiscoverySource, ExplicitInstallation,
    InstallationCandidate, InstallationDistribution, InstallationValidation, ProcessStatus,
    RegistryView, discover_installations,
};
