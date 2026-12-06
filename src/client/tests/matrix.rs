//! Portable deterministic client lifecycle test suite (`L01`–`L18`, `L21b`,
//! `L22`–`L31`, `L33`–`L34`, `L36`–`L43`, and `L45`–`L48`). Runs on Windows, Linux, and macOS via `cargo test --locked lifecycle`.

#![forbid(unsafe_code)]

use core::future::Future;
use core::task::{Context, Poll, Waker};
use core::time::Duration;
use std::error::Error as StdError;
use std::sync::Arc;

use tokio::runtime::Builder;
use tokio::sync::oneshot;

use crate::client::state::{
    ClientShared, CompletionDisposition, LifecycleStatus, RequestPhase, RequestSlot,
};
use crate::client::tests::mock_transport::{
    ConnectStep, ExchangeStep, MockTransport, RetireStep, phase_barrier,
};
use crate::client::worker::WorkerTaskFuture;
use crate::error::{
    DeliveryCertainty, Error, ErrorKind, ErrorStage, FrameDisposition, FramingFailureKind,
    InputFailureKind, MalformedKind, ProtocolError, ProtocolFailureKind, TransportError,
    TransportStage,
};
use crate::model::{ProductVersion, RemoteControlVersion};
use crate::protocol::command::{Command, CommandId};
use crate::protocol::response::ParsedResponse;
use crate::transport::AsyncTransportBackend;
use crate::{Client, ClientConfig};

fn rt_current() -> tokio::runtime::Runtime {
    Builder::new_current_thread().enable_all().build().unwrap()
}

fn rt_current_paused() -> tokio::runtime::Runtime {
    Builder::new_current_thread()
        .enable_all()
        .start_paused(true)
        .build()
        .unwrap()
}

fn rt_multi() -> tokio::runtime::Runtime {
    Builder::new_multi_thread()
        .worker_threads(4)
        .enable_all()
        .build()
        .unwrap()
}

#[test]
fn l01_config_validation_and_missing_runtime_return_not_sent_without_panic() {
    assert_eq!(
        *ClientConfig::default()
            .with_connect_timeout(Duration::ZERO)
            .unwrap_err()
            .kind(),
        ErrorKind::InvalidConfig
    );
    assert_eq!(
        *ClientConfig::default()
            .with_request_timeout(Duration::from_secs(86_401))
            .unwrap_err()
            .kind(),
        ErrorKind::InvalidConfig
    );
    assert_eq!(
        *ClientConfig::default()
            .with_cleanup_timeout(Duration::ZERO)
            .unwrap_err()
            .kind(),
        ErrorKind::InvalidConfig
    );
    assert_eq!(
        *ClientConfig::default()
            .with_max_queued_requests(0)
            .unwrap_err()
            .kind(),
        ErrorKind::InvalidConfig
    );
    assert_eq!(
        *ClientConfig::default()
            .with_max_queued_requests(257)
            .unwrap_err()
            .kind(),
        ErrorKind::InvalidConfig
    );
    assert_eq!(
        *ClientConfig::default()
            .with_max_response_bytes(0)
            .unwrap_err()
            .kind(),
        ErrorKind::InvalidConfig
    );
    let max_ok = ClientConfig::default()
        .with_max_response_bytes(16 * 1024 * 1024)
        .unwrap();
    assert_eq!(max_ok.max_response_bytes(), 16 * 1024 * 1024);
    let oversized_err = ClientConfig::default()
        .with_max_response_bytes(16 * 1024 * 1024 + 1)
        .unwrap_err();
    assert_eq!(*oversized_err.kind(), ErrorKind::InvalidConfig);
    assert_eq!(
        oversized_err.delivery_certainty(),
        DeliveryCertainty::NotSent
    );
    assert_eq!(oversized_err.stage(), ErrorStage::Configuration);
    assert_eq!(oversized_err.command(), None);

    // Poll `Client::connect()` completely outside any Tokio runtime context.
    let waker = Waker::noop();
    let mut cx = Context::from_waker(waker);
    let mock = Arc::new(MockTransport::new());
    let mut fut = Box::pin(Client::connect_with_backend(ClientConfig::default(), mock));
    let res = match fut.as_mut().poll(&mut cx) {
        Poll::Ready(res) => res,
        Poll::Pending => {
            panic!("missing runtime check must complete synchronously without yielding")
        }
    };
    let err = res.expect_err("connect without runtime must return Err");
    #[cfg(not(windows))]
    {
        // `connect()` checks platform before runtime; `connect_with_backend` specifically tests runtime!
    }
    assert_eq!(*err.kind(), ErrorKind::RuntimeUnavailable);
    assert_eq!(err.delivery_certainty(), DeliveryCertainty::NotSent);
    assert_eq!(err.stage(), ErrorStage::Platform);
    assert_eq!(err.command(), None);
}

#[test]
fn l02_platform_model_traits_and_public_connect_rules() {
    #[cfg(not(windows))]
    {
        let rt = rt_current();
        let err = rt.block_on(Client::connect()).unwrap_err();
        assert_eq!(*err.kind(), ErrorKind::UnsupportedPlatform);
        assert_eq!(err.delivery_certainty(), DeliveryCertainty::NotSent);
        assert_eq!(err.stage(), ErrorStage::Platform);
        assert_eq!(err.command(), None);
    }

    let v1 = RemoteControlVersion::new(1, 1, 2);
    let v2 = RemoteControlVersion::new(1, 1, 1);
    assert!(v1 > v2);
    assert_eq!(v1.major(), 1);
    assert_eq!(v1.minor(), 1);
    assert_eq!(v1.patch(), 2);
    assert_eq!(v1.to_string(), "1.1.2");

    let pv = ProductVersion::new("4.0.35".to_string());
    assert_eq!(pv.as_str(), "4.0.35");
    assert_eq!(pv.as_ref(), "4.0.35");
    assert_eq!(pv.to_string(), "4.0.35");
}

#[test]
fn l03_and_l04_starter_rpcs_and_istrial_version_caveat() {
    let rt = rt_current();
    let mock = Arc::new(MockTransport::new());
    mock.set_is_trial(true);

    rt.block_on(async {
        let client = Client::connect_with_backend(ClientConfig::default(), Arc::clone(&mock) as _)
            .await
            .unwrap();

        client.ping().await.unwrap();
        assert_eq!(client.product_version().await.unwrap().as_str(), "4.0.35");
        assert_eq!(
            client.remote_control_version().await.unwrap(),
            RemoteControlVersion::new(1, 1, 2)
        );
        assert!(client.is_trial().await.unwrap());

        mock.set_is_trial(false);
        assert!(!client.is_trial().await.unwrap());

        // L04: On pre-1.1.2 builds or rejected `IsTrial()`, rejection preserves connection
        // and MUST NOT be turned into `Ok(false)` (unknown entitlement).
        mock.push_exchange(ExchangeStep::Response(Err(TransportError::Protocol {
            error: ProtocolError::ApplicationRejected {
                command: "IsTrial",
                status: crate::error::ApplicationStatus::new(404),
            },
            disposition: FrameDisposition::CompleteFrame,
            certainty: DeliveryCertainty::MayHaveExecuted,
        })));
        let err = client.is_trial().await.unwrap_err();
        assert_eq!(err.application_code(), Some(404));
        assert!(matches!(err.kind(), ErrorKind::Application(app) if app.code() == 404));
        assert_eq!(err.delivery_certainty(), DeliveryCertainty::MayHaveExecuted);
        assert_eq!(err.command(), Some("IsTrial"));

        // Connection stays alive on CompleteFrame rejection (gen == 1).
        client.ping().await.unwrap();
        assert_eq!(mock.snapshot().connect_calls, 1);

        client.shutdown().await.unwrap();
    });
}

#[test]
fn l05_fifo_serialization_and_zero_response_crosstalk_across_16_clones() {
    let rt = rt_multi();
    let mock = Arc::new(MockTransport::new());
    rt.block_on(async {
        let client = Client::connect_with_backend(ClientConfig::default(), Arc::clone(&mock) as _)
            .await
            .unwrap();

        let (b1, mut c1) = phase_barrier();
        mock.push_exchange(ExchangeStep::Hold {
            barrier: b1,
            outcome: Ok(ParsedResponse::Ack),
            respect_deadline: true,
            respect_cancel: true,
            late_ok_past_deadline: false,
        });

        let c_first = client.clone();
        let h_first = tokio::spawn(async move { c_first.ping().await });
        c1.wait_reached().await;

        let mut handles = Vec::new();
        for i in 0..16 {
            let cli = client.clone();
            if i % 2 == 0 {
                handles.push(tokio::spawn(async move {
                    let pv = cli.product_version().await?;
                    assert_eq!(pv.as_str(), "4.0.35");
                    Ok::<_, Error>(())
                }));
            } else {
                handles.push(tokio::spawn(async move {
                    let rcv = cli.remote_control_version().await?;
                    assert_eq!(rcv, RemoteControlVersion::new(1, 1, 2));
                    Ok::<_, Error>(())
                }));
            }
        }
        // Let all 16 clones enqueue cleanly.
        while client.shared_for_test().accounting_snapshot().queued_len < 16 {
            tokio::task::yield_now().await;
        }

        c1.release();
        h_first.await.unwrap().unwrap();
        for h in handles {
            h.await.unwrap().unwrap();
        }
        assert_eq!(mock.snapshot().sent_commands.len(), 17);
        client.shutdown().await.unwrap();
    });
}

