//! A stand-in for winsys (R16 and R17 build rust\winsys; W1 swaps this module for theirs, plan 3.6), with winsys's
//! calls as spike S5 has them (`listen`, `ask_running`, `channel_gone`, `mutex::hold`), so the start in start.rs is
//! already in its final order.
//!
//! - The one-copy channel and the mutex reach nothing yet: no other copy is ever found, nothing listens, no mutex is
//!   held. So until W1, two starts run two copies; `--quit` finds no copy (exit code 0).
//! - What is real here, each a call about this process only: the app id (SetCurrentProcessExplicitAppUserModelID),
//!   the DPI awareness, the failed-start box, the memory given back to Windows, and the WEBVIEW2_* variables taken out
//!   of the app's own environment.
//! - Windows' Documents and Downloads aren't asked yet (winsys's known folders): the places fall back to the home's.
// (the stand-in keeps winsys's types whole, as S5 has them, though the start uses only some of their parts yet)
#![allow(dead_code)]

use std::io;
use std::time::Duration;

use base::places::System;
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::System::Environment::{FreeEnvironmentStringsW, GetEnvironmentStringsW};
use windows::Win32::System::ProcessStatus::K32EmptyWorkingSet;
use windows::Win32::System::Threading::GetCurrentProcess;
use windows::Win32::UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext};
use windows::Win32::UI::Shell::{GetCurrentProcessExplicitAppUserModelID, SetCurrentProcessExplicitAppUserModelID};
use windows::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW};
use windows::core::HSTRING;

/// The two words the one-copy channel carries.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Word {
    /// Another start: show the window in front.
    Show,
    /// The installer (and the restart): quit.
    Quit,
}

/// What asking the running copy came to (S5's client::Asked).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asked {
    NoCopy,
    OtherUser,
    Told { taken: bool },
    Gone,
    StillRunning,
}

impl Asked {
    /// Whether a copy of this app answered: a start then ends.
    pub fn answered(self) -> bool {
        matches!(self, Asked::Told { .. } | Asked::Gone | Asked::StillRunning)
    }

    /// `--quit`'s exit code: 1 only when the copy still runs.
    pub fn quit_code(self) -> i32 {
        i32::from(self == Asked::StillRunning)
    }
}

/// `--quit`'s wait for the copy's process, and `--restarted`'s for the old copy's channel (start.py: 15 s each).
pub const QUIT_WAIT: Duration = Duration::from_secs(15);
pub const RESTART_WAIT: Duration = Duration::from_secs(15);

/// Sends `word` to the running copy; with `wait_gone`, waits up to that long for its process to end. The stand-in
/// finds no copy.
pub fn ask_running(_channel: &str, _word: Word, _wait_gone: Option<Duration>) -> Asked {
    Asked::NoCopy
}

/// Waits up to `wait` until the old copy's channel has gone (a restart's); the stand-in finds none.
pub fn channel_gone(_channel: &str, _wait: Duration) -> bool {
    true
}

/// The words a client said on the channel.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Heard {
    Word(Word),
    Other(Vec<u8>),
    Nothing,
}

/// The running server; dropping it stops it.
pub struct Server;

/// Listens on the channel, each thing heard handed to `on_heard` on the server's own thread. The stand-in hears
/// nothing.
pub fn listen(_channel: &str, _on_heard: impl FnMut(Heard) + Send + 'static) -> io::Result<Server> {
    Ok(Server)
}

pub mod mutex {
    /// The mutex, held until dropped.
    pub struct Held {
        /// Another program held it already.
        pub existed: bool,
    }

    /// The running mutex, held for the whole run (the installer asks for it by name). The stand-in holds none.
    pub fn hold(_name: &str) -> std::io::Result<Held> {
        Ok(Held { existed: false })
    }
}

/// What Windows says for the places (Documents, Downloads, Equalizer APO's registry keys). The stand-in says nothing:
/// Documents falls back to the home's, no Downloads, no Equalizer APO.
pub struct WindowsFolders;

impl System for WindowsFolders {
    fn documents(&self) -> Option<String> {
        None
    }
    fn downloads(&self) -> Option<String> {
        None
    }
    fn apo_keys(&self) -> Option<(String, Option<String>)> {
        None
    }
}

/// Windows' id for this process (the taskbar groups and pins its windows by it), set before any window is made.
pub fn set_app_id(id: &str) -> io::Result<()> {
    unsafe { SetCurrentProcessExplicitAppUserModelID(&HSTRING::from(id)) }.map_err(io::Error::other)
}

/// The process's app id as Windows has it (read back: the test build's checks).
pub fn app_id() -> Option<String> {
    let id = unsafe { GetCurrentProcessExplicitAppUserModelID() }.ok()?;
    let text = unsafe { id.to_string() }.ok();
    unsafe { CoTaskMemFree(Some(id.0 as *const std::ffi::c_void)) };
    text
}

/// Every window of the process drawn at its monitor's own scale, set before any window is made: a window made
/// before it draws at 96 DPI and Windows stretches it (S7, finding 13).
pub fn dpi_aware() {
    let _ = unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
}

/// The failed-start box (SH-ST-13): Windows' message box with the error icon.
pub fn failed_start_box(title: &str, words: &str) {
    unsafe { MessageBoxW(None, &HSTRING::from(words), &HSTRING::from(title), MB_OK | MB_ICONERROR) };
}

/// Gives the process's memory back to Windows (1.7.17's trim_memory: K32EmptyWorkingSet), SH-PL-06.
pub fn trim_memory() {
    let _ = unsafe { K32EmptyWorkingSet(GetCurrentProcess()) };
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

    #[test]
    fn the_stand_in_finds_no_other_copy() {
        let mut c = testkit::checks();
        let asked = ask_running("AutoEQStudio-x-test00000000", Word::Show, None);
        c.check(
            "start: until winsys is in, a start finds no running copy, and --quit's exit code is 0",
            !asked.answered() && asked.quit_code() == 0 && Asked::StillRunning.quit_code() == 1,
            &asked,
        );
    }
}
