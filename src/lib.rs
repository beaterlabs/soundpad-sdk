//! Portable Soundpad Remote Control protocol foundation (`soundpad-sdk`).
//!
//! M2–M3 implement the framework-independent, crate-private protocol codec,
//! validated argument models, bounded XML parser, redacted protocol/transport
//! error types, and Windows named-pipe transport adapter. Async session workers
//! and public client APIs remain deferred to M4+.

#![deny(unsafe_code)]
#![warn(missing_docs)]

mod error;

#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "M2/M3 keep domain models crate-private until probes verify origins, sentinels, and XML schemas"
    )
)]
mod model;

#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "M2 internal protocol codec will be wired into M4 session worker"
    )
)]
mod protocol;

#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "M3 private transport layer will be wired into M4 session worker"
    )
)]
mod transport;
