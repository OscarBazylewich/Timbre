//! The tray, with no web view anywhere (spike S7): a thread of its own with a hidden window (top-level, so Windows'
//! "TaskbarCreated" reaches it when Explorer starts again), the notification area icon on it (Shell_NotifyIconW,
//! NOTIFYICON_VERSION_4, 1.7.17's icon id 0), the two hotkeys on the same window (RegisterHotKey, WM_HOTKEY), the
//! balloons, and the menu: Windows' own popup menu whose items are drawn in the demos' look (draw.rs) and whose frame
//! is painted in the page's colours (frame.rs). The app talks to it through `Tray`'s calls; what happens comes back
//! as `Event`s on a channel. It never waits on the app.
//!
//! The thread draws per monitor (DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, set for the thread, so the order in which
//! the program and Tauri start can't make the menu blurry: measured, spike S7).
//!
//! While the tests' guard is on, the tray starts only on a Windows desktop of its own (`Config::desktop`), where the
//! checks' stand-in taskbar takes Windows' calls: nothing reaches your taskbar, notifications or focus.

mod draw;
mod font;
mod frame;
pub mod icon;
pub mod menu;
pub mod theme;
pub mod words;

use std::cell::{Cell, RefCell};
use std::io;
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Instant;

use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, ClientToScreen, CreateCompatibleDC, CreateDIBSection, CreateSolidBrush,
    DIB_RGB_COLORS, DeleteDC, DeleteObject, HBRUSH, HDC, HGDIOBJ, MONITOR_DEFAULTTONEAREST, MonitorFromPoint,
    SelectObject, WindowFromDC,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::StationsAndDesktops::{HDESK, SetThreadDesktop};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Controls::{DRAWITEMSTRUCT, MEASUREITEMSTRUCT, ODS_SELECTED};
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetAwarenessFromDpiAwarenessContext, GetDpiForMonitor, GetDpiForWindow,
    GetSystemMetricsForDpi, GetThreadDpiAwarenessContext, MDT_EFFECTIVE_DPI, SetThreadDpiAwarenessContext,
};
use windows::Win32::UI::Shell::{
    NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_SHOWTIP, NIF_TIP, NIIF_LARGE_ICON, NIIF_USER, NIM_ADD, NIM_DELETE, NIM_MODIFY,
    NIM_SETVERSION, NIN_SELECT, NOTIFY_ICON_DATA_FLAGS, NOTIFY_ICON_MESSAGE, NOTIFYICON_VERSION_4, NOTIFYICONDATAW,
    Shell_NotifyIconW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyIcon, DestroyMenu, DestroyWindow, DispatchMessageW,
    EnumThreadWindows, GetClassNameW, GetClientRect, GetMessageW, GetSystemMetrics, GetWindowRect, HICON, HMENU,
    InsertMenuItemW, IsWindowVisible, MENUINFO, MENUITEMINFOW, MFS_CHECKED, MFS_DEFAULT, MFS_DISABLED, MFT_OWNERDRAW,
    MFT_SEPARATOR, MIIM_DATA, MIIM_FTYPE, MIIM_ID, MIIM_STATE, MIIM_STRING, MIM_BACKGROUND, MIM_STYLE, MNS_NOCHECK,
    MSG, PostMessageW, PostQuitMessage, RegisterClassExW, RegisterWindowMessageW, SM_CXSMICON, SM_MENUDROPALIGNMENT,
    SetForegroundWindow, SetMenuInfo, TPM_LEFTALIGN, TPM_RETURNCMD, TPM_RIGHTALIGN, TPM_RIGHTBUTTON, TrackPopupMenuEx,
    TranslateMessage, WM_APP, WM_CONTEXTMENU, WM_DESTROY, WM_DRAWITEM, WM_HOTKEY, WM_MEASUREITEM, WM_NULL, WNDCLASSEXW,
    WS_EX_TOOLWINDOW, WS_POPUP,
};
use windows::core::{BOOL, HSTRING, PCWSTR, PWSTR};

use self::draw::{EDGE_TO_ROW, Look, Painter};
pub use self::font::POPPINS;
pub use self::frame::Report as FrameReport;
pub use self::icon::Assets;
pub use self::menu::{Action, Item, Kind, Playing, Profile, TrayState};
pub use self::theme::Mode;
pub use self::words::Level;
use crate::hotkey::{Hotkeys, OnWindow, Which};

