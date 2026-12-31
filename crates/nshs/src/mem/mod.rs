//! Memory from the operating system: large blocks mapped by themselves, so
//! that what is not used takes none, and what is given back leaves the
//! process at once.

mod code;

use std::{
    alloc::Layout,
    ops::{Deref, DerefMut},
    ptr::NonNull,
};

pub use code::{can_run_code, code_written};

/// A block for `layout`, at least a page (what it holds is not known).
pub fn alloc(layout: Layout) -> NonNull<u8> {
    match map(layout) {
        Some(p) => p,
        None => std::alloc::handle_alloc_error(layout),
    }
}

#[cfg(all(unix, not(miri)))]
fn map(layout: Layout) -> Option<NonNull<u8>> {
    let (size, align) = (layout.size(), layout.align());
    let all = size.checked_add(align)?;
    let (prot, flags) = (
        sys::PROT_READ | sys::PROT_WRITE,
        sys::MAP_PRIVATE | sys::MAP_ANON,
    );
    // SAFETY: a new mapping, of which the parts before and after what is
    // aligned are given back.
    unsafe {
        let p = sys::mmap(std::ptr::null_mut(), all, prot, flags, -1, 0);
        if p.addr() == usize::MAX {
            return None;
        }
        let before = p.align_offset(align);
        if before != 0 {
            sys::munmap(p, before);
        }
        if align != before {
            sys::munmap(p.add(before + size), align - before);
        }
        NonNull::new(p.add(before))
    }
}

#[cfg(not(all(unix, not(miri))))]
fn map(layout: Layout) -> Option<NonNull<u8>> {
    // SAFETY: the layout has a non-zero size.
    NonNull::new(unsafe { std::alloc::alloc(layout) })
}

/// Gives a block back.
///
/// # Safety
///
/// It must be that [`alloc`] gave for `layout`, no longer used.
pub unsafe fn free(base: NonNull<u8>, layout: Layout) {
    #[cfg(all(unix, not(miri)))]
    // SAFETY: guaranteed by the caller.
    unsafe {
        sys::munmap(base.as_ptr(), layout.size());
    }
    #[cfg(not(all(unix, not(miri))))]
    // SAFETY: guaranteed by the caller.
    unsafe {
        std::alloc::dealloc(base.as_ptr(), layout);
    }
}

#[cfg(all(unix, not(miri)))]
mod sys {
    pub const PROT_READ: i32 = 1;
    pub const PROT_WRITE: i32 = 2;
    pub const PROT_EXEC: i32 = 4;
    pub const MAP_PRIVATE: i32 = 2;
    #[cfg(target_vendor = "apple")]
    pub const MAP_ANON: i32 = 0x1000;
    #[cfg(not(target_vendor = "apple"))]
    pub const MAP_ANON: i32 = 0x20;

    /// The pages leave the process's memory; what they hold is lost.
    #[cfg(target_vendor = "apple")]
    pub const MADV_UNUSED: i32 = 7; // MADV_FREE_REUSABLE
    #[cfg(not(target_vendor = "apple"))]
    pub const MADV_UNUSED: i32 = 4; // MADV_DONTNEED
    /// They are used again (or are counted as if they were not).
    #[cfg(target_vendor = "apple")]
    pub const MADV_USED: i32 = 8; // MADV_FREE_REUSE

    extern "C" {
        pub fn mmap(p: *mut u8, len: usize, prot: i32, flags: i32, fd: i32, at: i64) -> *mut u8;
        pub fn munmap(p: *mut u8, len: usize) -> i32;
        pub fn mprotect(p: *mut u8, len: usize, prot: i32) -> i32;
        pub fn madvise(p: *mut u8, len: usize, advice: i32) -> i32;
        fn getpagesize() -> i32;
    }

    pub fn page() -> usize {
        use std::sync::OnceLock;
        static PAGE: OnceLock<usize> = OnceLock::new();
        *PAGE.get_or_init(|| {
            // SAFETY: a query without arguments.
            let p = unsafe { getpagesize() } as usize;
            if p.is_power_of_two() {
                p
            } else {
                1 << 14
            }
        })
    }
}

/// Shrinks `[start, start + len)` inward to whole OS pages of size `os_page`
/// (a power of two): what is next to it is never touched (they are of 16 KiB
/// on Apple Silicon, and of up to 64 KiB on ARM64 Linux).
#[cfg(any(unix, test))]
fn align_inner_page_range(start: usize, len: usize, os_page: usize) -> Option<(usize, usize)> {
    debug_assert!(os_page.is_power_of_two());
    let end = start.checked_add(len)?;
    let mask = os_page - 1;
    let aligned_start = start.checked_add(mask)? & !mask;
    let aligned_end = end & !mask;
    if aligned_end > aligned_start {
        Some((aligned_start, aligned_end - aligned_start))
    } else {
        None
    }
}

