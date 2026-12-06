//! Explicit refresh using the ordinary FIFO and the selected session token.
#![forbid(unsafe_code)]

use std::sync::Arc;

use tokio::time::Instant;

use super::state::{ClientStateInner, LifecycleStatus};
use super::{Client, RequestDeadline, unexpected_shape};
use crate::capabilities::{CapabilityObservations, EstablishedSessionId, FIRST_TRIAL_QUERY_RC};
use crate::protocol::{command::Command, response::ParsedResponse};
use crate::{
    CapabilityQueryStatus, CapabilityRefresh, CapabilityRefreshError, CapabilitySnapshot,
    DeliveryCertainty, EndpointStatus, Error, ErrorKind, ErrorStage, SessionEdition,
};

impl Client {
    /// Returns the last endpoint observation without opening or querying a pipe.
    pub fn endpoint_status(&self) -> EndpointStatus {
        self.external
            .shared
            .state
            .lock()
            .map_or(EndpointStatus::Unavailable, |state| state.endpoint)
    }

    /// Returns the current established session's advisory snapshot without I/O.
    pub fn capability_snapshot(&self) -> Option<Arc<CapabilitySnapshot>> {
        let state = self.external.shared.state.lock().ok()?;
        Some(Arc::clone(&state.established.as_ref()?.snapshot))
    }

    /// Checks whether this exact publication remains current for this client.
    pub fn is_current_capability_snapshot(&self, snapshot: &CapabilitySnapshot) -> bool {
        self.capability_snapshot()
            .is_some_and(|published| std::ptr::eq(published.as_ref(), snapshot))
    }

    /// Explicitly refreshes version and edition evidence on the current session.
    ///
    /// The refresh shares one request deadline across its FIFO steps and
    /// publishes only if its original session is still established. It never
    /// opens a replacement pipe. A healthy frame rejection is reported per
    /// query. Dropping the future leaves the published snapshot unchanged and
    /// allows an already-committed exchange to settle under the original deadline.
    ///
    /// # Errors
    ///
    /// Returns a typed error if admission, a terminal step, shutdown, a session
    /// change, or the aggregate deadline prevents publication.
    pub async fn refresh_capabilities(&self) -> Result<CapabilityRefresh, CapabilityRefreshError> {
        use CapabilityQueryStatus::SkippedOlderRemoteControl;
        use CapabilityRefreshError::*;

        let shared = &self.external.shared;
        let deadline = Instant::now()
            .checked_add(shared.config.request_timeout())
            .ok_or(DeadlineElapsed)?;
        let target = {
            let state = shared
                .state
                .lock()
                .map_err(|_| lifecycle_error(ErrorKind::WorkerLost))?;
            require_running(&state)?;
            state
                .established
                .as_ref()
                .ok_or(NoEstablishedSession)?
                .id
                .clone()
        };

        let (rc, rc_status) = self
            .capability_step(
                &target,
                deadline,
                Command::GetRemoteControlVersion,
                |response| match response {
                    ParsedResponse::RemoteControlVersion(version) => Some(version),
                    _ => None,
                },
            )
            .await?;
        let (product, product_status) = self
            .capability_step(
                &target,
                deadline,
                Command::GetVersion,
                |response| match response {
                    ParsedResponse::ProductVersion(version) => Some(version),
                    _ => None,
                },
            )
            .await?;
        let (edition, trial) = if rc.is_some_and(|version| version < FIRST_TRIAL_QUERY_RC) {
            (None, SkippedOlderRemoteControl)
        } else {
            self.capability_step(
                &target,
                deadline,
                Command::IsTrial,
                |response| match response {
                    ParsedResponse::Flag(true) => Some(SessionEdition::Trial),
                    ParsedResponse::Flag(false) => Some(SessionEdition::NonTrial),
                    _ => None,
                },
            )
            .await?
        };

        let snapshot = {
            let mut state = shared
                .state
                .lock()
                .map_err(|_| lifecycle_error(ErrorKind::WorkerLost))?;
            require_running(&state)?;
            let session = state
                .established
                .as_mut()
                .filter(|session| session.id == target)
                .ok_or(SessionChanged)?;
            if Instant::now() >= deadline {
                return Err(DeadlineElapsed);
            }
            session.merge(CapabilityObservations {
                product,
                rc,
                edition,
            })
        };
        Ok(CapabilityRefresh {
            snapshot,
            rc: rc_status,
            product: product_status,
            trial,
        })
    }

    async fn capability_step<T>(
        &self,
        target: &EstablishedSessionId,
        deadline: Instant,
        command: Command<'_>,
        convert: impl FnOnce(ParsedResponse) -> Option<T>,
    ) -> Result<(Option<T>, CapabilityQueryStatus), CapabilityRefreshError> {
        use CapabilityRefreshError::*;
        {
            let state = self
                .external
                .shared
                .state
                .lock()
                .map_err(|_| lifecycle_error(ErrorKind::WorkerLost))?;
            require_running(&state)?;
            if state
                .established
                .as_ref()
                .is_none_or(|session| &session.id != target)
            {
                return Err(SessionChanged);
            }
            if Instant::now() >= deadline {
                return Err(DeadlineElapsed);
            }
        }
        let name = command.descriptor().wire_name;
        let (outcome, observation) = self
            .exchange_command(command, RequestDeadline::Absolute(deadline), Some(target))
            .await
            .map_err(step_error)?;
        let same_session = observation
            .as_ref()
            .is_some_and(|stamp| &stamp.session == target);
        match outcome {
            Ok(response) if same_session => convert(response)
                .map(|value| (Some(value), CapabilityQueryStatus::Observed))
                .ok_or_else(|| Query(unexpected_shape(name))),
            Ok(_) => Err(SessionChanged),
            Err(error) if same_session && observation.is_some_and(|stamp| stamp.reusable_error) => {
                Ok((None, CapabilityQueryStatus::Failed(error)))
            }
            Err(error) => Err(step_error(error)),
        }
    }
}

fn step_error(error: Error) -> CapabilityRefreshError {
    if *error.kind() == ErrorKind::ServerClosed
        && error.stage() == ErrorStage::Queue
        && error.is_definitely_not_sent()
    {
        CapabilityRefreshError::SessionChanged
    } else {
        CapabilityRefreshError::Query(error)
    }
}

fn require_running(state: &ClientStateInner) -> Result<(), CapabilityRefreshError> {
    let kind = match state.status {
        LifecycleStatus::WorkerLost => ErrorKind::WorkerLost,
        LifecycleStatus::Poisoned => ErrorKind::CoordinatorPoisoned,
        _ if state.shutdown_requested => ErrorKind::ClientClosed,
        _ => return Ok(()),
    };
    Err(lifecycle_error(kind))
}

fn lifecycle_error(kind: ErrorKind) -> CapabilityRefreshError {
    CapabilityRefreshError::Lifecycle(Error::new(
        kind,
        DeliveryCertainty::NotSent,
        ErrorStage::Queue,
        None,
        None,
    ))
}
