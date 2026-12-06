//! Bounded untrusted value and path processing.
#![forbid(unsafe_code)]

use super::*;

pub(super) const REGISTRY_BYTES: usize = 4096;
pub(super) const PATH_UNITS: usize = 259;
pub(super) const PATH_UTF8_BYTES: usize = PATH_UNITS * 3;
const MAX_EXPLICIT: usize = 8;
const MAX_COMPONENTS: usize = 32;
const HEAP_BYTES: usize = 64 * 1024;
const SLOTS: [(AssociationHive, RegistryView); 4] = [
    (AssociationHive::CurrentUser, RegistryView::View32),
    (AssociationHive::CurrentUser, RegistryView::View64),
    (AssociationHive::LocalMachine, RegistryView::View32),
    (AssociationHive::LocalMachine, RegistryView::View64),
];

pub(super) trait DiscoveryIo {
    fn registry(
        &mut self,
        hive: AssociationHive,
        view: RegistryView,
        buffer: &mut [u8; REGISTRY_BYTES],
    ) -> Result<usize, DiscoveryOutcome>;

    fn attributes(&mut self, path: &str) -> InstallationValidation;
}

pub(super) fn scan(
    explicit: &[ExplicitInstallation<'_>],
    qualified: [bool; 4],
    io: &mut impl DiscoveryIo,
) -> Result<DiscoveryReport, DiscoveryError> {
    if explicit.len() > MAX_EXPLICIT {
        return Err(DiscoveryError::TooManyExplicitPaths);
    }

    let count = explicit.len() + SLOTS.len();
    let mut report = DiscoveryReport {
        candidates: Vec::new(),
        observations: Vec::new(),
        competing: false,
    };
    report
        .candidates
        .try_reserve_exact(count)
        .map_err(|_| DiscoveryError::ResourceLimit)?;
    report
        .observations
        .try_reserve_exact(count)
        .map_err(|_| DiscoveryError::ResourceLimit)?;
    let capacity = report
        .candidates
        .capacity()
        .checked_mul(std::mem::size_of::<InstallationCandidate>())
        .and_then(|bytes| {
            report
                .observations
                .capacity()
                .checked_mul(std::mem::size_of::<DiscoveryObservation>())
                .and_then(|rows| bytes.checked_add(rows))
        })
        .ok_or(DiscoveryError::ResourceLimit)?;
    let mut remaining = HEAP_BYTES
        .checked_sub(capacity)
        .ok_or(DiscoveryError::ResourceLimit)?;

    for (input_index, item) in explicit.iter().enumerate() {
        let path = if item.path.as_os_str().as_encoded_bytes().len() > PATH_UTF8_BYTES {
            Err(DiscoveryPathRejection::TooLong)
        } else {
            item.path
                .to_str()
                .ok_or(DiscoveryPathRejection::InvalidUnicode)
        };
        let outcome = record_path(&mut report, &mut remaining, path, item.distribution)?;
        report.observations.push(DiscoveryObservation {
            source: DiscoverySource::Explicit { input_index },
            outcome,
            distribution: item.distribution,
        });
    }

    let mut first_association = None;
    for ((hive, view), enabled) in SLOTS.into_iter().zip(qualified) {
        let outcome = if enabled {
            read_association(io, hive, view, &mut report, &mut remaining)?
        } else {
            DiscoveryOutcome::SourceUnqualified
        };
        if let DiscoveryOutcome::Candidate { index } = outcome {
            report.competing |= *first_association.get_or_insert(index) != index;
        }
        report.observations.push(DiscoveryObservation {
            source: DiscoverySource::SoundpadAssociation { hive, view },
            outcome,
            distribution: None,
        });
    }

    for candidate in &mut report.candidates {
        candidate.validation = io.attributes(&candidate.path);
    }

    Ok(report)
}

fn read_association(
    io: &mut impl DiscoveryIo,
    hive: AssociationHive,
    view: RegistryView,
    report: &mut DiscoveryReport,
    remaining: &mut usize,
) -> Result<DiscoveryOutcome, DiscoveryError> {
    let mut raw = [0; REGISTRY_BYTES];
    let size = match io.registry(hive, view, &mut raw) {
        Ok(size) => size,
        Err(outcome) => return Ok(outcome),
    };
    let Some(bytes) = raw.get(..size) else {
        return Ok(DiscoveryOutcome::ValueTooLarge);
    };
    let mut decoded = [0; REGISTRY_BYTES / 2 * 3];
    match decode_registration(bytes, &mut decoded).and_then(executable_token) {
        Some(path) => record_path(report, remaining, Ok(path), None),
        None => Ok(DiscoveryOutcome::MalformedRegistration),
    }
}

fn decode_registration<'a>(raw: &[u8], decoded: &'a mut [u8]) -> Option<&'a str> {
    let (content, terminator) = raw.split_at_checked(raw.len().checked_sub(2)?)?;
    let (pairs, remainder) = content.as_chunks::<2>();
    if terminator != [0, 0] || !remainder.is_empty() {
        return None;
    }
    let units = pairs.iter().copied().map(u16::from_le_bytes);
    let mut used = 0;
    for value in char::decode_utf16(units) {
        let ch = value.ok()?;
        if (ch.is_control() && ch != '\t') || matches!(ch, '\u{2028}' | '\u{2029}') {
            return None;
        }
        let end = used + ch.len_utf8();
        ch.encode_utf8(decoded.get_mut(used..end)?);
        used = end;
    }
    std::str::from_utf8(&decoded[..used]).ok()
}

