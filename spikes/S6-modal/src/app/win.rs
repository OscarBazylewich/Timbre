//! Windows' side of the test build: what Windows says of a window (owner, taking input, shown, minimized, frame,
//! taskbar style), a window's owner changed after it was made, the active window and the window with the keyboard
//! (the keyboard given and taken), a watch on each window (its shows and hides counted, the keys it gets while it waits
//! dropped), and keys posted to the web view's own windows as Windows delivers them.

use std::sync::{Mutex, OnceLock};
use std::time::Instant;

use windows::Win32::Foundation::{HANDLE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute};
use windows::Win32::Graphics::Gdi::ClientToScreen;
use windows::Win32::System::StationsAndDesktops::{
    CloseDesktop, DESKTOP_CONTROL_FLAGS, DESKTOP_READOBJECTS, GetThreadDesktop, GetUserObjectInformationW,
    OpenInputDesktop, UOI_NAME,
};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    EnableWindow, GetActiveWindow, GetFocus, IsWindowEnabled, MAPVK_VK_TO_VSC, MapVirtualKeyW, SetActiveWindow,
    SetFocus,
};
use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumChildWindows, GA_ROOT, GUITHREADINFO, GW_HWNDNEXT, GW_HWNDPREV, GW_OWNER, GWL_EXSTYLE, GWL_STYLE,
    GWLP_HWNDPARENT, GetAncestor, GetClassNameW, GetClientRect, GetCursorPos, GetGUIThreadInfo, GetWindow,
    GetWindowLongPtrW, GetWindowRect, GetWindowThreadProcessId, IsIconic, IsWindowVisible, IsZoomed, MINMAXINFO,
    PostMessageW, SWP_HIDEWINDOW, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SWP_SHOWWINDOW, SendMessageW,
    SetWindowLongPtrW, SetWindowPos, WA_INACTIVE, WINDOWPOS, WM_ACTIVATE, WM_CHAR, WM_DEADCHAR, WM_GETMINMAXINFO,
    WM_KEYDOWN, WM_KEYUP, WM_SYSCHAR, WM_SYSDEADCHAR, WM_SYSKEYDOWN, WM_SYSKEYUP, WM_WINDOWPOSCHANGED, WS_EX_APPWINDOW,
    WS_EX_TOOLWINDOW, WS_MAXIMIZEBOX, WS_MINIMIZEBOX, WindowFromPoint,
};
use windows::core::BOOL;

use crate::rules::Rect;

/// The program's clock for the counts below: set at the program's start.
pub static STARTED: OnceLock<Instant> = OnceLock::new();

pub fn ms() -> f64 {
    STARTED.get().map_or(0.0, |s| s.elapsed().as_secs_f64() * 1000.0)
}

/// A window handle as a number, so it can cross threads (HWND can't).
pub fn raw(h: HWND) -> isize {
    h.0 as isize
}

pub fn hwnd(raw: isize) -> HWND {
    HWND(raw as *mut _)
}

pub fn owner(h: HWND) -> Option<HWND> {
    unsafe { GetWindow(h, GW_OWNER) }.ok().filter(|o| !o.is_invalid())
}

/// Gives a window that Windows already made another owner (or none): the same call Qt makes to change a window's
/// transient parent (from memory: qwindowswindow.cpp, updateTransientParent). Windows then keeps it above that owner,
/// hides it when that owner is minimized and destroys it with that owner. Call on the window's own thread.
pub fn set_owner(h: HWND, owner: Option<HWND>) {
    unsafe { SetWindowLongPtrW(h, GWLP_HWNDPARENT, owner.map_or(0, raw)) };
}

/// The window's own taskbar styles: WS_EX_APPWINDOW gives a window a taskbar button even when it has an owner;
/// WS_EX_TOOLWINDOW takes it away; else a window has one only when it has no owner (Microsoft's "The Taskbar").
pub fn taskbar_styles(h: HWND) -> (bool, bool) {
    let ex = unsafe { GetWindowLongPtrW(h, GWL_EXSTYLE) } as u32;
    (ex & WS_EX_APPWINDOW.0 != 0, ex & WS_EX_TOOLWINDOW.0 != 0)
}

/// Whether Windows gives the window a taskbar button, by that rule.
pub fn has_taskbar_button(h: HWND) -> bool {
    let (app, tool) = taskbar_styles(h);
    app || (!tool && owner(h).is_none())
}

/// Whether its title bar has Windows' minimize and maximize buttons (WS_MINIMIZEBOX, WS_MAXIMIZEBOX; without them
/// Windows also greys Minimize and Maximize in the window menu).
pub fn title_bar_buttons(h: HWND) -> (bool, bool) {
    let style = unsafe { GetWindowLongPtrW(h, GWL_STYLE) } as u32;
    (style & WS_MINIMIZEBOX.0 != 0, style & WS_MAXIMIZEBOX.0 != 0)
}

