//! Private Windows named-pipe transport module.

#![deny(unsafe_code)]

pub(crate) mod engine;
mod ffi;
pub(crate) mod retirement;

#[cfg(test)]
pub(crate) mod tests;

pub(crate) use engine::{ActivePipeControl, AsyncPipeConnection, PipeConnection};
pub(crate) use retirement::RetirementCoordinator;
