//! Audited Windows transport test-only FFI boundary.
//!
//! Only this module (for tests) and `transport::windows::ffi` (for runtime)
//! are permitted to invoke `unsafe` Win32 calls. Handles fake named-pipe
//! server creation, overlapped accept/read/write, deterministic security
//! descriptors, process handle counting, and subprocess-isolated impersonation
//! checks with fail-closed `RevertToSelf` enforcement.

#![allow(
    unsafe_code,
    reason = "Audited test-only Win32 named-pipe server and diagnostic FFI boundary"
)]
#![deny(unsafe_op_in_unsafe_fn)]

use core::ffi::c_void;
use core::mem;
use core::ptr::{self, NonNull};
use core::sync::atomic::{AtomicUsize, Ordering};
use std::os::windows::ffi::OsStrExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, IntoRawHandle, OwnedHandle};
use std::sync::Arc;

use windows_sys::Win32::Foundation::{
    ERROR_ACCESS_DENIED, ERROR_BROKEN_PIPE, ERROR_INVALID_HANDLE, ERROR_IO_INCOMPLETE,
    ERROR_IO_PENDING, ERROR_MORE_DATA, ERROR_NO_DATA, ERROR_OPERATION_ABORTED,
    ERROR_PIPE_CONNECTED, ERROR_PIPE_NOT_CONNECTED, GetLastError, HANDLE, INVALID_HANDLE_VALUE,
    LocalFree,
};
use windows_sys::Win32::Security::Authorization::ConvertStringSecurityDescriptorToSecurityDescriptorW;
use windows_sys::Win32::Security::{
    GetTokenInformation, PSECURITY_DESCRIPTOR, RevertToSelf, SECURITY_ATTRIBUTES,
    SECURITY_IMPERSONATION_LEVEL, SecurityAnonymous, SecurityIdentification, SecurityImpersonation,
    TOKEN_QUERY, TokenImpersonationLevel,
};
use windows_sys::Win32::Storage::FileSystem::{
    FILE_FLAG_FIRST_PIPE_INSTANCE, FILE_FLAG_OVERLAPPED, FlushFileBuffers, PIPE_ACCESS_DUPLEX,
    PIPE_ACCESS_OUTBOUND, ReadFile, WriteFile,
};
use windows_sys::Win32::System::IO::OVERLAPPED;
use windows_sys::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, ImpersonateNamedPipeClient,
    PIPE_READMODE_BYTE, PIPE_READMODE_MESSAGE, PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE,
    PIPE_TYPE_MESSAGE, PIPE_WAIT,
};
use windows_sys::Win32::System::Threading::{
    GetCurrentProcess, GetCurrentThread, GetProcessHandleCount, OpenThreadToken,
};

use crate::transport::windows::ffi::{
    DualWaitOutcome, ManualResetEvent, NativeOpState, OverlappedCompletion, WidePipeName,
    cancel_and_drain_overlapped_raw, query_overlapped_raw, validate_finite_timeout_ms,
    validate_nul_terminated_utf16, wait_io_or_cancel_raw,
};

const SDDL_REVISION_1: u32 = 1;

/// Configuration flags for a test named-pipe server instance.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct ServerPipeSpec {
    pub(super) message_mode: bool,
    pub(super) server_readmode_byte: bool,
    pub(super) max_instances: u32,
    pub(super) out_buffer_bytes: u32,
    pub(super) in_buffer_bytes: u32,
    pub(super) first_instance: bool,
    pub(super) deny_client_writes_and_access: bool,
    pub(super) deny_via_dacl: bool,
}

impl Default for ServerPipeSpec {
    fn default() -> Self {
        Self {
            message_mode: true,
            server_readmode_byte: false,
            max_instances: 1,
            out_buffer_bytes: 65_536,
            in_buffer_bytes: 65_536,
            first_instance: true,
            deny_client_writes_and_access: false,
            deny_via_dacl: false,
        }
    }
}

struct SecurityDescriptorBox {
    ptr: PSECURITY_DESCRIPTOR,
}

impl SecurityDescriptorBox {
    fn from_sddl(sddl: &str) -> Result<Self, u32> {
        if sddl.is_empty() || sddl.contains('\0') {
            return Err(87);
        }
        let wide: Vec<u16> = std::ffi::OsStr::new(sddl)
            .encode_wide()
            .chain(core::iter::once(0))
            .collect();
        let wide_ptr = validate_nul_terminated_utf16(&wide).map_err(|_| 87_u32)?;
        let mut sd: PSECURITY_DESCRIPTOR = ptr::null_mut();
        // SAFETY: `wide_ptr` is runtime-verified non-empty, interior-NUL-free,
        // and NUL-terminated UTF-16 backed by `wide`; `sd` receives a LocalAlloc
        // security descriptor freed unconditionally via `LocalFree` in `Drop`.
        let ok = unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                wide_ptr,
                SDDL_REVISION_1,
                &mut sd,
                ptr::null_mut(),
            )
        };
        if ok == 0 || sd.is_null() {
            // SAFETY: `GetLastError` immediately follows failed SDDL conversion.
            return Err(unsafe { windows_sys::Win32::Foundation::GetLastError() });
        }
        Ok(Self { ptr: sd })
    }
}

impl Drop for SecurityDescriptorBox {
    fn drop(&mut self) {
        if !self.ptr.is_null() {
            // SAFETY: `self.ptr` was allocated by `ConvertStringSecurityDescriptorToSecurityDescriptorW`.
            unsafe {
                let _ = LocalFree(self.ptr);
            }
            self.ptr = ptr::null_mut();
        }
    }
}

/// Heap-pinned raw buffer transferred exclusively into `TestOverlappedGuard`
/// prior to `ReadFile`/`WriteFile`. Stores exact `NonNull<[u8]>` provenance and is
/// reclaimed if and only if terminal kernel completion (`NotSubmitted` or
/// `TerminallyCompleted`) is verified.
struct TestPinnedBuffer {
    ptr: NonNull<[u8]>,
    len: usize,
    reclaim_counter: Option<Arc<AtomicUsize>>,
}

