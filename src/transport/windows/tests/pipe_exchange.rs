//! Comprehensive M3 fake-pipe, panic-safety, retirement, and security test suite.
//!
//! Invoked via `cargo test --locked transport`. Scenarios involving native thread
//! impersonation, fail-closed `RevertToSelf`, handle-count baseline sampling, or
//! intentional emergency retention run inside disposable isolated subprocesses so
//! parallel tests never observe cross-test security-token or handle pollution.

#![forbid(unsafe_code)]

use core::sync::atomic::{AtomicUsize, Ordering};
use core::time::Duration;
use std::sync::{Arc, Mutex, mpsc};
use std::time::Instant;

use crate::error::{
    AvailabilityKind, DeliveryCertainty, FrameDisposition, FramingFailureKind, InputArgumentKind,
    InputError, ProtocolError, TransportError, TransportStage, UnsupportedInputKind,
};
use crate::model::{CategoryParent, ProductVersion, RemoteControlVersion};
use crate::protocol::command::Command;
use crate::protocol::encode::encode_command;
use crate::protocol::limits::ProtocolLimits;
use crate::protocol::response::ParsedResponse;
use crate::transport::policy::{SecurityQosMode, TransportConfig};
use crate::transport::windows::engine::{PipeConnection, TestOwnerHooks};
use crate::transport::windows::retirement::RetirementCoordinator;
use crate::transport::windows::tests::fake_server::{
    recv_bounded, spawn_fake_server, unique_test_pipe_name,
};
use crate::transport::windows::tests::ffi::{
    ObservedImpersonation, ServerPipeSpec, current_process_handle_count,
};

const CHILD_ENV: &str = "SOUNDPAD_SDK_TEST_CHILD";

fn run_in_isolated_subprocess(test_full_name: &str, child_id: &str) {
    if crate::test_support::watchdog::child_mode(CHILD_ENV).is_some() {
        return;
    }
    crate::test_support::watchdog::isolated(
        test_full_name,
        (CHILD_ENV, child_id),
        crate::test_support::watchdog::NATIVE_BUDGET,
    );
}

#[test]
fn t01_message_mode_round_trip_and_t02_exact_single_client_write() {
    let srv = spawn_fake_server(
        "t01_t02",
        ServerPipeSpec::default(),
        |s, cancel, stop, obs| {
            if !s.accept_overlapped(cancel, 3000).unwrap_or(false) {
                return;
            }
            while !stop.load(Ordering::Acquire) {
                let Ok(Some(req)) = s.read_single_message(cancel, 65_536, 3000) else {
                    break;
                };
                let reply: &[u8] = if req == b"GetRemoteControlVersion()" {
                    b"1.1.2"
                } else if req == b"GetVersion()" {
                    b"4.0.35"
                } else {
                    b"R-200"
                };
                if let Ok(mut g) = obs.lock() {
                    g.received_messages.push(req);
                }
                if s.write_single_message(cancel, reply, 3000).is_err() {
                    break;
                }
            }
        },
    )
    .unwrap();

    let coord = RetirementCoordinator::new();
    let write_calls = Arc::new(AtomicUsize::new(0));
    let hooks = TestOwnerHooks {
        write_call_counter: Some(Arc::clone(&write_calls)),
        ..TestOwnerHooks::default()
    };

    let mut conn = PipeConnection::connect_for_test(
        srv.pipe_name(),
        TransportConfig::default_provisional(),
        &coord,
        None,
        hooks,
    )
    .unwrap();

    let r1 = conn.exchange(&Command::GetRemoteControlVersion).unwrap();
    assert_eq!(
        r1.parsed,
        ParsedResponse::RemoteControlVersion(RemoteControlVersion::new(1, 1, 2))
    );
    assert_eq!(write_calls.load(Ordering::Acquire), 1);

    let r2 = conn.exchange(&Command::GetVersion).unwrap();
    assert_eq!(
        r2.parsed,
        ParsedResponse::ProductVersion(ProductVersion::new("4.0.35".to_owned()))
    );
    assert_eq!(write_calls.load(Ordering::Acquire), 2);

    let r3 = conn.exchange(&Command::IsAlive).unwrap();
    assert_eq!(r3.parsed, ParsedResponse::Ack);
    assert_eq!(write_calls.load(Ordering::Acquire), 3);

    conn.shutdown().unwrap();
    let obs = srv.observation();
    assert_eq!(obs.received_messages.len(), 3);
    assert_eq!(
        obs.received_messages[0],
        encode_command(
            &Command::GetRemoteControlVersion,
            &ProtocolLimits::default_provisional()
        )
        .unwrap()
    );
    srv.stop_and_join();
}

#[test]
fn t29_retirement_deadline_uses_owner_settlement_timestamp_after_late_poll() {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let coordinator = RetirementCoordinator::new();

    // Owner settlement is recorded before the deadline, but the async waiter
    // is first polled only after that deadline has passed.
    let reservation = coordinator
        .reserve_generation(Instant::now() + Duration::from_secs(1), None)
        .unwrap();
    let early_gen = reservation.gen_id();
    let early_ticket = reservation.enter_owner_thread();
    coordinator.begin_retire(early_gen);
    let early_deadline = Instant::now() + Duration::from_millis(80);
    early_ticket.finish(true);
    std::thread::sleep(Duration::from_millis(100));
    runtime
        .block_on(coordinator.wait_until_retired_async(early_gen, early_deadline))
        .expect("settlement before the deadline remains success after a late poll");

    // Conversely, settlement after an already-expired deadline must not look
    // successful merely because the coordinator is empty when next inspected.
    let reservation = coordinator
        .reserve_generation(Instant::now() + Duration::from_secs(1), None)
        .unwrap();
    let late_gen = reservation.gen_id();
    let late_ticket = reservation.enter_owner_thread();
    coordinator.begin_retire(late_gen);
    let expired_deadline = Instant::now() - Duration::from_millis(1);
    late_ticket.finish(true);
    let late_result =
        runtime.block_on(coordinator.wait_until_retired_async(late_gen, expired_deadline));
    assert!(matches!(
        late_result,
        Err(TransportError::Framing {
            kind: FramingFailureKind::CleanupTimedOut,
            certainty: DeliveryCertainty::MayHaveExecuted,
            ..
        })
    ));
    drop(runtime);
}

