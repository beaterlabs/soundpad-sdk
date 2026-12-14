//! Audited Win32 overlapped named-pipe FFI boundary (ADR-0003).
//!
//! This module and its test-only sibling (`tests/ffi.rs`) are the ONLY source
//! files in `soundpad-sdk` permitted to invoke `unsafe` Win32 bindings. Safe
//! sibling state machines cannot construct raw `HANDLE`s, access `OVERLAPPED`,
//! or view active DMA buffers directly while an operation is pending or
//! potentially submitted.

#![allow(
    unsafe_code,
    reason = "Audited Win32 overlapped named-pipe FFI boundary (ADR-0003)"
)]
#![deny(unsafe_op_in_unsafe_fn)]

use core::ffi::c_void;
use core::mem::{self, ManuallyDrop};
use core::ptr::{self, NonNull};
#[cfg(test)]
use core::sync::atomic::AtomicUsize;
use core::sync::atomic::{AtomicBool, Ordering};
use std::os::windows::ffi::OsStrExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, IntoRawHandle, OwnedHandle};
use std::sync::Arc;
use std::time::Instant;

use windows_sys::Win32::Foundation::{
    ERROR_ACCESS_DENIED, ERROR_BAD_PIPE, ERROR_BROKEN_PIPE, ERROR_FILE_NOT_FOUND,
    ERROR_IO_INCOMPLETE, ERROR_IO_PENDING, ERROR_MORE_DATA, ERROR_NO_DATA, ERROR_NOT_FOUND,
    ERROR_OPERATION_ABORTED, ERROR_PIPE_BUSY, ERROR_PIPE_NOT_CONNECTED, GENERIC_READ,
    GENERIC_WRITE, GetLastError, HANDLE, INVALID_HANDLE_VALUE, WAIT_OBJECT_0, WAIT_TIMEOUT,
};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, FILE_FLAG_OVERLAPPED, OPEN_EXISTING, ReadFile, SECURITY_ANONYMOUS,
    SECURITY_IDENTIFICATION, SECURITY_SQOS_PRESENT, WriteFile,
};
use windows_sys::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};
use windows_sys::Win32::System::Pipes::{
    GetNamedPipeHandleStateW, GetNamedPipeInfo, PIPE_TYPE_MESSAGE, PeekNamedPipe,
    SetNamedPipeHandleState, WaitNamedPipeW,
};
use windows_sys::Win32::System::Threading::{
    CreateEventW, ResetEvent, SetEvent, WaitForMultipleObjects, WaitForSingleObject,
};

use crate::transport::policy::SecurityQosMode;

/// Explicit native overlapped operation lifecycle tracking kernel ownership of
/// `OVERLAPPED` and DMA buffer raw pointers.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum NativeOpState {
    /// No kernel operation is using `OVERLAPPED` or DMA buffers.
    NotSubmitted,
    /// Armed directly prior to `ReadFile` / `WriteFile` so unwind guards drain or
    /// retain pointers even if an unexpected fault occurs at submission.
    PotentiallySubmitted,
    /// `ReadFile` / `WriteFile` returned `ERROR_IO_PENDING` (or `GetOverlappedResult`
    /// returned `ERROR_IO_INCOMPLETE`).
    Pending,
    /// Kernel settlement has been positively established via immediate synchronous
    /// completion, verified synchronous error, or terminal `GetOverlappedResult`.
    TerminallyCompleted,
    /// Settlement could not be verified; native storage and handle MUST NOT be
    /// freed or reused and the owning coordinator is permanently poisoned.
    CompletionUncertain,
}

/// Enforces in both debug and release builds that Win32 wait timeouts stay
/// strictly finite (`1..=u32::MAX - 1`), never passing `0` or `INFINITE`.
pub(super) fn validate_finite_timeout_ms(timeout_ms: u32) -> Result<u32, u32> {
    if (1..u32::MAX).contains(&timeout_ms) {
        Ok(timeout_ms)
    } else {
        Err(87)
    }
}

/// Safe wrapper over a Win32 manual-reset event (`OwnedHandle`), shared solely
/// as a generation-scoped cancellation trigger.
#[derive(Debug)]
pub(super) struct ManualResetEvent {
    handle: OwnedHandle,
}

impl ManualResetEvent {
    pub(super) fn new_unsignaled() -> Result<Self, u32> {
        // SAFETY: Passing null security attributes and null name creates an unnamed
        // manual-reset (`bManualReset = 1`) initially unsignaled (`bInitialState = 0`)
        // event object with default handle ownership transferred to `OwnedHandle`
        // only after validating non-null / non-invalid handle return.
        let raw = unsafe { CreateEventW(ptr::null(), 1, 0, ptr::null()) };
        if raw.is_null() || raw == INVALID_HANDLE_VALUE {
            // SAFETY: `GetLastError` immediately follows the failed `CreateEventW`.
            return Err(unsafe { GetLastError() });
        }
        // SAFETY: `raw` is a newly created valid Win32 event `HANDLE`.
        let owned = unsafe { OwnedHandle::from_raw_handle(raw.cast::<c_void>()) };
        Ok(Self { handle: owned })
    }

    pub(super) fn signal(&self) -> Result<(), u32> {
        let raw = self.handle.as_raw_handle() as HANDLE;
        // SAFETY: `raw` points to a live `OwnedHandle` event kept alive by `&self`.
        let ok = unsafe { SetEvent(raw) };
        if ok == 0 {
            // SAFETY: `GetLastError` immediately follows failed `SetEvent`.
            return Err(unsafe { GetLastError() });
        }
        Ok(())
    }

    pub(super) fn reset(&self) -> Result<(), u32> {
        let raw = self.handle.as_raw_handle() as HANDLE;
        // SAFETY: `raw` points to a live `OwnedHandle` event kept alive by `&self`.
        let ok = unsafe { ResetEvent(raw) };
        if ok == 0 {
            // SAFETY: `GetLastError` immediately follows failed `ResetEvent`.
            return Err(unsafe { GetLastError() });
        }
        Ok(())
    }

    pub(super) fn is_signaled(&self) -> Result<bool, u32> {
        let raw = self.handle.as_raw_handle() as HANDLE;
        // SAFETY: `raw` points to a live `OwnedHandle` event; `0` ms performs a
        // non-blocking status poll without mutating event state.
        let wait = unsafe { WaitForSingleObject(raw, 0) };
        if wait == WAIT_OBJECT_0 {
            Ok(true)
        } else if wait == WAIT_TIMEOUT {
            Ok(false)
        } else {
            // SAFETY: `GetLastError` immediately follows `WAIT_FAILED` / unexpected status.
            Err(unsafe { GetLastError() })
        }
    }

