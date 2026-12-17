//! Deterministic tests for admission at the caller-visible completion boundary.

#![forbid(unsafe_code)]

use std::future::Future;
use std::sync::{Arc, Mutex, mpsc};
use std::task::{Context, Poll, Wake, Waker};
use std::time::Duration;

use tokio::sync::oneshot;
use tokio::time::{Instant, timeout};

use super::mock_transport::{
    BarrierPair, ConnectStep, ExchangeStep, MockTransport, RetireStep, phase_barrier,
};
use crate::client::state::{ClientShared, LifecycleStatus, RequestPhase, RequestSlot};
use crate::error::{
    AvailabilityKind, FrameDisposition, FramingFailureKind, MalformedKind, ProtocolError,
    TransportError, TransportStage,
};
use crate::protocol::command::CommandId;
use crate::protocol::response::ParsedResponse;
use crate::{
    Client, ClientConfig, DeliveryCertainty, Error, ErrorKind, ErrorStage, FramingKind,
    ProtocolFailureKind, Volume,
};

pub(crate) const WATCHDOG: Duration = Duration::from_secs(10);

/// The oneshot stores its result before waking this caller. Pause that wake
/// so an independent caller can poll after publication but before the worker
/// continues. No worker hook or elapsed-time scheduling assumption is needed.
struct ReplyGate {
    published: Mutex<Option<oneshot::Sender<()>>>,
    resume: Mutex<mpsc::Receiver<()>>,
    panic_on_resume: bool,
}

impl Wake for ReplyGate {
    fn wake(self: Arc<Self>) {
        let published = self.published.lock().unwrap().take();
        if let Some(published) = published {
            let _ = published.send(());
            self.resume
                .lock()
                .unwrap()
                .recv_timeout(WATCHDOG)
                .expect("test releases the caller wake");
            assert!(
                !self.panic_on_resume,
                "controlled panic during terminal delivery"
            );
        }
    }
}

pub(crate) fn reply_gate() -> (Waker, oneshot::Receiver<()>, mpsc::Sender<()>) {
    gated_reply(false)
}

fn gated_reply(panic_on_resume: bool) -> (Waker, oneshot::Receiver<()>, mpsc::Sender<()>) {
    let (published, observed) = oneshot::channel();
    let (resume, release) = mpsc::channel();
    let waker = Waker::from(Arc::new(ReplyGate {
        published: Mutex::new(Some(published)),
        resume: Mutex::new(release),
        panic_on_resume,
    }));
    (waker, observed, resume)
}

fn runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .unwrap()
}

pub(crate) fn gate_config() -> ClientConfig {
    let budget = WATCHDOG * 2;
    ClientConfig::default()
        .with_connect_timeout(budget)
        .unwrap()
        .with_request_timeout(budget)
        .unwrap()
        .with_cleanup_timeout(budget)
        .unwrap()
}

fn held_exchange(
    barrier: BarrierPair,
    outcome: Result<ParsedResponse, TransportError>,
) -> ExchangeStep {
    ExchangeStep::Hold {
        barrier,
        outcome,
        respect_deadline: true,
        respect_cancel: true,
        late_ok_past_deadline: false,
    }
}

fn assert_error(error: &Error, kind: ErrorKind, stage: ErrorStage, certainty: DeliveryCertainty) {
    assert_eq!(
        (*error.kind(), error.stage(), error.delivery_certainty()),
        (kind, stage, certainty)
    );
}

fn queued_epochs(shared: &ClientShared) -> Vec<(CommandId, u64, RequestPhase)> {
    shared
        .state
        .lock()
        .unwrap()
        .queued
        .iter()
        .map(|entry| (entry.command_id, entry.gen_epoch, entry.slot.phase()))
        .collect()
}

fn peer_disconnect() -> TransportError {
    TransportError::Unavailable {
        stage: TransportStage::Read,
        kind: AvailabilityKind::ServerClosed,
        win32_code: Some(109),
        certainty: DeliveryCertainty::MayHaveExecuted,
    }
}