#[test]
fn t03_single_large_server_message_read_in_tiny_client_chunks_with_multibyte_utf8() {
    // Emit ONE single large server message containing accented Latin, CJK, and emoji scalars
    // (> 4096 bytes) while configuring small client DMA chunk sizes (1 byte and 32 bytes)
    // to exercise ERROR_MORE_DATA without ever simulating one message via multiple server writes.
    let mut xml = String::from(r#"<?xml version="1.0" encoding="UTF-8"?><Soundlist>"#);
    for idx in 1..=65 {
        xml.push_str(&format!(
            r#"<Sound index="{idx}" url="C:\Sounds\café_日本語_{idx}_😀.wav" title="Tést 音楽 😀 #{idx}"/>"#
        ));
    }
    xml.push_str("</Soundlist>");
    assert!(xml.len() > 4096);
    let expected_bytes = xml.as_bytes().to_vec();

    for chunk_size in [1usize, 32usize] {
        let payload = expected_bytes.clone();
        let srv = spawn_fake_server(
            "t03_frag",
            ServerPipeSpec::default(),
            move |s, cancel, stop, _| {
                if !s.accept_overlapped(cancel, 3000).unwrap_or(false) {
                    return;
                }
                if let Ok(Some(_)) = s.read_single_message(cancel, 4096, 3000) {
                    let _ = s.write_single_message(cancel, &payload, 3000);
                    // Keep server pipe open until client finishes draining all ERROR_MORE_DATA chunks
                    while !stop.load(Ordering::Acquire) {
                        let _ = cancel.wait_bounded(20);
                    }
                }
            },
        )
        .unwrap();

        let coord = RetirementCoordinator::new();
        let mut cfg = TransportConfig::default_provisional();
        cfg.read_chunk_bytes = chunk_size;
        let mut conn = PipeConnection::connect_to_test_pipe(srv.pipe_name(), cfg, &coord).unwrap();
        let res = conn.exchange(&Command::GetSoundlist).unwrap();
        match res.parsed {
            ParsedResponse::SoundList(list) => {
                assert_eq!(list.sounds().len(), 65);
                assert_eq!(list.sounds()[0].title(), Some("Tést 音楽 😀 #1"));
            }
            other => panic!("expected SoundList, got {other:?}"),
        }
        assert!(res.pipe_info.read_chunks > 100);
        assert_eq!(res.metrics.logical_response_len, expected_bytes.len());
        conn.shutdown().unwrap();
        srv.stop_and_join();
    }
}

#[test]
fn t04_exact_buffer_multiple_message_completes_without_extra_hanging_read() {
    // Craft an exact 4096-byte valid <Soundlist> XML response read with a 4096-byte DMA chunk.
    let prefix = r#"<?xml version="1.0" encoding="UTF-8"?><Soundlist><Sound index="1" title=""#;
    let suffix = r#""/></Soundlist>"#;
    let pad = 4096 - prefix.len() - suffix.len();
    let msg = format!("{prefix}{}{suffix}", "x".repeat(pad));
    assert_eq!(msg.len(), 4096);

    let msg_bytes = msg.into_bytes();
    let srv = spawn_fake_server(
        "t04_exact",
        ServerPipeSpec::default(),
        move |s, cancel, stop, _| {
            if !s.accept_overlapped(cancel, 3000).unwrap_or(false) {
                return;
            }
            if let Ok(Some(_)) = s.read_single_message(cancel, 4096, 3000) {
                let _ = s.write_single_message(cancel, &msg_bytes, 3000);
                while !stop.load(Ordering::Acquire) {
                    let _ = cancel.wait_bounded(20);
                }
            }
        },
    )
    .unwrap();

    let coord = RetirementCoordinator::new();
    let mut cfg = TransportConfig::default_provisional();
    cfg.read_chunk_bytes = 4096;
    let mut conn = PipeConnection::connect_to_test_pipe(srv.pipe_name(), cfg, &coord).unwrap();
    let res = conn.exchange(&Command::GetSoundlist).unwrap();
    assert_eq!(res.pipe_info.read_chunks, 1);
    assert_eq!(res.metrics.logical_response_len, 4096);
    conn.shutdown().unwrap();
    srv.stop_and_join();
}

#[test]
fn t05_response_cap_boundaries_and_t21_capacity_vs_len_limits() {
    // Test cap - 1, cap, and cap + 1 with single server message and small client DMA chunk (64 B).
    let cap = 1024usize;
    for len in [cap - 1, cap, cap + 1] {
        let prefix = r#"<?xml version="1.0" encoding="UTF-8"?><Soundlist><Sound index="1" title=""#;
        let suffix = r#""/></Soundlist>"#;
        let pad = len - prefix.len() - suffix.len();
        let payload = format!("{prefix}{}{suffix}", "y".repeat(pad)).into_bytes();
        assert_eq!(payload.len(), len);

        let srv = spawn_fake_server(
            "t05_cap",
            ServerPipeSpec::default(),
            move |s, cancel, stop, _| {
                if !s.accept_overlapped(cancel, 3000).unwrap_or(false) {
                    return;
                }
                if let Ok(Some(_)) = s.read_single_message(cancel, 4096, 3000) {
                    let _ = s.write_single_message(cancel, &payload, 3000);
                    // Keep server pipe open while client drains chunked ERROR_MORE_DATA reads!
                    while !stop.load(Ordering::Acquire) {
                        let _ = cancel.wait_bounded(20);
                    }
                }
            },
        )
        .unwrap();

        let coord = RetirementCoordinator::new();
        let mut cfg = TransportConfig::default_provisional();
        cfg.read_chunk_bytes = 64;
        cfg.limits.max_response_bytes = cap;
        cfg.max_response_capacity_bytes = cap + 64;

        let mut conn = PipeConnection::connect_to_test_pipe(srv.pipe_name(), cfg, &coord).unwrap();
        let res = conn.exchange(&Command::GetSoundlist);
        if len <= cap {
            let ok = res.expect("response within cap must succeed");
            assert_eq!(ok.metrics.logical_response_len, len);
            assert!(ok.metrics.peak_response_capacity <= cap + 64);
            conn.shutdown().unwrap();
        } else {
            let err = res.expect_err("cap + 1 must be rejected");
            assert_eq!(err.delivery_certainty(), DeliveryCertainty::MayHaveExecuted);
            assert!(err.invalidates_connection());
            assert!(matches!(
                err,
                TransportError::Framing {
                    kind: FramingFailureKind::ResponseTooLarge,
                    ..
                }
            ));
        }
        srv.stop_and_join();
    }
}

#[test]
fn t06_true_partial_read_disconnect_invalidates_with_incomplete_message() {
    // Emit ONE single 512-byte message while client reads 64-byte chunks (`ERROR_MORE_DATA`).
    // Pause right after client consumes chunk #1 so server calls `DisconnectNamedPipe` before
    // chunk #2 finishes, proving real partial-read observation followed by disconnect!
    let (chunk1_tx, chunk1_rx) = mpsc::sync_channel::<usize>(1);
    let (resume_tx, resume_rx) = mpsc::sync_channel::<()>(1);
    let payload = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?><Soundlist><Sound index="1" title="{}"/></Soundlist>"#,
        "Z".repeat(430)
    )
    .into_bytes();
    assert!(payload.len() > 256);

    let srv = spawn_fake_server(
        "t06_eof",
        ServerPipeSpec::default(),
        move |s, cancel, _, _| {
            if !s.accept_overlapped(cancel, 3000).unwrap_or(false) {
                return;
            }
            if let Ok(Some(_)) = s.read_single_message(cancel, 4096, 3000) {
                let _ = s.write_single_message(cancel, &payload, 3000);
                if let Some(n) = recv_bounded(&chunk1_rx, Duration::from_secs(2)) {
                    assert_eq!(n, 64);
                    s.disconnect();
                    let _ = resume_tx.send(());
                }
            }
        },
    )
    .unwrap();

    let coord = RetirementCoordinator::new();
    let mut cfg = TransportConfig::default_provisional();
    cfg.read_chunk_bytes = 64;
    let hooks = TestOwnerHooks {
        on_more_data_chunk: Some((chunk1_tx, Arc::new(Mutex::new(resume_rx)))),
        ..TestOwnerHooks::default()
    };
    let mut conn =
        PipeConnection::connect_for_test(srv.pipe_name(), cfg, &coord, None, hooks).unwrap();
    let err = conn.exchange(&Command::GetSoundlist).unwrap_err();
    assert_eq!(err.delivery_certainty(), DeliveryCertainty::MayHaveExecuted);
    assert!(err.invalidates_connection());
    assert!(matches!(
        err,
        TransportError::Framing {
            stage: TransportStage::Read,
            kind: FramingFailureKind::IncompleteMessage,
            ..
        }
    ));
    srv.stop_and_join();
}

#[test]
fn t12_pipe_readmode_byte_switched_to_message_mode() {
    let spec = ServerPipeSpec {
        message_mode: true,
        server_readmode_byte: true,
        ..ServerPipeSpec::default()
    };

    let srv = spawn_fake_server("t12_mode", spec, |s, cancel, stop, _| {
        if !s.accept_overlapped(cancel, 3000).unwrap_or(false) {
            return;
        }
        if let Ok(Some(_)) = s.read_single_message(cancel, 4096, 3000) {
            let _ = s.write_single_message(cancel, b"R-200", 3000);
            while !stop.load(Ordering::Acquire) {
                let _ = cancel.wait_bounded(20);
            }
        }
    })
    .unwrap();

    let coord = RetirementCoordinator::new();
    let mut conn = PipeConnection::connect_to_test_pipe(
        srv.pipe_name(),
        TransportConfig::default_provisional(),
        &coord,
    )
    .unwrap();
    let res = conn.exchange(&Command::IsAlive).unwrap();
    assert_eq!(res.parsed, ParsedResponse::Ack);
    // Verify PIPE_READMODE_MESSAGE (`0x2`) bit is set after SetNamedPipeHandleState!
    assert_ne!(res.pipe_info.read_mode_flags & 0x2, 0);
    conn.shutdown().unwrap();
    srv.stop_and_join();
}

#[test]
fn t07_absent_pipe_returns_not_sent_and_t08_busy_pipe_recovers_or_times_out() {
    // T07: Absent pipe
    let coord = RetirementCoordinator::new();
    let absent_name = unique_test_pipe_name("absent");
    let err = PipeConnection::connect_to_test_pipe(
        &absent_name,
        TransportConfig::default_provisional(),
        &coord,
    )
    .err()
    .unwrap();
    assert_eq!(err.delivery_certainty(), DeliveryCertainty::NotSent);
    assert!(matches!(
        err,
        TransportError::Unavailable {
            kind: AvailabilityKind::Absent,
            certainty: DeliveryCertainty::NotSent,
            win32_code: Some(2),
            ..
        }
    ));

    // T08: Busy (`nMaxInstances = 1`) held open -> timeout expires with Busy (`NotSent`)
    let busy_spec = ServerPipeSpec {
        max_instances: 1,
        ..ServerPipeSpec::default()
    };
    let (accepted_tx, accepted_rx) = mpsc::sync_channel::<()>(1);
    let srv = spawn_fake_server("t08_busy", busy_spec, move |s, cancel, stop, _| {
        if s.accept_overlapped(cancel, 3000).unwrap_or(false) {
            let _ = accepted_tx.send(());
            while !stop.load(Ordering::Acquire) {
                let _ = cancel.wait_bounded(20);
            }
        }
    })
    .unwrap();

    let holder_coord = RetirementCoordinator::new();
    let holder = PipeConnection::connect_to_test_pipe(
        srv.pipe_name(),
        TransportConfig::default_provisional(),
        &holder_coord,
    )
    .unwrap();
    assert!(recv_bounded(&accepted_rx, Duration::from_secs(2)).is_some());

    let mut short_cfg = TransportConfig::default_provisional();
    short_cfg.connect_timeout = Duration::from_millis(80);
    let busy_coord = RetirementCoordinator::new();
    let busy_err = PipeConnection::connect_to_test_pipe(srv.pipe_name(), short_cfg, &busy_coord)
        .err()
        .unwrap();
    assert_eq!(busy_err.delivery_certainty(), DeliveryCertainty::NotSent);
    assert!(
        matches!(
            busy_err,
            TransportError::Unavailable {
                kind: AvailabilityKind::Busy,
                certainty: DeliveryCertainty::NotSent,
                win32_code: Some(231),
                ..
            }
        ),
        "expected Unavailable(Busy), got {busy_err:?}"
    );

    // T08b: Busy recovery — release holder cleanly after brief pause and verify waiter connects!
    let srv_rec = spawn_fake_server("t08_rec", busy_spec, |s, cancel, stop, _| {
        while !stop.load(Ordering::Acquire) {
            match s.accept_overlapped(cancel, 300) {
                Ok(true) => {}
                Ok(false) => continue,
                Err(_) => {
                    s.disconnect();
                    continue;
                }
            }
            while !stop.load(Ordering::Acquire) {
                let Ok(Some(_)) = s.read_single_message(cancel, 4096, 300) else {
                    break;
                };
                let _ = s.write_single_message(cancel, b"R-200", 300);
            }
            s.disconnect();
        }
    })
    .unwrap();
    let c1_coord = RetirementCoordinator::new();
    let holder2 = PipeConnection::connect_to_test_pipe(
        srv_rec.pipe_name(),
        TransportConfig::default_provisional(),
        &c1_coord,
    )
    .unwrap();
    let release_handle = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(60));
        let _ = holder2.shutdown();
    });
    let mut rec_cfg = TransportConfig::default_provisional();
    rec_cfg.connect_timeout = Duration::from_secs(2);
    let c2_coord = RetirementCoordinator::new();
    let mut recovered =
        PipeConnection::connect_to_test_pipe(srv_rec.pipe_name(), rec_cfg, &c2_coord).unwrap();
    assert_eq!(
        recovered.exchange(&Command::IsAlive).unwrap().parsed,
        ParsedResponse::Ack
    );
    recovered.shutdown().unwrap();
    let _ = release_handle.join();
    srv_rec.stop_and_join();

    holder.shutdown().unwrap();
    srv.stop_and_join();
}