#[test]
fn l06_bounded_queue_saturation_and_l07_zero_alloc_preflight() {
    let rt = rt_current();
    let mock = Arc::new(MockTransport::new());
    rt.block_on(async {
        let client = Client::connect_with_backend(ClientConfig::default(), Arc::clone(&mock) as _)
            .await
            .unwrap();

        let (b1, mut c1) = phase_barrier();
        mock.push_exchange(ExchangeStep::Hold {
            barrier: b1,
            outcome: Ok(ParsedResponse::Ack),
            respect_deadline: true,
            respect_cancel: true,
            late_ok_past_deadline: false,
        });

        let a_cli = client.clone();
        let active_h = tokio::spawn(async move { a_cli.ping().await });
        c1.wait_reached().await;

        let mut queued = Vec::new();
        for _ in 0..32 {
            let cli = client.clone();
            queued.push(tokio::spawn(async move { cli.ping().await }));
        }
        while client.shared_for_test().accounting_snapshot().queued_len < 32 {
            tokio::task::yield_now().await;
        }

        // L06: 34th call rejects immediately with QueueFull / NotSent; active pipe intact.
        let full_err = client.ping().await.unwrap_err();
        assert_eq!(*full_err.kind(), ErrorKind::QueueFull);
        assert!(full_err.is_queue_full());
        assert_eq!(full_err.delivery_certainty(), DeliveryCertainty::NotSent);
        assert_eq!(full_err.stage(), ErrorStage::Queue);

        // L07: Oversized preflight fails Validation BEFORE reservation even when saturated/idle.
        let big = "a".repeat(70_000);
        let preflight_err = client
            .ping_with_custom_timeout_inner_oversized_check_for_test(&big)
            .await
            .unwrap_err();
        assert_eq!(
            *preflight_err.kind(),
            ErrorKind::InvalidInput(InputFailureKind::RequestTooLarge)
        );
        assert_eq!(
            preflight_err.delivery_certainty(),
            DeliveryCertainty::NotSent
        );
        assert_eq!(
            client
                .shared_for_test()
                .accounting_snapshot()
                .reserved_slots,
            0
        );

        c1.release();
        active_h.await.unwrap().unwrap();
        for q in queued {
            q.await.unwrap().unwrap();
        }
        assert_eq!(mock.snapshot().connect_calls, 1);
        client.shutdown().await.unwrap();
    });
}

impl Client {
    async fn ping_with_custom_timeout_inner_oversized_check_for_test(
        &self,
        term: &str,
    ) -> Result<(), Error> {
        let shared = self.shared_for_test();
        let cfg = shared.config.to_transport_config()?;
        crate::protocol::encode::preflight_encoded_len(&Command::Search { term }, &cfg.limits)
            .map(|_| ())
            .map_err(|e| Error::from_input(e, ErrorStage::Validation, Some("DoSearch")))
    }
}

#[test]
fn l08_unpolled_queued_deadline_and_l09_pre_dispatch_abandonment() {
    let rt = rt_current_paused();
    let mock = Arc::new(MockTransport::new());
    rt.block_on(async {
        let cfg = ClientConfig::default()
            .with_request_timeout(Duration::from_millis(50))
            .unwrap();
        let client = Client::connect_with_backend(cfg, Arc::clone(&mock) as _)
            .await
            .unwrap();

        let (b1, mut c1) = phase_barrier();
        mock.push_exchange(ExchangeStep::Hold {
            barrier: b1,
            outcome: Ok(ParsedResponse::Ack),
            respect_deadline: false,
            respect_cancel: true,
            late_ok_past_deadline: false,
        });

        // Use custom long timeout on active call 1 so it stays alive across `60ms` advance.
        let cli1 = client.clone();
        let h1 = tokio::spawn(async move {
            cli1.ping_with_custom_timeout_for_test(Duration::from_secs(5))
                .await
        });
        c1.wait_reached().await;

        // L09: Enqueue call 2 and immediately drop its future pre-dispatch.
        {
            let waker = Waker::noop();
            let mut cx = Context::from_waker(waker);
            let mut f_drop = Box::pin(client.ping());
            assert!(matches!(f_drop.as_mut().poll(&mut cx), Poll::Pending));
            drop(f_drop);
        }
        tokio::task::yield_now().await;

        // L08: Poll call 3 ONCE to enqueue, then STOP polling its future completely.
        let mut f_unpolled = Box::pin(client.ping());
        {
            let waker = Waker::noop();
            let mut cx = Context::from_waker(waker);
            assert!(matches!(f_unpolled.as_mut().poll(&mut cx), Poll::Pending));
        }

        // Advance Tokio paused time past 50ms request_timeout while call 1 is STILL blocked!
        tokio::time::advance(Duration::from_millis(65)).await;
        tokio::task::yield_now().await;

        // Both abandoned and expired queued requests were swept cleanly BEFORE call 1 finishes!
        let acc = client.shared_for_test().accounting_snapshot();
        assert_eq!(acc.queued_len, 0);
        assert_eq!(acc.queued_bytes, 0);

        // Now release call 1. Only 1 command write was ever sent!
        c1.release();
        h1.await.unwrap().unwrap();
        assert_eq!(mock.snapshot().sent_commands.len(), 1);

        // Polling the unpolled call later yields Timeout / NotSent cleanly.
        let err3 = f_unpolled.await.unwrap_err();
        assert_eq!(*err3.kind(), ErrorKind::Timeout);
        assert_eq!(err3.delivery_certainty(), DeliveryCertainty::NotSent);
        assert_eq!(err3.stage(), ErrorStage::Queue);

        // Next fresh call works on preserved connection.
        client.ping().await.unwrap();
        assert_eq!(mock.snapshot().connect_calls, 1);
        client.shutdown().await.unwrap();
    });
}

#[test]
fn l10_pre_dispatch_cas_tie_and_l11_pre_write_native_abort() {
    // L10: Direct atomic RequestSlot tie test.
    let (tx, mut rx) = oneshot::channel();
    let slot = RequestSlot::new("IsAlive", tx);
    assert!(slot.mark_enqueued());
    let (pre_dispatch, wake) = slot.on_caller_drop();
    assert!(pre_dispatch);
    assert!(wake);
    assert!(!slot.try_claim_for_dispatch());
    assert_eq!(slot.phase(), RequestPhase::Abandoned);
    assert!(rx.try_recv().is_err());

    let (tx2, _rx2) = oneshot::channel();
    let slot2 = RequestSlot::new("IsAlive", tx2);
    assert!(slot2.mark_enqueued());
    assert!(slot2.try_claim_for_dispatch());
    let (pre2, wake2) = slot2.on_caller_drop();
    assert!(!pre2);
    assert!(!wake2);

    // L11: Pre-write transport cancellation preserves NotSent without auto-retry.
    let rt = rt_current();
    let mock = Arc::new(MockTransport::new());
    rt.block_on(async {
        let client = Client::connect_with_backend(ClientConfig::default(), Arc::clone(&mock) as _)
            .await
            .unwrap();
        mock.push_exchange(ExchangeStep::Response(Err(TransportError::Cancelled {
            stage: TransportStage::PreflightPeek,
            certainty: DeliveryCertainty::NotSent,
        })));
        let err = client.ping().await.unwrap_err();
        assert_eq!(*err.kind(), ErrorKind::Cancelled);
        assert_eq!(err.delivery_certainty(), DeliveryCertainty::NotSent);
        assert_eq!(err.stage(), ErrorStage::PreflightPeek);
        assert_eq!(mock.snapshot().sent_commands.len(), 0);
        client.shutdown().await.unwrap();
    });
}

#[test]
fn l12_mid_flight_timeout_reports_may_have_executed_and_no_replay() {
    let rt = rt_current_paused();
    let mock = Arc::new(MockTransport::new());
    rt.block_on(async {
        let cfg = ClientConfig::default()
            .with_request_timeout(Duration::from_millis(80))
            .unwrap();
        let client = Client::connect_with_backend(cfg, Arc::clone(&mock) as _)
            .await
            .unwrap();

        let (b1, mut c1) = phase_barrier();
        mock.push_exchange(ExchangeStep::Hold {
            barrier: b1,
            outcome: Ok(ParsedResponse::Ack),
            respect_deadline: true,
            respect_cancel: true,
            late_ok_past_deadline: false,
        });

        let c_call = client.clone();
        let h = tokio::spawn(async move { c_call.ping().await });
        c1.wait_reached().await;

        tokio::time::advance(Duration::from_millis(90)).await;
        let err = h.await.unwrap().unwrap_err();
        assert_eq!(*err.kind(), ErrorKind::Timeout);
        assert_eq!(err.delivery_certainty(), DeliveryCertainty::MayHaveExecuted);
        assert_eq!(mock.snapshot().sent_commands.len(), 1);
        assert_eq!(mock.snapshot().retire_calls, 1);

        // Fresh call opens generation 2 lazily; timed-out call was never replayed.
        client.ping().await.unwrap();
        assert_eq!(mock.snapshot().connect_calls, 2);
        assert_eq!(mock.snapshot().sent_commands.len(), 2);
        client.shutdown().await.unwrap();
    });
}

#[test]
fn l13_and_l14_post_commit_single_caller_drop_preserves_or_invalidates_cleanly() {
    let rt = rt_current_paused();
    let mock = Arc::new(MockTransport::new());
    rt.block_on(async {
        let cfg = ClientConfig::default()
            .with_request_timeout(Duration::from_millis(200))
            .unwrap();
        let client = Client::connect_with_backend(cfg, Arc::clone(&mock) as _)
            .await
            .unwrap();

        // L13: Caller drops future mid-flight, reply finishes cleanly before deadline -> gen 1 kept!
        let (b1, mut c1) = phase_barrier();
        mock.push_exchange(ExchangeStep::Hold {
            barrier: b1,
            outcome: Ok(ParsedResponse::Ack),
            respect_deadline: true,
            respect_cancel: true,
            late_ok_past_deadline: false,
        });

        {
            let mut fut = Box::pin(client.ping());
            {
                let waker = Waker::noop();
                let mut cx = Context::from_waker(waker);
                assert!(matches!(fut.as_mut().poll(&mut cx), Poll::Pending));
            }
            c1.wait_reached().await;
            drop(fut);
        }
        tokio::task::yield_now().await;
        c1.release();
        tokio::task::yield_now().await;

        client.ping().await.unwrap();
        assert_eq!(
            mock.snapshot().connect_calls,
            1,
            "healthy reply after drop preserves gen 1"
        );
        assert_eq!(mock.snapshot().retire_calls, 0);

        // L14: Caller drops future mid-flight and server stalls past deadline -> invalidates!
        let (b2, mut c2) = phase_barrier();
        mock.push_exchange(ExchangeStep::Hold {
            barrier: b2,
            outcome: Ok(ParsedResponse::Ack),
            respect_deadline: true,
            respect_cancel: true,
            late_ok_past_deadline: false,
        });
        {
            let mut fut2 = Box::pin(client.ping());
            {
                let waker = Waker::noop();
                let mut cx = Context::from_waker(waker);
                assert!(matches!(fut2.as_mut().poll(&mut cx), Poll::Pending));
            }
            c2.wait_reached().await;
            drop(fut2);
        }
        tokio::time::advance(Duration::from_millis(210)).await;
        for _ in 0..5 {
            tokio::task::yield_now().await;
        }
        assert_eq!(
            mock.snapshot().retire_calls,
            1,
            "expired post-drop exchange invalidates gen"
        );

        client.ping().await.unwrap();
        assert_eq!(mock.snapshot().connect_calls, 2);
        client.shutdown().await.unwrap();
    });
}

