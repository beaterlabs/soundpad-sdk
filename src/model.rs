//! Crate-private domain models and validated protocol value types.
//!
//! All types in this module remain `pub(crate)` during M2. Probe-dependent
//! index origins, idle sentinels, and XML schemas will be promoted to the
//! public API only in their owning client/API milestones after Windows probes.

#![forbid(unsafe_code)]

use core::time::Duration;

use crate::error::{InputArgumentKind, InputError};

/// Verified speaker volume on the Soundpad `0..=100` scale.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub(crate) struct Volume(u8);

impl Volume {
    pub(crate) const MIN: Self = Self(0);
    pub(crate) const MAX: Self = Self(100);

    pub(crate) const fn new(level: u8) -> Result<Self, InputError> {
        if level <= 100 {
            Ok(Self(level))
        } else {
            Err(InputError::NumericRange {
                expected: "0..=100",
                command: None,
                parameter: "volume",
            })
        }
    }

    pub(crate) const fn try_from_i32(level: i32) -> Result<Self, InputError> {
        if level >= 0 && level <= 100 {
            Ok(Self(level as u8))
        } else {
            Err(InputError::NumericRange {
                expected: "0..=100",
                command: None,
                parameter: "volume",
            })
        }
    }

    pub(crate) const fn get(self) -> u8 {
        self.0
    }

    pub(crate) const fn as_i32(self) -> i32 {
        self.0 as i32
    }
}

/// Verified signed relative playback jump offset in milliseconds (`DoJumpMs`).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub(crate) struct MillisecondOffset(i32);

impl MillisecondOffset {
    pub(crate) const fn from_millis(ms: i32) -> Self {
        Self(ms)
    }

    pub(crate) const fn forward(ms: u32) -> Result<Self, InputError> {
        if ms <= i32::MAX as u32 {
            Ok(Self(ms as i32))
        } else {
            Err(InputError::NumericRange {
                expected: "0..=2147483647",
                command: None,
                parameter: "delta_ms",
            })
        }
    }

    pub(crate) const fn backward(ms: u32) -> Result<Self, InputError> {
        let neg = -(ms as i64);
        if neg >= i32::MIN as i64 {
            Ok(Self(neg as i32))
        } else {
            Err(InputError::NumericRange {
                expected: "0..=2147483648",
                command: None,
                parameter: "delta_ms",
            })
        }
    }

    pub(crate) const fn as_millis(self) -> i32 {
        self.0
    }
}

/// Provisional absolute seek position in milliseconds (`DoSeekMs`).
///
/// Negative seek behavior (`Soundpad 4.0.29` changelog) remains unverified until
/// probes P07 and P11; values `< 0` are rejected until then.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub(crate) struct SeekPosition(i32);

impl SeekPosition {
    pub(crate) const fn from_millis(ms: i32) -> Result<Self, InputError> {
        if ms >= 0 {
            Ok(Self(ms))
        } else {
            Err(InputError::NumericRange {
                expected: "0..=2147483647",
                command: Some("DoSeekMs"),
                parameter: "time_ms",
            })
        }
    }

    pub(crate) const fn from_u32(ms: u32) -> Result<Self, InputError> {
        if ms <= i32::MAX as u32 {
            Ok(Self(ms as i32))
        } else {
            Err(InputError::NumericRange {
                expected: "0..=2147483647",
                command: Some("DoSeekMs"),
                parameter: "time_ms",
            })
        }
    }

    pub(crate) const fn as_millis(self) -> i32 {
        self.0
    }
}

/// Mutable global sound index (`All sounds` list, one-based for `GetSoundlist`).
///
/// Global indexes shift when entries are added, moved, or removed and are never
/// stable unique identifiers. Bounds on insertion remain provisional pending P10.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub(crate) struct SoundIndex(i32);

impl SoundIndex {
    pub(crate) const fn new(index: i32) -> Result<Self, InputError> {
        if index >= 1 {
            Ok(Self(index))
        } else {
            Err(InputError::InvalidArgument {
                kind: InputArgumentKind::InvalidIndex,
                command: "SoundIndex",
                parameter: "index",
            })
        }
    }

    pub(crate) const fn get(self) -> i32 {
        self.0
    }
}

/// Inclusive one-based sound index range for `GetSoundlist(from,to)`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) struct SoundRange {
    from: SoundIndex,
    to: SoundIndex,
}