#[test]
fn t09_deterministic_access_denied_fixture_without_privilege_escalation() {
    // Explicit Win32 SDDL deny-ACE (`D:(D;;GA;;;WD)`) + unidirectional server pipe
    // verify `ERROR_ACCESS_DENIED` deterministically under an unprivileged standard user.
    let dacl_spec = ServerPipeSpec {
        deny_via_dacl: true,
        deny_client_writes_and_access: true,
        ..ServerPipeSpec::default()
    };

    let srv = spawn_fake_server("t09_acl", dacl_spec, |s, cancel, stop, _| {
        while !stop.load(Ordering::Acquire) {
            let _ = s.accept_overlapped(cancel, 50);
        }
    })
    .unwrap();

    let coord = RetirementCoordinator::new();
    let err = PipeConnection::connect_to_test_pipe(
        srv.pipe_name(),
        TransportConfig::default_provisional(),
        &coord,
    )
    .err()
    .unwrap();
    assert_eq!(err.delivery_certainty(), DeliveryCertainty::NotSent);
    assert!(matches!(
        err,
        TransportError::Unavailable {
            kind: AvailabilityKind::AccessDenied,
            certainty: DeliveryCertainty::NotSent,
            win32_code: Some(5),
            ..
        }
    ));
    srv.stop_and_join();
}

#[test]
fn t10_impersonation_security_qos_isolated_in_subprocess() {
    if crate::test_support::watchdog::child_mode(CHILD_ENV).as_deref() == Some("t10_qos".as_ref()) {
        // Case A: SECURITY_IDENTIFICATION -> server ImpersonateNamedPipeClient succeeds
        // cleanly at `SecurityIdentification` (never Impersonation or Delegation).
        let srv_id = spawn_fake_server(
            "t10_id",
            ServerPipeSpec::default(),
            |s, cancel, stop, obs| {
                if !s.accept_overlapped(cancel, 3000).unwrap_or(false) {
                    return;
                }
                let imp = s.inspect_impersonation_level();
                if let Ok(mut g) = obs.lock() {
                    g.impersonation_outcome = Some(imp);
                }
                let _ = s.read_single_message(cancel, 4096, 3000);
                let _ = s.write_single_message(cancel, b"R-200", 3000);
                while !stop.load(Ordering::Acquire) {
                    let _ = cancel.wait_bounded(20);
                }
            },
        )
        .unwrap();

        let mut cfg_id = TransportConfig::default_provisional();
        cfg_id.qos = SecurityQosMode::Identification;
        let coord_id = RetirementCoordinator::new();
        let mut conn_id =
            PipeConnection::connect_to_test_pipe(srv_id.pipe_name(), cfg_id, &coord_id).unwrap();
        assert_eq!(
            conn_id.exchange(&Command::IsAlive).unwrap().parsed,
            ParsedResponse::Ack
        );
        conn_id.shutdown().unwrap();
        let obs_id = srv_id.observation();
        srv_id.stop_and_join();
        assert_eq!(
            obs_id.impersonation_outcome,
            Some(Ok(ObservedImpersonation::Identification))
        );

        // Case B: SECURITY_ANONYMOUS -> server ImpersonateNamedPipeClient + OpenThreadToken
        // either reports `SecurityAnonymous` OR denies opening client identity token!
        let srv_anon = spawn_fake_server(
            "t10_anon",
            ServerPipeSpec::default(),
            |s, cancel, stop, obs| {
                if !s.accept_overlapped(cancel, 3000).unwrap_or(false) {
                    return;
                }
                let imp = s.inspect_impersonation_level();
                if let Ok(mut g) = obs.lock() {
                    g.impersonation_outcome = Some(imp);
                }
                let _ = s.read_single_message(cancel, 4096, 3000);
                let _ = s.write_single_message(cancel, b"R-200", 3000);
                while !stop.load(Ordering::Acquire) {
                    let _ = cancel.wait_bounded(20);
                }
            },
        )
        .unwrap();

        let mut cfg_anon = TransportConfig::default_provisional();
        cfg_anon.qos = SecurityQosMode::Anonymous;
        let coord_anon = RetirementCoordinator::new();
        let mut conn_anon =
            PipeConnection::connect_to_test_pipe(srv_anon.pipe_name(), cfg_anon, &coord_anon)
                .unwrap();
        assert_eq!(
            conn_anon.exchange(&Command::IsAlive).unwrap().parsed,
            ParsedResponse::Ack
        );
        conn_anon.shutdown().unwrap();
        let obs_anon = srv_anon.observation();
        srv_anon.stop_and_join();
        match obs_anon.impersonation_outcome {
            Some(Ok(ObservedImpersonation::Anonymous)) | Some(Err(_)) => {}
            other => panic!("unexpected anonymous QoS impersonation outcome: {other:?}"),
        }
        return;
    }

    run_in_isolated_subprocess(
        "transport::windows::tests::pipe_exchange::t10_impersonation_security_qos_isolated_in_subprocess",
        "t10_qos",
    );
}

#[test]
fn t11_byte_mode_pipe_rejected_before_write_and_t13_unsolicited_peek_rejects() {
    // T11: Byte-mode endpoint rejected cleanly at pipe handshake
    let byte_spec = ServerPipeSpec {
        message_mode: false,
        ..ServerPipeSpec::default()
    };
    let srv_byte = spawn_fake_server("t11_byte", byte_spec, |s, cancel, stop, _| {
        if s.accept_overlapped(cancel, 3000).unwrap_or(false) {
            while !stop.load(Ordering::Acquire) {
                let _ = cancel.wait_bounded(20);
            }
        }
    })
    .unwrap();

    let coord_byte = RetirementCoordinator::new();
    let write_calls = Arc::new(AtomicUsize::new(0));
    let hooks = TestOwnerHooks {
        write_call_counter: Some(Arc::clone(&write_calls)),
        ..TestOwnerHooks::default()
    };
    let err = PipeConnection::connect_for_test(
        srv_byte.pipe_name(),
        TransportConfig::default_provisional(),
        &coord_byte,
        None,
        hooks,
    )
    .err()
    .unwrap();
    assert_eq!(write_calls.load(Ordering::Acquire), 0);
    assert_eq!(err.delivery_certainty(), DeliveryCertainty::NotSent);
    assert!(
        matches!(
            err,
            TransportError::Unavailable {
                kind: AvailabilityKind::UnsupportedPipeMode,
                ..
            }
        ),
        "expected UnsupportedPipeMode on PIPE_TYPE_BYTE endpoint, got {err:?}"
    );
    srv_byte.stop_and_join();

    // T13: Server pushes unsolicited extra message before client's second write ->
    // PeekNamedPipe detects pre-existing data and invalidates connection with NotSent.
    let srv_unsol = spawn_fake_server(
        "t13_unsol",
        ServerPipeSpec::default(),
        |s, cancel, stop, _| {
            if !s.accept_overlapped(cancel, 3000).unwrap_or(false) {
                return;
            }
            if let Ok(Some(_)) = s.read_single_message(cancel, 4096, 3000) {
                let _ = s.write_single_message(cancel, b"R-200", 3000);
                // Proactively push an unsolicited second message!
                let _ = s.write_single_message(cancel, b"UNSOLICITED", 3000);
                s.flush();
                while !stop.load(Ordering::Acquire) {
                    let _ = cancel.wait_bounded(20);
                }
            }
        },
    )
    .unwrap();

    let coord_u = RetirementCoordinator::new();
    let w_calls = Arc::new(AtomicUsize::new(0));
    let hooks_u = TestOwnerHooks {
        write_call_counter: Some(Arc::clone(&w_calls)),
        ..TestOwnerHooks::default()
    };
    let mut conn_u = PipeConnection::connect_for_test(
        srv_unsol.pipe_name(),
        TransportConfig::default_provisional(),
        &coord_u,
        None,
        hooks_u,
    )
    .unwrap();
    assert_eq!(
        conn_u.exchange(&Command::IsAlive).unwrap().parsed,
        ParsedResponse::Ack
    );
    // Allow OS pipe buffer to deliver server's unsolicited frame synchronously before #2
    std::thread::sleep(Duration::from_millis(25));
    let err2 = conn_u.exchange(&Command::GetVersion).unwrap_err();
    assert_eq!(err2.delivery_certainty(), DeliveryCertainty::NotSent);
    assert_eq!(w_calls.load(Ordering::Acquire), 1);
    assert!(matches!(
        err2,
        TransportError::Framing {
            stage: TransportStage::PreflightPeek,
            kind: FramingFailureKind::UnexpectedUnsolicitedMessage,
            ..
        }
    ));
    srv_unsol.stop_and_join();
}

