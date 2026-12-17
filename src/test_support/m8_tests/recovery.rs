//! No process control. A real interruption requires an authorized operator.
#![forbid(unsafe_code)]

use super::*;
use crate::error::{TransportError, TransportStage};
use crate::test_support::m8::{Failure, Scope, finish, verify};
use crate::{DeliveryCertainty, ErrorKind, ErrorStage};
use std::time::Duration;

pub(crate) fn read_disconnect(loss: &crate::Error) -> bool {
    // engine::broken_pipe_read_error maps ERROR_BROKEN_PIPE to incomplete
    // framing. BAD_PIPE, NO_DATA and PIPE_NOT_CONNECTED before any chunk are I/O.
    loss.stage() == ErrorStage::Read
        && loss.delivery_certainty() == DeliveryCertainty::MayHaveExecuted
        && matches!(
            (loss.kind(), loss.win32_code()),
            (
                ErrorKind::Framing(crate::FramingKind::IncompleteMessage),
                Some(109 | 230 | 232 | 233)
            ) | (ErrorKind::Io, Some(230 | 232 | 233))
        )
}

async fn interrupted(client: Client, plan: &Plan) -> Result<(), Failure> {
    let outcome = async {
        if plan.scope != Scope::Identity {
            return Err(Failure::Check("identity scope required"));
        }
        verify(&client, plan).await?;
        let old = client
            .capability_snapshot()
            .ok_or(Failure::Check("missing initial snapshot"))?;
        println!("P09 authorized operator stop window open");
        let deadline = tokio::time::Instant::now() + Duration::from_secs(20);
        let loss = loop {
            if tokio::time::Instant::now() >= deadline {
                return Err(Failure::Check("no disconnect in observation window"));
            }
            if let Err(error) = client.ping().await {
                break error;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        };
        println!("P09 loss={loss}");
        if !read_disconnect(&loss)
            || client.is_current_capability_snapshot(&old)
            || client.capability_snapshot().is_some()
        {
            return Err(Failure::Query(loss));
        }
        println!("P09 authorized operator restart window open, 30 seconds");
        tokio::time::sleep(Duration::from_secs(30)).await;
        // One distinct call. Never resend the lost ping to obtain a success.
        if client.product_version().await?.as_str() != plan.build {
            return Err(Failure::Check("P09 unexpected replacement"));
        }
        verify(&client, plan).await?;
        if client.is_current_capability_snapshot(&old) {
            return Err(Failure::Check(
                "P09 requires read-stage loss and fresh evidence",
            ));
        }
        Ok(())
    }
    .await;
    finish(outcome, client.shutdown().await)
}

const LOST_PING: TransportError = TransportError::Framing {
    stage: TransportStage::Read,
    kind: crate::error::FramingFailureKind::IncompleteMessage,
    win32_code: Some(109),
    certainty: DeliveryCertainty::MayHaveExecuted,
};

fn scripted_loss(
    failure: TransportError,
    expected_writes: usize,
    last_reply: Option<&str>,
) -> Result<(), Failure> {
    use crate::client::tests::mock_transport::ExchangeStep;
    use CommandId::*;
    let plan = Plan::parse("steam-paid", "4.0.35", "identity", None).unwrap();
    const INITIAL_QUERIES: usize = 7;
    let full = [
        Rc30, Rc29, Rc58, Rc41, Rc30, Rc29, Rc58, Rc41, // Initial identity and lost ping.
        Rc29, Rc30, Rc29, Rc58, // Distinct getter and replacement refresh.
        Rc41, Rc30, Rc29, Rc58, // Independent getters on the replacement.
    ];
    let ledger = &full[..expected_writes];
    let backend = Arc::new(MockTransport::new().with_responder(|id, wire| reply(id, wire, 0)));
    for _ in 0..INITIAL_QUERIES {
        backend.push_exchange(ExchangeStep::AutoOk);
    }
    backend.push_exchange(ExchangeStep::Response(Err(failure)));
    if let Some(value) = last_reply {
        let (last, preceding) = ledger[INITIAL_QUERIES + 1..].split_last().unwrap();
        for _ in preceding {
            backend.push_exchange(ExchangeStep::AutoOk);
        }
        let reply = parse_response(*last, value.as_bytes(), &ProtocolLimits::default()).unwrap();
        backend.push_exchange(ExchangeStep::Response(Ok(reply)));
    }
    let result = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .start_paused(true)
        .build()
        .unwrap()
        .block_on(async {
            let client = Client::connect_with_backend(ClientConfig::default(), backend.clone())
                .await
                .unwrap();
            interrupted(client, &plan).await
        });
    let state = backend.snapshot();
    assert_eq!(state.live_or_retiring_sessions, 0);
    assert_eq!(state.max_concurrent_sessions, 1);
    assert_eq!(state.completed_retires, state.connect_calls);
    assert_eq!(
        state.connect_calls,
        if expected_writes <= INITIAL_QUERIES + 1 {
            1
        } else {
            2
        }
    );
    let ids: Vec<_> = state.sent_commands.iter().map(|(id, _)| *id).collect();
    assert_eq!(ids, ledger);
    result
}

#[test]
fn scripted_interruption_requires_read_loss_fresh_identity_and_one_reconnect() {
    use crate::error::AvailabilityKind;
    let io = |code| TransportError::Io {
        stage: TransportStage::Read,
        win32_code: Some(code),
        certainty: DeliveryCertainty::MayHaveExecuted,
    };
    let preflight = |code| TransportError::Unavailable {
        stage: TransportStage::PreflightPeek,
        kind: AvailabilityKind::ServerClosed,
        win32_code: Some(code),
        certainty: DeliveryCertainty::NotSent,
    };
    scripted_loss(LOST_PING, 16, None).unwrap();
    scripted_loss(io(233), 16, None).unwrap();
    assert!(matches!(
        scripted_loss(LOST_PING, 9, Some("4.0.36")),
        Err(Failure::Check("P09 unexpected replacement"))
    ));
    // Steam paid 4.0.35 closed between pings. The same code at Read
    // above is a different delivery outcome and opens the next window.
    for (failure, writes) in [(io(5), 8), (preflight(109), 7), (preflight(233), 7)] {
        assert!(matches!(
            scripted_loss(failure, writes, None),
            Err(Failure::Query(_))
        ));
    }
}

#[test]
fn replacement_identity_mismatch_stops_recovery() {
    // The first product getter matches. Change only the final expected reply
    // during refresh or the independent identity checks that follow it.
    for (writes, value, reason) in [
        (12, "1", "I-58 edition mismatch"),
        (14, "1.1.3", "I-30 inconsistent RC"),
        (15, "4.0.36", "I-29 inconsistent product"),
        (16, "1", "I-58 inconsistent flag"),
    ] {
        match scripted_loss(LOST_PING, writes, Some(value)) {
            Err(Failure::Check(actual)) => assert_eq!(actual, reason),
            other => panic!("expected {reason}, got {other:?}"),
        }
    }
}

#[cfg(windows)]
#[test]
#[ignore = "requires specific operator authorization to interrupt and restart the disposable instance"]
fn operator_interruption() {
    let plan = Plan::from_settings(|name| std::env::var_os(name)).unwrap();
    assert_eq!(plan.scope, Scope::Identity);
    assert!(std::env::var("SOUNDPAD_M8_P09").as_deref() == Ok("operator-stop-and-restart"));
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(async {
            let client = Client::connect().await.unwrap();
            interrupted(client, &plan).await.unwrap();
        });
}
