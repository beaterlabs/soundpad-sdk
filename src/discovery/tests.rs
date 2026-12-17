#![forbid(unsafe_code)]

use std::collections::VecDeque;

use proptest::prelude::*;

use super::parse::{DiscoveryIo, REGISTRY_BYTES, scan};
use super::*;

#[derive(Default)]
struct Fixture {
    values: VecDeque<Result<Vec<u8>, DiscoveryOutcome>>,
    attributes: VecDeque<InstallationValidation>,
    reads: Vec<(AssociationHive, RegistryView)>,
    checked: usize,
}

#[cfg(windows)]
mod m8 {
    use super::*;
    use crate::test_support::m8::{Plan, Scope};

    // This checks one lab registration shape independently of the production
    // parser. No executable is resolved from the untrusted registration.
    fn observed_command(raw: &[u8], known: &str) -> bool {
        let (units, tail) = raw.as_chunks::<2>();
        if !tail.is_empty() || raw.len() > REGISTRY_BYTES || units.last() != Some(&[0, 0]) {
            return false;
        }
        let values: Vec<_> = units[..units.len() - 1]
            .iter()
            .copied()
            .map(u16::from_le_bytes)
            .collect();
        let Ok(command) = String::from_utf16(&values) else {
            return false;
        };
        command
            .strip_prefix(&format!("\"{known}\" "))
            .and_then(|s| s.strip_suffix(" \"%1\""))
            .and_then(|s| s.strip_prefix(['/', '-']))
            .is_some_and(|s| {
                s.bytes().any(|b| b.is_ascii_alphanumeric())
                    && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
            })
    }

    #[test]
    fn command_shape_preserves_exact_token_and_rejects_ambiguous_suffixes() {
        let path = r"C:\café 🎵\Soundpad.exe";
        let valid = wide(&format!("\"{path}\" -example \"%1\""));
        assert!(observed_command(&valid, path));
        assert!(!observed_command(&valid, "Soundpad.exe"));
        assert!(!observed_command(&valid[..valid.len() - 1], path));
        for suffix in [
            "-open %1",
            "-- \"%1\"",
            "/- \"%1\"",
            "-open \"%1\" extra",
            "-open\0 \"%1\"",
            "-open \"%2\"",
        ] {
            assert!(!observed_command(
                &wide(&format!("\"{path}\" {suffix}")),
                path
            ));
        }
    }

    #[test]
    #[ignore = "requires separately authorized Steam 4.0.35 P14 inspection and independently known image"]
    fn steam_registration_comparison() {
        let plan = Plan::from_settings(|key| std::env::var_os(key)).unwrap();
        assert_eq!(plan.scope, Scope::Identity);
        assert_eq!(plan.build, "4.0.35");
        assert!(std::env::var("SOUNDPAD_M8_PROFILE").as_deref() == Ok("steam-paid"));
        assert!(std::env::var("SOUNDPAD_M8_P14").as_deref() == Ok("compare-only"));
        let Ok(expected) = std::env::var("SOUNDPAD_M8_IMAGE") else {
            panic!("known image required");
        };
        let path = Path::new(&expected);
        let input =
            ExplicitInstallation::new(path).with_distribution(InstallationDistribution::Steam);
        let report = discover_installations(&[input]).unwrap();
        assert_eq!(report.process_status(), ProcessStatus::Unverified);
        assert_eq!(report.candidates().len(), 1);
        let candidate = &report.candidates()[0];
        assert!(candidate.path() == path);
        assert_eq!(candidate.validation(), InstallationValidation::Validated);
        assert_eq!(report.observations().len(), 5);
        assert!(
            report.observations()[1..]
                .iter()
                .all(|o| o.outcome() == DiscoveryOutcome::SourceUnqualified)
        );
        for hive in [AssociationHive::CurrentUser, AssociationHive::LocalMachine] {
            for view in [RegistryView::View32, RegistryView::View64] {
                let mut raw = [0; REGISTRY_BYTES];
                let result = windows::WindowsDiscovery.registry(hive, view, &mut raw);
                if hive == AssociationHive::CurrentUser {
                    let size = result.unwrap();
                    assert!(observed_command(&raw[..size], &expected));
                    println!(
                        "P14 {hive:?} {view:?} REG_SZ bytes={size} exact=true quoted=true switch=true quoted_placeholder=true"
                    );
                } else {
                    assert_eq!(result, Err(DiscoveryOutcome::MissingRegistration));
                    println!("P14 {hive:?} {view:?} MissingRegistration");
                }
            }
        }
    }
}

