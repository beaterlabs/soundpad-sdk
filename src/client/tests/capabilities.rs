#![forbid(unsafe_code)]

use std::{
    future::Future,
    path::Path,
    sync::Arc,
    task::{Context, Poll, Waker},
    time::Duration,
};

use tokio::{
    runtime::Builder,
    time::{Instant, timeout},
};

use crate::capabilities::{CapabilityObservations, EstablishedSessionId, SessionCapabilities};
use crate::client::{
    RequestDeadline,
    state::{QueuedEntry, RequestSlot},
};
use crate::error::{
    FrameDisposition, FramingFailureKind, MalformedKind, ProtocolError, TransportError,
    TransportStage,
};
use crate::protocol::{
    command::{COMMAND_DESCRIPTORS, Command, CommandId},
    response::ParsedResponse,
};
use crate::{
    CapabilityQuery, CapabilityQueryStatus, CapabilityRefreshError, Client, ClientConfig,
    CommandForm, CommandSupport, DeliveryCertainty, EndpointStatus, ErrorKind, ErrorStage,
    Evidence, ProductVersion, RemoteControlVersion, RemovalMode, SessionEdition,
    UnsupportedCapability, Volume,
};

use super::mock_transport::{ExchangeStep, MockTransport, RetireStep, phase_barrier};

fn rc(major: u16, minor: u16, patch: u16) -> RemoteControlVersion {
    RemoteControlVersion::new(major, minor, patch)
}

fn observations(
    version: Option<RemoteControlVersion>,
    edition: Option<SessionEdition>,
) -> CapabilityObservations {
    CapabilityObservations {
        rc: version,
        edition,
        product: None,
    }
}

fn evidence(
    version: Option<RemoteControlVersion>,
    edition: Option<SessionEdition>,
) -> Arc<crate::CapabilitySnapshot> {
    SessionCapabilities::new(EstablishedSessionId::new()).merge(observations(version, edition))
}

fn run(test: impl Future<Output = ()>) {
    Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(async {
            timeout(Duration::from_secs(5), test)
                .await
                .expect("capability regression watchdog");
        });
}

async fn start(mock: &Arc<MockTransport>) -> Client {
    Client::connect_with_backend(ClientConfig::default(), mock.clone())
        .await
        .unwrap()
}

fn bytes(mock: &MockTransport) -> Vec<String> {
    mock.snapshot()
        .sent_commands
        .into_iter()
        .map(|(_, bytes)| String::from_utf8(bytes).unwrap())
        .collect()
}

fn script_modern_trial(mock: &MockTransport, trial: bool) {
    mock.push_exchange(ExchangeStep::Response(Ok(
        ParsedResponse::RemoteControlVersion(rc(1, 1, 2)),
    )));
    mock.push_exchange(ExchangeStep::Response(Ok(ParsedResponse::ProductVersion(
        ProductVersion::new("4.0.35".into()),
    ))));
    mock.push_exchange(ExchangeStep::Response(Ok(ParsedResponse::Flag(trial))));
}

fn peer_closed() -> TransportError {
    TransportError::Unavailable {
        kind: crate::error::AvailabilityKind::ServerClosed,
        stage: TransportStage::Read,
        win32_code: None,
        certainty: DeliveryCertainty::MayHaveExecuted,
    }
}

fn invalid_rc_frame(disposition: FrameDisposition) -> TransportError {
    TransportError::Protocol {
        error: ProtocolError::MalformedResponse {
            command: "GetRemoteControlVersion",
            kind: MalformedKind::InvalidVersionFormat,
        },
        disposition,
        certainty: DeliveryCertainty::MayHaveExecuted,
    }
}

#[test]
fn descriptor_parity_all_58_forms() {
    for (index, descriptor) in COMMAND_DESCRIPTORS.iter().enumerate() {
        let form = CommandForm::from_id(descriptor.id);
        assert_eq!(form.id(), descriptor.id);
        assert_eq!(form.matrix_id(), format!("RC-{:02}", index + 1));
        let minimum = match index + 1 {
            1..=41 => rc(1, 0, 0),
            42..=54 => rc(1, 1, 0),
            55 => rc(1, 1, 1),
            _ => rc(1, 1, 2),
        };
        assert_eq!(form.minimum_remote_control_version(), minimum);
        assert_eq!(
            form.is_disallowed_in_trial(),
            [31, 32, 33, 46].contains(&(index + 1))
        );
    }
}

