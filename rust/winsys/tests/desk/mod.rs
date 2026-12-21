//! What the live checks of the tray, the taskbar flash and the menus share (spike S7's kit, in this test program): a
//! Windows desktop of the check's own (made, never switched to, so nothing reaches your screen, keys or mouse), a
//! stand-in taskbar on it (a desktop of its own has no Explorer, so Windows hands Shell_NotifyIconW's calls to this
//! window instead of a notification area: no icon, balloon or sound reaches you), and the menu read back from outside:
//! its items, the keys, a picture.
// (each test file takes the helpers it needs)
#![allow(dead_code)]

use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::{Duration, Instant, SystemTime};

use windows::Win32::Foundation::{GetLastError, HANDLE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC,
    DeleteObject, GetDC, GetDIBits, GetObjectW, HBITMAP, HGDIOBJ, ReleaseDC, SelectObject,
};
use windows::Win32::Storage::Xps::{PRINT_WINDOW_FLAGS, PrintWindow};
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::StationsAndDesktops::{
    CloseDesktop, CreateDesktopW, DESKTOP_CONTROL_FLAGS, GetProcessWindowStation, HDESK, SetThreadDesktop,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_MOUSE, MOUSEEVENTF_MOVE, MOUSEINPUT, SendInput,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, EnumWindows, GWL_EXSTYLE, GetForegroundWindow, GetIconInfo,
    GetMenuItemCount, GetMenuItemInfoW, GetMessageW, GetWindowLongPtrW, GetWindowRect, GetWindowThreadProcessId, HICON,
    HMENU, ICONINFO, MENUITEMINFOW, MIIM_FTYPE, MIIM_ID, MIIM_STATE, MIIM_STRING, MSG, PostMessageW, PostQuitMessage,
    RegisterClassExW, SendMessageW, TranslateMessage, WM_CLOSE, WM_COPYDATA, WM_KEYDOWN, WM_KEYUP, WNDCLASSEXW,
    WS_EX_LAYERED, WS_POPUP,
};
use windows::core::{BOOL, HSTRING, PCWSTR, PWSTR, w};

/// Shell_NotifyIconW's message to the taskbar (COPYDATASTRUCT.dwData 1), as Windows sends it: a signature, the NIM_
/// message, then NOTIFYICONDATAW with its handles in 32 bits (measured, spike S7; ReactOS's undocshell.h names it).
pub const TRAY_SIGNATURE: u32 = 0x3475_3423;
const MN_GETHMENU: u32 = 0x01E1;
// (GENERIC_ALL: the tray makes its windows and gets its messages there as on any desktop)
const DESKTOP_ALL: u32 = 0x1000_0000;
pub const VK_DOWN: u16 = 0x28;
pub const VK_RETURN: u16 = 0x0D;
pub const VK_ESCAPE: u16 = 0x1B;

/// A timed check's limit: these seconds times AUTOEQSTUDIO_TIME_FACTOR.
pub fn limit(s: f64) -> Duration {
    testkit::seconds(s)
}

fn object_name(handle: HANDLE) -> String {
    let mut buf = [0u16; 256];
    let mut needed = 0u32;
    let read = unsafe {
        windows::Win32::System::StationsAndDesktops::GetUserObjectInformationW(
            handle,
            windows::Win32::System::StationsAndDesktops::UOI_NAME,
            Some(buf.as_mut_ptr().cast()),
            (buf.len() * 2) as u32,
            Some(&mut needed),
        )
    };
    if read.is_err() {
        return String::new();
    }
    String::from_utf16_lossy(&buf[..buf.iter().position(|&c| c == 0).unwrap_or(0)])
}

/// A Windows desktop of the check's own: made, never switched to, closed at the end.
pub struct Desktop {
    pub name: String,
    handle: isize,
}

