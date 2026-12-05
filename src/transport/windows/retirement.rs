//! Atomic connection generation lifecycle, cancellation tokens, and
//! retirement barrier coordinating exclusive native pipe ownership.

#![forbid(unsafe_code)]

use core::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Instant;

use crate::error::{DeliveryCertainty, FramingFailureKind, TransportError, TransportStage};
use crate::transport::windows::ffi::ManualResetEvent;

/// Generation-scoped cancellation handle. Canceling generation `N` can never
/// signal or corrupt generation `N + 1`.
#[derive(Clone, Debug)]
pub(crate) struct GenerationCancelToken {
    gen_id: u64,
    canceled: Arc<AtomicBool>,
    ctrl_event: Arc<ManualResetEvent>,
}

impl GenerationCancelToken {
    pub(super) fn new(gen_id: u64) -> Result<Self, u32> {
        let ctrl_event = Arc::new(ManualResetEvent::new_unsignaled()?);
        Ok(Self {
            gen_id,
            canceled: Arc::new(AtomicBool::new(false)),
            ctrl_event,
        })
    }

    pub(crate) fn generation_id(&self) -> u64 {
        self.gen_id
    }

    pub(crate) fn is_canceled(&self) -> bool {
        self.canceled.load(Ordering::Acquire)
    }

    pub(super) fn canceled_flag(&self) -> &AtomicBool {
        &self.canceled
    }

    pub(crate) fn cancel(&self) {
        self.canceled.store(true, Ordering::Release);
        let _ = self.ctrl_event.signal();
    }

    pub(super) fn ctrl_event_arc(&self) -> Arc<ManualResetEvent> {
        Arc::clone(&self.ctrl_event)
    }

    pub(super) fn ctrl_event_signaled(&self) -> Result<bool, u32> {
        self.ctrl_event.is_signaled()
    }
}

#[derive(Debug)]
struct CoordinatorState {
    next_gen_id: u64,
    exhausted: bool,
    active_gen: Option<u64>,
    retiring_gen: Option<u64>,
    poisoned_unsettled: bool,
    #[cfg(test)]
    test_retirement_delay: Option<core::time::Duration>,
}

impl CoordinatorState {
    const fn new() -> Self {
        Self {
            next_gen_id: 1,
            exhausted: false,
            active_gen: None,
            retiring_gen: None,
            poisoned_unsettled: false,
            #[cfg(test)]
            test_retirement_delay: None,
        }
    }
}

/// Atomic generation coordinator ensuring at most one active or retiring
/// native owner thread exists for a logical connection at any time.
#[derive(Debug)]
pub(crate) struct RetirementCoordinator {
    state: Mutex<CoordinatorState>,
    settled_cvar: Condvar,
}

impl RetirementCoordinator {
    pub(crate) fn new() -> Arc<Self> {
        Arc::new(Self {
            state: Mutex::new(CoordinatorState::new()),
            settled_cvar: Condvar::new(),
        })
    }

    #[cfg(test)]
    pub(super) fn set_test_next_gen_id(&self, next_gen_id: u64) {
        if let Ok(mut guard) = self.state.lock() {
            guard.next_gen_id = next_gen_id;
            guard.exhausted = false;
        }
    }

    #[cfg(test)]
    pub(super) fn set_test_retirement_delay(&self, delay: Option<core::time::Duration>) {
        if let Ok(mut guard) = self.state.lock() {
            guard.test_retirement_delay = delay;
        }
    }

    #[cfg(test)]
    pub(super) fn is_poisoned_unsettled(&self) -> bool {
        self.state
            .lock()
            .map_or(true, |guard| guard.poisoned_unsettled)
    }

    #[cfg(test)]
    pub(super) fn snapshot(&self) -> Result<(Option<u64>, Option<u64>, bool), ()> {
        let guard = self.state.lock().map_err(|_| ())?;
        Ok((
            guard.active_gen,
            guard.retiring_gen,
            guard.poisoned_unsettled,
        ))
    }

    #[cfg(test)]
    pub(super) fn poison_mutex_for_test(coord: &Arc<Self>) {
        let cloned = Arc::clone(coord);
        let _ = std::thread::spawn(move || {
            let _guard = cloned.state.lock().unwrap();
            panic!("intentional coordinator lock poison test");
        })
        .join();
    }