#[test]
fn rc_minimum_below_at_above() {
    for (form, below, exact, above) in [
        (CommandForm::Rc41, rc(0, 99, 99), rc(1, 0, 0), rc(1, 0, 1)),
        (CommandForm::Rc42, rc(1, 0, 99), rc(1, 1, 0), rc(1, 1, 1)),
        (CommandForm::Rc55, rc(1, 1, 0), rc(1, 1, 1), rc(1, 1, 2)),
        (CommandForm::Rc56, rc(1, 1, 1), rc(1, 1, 2), rc(1, 1, 3)),
    ] {
        assert_eq!(
            evidence(Some(below), None).evaluate(form),
            CommandSupport::Unsupported(UnsupportedCapability::RemoteControlTooOld {
                minimum: exact,
                reported: below
            })
        );
        for compatible in [exact, above] {
            assert_eq!(
                evidence(Some(compatible), None).evaluate(form),
                CommandSupport::SupportedByDocumentedMetadata
            );
        }
    }
}

#[test]
fn verified_utf8_audio_paths_preserve_trial_restrictions() {
    run(async {
        let mock = Arc::new(MockTransport::new());
        let config = ClientConfig::new().with_verified_utf8_audio_paths();
        let client = Client::connect_with_backend(config, mock.clone())
            .await
            .unwrap();
        script_modern_trial(&mock, true);
        client.refresh_capabilities().await.unwrap();
        let before = bytes(&mock);
        let path = Path::new(r"C:\private-path\M8-é.wav");
        for (form, error) in [
            (CommandForm::Rc31, client.add_sound(path).await.unwrap_err()),
            (
                CommandForm::Rc32,
                client
                    .insert_sound(path, crate::SoundIndex::try_new(1).unwrap())
                    .await
                    .unwrap_err(),
            ),
            (
                CommandForm::Rc46,
                client
                    .insert_sound_in_category(
                        path,
                        crate::CategoryIndex::try_new(6).unwrap(),
                        crate::CategoryPosition::try_new(1).unwrap(),
                    )
                    .await
                    .unwrap_err(),
            ),
        ] {
            assert_eq!(
                *error.kind(),
                ErrorKind::UnsupportedCapability {
                    form,
                    reason: UnsupportedCapability::TrialRestriction
                }
            );
            assert_eq!(error.stage(), ErrorStage::CapabilityCheck);
            assert!(error.is_definitely_not_sent());
        }
        assert_eq!(bytes(&mock), before);
        client.shutdown().await.unwrap();
    });
}

#[test]
fn all_trial_restrictions_and_query_exemptions() {
    run(async {
        let mock = Arc::new(MockTransport::new());
        let client = start(&mock).await;
        script_modern_trial(&mock, true);
        client.refresh_capabilities().await.unwrap();
        let path = Path::new(r"C:\private-path\sound.wav");
        let errors = [
            (CommandForm::Rc31, client.add_sound(path).await.unwrap_err()),
            (
                CommandForm::Rc32,
                client
                    .insert_sound(path, crate::SoundIndex::try_new(1).unwrap())
                    .await
                    .unwrap_err(),
            ),
            (
                CommandForm::Rc33,
                client
                    .remove_selected_entries(RemovalMode::ListOnly)
                    .await
                    .unwrap_err(),
            ),
            (
                CommandForm::Rc33,
                client
                    .remove_selected_entries(RemovalMode::ListAndDiskWithConfirmation)
                    .await
                    .unwrap_err(),
            ),
            (
                CommandForm::Rc46,
                client
                    .insert_sound_in_category(
                        path,
                        crate::CategoryIndex::try_new(0).unwrap(),
                        crate::CategoryPosition::try_new(1).unwrap(),
                    )
                    .await
                    .unwrap_err(),
            ),
        ];
        for (form, error) in errors {
            assert_eq!(
                *error.kind(),
                ErrorKind::UnsupportedCapability {
                    form,
                    reason: UnsupportedCapability::TrialRestriction
                }
            );
            assert_eq!(error.stage(), ErrorStage::CapabilityCheck);
            assert!(error.is_definitely_not_sent());
            assert_eq!(error.command(), Some(form.id().descriptor().wire_name));
            assert!(error.win32_code().is_none() && error.application_code().is_none());
        }
        mock.push_exchange(ExchangeStep::Response(Ok(ParsedResponse::Volume(
            Volume::MAX,
        ))));
        client.volume().await.unwrap();
        assert_eq!(
            bytes(&mock),
            [
                "GetRemoteControlVersion()",
                "GetVersion()",
                "IsTrial()",
                "GetVolume()"
            ]
        );
        client.shutdown().await.unwrap();

        let mock = Arc::new(MockTransport::new());
        let client = start(&mock).await;
        mock.push_exchange(ExchangeStep::Response(Ok(
            ParsedResponse::RemoteControlVersion(rc(0, 0, 1)),
        )));
        let result = client.refresh_capabilities().await.unwrap();
        for form in [CommandForm::Rc29, CommandForm::Rc30, CommandForm::Rc58] {
            assert!(matches!(
                result.snapshot().evaluate(form),
                CommandSupport::Unsupported(_)
            ));
        }
        client.product_version().await.unwrap();
        client.remote_control_version().await.unwrap();
        client.is_trial().await.unwrap();
        assert_eq!(
            bytes(&mock),
            [
                "GetRemoteControlVersion()",
                "GetVersion()",
                "GetVersion()",
                "GetRemoteControlVersion()",
                "IsTrial()"
            ]
        );
        assert!(client.is_current_capability_snapshot(result.snapshot()));
        client.shutdown().await.unwrap();
    });
}

