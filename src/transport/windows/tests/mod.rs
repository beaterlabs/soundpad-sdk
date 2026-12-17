//! Windows transport fake-pipe, safety-policy, and opt-in live probe tests.

#![deny(unsafe_code)]

pub(crate) mod fake_server;
mod ffi;
mod m5_api;
mod m6_capabilities;
mod m7_prolonged;
mod m7_recovery;
mod m7_workload;
mod m8;
mod pipe_exchange;
mod policy_audit;
mod probes;
mod recovery_trace;