#[test]
fn l57_invalidating_error_publication_fences_fresh_admission_and_retirement() {
    runtime().block_on(async {
        let mock = Arc::new(MockTransport::new());
        let (exchange, mut exchange_control) = phase_barrier();
        mock.push_exchange(held_exchange(exchange, Err(peer_disconnect())));
        let (retire, mut retire_control) = phase_barrier();
        mock.push_retire(RetireStep::Hold { barrier: retire, result: Ok(()) });
        let client = Client::connect_with_backend(gate_config(), mock.clone())
            .await.unwrap();
        let shared = client.shared_for_test();
        let old_epoch = shared.accounting_snapshot().accepting_epoch;
        let (publication, observed, resume) = reply_gate();
        let mut original = Box::pin(client.set_volume(Volume::try_new(37).unwrap()));
        assert!(original.as_mut().poll(&mut Context::from_waker(&publication)).is_pending());
        timeout(WATCHDOG, exchange_control.wait_reached()).await.unwrap();

        let reserve = shared.try_reserve(b"IsAlive()".len()).unwrap();
        let mut stale = Box::pin(client.product_version());
        let mut context = Context::from_waker(Waker::noop());
        assert!(stale.as_mut().poll(&mut context).is_pending());
        assert_eq!(queued_epochs(shared), [(CommandId::Rc29, old_epoch, RequestPhase::Enqueued)]);
        exchange_control.release();
        timeout(WATCHDOG, observed).await.unwrap().unwrap();

        assert!(client.capability_snapshot().is_none());
        let Poll::Ready(Err(error)) = original.as_mut().poll(&mut context) else {
            panic!("active failure must be observable at its wake");
        };
        assert_error(&error, ErrorKind::ServerClosed, ErrorStage::Read, DeliveryCertainty::MayHaveExecuted);
        let mut trigger = Box::pin(client.volume());
        assert!(trigger.as_mut().poll(&mut context).is_pending());
        let at_publication = shared.accounting_snapshot();
        let epochs = queued_epochs(shared);
        let transport_at_publication = mock.snapshot();
        eprintln!("at publication: error={error:?}; accounting={at_publication:?}; entries={epochs:?}; transport={transport_at_publication:?}");
        resume.send(()).unwrap();

        timeout(WATCHDOG, retire_control.wait_reached()).await.unwrap();
        let stale_error = timeout(WATCHDOG, stale).await.unwrap().unwrap_err();
        assert_error(&stale_error, ErrorKind::ServerClosed, ErrorStage::Queue, DeliveryCertainty::NotSent);
        let (tx, _rx) = oneshot::channel();
        let held_slot = RequestSlot::new("IsAlive", tx);
        let held_error = shared.enqueue_reserved(
            reserve,
            CommandId::Rc41,
            b"IsAlive()".to_vec(),
            Instant::now() + WATCHDOG,
            held_slot.clone(),
        ).unwrap_err();
        assert_error(&held_error, ErrorKind::ServerClosed, ErrorStage::Queue, DeliveryCertainty::NotSent);
        assert_eq!(held_slot.phase(), RequestPhase::Reserved);

        let trigger_result = trigger.as_mut().poll(&mut context);
        let during_retirement = shared.accounting_snapshot();
        let retirement = mock.snapshot();
        eprintln!("during retirement: trigger={trigger_result:?}; accounting={during_retirement:?}; transport={retirement:?}");
        assert!(trigger_result.is_pending(), "fresh request was rejected: {trigger_result:?}");
        assert_eq!(at_publication.accepting_epoch, old_epoch + 1);
        assert!(epochs.contains(&(CommandId::Rc37, old_epoch + 1, RequestPhase::Enqueued)));
        assert_eq!(at_publication.reserved_slots, 1);
        assert_eq!(at_publication.reserved_bytes, b"IsAlive()".len());
        assert_eq!(during_retirement.reserved_slots, 0);
        assert_eq!(during_retirement.queued_len, 1);
        assert_eq!(retirement.connect_calls, 1);
        assert_eq!(retirement.completed_retires, 0);
        assert_eq!(retirement.live_or_retiring_sessions, 1);
        assert_eq!(retirement.sent_commands, [(CommandId::Rc39, b"SetVolume(37)".to_vec())]);

        mock.push_exchange(ExchangeStep::Response(Ok(ParsedResponse::Volume(Volume::try_new(37).unwrap()))));
        retire_control.release();
        assert_eq!(timeout(WATCHDOG, trigger).await.unwrap().unwrap().get(), 37);
        assert_eq!(client.capability_snapshot().unwrap().remote_control_version(), crate::Evidence::Unknown);
        let after = mock.snapshot();
        assert_eq!(after.connect_calls, 2);
        assert_eq!(after.completed_retires, 1);
        assert_eq!(after.max_concurrent_sessions, 1);
        assert_eq!(
            after.sent_commands,
            [(CommandId::Rc39, b"SetVolume(37)".to_vec()), (CommandId::Rc37, b"GetVolume()".to_vec())]
        );
        client.shutdown().await.unwrap();
    });
}

