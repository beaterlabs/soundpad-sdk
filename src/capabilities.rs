//! Portable, bounded evidence and documented command prerequisites.
#![forbid(unsafe_code)]

use std::{fmt, sync::Arc};

use crate::protocol::command::CommandId;
use crate::{Error, ProductVersion, RemoteControlVersion};

pub(crate) const FIRST_TRIAL_QUERY_RC: RemoteControlVersion = RemoteControlVersion::new(1, 1, 2);

/// Evidence that may be absent or contradicted by another observation.
#[non_exhaustive]
#[derive(Clone, Copy, Eq, PartialEq)]
pub enum Evidence<T> {
    /// No applicable observation.
    Unknown,
    /// An applicable observation.
    Observed(T),
    /// Applicable observations conflict.
    Conflicting,
}

impl<T> fmt::Debug for Evidence<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Unknown => "Unknown",
            Self::Observed(_) => "Observed",
            Self::Conflicting => "Conflicting",
        })
    }
}

impl<T: Eq> Evidence<T> {
    pub(crate) fn observe(&mut self, reading: T) {
        match self {
            Self::Unknown => *self = Self::Observed(reading),
            Self::Observed(prior) if *prior != reading => *self = Self::Conflicting,
            Self::Observed(_) | Self::Conflicting => {}
        }
    }
}

/// Advisory availability of the fixed local named-pipe endpoint.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EndpointStatus {
    /// No applicable endpoint observation.
    Unverified,
    /// The pipe opened successfully.
    Opened,
    /// A successful typed exchange completed on the open session.
    Reachable,
    /// The pipe was absent during a connection attempt.
    Missing,
    /// The pipe remained busy during a connection attempt.
    Busy,
    /// The OS denied access.
    Denied,
    /// A failure prevented establishing or continuing the connection.
    Unavailable,
}

/// Edition reported by an explicit trial query.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SessionEdition {
    /// The server returned a successful true result.
    Trial,
    /// The server returned a successful false result.
    NonTrial,
}

/// One command form in the SDK's documented Remote Control matrix.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum CommandForm {
    /// Form RC-01 in the documented SDK command matrix.
    Rc01,
    /// Form RC-02 in the documented SDK command matrix.
    Rc02,
    /// Form RC-03 in the documented SDK command matrix.
    Rc03,
    /// Form RC-04 in the documented SDK command matrix.
    Rc04,
    /// Form RC-05 in the documented SDK command matrix.
    Rc05,
    /// Form RC-06 in the documented SDK command matrix.
    Rc06,
    /// Form RC-07 in the documented SDK command matrix.
    Rc07,
    /// Form RC-08 in the documented SDK command matrix.
    Rc08,
    /// Form RC-09 in the documented SDK command matrix.
    Rc09,
    /// Form RC-10 in the documented SDK command matrix.
    Rc10,
    /// Form RC-11 in the documented SDK command matrix.
    Rc11,
    /// Form RC-12 in the documented SDK command matrix.
    Rc12,
    /// Form RC-13 in the documented SDK command matrix.
    Rc13,
    /// Form RC-14 in the documented SDK command matrix.
    Rc14,
    /// Form RC-15 in the documented SDK command matrix.
    Rc15,
    /// Form RC-16 in the documented SDK command matrix.
    Rc16,
    /// Form RC-17 in the documented SDK command matrix.
    Rc17,
    /// Form RC-18 in the documented SDK command matrix.
    Rc18,
    /// Form RC-19 in the documented SDK command matrix.
    Rc19,
    /// Form RC-20 in the documented SDK command matrix.
    Rc20,
    /// Form RC-21 in the documented SDK command matrix.
    Rc21,
    /// Form RC-22 in the documented SDK command matrix.
    Rc22,
    /// Form RC-23 in the documented SDK command matrix.
    Rc23,
    /// Form RC-24 in the documented SDK command matrix.
    Rc24,
    /// Form RC-25 in the documented SDK command matrix.
    Rc25,
    /// Form RC-26 in the documented SDK command matrix.
    Rc26,
    /// Form RC-27 in the documented SDK command matrix.
    Rc27,
    /// Form RC-28 in the documented SDK command matrix.
    Rc28,
    /// Form RC-29 in the documented SDK command matrix.
    Rc29,
    /// Form RC-30 in the documented SDK command matrix.
    Rc30,
    /// Form RC-31 in the documented SDK command matrix.
    Rc31,
    /// Form RC-32 in the documented SDK command matrix.
    Rc32,
    /// Form RC-33 in the documented SDK command matrix.
    Rc33,
    /// Form RC-34 in the documented SDK command matrix.
    Rc34,
    /// Form RC-35 in the documented SDK command matrix.
    Rc35,
    /// Form RC-36 in the documented SDK command matrix.
    Rc36,
    /// Form RC-37 in the documented SDK command matrix.
    Rc37,
    /// Form RC-38 in the documented SDK command matrix.
    Rc38,
    /// Form RC-39 in the documented SDK command matrix.
    Rc39,
    /// Form RC-40 in the documented SDK command matrix.
    Rc40,
    /// Form RC-41 in the documented SDK command matrix.
    Rc41,
    /// Form RC-42 in the documented SDK command matrix.
    Rc42,
    /// Form RC-43 in the documented SDK command matrix.
    Rc43,
    /// Form RC-44 in the documented SDK command matrix.
    Rc44,
    /// Form RC-45 in the documented SDK command matrix.
    Rc45,
    /// Form RC-46 in the documented SDK command matrix.
    Rc46,
    /// Form RC-47 in the documented SDK command matrix.
    Rc47,
    /// Form RC-48 in the documented SDK command matrix.
    Rc48,
    /// Form RC-49 in the documented SDK command matrix.
    Rc49,
    /// Form RC-50 in the documented SDK command matrix.
    Rc50,
    /// Form RC-51 in the documented SDK command matrix.
    Rc51,
    /// Form RC-52 in the documented SDK command matrix.
    Rc52,
    /// Form RC-53 in the documented SDK command matrix.
    Rc53,
    /// Form RC-54 in the documented SDK command matrix.
    Rc54,
    /// Form RC-55 in the documented SDK command matrix.
    Rc55,
    /// Form RC-56 in the documented SDK command matrix.
    Rc56,
    /// Form RC-57 in the documented SDK command matrix.
    Rc57,
    /// Form RC-58 in the documented SDK command matrix.
    Rc58,
}

