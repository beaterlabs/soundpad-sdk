//! Shared lock-bounded queue state, RAII capacity reservations, single-shot
//! atomic request commitment slots, and O(1) shutdown control.

#![forbid(unsafe_code)]

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use tokio::sync::{Notify, oneshot, watch};
use tokio::time::Instant;

use crate::capabilities::{
    CommandForm, CommandSupport, EndpointStatus, EstablishedSessionId, SessionCapabilities,
};
use crate::client::config::ClientConfig;
use crate::error::{DeliveryCertainty, Error, ErrorKind, ErrorStage};
use crate::protocol::command::CommandId;
use crate::protocol::response::ParsedResponse;
use crate::transport::CancelSignal;

/// Internal queue and buffer metrics exposed to tests to verify bounded
/// payloads, allocation capacities, abandoned sweeps, and reservation release.
#[cfg(test)]
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(crate) struct QueueAccountingSnapshot {
    pub(crate) accepting_epoch: u64,
    pub(crate) reserved_slots: usize,
    pub(crate) queued_len: usize,
    pub(crate) abandoned_in_queue: usize,
    pub(crate) reserved_bytes: usize,
    pub(crate) queued_bytes: usize,
    pub(crate) queued_capacity_bytes: usize,
    pub(crate) active_bytes: usize,
    pub(crate) active_capacity_bytes: usize,
    pub(crate) active_in_flight: bool,
}

/// Lifecycle commitment phases for a single client request.
///
/// ```text
/// Reserved -> Enqueued -> ClaimedForDispatch -> NativeSubmissionEntered -> Settled
///    |            |                  |                         |
///    +-> Abandoned                  +-> Expired / Aborted    +-> CallerGone
///    +-> DroppedBeforeEnqueue       +-> Expired / Abandoned
/// ```
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum RequestPhase {
    Reserved,
    Enqueued,
    ClaimedForDispatch,
    // Production entry is Windows-only; portable tests also exercise this phase.
    #[cfg_attr(all(not(windows), not(test)), allow(dead_code))]
    NativeSubmissionEntered,
    Abandoned,
    Settled,
}

struct SlotInner {
    phase: RequestPhase,
    caller_dropped: bool,
    reply_tx: Option<oneshot::Sender<RequestOutcome>>,
    observation: Option<ExchangeObservation>,
}

type RequestOutcome = Result<ParsedResponse, Error>;

/// Metadata committed with the terminal slot, for pinned callers only.
pub(crate) struct ExchangeObservation {
    pub(crate) session: EstablishedSessionId,
    pub(crate) reusable_error: bool,
}

enum DispatchDecision {
    Proceed,
    Stop(Option<PendingReply>),
}
type PendingReply = (oneshot::Sender<RequestOutcome>, RequestOutcome);

/// Protect independent waiters when notification runs in a drain or destructor.
/// Drop the caller's panic payload under a second guard. If that destructor
/// itself panics, do not invoke another arbitrary destructor during cleanup.
pub(super) fn isolate_wake(wake: impl FnOnce()) {
    use std::panic::{AssertUnwindSafe, catch_unwind};
    if let Err(payload) = catch_unwind(AssertUnwindSafe(wake))
        && let Err(second) = catch_unwind(AssertUnwindSafe(|| drop(payload)))
    {
        std::mem::forget(second);
    }
}

fn deliver(reply: Option<PendingReply>) {
    if let Some((sender, outcome)) = reply {
        let _ = sender.send(outcome);
    }
}

/// Single terminal-result arbiter shared between the caller future (and its drop
/// guard) and the worker task. Ensures cancellation, timeout, shutdown, and
/// completion can never settle the same request twice.
pub(crate) struct RequestSlot {
    command_name: &'static str,
    pub(crate) target: Option<EstablishedSessionId>,
    inner: Mutex<SlotInner>,
}

impl RequestSlot {
    #[cfg(test)]
    pub(crate) fn new(
        command_name: &'static str,
        reply_tx: oneshot::Sender<RequestOutcome>,
    ) -> Arc<Self> {
        Self::new_with_target(command_name, reply_tx, None)
    }

    pub(crate) fn new_with_target(
        command_name: &'static str,
        reply_tx: oneshot::Sender<RequestOutcome>,
        target: Option<EstablishedSessionId>,
    ) -> Arc<Self> {
        Arc::new(Self {
            command_name,
            target,
            inner: Mutex::new(SlotInner {
                phase: RequestPhase::Reserved,
                caller_dropped: false,
                reply_tx: Some(reply_tx),
                observation: None,
            }),
        })
    }

