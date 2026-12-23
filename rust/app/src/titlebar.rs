//! The title bars' parts that the page can't do itself (SH-TB-05 to 09; spikes\S2-webview2\DECISION.md, the Tauri
//! trial's main.rs):
//! - the window over the main window's Maximize button that tells Windows "this is the maximize button"
//!   (HTMAXBUTTON), which is what opens Windows 11's Snap layouts; it tells the page when the pointer is over it or
//!   presses it, so the button looks so (the `max-button` event), and a click maximizes or restores;
//! - the main window's own messages: a right-click on its title bar (WebView2's drag region passes WM_NCRBUTTONUP
//!   with HTCAPTION on) opens Windows' window menu; a press there (the right button, or the left as the move WebView2
//!   asks Windows for) tells every page (`pointer-pressed`), which then shows no focus ring;
//! - the main window's smallest height, which grows with the bars its page shows over the screens (SH-WN-01);
//! - every window's Alt+Space: WebView2 keeps it from Windows, so the window menu opens below the window's top-left.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicIsize, Ordering};

use tauri::{AppHandle, Emitter, Manager};
use webview2_com::AcceleratorKeyPressedEventHandler;
use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_KEY_EVENT_KIND, COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN, COREWEBVIEW2_PHYSICAL_KEY_STATUS,
    ICoreWebView2Controller,
};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    TME_LEAVE, TME_NONCLIENT, TRACKMOUSEEVENT, TrackMouseEvent, VK_SPACE,
};
use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, HTCAPTION, HTMAXBUTTON, HWND_TOP, IDC_ARROW, LWA_ALPHA, LoadCursorW, MINMAXINFO,
    RegisterClassW, SC_MOVE, SIZE_RESTORED, SWP_HIDEWINDOW, SWP_NOACTIVATE, SWP_SHOWWINDOW, SetLayeredWindowAttributes,
    SetWindowPos, WM_APP, WM_EXITSIZEMOVE, WM_GETMINMAXINFO, WM_NCHITTEST, WM_NCLBUTTONDBLCLK, WM_NCLBUTTONDOWN,
    WM_NCLBUTTONUP, WM_NCMOUSELEAVE, WM_NCMOUSEMOVE, WM_NCRBUTTONUP, WM_SIZE, WM_SYSCOMMAND, WNDCLASSW, WS_CHILD,
    WS_EX_LAYERED, WS_EX_NOREDIRECTIONBITMAP, WS_VISIBLE,
};
use windows::core::w;

use studio::windows::MaxButton;

use crate::{events, win};

static APP: OnceLock<AppHandle> = OnceLock::new();
/// Posted to the main window when it may be lower than its smallest height with the bars.
const GROW: u32 = WM_APP + 0x48;
/// The window over Maximize (0: none yet, or it went with the main window).
static OVERLAY: AtomicIsize = AtomicIsize::new(0);
static HOVER: AtomicBool = AtomicBool::new(false);
/// What the bars over the screens add to the main window's smallest height, in logical pixels.
static BARS: AtomicI32 = AtomicI32::new(0);
/// How high those bars are, in logical pixels.
static HIGH: AtomicI32 = AtomicI32::new(0);

/// The app, for the window procedures here (Windows calls them with no way to hand them anything).
pub fn set_app(app: &AppHandle) {
    let _ = APP.set(app.clone());
}

/// An event from a thread of its own: Tauri would otherwise run the pages' scripts inside the window procedure.
fn emit_later<S: serde::Serialize + Clone + Send + 'static>(event: &'static str, payload: S) {
    if let Some(app) = APP.get().cloned() {
        std::thread::spawn(move || {
            let _ = app.emit(event, payload);
        });
    }
}

/// A press on a title bar, told to every page: each forgets that the keys were in use (the focus ring's rule).
fn tell_pressed() {
    emit_later(events::POINTER_PRESSED, Option::<studio::windows::PointerPressed>::None);
}

fn toggle_maximize() {
    if let Some(w) = APP.get().and_then(|a| a.get_webview_window("main")) {
        let _ = if w.is_maximized().unwrap_or(false) { w.unmaximize() } else { w.maximize() };
        crate::windows::settle(&w.app_handle().clone());
    }
}

