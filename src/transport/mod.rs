//! Crate-private transport policy, error certainty, and OS pipe backend.

#![deny(unsafe_code)]

pub(crate) mod policy;

#[cfg(test)]
mod audit;

#[cfg(not(windows))]
pub(crate) mod stub;
#[cfg(windows)]
pub(crate) mod windows;

#[cfg(not(windows))]
#[allow(unused_imports)]
pub(crate) use stub::PipeConnection;
#[cfg(windows)]
#[allow(unused_imports)]
pub(crate) use windows::PipeConnection;
