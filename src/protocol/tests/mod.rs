//! Portable protocol test suite covering descriptors, U-01..U-58 encoding
//! fixtures, response parsing, bounded XML limits, diagnostic redaction, and
//! bounded property-based invariants.

mod descriptors;
mod encoding;
mod m8_corpus;
mod properties;
mod redaction;
mod response;
mod xml;