/// How many of `windows` are above `h` in Windows' order of top-level windows (0: the highest of them).
pub fn z_rank(h: HWND, windows: &[isize]) -> usize {
    let (mut at, mut above) = (h, 0);
    while let Ok(prev) = unsafe { GetWindow(at, GW_HWNDPREV) } {
        if prev.is_invalid() {
            break;
        }
        above += usize::from(windows.contains(&raw(prev)));
        at = prev;
    }
    above
}

/// Puts a window right under `above` in Windows' order, without activating it or moving it.
pub fn place_below(h: HWND, above: HWND) {
    let _ = unsafe { SetWindowPos(h, Some(above), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) };
}

fn rect_of(r: RECT) -> Rect {
    Rect { x: r.left, y: r.top, w: r.right - r.left, h: r.bottom - r.top }
}

/// The whole window's rectangle (Windows 11's invisible resize borders included).
pub fn window_rect(h: HWND) -> Rect {
    let mut r = RECT::default();
    let _ = unsafe { GetWindowRect(h, &mut r) };
    rect_of(r)
}

/// The frame that shows: the window less its invisible resize borders (DWM's extended frame bounds).
pub fn frame(h: HWND) -> Rect {
    let mut r = RECT::default();
    let got = unsafe {
        DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, (&mut r as *mut RECT).cast(), size_of::<RECT>() as u32)
    };
    if got.is_ok() && r.right > r.left { rect_of(r) } else { window_rect(h) }
}

/// The smallest size the person can drag the window's frame to (the minimum track size that Windows asks the window
/// for with WM_GETMINMAXINFO as the person sizes it), as the size of the window's inside, physical pixels.
pub fn smallest_inside(h: HWND) -> (i32, i32) {
    let mut mmi = MINMAXINFO::default();
    unsafe { SendMessageW(h, WM_GETMINMAXINFO, None, Some(LPARAM(&mut mmi as *mut MINMAXINFO as isize))) };
    let (whole, inside) = (window_rect(h), client_size(h));
    (mmi.ptMinTrackSize.x - (whole.w - inside.0), mmi.ptMinTrackSize.y - (whole.h - inside.1))
}

pub fn client_size(h: HWND) -> (i32, i32) {
    let mut r = RECT::default();
    let _ = unsafe { GetClientRect(h, &mut r) };
    (r.right - r.left, r.bottom - r.top)
}

/// Moves a window (its whole rectangle's top-left), without activating it or changing its size or place in the order.
pub fn move_to(h: HWND, x: i32, y: i32) {
    let _ = unsafe { SetWindowPos(h, None, x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE) };
}

pub fn shown(h: HWND) -> bool {
    unsafe { IsWindowVisible(h) }.as_bool()
}

pub fn enabled(h: HWND) -> bool {
    unsafe { IsWindowEnabled(h) }.as_bool()
}

/// Windows' own way to make a window take input or wait (what Windows' dialogs do to their owner).
pub fn enable(h: HWND, on: bool) {
    let _ = unsafe { EnableWindow(h, on) };
}

pub fn minimized(h: HWND) -> bool {
    unsafe { IsIconic(h) }.as_bool()
}

pub fn maximized(h: HWND) -> bool {
    unsafe { IsZoomed(h) }.as_bool()
}

pub fn thread_of(h: HWND) -> u32 {
    unsafe { GetWindowThreadProcessId(h, None) }
}

fn gui(thread: u32) -> Option<GUITHREADINFO> {
    let mut gi = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
    unsafe { GetGUIThreadInfo(thread, &mut gi) }.ok().map(|_| gi)
}

/// The active window of a thread's input state (the program's windows are all made on one thread).
pub fn active_of(thread: u32) -> Option<HWND> {
    gui(thread).map(|g| g.hwndActive).filter(|h| !h.is_invalid())
}

/// The window that has the keyboard in a thread's input state: where Windows sends a key typed now.
pub fn keyboard_of(thread: u32) -> Option<HWND> {
    gui(thread).map(|g| g.hwndFocus).filter(|h| !h.is_invalid())
}

/// The active window of the calling thread's input state. The program's windows and their web views share one: a
/// web view's windows belong to the browser's thread, and Windows joins the input of a child window's thread to its
/// parent's.
pub fn active() -> Option<HWND> {
    Some(unsafe { GetActiveWindow() }).filter(|h| !h.is_invalid())
}

/// The window that has the keyboard in the calling thread's input state (a web view's window included).
pub fn keyboard() -> Option<HWND> {
    Some(unsafe { GetFocus() }).filter(|h| !h.is_invalid())
}