impl CommandForm {
    pub(crate) const fn id(self) -> CommandId {
        match self {
            Self::Rc01 => CommandId::Rc01,
            Self::Rc02 => CommandId::Rc02,
            Self::Rc03 => CommandId::Rc03,
            Self::Rc04 => CommandId::Rc04,
            Self::Rc05 => CommandId::Rc05,
            Self::Rc06 => CommandId::Rc06,
            Self::Rc07 => CommandId::Rc07,
            Self::Rc08 => CommandId::Rc08,
            Self::Rc09 => CommandId::Rc09,
            Self::Rc10 => CommandId::Rc10,
            Self::Rc11 => CommandId::Rc11,
            Self::Rc12 => CommandId::Rc12,
            Self::Rc13 => CommandId::Rc13,
            Self::Rc14 => CommandId::Rc14,
            Self::Rc15 => CommandId::Rc15,
            Self::Rc16 => CommandId::Rc16,
            Self::Rc17 => CommandId::Rc17,
            Self::Rc18 => CommandId::Rc18,
            Self::Rc19 => CommandId::Rc19,
            Self::Rc20 => CommandId::Rc20,
            Self::Rc21 => CommandId::Rc21,
            Self::Rc22 => CommandId::Rc22,
            Self::Rc23 => CommandId::Rc23,
            Self::Rc24 => CommandId::Rc24,
            Self::Rc25 => CommandId::Rc25,
            Self::Rc26 => CommandId::Rc26,
            Self::Rc27 => CommandId::Rc27,
            Self::Rc28 => CommandId::Rc28,
            Self::Rc29 => CommandId::Rc29,
            Self::Rc30 => CommandId::Rc30,
            Self::Rc31 => CommandId::Rc31,
            Self::Rc32 => CommandId::Rc32,
            Self::Rc33 => CommandId::Rc33,
            Self::Rc34 => CommandId::Rc34,
            Self::Rc35 => CommandId::Rc35,
            Self::Rc36 => CommandId::Rc36,
            Self::Rc37 => CommandId::Rc37,
            Self::Rc38 => CommandId::Rc38,
            Self::Rc39 => CommandId::Rc39,
            Self::Rc40 => CommandId::Rc40,
            Self::Rc41 => CommandId::Rc41,
            Self::Rc42 => CommandId::Rc42,
            Self::Rc43 => CommandId::Rc43,
            Self::Rc44 => CommandId::Rc44,
            Self::Rc45 => CommandId::Rc45,
            Self::Rc46 => CommandId::Rc46,
            Self::Rc47 => CommandId::Rc47,
            Self::Rc48 => CommandId::Rc48,
            Self::Rc49 => CommandId::Rc49,
            Self::Rc50 => CommandId::Rc50,
            Self::Rc51 => CommandId::Rc51,
            Self::Rc52 => CommandId::Rc52,
            Self::Rc53 => CommandId::Rc53,
            Self::Rc54 => CommandId::Rc54,
            Self::Rc55 => CommandId::Rc55,
            Self::Rc56 => CommandId::Rc56,
            Self::Rc57 => CommandId::Rc57,
            Self::Rc58 => CommandId::Rc58,
        }
    }

