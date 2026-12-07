//! Shared by the live integration and legacy unit-test entry points only.

#![forbid(unsafe_code)]

use std::ffi::{OsStr, OsString};
use std::io::{self, IsTerminal, Read};
use std::sync::mpsc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const MAX_GRANT: usize = 512;
const INPUT_WAIT: Duration = Duration::from_secs(2);
const LAUNCHER: &str = "SOUNDPAD_M8_LAUNCHER";
const CI_NAMES: &[&str] = &[
    "CI",
    "GITHUB_ACTIONS",
    "TF_BUILD",
    "GITLAB_CI",
    "JENKINS_URL",
    "TEAMCITY_VERSION",
    "BUILDKITE",
    "APPVEYOR",
    "CIRCLECI",
];
pub(crate) const STEAM_PRODUCT: &str = "4.0.35";
pub(crate) const STEAM_RC: &str = "1.1.2";
const STEAM_IMAGE: &str = "7c3249269bd6f33f6826a002b41b93c9f0fdb69b1c32b3d0f47aa039feadab4b";

// Separate constants let the integration target link this same source without
// exposing the guard, test harness, or native diagnostics through the SDK.
#[allow(dead_code, reason = "each test target uses only its own entries")]
#[derive(Clone, Copy)]
pub(crate) enum Case {
    Product,
    RemoteControl,
    Ping,
    Trial,
    LegacySmoke,
    LegacyIdentification,
    LegacyAnonymous,
    LegacyVersionFraming,
}

impl Case {
    fn selection(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Self::Product => ("I-29", "product-version", "live_product_version"),
            Self::RemoteControl => (
                "I-30",
                "remote-control-version",
                "live_remote_control_version",
            ),
            Self::Ping => ("I-41", "responsive", "live_responsive_ping"),
            Self::Trial => ("I-58", "trial-status", "live_trial_status"),
            Self::LegacySmoke => (
                "M82-SMOKE",
                "public-client",
                "client::tests::win_lifecycle::live_tier2_public_client_readonly_smoke",
            ),
            Self::LegacyIdentification => (
                "M82-FRAMING",
                "identification",
                "transport::windows::tests::probes::live_tier2_readonly_steam_framing_and_version_identification",
            ),
            Self::LegacyAnonymous => (
                "M82-FRAMING",
                "anonymous",
                "transport::windows::tests::probes::live_tier2_readonly_steam_framing_and_version_anonymous",
            ),
            Self::LegacyVersionFraming => (
                "M82-FRAMING",
                "version-chunks",
                "transport::windows::tests::probes::live_tier2_p01_small_read_buffer_checks",
            ),
        }
    }
}

fn check_selection(case: Case, args: &[OsString]) -> Result<(), &'static str> {
    let (_, _, selector) = case.selection();
    check_exact(selector, args)
}

fn check_exact(selector: &str, args: &[OsString]) -> Result<(), &'static str> {
    if args
        != [
            selector,
            "--exact",
            "--ignored",
            "--nocapture",
            "--test-threads=1",
        ]
        .map(OsString::from)
    {
        return Err("exact_selection_required");
    }
    Ok(())
}

fn valid_revision(value: &str) -> bool {
    value.len() == 40
        && value
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

fn validate_grant(
    case: Case,
    raw: &[u8],
    revision: &str,
    toolchain: &str,
    pid: u32,
    now: u64,
) -> Result<(), &'static str> {
    let (case_id, subcase, selector) = case.selection();
    let line = std::str::from_utf8(raw)
        .map_err(|_| "malformed_grant")?
        .strip_suffix('\n')
        .ok_or("malformed_grant")?;
    if line.bytes().any(|byte| !byte.is_ascii_graphic()) {
        return Err("malformed_grant");
    }
    let mut fields = line.split('|');
    for field in [
        "M8LIVE1",
        case_id,
        subcase,
        selector,
        "read-only",
        "steam-paid",
        "629520",
        "25351065",
        STEAM_PRODUCT,
        STEAM_RC,
        "false",
        STEAM_IMAGE,
        "no-library",
        revision,
        toolchain,
    ] {
        if fields.next() != Some(field) {
            return Err("grant_does_not_match_selection_or_profile");
        }
    }
    if fields.next().and_then(|value| value.parse().ok()) != Some(pid) {
        return Err("grant_child_mismatch");
    }
    let expires: u64 = fields
        .next()
        .and_then(|value| value.parse().ok())
        .ok_or("malformed_grant")?;
    if fields.next().is_some() || !(now..=now.saturating_add(60)).contains(&expires) {
        return Err("invalid_grant_lifetime");
    }
    Ok(())
}

