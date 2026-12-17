//! Failure-only evidence for the isolated recovery peer. Keep the numeric
//! schema independent of Rust enum layout and never forward a panic payload.

use crate::{Error, ErrorKind, ErrorStage};
use std::time::Duration;

pub(super) fn ping_failure(error: &Error, elapsed: Duration, writes: usize) -> [(u16, u64); 6] {
    let stage = match error.stage() {
        ErrorStage::Coordination => 1,
        ErrorStage::Connect => 2,
        ErrorStage::PipeSetup => 3,
        ErrorStage::Queue => 4,
        ErrorStage::PreflightPeek => 5,
        ErrorStage::Write => 6,
        ErrorStage::Read => 7,
        ErrorStage::Parse => 8,
        ErrorStage::Cleanup => 9,
        _ => 0,
    };
    let kind = match error.kind() {
        ErrorKind::Timeout => 1,
        ErrorKind::PipeBusy => 2,
        ErrorKind::PipeAbsent => 3,
        ErrorKind::ServerClosed => 4,
        ErrorKind::Io => 5,
        ErrorKind::Framing(_) => 6,
        ErrorKind::WorkerLost => 7,
        ErrorKind::Cancelled => 8,
        ErrorKind::CoordinatorPoisoned => 9,
        ErrorKind::CleanupTimedOut => 10,
        ErrorKind::ClientClosed => 11,
        _ => 0,
    };
    [
        (100, u64::try_from(elapsed.as_micros()).unwrap_or(u64::MAX)),
        (101, stage),
        (102, kind),
        (103, u64::from(error.is_definitely_not_sent())),
        (104, error.win32_code().map_or(u64::MAX, u64::from)),
        (105, writes as u64),
    ]
}

#[test]
fn distinguishes_unsent_connect_from_uncertain_io_without_payloads() {
    use crate::DeliveryCertainty::{MayHaveExecuted, NotSent};
    let unsent = Error::new(ErrorKind::Timeout, NotSent, ErrorStage::Connect, None, None);
    let read = Error::new(
        ErrorKind::Io,
        MayHaveExecuted,
        ErrorStage::Read,
        Some("synthetic-private-marker"),
        Some(233),
    );
    assert_eq!(
        ping_failure(&unsent, Duration::from_millis(2_001), 3),
        [
            (100, 2_001_000),
            (101, 2),
            (102, 1),
            (103, 1),
            (104, u64::MAX),
            (105, 3)
        ]
    );
    assert_eq!(
        ping_failure(&read, Duration::from_micros(10), 4),
        [
            (100, 10),
            (101, 7),
            (102, 5),
            (103, 0),
            (104, 233),
            (105, 4)
        ]
    );
}
