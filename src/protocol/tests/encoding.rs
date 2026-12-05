use std::path::Path;

use crate::error::{InputArgumentKind, InputError, UnsupportedInputKind};
use crate::model::{
    CategoryFields, CategoryIndex, CategoryParent, CategoryPosition, CategorySelector,
    MillisecondOffset, OutputLines, RemovalMode, SeekPosition, SoundIndex, SoundRange, SoundRow,
    Volume,
};
use crate::protocol::command::{Command, CommandId};
use crate::protocol::encode::{encode_command, encode_command_into, preflight_encoded_len};
use crate::protocol::limits::ProtocolLimits;

fn assert_wire(expected_id: CommandId, cmd: &Command<'_>, expected_wire: &str) {
    let limits = ProtocolLimits::default_provisional();
    assert_eq!(cmd.id(), expected_id);
    let preflight = preflight_encoded_len(cmd, &limits).expect("preflight must succeed");
    let encoded = encode_command(cmd, &limits).expect("encode must succeed");
    assert_eq!(preflight, encoded.len(), "preflight length mismatch");
    assert_eq!(
        std::str::from_utf8(&encoded).expect("wire is UTF-8"),
        expected_wire
    );

    let mut reused = Vec::from(b"prefix:".as_slice());
    let appended =
        encode_command_into(cmd, &limits, &mut reused).expect("encode_into must succeed");
    assert_eq!(appended, encoded.len());
    assert_eq!(&reused[b"prefix:".len()..], encoded.as_slice());
}

