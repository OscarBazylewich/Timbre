//! AutoEQ Studio, the program (plan 1.4): its start (start.rs), its windows (windows.rs, rules.rs, win.rs, the title
//! bars' parts in titlebar.rs, the main window's life in life.rs), the commands the page calls (commands\), the
//! app's names (names.rs), the pages' faults in the log (faults.rs), the parts of this PC it joins or their stand-ins
//! (parts.rs), the app at work: the Studio, the tray, the poll, the quit (running.rs), and what the start sets for its
//! process (process.rs).
// (no console window: the app's lines go to its log)
#![windows_subsystem = "windows"]
// (a release build leaves the test build's commands out, and with them the only use of some of what they read)
#![cfg_attr(not(debug_assertions), allow(dead_code))]

mod commands;
mod events;
mod faults;
mod life;
mod names;
mod parts;
mod process;
mod rules;
mod running;
mod start;
mod titlebar;
mod try_it;
mod win;
mod windows;

// (Windows' own allocator made the fit's threads wait for each other: 32 threads ran slower than 16 without this one,
// framework-2026-12-15\research.md)
#[global_allocator]
static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn main() {
    process::small_memory();
    // (base refuses every write until the program says what it is: off here, on in a test copy)
    base::guard::start();
    if try_it::ON
        && let Err(why) = try_it::begin(&std::env::current_exe().unwrap_or_default())
    {
        let _ = winsys::system::failed_start_box(names::NAME, why);
        std::process::exit(1);
    }
    let _ = win::STARTED.set(std::time::Instant::now());
    std::process::exit(start::run(std::env::args_os().map(|a| a.to_string_lossy().into_owned())));
}
