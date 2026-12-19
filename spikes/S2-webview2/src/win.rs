//! Windows' side: which desktop this runs on, the windows of the web view, Windows' settings read (never set), and
//! key and mouse messages posted to the web view's own window (no focus needed: a posted message goes to one
//! window, not to whatever has the keyboard).

use serde_json::{Value, json};
use windows::Win32::Foundation::{HANDLE, HWND, LPARAM, RECT, WPARAM};
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
use windows::Win32::System::StationsAndDesktops::{
    DESKTOP_CONTROL_FLAGS, DESKTOP_READOBJECTS, GetThreadDesktop, GetUserObjectInformationW, OpenInputDesktop, UOI_NAME,
};
use windows::Win32::System::Threading::{GetCurrentProcessId, GetCurrentThreadId};
use windows::Win32::UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::BOOL;

fn object_name(handle: HANDLE) -> String {
    let mut buf = [0u16; 256];
    let mut needed = 0u32;
    let ok = unsafe {
        GetUserObjectInformationW(
            handle,
            UOI_NAME,
            Some(buf.as_mut_ptr().cast()),
            (buf.len() * 2) as u32,
            Some(&mut needed),
        )
    };
    match ok {
        Ok(()) => String::from_utf16_lossy(&buf[..buf.iter().position(|&c| c == 0).unwrap_or(0)]),
        Err(e) => format!("(unknown: {})", e.message()),
    }
}

/// The desktop this thread's windows are made on, and the desktop that gets the person's keys and mouse. When the
/// two differ, nothing of this program can show on the owner's screen or take the focus.
pub fn desktops() -> (String, String) {
    let mine = unsafe { GetThreadDesktop(GetCurrentThreadId()) }.map(|d| object_name(HANDLE(d.0))).unwrap_or_default();
    // (only the name is read: DESKTOP_READOBJECTS, no switch, no hook)
    let input = match unsafe { OpenInputDesktop(DESKTOP_CONTROL_FLAGS(0), false, DESKTOP_READOBJECTS) } {
        Ok(d) => {
            let name = object_name(HANDLE(d.0));
            let _ = unsafe { windows::Win32::System::StationsAndDesktops::CloseDesktop(d) };
            name
        }
        Err(e) => format!("(not readable: {})", e.message()),
    };
    (mine, input)
}

pub fn class_name(hwnd: HWND) -> String {
    let mut buf = [0u16; 128];
    let n = unsafe { GetClassNameW(hwnd, &mut buf) } as usize;
    String::from_utf16_lossy(&buf[..n])
}

fn window_text(hwnd: HWND) -> String {
    let mut buf = [0u16; 128];
    let n = unsafe { GetWindowTextW(hwnd, &mut buf) } as usize;
    String::from_utf16_lossy(&buf[..n])
}

/// One window under the program's window: its class, process and thread, whether it shows, its depth.
#[derive(Clone, Debug)]
pub struct Win {
    pub hwnd: HWND,
    pub class: String,
    pub pid: u32,
    pub tid: u32,
    pub depth: usize,
}

impl Win {
    pub fn json(&self) -> Value {
        let mut r = RECT::default();
        let _ = unsafe { GetWindowRect(self.hwnd, &mut r) };
        json!({
            "class": self.class,
            "text": window_text(self.hwnd),
            "depth": self.depth,
            "process": if self.pid == unsafe { GetCurrentProcessId() } { "this program" } else { "the web view's" },
            "shown": unsafe { IsWindowVisible(self.hwnd) }.as_bool(),
            "size": [r.right - r.left, r.bottom - r.top],
        })
    }
}

fn info(hwnd: HWND, depth: usize) -> Win {
    let mut pid = 0u32;
    let tid = unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    Win { hwnd, class: class_name(hwnd), pid, tid, depth }
}

/// Every window inside `top`, parents before their children.
pub fn tree(top: HWND) -> Vec<Win> {
    fn walk(parent: HWND, depth: usize, out: &mut Vec<Win>) {
        unsafe extern "system" fn each(hwnd: HWND, l: LPARAM) -> BOOL {
            let kids = unsafe { &mut *(l.0 as *mut Vec<HWND>) };
            kids.push(hwnd);
            BOOL(1)
        }
        let mut all: Vec<HWND> = Vec::new();
        let _ = unsafe { EnumChildWindows(Some(parent), Some(each), LPARAM(&mut all as *mut _ as isize)) };
        // (EnumChildWindows goes down every level: keep the direct children here, their own below)
        for h in all.into_iter().filter(|&h| unsafe { GetParent(h) }.ok() == Some(parent)) {
            out.push(info(h, depth));
            walk(h, depth + 1, out);
        }
    }
    let mut out = Vec::new();
    walk(top, 1, &mut out);
    out
}

