//! What keeps the spike off the owner's screen and away from 1.7.17's names: the test build runs only on a Windows
//! desktop of its own (the look mode, started by hand with --look, is the one exception, asked of the owner first),
//! and every name it gives Windows is a test name.

use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::StationsAndDesktops::{
    CloseDesktop, DESKTOP_CONTROL_FLAGS, DESKTOP_READOBJECTS, GetThreadDesktop, GetUserObjectInformationW,
    OpenInputDesktop, UOI_NAME,
};
use windows::Win32::System::Threading::GetCurrentThreadId;

/// Every AppUserModelID the spike sets starts so; 1.7.17's is "AutoEQStudio.AutoEQStudio".
pub const TEST_ID_PREFIX: &str = "AutoEQStudio.S7Test";
/// The tray window's class (its own, so a check finds it by name).
pub const TRAY_CLASS: &str = "AutoEQStudioS7TestTray";

pub fn object_name(handle: HANDLE) -> String {
    let mut buf = [0u16; 256];
    let mut needed = 0u32;
    let read = unsafe {
        GetUserObjectInformationW(
            handle,
            UOI_NAME,
            Some(buf.as_mut_ptr().cast()),
            (buf.len() * 2) as u32,
            Some(&mut needed),
        )
    };
    match read {
        Ok(()) => String::from_utf16_lossy(&buf[..buf.iter().position(|&c| c == 0).unwrap_or(0)]),
        Err(_) => String::new(),
    }
}

/// The desktop this thread's windows go on, and the one that gets the person's keys and mouse (names only read).
pub fn desktops() -> (String, String) {
    let mine = unsafe { GetThreadDesktop(GetCurrentThreadId()) }.map(|d| object_name(HANDLE(d.0))).unwrap_or_default();
    let input = match unsafe { OpenInputDesktop(DESKTOP_CONTROL_FLAGS(0), false, DESKTOP_READOBJECTS) } {
        Ok(d) => {
            let name = object_name(HANDLE(d.0));
            let _ = unsafe { CloseDesktop(d) };
            name
        }
        Err(_) => String::new(),
    };
    (mine, input)
}

/// On a desktop that is neither "Default" (the person's) nor the one that gets the keys.
pub fn on_a_desktop_of_its_own() -> bool {
    let (mine, input) = desktops();
    !mine.is_empty() && !mine.eq_ignore_ascii_case("Default") && !mine.eq_ignore_ascii_case(&input)
}

/// The AppUserModelID when it is a test one.
pub fn test_id(id: &str) -> Result<&str, String> {
    if id.starts_with(TEST_ID_PREFIX) && !id.eq_ignore_ascii_case("AutoEQStudio.AutoEQStudio") {
        Ok(id)
    } else {
        Err(format!("{id:?} is not a test AppUserModelID ({TEST_ID_PREFIX}…): refused"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_test_ids_pass() {
        assert!(test_id("AutoEQStudio.S7Test.Run1").is_ok());
        assert!(test_id("AutoEQStudio.AutoEQStudio").is_err());
        assert!(test_id("AutoEQStudio.S7").is_err());
    }

    #[test]
    fn this_test_process_is_on_the_persons_desktop_so_the_test_build_would_refuse_it() {
        // (cargo test runs on the owner's desktop: exactly where the test build must not start)
        assert!(!on_a_desktop_of_its_own(), "desktops: {:?}", desktops());
    }
}