#[test]
fn unknown_conflicting_and_cross_field_evidence() {
    let compatible = rc(1, 1, 2);
    let old = rc(1, 1, 0);
    let form = CommandForm::Rc31;
    assert_eq!(
        evidence(None, Some(SessionEdition::Trial)).evaluate(form),
        CommandSupport::Unknown
    );
    assert_eq!(
        evidence(Some(old), None).evaluate(form),
        CommandSupport::Unknown
    );
    assert_eq!(
        evidence(Some(compatible), Some(SessionEdition::NonTrial)).evaluate(form),
        CommandSupport::SupportedByDocumentedMetadata
    );
    assert_eq!(
        evidence(Some(old), Some(SessionEdition::Trial)).evaluate(form),
        CommandSupport::Conflicting
    );

    // These batches represent distinct completed refreshes, including a partial
    // attempt and an identical repeat. Exhaust all completion permutations.
    let facts = [
        (Some(old), None),
        (Some(compatible), Some(SessionEdition::Trial)),
        (None, None),
        (Some(compatible), Some(SessionEdition::Trial)),
    ];
    for i in 0..4 {
        for j in (0..4).filter(|&j| j != i) {
            for k in (0..4).filter(|&k| k != i && k != j) {
                let l = 6 - i - j - k;
                let mut session = SessionCapabilities::new(EstablishedSessionId::new());
                for index in [i, j, k, l] {
                    let (version, edition) = facts[index];
                    session.merge(observations(version, edition));
                }
                assert_eq!(
                    session.snapshot.remote_control_version(),
                    Evidence::Conflicting
                );
                assert_eq!(session.snapshot.edition(), Evidence::Conflicting);
                assert_eq!(session.snapshot.evaluate(form), CommandSupport::Conflicting);
            }
        }
    }
}

#[test]
fn support_denial_error_redaction() {
    let raw = " 4.0.35-private-server-marker ";
    let ParsedResponse::ProductVersion(version) = crate::protocol::response::parse_response(
        CommandId::Rc29,
        raw.as_bytes(),
        &Default::default(),
    )
    .unwrap() else {
        panic!("unexpected version response")
    };
    assert_eq!(version.as_str(), raw);
    assert_eq!(version.to_string(), raw);
    assert!(!format!("{version:?} {:?}", Ok::<_, crate::Error>(&version)).contains("private-"));
    run(async {
        let mock = Arc::new(MockTransport::new());
        let client = start(&mock).await;
        mock.push_exchange(ExchangeStep::Response(Ok(
            ParsedResponse::RemoteControlVersion(rc(1, 1, 2)),
        )));
        mock.push_exchange(ExchangeStep::Response(Ok(ParsedResponse::ProductVersion(
            ProductVersion::new("4.0.35-private-server-marker".into()),
        ))));
        mock.push_exchange(ExchangeStep::Response(Ok(ParsedResponse::Flag(true))));
        let report = client.refresh_capabilities().await.unwrap();
        let error = client
            .add_sound(Path::new(r"C:\private-path-marker\fixture.wav"))
            .await
            .unwrap_err();
        assert!(!format!("{report:?} {error:?} {error}").contains("private-"));
        assert!(std::error::Error::source(&error).is_none());
        assert!(std::error::Error::source(&CapabilityRefreshError::Query(error)).is_none());
        client.shutdown().await.unwrap();
    });
}

#[test]
fn initial_and_lazy_identity() {
    run(async {
        let mock = Arc::new(MockTransport::new());
        let client = start(&mock).await;
        let first = client.capability_snapshot().unwrap();
        assert_eq!(client.endpoint_status(), EndpointStatus::Opened);
        assert!(bytes(&mock).is_empty());
        client.ping().await.unwrap();
        assert_eq!(client.endpoint_status(), EndpointStatus::Reachable);
        mock.push_exchange(ExchangeStep::Response(Err(peer_closed())));
        assert_eq!(
            *client.volume().await.unwrap_err().kind(),
            ErrorKind::ServerClosed
        );
        assert!(client.capability_snapshot().is_none());
        assert_eq!(client.endpoint_status(), EndpointStatus::Unavailable);
        assert!(matches!(
            client.refresh_capabilities().await,
            Err(CapabilityRefreshError::NoEstablishedSession)
        ));
        assert_eq!(mock.snapshot().connect_calls, 1);
        mock.push_exchange(ExchangeStep::Response(Ok(ParsedResponse::Volume(
            Volume::MAX,
        ))));
        client.volume().await.unwrap();
        assert!(!client.is_current_capability_snapshot(&first));
        assert_eq!(
            client
                .capability_snapshot()
                .unwrap()
                .remote_control_version(),
            Evidence::Unknown
        );
        assert_eq!(mock.snapshot().connect_calls, 2);
        client.shutdown().await.unwrap();
    });
}