/// Lets the system take the memory of `[ptr, ptr + len)`, a part of a block
/// that is not used now and can be used again as it is (what it holds is not
/// known then).
#[cfg(all(unix, not(miri)))]
pub fn unused(ptr: *mut u8, len: usize) {
    if let Some((start, len)) = align_inner_page_range(ptr.addr(), len, sys::page()) {
        // SAFETY: whole OS pages that nothing uses.
        unsafe { sys::madvise(ptr.with_addr(start), len, sys::MADV_UNUSED) };
    }
}

/// Says that memory given to [`unused`] is used again.
#[cfg(all(target_vendor = "apple", not(miri)))]
pub fn used(ptr: *mut u8, len: usize) {
    let page = sys::page();
    let start = ptr.addr() & !(page - 1);
    let len = (ptr.addr() + len - start).next_multiple_of(page);
    // SAFETY: OS pages of a block (it changes how they are counted).
    unsafe { sys::madvise(ptr.with_addr(start), len, sys::MADV_USED) };
}

#[cfg(not(all(target_vendor = "apple", not(miri))))]
pub fn used(_: *mut u8, _: usize) {}

#[cfg(all(windows, not(miri)))]
pub fn unused(ptr: *mut u8, len: usize) {
    const MEM_RESET: u32 = 0x0008_0000;
    const PAGE_READWRITE: u32 = 0x04;
    extern "system" {
        fn VirtualAlloc(addr: *mut u8, size: usize, alloc_type: u32, protect: u32) -> *mut u8;
    }
    // SAFETY: a page-aligned range of committed pages that nothing
    // uses; `MEM_RESET` does not decommit or affect later `dealloc`.
    unsafe {
        let _ = VirtualAlloc(ptr, len, MEM_RESET, PAGE_READWRITE);
    }
}

#[cfg(any(miri, not(any(unix, windows))))]
pub fn unused(_: *mut u8, _: usize) {}

/// Gives the free memory that the allocator of the process keeps back to the
/// system, where that is known how to do. It takes some milliseconds: for a
/// program that is idle.
pub fn trim_allocator() {
    #[cfg(all(target_vendor = "apple", not(miri)))]
    {
        extern "C" {
            fn malloc_zone_pressure_relief(zone: *mut u8, goal: usize) -> usize;
        }
        // SAFETY: of all zones, as much as there is.
        unsafe { malloc_zone_pressure_relief(std::ptr::null_mut(), 0) };
    }
    #[cfg(all(target_os = "linux", target_env = "gnu", not(miri)))]
    {
        extern "C" {
            fn malloc_trim(pad: usize) -> i32;
        }
        // SAFETY: a call without conditions.
        unsafe { malloc_trim(0) };
    }
}

/// [`trim_allocator`] on a thread of its own, for one that may get something
/// to do while it goes on.
pub fn trim_allocator_aside() {
    use std::sync::atomic::{AtomicBool, Ordering::AcqRel};
    static RUNNING: AtomicBool = AtomicBool::new(false);
    if RUNNING.swap(true, AcqRel) {
        return;
    }
    let trim = || {
        trim_allocator();
        RUNNING.swap(false, AcqRel);
    };
    let thread = std::thread::Builder::new().name("nshs-trim".into());
    if thread.spawn(trim).is_err() {
        trim();
    }
}

/// Types of which zero bytes are a value.
///
/// # Safety
///
/// They must be.
pub unsafe trait Zero {}

// SAFETY: they are.
unsafe impl Zero for bool {}
// SAFETY: as above.
unsafe impl Zero for u32 {}
// SAFETY: as above.
unsafe impl Zero for u64 {}
// SAFETY: as above.
unsafe impl Zero for usize {}
// SAFETY: null pointers.
unsafe impl<T> Zero for std::sync::atomic::AtomicPtr<T> {}
// SAFETY: `None` is a null pointer.
unsafe impl<A, B, R> Zero for Option<unsafe extern "C" fn(A, B) -> R> {}
// SAFETY: as of its items.
unsafe impl<T: Zero, const N: usize> Zero for [T; N] {}
// SAFETY: as of its value.
unsafe impl<T: Zero> Zero for std::cell::Cell<T> {}