fn read_bounded(
    reader: impl Read + Send + 'static,
    timeout: Duration,
) -> Result<Vec<u8>, &'static str> {
    let (sender, receiver) = mpsc::sync_channel(1);
    // A direct malformed invocation may leave its writer open. Never join a
    // reader blocked on input. It owns only stdin and the capped byte buffer.
    std::thread::Builder::new()
        .spawn(move || {
            let mut bytes = Vec::new();
            let result = reader.take((MAX_GRANT + 1) as u64).read_to_end(&mut bytes);
            let _ = sender.send(result.map(|_| bytes));
        })
        .map_err(|_| "grant_reader_start_failed")?;
    let bytes = receiver
        .recv_timeout(timeout)
        .map_err(|_| "grant_input_timeout")?
        .map_err(|_| "grant_input_error")?;
    if bytes.len() > MAX_GRANT {
        return Err("grant_too_large");
    }
    Ok(bytes)
}

fn read_authorization(
    selector: &str,
) -> Result<(Vec<u8>, &'static str, &'static str, u64), &'static str> {
    if CI_NAMES.iter().any(|name| std::env::var_os(name).is_some()) {
        return Err("ci_denied");
    }
    if !cfg!(all(windows, target_arch = "x86_64")) {
        return Err("unsupported_platform");
    }
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    check_exact(selector, &args)?;
    if std::env::var_os(LAUNCHER).as_deref() != Some(OsStr::new("interactive-v1")) {
        return Err("interactive_launcher_required");
    }
    let revision = option_env!("SOUNDPAD_M8_BUILD_REVISION")
        .filter(|value| valid_revision(value))
        .ok_or("unbound_test_build")?;
    let toolchain = option_env!("SOUNDPAD_M8_BUILD_TOOLCHAIN")
        .filter(|value| matches!(*value, "1.100.1" | "1.88.0"))
        .ok_or("unbound_test_toolchain")?;
    let stdin = io::stdin();
    if stdin.is_terminal() {
        return Err("redirected_grant_required");
    }
    let raw = read_bounded(stdin, INPUT_WAIT)?;
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| "invalid_clock")?
        .as_secs();
    Ok((raw, revision, toolchain, now))
}

pub(crate) fn require(case: Case) {
    let authorization =
        read_authorization(case.selection().2).and_then(|(raw, revision, toolchain, now)| {
            validate_grant(case, &raw, revision, toolchain, std::process::id(), now)
        });
    if let Err(reason) = authorization {
        panic!("M8_GATE_DENIED {reason}");
    }
    reject_synthetic();
}

fn reject_synthetic() {
    // Test the authorization path without arming a real connector even if a
    // negative test unexpectedly supplies a valid grant to the selected case.
    if option_env!("SOUNDPAD_M8_SYNTHETIC_ONLY").is_some() {
        panic!("M8_GATE_DENIED synthetic_connector_disabled");
    }
}

#[allow(
    dead_code,
    reason = "fixture grants are used only by the integration test target"
)]
pub(crate) fn require_fixture(selector: &str, effect: &str) -> (String, String, String) {
    let result = read_authorization(selector).and_then(|(raw, revision, toolchain, now)| {
        validate_fixture(
            &raw,
            selector,
            effect,
            revision,
            toolchain,
            std::process::id(),
            now,
        )
    });
    let selection = result.unwrap_or_else(|reason| panic!("M8_GATE_DENIED {reason}"));
    reject_synthetic();
    selection
}