impl TestPinnedBuffer {
    fn from_vec(vec: Vec<u8>, reclaim_counter: Option<Arc<AtomicUsize>>) -> Result<Self, u32> {
        let len = vec.len();
        if u32::try_from(len).is_err() {
            return Err(87);
        }
        let raw: *mut [u8] = Box::into_raw(vec.into_boxed_slice());
        let ptr = NonNull::new(raw).ok_or(87_u32)?;
        Ok(Self {
            ptr,
            len,
            reclaim_counter,
        })
    }

    fn allocate_zeroed(len: usize, reclaim_counter: Option<Arc<AtomicUsize>>) -> Result<Self, u32> {
        if len == 0 || len > 65_536 || u32::try_from(len).is_err() {
            return Err(87);
        }
        let mut vec = Vec::new();
        vec.try_reserve_exact(len).map_err(|_| 14_u32)?;
        vec.resize(len, 0);
        Self::from_vec(vec, reclaim_counter)
    }

    fn as_ptr(&self) -> *const u8 {
        self.ptr.as_ptr().cast::<u8>()
    }

    fn as_mut_ptr(&self) -> *mut u8 {
        self.ptr.as_ptr().cast::<u8>()
    }

    fn len(&self) -> usize {
        self.len
    }

    /// Reclaims and frees the underlying `Box<[u8]>`.
    ///
    /// # Safety
    /// Caller must verify `op_state` is `NotSubmitted` or `TerminallyCompleted` so
    /// no Win32 IRP retains pointers to `self.ptr`, and zero Rust slices borrow it.
    unsafe fn reclaim_and_drop(self) {
        if let Some(counter) = &self.reclaim_counter {
            counter.fetch_add(1, Ordering::Relaxed);
        }
        // SAFETY: Upheld by caller settlement invariant.
        unsafe {
            drop(Box::from_raw(self.ptr.as_ptr()));
        }
    }
}

enum WaitAndDrainOutcome {
    Settled(OverlappedCompletion),
    Cancelled,
    Timeout(OverlappedCompletion),
    WaitFailed(u32),
    Uncertain(u32),
}

/// Exclusive overlapped operation session for `TestPipeServer` mirroring production
/// `NativeIoSession` invariants:
/// - Exclusive mutable ownership of `&mut TestPipeServer` and moved `ManualResetEvent`
///   guarantees concurrent operations cannot share or reset the same event.
/// - `OVERLAPPED` and active `TestPinnedBuffer` remain heap-pinned and owned inside
///   this guard until explicit `NotSubmitted` / `TerminallyCompleted` verification.
/// - Any `CompletionUncertain` state permanently retains `OVERLAPPED`, active buffer,
///   `io_event`, and `pipe` handle fail-closed (`into_raw_handle`), poisoning the
///   server before returning control.
struct TestOverlappedGuard<'srv> {
    server: &'srv mut TestPipeServer,
    pipe_raw: HANDLE,
    io_event: Option<ManualResetEvent>,
    ov_ptr: Option<NonNull<OVERLAPPED>>,
    buffer: Option<TestPinnedBuffer>,
    op_state: NativeOpState,
}

impl<'srv> TestOverlappedGuard<'srv> {
    fn prepare(
        server: &'srv mut TestPipeServer,
        buffer: Option<TestPinnedBuffer>,
    ) -> Result<Self, u32> {
        if server.poisoned_uncertain {
            if let Some(buf) = buffer {
                // SAFETY: Never submitted to Win32 (`NotSubmitted`).
                unsafe { buf.reclaim_and_drop() };
            }
            return Err(ERROR_OPERATION_ABORTED);
        }
        let pipe_raw = match server.as_handle() {
            Ok(h) => h,
            Err(err) => {
                if let Some(buf) = buffer {
                    // SAFETY: Never submitted to Win32 (`NotSubmitted`).
                    unsafe { buf.reclaim_and_drop() };
                }
                return Err(err);
            }
        };
        let Some(io_event) = server.io_event.take() else {
            if let Some(buf) = buffer {
                // SAFETY: Never submitted to Win32 (`NotSubmitted`).
                unsafe { buf.reclaim_and_drop() };
            }
            return Err(ERROR_IO_INCOMPLETE);
        };
        if let Err(err) = io_event.reset() {
            server.io_event = Some(io_event);
            if let Some(buf) = buffer {
                // SAFETY: `reset` failed prior to submission (`NotSubmitted`).
                unsafe { buf.reclaim_and_drop() };
            }
            return Err(err);
        }

        let ov_box = Box::new(OVERLAPPED {
            Internal: 0,
            InternalHigh: 0,
            // SAFETY: Zero `OVERLAPPED_0` union is valid per Win32 docs.
            Anonymous: unsafe { mem::zeroed() },
            hEvent: io_event.as_handle(),
        });
        let ov_ptr = NonNull::new(Box::into_raw(ov_box));
        Ok(Self {
            server,
            pipe_raw,
            io_event: Some(io_event),
            ov_ptr,
            buffer,
            op_state: NativeOpState::NotSubmitted,
        })
    }

    fn pipe_and_ov(&self) -> (HANDLE, *mut OVERLAPPED) {
        (
            self.pipe_raw,
            self.ov_ptr.expect("live OVERLAPPED").as_ptr(),
        )
    }

    fn read_buf_args(&self) -> (HANDLE, *mut u8, usize, *mut OVERLAPPED) {
        let buf = self.buffer.as_ref().expect("live read buffer");
        (
            self.pipe_raw,
            buf.as_mut_ptr(),
            buf.len(),
            self.ov_ptr.expect("live OVERLAPPED").as_ptr(),
        )
    }

    fn write_buf_args(&self) -> (HANDLE, *const u8, usize, *mut OVERLAPPED) {
        let buf = self.buffer.as_ref().expect("live write buffer");
        (
            self.pipe_raw,
            buf.as_ptr(),
            buf.len(),
            self.ov_ptr.expect("live OVERLAPPED").as_ptr(),
        )
    }

    fn arm_potentially_submitted(&mut self) {
        self.op_state = NativeOpState::PotentiallySubmitted;
    }

    fn mark_pending(&mut self) {
        self.op_state = NativeOpState::Pending;
    }

    fn mark_sync_terminated(&mut self) {
        self.op_state = NativeOpState::TerminallyCompleted;
    }

    fn forced_write_short_count(&self) -> Option<usize> {
        self.server.force_write_short_count
    }

