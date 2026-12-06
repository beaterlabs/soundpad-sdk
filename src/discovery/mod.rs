//! Caller-owned advisory installation discovery.
#![deny(unsafe_code)]

use std::{fmt, path::Path};

use crate::Evidence;

#[cfg(any(windows, test))]
mod parse;
#[cfg(test)]
mod tests;
#[cfg(windows)]
mod windows;

/// Distribution declared by an explicit discovery input.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InstallationDistribution {
    /// The Steam distribution.
    Steam,
    /// The standalone distribution.
    Standalone,
}

/// A literal executable path supplied by the caller.
#[derive(Clone, Copy)]
pub struct ExplicitInstallation<'a> {
    path: &'a Path,
    distribution: Option<InstallationDistribution>,
}

impl<'a> ExplicitInstallation<'a> {
    /// Borrows a path for validation during discovery.
    pub const fn new(path: &'a Path) -> Self {
        Self {
            path,
            distribution: None,
        }
    }

    /// Attaches an advisory caller declaration.
    pub const fn with_distribution(mut self, distribution: InstallationDistribution) -> Self {
        self.distribution = Some(distribution);
        self
    }

    /// Returns the borrowed path.
    pub const fn path(&self) -> &'a Path {
        self.path
    }

    /// Returns the caller's distribution declaration, if supplied.
    pub const fn distribution(&self) -> Option<InstallationDistribution> {
        self.distribution
    }
}

impl fmt::Debug for ExplicitInstallation<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ExplicitInstallation")
            .field("distribution", &self.distribution)
            .finish_non_exhaustive()
    }
}

/// Owned installation observations from one synchronous scan.
#[derive(Clone, Debug)]
pub struct DiscoveryReport {
    candidates: Vec<InstallationCandidate>,
    observations: Vec<DiscoveryObservation>,
    competing: bool,
}

impl DiscoveryReport {
    /// Returns unique observed path spellings in first-observed order.
    pub fn candidates(&self) -> &[InstallationCandidate] {
        &self.candidates
    }

    /// Returns observations in input and source order, including duplicates.
    pub fn observations(&self) -> &[DiscoveryObservation] {
        &self.observations
    }

    /// Reports whether association slots named different candidate paths.
    pub fn has_competing_registrations(&self) -> bool {
        self.competing
    }

    /// Returns the separate process observation, unverified in M6.
    pub fn process_status(&self) -> ProcessStatus {
        ProcessStatus::Unverified
    }
}

/// A candidate path and the observations about that path.
#[derive(Clone)]
pub struct InstallationCandidate {
    path: String,
    validation: InstallationValidation,
    distribution: Evidence<InstallationDistribution>,
}

impl InstallationCandidate {
    /// Borrows the observed path. It can contain private information.
    pub fn path(&self) -> &Path {
        Path::new(&self.path)
    }

    /// Reports the result of bounded metadata checks.
    pub fn validation(&self) -> InstallationValidation {
        self.validation
    }

    /// Returns the merged advisory declarations for this path.
    pub fn distribution(&self) -> Evidence<InstallationDistribution> {
        self.distribution
    }
}

impl fmt::Debug for InstallationCandidate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("InstallationCandidate")
            .field("validation", &self.validation)
            .field("distribution", &self.distribution)
            .finish_non_exhaustive()
    }
}

/// A bounded observation about one explicit input or one registry slot.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DiscoveryObservation {
    source: DiscoverySource,
    outcome: DiscoveryOutcome,
    distribution: Option<InstallationDistribution>,
}

impl DiscoveryObservation {
    /// Identifies the input or logical registry slot.
    pub fn source(&self) -> DiscoverySource {
        self.source
    }

    /// Returns the outcome, including the candidate index where applicable.
    pub fn outcome(&self) -> DiscoveryOutcome {
        self.outcome
    }

    /// Returns the caller's declared distribution for an explicit input.
    pub fn distribution(&self) -> Option<InstallationDistribution> {
        self.distribution
    }
}

/// Provenance of a discovery observation.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DiscoverySource {
    /// One element of the supplied input slice.
    Explicit {
        /// Zero-based position in the input slice.
        input_index: usize,
    },
    /// A logical registry association slot.
    SoundpadAssociation {
        /// Registry hive requested by discovery.
        hive: AssociationHive,
        /// Requested view selector. Windows can share the underlying key.
        view: RegistryView,
    },
}

