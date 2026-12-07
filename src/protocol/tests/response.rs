use core::ops::ControlFlow;
use core::time::Duration;

use crate::error::{
    ApplicationStatus, ApplicationStatusKind, InvalidStatusKind, MalformedKind, ProtocolError,
    UnknownValueKind,
};
use crate::model::{
    PlayStatus, PlaybackTime, ProductVersion, RecordingPeak, RecordingTime, RemoteControlVersion,
    Volume,
};
use crate::protocol::command::{COMMAND_DESCRIPTORS, CommandId, ResponseShape};
use crate::protocol::limits::ProtocolLimits;
use crate::protocol::response::{ParsedResponse, parse_response, parse_response_with_control};
use crate::protocol::xml::FnControl;

#[test]
fn all_40_ack_commands_parse_r200_and_reject_invalid_statuses() {
    let limits = ProtocolLimits::default_provisional();
    let ack_ids: Vec<CommandId> = COMMAND_DESCRIPTORS
        .iter()
        .filter(|d| d.response_shape == ResponseShape::Ack)
        .map(|d| d.id)
        .collect();
    assert_eq!(ack_ids.len(), 40);

    for id in ack_ids {
        assert_eq!(
            parse_response(id, b"R-200", &limits),
            Ok(ParsedResponse::Ack)
        );
        assert_eq!(
            parse_response(id, b"R-404", &limits),
            Err(ProtocolError::ApplicationRejected {
                command: id.descriptor().wire_name,
                status: ApplicationStatus::new(404),
            })
        );
        assert_eq!(
            parse_response(id, b"R-404: Command not found.", &limits),
            Err(ProtocolError::ApplicationRejected {
                command: id.descriptor().wire_name,
                status: ApplicationStatus::new(404),
            })
        );
        assert_eq!(
            parse_response(id, b"R-2000", &limits),
            Err(ProtocolError::InvalidStatus {
                command: id.descriptor().wire_name,
                kind: InvalidStatusKind::MalformedCode,
            })
        );
        assert_eq!(
            parse_response(id, b"R-200 extra", &limits),
            Err(ProtocolError::InvalidStatus {
                command: id.descriptor().wire_name,
                kind: InvalidStatusKind::UnexpectedSuffix,
            })
        );
        assert_eq!(
            parse_response(id, b"Ready", &limits),
            Err(ProtocolError::InvalidStatus {
                command: id.descriptor().wire_name,
                kind: InvalidStatusKind::MalformedCode,
            })
        );
        assert_eq!(
            parse_response(id, b"", &limits),
            Err(ProtocolError::MalformedResponse {
                command: id.descriptor().wire_name,
                kind: MalformedKind::EmptyResponse,
            })
        );
    }

    let status = ApplicationStatus::new(404);
    assert_eq!(status.code(), 404);
    assert_eq!(status.kind(), ApplicationStatusKind::Unknown);
    assert_eq!(
        ApplicationStatus::new(418).kind(),
        ApplicationStatusKind::Unknown
    );
    let rejected_display = format!(
        "{}",
        ProtocolError::ApplicationRejected {
            command: "DoPlaySound",
            status,
        }
    );
    assert!(rejected_display.contains("R-404"));
    assert!(rejected_display.contains("unverified application status"));
}

#[test]
fn u18_sound_file_count_and_numeric_overflow_checks() {
    let limits = ProtocolLimits::default_provisional();
    assert_eq!(
        parse_response(CommandId::Rc18, b"0", &limits),
        Ok(ParsedResponse::UnsignedU64(0))
    );
    assert_eq!(
        parse_response(CommandId::Rc18, b"18446744073709551615", &limits),
        Ok(ParsedResponse::UnsignedU64(u64::MAX))
    );
    assert_eq!(
        parse_response(CommandId::Rc18, b"18446744073709551616", &limits),
        Err(ProtocolError::MalformedResponse {
            command: "GetSoundFileCount",
            kind: MalformedKind::IntegerOverflow,
        })
    );
    for invalid in [b"-1".as_slice(), b"+5", b"12abc", b"12 ", b" 12"] {
        assert_eq!(
            parse_response(CommandId::Rc18, invalid, &limits),
            Err(ProtocolError::MalformedResponse {
                command: "GetSoundFileCount",
                kind: MalformedKind::InvalidInteger,
            })
        );
    }
    assert_eq!(
        parse_response(CommandId::Rc18, b"R-200", &limits),
        Err(ProtocolError::MalformedResponse {
            command: "GetSoundFileCount",
            kind: MalformedKind::UnexpectedStatusReply,
        })
    );
}

