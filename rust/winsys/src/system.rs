//! Small calls to Windows that the app's shell makes (ui\winsys.py, ui\tour.py, start.py, the taskbar flash of
//! eq_page_files.py): how long since your last key or mouse use, the app's memory given back while it waits in the
//! tray, Windows' "Animation effects", the box of a failed start, a window's taskbar button flashed; and which Windows
//! desktop a thread is on, so that nothing a test shows can reach your screen.

use std::io;
use std::path::Path;

use windows::Win32::Foundation::{HANDLE, HWND};
use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, K32EmptyWorkingSet, PROCESS_MEMORY_COUNTERS};
use windows::Win32::System::StationsAndDesktops::{
    CloseDesktop, DESKTOP_CONTROL_FLAGS, DESKTOP_READOBJECTS, GetThreadDesktop, GetUserObjectInformationW,
    OpenInputDesktop, UOI_NAME,
};
use windows::Win32::System::SystemInformation::GetTickCount;
use windows::Win32::System::Threading::{GetCurrentProcess, GetCurrentThreadId};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
use windows::Win32::UI::WindowsAndMessaging::{
    FLASHW_TRAY, FLASHWINFO, FlashWindowEx, GetCaretBlinkTime, GetWindowThreadProcessId, MB_ICONERROR,
    MESSAGEBOX_STYLE, MessageBoxW, SPI_GETCLIENTAREAANIMATION, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
    SystemParametersInfoW,
};
use windows::core::HSTRING;

// ---------------------------------------------------------------- you, at the keyboard or the mouse

/// How long since the last key or mouse input in any program (GetLastInputInfo), in ms: work that holds the window a
/// moment waits for a quiet one, and a message picks its place by it. 0 when Windows can't say.
pub fn idle_ms() -> u32 {
    let mut info = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    // SAFETY: plain calls; `info` lives across the call.
    unsafe {
        if !GetLastInputInfo(&mut info).as_bool() {
            return 0;
        }
        // (both count ms since Windows started in 32 bits: the difference wraps as 1.7.17's "& 0xFFFFFFFF")
        GetTickCount().wrapping_sub(info.dwTime)
    }
}

// ---------------------------------------------------------------- memory

/// The app's memory given back to Windows (K32EmptyWorkingSet on this process), 30 s after the window closes to the
/// tray: Task Manager then shows a few MB; what is used again comes back as it is used. Nothing is lost or unloaded.
/// Whether Windows did it.
pub fn trim_memory() -> bool {
    // SAFETY: plain call on this process's own pseudo-handle.
    unsafe { K32EmptyWorkingSet(GetCurrentProcess()) }.as_bool()
}

/// This process's working set (the memory Windows holds for it now), in bytes; None when Windows won't say.
pub fn working_set() -> Option<usize> {
    let mut m = PROCESS_MEMORY_COUNTERS { cb: size_of::<PROCESS_MEMORY_COUNTERS>() as u32, ..Default::default() };
    // SAFETY: `m` is the size the call is told.
    unsafe { GetProcessMemoryInfo(GetCurrentProcess(), &mut m, m.cb) }.ok()?;
    Some(m.WorkingSetSize)
}

// ---------------------------------------------------------------- Windows' animation effects

/// Windows' "Animation effects" (Settings › Accessibility › Visual effects): off, the Guide's demos show numbered
/// markers in place of moving ones. AUTOEQSTUDIO_ANIMATIONS answers first, "1" for on and "0" for off (the tests set
/// it, so a demo plays the same on every PC: GitHub's has the effects off).
pub fn animations_on() -> bool {
    animations_on_with(std::env::var("AUTOEQSTUDIO_ANIMATIONS").ok().as_deref())
}

/// `animations_on` with the variable's value given (None: not set).
pub fn animations_on_with(asked: Option<&str>) -> bool {
    match asked {
        Some("1") => true,
        Some("0") => false,
        _ => windows_animations().unwrap_or(true),
    }
}

/// Windows' own answer (SPI_GETCLIENTAREAANIMATION), None when it gives none.
pub fn windows_animations() -> Option<bool> {
    let mut on = windows::core::BOOL(1);
    // SAFETY: `on` is the BOOL the call writes.
    unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some((&mut on as *mut windows::core::BOOL).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    }
    .ok()?;
    Some(on.as_bool())
}

// ---------------------------------------------------------------- Windows desktops