impl SoundRange {
    pub(crate) const fn new(from: SoundIndex, to: SoundIndex) -> Result<Self, InputError> {
        if from.get() <= to.get() {
            Ok(Self { from, to })
        } else {
            Err(InputError::InvalidArgument {
                kind: InputArgumentKind::ReversedRange,
                command: "GetSoundlist",
                parameter: "from..=to",
            })
        }
    }

    pub(crate) const fn from(self) -> SoundIndex {
        self.from
    }

    pub(crate) const fn to(self) -> SoundIndex {
        self.to
    }
}

/// Category identifier index (provisional `0..=i32::MAX` pending P10).
///
/// Sentinel `-1` is modeled explicitly by [`CategorySelector`] and [`CategoryParent`]
/// and is never accepted as a concrete `CategoryIndex`.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub(crate) struct CategoryIndex(i32);

impl CategoryIndex {
    pub(crate) const fn new(index: i32) -> Result<Self, InputError> {
        if index >= 0 {
            Ok(Self(index))
        } else {
            Err(InputError::InvalidArgument {
                kind: InputArgumentKind::InvalidIndex,
                command: "CategoryIndex",
                parameter: "category",
            })
        }
    }

    pub(crate) const fn get(self) -> i32 {
        self.0
    }
}

/// Target category selector for category-scoped playback commands (`RC-55`, `RC-57`).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum CategorySelector {
    /// Currently selected category in Soundpad (`-1` on wire).
    Current,
    /// Explicit category index.
    Index(CategoryIndex),
}

impl CategorySelector {
    pub(crate) const fn as_wire_i32(self) -> i32 {
        match self {
            Self::Current => -1,
            Self::Index(idx) => idx.get(),
        }
    }
}

/// Parent category target for `DoAddCategory` (`RC-45`).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum CategoryParent {
    /// Root/bottom of category list (`-1` on wire).
    Root,
    /// Explicit parent category index.
    Index(CategoryIndex),
}

impl CategoryParent {
    pub(crate) const fn as_wire_i32(self) -> i32 {
        match self {
            Self::Root => -1,
            Self::Index(idx) => idx.get(),
        }
    }
}

/// Row within the currently selected category (`DoSelectIndex`, `DoScrollTo`).
///
/// Zero- vs. one-based row indexing remains provisional pending P10; values `< 0`
/// are rejected.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub(crate) struct SoundRow(i32);

impl SoundRow {
    pub(crate) const fn new(row: i32) -> Result<Self, InputError> {
        if row >= 0 {
            Ok(Self(row))
        } else {
            Err(InputError::InvalidArgument {
                kind: InputArgumentKind::InvalidRow,
                command: "SoundRow",
                parameter: "row",
            })
        }
    }

    pub(crate) const fn get(self) -> i32 {
        self.0
    }
}

/// Position of a sound inside a category (`RC-46`, `RC-55`).
///
/// Provisional `1..=i32::MAX` (matching `5 = 5th sound in the category` in
/// SoundpadRemoteControl.java) pending P10 verification on insertion edge cases.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub(crate) struct CategoryPosition(i32);

impl CategoryPosition {
    pub(crate) const fn new(position: i32) -> Result<Self, InputError> {
        if position >= 1 {
            Ok(Self(position))
        } else {
            Err(InputError::InvalidArgument {
                kind: InputArgumentKind::InvalidPosition,
                command: "CategoryPosition",
                parameter: "position",
            })
        }
    }

    pub(crate) const fn get(self) -> i32 {
        self.0
    }
}

/// Playback line routing flags (`renderLine`, `captureLine`).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) struct OutputLines {
    speakers: bool,
    microphone: bool,
}

impl OutputLines {
    pub(crate) const SPEAKERS: Self = Self {
        speakers: true,
        microphone: false,
    };
    pub(crate) const MICROPHONE: Self = Self {
        speakers: false,
        microphone: true,
    };
    pub(crate) const BOTH: Self = Self {
        speakers: true,
        microphone: true,
    };
    pub(crate) const NONE: Self = Self {
        speakers: false,
        microphone: false,
    };

    pub(crate) const fn new(speakers: bool, microphone: bool) -> Self {
        Self {
            speakers,
            microphone,
        }
    }

    pub(crate) const fn speakers(self) -> bool {
        self.speakers
    }

    pub(crate) const fn microphone(self) -> bool {
        self.microphone
    }
}