/// Gives the keyboard to a window of the calling thread's input state, or to none. With none, Windows sends a key
/// typed then to the active window itself, as WM_SYSKEYDOWN and WM_SYSKEYUP (Microsoft's WM_SYSKEYDOWN page). Windows'
/// own SetFocus sends no input (unlike Tauri's set_focus). Call on the window thread.
pub fn give_keyboard(to: Option<HWND>) {
    let _ = unsafe { SetFocus(to) };
}

/// The top-level window a window is inside (the web view's windows are children of the program's window, across
/// processes).
pub fn root(h: HWND) -> HWND {
    unsafe { GetAncestor(h, GA_ROOT) }
}

/// Where the person's pointer is on the screen, physical pixels.
pub fn pointer() -> Option<(i32, i32)> {
    let mut p = POINT::default();
    unsafe { GetCursorPos(&mut p) }.ok().map(|()| (p.x, p.y))
}

/// The top-level window at a point of the screen, as Windows finds it for the pointer (WindowFromPoint, which passes
/// over hidden and disabled windows).
pub fn window_at(at: (i32, i32)) -> Option<HWND> {
    Some(unsafe { WindowFromPoint(POINT { x: at.0, y: at.1 }) }).filter(|h| !h.is_invalid()).map(root)
}

/// A point of a window's inside (physical pixels from its inside's top-left) on the screen.
pub fn on_screen(h: HWND, at: (i32, i32)) -> (i32, i32) {
    let mut p = POINT { x: at.0, y: at.1 };
    let _ = unsafe { ClientToScreen(h, &mut p) };
    (p.x, p.y)
}

/// The first of `windows` below `h` in Windows' order of top-level windows that is shown, takes input and isn't
/// minimized: the window Windows itself would activate when `h` hides.
pub fn next_below(h: HWND, windows: &[isize]) -> Option<isize> {
    let mut at = h;
    while let Ok(next) = unsafe { GetWindow(at, GW_HWNDNEXT) } {
        if next.is_invalid() {
            break;
        }
        if windows.contains(&raw(next)) && shown(next) && enabled(next) && !minimized(next) {
            return Some(raw(next));
        }
        at = next;
    }
    None
}

pub fn class_name(h: HWND) -> String {
    let mut buf = [0u16; 128];
    let n = unsafe { GetClassNameW(h, &mut buf) } as usize;
    String::from_utf16_lossy(&buf[..n])
}