#[test]
fn refresh_success_partial_and_skip() {
    run(async {
        let mock = Arc::new(MockTransport::new());
        let client = start(&mock).await;
        mock.push_exchange(ExchangeStep::Response(Ok(
            ParsedResponse::RemoteControlVersion(rc(1, 1, 1)),
        )));
        let result = client.refresh_capabilities().await.unwrap();
        assert_eq!(
            result.query_status(CapabilityQuery::Trial),
            &CapabilityQueryStatus::SkippedOlderRemoteControl
        );
        assert_eq!(result.snapshot().edition(), Evidence::Unknown);
        assert_eq!(bytes(&mock), ["GetRemoteControlVersion()", "GetVersion()"]);
        assert!(
            client
                .play_random_sound(crate::OutputLines::SPEAKERS)
                .await
                .unwrap_err()
                .is_definitely_not_sent()
        );
        client.shutdown().await.unwrap();
    });
}

#[test]
fn refresh_unknown_rc_attempts_trial() {
    run(async {
        let mock = Arc::new(MockTransport::new());
        let client = start(&mock).await;
        mock.push_exchange(ExchangeStep::Response(Err(invalid_rc_frame(
            FrameDisposition::CompleteFrame,
        ))));
        mock.push_exchange(ExchangeStep::AutoOk);
        mock.push_exchange(ExchangeStep::Response(Ok(ParsedResponse::Flag(false))));
        let result = client.refresh_capabilities().await.unwrap();
        assert!(
            matches!(result.query_status(CapabilityQuery::RemoteControlVersion), CapabilityQueryStatus::Failed(error) if error.may_have_executed())
        );
        assert_eq!(
            result.snapshot().remote_control_version(),
            Evidence::Unknown
        );
        assert_eq!(
            result.snapshot().edition(),
            Evidence::Observed(SessionEdition::NonTrial)
        );
        mock.push_exchange(ExchangeStep::Response(Ok(ParsedResponse::Volume(
            Volume::MAX,
        ))));
        client.volume().await.unwrap();
        assert_eq!(
            bytes(&mock),
            [
                "GetRemoteControlVersion()",
                "GetVersion()",
                "IsTrial()",
                "GetVolume()"
            ]
        );
        client.shutdown().await.unwrap();
    });
}

fn poll_pending(future: std::pin::Pin<&mut impl Future>) {
    assert!(matches!(
        future.poll(&mut Context::from_waker(Waker::noop())),
        Poll::Pending
    ));
}

#[test]
fn m7_recovery_overlapping_refreshes_never_follow_replacement() {
    run(async {
        let mock = Arc::new(MockTransport::new());
        let client = start(&mock).await;
        script_modern_trial(&mock, false);
        let historic = client.refresh_capabilities().await.unwrap();
        mock.push_exchange(ExchangeStep::AutoOk);
        mock.push_exchange(ExchangeStep::AutoOk);
        mock.push_exchange(ExchangeStep::Response(Err(peer_closed())));
        let mut first = Box::pin(client.refresh_capabilities());
        let mut second = Box::pin(client.refresh_capabilities());
        poll_pending(first.as_mut());
        poll_pending(second.as_mut());
        let loss = client
            .search("synthetic-m7-lost-mutation")
            .await
            .unwrap_err();
        assert_eq!(*loss.kind(), ErrorKind::ServerClosed);
        assert_eq!(
            loss.delivery_certainty(),
            DeliveryCertainty::MayHaveExecuted
        );
        assert!(client.capability_snapshot().is_none());
        assert!(!client.is_current_capability_snapshot(historic.snapshot()));
        assert!(matches!(
            first.await,
            Err(CapabilityRefreshError::SessionChanged)
        ));
        assert!(matches!(
            second.await,
            Err(CapabilityRefreshError::SessionChanged)
        ));
        assert_eq!(mock.snapshot().connect_calls, 1);
        client.ping().await.unwrap();
        assert_eq!(mock.snapshot().connect_calls, 2);
        assert_eq!(
            client.capability_snapshot().unwrap().edition(),
            Evidence::Unknown
        );
        assert_eq!(
            bytes(&mock),
            [
                "GetRemoteControlVersion()",
                "GetVersion()",
                "IsTrial()",
                "GetRemoteControlVersion()",
                "GetRemoteControlVersion()",
                "DoSearch(\"synthetic-m7-lost-mutation\")",
                "IsAlive()",
            ]
        );
        client.shutdown().await.unwrap();
    });
}