#[test]
fn u19_to_u22_time_and_peak_do_not_infer_idle_sentinels() {
    let limits = ProtocolLimits::default_provisional();

    // Playback position/duration & recording position (RC-19, RC-20, RC-21)
    assert_eq!(
        parse_response(CommandId::Rc19, b"0", &limits),
        Ok(ParsedResponse::PlaybackTime(PlaybackTime::from_millis(0)))
    );
    assert_eq!(
        parse_response(CommandId::Rc20, b"9223372036854775807", &limits),
        Ok(ParsedResponse::PlaybackTime(PlaybackTime::from_millis(
            i64::MAX as u64
        )))
    );
    assert_eq!(
        PlaybackTime::from_millis(1500).as_duration(),
        Duration::from_millis(1500)
    );
    let rec_time = RecordingTime::from_millis(420);
    assert_eq!(rec_time.as_duration(), Duration::from_millis(420));
    assert_eq!(
        parse_response(CommandId::Rc21, b"420", &limits),
        Ok(ParsedResponse::RecordingTime(rec_time))
    );

    // Negative values must not silently become Duration::ZERO or assumed idle sentinel
    for id in [CommandId::Rc19, CommandId::Rc20, CommandId::Rc21] {
        assert_eq!(
            parse_response(id, b"-1", &limits),
            Err(ProtocolError::UnknownValue {
                command: id.descriptor().wire_name,
                kind: UnknownValueKind::NegativeTimeReading,
            })
        );
        assert_eq!(
            parse_response(id, b"9223372036854775808", &limits),
            Err(ProtocolError::MalformedResponse {
                command: id.descriptor().wire_name,
                kind: MalformedKind::IntegerOverflow,
            })
        );
        assert_eq!(
            parse_response(id, b"+100", &limits),
            Err(ProtocolError::MalformedResponse {
                command: id.descriptor().wire_name,
                kind: MalformedKind::InvalidInteger,
            })
        );
    }

    // Recording peak (RC-22) preserves signed i64 domain without inventing units
    assert_eq!(RecordingPeak::from_raw(-1).raw(), -1);
    assert_eq!(
        parse_response(CommandId::Rc22, b"-1", &limits),
        Ok(ParsedResponse::RecordingPeak(RecordingPeak::from_raw(-1)))
    );
    assert_eq!(
        parse_response(CommandId::Rc22, b"100", &limits),
        Ok(ParsedResponse::RecordingPeak(RecordingPeak::from_raw(100)))
    );
    assert_eq!(
        parse_response(CommandId::Rc22, b"-9223372036854775809", &limits),
        Err(ProtocolError::MalformedResponse {
            command: "GetRecordingPeak",
            kind: MalformedKind::IntegerOverflow,
        })
    );
}

#[test]
fn u26_u27_free_text_preserves_empty_and_r_initial_text_but_flags_status_ambiguity() {
    let limits = ProtocolLimits::default_provisional();

    for id in [CommandId::Rc26, CommandId::Rc27] {
        assert_eq!(
            parse_response(id, b"", &limits),
            Ok(ParsedResponse::FreeText(String::new()))
        );
        assert_eq!(
            parse_response(id, b"Ready", &limits),
            Ok(ParsedResponse::FreeText("Ready".to_owned()))
        );
        assert_eq!(
            parse_response(id, b"Recording...", &limits),
            Ok(ParsedResponse::FreeText("Recording...".to_owned()))
        );
        assert_eq!(
            parse_response(id, b"R-1", &limits),
            Ok(ParsedResponse::FreeText("R-1".to_owned()))
        );
        assert_eq!(
            parse_response(id, b"R-2000", &limits),
            Ok(ParsedResponse::FreeText("R-2000".to_owned()))
        );
        assert_eq!(
            parse_response(id, b"R-404-remix", &limits),
            Ok(ParsedResponse::FreeText("R-404-remix".to_owned()))
        );

        for ambiguous in [
            b"R-200".as_slice(),
            b"R-404",
            b"R-404: Command not found.",
            b"R-500 Internal",
        ] {
            assert_eq!(
                parse_response(id, ambiguous, &limits),
                Err(ProtocolError::AmbiguousResponse {
                    command: id.descriptor().wire_name,
                })
            );
        }
    }
}