#[test]
fn u01_to_u58_exact_reference_fixtures() {
    let p_simple = Path::new(r"C:\mysounds\sound.mp3");
    let p_unicode = Path::new(r"D:\Audio Clips\café 日本語 🎵.flac");

    // U-01 .. U-17
    assert_wire(
        CommandId::Rc01,
        &Command::PlaySound(SoundIndex::new(15).unwrap()),
        "DoPlaySound(15)",
    );
    assert_wire(
        CommandId::Rc02,
        &Command::PlaySoundOn {
            index: SoundIndex::new(2).unwrap(),
            lines: OutputLines::SPEAKERS,
        },
        "DoPlaySound(2, true, false)",
    );
    assert_wire(
        CommandId::Rc03,
        &Command::PlayPreviousSound,
        "DoPlayPreviousSound()",
    );
    assert_wire(
        CommandId::Rc04,
        &Command::PlayNextSound,
        "DoPlayNextSound()",
    );
    assert_wire(CommandId::Rc05, &Command::StopSound, "DoStopSound()");
    assert_wire(CommandId::Rc06, &Command::TogglePause, "DoTogglePause()");
    assert_wire(
        CommandId::Rc07,
        &Command::JumpMs(MillisecondOffset::from_millis(-100)),
        "DoJumpMs(-100)",
    );
    assert_wire(
        CommandId::Rc08,
        &Command::SeekMs(SeekPosition::from_millis(5000).unwrap()),
        "DoSeekMs(5000)",
    );
    assert_wire(
        CommandId::Rc09,
        &Command::StartRecording,
        "DoStartRecording()",
    );
    assert_wire(
        CommandId::Rc10,
        &Command::StopRecording,
        "DoStopRecording()",
    );
    assert_wire(
        CommandId::Rc11,
        &Command::Search { term: "airhorn" },
        r#"DoSearch("airhorn")"#,
    );
    assert_wire(CommandId::Rc12, &Command::ResetSearch, "DoResetSearch()");
    assert_wire(
        CommandId::Rc13,
        &Command::SelectPreviousHit,
        "DoSelectPreviousHit()",
    );
    assert_wire(
        CommandId::Rc14,
        &Command::SelectNextHit,
        "DoSelectNextHit()",
    );
    assert_wire(
        CommandId::Rc15,
        &Command::SelectRow(SoundRow::new(0).unwrap()),
        "DoSelectIndex(0)",
    );
    assert_wire(CommandId::Rc16, &Command::ScrollBy(-2), "DoScrollBy(-2)");
    assert_wire(
        CommandId::Rc17,
        &Command::ScrollTo(SoundRow::new(7).unwrap()),
        "DoScrollTo(7)",
    );

    // U-18 .. U-30
    assert_wire(
        CommandId::Rc18,
        &Command::GetSoundFileCount,
        "GetSoundFileCount()",
    );
    assert_wire(
        CommandId::Rc19,
        &Command::GetPlaybackPositionInMs,
        "GetPlaybackPositionInMs()",
    );
    assert_wire(
        CommandId::Rc20,
        &Command::GetPlaybackDurationInMs,
        "GetPlaybackDurationInMs()",
    );
    assert_wire(
        CommandId::Rc21,
        &Command::GetRecordingPositionInMs,
        "GetRecordingPositionInMs()",
    );
    assert_wire(
        CommandId::Rc22,
        &Command::GetRecordingPeak,
        "GetRecordingPeak()",
    );
    assert_wire(CommandId::Rc23, &Command::GetSoundlist, "GetSoundlist()");
    assert_wire(
        CommandId::Rc24,
        &Command::GetSoundlistFrom(SoundIndex::new(2).unwrap()),
        "GetSoundlist(2)",
    );
    // Crucial vendor quirk: SoundpadRemoteControl.java omits space after comma on GetSoundlist(from,to)
    assert_wire(
        CommandId::Rc25,
        &Command::GetSoundlistRange(
            SoundRange::new(SoundIndex::new(2).unwrap(), SoundIndex::new(3).unwrap()).unwrap(),
        ),
        "GetSoundlist(2,3)",
    );
    assert_wire(CommandId::Rc26, &Command::GetTitleText, "GetTitleText()");
    assert_wire(
        CommandId::Rc27,
        &Command::GetStatusBarText,
        "GetStatusBarText()",
    );
    assert_wire(CommandId::Rc28, &Command::GetPlayStatus, "GetPlayStatus()");
    assert_wire(CommandId::Rc29, &Command::GetVersion, "GetVersion()");
    assert_wire(
        CommandId::Rc30,
        &Command::GetRemoteControlVersion,
        "GetRemoteControlVersion()",
    );

    // U-31 .. U-41
    assert_wire(
        CommandId::Rc31,
        &Command::AddSound { path: p_simple },
        r#"DoAddSound("C:\mysounds\sound.mp3")"#,
    );
    assert_wire(
        CommandId::Rc32,
        &Command::AddSoundAt {
            path: p_unicode,
            index: SoundIndex::new(4).unwrap(),
        },
        r#"DoAddSound("D:\Audio Clips\café 日本語 🎵.flac", 4)"#,
    );
    assert_wire(
        CommandId::Rc33,
        &Command::RemoveSelectedEntries(RemovalMode::ListOnly),
        "DoRemoveSelectedEntries(false)",
    );
    assert_wire(CommandId::Rc34, &Command::Undo, "DoUndo()");
    assert_wire(CommandId::Rc35, &Command::Redo, "DoRedo()");
    assert_wire(
        CommandId::Rc36,
        &Command::SaveSoundlist,
        "DoSaveSoundlist()",
    );
    assert_wire(CommandId::Rc37, &Command::GetVolume, "GetVolume()");
    assert_wire(CommandId::Rc38, &Command::IsMuted, "IsMuted()");
    assert_wire(
        CommandId::Rc39,
        &Command::SetVolume(Volume::new(37).unwrap()),
        "SetVolume(37)",
    );
    assert_wire(CommandId::Rc40, &Command::ToggleMute, "DoToggleMute()");
    assert_wire(CommandId::Rc41, &Command::IsAlive, "IsAlive()");

    // U-42 .. U-58
    assert_wire(
        CommandId::Rc42,
        &Command::PlaySelectedSound,
        "DoPlaySelectedSound()",
    );
    assert_wire(
        CommandId::Rc43,
        &Command::PlayCurrentSoundAgain,
        "DoPlayCurrentSoundAgain()",
    );
    assert_wire(
        CommandId::Rc44,
        &Command::PlayPreviouslyPlayedSound,
        "DoPlayPreviouslyPlayedSound()",
    );
    assert_wire(
        CommandId::Rc45,
        &Command::AddCategory {
            name: "Memes",
            parent: CategoryParent::Root,
        },
        r#"DoAddCategory("Memes", -1)"#,
    );
    assert_wire(
        CommandId::Rc46,
        &Command::AddSoundInCategory {
            path: p_simple,
            category: CategoryIndex::new(3).unwrap(),
            position: CategoryPosition::new(1).unwrap(),
        },
        r#"DoAddSound("C:\mysounds\sound.mp3", 3, 1)"#,
    );
    assert_wire(
        CommandId::Rc47,
        &Command::StartRecordingSpeakers,
        "DoStartRecordingSpeakers()",
    );
    assert_wire(
        CommandId::Rc48,
        &Command::StartRecordingMicrophone,
        "DoStartRecordingMicrophone()",
    );
    assert_wire(
        CommandId::Rc49,
        &Command::SelectCategory(CategoryIndex::new(2).unwrap()),
        "DoSelectCategory(2)",
    );
    assert_wire(
        CommandId::Rc50,
        &Command::SelectPreviousCategory,
        "DoSelectPreviousCategory()",
    );
    assert_wire(
        CommandId::Rc51,
        &Command::SelectNextCategory,
        "DoSelectNextCategory()",
    );
    assert_wire(
        CommandId::Rc52,
        &Command::RemoveCategory(CategoryIndex::new(5).unwrap()),
        "DoRemoveCategory(5)",
    );
    assert_wire(
        CommandId::Rc53,
        &Command::GetCategories(CategoryFields::WITH_SOUNDS_AND_ICONS),
        "GetCategories(true, true)",
    );
    assert_wire(
        CommandId::Rc54,
        &Command::GetCategory {
            category: CategoryIndex::new(2).unwrap(),
            fields: CategoryFields::WITH_ICONS,
        },
        "GetCategory(2, false, true)",
    );
    assert_wire(
        CommandId::Rc55,
        &Command::PlaySoundFromCategory {
            category: CategorySelector::Current,
            position: CategoryPosition::new(5).unwrap(),
            lines: OutputLines::MICROPHONE,
        },
        "DoPlaySoundFromCategory(-1, 5, false, true)",
    );
    assert_wire(
        CommandId::Rc56,
        &Command::PlayRandomSound(OutputLines::BOTH),
        "DoPlayRandomSound(true, true)",
    );
    assert_wire(
        CommandId::Rc57,
        &Command::PlayRandomSoundFromCategory {
            category: CategorySelector::Index(CategoryIndex::new(4).unwrap()),
            lines: OutputLines::NONE,
        },
        "DoPlayRandomSoundFromCategory(4, false, false)",
    );
    assert_wire(CommandId::Rc58, &Command::IsTrial, "IsTrial()");
}