#[test]
fn concurrent_refresh_out_of_order_merge() {
    run(async {
        for i in 0..4 {
            for j in (0..4).filter(|&j| j != i) {
                for k in (0..4).filter(|&k| k != i && k != j) {
                    let mock = Arc::new(MockTransport::new());
                    let client = start(&mock).await;
                    for response in [
                        Ok(ParsedResponse::RemoteControlVersion(rc(1, 1, 0))),
                        Ok(ParsedResponse::RemoteControlVersion(rc(1, 1, 2))),
                        Ok(ParsedResponse::RemoteControlVersion(rc(1, 1, 2))),
                        Err(invalid_rc_frame(FrameDisposition::CompleteFrame)),
                    ] {
                        mock.push_exchange(ExchangeStep::Response(response));
                    }
                    // All RC queries enter FIFO before advancing any refresh to
                    // the next step. Drive completion in every permutation.
                    let mut attempts = std::array::from_fn::<_, 4, _>(|_| {
                        let mut pending = Box::pin(client.refresh_capabilities());
                        poll_pending(pending.as_mut());
                        Some(pending)
                    });
                    for index in [i, j, k, 6 - i - j - k] {
                        let report = attempts[index].take().unwrap().await.unwrap();
                        if index == 3 {
                            assert!(matches!(
                                report.query_status(CapabilityQuery::RemoteControlVersion),
                                CapabilityQueryStatus::Failed(_)
                            ));
                        }
                    }
                    let final_snapshot = client.capability_snapshot().unwrap();
                    assert_eq!(
                        final_snapshot.remote_control_version(),
                        Evidence::Conflicting
                    );
                    assert_eq!(final_snapshot.edition(), Evidence::Conflicting);
                    let writes = bytes(&mock);
                    assert_eq!(&writes[..4], ["GetRemoteControlVersion()"; 4]);
                    assert_eq!(
                        writes
                            .iter()
                            .filter(|command| command.as_str() == "IsTrial()")
                            .count(),
                        3
                    );
                    client.shutdown().await.unwrap();
                }
            }
        }
    });
}

struct NotifyCommit(std::sync::Mutex<Option<tokio::sync::oneshot::Sender<()>>>);

impl std::task::Wake for NotifyCommit {
    fn wake(self: Arc<Self>) {
        if let Some(sender) = self.0.lock().unwrap().take() {
            let _ = sender.send(());
        }
    }
}

async fn wait_for_step_reply<F: Future>(mut pending: std::pin::Pin<&mut F>) {
    let (tx, rx) = tokio::sync::oneshot::channel();
    let waker = Waker::from(Arc::new(NotifyCommit(std::sync::Mutex::new(Some(tx)))));
    assert!(
        pending
            .as_mut()
            .poll(&mut Context::from_waker(&waker))
            .is_pending()
    );
    rx.await.unwrap();
}

#[test]
fn refresh_interleaves_and_respects_queue_capacity() {
    run(async {
        let mock = Arc::new(MockTransport::new());
        let config = ClientConfig::default().with_max_queued_requests(1).unwrap();
        let client = Client::connect_with_backend(config, mock.clone())
            .await
            .unwrap();
        let (barrier, mut held) = phase_barrier();
        mock.push_exchange(ExchangeStep::Hold {
            barrier,
            outcome: Ok(ParsedResponse::RemoteControlVersion(rc(1, 1, 2))),
            respect_deadline: true,
            respect_cancel: true,
            late_ok_past_deadline: false,
        });
        let mut refresh = Box::pin(client.refresh_capabilities());
        poll_pending(refresh.as_mut());
        held.wait_reached().await;
        mock.push_exchange(ExchangeStep::Response(Ok(ParsedResponse::Volume(
            Volume::MAX,
        ))));
        let mut volume = Box::pin(client.volume());
        poll_pending(volume.as_mut());
        assert_eq!(
            *client.ping().await.unwrap_err().kind(),
            ErrorKind::QueueFull
        );
        held.release();
        volume.await.unwrap();
        refresh.await.unwrap();
        assert_eq!(
            bytes(&mock),
            [
                "GetRemoteControlVersion()",
                "GetVolume()",
                "GetVersion()",
                "IsTrial()"
            ]
        );
        client.shutdown().await.unwrap();
    });
}

#[test]
fn refresh_deadline_and_future_drop() {
    Builder::new_current_thread()
        .enable_all()
        .start_paused(true)
        .build()
        .unwrap()
        .block_on(async {
            let mock = Arc::new(MockTransport::new());
            let client = start(&mock).await;
            let original = client.capability_snapshot().unwrap();
            let mut refresh = Box::pin(client.refresh_capabilities());
            wait_for_step_reply(refresh.as_mut()).await;
            tokio::time::advance(ClientConfig::default().request_timeout()).await;
            assert!(matches!(
                refresh.await,
                Err(CapabilityRefreshError::DeadlineElapsed)
            ));
            assert!(client.is_current_capability_snapshot(&original));
            assert_eq!(bytes(&mock), ["GetRemoteControlVersion()"]);
            let mut refresh = Box::pin(client.refresh_capabilities());
            poll_pending(refresh.as_mut());
            drop(refresh);
            client.ping().await.unwrap();
            assert!(client.is_current_capability_snapshot(&original));
            assert_eq!(bytes(&mock), ["GetRemoteControlVersion()", "IsAlive()"]);
            client.shutdown().await.unwrap();
        });
}

