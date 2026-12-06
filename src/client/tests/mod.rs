//! Client lifecycle, concurrency, cancellation, and teardown verification tests.
//!
//! Run portable and Windows native suites together via `cargo test --locked lifecycle`.

#![forbid(unsafe_code)]

mod capabilities;
pub(crate) mod lifecycle_epoch;
mod m5_wrappers;
pub(crate) mod m7_recovery;
pub(crate) mod m7_workload;
pub(crate) mod mock_transport;

#[path = "matrix.rs"]
pub(crate) mod lifecycle;

#[cfg(windows)]
#[path = "win_teardown.rs"]
pub(crate) mod win_lifecycle;