#[test]
fn l15_complete_frame_keeps_conn_while_invalidation_drains_old_backlog_not_sent() {
    let rt = rt_current();
    let mock = Arc::new(MockTransport::new());
    rt.block_on(async {
        let client = Client::connect_with_backend(ClientConfig::default(), Arc::clone(&mock) as _)
            .await
            .unwrap();

        // CompleteFrame malformed preserves gen 1.
        mock.push_exchange(ExchangeStep::Response(Err(TransportError::Protocol {
            error: ProtocolError::MalformedResponse {
                command: "IsAlive",
                kind: MalformedKind::UnexpectedStatusReply,
            },
            disposition: FrameDisposition::CompleteFrame,
            certainty: DeliveryCertainty::MayHaveExecuted,
        })));
        let err = client.ping().await.unwrap_err();
        assert!(matches!(
            err.kind(),
            ErrorKind::Protocol(ProtocolFailureKind::MalformedResponse)
        ));
        assert_eq!(mock.snapshot().retire_calls, 0);

        // Invalidation during active call drains queued calls 2 & 3 cleanly with NotSent.
        let (b1, mut c1) = phase_barrier();
        mock.push_exchange(ExchangeStep::Hold {
            barrier: b1,
            outcome: Err(TransportError::Io {
                stage: TransportStage::Read,
                win32_code: Some(109),
                certainty: DeliveryCertainty::MayHaveExecuted,
            }),
            respect_deadline: true,
            respect_cancel: true,
            late_ok_past_deadline: false,
        });

        let cl1 = client.clone();
        let h1 = tokio::spawn(async move { cl1.ping().await });
        c1.wait_reached().await;

        let cl2 = client.clone();
        let cl3 = client.clone();
        let h2 = tokio::spawn(async move { cl2.ping().await });
        let h3 = tokio::spawn(async move { cl3.ping().await });
        while client.shared_for_test().accounting_snapshot().queued_len < 2 {
            tokio::task::yield_now().await;
        }

        c1.release();
        let e1 = h1.await.unwrap().unwrap_err();
        assert_eq!(*e1.kind(), ErrorKind::Io);
        assert_eq!(e1.delivery_certainty(), DeliveryCertainty::MayHaveExecuted);

        for h in [h2, h3] {
            let e = h.await.unwrap().unwrap_err();
            assert_eq!(*e.kind(), ErrorKind::ServerClosed);
            assert_eq!(e.delivery_certainty(), DeliveryCertainty::NotSent);
        }

        // Fresh call opens gen 2 cleanly and verifies single-generation invariant.
        client.ping().await.unwrap();
        let snap = mock.snapshot();
        assert_eq!(snap.connect_calls, 2);
        assert_eq!(snap.max_concurrent_sessions, 1);
        assert_eq!(snap.sent_commands.len(), 3);
        client.shutdown().await.unwrap();
    });
}

#[test]
fn l16_reconnect_deadline_clamps_to_remaining_request_budget() {
    let rt = rt_current_paused();
    let mock = Arc::new(MockTransport::new());
    rt.block_on(async {
        let cfg = ClientConfig::default()
            .with_connect_timeout(Duration::from_secs(2))
            .unwrap()
            .with_request_timeout(Duration::from_secs(5))
            .unwrap();
        let client = Client::connect_with_backend(cfg, Arc::clone(&mock) as _)
            .await
            .unwrap();

        let (rb, mut rc) = phase_barrier();
        mock.push_exchange(ExchangeStep::Response(Err(TransportError::Io {
            stage: TransportStage::Read,
            win32_code: Some(109),
            certainty: DeliveryCertainty::MayHaveExecuted,
        })));
        mock.push_retire(RetireStep::Hold {
            barrier: rb,
            result: Ok(()),
        });

        let _ = client.ping().await.unwrap_err();
        rc.wait_reached().await;

        // Enqueue call 2 while generation 1 is retiring (`req_deadline = t0 + 5s`),
        // then advance `3.5s` while retire holds.
        let t_enq = tokio::time::Instant::now();
        let expected_req_deadline = t_enq + Duration::from_secs(5);
        let c2 = client.clone();
        let h2 = tokio::spawn(async move { c2.ping().await });
        while client.shared_for_test().accounting_snapshot().queued_len < 1 {
            tokio::task::yield_now().await;
        }
        tokio::time::advance(Duration::from_millis(3500)).await;
        rc.release();

        h2.await.unwrap().unwrap();
        let snap = mock.snapshot();
        assert_eq!(snap.connect_calls, 2);
        assert!(
            snap.connect_deadlines[1] <= expected_req_deadline,
            "reconnect deadline {:?} exceeded request deadline {:?}",
            snap.connect_deadlines[1],
            expected_req_deadline
        );
        client.shutdown().await.unwrap();
    });
}

#[test]
fn l17_and_l18_idempotent_shutdown_and_last_handle_drop() {
    let rt = rt_multi();
    let mock = Arc::new(MockTransport::new());
    rt.block_on(async {
        let client = Client::connect_with_backend(ClientConfig::default(), Arc::clone(&mock) as _)
            .await
            .unwrap();

        let (b1, mut c1) = phase_barrier();
        mock.push_exchange(ExchangeStep::Hold {
            barrier: b1,
            outcome: Ok(ParsedResponse::Ack),
            respect_deadline: true,
            respect_cancel: true,
            late_ok_past_deadline: false,
        });

        let cl_act = client.clone();
        let act_h = tokio::spawn(async move { cl_act.ping().await });
        c1.wait_reached().await;

        let mut waiters = Vec::new();
        for _ in 0..32 {
            let cli = client.clone();
            waiters.push(tokio::spawn(async move { cli.ping().await }));
        }
        while client.shared_for_test().accounting_snapshot().queued_len < 32 {
            tokio::task::yield_now().await;
        }

        // Shutdown bypasses full 32-slot queue via O(1) control path across concurrent callers!
        let sc1 = client.clone();
        let sc2 = client.clone();
        let sc3 = client.clone();
        let j1 = tokio::spawn(async move { sc1.shutdown().await });
        let j2 = tokio::spawn(async move { sc2.shutdown().await });
        let j3 = tokio::spawn(async move { sc3.shutdown().await });
        j1.await.unwrap().unwrap();
        j2.await.unwrap().unwrap();
        j3.await.unwrap().unwrap();

        let e_act = act_h.await.unwrap().unwrap_err();
        assert_eq!(*e_act.kind(), ErrorKind::Cancelled);
        assert_eq!(
            e_act.delivery_certainty(),
            DeliveryCertainty::MayHaveExecuted
        );

        for w in waiters {
            let err = w.await.unwrap().unwrap_err();
            assert_eq!(*err.kind(), ErrorKind::ClientClosed);
            assert_eq!(err.delivery_certainty(), DeliveryCertainty::NotSent);
        }

        let after_sd = client.ping().await.unwrap_err();
        assert_eq!(*after_sd.kind(), ErrorKind::ClientClosed);
        assert_eq!(after_sd.delivery_certainty(), DeliveryCertainty::NotSent);
    });

    // L18: Final clone drop initiates immediate shutdown cleanly without blocking.
    let mock2 = Arc::new(MockTransport::new());
    rt.block_on(async {
        let client1 =
            Client::connect_with_backend(ClientConfig::default(), Arc::clone(&mock2) as _)
                .await
                .unwrap();
        let client2 = client1.clone();
        drop(client1);
        client2.ping().await.unwrap();
        drop(client2);
        while mock2.snapshot().completed_retires == 0 {
            tokio::task::yield_now().await;
        }
        assert_eq!(mock2.snapshot().retire_calls, 1);
    });
}

#[test]
fn l21b_sticky_coordinator_poison_refuses_replacement_connects() {
    let rt = rt_current();
    let mock = Arc::new(MockTransport::new());
    rt.block_on(async {
        let client = Client::connect_with_backend(ClientConfig::default(), Arc::clone(&mock) as _)
            .await
            .unwrap();
        mock.push_exchange(ExchangeStep::Response(Err(TransportError::Framing {
            stage: TransportStage::Cleanup,
            kind: FramingFailureKind::CompletionUncertain,
            win32_code: None,
            certainty: DeliveryCertainty::MayHaveExecuted,
        })));
        let e1 = client.ping().await.unwrap_err();
        assert_eq!(
            *e1.kind(),
            ErrorKind::Framing(crate::error::FramingKind::CompletionUncertain)
        );
        let e2 = client.ping().await.unwrap_err();
        assert_eq!(*e2.kind(), ErrorKind::CoordinatorPoisoned);
        assert_eq!(e2.delivery_certainty(), DeliveryCertainty::NotSent);
        assert_eq!(mock.snapshot().connect_calls, 1);
    });
}