#[test]
fn refresh_invalidation_between_steps_and_before_publication() {
    run(async {
        let mock = Arc::new(MockTransport::new());
        let client = start(&mock).await;
        let mut unsettled = Box::pin(client.refresh_capabilities());
        mock.push_exchange(ExchangeStep::AutoOk);
        mock.push_exchange(ExchangeStep::Response(Err(peer_closed())));
        wait_for_step_reply(unsettled.as_mut()).await;
        assert!(client.volume().await.is_err());
        assert!(matches!(
            unsettled.await,
            Err(CapabilityRefreshError::SessionChanged)
        ));
        assert_eq!(mock.snapshot().connect_calls, 1);
        mock.push_exchange(ExchangeStep::Response(Ok(ParsedResponse::Volume(
            Volume::MAX,
        ))));
        client.volume().await.unwrap();
        mock.push_exchange(ExchangeStep::AutoOk);
        mock.push_exchange(ExchangeStep::Response(Err(peer_closed())));
        assert!(
            matches!(client.refresh_capabilities().await, Err(CapabilityRefreshError::Query(error))
            if error.may_have_executed() && error.command() == Some("GetVersion"))
        );
        assert!(client.capability_snapshot().is_none());
        assert_eq!(
            bytes(&mock),
            [
                "GetRemoteControlVersion()",
                "GetVolume()",
                "GetVolume()",
                "GetRemoteControlVersion()",
                "GetVersion()"
            ]
        );
        mock.push_exchange(ExchangeStep::Response(Ok(ParsedResponse::Volume(
            Volume::MAX,
        ))));
        client.volume().await.unwrap();
        script_modern_trial(&mock, true);
        mock.push_exchange(ExchangeStep::Response(Err(peer_closed())));
        let mut unpublished = Box::pin(client.refresh_capabilities());
        for _ in 0..3 {
            wait_for_step_reply(unpublished.as_mut()).await;
        }
        assert!(client.set_volume(Volume::MIN).await.is_err());
        assert!(matches!(
            unpublished.await,
            Err(CapabilityRefreshError::SessionChanged)
        ));
        assert!(client.capability_snapshot().is_none());
        assert_eq!(mock.snapshot().connect_calls, 3);
        assert_eq!(
            &bytes(&mock)[5..],
            [
                "GetVolume()",
                "GetRemoteControlVersion()",
                "GetVersion()",
                "IsTrial()",
                "SetVolume(0)"
            ]
        );
        client.shutdown().await.unwrap();
    });
}

#[test]
fn stale_pinned_disconnected_dispatch_never_connects() {
    run(async {
        let mock = Arc::new(MockTransport::new());
        let client = start(&mock).await;
        let shared = client.shared_for_test();
        let pin = shared
            .state
            .lock()
            .unwrap()
            .established
            .as_ref()
            .unwrap()
            .id
            .clone();
        let (retire, mut held) = phase_barrier();
        mock.push_retire(RetireStep::Hold {
            barrier: retire,
            result: Ok(()),
        });
        mock.push_exchange(ExchangeStep::Response(Err(peer_closed())));
        assert!(client.volume().await.is_err());
        held.wait_reached().await;
        // Ordinary public admission rejects this pin before allocating a slot.
        assert_eq!(
            *client
                .exchange_command(
                    Command::GetVersion,
                    RequestDeadline::Absolute(Instant::now() + Duration::from_secs(2)),
                    Some(&pin)
                )
                .await
                .err()
                .expect("stale reservation must fail")
                .kind(),
            ErrorKind::ServerClosed
        );
        // Exercise the disconnected worker's independent guard even if an old
        // pin enters the fresh queue via a fault in admission or bookkeeping.
        let (tx, rx) = tokio::sync::oneshot::channel();
        let slot = RequestSlot::new_with_target("GetVersion", tx, Some(pin));
        assert!(slot.mark_enqueued());
        {
            let mut state = shared.state.lock().unwrap();
            let gen_epoch = state.accepting_epoch;
            state.queued.push_back(QueuedEntry {
                slot,
                gen_epoch,
                command_id: CommandId::Rc29,
                deadline: Instant::now() + Duration::from_secs(2),
                request_bytes: b"GetVersion()".to_vec(),
            });
        }
        held.release();
        assert_eq!(
            *rx.await.unwrap().unwrap_err().kind(),
            ErrorKind::ServerClosed
        );
        assert_eq!(mock.snapshot().connect_calls, 1);
        assert_eq!(bytes(&mock), ["GetVolume()"]);
        mock.push_exchange(ExchangeStep::Response(Ok(ParsedResponse::Volume(
            Volume::MAX,
        ))));
        client.volume().await.unwrap();
        assert_eq!(mock.snapshot().connect_calls, 2);
        client.shutdown().await.unwrap();
    });
}

