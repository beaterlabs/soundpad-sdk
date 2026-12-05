//! Private Windows named-pipe transport module.

#![deny(unsafe_code)]

pub(crate) mod engine;
mod ffi;
pub(crate) mod retirement;

#[cfg(test)]
mod tests;

pub(crate) use engine::PipeConnection;