    pub(crate) fn take_observation(&self) -> Option<ExchangeObservation> {
        self.inner.lock().ok()?.observation.take()
    }

    fn prepare_dispatch(&self, reject: impl FnOnce() -> Option<Error>) -> DispatchDecision {
        let Ok(mut slot) = self.inner.lock() else {
            return DispatchDecision::Stop(None);
        };
        if slot.phase != RequestPhase::ClaimedForDispatch {
            return DispatchDecision::Stop(None);
        }
        if slot.caller_dropped {
            slot.phase = RequestPhase::Abandoned;
            return DispatchDecision::Stop(None);
        }
        let Some(error) = reject() else {
            return DispatchDecision::Proceed;
        };
        slot.phase = RequestPhase::Settled;
        DispatchDecision::Stop(slot.reply_tx.take().map(|sender| (sender, Err(error))))
    }

    pub(crate) fn command_name(&self) -> &'static str {
        self.command_name
    }

    #[cfg(test)]
    pub(crate) fn phase(&self) -> RequestPhase {
        self.inner.lock().map_or(RequestPhase::Settled, |g| g.phase)
    }

    #[cfg(test)]
    pub(crate) fn try_phase(&self) -> Option<RequestPhase> {
        self.inner.try_lock().ok().map(|guard| guard.phase)
    }

    pub(crate) fn is_abandoned(&self) -> bool {
        self.inner
            .lock()
            .is_ok_and(|g| g.phase == RequestPhase::Abandoned)
    }

    pub(crate) fn mark_enqueued(&self) -> bool {
        let Ok(mut guard) = self.inner.lock() else {
            return false;
        };
        if guard.phase != RequestPhase::Reserved || guard.caller_dropped {
            return false;
        }
        guard.phase = RequestPhase::Enqueued;
        true
    }

    /// Transitions `Enqueued -> ClaimedForDispatch` if still live and not dropped.
    /// Returns `false` when already abandoned, expired, or settled so zero OS
    /// dispatch happens.
    pub(crate) fn try_claim_for_dispatch(&self) -> bool {
        let Ok(mut guard) = self.inner.lock() else {
            return false;
        };
        if guard.phase != RequestPhase::Enqueued || guard.caller_dropped {
            return false;
        }
        guard.phase = RequestPhase::ClaimedForDispatch;
        true
    }

    /// Final transport commitment immediately before attempting native submission.
    /// A worker that has already settled the slot fences out the native write.
    #[cfg_attr(all(not(windows), not(test)), allow(dead_code))]
    pub(crate) fn try_enter_native_submission(&self) -> bool {
        let Ok(mut guard) = self.inner.lock() else {
            return false;
        };
        if guard.phase != RequestPhase::ClaimedForDispatch || guard.caller_dropped {
            if guard.caller_dropped && guard.phase == RequestPhase::ClaimedForDispatch {
                guard.phase = RequestPhase::Abandoned;
            }
            return false;
        }
        guard.phase = RequestPhase::NativeSubmissionEntered;
        true
    }

    /// Invoked synchronously when the caller's RPC future drops before observing
    /// a reply. Returns `(was_pre_dispatch, should_wake_worker_sweep)`.
    pub(crate) fn on_caller_drop(&self) -> (bool, bool) {
        let (sender, transition) = {
            let Ok(mut guard) = self.inner.lock() else {
                return (false, false);
            };
            guard.caller_dropped = true;
            let sender = guard.reply_tx.take();
            let transition = match guard.phase {
                RequestPhase::Reserved => {
                    guard.phase = RequestPhase::Abandoned;
                    (true, false)
                }
                RequestPhase::Enqueued => {
                    guard.phase = RequestPhase::Abandoned;
                    (true, true)
                }
                RequestPhase::ClaimedForDispatch | RequestPhase::NativeSubmissionEntered => {
                    // Post-commit single-caller abandonment preserves active pipe
                    // exchange within its original deadline.
                    (false, false)
                }
                RequestPhase::Abandoned | RequestPhase::Settled => (false, false),
            };
            (sender, transition)
        };
        // Oneshot sender destruction can wake the registered receiver.
        drop(sender);
        transition
    }

    /// Atomically commits the unique terminal outcome for this request.
    #[cfg(test)]
    pub(crate) fn commit_terminal(&self, outcome: RequestOutcome) -> bool {
        let (committed, reply) = self.prepare_terminal(|_| outcome);
        deliver(reply);
        committed
    }

    fn prepare_terminal(
        &self,
        outcome: impl FnOnce(DeliveryCertainty) -> RequestOutcome,
    ) -> (bool, Option<PendingReply>) {
        self.prepare_terminal_observed(|certainty| (outcome(certainty), None))
    }

    fn prepare_terminal_observed(
        &self,
        outcome: impl FnOnce(DeliveryCertainty) -> (RequestOutcome, Option<ExchangeObservation>),
    ) -> (bool, Option<PendingReply>) {
        let Ok(mut slot) = self.inner.lock() else {
            return (false, None);
        };
        if matches!(slot.phase, RequestPhase::Settled | RequestPhase::Abandoned) {
            return (false, None);
        }
        let (result, observation) = outcome(Self::certainty(slot.phase));
        slot.observation = observation;
        slot.phase = RequestPhase::Settled;
        (true, slot.reply_tx.take().map(|sender| (sender, result)))
    }

    /// Classifies interruption and fences out further submission atomically.
    pub(crate) fn commit_interrupted(&self, kind: ErrorKind, pre_submit_stage: ErrorStage) {
        let (_, reply) = self.prepare_terminal(|certainty| {
            let stage = if certainty == DeliveryCertainty::NotSent {
                pre_submit_stage
            } else {
                ErrorStage::Read
            };
            Err(Error::new(
                kind,
                certainty,
                stage,
                Some(self.command_name),
                None,
            ))
        });
        // Interrupted slots can belong to a detached batch (expiry, shutdown
        // or worker loss). The caller also holds an Arc with its own sender.
        // A receiver wake must not unwind past the remaining slots, including
        // during WorkerGuard::drop. Only isolate the wake after commitment,
        // outside both locks. Ordinary exchange publication still fails closed.
        isolate_wake(|| deliver(reply));
    }

    pub(crate) fn interruption_certainty(&self) -> DeliveryCertainty {
        self.inner
            .lock()
            .map_or(DeliveryCertainty::MayHaveExecuted, |slot| {
                Self::certainty(slot.phase)
            })
    }

    fn certainty(phase: RequestPhase) -> DeliveryCertainty {
        match phase {
            RequestPhase::NativeSubmissionEntered | RequestPhase::Settled => {
                DeliveryCertainty::MayHaveExecuted
            }
            _ => DeliveryCertainty::NotSent,
        }
    }
}