#[test]
fn l58_late_parsed_response_advances_epoch_at_publication() {
    type EpochObservation = Option<(u64, bool)>;

    struct ObserveEpoch {
        shared: Arc<ClientShared>,
        epoch: Mutex<Option<oneshot::Sender<EpochObservation>>>,
    }
    impl Wake for ObserveEpoch {
        fn wake(self: Arc<Self>) {
            let sender = self.epoch.lock().unwrap().take();
            if let Some(sender) = sender {
                let epoch = self
                    .shared
                    .state
                    .try_lock()
                    .ok()
                    .map(|s| (s.accepting_epoch, s.established.is_none()));
                let _ = sender.send(epoch);
            }
        }
    }

    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .start_paused(true)
        .build()
        .unwrap()
        .block_on(async {
            let mock = Arc::new(MockTransport::new());
            let (exchange, mut control) = phase_barrier();
            mock.push_exchange(ExchangeStep::Hold {
                barrier: exchange,
                outcome: Ok(ParsedResponse::Ack),
                respect_deadline: false,
                respect_cancel: true,
                late_ok_past_deadline: true,
            });
            let (retire, mut retire_control) = phase_barrier();
            mock.push_retire(RetireStep::Hold {
                barrier: retire,
                result: Ok(()),
            });
            let budget = Duration::from_millis(50);
            let cfg = ClientConfig::default()
                .with_request_timeout(budget)
                .unwrap();
            let client = Client::connect_with_backend(cfg, mock.clone())
                .await
                .unwrap();
            let shared = client.shared_for_test();
            let old_epoch = shared.accounting_snapshot().accepting_epoch;
            let (tx, rx) = oneshot::channel();
            let waker = Waker::from(Arc::new(ObserveEpoch {
                shared: shared.clone(),
                epoch: Mutex::new(Some(tx)),
            }));
            let mut expired = Box::pin(client.ping());
            assert!(
                expired
                    .as_mut()
                    .poll(&mut Context::from_waker(&waker))
                    .is_pending()
            );
            timeout(WATCHDOG, control.wait_reached()).await.unwrap();
            tokio::time::advance(budget + Duration::from_millis(1)).await;
            control.release();
            assert_eq!(
                timeout(WATCHDOG, rx).await.unwrap().unwrap(),
                Some((old_epoch + 1, true))
            );
            let error = expired.await.unwrap_err();
            assert_error(
                &error,
                ErrorKind::Timeout,
                ErrorStage::Read,
                DeliveryCertainty::MayHaveExecuted,
            );
            assert_eq!(error.command(), Some("IsAlive"));
            timeout(WATCHDOG, retire_control.wait_reached())
                .await
                .unwrap();
            let mut fresh = Box::pin(client.volume());
            assert!(
                fresh
                    .as_mut()
                    .poll(&mut Context::from_waker(Waker::noop()))
                    .is_pending()
            );
            assert_eq!(
                queued_epochs(shared),
                [(CommandId::Rc37, old_epoch + 1, RequestPhase::Enqueued)]
            );
            assert_eq!(mock.snapshot().connect_calls, 1);
            assert_eq!(mock.snapshot().sent_commands.len(), 1);
            mock.push_exchange(ExchangeStep::Response(Ok(ParsedResponse::Volume(
                Volume::MAX,
            ))));
            retire_control.release();
            assert_eq!(
                timeout(WATCHDOG, fresh).await.unwrap().unwrap(),
                Volume::MAX
            );
            assert_eq!(mock.snapshot().connect_calls, 2);
            assert_eq!(
                mock.snapshot().sent_commands,
                [
                    (CommandId::Rc41, b"IsAlive()".to_vec()),
                    (CommandId::Rc37, b"GetVolume()".to_vec()),
                ]
            );
            client.shutdown().await.unwrap();
        });
}

