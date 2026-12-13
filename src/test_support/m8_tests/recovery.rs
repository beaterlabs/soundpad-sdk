//! No process control. A real interruption requires an authorized operator.
#![forbid(unsafe_code)]

use super::*;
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

#[test]
fn scripted_interruption_requires_read_loss_fresh_identity_and_one_reconnect() {
    use crate::client::tests::mock_transport::ExchangeStep;
    use crate::error::{AvailabilityKind, TransportError, TransportStage};
    use CommandId::*;
    let plan = Plan::parse("steam-paid", "4.0.35", "identity", None).unwrap();
    let broken = TransportError::Framing {
        stage: TransportStage::Read,
        kind: crate::error::FramingFailureKind::IncompleteMessage,
        win32_code: Some(109),
        certainty: DeliveryCertainty::MayHaveExecuted,
    };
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
    for (failure, replacement, expected) in [
        (broken, "4.0.35", Ok(())),
        (io(233), "4.0.35", Ok(())),
        (broken, "4.0.36", Err(9)),
        (io(5), "4.0.35", Err(8)),
        (preflight(109), "4.0.35", Err(7)),
        // Steam paid 4.0.35 closed between pings. The same code at Read
        // above is a different delivery outcome and opens the next window.
        (preflight(233), "4.0.35", Err(7)),
    ] {
        let backend = Arc::new(MockTransport::new().with_responder(|id, wire| reply(id, wire, 0)));
        for _ in 0..7 {
            backend.push_exchange(ExchangeStep::AutoOk);
        }
        backend.push_exchange(ExchangeStep::Response(Err(failure)));
        backend.push_exchange(ExchangeStep::Response(Ok(parse_response(
            Rc29,
            replacement.as_bytes(),
            &ProtocolLimits::default_provisional(),
        )
        .unwrap())));
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .start_paused(true)
            .build()
            .unwrap()
            .block_on(async {
                let client = Client::connect_with_backend(ClientConfig::default(), backend.clone())
                    .await
                    .unwrap();
                assert_eq!(interrupted(client, &plan).await.is_ok(), expected.is_ok());
            });
        let state = backend.snapshot();
        assert_eq!(state.live_or_retiring_sessions, 0);
        assert_eq!(state.max_concurrent_sessions, 1);
        assert_eq!(
            state.connect_calls,
            if matches!(expected, Err(7 | 8)) { 1 } else { 2 }
        );
        let ids: Vec<_> = state.sent_commands.iter().map(|(id, _)| *id).collect();
        let full = [
            Rc30, Rc29, Rc58, Rc41, Rc30, Rc29, Rc58, Rc41, Rc29, Rc30, Rc29, Rc58, Rc41, Rc30,
            Rc29, Rc58,
        ];
        assert_eq!(ids, &full[..expected.err().unwrap_or(full.len())]);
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