impl DiscoverySource {
    /// Returns the static hive-relative key when the source is a registration.
    pub const fn registry_key(self) -> Option<&'static str> {
        match self {
            Self::Explicit { .. } => None,
            Self::SoundpadAssociation { .. } => {
                Some(r"Software\Classes\Soundpad\shell\open\command")
            }
        }
    }

    /// Returns the registry value name. An empty name denotes the default value.
    pub const fn registry_value_name(self) -> Option<&'static str> {
        match self {
            Self::Explicit { .. } => None,
            Self::SoundpadAssociation { .. } => Some(""),
        }
    }
}

/// Windows registry hive for an association observation.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AssociationHive {
    /// The ordinary process user's classes.
    CurrentUser,
    /// Machine classes.
    LocalMachine,
}

/// Requested Windows registry view, which may map to shared storage.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RegistryView {
    /// Requested 32-bit view.
    View32,
    /// Requested 64-bit view.
    View64,
}

/// Outcome for an explicit input or registry slot.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DiscoveryOutcome {
    /// A path parsed successfully. Check its candidate validation separately.
    Candidate {
        /// Index in the same report's candidate slice.
        index: usize,
    },
    /// The registration key or value was absent when observed.
    MissingRegistration,
    /// Permission limited observation.
    AccessLimited,
    /// The value was not a supported string representation.
    UnsupportedValueType,
    /// The value exceeded the read buffer.
    ValueTooLarge,
    /// The value was malformed or did not contain an unambiguous executable token.
    MalformedRegistration,
    /// The extracted or explicit path failed discovery validation.
    RejectedPath(DiscoveryPathRejection),
    /// An OS failure prevented observation.
    Unavailable,
    /// This source has yet to be enabled by qualification.
    SourceUnqualified,
}

/// Bounded reason why a candidate path was rejected.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DiscoveryPathRejection {
    /// The path exceeds the discovery length bound.
    TooLong,
    /// The path exceeds the discovery component bound.
    TooManyComponents,
    /// The path could not be represented as valid Unicode.
    InvalidUnicode,
    /// The path uses unsupported drive or component syntax.
    UnsupportedSyntax,
    /// The final component is not the expected executable basename.
    UnexpectedBasename,
}

/// Metadata observed for a syntactically valid candidate path.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InstallationValidation {
    /// The bounded drive and attribute observations matched.
    Validated,
    /// The drive or file path was absent at observation time.
    Missing,
    /// Access or sharing limitations prevented observation.
    AccessLimited,
    /// A mapping, reparse point or other provenance limitation prevented validation.
    AmbiguousProvenance,
    /// The path components do not describe a file under directories.
    UnexpectedFileType,
    /// An unclassified OS failure prevented validation.
    Unavailable,
}

/// Failure that prevents returning a complete discovery report.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DiscoveryError {
    /// Native installation discovery is Windows-only.
    UnsupportedPlatform,
    /// More than eight explicit inputs were supplied.
    TooManyExplicitPaths,
    /// The scan could not allocate its bounded storage.
    ResourceLimit,
}

impl fmt::Display for DiscoveryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::UnsupportedPlatform => "Soundpad installation discovery requires Windows",
            Self::TooManyExplicitPaths => "discovery accepts at most eight explicit paths",
            Self::ResourceLimit => "discovery storage budget unavailable",
        })
    }
}

impl std::error::Error for DiscoveryError {}

/// Independent process status. M6 discovery always reports unverified.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProcessStatus {
    /// No qualified process observation.
    Unverified,
    /// Positive process evidence tied to executable identity.
    Running,
    /// A qualified complete search found no matching process.
    NotRunning,
}

/// Observes explicit paths and qualified Soundpad registrations synchronously.
///
/// Results are advisory and can become stale immediately. Drive and attribute
/// observations do not establish containment, identity, or future path safety.
/// The caller owns the blocking operation. It requires no async runtime and
/// offers no cancellation or wall-clock deadline.
///
/// # Errors
///
/// Returns a typed error for an unsupported platform, too many explicit
/// inputs, or a resource limit. Per-source failures are recorded in the report.
pub fn discover_installations(
    explicit: &[ExplicitInstallation<'_>],
) -> Result<DiscoveryReport, DiscoveryError> {
    #[cfg(windows)]
    {
        // Each slot requires separate P14 approval before changing this table.
        const QUALIFIED_SOURCES: [bool; 4] = [false; 4];
        parse::scan(explicit, QUALIFIED_SOURCES, &mut windows::WindowsDiscovery)
    }
    #[cfg(not(windows))]
    {
        let _ = explicit;
        Err(DiscoveryError::UnsupportedPlatform)
    }
}
