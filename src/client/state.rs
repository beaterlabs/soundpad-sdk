//! Shared lock-bounded queue state, RAII capacity reservations, single-shot
//! atomic request commitment slots, and O(1) shutdown control.

#![forbid(unsafe_code)]

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use tokio::sync::{Notify, oneshot, watch};
use tokio::time::Instant;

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
/// Reserved ──► Enqueued ──► ClaimedForDispatch ──► NativeSubmissionEntered ──► Settled
///    │            │                  │                         │
///    ├──► Abandoned                  ├──► Expired / Aborted    └──► CallerGone (worker finishes within deadline)
///    └──► DroppedBeforeEnqueue       └──► Expired / Abandoned
/// ```
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum RequestPhase {
    Reserved,
    Enqueued,
    ClaimedForDispatch,
    NativeSubmissionEntered,
    Abandoned,
    Settled,
}

struct SlotInner {
    phase: RequestPhase,
    caller_dropped: bool,
    reply_tx: Option<oneshot::Sender<Result<ParsedResponse, Error>>>,
}

/// Single terminal-result arbiter shared between the caller future (and its drop
/// guard) and the worker task. Ensures cancellation, timeout, shutdown, and
/// completion can never settle the same request twice.
pub(crate) struct RequestSlot {
    command_name: &'static str,
    inner: Mutex<SlotInner>,
}

impl RequestSlot {
    pub(crate) fn new(
        command_name: &'static str,
        reply_tx: oneshot::Sender<Result<ParsedResponse, Error>>,
    ) -> Arc<Self> {
        Arc::new(Self {
            command_name,
            inner: Mutex::new(SlotInner {
                phase: RequestPhase::Reserved,
                caller_dropped: false,
                reply_tx: Some(reply_tx),
            }),
        })
    }