#[test]
fn u25_soundlist_range_and_flag_variations() {
    // Singleton inclusive range from == to
    let single = SoundRange::new(SoundIndex::new(2).unwrap(), SoundIndex::new(2).unwrap()).unwrap();
    assert_wire(
        CommandId::Rc25,
        &Command::GetSoundlistRange(single),
        "GetSoundlist(2,2)",
    );

    // Maximum i32 bounds without overflow
    let max_range = SoundRange::new(
        SoundIndex::new(1).unwrap(),
        SoundIndex::new(i32::MAX).unwrap(),
    )
    .unwrap();
    assert_wire(
        CommandId::Rc25,
        &Command::GetSoundlistRange(max_range),
        "GetSoundlist(1,2147483647)",
    );

    // Reversed range rejected
    assert_eq!(
        SoundRange::new(SoundIndex::new(5).unwrap(), SoundIndex::new(4).unwrap()),
        Err(InputError::InvalidArgument {
            kind: InputArgumentKind::ReversedRange,
            command: "GetSoundlist",
            parameter: "from..=to",
        })
    );

    // All four CategoryFields combinations for RC-53
    assert_wire(
        CommandId::Rc53,
        &Command::GetCategories(CategoryFields::METADATA_ONLY),
        "GetCategories(false, false)",
    );
    assert_wire(
        CommandId::Rc53,
        &Command::GetCategories(CategoryFields::WITH_SOUNDS),
        "GetCategories(true, false)",
    );
    assert_wire(
        CommandId::Rc53,
        &Command::GetCategories(CategoryFields::WITH_ICONS),
        "GetCategories(false, true)",
    );
    assert_wire(
        CommandId::Rc53,
        &Command::GetCategories(CategoryFields::WITH_SOUNDS_AND_ICONS),
        "GetCategories(true, true)",
    );

    // RemovalMode both choices
    assert_wire(
        CommandId::Rc33,
        &Command::RemoveSelectedEntries(RemovalMode::ListAndDiskWithConfirmation),
        "DoRemoveSelectedEntries(true)",
    );

    // CategoryParent explicit index vs root
    assert_wire(
        CommandId::Rc45,
        &Command::AddCategory {
            name: "Sub",
            parent: CategoryParent::Index(CategoryIndex::new(0).unwrap()),
        },
        r#"DoAddCategory("Sub", 0)"#,
    );
}

