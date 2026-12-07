//! Helpers shared by synthetic tests.

mod benchmark;
#[cfg(windows)]
pub(crate) mod live_gate;
pub(crate) mod watchdog;