    /// Atomically reserves the next generation slot, failing immediately if
    /// another generation is already active or poisoned, and waiting boundedly
    /// until `deadline` if a prior generation is currently retiring.
    pub(super) fn reserve_generation(
        self: &Arc<Self>,
        deadline: Instant,
        caller_cancel: Option<&GenerationCancelToken>,
    ) -> Result<PreSpawnReservation, TransportError> {
        let mut guard = self.state.lock().map_err(|_| TransportError::Framing {
            stage: TransportStage::Coordination,
            kind: FramingFailureKind::CoordinatorPoisoned,
            win32_code: None,
            certainty: DeliveryCertainty::NotSent,
        })?;

        loop {
            if guard.poisoned_unsettled {
                return Err(TransportError::Framing {
                    stage: TransportStage::Coordination,
                    kind: FramingFailureKind::CompletionUncertain,
                    win32_code: None,
                    certainty: DeliveryCertainty::NotSent,
                });
            }

            if caller_cancel.is_some_and(GenerationCancelToken::is_canceled) {
                return Err(TransportError::Cancelled {
                    stage: TransportStage::Coordination,
                    certainty: DeliveryCertainty::NotSent,
                });
            }

            if guard.active_gen.is_some() {
                return Err(TransportError::Framing {
                    stage: TransportStage::Coordination,
                    kind: FramingFailureKind::ActiveGenerationBusy,
                    win32_code: None,
                    certainty: DeliveryCertainty::NotSent,
                });
            }

            if guard.retiring_gen.is_some() {
                let now = Instant::now();
                if now >= deadline {
                    return Err(TransportError::Framing {
                        stage: TransportStage::Coordination,
                        kind: FramingFailureKind::PreviousGenerationRetiring,
                        win32_code: None,
                        certainty: DeliveryCertainty::NotSent,
                    });
                }
                let rem = deadline.saturating_duration_since(now);
                let (new_guard, _wait_res) =
                    self.settled_cvar.wait_timeout(guard, rem).map_err(|_| {
                        TransportError::Framing {
                            stage: TransportStage::Coordination,
                            kind: FramingFailureKind::CoordinatorPoisoned,
                            win32_code: None,
                            certainty: DeliveryCertainty::NotSent,
                        }
                    })?;
                guard = new_guard;
                continue;
            }

            if guard.exhausted {
                return Err(TransportError::Framing {
                    stage: TransportStage::Coordination,
                    kind: FramingFailureKind::GenerationExhausted,
                    win32_code: None,
                    certainty: DeliveryCertainty::NotSent,
                });
            }

            let gen_id = guard.next_gen_id;
            match gen_id.checked_add(1) {
                Some(next) => guard.next_gen_id = next,
                None => guard.exhausted = true,
            }
            guard.active_gen = Some(gen_id);
            return Ok(PreSpawnReservation {
                coordinator: Arc::clone(self),
                gen_id,
                handed_to_owner: false,
            });
        }
    }

    /// Transitions an active generation into `retiring_gen` ONLY if it is still
    /// `active_gen`. Never revives an already-settled generation.
    pub(super) fn begin_retire(&self, gen_id: u64) {
        if let Ok(mut guard) = self.state.lock()
            && guard.active_gen == Some(gen_id)
        {
            guard.active_gen = None;
            guard.retiring_gen = Some(gen_id);
            self.settled_cvar.notify_all();
        }
    }

    /// Waits boundedly for the native owner thread to settle generation `gen_id`.
    /// Note: Expiration returns `CleanupTimedOut` while leaving `retiring_gen`
    /// held so subsequent connection attempts remain fenced until kernel drain finishes.
    pub(super) fn wait_until_retired(
        &self,
        gen_id: u64,
        cleanup_deadline: Instant,
    ) -> Result<(), TransportError> {
        let mut guard = self.state.lock().map_err(|_| TransportError::Framing {
            stage: TransportStage::Cleanup,
            kind: FramingFailureKind::CoordinatorPoisoned,
            win32_code: None,
            certainty: DeliveryCertainty::MayHaveExecuted,
        })?;

        loop {
            if guard.poisoned_unsettled {
                return Err(TransportError::Framing {
                    stage: TransportStage::Cleanup,
                    kind: FramingFailureKind::CompletionUncertain,
                    win32_code: None,
                    certainty: DeliveryCertainty::MayHaveExecuted,
                });
            }

            let still_live = guard.active_gen == Some(gen_id) || guard.retiring_gen == Some(gen_id);
            if !still_live {
                return Ok(());
            }

            let now = Instant::now();
            if now >= cleanup_deadline {
                return Err(TransportError::Framing {
                    stage: TransportStage::Cleanup,
                    kind: FramingFailureKind::CleanupTimedOut,
                    win32_code: None,
                    certainty: DeliveryCertainty::MayHaveExecuted,
                });
            }
            let rem = cleanup_deadline.saturating_duration_since(now);
            let (new_guard, _wait_res) =
                self.settled_cvar.wait_timeout(guard, rem).map_err(|_| {
                    TransportError::Framing {
                        stage: TransportStage::Cleanup,
                        kind: FramingFailureKind::CoordinatorPoisoned,
                        win32_code: None,
                        certainty: DeliveryCertainty::MayHaveExecuted,
                    }
                })?;
            guard = new_guard;
        }
    }