#[test]
fn u28_play_status_does_not_map_unknown_to_stopped() {
    let limits = ProtocolLimits::default_provisional();

    assert_eq!(
        parse_response(CommandId::Rc28, b"STOPPED", &limits),
        Ok(ParsedResponse::PlayStatus(PlayStatus::Stopped))
    );
    assert_eq!(
        parse_response(CommandId::Rc28, b"PLAYING", &limits),
        Ok(ParsedResponse::PlayStatus(PlayStatus::Playing))
    );
    assert_eq!(
        parse_response(CommandId::Rc28, b"PAUSED", &limits),
        Ok(ParsedResponse::PlayStatus(PlayStatus::Paused))
    );
    assert_eq!(
        parse_response(CommandId::Rc28, b"SEEKING", &limits),
        Ok(ParsedResponse::PlayStatus(PlayStatus::Seeking))
    );

    for unknown in [
        b"PAUSING".as_slice(),
        b"stopped",
        b"STOPPED\n",
        b"Ready",
        b"UNKNOWN",
    ] {
        assert_eq!(
            parse_response(CommandId::Rc28, unknown, &limits),
            Err(ProtocolError::UnknownValue {
                command: "GetPlayStatus",
                kind: UnknownValueKind::PlayStatus,
            })
        );
    }
}

#[test]
fn u29_u30_versions_and_u37_u38_u58_volume_and_flags() {
    let limits = ProtocolLimits::default_provisional();

    let pv = ProductVersion::new("4.0.35".to_owned());
    assert_eq!(pv.as_str(), "4.0.35");
    assert_eq!(
        parse_response(CommandId::Rc29, b"4.0.35", &limits),
        Ok(ParsedResponse::ProductVersion(pv))
    );
    assert_eq!(
        parse_response(CommandId::Rc29, b"nodigits", &limits),
        Err(ProtocolError::MalformedResponse {
            command: "GetVersion",
            kind: MalformedKind::InvalidVersionFormat,
        })
    );

    let rcv = RemoteControlVersion::new(1, 1, 2);
    assert_eq!((rcv.major(), rcv.minor(), rcv.patch()), (1, 1, 2));
    assert_eq!(
        parse_response(CommandId::Rc30, b"1.1.2", &limits),
        Ok(ParsedResponse::RemoteControlVersion(rcv))
    );
    for bad_rc in [
        b"1.1".as_slice(),
        b"1.1.2.3",
        b"1.1.a",
        b"+1.1.2",
        b"65536.0.0",
    ] {
        assert_eq!(
            parse_response(CommandId::Rc30, bad_rc, &limits),
            Err(ProtocolError::MalformedResponse {
                command: "GetRemoteControlVersion",
                kind: MalformedKind::InvalidVersionFormat,
            })
        );
    }

    assert_eq!(
        parse_response(CommandId::Rc37, b"0", &limits),
        Ok(ParsedResponse::Volume(Volume::MIN))
    );
    assert_eq!(
        parse_response(CommandId::Rc37, b"100", &limits),
        Ok(ParsedResponse::Volume(Volume::MAX))
    );
    for bad_vol in [b"-1".as_slice(), b"101"] {
        assert_eq!(
            parse_response(CommandId::Rc37, bad_vol, &limits),
            Err(ProtocolError::MalformedResponse {
                command: "GetVolume",
                kind: MalformedKind::NumericOutOfRange,
            })
        );
    }

    // Numeric flags (RC-38, RC-58): only "1" and provisional "0"; never infer other ints as false
    for id in [CommandId::Rc38, CommandId::Rc58] {
        assert_eq!(
            parse_response(id, b"1", &limits),
            Ok(ParsedResponse::Flag(true))
        );
        assert_eq!(
            parse_response(id, b"0", &limits),
            Ok(ParsedResponse::Flag(false))
        );
        for unknown_flag in [b"-1".as_slice(), b"2", b"01", b"00"] {
            assert_eq!(
                parse_response(id, unknown_flag, &limits),
                Err(ProtocolError::UnknownValue {
                    command: id.descriptor().wire_name,
                    kind: UnknownValueKind::NumericFlag,
                })
            );
        }
        assert_eq!(
            parse_response(id, b"true", &limits),
            Err(ProtocolError::MalformedResponse {
                command: id.descriptor().wire_name,
                kind: MalformedKind::InvalidInteger,
            })
        );
    }
}