    fn query_overlapped(&mut self, wait: bool, max_len: usize) -> OverlappedCompletion {
        if self.server.force_uncertain_settlement {
            self.retain_fail_closed();
            return OverlappedCompletion::Uncertain(ERROR_IO_INCOMPLETE);
        }
        let Some(ov_ptr) = self.ov_ptr else {
            self.retain_fail_closed();
            return OverlappedCompletion::Uncertain(ERROR_IO_INCOMPLETE);
        };
        // SAFETY: `pipe_raw`, `ov_ptr`, and active buffer remain live until this shared
        // production helper returns `TerminallyCompleted`.
        let (next_state, completion) =
            unsafe { query_overlapped_raw(self.pipe_raw, ov_ptr.as_ptr(), wait, max_len) };
        self.op_state = next_state;
        if next_state == NativeOpState::CompletionUncertain {
            self.retain_fail_closed();
        }
        completion
    }

    fn cancel_and_drain(&mut self, max_len: usize) -> OverlappedCompletion {
        if matches!(
            self.op_state,
            NativeOpState::NotSubmitted | NativeOpState::TerminallyCompleted
        ) {
            return OverlappedCompletion::Aborted;
        }
        if self.op_state == NativeOpState::CompletionUncertain {
            self.retain_fail_closed();
            return OverlappedCompletion::Uncertain(0);
        }
        if self.server.force_uncertain_settlement {
            self.retain_fail_closed();
            return OverlappedCompletion::Uncertain(ERROR_IO_INCOMPLETE);
        }
        let Some(ov_ptr) = self.ov_ptr else {
            self.retain_fail_closed();
            return OverlappedCompletion::Uncertain(ERROR_IO_INCOMPLETE);
        };
        // SAFETY: `pipe_raw`, `ov_ptr`, and active buffer remain live across `CancelIoEx`
        // and blocking `GetOverlappedResult(..., TRUE)`.
        let (next_state, completion) = unsafe {
            cancel_and_drain_overlapped_raw(self.pipe_raw, ov_ptr.as_ptr(), self.op_state, max_len)
        };
        self.op_state = next_state;
        if next_state == NativeOpState::CompletionUncertain {
            self.retain_fail_closed();
        }
        completion
    }

    fn wait_and_settle_pending(
        &mut self,
        cancel_ev: &ManualResetEvent,
        bounded_ms: u32,
        max_len: usize,
    ) -> WaitAndDrainOutcome {
        self.mark_pending();
        let outcome = {
            let io_ev = self.io_event.as_ref().expect("live io_event");
            wait_io_or_cancel_raw(io_ev, cancel_ev, bounded_ms)
        };
        match outcome {
            DualWaitOutcome::IoReady => match self.query_overlapped(true, max_len) {
                OverlappedCompletion::Uncertain(err) => WaitAndDrainOutcome::Uncertain(err),
                settled => WaitAndDrainOutcome::Settled(settled),
            },
            wait_exit @ (DualWaitOutcome::Cancelled
            | DualWaitOutcome::Timeout
            | DualWaitOutcome::Failed(_)) => {
                let drain = self.cancel_and_drain(max_len);
                if self.op_state == NativeOpState::CompletionUncertain {
                    let uerr = match drain {
                        OverlappedCompletion::Uncertain(e) => e,
                        _ => ERROR_IO_INCOMPLETE,
                    };
                    return WaitAndDrainOutcome::Uncertain(uerr);
                }
                match wait_exit {
                    DualWaitOutcome::Cancelled => WaitAndDrainOutcome::Cancelled,
                    DualWaitOutcome::Timeout => WaitAndDrainOutcome::Timeout(drain),
                    DualWaitOutcome::Failed(wait_err) => WaitAndDrainOutcome::WaitFailed(wait_err),
                    DualWaitOutcome::IoReady => unreachable!(),
                }
            }
        }
    }

    fn copy_settled_bytes(&self, len: usize, dst: &mut Vec<u8>) -> Result<(), u32> {
        assert_eq!(self.op_state, NativeOpState::TerminallyCompleted);
        let buf = self.buffer.as_ref().expect("live read buffer");
        if len > buf.len() {
            return Err(87);
        }
        // SAFETY: `op_state == TerminallyCompleted` establishes kernel finished writing
        // into `buf`, `len <= buf.len()`, and `&[u8]` is scoped solely to this copy.
        let slice = unsafe { core::slice::from_raw_parts(buf.as_ptr(), len) };
        dst.extend_from_slice(slice);
        Ok(())
    }

    fn retain_fail_closed(&mut self) {
        self.op_state = NativeOpState::CompletionUncertain;
        self.server.poisoned_uncertain = true;
        // Retain OVERLAPPED and active buffer pointers intentionally without freeing:
        let _ = self.ov_ptr.take();
        let _ = self.buffer.take();
        // Retain kernel event and pipe handle intentionally so neither is closed
        // or reused while an unsettled Win32 IRP may still touch them:
        if let Some(ev) = self.io_event.take() {
            let _ = ev.leak_handle();
        }
        if let Some(ev) = self.server.io_event.take() {
            let _ = ev.leak_handle();
        }
        if let Some(handle) = self.server.handle.take() {
            let _ = handle.into_raw_handle();
        }
    }
}

impl Drop for TestOverlappedGuard<'_> {
    fn drop(&mut self) {
        if matches!(
            self.op_state,
            NativeOpState::PotentiallySubmitted | NativeOpState::Pending
        ) {
            let max_len = self.buffer.as_ref().map_or(0, TestPinnedBuffer::len);
            let _ = self.cancel_and_drain(max_len);
        }

        if matches!(
            self.op_state,
            NativeOpState::NotSubmitted | NativeOpState::TerminallyCompleted
        ) {
            if let Some(buf) = self.buffer.take() {
                // SAFETY: `op_state` verifies kernel settlement completed cleanly.
                unsafe { buf.reclaim_and_drop() };
            }
            if let Some(ov_ptr) = self.ov_ptr.take() {
                if let Some(counter) = &self.server.ov_reclaim_counter {
                    counter.fetch_add(1, Ordering::Relaxed);
                }
                // SAFETY: `op_state` verifies kernel settlement completed cleanly.
                unsafe {
                    drop(Box::from_raw(ov_ptr.as_ptr()));
                }
            }
            if !self.server.poisoned_uncertain
                && let Some(ev) = self.io_event.take()
            {
                self.server.io_event = Some(ev);
            }
        } else {
            self.retain_fail_closed();
        }
    }
}