#[test]
fn l22_compile_time_traits_and_error_redaction() {
    fn assert_send_sync_clone<T: Send + Sync + Clone>() {}
    assert_send_sync_clone::<Client>();
    fn assert_error_traits<T: StdError + Send + Sync + Clone + PartialEq + Eq>() {}
    assert_error_traits::<Error>();

    let err = Error::from_transport(
        TransportError::Unavailable {
            stage: TransportStage::Connect,
            kind: crate::error::AvailabilityKind::Absent,
            win32_code: Some(2),
            certainty: DeliveryCertainty::NotSent,
        },
        Some("IsAlive"),
    );
    assert!(err.source().is_none());
    let dbg = format!("{err:?} | {err}");
    assert!(!dbg.contains("sp_remote_control"));
    assert!(!dbg.contains("\\\\.\\pipe"));
    assert!(dbg.contains("win32 error 2") || dbg.contains("win32_code: Some(2)"));

    let rt = rt_current();
    let mock = Arc::new(MockTransport::new());
    rt.block_on(async {
        let client = Client::connect_with_backend(ClientConfig::default(), Arc::clone(&mock) as _)
            .await
            .unwrap();
        let cdbg = format!("{client:?}");
        assert!(cdbg.contains("Client"));
        assert!(!cdbg.contains("sp_remote_control"));
        client.shutdown().await.unwrap();
    });
}

#[test]
fn l23_l24_l25_independent_queued_deadlines_and_abandoned_sweep_while_active_blocked() {
    let rt = rt_current_paused();
    let mock = Arc::new(MockTransport::new());
    rt.block_on(async {
        let cfg = ClientConfig::default()
            .with_request_timeout(Duration::from_secs(10))
            .unwrap();
        let client = Client::connect_with_backend(cfg, Arc::clone(&mock) as _)
            .await
            .unwrap();

        let (b1, mut c1) = phase_barrier();
        mock.push_exchange(ExchangeStep::Hold {
            barrier: b1,
            outcome: Ok(ParsedResponse::Ack),
            respect_deadline: false,
            respect_cancel: true,
            late_ok_past_deadline: false,
        });

        let c_act = client.clone();
        let act_h = tokio::spawn(async move { c_act.ping().await });
        c1.wait_reached().await;

        // L23: Queued call 2 with short 50ms deadline times out WHILE active call 1 stays blocked!
        let c2 = client.clone();
        let h2 = tokio::spawn(async move {
            c2.ping_with_custom_timeout_for_test(Duration::from_millis(50))
                .await
        });

        // L24: Unpolled queued call 3 with 50ms deadline (never polled after enqueue!).
        let mut f3 = Box::pin(client.ping_with_custom_timeout_for_test(Duration::from_millis(50)));
        {
            let waker = Waker::noop();
            let mut cx = Context::from_waker(waker);
            assert!(matches!(f3.as_mut().poll(&mut cx), Poll::Pending));
        }

        // L25: Enqueue 30 more items (32/32 full), drop all 30 futures while call 1 is STILL blocked!
        {
            let mut drops = Vec::new();
            let waker = Waker::noop();
            let mut cx = Context::from_waker(waker);
            for _ in 0..30 {
                let mut f = Box::pin(client.ping());
                assert!(matches!(f.as_mut().poll(&mut cx), Poll::Pending));
                drops.push(f);
            }
            drop(drops);
        }
        tokio::task::yield_now().await;
        // All 30 abandoned slots freed immediately even while active call 1 stayed blocked!
        assert_eq!(client.shared_for_test().accounting_snapshot().queued_len, 2);

        // Advance past 50ms: L23 active-waiting h2 MUST wake and resolve NOW while act_h stays held!
        tokio::time::advance(Duration::from_millis(60)).await;
        tokio::task::yield_now().await;
        let e2 = h2.await.unwrap().unwrap_err();
        assert_eq!(*e2.kind(), ErrorKind::Timeout);
        assert_eq!(e2.delivery_certainty(), DeliveryCertainty::NotSent);
        assert_eq!(client.shared_for_test().accounting_snapshot().queued_len, 0);
        assert_eq!(
            client.shared_for_test().accounting_snapshot().queued_bytes,
            0
        );

        // Verify call 1 is STILL held open on barrier!
        assert!(!act_h.is_finished());
        c1.release();
        act_h.await.unwrap().unwrap();
        assert_eq!(mock.snapshot().sent_commands.len(), 1);
        assert_eq!(*f3.await.unwrap_err().kind(), ErrorKind::Timeout);
        client.shutdown().await.unwrap();
    });
}

#[test]
fn l26_worker_dropped_before_first_poll_and_l27_initial_connect_drop_retires() {
    // L26: Drop runtime immediately after spawning WorkerTaskFuture BEFORE ever polling it.
    let rt_unpolled = Builder::new_current_thread().enable_all().build().unwrap();
    let shared = ClientShared::new(ClientConfig::default());
    let mock = Arc::new(MockTransport::new());
    let (tx, mut rx) = oneshot::channel();
    let _jh =
        WorkerTaskFuture::spawn_with_backend(rt_unpolled.handle(), Arc::clone(&shared), mock, tx);
    drop(rt_unpolled);
    let startup_err = rx.try_recv().unwrap().unwrap_err();
    assert_eq!(*startup_err.kind(), ErrorKind::RuntimeUnavailable);
    assert_eq!(startup_err.delivery_certainty(), DeliveryCertainty::NotSent);

    // L27: Connect future dropped right as backend returns Ok(session) (ignores cancel -> must still retire!).
    let rt = rt_current();
    let mock2 = Arc::new(MockTransport::new());
    rt.block_on(async {
        let (cb, mut cc) = phase_barrier();
        mock2.push_connect(ConnectStep::HoldIgnoringCancelThenOk(cb));

        {
            let mut connect_fut = Box::pin(Client::connect_with_backend(
                ClientConfig::default(),
                Arc::clone(&mock2) as _,
            ));
            {
                let waker = Waker::noop();
                let mut cx = Context::from_waker(waker);
                assert!(matches!(connect_fut.as_mut().poll(&mut cx), Poll::Pending));
            }
            cc.wait_reached().await;
            drop(connect_fut);
        }
        cc.release();
        while mock2.snapshot().completed_retires == 0 {
            tokio::task::yield_now().await;
        }
        let snap = mock2.snapshot();
        assert_eq!(snap.retire_calls, 1);
        assert_eq!(snap.live_or_retiring_sessions, 0);
    });
}

#[test]
fn l28_shutdown_racing_active_cancel_token_publication() {
    let rt = rt_multi();
    for trigger_before_publish in [false, true] {
        let mock = Arc::new(MockTransport::new());
        let (hb, mut hc) = phase_barrier();
        mock.push_connect(ConnectStep::BeforePublishHookHold {
            barrier: hb,
            result: Ok(()),
        });
        let shared = ClientShared::new(ClientConfig::default());
        let (tx, rx) = oneshot::channel();

        rt.block_on(async {
            let _jh = WorkerTaskFuture::spawn_with_backend(
                &tokio::runtime::Handle::current(),
                Arc::clone(&shared),
                Arc::clone(&mock) as _,
                tx,
            );
            hc.wait_reached().await;
            if trigger_before_publish {
                let _ = shared.initiate_shutdown(ErrorKind::Cancelled);
                hc.release();
            } else {
                hc.release();
                tokio::task::yield_now().await;
                let _ = shared.initiate_shutdown(ErrorKind::Cancelled);
            }
            let startup_res = rx.await.unwrap();
            if startup_res.is_err() {
                mock.wait_until_settled_by(tokio::time::Instant::now() + Duration::from_secs(2))
                    .await
                    .expect("startup failure must retain and settle any opened session");
            } else {
                while mock.snapshot().completed_retires == 0 {
                    tokio::task::yield_now().await;
                }
            }
            assert_eq!(mock.snapshot().live_or_retiring_sessions, 0);
        });
    }
}

#[test]
fn l29_old_generation_outstanding_reservation_preserves_global_capacity() {
    let rt = rt_current();
    let cfg = ClientConfig::default().with_max_queued_requests(2).unwrap();
    let mock = Arc::new(MockTransport::new());
    rt.block_on(async {
        let client = Client::connect_with_backend(cfg, Arc::clone(&mock) as _)
            .await
            .unwrap();
        let shared = client.shared_for_test();

        // Hold an epoch-1 reservation alive BEFORE epoch invalidation (`gen 1 -> gen 2`).
        let old_res = shared.try_reserve(16).unwrap();
        assert_eq!(shared.accounting_snapshot().reserved_slots, 1);

        mock.push_exchange(ExchangeStep::Response(Err(TransportError::Unavailable {
            stage: TransportStage::Read,
            kind: crate::error::AvailabilityKind::ServerClosed,
            win32_code: Some(109),
            certainty: DeliveryCertainty::MayHaveExecuted,
        })));
        assert_eq!(
            client.ping().await.unwrap_err().kind(),
            &ErrorKind::ServerClosed
        );
        assert_eq!(shared.accounting_snapshot().accepting_epoch, 2);
        // CRITICAL: reserved slot counter MUST NOT reset while `old_res` is still alive!
        assert_eq!(shared.accounting_snapshot().reserved_slots, 1);

        // Epoch 2 has only 1 remaining global slot (`1 + 1 == 2`).
        let res_epoch2 = shared.try_reserve(16).unwrap();
        assert_eq!(
            *shared.try_reserve(16).err().unwrap().kind(),
            ErrorKind::QueueFull
        );

        // Old-gen reservation CANNOT enqueue into epoch 2 (`ServerClosed / NotSent`).
        let (tx, _rx) = oneshot::channel();
        let old_slot = RequestSlot::new("IsAlive", tx);
        let err = shared
            .enqueue_reserved(
                old_res,
                CommandId::Rc41,
                b"IsAlive()".to_vec(),
                tokio::time::Instant::now() + Duration::from_secs(1),
                old_slot,
            )
            .unwrap_err();
        assert_eq!(*err.kind(), ErrorKind::ServerClosed);
        assert_eq!(err.delivery_certainty(), DeliveryCertainty::NotSent);
        // Failed enqueue dropped `old_res`, returning `reserved_slots` cleanly to 1 (no underflow).
        assert_eq!(shared.accounting_snapshot().reserved_slots, 1);

        drop(res_epoch2);
        assert_eq!(shared.accounting_snapshot().reserved_slots, 0);
        assert_eq!(shared.accounting_snapshot().reserved_bytes, 0);
        client.shutdown().await.unwrap();
    });
}