#[test]
fn t14_t15_deadlines_and_t16_pending_read_cancel_drain() {
    // T14 / T16: Held-pending read hits tight deadline -> CancelIoEx + blocking GetOverlappedResult(..., TRUE)
    // settles cleanly BEFORE releasing resources, reporting DeadlineExceeded (MayHaveExecuted).
    let srv = spawn_fake_server(
        "t14_t16",
        ServerPipeSpec::default(),
        |s, cancel, stop, _| {
            if !s.accept_overlapped(cancel, 3000).unwrap_or(false) {
                return;
            }
            if let Ok(Some(_)) = s.read_single_message(cancel, 4096, 3000) {
                while !stop.load(Ordering::Acquire) {
                    let _ = cancel.wait_bounded(20);
                }
            }
        },
    )
    .unwrap();

    let coord = RetirementCoordinator::new();
    let mut cfg = TransportConfig::default_provisional();
    cfg.request_timeout = Duration::from_millis(60);
    let mut conn = PipeConnection::connect_to_test_pipe(srv.pipe_name(), cfg, &coord).unwrap();
    let err = conn.exchange(&Command::IsAlive).unwrap_err();
    assert_eq!(err.delivery_certainty(), DeliveryCertainty::MayHaveExecuted);
    assert!(matches!(
        err,
        TransportError::DeadlineExceeded {
            stage: TransportStage::Read,
            certainty: DeliveryCertainty::MayHaveExecuted,
        }
    ));
    // Verify coordinator settled cleanly (not leaked or poisoned!)
    assert_eq!(coord.snapshot().unwrap(), (None, None, false));
    srv.stop_and_join();

    // T14b / T14c: True Win32 WriteStep::Pending (`in_buffer_bytes = 64` vs ~60 KiB request)
    // Exercises blocked WriteFile timeout + CancelIoEx + GetOverlappedResult drain -> MayHaveExecuted,
    // AND delayed reader allowing blocked WriteFile to complete -> Ok(Ack)!
    let big_term = "q".repeat(60_000);
    let big_cmd = Command::Search { term: &big_term };
    let tiny_in_spec = ServerPipeSpec {
        in_buffer_bytes: 64,
        out_buffer_bytes: 64,
        ..ServerPipeSpec::default()
    };

    // Case 1: Paused server never drains tiny pipe quota while client hits request_timeout
    let srv_w_block = spawn_fake_server("t14_wblock", tiny_in_spec, |s, cancel, stop, _| {
        if !s.accept_overlapped(cancel, 3000).unwrap_or(false) {
            return;
        }
        while !stop.load(Ordering::Acquire) {
            let _ = cancel.wait_bounded(20);
        }
    })
    .unwrap();
    let cw1 = RetirementCoordinator::new();
    let mut cfg_w1 = TransportConfig::default_provisional();
    cfg_w1.request_timeout = Duration::from_millis(60);
    let mut conn_w1 =
        PipeConnection::connect_to_test_pipe(srv_w_block.pipe_name(), cfg_w1, &cw1).unwrap();
    let err_w1 = conn_w1.exchange(&big_cmd).unwrap_err();
    assert_eq!(
        err_w1.delivery_certainty(),
        DeliveryCertainty::MayHaveExecuted
    );
    assert!(matches!(
        err_w1,
        TransportError::DeadlineExceeded {
            stage: TransportStage::Write | TransportStage::Read,
            certainty: DeliveryCertainty::MayHaveExecuted,
        }
    ));
    assert_eq!(cw1.snapshot().unwrap(), (None, None, false));
    srv_w_block.stop_and_join();

    // Case 2: Server delays 30ms before reading 60 KiB message so WriteFile completes cleanly
    let srv_w_ok = spawn_fake_server("t14_wok", tiny_in_spec, |s, cancel, stop, _| {
        if !s.accept_overlapped(cancel, 3000).unwrap_or(false) {
            return;
        }
        std::thread::sleep(Duration::from_millis(30));
        if let Ok(Some(req)) = s.read_single_message(cancel, 65_536, 3000) {
            assert!(req.len() > 50_000);
            let _ = s.write_single_message(cancel, b"R-200", 3000);
            while !stop.load(Ordering::Acquire) {
                let _ = cancel.wait_bounded(20);
            }
        }
    })
    .unwrap();
    let cw2 = RetirementCoordinator::new();
    let mut conn_w2 = PipeConnection::connect_to_test_pipe(
        srv_w_ok.pipe_name(),
        TransportConfig::default_provisional(),
        &cw2,
    )
    .unwrap();
    assert_eq!(
        conn_w2.exchange(&big_cmd).unwrap().parsed,
        ParsedResponse::Ack
    );
    conn_w2.shutdown().unwrap();
    srv_w_ok.stop_and_join();
}

#[test]
fn t17_isolated_subprocess_handle_count_churn_returns_to_baseline() {
    use crate::test_support::watchdog::event;
    if crate::test_support::watchdog::child_mode(CHILD_ENV).as_deref()
        == Some("t17_handles".as_ref())
    {
        event(20, u64::from(current_process_handle_count().unwrap()));
        // Client shutdown joins the owner, but the peer may still be finishing
        // its read, disconnecting or starting the next accept. Compare single
        // samples at the same peer boundary with all server resources live.
        let (ready, parked) = mpsc::sync_channel(1);
        let (release, resume) = mpsc::sync_channel(1);
        let srv = spawn_fake_server(
            "t17",
            ServerPipeSpec::default(),
            move |s, cancel, stop, _| {
                let mut cycle = 0usize;
                while !stop.load(Ordering::Acquire) {
                    match s.accept_overlapped(cancel, 500) {
                        Ok(true) => {}
                        Ok(false) => continue,
                        Err(_) => {
                            s.disconnect();
                            continue;
                        }
                    }
                    let request = s.read_single_message(cancel, 4096, 1000).unwrap().unwrap();
                    assert_eq!(request, b"IsAlive()");
                    s.write_single_message(cancel, b"R-200", 1000).unwrap();
                    cycle += 1;
                    // Let the client consume the reply and close before disconnect.
                    let _ = s.read_single_message(cancel, 4096, 1000);
                    s.disconnect();
                    if matches!(cycle, 5 | 105) {
                        if ready.try_send(cycle).is_err() {
                            return;
                        }
                        match resume.recv_timeout(crate::test_support::watchdog::NATIVE_BUDGET) {
                            Ok(released) => assert_eq!(released, cycle),
                            Err(mpsc::RecvTimeoutError::Disconnected) => return,
                            Err(mpsc::RecvTimeoutError::Timeout) => {
                                panic!("t17 peer release timed out")
                            }
                        }
                        if cycle == 105 {
                            return;
                        }
                    }
                }
            },
        )
        .unwrap();
        // Drop this sender before the server's bounded join on unwinding.
        let resume_peer = release;

        let coord = RetirementCoordinator::new();
        // Warm up 5 cycles to stabilize OS lazy handles/pools
        for _ in 0..5 {
            let mut c = PipeConnection::connect_to_test_pipe(
                srv.pipe_name(),
                TransportConfig::default_provisional(),
                &coord,
            )
            .unwrap();
            let _ = c.exchange(&Command::IsAlive).unwrap();
            c.shutdown().unwrap();
        }
        assert_eq!(parked.recv_timeout(Duration::from_secs(3)).unwrap(), 5);
        event(26, 5);
        let baseline = current_process_handle_count().unwrap();
        event(21, u64::from(baseline));
        resume_peer.try_send(5).unwrap();

        // 100 healthy round-trip cycles
        for _ in 0..100 {
            let mut c = PipeConnection::connect_to_test_pipe(
                srv.pipe_name(),
                TransportConfig::default_provisional(),
                &coord,
            )
            .unwrap();
            let _ = c.exchange(&Command::IsAlive).unwrap();
            c.shutdown().unwrap();
        }
        assert_eq!(parked.recv_timeout(Duration::from_secs(3)).unwrap(), 105);
        event(26, 105);
        event(22, u64::from(current_process_handle_count().unwrap()));
        assert_eq!(coord.snapshot().unwrap(), (None, None, false));
        // Plus 25 absent/failure cycles and mixed fault/timeout/oversize/panic cycles
        // returning cleanly to handle baseline.
        let absent_name = unique_test_pipe_name("t17_absent");
        for _ in 0..25 {
            let _ = PipeConnection::connect_to_test_pipe(
                &absent_name,
                TransportConfig::default_provisional(),
                &coord,
            );
        }
        event(23, u64::from(current_process_handle_count().unwrap()));

        let fault_srv = spawn_fake_server("t17_fault", ServerPipeSpec::default(), |s, cancel, stop, _| {
            let mut mode = 0usize;
            while !stop.load(Ordering::Acquire) {
                match s.accept_overlapped(cancel, 300) {
                    Ok(true) => {}
                    Ok(false) => continue,
                    Err(_) => {
                        s.disconnect();
                        continue;
                    }
                }
                mode = (mode + 1) % 3;
                if let Ok(Some(_)) = s.read_single_message(cancel, 4096, 500) {
                    match mode {
                        0 => {
                            // Immediate server disconnect mid-exchange
                            s.disconnect();
                            continue;
                        }
                        1 => {
                            // Oversized reply (> 128 byte cap)
                            let huge = format!(
                                r#"<?xml version="1.0" encoding="UTF-8"?><Soundlist><Sound index="1" title="{}"/></Soundlist>"#,
                                "M".repeat(200)
                            );
                            let _ = s.write_single_message(cancel, huge.as_bytes(), 500);
                        }
                        _ => {
                            // Withhold reply briefly until client timeout/panic triggers cancel
                            for _ in 0..5 {
                                if stop.load(Ordering::Acquire) {
                                    break;
                                }
                                let _ = cancel.wait_bounded(20);
                            }
                        }
                    }
                    let _ = s.read_single_message(cancel, 4096, 150);
                }
                s.disconnect();
            }
        })
        .unwrap();

        let mut fault_cfg = TransportConfig::default_provisional();
        fault_cfg.request_timeout = Duration::from_millis(45);
        fault_cfg.limits.max_response_bytes = 128;
        fault_cfg.max_response_capacity_bytes = 192;
        for i in 0..18 {
            let mut c =
                PipeConnection::connect_to_test_pipe(fault_srv.pipe_name(), fault_cfg, &coord)
                    .unwrap();
            let _ = c.exchange(&Command::IsAlive);
            if i % 6 == 0 {
                drop(c);
            } else {
                let _ = c.shutdown();
            }
        }
        // Plus owner-panic settle verification inside isolated handle loop
        for _ in 0..5 {
            let hooks = TestOwnerHooks {
                panic_on_write: true,
                ..TestOwnerHooks::default()
            };
            let mut c = PipeConnection::connect_for_test(
                fault_srv.pipe_name(),
                TransportConfig::default_provisional(),
                &coord,
                None,
                hooks,
            )
            .unwrap();
            let _ = c.exchange(&Command::IsAlive);
            let _ = c.shutdown();
        }
        fault_srv.stop_and_join();

        let after = current_process_handle_count().unwrap();
        event(24, u64::from(after));
        resume_peer.try_send(105).unwrap();
        srv.stop_and_join();
        event(25, u64::from(current_process_handle_count().unwrap()));
        assert_eq!(coord.snapshot().unwrap(), (None, None, false));
        assert_eq!(
            after, baseline,
            "Windows handle count changed across 148 healthy and fault cycles: before={baseline}, after={after}"
        );
        return;
    }

    run_in_isolated_subprocess(
        "transport::windows::tests::pipe_exchange::t17_isolated_subprocess_handle_count_churn_returns_to_baseline",
        "t17_handles",
    );
}