    pub(crate) const fn from_id(id: CommandId) -> Self {
        match id {
            CommandId::Rc01 => Self::Rc01,
            CommandId::Rc02 => Self::Rc02,
            CommandId::Rc03 => Self::Rc03,
            CommandId::Rc04 => Self::Rc04,
            CommandId::Rc05 => Self::Rc05,
            CommandId::Rc06 => Self::Rc06,
            CommandId::Rc07 => Self::Rc07,
            CommandId::Rc08 => Self::Rc08,
            CommandId::Rc09 => Self::Rc09,
            CommandId::Rc10 => Self::Rc10,
            CommandId::Rc11 => Self::Rc11,
            CommandId::Rc12 => Self::Rc12,
            CommandId::Rc13 => Self::Rc13,
            CommandId::Rc14 => Self::Rc14,
            CommandId::Rc15 => Self::Rc15,
            CommandId::Rc16 => Self::Rc16,
            CommandId::Rc17 => Self::Rc17,
            CommandId::Rc18 => Self::Rc18,
            CommandId::Rc19 => Self::Rc19,
            CommandId::Rc20 => Self::Rc20,
            CommandId::Rc21 => Self::Rc21,
            CommandId::Rc22 => Self::Rc22,
            CommandId::Rc23 => Self::Rc23,
            CommandId::Rc24 => Self::Rc24,
            CommandId::Rc25 => Self::Rc25,
            CommandId::Rc26 => Self::Rc26,
            CommandId::Rc27 => Self::Rc27,
            CommandId::Rc28 => Self::Rc28,
            CommandId::Rc29 => Self::Rc29,
            CommandId::Rc30 => Self::Rc30,
            CommandId::Rc31 => Self::Rc31,
            CommandId::Rc32 => Self::Rc32,
            CommandId::Rc33 => Self::Rc33,
            CommandId::Rc34 => Self::Rc34,
            CommandId::Rc35 => Self::Rc35,
            CommandId::Rc36 => Self::Rc36,
            CommandId::Rc37 => Self::Rc37,
            CommandId::Rc38 => Self::Rc38,
            CommandId::Rc39 => Self::Rc39,
            CommandId::Rc40 => Self::Rc40,
            CommandId::Rc41 => Self::Rc41,
            CommandId::Rc42 => Self::Rc42,
            CommandId::Rc43 => Self::Rc43,
            CommandId::Rc44 => Self::Rc44,
            CommandId::Rc45 => Self::Rc45,
            CommandId::Rc46 => Self::Rc46,
            CommandId::Rc47 => Self::Rc47,
            CommandId::Rc48 => Self::Rc48,
            CommandId::Rc49 => Self::Rc49,
            CommandId::Rc50 => Self::Rc50,
            CommandId::Rc51 => Self::Rc51,
            CommandId::Rc52 => Self::Rc52,
            CommandId::Rc53 => Self::Rc53,
            CommandId::Rc54 => Self::Rc54,
            CommandId::Rc55 => Self::Rc55,
            CommandId::Rc56 => Self::Rc56,
            CommandId::Rc57 => Self::Rc57,
            CommandId::Rc58 => Self::Rc58,
        }
    }