pub(crate) struct QueuedEntry {
    pub(crate) gen_epoch: u64,
    pub(crate) command_id: CommandId,
    pub(crate) request_bytes: Vec<u8>,
    pub(crate) deadline: Instant,
    pub(crate) slot: Arc<RequestSlot>,
}

impl QueuedEntry {
    fn into_slot(self) -> Arc<RequestSlot> {
        drop(self.request_bytes);
        self.slot
    }
}

/// Active claimed request held by worker outside `VecDeque` during execution.
pub(crate) struct ActiveExchangeRecord {
    pub(crate) slot: Arc<RequestSlot>,
    #[cfg(test)]
    pub(crate) bytes_len: usize,
    #[cfg(test)]
    pub(crate) capacity_len: usize,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum LifecycleStatus {
    Starting,
    Running,
    Closing,
    Closed,
    WorkerLost,
    Poisoned,
}

/// Connection disposition after a terminal active-request outcome.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum CompletionDisposition {
    Reuse,
    Retire,
    Poison,
}

pub(crate) struct ClientStateInner {
    pub(crate) status: LifecycleStatus,
    pub(crate) established: Option<SessionCapabilities>,
    pub(crate) endpoint: EndpointStatus,
    pub(crate) accepting_epoch: u64,
    pub(crate) shutdown_requested: bool,
    pub(crate) shutdown_deadline: Option<Instant>,
    pub(crate) reserved_slots: usize,
    pub(crate) reserved_bytes: usize,
    pub(crate) queued: VecDeque<QueuedEntry>,
    pub(crate) active: Option<ActiveExchangeRecord>,
}

pub(crate) struct ClientShared {
    pub(crate) config: ClientConfig,
    pub(crate) state: Mutex<ClientStateInner>,
    pub(crate) work_notify: Notify,
    pub(crate) shutdown_watch_tx: watch::Sender<bool>,
    pub(crate) shutdown_watch_rx: watch::Receiver<bool>,
    pub(crate) shutdown_done_tx: watch::Sender<Option<Result<(), Error>>>,
    pub(crate) shutdown_done_rx: watch::Receiver<Option<Result<(), Error>>>,
    pub(crate) active_cancel: CancelSignal,
    #[cfg(test)]
    pub(crate) panic_worker_on_start: core::sync::atomic::AtomicBool,
}