impl Desktop {
    /// Made, and checked: input sent from it is refused (so nothing a check sends from there reaches yours). None
    /// with the reason when Windows makes none here.
    pub fn new(tag: &str) -> Result<Desktop, String> {
        let nanos = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map(|d| d.subsec_nanos()).unwrap_or(0);
        let name = format!("aeq-winsys-{tag}-{}-{nanos}", std::process::id());
        let desk = unsafe {
            CreateDesktopW(
                &HSTRING::from(name.as_str()),
                PCWSTR::null(),
                None,
                DESKTOP_CONTROL_FLAGS(0),
                DESKTOP_ALL,
                None,
            )
        }
        .map_err(|e| format!("Windows made no desktop of the check's own here ({})", e.message()))?;
        let d = Desktop { name, handle: desk.0 as isize };
        let (sent, error) = d.on_it(|| {
            let nothing = INPUT {
                r#type: INPUT_MOUSE,
                Anonymous: INPUT_0 {
                    mi: MOUSEINPUT { dx: 0, dy: 0, mouseData: 0, dwFlags: MOUSEEVENTF_MOVE, time: 0, dwExtraInfo: 0 },
                },
            };
            let sent = unsafe { SendInput(&[nothing], size_of::<INPUT>() as i32) };
            (sent, unsafe { GetLastError() }.0)
        })?;
        if sent != 0 {
            return Err(format!("input from the check's desktop was not refused (sent {sent}, error {error})"));
        }
        Ok(d)
    }

    /// The handle, as a number (the tray's Config::desktop).
    pub fn raw(&self) -> isize {
        self.handle
    }

    fn handle(&self) -> HDESK {
        HDESK(self.handle as *mut c_void)
    }

    /// `f` on a new thread on this desktop (checked to be one of its own first); its answer.
    pub fn on_it<R: Send + 'static>(&self, f: impl FnOnce() -> R + Send + 'static) -> Result<R, String> {
        let raw = self.handle;
        std::thread::spawn(move || {
            unsafe { SetThreadDesktop(HDESK(raw as *mut c_void)) }
                .map_err(|e| format!("a thread on the check's desktop: {}", e.message()))?;
            if !winsys::system::on_a_desktop_of_its_own() {
                return Err(format!("the thread is not on a desktop of its own: {:?}", winsys::system::desktops()));
            }
            Ok(f())
        })
        .join()
        .map_err(|_| "the desktop's thread panicked".to_owned())?
    }
}

impl Drop for Desktop {
    fn drop(&mut self) {
        let _ = unsafe { CloseDesktop(self.handle()) };
    }
}

/// The window station's name ("WinSta0": yours).
pub fn station() -> String {
    unsafe { GetProcessWindowStation() }.map(|s| object_name(HANDLE(s.0))).unwrap_or_default()
}

/// What the stand-in taskbar received: one Shell_NotifyIconW call.
#[derive(Clone, Debug)]
pub struct Record {
    pub signature: u32,
    /// NIM_ADD 0, NIM_MODIFY 1, NIM_DELETE 2, NIM_SETVERSION 4.
    pub message: u32,
    pub hwnd: u32,
    pub uid: u32,
    pub flags: u32,
    pub callback: u32,
    pub tip: Vec<u16>,
    pub info: Vec<u16>,
    pub timeout_or_version: u32,
    pub info_title: Vec<u16>,
    pub info_flags: u32,
    pub guid: [u8; 16],
    /// The icons as the taskbar would draw them: (size in px, straight RGBA), read at once.
    pub icon: Option<(u32, Vec<u8>)>,
    pub balloon_icon: Option<(u32, Vec<u8>)>,
}

impl Record {
    pub fn tip_text(&self) -> String {
        String::from_utf16_lossy(&self.tip)
    }
    pub fn info_text(&self) -> String {
        String::from_utf16_lossy(&self.info)
    }
    pub fn title_text(&self) -> String {
        String::from_utf16_lossy(&self.info_title)
    }
}

fn u32_at(b: &[u8], at: usize) -> u32 {
    b.get(at..at + 4).map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]])).unwrap_or(0)
}

/// UTF-16 units of a fixed field, up to its NUL.
fn units_at(b: &[u8], at: usize, count: usize) -> Vec<u16> {
    let mut out = Vec::new();
    for i in 0..count {
        let u = b.get(at + 2 * i..at + 2 * i + 2).map(|s| u16::from_le_bytes([s[0], s[1]])).unwrap_or(0);
        if u == 0 {
            break;
        }
        out.push(u);
    }
    out
}