/// The icon's messages to its window (NOTIFYICONDATAW's uCallbackMessage).
pub const WM_TRAY: u32 = WM_APP + 1;
const WM_STATE: u32 = WM_APP + 2;
const WM_BALLOON: u32 = WM_APP + 3;
const WM_STOP: u32 = WM_APP + 4;
const WM_RUN: u32 = WM_APP + 5;
/// NIN_KEYSELECT (NIN_SELECT | NINF_KEY): Enter or Space on the icon.
pub const NIN_KEYSELECT: u32 = NIN_SELECT | 1;
/// 1.7.17's balloon time (app.py tray_message: 4000 ms); Windows since Vista uses its own time instead.
pub const BALLOON_MS: u32 = 4000;
/// 1.7.17's icon id (Qt's): Windows 11 keeps your choice to show the icon by program and id.
pub const ICON_ID: u32 = 0;
/// The tray window's class (a hidden window: no one sees its name).
pub const TRAY_CLASS: &str = "AutoEQStudioTray";

#[derive(Clone, Debug)]
pub struct Config {
    /// The app's shown name (the program's, names.rs): the tooltip's first line, and the menu's Open and Exit.
    pub app_name: String,
    /// The menu's colours: None follows Windows (app mode, contrast themes) at each opening.
    pub mode: Option<Mode>,
    /// The icon's pictures (the program's, built in: `Assets::new`) and the menu's fonts.
    pub assets: Arc<Assets>,
    /// The Windows desktop the tray's thread goes on first (a handle, as a number): a test's desktop of its own.
    /// None: the program's own.
    pub desktop: Option<isize>,
}