#[cfg(windows)]
#[test]
fn l30_retirement_coordinator_zero_lost_wakeup_race_stress() {
    use crate::transport::windows::retirement::RetirementCoordinator;

    let rt = rt_multi();
    rt.block_on(async {
        let coord = RetirementCoordinator::new();
        coord
            .stress_async_wakeup_race(150)
            .await
            .expect("zero lost retirement wakeups under 150 concurrent transitions");
    });
}

#[test]
fn l31_single_request_slot_arbitration_and_strict_success_deadline() {
    // Part A: Simultaneous commit + abandon settlement picks strictly one winner.
    let (tx, mut rx) = oneshot::channel();
    let slot = RequestSlot::new("IsAlive", tx);
    assert!(slot.mark_enqueued());
    assert!(slot.try_claim_for_dispatch());
    assert!(slot.commit_terminal(Ok(ParsedResponse::Ack)));
    assert!(!slot.commit_terminal(Err(Error::new(
        ErrorKind::Timeout,
        DeliveryCertainty::MayHaveExecuted,
        ErrorStage::Read,
        Some("IsAlive"),
        None
    ))));
    assert!(matches!(rx.try_recv(), Ok(Ok(ParsedResponse::Ack))));

    // Dropping the reply sender can synchronously wake a registered receiver.
    // The wake must see the completed cancellation and an unlocked slot.
    struct ObserveCancellation {
        slot: Arc<RequestSlot>,
        observed: std::sync::Mutex<Option<RequestPhase>>,
    }
    impl std::task::Wake for ObserveCancellation {
        fn wake(self: Arc<Self>) {
            *self.observed.lock().unwrap() = self.slot.try_phase();
        }
    }
    let (tx, mut rx) = oneshot::channel();
    let slot = RequestSlot::new("IsAlive", tx);
    assert!(slot.mark_enqueued());
    let observer = Arc::new(ObserveCancellation {
        slot: slot.clone(),
        observed: std::sync::Mutex::new(None),
    });
    let waker = Waker::from(observer.clone());
    assert!(
        std::pin::Pin::new(&mut rx)
            .poll(&mut Context::from_waker(&waker))
            .is_pending()
    );
    assert_eq!(slot.on_caller_drop(), (true, true));
    assert_eq!(
        *observer.observed.lock().unwrap(),
        Some(RequestPhase::Abandoned)
    );
    assert!(matches!(
        rx.try_recv(),
        Err(oneshot::error::TryRecvError::Closed)
    ));

    // Part B: Late transport Ok finishing past deadline is rejected (`MayHaveExecuted`), never Ok!
    let rt = rt_current_paused();
    let mock = Arc::new(MockTransport::new());
    rt.block_on(async {
        let cfg = ClientConfig::default()
            .with_request_timeout(Duration::from_millis(100))
            .unwrap();
        let client = Client::connect_with_backend(cfg, Arc::clone(&mock) as _)
            .await
            .unwrap();

        let (b1, mut c1) = phase_barrier();
        mock.push_exchange(ExchangeStep::Hold {
            barrier: b1,
            outcome: Ok(ParsedResponse::Ack),
            respect_deadline: false,
            respect_cancel: false,
            late_ok_past_deadline: true,
        });

        let c_call = client.clone();
        let h = tokio::spawn(async move { c_call.ping().await });
        c1.wait_reached().await;
        tokio::time::advance(Duration::from_millis(120)).await;
        c1.release();

        let err = h.await.unwrap().unwrap_err();
        assert_eq!(*err.kind(), ErrorKind::Timeout);
        assert_eq!(err.delivery_certainty(), DeliveryCertainty::MayHaveExecuted);
        assert_eq!(mock.snapshot().retire_calls, 1);

        // Part C: Valid Ok committed strictly BEFORE deadline remains observable even if caller polls later.
        let c_ok = client.clone();
        let mut fut_ok = Box::pin(async move { c_ok.ping().await });
        {
            let waker = Waker::noop();
            let mut cx = Context::from_waker(waker);
            let _ = fut_ok.as_mut().poll(&mut cx);
        }
        // Yield once so worker commits Ok within `100ms` deadline.
        for _ in 0..5 {
            tokio::task::yield_now().await;
        }
        tokio::time::advance(Duration::from_millis(250)).await;
        fut_ok
            .await
            .expect("already-committed Ok remains valid across caller lag");
        client.shutdown().await.unwrap();
    });
}

#[test]
fn l33_concurrent_shutdown_callers_share_single_initiation_and_cleanup_deadline() {
    let rt = rt_current_paused();
    let mock = Arc::new(MockTransport::new());
    rt.block_on(async {
        let cfg = ClientConfig::default()
            .with_cleanup_timeout(Duration::from_millis(200))
            .unwrap();
        let client = Client::connect_with_backend(cfg, Arc::clone(&mock) as _)
            .await
            .unwrap();

        // Stall retire beyond shared `200ms` cleanup deadline.
        let (rb, mut rc) = phase_barrier();
        mock.push_retire(RetireStep::Hold {
            barrier: rb,
            result: Ok(()),
        });

        let c_a = client.clone();
        let h_a = tokio::spawn(async move { c_a.shutdown().await });
        rc.wait_reached().await;

        // Advance `150ms`; Caller B invokes shutdown -> MUST NOT reset deadline to `t0 + 350ms`!
        tokio::time::advance(Duration::from_millis(150)).await;
        let c_b = client.clone();
        let h_b = tokio::spawn(async move { c_b.shutdown().await });
        tokio::task::yield_now().await;
        assert!(!h_a.is_finished());
        assert!(!h_b.is_finished());

        // Advance `60ms` (t = 210ms > original 200ms, < hypothetical reset 350ms): BOTH finish CleanupTimedOut!
        tokio::time::advance(Duration::from_millis(60)).await;
        let err_a = h_a.await.unwrap().unwrap_err();
        let err_b = h_b.await.unwrap().unwrap_err();
        assert_eq!(*err_a.kind(), ErrorKind::CleanupTimedOut);
        assert_eq!(*err_b.kind(), ErrorKind::CleanupTimedOut);
        assert_eq!(err_a.delivery_certainty(), DeliveryCertainty::NotSent);
        assert_eq!(err_b.delivery_certainty(), DeliveryCertainty::NotSent);
        rc.release();
    });
}

#[test]
fn l34_missing_timer_driver_documents_expected_tokio_panic() {
    // Verify BOTH:
    // 1. Direct timer construction on `Builder::new_current_thread().build()` (no `.enable_time()`)
    //    panics in Tokio cleanly as documented (`Section 4`, no speculative `catch_unwind` in prod).
    // 2. Client startup initializes timers before spawning its worker, so no backend or native
    //    owner work begins when a custom runtime omits `.enable_time()`.
    let rt_no_time = Builder::new_current_thread().build().unwrap();
    let direct_panic = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        rt_no_time.block_on(async {
            drop(tokio::time::sleep(Duration::from_millis(1)));
        });
    }));
    assert!(
        direct_panic.is_err(),
        "Tokio timer creation without .enable_time() must panic"
    );

    let mock = Arc::new(MockTransport::new());
    let startup_panic = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let _ = rt_no_time.block_on(Client::connect_with_backend(
            ClientConfig::default(),
            Arc::clone(&mock) as _,
        ));
    }));
    assert!(
        startup_panic.is_err(),
        "missing timer driver remains a Tokio panic"
    );
    assert_eq!(mock.snapshot().connect_calls, 0);
}

#[test]
fn l36_initial_connect_failure_and_lazy_reconnect_failure_preserve_not_sent() {
    let rt = rt_current();
    let mock = Arc::new(MockTransport::new());
    mock.push_connect(ConnectStep::Err(TransportError::Unavailable {
        stage: TransportStage::Connect,
        kind: crate::error::AvailabilityKind::Absent,
        win32_code: Some(2),
        certainty: DeliveryCertainty::NotSent,
    }));

    rt.block_on(async {
        let init_err =
            Client::connect_with_backend(ClientConfig::default(), Arc::clone(&mock) as _)
                .await
                .unwrap_err();
        assert_eq!(*init_err.kind(), ErrorKind::PipeAbsent);
        assert!(init_err.is_definitely_not_sent());
        assert!(!init_err.may_have_executed());
        assert_eq!(init_err.win32_code(), Some(2));
        assert_eq!(init_err.command(), None);
        assert!(!init_err.is_timeout());
        assert!(!init_err.is_cancelled());
        assert!(!init_err.is_queue_full());
        assert!(!init_err.is_closed());
    });

    // After connected, invalidate gen 1 -> lazy reconnect fails Absent (NotSent) -> next call recovers Ok!
    let mock2 = Arc::new(MockTransport::new());
    mock2.push_connect(ConnectStep::Ok);
    mock2.push_exchange(ExchangeStep::Response(Err(TransportError::Unavailable {
        stage: TransportStage::Read,
        kind: crate::error::AvailabilityKind::ServerClosed,
        win32_code: Some(109),
        certainty: DeliveryCertainty::MayHaveExecuted,
    })));
    mock2.push_connect(ConnectStep::Err(TransportError::Unavailable {
        stage: TransportStage::Connect,
        kind: crate::error::AvailabilityKind::Busy,
        win32_code: Some(231),
        certainty: DeliveryCertainty::NotSent,
    }));
    mock2.push_connect(ConnectStep::Ok);

    rt.block_on(async {
        let client = Client::connect_with_backend(ClientConfig::default(), Arc::clone(&mock2) as _)
            .await
            .unwrap();
        let e1 = client.ping().await.unwrap_err();
        assert_eq!(*e1.kind(), ErrorKind::ServerClosed);
        assert!(e1.is_closed());
        assert!(e1.may_have_executed());

        let e2 = client.ping().await.unwrap_err();
        assert_eq!(*e2.kind(), ErrorKind::PipeBusy);
        assert!(e2.is_definitely_not_sent());

        client.ping().await.unwrap();
        assert_eq!(mock2.snapshot().connect_calls, 3);
        client.shutdown().await.unwrap();
    });
}