/// Optional payload selectors for `GetCategories` and `GetCategory`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) struct CategoryFields {
    with_sounds: bool,
    with_icons: bool,
}

impl CategoryFields {
    pub(crate) const METADATA_ONLY: Self = Self {
        with_sounds: false,
        with_icons: false,
    };
    pub(crate) const WITH_SOUNDS: Self = Self {
        with_sounds: true,
        with_icons: false,
    };
    pub(crate) const WITH_ICONS: Self = Self {
        with_sounds: false,
        with_icons: true,
    };
    pub(crate) const WITH_SOUNDS_AND_ICONS: Self = Self {
        with_sounds: true,
        with_icons: true,
    };

    pub(crate) const fn new(with_sounds: bool, with_icons: bool) -> Self {
        Self {
            with_sounds,
            with_icons,
        }
    }

    pub(crate) const fn with_sounds(self) -> bool {
        self.with_sounds
    }

    pub(crate) const fn with_icons(self) -> bool {
        self.with_icons
    }
}

/// Entry removal mode for `DoRemoveSelectedEntries`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum RemovalMode {
    /// Remove selected entries from the Soundpad list only (`false`).
    ListOnly,
    /// Remove from the list and trigger Soundpad's disk-deletion confirmation (`true`).
    ListAndDiskWithConfirmation,
}

impl RemovalMode {
    pub(crate) const fn as_wire_bool(self) -> bool {
        match self {
            Self::ListOnly => false,
            Self::ListAndDiskWithConfirmation => true,
        }
    }
}

/// Verified playback status variants returned by `GetPlayStatus()`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum PlayStatus {
    Stopped,
    Playing,
    Paused,
    Seeking,
}

/// Verified non-negative millisecond playback time/duration reading.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub(crate) struct PlaybackTime(Duration);

impl PlaybackTime {
    pub(crate) const fn from_millis(ms: u64) -> Self {
        Self(Duration::from_millis(ms))
    }

    pub(crate) const fn as_duration(self) -> Duration {
        self.0
    }
}

/// Verified non-negative millisecond recording time reading.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub(crate) struct RecordingTime(Duration);

impl RecordingTime {
    pub(crate) const fn from_millis(ms: u64) -> Self {
        Self(Duration::from_millis(ms))
    }

    pub(crate) const fn as_duration(self) -> Duration {
        self.0
    }
}

/// Signed 64-bit integer recording peak reading pending unit/range verification (P07).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub(crate) struct RecordingPeak(i64);

impl RecordingPeak {
    pub(crate) const fn from_raw(value: i64) -> Self {
        Self(value)
    }

    pub(crate) const fn raw(self) -> i64 {
        self.0
    }
}

/// Parsed three-component Remote Control version returned by
/// `GetRemoteControlVersion()` (for example `1.1.2`).
///
/// Ordered lexicographically by `(major, minor, patch)` so callers can compare
/// version requirements cleanly against vendor Remote Control releases.
///
/// ```
/// use soundpad_sdk::RemoteControlVersion;
///
/// let rc = RemoteControlVersion::new(1, 1, 2);
/// assert!(rc >= RemoteControlVersion::new(1, 0, 0));
/// assert_eq!(rc.to_string(), "1.1.2");
/// ```
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct RemoteControlVersion {
    major: u16,
    minor: u16,
    patch: u16,
}

impl RemoteControlVersion {
    /// Creates a typed three-component Remote Control version.
    pub const fn new(major: u16, minor: u16, patch: u16) -> Self {
        Self {
            major,
            minor,
            patch,
        }
    }

    /// Returns the major version component.
    pub const fn major(self) -> u16 {
        self.major
    }

    /// Returns the minor version component.
    pub const fn minor(self) -> u16 {
        self.minor
    }

    /// Returns the patch version component.
    pub const fn patch(self) -> u16 {
        self.patch
    }
}

impl core::fmt::Display for RemoteControlVersion {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

/// Bounded Soundpad application product version string returned by `GetVersion()`.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct ProductVersion(String);

impl ProductVersion {
    pub(crate) fn new(raw: String) -> Self {
        Self(raw)
    }

    /// Returns the validated, trimmed product version text (for example `"4.0.35"`).
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl AsRef<str> for ProductVersion {
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

impl core::fmt::Display for ProductVersion {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(self.as_str())
    }
}