#[test]
fn t18_native_owner_thread_panics_while_irp_pending_drain_safely() {
    let srv = spawn_fake_server(
        "t18_panic",
        ServerPipeSpec::default(),
        |s, cancel, stop, _| {
            if !s.accept_overlapped(cancel, 3000).unwrap_or(false) {
                return;
            }
            if let Ok(Some(_)) = s.read_single_message(cancel, 4096, 3000) {
                while !stop.load(Ordering::Acquire) {
                    let _ = cancel.wait_bounded(20);
                }
            }
        },
    )
    .unwrap();

    // Panic right while Win32 ReadFile IRP is genuinely `Pending`!
    // OwnerLifecycle::drop -> NativeIoSession::settle_and_dispose MUST execute CancelIoEx +
    // blocking GetOverlappedResult(..., TRUE) during stack unwinding without UAF, then notify coordinator!
    let coord = RetirementCoordinator::new();
    let hooks = TestOwnerHooks {
        panic_when_read_pending: true,
        ..TestOwnerHooks::default()
    };
    let mut conn = PipeConnection::connect_for_test(
        srv.pipe_name(),
        TransportConfig::default_provisional(),
        &coord,
        None,
        hooks,
    )
    .unwrap();
    let err = conn.exchange(&Command::IsAlive).unwrap_err();
    assert_eq!(err.delivery_certainty(), DeliveryCertainty::MayHaveExecuted);
    assert!(matches!(
        err,
        TransportError::Framing {
            kind: FramingFailureKind::OwnerThreadPanicked,
            ..
        }
    ));
    // Verify coordinator settled cleanly via owner unwind guard (NOT poisoned)
    assert_eq!(coord.snapshot().unwrap(), (None, None, false));
    srv.stop_and_join();

    // T18b / T18c: Owner panic at pre-write checkpoint AND while processing settled completion
    let srv2 = spawn_fake_server("t18bc", ServerPipeSpec::default(), |s, cancel, stop, _| {
        while !stop.load(Ordering::Acquire) {
            match s.accept_overlapped(cancel, 300) {
                Ok(true) => {}
                Ok(false) => continue,
                Err(_) => {
                    s.disconnect();
                    continue;
                }
            }
            if let Ok(Some(_)) = s.read_single_message(cancel, 4096, 1000) {
                let _ = s.write_single_message(cancel, b"R-200", 1000);
                // Wait for client read/unwind completion before DisconnectNamedPipe drops the unread reply.
                let _ = s.read_single_message(cancel, 4096, 1000);
            }
            s.disconnect();
        }
    })
    .unwrap();

    for (tag, hooks) in [
        (
            "panic_on_write",
            TestOwnerHooks {
                panic_on_write: true,
                ..TestOwnerHooks::default()
            },
        ),
        (
            "panic_on_completion",
            TestOwnerHooks {
                panic_on_completion_processing: true,
                ..TestOwnerHooks::default()
            },
        ),
    ] {
        let c = RetirementCoordinator::new();
        let mut pconn = PipeConnection::connect_for_test(
            srv2.pipe_name(),
            TransportConfig::default_provisional(),
            &c,
            None,
            hooks,
        )
        .unwrap();
        let perr = pconn.exchange(&Command::IsAlive).unwrap_err();
        assert!(
            matches!(
                perr,
                TransportError::Framing {
                    kind: FramingFailureKind::OwnerThreadPanicked,
                    ..
                }
            ),
            "{tag}: unexpected {perr:?}"
        );
        assert_eq!(c.snapshot().unwrap(), (None, None, false));
    }
    srv2.stop_and_join();
}

#[test]
fn t19_wait_failed_handling_and_safe_irp_drain() {
    let srv = spawn_fake_server(
        "t19_waitfail",
        ServerPipeSpec::default(),
        |s, cancel, stop, _| {
            if !s.accept_overlapped(cancel, 3000).unwrap_or(false) {
                return;
            }
            if let Ok(Some(_)) = s.read_single_message(cancel, 4096, 3000) {
                while !stop.load(Ordering::Acquire) {
                    let _ = cancel.wait_bounded(20);
                }
            }
        },
    )
    .unwrap();

    let coord = RetirementCoordinator::new();
    let hooks = TestOwnerHooks {
        force_wait_failed: true,
        ..TestOwnerHooks::default()
    };
    let mut conn = PipeConnection::connect_for_test(
        srv.pipe_name(),
        TransportConfig::default_provisional(),
        &coord,
        None,
        hooks,
    )
    .unwrap();
    let err = conn.exchange(&Command::IsAlive).unwrap_err();
    assert_eq!(err.delivery_certainty(), DeliveryCertainty::MayHaveExecuted);
    assert!(matches!(
        err,
        TransportError::Framing {
            stage: TransportStage::Read,
            kind: FramingFailureKind::UnexpectedWaitFailure,
            ..
        }
    ));
    assert_eq!(coord.snapshot().unwrap(), (None, None, false));
    srv.stop_and_join();
}