#[test]
fn l37_pre_write_caller_drop_during_lazy_reconnect_keeps_session_and_skips_send() {
    let rt = rt_current();
    let mock = Arc::new(MockTransport::new());
    let (cb2, mut cc2) = phase_barrier();

    mock.push_connect(ConnectStep::Ok);
    mock.push_exchange(ExchangeStep::Response(Err(TransportError::Unavailable {
        stage: TransportStage::Read,
        kind: crate::error::AvailabilityKind::ServerClosed,
        win32_code: Some(109),
        certainty: DeliveryCertainty::MayHaveExecuted,
    })));
    mock.push_connect(ConnectStep::HoldThenOk(cb2));

    rt.block_on(async {
        let client = Client::connect_with_backend(ClientConfig::default(), Arc::clone(&mock) as _)
            .await
            .unwrap();

        // Invalidate gen 1 -> enters Disconnected.
        let e1 = client.ping().await.unwrap_err();
        assert_eq!(*e1.kind(), ErrorKind::ServerClosed);
        assert_eq!(mock.snapshot().sent_commands.len(), 1);

        // Trigger gen 2 lazy reconnect via ping; hold while Connecting.
        let c_trig = client.clone();
        let mut trig_fut = Box::pin(async move { c_trig.ping().await });
        {
            let waker = Waker::noop();
            let mut cx = Context::from_waker(waker);
            let _ = trig_fut.as_mut().poll(&mut cx);
        }
        cc2.wait_reached().await;

        // Drop triggering caller pre-write mid-Connecting, then release pipe connect.
        drop(trig_fut);
        tokio::task::yield_now().await;
        cc2.release();

        // Next call MUST reuse the connected gen 2 session without ever sending
        // the abandoned trigger command.
        let pv = client.product_version().await.unwrap();
        assert_eq!(pv.as_str(), "4.0.35");

        let snap = mock.snapshot();
        assert_eq!(snap.connect_calls, 2);
        assert_eq!(snap.sent_commands.len(), 2);
        assert_eq!(snap.sent_commands[1].0, CommandId::Rc29);

        client.shutdown().await.unwrap();
    });
}

#[test]
fn l38_poisoned_coordinator_status_survives_shutdown_deadline_expiry() {
    let rt = rt_current_paused();
    let mock = Arc::new(MockTransport::new());
    let (rb, mut rc) = phase_barrier();

    mock.push_connect(ConnectStep::Ok);
    mock.push_exchange(ExchangeStep::Response(Err(TransportError::Framing {
        stage: TransportStage::Read,
        kind: FramingFailureKind::CompletionUncertain,
        win32_code: None,
        certainty: DeliveryCertainty::MayHaveExecuted,
    })));
    mock.push_retire(RetireStep::Hold {
        barrier: rb,
        result: Ok(()),
    });

    rt.block_on(async {
        let cfg = ClientConfig::default()
            .with_cleanup_timeout(Duration::from_millis(100))
            .unwrap();
        let client = Client::connect_with_backend(cfg, Arc::clone(&mock) as _)
            .await
            .unwrap();
        let shared = client.shared_for_test();

        let err = client.ping().await.unwrap_err();
        assert_eq!(
            *err.kind(),
            ErrorKind::Framing(crate::error::FramingKind::CompletionUncertain)
        );

        // Stalled Retiring { poison_after_retire: true, .. } now active.
        rc.wait_reached().await;

        let c_sh = client.clone();
        let sh = tokio::spawn(async move { c_sh.shutdown().await });
        tokio::task::yield_now().await;
        tokio::time::advance(Duration::from_millis(120)).await;

        let sh_err = sh.await.unwrap().unwrap_err();
        assert_eq!(*sh_err.kind(), ErrorKind::CleanupTimedOut);
        assert_eq!(shared.lifecycle_status(), LifecycleStatus::Poisoned);

        let after = client.ping().await.unwrap_err();
        assert_eq!(*after.kind(), ErrorKind::CoordinatorPoisoned);
        assert_eq!(after.delivery_certainty(), DeliveryCertainty::NotSent);

        rc.release();
    });
}

#[test]
fn l39_settled_retiring_wins_tie_against_shutdown_deadline() {
    let rt = rt_current_paused();
    let mock = Arc::new(MockTransport::new());
    mock.push_connect(ConnectStep::Ok);
    mock.push_retire(RetireStep::SleepThenOk(Duration::from_millis(200)));

    rt.block_on(async {
        let cfg = ClientConfig::default()
            .with_cleanup_timeout(Duration::from_millis(200))
            .unwrap();
        let client = Client::connect_with_backend(cfg, Arc::clone(&mock) as _)
            .await
            .unwrap();

        let c_sh = client.clone();
        let sh = tokio::spawn(async move { c_sh.shutdown().await });
        tokio::task::yield_now().await;
        tokio::task::yield_now().await;

        // Both RetireStep::SleepThenOk(200ms) and shutdown_deadline (200ms) expire together.
        // Worker polls Retiring before enforcing shutdown_deadline so clean settlement wins.
        tokio::time::advance(Duration::from_millis(200)).await;
        sh.await
            .unwrap()
            .expect("settled retirement winning timer tie must return Ok(())");
        assert_eq!(mock.snapshot().completed_retires, 1);
    });
}

#[test]
fn l40_invalidating_exchange_error_settles_caller_before_retire_finishes() {
    let rt = rt_current_paused();
    let mock = Arc::new(MockTransport::new());
    let (rb, mut rc) = phase_barrier();

    mock.push_connect(ConnectStep::Ok);
    mock.push_exchange(ExchangeStep::Response(Err(TransportError::Unavailable {
        stage: TransportStage::Read,
        kind: crate::error::AvailabilityKind::ServerClosed,
        win32_code: Some(109),
        certainty: DeliveryCertainty::MayHaveExecuted,
    })));
    mock.push_retire(RetireStep::Hold {
        barrier: rb,
        result: Ok(()),
    });

    rt.block_on(async {
        let cfg = ClientConfig::default()
            .with_cleanup_timeout(Duration::from_millis(500))
            .unwrap();
        let client = Client::connect_with_backend(cfg, Arc::clone(&mock) as _)
            .await
            .unwrap();

        let start = tokio::time::Instant::now();
        let rpc_err = client.ping().await.unwrap_err();
        assert_eq!(*rpc_err.kind(), ErrorKind::ServerClosed);
        assert_eq!(start.elapsed(), Duration::ZERO);

        rc.wait_reached().await;
        let c_sh = client.clone();
        let sh = tokio::spawn(async move { c_sh.shutdown().await });
        tokio::task::yield_now().await;
        tokio::time::advance(Duration::from_millis(450)).await;
        assert!(!sh.is_finished());

        tokio::time::advance(Duration::from_millis(60)).await;
        let sh_err = sh.await.unwrap().unwrap_err();
        assert_eq!(*sh_err.kind(), ErrorKind::CleanupTimedOut);
        rc.release();
    });
}

#[test]
fn l41_shutdown_after_prior_retire_timeout_waits_for_coordinator_and_stays_idempotent() {
    let rt = rt_current_paused();
    let mock = Arc::new(MockTransport::new());
    mock.push_connect(ConnectStep::Ok);
    mock.push_exchange(ExchangeStep::Response(Err(TransportError::Unavailable {
        stage: TransportStage::Read,
        kind: crate::error::AvailabilityKind::ServerClosed,
        win32_code: Some(109),
        certainty: DeliveryCertainty::MayHaveExecuted,
    })));
    mock.push_retire(RetireStep::DetachedSleepThenSettle(Duration::from_millis(
        400,
    )));

    rt.block_on(async {
        let cfg = ClientConfig::default()
            .with_cleanup_timeout(Duration::from_millis(100))
            .unwrap();
        let client = Client::connect_with_backend(cfg, Arc::clone(&mock) as _)
            .await
            .unwrap();
        assert_eq!(
            *client.ping().await.unwrap_err().kind(),
            ErrorKind::ServerClosed
        );
        while mock.snapshot().retire_calls == 0 {
            tokio::task::yield_now().await;
        }

        // The generation's own retirement wait expires before shutdown starts.
        tokio::time::advance(Duration::from_millis(110)).await;
        for _ in 0..4 {
            tokio::task::yield_now().await;
        }
        assert_eq!(mock.snapshot().completed_retires, 0);
        assert_eq!(mock.snapshot().live_or_retiring_sessions, 1);

        let c1 = client.clone();
        let c2 = client.clone();
        let s1 = tokio::spawn(async move { c1.shutdown().await });
        let s2 = tokio::spawn(async move { c2.shutdown().await });
        tokio::task::yield_now().await;
        tokio::time::advance(Duration::from_millis(110)).await;
        assert_eq!(
            *s1.await.unwrap().unwrap_err().kind(),
            ErrorKind::CleanupTimedOut
        );
        assert_eq!(
            *s2.await.unwrap().unwrap_err().kind(),
            ErrorKind::CleanupTimedOut
        );

        // The independent owner settles later, but the published timeout stays sticky.
        tokio::time::advance(Duration::from_millis(200)).await;
        for _ in 0..4 {
            tokio::task::yield_now().await;
        }
        assert_eq!(mock.snapshot().completed_retires, 1);
        assert_eq!(mock.snapshot().live_or_retiring_sessions, 0);
        assert_eq!(
            *client.shutdown().await.unwrap_err().kind(),
            ErrorKind::CleanupTimedOut
        );
    });
}