    fn release_pre_spawn(&self, gen_id: u64) {
        if let Ok(mut guard) = self.state.lock() {
            if guard.active_gen == Some(gen_id) {
                guard.active_gen = None;
            }
            if guard.retiring_gen == Some(gen_id) {
                guard.retiring_gen = None;
            }
            self.settled_cvar.notify_all();
        }
    }

    /// Invoked strictly from the native owner thread once `IoStorage` settlement
    /// completes (or marks completion uncertain).
    pub(super) fn complete_owner_exit(&self, gen_id: u64, settled_cleanly: bool) {
        #[cfg(test)]
        let delay = self
            .state
            .lock()
            .ok()
            .and_then(|mut g| g.test_retirement_delay.take());
        #[cfg(test)]
        if let Some(d) = delay {
            std::thread::sleep(d);
        }

        match self.state.lock() {
            Ok(mut guard) => {
                if guard.active_gen == Some(gen_id) {
                    guard.active_gen = None;
                }
                if guard.retiring_gen == Some(gen_id) {
                    guard.retiring_gen = None;
                }
                if !settled_cleanly {
                    // Sticky fail-closed poison: never cleared by any subsequent operation.
                    guard.poisoned_unsettled = true;
                }
                self.settled_cvar.notify_all();
            }
            Err(poisoned) => {
                let mut guard = poisoned.into_inner();
                if guard.active_gen == Some(gen_id) {
                    guard.active_gen = None;
                }
                if guard.retiring_gen == Some(gen_id) {
                    guard.retiring_gen = None;
                }
                guard.poisoned_unsettled = true;
                self.settled_cvar.notify_all();
            }
        }
    }
}

/// Pre-spawn generation reservation. If `std::thread::Builder::spawn` fails
/// (or unwinding happens before entering the spawned thread body), dropping
/// this guard releases `active_gen`. Once transferred into the OS thread via
/// [`PreSpawnReservation::enter_owner_thread`], only the native owner may clear
/// the generation.
pub(super) struct PreSpawnReservation {
    coordinator: Arc<RetirementCoordinator>,
    gen_id: u64,
    handed_to_owner: bool,
}

impl PreSpawnReservation {
    pub(super) fn gen_id(&self) -> u64 {
        self.gen_id
    }

    pub(super) fn enter_owner_thread(mut self) -> OwnerSettlementTicket {
        self.handed_to_owner = true;
        OwnerSettlementTicket {
            coordinator: Arc::clone(&self.coordinator),
            gen_id: self.gen_id,
            settled: false,
        }
    }
}

impl Drop for PreSpawnReservation {
    fn drop(&mut self) {
        if !self.handed_to_owner {
            self.coordinator.release_pre_spawn(self.gen_id);
        }
    }
}

/// Ownership ticket held exclusively by the spawned native owner thread.
///
/// If the owner unwinds without calling [`OwnerSettlementTicket::finish`],
/// its destructor marks the coordinator `poisoned_unsettled` (fail-closed).
pub(super) struct OwnerSettlementTicket {
    coordinator: Arc<RetirementCoordinator>,
    gen_id: u64,
    settled: bool,
}

impl OwnerSettlementTicket {
    pub(super) fn finish(mut self, settled_cleanly: bool) {
        self.settled = true;
        self.coordinator
            .complete_owner_exit(self.gen_id, settled_cleanly);
    }
}

impl Drop for OwnerSettlementTicket {
    fn drop(&mut self) {
        if !self.settled {
            self.settled = true;
            // Conservative unwind fallback: if owner panicked before finishing
            // verified storage settlement, poison sticky coordinator state.
            self.coordinator.complete_owner_exit(self.gen_id, false);
        }
    }
}