impl ClientShared {
    pub(crate) fn new(config: ClientConfig) -> Arc<Self> {
        let (shutdown_watch_tx, shutdown_watch_rx) = watch::channel(false);
        let (shutdown_done_tx, shutdown_done_rx) = watch::channel(None);
        Arc::new(Self {
            config,
            state: Mutex::new(ClientStateInner {
                status: LifecycleStatus::Starting,
                established: None,
                endpoint: EndpointStatus::Unverified,
                accepting_epoch: 1,
                shutdown_requested: false,
                shutdown_deadline: None,
                reserved_slots: 0,
                reserved_bytes: 0,
                queued: VecDeque::new(),
                active: None,
            }),
            work_notify: Notify::new(),
            shutdown_watch_tx,
            shutdown_watch_rx,
            shutdown_done_tx,
            shutdown_done_rx,
            active_cancel: CancelSignal::new(),
            #[cfg(test)]
            panic_worker_on_start: core::sync::atomic::AtomicBool::new(false),
        })
    }

    pub(crate) fn lifecycle_status(&self) -> LifecycleStatus {
        self.state
            .lock()
            .map_or(LifecycleStatus::WorkerLost, |g| g.status)
    }

    pub(crate) fn epoch_for_debug(&self) -> u64 {
        self.state.lock().map_or(0, |g| g.accepting_epoch)
    }

    /// Publishes a successfully opened session only if lifecycle arbitration permits it.
    pub(crate) fn establish_session(&self) -> Option<EstablishedSessionId> {
        let mut state = self.state.lock().ok()?;
        if state.shutdown_requested
            || !matches!(
                state.status,
                LifecycleStatus::Starting | LifecycleStatus::Running
            )
            || state.established.is_some()
        {
            return None;
        }
        let id = EstablishedSessionId::new();
        state.established = Some(SessionCapabilities::new(id.clone()));
        state.status = LifecycleStatus::Running;
        state.endpoint = EndpointStatus::Opened;
        Some(id)
    }

    pub(crate) fn observe_connect_error(&self, error: &Error) {
        if let Ok(mut state) = self.state.lock()
            && !state.shutdown_requested
            && state.status != LifecycleStatus::Poisoned
        {
            state.endpoint = error
                .endpoint_status()
                .unwrap_or(EndpointStatus::Unavailable);
        }
    }

    /// Non-waiting capacity reservation BEFORE request allocation/encoding.
    /// Reserved slots count toward `max_queued_requests` globally even across
    /// generation invalidation until this RAII guard drops or enqueues.
    #[cfg(test)]
    pub(crate) fn try_reserve(
        self: &Arc<Self>,
        preflight_len: usize,
    ) -> Result<QueueReservation, Error> {
        self.try_reserve_with_target(preflight_len, None)
    }

    pub(crate) fn try_reserve_with_target(
        self: &Arc<Self>,
        preflight_len: usize,
        target: Option<&EstablishedSessionId>,
    ) -> Result<QueueReservation, Error> {
        let Ok(mut guard) = self.state.lock() else {
            return Err(Error::new(
                ErrorKind::WorkerLost,
                DeliveryCertainty::NotSent,
                ErrorStage::Queue,
                None,
                None,
            ));
        };

        if guard.status == LifecycleStatus::WorkerLost {
            return Err(Error::new(
                ErrorKind::WorkerLost,
                DeliveryCertainty::NotSent,
                ErrorStage::Queue,
                None,
                None,
            ));
        }
        if guard.status == LifecycleStatus::Poisoned {
            return Err(Error::new(
                ErrorKind::CoordinatorPoisoned,
                DeliveryCertainty::NotSent,
                ErrorStage::Queue,
                None,
                None,
            ));
        }
        if guard.shutdown_requested
            || matches!(
                guard.status,
                LifecycleStatus::Closing | LifecycleStatus::Closed
            )
        {
            return Err(Error::new(
                ErrorKind::ClientClosed,
                DeliveryCertainty::NotSent,
                ErrorStage::Queue,
                None,
                None,
            ));
        }

        if target.is_some_and(|id| {
            guard
                .established
                .as_ref()
                .is_none_or(|session| &session.id != id)
        }) {
            return Err(Error::new(
                ErrorKind::ServerClosed,
                DeliveryCertainty::NotSent,
                ErrorStage::Queue,
                None,
                None,
            ));
        }

        if guard.reserved_slots + guard.queued.len() >= self.config.max_queued_requests() {
            return Err(Error::new(
                ErrorKind::QueueFull,
                DeliveryCertainty::NotSent,
                ErrorStage::Queue,
                None,
                None,
            ));
        }

        guard.reserved_slots += 1;
        guard.reserved_bytes = guard.reserved_bytes.saturating_add(preflight_len);
        let gen_epoch = guard.accepting_epoch;

        Ok(QueueReservation {
            shared: Arc::clone(self),
            gen_epoch,
            preflight_len,
            target: target.cloned(),
            armed: true,
        })
    }