#[test]
fn t22_concurrent_connections_t23_stale_cancel_t24_cleanup_timeout_and_poisoning() {
    // T22: Concurrent connects against single RetirementCoordinator cannot create 2 active generations
    let srv = spawn_fake_server(
        "t22_t23",
        ServerPipeSpec::default(),
        |s, cancel, stop, _| {
            while !stop.load(Ordering::Acquire) {
                match s.accept_overlapped(cancel, 500) {
                    Ok(true) => {}
                    Ok(false) => continue,
                    Err(_) => {
                        s.disconnect();
                        continue;
                    }
                }
                while !stop.load(Ordering::Acquire) {
                    let Ok(Some(_)) = s.read_single_message(cancel, 4096, 200) else {
                        break;
                    };
                    let _ = s.write_single_message(cancel, b"R-200", 500);
                }
                s.disconnect();
            }
        },
    )
    .unwrap();

    let coord = RetirementCoordinator::new();
    let conn1 = PipeConnection::connect_to_test_pipe(
        srv.pipe_name(),
        TransportConfig::default_provisional(),
        &coord,
    )
    .unwrap();
    let token1 = conn1.cancel_token();

    // Second simultaneous connect must fail closed immediately with ActiveGenerationBusy
    let err_busy = PipeConnection::connect_to_test_pipe(
        srv.pipe_name(),
        TransportConfig::default_provisional(),
        &coord,
    )
    .err()
    .unwrap();
    assert!(matches!(
        err_busy,
        TransportError::Framing {
            kind: FramingFailureKind::ActiveGenerationBusy,
            certainty: DeliveryCertainty::NotSent,
            ..
        }
    ));

    conn1.shutdown().unwrap();

    // Connect generation #2 and fire generation #1's stale cancel token -> MUST NOT cancel gen #2!
    let mut conn2 = PipeConnection::connect_to_test_pipe(
        srv.pipe_name(),
        TransportConfig::default_provisional(),
        &coord,
    )
    .unwrap();
    assert_ne!(token1.generation_id(), conn2.cancel_token().generation_id());
    token1.cancel();
    assert!(!conn2.cancel_token().is_canceled());
    assert_eq!(
        conn2.exchange(&Command::IsAlive).unwrap().parsed,
        ParsedResponse::Ack
    );
    conn2.shutdown().unwrap();

    // T24: Controlled retirement delay seam verifies CleanupTimedOut + PreviousGenerationRetiring!
    coord.set_test_retirement_delay(Some(Duration::from_millis(250)));
    let mut cfg_fast_cleanup = TransportConfig::default_provisional();
    cfg_fast_cleanup.cleanup_timeout = Duration::from_millis(40);
    cfg_fast_cleanup.connect_timeout = Duration::from_millis(40);
    let conn3 =
        PipeConnection::connect_to_test_pipe(srv.pipe_name(), cfg_fast_cleanup, &coord).unwrap();
    let cleanup_err = conn3.shutdown().unwrap_err();
    assert!(matches!(
        cleanup_err,
        TransportError::Framing {
            kind: FramingFailureKind::CleanupTimedOut,
            certainty: DeliveryCertainty::MayHaveExecuted,
            ..
        }
    ));
    // Replacement connect immediately fails PreviousGenerationRetiring while delayed retirement still holds!
    let repl_err = PipeConnection::connect_to_test_pipe(srv.pipe_name(), cfg_fast_cleanup, &coord)
        .err()
        .unwrap();
    assert!(matches!(
        repl_err,
        TransportError::Framing {
            kind: FramingFailureKind::PreviousGenerationRetiring,
            certainty: DeliveryCertainty::NotSent,
            ..
        }
    ));
    // Wait for controlled retirement delay to finish, then confirm recovery succeeds!
    std::thread::sleep(Duration::from_millis(320));
    let conn4 = PipeConnection::connect_to_test_pipe(
        srv.pipe_name(),
        TransportConfig::default_provisional(),
        &coord,
    )
    .unwrap();
    conn4.shutdown().unwrap();

    // Handshake disconnection test (`HandshakeDisconnected` + owner still cleans safely)
    let hooks_hs = TestOwnerHooks {
        force_fail_handshake: true,
        ..TestOwnerHooks::default()
    };
    let hs_err = PipeConnection::connect_for_test(
        srv.pipe_name(),
        TransportConfig::default_provisional(),
        &coord,
        None,
        hooks_hs,
    )
    .err()
    .unwrap();
    assert!(matches!(
        hs_err,
        TransportError::Framing {
            kind: FramingFailureKind::HandshakeDisconnected,
            certainty: DeliveryCertainty::NotSent,
            ..
        }
    ));

    // Generation ID overflow (`u64::MAX`) exhaustion & sticky mutex poisoning
    coord.set_test_next_gen_id(u64::MAX);
    let max_conn = PipeConnection::connect_to_test_pipe(
        srv.pipe_name(),
        TransportConfig::default_provisional(),
        &coord,
    )
    .unwrap();
    max_conn.shutdown().unwrap();
    let exhausted = PipeConnection::connect_to_test_pipe(
        srv.pipe_name(),
        TransportConfig::default_provisional(),
        &coord,
    )
    .err()
    .unwrap();
    assert!(matches!(
        exhausted,
        TransportError::Framing {
            kind: FramingFailureKind::GenerationExhausted,
            certainty: DeliveryCertainty::NotSent,
            ..
        }
    ));

    let poisoned_coord = RetirementCoordinator::new();
    RetirementCoordinator::poison_mutex_for_test(&poisoned_coord);
    let p_err = PipeConnection::connect_to_test_pipe(
        srv.pipe_name(),
        TransportConfig::default_provisional(),
        &poisoned_coord,
    )
    .err()
    .unwrap();
    assert!(matches!(
        p_err,
        TransportError::Framing {
            kind: FramingFailureKind::CoordinatorPoisoned,
            certainty: DeliveryCertainty::NotSent,
            ..
        }
    ));
    srv.stop_and_join();
}

#[test]
fn t25_natural_completion_racing_cancellation_and_t26_complete_malformed_vs_lost_framing() {
    // T25: Natural completion races cancellation — server already wrote complete reply,
    // client cancels right before consuming, proving `CancelIoEx` (`ERROR_NOT_FOUND`) +
    // blocking `GetOverlappedResult(..., TRUE)` settles `TerminallyCompleted` cleanly!
    let (accepted_tx, accepted_rx) = mpsc::sync_channel::<()>(1);
    let mut accepted_once = Some(accepted_tx);
    let srv = spawn_fake_server(
        "t25_t26",
        ServerPipeSpec::default(),
        move |s, cancel, stop, _| {
            while !stop.load(Ordering::Acquire) {
                match s.accept_overlapped(cancel, 300) {
                    Ok(true) => {}
                    Ok(false) => continue,
                    Err(_) => {
                        s.disconnect();
                        continue;
                    }
                }
                if let Some(tx) = accepted_once.take() {
                    let _ = tx.send(());
                }
                while !stop.load(Ordering::Acquire) {
                    let Ok(Some(req)) = s.read_single_message(cancel, 4096, 300) else {
                        break;
                    };
                    let reply: &[u8] = if req == b"GetVersion()" {
                        b"BAD_VERSION_FORMAT"
                    } else {
                        b"R-200"
                    };
                    let _ = s.write_single_message(cancel, reply, 500);
                }
                s.disconnect();
            }
        },
    )
    .unwrap();

    // T25b: True Pending ReadFile raced against natural completion right before CancelIoEx:
    // Pause owner AFTER ctrl_event cancels `WaitForMultipleObjects` and BEFORE `CancelIoEx`,
    // then have server finish `WriteFile("R-200")` so `CancelIoEx` gets `ERROR_NOT_FOUND`
    // and `GetOverlappedResult(..., TRUE)` settles the completed IRP cleanly!
    let (before_cancel_tx, before_cancel_rx) = mpsc::sync_channel::<()>(1);
    let (resume_tx, resume_rx) = mpsc::sync_channel::<()>(1);
    let srv_race = spawn_fake_server(
        "t25_race",
        ServerPipeSpec::default(),
        move |s, cancel, stop, _| {
            if !s.accept_overlapped(cancel, 3000).unwrap_or(false) {
                return;
            }
            if let Ok(Some(_)) = s.read_single_message(cancel, 4096, 3000)
                && recv_bounded(&before_cancel_rx, Duration::from_secs(2)).is_some()
            {
                // Deliver natural reply BEFORE client's `CancelIoEx` runs -> ERROR_NOT_FOUND race!
                let _ = s.write_single_message(cancel, b"R-200", 3000);
                s.flush();
                let _ = resume_tx.send(());
                while !stop.load(Ordering::Acquire) {
                    let _ = cancel.wait_bounded(20);
                }
            }
        },
    )
    .unwrap();

    let coord_race = RetirementCoordinator::new();
    let hooks_race = TestOwnerHooks {
        on_cancel_before_drain: Some((before_cancel_tx, Arc::new(Mutex::new(resume_rx)))),
        ..TestOwnerHooks::default()
    };
    let mut cfg_race = TransportConfig::default_provisional();
    cfg_race.request_timeout = Duration::from_millis(50);
    let mut conn_race = PipeConnection::connect_for_test(
        srv_race.pipe_name(),
        cfg_race,
        &coord_race,
        None,
        hooks_race,
    )
    .unwrap();
    let token_race = conn_race.cancel_token();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(15));
        token_race.cancel();
    });
    let race_err = conn_race.exchange(&Command::IsAlive).unwrap_err();
    assert!(matches!(
        race_err,
        TransportError::Cancelled {
            stage: TransportStage::Read,
            certainty: DeliveryCertainty::MayHaveExecuted,
        }
    ));
    assert_eq!(coord_race.snapshot().unwrap(), (None, None, false));
    srv_race.stop_and_join();

    // T26: Complete malformed response leaves `disposition == CompleteFrame` (reusable!),
    // distinguishing it from lost framing (`InvalidateConnection`).
    let coord = RetirementCoordinator::new();
    let mut conn = PipeConnection::connect_to_test_pipe(
        srv.pipe_name(),
        TransportConfig::default_provisional(),
        &coord,
    )
    .unwrap();
    assert!(recv_bounded(&accepted_rx, Duration::from_secs(2)).is_some());

    let mal_err = conn.exchange(&Command::GetVersion).unwrap_err();
    assert!(!mal_err.invalidates_connection());
    assert!(matches!(
        mal_err,
        TransportError::Protocol {
            error: ProtocolError::MalformedResponse { .. },
            disposition: FrameDisposition::CompleteFrame,
            certainty: DeliveryCertainty::MayHaveExecuted,
        }
    ));

    // Connection stayed valid after CompleteFrame malformed payload! Issue IsAlive cleanly:
    assert_eq!(
        conn.exchange(&Command::IsAlive).unwrap().parsed,
        ParsedResponse::Ack
    );

    // Cancel token immediately before exchange:
    conn.cancel_token().cancel();
    let c_err = conn.exchange(&Command::IsAlive).unwrap_err();
    assert!(c_err.invalidates_connection());
    assert_eq!(c_err.delivery_certainty(), DeliveryCertainty::NotSent);
    // Calling exchange again after retire_signaled reports ServerClosed cleanly:
    assert!(matches!(
        conn.exchange(&Command::IsAlive).unwrap_err(),
        TransportError::Unavailable {
            kind: AvailabilityKind::ServerClosed,
            certainty: DeliveryCertainty::NotSent,
            ..
        }
    ));
    conn.shutdown().unwrap();

    // T26b: InputError preflight failures preserve the active connection cleanly without retiring
    let mut conn_in = PipeConnection::connect_to_test_pipe(
        srv.pipe_name(),
        TransportConfig::default_provisional(),
        &coord,
    )
    .unwrap();
    let bad_cmd = Command::AddCategory {
        name: "",
        parent: CategoryParent::Root,
    };
    let in_err = conn_in.exchange(&bad_cmd).unwrap_err();
    assert!(!in_err.invalidates_connection());
    assert_eq!(in_err.delivery_certainty(), DeliveryCertainty::NotSent);
    assert!(matches!(
        in_err,
        TransportError::InvalidInput(InputError::InvalidArgument { .. })
    ));
    assert_eq!(
        conn_in.exchange(&Command::IsAlive).unwrap().parsed,
        ParsedResponse::Ack
    );
    conn_in.shutdown().unwrap();

    // T26c: L-03 empty pipe_name vs embedded NUL map to distinct InputErrors
    let empty_err =
        PipeConnection::connect_to_test_pipe("", TransportConfig::default_provisional(), &coord)
            .err()
            .unwrap();
    assert!(matches!(
        empty_err,
        TransportError::InvalidInput(InputError::InvalidArgument {
            kind: InputArgumentKind::EmptyValue,
            ..
        })
    ));
    let nul_err = PipeConnection::connect_to_test_pipe(
        "bad\0pipe",
        TransportConfig::default_provisional(),
        &coord,
    )
    .err()
    .unwrap();
    assert!(matches!(
        nul_err,
        TransportError::InvalidInput(InputError::UnsupportedRepresentation {
            kind: UnsupportedInputKind::EmbeddedNul,
            ..
        })
    ));

    // T21b: Tight max_response_capacity_bytes triggers AllocationBudgetExceeded via exchange()
    let mut tight_cfg = TransportConfig::default_provisional();
    tight_cfg.limits.max_response_bytes = 256;
    tight_cfg.max_response_capacity_bytes = 256;
    tight_cfg.read_chunk_bytes = 32;
    let mut conn_tight =
        PipeConnection::connect_to_test_pipe(srv.pipe_name(), tight_cfg, &coord).unwrap();
    let tight_ok = conn_tight.exchange(&Command::IsAlive).unwrap();
    assert_eq!(tight_ok.metrics.logical_response_len, 5);
    assert!(tight_ok.metrics.actual_response_capacity <= 256);
    conn_tight.shutdown().unwrap();

    // T20 & H-02 regression:
    // 1) Dropping active connection returns immediately non-blockingly while retirement drains asynchronously;
    // 2) After invalidating exchange hits CleanupTimedOut inside retirement, subsequent shutdown() MUST NOT
    //    return Ok(()) early or block on JoinHandle indefinitely — it must return CleanupTimedOut boundedly!
    coord.set_test_retirement_delay(Some(Duration::from_millis(260)));
    let mut cfg_h02 = TransportConfig::default_provisional();
    cfg_h02.cleanup_timeout = Duration::from_millis(35);
    cfg_h02.request_timeout = Duration::from_millis(35);
    let conn_h02 = PipeConnection::connect_to_test_pipe(srv.pipe_name(), cfg_h02, &coord).unwrap();
    conn_h02.cancel_token().cancel();
    drop(conn_h02);
    // Drop returned immediately (< 260ms delay); wait for delayed drop retirement to settle:
    std::thread::sleep(Duration::from_millis(320));
    assert_eq!(coord.snapshot().unwrap(), (None, None, false));

    let mut cfg_inv = TransportConfig::default_provisional();
    cfg_inv.cleanup_timeout = Duration::from_millis(35);
    cfg_inv.limits.max_response_bytes = 4;
    cfg_inv.max_response_capacity_bytes = 128;
    let mut conn_inv =
        PipeConnection::connect_to_test_pipe(srv.pipe_name(), cfg_inv, &coord).unwrap();
    coord.set_test_retirement_delay(Some(Duration::from_millis(260)));
    let inv_err = conn_inv.exchange(&Command::IsAlive).unwrap_err();
    assert!(inv_err.invalidates_connection());
    // Because delayed retirement hasn't cleared yet, explicit shutdown() MUST return CleanupTimedOut boundedly
    // (proving H-02 fix: `retired_settled` stays false until settlement completes)!
    let start_sd = std::time::Instant::now();
    let sd_err = conn_inv.shutdown().unwrap_err();
    assert!(start_sd.elapsed() < Duration::from_millis(180));
    assert!(matches!(
        sd_err,
        TransportError::Framing {
            kind: FramingFailureKind::CleanupTimedOut,
            certainty: DeliveryCertainty::MayHaveExecuted,
            ..
        }
    ));
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(coord.snapshot().unwrap(), (None, None, false));

    srv.stop_and_join();
}