    /// Returns the static matrix label, such as RC-31.
    pub const fn matrix_id(self) -> &'static str {
        self.id().descriptor().matrix_id
    }

    /// Returns the documented minimum Remote Control version.
    pub const fn minimum_remote_control_version(self) -> RemoteControlVersion {
        let (major, minor, patch) = self.id().descriptor().min_rc_version;
        RemoteControlVersion::new(major, minor, patch)
    }

    /// Reports a documented trial ban. Dynamic usage ceilings are separate.
    pub const fn is_disallowed_in_trial(self) -> bool {
        self.id().descriptor().disallowed_in_trial
    }
}

/// An advisory evaluation of documented prerequisites.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CommandSupport {
    /// Required evidence is missing.
    Unknown,
    /// Required evidence conflicts.
    Conflicting,
    /// Observations satisfy the documented prerequisites.
    SupportedByDocumentedMetadata,
    /// Observations rule out a documented prerequisite.
    Unsupported(UnsupportedCapability),
}

/// The bounded reason a documented command prerequisite was not met.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum UnsupportedCapability {
    /// The successful RC reply was older than this form's documented minimum.
    RemoteControlTooOld {
        /// Minimum documented version for the form.
        minimum: RemoteControlVersion,
        /// RC version reported by the current session.
        reported: RemoteControlVersion,
    },
    /// The form is documented as unavailable in the observed trial edition.
    TrialRestriction,
}

#[derive(Debug, Eq, PartialEq)]
struct SessionToken;

#[derive(Clone, Debug)]
pub(crate) struct EstablishedSessionId(Arc<SessionToken>);

impl EstablishedSessionId {
    pub(crate) fn new() -> Self {
        Self(Arc::new(SessionToken))
    }
}

impl PartialEq for EstablishedSessionId {
    fn eq(&self, rhs: &Self) -> bool {
        Arc::ptr_eq(&self.0, &rhs.0)
    }
}
impl Eq for EstablishedSessionId {}

#[derive(Default)]
pub(crate) struct CapabilityObservations {
    pub(crate) product: Option<ProductVersion>,
    pub(crate) rc: Option<RemoteControlVersion>,
    pub(crate) edition: Option<SessionEdition>,
}

pub(crate) struct SessionCapabilities {
    pub(crate) id: EstablishedSessionId,
    pub(crate) snapshot: Arc<CapabilitySnapshot>,
    recorded: CapabilitySnapshot,
    observed_older_rc: bool,
    observed_trial_flag: bool,
}

impl SessionCapabilities {
    pub(crate) fn new(id: EstablishedSessionId) -> Self {
        Self {
            id,
            snapshot: Arc::new(CapabilitySnapshot::empty()),
            recorded: CapabilitySnapshot::empty(),
            observed_older_rc: false,
            observed_trial_flag: false,
        }
    }

    pub(crate) fn merge(
        &mut self,
        observations: CapabilityObservations,
    ) -> Arc<CapabilitySnapshot> {
        if let Some(product) = observations.product {
            self.recorded.product.observe(product);
        }
        if let Some(rc) = observations.rc {
            self.observed_older_rc |= rc < FIRST_TRIAL_QUERY_RC;
            self.recorded.rc.observe(rc);
        }
        if let Some(edition) = observations.edition {
            self.observed_trial_flag = true;
            self.recorded.edition.observe(edition);
        }

        let mut projected = self.recorded.clone();
        if self.observed_older_rc && self.observed_trial_flag {
            projected.rc = Evidence::Conflicting;
            projected.edition = Evidence::Conflicting;
        }
        if !projected.same_evidence(&self.snapshot) {
            self.snapshot = Arc::new(projected);
        }
        Arc::clone(&self.snapshot)
    }
}

/// Immutable evidence published for one established pipe session.
///
/// A snapshot is advisory and may become historical immediately.
#[derive(Debug)]
pub struct CapabilitySnapshot {
    product: Evidence<ProductVersion>,
    rc: Evidence<RemoteControlVersion>,
    edition: Evidence<SessionEdition>,
}

impl CapabilitySnapshot {
    fn empty() -> Self {
        Self {
            product: Evidence::Unknown,
            rc: Evidence::Unknown,
            edition: Evidence::Unknown,
        }
    }

    fn clone(&self) -> Self {
        Self {
            product: self.product.clone(),
            rc: self.rc,
            edition: self.edition,
        }
    }

