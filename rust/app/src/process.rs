//! What the start sets for this process itself, before any window: how its windows are scaled, and the variables
//! WebView2 would read over the app's own options; and the memory given back to Windows.

use windows::Win32::System::Environment::{FreeEnvironmentStringsW, GetEnvironmentStringsW};
use windows::Win32::UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext};

/// Every window of the process drawn at its monitor's own scale, set before any window is made: a window made
/// before it draws at 96 DPI and Windows stretches it (S7, finding 13).
pub fn dpi_aware() {
    let _ = unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
}

unsafe extern "C" {
    /// mimalloc's own (the app's allocator, main.rs): the memory it keeps for later given back to Windows.
    fn mi_collect(force: bool);
    fn mi_option_set(option: std::ffi::c_int, value: std::ffi::c_long);
}

/// mimalloc 3.3.2's mi_option_page_commit_on_demand (its place in mimalloc.h's list: another version may move it).
const PAGE_COMMIT_ON_DEMAND: std::ffi::c_int = 40;

/// The allocator takes memory from Windows as it is used, not a whole page of blocks at a time for each size on each
/// thread, set before any other thread starts: Tauri answers the page on a thread per command, and each one's
/// unused rest was the app's largest part once its window had closed (TS-A163).
pub fn small_memory() {
    // SAFETY: mimalloc's documented call; the option is one of its own.
    unsafe { mi_option_set(PAGE_COMMIT_ON_DEMAND, 1) };
}

/// Tauri's threads for the page's calls, two instead of one per processor, set before Tauri makes its own. The
/// allocator keeps memory for each thread that took some, which only that thread can give back: with 32 of them the app
/// kept 35 to 44 MB once the main window had been opened and closed, and 58 to 71 MB after 20 times; with two, 24 to 28
/// MB and 28 MB, of which it used 4 MB (measured 2026-12-21, debug build: TS-A163). Two are enough, as what takes longer
/// runs on threads of its own (commands::apart).
pub fn few_workers() -> std::io::Result<()> {
    static RUNTIME: std::sync::OnceLock<tokio::runtime::Runtime> = std::sync::OnceLock::new();
    let made = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build()?;
    tauri::async_runtime::set(RUNTIME.get_or_init(|| made).handle().clone());
    Ok(())
}

/// What the app no longer uses given back to Windows: the allocator keeps freed memory for later, for a thread that has
/// ended too, and the start frees about 30 MB (measured in a debug build) once the rigs' conversions are read. Called
/// on the thread that freed it.
pub fn give_back() {
    // SAFETY: mimalloc's documented call, from any thread; it is linked in as this program's allocator.
    unsafe { mi_collect(true) };
}

/// The names of the process's environment variables (Windows' own block: only their names are kept).
fn variable_names() -> Vec<String> {
    let block = unsafe { GetEnvironmentStringsW() };
    if block.is_null() {
        return Vec::new();
    }
    let mut names = Vec::new();
    let mut at = block.0;
    loop {
        let mut len = 0;
        while unsafe { *at.add(len) } != 0 {
            len += 1;
        }
        if len == 0 {
            break;
        }
        let entry = String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(at, len) });
        // (Windows keeps a few entries whose name starts with "=", one per drive: "=C:=C:\…")
        if let Some(name) = entry.get(1..).and_then(|rest| rest.find('=')).map(|i| &entry[..i + 1]) {
            names.push(name.to_owned());
        }
        at = unsafe { at.add(len + 1) };
    }
    let _ = unsafe { FreeEnvironmentStringsW(block) };
    names
}

/// The variables WebView2 reads over the app's own options (WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS, the browser's
/// folder, the data folder…: S1 measured that they add to the app's own options), out of the app's environment
/// before any web view is made, so an inherited one can't open a debugging port or swap the browser in the owner's
/// app (plan 1.4, SH-ST-14's successor). Returns their names.
pub fn drop_webview2_variables() -> Vec<String> {
    let taken = webview2_names(&variable_names());
    for name in &taken {
        // SAFETY: called at the start, before any other thread of the program reads the environment.
        unsafe { std::env::remove_var(name) };
    }
    taken
}

/// Which of these variable names WebView2 reads: WEBVIEW2_ in any case (Windows' variables ignore case).
pub fn webview2_names(names: &[String]) -> Vec<String> {
    names.iter().filter(|n| n.to_ascii_uppercase().starts_with("WEBVIEW2_")).cloned().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    unsafe extern "C" {
        fn mi_version() -> std::ffi::c_int;
        fn mi_option_get(option: std::ffi::c_int) -> std::ffi::c_long;
    }

    #[test]
    fn the_allocator_takes_memory_as_it_is_used() {
        let mut c = testkit::checks();
        // SAFETY: mimalloc's own calls, with one of its options.
        let (version, before) = unsafe { (mi_version(), mi_option_get(PAGE_COMMIT_ON_DEMAND)) };
        small_memory();
        // SAFETY: as above.
        let after = unsafe { mi_option_get(PAGE_COMMIT_ON_DEMAND) };
        c.check(
            "memory: the allocator is the version whose list of options was read (another one: look up its \
             mi_option_page_commit_on_demand), and takes memory from Windows as it is used",
            version == 30302 && before == 0 && after == 1,
            &(version, before, after),
        );
    }

    #[test]
    fn every_webview2_variable_and_no_other_is_taken_out() {
        let mut c = testkit::checks();
        let names: Vec<String> = [
            "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS",
            "webview2_user_data_folder",
            "WebView2_Browser_Executable_Folder",
            "WEBVIEW2_RELEASE_CHANNEL_PREFERENCE",
            "PATH",
            "MY_WEBVIEW2_NOTE",
            "WEBVIEW2",
        ]
        .map(String::from)
        .to_vec();
        let taken = webview2_names(&names);
        c.check(
            "start: every WEBVIEW2_* variable, in any case, is taken out of the released app's environment, and no \
             other",
            taken == names[..4],
            &taken,
        );
        let here = variable_names();
        c.check(
            "start: the process's variable names are read from Windows' own block (the drives' \"=C:\" entries kept \
             whole)",
            here.iter().any(|n| n.eq_ignore_ascii_case("PATH"))
                && here.iter().all(|n| !n.is_empty() && !n.contains('=') || n.starts_with('=')),
            &here.len(),
        );
    }
}