    /// Commits a pre-encoded request into the FIFO queue while holding
    /// `reservation`. Rejects stale-epoch or closing races without crossing
    /// generations (`NotSent`).
    pub(crate) fn enqueue_reserved(
        &self,
        mut reservation: QueueReservation,
        command_id: CommandId,
        request_bytes: Vec<u8>,
        deadline: Instant,
        slot: Arc<RequestSlot>,
    ) -> Result<(), Error> {
        let cmd_name = slot.command_name();
        {
            let Ok(mut guard) = self.state.lock() else {
                return Err(Error::new(
                    ErrorKind::WorkerLost,
                    DeliveryCertainty::NotSent,
                    ErrorStage::Queue,
                    Some(cmd_name),
                    None,
                ));
            };

            if guard.status == LifecycleStatus::WorkerLost {
                return Err(Error::new(
                    ErrorKind::WorkerLost,
                    DeliveryCertainty::NotSent,
                    ErrorStage::Queue,
                    Some(cmd_name),
                    None,
                ));
            }
            if guard.status == LifecycleStatus::Poisoned {
                return Err(Error::new(
                    ErrorKind::CoordinatorPoisoned,
                    DeliveryCertainty::NotSent,
                    ErrorStage::Queue,
                    Some(cmd_name),
                    None,
                ));
            }
            if guard.shutdown_requested
                || matches!(
                    guard.status,
                    LifecycleStatus::Closing | LifecycleStatus::Closed
                )
            {
                return Err(Error::new(
                    ErrorKind::ClientClosed,
                    DeliveryCertainty::NotSent,
                    ErrorStage::Queue,
                    Some(cmd_name),
                    None,
                ));
            }
            if guard.accepting_epoch != reservation.gen_epoch
                || reservation.target != slot.target
                || reservation.target.as_ref().is_some_and(|id| {
                    guard
                        .established
                        .as_ref()
                        .is_none_or(|session| &session.id != id)
                })
            {
                return Err(Error::new(
                    ErrorKind::ServerClosed,
                    DeliveryCertainty::NotSent,
                    ErrorStage::Queue,
                    Some(cmd_name),
                    None,
                ));
            }
            if !slot.mark_enqueued() {
                return Err(Error::new(
                    ErrorKind::Cancelled,
                    DeliveryCertainty::NotSent,
                    ErrorStage::Queue,
                    Some(cmd_name),
                    None,
                ));
            }

            // Disarm reservation and convert 1 reserved slot into 1 queued entry
            // under the same mutex so combined capacity remains continuous and
            // never drops to zero or double-decrements.
            reservation.armed = false;
            guard.reserved_slots -= 1;
            guard.reserved_bytes = guard
                .reserved_bytes
                .saturating_sub(reservation.preflight_len);
            guard.queued.push_back(QueuedEntry {
                gen_epoch: reservation.gen_epoch,
                command_id,
                request_bytes,
                deadline,
                slot,
            });
        }

        self.work_notify.notify_one();
        Ok(())
    }

    /// Remove expired and abandoned entries in place. Only their slots can
    /// outlive the queue lock, so freed capacity cannot overlap freed payloads.
    pub(crate) fn sweep_queued(&self, now: Instant) {
        let mut expired = Vec::new();
        if let Ok(mut guard) = self.state.lock() {
            guard.queued.retain_mut(|entry| {
                if entry.slot.is_abandoned() {
                    return false;
                }
                if now >= entry.deadline {
                    expired.push(Arc::clone(&entry.slot));
                    return false;
                }
                true
            });
        }
        for slot in expired {
            slot.commit_interrupted(ErrorKind::Timeout, ErrorStage::Queue);
        }
    }

    /// Atomically registers the one claimed request, including a reconnect
    /// trigger, before releasing queue capacity and returning it to the worker.
    pub(crate) fn pop_dispatchable(&self) -> Option<QueuedEntry> {
        let mut guard = self.state.lock().ok()?;
        if guard.shutdown_requested {
            return None;
        }
        while let Some(entry) = guard.queued.pop_front() {
            if entry.slot.try_claim_for_dispatch() {
                guard.active = Some(ActiveExchangeRecord {
                    slot: Arc::clone(&entry.slot),
                    #[cfg(test)]
                    bytes_len: entry.request_bytes.len(),
                    #[cfg(test)]
                    capacity_len: entry.request_bytes.capacity(),
                });
                return Some(entry);
            }
        }
        None
    }

