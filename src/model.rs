//! Public domain models and private wire conversions.

#![forbid(unsafe_code)]

use core::time::Duration;

use crate::error::{Error, InputArgumentKind, InputError};

// Also compiled via #[path] by the checkout-only portable fuzz harness.
#[path = "model/structured.rs"]
mod structured;
pub use structured::{Category, CategoryField, CategoryTree, CategoryView, Sound, SoundList};
pub(crate) use structured::{CategoryNode, SoundParts};

/// Verified speaker volume on the Soundpad `0..=100` scale.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Volume(u8);

impl Volume {
    /// Validates a speaker volume in the inclusive range 0–100.
    ///
    /// # Errors
    /// Returns a redacted validation error if the value is outside the accepted domain.
    pub fn try_new(level: u8) -> Result<Self, Error> {
        Self::new(level).map_err(Error::from_model_input)
    }

    /// Minimum speaker volume.
    pub const MIN: Self = Self(0);
    /// Maximum speaker volume.
    pub const MAX: Self = Self(100);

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

    /// Returns the volume on the 0–100 scale.
    pub const fn get(self) -> u8 {
        self.0
    }

    pub(crate) const fn as_i32(self) -> i32 {
        self.0 as i32
    }
}

/// Verified signed relative playback jump offset in milliseconds (`DoJumpMs`).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct MillisecondOffset(i32);

impl MillisecondOffset {
    /// Validates a forward jump magnitude that fits in a signed wire integer.
    ///
    /// # Errors
    /// Returns a redacted validation error if the value is outside the accepted domain.
    pub fn try_forward(ms: u32) -> Result<Self, Error> {
        Self::forward(ms).map_err(Error::from_model_input)
    }

    /// Creates an offset in signed milliseconds.
    pub const fn from_millis(ms: i32) -> Self {
        Self(ms)
    }

    /// Validates a backward jump magnitude up to 2,147,483,648 milliseconds.
    ///
    /// # Errors
    /// Returns a redacted validation error if the magnitude exceeds the signed wire domain.
    pub fn try_backward(ms: u32) -> Result<Self, Error> {
        Self::backward(ms).map_err(Error::from_model_input)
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

    /// Returns the value in milliseconds.
    pub const fn as_millis(self) -> i32 {
        self.0
    }
}

/// Provisional absolute seek position in milliseconds (`DoSeekMs`).
///
/// Negative seek behavior (`Soundpad 4.0.29` changelog) remains unverified until
/// probes P07 and P11; values `< 0` are rejected until then.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct SeekPosition(i32);

impl SeekPosition {
    /// Validates a nonnegative absolute seek position in milliseconds.
    ///
    /// # Errors
    /// Returns a redacted validation error if the value is outside the accepted domain.
    pub fn try_from_millis(ms: i32) -> Result<Self, Error> {
        Self::from_millis(ms).map_err(Error::from_model_input)
    }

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

    #[cfg(test)]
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

    /// Returns the value in milliseconds.
    pub const fn as_millis(self) -> i32 {
        self.0
    }
}

/// Mutable global sound index (`All sounds` list, one-based for `GetSoundlist`).
///
/// Global indexes shift when entries are added, moved, or removed and are never
/// stable unique identifiers. Bounds on insertion remain provisional pending P10.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct SoundIndex(i32);

impl SoundIndex {
    /// Validates a positive global sound index.
    ///
    /// # Errors
    /// Returns a redacted validation error if the value is outside the accepted domain.
    pub fn try_new(index: i32) -> Result<Self, Error> {
        Self::new(index).map_err(Error::from_model_input)
    }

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

    /// Returns the numeric index or position.
    pub const fn get(self) -> i32 {
        self.0
    }
}

/// Inclusive one-based sound index range for `GetSoundlist(from,to)`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct SoundRange {
    from: SoundIndex,
    to: SoundIndex,
}

impl SoundRange {
    /// Validates an inclusive range whose first index does not exceed its last.
    ///
    /// # Errors
    /// Returns a redacted validation error if the value is outside the accepted domain.
    pub fn try_new(from: SoundIndex, through: SoundIndex) -> Result<Self, Error> {
        Self::new(from, through).map_err(Error::from_model_input)
    }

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

    /// Returns the first index of the inclusive range.
    pub const fn from(self) -> SoundIndex {
        self.from
    }

    /// Returns the last index of the inclusive range.
    pub const fn through(self) -> SoundIndex {
        self.to()
    }

    pub(crate) const fn to(self) -> SoundIndex {
        self.to
    }
}

