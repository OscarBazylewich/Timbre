//! The tray menu's frame in the page's colours. Windows draws a menu's frame itself: a 1 px border in its own grey
//! (#a0a0a0, measured on Windows 11 build 26300, also in dark mode) round the background that MENUINFO gives. So
//! while the tray thread shows its menu, a hook on that thread (WH_CBT) sees the menu's window being made (class
//! "#32768") and takes over its frame painting (WM_NCPAINT, and WM_PRINT, which Windows' menu animation and the
//! pictures use): --line for the border, --menu inside. On Windows 11 it also asks Windows' compositor for rounded
//! corners and the same border colour (DwmSetWindowAttribute; Windows 10 answers no, and keeps square corners).

use std::cell::{Cell, RefCell};

use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DWMWA_BORDER_COLOR, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DwmSetWindowAttribute,
};
use windows::Win32::Graphics::Gdi::{
    CreateSolidBrush, DeleteObject, ExcludeClipRect, FillRect, FrameRect, GetWindowDC, HDC, HGDIOBJ, MapWindowPoints,
    ReleaseDC,
};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::WindowsAndMessaging::{
    CBT_CREATEWNDW, CallNextHookEx, CallWindowProcW, GWLP_WNDPROC, GetClientRect, GetWindowRect, HCBT_CREATEWND, HHOOK,
    PRF_NONCLIENT, SetWindowLongPtrW, SetWindowsHookExW, UnhookWindowsHookEx, WH_CBT, WM_CREATE, WM_NCDESTROY,
    WM_NCPAINT, WM_PRINT, WNDPROC,
};

use super::theme::Rgb;

/// What happened to the last menu window's frame, for the checks.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Report {
    pub subclassed: bool,
    pub dwm_corners: Option<bool>,
    pub dwm_border: Option<bool>,
    pub frames_painted: u32,
}

thread_local! {
    static COLOURS: Cell<Option<(Rgb, Rgb)>> = const { Cell::new(None) };
    /// (menu window, its own window procedure)
    static ORIGINAL: RefCell<Vec<(isize, isize)>> = const { RefCell::new(Vec::new()) };
    static REPORT: Cell<Report> = Cell::new(Report::default());
}

pub fn last_report() -> Report {
    REPORT.with(|r| r.get())
}

fn update(f: impl FnOnce(&mut Report)) {
    REPORT.with(|r| {
        let mut v = r.get();
        f(&mut v);
        r.set(v);
    });
}

/// The hook, while a menu is shown; dropped after TrackPopupMenuEx returns.
pub struct Hook(HHOOK);

impl Hook {
    /// Watches this thread's new windows until dropped; the menu's frame gets `menu` inside and `line` round it.
    pub fn install(menu: Rgb, line: Rgb) -> Option<Hook> {
        COLOURS.with(|c| c.set(Some((menu, line))));
        REPORT.with(|r| r.set(Report::default()));
        unsafe { SetWindowsHookExW(WH_CBT, Some(cbt), None, GetCurrentThreadId()) }.ok().map(Hook)
    }
}

impl Drop for Hook {
    fn drop(&mut self) {
        let _ = unsafe { UnhookWindowsHookEx(self.0) };
    }
}

/// Whether a window being made is a menu's: its class given as the atom 0x8000 or as "#32768".
fn is_menu_class(class: windows::core::PCWSTR) -> bool {
    let raw = class.0 as usize;
    if raw <= 0xFFFF {
        return raw == 0x8000;
    }
    unsafe { class.to_string() }.is_ok_and(|s| s == "#32768")
}