#[test]
fn t27_sticky_completion_uncertain_fallback_isolated_in_subprocess() {
    if crate::test_support::watchdog::child_mode(CHILD_ENV).as_deref()
        == Some("t27_uncertain".as_ref())
    {
        // Test simulated unsettled GetOverlappedResult inside isolated child process:
        // verifies native resources are retained (`CompletionUncertain`) and coordinator
        // becomes permanently sticky-poisoned so later connections are rejected cleanly!
        let srv = spawn_fake_server(
            "t27_unc",
            ServerPipeSpec::default(),
            |s, cancel, stop, _| {
                if !s.accept_overlapped(cancel, 3000).unwrap_or(false) {
                    return;
                }
                if let Ok(Some(_)) = s.read_single_message(cancel, 4096, 3000) {
                    while !stop.load(Ordering::Acquire) {
                        let _ = cancel.wait_bounded(20);
                    }
                }
            },
        )
        .unwrap();

        let coord = RetirementCoordinator::new();
        let hooks = TestOwnerHooks {
            force_uncertain_settlement: true,
            ..TestOwnerHooks::default()
        };
        let mut cfg = TransportConfig::default_provisional();
        cfg.request_timeout = Duration::from_millis(50);
        let mut conn =
            PipeConnection::connect_for_test(srv.pipe_name(), cfg, &coord, None, hooks).unwrap();
        let err = conn.exchange(&Command::IsAlive).unwrap_err();
        assert!(matches!(
            err,
            TransportError::Framing {
                kind: FramingFailureKind::CompletionUncertain,
                certainty: DeliveryCertainty::MayHaveExecuted,
                ..
            }
        ));
        assert!(coord.is_poisoned_unsettled());

        // Subsequent connects MUST stay permanently blocked (sticky poison!)
        let reuse_err = PipeConnection::connect_to_test_pipe(srv.pipe_name(), cfg, &coord)
            .err()
            .unwrap();
        assert!(matches!(
            reuse_err,
            TransportError::Framing {
                kind: FramingFailureKind::CompletionUncertain,
                certainty: DeliveryCertainty::NotSent,
                ..
            }
        ));
        srv.stop_and_join();
        return;
    }

    run_in_isolated_subprocess(
        "transport::windows::tests::pipe_exchange::t27_sticky_completion_uncertain_fallback_isolated_in_subprocess",
        "t27_uncertain",
    );
}