#[test]
fn l59_exchange_and_reconnect_poison_fence_admission_before_publication() {
    for poison_on_reconnect in [false, true] {
        runtime().block_on(async {
            let mock = Arc::new(MockTransport::new());
            let stage = if poison_on_reconnect {
                TransportStage::Connect
            } else {
                TransportStage::Read
            };
            let poison = TransportError::Framing {
                stage,
                kind: FramingFailureKind::CompletionUncertain,
                win32_code: None,
                certainty: DeliveryCertainty::MayHaveExecuted,
            };
            let (phase, mut phase_control) = phase_barrier();
            if poison_on_reconnect {
                mock.push_connect(ConnectStep::Ok);
                mock.push_connect(ConnectStep::BeforePublishHookHold {
                    barrier: phase,
                    result: Err(poison),
                });
                mock.push_exchange(ExchangeStep::Response(Err(peer_disconnect())));
            } else {
                mock.push_exchange(held_exchange(phase, Err(poison)));
            }
            let client = Client::connect_with_backend(gate_config(), mock.clone())
                .await
                .unwrap();
            let shared = client.shared_for_test();
            if poison_on_reconnect {
                assert_eq!(
                    client.ping().await.unwrap_err().kind(),
                    &ErrorKind::ServerClosed
                );
            }
            let old_epoch = shared.accounting_snapshot().accepting_epoch;
            let (waker, observed, resume) = reply_gate();
            let mut failed = Box::pin(client.ping());
            assert!(
                failed
                    .as_mut()
                    .poll(&mut Context::from_waker(&waker))
                    .is_pending()
            );
            timeout(WATCHDOG, phase_control.wait_reached())
                .await
                .unwrap();
            phase_control.release();
            timeout(WATCHDOG, observed).await.unwrap().unwrap();
            let error = failed.await.unwrap_err();
            let (stage, certainty) = if poison_on_reconnect {
                (ErrorStage::Connect, DeliveryCertainty::NotSent)
            } else {
                (ErrorStage::Read, DeliveryCertainty::MayHaveExecuted)
            };
            assert_error(
                &error,
                ErrorKind::Framing(FramingKind::CompletionUncertain),
                stage,
                certainty,
            );
            assert!(client.capability_snapshot().is_none());
            assert_eq!(shared.lifecycle_status(), LifecycleStatus::Poisoned);
            assert_eq!(shared.accounting_snapshot().accepting_epoch, old_epoch + 1);
            assert_error(
                &timeout(WATCHDOG, client.volume())
                    .await
                    .unwrap()
                    .unwrap_err(),
                ErrorKind::CoordinatorPoisoned,
                ErrorStage::Queue,
                DeliveryCertainty::NotSent,
            );
            resume.send(()).unwrap();
            client.shutdown().await.unwrap();
            assert_eq!(shared.lifecycle_status(), LifecycleStatus::Poisoned);
            let snapshot = mock.snapshot();
            assert_eq!(
                snapshot.connect_calls,
                if poison_on_reconnect { 2 } else { 1 }
            );
            assert_eq!(
                snapshot.sent_commands,
                [(CommandId::Rc41, b"IsAlive()".to_vec())]
            );
        });
    }
}