#[test]
fn stale_and_cross_client_snapshot() {
    run(async {
        let mock = Arc::new(MockTransport::new());
        let client = start(&mock).await;
        let another = start(&Arc::new(MockTransport::new())).await;
        let initial = client.capability_snapshot().unwrap();
        assert!(!another.is_current_capability_snapshot(&initial));
        script_modern_trial(&mock, false);
        let updated = client.refresh_capabilities().await.unwrap();
        assert!(!client.is_current_capability_snapshot(&initial));
        assert!(client.is_current_capability_snapshot(updated.snapshot()));
        client.shutdown().await.unwrap();
        another.shutdown().await.unwrap();
    });
}

#[test]
fn ready_denial_and_replacement_unknown_dispatch() {
    run(async {
        let mock = Arc::new(MockTransport::new());
        let client = start(&mock).await;
        script_modern_trial(&mock, true);
        client.refresh_capabilities().await.unwrap();
        assert!(matches!(
            client
                .remove_selected_entries(RemovalMode::ListOnly)
                .await
                .unwrap_err()
                .kind(),
            ErrorKind::UnsupportedCapability { .. }
        ));
        mock.push_exchange(ExchangeStep::Response(Err(peer_closed())));
        assert!(
            client
                .set_volume(Volume::try_new(37).unwrap())
                .await
                .unwrap_err()
                .may_have_executed()
        );
        client
            .remove_selected_entries(RemovalMode::ListOnly)
            .await
            .unwrap();
        assert_eq!(
            bytes(&mock),
            [
                "GetRemoteControlVersion()",
                "GetVersion()",
                "IsTrial()",
                "SetVolume(37)",
                "DoRemoveSelectedEntries(false)"
            ]
        );
        client.shutdown().await.unwrap();
    });
}

#[test]
fn complete_frame_preserves_snapshot() {
    run(async {
        let mock = Arc::new(MockTransport::new());
        let client = start(&mock).await;
        script_modern_trial(&mock, true);
        let report = client.refresh_capabilities().await.unwrap();
        mock.push_exchange(ExchangeStep::Response(Err(invalid_rc_frame(
            FrameDisposition::CompleteFrame,
        ))));
        assert!(client.remote_control_version().await.is_err());
        assert!(client.is_current_capability_snapshot(report.snapshot()));
        mock.push_exchange(ExchangeStep::Response(Err(invalid_rc_frame(
            FrameDisposition::InvalidateConnection,
        ))));
        assert!(
            matches!(client.refresh_capabilities().await, Err(CapabilityRefreshError::Query(error))
            if error.command() == Some("GetRemoteControlVersion"))
        );
        assert!(client.capability_snapshot().is_none());
        assert_eq!(mock.snapshot().connect_calls, 1);
        client.shutdown().await.unwrap();
    });
}

#[test]
fn shutdown_poison_abort_panic_and_runtime_drop() {
    run(async {
        let mock = Arc::new(MockTransport::new());
        let (client, worker, _) =
            Client::connect_for_abort_test(ClientConfig::default(), mock.clone())
                .await
                .unwrap();
        script_modern_trial(&mock, true);
        client.refresh_capabilities().await.unwrap();
        worker.abort();
        assert!(worker.await.unwrap_err().is_cancelled());
        assert!(client.capability_snapshot().is_none());
        assert!(
            matches!(client.refresh_capabilities().await, Err(CapabilityRefreshError::Lifecycle(error)) if *error.kind() == ErrorKind::WorkerLost)
        );

        let mock = Arc::new(MockTransport::new());
        let client = start(&mock).await;
        script_modern_trial(&mock, false);
        client.refresh_capabilities().await.unwrap();
        mock.push_exchange(ExchangeStep::Response(Err(TransportError::Framing {
            stage: TransportStage::Read,
            kind: FramingFailureKind::CoordinatorPoisoned,
            win32_code: None,
            certainty: DeliveryCertainty::NotSent,
        })));
        assert!(client.volume().await.is_err());
        assert!(client.capability_snapshot().is_none());
        assert!(
            matches!(client.refresh_capabilities().await, Err(CapabilityRefreshError::Lifecycle(error)) if *error.kind() == ErrorKind::CoordinatorPoisoned)
        );
    });
    let runtime = Builder::new_current_thread().enable_all().build().unwrap();
    let client = runtime.block_on(async { start(&Arc::new(MockTransport::new())).await });
    assert!(client.capability_snapshot().is_some());
    drop(runtime);
    assert!(client.capability_snapshot().is_none());
}