/// The name of a desktop (or window station) handle, "" when Windows won't say.
pub(crate) fn object_name(handle: HANDLE) -> String {
    let mut buf = [0u16; 256];
    let mut needed = 0u32;
    // SAFETY: `buf` is the size the call is told.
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

/// The name of the desktop a thread's windows go on, "" when Windows won't say.
fn desktop_of(thread_id: u32) -> String {
    // SAFETY: plain call; a thread's desktop handle needs no closing.
    unsafe { GetThreadDesktop(thread_id) }.map(|d| object_name(HANDLE(d.0))).unwrap_or_default()
}

/// The name of the desktop that gets your keys and mouse, "" when Windows won't say.
fn input_desktop() -> String {
    // SAFETY: plain calls; the handle is closed here.
    unsafe {
        match OpenInputDesktop(DESKTOP_CONTROL_FLAGS(0), false, DESKTOP_READOBJECTS) {
            Ok(d) => {
                let name = object_name(HANDLE(d.0));
                let _ = CloseDesktop(d);
                name
            }
            Err(_) => String::new(),
        }
    }
}

/// The desktop the calling thread's windows go on, and the one that gets your keys and mouse (names, read only).
pub fn desktops() -> (String, String) {
    // SAFETY: plain call.
    (desktop_of(unsafe { GetCurrentThreadId() }), input_desktop())
}

fn of_its_own(desktop: &str) -> bool {
    !desktop.is_empty() && !desktop.eq_ignore_ascii_case("Default") && !desktop.eq_ignore_ascii_case(&input_desktop())
}

/// Whether the calling thread is on a Windows desktop of its own: neither "Default" (yours) nor the one that gets the
/// keys. What a test shows (the tray, its menu, a flash) goes only there.
pub fn on_a_desktop_of_its_own() -> bool {
    // SAFETY: plain call.
    of_its_own(&desktop_of(unsafe { GetCurrentThreadId() }))
}

/// Whether a window (its handle, as a number) is on a Windows desktop of its own.
pub fn window_on_a_desktop_of_its_own(hwnd: isize) -> bool {
    // SAFETY: plain call; a window that is gone gives thread 0, whose desktop has no name.
    let thread = unsafe { GetWindowThreadProcessId(HWND(hwnd as *mut _), None) };
    thread != 0 && of_its_own(&desktop_of(thread))
}

/// Ok when what is about to show may show: always in the app; while the tests' guard is on, only on a desktop of its
/// own (`own`: the calling thread's, or the window's). Else the attempt is refused and recorded, so the test that
/// tried fails.
fn may_show_if(what: &str, own: impl FnOnce() -> bool) -> io::Result<()> {
    if !base::guard::is_on() || own() {
        return Ok(());
    }
    Err(base::guard::refuse(&format!("{what} on your desktop (a test shows it only on a Windows desktop of its own)")))
}

/// `may_show_if` for what the calling thread shows (the tray, a failed start's box).
pub fn may_show_here(what: &str) -> io::Result<()> {
    may_show_if(what, on_a_desktop_of_its_own)
}

// ---------------------------------------------------------------- a failed start

/// The words of the box of a failed start (start.py's): "AutoEQ Studio couldn't start:", the error (the program's
/// panic and its place, where 1.7.17 gave Python's last 3 frames), and where the log is.
pub fn failed_start_words(error: &str, log: &Path) -> String {
    // (Python's traceback text ends with a line break, so a blank line and then one more came before "Check")
    let error = if error.ends_with('\n') { error.to_owned() } else { format!("{error}\n") };
    format!("AutoEQ Studio couldn't start:\n\n{error}\n\nCheck {} for details.", log.display())
}

/// The box's title and kind: "AutoEQ Studio", Windows' error icon and an OK button (MB_ICONERROR, 0x10).
pub const FAILED_START_TITLE: &str = "AutoEQ Studio";
pub const FAILED_START_STYLE: MESSAGEBOX_STYLE = MB_ICONERROR;

/// Whether the box shows: not when AUTOEQSTUDIO_NO_MESSAGE_BOX is set to anything but "" (the tests' copies: a box
/// nobody clicks would hold them).
pub fn failed_start_box_wanted(no_message_box: Option<&str>) -> bool {
    no_message_box.is_none_or(str::is_empty)
}

/// The box of a failed start, shown until it is closed (start.py: MessageBoxW with no owner window); Ok(false) when
/// AUTOEQSTUDIO_NO_MESSAGE_BOX holds it back. While the tests' guard is on it shows only on a desktop of its own.
pub fn failed_start_box(error: &str, log: &Path) -> io::Result<bool> {
    if !failed_start_box_wanted(std::env::var("AUTOEQSTUDIO_NO_MESSAGE_BOX").ok().as_deref()) {
        return Ok(false);
    }
    may_show_here("the box of a failed start")?;
    let text = HSTRING::from(failed_start_words(error, log));
    // SAFETY: plain call; it returns once the box is closed.
    unsafe { MessageBoxW(None, &text, &HSTRING::from(FAILED_START_TITLE), FAILED_START_STYLE) };
    Ok(true)
}

// ---------------------------------------------------------------- the taskbar flash

/// How a window's taskbar button flashes when a picture arrives while you are in another program (Qt's
/// QApplication.alert(window) with no time, as 1.7.17's tracer asks it: the button only, FLASHW_TRAY, 10 times at
/// the caret's blink time, 250 ms when Windows gives none; Qt 6's qwindowswindow.cpp, from memory). Windows leaves the
/// button lit until the window is used.
pub fn flash_info(hwnd: isize, blink_ms: u32) -> FLASHWINFO {
    let timeout = if blink_ms == 0 || blink_ms == u32::MAX { 250 } else { blink_ms };
    FLASHWINFO {
        cbSize: size_of::<FLASHWINFO>() as u32,
        hwnd: HWND(hwnd as *mut _),
        dwFlags: FLASHW_TRAY,
        uCount: 10,
        dwTimeout: timeout,
    }
}

/// The taskbar button of a window (its handle, as a number) flashed. While the tests' guard is on, only a window of a
/// thread on a desktop of its own.
pub fn flash(hwnd: isize) -> io::Result<()> {
    may_show_if("a taskbar button's flash", || window_on_a_desktop_of_its_own(hwnd))?;
    // SAFETY: plain calls; Windows checks the window handle itself.
    unsafe {
        let info = flash_info(hwnd, GetCaretBlinkTime());
        let _ = FlashWindowEx(&info);
    }
    Ok(())
}
