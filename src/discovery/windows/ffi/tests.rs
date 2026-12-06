#![forbid(unsafe_code)]

use std::{
    fs,
    path::Path,
    sync::atomic::{AtomicUsize, Ordering},
};

use super::*;
use crate::{ExplicitInstallation, discover_installations};

#[test]
fn native_registry_read_and_key_cleanup() {
    const CHILD: &str = "SOUNDPAD_SDK_M6_DISCOVERY_CHILD";
    if std::env::var_os(CHILD).is_none() {
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .env(CHILD, "1")
            .args([
                "--exact",
                "discovery::windows::ffi::tests::native_registry_read_and_key_cleanup",
                "--test-threads=1",
            ])
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "registry child: {}",
            String::from_utf8_lossy(&output.stdout)
        );
        assert!(String::from_utf8_lossy(&output.stdout).contains("1 passed"));
        return;
    }
    use crate::transport::windows::tests::fake_server::process_handle_count;
    let open = || {
        super::Key::open(
            AssociationHive::CurrentUser,
            RegistryView::View64,
            "Software",
        )
        .unwrap()
    };
    drop(open());
    let before = process_handle_count().unwrap();
    for _ in 0..64 {
        drop(open());
    }
    assert_eq!(process_handle_count().unwrap(), before);
    let missing = format!(r"Software\soundpad-sdk-m6-missing-{}", std::process::id());
    assert_eq!(
        super::Key::open(AssociationHive::CurrentUser, RegistryView::View32, &missing).err(),
        Some(DiscoveryOutcome::MissingRegistration)
    );
    assert_eq!(
        value_length(ERROR_SUCCESS, REG_SZ, REGISTRY_BYTES as u32),
        Ok(REGISTRY_BYTES)
    );
    assert_eq!(
        value_length(ERROR_SUCCESS, REG_SZ, REGISTRY_BYTES as u32 + 1),
        Err(DiscoveryOutcome::ValueTooLarge)
    );
    assert_eq!(
        value_length(
            ERROR_SUCCESS,
            windows_sys::Win32::System::Registry::REG_EXPAND_SZ,
            8
        ),
        Err(DiscoveryOutcome::UnsupportedValueType)
    );
    assert_eq!(
        value_length(ERROR_ACCESS_DENIED, 0, u32::MAX),
        Err(DiscoveryOutcome::AccessLimited)
    );
    assert_eq!(
        value_length(ERROR_MORE_DATA, 0, u32::MAX),
        Err(DiscoveryOutcome::ValueTooLarge)
    );
}

#[test]
fn native_local_file_directory_and_missing() {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let base = std::env::temp_dir().join(format!(
        "sp-m6-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir(&base).unwrap();
    let candidate = base.join("Soundpad.exe");
    let validation = |path: &Path| {
        let report = discover_installations(&[ExplicitInstallation::new(path)]).unwrap();
        assert!(
            report.observations()[1..]
                .iter()
                .all(|row| row.outcome() == DiscoveryOutcome::SourceUnqualified)
        );
        report.candidates()[0].validation()
    };
    fs::write(&candidate, []).unwrap();
    assert_eq!(validation(&candidate), InstallationValidation::Validated);
    fs::remove_file(&candidate).unwrap();
    assert_eq!(validation(&candidate), InstallationValidation::Missing);
    fs::create_dir(&candidate).unwrap();
    assert_eq!(
        validation(&candidate),
        InstallationValidation::UnexpectedFileType
    );
    fs::remove_dir(&candidate).unwrap();
    fs::remove_dir(&base).unwrap();
}

#[test]
fn native_reparse_and_drive_classification() {
    let mapping = |text: &str| text.encode_utf16().chain([0, 0]).collect::<Vec<_>>();
    assert!(direct_volume_mapping(&mapping(r"\Device\HarddiskVolume2")));
    assert!(direct_volume_mapping(&mapping(
        "\\Device\\HarddiskVolume2\0\\Device\\Old"
    )));
    assert!(!direct_volume_mapping(&mapping(
        r"\??\C:\Users\private-marker"
    )));
    assert!(!direct_volume_mapping(&mapping(
        r"\Device\LanmanRedirector\network"
    )));
    assert!(!direct_volume_mapping(&mapping(
        "\\Device\\HarddiskVolume2\0\0junk"
    )));
    assert!(!direct_volume_mapping(&mapping(r"\Device\HarddiskVolume")));
    let normal = |directory| Attributes {
        directory,
        device: false,
        reparse: false,
    };
    let mut probed = Vec::new();
    let result = super::super::observe_path(
        r"C:\A\B\Soundpad.exe",
        |_| Ok(()),
        |wide| {
            probed.push(String::from_utf16(&wide[..wide.len() - 1]).unwrap());
            if probed.len() == 2 {
                Ok(Attributes {
                    reparse: true,
                    ..normal(true)
                })
            } else {
                Ok(normal(true))
            }
        },
    );
    assert_eq!(result, InstallationValidation::AmbiguousProvenance);
    assert_eq!(probed, [r"C:\", r"C:\A"]);
    for outcome in [
        InstallationValidation::AccessLimited,
        InstallationValidation::AmbiguousProvenance,
    ] {
        assert_eq!(
            super::super::observe_path(
                r"C:\A\Soundpad.exe",
                |_| Err(outcome),
                |_| panic!("no file lookup")
            ),
            outcome
        );
    }
    let max_prefixes = format!("C:\\{}Soundpad.exe", "a\\".repeat(31));
    let mut count = 0;
    assert_eq!(
        super::super::observe_path(
            &max_prefixes,
            |_| Ok(()),
            |_| {
                count += 1;
                Ok(normal(count != 33))
            }
        ),
        InstallationValidation::Validated
    );
    assert_eq!(count, 33);
}