fn validate_fixture(
    raw: &[u8],
    selector: &str,
    effect: &str,
    revision: &str,
    toolchain: &str,
    pid: u32,
    now: u64,
) -> Result<(String, String, String), &'static str> {
    let line = std::str::from_utf8(raw)
        .map_err(|_| "malformed_grant")?
        .strip_suffix('\n')
        .ok_or("malformed_grant")?;
    if !line.bytes().all(|byte| byte.is_ascii_graphic()) {
        return Err("malformed_grant");
    }
    let mut fields = line.split('|');
    if fields.next() != Some("M8FIX1") {
        return Err("fixture_grant_required");
    }
    let case = fields.next().ok_or("malformed_grant")?;
    let subcase = fields.next().ok_or("malformed_grant")?;
    for expected in [
        selector,
        effect,
        "steam-paid",
        "629520",
        "25351065",
        STEAM_PRODUCT,
        STEAM_RC,
        "false",
        STEAM_IMAGE,
    ] {
        if fields.next() != Some(expected) {
            return Err("grant_does_not_match_selection_or_profile");
        }
    }
    let fixture_id = fields.next().ok_or("malformed_grant")?;
    if fixture_id.len() != 16
        || !fixture_id
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
    {
        return Err("fixture_identity_invalid");
    }
    if fields.next() != Some(revision)
        || fields.next() != Some(toolchain)
        || fields.next().and_then(|value| value.parse().ok()) != Some(pid)
    {
        return Err("grant_child_mismatch");
    }
    let expires: u64 = fields
        .next()
        .and_then(|value| value.parse().ok())
        .ok_or("malformed_grant")?;
    if fields.next().is_some() || !(now..=now.saturating_add(60)).contains(&expires) {
        return Err("invalid_grant_lifetime");
    }
    Ok((case.into(), subcase.into(), fixture_id.into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const REVISION: &str = "a4ca8056328bd850dac25a0a79a1d36fa823dcd4";

    #[test]
    fn live_gate_synthetic_build_identity() {
        if option_env!("SOUNDPAD_M8_SYNTHETIC_ONLY").is_some() {
            println!("M8_SYNTHETIC_ONLY connector_disabled");
        }
    }

    fn grant(case: Case) -> String {
        let (id, subcase, selector) = case.selection();
        format!(
            "M8LIVE1|{id}|{subcase}|{selector}|read-only|steam-paid|629520|25351065|{STEAM_PRODUCT}|{STEAM_RC}|false|{STEAM_IMAGE}|no-library|{REVISION}|1.100.1|42|130\n"
        )
    }

    #[test]
    fn live_gate_exact_selection_required_even_with_valid_grant() {
        // Every legacy predicate takes the same exact-selector path.
        for case in [
            Case::Product,
            Case::RemoteControl,
            Case::Ping,
            Case::Trial,
            Case::LegacySmoke,
            Case::LegacyIdentification,
            Case::LegacyAnonymous,
            Case::LegacyVersionFraming,
        ] {
            assert!(
                validate_grant(case, grant(case).as_bytes(), REVISION, "1.100.1", 42, 100).is_ok()
            );
            let selector = case.selection().2;
            let exact = [
                selector,
                "--exact",
                "--ignored",
                "--nocapture",
                "--test-threads=1",
            ]
            .map(OsString::from);
            assert!(check_selection(case, &exact).is_ok());
            assert!(check_selection(case, &exact[1..]).is_err());
            assert!(check_selection(case, &[OsString::from("--ignored")]).is_err());
            let mut incorrect = exact;
            incorrect[0] = OsString::from("live_");
            assert!(check_selection(case, &incorrect).is_err());
        }
    }

    #[test]
    fn live_gate_denies_incomplete_malformed_or_mismatched_grant() {
        let case = Case::Trial;
        let good = grant(case);
        for bad in [
            String::new(),
            good.trim_end().to_owned(),
            good.replace("read-only", "mutation"),
            good.replace("steam-paid", "standalone-trial"),
            good.replace("25351065", "25351066"),
            good.replace("1.1.2", "1.1.1"),
            good.replace("|42|", "|43|"),
            good.replace("|130", "|99"),
            good.replace("|130", "|161"),
            good.replace("|130", "|130|extra"),
        ] {
            assert!(validate_grant(case, bad.as_bytes(), REVISION, "1.100.1", 42, 100).is_err());
        }
        assert!(validate_grant(case, &[255], REVISION, "1.100.1", 42, 100).is_err());
        assert!(validate_grant(Case::Ping, good.as_bytes(), REVISION, "1.100.1", 42, 100).is_err());
        assert!(
            validate_grant(case, good.as_bytes(), "wrong-revision", "1.100.1", 42, 100).is_err()
        );
        assert!(validate_grant(case, good.as_bytes(), REVISION, "1.88.0", 42, 100).is_err());
    }

    #[test]
    fn live_gate_bounds_oversized_and_stalled_input() {
        assert_eq!(
            read_bounded(io::Cursor::new(vec![b'X'; MAX_GRANT + 1]), INPUT_WAIT),
            Err("grant_too_large")
        );
        struct Stalled(mpsc::Receiver<()>);
        impl Read for Stalled {
            fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
                let _ = self.0.recv();
                Ok(0)
            }
        }
        let (release, receiver) = mpsc::channel();
        let denied = read_bounded(Stalled(receiver), Duration::from_millis(20));
        drop(release);
        assert_eq!(denied, Err("grant_input_timeout"));
    }
}