#[test]
fn l42_settlement_after_prior_timeout_but_before_shared_shutdown_deadline_succeeds() {
    let rt = rt_current_paused();
    let mock = Arc::new(MockTransport::new());
    mock.push_connect(ConnectStep::Ok);
    mock.push_exchange(ExchangeStep::Response(Err(TransportError::Unavailable {
        stage: TransportStage::Read,
        kind: crate::error::AvailabilityKind::ServerClosed,
        win32_code: Some(109),
        certainty: DeliveryCertainty::MayHaveExecuted,
    })));
    mock.push_retire(RetireStep::DetachedSleepThenSettle(Duration::from_millis(
        150,
    )));

    rt.block_on(async {
        let cfg = ClientConfig::default()
            .with_cleanup_timeout(Duration::from_millis(100))
            .unwrap();
        let client = Client::connect_with_backend(cfg, Arc::clone(&mock) as _)
            .await
            .unwrap();
        assert_eq!(
            *client.ping().await.unwrap_err().kind(),
            ErrorKind::ServerClosed
        );
        while mock.snapshot().retire_calls == 0 {
            tokio::task::yield_now().await;
        }

        // Let the per-generation retirement wait time out at 100 ms while its owner continues.
        tokio::time::advance(Duration::from_millis(110)).await;
        for _ in 0..4 {
            tokio::task::yield_now().await;
        }
        let shutdown_client = client.clone();
        let shutdown = tokio::spawn(async move { shutdown_client.shutdown().await });
        tokio::task::yield_now().await;
        tokio::time::advance(Duration::from_millis(50)).await;
        shutdown
            .await
            .unwrap()
            .expect("shutdown succeeds only after coordinator reports settlement");
        assert_eq!(mock.snapshot().completed_retires, 1);
    });
}

#[test]
fn l43_shutdown_and_terminal_response_commit_share_one_arbitration_boundary() {
    fn slot_and_entry(
        shared: &Arc<ClientShared>,
    ) -> (
        Arc<RequestSlot>,
        crate::client::state::QueuedEntry,
        oneshot::Receiver<Result<ParsedResponse, Error>>,
    ) {
        let (tx, rx) = oneshot::channel();
        let slot = RequestSlot::new("IsAlive", tx);
        assert!(slot.mark_enqueued());
        assert!(slot.try_claim_for_dispatch());
        assert!(slot.try_enter_native_submission());
        let entry = crate::client::state::QueuedEntry {
            command_id: CommandId::Rc41,
            request_bytes: Vec::new(),
            deadline: tokio::time::Instant::now() + Duration::from_secs(1),
            gen_epoch: 1,
            slot: Arc::clone(&slot),
        };
        shared.state.lock().unwrap().active = Some(crate::client::state::ActiveExchangeRecord {
            slot: Arc::clone(&slot),
            #[cfg(test)]
            bytes_len: 0,
            #[cfg(test)]
            capacity_len: 0,
        });
        (slot, entry, rx)
    }

    let shared_before = ClientShared::new(ClientConfig::default());
    let (_slot, entry, mut rx) = slot_and_entry(&shared_before);
    assert_eq!(
        shared_before.complete_active_request(
            &entry,
            Ok(ParsedResponse::Ack),
            CompletionDisposition::Reuse,
            None,
        ),
        CompletionDisposition::Reuse
    );
    shared_before.initiate_shutdown(ErrorKind::ClientClosed);
    assert!(matches!(rx.try_recv(), Ok(Ok(ParsedResponse::Ack))));

    let shared_after = ClientShared::new(ClientConfig::default());
    let (_slot, entry, mut rx) = slot_and_entry(&shared_after);
    shared_after.initiate_shutdown(ErrorKind::ClientClosed);
    assert_eq!(
        shared_after.complete_active_request(
            &entry,
            Ok(ParsedResponse::Ack),
            CompletionDisposition::Reuse,
            None,
        ),
        CompletionDisposition::Retire
    );
    let Err(err) = rx
        .try_recv()
        .expect("shutdown-winning result must be delivered")
    else {
        panic!("shutdown initiation must reject an uncommitted success");
    };
    assert_eq!(*err.kind(), ErrorKind::Cancelled);
    assert_eq!(err.delivery_certainty(), DeliveryCertainty::MayHaveExecuted);
}

#[test]
fn l45_lazy_reconnect_wait_consumes_only_the_original_request_budget() {
    let rt = rt_current_paused();
    let mock = Arc::new(MockTransport::new());
    mock.push_connect(ConnectStep::Ok);
    mock.push_exchange(ExchangeStep::Response(Err(TransportError::Unavailable {
        stage: TransportStage::Read,
        kind: crate::error::AvailabilityKind::ServerClosed,
        win32_code: Some(109),
        certainty: DeliveryCertainty::MayHaveExecuted,
    })));
    mock.push_retire(RetireStep::DetachedSleepThenSettle(Duration::from_millis(
        500,
    )));

    rt.block_on(async {
        let cfg = ClientConfig::default()
            .with_request_timeout(Duration::from_millis(150))
            .unwrap()
            .with_connect_timeout(Duration::from_secs(1))
            .unwrap()
            .with_cleanup_timeout(Duration::from_millis(100))
            .unwrap();
        let client = Client::connect_with_backend(cfg, Arc::clone(&mock) as _)
            .await
            .unwrap();
        assert_eq!(
            *client.ping().await.unwrap_err().kind(),
            ErrorKind::ServerClosed
        );
        while mock.snapshot().retire_calls == 0 {
            tokio::task::yield_now().await;
        }
        tokio::time::advance(Duration::from_millis(110)).await;
        for _ in 0..4 {
            tokio::task::yield_now().await;
        }
        assert_eq!(mock.snapshot().live_or_retiring_sessions, 1);

        let reconnect_client = client.clone();
        let start = tokio::time::Instant::now();
        let reconnect = tokio::spawn(async move { reconnect_client.ping().await });
        while mock.snapshot().connect_calls < 2 {
            tokio::task::yield_now().await;
        }
        let original_deadline = start + Duration::from_millis(150);
        assert!(mock.snapshot().connect_deadlines[1] <= original_deadline);
        tokio::time::advance(Duration::from_millis(150)).await;
        let err = reconnect.await.unwrap().unwrap_err();
        assert_eq!(err.stage(), ErrorStage::Coordination);
        assert_eq!(err.delivery_certainty(), DeliveryCertainty::NotSent);
        assert!(matches!(
            err.kind(),
            ErrorKind::Framing(crate::error::FramingKind::PreviousGenerationRetiring)
        ));
        assert_eq!(start.elapsed(), Duration::from_millis(150));
        assert_eq!(
            mock.snapshot().sent_commands.len(),
            1,
            "the trigger was never submitted"
        );

        // Let the delayed owner settle; shutdown then observes actual settlement.
        tokio::time::advance(Duration::from_millis(240)).await;
        for _ in 0..4 {
            tokio::task::yield_now().await;
        }
        client.shutdown().await.unwrap();
    });
}

#[test]
fn l47_shutdown_deadline_uses_settlement_time_when_worker_observes_late() {
    let rt = rt_current_paused();

    // Settlement before the shared deadline remains successful even when the
    // retirement future cannot return until after the deadline.
    let before = Arc::new(MockTransport::new());
    before.push_connect(ConnectStep::Ok);
    let (before_barrier, mut before_controller) = phase_barrier();
    before.push_retire(RetireStep::SettleThenHold(before_barrier));
    rt.block_on(async {
        let cfg = ClientConfig::default()
            .with_cleanup_timeout(Duration::from_millis(200))
            .unwrap();
        let client = Client::connect_with_backend(cfg, Arc::clone(&before) as _)
            .await
            .unwrap();
        let shutdown_client = client.clone();
        let shutdown = tokio::spawn(async move { shutdown_client.shutdown().await });
        before_controller.wait_reached().await;
        assert_eq!(before.snapshot().live_or_retiring_sessions, 0);

        tokio::time::advance(Duration::from_millis(220)).await;
        before_controller.release();
        shutdown
            .await
            .unwrap()
            .expect("settlement before deadline wins despite late worker observation");
        drop(client);
    });

    // A detached native owner that settles after the deadline remains a typed
    // cleanup failure even if a later poll sees the coordinator empty.
    let after = Arc::new(MockTransport::new());
    after.push_connect(ConnectStep::Ok);
    after.push_retire(RetireStep::DetachedSleepThenSettle(Duration::from_millis(
        210,
    )));
    rt.block_on(async {
        let cfg = ClientConfig::default()
            .with_cleanup_timeout(Duration::from_millis(200))
            .unwrap();
        let client = Client::connect_with_backend(cfg, Arc::clone(&after) as _)
            .await
            .unwrap();
        let shutdown_client = client.clone();
        let shutdown = tokio::spawn(async move { shutdown_client.shutdown().await });
        tokio::task::yield_now().await;
        tokio::task::yield_now().await;
        let deadline = client
            .shared_for_test()
            .shutdown_deadline()
            .expect("shared shutdown deadline");

        tokio::time::advance(Duration::from_millis(200)).await;
        let err = shutdown.await.unwrap().unwrap_err();
        assert_eq!(*err.kind(), ErrorKind::CleanupTimedOut);
        assert_eq!(err.stage(), ErrorStage::Shutdown);

        tokio::time::advance(Duration::from_millis(20)).await;
        for _ in 0..4 {
            tokio::task::yield_now().await;
        }
        assert_eq!(after.snapshot().completed_retires, 1);
        let late = after.wait_until_settled_by(deadline).await.unwrap_err();
        assert!(matches!(
            late,
            TransportError::Framing {
                kind: FramingFailureKind::CleanupTimedOut,
                ..
            }
        ));
        drop(client);
    });
}