fn system_flag(action: SYSTEM_PARAMETERS_INFO_ACTION) -> Option<bool> {
    let mut v = BOOL(0);
    unsafe {
        SystemParametersInfoW(action, 0, Some(&mut v as *mut BOOL as *mut _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0))
    }
    .ok()?;
    Some(v.as_bool())
}

/// Windows' settings that the page's media features stand for, read only: "Animation effects", a contrast theme on,
/// and the app mode (light or dark) as Tauri's tao reads it (the registry value; tao 0.38.0 dark_mode.rs).
pub fn settings() -> Value {
    let mut hc = HIGHCONTRASTW { cbSize: size_of::<HIGHCONTRASTW>() as u32, ..Default::default() };
    let contrast = unsafe {
        SystemParametersInfoW(
            SPI_GETHIGHCONTRAST,
            hc.cbSize,
            Some(&mut hc as *mut _ as *mut _),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    }
    .ok()
    .map(|_| hc.dwFlags.contains(HCF_HIGHCONTRASTON));
    let mut light = 0u32;
    let mut size = 4u32;
    let read = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            windows::core::w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"),
            windows::core::w!("AppsUseLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some(&mut light as *mut u32 as *mut _),
            Some(&mut size),
        )
    };
    json!({
        "animation_effects": system_flag(SPI_GETCLIENTAREAANIMATION),
        "contrast_theme": contrast,
        "apps_use_light_theme": if read.is_ok() { Some(light != 0) } else { None },
    })
}

/// The sound Windows plays when a menu pops up, if the sound scheme has one (read only). The checks that could open
/// a menu run only when this is empty: the "no sound" rule.
pub fn menu_popup_sound() -> Option<String> {
    let mut buf = [0u16; 260];
    let mut size = (buf.len() * 2) as u32;
    let read = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            windows::core::w!(r"AppEvents\Schemes\Apps\.Default\MenuPopup\.Current"),
            None,
            windows::Win32::System::Registry::RRF_RT_REG_SZ | windows::Win32::System::Registry::RRF_RT_REG_EXPAND_SZ,
            None,
            Some(buf.as_mut_ptr().cast()),
            Some(&mut size),
        )
    };
    if read.is_err() {
        return None;
    }
    let text = String::from_utf16_lossy(&buf[..buf.iter().position(|&c| c == 0).unwrap_or(0)]);
    Some(text)
}

pub fn post(hwnd: HWND, msg: u32, w: usize, l: isize) -> bool {
    unsafe { PostMessageW(Some(hwnd), msg, WPARAM(w), LPARAM(l)) }.is_ok()
}

pub fn send(hwnd: HWND, msg: u32, w: usize, l: isize) -> isize {
    unsafe { SendMessageW(hwnd, msg, Some(WPARAM(w)), Some(LPARAM(l))) }.0
}

/// A key message's lParam as Windows makes it: repeat count 1, the scan code, the extended-key bit, Alt held
/// (context code, bit 29), the key down before (bit 30, a repeat or a release), a release (bit 31).
pub fn key_lparam(vk: u16, released: bool, repeat: bool, alt: bool) -> isize {
    use windows::Win32::UI::Input::KeyboardAndMouse::{MAPVK_VK_TO_VSC, MapVirtualKeyW};
    let scan = unsafe { MapVirtualKeyW(vk as u32, MAPVK_VK_TO_VSC) } & 0xFF;
    // (the arrows, Home, End, Insert, Delete, Page Up and Page Down of the arrow block are "extended" keys)
    let extended = matches!(vk, 0x21..=0x28 | 0x2D | 0x2E);
    let mut l: u32 = 1 | (scan << 16);
    if extended {
        l |= 1 << 24;
    }
    if alt {
        l |= 1 << 29;
    }
    if repeat || released {
        l |= 1 << 30;
    }
    if released {
        l |= 1 << 31;
    }
    l as isize
}