/// What happened in the tray, for the app.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// The icon went in (NIM_ADD) and asked for version 4 (NIM_SETVERSION): whether Windows took each. Refused when
    /// no taskbar runs yet (a start with Windows): it goes in at "TaskbarCreated".
    Added { ok: bool, version_ok: bool, tray_dpi: u32, per_monitor_v2: bool, icon_px: i32 },
    /// A click on the icon, or Enter or Space on it: the window in front.
    Open,
    /// A menu item chosen.
    Chosen(Action),
    /// The menu closed with nothing chosen.
    MenuClosed,
    /// The menu opened: how many items, its scale and colours.
    MenuOpening { items: usize, scale: f32, mode: &'static str },
    /// The first item of a menu was drawn: how long after the right-click, the font, and how long opening it took
    /// (ms; once per tray).
    Drawn { ms_after_click: f64, font: &'static str, fonts_ms: f64, fallback_why: Option<String>, inset: f32 },
    /// The menu closed: what its frame got (frame.rs), Windows' own room from the outer edge to the first item
    /// (above it and left of it, when a paint of the menu's own window measured it), and the pixels added.
    Frame { report: FrameReport, gap_top: i32, edge_left: Option<i32>, pad: f32 },
    /// A hotkey pressed (WM_HOTKEY on the tray's window).
    Hotkey(Which),
    /// Explorer started again ("TaskbarCreated"): the icon put back.
    Readded { ok: bool },
    /// A change sent to Windows ("state", "balloon"): whether Windows took it.
    Notified { what: &'static str, ok: bool },
    /// The icon taken out, the hotkeys let go, the thread ended.
    Stopped { deleted: bool },
}

type Job = Box<dyn FnOnce(&mut Hotkeys<OnWindow>) + Send>;

struct Shared {
    state: TrayState,
    balloon: Option<(String, String)>,
    mode: Option<Mode>,
    jobs: Vec<Job>,
}

fn lock(shared: &Mutex<Shared>) -> std::sync::MutexGuard<'_, Shared> {
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The app's handle on the tray thread. Dropping it stops the tray.
pub struct Tray {
    hwnd: isize,
    thread_id: u32,
    shared: Arc<Mutex<Shared>>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Tray {
    /// Starts the tray's thread; returns once its window exists and its icon was asked for. Refused without the
    /// icon's pictures (a tray of no icon), and while the tests' guard is on unless the thread is on a desktop of its
    /// own.
    pub fn start(cfg: Config, state: TrayState, events: Sender<Event>) -> io::Result<Tray> {
        if !cfg.assets.has_icons() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "the tray has no icon pictures: the program gives G5's (rust\\app\\icons), built in",
            ));
        }
        let shared = Arc::new(Mutex::new(Shared { state, balloon: None, mode: cfg.mode, jobs: Vec::new() }));
        let (made_tx, made_rx) = std::sync::mpsc::channel::<io::Result<(isize, u32)>>();
        let for_thread = shared.clone();
        let thread =
            std::thread::Builder::new().name("tray".into()).spawn(move || run(cfg, for_thread, events, made_tx))?;
        let made = made_rx.recv().map_err(|e| io::Error::other(e.to_string())).and_then(|r| r);
        match made {
            Ok((hwnd, thread_id)) => Ok(Tray { hwnd, thread_id, shared, thread: Some(thread) }),
            Err(e) => {
                let _ = thread.join();
                Err(e)
            }
        }
    }

    /// A message to the tray's window; false when the window is gone.
    fn post(&self, msg: u32) -> bool {
        // SAFETY: plain call; a window that is gone makes it fail.
        unsafe { PostMessageW(Some(HWND(self.hwnd as *mut _)), msg, WPARAM(0), LPARAM(0)) }.is_ok()
    }

    /// The icon, tooltip and menu follow this state (the menu from its next opening).
    pub fn set_state(&self, state: TrayState) {
        lock(&self.shared).state = state;
        self.post(WM_STATE);
    }

    /// A balloon: Windows shows it as a notification of the app's (its AppUserModelID).
    pub fn balloon(&self, title: &str, text: &str) {
        lock(&self.shared).balloon = Some((title.into(), text.into()));
        self.post(WM_BALLOON);
    }

    /// The menu's colours from its next opening on (None: Windows').
    pub fn set_mode(&self, mode: Option<Mode>) {
        lock(&self.shared).mode = mode;
    }

    /// `f` run on the tray's thread with the two hotkeys, which live on the tray's window (start at launch, change from
    /// Settings, retry at each poll, release at quit); its answer. None when the tray has stopped.
    pub fn hotkeys<R: Send + 'static>(
        &self,
        f: impl FnOnce(&mut Hotkeys<OnWindow>) -> R + Send + 'static,
    ) -> Option<R> {
        let (tx, rx) = std::sync::mpsc::channel();
        lock(&self.shared).jobs.push(Box::new(move |h| {
            let _ = tx.send(f(h));
        }));
        if !self.post(WM_RUN) {
            // (no thread to run it: dropped, so the answer below is None rather than a wait for ever)
            lock(&self.shared).jobs.clear();
        }
        rx.recv().ok()
    }

    /// The tray window's handle, as a number.
    pub fn hwnd(&self) -> isize {
        self.hwnd
    }

    /// The menu window ("#32768") the tray shows now, as a number: None when no menu shows. For the checks, which
    /// read it back and press keys in it.
    pub fn menu_window(&self) -> Option<isize> {
        menu_window(self.thread_id)
    }

    /// The icon taken out, the hotkeys let go, the thread ended.
    pub fn stop(mut self) {
        self.stop_now();
    }

    fn stop_now(&mut self) {
        if let Some(t) = self.thread.take()
            && self.post(WM_STOP)
        {
            let _ = t.join();
        }
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        self.stop_now();
    }
}

/// One menu item drawn as the menu draws it, into a picture of its own (no window: nothing shows), at a scale (the
/// monitor's DPI / 96): (width, height, RGBA rows from the top). For the checks of the look.
pub fn item_picture(
    assets: &Assets,
    item: &Item,
    mode: Mode,
    scale: f32,
    hot: bool,
) -> io::Result<(u32, u32, Vec<u8>)> {
    let painter = Painter::new(&assets.font_files()).map_err(|e| crate::win::io_error(&e))?;
    let (w, h) = painter.measure(item, scale, 0.0);
    let colours = theme::colours(mode);
    let look =
        Look { hot, colours, scale, contrast: mode == Mode::Contrast, inset: 0.0, pad_top: 0.0, pad_bottom: 0.0 };
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w as i32,
            biHeight: -(h as i32),
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut bits = std::ptr::null_mut();
    // SAFETY: a picture of this program's own, selected into a memory DC while it is drawn, then read and freed.
    unsafe {
        let dib =
            CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut bits, None, 0).map_err(|e| crate::win::io_error(&e))?;
        let dc = CreateCompatibleDC(None);
        let old = SelectObject(dc, HGDIOBJ(dib.0));
        let drawn = painter.draw(dc, RECT { left: 0, top: 0, right: w as i32, bottom: h as i32 }, item, &look);
        let mut rgba = std::slice::from_raw_parts(bits.cast::<u8>(), (w * h * 4) as usize).to_vec();
        SelectObject(dc, old);
        let _ = DeleteDC(dc);
        let _ = DeleteObject(HGDIOBJ(dib.0));
        drawn.map_err(|e| crate::win::io_error(&e))?;
        for p in rgba.as_chunks_mut::<4>().0 {
            p.swap(0, 2);
            p[3] = 255;
        }
        Ok((w, h, rgba))
    }
}

