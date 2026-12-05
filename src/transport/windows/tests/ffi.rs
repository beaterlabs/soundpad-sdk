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
use std::os::windows::ffi::OsStrExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};

use windows_sys::Win32::Foundation::{
    ERROR_ACCESS_DENIED, ERROR_BROKEN_PIPE, ERROR_IO_PENDING, ERROR_MORE_DATA, ERROR_NO_DATA,
    ERROR_PIPE_CONNECTED, ERROR_PIPE_LISTENING, ERROR_PIPE_NOT_CONNECTED, HANDLE,
    INVALID_HANDLE_VALUE, LocalFree, WAIT_OBJECT_0, WAIT_TIMEOUT,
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
use windows_sys::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};
use windows_sys::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, ImpersonateNamedPipeClient,
    PIPE_READMODE_BYTE, PIPE_READMODE_MESSAGE, PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE,
    PIPE_TYPE_MESSAGE, PIPE_WAIT,
};
use windows_sys::Win32::System::Threading::{
    GetCurrentProcess, GetCurrentThread, GetProcessHandleCount, OpenThreadToken,
    WaitForMultipleObjects,
};

use crate::transport::windows::ffi::{
    ManualResetEvent, WidePipeName, validate_finite_timeout_ms, validate_nul_terminated_utf16,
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

/// Heap-pinned `OVERLAPPED` wrapper for test fake-server operations preserving
/// pointer stability (`Box::into_raw`) and draining active I/O on drop if an
/// unwind occurs prior to explicit settlement.
struct TestOverlappedGuard {
    pipe: HANDLE,
    ov_ptr: Option<NonNull<OVERLAPPED>>,
    in_flight: bool,
}

impl TestOverlappedGuard {
    fn new(pipe: HANDLE, io_event: &ManualResetEvent) -> Self {
        let ov_box = Box::new(OVERLAPPED {
            Internal: 0,
            InternalHigh: 0,
            // SAFETY: Zero union is valid.
            Anonymous: unsafe { mem::zeroed() },
            hEvent: io_event.as_handle(),
        });
        Self {
            pipe,
            ov_ptr: NonNull::new(Box::into_raw(ov_box)),
            in_flight: false,
        }
    }

    fn as_mut_ptr(&self) -> *mut OVERLAPPED {
        self.ov_ptr.expect("live OVERLAPPED").as_ptr()
    }

    fn mark_in_flight(&mut self) {
        self.in_flight = true;
    }

    fn cancel_and_drain(&mut self) {
        if self.in_flight
            && let Some(ov_ptr) = self.ov_ptr
        {
            // SAFETY: `self.pipe` and `ov_ptr` remain live until blocking
            // `GetOverlappedResult(..., 1)` completes kernel settlement.
            unsafe {
                let _ = CancelIoEx(self.pipe, ov_ptr.as_ptr());
                let mut dummy = 0u32;
                let _ = GetOverlappedResult(self.pipe, ov_ptr.as_ptr(), &mut dummy, 1);
            }
            self.in_flight = false;
        }
    }

    fn mark_settled(&mut self) {
        self.in_flight = false;
    }
}

impl Drop for TestOverlappedGuard {
    fn drop(&mut self) {
        self.cancel_and_drain();
        if let Some(ov_ptr) = self.ov_ptr.take() {
            // SAFETY: `self.in_flight` was cleared cleanly via `cancel_and_drain`
            // or `mark_settled` prior to reclaiming the `Box<OVERLAPPED>`.
            unsafe {
                drop(Box::from_raw(ov_ptr.as_ptr()));
            }
        }
    }
}

pub(super) struct TestPipeServer {
    handle: OwnedHandle,
    io_event: ManualResetEvent,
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
        Ok(Self { handle, io_event })
    }

    pub(super) fn accept_overlapped(
        &self,
        cancel_ev: &ManualResetEvent,
        timeout_ms: u32,
    ) -> Result<bool, u32> {
        let bounded_ms = validate_finite_timeout_ms(timeout_ms)?;
        self.io_event.reset()?;
        let raw = self.as_handle();
        let mut ov = TestOverlappedGuard::new(raw, &self.io_event);
        let ov_ptr = ov.as_mut_ptr();
        ov.mark_in_flight();
        // SAFETY: `raw` is live and `ov_ptr` points to heap-pinned `OVERLAPPED`
        // settled unconditionally via `ov` before drop.
        let ok = unsafe { ConnectNamedPipe(raw, ov_ptr) };
        if ok != 0 {
            ov.mark_settled();
            return Ok(true);
        }
        // SAFETY: `GetLastError` immediately follows failed `ConnectNamedPipe`.
        let gle = unsafe { windows_sys::Win32::Foundation::GetLastError() };
        if gle == ERROR_PIPE_CONNECTED {
            ov.mark_settled();
            return Ok(true);
        }
        if gle != ERROR_IO_PENDING {
            ov.mark_settled();
            return Err(gle);
        }

        let handles = [self.io_event.as_handle(), cancel_ev.as_handle()];
        // SAFETY: Both event handles belong to `&self` / `&cancel_ev` and `bounded_ms < INFINITE`.
        let w = unsafe { WaitForMultipleObjects(2, handles.as_ptr(), 0, bounded_ms) };
        if w == WAIT_OBJECT_0 {
            let mut transferred = 0u32;
            // SAFETY: Event signaled; drain overlapped status.
            let gr = unsafe { GetOverlappedResult(raw, ov_ptr, &mut transferred, 1) };
            ov.mark_settled();
            if gr != 0 {
                return Ok(true);
            }
            // SAFETY: Immediate error after failed `GetOverlappedResult`.
            let err = unsafe { windows_sys::Win32::Foundation::GetLastError() };
            return if err == ERROR_PIPE_CONNECTED {
                Ok(true)
            } else {
                Err(err)
            };
        }

        let wait_err = if w == WAIT_OBJECT_0 + 1 || w == WAIT_TIMEOUT {
            0
        } else {
            // SAFETY: Immediately capture `GetLastError` after `WaitForMultipleObjects` fails (`WAIT_FAILED`).
            unsafe { windows_sys::Win32::Foundation::GetLastError() }
        };

        ov.cancel_and_drain();
        if w == WAIT_OBJECT_0 + 1 || w == WAIT_TIMEOUT {
            Ok(false)
        } else {
            Err(wait_err)
        }
    }

    pub(super) fn read_single_message(
        &self,
        cancel_ev: &ManualResetEvent,
        max_bytes: usize,
        timeout_ms: u32,
    ) -> Result<Option<Vec<u8>>, u32> {
        let bounded_ms = validate_finite_timeout_ms(timeout_ms)?;
        let mut msg = Vec::new();
        let mut buf = vec![0u8; max_bytes.clamp(64, 65_536)].into_boxed_slice();
        loop {
            self.io_event.reset()?;
            let raw = self.as_handle();
            let mut ov = TestOverlappedGuard::new(raw, &self.io_event);
            let ov_ptr = ov.as_mut_ptr();
            let buf_len = u32::try_from(buf.len()).unwrap_or(4096);
            ov.mark_in_flight();
            // SAFETY: `raw`, `buf`, and heap-pinned `ov_ptr` stay alive until settled below.
            let ok = unsafe { ReadFile(raw, buf.as_mut_ptr(), buf_len, ptr::null_mut(), ov_ptr) };

            let gle = if ok != 0 {
                0
            } else {
                // SAFETY: Immediate error after `ReadFile`.
                unsafe { windows_sys::Win32::Foundation::GetLastError() }
            };

            if ok == 0 && gle == ERROR_IO_PENDING {
                let handles = [self.io_event.as_handle(), cancel_ev.as_handle()];
                // SAFETY: Handles valid and `bounded_ms < INFINITE`.
                let w = unsafe { WaitForMultipleObjects(2, handles.as_ptr(), 0, bounded_ms) };
                if w != WAIT_OBJECT_0 {
                    ov.cancel_and_drain();
                    return if w == WAIT_OBJECT_0 + 1 {
                        Ok(None)
                    } else {
                        Err(ERROR_PIPE_LISTENING)
                    };
                }
            } else if ok == 0 && gle != ERROR_MORE_DATA {
                ov.mark_settled();
                return if gle == ERROR_BROKEN_PIPE
                    || gle == ERROR_NO_DATA
                    || gle == ERROR_PIPE_NOT_CONNECTED
                {
                    Ok(None)
                } else {
                    Err(gle)
                };
            }

            let mut transferred = 0u32;
            // SAFETY: Completion signaled or immediate return; query transferred bytes.
            let gr = unsafe { GetOverlappedResult(raw, ov_ptr, &mut transferred, 1) };
            let rerr = if gr != 0 {
                0
            } else {
                // SAFETY: Immediate error after failed `GetOverlappedResult`.
                unsafe { windows_sys::Win32::Foundation::GetLastError() }
            };
            ov.mark_settled();

            let Ok(n) = usize::try_from(transferred) else {
                return Err(87);
            };
            if n > buf.len() {
                return Err(87);
            }
            msg.extend_from_slice(&buf[..n]);

            if gr != 0 {
                return Ok(Some(msg));
            }
            if rerr == ERROR_MORE_DATA {
                continue;
            }
            return if rerr == ERROR_BROKEN_PIPE
                || rerr == ERROR_NO_DATA
                || rerr == ERROR_PIPE_NOT_CONNECTED
            {
                Ok(None)
            } else {
                Err(rerr)
            };
        }
    }

    pub(super) fn write_single_message(
        &self,
        cancel_ev: &ManualResetEvent,
        data: &[u8],
        timeout_ms: u32,
    ) -> Result<(), u32> {
        let bounded_ms = validate_finite_timeout_ms(timeout_ms)?;
        self.io_event.reset()?;
        let pinned = data.to_vec().into_boxed_slice();
        let raw = self.as_handle();
        let mut ov = TestOverlappedGuard::new(raw, &self.io_event);
        let ov_ptr = ov.as_mut_ptr();
        let len = u32::try_from(pinned.len()).map_err(|_| 87_u32)?;
        ov.mark_in_flight();
        // SAFETY: `pinned` and heap-pinned `ov_ptr` stay alive until `GetOverlappedResult` completes.
        let ok = unsafe { WriteFile(raw, pinned.as_ptr(), len, ptr::null_mut(), ov_ptr) };
        if ok == 0 {
            // SAFETY: Immediate error after failed `WriteFile`.
            let gle = unsafe { windows_sys::Win32::Foundation::GetLastError() };
            if gle != ERROR_IO_PENDING {
                ov.mark_settled();
                return Err(gle);
            }
            let handles = [self.io_event.as_handle(), cancel_ev.as_handle()];
            // SAFETY: Valid handles and `bounded_ms < INFINITE`.
            let w = unsafe { WaitForMultipleObjects(2, handles.as_ptr(), 0, bounded_ms) };
            if w != WAIT_OBJECT_0 {
                ov.cancel_and_drain();
                return Err(if w == WAIT_OBJECT_0 + 1 { 995 } else { 1460 });
            }
        }
        let mut transferred = 0u32;
        // SAFETY: Completion signaled; establish write result cleanly.
        let gr = unsafe { GetOverlappedResult(raw, ov_ptr, &mut transferred, 1) };
        ov.mark_settled();
        if gr == 0 {
            // SAFETY: Immediate error after failed `GetOverlappedResult`.
            return Err(unsafe { windows_sys::Win32::Foundation::GetLastError() });
        }
        Ok(())
    }

    pub(super) fn flush(&self) {
        // SAFETY: Handle live for `&self`.
        unsafe {
            let _ = FlushFileBuffers(self.as_handle());
        }
    }

    pub(super) fn disconnect(&self) {
        // SAFETY: Handle live for `&self`.
        unsafe {
            let _ = DisconnectNamedPipe(self.as_handle());
        }
    }

    /// Probes client security QoS inside a disposable child test process.
    /// Guarantees `RevertToSelf()` executes via RAII guard and aborts the
    /// isolated process if `RevertToSelf` fails (fail-closed, zero elevated context leak).
    pub(super) fn inspect_impersonation_level(&self) -> Result<ObservedImpersonation, u32> {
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
        let imp_ok = unsafe { ImpersonateNamedPipeClient(self.as_handle()) };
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

    fn as_handle(&self) -> HANDLE {
        self.handle.as_raw_handle() as HANDLE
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
        return Err(unsafe { windows_sys::Win32::Foundation::GetLastError() });
    }
    Ok(count)
}