/// Runs `f` with Windows' key state of the web view's input thread saying that `keys` are held (Ctrl, Alt…): a
/// posted key message carries no such state, and the browser asks Windows for it (GetKeyState). This thread
/// shares that thread's input state meanwhile (AttachThreadInput), both on the test build's own desktop.
pub fn with_keys_held<T>(thread: u32, keys: &[u16], f: impl FnOnce() -> T) -> (T, bool) {
    use windows::Win32::System::Threading::AttachThreadInput;
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyboardState, SetKeyboardState};
    let mut msg = MSG::default();
    // (a thread needs a message queue to share input state: this makes one)
    let _ = unsafe { PeekMessageW(&mut msg, None, 0, 0, PM_NOREMOVE) };
    let me = unsafe { GetCurrentThreadId() };
    let attached = unsafe { AttachThreadInput(me, thread, true) }.as_bool();
    let mut before = [0u8; 256];
    let _ = unsafe { GetKeyboardState(&mut before) };
    let mut held = before;
    for &k in keys {
        held[k as usize] |= 0x80;
    }
    let set = unsafe { SetKeyboardState(&held) }.is_ok();
    let out = f();
    let _ = unsafe { SetKeyboardState(&before) };
    if attached {
        let _ = unsafe { AttachThreadInput(me, thread, false) };
    }
    (out, attached && set)
}

/// The windows of class "#32768" (menus) on this program's desktop that show now, with their process.
pub fn menus_showing() -> Vec<(HWND, u32)> {
    unsafe extern "system" fn each(hwnd: HWND, l: LPARAM) -> BOOL {
        let out = unsafe { &mut *(l.0 as *mut Vec<(HWND, u32)>) };
        if class_name(hwnd) == "#32768" && unsafe { IsWindowVisible(hwnd) }.as_bool() {
            let mut pid = 0u32;
            unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
            out.push((hwnd, pid));
        }
        BOOL(1)
    }
    let mut out = Vec::new();
    if let Ok(d) = unsafe { GetThreadDesktop(GetCurrentThreadId()) } {
        let _ = unsafe {
            windows::Win32::System::StationsAndDesktops::EnumDesktopWindows(
                Some(d),
                Some(each),
                LPARAM(&mut out as *mut _ as isize),
            )
        };
    }
    out
}

/// The window that has the keyboard in a thread's input state: where Windows sends a key typed now.
pub fn focus_window(thread: u32) -> Option<HWND> {
    let mut gi = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
    unsafe { GetGUIThreadInfo(thread, &mut gi) }.ok()?;
    (!gi.hwndFocus.is_invalid()).then_some(gi.hwndFocus)
}

/// The window that has the keyboard in a thread's input state (GetGUIThreadInfo), and its class.
pub fn focus_of(thread: u32) -> Value {
    let mut gi = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
    if unsafe { GetGUIThreadInfo(thread, &mut gi) }.is_err() {
        return Value::Null;
    }
    json!({
        "focus": if gi.hwndFocus.is_invalid() { String::new() } else { class_name(gi.hwndFocus) },
        "active": if gi.hwndActive.is_invalid() { String::new() } else { class_name(gi.hwndActive) },
    })
}

/// A plain window of this thread (class "STATIC"), to take the activation from the program's window for a moment.
/// Made only on the test build's own desktop.
pub fn other_window() -> Option<HWND> {
    unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            windows::core::w!("STATIC"),
            windows::core::w!("S2 other"),
            WS_POPUP | WS_VISIBLE,
            0,
            0,
            200,
            100,
            None,
            None,
            None,
            None,
        )
    }
    .ok()
}

/// Makes `hwnd` the active window of this thread (SetActiveWindow: this thread's windows only, never another
/// program's, and nothing on another desktop).
pub fn activate(hwnd: HWND) {
    let _ = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::SetActiveWindow(hwnd) };
}

/// The window menu opened by the program itself, as 1.7.17's titlebar.py does (TrackPopupMenu on the system menu,
/// the chosen command returned, not carried out): a check that a menu can open on this desktop at all. Call on the
/// window's thread; the hooks refuse the menu's window, so nothing shows.
pub fn track_system_menu(hwnd: HWND) -> bool {
    unsafe {
        let menu = GetSystemMenu(hwnd, false);
        TrackPopupMenu(menu, TPM_RETURNCMD, 100, 100, None, hwnd, None).as_bool()
    }
}

pub fn destroy(hwnd: HWND) {
    let _ = unsafe { DestroyWindow(hwnd) };
}

pub fn style(hwnd: HWND) -> Value {
    let s = unsafe { GetWindowLongW(hwnd, GWL_STYLE) } as u32;
    json!({
        "system_menu": s & WS_SYSMENU.0 != 0,
        "caption": s & WS_CAPTION.0 == WS_CAPTION.0,
        "resize_frame": s & WS_THICKFRAME.0 != 0,
        "minimize_box": s & WS_MINIMIZEBOX.0 != 0,
        "maximize_box": s & WS_MAXIMIZEBOX.0 != 0,
    })
}
