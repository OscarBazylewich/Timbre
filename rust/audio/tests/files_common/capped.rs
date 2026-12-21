//! A cap on a test binary's memory: its own allocator (`#[global_allocator] static MEMORY: Capped = Capped;`) refuses
//! an allocation that would take what the binary holds past the cap, as Windows refuses one when the memory is used
//! up. An allocation the code makes without try_reserve then ends the binary ("memory allocation of N bytes
//! failed"), so a reading that asks for too much fails its test instead of taking this PC's memory: before the
//! packets' limit, one damaged byte of a CAF file asked for 8.6 GB.

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::AtomicUsize;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::{Mutex, MutexGuard};

pub struct Capped;

/// Bytes held now.
static HELD: AtomicUsize = AtomicUsize::new(0);
/// The most the binary may hold: 256 MB (the checks against 1.7.17's record hold under 64 MB at once), unless a
/// check gives a reading less (`budget`).
static CAP: AtomicUsize = AtomicUsize::new(256 << 20);
/// The largest single allocation asked for (refused ones too), since `largest_asked` was last called.
static LARGEST: AtomicUsize = AtomicUsize::new(0);
/// The most held at once since `peak_held` was last called.
static PEAK: AtomicUsize = AtomicUsize::new(0);

/// Counts `size` more bytes as held, or false when the cap would be passed (nothing counted then).
fn take(size: usize) -> bool {
    LARGEST.fetch_max(size, Relaxed);
    match HELD.try_update(Relaxed, Relaxed, |held| held.checked_add(size).filter(|&now| now <= CAP.load(Relaxed))) {
        Ok(before) => {
            PEAK.fetch_max(before + size, Relaxed);
            true
        }
        Err(_) => false,
    }
}

// SAFETY: each call is the system allocator's own, with the same arguments, or a refusal (a null pointer) before it.
unsafe impl GlobalAlloc for Capped {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if !take(layout.size()) {
            return std::ptr::null_mut();
        }
        let p = unsafe { System.alloc(layout) };
        if p.is_null() {
            HELD.fetch_sub(layout.size(), Relaxed);
        }
        p
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        if !take(layout.size()) {
            return std::ptr::null_mut();
        }
        let p = unsafe { System.alloc_zeroed(layout) };
        if p.is_null() {
            HELD.fetch_sub(layout.size(), Relaxed);
        }
        p
    }

    unsafe fn dealloc(&self, p: *mut u8, layout: Layout) {
        unsafe { System.dealloc(p, layout) };
        HELD.fetch_sub(layout.size(), Relaxed);
    }

    unsafe fn realloc(&self, p: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        let more = size.saturating_sub(layout.size());
        LARGEST.fetch_max(size, Relaxed);
        if more > 0 && !take(more) {
            return std::ptr::null_mut();
        }
        let q = unsafe { System.realloc(p, layout, size) };
        if q.is_null() {
            HELD.fetch_sub(more, Relaxed);
        } else {
            HELD.fetch_sub(layout.size().saturating_sub(size), Relaxed);
        }
        q
    }
}

/// The checks that set a budget, one at a time: the cap counts the whole binary's memory, so another check's
/// allocations would count against the reading's.
pub fn one_at_a_time() -> MutexGuard<'static, ()> {
    static ONE: Mutex<()> = Mutex::new(());
    ONE.lock().unwrap_or_else(|e| e.into_inner())
}

/// `f` run with `bytes` more than the binary holds now, at most (the cap put back afterwards, after a panic too).
pub fn budget<T>(bytes: usize, f: impl FnOnce() -> T) -> T {
    struct Back(usize);
    impl Drop for Back {
        fn drop(&mut self) {
            CAP.store(self.0, Relaxed);
        }
    }
    let _back = Back(CAP.swap(HELD.load(Relaxed) + bytes, Relaxed));
    f()
}

/// The largest single allocation asked for since the last call (refused ones too), in bytes.
pub fn largest_asked() -> usize {
    LARGEST.swap(0, Relaxed)
}

/// The bytes the binary holds now.
pub fn held() -> usize {
    HELD.load(Relaxed)
}

/// The most the binary held at once since the last call, in bytes.
pub fn peak_held() -> usize {
    PEAK.swap(HELD.load(Relaxed), Relaxed)
}