/// A slice that starts as zeros and takes memory where it is used only (a
/// large program has tens of thousands of functions, a run uses few).
pub struct Zeroed<T: Zero> {
    at: NonNull<T>,
    len: usize,
}

// SAFETY: it owns what it holds, as a box does.
unsafe impl<T: Zero + Send> Send for Zeroed<T> {}
// SAFETY: as above.
unsafe impl<T: Zero + Sync> Sync for Zeroed<T> {}

impl<T: Zero> Zeroed<T> {
    /// Slices of fewer bytes are from the allocator.
    const MAPPED: usize = 32 << 10;

    pub fn new(len: usize) -> Self {
        let layout = Self::layout(len);
        let at = if len == 0 {
            NonNull::dangling()
        } else if Self::is_mapped(layout) {
            alloc(layout).cast()
        } else {
            // SAFETY: the layout has a non-zero size.
            let at = unsafe { std::alloc::alloc_zeroed(layout) };
            match NonNull::new(at) {
                Some(at) => at.cast(),
                None => std::alloc::handle_alloc_error(layout),
            }
        };
        Self { at, len }
    }

    fn layout(len: usize) -> Layout {
        let layout = Layout::array::<T>(len).expect("a slice in memory");
        match Self::is_mapped(layout) {
            true => layout
                .align_to(1 << 16)
                .expect("an alignment")
                .pad_to_align(),
            false => layout,
        }
    }

    /// (A new mapping is zeros.)
    fn is_mapped(layout: Layout) -> bool {
        cfg!(all(unix, not(miri))) && layout.size() >= Self::MAPPED
    }
}

impl<T: Zero> Drop for Zeroed<T> {
    fn drop(&mut self) {
        let layout = Self::layout(self.len);
        // SAFETY: the items were made here, as was their memory.
        unsafe {
            std::ptr::drop_in_place(&mut self[..]);
            if Self::is_mapped(layout) {
                free(self.at.cast(), layout);
            } else if self.len > 0 {
                std::alloc::dealloc(self.at.as_ptr().cast(), layout);
            }
        }
    }
}

impl<T: Zero> Deref for Zeroed<T> {
    type Target = [T];
    #[inline]
    fn deref(&self) -> &[T] {
        // SAFETY: `len` items, zeros at first.
        unsafe { std::slice::from_raw_parts(self.at.as_ptr(), self.len) }
    }
}

impl<T: Zero> DerefMut for Zeroed<T> {
    fn deref_mut(&mut self) -> &mut [T] {
        // SAFETY: as above.
        unsafe { std::slice::from_raw_parts_mut(self.at.as_ptr(), self.len) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aligns_inward_to_os_pages() {
        // 4 KiB pages: nothing to do.
        assert_eq!(
            align_inner_page_range(0x10_2000, 8192, 4096),
            Some((0x10_2000, 8192))
        );
        // Less than a whole page of 16 KiB, or no whole one.
        assert_eq!(align_inner_page_range(0x10_0000, 8192, 16384), None);
        assert_eq!(align_inner_page_range(0x10_2000, 8192, 16384), None);
        assert_eq!(align_inner_page_range(0x10_2000, 16384, 16384), None);
        assert_eq!(
            align_inner_page_range(0x10_2000, 24576, 16384),
            Some((0x10_4000, 16384))
        );
        assert_eq!(
            align_inner_page_range(0x10_2000, 131072, 65536),
            Some((0x11_0000, 65536))
        );
    }

    #[test]
    fn blocks_are_aligned_and_used_again() {
        for size in [1usize << 20, 5 << 20] {
            let layout = Layout::from_size_align(size, 1 << 20).unwrap();
            let p = alloc(layout);
            assert_eq!(p.as_ptr().addr() % layout.align(), 0);
            // SAFETY: a block of `size` bytes, given back once.
            unsafe {
                p.as_ptr().write_bytes(7, size);
                unused(p.as_ptr().add(8192), size / 2);
                used(p.as_ptr().add(8192), size / 2);
                p.as_ptr().write_bytes(9, size);
                assert_eq!(*p.as_ptr().add(size - 1), 9);
                assert_eq!(*p.as_ptr().add(9000), 9);
                free(p, layout);
            }
        }
    }

    #[test]
    fn zeroed_slices() {
        for len in [0, 3, 100_000] {
            let mut z = Zeroed::<u64>::new(len);
            assert_eq!(z.len(), len);
            assert!(z.iter().all(|x| *x == 0));
            if let Some(last) = z.last_mut() {
                *last = 5;
                assert_eq!(z[len - 1], 5);
            }
        }
        trim_allocator();
    }
}