unsafe extern "system" fn overlay_proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_NCHITTEST => LRESULT(HTMAXBUTTON as isize),
        WM_NCMOUSEMOVE => {
            if !HOVER.swap(true, Ordering::Relaxed) {
                let mut t = TRACKMOUSEEVENT {
                    cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE | TME_NONCLIENT,
                    hwndTrack: h,
                    dwHoverTime: 0,
                };
                let _ = unsafe { TrackMouseEvent(&mut t) };
                emit_later(events::MAX_BUTTON, MaxButton::Over);
            }
            LRESULT(0)
        }
        WM_NCMOUSELEAVE => {
            HOVER.store(false, Ordering::Relaxed);
            emit_later(events::MAX_BUTTON, MaxButton::Out);
            LRESULT(0)
        }
        // (not to Windows' default handling: it would draw and track an old caption button of its own)
        WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK => {
            tell_pressed();
            emit_later(events::MAX_BUTTON, MaxButton::Down);
            LRESULT(0)
        }
        WM_NCLBUTTONUP => {
            emit_later(events::MAX_BUTTON, MaxButton::Over);
            toggle_maximize();
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(h, m, w, l) },
    }
}

/// Puts the window over Maximize at `r` (physical pixels from the main window's inside's top-left), made on first
/// use; a rectangle with no size hides it. Call on the window thread.
pub fn place_overlay(main: HWND, r: [i32; 4]) {
    let mut ov = win::hwnd(OVERLAY.load(Ordering::Relaxed));
    if ov.is_invalid() || win::root(ov) != main {
        let Ok(module) = (unsafe { GetModuleHandleW(None) }) else { return };
        let class = w!("AutoEQStudioMaximize");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(overlay_proc),
            hInstance: module.into(),
            hCursor: unsafe { LoadCursorW(None, IDC_ARROW) }.unwrap_or_default(),
            lpszClassName: class,
            ..Default::default()
        };
        // (again for each main window: a second registration of the class only fails)
        unsafe { RegisterClassW(&wc) };
        // (no picture of its own, as Windows Terminal's title bar window: the page's button shows through)
        let made = unsafe {
            CreateWindowExW(
                WS_EX_LAYERED | WS_EX_NOREDIRECTIONBITMAP,
                class,
                None,
                WS_CHILD | WS_VISIBLE,
                r[0],
                r[1],
                r[2],
                r[3],
                Some(main),
                None,
                Some(module.into()),
                None,
            )
        };
        let Ok(made) = made else { return };
        let _ = unsafe { SetLayeredWindowAttributes(made, Default::default(), 255, LWA_ALPHA) };
        OVERLAY.store(win::raw(made), Ordering::Relaxed);
        ov = made;
    }
    let shows = if r[2] > 0 && r[3] > 0 { SWP_SHOWWINDOW } else { SWP_HIDEWINDOW };
    let _ = unsafe { SetWindowPos(ov, Some(HWND_TOP), r[0], r[1], r[2], r[3], SWP_NOACTIVATE | shows) };
}

/// The bars over the screens are this `high`, and the main window's smallest height is `more` higher from now on (both
/// logical pixels); lower than it, the window grows. Call on the window thread.
pub fn room_for_bars(main: HWND, high: f64, more: f64) {
    HIGH.store(high.ceil().max(0.0) as i32, Ordering::Relaxed);
    BARS.store(more.ceil() as i32, Ordering::Relaxed);
    grow(main);
}

/// How high the bars over the screens are, in logical pixels (0: none shows).
pub fn bars_high() -> f64 {
    HIGH.load(Ordering::Relaxed).into()
}

/// The main window grows to its smallest height with the bars. Not while it is maximized or minimized, or in the hand:
/// it grows then as it is restored or let go (main_proc). (Windows holds only the person's own sizing to the smallest
/// size, never a size that a program sets or a restore brings back.)
fn grow(main: HWND) {
    if BARS.load(Ordering::Relaxed) == 0 || win::maximized(main) || win::minimized(main) || win::in_hand(main) {
        return;
    }
    let (inside, least) = (win::client_size(main), win::smallest_inside(main));
    if inside.1 < least.1 {
        let r = win::window_rect(main);
        win::size_to(main, r.w, r.h + least.1 - inside.1);
    }
}