impl DiscoveryIo for Fixture {
    fn registry(
        &mut self,
        hive: AssociationHive,
        view: RegistryView,
        buffer: &mut [u8; REGISTRY_BYTES],
    ) -> Result<usize, DiscoveryOutcome> {
        self.reads.push((hive, view));
        let value = self.values.pop_front().unwrap()?;
        if let Some(destination) = buffer.get_mut(..value.len()) {
            destination.copy_from_slice(&value);
        }
        Ok(value.len())
    }

    fn attributes(&mut self, _: &str) -> InstallationValidation {
        self.checked += 1;
        self.attributes
            .pop_front()
            .unwrap_or(InstallationValidation::Validated)
    }
}

fn wide(value: &str) -> Vec<u8> {
    value
        .encode_utf16()
        .chain([0])
        .flat_map(u16::to_le_bytes)
        .collect()
}

fn registered(raw: Vec<u8>) -> DiscoveryOutcome {
    scan(
        &[],
        [true, false, false, false],
        &mut Fixture {
            values: [Ok(raw)].into(),
            ..Fixture::default()
        },
    )
    .unwrap()
    .observations()[0]
        .outcome()
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 128,
        failure_persistence: None,
        ..ProptestConfig::default()
    })]

    #[test]
    fn m7_limits_registration_terminator_and_utf16(
        name in "[a-zA-Z0-9]{8,24}",
        broken in 0xd800u16..=0xdbff,
        fault in 0u8..3,
    ) {
        let mut value = wide(&format!(r"C:\{name}\Soundpad.exe"));
        match fault {
            0 => { value.truncate(value.len() - 2); }
            1 => { value.pop(); }
            _ => { value.splice(6..8, broken.to_le_bytes()); }
        }
        prop_assert_eq!(registered(value), DiscoveryOutcome::MalformedRegistration);
    }

    #[test]
    fn m7_limits_quoted_path_round_trip_and_rejected_suffix(
        name in "[a-zA-Z0-9]{8,24}",
        padding in 1usize..24,
    ) {
        let separator = " ".repeat(padding);
        let value = format!(r#""C:\{name}{separator}fixture\Soundpad.exe" "%1""#);
        let report = scan(&[], [true, false, false, false], &mut Fixture {
            values: [Ok(wide(&value))].into(),
            ..Fixture::default()
        }).unwrap();
        prop_assert_eq!(report.candidates().len(), 1);
        let malformed = format!("{value} \"");
        prop_assert_eq!(registered(wide(&malformed)), DiscoveryOutcome::MalformedRegistration);
    }
}

#[test]
fn no_candidate_and_unqualified_sources() {
    let mut io = Fixture::default();
    let result = scan(&[], [false; 4], &mut io).unwrap();
    assert!(result.candidates().is_empty());
    assert!(
        result
            .observations()
            .iter()
            .all(|row| row.outcome() == DiscoveryOutcome::SourceUnqualified)
    );
    assert_eq!(result.observations().len(), 4);
    assert_eq!(result.process_status(), ProcessStatus::Unverified);
    assert_eq!(io.checked, 0);
    assert!(io.reads.is_empty());
}

#[test]
fn explicit_absolute_path_and_distribution() {
    let path = Path::new(r"C:\Test 用户\Soundpad.exe");
    let input = ExplicitInstallation::new(path).with_distribution(InstallationDistribution::Steam);
    let result = scan(&[input], [false; 4], &mut Fixture::default()).unwrap();
    assert_eq!(result.candidates()[0].path(), path);
    assert_eq!(
        result.candidates()[0].validation(),
        InstallationValidation::Validated
    );
    assert_eq!(
        result.candidates()[0].distribution(),
        Evidence::Observed(InstallationDistribution::Steam)
    );
    assert_eq!(
        result.observations()[0].source(),
        DiscoverySource::Explicit { input_index: 0 }
    );
}