#[test]
fn no_implicit_queries_or_replay() {
    run(async {
        let mock = Arc::new(MockTransport::new());
        let client = start(&mock).await;
        client.product_version().await.unwrap();
        client.remote_control_version().await.unwrap();
        client.is_trial().await.unwrap();
        assert_eq!(
            client
                .capability_snapshot()
                .unwrap()
                .remote_control_version(),
            Evidence::Unknown
        );
        mock.push_exchange(ExchangeStep::Response(Err(peer_closed())));
        assert!(
            client
                .set_volume(Volume::try_new(37).unwrap())
                .await
                .is_err()
        );
        mock.push_exchange(ExchangeStep::Response(Ok(ParsedResponse::Volume(
            Volume::MAX,
        ))));
        client.volume().await.unwrap();
        assert_eq!(
            bytes(&mock),
            [
                "GetVersion()",
                "GetRemoteControlVersion()",
                "IsTrial()",
                "SetVolume(37)",
                "GetVolume()"
            ]
        );
        client.shutdown().await.unwrap();
        assert!(client.capability_snapshot().is_none());
    });
}

#[test]
fn handoff_deadline_cancellation_shutdown_and_poison_precede_denial() {
    use crate::client::state::ClientShared;

    for (cancelled, expired, poisoned, closing, expected) in [
        (false, true, true, false, Some(ErrorKind::Timeout)),
        (
            false,
            false,
            true,
            false,
            Some(ErrorKind::CoordinatorPoisoned),
        ),
        (false, false, false, true, Some(ErrorKind::ClientClosed)),
        (true, false, false, false, None),
    ] {
        let shared = ClientShared::new(ClientConfig::default());
        let selected = shared.establish_session().unwrap();
        shared
            .state
            .lock()
            .unwrap()
            .established
            .as_mut()
            .unwrap()
            .merge(observations(Some(rc(1, 1, 2)), Some(SessionEdition::Trial)));
        let reservation = shared
            .try_reserve(b"DoRemoveSelectedEntries(false)".len())
            .unwrap();
        let (tx, mut rx) = tokio::sync::oneshot::channel();
        let slot = RequestSlot::new("DoRemoveSelectedEntries", tx);
        let deadline = if expired {
            Instant::now()
        } else {
            Instant::now() + Duration::from_secs(5)
        };
        shared
            .enqueue_reserved(
                reservation,
                CommandId::Rc33,
                b"DoRemoveSelectedEntries(false)".to_vec(),
                deadline,
                slot.clone(),
            )
            .unwrap();
        let claimed = shared.pop_dispatchable().unwrap();
        if cancelled {
            slot.on_caller_drop();
        }
        if poisoned {
            shared.mark_poisoned();
        }
        if closing {
            shared.initiate_shutdown(ErrorKind::ClientClosed);
        }
        assert!(!shared.may_dispatch(&claimed, Some(&selected), ErrorStage::Queue));
        if let Some(kind) = expected {
            let error = rx.try_recv().unwrap().unwrap_err();
            assert_eq!(*error.kind(), kind);
            assert_eq!(error.stage(), ErrorStage::Queue);
            assert_eq!(error.delivery_certainty(), DeliveryCertainty::NotSent);
        } else {
            assert!(matches!(
                rx.try_recv(),
                Err(tokio::sync::oneshot::error::TryRecvError::Closed)
            ));
        }
        let accounting = shared.accounting_snapshot();
        assert!(!accounting.active_in_flight);
        assert_eq!((accounting.reserved_slots, accounting.queued_len), (0, 0));
    }
}

#[test]
fn endpoint_observations_map_failed_connects_without_claiming_process_state() {
    use crate::error::AvailabilityKind;
    run(async {
        for (kind, status) in [
            (AvailabilityKind::Absent, EndpointStatus::Missing),
            (AvailabilityKind::Busy, EndpointStatus::Busy),
            (AvailabilityKind::AccessDenied, EndpointStatus::Denied),
            (
                AvailabilityKind::UnsupportedPipeMode,
                EndpointStatus::Unavailable,
            ),
        ] {
            let mock = Arc::new(MockTransport::new());
            let client = start(&mock).await;
            assert_eq!(client.endpoint_status(), EndpointStatus::Opened);
            mock.push_exchange(ExchangeStep::Response(Err(peer_closed())));
            client.ping().await.unwrap_err();
            mock.push_connect(super::mock_transport::ConnectStep::Err(
                TransportError::Unavailable {
                    kind,
                    stage: TransportStage::Connect,
                    win32_code: None,
                    certainty: DeliveryCertainty::NotSent,
                },
            ));
            let error = client.ping().await.unwrap_err();
            assert_eq!(error.endpoint_status(), Some(status));
            assert_eq!(client.endpoint_status(), status);
            assert!(client.capability_snapshot().is_none());
            client.shutdown().await.unwrap();
            assert_eq!(client.endpoint_status(), EndpointStatus::Unverified);
        }
    });
}