#[test]
fn signed_and_unsigned_numeric_boundaries() {
    assert_wire(
        CommandId::Rc07,
        &Command::JumpMs(MillisecondOffset::from_millis(i32::MIN)),
        "DoJumpMs(-2147483648)",
    );
    assert_wire(
        CommandId::Rc07,
        &Command::JumpMs(MillisecondOffset::from_millis(i32::MAX)),
        "DoJumpMs(2147483647)",
    );
    assert_eq!(
        MillisecondOffset::backward(2_147_483_648)
            .unwrap()
            .as_millis(),
        i32::MIN
    );
    assert!(matches!(
        MillisecondOffset::backward(2_147_483_649),
        Err(InputError::NumericRange { .. })
    ));
    assert!(matches!(
        MillisecondOffset::forward(2_147_483_648),
        Err(InputError::NumericRange { .. })
    ));

    assert_wire(
        CommandId::Rc16,
        &Command::ScrollBy(i32::MIN),
        "DoScrollBy(-2147483648)",
    );
    assert_wire(
        CommandId::Rc16,
        &Command::ScrollBy(i32::MAX),
        "DoScrollBy(2147483647)",
    );

    assert_wire(
        CommandId::Rc08,
        &Command::SeekMs(SeekPosition::from_millis(0).unwrap()),
        "DoSeekMs(0)",
    );
    assert_eq!(SeekPosition::from_u32(42).unwrap().as_millis(), 42);
    assert!(matches!(
        SeekPosition::from_u32(u32::MAX),
        Err(InputError::NumericRange { .. })
    ));
    assert!(matches!(
        SeekPosition::from_millis(-1),
        Err(InputError::NumericRange { .. })
    ));

    assert_wire(
        CommandId::Rc39,
        &Command::SetVolume(Volume::MIN),
        "SetVolume(0)",
    );
    assert_wire(
        CommandId::Rc39,
        &Command::SetVolume(Volume::MAX),
        "SetVolume(100)",
    );
    assert_eq!(Volume::MIN.get(), 0);
    assert_eq!(Volume::MAX.get(), 100);
    assert!(matches!(
        Volume::new(101),
        Err(InputError::NumericRange { .. })
    ));
    assert!(matches!(
        Volume::try_from_i32(-1),
        Err(InputError::NumericRange { .. })
    ));

    assert!(SoundIndex::new(0).is_err());
    assert!(SoundIndex::new(-1).is_err());
    assert!(CategoryIndex::new(-1).is_err());
    assert!(CategoryIndex::new(0).is_ok());
    assert!(SoundRow::new(-1).is_err());
    assert!(SoundRow::new(0).is_ok());
    assert!(CategoryPosition::new(0).is_err());
    assert!(CategoryPosition::new(1).is_ok());
}

