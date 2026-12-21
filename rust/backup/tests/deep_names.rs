//! Load a backup's checks before the first write, on a backup made by hand whose names are very deep (inputs/target/a/
//! a/…/x.txt): memory and work must grow with the backup's size, not with the square of a name's depth. The check for
//! a name that is a file and a folder too kept every folder of every name as a text of its own, as 1.7.17's does: a
//! 128 KB backup took 1.2 GB after the owner's Yes, and a few such names ended the app. Memory and work are counted by
//! this test program's own allocator, on the test's thread only (tests run side by side), which refuses to go past a
//! cap so a fault can't take the PC's memory.

mod common;

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

use base::files;
use common::{Place, put, tree, zip_of};
use testkit::{checks, session};

thread_local! {
    static NOW: Cell<usize> = const { Cell::new(0) };
    static PEAK: Cell<usize> = const { Cell::new(0) };
    static TOTAL: Cell<usize> = const { Cell::new(0) };
    static CAP: Cell<usize> = const { Cell::new(usize::MAX) };
}

/// Whether this thread may take `size` bytes more, counting them when it may.
fn taken(size: usize) -> bool {
    NOW.try_with(|n| {
        if n.get() + size > CAP.try_with(Cell::get).unwrap_or(usize::MAX) {
            return false;
        }
        n.set(n.get() + size);
        let _ = PEAK.try_with(|p| p.set(p.get().max(n.get())));
        let _ = TOTAL.try_with(|t| t.set(t.get() + size));
        true
    })
    .unwrap_or(true)
}

fn given_back(size: usize) {
    let _ = NOW.try_with(|n| n.set(n.get().saturating_sub(size)));
}

/// A block's bytes counted again as held (a refused resize keeps the block it had).
fn kept(size: usize) {
    let _ = NOW.try_with(|n| n.set(n.get() + size));
}

/// The system's allocator, counting what each thread holds, its most at once and all it ever took.
struct Counting;

// SAFETY: each call is the system allocator's own, with the same arguments; a refusal is the null pointer that says
// so.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if !taken(layout.size()) {
            return std::ptr::null_mut();
        }
        unsafe { System.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        if !taken(layout.size()) {
            return std::ptr::null_mut();
        }
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        given_back(layout.size());
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        given_back(layout.size());
        if !taken(new_size) {
            kept(layout.size());
            return std::ptr::null_mut();
        }
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

/// The bytes a test's work may hold at once beyond what its thread held before: past it the allocator refuses, and
/// the program ends ("memory allocation of … bytes failed").
const CAP_BYTES: usize = 512 << 20;

/// `work`'s answer, the most memory it held at once beyond what its thread held before, and all the memory it took
/// (each allocation counted: work that copies long texts over and over takes much).
fn measured<T>(work: impl FnOnce() -> T) -> (T, usize, usize) {
    let before = NOW.with(Cell::get);
    PEAK.with(|p| p.set(before));
    let total = TOTAL.with(Cell::get);
    CAP.with(|c| c.set(before + CAP_BYTES));
    let out = work();
    CAP.with(|c| c.set(usize::MAX));
    (out, PEAK.with(Cell::get) - before, TOTAL.with(Cell::get) - total)
}

#[test]
fn a_backup_of_very_deep_names_is_checked_in_small_memory() {
    let mut c = checks();
    let p = Place::new("deep names");
    files::make_folder(&p.prof).unwrap();
    put(&p.top, "data/settings.json", br#"{"before": 1}"#, None);
    let target = put(&p.top, "Targets/T.csv", b"20 1\n", None);
    // (two names 8,000 folders deep, 16 KB each: 1.7.17's check kept about 64 MB of folders for each)
    let deep: Vec<String> =
        ["a", "b"].iter().map(|f| format!("inputs/target/{}x.txt", format!("{f}/").repeat(8_000))).collect();
    let mut members: Vec<(&str, &[u8])> =
        vec![("backup.json", br#"{"app": "AutoEQ Studio", "format": 1}"#), ("data/settings.json", br#"{"x": 1}"#)];
    members.extend(deep.iter().map(|n| (n.as_str(), &b"20 2\n"[..])));
    // (last, a file this PC holds read-only: the restore is refused once every name is checked, and writes nothing)
    members.push(("inputs/target/T.csv", b"20 3\n"));
    let z = zip_of(&session().folder("deep names, the backup").join("deep.zip"), &members, false);
    let size = std::fs::metadata(&z).map(|m| m.len() as usize).unwrap_or_default();
    let yours = p.yours(true);
    let clock = testkit::clock_at(2026, 12, 19, 12, 0, 0);
    let before = tree(&p.top, &["prog"]);
    files::set_read_only(&target, true).unwrap();
    let (said, held, took) =
        measured(|| backup::restore(&z, &yours, None, &*clock).map(|r| r.files).map_err(|e| e.to_string()));
    files::set_read_only(&target, false).unwrap();
    let unchanged = tree(&p.top, &["prog"]) == before && !p.path("data/backups").exists();
    let refused = format!("[WinError 5] Access is denied: {}", base::words::repr(&target.to_string_lossy()));
    // (measured 2026-12-21: 0.24 MB held and 2.3 MB taken for this 65 KB backup; before the fix, 129 MB held and 1.5 GB
    // taken)
    c.check(
        "backup: a backup made by hand with names 8,000 folders deep is checked holding at most 16 times its size in \
         memory at once and taking at most 256 times its size in all, not memory and work that grow with the square of \
         a name's depth (1.7.17's check kept 64 MB of folders for each name), then refused before anything is written",
        said.as_ref().err() == Some(&refused) && unchanged && held <= 16 * size && took <= 256 * size,
        &(&said, unchanged, ("held", held), ("took", took), ("the backup's size", size)),
    );
}