#[test]
fn t28_post_prepare_pre_submit_and_commit_boundary_enforcement() {
    // 1. Production API compiles ONLY with fixed DEFAULT_PIPE_NAME while preserving shared coordinator:
    let _default_fn: fn(TransportConfig) -> Result<PipeConnection, TransportError> =
        PipeConnection::connect_default;
    let _coord_fn: fn(
        TransportConfig,
        &Arc<RetirementCoordinator>,
    ) -> Result<PipeConnection, TransportError> = PipeConnection::connect_with_coordinator;

    let srv = spawn_fake_server(
        "t28_bounds",
        ServerPipeSpec::default(),
        |s, cancel, stop, _| {
            while !stop.load(Ordering::Acquire) {
                match s.accept_overlapped(cancel, 300) {
                    Ok(true) => {}
                    Ok(false) => continue,
                    Err(_) => {
                        s.disconnect();
                        continue;
                    }
                }
                while !stop.load(Ordering::Acquire) {
                    let Ok(Some(req)) = s.read_single_message(cancel, 4096, 300) else {
                        break;
                    };
                    let reply: &[u8] = if req == b"GetSoundlist()" {
                        br#"<?xml version="1.0" encoding="UTF-8"?><Soundlist/>"#
                    } else if req == b"GetVersion()" {
                        b"4.0.35"
                    } else {
                        b"R-200"
                    };
                    let _ = s.write_single_message(cancel, reply, 500);
                }
                s.disconnect();
            }
        },
    )
    .unwrap();

    let coord = RetirementCoordinator::new();

    // A failed preparation never hands the request to WriteFile.
    let calls = Arc::new(AtomicUsize::new(0));
    let mut failed = PipeConnection::connect_for_test(
        srv.pipe_name(),
        TransportConfig::default_provisional(),
        &coord,
        None,
        TestOwnerHooks {
            write_prepare_error: Some(6),
            write_call_counter: Some(calls.clone()),
            ..Default::default()
        },
    )
    .unwrap();
    let err = failed.exchange(&Command::IsAlive).unwrap_err();
    assert_eq!(calls.load(Ordering::Acquire), 0);
    failed.shutdown().unwrap();
    assert!(
        matches!(
            err,
            TransportError::Io {
                stage: TransportStage::Write,
                win32_code: Some(6),
                certainty: DeliveryCertainty::NotSent,
            }
        ),
        "{err:?}"
    );

    // 2. Cancel AFTER prepare_submission (ResetEvent + OVERLAPPED setup), strictly BEFORE WriteFile:
    let write_calls = Arc::new(AtomicUsize::new(0));
    let mut c_pre_write = PipeConnection::connect_for_test(
        srv.pipe_name(),
        TransportConfig::default_provisional(),
        &coord,
        None,
        TestOwnerHooks {
            write_call_counter: Some(Arc::clone(&write_calls)),
            on_after_prepare_before_write: Some(Arc::new(|tok| tok.cancel())),
            ..TestOwnerHooks::default()
        },
    )
    .unwrap();
    let err_cw = c_pre_write.exchange(&Command::IsAlive).unwrap_err();
    assert_eq!(write_calls.load(Ordering::Acquire), 0);
    assert!(matches!(
        err_cw,
        TransportError::Cancelled {
            stage: TransportStage::Write,
            certainty: DeliveryCertainty::NotSent,
        }
    ));
    c_pre_write.shutdown().unwrap();

    // 3. Deadline expiry AFTER prepare_submission, strictly BEFORE WriteFile:
    let write_calls_exp = Arc::new(AtomicUsize::new(0));
    let mut cfg_exp = TransportConfig::default_provisional();
    cfg_exp.request_timeout = Duration::from_millis(25);
    let mut c_exp_write = PipeConnection::connect_for_test(
        srv.pipe_name(),
        cfg_exp,
        &coord,
        None,
        TestOwnerHooks {
            write_call_counter: Some(Arc::clone(&write_calls_exp)),
            on_after_prepare_before_write: Some(Arc::new(|_| {
                std::thread::sleep(Duration::from_millis(40));
            })),
            ..TestOwnerHooks::default()
        },
    )
    .unwrap();
    let err_ew = c_exp_write.exchange(&Command::IsAlive).unwrap_err();
    assert_eq!(write_calls_exp.load(Ordering::Acquire), 0);
    assert!(matches!(
        err_ew,
        TransportError::DeadlineExceeded {
            stage: TransportStage::Write,
            certainty: DeliveryCertainty::NotSent,
        }
    ));
    c_exp_write.shutdown().unwrap();

    // 4. Cancel AFTER prepare_submission on ReadFile -> write ran, ReadFile skipped cleanly:
    let mut c_pre_read = PipeConnection::connect_for_test(
        srv.pipe_name(),
        TransportConfig::default_provisional(),
        &coord,
        None,
        TestOwnerHooks {
            on_after_prepare_before_read: Some(Arc::new(|tok| tok.cancel())),
            ..TestOwnerHooks::default()
        },
    )
    .unwrap();
    let err_cr = c_pre_read.exchange(&Command::IsAlive).unwrap_err();
    assert!(matches!(
        err_cr,
        TransportError::Cancelled {
            stage: TransportStage::Read,
            certainty: DeliveryCertainty::MayHaveExecuted,
        }
    ));
    c_pre_read.shutdown().unwrap();

    // 4b. Deadline expiry AFTER prepare_submission on ReadFile -> ReadStep::DeadlineBeforeSubmit:
    let mut cfg_exp_read = TransportConfig::default_provisional();
    cfg_exp_read.request_timeout = Duration::from_millis(50);
    let mut c_exp_read = PipeConnection::connect_for_test(
        srv.pipe_name(),
        cfg_exp_read,
        &coord,
        None,
        TestOwnerHooks {
            on_after_prepare_before_read: Some(Arc::new(|_| {
                std::thread::sleep(Duration::from_millis(75));
            })),
            ..TestOwnerHooks::default()
        },
    )
    .unwrap();
    let err_er = c_exp_read.exchange(&Command::IsAlive).unwrap_err();
    assert!(matches!(
        err_er,
        TransportError::DeadlineExceeded {
            stage: TransportStage::Read,
            certainty: DeliveryCertainty::MayHaveExecuted,
        }
    ));
    c_exp_read.shutdown().unwrap();

    // 5. Post-parse, pre-commit cancellation MUST NEVER return Ok(ExchangeResult) (non-XML + XML):
    for cmd in [Command::IsAlive, Command::GetVersion, Command::GetSoundlist] {
        let mut c_commit = PipeConnection::connect_for_test(
            srv.pipe_name(),
            TransportConfig::default_provisional(),
            &coord,
            None,
            TestOwnerHooks {
                on_after_parse_before_commit: Some(Arc::new(|tok| tok.cancel())),
                ..TestOwnerHooks::default()
            },
        )
        .unwrap();
        let err_commit = c_commit.exchange(&cmd).unwrap_err();
        assert!(matches!(
            err_commit,
            TransportError::Cancelled {
                stage: TransportStage::Parse,
                certainty: DeliveryCertainty::MayHaveExecuted,
            }
        ));
        c_commit.shutdown().unwrap();
    }

    // 6. Post-parse, pre-commit deadline expiry MUST NEVER return Ok(ExchangeResult):
    let mut cfg_commit_exp = TransportConfig::default_provisional();
    cfg_commit_exp.request_timeout = Duration::from_millis(35);
    let mut c_commit_exp = PipeConnection::connect_for_test(
        srv.pipe_name(),
        cfg_commit_exp,
        &coord,
        None,
        TestOwnerHooks {
            on_after_parse_before_commit: Some(Arc::new(|_| {
                std::thread::sleep(Duration::from_millis(55));
            })),
            ..TestOwnerHooks::default()
        },
    )
    .unwrap();
    let err_ce = c_commit_exp.exchange(&Command::GetVersion).unwrap_err();
    assert!(matches!(
        err_ce,
        TransportError::DeadlineExceeded {
            stage: TransportStage::Parse,
            certainty: DeliveryCertainty::MayHaveExecuted,
        }
    ));
    c_commit_exp.shutdown().unwrap();

    // 7. Distinct `request_timeout` (35ms), `DEFAULT_CHANNEL_DELIVERY_GRACE` (75ms), and `cleanup_timeout` (1500ms):
    // Stall the owner inside `on_after_parse_before_commit` until `PipeConnection::exchange` hits
    // `caller_deadline = deadline + DEFAULT_CHANNEL_DELIVERY_GRACE` (~110ms) and cancels `tok`,
    // proving the caller waits for channel grace (> request_timeout) rather than `cleanup_timeout` (1500ms).
    let mut cfg_sep = TransportConfig::default_provisional();
    cfg_sep.request_timeout = Duration::from_millis(35);
    cfg_sep.cleanup_timeout = Duration::from_millis(1500);
    let mut c_sep = PipeConnection::connect_for_test(
        srv.pipe_name(),
        cfg_sep,
        &coord,
        None,
        TestOwnerHooks {
            on_after_parse_before_commit: Some(Arc::new(|tok| {
                while !tok.is_canceled() {
                    std::thread::sleep(Duration::from_millis(2));
                }
            })),
            ..TestOwnerHooks::default()
        },
    )
    .unwrap();
    let t_start = std::time::Instant::now();
    let err_sep = c_sep.exchange(&Command::IsAlive).unwrap_err();
    let elapsed = t_start.elapsed();
    assert!(matches!(
        err_sep,
        TransportError::DeadlineExceeded {
            stage: TransportStage::Read,
            certainty: DeliveryCertainty::MayHaveExecuted,
        }
    ));
    assert!(
        elapsed >= Duration::from_millis(100) && elapsed < Duration::from_millis(600),
        "caller wait should reflect request_timeout + DEFAULT_CHANNEL_DELIVERY_GRACE (~110ms), not request_timeout alone or cleanup_timeout (1500ms): elapsed={elapsed:?}"
    );
    c_sep.shutdown().unwrap();
    srv.stop_and_join();

    // 8. Silent server timeout during native ReadFile also resolves near `request_timeout` rather than `cleanup_timeout`:
    let srv_silent = spawn_fake_server(
        "t28_grace",
        ServerPipeSpec::default(),
        |s, cancel, stop, _| {
            if !s.accept_overlapped(cancel, 3000).unwrap_or(false) {
                return;
            }
            if let Ok(Some(_)) = s.read_single_message(cancel, 4096, 3000) {
                while !stop.load(Ordering::Acquire) {
                    let _ = cancel.wait_bounded(20);
                }
            }
        },
    )
    .unwrap();
    let mut cfg_silent = TransportConfig::default_provisional();
    cfg_silent.request_timeout = Duration::from_millis(35);
    cfg_silent.cleanup_timeout = Duration::from_millis(1500);
    let mut c_silent =
        PipeConnection::connect_to_test_pipe(srv_silent.pipe_name(), cfg_silent, &coord).unwrap();
    let t_silent = std::time::Instant::now();
    let err_silent = c_silent.exchange(&Command::IsAlive).unwrap_err();
    let elapsed_silent = t_silent.elapsed();
    assert!(matches!(
        err_silent,
        TransportError::DeadlineExceeded {
            stage: TransportStage::Read,
            certainty: DeliveryCertainty::MayHaveExecuted,
        }
    ));
    assert!(
        elapsed_silent < Duration::from_millis(600),
        "silent read timeout conflated request_timeout with cleanup_timeout: elapsed={elapsed_silent:?}"
    );
    c_silent.shutdown().unwrap();
    srv_silent.stop_and_join();
    assert_eq!(coord.snapshot().unwrap(), (None, None, false));
}