/// A bitmap's pixels as straight RGBA rows from the top.
fn dib_bits(bitmap: HBITMAP, w: u32, h: u32) -> Option<Vec<u8>> {
    let mut info = BITMAPINFO {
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
    let mut bgra = vec![0u8; (w * h * 4) as usize];
    let dc = unsafe { GetDC(None) };
    let lines = unsafe { GetDIBits(dc, bitmap, 0, h, Some(bgra.as_mut_ptr().cast()), &mut info, DIB_RGB_COLORS) };
    unsafe { ReleaseDC(None, dc) };
    if lines == 0 {
        return None;
    }
    for p in bgra.as_chunks_mut::<4>().0 {
        p.swap(0, 2);
    }
    Some(bgra)
}

/// An icon's picture: (size, straight RGBA rows from the top), or None.
pub fn icon_picture(value: u32) -> Option<(u32, Vec<u8>)> {
    if value == 0 {
        return None;
    }
    let icon = HICON(value as usize as *mut c_void);
    let mut info = ICONINFO::default();
    unsafe { GetIconInfo(icon, &mut info) }.ok()?;
    let read = (|| {
        let mut bm = BITMAP::default();
        let got = unsafe {
            GetObjectW(HGDIOBJ(info.hbmColor.0), size_of::<BITMAP>() as i32, Some((&mut bm as *mut BITMAP).cast()))
        };
        if got == 0 {
            return None;
        }
        let (w, h) = (bm.bmWidth as u32, bm.bmHeight as u32);
        Some((w, dib_bits(info.hbmColor, w, h)?))
    })();
    unsafe {
        let _ = DeleteObject(HGDIOBJ(info.hbmColor.0));
        let _ = DeleteObject(HGDIOBJ(info.hbmMask.0));
    }
    read
}

fn decode(bytes: &[u8]) -> Record {
    let n = 8;
    let mut guid = [0u8; 16];
    if let Some(g) = bytes.get(n + 936..n + 952) {
        guid.copy_from_slice(g);
    }
    Record {
        signature: u32_at(bytes, 0),
        message: u32_at(bytes, 4),
        hwnd: u32_at(bytes, n + 4),
        uid: u32_at(bytes, n + 8),
        flags: u32_at(bytes, n + 12),
        callback: u32_at(bytes, n + 16),
        tip: units_at(bytes, n + 24, 128),
        info: units_at(bytes, n + 288, 256),
        timeout_or_version: u32_at(bytes, n + 800),
        info_title: units_at(bytes, n + 804, 64),
        info_flags: u32_at(bytes, n + 932),
        guid,
        icon: icon_picture(u32_at(bytes, n + 20)),
        balloon_icon: icon_picture(u32_at(bytes, n + 952)),
    }
}

struct ShellShared {
    records: Mutex<Vec<Record>>,
    changed: Condvar,
    /// What WM_COPYDATA answers (TRUE: the taskbar took it).
    answer: AtomicBool,
}

thread_local! {
    static THIS_SHELL: std::cell::RefCell<Option<Arc<ShellShared>>> = const { std::cell::RefCell::new(None) };
}

extern "system" fn shell_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if msg == WM_COPYDATA {
        let cds = unsafe { &*(lparam.0 as *const COPYDATASTRUCT) };
        if cds.dwData == 1 && !cds.lpData.is_null() {
            let bytes = unsafe { std::slice::from_raw_parts(cds.lpData.cast::<u8>(), cds.cbData as usize) };
            return THIS_SHELL.with(|s| {
                let Some(shared) = s.borrow().clone() else { return LRESULT(0) };
                let r = decode(bytes);
                shared.records.lock().unwrap_or_else(PoisonError::into_inner).push(r);
                shared.changed.notify_all();
                LRESULT(shared.answer.load(Ordering::SeqCst) as isize)
            });
        }
        return LRESULT(0);
    }
    if msg == WM_CLOSE {
        unsafe { PostQuitMessage(0) };
        return LRESULT(0);
    }
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

/// The stand-in taskbar: a window of Explorer's class "Shell_TrayWnd" on the check's desktop, so the tray's
/// Shell_NotifyIconW reaches it there; it keeps each call and answers TRUE (or FALSE, as a taskbar not there yet).
pub struct Shell {
    shared: Arc<ShellShared>,
    hwnd: isize,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Shell {
    pub fn start(desktop: &Desktop, answer: bool) -> Result<Shell, String> {
        let shared = Arc::new(ShellShared {
            records: Mutex::new(Vec::new()),
            changed: Condvar::new(),
            answer: AtomicBool::new(answer),
        });
        let raw = desktop.handle;
        let (tx, rx) = std::sync::mpsc::channel::<Result<isize, String>>();
        let for_thread = shared.clone();
        let thread = std::thread::spawn(move || {
            if let Err(e) = unsafe { SetThreadDesktop(HDESK(raw as *mut c_void)) } {
                let _ = tx.send(Err(format!("the stand-in taskbar's thread: {}", e.message())));
                return;
            }
            // (a window of Explorer's class on your desktop would take other programs' tray calls: never there)
            if !winsys::system::on_a_desktop_of_its_own() {
                let _ = tx.send(Err(format!("not on a desktop of its own: {:?}", winsys::system::desktops())));
                return;
            }
            THIS_SHELL.with(|s| *s.borrow_mut() = Some(for_thread));
            let instance = unsafe { GetModuleHandleW(PCWSTR::null()) }.map(|m| m.into()).unwrap_or_default();
            let wc = WNDCLASSEXW {
                cbSize: size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(shell_proc),
                hInstance: instance,
                lpszClassName: w!("Shell_TrayWnd"),
                ..Default::default()
            };
            unsafe { RegisterClassExW(&wc) };
            let made = unsafe {
                CreateWindowExW(
                    Default::default(),
                    w!("Shell_TrayWnd"),
                    w!(""),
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
            let hwnd = match made {
                Ok(h) => h,
                Err(e) => {
                    let _ = tx.send(Err(format!("the stand-in taskbar's window: {}", e.message())));
                    return;
                }
            };
            let _ = tx.send(Ok(hwnd.0 as isize));
            let mut msg = MSG::default();
            while unsafe { GetMessageW(&mut msg, None, 0, 0) }.as_bool() {
                unsafe {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
        });
        let hwnd = rx.recv().map_err(|e| e.to_string())??;
        Ok(Shell { shared, hwnd, thread: Some(thread) })
    }

    pub fn records(&self) -> Vec<Record> {
        self.shared.records.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// Waits until `done` says yes of the calls so far; false when `within` ran out.
    pub fn wait(&self, within: Duration, done: impl Fn(&[Record]) -> bool) -> bool {
        let end = Instant::now() + within;
        let mut list = self.shared.records.lock().unwrap_or_else(PoisonError::into_inner);
        loop {
            if done(&list) {
                return true;
            }
            let now = Instant::now();
            if now >= end {
                return false;
            }
            list = self.shared.changed.wait_timeout(list, end - now).unwrap_or_else(PoisonError::into_inner).0;
        }
    }

    /// The last call that `pick` says yes to, waited for.
    pub fn last(&self, within: Duration, pick: impl Fn(&Record) -> bool) -> Option<Record> {
        self.wait(within, |r| r.iter().any(&pick));
        self.records().into_iter().rev().find(|r| pick(r))
    }

    /// Answers FALSE from now on (a taskbar that refuses), or TRUE again.
    pub fn answer(&self, yes: bool) {
        self.shared.answer.store(yes, Ordering::SeqCst);
    }
}

impl Drop for Shell {
    fn drop(&mut self) {
        let _ = unsafe { PostMessageW(Some(HWND(self.hwnd as *mut c_void)), WM_CLOSE, WPARAM(0), LPARAM(0)) };
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// What the notification area sends an icon of version 4: the event in the low word of lParam, the icon's id in the
/// high word, the point in wParam (Windows' Shell_NotifyIcon notes).
pub fn tray_message(window: isize, callback: u32, event: u32, x: i32, y: i32) {
    let wp = (x as u16 as usize) | ((y as u16 as usize) << 16);
    let lp = (event & 0xFFFF) as isize;
    let _ = unsafe { PostMessageW(Some(HWND(window as *mut c_void)), callback, WPARAM(wp), LPARAM(lp)) };
}

/// A message posted to a window.
pub fn post(window: isize, msg: u32, wparam: usize) {
    let _ = unsafe { PostMessageW(Some(HWND(window as *mut c_void)), msg, WPARAM(wparam), LPARAM(0)) };
}

/// A menu item as Windows keeps it: its words, type and state flags, id.
#[derive(Clone, Debug, PartialEq)]
pub struct MenuItem {
    pub text: String,
    pub kind: u32,
    pub state: u32,
    pub id: u32,
}

/// A menu window's items, read from outside.
pub fn menu_items(menu_window: isize) -> Vec<MenuItem> {
    let hwnd = HWND(menu_window as *mut c_void);
    let menu = HMENU(unsafe { SendMessageW(hwnd, MN_GETHMENU, None, None) }.0 as *mut c_void);
    let n = unsafe { GetMenuItemCount(Some(menu)) };
    (0..n.max(0) as u32)
        .map(|i| {
            let mut text = [0u16; 512];
            let mut mii = MENUITEMINFOW {
                cbSize: size_of::<MENUITEMINFOW>() as u32,
                fMask: MIIM_FTYPE | MIIM_STATE | MIIM_ID | MIIM_STRING,
                dwTypeData: PWSTR(text.as_mut_ptr()),
                cch: text.len() as u32,
                ..Default::default()
            };
            let _ = unsafe { GetMenuItemInfoW(menu, i, true, &mut mii) };
            MenuItem {
                text: String::from_utf16_lossy(&text[..(mii.cch as usize).min(text.len())]),
                kind: mii.fType.0,
                state: mii.fState.0,
                id: mii.wID,
            }
        })
        .collect()
}

/// A key pressed in the menu (posted to its window, as the menu's own loop reads keys).
pub fn menu_key(menu_window: isize, vk: u16) {
    let hwnd = Some(HWND(menu_window as *mut c_void));
    unsafe {
        let _ = PostMessageW(hwnd, WM_KEYDOWN, WPARAM(vk as usize), LPARAM(1));
        let _ = PostMessageW(hwnd, WM_KEYUP, WPARAM(vk as usize), LPARAM(1 | (0xC000_0000u32 as isize)));
    }
}

/// The place in a menu the keys are on now (Windows' MFS_HILITE on the item), -1 when none.
pub fn lit(menu_window: isize) -> i64 {
    menu_items(menu_window).iter().position(|i| i.state & 0x80 != 0).map(|p| p as i64).unwrap_or(-1)
}

/// Down until the item at `target` is lit, then Enter: the places lit after each Down. After each Down it waits
/// until another item is lit: a reading of none lit is the moment between two items, and taken as a move it sent the
/// next Down too early (spike S7's finding). Stops when an item doesn't light within 5 s, or after 20.
pub fn walk_menu(menu_window: isize, target: usize) -> Vec<i64> {
    let mut path = Vec::new();
    let mut at = lit(menu_window);
    for _ in 0..20 {
        menu_key(menu_window, VK_DOWN);
        let asked = Instant::now();
        let moved = loop {
            let now = lit(menu_window);
            if now >= 0 && now != at {
                break Some(now);
            }
            if asked.elapsed() >= limit(5.0) {
                break None;
            }
            std::thread::sleep(Duration::from_millis(2));
        };
        let Some(now) = moved else { break };
        path.push(now);
        at = now;
        if now == target as i64 {
            menu_key(menu_window, VK_RETURN);
            break;
        }
    }
    path
}

/// Waits until a menu window has faded in: while Windows' menu fade runs, the window is layered (WS_EX_LAYERED: 120
/// to 170 ms after the right-click), and a picture taken then once held pixels no item drew (spike S7's finding 19).
pub fn faded_in(menu_window: isize, within: Duration) -> bool {
    let t = Instant::now();
    loop {
        let style = unsafe { GetWindowLongPtrW(HWND(menu_window as *mut c_void), GWL_EXSTYLE) };
        if style & WS_EX_LAYERED.0 as isize == 0 {
            return true;
        }
        if t.elapsed() >= within {
            return false;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// A picture of a window as it paints itself (PrintWindow from another thread of this program: the tray thread,
/// inside the menu's loop, paints it): (w, h, RGBA rows from the top).
pub fn picture(window: isize) -> Option<(u32, u32, Vec<u8>)> {
    // (the window's size in its own pixels, as the tray draws per monitor)
    unsafe {
        windows::Win32::UI::HiDpi::SetThreadDpiAwarenessContext(
            windows::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
        )
    };
    let hwnd = HWND(window as *mut c_void);
    let mut r = RECT::default();
    unsafe { GetWindowRect(hwnd, &mut r) }.ok()?;
    let (w, h) = ((r.right - r.left) as u32, (r.bottom - r.top) as u32);
    if w == 0 || h == 0 {
        return None;
    }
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
    let dib = unsafe { CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut bits, None, 0) }.ok()?;
    let dc = unsafe { CreateCompatibleDC(None) };
    let old = unsafe { SelectObject(dc, HGDIOBJ(dib.0)) };
    let printed = unsafe { PrintWindow(hwnd, dc, PRINT_WINDOW_FLAGS(0)) }.as_bool();
    let mut rgba = unsafe { std::slice::from_raw_parts(bits.cast::<u8>(), (w * h * 4) as usize) }.to_vec();
    unsafe {
        SelectObject(dc, old);
        let _ = DeleteDC(dc);
        let _ = DeleteObject(HGDIOBJ(dib.0));
    }
    if !printed {
        return None;
    }
    for p in rgba.as_chunks_mut::<4>().0 {
        p.swap(0, 2);
        p[3] = 255;
    }
    Some((w, h, rgba))
}

pub fn pixel(rgba: &[u8], w: u32, x: u32, y: u32) -> [u8; 3] {
    let i = ((y * w + x) * 4) as usize;
    [rgba[i], rgba[i + 1], rgba[i + 2]]
}

pub fn near(a: [u8; 3], b: [u8; 3], within: i32) -> bool {
    a.iter().zip(b).all(|(&x, y)| (x as i32 - y as i32).abs() <= within)
}

/// How many pixels in a box (x0, y0, x1, y1) are near a colour.
pub fn count_near(rgba: &[u8], w: u32, (x0, y0, x1, y1): (u32, u32, u32, u32), colour: [u8; 3], within: i32) -> usize {
    (y0..y1)
        .flat_map(|y| (x0..x1).map(move |x| (x, y)))
        .filter(|&(x, y)| near(pixel(rgba, w, x, y), colour, within))
        .count()
}

/// The watch on your desktop while a check runs (S1's): every 20 ms, that no window of this program is on it and that
/// your foreground window is never one of this program's. Its answer: (looks, windows seen, focus taken).
pub struct Watch {
    stop: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<(u64, u64, u64)>>,
}

fn pid_of(hwnd: HWND) -> u32 {
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    pid
}

impl Watch {
    pub fn start() -> Watch {
        let stop = Arc::new(AtomicBool::new(false));
        let s2 = stop.clone();
        let thread = std::thread::spawn(move || {
            let me = std::process::id();
            let (mut looks, mut windows, mut focus) = (0u64, 0u64, 0u64);
            loop {
                let fg = unsafe { GetForegroundWindow() };
                focus += u64::from(!fg.is_invalid() && pid_of(fg) == me);
                unsafe extern "system" fn each(hwnd: HWND, l: LPARAM) -> BOOL {
                    let n = unsafe { &mut *(l.0 as *mut (u32, u64)) };
                    if pid_of(hwnd) == n.0 {
                        n.1 += 1;
                    }
                    BOOL(1)
                }
                let mut n = (me, 0u64);
                let _ = unsafe { EnumWindows(Some(each), LPARAM(&mut n as *mut (u32, u64) as isize)) };
                windows = windows.max(n.1);
                looks += 1;
                if s2.load(Ordering::Relaxed) {
                    return (looks, windows, focus);
                }
                std::thread::sleep(Duration::from_millis(20));
            }
        });
        Watch { stop, thread: Some(thread) }
    }

    pub fn end(mut self) -> (u64, u64, u64) {
        self.stop.store(true, Ordering::Relaxed);
        self.thread.take().and_then(|t| t.join().ok()).unwrap_or_default()
    }
}

/// A picture kept for a person to look at, when AEQ_WINSYS_PICTURES is set: a BMP file in the test session's folder
/// (kept with AUTOEQSTUDIO_KEEP_TEST_FOLDER=1); its path is printed.
pub fn keep_picture(name: &str, w: u32, h: u32, rgba: &[u8]) {
    if std::env::var_os("AEQ_WINSYS_PICTURES").is_none() {
        return;
    }
    let mut out = Vec::with_capacity(54 + rgba.len());
    out.extend_from_slice(b"BM");
    for v in [54 + rgba.len() as u32, 0, 54, 40, w] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out.extend_from_slice(&(-(h as i32)).to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&32u16.to_le_bytes());
    out.extend_from_slice(&[0; 24]);
    for p in rgba.as_chunks::<4>().0 {
        out.extend_from_slice(&[p[2], p[1], p[0], 255]);
    }
    let path = testkit::session().folder("pictures").join(format!("{name}.bmp"));
    if base::files::write_atomic(&path, &out).is_ok() {
        println!("picture kept: {}", path.display());
    }
}