    fn same_evidence(&self, other: &Self) -> bool {
        self.rc == other.rc && self.edition == other.edition && self.product == other.product
    }

    /// Borrows the independently reported product version.
    pub fn product_version(&self) -> Evidence<&ProductVersion> {
        match &self.product {
            Evidence::Observed(version) => Evidence::Observed(version),
            Evidence::Unknown => Evidence::Unknown,
            Evidence::Conflicting => Evidence::Conflicting,
        }
    }

    /// Returns evidence for the Remote Control protocol version.
    pub fn remote_control_version(&self) -> Evidence<RemoteControlVersion> {
        self.rc
    }

    /// Returns the edition evidence from successful trial queries.
    pub fn edition(&self) -> Evidence<SessionEdition> {
        self.edition
    }

    /// Evaluates documented metadata. Explicit evidence queries are still
    /// permitted by the worker regardless of this advisory result.
    pub fn evaluate(&self, form: CommandForm) -> CommandSupport {
        let trial_restricted = form.is_disallowed_in_trial();
        if self.rc == Evidence::Conflicting
            || (trial_restricted && self.edition == Evidence::Conflicting)
        {
            return CommandSupport::Conflicting;
        }
        let Evidence::Observed(reported) = self.rc else {
            return CommandSupport::Unknown;
        };
        if trial_restricted && self.edition == Evidence::Unknown {
            return CommandSupport::Unknown;
        }
        let minimum = form.minimum_remote_control_version();
        if reported < minimum {
            return CommandSupport::Unsupported(UnsupportedCapability::RemoteControlTooOld {
                minimum,
                reported,
            });
        }
        if trial_restricted && self.edition == Evidence::Observed(SessionEdition::Trial) {
            return CommandSupport::Unsupported(UnsupportedCapability::TrialRestriction);
        }
        CommandSupport::SupportedByDocumentedMetadata
    }
}

/// An explicit capability query.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CapabilityQuery {
    /// GetRemoteControlVersion.
    RemoteControlVersion,
    /// GetVersion.
    ProductVersion,
    /// IsTrial.
    Trial,
}

/// Query outcome within a completed explicit refresh.
#[non_exhaustive]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CapabilityQueryStatus {
    /// The query produced a valid observation.
    Observed,
    /// A reusable complete frame carried a rejection or invalid payload.
    Failed(Error),
    /// This refresh observed RC below the query's documented floor of 1.1.2.
    SkippedOlderRemoteControl,
}

/// Results of an explicit capability refresh and its published snapshot.
#[derive(Debug)]
pub struct CapabilityRefresh {
    pub(crate) snapshot: Arc<CapabilitySnapshot>,
    pub(crate) rc: CapabilityQueryStatus,
    pub(crate) product: CapabilityQueryStatus,
    pub(crate) trial: CapabilityQueryStatus,
}

impl CapabilityRefresh {
    /// Borrows the snapshot as published by this refresh.
    pub fn snapshot(&self) -> &Arc<CapabilitySnapshot> {
        &self.snapshot
    }

    /// Returns the outcome of one query in this attempt.
    pub fn query_status(&self, query: CapabilityQuery) -> &CapabilityQueryStatus {
        match query {
            CapabilityQuery::RemoteControlVersion => &self.rc,
            CapabilityQuery::ProductVersion => &self.product,
            CapabilityQuery::Trial => &self.trial,
        }
    }
}

/// An explicit refresh that did not publish its observations.
#[non_exhaustive]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CapabilityRefreshError {
    /// There was no established session when the refresh began.
    NoEstablishedSession,
    /// The pinned session was revoked before the attempt could finish.
    SessionChanged,
    /// The aggregate deadline elapsed between steps or during publication.
    DeadlineElapsed,
    /// The client was closed, lost or poisoned.
    Lifecycle(Error),
    /// An individual query failed. Its delivery certainty applies to that query.
    Query(Error),
}

impl fmt::Display for CapabilityRefreshError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoEstablishedSession => f.write_str("no established Soundpad session"),
            Self::SessionChanged => {
                f.write_str("established Soundpad session changed during refresh")
            }
            Self::DeadlineElapsed => f.write_str("capability refresh deadline elapsed"),
            Self::Lifecycle(error) | Self::Query(error) => error.fmt(f),
        }
    }
}
impl std::error::Error for CapabilityRefreshError {}