/// Category identifier index (provisional `0..=i32::MAX` pending P10).
///
/// This index can become stale as categories change.
/// Sentinel `-1` is modeled explicitly by [`CategorySelector`] and [`CategoryParent`]
/// and is never accepted as a concrete `CategoryIndex`.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct CategoryIndex(i32);

impl CategoryIndex {
    /// Validates a nonnegative concrete category index.
    ///
    /// # Errors
    /// Returns a redacted validation error if the value is outside the accepted domain.
    pub fn try_new(index: i32) -> Result<Self, Error> {
        Self::new(index).map_err(Error::from_model_input)
    }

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

    /// Returns the numeric index or position.
    pub const fn get(self) -> i32 {
        self.0
    }
}

/// Target category selector for category-scoped playback commands (`RC-55`, `RC-57`).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[non_exhaustive]
pub enum CategorySelector {
    /// Currently selected category in Soundpad (`-1` on wire).
    Current,
    /// Explicit category index.
    Index(CategoryIndex),
}

impl CategorySelector {
    /// Returns the explicit category index, if one was selected.
    pub const fn as_index(self) -> Option<CategoryIndex> {
        match self {
            Self::Index(index) => Some(index),
            _ => None,
        }
    }

    pub(crate) const fn as_wire_i32(self) -> i32 {
        match self {
            Self::Current => -1,
            Self::Index(idx) => idx.get(),
        }
    }
}

/// Parent category target for `DoAddCategory` (`RC-45`).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[non_exhaustive]
pub enum CategoryParent {
    /// Root/bottom of category list (`-1` on wire).
    Root,
    /// Explicit parent category index.
    Index(CategoryIndex),
}

impl CategoryParent {
    /// Returns the explicit category index, if one was selected.
    pub const fn as_index(self) -> Option<CategoryIndex> {
        match self {
            Self::Index(index) => Some(index),
            _ => None,
        }
    }

    pub(crate) const fn as_wire_i32(self) -> i32 {
        match self {
            Self::Root => -1,
            Self::Index(idx) => idx.get(),
        }
    }
}

/// Row within the currently selected category (`DoSelectIndex`, `DoScrollTo`).
///
/// Rows can shift with selection and list edits.
/// Zero- vs. one-based row indexing remains provisional pending P10; values `< 0`
/// are rejected.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct SoundRow(i32);

impl SoundRow {
    /// Validates a nonnegative visible row. The first row origin remains provisional.
    ///
    /// # Errors
    /// Returns a redacted validation error if the value is outside the accepted domain.
    pub fn try_new(row: i32) -> Result<Self, Error> {
        Self::new(row).map_err(Error::from_model_input)
    }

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

    /// Returns the numeric index or position.
    pub const fn get(self) -> i32 {
        self.0
    }
}

/// Position of a sound inside a category (`RC-46`, `RC-55`).
///
/// Provisional `1..=i32::MAX` (matching `5 = 5th sound in the category` in
/// SoundpadRemoteControl.java) pending P10 verification on insertion edge cases.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct CategoryPosition(i32);

impl CategoryPosition {
    /// Validates a positive category position. Insertion endpoints remain provisional.
    ///
    /// # Errors
    /// Returns a redacted validation error if the value is outside the accepted domain.
    pub fn try_new(position: i32) -> Result<Self, Error> {
        Self::new(position).map_err(Error::from_model_input)
    }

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

    /// Returns the numeric index or position.
    pub const fn get(self) -> i32 {
        self.0
    }
}

/// Playback line routing flags (`renderLine`, `captureLine`).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct OutputLines {
    speakers: bool,
    microphone: bool,
}

impl OutputLines {
    /// Routes output to speakers only.
    pub const SPEAKERS: Self = Self {
        speakers: true,
        microphone: false,
    };
    /// Routes output to the microphone line only.
    pub const MICROPHONE: Self = Self {
        speakers: false,
        microphone: true,
    };
    /// Routes output to both lines.
    pub const BOTH: Self = Self {
        speakers: true,
        microphone: true,
    };
    #[cfg(test)]
    pub(crate) const NONE: Self = Self {
        speakers: false,
        microphone: false,
    };

    /// Selects playback on at least one output line.
    ///
    /// # Errors
    /// Returns a validation error when both flags are false. This is SDK input
    /// policy. The real server's behavior for that flag pair is unverified.
    pub fn try_new(speakers: bool, microphone: bool) -> Result<Self, Error> {
        if !speakers && !microphone {
            return Err(Error::from_model_input(InputError::InvalidArgument {
                kind: InputArgumentKind::EmptyValue,
                command: "OutputLines",
                parameter: "lines",
            }));
        }
        Ok(Self::new(speakers, microphone))
    }