#[test]
fn hives_views_and_competing_registrations() {
    use AssociationHive::*;
    use RegistryView::*;
    let a = wide(r#""C:\One Install\Soundpad.exe" -c "%1""#);
    let b = wide(r"D:\Other\Soundpad.EXE -c %1");
    let mut io = Fixture {
        values: [Ok(a.clone()), Ok(b.clone()), Ok(a), Ok(b)].into(),
        ..Fixture::default()
    };
    let report = scan(&[], [true; 4], &mut io).unwrap();
    assert_eq!(
        io.reads,
        [
            (CurrentUser, View32),
            (CurrentUser, View64),
            (LocalMachine, View32),
            (LocalMachine, View64)
        ]
    );
    assert_eq!(io.checked, 2);
    assert!(report.has_competing_registrations());
    for (row, index) in report.observations().iter().zip([0, 1, 0, 1]) {
        assert_eq!(row.outcome(), DiscoveryOutcome::Candidate { index });
        assert_eq!(
            row.source().registry_key(),
            Some(r"Software\Classes\Soundpad\shell\open\command")
        );
        assert_eq!(row.source().registry_value_name(), Some(""));
        assert_eq!(row.distribution(), None);
    }
}

#[test]
fn both_distributions_and_duplicate_evidence() {
    use InstallationDistribution::*;
    let one =
        ExplicitInstallation::new(Path::new(r"C:\A\Soundpad.exe")).with_distribution(Standalone);
    let two = ExplicitInstallation::new(Path::new(r"C:\B\Soundpad.exe")).with_distribution(Steam);
    let explicit = [one, two, one, one.with_distribution(Steam)];
    let report = scan(&explicit, [false; 4], &mut Fixture::default()).unwrap();
    assert_eq!(report.candidates().len(), 2);
    assert_eq!(report.candidates()[0].distribution(), Evidence::Conflicting);
    assert_eq!(
        report.candidates()[1].distribution(),
        Evidence::Observed(Steam)
    );
    assert_eq!(report.observations()[2].distribution(), Some(Standalone));
    assert_eq!(report.observations()[3].distribution(), Some(Steam));
    assert!(!report.has_competing_registrations());
}

#[test]
fn stale_access_limited_and_unavailable() {
    use DiscoveryOutcome::*;
    let mut io = Fixture {
        values: [
            Ok(wide(r"C:\Stale\Soundpad.exe")),
            Err(MissingRegistration),
            Err(AccessLimited),
            Err(Unavailable),
        ]
        .into(),
        attributes: [InstallationValidation::Missing].into(),
        ..Fixture::default()
    };
    let report = scan(&[], [true; 4], &mut io).unwrap();
    assert_eq!(
        report.candidates()[0].validation(),
        InstallationValidation::Missing
    );
    assert_eq!(
        report
            .observations()
            .iter()
            .map(DiscoveryObservation::outcome)
            .collect::<Vec<_>>(),
        [
            Candidate { index: 0 },
            MissingRegistration,
            AccessLimited,
            Unavailable
        ]
    );
}

#[test]
fn registry_value_type_length_and_utf16_boundaries() {
    use DiscoveryOutcome::*;
    for bytes in [
        vec![1],
        vec![0, 0, 0, 0],
        vec![0, 0xd8, 0, 0],
        vec![1, 0],
        wide("abc\0arg"),
    ] {
        assert_eq!(registered(bytes), MalformedRegistration);
    }
    assert_eq!(registered(vec![0; REGISTRY_BYTES + 2]), ValueTooLarge);
    let prefix = r"C:\Soundpad.exe ";
    let exact = format!(
        "{prefix}{}",
        "a".repeat(REGISTRY_BYTES / 2 - 1 - prefix.len())
    );
    assert_eq!(registered(wide(&exact)), Candidate { index: 0 });
    let report = scan(
        &[],
        [true, false, false, false],
        &mut Fixture {
            values: [Err(UnsupportedValueType)].into(),
            ..Fixture::default()
        },
    )
    .unwrap();
    assert_eq!(report.observations()[0].outcome(), UnsupportedValueType);
}

#[test]
fn quoted_unquoted_suffix_and_path_grammar() {
    use DiscoveryOutcome::*;
    for good in [
        r"C:\Soundpad.exe",
        r#""C:\Test 用户\Soundpad.exe" -c "%1""#,
        r#"C:\Soundpad.exe --input "%L""#,
    ] {
        assert_eq!(registered(wide(good)), Candidate { index: 0 });
    }
    for bad in [
        r#""C:\Soundpad.exe"#,
        r#""C:\Soundpad.exe"x"#,
        r#"C:\Soundpad.exe "%1"#,
        r"C:\Program Files\Soundpad.exe",
    ] {
        assert!(matches!(
            registered(wide(bad)),
            MalformedRegistration | RejectedPath(_)
        ));
    }
    for bad in [
        r"Soundpad.exe",
        r"C:Soundpad.exe",
        r"\\Server\Share\Soundpad.exe",
        r"\\?\C:\Soundpad.exe",
        r"\\.\C:\Soundpad.exe",
        r"C:\CONIN$\Soundpad.exe",
        r"C:\%USERPROFILE%\Soundpad.exe",
        r"C:\folder:ads\Soundpad.exe",
        r"C:\NUL.abc\Soundpad.exe",
        r"C:\folder.\Soundpad.exe",
        r"C:\not-it.exe",
        r"C:\NUL .txt\Soundpad.exe",
        r"C:\COM1 .txt\Soundpad.exe",
        r"C:\LPT0\Soundpad.exe",
    ] {
        let report = scan(
            &[ExplicitInstallation::new(Path::new(bad))],
            [false; 4],
            &mut Fixture::default(),
        )
        .unwrap();
        assert!(
            matches!(report.observations()[0].outcome(), RejectedPath(_)),
            "{bad}"
        );
    }
}

#[test]
fn discovery_budgets_and_redaction() {
    let marker = Path::new(r"C:\private-user-marker\Soundpad.exe");
    let explicit = ExplicitInstallation::new(marker);
    let mut io = Fixture::default();
    assert_eq!(
        scan(&[explicit; 9], [true; 4], &mut io).unwrap_err(),
        DiscoveryError::TooManyExplicitPaths
    );
    assert!(io.reads.is_empty());
    let report = scan(&[explicit; 8], [false; 4], &mut io).unwrap();
    assert_eq!(report.observations().len(), 12);
    assert_eq!(report.candidates().len(), 1);
    assert_eq!(io.checked, 1);
    for text in [format!("{explicit:?}"), format!("{report:?}")] {
        assert!(!text.contains("private-user-marker"));
    }
    let err = DiscoveryError::ResourceLimit;
    assert!(!err.to_string().contains("private-user-marker"));
    assert!(std::error::Error::source(&err).is_none());

    let too_deep = format!("C:\\{}Soundpad.exe", "p\\".repeat(32));
    assert_eq!(
        registered(wide(&too_deep)),
        DiscoveryOutcome::RejectedPath(DiscoveryPathRejection::TooManyComponents)
    );
    let exact = format!(r"C:\{}\Soundpad.exe", "a".repeat(243));
    let oversized = format!(r"C:\{}\Soundpad.exe", "a".repeat(244));
    assert_eq!(
        registered(wide(&exact)),
        DiscoveryOutcome::Candidate { index: 0 }
    );
    assert_eq!(
        registered(wide(&oversized)),
        DiscoveryOutcome::RejectedPath(DiscoveryPathRejection::TooLong)
    );

    let paths: [String; 12] = std::array::from_fn(|index| format!(r"C:\{index}\Soundpad.exe"));
    let inputs: Vec<_> = paths[..8]
        .iter()
        .map(|path| ExplicitInstallation::new(Path::new(path)))
        .collect();
    let mut io = Fixture {
        values: paths[8..].iter().map(|path| Ok(wide(path))).collect(),
        ..Fixture::default()
    };
    let full = scan(&inputs, [true; 4], &mut io).unwrap();
    assert_eq!(
        (
            full.candidates().len(),
            full.observations().len(),
            io.reads.len(),
            io.checked
        ),
        (12, 12, 4, 12)
    );
    assert_eq!(
        full.candidates()
            .iter()
            .map(|c| c.path())
            .collect::<Vec<_>>(),
        paths.iter().map(Path::new).collect::<Vec<_>>()
    );
    let marker = r#""C:\registry-user-marker\Soundpad.exe" -c "argument-marker""#;
    let redacted = scan(
        &[],
        [true, false, false, false],
        &mut Fixture {
            values: [Ok(wide(marker))].into(),
            ..Fixture::default()
        },
    )
    .unwrap();
    assert!(!format!("{redacted:?}").contains("marker"));
}

#[cfg(not(windows))]
#[test]
fn unsupported_platform_before_validation_or_native_access() {
    let input = ExplicitInstallation::new(Path::new("unused"));
    for explicit in [&[input][..], &[input; 9][..]] {
        assert_eq!(
            discover_installations(explicit).unwrap_err(),
            DiscoveryError::UnsupportedPlatform
        );
    }
}