fn verify_exact_write_count(written: usize, expected_len: usize) -> Result<(), u32> {
    if written == expected_len {
        Ok(())
    } else {
        Err(87)
    }
}

pub(super) struct TestPipeServer {
    handle: Option<OwnedHandle>,
    io_event: Option<ManualResetEvent>,
    poisoned_uncertain: bool,
    force_uncertain_settlement: bool,
    force_write_short_count: Option<usize>,
    ov_reclaim_counter: Option<Arc<AtomicUsize>>,
    buf_reclaim_counter: Option<Arc<AtomicUsize>>,
}

impl Drop for TestPipeServer {
    fn drop(&mut self) {
        if self.poisoned_uncertain {
            if let Some(ev) = self.io_event.take() {
                let _ = ev.leak_handle();
            }
            if let Some(handle) = self.handle.take() {
                let _ = handle.into_raw_handle();
            }
        }
    }
}

impl TestPipeServer {
    pub(super) fn create(pipe_name: &str, spec: ServerPipeSpec) -> Result<Self, u32> {
        let wide = WidePipeName::from_str(pipe_name).map_err(|_| 87_u32)?;
        let wide_ptr = wide.as_validated_c_ptr().map_err(|_| 87_u32)?;
        let io_event = ManualResetEvent::new_unsignaled()?;

        let mut open_mode = if spec.deny_client_writes_and_access {
            PIPE_ACCESS_OUTBOUND | FILE_FLAG_OVERLAPPED
        } else {
            PIPE_ACCESS_DUPLEX | FILE_FLAG_OVERLAPPED
        };
        if spec.first_instance {
            open_mode |= FILE_FLAG_FIRST_PIPE_INSTANCE;
        }

        let pipe_mode = if spec.message_mode {
            let rm = if spec.server_readmode_byte {
                PIPE_READMODE_BYTE
            } else {
                PIPE_READMODE_MESSAGE
            };
            PIPE_TYPE_MESSAGE | rm | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS
        } else {
            PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS
        };

        // Optional explicit SDDL denying Generic-All to World (`D:(D;;GA;;;WD)`):
        // explicitly tests Win32 DACL enforcement without privilege elevation.
        let sd_guard = if spec.deny_via_dacl {
            Some(SecurityDescriptorBox::from_sddl("D:(D;;GA;;;WD)")?)
        } else {
            // Restrictive default local DACL: allow full access to SYSTEM/Creator Owner/Users locally
            // while rejecting remote clients via `PIPE_REJECT_REMOTE_CLIENTS`.
            None
        };

        let sa = sd_guard.as_ref().map(|sd| SECURITY_ATTRIBUTES {
            nLength: u32::try_from(mem::size_of::<SECURITY_ATTRIBUTES>()).unwrap_or(0),
            lpSecurityDescriptor: sd.ptr,
            bInheritHandle: 0,
        });
        let sa_ptr = sa.as_ref().map_or(ptr::null(), ptr::from_ref);

        // SAFETY: `wide_ptr` is release-verified NUL-terminated UTF-16 backed by `wide`;
        // `sa_ptr` stays valid alongside `sd_guard` across `CreateNamedPipeW`.
        let raw = unsafe {
            CreateNamedPipeW(
                wide_ptr,
                open_mode,
                pipe_mode,
                spec.max_instances,
                spec.out_buffer_bytes,
                spec.in_buffer_bytes,
                50,
                sa_ptr,
            )
        };
        if raw == INVALID_HANDLE_VALUE || raw.is_null() {
            // SAFETY: `GetLastError` immediately follows failed `CreateNamedPipeW`.
            return Err(unsafe { windows_sys::Win32::Foundation::GetLastError() });
        }
        // SAFETY: `CreateNamedPipeW` succeeded and produced a unique valid server pipe handle.
        let handle = unsafe { OwnedHandle::from_raw_handle(raw.cast::<c_void>()) };
        Ok(Self {
            handle: Some(handle),
            io_event: Some(io_event),
            poisoned_uncertain: false,
            force_uncertain_settlement: false,
            force_write_short_count: None,
            ov_reclaim_counter: None,
            buf_reclaim_counter: None,
        })
    }

    #[cfg(test)]
    fn is_poisoned_uncertain(&self) -> bool {
        self.poisoned_uncertain
    }

    #[cfg(test)]
    fn has_live_resources(&self) -> bool {
        self.handle.is_some() && self.io_event.is_some()
    }

    #[cfg(test)]
    fn set_test_force_uncertain_settlement(&mut self, force: bool) {
        self.force_uncertain_settlement = force;
    }

    #[cfg(test)]
    fn set_test_force_write_short_count(&mut self, forced: Option<usize>) {
        self.force_write_short_count = forced;
    }

    #[cfg(test)]
    fn set_test_reclaim_counters(
        &mut self,
        ov_reclaims: Arc<AtomicUsize>,
        buf_reclaims: Arc<AtomicUsize>,
    ) {
        self.ov_reclaim_counter = Some(ov_reclaims);
        self.buf_reclaim_counter = Some(buf_reclaims);
    }