#[test]
fn speaker_volume_replies_preserve_adjacent_integers_without_rounding() {
    let limits = ProtocolLimits::default_provisional();
    assert_eq!(
        parse_response(CommandId::Rc39, b"R-200", &limits),
        Ok(ParsedResponse::Ack)
    );
    for value in [36, 37, 38] {
        assert_eq!(
            parse_response(CommandId::Rc37, value.to_string().as_bytes(), &limits),
            Ok(ParsedResponse::Volume(Volume::new(value).unwrap()))
        );
    }
    for fractional in [b"36.999".as_slice(), b"37.0", b"37.001"] {
        assert_eq!(
            parse_response(CommandId::Rc37, fractional, &limits),
            Err(ProtocolError::MalformedResponse {
                command: "GetVolume",
                kind: MalformedKind::InvalidInteger,
            })
        );
    }
}

#[test]
fn response_encoding_and_size_cap_boundaries() {
    let mut limits = ProtocolLimits::default_provisional();
    limits.max_response_bytes = 16;

    assert_eq!(
        parse_response(CommandId::Rc26, b"123456789012345", &limits),
        Ok(ParsedResponse::FreeText("123456789012345".to_owned()))
    );
    assert_eq!(
        parse_response(CommandId::Rc26, b"1234567890123456", &limits),
        Ok(ParsedResponse::FreeText("1234567890123456".to_owned()))
    );
    assert_eq!(
        parse_response(CommandId::Rc26, b"12345678901234567", &limits),
        Err(ProtocolError::ResponseTooLarge {
            actual_bytes: 17,
            max_bytes: 16,
            command: "GetTitleText",
        })
    );

    // Invalid UTF-8 rejected with exact byte offset
    assert_eq!(
        parse_response(CommandId::Rc26, b"ok-\xff-tail", &limits),
        Err(ProtocolError::InvalidEncoding {
            command: "GetTitleText",
            valid_up_to: 3,
        })
    );
}