/// The main window's own messages (its title bar is the page's): a right-click there opens the window menu at the
/// pointer, and is a press for the pages; so is the left press that starts Windows' move.
unsafe extern "system" fn main_proc(h: HWND, m: u32, w: WPARAM, l: LPARAM, _id: usize, _data: usize) -> LRESULT {
    match m {
        // (a right-click on the drag region: WebView2's window over it answers HTCAPTION and passes this on; not to
        // Windows' default handling, so no second menu can open)
        WM_NCRBUTTONUP if w.0 == HTCAPTION as usize => {
            tell_pressed();
            let (x, y) = ((l.0 & 0xFFFF) as i16 as i32, ((l.0 >> 16) & 0xFFFF) as i16 as i32);
            win::open_window_menu(h, (x, y));
            return LRESULT(0);
        }
        // (a left press on the drag region: the move asked for by the mouse on the title bar, SC_MOVE with HTCAPTION;
        // a move chosen with the keys has no HTCAPTION)
        WM_SYSCOMMAND if w.0 & 0xFFFF == (SC_MOVE | HTCAPTION) as usize => tell_pressed(),
        WM_GETMINMAXINFO if l.0 != 0 => {
            // (tao's own answer first: the smallest size without the bars)
            let done = unsafe { DefSubclassProc(h, m, w, l) };
            let dpi = unsafe { GetDpiForWindow(h) } as i32;
            unsafe { (*(l.0 as *mut MINMAXINFO)).ptMinTrackSize.y += BARS.load(Ordering::Relaxed) * dpi / 96 };
            return done;
        }
        // (posted, so that Windows ends its own step first)
        WM_SIZE if w.0 == SIZE_RESTORED as usize => {
            win::post(h, GROW, 0, 0);
        }
        WM_EXITSIZEMOVE => {
            win::post(h, GROW, 0, 0);
        }
        GROW => {
            grow(h);
            return LRESULT(0);
        }
        _ => {}
    }
    unsafe { DefSubclassProc(h, m, w, l) }
}

/// The main window's messages, as above, for a window just made: no bar shows yet. Call on the window thread.
pub fn watch_main(main: HWND) -> bool {
    HIGH.store(0, Ordering::Relaxed);
    BARS.store(0, Ordering::Relaxed);
    unsafe { SetWindowSubclass(main, Some(main_proc), 0x4154, 0) }.as_bool()
}

/// Alt+Space in a window's web view opens its window menu (WebView2 shows it to the program as a "system key down"
/// of Space with Alt, and gives Windows nothing: S2). The menu is opened by the window's watch (win.rs), outside
/// WebView2's event.
pub fn watch_keys(controller: &ICoreWebView2Controller, window: HWND) -> bool {
    let target = win::raw(window);
    let handler = AcceleratorKeyPressedEventHandler::create(Box::new(move |_, args| {
        if let Some(args) = args {
            let mut kind = COREWEBVIEW2_KEY_EVENT_KIND::default();
            let mut vk = 0u32;
            let mut status = COREWEBVIEW2_PHYSICAL_KEY_STATUS::default();
            unsafe {
                args.KeyEventKind(&mut kind)?;
                args.VirtualKey(&mut vk)?;
                args.PhysicalKeyStatus(&mut status)?;
            }
            // (a held key's repeats open nothing more: the menu is open)
            let first = !status.WasKeyDown.as_bool();
            if kind == COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN && vk == u32::from(VK_SPACE.0) && first {
                unsafe { args.SetHandled(true)? };
                win::post(win::hwnd(target), win::OPEN_MENU, 0, 0);
            }
        }
        Ok(())
    }));
    let mut token = 0i64;
    unsafe { controller.add_AcceleratorKeyPressed(&handler, &mut token) }.is_ok()
}