    pub(super) fn accept_overlapped(
        &mut self,
        cancel_ev: &ManualResetEvent,
        timeout_ms: u32,
    ) -> Result<bool, u32> {
        let bounded_ms = validate_finite_timeout_ms(timeout_ms)?;
        let mut guard = TestOverlappedGuard::prepare(self, None)?;
        let (raw, ov_ptr) = guard.pipe_and_ov();
        guard.arm_potentially_submitted();
        // SAFETY: `raw` is live and `ov_ptr` points to heap-pinned `OVERLAPPED`
        // settled or retained fail-closed by `guard`.
        let ok = unsafe { ConnectNamedPipe(raw, ov_ptr) };

        let completion = if ok != 0 {
            match guard.query_overlapped(false, 0) {
                OverlappedCompletion::StillPending => {
                    match guard.wait_and_settle_pending(cancel_ev, bounded_ms, 0) {
                        WaitAndDrainOutcome::Settled(c) => c,
                        WaitAndDrainOutcome::Cancelled => return Ok(false),
                        WaitAndDrainOutcome::Timeout(drain) => {
                            return Ok(matches!(drain, OverlappedCompletion::Complete(_)));
                        }
                        WaitAndDrainOutcome::WaitFailed(err)
                        | WaitAndDrainOutcome::Uncertain(err) => return Err(err),
                    }
                }
                other => other,
            }
        } else {
            // SAFETY: `GetLastError` immediately follows failed `ConnectNamedPipe`.
            let gle = unsafe { GetLastError() };
            if gle == ERROR_PIPE_CONNECTED {
                guard.mark_sync_terminated();
                return Ok(true);
            }
            if gle != ERROR_IO_PENDING {
                guard.mark_sync_terminated();
                return Err(gle);
            }
            match guard.wait_and_settle_pending(cancel_ev, bounded_ms, 0) {
                WaitAndDrainOutcome::Settled(c) => c,
                WaitAndDrainOutcome::Cancelled => return Ok(false),
                WaitAndDrainOutcome::Timeout(drain) => {
                    return Ok(matches!(drain, OverlappedCompletion::Complete(_)));
                }
                WaitAndDrainOutcome::WaitFailed(err) | WaitAndDrainOutcome::Uncertain(err) => {
                    return Err(err);
                }
            }
        };

        match completion {
            OverlappedCompletion::Complete(_) => Ok(true),
            OverlappedCompletion::Aborted => Ok(false),
            OverlappedCompletion::BrokenOrDisconnected(c) | OverlappedCompletion::Uncertain(c) => {
                Err(c)
            }
            OverlappedCompletion::InvalidByteCount
            | OverlappedCompletion::MoreData(_)
            | OverlappedCompletion::StillPending => Err(87),
        }
    }

    pub(super) fn read_single_message(
        &mut self,
        cancel_ev: &ManualResetEvent,
        max_bytes: usize,
        timeout_ms: u32,
    ) -> Result<Option<Vec<u8>>, u32> {
        let bounded_ms = validate_finite_timeout_ms(timeout_ms)?;
        let chunk_len = max_bytes.clamp(64, 65_536);
        let buf_dword = u32::try_from(chunk_len).map_err(|_| 87_u32)?;
        let mut msg = Vec::new();
        loop {
            let buf =
                TestPinnedBuffer::allocate_zeroed(chunk_len, self.buf_reclaim_counter.clone())?;
            let mut guard = TestOverlappedGuard::prepare(self, Some(buf))?;
            let (raw, buf_ptr, buf_len, ov_ptr) = guard.read_buf_args();
            guard.arm_potentially_submitted();
            // SAFETY: `raw`, pinned `buf_ptr`, and pinned `ov_ptr` remain live until
            // `guard` establishes `TerminallyCompleted` or retains them fail-closed.
            let ok = unsafe { ReadFile(raw, buf_ptr, buf_dword, ptr::null_mut(), ov_ptr) };
            let gle = if ok != 0 {
                0
            } else {
                // SAFETY: Immediate error after failed `ReadFile`.
                unsafe { GetLastError() }
            };

            let completion = if ok == 0 && gle == ERROR_IO_PENDING {
                match guard.wait_and_settle_pending(cancel_ev, bounded_ms, buf_len) {
                    WaitAndDrainOutcome::Settled(c) => c,
                    WaitAndDrainOutcome::Cancelled => return Ok(None),
                    WaitAndDrainOutcome::Timeout(_) => return Err(1460),
                    WaitAndDrainOutcome::WaitFailed(err) | WaitAndDrainOutcome::Uncertain(err) => {
                        return Err(err);
                    }
                }
            } else if ok == 0 && gle != ERROR_MORE_DATA {
                guard.mark_sync_terminated();
                return if gle == ERROR_BROKEN_PIPE
                    || gle == ERROR_NO_DATA
                    || gle == ERROR_PIPE_NOT_CONNECTED
                {
                    Ok(None)
                } else {
                    Err(gle)
                };
            } else {
                match guard.query_overlapped(false, buf_len) {
                    OverlappedCompletion::StillPending => {
                        match guard.wait_and_settle_pending(cancel_ev, bounded_ms, buf_len) {
                            WaitAndDrainOutcome::Settled(c) => c,
                            WaitAndDrainOutcome::Cancelled => return Ok(None),
                            WaitAndDrainOutcome::Timeout(_) => return Err(1460),
                            WaitAndDrainOutcome::WaitFailed(err)
                            | WaitAndDrainOutcome::Uncertain(err) => return Err(err),
                        }
                    }
                    other => other,
                }
            };

            match completion {
                OverlappedCompletion::Complete(n) => {
                    guard.copy_settled_bytes(n, &mut msg)?;
                    return Ok(Some(msg));
                }
                OverlappedCompletion::MoreData(n) => {
                    guard.copy_settled_bytes(n, &mut msg)?;
                }
                OverlappedCompletion::BrokenOrDisconnected(_) | OverlappedCompletion::Aborted => {
                    return Ok(None);
                }
                OverlappedCompletion::Uncertain(uerr) => return Err(uerr),
                OverlappedCompletion::InvalidByteCount | OverlappedCompletion::StillPending => {
                    return Err(87);
                }
            }
        }
    }

