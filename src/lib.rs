//! Typed asynchronous Rust SDK for Leppsoft Soundpad's Remote Control API.
//!
//! # Public API (M4)
//! - [`Client`]: cloneable, thread-safe asynchronous client owning a single
//!   serialized session worker and bounded FIFO queue (`32` queued/reserved
//!   requests plus `1` active exchange by default).
//! - [`ClientConfig`]: immutable validated configuration with lab defaults.
//! - [`Error`], [`ErrorKind`], [`ErrorStage`], [`DeliveryCertainty`]: strictly
//!   redacted error model distinguishing proven [`DeliveryCertainty::NotSent`]
//!   failures from conservative [`DeliveryCertainty::MayHaveExecuted`] states.
//! - [`ProductVersion`], [`RemoteControlVersion`]: typed version responses.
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

mod client;
mod error;

#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "M5 domain models remain crate-private until full command surface ships"
    )
)]
mod model;

#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "Remaining 54 M5 command codecs remain crate-private until M5"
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

pub use client::{Client, ClientConfig};
pub use error::{
    ApplicationError, DeliveryCertainty, Error, ErrorKind, ErrorStage, FramingKind,
    InputFailureKind, ProtocolFailureKind,
};
pub use model::{ProductVersion, RemoteControlVersion};
