//! Atomic connection generation lifecycle, cancellation tokens, and
//! retirement barrier coordinating exclusive native pipe ownership.

#![forbid(unsafe_code)]

use core::future::poll_fn;
use core::pin::Pin;
use core::sync::atomic::{AtomicBool, Ordering};
use core::task::{Context, Poll, Waker};
use std::future::Future;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use tokio::sync::watch;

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
    next_waiter_id: u64,
    async_waiters: Vec<(u64, Waker)>,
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
            next_waiter_id: 1,
            async_waiters: Vec::new(),
            #[cfg(test)]
            test_retirement_delay: None,
        }
    }

    fn take_async_waiters(&mut self) -> Vec<Waker> {
        self.async_waiters.drain(..).map(|(_, w)| w).collect()
    }

    fn register_waiter(&mut self, waiter_slot: &mut Option<u64>, waker: &Waker) {
        if let Some(id) = *waiter_slot
            && let Some((_, existing)) = self.async_waiters.iter_mut().find(|(wid, _)| *wid == id)
        {
            if !existing.will_wake(waker) {
                *existing = waker.clone();
            }
            return;
        }
        let id = self.next_waiter_id;
        self.next_waiter_id = self.next_waiter_id.wrapping_add(1).max(1);
        *waiter_slot = Some(id);
        self.async_waiters.push((id, waker.clone()));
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

    pub(super) fn check_poisoned(
        &self,
        stage: TransportStage,
        certainty: DeliveryCertainty,
    ) -> Result<(), TransportError> {
        let guard = self.state.lock().map_err(|_| TransportError::Framing {
            stage,
            kind: FramingFailureKind::CoordinatorPoisoned,
            win32_code: None,
            certainty,
        })?;
        if guard.poisoned_unsettled {
            return Err(TransportError::Framing {
                stage,
                kind: FramingFailureKind::CompletionUncertain,
                win32_code: None,
                certainty,
            });
        }
        Ok(())
    }

    #[cfg(test)]
    pub(super) fn is_poisoned_unsettled(&self) -> bool {
        self.state
            .lock()
            .map_or(true, |guard| guard.poisoned_unsettled)
    }

    #[cfg(test)]
    pub(crate) fn snapshot(&self) -> Result<(Option<u64>, Option<u64>, bool), ()> {
        let guard = self.state.lock().map_err(|_| ())?;
        Ok((
            guard.active_gen,
            guard.retiring_gen,
            guard.poisoned_unsettled,
        ))
    }

    #[cfg(test)]
    pub(crate) async fn stress_async_wakeup_race(
        self: &Arc<Self>,
        iterations: usize,
    ) -> Result<(), TransportError> {
        for _ in 0..iterations {
            let dl = Instant::now() + Duration::from_secs(2);
            let pre = self.reserve_generation_async(dl, None).await?;
            let gen_id = pre.gen_id();
            let ticket = pre.enter_owner_thread();
            self.begin_retire(gen_id);

            let mover = std::thread::spawn(move || {
                ticket.finish(true);
            });
            self.wait_until_retired_async(gen_id, Instant::now() + Duration::from_secs(2))
                .await?;
            let _ = mover.join();
        }
        Ok(())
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

    /// Atomically reserves the next generation slot without blocking the
    /// calling Tokio executor thread while a prior generation finishes retiring.
    pub(super) async fn reserve_generation_async(
        self: &Arc<Self>,
        deadline: Instant,
        caller_cancel: Option<&watch::Receiver<bool>>,
    ) -> Result<PreSpawnReservation, TransportError> {
        let mut waiter = AsyncWaiterGuard::new(self);
        let mut sleep: Option<Pin<Box<tokio::time::Sleep>>> = None;
        let cancel_rx_check = caller_cancel;
        let mut cancel_rx_watch = caller_cancel.cloned();

        let wait_fut = poll_fn(|cx: &mut Context<'_>| {
            if let Some(cancel_rx) = cancel_rx_check
                && *cancel_rx.borrow()
            {
                return Poll::Ready(Err(TransportError::Cancelled {
                    stage: TransportStage::Coordination,
                    certainty: DeliveryCertainty::NotSent,
                }));
            }

            let mut guard = match self.state.lock() {
                Ok(g) => g,
                Err(_) => {
                    return Poll::Ready(Err(TransportError::Framing {
                        stage: TransportStage::Coordination,
                        kind: FramingFailureKind::CoordinatorPoisoned,
                        win32_code: None,
                        certainty: DeliveryCertainty::NotSent,
                    }));
                }
            };

            if guard.poisoned_unsettled {
                return Poll::Ready(Err(TransportError::Framing {
                    stage: TransportStage::Coordination,
                    kind: FramingFailureKind::CompletionUncertain,
                    win32_code: None,
                    certainty: DeliveryCertainty::NotSent,
                }));
            }

            if guard.active_gen.is_some() {
                return Poll::Ready(Err(TransportError::Framing {
                    stage: TransportStage::Coordination,
                    kind: FramingFailureKind::ActiveGenerationBusy,
                    win32_code: None,
                    certainty: DeliveryCertainty::NotSent,
                }));
            }

            if guard.retiring_gen.is_some() {
                let now = Instant::now();
                if now >= deadline {
                    return Poll::Ready(Err(TransportError::Framing {
                        stage: TransportStage::Coordination,
                        kind: FramingFailureKind::PreviousGenerationRetiring,
                        win32_code: None,
                        certainty: DeliveryCertainty::NotSent,
                    }));
                }
                // Register waiter under state mutex so exit notifications cannot be lost.
                guard.register_waiter(&mut waiter.waiter_id, cx.waker());
                drop(guard);

                let rem = deadline
                    .saturating_duration_since(now)
                    .max(Duration::from_millis(1));
                let s = sleep.get_or_insert_with(|| Box::pin(tokio::time::sleep(rem)));
                while s.as_mut().poll(cx).is_ready() {
                    let now_after = Instant::now();
                    if now_after >= deadline {
                        // Recheck state once right at expiry so settled wins ties.
                        if let Ok(g2) = self.state.lock()
                            && g2.retiring_gen.is_some()
                        {
                            return Poll::Ready(Err(TransportError::Framing {
                                stage: TransportStage::Coordination,
                                kind: FramingFailureKind::PreviousGenerationRetiring,
                                win32_code: None,
                                certainty: DeliveryCertainty::NotSent,
                            }));
                        }
                        cx.waker().wake_by_ref();
                        return Poll::Pending;
                    }
                    let next_rem = deadline
                        .saturating_duration_since(now_after)
                        .max(Duration::from_millis(1));
                    *s = Box::pin(tokio::time::sleep(next_rem));
                }
                return Poll::Pending;
            }

            if guard.exhausted {
                return Poll::Ready(Err(TransportError::Framing {
                    stage: TransportStage::Coordination,
                    kind: FramingFailureKind::GenerationExhausted,
                    win32_code: None,
                    certainty: DeliveryCertainty::NotSent,
                }));
            }

            let gen_id = guard.next_gen_id;
            match gen_id.checked_add(1) {
                Some(next) => guard.next_gen_id = next,
                None => guard.exhausted = true,
            }
            guard.active_gen = Some(gen_id);
            Poll::Ready(Ok(PreSpawnReservation {
                coordinator: Arc::clone(self),
                gen_id,
                handed_to_owner: false,
            }))
        });

        // Drive persistent cancel watch cleanly alongside `wait_fut` without dropping `changed()`.
        let Some(ref mut cancel_rx) = cancel_rx_watch else {
            return wait_fut.await;
        };
        let mut wait_fut = Box::pin(wait_fut);
        let mut cancel_fut = Box::pin(cancel_rx.wait_for(|v| *v));
        poll_fn(|cx: &mut Context<'_>| {
            if let Poll::Ready(res) = wait_fut.as_mut().poll(cx) {
                return Poll::Ready(res);
            }
            if let Poll::Ready(Ok(_)) = cancel_fut.as_mut().poll(cx) {
                return Poll::Ready(Err(TransportError::Cancelled {
                    stage: TransportStage::Coordination,
                    certainty: DeliveryCertainty::NotSent,
                }));
            }
            Poll::Pending
        })
        .await
    }

    /// Transitions an active generation into `retiring_gen` ONLY if it is still
    /// `active_gen`. Never revives an already-settled generation.
    pub(crate) fn begin_retire(&self, gen_id: u64) {
        let waiters = match self.state.lock() {
            Ok(mut guard) => {
                if guard.active_gen == Some(gen_id) {
                    guard.active_gen = None;
                    guard.retiring_gen = Some(gen_id);
                    self.settled_cvar.notify_all();
                    guard.take_async_waiters()
                } else {
                    Vec::new()
                }
            }
            Err(_) => Vec::new(),
        };
        for w in waiters {
            w.wake();
        }
    }

    /// Waits boundedly and asynchronously for the native owner thread to settle
    /// generation `gen_id`. Expiration preserves `retiring_gen` so replacement
    /// generations remain fenced until kernel drain finishes.
    pub(crate) async fn wait_until_retired_async(
        &self,
        gen_id: u64,
        cleanup_deadline: Instant,
    ) -> Result<(), TransportError> {
        let mut waiter = AsyncWaiterGuard::new(self);
        let mut sleep: Option<Pin<Box<tokio::time::Sleep>>> = None;

        poll_fn(|cx: &mut Context<'_>| {
            let mut guard = match self.state.lock() {
                Ok(g) => g,
                Err(_) => {
                    return Poll::Ready(Err(TransportError::Framing {
                        stage: TransportStage::Cleanup,
                        kind: FramingFailureKind::CoordinatorPoisoned,
                        win32_code: None,
                        certainty: DeliveryCertainty::MayHaveExecuted,
                    }));
                }
            };

            if guard.poisoned_unsettled {
                return Poll::Ready(Err(TransportError::Framing {
                    stage: TransportStage::Cleanup,
                    kind: FramingFailureKind::CompletionUncertain,
                    win32_code: None,
                    certainty: DeliveryCertainty::MayHaveExecuted,
                }));
            }

            let still_live = guard.active_gen == Some(gen_id) || guard.retiring_gen == Some(gen_id);
            if !still_live {
                return Poll::Ready(Ok(()));
            }

            let now = Instant::now();
            if now >= cleanup_deadline {
                return Poll::Ready(Err(TransportError::Framing {
                    stage: TransportStage::Cleanup,
                    kind: FramingFailureKind::CleanupTimedOut,
                    win32_code: None,
                    certainty: DeliveryCertainty::MayHaveExecuted,
                }));
            }

            // Register waker under mutex before dropping lock or polling timer.
            guard.register_waiter(&mut waiter.waiter_id, cx.waker());
            drop(guard);

            let rem = cleanup_deadline
                .saturating_duration_since(now)
                .max(Duration::from_millis(1));
            let s = sleep.get_or_insert_with(|| Box::pin(tokio::time::sleep(rem)));
            while s.as_mut().poll(cx).is_ready() {
                let now_after = Instant::now();
                if now_after >= cleanup_deadline {
                    match self.state.lock() {
                        Ok(g2) => {
                            if g2.poisoned_unsettled {
                                return Poll::Ready(Err(TransportError::Framing {
                                    stage: TransportStage::Cleanup,
                                    kind: FramingFailureKind::CompletionUncertain,
                                    win32_code: None,
                                    certainty: DeliveryCertainty::MayHaveExecuted,
                                }));
                            }
                            if g2.active_gen != Some(gen_id) && g2.retiring_gen != Some(gen_id) {
                                return Poll::Ready(Ok(()));
                            }
                        }
                        Err(_) => {
                            return Poll::Ready(Err(TransportError::Framing {
                                stage: TransportStage::Cleanup,
                                kind: FramingFailureKind::CoordinatorPoisoned,
                                win32_code: None,
                                certainty: DeliveryCertainty::MayHaveExecuted,
                            }));
                        }
                    }
                    return Poll::Ready(Err(TransportError::Framing {
                        stage: TransportStage::Cleanup,
                        kind: FramingFailureKind::CleanupTimedOut,
                        win32_code: None,
                        certainty: DeliveryCertainty::MayHaveExecuted,
                    }));
                }
                let next_rem = cleanup_deadline
                    .saturating_duration_since(now_after)
                    .max(Duration::from_millis(1));
                *s = Box::pin(tokio::time::sleep(next_rem));
            }
            Poll::Pending
        })
        .await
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
        let waiters = match self.state.lock() {
            Ok(mut guard) => {
                if guard.active_gen == Some(gen_id) {
                    guard.active_gen = None;
                }
                if guard.retiring_gen == Some(gen_id) {
                    guard.retiring_gen = None;
                }
                self.settled_cvar.notify_all();
                guard.take_async_waiters()
            }
            Err(_) => Vec::new(),
        };
        for w in waiters {
            w.wake();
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

        let waiters = match self.state.lock() {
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
                guard.take_async_waiters()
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
                guard.take_async_waiters()
            }
        };
        for w in waiters {
            w.wake();
        }
    }
}

struct AsyncWaiterGuard<'a> {
    coordinator: &'a RetirementCoordinator,
    waiter_id: Option<u64>,
}

impl<'a> AsyncWaiterGuard<'a> {
    const fn new(coordinator: &'a RetirementCoordinator) -> Self {
        Self {
            coordinator,
            waiter_id: None,
        }
    }
}

impl Drop for AsyncWaiterGuard<'_> {
    fn drop(&mut self) {
        if let Some(id) = self.waiter_id.take()
            && let Ok(mut guard) = self.coordinator.state.lock()
        {
            guard.async_waiters.retain(|(wid, _)| *wid != id);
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