    pub(super) fn write_single_message(
        &mut self,
        cancel_ev: &ManualResetEvent,
        data: &[u8],
        timeout_ms: u32,
    ) -> Result<(), u32> {
        let bounded_ms = validate_finite_timeout_ms(timeout_ms)?;
        let expected_len = data.len();
        let len_dword = u32::try_from(expected_len).map_err(|_| 87_u32)?;
        let pinned = TestPinnedBuffer::from_vec(data.to_vec(), self.buf_reclaim_counter.clone())?;
        let mut guard = TestOverlappedGuard::prepare(self, Some(pinned))?;
        let (raw, buf_ptr, buf_len, ov_ptr) = guard.write_buf_args();
        guard.arm_potentially_submitted();
        // SAFETY: `raw`, pinned `buf_ptr`, and pinned `ov_ptr` remain live until
        // `guard` establishes `TerminallyCompleted` or retains them fail-closed.
        let ok = unsafe { WriteFile(raw, buf_ptr, len_dword, ptr::null_mut(), ov_ptr) };

        let completion = if ok == 0 {
            // SAFETY: Immediate error after failed `WriteFile`.
            let gle = unsafe { GetLastError() };
            if gle != ERROR_IO_PENDING {
                guard.mark_sync_terminated();
                return Err(gle);
            }
            match guard.wait_and_settle_pending(cancel_ev, bounded_ms, buf_len) {
                WaitAndDrainOutcome::Settled(c) => c,
                WaitAndDrainOutcome::Cancelled => return Err(995),
                WaitAndDrainOutcome::Timeout(_) => return Err(1460),
                WaitAndDrainOutcome::WaitFailed(err) | WaitAndDrainOutcome::Uncertain(err) => {
                    return Err(err);
                }
            }
        } else {
            match guard.query_overlapped(false, buf_len) {
                OverlappedCompletion::StillPending => {
                    match guard.wait_and_settle_pending(cancel_ev, bounded_ms, buf_len) {
                        WaitAndDrainOutcome::Settled(c) => c,
                        WaitAndDrainOutcome::Cancelled => return Err(995),
                        WaitAndDrainOutcome::Timeout(_) => return Err(1460),
                        WaitAndDrainOutcome::WaitFailed(err)
                        | WaitAndDrainOutcome::Uncertain(err) => return Err(err),
                    }
                }
                other => other,
            }
        };

        match completion {
            OverlappedCompletion::Complete(written) => {
                let observed = guard.forced_write_short_count().unwrap_or(written);
                verify_exact_write_count(observed, expected_len)
            }
            OverlappedCompletion::Aborted => Err(995),
            OverlappedCompletion::BrokenOrDisconnected(c) | OverlappedCompletion::Uncertain(c) => {
                Err(c)
            }
            OverlappedCompletion::InvalidByteCount
            | OverlappedCompletion::MoreData(_)
            | OverlappedCompletion::StillPending => Err(87),
        }
    }

    pub(super) fn flush(&mut self) {
        if let Ok(raw) = self.as_handle() {
            // SAFETY: Handle live and not poisoned for `&mut self`.
            unsafe {
                let _ = FlushFileBuffers(raw);
            }
        }
    }

    pub(super) fn disconnect(&mut self) {
        if let Ok(raw) = self.as_handle() {
            // SAFETY: Handle live and not poisoned for `&mut self`.
            unsafe {
                let _ = DisconnectNamedPipe(raw);
            }
        }
    }

    /// Probes client security QoS inside a disposable child test process.
    /// Guarantees `RevertToSelf()` executes via RAII guard and aborts the
    /// isolated process if `RevertToSelf` fails (fail-closed, zero elevated context leak).
    pub(super) fn inspect_impersonation_level(&mut self) -> Result<ObservedImpersonation, u32> {
        let raw = self.as_handle()?;
        struct RevertGuard(bool);
        impl Drop for RevertGuard {
            fn drop(&mut self) {
                if self.0 {
                    // SAFETY: Called on exact test thread that succeeded `ImpersonateNamedPipeClient`.
                    let ok = unsafe { RevertToSelf() };
                    if ok == 0 {
                        // Fail closed per Section 6: isolated subprocess must never continue
                        // running under an unexpected impersonated security context.
                        std::process::abort();
                    }
                }
            }
        }

        // SAFETY: Valid connected pipe handle; `ImpersonateNamedPipeClient` affects
        // only this isolated child thread and is reverted unconditionally by `RevertGuard`.
        let imp_ok = unsafe { ImpersonateNamedPipeClient(raw) };
        if imp_ok == 0 {
            // SAFETY: Immediate error capture.
            return Err(unsafe { windows_sys::Win32::Foundation::GetLastError() });
        }
        let _revert_guard = RevertGuard(true);

        let mut token_raw: HANDLE = ptr::null_mut();
        // SAFETY: `GetCurrentThread()` returns pseudo-handle requiring no close;
        // `token_raw` receives newly opened thread token wrapped in `OwnedHandle`.
        let tok_ok = unsafe { OpenThreadToken(GetCurrentThread(), TOKEN_QUERY, 1, &mut token_raw) };
        if tok_ok == 0 {
            // SAFETY: Immediate error capture.
            return Err(unsafe { windows_sys::Win32::Foundation::GetLastError() });
        }
        if token_raw.is_null() || token_raw == INVALID_HANDLE_VALUE {
            return Err(ERROR_ACCESS_DENIED);
        }
        // SAFETY: Valid newly opened token handle.
        let token = unsafe { OwnedHandle::from_raw_handle(token_raw.cast::<c_void>()) };

        let mut level: SECURITY_IMPERSONATION_LEVEL = 0;
        let mut ret_len = 0u32;
        let expected = u32::try_from(mem::size_of::<SECURITY_IMPERSONATION_LEVEL>()).unwrap_or(4);
        // SAFETY: Valid `token`, stack `level`, and matching `expected` size.
        let info_ok = unsafe {
            GetTokenInformation(
                token.as_raw_handle() as HANDLE,
                TokenImpersonationLevel,
                (&mut level as *mut SECURITY_IMPERSONATION_LEVEL).cast::<c_void>(),
                expected,
                &mut ret_len,
            )
        };
        if info_ok == 0 {
            // SAFETY: Immediate error capture.
            return Err(unsafe { windows_sys::Win32::Foundation::GetLastError() });
        }

        Ok(match level {
            x if x == SecurityAnonymous => ObservedImpersonation::Anonymous,
            x if x == SecurityIdentification => ObservedImpersonation::Identification,
            x if x == SecurityImpersonation => ObservedImpersonation::Impersonation,
            other => ObservedImpersonation::Other(other),
        })
    }