fn executable_token(command: &str) -> Option<&str> {
    let separators = [' ', '\t'];
    let command = command.trim_start_matches(separators);
    let (path, suffix) = if let Some(quoted) = command.strip_prefix('"') {
        let (path, suffix) = quoted.split_once('"')?;
        if !suffix.is_empty() && !suffix.starts_with(separators) {
            return None;
        }
        (path, suffix)
    } else {
        command.split_at(command.find(separators).unwrap_or(command.len()))
    };
    if path.is_empty() || path.contains(['"', '\t']) {
        return None;
    }
    let mut quoted = false;
    let mut odd_backslashes = false;
    for byte in suffix.bytes() {
        if byte == b'\\' {
            odd_backslashes = !odd_backslashes;
        } else {
            quoted ^= byte == b'"' && !odd_backslashes;
            odd_backslashes = false;
        }
    }
    (!quoted).then_some(path)
}

fn validate_path(path: &str) -> Result<(), DiscoveryPathRejection> {
    use DiscoveryPathRejection::*;
    if path.len() > PATH_UTF8_BYTES || path.encode_utf16().take(PATH_UNITS + 1).count() > PATH_UNITS
    {
        return Err(TooLong);
    }
    // The existing path validator is a pure, bounded lexical check. Its command
    // and parameter labels stay internal and are never exposed by discovery.
    crate::protocol::validate::validate_audio_path_str(path, "discovery", "executable")
        .map_err(|_| UnsupportedSyntax)?;
    let mut components = path[3..].split('\\');
    if components.clone().count() > MAX_COMPONENTS {
        return Err(TooManyComponents);
    }
    if path.contains('%')
        || components.clone().any(|component| {
            let stem = component
                .split('.')
                .next()
                .unwrap_or(component)
                .trim_end_matches(' ');
            crate::protocol::validate::is_dos_reserved_device(stem)
                || ["CONIN$", "CONOUT$", "COM0", "LPT0"]
                    .iter()
                    .any(|name| stem.eq_ignore_ascii_case(name))
        })
    {
        return Err(UnsupportedSyntax);
    }
    if !components
        .next_back()
        .is_some_and(|name| name.eq_ignore_ascii_case("Soundpad.exe"))
    {
        return Err(UnexpectedBasename);
    }
    Ok(())
}

fn record_path(
    report: &mut DiscoveryReport,
    remaining: &mut usize,
    candidate: Result<&str, DiscoveryPathRejection>,
    distribution: Option<InstallationDistribution>,
) -> Result<DiscoveryOutcome, DiscoveryError> {
    let path = match candidate.and_then(|path| validate_path(path).map(|()| path)) {
        Ok(path) => path,
        Err(reason) => return Ok(DiscoveryOutcome::RejectedPath(reason)),
    };
    let index = if let Some(index) = report.candidates.iter().position(|item| item.path == path) {
        index
    } else {
        if path.len() > *remaining {
            return Err(DiscoveryError::ResourceLimit);
        }
        let mut owned = String::new();
        owned
            .try_reserve_exact(path.len())
            .map_err(|_| DiscoveryError::ResourceLimit)?;
        *remaining = remaining
            .checked_sub(owned.capacity())
            .ok_or(DiscoveryError::ResourceLimit)?;
        owned.push_str(path);
        let index = report.candidates.len();
        report.candidates.push(InstallationCandidate {
            path: owned,
            validation: InstallationValidation::Unavailable,
            distribution: Evidence::Unknown,
        });
        index
    };
    if let Some(distribution) = distribution {
        report.candidates[index].distribution.observe(distribution);
    }
    Ok(DiscoveryOutcome::Candidate { index })
}
