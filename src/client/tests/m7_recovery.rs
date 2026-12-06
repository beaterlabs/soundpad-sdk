//! Recoverable failure cohorts with an independent transcript and settlement oracle.

use std::future::Future;
use std::sync::Arc;
use std::task::{Context, Waker};
use std::time::Duration;

use crate::error::{FramingFailureKind, TransportError, TransportStage};
use crate::protocol::response::ParsedResponse;
use crate::test_support::watchdog::{event, isolated};
use crate::{
    Client, ClientConfig, DeliveryCertainty, Error, ErrorKind, Evidence, FramingKind,
    ProtocolFailureKind,
};

use super::mock_transport::{ConnectStep, ExchangeStep, MockTransport, RetireStep, phase_barrier};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Fault {
    BeforeWrite,
    AfterWrite,
    Partial,
    Deadline,
    OverCap,
}

pub(crate) const COHORTS: [Fault; 5] = [
    Fault::BeforeWrite,
    Fault::AfterWrite,
    Fault::Partial,
    Fault::Deadline,
    Fault::OverCap,
];
pub(crate) const CYCLES: usize = 20;

pub(crate) fn assert_failure(fault: Fault, err: &Error) {
    let kind = match fault {
        Fault::BeforeWrite => ErrorKind::Framing(FramingKind::UnsolicitedData),
        Fault::AfterWrite => ErrorKind::Io,
        Fault::Partial => ErrorKind::Framing(FramingKind::IncompleteMessage),
        Fault::Deadline => ErrorKind::Timeout,
        Fault::OverCap => ErrorKind::Protocol(ProtocolFailureKind::ResponseTooLarge),
    };
    assert_eq!(*err.kind(), kind, "{fault:?}");
    assert_eq!(
        err.delivery_certainty(),
        if fault == Fault::BeforeWrite {
            DeliveryCertainty::NotSent
        } else {
            DeliveryCertainty::MayHaveExecuted
        },
        "{fault:?}",
    );
}

fn inject(mock: &MockTransport, fault: Fault) {
    let (kind, stage, certainty) = match fault {
        Fault::BeforeWrite => (
            FramingFailureKind::UnexpectedUnsolicitedMessage,
            TransportStage::Write,
            DeliveryCertainty::NotSent,
        ),
        Fault::Partial => (
            FramingFailureKind::IncompleteMessage,
            TransportStage::Read,
            DeliveryCertainty::MayHaveExecuted,
        ),
        Fault::OverCap => (
            FramingFailureKind::ResponseTooLarge,
            TransportStage::Read,
            DeliveryCertainty::MayHaveExecuted,
        ),
        Fault::AfterWrite => {
            mock.push_exchange(ExchangeStep::Response(Err(TransportError::Io {
                stage: TransportStage::Read,
                win32_code: Some(233),
                certainty: DeliveryCertainty::MayHaveExecuted,
            })));
            return;
        }
        Fault::Deadline => {
            let (barrier, _withhold) = phase_barrier();
            mock.push_exchange(ExchangeStep::Hold {
                barrier,
                outcome: Ok(ParsedResponse::Ack),
                respect_deadline: true,
                respect_cancel: true,
                late_ok_past_deadline: false,
            });
            return;
        }
    };
    mock.push_exchange(ExchangeStep::Response(Err(TransportError::Framing {
        kind,
        stage,
        win32_code: None,
        certainty,
    })));
}

#[test]
fn m7_recovery_scripted_one_hundred_cycles() {
    const CHILD: &str = "SOUNDPAD_M7_SCRIPTED_RECOVERY";
    if crate::test_support::watchdog::child_mode(CHILD).is_none() {
        isolated(
            "client::tests::m7_recovery::m7_recovery_scripted_one_hundred_cycles",
            (CHILD, "1"),
            Duration::from_secs(75),
        );
        return;
    }
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .start_paused(true)
        .build()
        .unwrap()
        .block_on(async {
            let mock = Arc::new(MockTransport::new());
            let (client, worker, shared) =
                Client::connect_for_abort_test(ClientConfig::default(), mock.clone())
                    .await
                    .unwrap();
            let mut expected = Vec::new();
            for (cycle, fault) in COHORTS
                .into_iter()
                .flat_map(|fault| std::iter::repeat_n(fault, CYCLES))
                .enumerate()
            {
                event(50, cycle as u64);
                let refresh = client.refresh_capabilities().await.unwrap();
                let former = refresh.snapshot();
                expected.extend([
                    b"GetRemoteControlVersion()".to_vec(),
                    b"GetVersion()".to_vec(),
                    b"IsTrial()".to_vec(),
                ]);
                let (barrier, mut retire) = phase_barrier();
                mock.push_retire(RetireStep::Hold {
                    barrier,
                    result: Ok(()),
                });
                inject(&mock, fault);
                assert_failure(
                    fault,
                    &client.search(&format!("fault-{cycle}")).await.unwrap_err(),
                );
                if fault != Fault::BeforeWrite {
                    expected.push(format!("DoSearch(\"fault-{cycle}\")").into_bytes());
                }
                assert!(client.capability_snapshot().is_none());
                assert!(!client.is_current_capability_snapshot(former));
                retire.wait_reached().await;
                let (replacement, mut opening) = phase_barrier();
                mock.push_connect(ConnectStep::HoldThenOk(replacement));
                let mut ping = Box::pin(client.ping());
                assert!(
                    ping.as_mut()
                        .poll(&mut Context::from_waker(Waker::noop()))
                        .is_pending()
                );
                assert_eq!(shared.accounting_snapshot().queued_len, 1);
                tokio::task::yield_now().await;
                let held = mock.snapshot();
                assert_eq!(held.connect_calls, cycle + 1);
                assert_eq!(held.live_or_retiring_sessions, 1);
                retire.release();
                opening.wait_reached().await;
                let settled = mock.snapshot();
                assert_eq!(settled.live_or_retiring_sessions, 0);
                assert_eq!(settled.completed_retires, cycle + 1);
                assert_eq!(settled.dropped_sessions, cycle + 1);
                opening.release();
                ping.await.unwrap();
                expected.push(b"IsAlive()".to_vec());
                assert_eq!(mock.snapshot().connect_calls, cycle + 2);
                let fresh = client.capability_snapshot().unwrap();
                assert_eq!(fresh.remote_control_version(), Evidence::Unknown);
                assert_eq!(fresh.edition(), Evidence::Unknown);
            }
            client.shutdown().await.unwrap();
            worker.await.unwrap();
            let state = shared.accounting_snapshot();
            assert_eq!(
                (
                    state.reserved_slots,
                    state.queued_len,
                    state.active_capacity_bytes
                ),
                (0, 0, 0)
            );
            let final_state = mock.snapshot();
            assert_eq!(final_state.max_concurrent_sessions, 1);
            assert_eq!(final_state.completed_retires, 101);
            assert_eq!(final_state.dropped_sessions, 101);
            assert_eq!(final_state.live_or_retiring_sessions, 0);
            assert_eq!(
                final_state
                    .sent_commands
                    .into_iter()
                    .map(|(_, bytes)| bytes)
                    .collect::<Vec<_>>(),
                expected
            );
        });
}