    pub(crate) fn command_name(&self) -> &'static str {
        self.command_name
    }

    #[cfg(test)]
    pub(crate) fn phase(&self) -> RequestPhase {
        self.inner.lock().map_or(RequestPhase::Settled, |g| g.phase)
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

    /// Atomically abandons a pre-write request (`Reserved`/`Enqueued`/`ClaimedForDispatch`)
    /// if the caller has already dropped, returning `true` so zero OS dispatch or
    /// timeout commit occurs.
    pub(crate) fn abandon_if_caller_dropped_pre_write(&self) -> bool {
        let Ok(mut guard) = self.inner.lock() else {
            return false;
        };
        if guard.caller_dropped {
            if matches!(
                guard.phase,
                RequestPhase::Reserved | RequestPhase::Enqueued | RequestPhase::ClaimedForDispatch
            ) {
                guard.phase = RequestPhase::Abandoned;
            }
            guard.reply_tx = None;
            return true;
        }
        guard.phase == RequestPhase::Abandoned
    }

    /// Atomically advances `ClaimedForDispatch -> NativeSubmissionEntered` iff the
    /// caller is still waiting; if `caller_dropped` fired concurrently pre-write,
    /// marks `Abandoned` and returns `false` so zero dispatch happens.
    pub(crate) fn try_enter_native_submission_or_abandon_dropped(&self) -> bool {
        let Ok(mut guard) = self.inner.lock() else {
            return false;
        };
        if guard.caller_dropped
            || matches!(guard.phase, RequestPhase::Abandoned | RequestPhase::Settled)
        {
            if matches!(
                guard.phase,
                RequestPhase::Reserved | RequestPhase::Enqueued | RequestPhase::ClaimedForDispatch
            ) {
                guard.phase = RequestPhase::Abandoned;
            }
            guard.reply_tx = None;
            return false;
        }
        if guard.phase == RequestPhase::ClaimedForDispatch {
            guard.phase = RequestPhase::NativeSubmissionEntered;
            return true;
        }
        false
    }

    /// Marks that native/transport `exchange_encoded` submission has been entered.
    /// Worker loss after this point cannot prove `NotSent` unless transport
    /// returns an explicit proven pre-write `NotSent` error.
    pub(crate) fn mark_native_submission_entered(&self) {
        if let Ok(mut guard) = self.inner.lock()
            && guard.phase == RequestPhase::ClaimedForDispatch
        {
            guard.phase = RequestPhase::NativeSubmissionEntered;
        }
    }

    /// Invoked synchronously when the caller's RPC future drops before observing
    /// a reply. Returns `(was_pre_dispatch, should_wake_worker_sweep)`.
    pub(crate) fn on_caller_drop(&self) -> (bool, bool) {
        let Ok(mut guard) = self.inner.lock() else {
            return (false, false);
        };
        guard.caller_dropped = true;
        guard.reply_tx = None;
        match guard.phase {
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
                // exchange within original deadline per CONNECTION_LIFECYCLE.md.
                (false, false)
            }
            RequestPhase::Abandoned | RequestPhase::Settled => (false, false),
        }
    }

    /// Atomically commits the unique terminal outcome for this request.
    /// Returns `true` if this caller was the first/only arbiter to commit.
    pub(crate) fn commit_terminal(&self, outcome: Result<ParsedResponse, Error>) -> bool {
        let tx = {
            let Ok(mut guard) = self.inner.lock() else {
                return false;
            };
            if matches!(guard.phase, RequestPhase::Settled | RequestPhase::Abandoned) {
                guard.reply_tx = None;
                return false;
            }
            guard.phase = RequestPhase::Settled;
            guard.reply_tx.take()
        };
        if let Some(sender) = tx {
            let _ = sender.send(outcome);
        }
        true
    }

    /// Returns conservative certainty on unexpected worker termination/panic.
    pub(crate) fn worker_loss_certainty(&self) -> DeliveryCertainty {
        match self.inner.lock() {
            Ok(guard) => match guard.phase {
                RequestPhase::Reserved
                | RequestPhase::Enqueued
                | RequestPhase::ClaimedForDispatch
                | RequestPhase::Abandoned => DeliveryCertainty::NotSent,
                RequestPhase::NativeSubmissionEntered | RequestPhase::Settled => {
                    DeliveryCertainty::MayHaveExecuted
                }
            },
            Err(_) => DeliveryCertainty::MayHaveExecuted,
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

pub(crate) struct ClientStateInner {
    pub(crate) status: LifecycleStatus,
    pub(crate) accepting_epoch: u64,
    pub(crate) shutdown_requested: bool,
    pub(crate) shutdown_deadline: Option<Instant>,
    pub(crate) startup_completed: bool,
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
                accepting_epoch: 1,
                shutdown_requested: false,
                shutdown_deadline: None,
                startup_completed: false,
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

    /// Non-waiting capacity reservation BEFORE request allocation/encoding.
    /// Reserved slots count toward `max_queued_requests` globally even across
    /// generation invalidation until this RAII guard drops or enqueues.
    pub(crate) fn try_reserve(
        self: &Arc<Self>,
        preflight_len: usize,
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
            if guard.accepting_epoch != reservation.gen_epoch {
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

    /// Sweeps expired and caller-abandoned entries from `queued`, freeing
    /// retained buffers and global capacity immediately while any active
    /// exchange remains busy. Returns entries that expired for external terminal settlement.
    pub(crate) fn sweep_queued(&self, now: Instant) -> Vec<QueuedEntry> {
        let mut expired = Vec::new();
        let Ok(mut guard) = self.state.lock() else {
            return expired;
        };

        let mut remaining = VecDeque::with_capacity(guard.queued.len());
        while let Some(entry) = guard.queued.pop_front() {
            if entry.slot.is_abandoned() {
                drop(entry.request_bytes);
                continue;
            }
            if now >= entry.deadline {
                expired.push(entry);
                continue;
            }
            remaining.push_back(entry);
        }
        guard.queued = remaining;
        expired
    }

    /// Pops the next live entry from FIFO queue, skipping abandoned/expired items
    /// and returning expired entries to be settled cleanly outside the lock.
    pub(crate) fn pop_next_dispatchable(
        &self,
        now: Instant,
        mark_active: bool,
    ) -> (Option<(QueuedEntry, u64)>, Vec<QueuedEntry>) {
        let mut expired = Vec::new();
        let mut popped = None;

        if let Ok(mut guard) = self.state.lock() {
            while let Some(entry) = guard.queued.pop_front() {
                if entry.slot.is_abandoned() {
                    drop(entry.request_bytes);
                    continue;
                }
                if now >= entry.deadline {
                    expired.push(entry);
                    continue;
                }
                if entry.slot.try_claim_for_dispatch() {
                    if mark_active {
                        guard.active = Some(ActiveExchangeRecord {
                            slot: Arc::clone(&entry.slot),
                            #[cfg(test)]
                            bytes_len: entry.request_bytes.len(),
                            #[cfg(test)]
                            capacity_len: entry.request_bytes.capacity(),
                        });
                    }
                    let epoch = guard.accepting_epoch;
                    popped = Some((entry, epoch));
                    break;
                }
            }
        }

        (popped, expired)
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

    /// Closes admission for the tainted generation by incrementing `accepting_epoch`
    /// FIRST under mutex and draining only the old generation's queued items (`NotSent`).
    /// Never resets `reserved_slots` while live `QueueReservation` guards exist.
    pub(crate) fn close_epoch_and_drain_old_generation(
        &self,
        tainted_epoch: u64,
    ) -> Vec<QueuedEntry> {
        let mut drained = Vec::new();
        if let Ok(mut guard) = self.state.lock() {
            if guard.accepting_epoch == tainted_epoch {
                guard.accepting_epoch = tainted_epoch.saturating_add(1);
            }
            let mut keep = VecDeque::with_capacity(guard.queued.len());
            while let Some(entry) = guard.queued.pop_front() {
                if entry.gen_epoch <= tainted_epoch {
                    drained.push(entry);
                } else {
                    keep.push_back(entry);
                }
            }
            guard.queued = keep;
        }
        drained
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
        let (first_trigger, drained): (bool, Vec<QueuedEntry>) = {
            let mut guard = match self.state.lock() {
                Ok(g) => g,
                Err(poisoned) => poisoned.into_inner(),
            };
            let first = !guard.shutdown_requested;
            guard.shutdown_requested = true;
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
            (first, guard.queued.drain(..).collect())
        };

        for entry in drained {
            let cmd = entry.slot.command_name();
            entry.slot.commit_terminal(Err(Error::new(
                kind_on_drain,
                DeliveryCertainty::NotSent,
                ErrorStage::Queue,
                Some(cmd),
                None,
            )));
        }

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

        self.shutdown_done_rx.clone()
    }

    pub(crate) fn drain_queued_on_shutdown(&self, kind_on_drain: ErrorKind) {
        let drained: Vec<QueuedEntry> = match self.state.lock() {
            Ok(mut guard) => guard.queued.drain(..).collect(),
            Err(poisoned) => poisoned.into_inner().queued.drain(..).collect(),
        };
        for entry in drained {
            let cmd = entry.slot.command_name();
            entry.slot.commit_terminal(Err(Error::new(
                kind_on_drain,
                DeliveryCertainty::NotSent,
                ErrorStage::Queue,
                Some(cmd),
                None,
            )));
        }
    }

    pub(crate) fn shutdown_deadline(&self) -> Instant {
        self.state
            .lock()
            .ok()
            .and_then(|g| g.shutdown_deadline)
            .unwrap_or_else(|| Instant::now() + self.config.cleanup_timeout())
    }

    pub(crate) fn publish_shutdown_result(
        &self,
        terminal_status: LifecycleStatus,
        result: Result<(), Error>,
    ) {
        if let Ok(mut guard) = self.state.lock() {
            guard.status = terminal_status;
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
            guard.status = LifecycleStatus::WorkerLost;
            let drained: Vec<QueuedEntry> = guard.queued.drain(..).collect();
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

        for entry in drained {
            let cmd = entry.slot.command_name();
            entry.slot.commit_terminal(Err(Error::new(
                ErrorKind::WorkerLost,
                DeliveryCertainty::NotSent,
                ErrorStage::Queue,
                Some(cmd),
                None,
            )));
        }

        if let Some(slot) = active_slot {
            let cmd = slot.command_name();
            let certainty = slot.worker_loss_certainty();
            let stage = if certainty == DeliveryCertainty::NotSent {
                ErrorStage::Write
            } else {
                ErrorStage::Read
            };
            slot.commit_terminal(Err(Error::new(
                ErrorKind::WorkerLost,
                certainty,
                stage,
                Some(cmd),
                None,
            )));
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