#[test]
fn l60_shutdown_during_error_delivery_drains_new_admission_without_reconnect() {
    runtime().block_on(async {
        let mock = Arc::new(MockTransport::new());
        let (exchange, mut exchange_control) = phase_barrier();
        mock.push_exchange(held_exchange(exchange, Err(peer_disconnect())));
        let (retire, mut retire_control) = phase_barrier();
        mock.push_retire(RetireStep::Hold {
            barrier: retire,
            result: Ok(()),
        });
        let client = Client::connect_with_backend(gate_config(), mock.clone())
            .await
            .unwrap();
        let shared = client.shared_for_test();
        let old_epoch = shared.accounting_snapshot().accepting_epoch;
        let (waker, observed, resume) = reply_gate();
        let mut first = Box::pin(client.ping());
        assert!(
            first
                .as_mut()
                .poll(&mut Context::from_waker(&waker))
                .is_pending()
        );
        timeout(WATCHDOG, exchange_control.wait_reached())
            .await
            .unwrap();
        exchange_control.release();
        timeout(WATCHDOG, observed).await.unwrap().unwrap();
        assert_error(
            &first.await.unwrap_err(),
            ErrorKind::ServerClosed,
            ErrorStage::Read,
            DeliveryCertainty::MayHaveExecuted,
        );
        let mut fresh = Box::pin(client.volume());
        let mut ctx = Context::from_waker(Waker::noop());
        assert!(fresh.as_mut().poll(&mut ctx).is_pending());
        assert_eq!(
            queued_epochs(shared),
            [(CommandId::Rc37, old_epoch + 1, RequestPhase::Enqueued)]
        );
        let mut shutdown = Box::pin(client.shutdown());
        assert!(shutdown.as_mut().poll(&mut ctx).is_pending());
        assert!(client.capability_snapshot().is_none());
        assert_error(
            &timeout(WATCHDOG, fresh).await.unwrap().unwrap_err(),
            ErrorKind::ClientClosed,
            ErrorStage::Queue,
            DeliveryCertainty::NotSent,
        );
        assert_error(
            &timeout(WATCHDOG, client.ping()).await.unwrap().unwrap_err(),
            ErrorKind::ClientClosed,
            ErrorStage::Queue,
            DeliveryCertainty::NotSent,
        );
        assert!(shared.accounting_snapshot().active_in_flight);
        resume.send(()).unwrap();
        timeout(WATCHDOG, retire_control.wait_reached())
            .await
            .unwrap();
        assert!(shutdown.as_mut().poll(&mut ctx).is_pending());
        assert_eq!(mock.snapshot().live_or_retiring_sessions, 1);
        retire_control.release();
        timeout(WATCHDOG, shutdown).await.unwrap().unwrap();
        let snapshot = mock.snapshot();
        assert_eq!(snapshot.live_or_retiring_sessions, 0);
        assert_eq!(snapshot.connect_calls, 1);
        assert_eq!(
            snapshot.sent_commands,
            [(CommandId::Rc41, b"IsAlive()".to_vec())]
        );
    });
}

#[test]
fn l64_detached_interruptions_survive_a_panicking_first_wake() {
    struct PanicOnDrop;
    impl Drop for PanicOnDrop {
        fn drop(&mut self) {
            panic!("controlled panic while dropping the wake payload");
        }
    }
    struct PanicWake;
    impl Wake for PanicWake {
        fn wake(self: Arc<Self>) {
            std::panic::panic_any(PanicOnDrop);
        }
    }
    let waker = Waker::from(Arc::new(PanicWake));
    for kind in [
        ErrorKind::Timeout,
        ErrorKind::ClientClosed,
        ErrorKind::WorkerLost,
    ] {
        let shared = ClientShared::new(ClientConfig::new());
        let deadline = Instant::now() + WATCHDOG;
        let enqueue = || {
            let (tx, rx) = oneshot::channel();
            let slot = RequestSlot::new("IsAlive", tx);
            shared
                .enqueue_reserved(
                    shared.try_reserve(9).unwrap(),
                    CommandId::Rc41,
                    b"IsAlive()".to_vec(),
                    deadline,
                    slot.clone(),
                )
                .unwrap();
            (slot, rx)
        };
        let (first, mut rx1) = enqueue();
        let (second, mut rx2) = enqueue();
        assert!(
            std::pin::Pin::new(&mut rx1)
                .poll(&mut Context::from_waker(&waker))
                .is_pending()
        );
        match kind {
            ErrorKind::Timeout => shared.sweep_queued(deadline),
            ErrorKind::ClientClosed => {
                drop(shared.initiate_shutdown(kind));
            }
            _ => shared.fail_closed_on_worker_loss(),
        }
        for (slot, rx) in [(first, &mut rx1), (second, &mut rx2)] {
            assert_eq!(slot.phase(), RequestPhase::Settled);
            assert_error(
                &rx.try_recv().unwrap().unwrap_err(),
                kind,
                ErrorStage::Queue,
                DeliveryCertainty::NotSent,
            );
        }
        assert_eq!(shared.accounting_snapshot().queued_bytes, 0);
        assert!(shared.pop_dispatchable().is_none());
    }
}

