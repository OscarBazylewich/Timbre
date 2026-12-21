//! The clipboard's guard away from your window station. A program can't make a window station of its own here (a
//! named one: "Access is denied"); the one Windows makes for a program that asks without a name is the
//! "Service-0x0-…$" station that every such program of your sign-in shares, browsers' sandboxed parts among them. So
//! while the tests' guard is on, the real clipboard is refused there too. A program of its own: the check moves its
//! whole process to that window station for a moment, which no other check may share.

use testkit::checks;
use windows::Win32::System::StationsAndDesktops::{
    CloseWindowStation, CreateWindowStationW, GetProcessWindowStation, SetProcessWindowStation,
};
use windows::core::PCWSTR;
use winsys::clipboard::{self, Clipboard};

/// WINSTA_ENUMDESKTOPS | WINSTA_READATTRIBUTES | WINSTA_ACCESSCLIPBOARD (what this check asks of the station).
const ACCESS: u32 = 0x0001 | 0x0002 | 0x0004;

#[test]
fn the_real_clipboard_is_refused_on_a_shared_window_station_too() {
    const NAME: &str = "clipboard: while the tests' guard is on, the real clipboard is refused on any window station, \
                        also on the one Windows shares between the programs of your sign-in (\u{201c}Service-0x0-…$\u{201d})";
    let mut c = checks();
    // SAFETY: plain calls; the process goes back to its own window station before the shared one's handle is closed.
    let Ok(yours) = (unsafe { GetProcessWindowStation() }) else {
        return c.skipped("Windows gives this program no window station", &[NAME]);
    };
    let shared = match unsafe { CreateWindowStationW(PCWSTR::null(), 0, ACCESS, None) } {
        Ok(s) => s,
        Err(e) => return c.skipped(&format!("Windows gives no shared window station here ({})", e.message()), &[NAME]),
    };
    let moved = unsafe { SetProcessWindowStation(shared) }.is_ok();
    let on = clipboard::window_station();
    // (listening reads and writes nothing: the one call a slip here could make is harmless)
    let refused = moved && clipboard::Windows.listen(Box::new(|| {})).is_err();
    let back = unsafe { SetProcessWindowStation(yours) }.is_ok();
    let _ = unsafe { CloseWindowStation(shared) };
    let blocked = base::guard::take_blocked(std::thread::current().name().unwrap_or_default());
    c.check(
        NAME,
        moved && on.starts_with("Service-0x0-") && refused && blocked.len() == 1 && back,
        &(moved, on, refused, blocked.len(), back, clipboard::window_station()),
    );
}