#[test]
fn string_and_unicode_validation_and_injection_rejection() {
    let limits = ProtocolLimits::default_provisional();

    // Valid Unicode search and empty search
    assert_wire(
        CommandId::Rc11,
        &Command::Search { term: "" },
        r#"DoSearch("")"#,
    );
    assert_wire(
        CommandId::Rc11,
        &Command::Search {
            term: "café 日本語 🎵",
        },
        r#"DoSearch("café 日本語 🎵")"#,
    );

    // Empty category name rejected per SoundpadRemoteControl.java Javadoc
    assert_eq!(
        encode_command(
            &Command::AddCategory {
                name: "",
                parent: CategoryParent::Root,
            },
            &limits,
        ),
        Err(InputError::InvalidArgument {
            kind: InputArgumentKind::EmptyValue,
            command: "DoAddCategory",
            parameter: "name",
        })
    );

    // Control characters, NUL, literal quotes, trailing backslash, injection attempts
    let bad_inputs = [
        ("has\0nul", UnsupportedInputKind::EmbeddedNul),
        ("line\nbreak", UnsupportedInputKind::ControlCharacter),
        ("carriage\rreturn", UnsupportedInputKind::ControlCharacter),
        ("tab\tchar", UnsupportedInputKind::ControlCharacter),
        ("c1\u{0085}ctrl", UnsupportedInputKind::ControlCharacter),
        ("line\u{2028}sep", UnsupportedInputKind::ControlCharacter),
        (
            r#"foo"), DoStopSound()"#,
            UnsupportedInputKind::LiteralQuote,
        ),
        (r#"trailing\"#, UnsupportedInputKind::TrailingBackslash),
    ];

    for (bad, expected_kind) in bad_inputs {
        let err = encode_command(&Command::Search { term: bad }, &limits).unwrap_err();
        assert_eq!(
            err,
            InputError::UnsupportedRepresentation {
                kind: expected_kind,
                command: "DoSearch",
                parameter: "term",
            }
        );
        assert_eq!(
            preflight_encoded_len(&Command::Search { term: bad }, &limits),
            Err(err)
        );
    }
}

#[test]
fn portable_lexical_path_validation_rejects_unsafe_forms() {
    let limits = ProtocolLimits::default_provisional();
    let bad_paths = [
        ("", None, Some(InputArgumentKind::EmptyValue)),
        (
            r"relative\sound.mp3",
            Some(UnsupportedInputKind::NonAbsoluteDrivePath),
            None,
        ),
        (
            "C:drive_rel.mp3",
            Some(UnsupportedInputKind::NonAbsoluteDrivePath),
            None,
        ),
        (
            r"\rooted\sound.mp3",
            Some(UnsupportedInputKind::NonAbsoluteDrivePath),
            None,
        ),
        (
            r"1:\bad_drive\a.mp3",
            Some(UnsupportedInputKind::NonAbsoluteDrivePath),
            None,
        ),
        (
            r"C:\",
            Some(UnsupportedInputKind::NonAbsoluteDrivePath),
            None,
        ),
        (
            r"\\server\share\a.mp3",
            Some(UnsupportedInputKind::UnsupportedPathPrefix),
            None,
        ),
        (
            r"\\?\C:\a.mp3",
            Some(UnsupportedInputKind::UnsupportedPathPrefix),
            None,
        ),
        (
            r"\\.\pipe\sp_remote_control",
            Some(UnsupportedInputKind::UnsupportedPathPrefix),
            None,
        ),
        (
            r"\??\C:\a.mp3",
            Some(UnsupportedInputKind::UnsupportedPathPrefix),
            None,
        ),
        (
            "C:/forward/a.mp3",
            Some(UnsupportedInputKind::ForwardSlashInPath),
            None,
        ),
        (
            r"C:\dir\",
            Some(UnsupportedInputKind::TrailingBackslash),
            None,
        ),
        (
            r"C:\dir\\a.mp3",
            Some(UnsupportedInputKind::InvalidPathSyntax),
            None,
        ),
        (
            r"C:\dir\.\a.mp3",
            Some(UnsupportedInputKind::PathTraversalSegment),
            None,
        ),
        (
            r"C:\dir\..\a.mp3",
            Some(UnsupportedInputKind::PathTraversalSegment),
            None,
        ),
        (
            r"C:\dir\a.mp3:stream",
            Some(UnsupportedInputKind::AlternateDataStream),
            None,
        ),
        (
            r"C:\dir\file*name.mp3",
            Some(UnsupportedInputKind::InvalidPathSyntax),
            None,
        ),
        (
            r"C:\dir\con.mp3",
            Some(UnsupportedInputKind::DosReservedDeviceName),
            None,
        ),
        (
            r"C:\dir\NUL",
            Some(UnsupportedInputKind::DosReservedDeviceName),
            None,
        ),
        (
            r"C:\dir\lpt9.wav",
            Some(UnsupportedInputKind::DosReservedDeviceName),
            None,
        ),
        (
            r"C:\dir\trailing. ",
            Some(UnsupportedInputKind::TrailingPathNoise),
            None,
        ),
        (
            r"C:\dir\trailing.",
            Some(UnsupportedInputKind::TrailingPathNoise),
            None,
        ),
        (
            "C:\\dir\\nul\0.mp3",
            Some(UnsupportedInputKind::EmbeddedNul),
            None,
        ),
        (
            "C:\\dir\\quote\".mp3",
            Some(UnsupportedInputKind::LiteralQuote),
            None,
        ),
        (
            "C:\\dir\\ctrl\x07.mp3",
            Some(UnsupportedInputKind::ControlCharacter),
            None,
        ),
    ];

    for (raw, expected_unsupported, expected_invalid) in bad_paths {
        let cmd = Command::AddSound {
            path: Path::new(raw),
        };
        let err = encode_command(&cmd, &limits).unwrap_err();
        if let Some(kind) = expected_unsupported {
            assert_eq!(
                err,
                InputError::UnsupportedRepresentation {
                    kind,
                    command: "DoAddSound",
                    parameter: "path",
                },
                "unexpected error for path {raw:?}"
            );
        } else if let Some(kind) = expected_invalid {
            assert_eq!(
                err,
                InputError::InvalidArgument {
                    kind,
                    command: "DoAddSound",
                    parameter: "path",
                }
            );
        }
    }
}

#[cfg(unix)]
#[test]
fn non_utf8_unix_path_is_rejected_without_panicking() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;

    let raw = OsStr::from_bytes(b"C:\\sounds\\\xff.mp3");
    let cmd = Command::AddSound {
        path: Path::new(raw),
    };
    let limits = ProtocolLimits::default_provisional();
    assert_eq!(
        encode_command(&cmd, &limits),
        Err(InputError::UnsupportedRepresentation {
            kind: UnsupportedInputKind::InvalidUtf8,
            command: "DoAddSound",
            parameter: "path",
        })
    );
}