#[test]
fn status_token_boundaries_and_non_ack_status_rejection() {
    let limits = ProtocolLimits::default_provisional();

    // Status token boundary checks on Ack
    assert!(matches!(
        parse_response(CommandId::Rc01, b"R-100", &limits),
        Err(ProtocolError::ApplicationRejected { .. })
    ));
    assert!(matches!(
        parse_response(CommandId::Rc01, b"R-599", &limits),
        Err(ProtocolError::ApplicationRejected { .. })
    ));
    for malformed in [
        b"R-".as_slice(),
        b"R-099",
        b"R-600",
        b"R-200:",
        b"r-200",
        b"R-404:",
        b"R-404 ",
        b"R-404:   ",
    ] {
        assert!(
            matches!(
                parse_response(CommandId::Rc01, malformed, &limits),
                Err(ProtocolError::InvalidStatus { .. })
            ),
            "expected InvalidStatus for {:?}",
            String::from_utf8_lossy(malformed)
        );
    }

    // Status tokens on non-Ack commands (XML, enum, versions, numeric flags)
    for id in [
        CommandId::Rc18,
        CommandId::Rc23,
        CommandId::Rc28,
        CommandId::Rc29,
        CommandId::Rc30,
        CommandId::Rc38,
        CommandId::Rc53,
        CommandId::Rc54,
        CommandId::Rc58,
    ] {
        assert_eq!(
            parse_response(id, b"R-200", &limits),
            Err(ProtocolError::MalformedResponse {
                command: id.descriptor().wire_name,
                kind: MalformedKind::UnexpectedStatusReply,
            })
        );
        assert_eq!(
            parse_response(id, b"R-404", &limits),
            Err(ProtocolError::ApplicationRejected {
                command: id.descriptor().wire_name,
                status: ApplicationStatus::new(404),
            })
        );
        assert_eq!(
            parse_response(id, b"", &limits),
            Err(ProtocolError::MalformedResponse {
                command: id.descriptor().wire_name,
                kind: MalformedKind::EmptyResponse,
            })
        );
    }

    // ProductVersion 64 vs 65 byte boundary and line-separator rejection
    let pv_64 = format!("4.{}", "0".repeat(62));
    assert_eq!(pv_64.len(), 64);
    assert!(parse_response(CommandId::Rc29, pv_64.as_bytes(), &limits).is_ok());

    let pv_65 = format!("4.{}", "0".repeat(63));
    assert_eq!(pv_65.len(), 65);
    assert_eq!(
        parse_response(CommandId::Rc29, pv_65.as_bytes(), &limits),
        Err(ProtocolError::MalformedResponse {
            command: "GetVersion",
            kind: MalformedKind::InvalidVersionFormat,
        })
    );
    assert_eq!(
        parse_response(CommandId::Rc29, "4.0\u{2028}1".as_bytes(), &limits),
        Err(ProtocolError::MalformedResponse {
            command: "GetVersion",
            kind: MalformedKind::InvalidVersionFormat,
        })
    );

    // FreeText edges (R-099 / R-600 are non-status, R-404\t is status-shaped)
    assert_eq!(
        parse_response(CommandId::Rc26, b"R-099", &limits),
        Ok(ParsedResponse::FreeText("R-099".to_owned()))
    );
    assert_eq!(
        parse_response(CommandId::Rc26, b"R-600", &limits),
        Ok(ParsedResponse::FreeText("R-600".to_owned()))
    );
    assert_eq!(
        parse_response(CommandId::Rc26, b"R-404\tmsg", &limits),
        Err(ProtocolError::AmbiguousResponse {
            command: "GetTitleText",
        })
    );

    // RecordingPeak i64::MIN / i64::MAX
    assert_eq!(
        parse_response(CommandId::Rc22, i64::MIN.to_string().as_bytes(), &limits),
        Ok(ParsedResponse::RecordingPeak(RecordingPeak::from_raw(
            i64::MIN
        )))
    );
    assert_eq!(
        parse_response(CommandId::Rc22, i64::MAX.to_string().as_bytes(), &limits),
        Ok(ParsedResponse::RecordingPeak(RecordingPeak::from_raw(
            i64::MAX
        )))
    );
}

#[test]
fn non_xml_shapes_check_cooperative_control_before_and_after_parsing() {
    let limits = ProtocolLimits::default_provisional();
    let cases = [
        (CommandId::Rc41, b"R-200".as_slice()),
        (CommandId::Rc29, b"4.0.35".as_slice()),
        (CommandId::Rc26, b"Track Title".as_slice()),
        (CommandId::Rc38, b"1".as_slice()),
        (CommandId::Rc37, b"75".as_slice()),
    ];

    for (id, payload) in cases {
        let mut break_immediately = FnControl(|| ControlFlow::Break(()));
        assert_eq!(
            parse_response_with_control(id, payload, &limits, &mut break_immediately),
            Err(ProtocolError::DeadlineExceeded {
                command: id.descriptor().wire_name,
                events_processed: 0,
            })
        );

        let mut checks = 0usize;
        let mut break_after_decode = FnControl(|| {
            checks += 1;
            if checks >= 2 {
                ControlFlow::Break(())
            } else {
                ControlFlow::Continue(())
            }
        });
        assert_eq!(
            parse_response_with_control(id, payload, &limits, &mut break_after_decode),
            Err(ProtocolError::DeadlineExceeded {
                command: id.descriptor().wire_name,
                events_processed: 0,
            })
        );
        assert!(checks >= 2);
    }
}