    fn as_handle(&self) -> Result<HANDLE, u32> {
        if self.poisoned_uncertain {
            return Err(ERROR_OPERATION_ABORTED);
        }
        self.handle
            .as_ref()
            .map(|h| h.as_raw_handle() as HANDLE)
            .ok_or(ERROR_INVALID_HANDLE)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum ObservedImpersonation {
    Anonymous,
    Identification,
    Impersonation,
    Other(i32),
}

pub(super) fn current_process_handle_count() -> Result<u32, u32> {
    let mut count = 0u32;
    // SAFETY: `GetCurrentProcess()` pseudo-handle is always valid; `count` is aligned stack `u32`.
    let ok = unsafe { GetProcessHandleCount(GetCurrentProcess(), &mut count) };
    if ok == 0 {
        // SAFETY: Immediate error capture.
        return Err(unsafe { GetLastError() });
    }
    Ok(count)
}

#[cfg(test)]
mod tests {
    use core::panic::AssertUnwindSafe;
    use core::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    use windows_sys::Win32::Foundation::{ERROR_IO_PENDING, ERROR_OPERATION_ABORTED, GetLastError};
    use windows_sys::Win32::System::Pipes::ConnectNamedPipe;

    use super::{
        ServerPipeSpec, TestOverlappedGuard, TestPinnedBuffer, TestPipeServer,
        verify_exact_write_count,
    };
    use crate::transport::policy::SecurityQosMode;
    use crate::transport::windows::ffi::{ManualResetEvent, PipeHandle, WidePipeName};
    use crate::transport::windows::tests::fake_server::unique_test_pipe_name;

    const FFI_CHILD_ENV: &str = "SOUNDPAD_SDK_TEST_FFI_CHILD";

    fn run_ffi_subprocess(test_fn: &str, mode: &str) {
        let exe = std::env::current_exe().expect("current test exe");
        let output = std::process::Command::new(exe)
            .arg("--exact")
            .arg(test_fn)
            .arg("--nocapture")
            .env(FFI_CHILD_ENV, mode)
            .output()
            .expect("spawn isolated test ffi child process");
        assert!(
            output.status.success(),
            "isolated test ffi child failed: status={:?}\nstdout:\n{}\nstderr:\n{}",
            output.status,
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr),
        );
    }

    #[test]
    fn test_overlapped_guard_reclaims_settled_buffers_and_rejects_short_writes() {
        assert_eq!(verify_exact_write_count(5, 5), Ok(()));
        assert_eq!(verify_exact_write_count(4, 5), Err(87));

        let pipe_name = unique_test_pipe_name("ffi_settle_ok");
        let mut srv = TestPipeServer::create(&pipe_name, ServerPipeSpec::default()).unwrap();
        let ov_reclaims = Arc::new(AtomicUsize::new(0));
        let buf_reclaims = Arc::new(AtomicUsize::new(0));
        srv.set_test_reclaim_counters(Arc::clone(&ov_reclaims), Arc::clone(&buf_reclaims));

        let cancel = ManualResetEvent::new_unsignaled().unwrap();
        let client_name = pipe_name.clone();
        let client = std::thread::spawn(move || {
            let wide = WidePipeName::from_str(&client_name).unwrap();
            let pipe = PipeHandle::open(&wide, SecurityQosMode::Identification).unwrap();
            drop(pipe);
        });

        assert!(srv.accept_overlapped(&cancel, 3000).unwrap());
        client.join().unwrap();
        assert_eq!(ov_reclaims.load(Ordering::Relaxed), 1);
        assert_eq!(buf_reclaims.load(Ordering::Relaxed), 0);
        assert!(!srv.is_poisoned_uncertain());
        assert!(srv.has_live_resources());

        // Short write verification fails cleanly without poisoning a healthy server:
        srv.disconnect();
        let pipe2 = unique_test_pipe_name("ffi_short_write");
        let mut srv2 = TestPipeServer::create(&pipe2, ServerPipeSpec::default()).unwrap();
        let ov2 = Arc::new(AtomicUsize::new(0));
        let buf2 = Arc::new(AtomicUsize::new(0));
        srv2.set_test_reclaim_counters(Arc::clone(&ov2), Arc::clone(&buf2));
        srv2.set_test_force_write_short_count(Some(2));
        let c2_name = pipe2.clone();
        let c2 = std::thread::spawn(move || {
            let wide = WidePipeName::from_str(&c2_name).unwrap();
            let _p = PipeHandle::open(&wide, SecurityQosMode::Identification).unwrap();
            std::thread::sleep(std::time::Duration::from_millis(80));
        });
        assert!(srv2.accept_overlapped(&cancel, 3000).unwrap());
        let w_err = srv2
            .write_single_message(&cancel, b"R-200", 3000)
            .unwrap_err();
        assert_eq!(w_err, 87);
        assert!(!srv2.is_poisoned_uncertain());
        assert!(srv2.has_live_resources());
        assert_eq!(ov2.load(Ordering::Relaxed), 2);
        assert_eq!(buf2.load(Ordering::Relaxed), 1);
        srv2.set_test_force_write_short_count(None);
        assert_eq!(srv2.write_single_message(&cancel, b"R-200", 3000), Ok(()));
        assert_eq!(ov2.load(Ordering::Relaxed), 3);
        assert_eq!(buf2.load(Ordering::Relaxed), 2);
        c2.join().unwrap();
        srv2.disconnect();

        // Panic unwind while pending `ConnectNamedPipe` settles cleanly via `cancel_and_drain`:
        let pipe3 = unique_test_pipe_name("ffi_panic_clean");
        let mut srv3 = TestPipeServer::create(&pipe3, ServerPipeSpec::default()).unwrap();
        let ov3 = Arc::new(AtomicUsize::new(0));
        let buf3 = Arc::new(AtomicUsize::new(0));
        srv3.set_test_reclaim_counters(Arc::clone(&ov3), Arc::clone(&buf3));
        let panicked = std::panic::catch_unwind(AssertUnwindSafe(|| {
            let mut g = TestOverlappedGuard::prepare(&mut srv3, None).unwrap();
            let (raw, ov_ptr) = g.pipe_and_ov();
            g.arm_potentially_submitted();
            // SAFETY: Valid server pipe handle and pinned `OVERLAPPED`.
            let ok = unsafe { ConnectNamedPipe(raw, ov_ptr) };
            assert_eq!(ok, 0);
            // SAFETY: Immediate error after pending `ConnectNamedPipe`.
            assert_eq!(unsafe { GetLastError() }, ERROR_IO_PENDING);
            g.mark_pending();
            panic!("simulated panic while ConnectNamedPipe pending");
        }));
        assert!(panicked.is_err());
        assert_eq!(ov3.load(Ordering::Relaxed), 1);
        assert!(!srv3.is_poisoned_uncertain());
        assert!(srv3.has_live_resources());
    }

    #[test]
    fn test_overlapped_guard_uncertain_settlement_retains_resources_fail_closed_in_subprocess() {
        if std::env::var_os(FFI_CHILD_ENV).as_deref() == Some("uncertain_settlement".as_ref()) {
            let cancel = ManualResetEvent::new_unsignaled().unwrap();

            // 1. Uncertain settlement during `read_single_message` timeout drain MUST NOT free
            //    `OVERLAPPED` or pinned read buffer (`buf_reclaims == 0 && ov_reclaims == 0`),
            //    and MUST poison the server handle/event against reuse or close:
            let p_read = unique_test_pipe_name("ffi_unc_read");
            let mut srv_read = TestPipeServer::create(&p_read, ServerPipeSpec::default()).unwrap();
            let ov_read = Arc::new(AtomicUsize::new(0));
            let buf_read = Arc::new(AtomicUsize::new(0));
            srv_read.set_test_reclaim_counters(Arc::clone(&ov_read), Arc::clone(&buf_read));
            let p_read_client = p_read.clone();
            let c_read = std::thread::spawn(move || {
                let wide = WidePipeName::from_str(&p_read_client).unwrap();
                let _p = PipeHandle::open(&wide, SecurityQosMode::Identification).unwrap();
                std::thread::sleep(std::time::Duration::from_millis(120));
            });
            assert!(srv_read.accept_overlapped(&cancel, 3000).unwrap());
            srv_read.set_test_force_uncertain_settlement(true);
            let r_err = srv_read.read_single_message(&cancel, 256, 25).unwrap_err();
            assert_ne!(r_err, 0);
            assert!(srv_read.is_poisoned_uncertain());
            assert!(!srv_read.has_live_resources());
            assert_eq!(buf_read.load(Ordering::Relaxed), 0);
            assert_eq!(ov_read.load(Ordering::Relaxed), 1);
            assert_eq!(
                srv_read.read_single_message(&cancel, 256, 25),
                Err(ERROR_OPERATION_ABORTED)
            );
            assert_eq!(
                srv_read.write_single_message(&cancel, b"R-200", 25),
                Err(ERROR_OPERATION_ABORTED)
            );
            assert_eq!(
                srv_read.accept_overlapped(&cancel, 25),
                Err(ERROR_OPERATION_ABORTED)
            );
            c_read.join().unwrap();

            // 2. Uncertain settlement during `write_single_message` MUST NOT free write buffer or `OVERLAPPED`:
            let p_write = unique_test_pipe_name("ffi_unc_write");
            let mut srv_write =
                TestPipeServer::create(&p_write, ServerPipeSpec::default()).unwrap();
            let ov_write = Arc::new(AtomicUsize::new(0));
            let buf_write = Arc::new(AtomicUsize::new(0));
            srv_write.set_test_reclaim_counters(Arc::clone(&ov_write), Arc::clone(&buf_write));
            let p_write_client = p_write.clone();
            let c_write = std::thread::spawn(move || {
                let wide = WidePipeName::from_str(&p_write_client).unwrap();
                let _p = PipeHandle::open(&wide, SecurityQosMode::Identification).unwrap();
                std::thread::sleep(std::time::Duration::from_millis(80));
            });
            assert!(srv_write.accept_overlapped(&cancel, 3000).unwrap());
            srv_write.set_test_force_uncertain_settlement(true);
            let w_err = srv_write
                .write_single_message(&cancel, b"R-200", 500)
                .unwrap_err();
            assert_ne!(w_err, 0);
            assert!(srv_write.is_poisoned_uncertain());
            assert!(!srv_write.has_live_resources());
            assert_eq!(buf_write.load(Ordering::Relaxed), 0);
            assert_eq!(ov_write.load(Ordering::Relaxed), 1);
            c_write.join().unwrap();

            // 3. Panic unwind while active buffer + `OVERLAPPED` are pending under uncertain settlement
            //    retains both allocations + pipe + event fail-closed without freeing on unwind:
            let p_panic = unique_test_pipe_name("ffi_unc_panic");
            let mut srv_panic =
                TestPipeServer::create(&p_panic, ServerPipeSpec::default()).unwrap();
            let ov_panic = Arc::new(AtomicUsize::new(0));
            let buf_panic = Arc::new(AtomicUsize::new(0));
            srv_panic.set_test_reclaim_counters(Arc::clone(&ov_panic), Arc::clone(&buf_panic));
            srv_panic.set_test_force_uncertain_settlement(true);
            let panicked = std::panic::catch_unwind(AssertUnwindSafe(|| {
                let pinned =
                    TestPinnedBuffer::allocate_zeroed(128, Some(Arc::clone(&buf_panic))).unwrap();
                let mut g = TestOverlappedGuard::prepare(&mut srv_panic, Some(pinned)).unwrap();
                g.arm_potentially_submitted();
                g.mark_pending();
                panic!("simulated panic during active test I/O");
            }));
            assert!(panicked.is_err());
            assert!(srv_panic.is_poisoned_uncertain());
            assert!(!srv_panic.has_live_resources());
            assert_eq!(ov_panic.load(Ordering::Relaxed), 0);
            assert_eq!(buf_panic.load(Ordering::Relaxed), 0);

            // 4. Uncertain settlement during `accept_overlapped` timeout drain MUST retain
            //    `OVERLAPPED`, `pipe`, and `io_event` fail-closed and block follow-up ops:
            let p_acc = unique_test_pipe_name("ffi_unc_accept");
            let mut srv_acc = TestPipeServer::create(&p_acc, ServerPipeSpec::default()).unwrap();
            let ov_acc = Arc::new(AtomicUsize::new(0));
            let buf_acc = Arc::new(AtomicUsize::new(0));
            srv_acc.set_test_reclaim_counters(Arc::clone(&ov_acc), Arc::clone(&buf_acc));
            srv_acc.set_test_force_uncertain_settlement(true);
            let a_err = srv_acc.accept_overlapped(&cancel, 25).unwrap_err();
            assert_ne!(a_err, 0);
            assert!(srv_acc.is_poisoned_uncertain());
            assert!(!srv_acc.has_live_resources());
            assert_eq!(ov_acc.load(Ordering::Relaxed), 0);
            assert_eq!(
                srv_acc.accept_overlapped(&cancel, 25),
                Err(ERROR_OPERATION_ABORTED)
            );
            return;
        }

        run_ffi_subprocess(
            "transport::windows::tests::ffi::tests::test_overlapped_guard_uncertain_settlement_retains_resources_fail_closed_in_subprocess",
            "uncertain_settlement",
        );
    }
}