    /// Arbitrate a worker handoff with the selected session. Passing no selected
    /// session can authorize an ordinary connect, but never a pinned connect.
    pub(crate) fn may_dispatch(
        &self,
        entry: &QueuedEntry,
        selected: Option<&EstablishedSessionId>,
        stage: ErrorStage,
    ) -> bool {
        let outcome = {
            let state = self.state.lock();
            entry.slot.prepare_dispatch(|| {
                let error = |kind, stage| {
                    Error::new(
                        kind,
                        DeliveryCertainty::NotSent,
                        stage,
                        Some(entry.slot.command_name()),
                        None,
                    )
                };
                let Ok(state) = &state else {
                    return Some(error(ErrorKind::WorkerLost, stage));
                };
                let expired = Instant::now() >= entry.deadline;
                if stage == ErrorStage::Queue && expired {
                    return Some(error(ErrorKind::Timeout, stage));
                }
                if state.status == LifecycleStatus::Poisoned {
                    return Some(error(ErrorKind::CoordinatorPoisoned, stage));
                }
                if state.shutdown_requested {
                    return Some(error(ErrorKind::ClientClosed, stage));
                }
                if expired {
                    return Some(error(ErrorKind::Timeout, stage));
                }
                let session = state
                    .established
                    .as_ref()
                    .filter(|session| Some(&session.id) == selected);
                if entry
                    .slot
                    .target
                    .as_ref()
                    .is_some_and(|id| session.is_none_or(|session| &session.id != id))
                {
                    return Some(error(ErrorKind::ServerClosed, ErrorStage::Queue));
                }
                if !matches!(
                    entry.command_id,
                    CommandId::Rc29 | CommandId::Rc30 | CommandId::Rc58
                ) && let Some(session) = session
                {
                    let form = CommandForm::from_id(entry.command_id);
                    if let CommandSupport::Unsupported(reason) = session.snapshot.evaluate(form) {
                        return Some(error(
                            ErrorKind::UnsupportedCapability { form, reason },
                            ErrorStage::CapabilityCheck,
                        ));
                    }
                }
                None
            })
        };
        match outcome {
            DispatchDecision::Proceed => true,
            DispatchDecision::Stop(reply) => {
                deliver(reply);
                self.clear_active_exchange();
                false
            }
        }
    }

    /// Serialize admission, shutdown and terminal commitment. Once an
    /// invalidating outcome is visible, admission can only use the new epoch
    /// (or observe shutdown or sticky poison). The old queue and active slot
    /// remain owned by shared state through reply delivery for worker-loss cleanup.
    pub(crate) fn complete_active_request(
        &self,
        entry: &QueuedEntry,
        outcome: RequestOutcome,
        mut disposition: CompletionDisposition,
        exchanged: Option<ExchangeObservation>,
    ) -> CompletionDisposition {
        let parsed_response = outcome.is_ok();
        let reply = {
            let mut state = self.state.lock().unwrap_or_else(|err| err.into_inner());
            // Lock order is shared state, then request slot. Check deadlines at
            // slot commitment, including when lock acquisition was delayed.
            let (committed, reply) = entry.slot.prepare_terminal_observed(|_| {
                let matches_session = exchanged.as_ref().is_some_and(|observed| {
                    state
                        .established
                        .as_ref()
                        .is_some_and(|session| session.id == observed.session)
                });
                let stamp = matches_session
                    && entry.slot.target.is_some()
                    && !state.shutdown_requested
                    && disposition == CompletionDisposition::Reuse
                    && (parsed_response || exchanged.as_ref().is_some_and(|e| e.reusable_error));
                let Ok(response) = outcome else {
                    return (outcome, exchanged.filter(|_| stamp));
                };
                let kind = if state.shutdown_requested {
                    ErrorKind::Cancelled
                } else if Instant::now() >= entry.deadline {
                    ErrorKind::Timeout
                } else {
                    if matches_session {
                        state.endpoint = EndpointStatus::Reachable;
                    }
                    return (Ok(response), exchanged.filter(|_| stamp));
                };
                disposition = CompletionDisposition::Retire;
                (
                    Err(Error::new(
                        kind,
                        DeliveryCertainty::MayHaveExecuted,
                        ErrorStage::Read,
                        Some(entry.slot.command_name()),
                        None,
                    )),
                    None,
                )
            });
            if disposition == CompletionDisposition::Reuse
                && (state.shutdown_requested || (parsed_response && !committed))
            {
                disposition = CompletionDisposition::Retire;
            }
            if disposition != CompletionDisposition::Reuse
                && state.accepting_epoch == entry.gen_epoch
            {
                if let Some(next_epoch) = state.accepting_epoch.checked_add(1) {
                    state.accepting_epoch = next_epoch;
                } else {
                    disposition = CompletionDisposition::Poison;
                }
            }
            if disposition != CompletionDisposition::Reuse {
                state.established = None;
                if !state.shutdown_requested || disposition == CompletionDisposition::Poison {
                    state.endpoint = EndpointStatus::Unavailable;
                }
            }
            if disposition == CompletionDisposition::Poison {
                state.status = LifecycleStatus::Poisoned;
            }
            reply
        };
        // A terminal send can wake arbitrary caller code. No shared-state or
        // slot lock is held here, and no native settlement wait precedes it.
        deliver(reply);
        if disposition != CompletionDisposition::Reuse {
            let kind = if disposition == CompletionDisposition::Poison {
                ErrorKind::CoordinatorPoisoned
            } else {
                ErrorKind::ServerClosed
            };
            while let Some(stale) = self.pop_invalidated(entry.gen_epoch) {
                stale.commit_interrupted(kind, ErrorStage::Queue);
            }
        }
        self.clear_active_exchange();
        disposition
    }

