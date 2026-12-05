//! Portable Soundpad Remote Control protocol foundation (`soundpad-sdk`).
//!
//! M2 establishes the framework-independent, crate-private protocol codec,
//! validated argument models, bounded XML parser, and redacted protocol error
//! types. Native Windows named-pipe transport, async runtime integration, and
//! public client APIs are intentionally deferred to later milestones.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod error;

#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "M2 keeps domain models crate-private until probes verify origins, sentinels, and XML schemas"
    )
)]
mod model;

#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "M2 internal protocol codec will be wired into M3/M4 transport and session worker"
    )
)]
mod protocol;