/// The font the menu draws with from these assets: its family, and why Poppins couldn't be used, if so.
pub fn item_fonts(assets: &Assets) -> (&'static str, Option<String>) {
    match font::Fonts::open(&assets.font_files()) {
        Ok(f) => (f.family, f.fallback_why),
        Err(e) => ("", Some(e.message())),
    }
}

/// What the tray thread keeps between messages.
struct Ctx {
    cfg: Config,
    shared: Arc<Mutex<Shared>>,
    events: Sender<Event>,
    hwnd: HWND,
    taskbar_created: u32,
    icon_on: HICON,
    icon_off: HICON,
    balloon_icon: HICON,
    /// The tip and icon now, for NIM_MODIFY and a re-add after Explorer restarts.
    tip: String,
    on: bool,
    painter: Option<Painter>,
    /// The menu being shown: its items and how they are drawn.
    items: Vec<Item>,
    look: Option<Look>,
    clicked: Option<Instant>,
    drawn_told: bool,
    hotkeys: Hotkeys<OnWindow>,
}

thread_local! {
    static CTX: RefCell<Option<Ctx>> = const { RefCell::new(None) };
    /// Windows' own room from the menu's outer edge to its first item (its 1 px border and 2 px margin, measured on
    /// Windows 11 build 26300 at 125 %), measured again at each menu's first item.
    static GAP: Cell<i32> = const { Cell::new(3) };
    /// The last measured room left of an item.
    static EDGE_LEFT: Cell<Option<i32>> = const { Cell::new(None) };
    /// A menu shows now: a right-click that reaches the thread inside its loop opens no second one (it would take the
    /// first one's items, and Windows refuses a second menu anyway).
    static SHOWING: Cell<bool> = const { Cell::new(false) };
}

/// Pixels above the first item and below the last, so a row sits the page's 6 px (1 px border, 5 px padding) from
/// the menu's edge.
fn pad(scale: f32) -> f32 {
    ((EDGE_TO_ROW * scale).round() - GAP.with(Cell::get) as f32).max(0.0)
}

fn ms_since(t: Instant) -> f64 {
    (t.elapsed().as_secs_f64() * 1000.0 * 10.0).round() / 10.0
}

fn data(ctx: &Ctx, flags: NOTIFY_ICON_DATA_FLAGS) -> NOTIFYICONDATAW {
    let mut nid = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: ctx.hwnd,
        uID: ICON_ID,
        uFlags: flags,
        uCallbackMessage: WM_TRAY,
        hIcon: if ctx.on { ctx.icon_on } else { ctx.icon_off },
        ..Default::default()
    };
    words::fill(&mut nid.szTip, &words::cut(&ctx.tip, words::TIP_UNITS));
    nid
}

fn shell(message: NOTIFY_ICON_MESSAGE, nid: &NOTIFYICONDATAW) -> bool {
    // SAFETY: `nid` is a whole NOTIFYICONDATAW that lives across the call.
    unsafe { Shell_NotifyIconW(message, nid) }.as_bool()
}

/// NIM_ADD, then NIM_SETVERSION 4 (the messages carry the icon's id and the click's point).
fn add(ctx: &Ctx) -> (bool, bool) {
    // (NIF_SHOWTIP: with version 4 Windows shows the plain tooltip only when asked)
    let ok = shell(NIM_ADD, &data(ctx, NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP));
    let mut v = data(ctx, NOTIFY_ICON_DATA_FLAGS(0));
    v.Anonymous.uVersion = NOTIFYICON_VERSION_4;
    (ok, shell(NIM_SETVERSION, &v))
}

fn send(ctx: &Ctx, event: Event) {
    let _ = ctx.events.send(event);
}

fn with_ctx<R>(f: impl FnOnce(&mut Ctx) -> R) -> Option<R> {
    CTX.with(|c| c.try_borrow_mut().ok().and_then(|mut b| b.as_mut().map(f)))
}

