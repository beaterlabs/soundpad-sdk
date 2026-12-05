//! Crate-private portable Soundpad Remote Control protocol layer.
//!
//! This module owns typed command representations, protocol descriptors,
//! non-allocating preflight checks, bounded command serialization, command-specific
//! response parsing, and resource-bounded XML parsing.

#![forbid(unsafe_code)]

pub(crate) mod command;
pub(crate) mod encode;
pub(crate) mod limits;
pub(crate) mod response;
pub(crate) mod validate;
pub(crate) mod xml;

#[cfg(test)]
mod tests;