#[cfg(windows)]
#[test]
fn non_utf8_windows_path_with_lone_surrogate_is_rejected_without_panicking() {
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;

    // 'C', ':', '\', 'a', lone surrogate 0xD800
    let wide = [0x0043u16, 0x003A, 0x005C, 0x0061, 0xD800];
    let os = OsString::from_wide(&wide);
    let cmd = Command::AddSound {
        path: Path::new(&os),
    };
    let limits = ProtocolLimits::default_provisional();
    assert_eq!(
        encode_command(&cmd, &limits),
        Err(InputError::UnsupportedRepresentation {
            kind: UnsupportedInputKind::InvalidUtf8,
            command: "DoAddSound",
            parameter: "path",
        })
    );
}

#[test]
fn request_size_limit_boundaries_and_preflight_consistency() {
    let limits = ProtocolLimits::default_provisional();
    // DoSearch("") is 12 bytes: DoSearch("")
    let overhead = "DoSearch(\"\")".len();
    assert_eq!(overhead, 12);

    let below = "a".repeat(limits.max_request_bytes - overhead - 1);
    let at_cap = "a".repeat(limits.max_request_bytes - overhead);
    let above = "a".repeat(limits.max_request_bytes - overhead + 1);

    let len_below = preflight_encoded_len(&Command::Search { term: &below }, &limits).unwrap();
    assert_eq!(len_below, limits.max_request_bytes - 1);
    assert_eq!(
        encode_command(&Command::Search { term: &below }, &limits)
            .unwrap()
            .len(),
        limits.max_request_bytes - 1
    );

    let len_at = preflight_encoded_len(&Command::Search { term: &at_cap }, &limits).unwrap();
    assert_eq!(len_at, limits.max_request_bytes);
    assert_eq!(
        encode_command(&Command::Search { term: &at_cap }, &limits)
            .unwrap()
            .len(),
        limits.max_request_bytes
    );

    let err_preflight = preflight_encoded_len(&Command::Search { term: &above }, &limits);
    let err_encode = encode_command(&Command::Search { term: &above }, &limits);
    let expected = InputError::RequestTooLarge {
        encoded_bytes: limits.max_request_bytes + 1,
        max_bytes: limits.max_request_bytes,
        command: "DoSearch",
    };
    assert_eq!(err_preflight, Err(expected));
    assert_eq!(err_encode, Err(expected));

    // encode_command_into leaves existing buffer contents untouched on error
    let mut untouched = Vec::from(b"keep-me".as_slice());
    assert_eq!(
        encode_command_into(&Command::Search { term: &above }, &limits, &mut untouched),
        Err(expected)
    );
    assert_eq!(untouched, b"keep-me");
}