/// The tray window's class, registered once per program (a second registration fails and the first one serves).
fn register_class(instance: windows::Win32::Foundation::HINSTANCE, class: &HSTRING) {
    let wc = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as u32,
        lpfnWndProc: Some(wndproc),
        hInstance: instance,
        lpszClassName: PCWSTR(class.as_ptr()),
        ..Default::default()
    };
    // SAFETY: `wc` and the class name live across the call.
    unsafe { RegisterClassExW(&wc) };
}

fn run(cfg: Config, shared: Arc<Mutex<Shared>>, events: Sender<Event>, made: Sender<io::Result<(isize, u32)>>) {
    if let Some(desk) = cfg.desktop {
        // SAFETY: plain call; it fails on a thread that has windows already, and this one has none.
        if let Err(e) = unsafe { SetThreadDesktop(HDESK(desk as *mut _)) } {
            let _ = made.send(Err(crate::win::io_error(&e)));
            return;
        }
    }
    if let Err(e) = crate::system::may_show_here("the tray icon") {
        let _ = made.send(Err(e));
        return;
    }
    // SAFETY: plain call, for this thread only.
    unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    let class = HSTRING::from(TRAY_CLASS);
    // SAFETY: plain call.
    let instance = unsafe { GetModuleHandleW(PCWSTR::null()) }.map(|m| m.into()).unwrap_or_default();
    register_class(instance, &class);
    // SAFETY: plain call; the class and the title live across it.
    let made_window = unsafe {
        CreateWindowExW(
            WS_EX_TOOLWINDOW,
            &class,
            &HSTRING::from(cfg.app_name.as_str()),
            WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(instance),
            None,
        )
    };
    let hwnd = match made_window {
        Ok(h) => h,
        Err(e) => {
            let _ = made.send(Err(crate::win::io_error(&e)));
            return;
        }
    };
    // SAFETY: plain calls on the window just made.
    let dpi = unsafe { GetDpiForWindow(hwnd) };
    let small = unsafe { GetSystemMetricsForDpi(SM_CXSMICON, dpi) }.max(16);
    // (the balloon's icon at 256 px, as 1.7.17's Qt hands Windows its icon's largest picture (measured, spike S7); the
    // notification makes it smaller)
    let large = 256;
    let icon = |size: i32, on: bool| icon::hicon(&cfg.assets, size as u32, on).unwrap_or_default();
    let state = lock(&shared).state.clone();
    let ctx = Ctx {
        tip: state.tooltip(&cfg.app_name),
        on: state.icon_on(),
        // SAFETY: plain call.
        taskbar_created: unsafe { RegisterWindowMessageW(&HSTRING::from("TaskbarCreated")) },
        icon_on: icon(small, true),
        icon_off: icon(small, false),
        balloon_icon: icon(large, true),
        hwnd,
        cfg,
        shared,
        events,
        painter: None,
        items: Vec::new(),
        look: None,
        clicked: None,
        drawn_told: false,
        hotkeys: Hotkeys::new(OnWindow(hwnd)),
    };
    let (ok, version_ok) = add(&ctx);
    // SAFETY: plain calls.
    let v2 = unsafe { GetAwarenessFromDpiAwarenessContext(GetThreadDpiAwarenessContext()) }.0 == 2;
    send(&ctx, Event::Added { ok, version_ok, tray_dpi: dpi, per_monitor_v2: v2, icon_px: small });
    CTX.with(|c| *c.borrow_mut() = Some(ctx));
    // SAFETY: plain call.
    let _ = made.send(Ok((hwnd.0 as isize, unsafe { GetCurrentThreadId() })));
    let mut msg = MSG::default();
    // SAFETY: the usual message loop of this thread.
    while unsafe { GetMessageW(&mut msg, None, 0, 0) }.as_bool() {
        unsafe {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    if let Some(ctx) = CTX.with(|c| c.borrow_mut().take()) {
        for icon in [ctx.icon_on, ctx.icon_off, ctx.balloon_icon] {
            if !icon.is_invalid() {
                // SAFETY: icons this thread made and nothing else holds.
                let _ = unsafe { DestroyIcon(icon) };
            }
        }
    }
}

/// The menu window (#32768) a thread shows now.
fn menu_window(thread_id: u32) -> Option<isize> {
    unsafe extern "system" fn each(hwnd: HWND, l: LPARAM) -> BOOL {
        let mut buf = [0u16; 16];
        let n = unsafe { GetClassNameW(hwnd, &mut buf) } as usize;
        if String::from_utf16_lossy(&buf[..n]) == "#32768" && unsafe { IsWindowVisible(hwnd) }.as_bool() {
            unsafe { *(l.0 as *mut isize) = hwnd.0 as isize };
            return BOOL(0);
        }
        BOOL(1)
    }
    let mut found = 0isize;
    // SAFETY: `found` lives across the call, which `each` writes into.
    let _ = unsafe { EnumThreadWindows(thread_id, Some(each), LPARAM(&mut found as *mut isize as isize)) };
    (found != 0).then_some(found)
}

/// The scale of the monitor at a point (its DPI / 96).
fn scale_at(x: i32, y: i32) -> f32 {
    // SAFETY: plain calls.
    let monitor = unsafe { MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST) };
    let (mut dx, mut dy) = (96u32, 96u32);
    let _ = unsafe { GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dx, &mut dy) };
    dx as f32 / 96.0
}

