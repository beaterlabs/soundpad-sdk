//! Read-only Win32 discovery calls and HKEY ownership.
#![allow(
    unsafe_code,
    reason = "Reviewed read-only Windows installation discovery boundary"
)]
#![deny(unsafe_op_in_unsafe_fn)]

use std::{ptr, rc::Rc};

use windows_sys::Win32::Foundation::{
    ERROR_ACCESS_DENIED, ERROR_FILE_NOT_FOUND, ERROR_INSUFFICIENT_BUFFER, ERROR_INVALID_DRIVE,
    ERROR_MORE_DATA, ERROR_NO_SUCH_DEVICE, ERROR_PATH_NOT_FOUND, ERROR_SHARING_VIOLATION,
    ERROR_SUCCESS, GetLastError,
};
use windows_sys::Win32::Storage::FileSystem::{
    FILE_ATTRIBUTE_DEVICE, FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_REPARSE_POINT, GetDriveTypeW,
    GetFileAttributesW, INVALID_FILE_ATTRIBUTES, QueryDosDeviceW,
};
use windows_sys::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_QUERY_VALUE, KEY_WOW64_32KEY, KEY_WOW64_64KEY,
    REG_SZ, RegCloseKey, RegOpenKeyExW, RegQueryValueExW,
};

use super::super::{
    AssociationHive, DiscoveryOutcome, DiscoverySource, InstallationValidation, RegistryView,
    parse::REGISTRY_BYTES,
};

const MAPPING_UNITS: usize = 4096;
// GetDriveTypeW result values. The binding constants live behind an unrelated
// feature. Use their documented Win32 values without enabling that feature.
const DRIVE_NO_ROOT_DIR: u32 = 1;
const DRIVE_FIXED: u32 = 3;

struct Key {
    raw: HKEY,
    thread: std::marker::PhantomData<Rc<()>>,
}

impl Key {
    fn open(
        hive: AssociationHive,
        view: RegistryView,
        key: &str,
    ) -> Result<Self, DiscoveryOutcome> {
        let mut wide = [0; 64];
        if key.is_empty() || key.len() >= wide.len() || key.as_bytes().contains(&0) {
            return Err(DiscoveryOutcome::Unavailable);
        }
        for (target, unit) in wide.iter_mut().zip(key.encode_utf16()) {
            *target = unit;
        }
        let predefined = match hive {
            AssociationHive::CurrentUser => HKEY_CURRENT_USER,
            AssociationHive::LocalMachine => HKEY_LOCAL_MACHINE,
        };
        let selector = match view {
            RegistryView::View32 => KEY_WOW64_32KEY,
            RegistryView::View64 => KEY_WOW64_64KEY,
        };
        let mut raw = ptr::null_mut();
        // SAFETY: predefined is borrowed; wide is a nonempty terminated key
        // and raw is a separate writable HKEY output. The mask is read-only.
        let status = unsafe {
            RegOpenKeyExW(
                predefined,
                wide.as_ptr(),
                0,
                KEY_QUERY_VALUE | selector,
                &mut raw,
            )
        };
        if status != ERROR_SUCCESS {
            return Err(registry_error(status));
        }
        if raw.is_null() || raw == predefined {
            return Err(DiscoveryOutcome::Unavailable);
        }
        Ok(Self {
            raw,
            thread: std::marker::PhantomData,
        })
    }

    fn read_default(&self, buffer: &mut [u8; REGISTRY_BYTES]) -> Result<usize, DiscoveryOutcome> {
        let mut value_type = 0;
        let mut len = REGISTRY_BYTES as u32;
        // SAFETY: self owns an open key. Null name selects the default value.
        // Outputs are disjoint and the initialized buffer has len bytes.
        let status = unsafe {
            RegQueryValueExW(
                self.raw,
                ptr::null(),
                ptr::null(),
                &mut value_type,
                buffer.as_mut_ptr(),
                &mut len,
            )
        };
        value_length(status, value_type, len)
    }
}

fn value_length(status: u32, value_type: u32, len: u32) -> Result<usize, DiscoveryOutcome> {
    if status != ERROR_SUCCESS {
        return Err(registry_error(status));
    }
    if len as usize > REGISTRY_BYTES {
        return Err(DiscoveryOutcome::ValueTooLarge);
    }
    if value_type != REG_SZ {
        return Err(DiscoveryOutcome::UnsupportedValueType);
    }
    Ok(len as usize)
}

impl Drop for Key {
    fn drop(&mut self) {
        // SAFETY: this is the only owner of the opened non-predefined HKEY.
        unsafe { RegCloseKey(self.raw) };
    }
}