    pub(crate) const fn new(speakers: bool, microphone: bool) -> Self {
        Self {
            speakers,
            microphone,
        }
    }

    /// Returns whether speaker output was selected.
    pub const fn speakers(self) -> bool {
        self.speakers
    }

    /// Returns whether microphone output was selected.
    pub const fn microphone(self) -> bool {
        self.microphone
    }
}

/// Optional payload selectors for `GetCategories` and `GetCategory`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct CategoryFields {
    with_sounds: bool,
    with_icons: bool,
}

impl CategoryFields {
    /// Requests category metadata without sounds or icons.
    pub const METADATA_ONLY: Self = Self {
        with_sounds: false,
        with_icons: false,
    };
    /// Requests sounds without icons.
    pub const WITH_SOUNDS: Self = Self {
        with_sounds: true,
        with_icons: false,
    };
    /// Requests icons without sounds.
    pub const WITH_ICONS: Self = Self {
        with_sounds: false,
        with_icons: true,
    };
    /// Requests both sounds and icons.
    pub const WITH_SOUNDS_AND_ICONS: Self = Self {
        with_sounds: true,
        with_icons: true,
    };

    /// Creates an explicit pair of requested category fields.
    pub const fn new(with_sounds: bool, with_icons: bool) -> Self {
        Self {
            with_sounds,
            with_icons,
        }
    }

    /// Returns whether sounds were requested.
    pub const fn with_sounds(self) -> bool {
        self.with_sounds
    }

    /// Returns whether icons were requested.
    pub const fn with_icons(self) -> bool {
        self.with_icons
    }
}

/// Entry removal mode for `DoRemoveSelectedEntries`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[non_exhaustive]
pub enum RemovalMode {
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
#[non_exhaustive]
pub enum PlayStatus {
    /// Soundpad reports playback as stopped.
    Stopped,
    /// Soundpad reports playback as playing.
    Playing,
    /// Soundpad reports playback as paused.
    Paused,
    /// Soundpad reports playback as seeking.
    Seeking,
}

/// Nonnegative playback time in milliseconds as parsed by the SDK.
/// Idle sentinels remain unverified.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct PlaybackTime(Duration);

impl PlaybackTime {
    pub(crate) const fn from_millis(ms: u64) -> Self {
        Self(Duration::from_millis(ms))
    }

    /// Returns the reading as a duration.
    pub const fn as_duration(self) -> Duration {
        self.0
    }
}

/// Nonnegative recording time in milliseconds as parsed by the SDK.
/// Idle sentinels remain unverified.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct RecordingTime(Duration);

impl RecordingTime {
    pub(crate) const fn from_millis(ms: u64) -> Self {
        Self(Duration::from_millis(ms))
    }

    /// Returns the reading as a duration.
    pub const fn as_duration(self) -> Duration {
        self.0
    }
}

/// Signed 64-bit integer recording peak reading pending unit/range verification (P07).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct RecordingPeak(i64);

impl RecordingPeak {
    pub(crate) const fn from_raw(value: i64) -> Self {
        Self(value)
    }

    /// Returns the raw peak integer. Its units remain unverified.
    pub const fn raw(self) -> i64 {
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
/// `Debug` redacts it. `Display` and the text accessors expose peer-supplied text.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct ProductVersion(String);

impl core::fmt::Debug for ProductVersion {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str("ProductVersion(<redacted>)")
    }
}

impl ProductVersion {
    pub(crate) fn new(raw: String) -> Self {
        Self(raw)
    }

    /// Returns the validated product version text with surrounding spaces preserved.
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

impl TryFrom<u8> for Volume {
    type Error = Error;
    fn try_from(value: u8) -> Result<Self, Error> {
        Self::try_new(value)
    }
}

impl TryFrom<i32> for Volume {
    type Error = Error;
    fn try_from(value: i32) -> Result<Self, Error> {
        Self::try_from_i32(value).map_err(Error::from_model_input)
    }
}

impl From<Volume> for u8 {
    fn from(value: Volume) -> Self {
        value.get()
    }
}

impl From<PlaybackTime> for Duration {
    fn from(value: PlaybackTime) -> Self {
        value.as_duration()
    }
}

impl From<RecordingTime> for Duration {
    fn from(value: RecordingTime) -> Self {
        value.as_duration()
    }
}
