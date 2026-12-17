//! Compile the private portable modules directly, without exporting a test API.
#![forbid(unsafe_code)]
#![allow(dead_code, unused_imports)]

#[path = "../src/capabilities.rs"]
mod capabilities;
#[path = "../src/protocol/tests/m8_corpus.rs"]
mod corpus;
#[path = "../src/error.rs"]
mod error;
#[path = "../src/model.rs"]
mod model;
#[path = "../src/protocol/mod.rs"]
mod protocol;

use error::Error;
use model::{ProductVersion, RemoteControlVersion};
use protocol::command::{COMMAND_DESCRIPTORS, CommandId};

pub fn encode(bytes: &[u8]) {
    if bytes.len() <= 65_536 {
        corpus::encode_input(bytes);
    }
}

pub fn parse(bytes: &[u8]) {
    if bytes.len() > 65_536 {
        return;
    }
    // Keep unmodified XML seeds useful. A prefix also selects a scalar shape.
    for id in [CommandId::Rc23, CommandId::Rc53, CommandId::Rc54] {
        corpus::parse_input(id, bytes);
    }
    if let Some((&first, rest)) = bytes.split_first() {
        let descriptor = COMMAND_DESCRIPTORS[usize::from(first) % COMMAND_DESCRIPTORS.len()];
        corpus::parse_input(descriptor.id, rest);
    }
}