fn build_menu(items: &[Item], back: HBRUSH) -> windows::core::Result<HMENU> {
    // SAFETY: plain calls; each item's words live across the call that copies them.
    let menu = unsafe { CreatePopupMenu() }?;
    for (i, item) in items.iter().enumerate() {
        let mut text: Vec<u16> = item.reader_text().encode_utf16().chain([0]).collect();
        let mut ftype = MFT_OWNERDRAW;
        if item.kind == Kind::Separator {
            ftype |= MFT_SEPARATOR;
        }
        let mut state = Default::default();
        if item.default {
            state |= MFS_DEFAULT;
        }
        if item.ticked {
            state |= MFS_CHECKED;
        }
        if matches!(item.kind, Kind::Heading | Kind::Note) {
            state |= MFS_DISABLED;
        }
        let mii = MENUITEMINFOW {
            cbSize: size_of::<MENUITEMINFOW>() as u32,
            fMask: MIIM_FTYPE | MIIM_ID | MIIM_STATE | MIIM_DATA | MIIM_STRING,
            fType: ftype,
            fState: state,
            wID: item.id,
            dwItemData: i,
            // (kept by Windows with the item: the words a screen reader reads, and the keys' first letters)
            dwTypeData: PWSTR(text.as_mut_ptr()),
            cch: (text.len() - 1) as u32,
            ..Default::default()
        };
        unsafe { InsertMenuItemW(menu, i as u32, true, &mii) }?;
    }
    let info = MENUINFO {
        cbSize: size_of::<MENUINFO>() as u32,
        fMask: MIM_BACKGROUND | MIM_STYLE,
        // (owner-drawn items need no room for Windows' own check marks)
        dwStyle: MNS_NOCHECK,
        hbrBack: back,
        ..Default::default()
    };
    unsafe { SetMenuInfo(menu, &info) }?;
    Ok(menu)
}

/// The menu at the click's point, until an item is chosen or it closes.
fn show_menu(hwnd: HWND, x: i32, y: i32) {
    if SHOWING.with(Cell::get) {
        return;
    }
    let prepared = with_ctx(|ctx| {
        let shared = lock(&ctx.shared);
        let mode = shared.mode.unwrap_or_else(|| theme::windows_mode(&crate::registry::Windows));
        let items = menu::items(&shared.state, &ctx.cfg.app_name);
        drop(shared);
        if ctx.painter.is_none() {
            ctx.painter = Painter::new(&ctx.cfg.assets.font_files()).ok();
        }
        let colours = theme::colours(mode);
        let scale = scale_at(x, y);
        ctx.look = Some(Look {
            hot: false,
            colours,
            scale,
            contrast: mode == Mode::Contrast,
            inset: 0.0,
            pad_top: 0.0,
            pad_bottom: 0.0,
        });
        ctx.items = items.clone();
        ctx.clicked = Some(Instant::now());
        ctx.drawn_told = false;
        send(ctx, Event::MenuOpening { items: items.len(), scale, mode: mode.name() });
        (items, colours)
    });
    let Some((items, colours)) = prepared else { return };
    // SAFETY: plain calls; the brush and the menu are freed below, after the menu closed.
    let back = unsafe { CreateSolidBrush(COLORREF(colours.menu.colorref())) };
    let Ok(menu) = build_menu(&items, back) else {
        let _ = unsafe { DeleteObject(HGDIOBJ(back.0)) };
        return;
    };
    // (a tray menu closes when you click elsewhere only if its window is the foreground one: Windows lets the app
    // take the foreground for its own icon's click; then WM_NULL, so a second click opens it again: Microsoft's
    // TrackPopupMenu notes)
    let _ = unsafe { SetForegroundWindow(hwnd) };
    let align = if unsafe { GetSystemMetrics(SM_MENUDROPALIGNMENT) } != 0 { TPM_RIGHTALIGN } else { TPM_LEFTALIGN };
    // (no borrow of CTX here: Windows calls WM_MEASUREITEM and WM_DRAWITEM from inside)
    let hook = frame::Hook::install(colours.menu, colours.line);
    SHOWING.with(|s| s.set(true));
    let id = unsafe { TrackPopupMenuEx(menu, (TPM_RETURNCMD | TPM_RIGHTBUTTON | align).0, x, y, hwnd, None) }.0 as u32;
    SHOWING.with(|s| s.set(false));
    drop(hook);
    unsafe {
        let _ = PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0));
        let _ = DestroyMenu(menu);
        let _ = DeleteObject(HGDIOBJ(back.0));
    }
    with_ctx(|ctx| {
        let action = menu::action_of(&ctx.items, id);
        ctx.items.clear();
        let scale = ctx.look.map(|l| l.scale).unwrap_or(1.0);
        let (gap_top, edge_left) = (GAP.with(Cell::get), EDGE_LEFT.with(Cell::get));
        send(ctx, Event::Frame { report: frame::last_report(), gap_top, edge_left, pad: pad(scale) });
        send(ctx, action.map(Event::Chosen).unwrap_or(Event::MenuClosed));
    });
}