    /// Waits boundedly `[1..=MAX_WIN32_FINITE_TIMEOUT_MS]` for this event to signal.
    pub(super) fn wait_bounded(&self, timeout_ms: u32) -> WaitOutcome {
        let Ok(bounded_ms) = validate_finite_timeout_ms(timeout_ms) else {
            return WaitOutcome::Failed(87);
        };
        let raw = self.handle.as_raw_handle() as HANDLE;
        // SAFETY: `raw` is owned by `&self` and `bounded_ms` is finite (`1..u32::MAX`).
        let wait = unsafe { WaitForSingleObject(raw, bounded_ms) };
        if wait == WAIT_OBJECT_0 {
            WaitOutcome::Signaled
        } else if wait == WAIT_TIMEOUT {
            WaitOutcome::Timeout
        } else {
            // SAFETY: `GetLastError` immediately follows `WAIT_FAILED`.
            WaitOutcome::Failed(unsafe { GetLastError() })
        }
    }

    pub(super) fn as_handle(&self) -> HANDLE {
        self.handle.as_raw_handle() as HANDLE
    }

    /// Consumes the event without closing its Win32 kernel handle.
    /// Used exclusively for fail-closed retention when I/O settlement is uncertain.
    pub(super) fn leak_handle(self) -> HANDLE {
        self.handle.into_raw_handle() as HANDLE
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum WaitOutcome {
    Signaled,
    Timeout,
    Failed(u32),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum DualWaitOutcome {
    IoReady,
    Cancelled,
    Timeout,
    Failed(u32),
}

/// Safe wrapper for the Win32 `CreateFileW` result mapped cleanly to OS codes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum OpenPipeError {
    Absent(u32),
    Busy(u32),
    AccessDenied(u32),
    Other(u32),
}

/// Owned named-pipe client handle guaranteed closed only after I/O settlement.
#[derive(Debug)]
pub(super) struct PipeHandle {
    handle: OwnedHandle,
}

impl PipeHandle {
    pub(super) fn open(
        wide_name: &WidePipeName,
        qos: SecurityQosMode,
    ) -> Result<Self, OpenPipeError> {
        let Ok(name_ptr) = wide_name.as_validated_c_ptr() else {
            return Err(OpenPipeError::Other(87));
        };
        let qos_flag = match qos {
            SecurityQosMode::Identification => SECURITY_IDENTIFICATION,
            SecurityQosMode::Anonymous => SECURITY_ANONYMOUS,
        };
        let flags = FILE_FLAG_OVERLAPPED | SECURITY_SQOS_PRESENT | qos_flag;
        // SAFETY: `name_ptr` is release-verified non-empty, interior-NUL-free,
        // and NUL-terminated UTF-16 backed by `&WidePipeName`; `lpsecurityattributes`
        // and `htemplatefile` are null.
        let raw = unsafe {
            CreateFileW(
                name_ptr,
                GENERIC_READ | GENERIC_WRITE,
                0,
                ptr::null(),
                OPEN_EXISTING,
                flags,
                ptr::null_mut(),
            )
        };
        if raw == INVALID_HANDLE_VALUE || raw.is_null() {
            // SAFETY: `GetLastError` immediately follows failed `CreateFileW`.
            let err = unsafe { GetLastError() };
            return Err(match err {
                ERROR_FILE_NOT_FOUND => OpenPipeError::Absent(err),
                ERROR_PIPE_BUSY => OpenPipeError::Busy(err),
                ERROR_ACCESS_DENIED => OpenPipeError::AccessDenied(err),
                _ => OpenPipeError::Other(err),
            });
        }
        // SAFETY: `CreateFileW` succeeded and returned a unique live kernel pipe handle.
        let handle = unsafe { OwnedHandle::from_raw_handle(raw.cast::<c_void>()) };
        Ok(Self { handle })
    }

    pub(super) fn query_info(&self) -> Result<(u32, u32, u32, u32), u32> {
        let mut flags: u32 = 0;
        let mut out_buf: u32 = 0;
        let mut in_buf: u32 = 0;
        let mut max_inst: u32 = 0;
        // SAFETY: Handle is live for `&self`; all out pointers point to distinct stack `u32`s.
        let ok = unsafe {
            GetNamedPipeInfo(
                self.as_handle(),
                &mut flags,
                &mut out_buf,
                &mut in_buf,
                &mut max_inst,
            )
        };
        if ok == 0 {
            // SAFETY: `GetLastError` immediately follows failed `GetNamedPipeInfo`.
            return Err(unsafe { GetLastError() });
        }
        Ok((flags, out_buf, in_buf, max_inst))
    }

    pub(super) fn set_message_wait_mode(&self) -> Result<(u32, u32), u32> {
        let mode = windows_sys::Win32::System::Pipes::PIPE_READMODE_MESSAGE
            | windows_sys::Win32::System::Pipes::PIPE_WAIT;
        // SAFETY: Handle is live for `&self`; `mode` points to a valid initialized `u32`;
        // optional collection pointers are null per Win32 docs.
        let ok =
            unsafe { SetNamedPipeHandleState(self.as_handle(), &mode, ptr::null(), ptr::null()) };
        if ok == 0 {
            // SAFETY: `GetLastError` immediately follows failed `SetNamedPipeHandleState`.
            return Err(unsafe { GetLastError() });
        }

        let mut observed_state: u32 = 0;
        let mut cur_instances: u32 = 0;
        // SAFETY: Handle is live for `&self`; `lpstate` and `lpcurinstances` are distinct stack locals.
        let ok_state = unsafe {
            GetNamedPipeHandleStateW(
                self.as_handle(),
                &mut observed_state,
                &mut cur_instances,
                ptr::null_mut(),
                ptr::null_mut(),
                ptr::null_mut(),
                0,
            )
        };
        if ok_state == 0 {
            // SAFETY: `GetLastError` immediately follows failed `GetNamedPipeHandleStateW`.
            return Err(unsafe { GetLastError() });
        }
        Ok((observed_state, cur_instances))
    }

    pub(super) fn peek_available(&self) -> Result<(u32, u32), u32> {
        let mut total_avail: u32 = 0;
        let mut bytes_left: u32 = 0;
        // SAFETY: Handle is live for `&self`; buffer is null (`0` size) to observe
        // buffered byte counts non-destructively without reading payload bytes.
        let ok = unsafe {
            PeekNamedPipe(
                self.as_handle(),
                ptr::null_mut(),
                0,
                ptr::null_mut(),
                &mut total_avail,
                &mut bytes_left,
            )
        };
        if ok == 0 {
            // SAFETY: `GetLastError` immediately follows failed `PeekNamedPipe`.
            return Err(unsafe { GetLastError() });
        }
        Ok((total_avail, bytes_left))
    }

    pub(super) fn as_handle(&self) -> HANDLE {
        self.handle.as_raw_handle() as HANDLE
    }

    fn into_raw_forget(self) -> HANDLE {
        self.handle.into_raw_handle() as HANDLE
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum WidePipeNameError {
    Empty,
    EmbeddedNul,
    MissingNulTerminator,
}

/// Validates unconditionally at runtime that a UTF-16 slice contains at least one
/// non-NUL code unit, ends cleanly with a single trailing NUL, and contains zero
/// embedded NUL code units prior to the terminator.
pub(super) fn validate_nul_terminated_utf16(
    units: &[u16],
) -> Result<*const u16, WidePipeNameError> {
    if units.is_empty() || (units.len() == 1 && units[0] == 0) {
        return Err(WidePipeNameError::Empty);
    }
    let Some((&last, prefix)) = units.split_last() else {
        return Err(WidePipeNameError::Empty);
    };
    if last != 0 {
        return Err(WidePipeNameError::MissingNulTerminator);
    }
    if prefix.contains(&0) {
        return Err(WidePipeNameError::EmbeddedNul);
    }
    Ok(units.as_ptr())
}

/// Release-enforced NUL-terminated UTF-16 local endpoint / pipe string.
///
/// The wrapped buffer cannot be constructed empty, unterminated, or with
/// interior NULs, guaranteeing every pointer passed into `CreateFileW`,
/// `WaitNamedPipeW`, or `CreateNamedPipeW` satisfies Win32 C-string invariants in
/// both debug and release builds.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(super) struct WidePipeName {
    units: Vec<u16>,
}

impl WidePipeName {
    /// Encodes a local pipe path into a verified NUL-terminated UTF-16 buffer.
    pub(super) fn from_str(pipe_name: &str) -> Result<Self, WidePipeNameError> {
        if pipe_name.is_empty() {
            return Err(WidePipeNameError::Empty);
        }
        if pipe_name.contains('\0') {
            return Err(WidePipeNameError::EmbeddedNul);
        }
        let mut wide: Vec<u16> = std::ffi::OsStr::new(pipe_name).encode_wide().collect();
        wide.push(0);
        Self::from_utf16_with_nul(wide)
    }

    /// Validates an already-encoded UTF-16 buffer unconditionally in debug & release.
    pub(super) fn from_utf16_with_nul(units: Vec<u16>) -> Result<Self, WidePipeNameError> {
        validate_nul_terminated_utf16(&units)?;
        Ok(Self { units })
    }

    pub(super) fn as_validated_c_ptr(&self) -> Result<*const u16, WidePipeNameError> {
        validate_nul_terminated_utf16(&self.units)
    }
}

pub(super) fn is_pipe_type_message(pipe_flags: u32) -> bool {
    (pipe_flags & PIPE_TYPE_MESSAGE) == PIPE_TYPE_MESSAGE
}

pub(super) fn is_pipe_readmode_message(state_flags: u32) -> bool {
    (state_flags & windows_sys::Win32::System::Pipes::PIPE_READMODE_MESSAGE)
        == windows_sys::Win32::System::Pipes::PIPE_READMODE_MESSAGE
}

/// Invokes `WaitNamedPipeW` with a strictly positive finite timeout (`1..=u32::MAX - 1`).
pub(super) fn wait_named_pipe(wide_name: &WidePipeName, timeout_ms: u32) -> Result<(), u32> {
    let Ok(name_ptr) = wide_name.as_validated_c_ptr() else {
        return Err(87);
    };
    let bounded_ms = validate_finite_timeout_ms(timeout_ms)?;
    // SAFETY: `name_ptr` is release-verified NUL-terminated UTF-16 backed by `wide_name`
    // and `bounded_ms` is verified in `1..=MAX_WIN32_FINITE_TIMEOUT_MS` (neither
    // `NMPWAIT_USE_DEFAULT_WAIT` nor `NMPWAIT_WAIT_FOREVER`).
    let ok = unsafe { WaitNamedPipeW(name_ptr, bounded_ms) };
    if ok == 0 {
        // SAFETY: `GetLastError` immediately follows failed `WaitNamedPipeW`.
        return Err(unsafe { GetLastError() });
    }
    Ok(())
}

/// Raw write allocation transferred by move from `Vec<u8>` without copying or
/// assuming `len == capacity`.
struct RawWriteBuffer {
    ptr: NonNull<u8>,
    len: usize,
    capacity: usize,
}

impl RawWriteBuffer {
    fn from_vec(vec: Vec<u8>) -> Result<Self, ()> {
        let len = vec.len();
        let capacity = vec.capacity();
        if len == 0 || u32::try_from(len).is_err() {
            return Err(());
        }
        let mut manual = ManuallyDrop::new(vec);
        let raw = manual.as_mut_ptr();
        let ptr = NonNull::new(raw).expect("non-empty Vec buffer pointer is non-null");
        Ok(Self { ptr, len, capacity })
    }

    unsafe fn reclaim_and_drop(self) {
        // SAFETY: Caller guarantees no Win32 IRP retains pointers to `self.ptr`
        // and `self.ptr`/`len`/`capacity` came directly from `Vec<u8>` via
        // `ManuallyDrop` in `from_vec`.
        unsafe {
            drop(Vec::from_raw_parts(
                self.ptr.as_ptr(),
                self.len,
                self.capacity,
            ));
        }
    }
}

/// Raw read DMA buffer allocated once per connection generation via `Box::into_raw`
/// storing the exact `NonNull<[u8]>` provenance so struct moves never retag or
/// synthesize slice fat pointers.
struct RawReadBuffer {
    ptr: NonNull<[u8]>,
    len: usize,
}

impl RawReadBuffer {
    fn try_new(chunk_bytes: usize) -> Result<Self, ()> {
        if chunk_bytes == 0 || chunk_bytes > 65_536 || u32::try_from(chunk_bytes).is_err() {
            return Err(());
        }
        let mut buf = Vec::new();
        buf.try_reserve_exact(chunk_bytes).map_err(|_| ())?;
        buf.resize(chunk_bytes, 0);
        let slice = buf.into_boxed_slice();
        let len = slice.len();
        let raw: *mut [u8] = Box::into_raw(slice);
        let ptr = NonNull::new(raw).ok_or(())?;
        Ok(Self { ptr, len })
    }

    fn data_ptr(&self) -> *mut u8 {
        self.ptr.as_ptr().cast::<u8>()
    }

    fn len(&self) -> usize {
        self.len
    }

    unsafe fn reclaim_and_drop(self) {
        // SAFETY: Caller guarantees no pending Win32 IRP holds `self.ptr` and no
        // Rust slices borrow `self.ptr`. Reclaims the exact `Box<[u8]>` pointer
        // produced by `Box::into_raw`.
        unsafe {
            drop(Box::from_raw(self.ptr.as_ptr()));
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum ReadStep {
    Complete(usize),
    MoreData(usize),
    Pending,
    Aborted,
    CancelledBeforeSubmit,
    DeadlineBeforeSubmit,
    BrokenOrDisconnected(u32),
    InvalidByteCount,
    Uncertain(u32),
    Failed(u32),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum WriteStep {
    PreparationFailed(u32),
    Complete(usize),
    Pending,
    Aborted,
    CancelledBeforeSubmit,
    DeadlineBeforeSubmit,
    RequestLengthInvalid,
    BrokenOrDisconnected(u32),
    InvalidByteCount,
    Uncertain(u32),
    Failed(u32),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum OverlappedCompletion {
    Complete(usize),
    MoreData(usize),
    Aborted,
    StillPending,
    BrokenOrDisconnected(u32),
    InvalidByteCount,
    Uncertain(u32),
}

/// Pure classification of a Win32 `GetOverlappedResult` outcome alongside
/// immediate `GetLastError()` code.
///
/// Shared identically by production (`NativeIoSession`) and test FFI
/// (`TestOverlappedGuard`) so settlement guarantees never diverge:
/// - Only explicit success (`ok == true`), `ERROR_MORE_DATA`,
///   `ERROR_OPERATION_ABORTED`, or documented pipe-termination codes establish
///   `NativeOpState::TerminallyCompleted`.
/// - `ERROR_IO_INCOMPLETE` during non-blocking polling remains `Pending`;
///   under blocking `wait == true` or any arbitrary unrecognized failure code,
///   settlement cannot be proven and fails closed into `CompletionUncertain`.
pub(super) fn classify_overlapped_result(
    ok: bool,
    gle: u32,
    transferred: u32,
    wait: bool,
    max_len: usize,
) -> (NativeOpState, OverlappedCompletion) {
    if ok {
        let Ok(bytes) = usize::try_from(transferred) else {
            return (
                NativeOpState::TerminallyCompleted,
                OverlappedCompletion::InvalidByteCount,
            );
        };
        if bytes > max_len {
            return (
                NativeOpState::TerminallyCompleted,
                OverlappedCompletion::InvalidByteCount,
            );
        }
        return (
            NativeOpState::TerminallyCompleted,
            OverlappedCompletion::Complete(bytes),
        );
    }

    match gle {
        ERROR_IO_INCOMPLETE => {
            if wait {
                (
                    NativeOpState::CompletionUncertain,
                    OverlappedCompletion::Uncertain(gle),
                )
            } else {
                (NativeOpState::Pending, OverlappedCompletion::StillPending)
            }
        }
        ERROR_MORE_DATA => {
            let Ok(bytes) = usize::try_from(transferred) else {
                return (
                    NativeOpState::TerminallyCompleted,
                    OverlappedCompletion::InvalidByteCount,
                );
            };
            if bytes > max_len {
                return (
                    NativeOpState::TerminallyCompleted,
                    OverlappedCompletion::InvalidByteCount,
                );
            }
            (
                NativeOpState::TerminallyCompleted,
                OverlappedCompletion::MoreData(bytes),
            )
        }
        ERROR_OPERATION_ABORTED => (
            NativeOpState::TerminallyCompleted,
            OverlappedCompletion::Aborted,
        ),
        c if is_pipe_termination_error(c) => (
            NativeOpState::TerminallyCompleted,
            OverlappedCompletion::BrokenOrDisconnected(c),
        ),
        other => (
            NativeOpState::CompletionUncertain,
            OverlappedCompletion::Uncertain(other),
        ),
    }
}

/// Bounded dual-wait on `io_event` (`WAIT_OBJECT_0`) vs `ctrl_event` (`WAIT_OBJECT_0 + 1`).
pub(super) fn wait_io_or_cancel_raw(
    io_event: &ManualResetEvent,
    ctrl_event: &ManualResetEvent,
    timeout_ms: u32,
) -> DualWaitOutcome {
    let Ok(bounded_ms) = validate_finite_timeout_ms(timeout_ms) else {
        return DualWaitOutcome::Failed(87);
    };
    let handles = [io_event.as_handle(), ctrl_event.as_handle()];
    // SAFETY: Both event handles remain valid for `&ManualResetEvent` and
    // `bounded_ms` is verified in `1..u32::MAX` (`< INFINITE`) with `bWaitAll = FALSE`.
    let wait = unsafe { WaitForMultipleObjects(2, handles.as_ptr(), 0, bounded_ms) };
    if wait == WAIT_OBJECT_0 {
        DualWaitOutcome::IoReady
    } else if wait == WAIT_OBJECT_0 + 1 {
        DualWaitOutcome::Cancelled
    } else if wait == WAIT_TIMEOUT {
        DualWaitOutcome::Timeout
    } else {
        // SAFETY: `GetLastError` immediately follows `WAIT_FAILED` / unexpected status.
        DualWaitOutcome::Failed(unsafe { GetLastError() })
    }
}

/// Queries `GetOverlappedResult` and returns the classified `(NativeOpState, OverlappedCompletion)`.
///
/// # Safety
/// - `pipe` must be a valid open overlapped kernel pipe handle for the duration of this call.
/// - `ov_ptr` must be non-null, properly aligned, and point to a heap-pinned `OVERLAPPED` whose
///   associated I/O buffer (up to `max_len` bytes) stays live and unaliased until this function
///   establishes `NativeOpState::TerminallyCompleted`.
pub(super) unsafe fn query_overlapped_raw(
    pipe: HANDLE,
    ov_ptr: *mut OVERLAPPED,
    wait: bool,
    max_len: usize,
) -> (NativeOpState, OverlappedCompletion) {
    let mut transferred: u32 = 0;
    // SAFETY: Caller guarantees live `pipe`, pinned `ov_ptr`, and live active I/O buffer.
    let ok =
        unsafe { GetOverlappedResult(pipe, ov_ptr, &mut transferred, if wait { 1 } else { 0 }) };
    let gle = if ok != 0 {
        0
    } else {
        // SAFETY: `GetLastError` immediately follows `GetOverlappedResult == FALSE`.
        unsafe { GetLastError() }
    };
    classify_overlapped_result(ok != 0, gle, transferred, wait, max_len)
}

/// Requests cancellation via `CancelIoEx` and unconditionally drains kernel settlement via
/// blocking `GetOverlappedResult(..., TRUE)`. Neither `CancelIoEx == TRUE` nor
/// `ERROR_NOT_FOUND` alone establishes settlement.
///
/// # Safety
/// - Identical handle, `OVERLAPPED`, and active I/O buffer lifetime contract as `query_overlapped_raw`.
pub(super) unsafe fn cancel_and_drain_overlapped_raw(
    pipe: HANDLE,
    ov_ptr: *mut OVERLAPPED,
    op_state: NativeOpState,
    max_len: usize,
) -> (NativeOpState, OverlappedCompletion) {
    if matches!(
        op_state,
        NativeOpState::NotSubmitted | NativeOpState::TerminallyCompleted
    ) {
        return (op_state, OverlappedCompletion::Aborted);
    }
    if op_state == NativeOpState::CompletionUncertain {
        return (
            NativeOpState::CompletionUncertain,
            OverlappedCompletion::Uncertain(0),
        );
    }

    // SAFETY: Caller guarantees live `pipe` and pinned `ov_ptr`.
    let cancel_ok = unsafe { CancelIoEx(pipe, ov_ptr) };
    if cancel_ok == 0 {
        // Capture immediately; even `ERROR_NOT_FOUND` only indicates `CancelIoEx` saw
        // no queued request — unconditional `query_overlapped_raw(wait = true)` below
        // establishes kernel settlement or enters `CompletionUncertain`.
        // SAFETY: `GetLastError` immediately follows failed `CancelIoEx`.
        let gle = unsafe { GetLastError() };
        let _raced_or_not_found = gle == ERROR_NOT_FOUND;
    }

    // SAFETY: Caller guarantees resources stay live until terminal settlement.
    unsafe { query_overlapped_raw(pipe, ov_ptr, true, max_len) }
}

/// Exclusive native owner thread resource holder guaranteeing pointer validity,
/// explicit operation state transitions, panic unwind drain, and sticky leak
/// fallback when terminal kernel completion cannot be proven.
pub(super) struct NativeIoSession {
    pipe: Option<PipeHandle>,
    io_event: Option<ManualResetEvent>,
    ctrl_event: Arc<ManualResetEvent>,
    overlapped_ptr: Option<NonNull<OVERLAPPED>>,
    read_dma: Option<RawReadBuffer>,
    active_write: Option<RawWriteBuffer>,
    op_state: NativeOpState,
    settled_cleanly: bool,
    #[cfg(test)]
    write_call_counter: Option<Arc<AtomicUsize>>,
    #[cfg(test)]
    post_prepare_write_hook: Option<Arc<dyn Fn() + Send + Sync>>,
    #[cfg(test)]
    post_prepare_read_hook: Option<Arc<dyn Fn() + Send + Sync>>,
    #[cfg(test)]
    test_force_uncertain_settlement: bool,
    #[cfg(test)]
    test_force_wait_failed: bool,
    #[cfg(test)]
    pub(super) test_write_prepare_error: Option<u32>,
}

impl NativeIoSession {
    pub(super) fn try_new(
        pipe: PipeHandle,
        io_event: ManualResetEvent,
        ctrl_event: Arc<ManualResetEvent>,
        read_chunk_bytes: usize,
        #[cfg(test)] write_call_counter: Option<Arc<AtomicUsize>>,
    ) -> Result<Self, ()> {
        let read_dma = RawReadBuffer::try_new(read_chunk_bytes)?;
        let ov_box = Box::new(OVERLAPPED {
            Internal: 0,
            InternalHigh: 0,
            Anonymous: unsafe {
                // SAFETY: All-zeros `OVERLAPPED_0` union is valid per Win32 `OVERLAPPED` definition.
                mem::zeroed()
            },
            hEvent: io_event.as_handle(),
        });
        let overlapped_ptr = NonNull::new(Box::into_raw(ov_box));
        Ok(Self {
            pipe: Some(pipe),
            io_event: Some(io_event),
            ctrl_event,
            overlapped_ptr,
            read_dma: Some(read_dma),
            active_write: None,
            op_state: NativeOpState::NotSubmitted,
            settled_cleanly: true,
            #[cfg(test)]
            write_call_counter,
            #[cfg(test)]
            post_prepare_write_hook: None,
            #[cfg(test)]
            post_prepare_read_hook: None,
            #[cfg(test)]
            test_force_uncertain_settlement: false,
            #[cfg(test)]
            test_force_wait_failed: false,
            #[cfg(test)]
            test_write_prepare_error: None,
        })
    }

    #[cfg(test)]
    pub(super) fn set_test_post_prepare_hooks(
        &mut self,
        write_hook: Option<Arc<dyn Fn() + Send + Sync>>,
        read_hook: Option<Arc<dyn Fn() + Send + Sync>>,
    ) {
        self.post_prepare_write_hook = write_hook;
        self.post_prepare_read_hook = read_hook;
    }

    #[cfg(test)]
    pub(super) fn set_test_force_wait_failed(&mut self, force: bool) {
        self.test_force_wait_failed = force;
    }

    pub(super) fn pipe(&self) -> Option<&PipeHandle> {
        self.pipe.as_ref()
    }

    pub(super) fn read_dma_len(&self) -> usize {
        self.read_dma.as_ref().map_or(0, RawReadBuffer::len)
    }

    #[cfg(test)]
    pub(super) fn set_test_force_uncertain_settlement(&mut self, force: bool) {
        self.test_force_uncertain_settlement = force;
    }

    /// Resets the manual-reset I/O event and prepares `OVERLAPPED` before a new submission.
    fn prepare_submission(&mut self) -> Result<(HANDLE, *mut OVERLAPPED), u32> {
        if !matches!(
            self.op_state,
            NativeOpState::NotSubmitted | NativeOpState::TerminallyCompleted
        ) {
            return Err(ERROR_IO_INCOMPLETE);
        }
        let io_event = self.io_event.as_ref().expect("live io_event");
        io_event.reset()?;
        let io_raw = io_event.as_handle();
        let pipe_raw = self.pipe.as_ref().expect("live pipe").as_handle();
        let ov_ptr = self.overlapped_ptr.expect("live overlapped").as_ptr();
        // SAFETY: `op_state` is `NotSubmitted` or `TerminallyCompleted`, so no
        // kernel IRP holds `ov_ptr`, and zero Rust references exist to `ov_ptr`.
        unsafe {
            let mut ov: OVERLAPPED = mem::zeroed();
            ov.hEvent = io_raw;
            ptr::write(ov_ptr, ov);
        }
        self.op_state = NativeOpState::NotSubmitted;
        Ok((pipe_raw, ov_ptr))
    }

    /// Submits one complete encoded request `Vec<u8>` without copying or reallocating,
    /// checking cancellation & deadline immediately after native preparation (`ResetEvent`
    /// + `OVERLAPPED`) prior to arming `PotentiallySubmitted` and invoking `WriteFile`.
    pub(super) fn start_write(
        &mut self,
        request: Vec<u8>,
        canceled_flag: &AtomicBool,
        deadline: Instant,
    ) -> WriteStep {
        let len = request.len();
        let Ok(dword_len) = u32::try_from(len) else {
            return WriteStep::RequestLengthInvalid;
        };
        let Ok(raw_write) = RawWriteBuffer::from_vec(request) else {
            return WriteStep::RequestLengthInvalid;
        };
        #[cfg(test)]
        let prepared = match self.test_write_prepare_error {
            Some(code) => Err(code),
            None => self.prepare_submission(),
        };
        #[cfg(not(test))]
        let prepared = self.prepare_submission();
        let (pipe_raw, ov_ptr) = match prepared {
            Ok(pair) => pair,
            Err(gle) => {
                // SAFETY: This new allocation has never been submitted, even
                // if preparation rejected the state of an earlier operation.
                unsafe { raw_write.reclaim_and_drop() };
                return WriteStep::PreparationFailed(gle);
            }
        };

        #[cfg(test)]
        if let Some(hook) = &self.post_prepare_write_hook {
            hook();
        }

        // Recheck cancellation and deadline AFTER `prepare_submission` right before
        // arming `PotentiallySubmitted` and entering `WriteFile`.
        if canceled_flag.load(Ordering::Acquire) || self.ctrl_event.is_signaled().unwrap_or(false) {
            // SAFETY: Still in `NotSubmitted`; `WriteFile` was never entered.
            unsafe { raw_write.reclaim_and_drop() };
            return WriteStep::CancelledBeforeSubmit;
        }
        if Instant::now() >= deadline {
            // SAFETY: Still in `NotSubmitted`; `WriteFile` was never entered.
            unsafe { raw_write.reclaim_and_drop() };
            return WriteStep::DeadlineBeforeSubmit;
        }

        let buf_ptr = raw_write.ptr.as_ptr() as *const u8;
        self.active_write = Some(raw_write);
        #[cfg(test)]
        if let Some(counter) = &self.write_call_counter {
            counter.fetch_add(1, Ordering::Relaxed);
        }

        // CRITICAL INVARIANT: Arm `PotentiallySubmitted` directly prior to
        // `WriteFile` with zero panic-capable calls between arming and FFI.
        self.op_state = NativeOpState::PotentiallySubmitted;
        // SAFETY: `pipe_raw` is an open overlapped pipe handle; `buf_ptr` stays
        // allocated and unmodified inside `self.active_write` (`ManuallyDrop`)
        // until terminal completion; `ov_ptr` stays pinned and valid via
        // `NativeIoSession` drop guard; `lpNumberOfBytesWritten` is null.
        let ok = unsafe { WriteFile(pipe_raw, buf_ptr, dword_len, ptr::null_mut(), ov_ptr) };

        if ok != 0 {
            match self.query_overlapped_internal(false, len) {
                OverlappedCompletion::Complete(n) => {
                    self.release_active_write_after_settlement();
                    WriteStep::Complete(n)
                }
                OverlappedCompletion::StillPending => WriteStep::Pending,
                OverlappedCompletion::BrokenOrDisconnected(c) => {
                    self.release_active_write_after_settlement();
                    WriteStep::BrokenOrDisconnected(c)
                }
                OverlappedCompletion::InvalidByteCount => {
                    self.release_active_write_after_settlement();
                    WriteStep::InvalidByteCount
                }
                OverlappedCompletion::Aborted => {
                    self.release_active_write_after_settlement();
                    WriteStep::Aborted
                }
                OverlappedCompletion::Uncertain(gle) => WriteStep::Uncertain(gle),
                OverlappedCompletion::MoreData(_) => {
                    self.op_state = NativeOpState::CompletionUncertain;
                    self.settled_cleanly = false;
                    WriteStep::Uncertain(0)
                }
            }
        } else {
            // SAFETY: `GetLastError` immediately follows failed `WriteFile`.
            let gle = unsafe { GetLastError() };
            if gle == ERROR_IO_PENDING {
                self.op_state = NativeOpState::Pending;
                WriteStep::Pending
            } else if is_pipe_termination_error(gle) {
                self.op_state = NativeOpState::TerminallyCompleted;
                self.release_active_write_after_settlement();
                WriteStep::BrokenOrDisconnected(gle)
            } else {
                self.op_state = NativeOpState::TerminallyCompleted;
                self.release_active_write_after_settlement();
                WriteStep::Failed(gle)
            }
        }
    }

    pub(super) fn release_active_write_after_settlement(&mut self) {
        if matches!(
            self.op_state,
            NativeOpState::NotSubmitted | NativeOpState::TerminallyCompleted
        ) && let Some(write_buf) = self.active_write.take()
        {
            // SAFETY: `op_state` proves kernel I/O on `write_buf` is settled.
            unsafe { write_buf.reclaim_and_drop() };
        }
    }

    /// Starts one overlapped `ReadFile` into the fixed-address DMA buffer, checking
    /// cancellation & deadline again immediately after `prepare_submission` right before
    /// arming `PotentiallySubmitted`.
    pub(super) fn start_read(&mut self, canceled_flag: &AtomicBool, deadline: Instant) -> ReadStep {
        let (buf_ptr, dma_len) = {
            let dma = self.read_dma.as_ref().expect("live read_dma");
            (dma.data_ptr(), dma.len())
        };
        let Ok(dword_len) = u32::try_from(dma_len) else {
            return ReadStep::InvalidByteCount;
        };
        let (pipe_raw, ov_ptr) = match self.prepare_submission() {
            Ok(pair) => pair,
            Err(gle) => return ReadStep::Failed(gle),
        };

        #[cfg(test)]
        if let Some(hook) = &self.post_prepare_read_hook {
            hook();
        }

        if canceled_flag.load(Ordering::Acquire) || self.ctrl_event.is_signaled().unwrap_or(false) {
            return ReadStep::CancelledBeforeSubmit;
        }
        if Instant::now() >= deadline {
            return ReadStep::DeadlineBeforeSubmit;
        }

        // CRITICAL INVARIANT: Arm `PotentiallySubmitted` right before `ReadFile`
        // with `lpNumberOfBytesRead = NULL` per Microsoft overlapped I/O rules.
        self.op_state = NativeOpState::PotentiallySubmitted;
        // SAFETY: `pipe_raw` is live; `buf_ptr` points to pinned heap allocation
        // `[0..dword_len]` unaliased by Rust references while pending; `ov_ptr`
        // points to initialized `OVERLAPPED`; `lpNumberOfBytesRead` is null.
        let ok = unsafe { ReadFile(pipe_raw, buf_ptr, dword_len, ptr::null_mut(), ov_ptr) };

        if ok != 0 {
            match self.query_overlapped_internal(false, dma_len) {
                OverlappedCompletion::Complete(n) => ReadStep::Complete(n),
                OverlappedCompletion::MoreData(n) => ReadStep::MoreData(n),
                OverlappedCompletion::StillPending => ReadStep::Pending,
                OverlappedCompletion::BrokenOrDisconnected(c) => ReadStep::BrokenOrDisconnected(c),
                OverlappedCompletion::InvalidByteCount => ReadStep::InvalidByteCount,
                OverlappedCompletion::Aborted => ReadStep::Aborted,
                OverlappedCompletion::Uncertain(c) => ReadStep::Uncertain(c),
            }
        } else {
            // SAFETY: `GetLastError` immediately follows failed `ReadFile`.
            let gle = unsafe { GetLastError() };
            if gle == ERROR_IO_PENDING {
                self.op_state = NativeOpState::Pending;
                ReadStep::Pending
            } else if gle == ERROR_MORE_DATA {
                // Synchronous partial chunk: use `GetOverlappedResult(..., FALSE)`
                // to obtain the valid byte count safely.
                match self.query_overlapped_internal(false, dma_len) {
                    OverlappedCompletion::MoreData(n) => ReadStep::MoreData(n),
                    OverlappedCompletion::Complete(n) => ReadStep::Complete(n),
                    OverlappedCompletion::StillPending => ReadStep::Pending,
                    OverlappedCompletion::BrokenOrDisconnected(c) => {
                        ReadStep::BrokenOrDisconnected(c)
                    }
                    OverlappedCompletion::InvalidByteCount => ReadStep::InvalidByteCount,
                    OverlappedCompletion::Aborted => ReadStep::Aborted,
                    OverlappedCompletion::Uncertain(c) => ReadStep::Uncertain(c),
                }
            } else if is_pipe_termination_error(gle) {
                self.op_state = NativeOpState::TerminallyCompleted;
                ReadStep::BrokenOrDisconnected(gle)
            } else {
                self.op_state = NativeOpState::TerminallyCompleted;
                ReadStep::Failed(gle)
            }
        }
    }

    /// Waits for either `io_event`, `ctrl_event`, or bounded finite timeout.
    pub(super) fn wait_io_or_cancel(&self, timeout_ms: u32) -> DualWaitOutcome {
        #[cfg(test)]
        if self.test_force_wait_failed {
            return DualWaitOutcome::Failed(6);
        }
        let io_event = self.io_event.as_ref().expect("live io_event");
        wait_io_or_cancel_raw(io_event, &self.ctrl_event, timeout_ms)
    }

    pub(super) fn query_nonblocking_completion(&mut self, max_len: usize) -> OverlappedCompletion {
        self.query_overlapped_internal(false, max_len)
    }

    /// Requests cancellation via `CancelIoEx` and unconditionally executes a
    /// blocking `GetOverlappedResult(..., TRUE)` terminal settlement drain.
    ///
    /// Note: Neither `CancelIoEx == TRUE` nor `ERROR_NOT_FOUND` establishes
    /// settlement on its own; only terminal `GetOverlappedResult` classification
    /// transitions `op_state` back to `TerminallyCompleted`.
    pub(super) fn cancel_and_drain(&mut self, max_len: usize) -> OverlappedCompletion {
        if matches!(
            self.op_state,
            NativeOpState::NotSubmitted | NativeOpState::TerminallyCompleted
        ) {
            return OverlappedCompletion::Aborted;
        }
        if self.op_state == NativeOpState::CompletionUncertain {
            self.settled_cleanly = false;
            return OverlappedCompletion::Uncertain(0);
        }
        #[cfg(test)]
        if self.test_force_uncertain_settlement {
            self.op_state = NativeOpState::CompletionUncertain;
            self.settled_cleanly = false;
            return OverlappedCompletion::Uncertain(6);
        }

        let pipe_raw = self.pipe.as_ref().expect("live pipe").as_handle();
        let ov_ptr = self.overlapped_ptr.expect("live overlapped").as_ptr();
        // SAFETY: `pipe_raw` and `ov_ptr` belong exclusively to `&mut self` and
        // remain live across both `CancelIoEx` and blocking `GetOverlappedResult`.
        let (next_state, completion) =
            unsafe { cancel_and_drain_overlapped_raw(pipe_raw, ov_ptr, self.op_state, max_len) };
        self.op_state = next_state;
        if next_state == NativeOpState::CompletionUncertain {
            self.settled_cleanly = false;
        }
        completion
    }

    fn query_overlapped_internal(&mut self, wait: bool, max_len: usize) -> OverlappedCompletion {
        #[cfg(test)]
        if wait && self.test_force_uncertain_settlement {
            self.op_state = NativeOpState::CompletionUncertain;
            self.settled_cleanly = false;
            return OverlappedCompletion::Uncertain(6);
        }

        let pipe_raw = self.pipe.as_ref().expect("live pipe").as_handle();
        let ov_ptr = self.overlapped_ptr.expect("live overlapped").as_ptr();
        // SAFETY: `pipe_raw` and `ov_ptr` remain live and unaliased inside `&mut self`
        // until `query_overlapped_raw` settles or transitions to `CompletionUncertain`.
        let (next_state, completion) =
            unsafe { query_overlapped_raw(pipe_raw, ov_ptr, wait, max_len) };
        self.op_state = next_state;
        if next_state == NativeOpState::CompletionUncertain {
            self.settled_cleanly = false;
        }
        completion
    }

    /// Reads copied bytes strictly AFTER `op_state` settled as `TerminallyCompleted`.
    pub(super) fn read_settled_chunk<F, R>(&self, len: usize, f: F) -> R
    where
        F: FnOnce(&[u8]) -> R,
    {
        assert!(matches!(self.op_state, NativeOpState::TerminallyCompleted));
        let dma = self.read_dma.as_ref().expect("live read_dma");
        assert!(len <= dma.len());
        // SAFETY: `op_state == TerminallyCompleted` proves Windows finished touching
        // `dma.ptr`, `len <= dma.len()`, and `&[u8]` is scoped solely inside `f`.
        let slice = unsafe { core::slice::from_raw_parts(dma.data_ptr(), len) };
        f(slice)
    }

    /// Drains any pending operation safely and destroys resources if and only if
    /// terminal settlement is verified. Returns `true` when cleanly settled, or
    /// `false` if completion remained uncertain and resources were intentionally
    /// retained (bounded fail-closed leak).
    pub(super) fn settle_and_dispose(mut self) -> bool {
        self.settle_in_place();
        self.settled_cleanly
    }

    fn settle_in_place(&mut self) {
        if matches!(
            self.op_state,
            NativeOpState::PotentiallySubmitted | NativeOpState::Pending
        ) {
            let max_len = self
                .active_write
                .as_ref()
                .map_or_else(|| self.read_dma_len(), |w| w.len);
            let outcome = self.cancel_and_drain(max_len);
            if matches!(outcome, OverlappedCompletion::Uncertain(_)) {
                self.settled_cleanly = false;
            }
        } else if self.op_state == NativeOpState::CompletionUncertain {
            self.settled_cleanly = false;
        }

        if self.settled_cleanly
            && matches!(
                self.op_state,
                NativeOpState::NotSubmitted | NativeOpState::TerminallyCompleted
            )
        {
            if let Some(write_buf) = self.active_write.take() {
                // SAFETY: Verified terminal settlement via `op_state`.
                unsafe { write_buf.reclaim_and_drop() };
            }
            if let Some(read_buf) = self.read_dma.take() {
                // SAFETY: Verified terminal settlement via `op_state`.
                unsafe { read_buf.reclaim_and_drop() };
            }
            if let Some(ov_ptr) = self.overlapped_ptr.take() {
                // SAFETY: Verified terminal settlement via `op_state`.
                unsafe { drop(Box::from_raw(ov_ptr.as_ptr())) };
            }
            drop(self.io_event.take());
            drop(self.pipe.take());
        } else {
            // Bounded emergency fail-closed retention: do NOT close `pipe`/`io_event`
            // and do NOT free `OVERLAPPED` or DMA allocations while kernel ownership
            // remains uncertain. Reclaim only nothing and prevent destructor drop.
            self.settled_cleanly = false;
            if let Some(pipe) = self.pipe.take() {
                let _leaked_pipe_raw = pipe.into_raw_forget();
            }
            if let Some(io_ev) = self.io_event.take() {
                let _leaked_event_raw = io_ev.leak_handle();
            }
            let _ = self.overlapped_ptr.take();
            let _ = self.read_dma.take();
            let _ = self.active_write.take();
        }
    }
}

impl Drop for NativeIoSession {
    fn drop(&mut self) {
        self.settle_in_place();
    }
}

pub(super) fn is_pipe_termination_error(gle: u32) -> bool {
    matches!(
        gle,
        ERROR_BROKEN_PIPE | ERROR_PIPE_NOT_CONNECTED | ERROR_NO_DATA | ERROR_BAD_PIPE
    )
}

pub(super) fn is_file_not_found_error(gle: u32) -> bool {
    gle == ERROR_FILE_NOT_FOUND
}

pub(super) fn is_broken_pipe_error(gle: u32) -> bool {
    gle == ERROR_BROKEN_PIPE
}

#[cfg(test)]
mod tests {
    use super::{
        PipeHandle, RawReadBuffer, RawWriteBuffer, WidePipeName, WidePipeNameError,
        validate_finite_timeout_ms, validate_nul_terminated_utf16, wait_named_pipe,
    };
    use crate::transport::policy::SecurityQosMode;

    #[test]
    fn wide_pipe_name_and_ffi_preconditions_reject_invalid_inputs_without_win32_calls() {
        assert_eq!(WidePipeName::from_str(""), Err(WidePipeNameError::Empty));
        assert_eq!(
            WidePipeName::from_str("bad\0pipe"),
            Err(WidePipeNameError::EmbeddedNul)
        );
        assert_eq!(
            WidePipeName::from_utf16_with_nul(Vec::new()),
            Err(WidePipeNameError::Empty)
        );
        assert_eq!(
            WidePipeName::from_utf16_with_nul(vec![0]),
            Err(WidePipeNameError::Empty)
        );
        assert_eq!(
            WidePipeName::from_utf16_with_nul(vec![b'a' as u16, b'b' as u16]),
            Err(WidePipeNameError::MissingNulTerminator)
        );
        assert_eq!(
            WidePipeName::from_utf16_with_nul(vec![b'a' as u16, 0, b'b' as u16, 0]),
            Err(WidePipeNameError::EmbeddedNul)
        );
        assert_eq!(
            validate_nul_terminated_utf16(&[]),
            Err(WidePipeNameError::Empty)
        );
        assert_eq!(
            validate_nul_terminated_utf16(&[0]),
            Err(WidePipeNameError::Empty)
        );
        assert_eq!(
            validate_nul_terminated_utf16(&[b'x' as u16]),
            Err(WidePipeNameError::MissingNulTerminator)
        );
        assert_eq!(
            validate_nul_terminated_utf16(&[b'x' as u16, 0, b'y' as u16, 0]),
            Err(WidePipeNameError::EmbeddedNul)
        );

        let malformed = WidePipeName {
            units: vec![b'x' as u16],
        };
        assert_eq!(wait_named_pipe(&malformed, 10), Err(87));
        assert!(matches!(
            PipeHandle::open(&malformed, SecurityQosMode::Identification),
            Err(super::OpenPipeError::Other(87))
        ));

        let valid = WidePipeName::from_str(r"\\.\pipe\sp_remote_control").unwrap();
        assert!(valid.as_validated_c_ptr().is_ok());
        assert_eq!(wait_named_pipe(&valid, 0), Err(87));
        assert_eq!(wait_named_pipe(&valid, u32::MAX), Err(87));
        assert_eq!(validate_finite_timeout_ms(0), Err(87));
        assert_eq!(validate_finite_timeout_ms(u32::MAX), Err(87));
        assert_eq!(validate_finite_timeout_ms(1), Ok(1));

        assert!(RawReadBuffer::try_new(0).is_err());
        assert!(RawReadBuffer::try_new(65_537).is_err());
        let rb = RawReadBuffer::try_new(64).unwrap();
        assert_eq!(rb.len(), 64);
        // SAFETY: `rb` was never handed to Win32 I/O.
        unsafe { rb.reclaim_and_drop() };

        assert!(RawWriteBuffer::from_vec(Vec::new()).is_err());
        let wb = RawWriteBuffer::from_vec(vec![b'I', b's', b'A']).unwrap();
        assert_eq!(wb.len, 3);
        // SAFETY: `wb` was never handed to Win32 I/O.
        unsafe { wb.reclaim_and_drop() };
    }

    #[test]
    fn classify_overlapped_result_distinguishes_pending_terminal_and_uncertain_states() {
        use super::{NativeOpState, OverlappedCompletion, classify_overlapped_result};
        use windows_sys::Win32::Foundation::{
            ERROR_ACCESS_DENIED, ERROR_BROKEN_PIPE, ERROR_IO_INCOMPLETE, ERROR_MORE_DATA,
            ERROR_OPERATION_ABORTED,
        };

        assert_eq!(
            classify_overlapped_result(true, 0, 5, false, 64),
            (
                NativeOpState::TerminallyCompleted,
                OverlappedCompletion::Complete(5)
            )
        );
        assert_eq!(
            classify_overlapped_result(true, 0, 65, true, 64),
            (
                NativeOpState::TerminallyCompleted,
                OverlappedCompletion::InvalidByteCount
            )
        );
        assert_eq!(
            classify_overlapped_result(false, ERROR_IO_INCOMPLETE, 0, false, 64),
            (NativeOpState::Pending, OverlappedCompletion::StillPending)
        );
        assert_eq!(
            classify_overlapped_result(false, ERROR_IO_INCOMPLETE, 0, true, 64),
            (
                NativeOpState::CompletionUncertain,
                OverlappedCompletion::Uncertain(ERROR_IO_INCOMPLETE)
            )
        );
        assert_eq!(
            classify_overlapped_result(false, ERROR_MORE_DATA, 16, false, 64),
            (
                NativeOpState::TerminallyCompleted,
                OverlappedCompletion::MoreData(16)
            )
        );
        assert_eq!(
            classify_overlapped_result(false, ERROR_MORE_DATA, 65, true, 64),
            (
                NativeOpState::TerminallyCompleted,
                OverlappedCompletion::InvalidByteCount
            )
        );
        assert_eq!(
            classify_overlapped_result(false, ERROR_OPERATION_ABORTED, 0, true, 64),
            (
                NativeOpState::TerminallyCompleted,
                OverlappedCompletion::Aborted
            )
        );
        assert_eq!(
            classify_overlapped_result(false, ERROR_BROKEN_PIPE, 0, true, 64),
            (
                NativeOpState::TerminallyCompleted,
                OverlappedCompletion::BrokenOrDisconnected(ERROR_BROKEN_PIPE)
            )
        );
        // Arbitrary Win32 failure on completion query MUST fail closed into CompletionUncertain:
        assert_eq!(
            classify_overlapped_result(false, ERROR_ACCESS_DENIED, 0, true, 64),
            (
                NativeOpState::CompletionUncertain,
                OverlappedCompletion::Uncertain(ERROR_ACCESS_DENIED)
            )
        );
    }
}
