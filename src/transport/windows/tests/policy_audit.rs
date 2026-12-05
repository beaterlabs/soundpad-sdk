//! Wraps the portable Rust source-policy scanner in the Windows transport test tree.

#![forbid(unsafe_code)]

use crate::transport::audit::verify_workspace_source_policy;

#[test]
fn windows_workspace_source_policy_enforces_narrow_unsafe_boundary() {
    verify_workspace_source_policy()
        .expect("workspace source files must uphold narrow FFI unsafe boundary and forbid policy");
}
