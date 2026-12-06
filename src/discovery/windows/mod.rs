//! Windows discovery adapter. Native calls stay in the FFI module.
#![deny(unsafe_code)]

mod ffi;

use super::parse::{DiscoveryIo, PATH_UNITS, REGISTRY_BYTES};
use super::{AssociationHive, DiscoveryOutcome, InstallationValidation, RegistryView};

pub(super) struct WindowsDiscovery;

impl DiscoveryIo for WindowsDiscovery {
    fn registry(
        &mut self,
        hive: AssociationHive,
        view: RegistryView,
        buffer: &mut [u8; REGISTRY_BYTES],
    ) -> Result<usize, DiscoveryOutcome> {
        ffi::query_association(hive, view, buffer)
    }

    fn attributes(&mut self, path: &str) -> InstallationValidation {
        observe_path(path, ffi::observe_drive, ffi::attributes)
    }
}

fn observe_path(
    path: &str,
    observe_drive: impl FnOnce(u16) -> Result<(), InstallationValidation>,
    mut attributes: impl FnMut(&[u16]) -> Result<ffi::Attributes, InstallationValidation>,
) -> InstallationValidation {
    use InstallationValidation::*;

    let mut wide = [0; PATH_UNITS + 1];
    let mut len = 0;
    for unit in path.encode_utf16() {
        let Some(cell) = wide.get_mut(len).filter(|_| len < PATH_UNITS) else {
            return AmbiguousProvenance;
        };
        *cell = unit;
        len += 1;
    }
    let [drive, colon, slash, ..] = wide;
    if len < 4 || colon != u16::from(b':') || slash != u16::from(b'\\') {
        return AmbiguousProvenance;
    }

    if let Err(status) = observe_drive(drive) {
        return status;
    }

    // Every prefix is terminated in the same scratch buffer and restored
    // immediately. Stop before probing any descendant of an observed link.
    let root = [drive, colon, slash, 0];
    if let Err(status) = require_attributes(attributes(&root), true) {
        return status;
    }
    for index in 3..len {
        if wide[index] == slash {
            wide[index] = 0;
            let verdict = require_attributes(attributes(&wide[..=index]), true);
            wide[index] = slash;
            if let Err(status) = verdict {
                return status;
            }
        }
    }
    require_attributes(attributes(&wide[..=len]), false)
        .map_or_else(|reason| reason, |()| Validated)
}

fn require_attributes(
    observed: Result<ffi::Attributes, InstallationValidation>,
    directory: bool,
) -> Result<(), InstallationValidation> {
    let observed = observed?;
    if observed.reparse {
        return Err(InstallationValidation::AmbiguousProvenance);
    }
    if observed.directory != directory || observed.device {
        return Err(InstallationValidation::UnexpectedFileType);
    }
    Ok(())
}
