//! Standalone Windows x64 lab instrument. Never link into the published SDK.
#![deny(unsafe_op_in_unsafe_fn)]

#[cfg(not(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc")))]
compile_error!("The heap study targets x86_64-pc-windows-msvc only");

use std::ffi::c_void;
use std::io;

// Windows SDK um/heapapi.h, HEAP_SUMMARY. DWORD followed by four SIZE_T fields.
#[repr(C)]
#[derive(Default)]
struct Summary {
    cb: u32,
    allocated: usize,
    committed: usize,
    reserved: usize,
    max_reserve: usize,
}

const _: () = assert!(size_of::<Summary>() == 40 && align_of::<Summary>() == 8);

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetProcessHeap() -> *mut c_void;
    fn HeapSummary(heap: *mut c_void, flags: u32, summary: *mut Summary) -> i32;
}

/// Read the calling process's default heap. Returns allocated, committed and reserved bytes.
/// A failed query yields the OS error. No handles or addresses leave this function.
pub fn snapshot() -> io::Result<[usize; 3]> {
    let mut summary = Summary {
        cb: size_of::<Summary>() as u32,
        ..Summary::default()
    };
    // SAFETY: No arguments. Windows owns this process-lifetime handle.
    // It must never be closed or destroyed by the observer.
    let heap = unsafe { GetProcessHeap() };
    if heap.is_null() {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: This is the current process's valid default heap. Zero flags keep
    // normal serialization. The initialized, aligned output is exclusively
    // borrowed for the synchronous call. Windows does not retain its address.
    if unsafe { HeapSummary(heap, 0, &mut summary) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok([summary.allocated, summary.committed, summary.reserved])
}