    pub(crate) fn clear_active_exchange(&self) {
        if let Ok(mut guard) = self.state.lock() {
            guard.active = None;
        }
    }

    pub(crate) fn earliest_queued_deadline(&self) -> Option<Instant> {
        let guard = self.state.lock().ok()?;
        guard.queued.iter().map(|e| e.deadline).min()
    }

    /// After admission advances, stale entries form a FIFO prefix. Remove one
    /// at a time so a panicking caller wake leaves the rest for worker-loss
    /// cleanup. Reservations retain their original epoch and global charge.
    fn pop_invalidated(&self, epoch: u64) -> Option<Arc<RequestSlot>> {
        let mut state = self.state.lock().ok()?;
        if state
            .queued
            .front()
            .is_some_and(|entry| entry.gen_epoch <= epoch)
        {
            state.queued.pop_front().map(QueuedEntry::into_slot)
        } else {
            None
        }
    }

    /// Initiates client shutdown idempotently over the O(1) control path.
    /// - Sets one shared initiation deadline without overwriting an existing one.
    /// - Drains all queued entries cleanly with `ClientClosed / NotSent`.
    /// - Synchronously fires `active_cancel.cancel_nonblocking()` so idle OR active
    ///   native OS pipe threads exit even if a `current_thread` Tokio runtime is dormant.
    pub(crate) fn initiate_shutdown(
        &self,
        kind_on_drain: ErrorKind,
    ) -> watch::Receiver<Option<Result<(), Error>>> {
        let now = Instant::now();
        let (first_trigger, drained): (bool, Vec<_>) = {
            let mut guard = match self.state.lock() {
                Ok(g) => g,
                Err(poisoned) => poisoned.into_inner(),
            };
            let first = !guard.shutdown_requested;
            guard.shutdown_requested = true;
            guard.established = None;
            if !matches!(
                guard.status,
                LifecycleStatus::WorkerLost | LifecycleStatus::Poisoned
            ) {
                guard.endpoint = EndpointStatus::Unverified;
            }
            if guard.shutdown_deadline.is_none() {
                let d = now
                    .checked_add(self.config.cleanup_timeout())
                    .unwrap_or(now);
                guard.shutdown_deadline = Some(d);
            }
            if !matches!(
                guard.status,
                LifecycleStatus::Closed | LifecycleStatus::WorkerLost | LifecycleStatus::Poisoned
            ) {
                guard.status = LifecycleStatus::Closing;
            }
            (
                first,
                guard.queued.drain(..).map(QueuedEntry::into_slot).collect(),
            )
        };

        if first_trigger {
            // Synchronous non-blocking wake/cancel of native owner & connect paths.
            self.active_cancel.cancel_nonblocking();
            let _ = self.shutdown_watch_tx.send_if_modified(|v| {
                if !*v {
                    *v = true;
                    true
                } else {
                    false
                }
            });
            self.work_notify.notify_one();
        }

        for slot in drained {
            slot.commit_interrupted(kind_on_drain, ErrorStage::Queue);
        }

        self.shutdown_done_rx.clone()
    }

    pub(crate) fn shutdown_deadline(&self) -> Option<Instant> {
        self.state
            .lock()
            .unwrap_or_else(|err| err.into_inner())
            .shutdown_deadline
    }

    pub(crate) fn mark_poisoned(&self) {
        if let Ok(mut guard) = self.state.lock() {
            guard.status = LifecycleStatus::Poisoned;
            guard.established = None;
            guard.endpoint = EndpointStatus::Unavailable;
        }
    }