fn measure(lparam: LPARAM) -> bool {
    // SAFETY: Windows hands WM_MEASUREITEM a MEASUREITEMSTRUCT to fill.
    let mis = unsafe { &mut *(lparam.0 as *mut MEASUREITEMSTRUCT) };
    with_ctx(|ctx| {
        let (Some(p), Some(look)) = (&ctx.painter, &ctx.look) else { return false };
        let Some(item) = ctx.items.get(mis.itemData) else { return false };
        let ends = usize::from(mis.itemData == 0) + usize::from(mis.itemData + 1 == ctx.items.len());
        let (w, h) = p.measure(item, look.scale, pad(look.scale) * ends as f32);
        mis.itemWidth = w;
        mis.itemHeight = h;
        true
    })
    .unwrap_or(false)
}

/// Pixels from the menu window's outer left and top edges to an item's, when the DC is the menu window's own.
fn edge_to_item(hdc: HDC, item: &RECT) -> Option<(i32, i32)> {
    // SAFETY: plain calls with values that live across them.
    unsafe {
        let window = WindowFromDC(hdc);
        if window.is_invalid() {
            return None;
        }
        let mut outer = RECT::default();
        let mut client = RECT::default();
        GetWindowRect(window, &mut outer).ok()?;
        GetClientRect(window, &mut client).ok()?;
        let mut p = POINT { x: item.left, y: item.top };
        ClientToScreen(window, &mut p).as_bool().then_some((p.x - outer.left, p.y - outer.top))
    }
}

fn draw(lparam: LPARAM) -> bool {
    // SAFETY: Windows hands WM_DRAWITEM a DRAWITEMSTRUCT.
    let dis = unsafe { &*(lparam.0 as *const DRAWITEMSTRUCT) };
    with_ctx(|ctx| {
        let Some(mut look) = ctx.look else { return false };
        let Some(item) = ctx.items.get(dis.itemData) else { return false };
        // (the menu's own margin, made up to the page's 6 px from the outer edge to a row)
        if let Some((left, top)) = edge_to_item(dis.hDC, &dis.rcItem) {
            EDGE_LEFT.with(|e| e.set(Some(left)));
            look.inset = (EDGE_TO_ROW * look.scale - left as f32).max(0.0).round();
            if dis.itemID == ctx.items.first().map(|i| i.id).unwrap_or(u32::MAX) && dis.itemData == 0 {
                GAP.with(|g| g.set(top));
            }
            if let Some(l) = ctx.look.as_mut() {
                l.inset = look.inset;
            }
        }
        let last = ctx.items.len().saturating_sub(1);
        look.pad_top = if dis.itemData == 0 { pad(look.scale) } else { 0.0 };
        look.pad_bottom = if dis.itemData == last { pad(look.scale) } else { 0.0 };
        look.hot = (dis.itemState.0 & ODS_SELECTED.0) != 0;
        let Some(p) = &ctx.painter else { return false };
        let ok = p.draw(dis.hDC, dis.rcItem, item, &look).is_ok();
        if !ctx.drawn_told {
            ctx.drawn_told = true;
            let fonts = p.fonts();
            let event = Event::Drawn {
                ms_after_click: ctx.clicked.map(ms_since).unwrap_or(0.0),
                font: fonts.family,
                fonts_ms: (fonts.ms * 10.0).round() / 10.0,
                fallback_why: fonts.fallback_why.clone(),
                inset: look.inset,
            };
            send(ctx, event);
        }
        ok
    })
    .unwrap_or(false)
}