pub(super) fn query_association(
    hive: AssociationHive,
    view: RegistryView,
    buffer: &mut [u8; REGISTRY_BYTES],
) -> Result<usize, DiscoveryOutcome> {
    let source = DiscoverySource::SoundpadAssociation { hive, view };
    let key = source.registry_key().ok_or(DiscoveryOutcome::Unavailable)?;
    Key::open(hive, view, key)?.read_default(buffer)
}

fn registry_error(status: u32) -> DiscoveryOutcome {
    match status {
        ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND => DiscoveryOutcome::MissingRegistration,
        ERROR_ACCESS_DENIED => DiscoveryOutcome::AccessLimited,
        ERROR_MORE_DATA => DiscoveryOutcome::ValueTooLarge,
        _ => DiscoveryOutcome::Unavailable,
    }
}

fn direct_volume_mapping(mapping: &[u16]) -> bool {
    if mapping.len() < 3 || !mapping.ends_with(&[0, 0]) {
        return false;
    }
    let entries = &mapping[..mapping.len() - 2];
    let mut strings = entries.split(|unit| *unit == 0);
    let Some(first) = strings.next() else {
        return false;
    };
    const PREFIX: &[u8] = br"\Device\HarddiskVolume";
    let Some((head, digits)) = first.split_at_checked(PREFIX.len()) else {
        return false;
    };
    head.iter()
        .zip(PREFIX)
        .all(|(&unit, &byte)| u8::try_from(unit).is_ok_and(|unit| unit.eq_ignore_ascii_case(&byte)))
        && !digits.is_empty()
        && digits
            .iter()
            .all(|&unit| u8::try_from(unit).is_ok_and(|unit| unit.is_ascii_digit()))
        && strings.all(|entry| !entry.is_empty())
}

pub(super) fn observe_drive(drive: u16) -> Result<(), InstallationValidation> {
    use InstallationValidation::*;
    if !u8::try_from(drive).is_ok_and(|byte| byte.is_ascii_alphabetic()) {
        return Err(AmbiguousProvenance);
    }
    let dos = [drive, u16::from(b':'), 0];
    let mut mapping = [0; MAPPING_UNITS];
    // SAFETY: dos is terminated and the initialized output holds MAPPING_UNITS u16s.
    let count =
        unsafe { QueryDosDeviceW(dos.as_ptr(), mapping.as_mut_ptr(), MAPPING_UNITS as u32) };
    if count == 0 {
        return Err(match last_error() {
            ERROR_INSUFFICIENT_BUFFER => AmbiguousProvenance,
            error => file_error(error),
        });
    }
    if !mapping
        .get(..count as usize)
        .is_some_and(direct_volume_mapping)
    {
        return Err(AmbiguousProvenance);
    }
    let root = [drive, u16::from(b':'), u16::from(b'\\'), 0];
    // SAFETY: root is a terminated drive root with its required trailing slash.
    match unsafe { GetDriveTypeW(root.as_ptr()) } {
        DRIVE_FIXED => Ok(()),
        DRIVE_NO_ROOT_DIR => Err(Missing),
        _ => Err(AmbiguousProvenance),
    }
}

pub(super) struct Attributes {
    pub(super) directory: bool,
    pub(super) device: bool,
    pub(super) reparse: bool,
}

pub(super) fn attributes(path: &[u16]) -> Result<Attributes, InstallationValidation> {
    let Some((&0, content)) = path.split_last() else {
        return Err(InstallationValidation::AmbiguousProvenance);
    };
    if content.contains(&0) || content.is_empty() {
        return Err(InstallationValidation::AmbiguousProvenance);
    }
    // SAFETY: the immutable buffer is nonempty, terminated and owned by the
    // caller throughout the call. The API does not retain the pointer.
    let value = unsafe { GetFileAttributesW(path.as_ptr()) };
    if value == INVALID_FILE_ATTRIBUTES {
        return Err(file_error(last_error()));
    }
    Ok(Attributes {
        directory: value & FILE_ATTRIBUTE_DIRECTORY != 0,
        device: value & FILE_ATTRIBUTE_DEVICE != 0,
        reparse: value & FILE_ATTRIBUTE_REPARSE_POINT != 0,
    })
}

fn last_error() -> u32 {
    // SAFETY: no parameters; callers read it immediately after an indicated
    // failure and on the same thread as the failing operation.
    unsafe { GetLastError() }
}

fn file_error(status: u32) -> InstallationValidation {
    use InstallationValidation::*;
    match status {
        ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND | ERROR_INVALID_DRIVE
        | ERROR_NO_SUCH_DEVICE => Missing,
        ERROR_ACCESS_DENIED | ERROR_SHARING_VIOLATION => AccessLimited,
        _ => Unavailable,
    }
}

#[cfg(test)]
mod tests;
