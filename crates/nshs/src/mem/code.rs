//! Machine code written at run time. A processor may fetch instructions past
//! what was just stored: from its instruction cache, and those it fetched
//! already. x86 keeps both right by itself; elsewhere it is to be told.

/// Makes the code written to `[at, at + len)` what every thread of the
/// process runs there: after it is written and before it first runs.
///
/// # Safety
///
/// The bytes must be mapped and readable, and no thread may be running code
/// there.
pub unsafe fn code_written(at: *const u8, len: usize) {
    if len > 0 {
        // SAFETY: guaranteed by the caller.
        unsafe { sys::code_written(at, len) }
    }
}

/// Whether the system lets this process run code it wrote: tried with one
/// page, written and then made executable as Cranelift's JIT does it.
#[cfg(all(unix, not(any(target_os = "ios", target_arch = "wasm32", miri))))]
pub fn can_run_code() -> bool {
    use super::sys::*;

    let (prot, flags) = (PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANON);
    // SAFETY: a new mapping of a page, given back.
    unsafe {
        let p = mmap(std::ptr::null_mut(), page(), prot, flags, -1, 0);
        if p.addr() == usize::MAX {
            return false;
        }
        let can = mprotect(p, page(), PROT_READ | PROT_EXEC) == 0;
        munmap(p, page());
        can
    }
}

#[cfg(all(windows, not(miri)))]
pub fn can_run_code() -> bool {
    const MEM_COMMIT: u32 = 0x1000;
    const MEM_RESERVE: u32 = 0x2000;
    const MEM_RELEASE: u32 = 0x8000;
    const PAGE_READWRITE: u32 = 0x04;
    const PAGE_EXECUTE_READ: u32 = 0x20;
    extern "system" {
        fn VirtualAlloc(addr: *mut u8, size: usize, alloc_type: u32, protect: u32) -> *mut u8;
        fn VirtualProtect(addr: *mut u8, size: usize, new_protect: u32, old: *mut u32) -> i32;
        fn VirtualFree(addr: *mut u8, size: usize, free_type: u32) -> i32;
    }
    // SAFETY: a new page, given back.
    unsafe {
        let kind = MEM_COMMIT | MEM_RESERVE;
        let p = VirtualAlloc(std::ptr::null_mut(), 4096, kind, PAGE_READWRITE);
        if p.is_null() {
            return false;
        }
        let mut old = 0;
        let can = VirtualProtect(p, 4096, PAGE_EXECUTE_READ, &mut old) != 0;
        VirtualFree(p, 0, MEM_RELEASE);
        can
    }
}

#[cfg(not(any(
    all(unix, not(any(target_os = "ios", target_arch = "wasm32", miri))),
    all(windows, not(miri))
)))]
pub fn can_run_code() -> bool {
    false
}

#[cfg(all(target_arch = "aarch64", target_vendor = "apple", not(miri)))]
mod sys {
    extern "C" {
        fn sys_icache_invalidate(at: *const u8, len: usize);
    }

    pub unsafe fn code_written(at: *const u8, len: usize) {
        // SAFETY: guaranteed by the caller.
        unsafe { sys_icache_invalidate(at, len) }
    }
}

#[cfg(all(windows, not(miri)))]
mod sys {
    extern "system" {
        fn GetCurrentProcess() -> *mut u8;
        fn FlushInstructionCache(process: *mut u8, at: *const u8, len: usize) -> i32;
        #[cfg(target_arch = "aarch64")]
        fn FlushProcessWriteBuffers();
    }

    pub unsafe fn code_written(at: *const u8, len: usize) {
        // SAFETY: guaranteed by the caller; it fails for an unknown process
        // only.
        unsafe {
            FlushInstructionCache(GetCurrentProcess(), at, len);
            // (Interrupts every processor that runs a thread of this
            // process, which then fetches its instructions again.)
            #[cfg(target_arch = "aarch64")]
            FlushProcessWriteBuffers();
        }
    }
}

/// As the Arm Architecture Reference Manual asks for code that is written and
/// then run: the data cache is cleaned to where both caches meet, then the
/// instruction cache is invalidated.
#[cfg(all(
    target_arch = "aarch64",
    not(any(target_vendor = "apple", windows, miri))
))]
mod sys {
    use std::arch::asm;

    pub unsafe fn code_written(at: *const u8, len: usize) {
        let ctr: u64;
        // SAFETY: reads the caches' properties.
        unsafe { asm!("mrs {}, ctr_el0", out(reg) ctr, options(nomem, nostack, preserves_flags)) };
        // The smallest lines (as the logarithm of their 4-byte words), and
        // whether this processor needs no such step.
        let (code_line, data_line) = (4 << (ctr & 15), 4 << (ctr >> 16 & 15));
        let (data_clean, code_coherent) = (ctr >> 28 & 1 == 1, ctr >> 29 & 1 == 1);
        let (start, end) = (at.addr(), at.addr() + len);
        let lines = |line: usize| (start & !(line - 1)..end).step_by(line);
        // SAFETY: lines with mapped bytes; this changes no memory.
        unsafe {
            if !data_clean {
                for at in lines(data_line) {
                    asm!("dc cvau, {}", in(reg) at, options(nostack, preserves_flags));
                }
            }
            asm!("dsb ish", options(nostack, preserves_flags));
            if !code_coherent {
                for at in lines(code_line) {
                    asm!("ic ivau, {}", in(reg) at, options(nostack, preserves_flags));
                }
                asm!("dsb ish", options(nostack, preserves_flags));
            }
            asm!("isb", options(nostack, preserves_flags));
        }
        #[cfg(any(target_os = "linux", target_os = "android"))]
        other_threads();
    }

    /// Lets the processors that run other threads of this process fetch
    /// their instructions again (`membarrier(2)`). Linux before 4.16 cannot:
    /// a thread does it there when it is next scheduled.
    #[cfg(any(target_os = "linux", target_os = "android"))]
    fn other_threads() {
        use std::ffi::{c_int, c_long, c_uint};
        const MEMBARRIER: c_long = 283;
        const SYNC_CORE: c_int = 1 << 5;
        const REGISTER_SYNC_CORE: c_int = 1 << 6;
        extern "C" {
            fn syscall(number: c_long, ...) -> c_long;
        }
        let call = |command: c_int| {
            // SAFETY: takes no memory.
            unsafe { syscall(MEMBARRIER, command, 0 as c_uint, 0 as c_int) == 0 }
        };
        // (It fails until the process has registered.)
        if !call(SYNC_CORE) && call(REGISTER_SYNC_CORE) {
            call(SYNC_CORE);
        }
    }
}

#[cfg(all(target_arch = "riscv64", target_os = "linux", not(miri)))]
mod sys {
    pub unsafe fn code_written(at: *const u8, len: usize) {
        use std::ffi::c_long;
        const RISCV_FLUSH_ICACHE: c_long = 259;
        extern "C" {
            fn syscall(number: c_long, ...) -> c_long;
        }
        // SAFETY: guaranteed by the caller; without flags it is for all
        // threads.
        unsafe { syscall(RISCV_FLUSH_ICACHE, at, at.wrapping_add(len), 0 as c_long) };
    }
}

#[cfg(any(
    miri,
    not(any(
        windows,
        target_arch = "aarch64",
        all(target_arch = "riscv64", target_os = "linux")
    ))
))]
mod sys {
    pub unsafe fn code_written(_: *const u8, _: usize) {}
}
