//! The program's AppUserModelID: Windows groups and pins the app's taskbar button by it, and its notifications carry
//! it (start.py set it first thing). It must stay "AutoEQStudio.AutoEQStudio", or pinned buttons and Windows'
//! notification settings stop matching (inventory 3's traps). Set before any window of the program (spike S7).

use std::io;

use windows::Win32::UI::Shell::{GetCurrentProcessExplicitAppUserModelID, SetCurrentProcessExplicitAppUserModelID};
use windows::core::HSTRING;

/// 1.7.17's AppUserModelID (its Start menu shortcut carries the same).
pub const APP_ID: &str = "AutoEQStudio.AutoEQStudio";

/// This program's AppUserModelID set. While the tests' guard is on, 1.7.17's is refused (a test copy takes one of its
/// own).
pub fn set(id: &str) -> io::Result<()> {
    if base::guard::is_on() && id.eq_ignore_ascii_case(APP_ID) {
        return Err(base::guard::refuse(&format!("the AppUserModelID of the copy you run ({id})")));
    }
    // SAFETY: plain call.
    unsafe { SetCurrentProcessExplicitAppUserModelID(&HSTRING::from(id)) }.map_err(|e| crate::win::io_error(&e))
}

/// This program's AppUserModelID as Windows has it, or None when none was set.
pub fn get() -> Option<String> {
    // SAFETY: plain call; the text is COM's and freed by take_com_text.
    unsafe { GetCurrentProcessExplicitAppUserModelID().ok().and_then(|p| crate::win::take_com_text(p)) }
}