#[test]
fn l67_panicking_shutdown_waiter_during_worker_loss() {
    use crate::test_support::watchdog::{child_mode, isolated};
    const CHILD: &str = "SOUNDPAD_SDK_L67";
    if child_mode(CHILD).as_deref() != Some("l67".as_ref()) {
        isolated(
            concat!(
                module_path!(),
                "::l67_panicking_shutdown_waiter_during_worker_loss"
            )
            .strip_prefix("soundpad_sdk::")
            .unwrap(),
            (CHILD, "l67"),
            WATCHDOG * 3,
        );
        return;
    }
    runtime().block_on(async {
        let mock = Arc::new(MockTransport::new());
        let (exchange, mut gate) = phase_barrier();
        mock.push_exchange(held_exchange(exchange, Err(peer_disconnect())));
        let (client, worker, _) = Client::connect_for_abort_test(gate_config(), mock)
            .await
            .unwrap();
        let (waker, observed, resume) = gated_reply(true);
        let mut active = Box::pin(client.ping());
        assert!(
            active
                .as_mut()
                .poll(&mut Context::from_waker(&waker))
                .is_pending()
        );
        timeout(WATCHDOG, gate.wait_reached()).await.unwrap();
        gate.release();
        timeout(WATCHDOG, observed).await.unwrap().unwrap();
        let (bad, woke, release) = gated_reply(true);
        use std::sync::atomic::{AtomicUsize, Ordering};
        struct PanicDropWake(Arc<AtomicUsize>);
        impl Wake for PanicDropWake {
            fn wake(self: Arc<Self>) {
                self.0.fetch_or(1, Ordering::Release);
            }
        }
        impl Drop for PanicDropWake {
            fn drop(&mut self) {
                self.0.fetch_or(2, Ordering::Release);
                panic!("controlled shutdown waker destructor panic");
            }
        }
        let events = Arc::new(AtomicUsize::new(0));
        let bad_drop = Waker::from(Arc::new(PanicDropWake(events.clone())));
        let mut drop_waiter = Box::pin(client.shutdown());
        assert!(
            drop_waiter
                .as_mut()
                .poll(&mut Context::from_waker(&bad_drop))
                .is_pending()
        );
        drop(bad_drop);
        let (normal, notified, allow) = reply_gate();
        let mut other = Box::pin(client.shutdown());
        assert!(
            other
                .as_mut()
                .poll(&mut Context::from_waker(&normal))
                .is_pending()
        );
        allow.send(()).unwrap();
        let mut shutdown = Box::pin(client.shutdown());
        assert!(
            shutdown
                .as_mut()
                .poll(&mut Context::from_waker(&bad))
                .is_pending()
        );
        release.send(()).unwrap();
        resume.send(()).unwrap();
        timeout(WATCHDOG, woke).await.unwrap().unwrap();
        timeout(WATCHDOG, notified).await.unwrap().unwrap();
        assert!(
            timeout(WATCHDOG, worker)
                .await
                .unwrap()
                .unwrap_err()
                .is_panic()
        );
        assert_eq!(events.load(Ordering::Acquire), 3, "both wake and drop");
        for result in [
            shutdown.await,
            drop_waiter.await,
            other.await,
            client.shutdown().await,
        ] {
            assert_eq!(result.unwrap_err().kind(), &ErrorKind::WorkerLost);
        }
    });
}