fn on_state() {
    with_ctx(|ctx| {
        let state = lock(&ctx.shared).state.clone();
        ctx.tip = state.tooltip(&ctx.cfg.app_name);
        ctx.on = state.icon_on();
        let ok = shell(NIM_MODIFY, &data(ctx, NIF_ICON | NIF_TIP | NIF_SHOWTIP));
        send(ctx, Event::Notified { what: "state", ok });
    });
}

fn on_balloon() {
    with_ctx(|ctx| {
        let Some((title, text)) = lock(&ctx.shared).balloon.take() else { return };
        let mut nid = data(ctx, NIF_INFO | NIF_SHOWTIP);
        words::fill(&mut nid.szInfoTitle, &words::cut(&title, words::TITLE_UNITS));
        words::fill(&mut nid.szInfo, &words::cut(&text, words::INFO_UNITS));
        nid.Anonymous.uTimeout = BALLOON_MS;
        nid.dwInfoFlags = NIIF_USER | NIIF_LARGE_ICON;
        nid.hBalloonIcon = ctx.balloon_icon;
        let ok = shell(NIM_MODIFY, &nid);
        send(ctx, Event::Notified { what: "balloon", ok });
    });
}

/// The hotkey jobs asked for so far, run on this thread.
fn run_jobs(ctx: &mut Ctx) {
    let jobs = std::mem::take(&mut lock(&ctx.shared).jobs);
    for job in jobs {
        job(&mut ctx.hotkeys);
    }
}

fn on_stop(hwnd: HWND) {
    with_ctx(|ctx| {
        // (jobs asked for just before the stop still run, so no caller waits for an answer that never comes)
        run_jobs(ctx);
        ctx.hotkeys.release();
        let deleted = shell(NIM_DELETE, &data(ctx, NOTIFY_ICON_DATA_FLAGS(0)));
        send(ctx, Event::Stopped { deleted });
    });
    // SAFETY: the tray's own window, on its own thread.
    let _ = unsafe { DestroyWindow(hwnd) };
}

extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_TRAY => {
            // (version 4: the event in the low word, the point in wparam)
            let event = (lparam.0 & 0xFFFF) as u32;
            let (x, y) = ((wparam.0 & 0xFFFF) as i16 as i32, ((wparam.0 >> 16) & 0xFFFF) as i16 as i32);
            match event {
                NIN_SELECT | NIN_KEYSELECT => {
                    with_ctx(|ctx| send(ctx, Event::Open));
                }
                WM_CONTEXTMENU => show_menu(hwnd, x, y),
                _ => {}
            }
            LRESULT(0)
        }
        WM_MEASUREITEM if measure(lparam) => LRESULT(1),
        WM_DRAWITEM if draw(lparam) => LRESULT(1),
        WM_HOTKEY => {
            if let Some(which) = Which::of_id(wparam.0) {
                with_ctx(|ctx| send(ctx, Event::Hotkey(which)));
            }
            LRESULT(0)
        }
        WM_STATE => {
            on_state();
            LRESULT(0)
        }
        WM_BALLOON => {
            on_balloon();
            LRESULT(0)
        }
        WM_RUN => {
            with_ctx(run_jobs);
            LRESULT(0)
        }
        WM_STOP => {
            on_stop(hwnd);
            LRESULT(0)
        }
        WM_DESTROY => {
            // SAFETY: plain call: this thread's loop ends.
            unsafe { PostQuitMessage(0) };
            LRESULT(0)
        }
        _ => {
            let readd = with_ctx(|ctx| {
                if msg == ctx.taskbar_created && msg != 0 {
                    let (ok, _) = add(ctx);
                    send(ctx, Event::Readded { ok });
                    true
                } else {
                    false
                }
            });
            if readd == Some(true) {
                return LRESULT(0);
            }
            // SAFETY: Windows' own handling of every other message.
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
    }
}