#[test]
fn l48_worker_abort_during_lazy_reconnect_settles_trigger_once_not_sent() {
    use crate::test_support::watchdog::{event, isolated};
    const CHILD: &str = "SOUNDPAD_SDK_M7_L48";
    if crate::test_support::watchdog::child_mode(CHILD).as_deref() != Some("l48".as_ref()) {
        isolated(
            concat!(
                module_path!(),
                "::l48_worker_abort_during_lazy_reconnect_settles_trigger_once_not_sent"
            )
            .strip_prefix("soundpad_sdk::")
            .unwrap(),
            (CHILD, "l48"),
            Duration::from_secs(75),
        );
        return;
    }
    let rt = rt_multi();
    let mock = Arc::new(MockTransport::new());
    let (connect_barrier, mut connect_controller) = phase_barrier();
    mock.push_connect(ConnectStep::Ok);
    mock.push_exchange(ExchangeStep::Response(Err(TransportError::Unavailable {
        stage: TransportStage::Read,
        kind: crate::error::AvailabilityKind::ServerClosed,
        win32_code: Some(109),
        certainty: DeliveryCertainty::MayHaveExecuted,
    })));
    mock.push_connect(ConnectStep::HoldIgnoringCancelThenOk(connect_barrier));

    rt.block_on(async {
        let (client, worker, shared) = tokio::time::timeout(
            Duration::from_secs(10),
            Client::connect_for_abort_test(ClientConfig::default(), Arc::clone(&mock) as _),
        )
        .await
        .expect("initial connection startup should settle")
        .unwrap();
        event(10, shared.epoch_for_debug());
        let first = tokio::time::timeout(Duration::from_secs(10), client.ping())
            .await
            .expect("first request should settle")
            .unwrap_err();
        assert_eq!(*first.kind(), ErrorKind::ServerClosed);
        assert_eq!(
            first.delivery_certainty(),
            DeliveryCertainty::MayHaveExecuted
        );
        event(11, shared.epoch_for_debug());

        let trigger_client = client.clone();
        let mut trigger = tokio::spawn(async move { trigger_client.ping().await });
        {
            let mut reached = std::pin::pin!(connect_controller.reached());
            let phase = std::future::poll_fn(|cx| {
                if let Poll::Ready(outcome) = std::pin::Pin::new(&mut trigger).poll(cx) {
                    let result = match &outcome {
                        Ok(Ok(())) => 0,
                        Ok(Err(err)) => {
                            event(27, err.stage() as u64);
                            event(28, err.delivery_certainty() as u64);
                            match err.kind() {
                                ErrorKind::Timeout => 1,
                                ErrorKind::Cancelled => 2,
                                ErrorKind::WorkerLost => 3,
                                ErrorKind::ServerClosed => 4,
                                ErrorKind::ClientClosed => 5,
                                ErrorKind::CoordinatorPoisoned => 6,
                                ErrorKind::CleanupTimedOut => 7,
                                ErrorKind::PipeBusy => 8,
                                ErrorKind::PipeAbsent => 9,
                                ErrorKind::Io => 10,
                                _ => 11,
                            }
                        }
                        Err(err) if err.is_cancelled() => 12,
                        Err(_) => 13,
                    };
                    event(12, result);
                    event(18, shared.epoch_for_debug());
                    let queue = shared.accounting_snapshot();
                    event(29, queue.queued_len as u64);
                    event(30, queue.reserved_slots as u64);
                    panic!(
                        "trigger settled before the reconnect barrier: {outcome:?}; queue={:?}; transport={:?}",
                        shared.accounting_snapshot(), mock.snapshot()
                    );
                }
                reached.as_mut().poll(cx)
            });
            match tokio::time::timeout(Duration::from_secs(10), phase).await {
                Ok(Ok(())) => {}
                failure => {
                    event(13, u64::from(failure.is_ok()));
                    event(18, shared.epoch_for_debug());
                    event(19, mock.snapshot().connect_calls as u64);
                    let queue = shared.accounting_snapshot();
                    event(29, queue.queued_len as u64);
                    event(30, queue.reserved_slots as u64);
                    panic!(
                        "lazy reconnect did not reach the held phase: {failure:?}; queue={:?}; transport={:?}",
                        shared.accounting_snapshot(), mock.snapshot()
                    )
                }
            }
        }
        assert!(shared.accounting_snapshot().active_in_flight);
        event(14, shared.epoch_for_debug());

        worker.abort();
        let worker_result = tokio::time::timeout(Duration::from_secs(10), worker)
            .await
            .expect("aborted worker should finish");
        assert!(worker_result.unwrap_err().is_cancelled());
        event(15, 1);
        let trigger_result = tokio::time::timeout(Duration::from_secs(10), trigger)
            .await
            .expect("worker loss should settle the reconnect trigger");
        let trigger_err = trigger_result.unwrap().unwrap_err();
        assert_eq!(*trigger_err.kind(), ErrorKind::WorkerLost);
        assert_eq!(trigger_err.delivery_certainty(), DeliveryCertainty::NotSent);
        assert_eq!(shared.lifecycle_status(), LifecycleStatus::WorkerLost);
        event(16, 1);

        // The abandoned reconnect future is gone; releasing its barrier cannot
        // create a replacement session or submit the trigger request.
        connect_controller.release();
        let snapshot = mock.snapshot();
        assert_eq!(snapshot.connect_calls, 2);
        assert_eq!(snapshot.sent_commands.len(), 1);
        assert_eq!(snapshot.live_or_retiring_sessions, 0);
        event(17, snapshot.sent_commands.len() as u64);
        drop(client);
    });
}

fn reconnecting_backend(step: ConnectStep) -> Arc<MockTransport> {
    let mock = Arc::new(MockTransport::new());
    mock.push_connect(ConnectStep::Ok);
    mock.push_exchange(ExchangeStep::Response(Err(TransportError::Unavailable {
        stage: TransportStage::Read,
        kind: crate::error::AvailabilityKind::ServerClosed,
        win32_code: Some(109),
        certainty: DeliveryCertainty::MayHaveExecuted,
    })));
    mock.push_connect(step);
    mock
}

#[test]
fn l54_shutdown_signal_cancels_held_reconnect_and_settles_trigger() {
    let rt = rt_current();
    let (barrier, mut controller) = phase_barrier();
    let mock = reconnecting_backend(ConnectStep::HoldThenOk(barrier));
    rt.block_on(async {
        let client = Client::connect_with_backend(ClientConfig::default(), Arc::clone(&mock) as _)
            .await
            .unwrap();
        assert_eq!(
            *client.ping().await.unwrap_err().kind(),
            ErrorKind::ServerClosed
        );
        let mut trigger = Box::pin(client.ping());
        assert!(
            trigger
                .as_mut()
                .poll(&mut Context::from_waker(Waker::noop()))
                .is_pending()
        );
        tokio::time::timeout(Duration::from_secs(2), controller.wait_reached())
            .await
            .expect("worker reaches the reconnect barrier");

        // Initiate on another thread while the worker runtime sits idle, then
        // drive the worker again. The barrier remains held throughout shutdown.
        std::thread::scope(|scope| {
            scope
                .spawn(|| {
                    client
                        .shared_for_test()
                        .initiate_shutdown(ErrorKind::ClientClosed)
                })
                .join()
                .unwrap();
        });
        tokio::time::timeout(Duration::from_secs(2), client.shutdown())
            .await
            .expect("worker observes the shutdown notification")
            .expect("reconnect cancels and the coordinator settles");
        let err = tokio::time::timeout(Duration::from_secs(2), trigger)
            .await
            .expect("reconnect trigger settles")
            .unwrap_err();
        assert_eq!(*err.kind(), ErrorKind::Cancelled);
        assert_eq!(err.stage(), ErrorStage::Connect);
        assert_eq!(err.delivery_certainty(), DeliveryCertainty::NotSent);
        assert_eq!(mock.snapshot().sent_commands.len(), 1);
        assert_eq!(mock.snapshot().live_or_retiring_sessions, 0);
    });
}

#[test]
fn l55_panic_and_runtime_destruction_settle_held_reconnect_trigger() {
    for panic_worker in [false, true] {
        let rt = rt_current();
        let (barrier, mut controller) = phase_barrier();
        let step = if panic_worker {
            ConnectStep::PanicAfterHold(barrier)
        } else {
            ConnectStep::HoldIgnoringCancelThenOk(barrier)
        };
        let mock = reconnecting_backend(step);
        let (client, worker, shared) = rt
            .block_on(Client::connect_for_abort_test(
                ClientConfig::default(),
                Arc::clone(&mock) as _,
            ))
            .unwrap();
        assert_eq!(
            *rt.block_on(client.ping()).unwrap_err().kind(),
            ErrorKind::ServerClosed
        );
        let mut trigger = Box::pin(client.ping());
        rt.block_on(async {
            assert!(
                trigger
                    .as_mut()
                    .poll(&mut Context::from_waker(Waker::noop()))
                    .is_pending()
            );
            tokio::time::timeout(Duration::from_secs(2), controller.wait_reached())
                .await
                .expect("worker reaches the reconnect barrier");
        });
        assert!(shared.accounting_snapshot().active_in_flight);
        if panic_worker {
            controller.release();
            let worker_result = rt.block_on(async {
                tokio::time::timeout(Duration::from_secs(2), worker)
                    .await
                    .expect("worker finishes unwinding")
            });
            assert!(worker_result.unwrap_err().is_panic());
        }
        drop(rt);
        let Poll::Ready(Err(err)) = trigger
            .as_mut()
            .poll(&mut Context::from_waker(Waker::noop()))
        else {
            panic!("worker loss must settle the trigger without another runtime poll");
        };
        assert_eq!(*err.kind(), ErrorKind::WorkerLost);
        assert_eq!(err.delivery_certainty(), DeliveryCertainty::NotSent);
        assert_eq!(mock.snapshot().sent_commands.len(), 1);
        assert_eq!(mock.snapshot().live_or_retiring_sessions, 0);
    }
}