/// The first window of a class inside `top` (at any depth).
pub fn find_child(top: HWND, class: &str) -> Option<HWND> {
    struct Look<'a> {
        class: &'a str,
        found: Option<HWND>,
    }
    unsafe extern "system" fn each(h: HWND, l: LPARAM) -> BOOL {
        let look = unsafe { &mut *(l.0 as *mut Look<'_>) };
        if class_name(h) == look.class {
            look.found = Some(h);
            return BOOL(0);
        }
        BOOL(1)
    }
    let mut look = Look { class, found: None };
    let _ = unsafe { EnumChildWindows(Some(top), Some(each), LPARAM(&mut look as *mut Look<'_> as isize)) };
    look.found
}

/// Makes a window of the calling thread its active window (the program's windows only, never another program's;
/// it sends no input, unlike Tauri's set_focus, which can press Alt: tao 0.38.0 window.rs, force_window_active).
/// Call on the window's own thread.
pub fn activate(h: HWND) {
    let _ = unsafe { SetActiveWindow(h) };
}

pub fn post(h: HWND, msg: u32, w: usize, l: isize) -> bool {
    unsafe { PostMessageW(Some(h), msg, WPARAM(w), LPARAM(l)) }.is_ok()
}

/// A key message's lParam as Windows makes it: repeat count 1, the scan code, the key down before (bit 30: a held
/// key's repeat, or a release) and a release (bit 31).
pub fn key_lparam(vk: u16, repeat: bool, released: bool) -> isize {
    let scan = unsafe { MapVirtualKeyW(vk as u32, MAPVK_VK_TO_VSC) } & 0xFF;
    let mut l: u32 = 1 | (scan << 16);
    if repeat || released {
        l |= 1 << 30;
    }
    if released {
        l |= 1 << 31;
    }
    l as isize
}

/// A key pressed, held for `repeats` repeats and let go, posted to the window with the keyboard (S2: the browser
/// thread's focus window, where Windows sends a key; WebView2's AcceleratorKeyPressed and the page both see it).
pub fn press(keyboard: HWND, vk: u16, repeats: u32) -> bool {
    post(keyboard, WM_KEYDOWN, vk as usize, key_lparam(vk, false, false))
        && (0..repeats).all(|_| post(keyboard, WM_KEYDOWN, vk as usize, key_lparam(vk, true, false)))
        && post(keyboard, WM_KEYUP, vk as usize, key_lparam(vk, false, true))
}

/// A key pressed and let go when no window has the keyboard, posted as Windows then sends it: to the active window, as
/// WM_SYSKEYDOWN and WM_SYSKEYUP, with Alt held in the context code (bit 29) when `alt` (Microsoft's WM_SYSKEYDOWN
/// page).
pub fn press_with_no_keyboard(active: HWND, vk: u16, alt: bool) -> bool {
    let alt = if alt { 1 << 29 } else { 0 };
    post(active, WM_SYSKEYDOWN, vk as usize, key_lparam(vk, false, false) | alt)
        && post(active, WM_SYSKEYUP, vk as usize, key_lparam(vk, false, true) | alt)
}

/// Text typed into the window with the keyboard, one WM_CHAR per UTF-16 unit.
pub fn type_text(keyboard: HWND, text: &str) -> bool {
    text.encode_utf16().all(|u| post(keyboard, WM_CHAR, u as usize, 1))
}

/// Each window's shows and hides as Windows carried them out (WM_WINDOWPOSCHANGED with SWP_SHOWWINDOW or
/// SWP_HIDEWINDOW): a hide and a show again flash a window on the screen. Also how often it became the active window
/// (WM_ACTIVATE), a moment's activation included, and the keys it dropped while it waited.
#[derive(Clone, Copy, Debug, Default)]
pub struct Shows {
    pub shows: u32,
    pub hides: u32,
    pub activations: u32,
    pub keys_dropped: u32,
    pub first_show_ms: Option<f64>,
}

/// The messages of a key that Windows sends to a window itself (no web view of it has the keyboard).
const KEY_MESSAGES: [u32; 8] =
    [WM_KEYDOWN, WM_KEYUP, WM_CHAR, WM_DEADCHAR, WM_SYSKEYDOWN, WM_SYSKEYUP, WM_SYSCHAR, WM_SYSDEADCHAR];

static SHOWS: Mutex<Vec<(isize, Shows)>> = Mutex::new(Vec::new());

pub fn shows_of(h: HWND) -> Shows {
    SHOWS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
        .find(|(k, _)| *k == raw(h))
        .map(|(_, s)| *s)
        .unwrap_or_default()
}

/// Counts a window's shows, hides and activations, and drops the keys Windows sends to it while it waits: a window
/// that waits takes no key (with no window holding the keyboard, Windows sends a key to the active window itself, and
/// tao passes Alt, F10 and Alt+F4 on to Windows' default handling: tao 0.38.0 keyboard.rs).
unsafe extern "system" fn watch_proc(h: HWND, msg: u32, w: WPARAM, l: LPARAM, _id: usize, _data: usize) -> LRESULT {
    let (mut show, mut hide, mut active) = (false, false, false);
    let dropped = KEY_MESSAGES.contains(&msg) && !enabled(h);
    if msg == WM_WINDOWPOSCHANGED && l.0 != 0 {
        let flags = unsafe { (*(l.0 as *const WINDOWPOS)).flags };
        (show, hide) = (flags.contains(SWP_SHOWWINDOW), flags.contains(SWP_HIDEWINDOW));
    } else if msg == WM_ACTIVATE {
        active = (w.0 & 0xFFFF) as u32 != WA_INACTIVE;
    }
    if show || hide || active || dropped {
        let mut all = SHOWS.lock().unwrap_or_else(|e| e.into_inner());
        let at = ms();
        let i = all.iter().position(|(k, _)| *k == raw(h)).unwrap_or_else(|| {
            all.push((raw(h), Shows::default()));
            all.len() - 1
        });
        let s = &mut all[i].1;
        s.shows += u32::from(show);
        s.hides += u32::from(hide);
        s.activations += u32::from(active);
        s.keys_dropped += u32::from(dropped && (msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN));
        if show && s.first_show_ms.is_none() {
            s.first_show_ms = Some(at);
        }
    }
    if dropped {
        return LRESULT(0);
    }
    unsafe { DefSubclassProc(h, msg, w, l) }
}

/// Starts watching a window: its shows, hides and activations counted, the keys Windows sends it while it waits
/// dropped. Call on the window's own thread.
pub fn watch(h: HWND) -> bool {
    unsafe { SetWindowSubclass(h, Some(watch_proc), 0x5336, 0) }.as_bool()
}

fn object_name(handle: HANDLE) -> String {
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

/// The desktop this thread's windows are made on, and the one that gets the person's keys and mouse (only read).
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

/// On a desktop of its own: not "Default" and not the one that gets the person's keys. Only there may the test build
/// post keys or ask Windows for anything that could reach the person's screen.
pub fn on_own_desktop() -> bool {
    let (mine, input) = desktops();
    !mine.is_empty() && !mine.eq_ignore_ascii_case("Default") && mine != input
}