#[test]
fn l61_worker_panic_during_error_publication_settles_both_epochs() {
    runtime().block_on(async {
        let mock = Arc::new(MockTransport::new());
        let (exchange, mut exchange_control) = phase_barrier();
        mock.push_exchange(held_exchange(exchange, Err(peer_disconnect())));
        let (client, worker, shared) = Client::connect_for_abort_test(gate_config(), mock.clone())
            .await
            .unwrap();
        let old_epoch = shared.accounting_snapshot().accepting_epoch;
        let (waker, observed, resume) = gated_reply(true);
        let mut active = Box::pin(client.ping());
        assert!(
            active
                .as_mut()
                .poll(&mut Context::from_waker(&waker))
                .is_pending()
        );
        timeout(WATCHDOG, exchange_control.wait_reached())
            .await
            .unwrap();
        let mut ctx = Context::from_waker(Waker::noop());
        let mut old = Box::pin(client.product_version());
        assert!(old.as_mut().poll(&mut ctx).is_pending());
        exchange_control.release();
        timeout(WATCHDOG, observed).await.unwrap().unwrap();
        assert_eq!(
            shared
                .state
                .lock()
                .unwrap()
                .active
                .as_ref()
                .unwrap()
                .slot
                .phase(),
            RequestPhase::Settled
        );
        assert_error(
            &active.await.unwrap_err(),
            ErrorKind::ServerClosed,
            ErrorStage::Read,
            DeliveryCertainty::MayHaveExecuted,
        );
        let mut fresh = Box::pin(client.volume());
        assert!(fresh.as_mut().poll(&mut ctx).is_pending());
        assert_eq!(
            queued_epochs(&shared),
            [
                (CommandId::Rc29, old_epoch, RequestPhase::Enqueued),
                (CommandId::Rc37, old_epoch + 1, RequestPhase::Enqueued)
            ],
        );
        resume.send(()).unwrap();
        assert!(
            timeout(WATCHDOG, worker)
                .await
                .unwrap()
                .unwrap_err()
                .is_panic()
        );
        let errors = [
            timeout(WATCHDOG, old).await.unwrap().unwrap_err(),
            timeout(WATCHDOG, fresh).await.unwrap().unwrap_err(),
        ];
        for error in errors {
            assert_error(
                &error,
                ErrorKind::WorkerLost,
                ErrorStage::Queue,
                DeliveryCertainty::NotSent,
            );
        }
        assert_eq!(shared.lifecycle_status(), LifecycleStatus::WorkerLost);
        assert!(client.capability_snapshot().is_none());
        let accounting = shared.accounting_snapshot();
        assert_eq!(
            (
                accounting.queued_len,
                accounting.queued_bytes,
                accounting.active_in_flight
            ),
            (0, 0, false)
        );
        let snapshot = mock.snapshot();
        assert_eq!(snapshot.live_or_retiring_sessions, 0);
        assert_eq!(snapshot.connect_calls, 1);
        assert_eq!(
            snapshot.sent_commands,
            [(CommandId::Rc41, b"IsAlive()".to_vec())]
        );
    });
}

#[test]
fn l62_complete_frame_error_preserves_epoch_at_publication() {
    runtime().block_on(async {
        let mock = Arc::new(MockTransport::new());
        let (exchange, mut exchange_control) = phase_barrier();
        mock.push_exchange(held_exchange(
            exchange,
            Err(TransportError::Protocol {
                error: ProtocolError::MalformedResponse {
                    command: "IsAlive",
                    kind: MalformedKind::UnexpectedStatusReply,
                },
                disposition: FrameDisposition::CompleteFrame,
                certainty: DeliveryCertainty::MayHaveExecuted,
            }),
        ));
        mock.push_exchange(ExchangeStep::Response(Ok(ParsedResponse::Volume(
            Volume::MAX,
        ))));
        let client = Client::connect_with_backend(gate_config(), mock.clone())
            .await
            .unwrap();
        let current = client.capability_snapshot().unwrap();
        let shared = client.shared_for_test();
        let old_epoch = shared.accounting_snapshot().accepting_epoch;
        let (waker, observed, resume) = reply_gate();
        let mut first = Box::pin(client.ping());
        assert!(
            first
                .as_mut()
                .poll(&mut Context::from_waker(&waker))
                .is_pending()
        );
        timeout(WATCHDOG, exchange_control.wait_reached())
            .await
            .unwrap();
        exchange_control.release();
        timeout(WATCHDOG, observed).await.unwrap().unwrap();
        assert_error(
            &first.await.unwrap_err(),
            ErrorKind::Protocol(ProtocolFailureKind::MalformedResponse),
            ErrorStage::Parse,
            DeliveryCertainty::MayHaveExecuted,
        );
        assert!(client.is_current_capability_snapshot(&current));
        let mut fresh = Box::pin(client.volume());
        assert!(
            fresh
                .as_mut()
                .poll(&mut Context::from_waker(Waker::noop()))
                .is_pending()
        );
        assert_eq!(
            queued_epochs(shared),
            [(CommandId::Rc37, old_epoch, RequestPhase::Enqueued)]
        );
        resume.send(()).unwrap();
        assert_eq!(
            timeout(WATCHDOG, fresh).await.unwrap().unwrap(),
            Volume::MAX
        );
        let snapshot = mock.snapshot();
        assert_eq!(snapshot.connect_calls, 1);
        assert_eq!(snapshot.retire_calls, 0);
        assert_eq!(
            snapshot.sent_commands,
            [
                (CommandId::Rc41, b"IsAlive()".to_vec()),
                (CommandId::Rc37, b"GetVolume()".to_vec()),
            ]
        );
        client.shutdown().await.unwrap();
    });
}