unsafe extern "system" fn cbt(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HCBT_CREATEWND as i32 {
        let created = unsafe { &*(lparam.0 as *const CBT_CREATEWNDW) };
        let class = unsafe { (*created.lpcs).lpszClass };
        if is_menu_class(class) {
            let hwnd = HWND(wparam.0 as *mut _);
            let ours: unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT = frame_proc;
            let own = unsafe { SetWindowLongPtrW(hwnd, GWLP_WNDPROC, ours as usize as isize) };
            if own != 0 {
                ORIGINAL.with(|o| o.borrow_mut().push((hwnd.0 as isize, own)));
                update(|r| r.subclassed = true);
            }
        }
    }
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

fn original(hwnd: HWND) -> WNDPROC {
    let own = ORIGINAL.with(|o| o.borrow().iter().find(|(h, _)| *h == hwnd.0 as isize).map(|(_, p)| *p));
    own.and_then(|p| unsafe { std::mem::transmute::<isize, WNDPROC>(p) })
}

/// The non-client part of the menu window in `hdc` (window coordinates): --menu, with a 1 px --line round it.
fn paint_frame(hwnd: HWND, hdc: HDC) {
    let Some((menu, line)) = COLOURS.with(|c| c.get()) else { return };
    let mut outer = RECT::default();
    let mut client = RECT::default();
    if unsafe { GetWindowRect(hwnd, &mut outer) }.is_err() || unsafe { GetClientRect(hwnd, &mut client) }.is_err() {
        return;
    }
    // (the client area in window coordinates: where the items are, left alone)
    let mut corners = [POINT { x: client.left, y: client.top }, POINT { x: client.right, y: client.bottom }];
    unsafe { MapWindowPoints(Some(hwnd), None, &mut corners) };
    let inner = RECT {
        left: corners[0].x - outer.left,
        top: corners[0].y - outer.top,
        right: corners[1].x - outer.left,
        bottom: corners[1].y - outer.top,
    };
    let whole = RECT { left: 0, top: 0, right: outer.right - outer.left, bottom: outer.bottom - outer.top };
    unsafe {
        let saved = windows::Win32::Graphics::Gdi::SaveDC(hdc);
        ExcludeClipRect(hdc, inner.left, inner.top, inner.right, inner.bottom);
        let back = CreateSolidBrush(COLORREF(menu.colorref()));
        let edge = CreateSolidBrush(COLORREF(line.colorref()));
        FillRect(hdc, &whole, back);
        FrameRect(hdc, &whole, edge);
        let _ = DeleteObject(HGDIOBJ(back.0));
        let _ = DeleteObject(HGDIOBJ(edge.0));
        let _ = windows::Win32::Graphics::Gdi::RestoreDC(hdc, saved);
    }
    update(|r| r.frames_painted += 1);
}

/// Windows 11's rounded corners and border colour for the menu window; whether Windows took each.
fn ask_compositor(hwnd: HWND) {
    let Some((_, line)) = COLOURS.with(|c| c.get()) else { return };
    let corners = DWMWCP_ROUND;
    let border = COLORREF(line.colorref());
    let c = unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            (&corners as *const windows::Win32::Graphics::Dwm::DWM_WINDOW_CORNER_PREFERENCE).cast(),
            size_of_val(&corners) as u32,
        )
    };
    let b = unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR,
            (&border as *const COLORREF).cast(),
            size_of_val(&border) as u32,
        )
    };
    update(|r| {
        r.dwm_corners = Some(c.is_ok());
        r.dwm_border = Some(b.is_ok());
    });
}

unsafe extern "system" fn frame_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let own = original(hwnd);
    match msg {
        WM_CREATE => {
            let r = unsafe { CallWindowProcW(own, hwnd, msg, wparam, lparam) };
            ask_compositor(hwnd);
            r
        }
        WM_NCPAINT => {
            let dc = unsafe { GetWindowDC(Some(hwnd)) };
            paint_frame(hwnd, dc);
            unsafe { ReleaseDC(Some(hwnd), dc) };
            LRESULT(0)
        }
        WM_PRINT => {
            let r = unsafe { CallWindowProcW(own, hwnd, msg, wparam, lparam) };
            if lparam.0 as i32 & PRF_NONCLIENT != 0 {
                paint_frame(hwnd, HDC(wparam.0 as *mut _));
            }
            r
        }
        WM_NCDESTROY => {
            ORIGINAL.with(|o| o.borrow_mut().retain(|(h, _)| *h != hwnd.0 as isize));
            if let Some(p) = own {
                unsafe { SetWindowLongPtrW(hwnd, GWLP_WNDPROC, p as usize as isize) };
            }
            unsafe { CallWindowProcW(own, hwnd, msg, wparam, lparam) }
        }
        _ => unsafe { CallWindowProcW(own, hwnd, msg, wparam, lparam) },
    }
}