#[test]
fn additional_encoding_boundaries_and_dos_device_components() {
    let limits = ProtocolLimits::default_provisional();

    // RC-57 with Current (-1) sentinel and output line flags
    assert_wire(
        CommandId::Rc57,
        &Command::PlayRandomSoundFromCategory {
            category: CategorySelector::Current,
            lines: OutputLines::BOTH,
        },
        "DoPlayRandomSoundFromCategory(-1, true, true)",
    );

    // Numeric constructor boundaries
    assert_eq!(
        SeekPosition::from_u32(i32::MAX as u32).unwrap().as_millis(),
        i32::MAX
    );
    assert!(SeekPosition::from_u32(i32::MAX as u32 + 1).is_err());
    assert_eq!(
        MillisecondOffset::forward(i32::MAX as u32)
            .unwrap()
            .as_millis(),
        i32::MAX
    );
    assert_eq!(MillisecondOffset::backward(0).unwrap().as_millis(), 0);

    // Additional control chars & DOS reserved components in intermediate folders
    for term in ["del\x7fchar", "para\u{2029}sep"] {
        assert_eq!(
            encode_command(&Command::Search { term }, &limits),
            Err(InputError::UnsupportedRepresentation {
                kind: UnsupportedInputKind::ControlCharacter,
                command: "DoSearch",
                parameter: "term",
            })
        );
    }

    for dev_path in [
        r"C:\dir\nul\sound.mp3",
        r"C:\dir\COM1\sound.mp3",
        r"C:\dir\com9.wav",
        r"C:\dir\LPT1.ogg",
        r"C:\dir\com¹.mp3",
        r"C:\dir\lpt³.mp3",
    ] {
        assert_eq!(
            encode_command(
                &Command::AddSound {
                    path: Path::new(dev_path),
                },
                &limits,
            ),
            Err(InputError::UnsupportedRepresentation {
                kind: UnsupportedInputKind::DosReservedDeviceName,
                command: "DoAddSound",
                parameter: "path",
            })
        );
    }

    // Grossly oversized path/search rejected without scanning past max_request_bytes
    let mut small = ProtocolLimits::default_provisional();
    small.max_request_bytes = 32;
    let oversized_with_nul = format!("{}a\0b", "x".repeat(64));
    assert!(matches!(
        preflight_encoded_len(
            &Command::Search {
                term: &oversized_with_nul,
            },
            &small,
        ),
        Err(InputError::RequestTooLarge { .. })
    ));
}
