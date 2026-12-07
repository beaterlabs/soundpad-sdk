//! Explicitly authorized, read-only public SDK integration cases.
#![forbid(unsafe_code)]

#[path = "support/fixture_cases.rs"]
mod fixture_cases;
#[path = "support/live_cases.rs"]
mod live_cases;
#[path = "../src/test_support/live_gate.rs"]
mod live_gate;

use live_cases::Operation;
use live_gate::Case;

fn run(case: Case, operation: Operation) {
    live_gate::require(case);
    #[cfg(all(windows, target_arch = "x86_64"))]
    live_cases::run_live(operation);
    #[cfg(not(all(windows, target_arch = "x86_64")))]
    let _ = operation;
}

#[test]
#[ignore = "requires one interactive live grant"]
fn live_product_version() {
    run(Case::Product, Operation::Product);
}

#[test]
#[ignore = "requires one interactive live grant"]
fn live_remote_control_version() {
    run(Case::RemoteControl, Operation::RemoteControl);
}

#[test]
#[ignore = "requires one interactive live grant"]
fn live_responsive_ping() {
    run(Case::Ping, Operation::Ping);
}

#[test]
#[ignore = "requires one interactive live grant"]
fn live_trial_status() {
    run(Case::Trial, Operation::Trial);
}

#[test]
#[ignore = "requires one exact read-only disposable-fixture grant"]
fn live_fixture_query() {
    fixture_cases::live("live_fixture_query", "read-only");
}

#[test]
#[ignore = "requires one exact mutation grant for a disposable fixture"]
fn live_fixture_mutation() {
    fixture_cases::live("live_fixture_mutation", "mutation");
}