    pub(crate) fn publish_shutdown_result(
        &self,
        terminal_status: LifecycleStatus,
        result: Result<(), Error>,
    ) {
        if let Ok(mut guard) = self.state.lock() {
            guard.status = terminal_status;
            guard.established = None;
            if terminal_status == LifecycleStatus::Poisoned {
                guard.endpoint = EndpointStatus::Unavailable;
            }
        }
        let _ = self.shutdown_done_tx.send_if_modified(|slot| {
            if slot.is_none() {
                *slot = Some(result);
                true
            } else {
                false
            }
        });
    }

    /// Fails remaining queued entries and any active exchange cleanly when worker
    /// task drops, aborts, or unwinds unexpectedly.
    pub(crate) fn fail_closed_on_worker_loss(&self) {
        let (drained, active_slot) = {
            let mut guard = match self.state.lock() {
                Ok(g) => g,
                Err(poisoned) => poisoned.into_inner(),
            };
            guard.shutdown_requested = true;
            guard.established = None;
            guard.endpoint = EndpointStatus::Unavailable;
            if guard.status != LifecycleStatus::Poisoned {
                guard.status = LifecycleStatus::WorkerLost;
            }
            let drained: Vec<_> = guard.queued.drain(..).map(QueuedEntry::into_slot).collect();
            let active_slot = guard.active.take().map(|a| a.slot);
            (drained, active_slot)
        };

        self.active_cancel.cancel_nonblocking();
        let _ = self.shutdown_watch_tx.send_if_modified(|v| {
            if !*v {
                *v = true;
                true
            } else {
                false
            }
        });

        for slot in drained {
            slot.commit_interrupted(ErrorKind::WorkerLost, ErrorStage::Queue);
        }

        if let Some(slot) = active_slot {
            slot.commit_interrupted(ErrorKind::WorkerLost, ErrorStage::Write);
        }

        let _ = self.shutdown_done_tx.send_if_modified(|slot| {
            if slot.is_none() {
                *slot = Some(Err(Error::new(
                    ErrorKind::WorkerLost,
                    DeliveryCertainty::NotSent,
                    ErrorStage::Shutdown,
                    None,
                    None,
                )));
                true
            } else {
                false
            }
        });
    }

    #[cfg(test)]
    pub(crate) fn accounting_snapshot(&self) -> QueueAccountingSnapshot {
        let guard = self.state.lock().expect("shared state lock");
        let mut abandoned_in_queue = 0usize;
        let mut queued_bytes = 0usize;
        let mut queued_capacity_bytes = 0usize;
        for entry in &guard.queued {
            if entry.slot.is_abandoned() {
                abandoned_in_queue += 1;
            }
            queued_bytes += entry.request_bytes.len();
            queued_capacity_bytes += entry.request_bytes.capacity();
        }
        let (active_in_flight, active_bytes, active_capacity_bytes) = match &guard.active {
            Some(act) => (true, act.bytes_len, act.capacity_len),
            None => (false, 0, 0),
        };
        QueueAccountingSnapshot {
            accepting_epoch: guard.accepting_epoch,
            reserved_slots: guard.reserved_slots,
            queued_len: guard.queued.len(),
            abandoned_in_queue,
            reserved_bytes: guard.reserved_bytes,
            queued_bytes,
            queued_capacity_bytes,
            active_bytes,
            active_capacity_bytes,
            active_in_flight,
        }
    }
}

/// Non-waiting capacity reservation RAII guard guaranteeing zero double-decrement
/// and zero underflow across validation errors, cancellations, drops, or epoch changes.
pub(crate) struct QueueReservation {
    shared: Arc<ClientShared>,
    gen_epoch: u64,
    preflight_len: usize,
    target: Option<EstablishedSessionId>,
    armed: bool,
}

impl Drop for QueueReservation {
    fn drop(&mut self) {
        if self.armed {
            self.armed = false;
            if let Ok(mut guard) = self.shared.state.lock() {
                guard.reserved_slots = guard.reserved_slots.saturating_sub(1);
                guard.reserved_bytes = guard.reserved_bytes.saturating_sub(self.preflight_len);
            }
        }
    }
}

/// Wrapper owned exclusively by external `Client` clones so dropping the last
/// external `Client` initiates non-blocking shutdown even while worker tasks hold
/// internal `Arc<ClientShared>` references.
pub(crate) struct ExternalGuard {
    pub(crate) shared: Arc<ClientShared>,
}

impl Drop for ExternalGuard {
    fn drop(&mut self) {
        let _ = self.shared.initiate_shutdown(ErrorKind::ClientClosed);
    }
}
