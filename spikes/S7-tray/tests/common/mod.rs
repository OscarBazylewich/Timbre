//! The checks' kit: a Windows desktop of its own for each run (never shown: nothing reaches the owner's screen,
//! keyboard or mouse), a job object that ends every process of the run, the test build started there with pipes for
//! its commands and events, a stand-in notification area on that desktop (a desktop of its own has no Explorer, so
//! Windows' Shell_NotifyIconW finds this window instead and hands it what it would hand the taskbar), the menu read
//! back (its items, what a screen reader reads, a picture), memory numbers, and a watch that the owner's desktop
//! and focus are never touched.
#![allow(dead_code)]

use std::collections::BTreeMap;
use std::ffi::c_void;
use std::io::{BufRead, BufReader, Write};
use std::os::windows::io::FromRawHandle;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant, SystemTime};

use serde_json::{Value, json};
use windows::Win32::Foundation::{
    CloseHandle, GetLastError, HANDLE, HANDLE_FLAG_INHERIT, HWND, LPARAM, LRESULT, RECT, SetHandleInformation,
    WAIT_OBJECT_0, WPARAM,
};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, DeleteObject, GetDC, GetDIBits, GetObjectW, HBITMAP,
    HGDIOBJ, ReleaseDC,
};
use windows::Win32::Security::SECURITY_ATTRIBUTES;
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::System::Diagnostics::Debug::{SEM_FAILCRITICALERRORS, SEM_NOGPFAULTERRORBOX, SetErrorMode};
use windows::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_DIE_ON_UNHANDLED_EXCEPTION,
    JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE, JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectBasicProcessIdList,
    JobObjectExtendedLimitInformation, QueryInformationJobObject, SetInformationJobObject,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Pipes::CreatePipe;
use windows::Win32::System::StationsAndDesktops::{
    CloseDesktop, CreateDesktopW, DESKTOP_CONTROL_FLAGS, EnumDesktopWindows, GetProcessWindowStation, HDESK,
    SetThreadDesktop,
};
use windows::Win32::System::Threading::{
    CREATE_NO_WINDOW, CREATE_SUSPENDED, CREATE_UNICODE_ENVIRONMENT, CreateProcessW, GetExitCodeProcess, OpenProcess,
    PROCESS_INFORMATION, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
    ResumeThread, STARTF_USESTDHANDLES, STARTUPINFOW, WaitForSingleObject,
};
use windows::Win32::System::Variant::{VARIANT, VT_I4};
use windows::Win32::UI::Accessibility::{AccessibleObjectFromWindow, IAccessible};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_MOUSE, MOUSEEVENTF_MOVE, MOUSEINPUT, SendInput,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, EnumWindows, GWL_EXSTYLE, GetClassNameW, GetForegroundWindow,
    GetIconInfo, GetMenuItemCount, GetMenuItemInfoW, GetMenuItemRect, GetMessageW, GetWindowLongPtrW, GetWindowRect,
    GetWindowThreadProcessId, HICON, HMENU, ICONINFO, IsWindowVisible, MENUITEMINFOW, MIIM_FTYPE, MIIM_ID, MIIM_STATE,
    MIIM_STRING, MSG, PostMessageW, PostQuitMessage, RegisterClassExW, SendMessageW, TranslateMessage, WM_CLOSE,
    WM_COPYDATA, WM_KEYDOWN, WM_KEYUP, WNDCLASSEXW, WS_EX_LAYERED, WS_POPUP,
};
use windows::core::{BOOL, HSTRING, Interface, PCWSTR, PWSTR, w};

pub const EXE: &str = env!("CARGO_BIN_EXE_s7-tray");
// (GENERIC_ALL: the test build makes its windows and gets its input there as on any desktop)
const DESKTOP_ALL: u32 = 0x1000_0000;
/// Shell_NotifyIconW's message to the taskbar (COPYDATASTRUCT.dwData 1), as Windows sends it: a signature, the
/// NIM_ message, then NOTIFYICONDATAW with its handles in 32 bits (ReactOS's undocshell.h names it TRAYNOTIFYDATAW).
pub const TRAY_SIGNATURE: u32 = 0x3475_3423;
/// MN_GETHMENU: a menu window's menu.
const MN_GETHMENU: u32 = 0x01E1;

/// AUTOEQSTUDIO_TIME_FACTOR (testkit's rule): a finite number of at least 1 makes every wait that many times longer.
pub fn time_factor() -> f64 {
    std::env::var("AUTOEQSTUDIO_TIME_FACTOR")
        .ok()
        .and_then(|v| v.trim().parse::<f64>().ok())
        .filter(|f| f.is_finite() && *f >= 1.0)
        .unwrap_or(1.0)
}

pub fn limit(seconds: f64) -> Duration {
    Duration::from_secs_f64(seconds * time_factor())
}

/// The runs' folders: S7_SCRATCH if set, else %TEMP%\aeq-s7-spike; each run its own, reused by name.
pub fn scratch(name: &str) -> PathBuf {
    let base =
        std::env::var_os("S7_SCRATCH").map(PathBuf::from).unwrap_or_else(|| std::env::temp_dir().join("aeq-s7-spike"));
    let dir = base.join(name);
    std::fs::create_dir_all(&dir).expect("the run's folder");
    dir
}

/// Where pictures go when a person wants to look (S7_PICTURES=<folder>), else nowhere.
pub fn pictures_folder() -> Option<PathBuf> {
    std::env::var_os("S7_PICTURES").map(PathBuf::from).inspect(|p| {
        let _ = std::fs::create_dir_all(p);
    })
}

fn object_name(handle: HANDLE) -> String {
    s7_tray::guard::object_name(handle)
}

fn class_name(hwnd: HWND) -> String {
    let mut buf = [0u16; 128];
    let n = unsafe { GetClassNameW(hwnd, &mut buf) } as usize;
    String::from_utf16_lossy(&buf[..n])
}

fn pid_of(hwnd: HWND) -> u32 {
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    pid
}

/// A Windows desktop of the run's own: made, never switched to, closed at the end.
pub struct Desktop {
    pub name: String,
    pub station: String,
    handle: isize,
}

impl Desktop {
    pub fn new(tag: &str) -> Desktop {
        let station = unsafe { GetProcessWindowStation() }.map(|s| object_name(HANDLE(s.0))).unwrap_or_default();
        let nanos = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map(|d| d.subsec_nanos()).unwrap_or(0);
        let name = format!("aeq-s7-{tag}-{}-{nanos}", std::process::id());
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
        .expect("a desktop of its own for the test build");
        let d = Desktop { name, station, handle: desk.0 as isize };
        let (sent, error) = d.input_from();
        assert!(sent == 0, "input from the test desktop must be refused (sent {sent}, error {error}): nothing started");
        d
    }

    pub fn handle(&self) -> HDESK {
        HDESK(self.handle as *mut c_void)
    }

    pub fn full_name(&self) -> String {
        format!("{}\\{}", self.station, self.name)
    }

    /// (inputs sent, Windows' error) for a mouse move of 0 pixels from a thread on this desktop: (0, 5) is "refused,
    /// access denied", so nothing the run sends from here can reach the owner's input (S1's check).
    pub fn input_from(&self) -> (u32, u32) {
        let raw = self.handle;
        std::thread::spawn(move || {
            unsafe { SetThreadDesktop(HDESK(raw as *mut c_void)) }.expect("a thread on the test desktop");
            let nothing = INPUT {
                r#type: INPUT_MOUSE,
                Anonymous: INPUT_0 {
                    mi: MOUSEINPUT { dx: 0, dy: 0, mouseData: 0, dwFlags: MOUSEEVENTF_MOVE, time: 0, dwExtraInfo: 0 },
                },
            };
            let sent = unsafe { SendInput(&[nothing], size_of::<INPUT>() as i32) };
            (sent, unsafe { GetLastError() }.0)
        })
        .join()
        .expect("the input check's thread")
    }

    /// The shown top-level windows on this desktop of the given processes: (handle, class, its rectangle).
    pub fn windows_of(&self, pids: &[u32]) -> Vec<(isize, String, RECT, bool)> {
        struct Found<'a> {
            pids: &'a [u32],
            list: Vec<(isize, String, RECT, bool)>,
        }
        unsafe extern "system" fn each(hwnd: HWND, l: LPARAM) -> BOOL {
            let f = unsafe { &mut *(l.0 as *mut Found<'_>) };
            if f.pids.contains(&pid_of(hwnd)) {
                let mut r = RECT::default();
                let _ = unsafe { GetWindowRect(hwnd, &mut r) };
                let shown = unsafe { IsWindowVisible(hwnd) }.as_bool();
                f.list.push((hwnd.0 as isize, class_name(hwnd), r, shown));
            }
            BOOL(1)
        }
        let mut found = Found { pids, list: Vec::new() };
        let _ = unsafe {
            EnumDesktopWindows(Some(self.handle()), Some(each), LPARAM(&mut found as *mut Found<'_> as isize))
        };
        found.list
    }
}

impl Drop for Desktop {
    fn drop(&mut self) {
        let _ = unsafe { CloseDesktop(self.handle()) };
    }
}

/// What the stand-in taskbar received: one Shell_NotifyIconW call.
#[derive(Clone, Debug)]
pub struct Record {
    pub ms: f64,
    pub bytes: usize,
    pub signature: u32,
    /// NIM_ADD 0, NIM_MODIFY 1, NIM_DELETE 2, NIM_SETFOCUS 3, NIM_SETVERSION 4.
    pub message: u32,
    pub cb_size: u32,
    pub hwnd: u32,
    pub uid: u32,
    pub flags: u32,
    pub callback: u32,
    pub icon: u32,
    pub tip: Vec<u16>,
    pub info: Vec<u16>,
    pub timeout_or_version: u32,
    pub info_title: Vec<u16>,
    pub info_flags: u32,
    pub guid: [u8; 16],
    pub balloon_icon: u32,
    /// The icons as the taskbar would draw them: (size in px, straight RGBA), read at once.
    pub icon_picture: Option<(u32, Vec<u8>)>,
    pub balloon_picture: Option<(u32, Vec<u8>)>,
    /// Words after NOTIFYICONDATAW32, when Windows sends more (up to their NUL).
    pub extra: String,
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
        let pixels = dib_bits(info.hbmColor, w, h)?;
        Some((w, pixels))
    })();
    unsafe {
        let _ = DeleteObject(HGDIOBJ(info.hbmColor.0));
        let _ = DeleteObject(HGDIOBJ(info.hbmMask.0));
    }
    read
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

fn decode(bytes: &[u8], ms: f64) -> Record {
    let n = 8;
    let icon = u32_at(bytes, n + 20);
    let balloon_icon = u32_at(bytes, n + 952);
    let mut guid = [0u8; 16];
    if let Some(g) = bytes.get(n + 936..n + 952) {
        guid.copy_from_slice(g);
    }
    Record {
        ms,
        bytes: bytes.len(),
        signature: u32_at(bytes, 0),
        message: u32_at(bytes, 4),
        cb_size: u32_at(bytes, n),
        hwnd: u32_at(bytes, n + 4),
        uid: u32_at(bytes, n + 8),
        flags: u32_at(bytes, n + 12),
        callback: u32_at(bytes, n + 16),
        icon,
        tip: units_at(bytes, n + 24, 128),
        info: units_at(bytes, n + 288, 256),
        timeout_or_version: u32_at(bytes, n + 800),
        info_title: units_at(bytes, n + 804, 64),
        info_flags: u32_at(bytes, n + 932),
        guid,
        balloon_icon,
        icon_picture: icon_picture(icon),
        balloon_picture: icon_picture(balloon_icon),
        extra: String::from_utf16_lossy(&units_at(bytes, n + 956, bytes.len().saturating_sub(n + 956) / 2)),
    }
}

struct ShellShared {
    records: Mutex<Vec<Record>>,
    changed: Condvar,
    started: Instant,
    /// What WM_COPYDATA answers (TRUE: the taskbar took it).
    answer: AtomicBool,
}

static SHELL: Mutex<Option<Arc<ShellShared>>> = Mutex::new(None);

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
                let r = decode(bytes, shared.started.elapsed().as_secs_f64() * 1000.0);
                shared.records.lock().unwrap_or_else(|e| e.into_inner()).push(r);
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

/// The stand-in taskbar: a window of Explorer's class "Shell_TrayWnd" on the test desktop, so the test build's
/// Shell_NotifyIconW reaches it; it keeps each call and answers TRUE.
pub struct Shell {
    shared: Arc<ShellShared>,
    hwnd: isize,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Shell {
    pub fn start(desktop: &Desktop) -> Shell {
        let shared = Arc::new(ShellShared {
            records: Mutex::new(Vec::new()),
            changed: Condvar::new(),
            started: Instant::now(),
            answer: AtomicBool::new(true),
        });
        *SHELL.lock().unwrap_or_else(|e| e.into_inner()) = Some(shared.clone());
        let raw = desktop.handle;
        let (tx, rx) = std::sync::mpsc::channel();
        let for_thread = shared.clone();
        let thread = std::thread::spawn(move || {
            unsafe { SetThreadDesktop(HDESK(raw as *mut c_void)) }.expect("the stand-in taskbar on the test desktop");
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
            let hwnd = unsafe {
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
            }
            .expect("the stand-in taskbar's window");
            let _ = tx.send(hwnd.0 as isize);
            let mut msg = MSG::default();
            while unsafe { GetMessageW(&mut msg, None, 0, 0) }.as_bool() {
                unsafe {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
        });
        let hwnd = rx.recv().expect("the stand-in taskbar started");
        Shell { shared, hwnd, thread: Some(thread) }
    }

    pub fn records(&self) -> Vec<Record> {
        self.shared.records.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub fn clear(&self) {
        self.shared.records.lock().unwrap_or_else(|e| e.into_inner()).clear();
    }

    /// Waits until `done` says yes of the calls so far; false when `within` ran out.
    pub fn wait(&self, within: Duration, done: impl Fn(&[Record]) -> bool) -> bool {
        let end = Instant::now() + within;
        let mut list = self.shared.records.lock().unwrap_or_else(|e| e.into_inner());
        loop {
            if done(&list) {
                return true;
            }
            let now = Instant::now();
            if now >= end {
                return false;
            }
            list = self.shared.changed.wait_timeout(list, end - now).unwrap_or_else(|e| e.into_inner()).0;
        }
    }

    /// Answers FALSE from now on (as a taskbar that refuses), or TRUE again.
    pub fn answer(&self, yes: bool) {
        self.shared.answer.store(yes, Ordering::SeqCst);
    }

    pub fn ms(&self) -> f64 {
        self.shared.started.elapsed().as_secs_f64() * 1000.0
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

/// What the notification area sends an icon of version 4 (Windows' Shell_NotifyIcon notes): the event in the low
/// word of lParam, the icon's id in the high word, the point in wParam.
pub fn tray_message(app_window: isize, callback: u32, event: u32, uid: u32, x: i32, y: i32) {
    let wp = (x as u16 as usize) | ((y as u16 as usize) << 16);
    let lp = (event & 0xFFFF) as isize | ((uid as isize & 0xFFFF) << 16);
    unsafe { PostMessageW(Some(HWND(app_window as *mut c_void)), callback, WPARAM(wp), LPARAM(lp)) }
        .expect("the tray's message posted");
}

/// The environment block for the test build: this process's variables less any WEBVIEW2_* or S7_* one, plus `set`;
/// sorted by name without regard to case, as CreateProcess asks.
fn env_block(set: &[(String, String)]) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    let upper = |k: &std::ffi::OsStr| k.to_string_lossy().to_uppercase();
    let mut vars: Vec<(std::ffi::OsString, std::ffi::OsString)> = std::env::vars_os()
        .filter(|(k, _)| {
            let up = upper(k);
            !up.starts_with("WEBVIEW2_") && !up.starts_with("S7_") && !set.iter().any(|(s, _)| s.to_uppercase() == up)
        })
        .collect();
    vars.extend(set.iter().map(|(k, v)| (k.into(), v.into())));
    vars.sort_by_key(|(k, _)| upper(k));
    let mut block = Vec::new();
    for (k, v) in vars {
        block.extend(k.encode_wide());
        block.push(u16::from(b'='));
        block.extend(v.encode_wide());
        block.push(0);
    }
    block.push(0);
    block
}

/// Only one process is started at a time: its pipe ends are inheritable only while it starts, so no other run's
/// process can inherit them (and keep them open).
static STARTING: Mutex<()> = Mutex::new(());

struct EventsShared {
    list: Mutex<Vec<Value>>,
    changed: Condvar,
    ended: AtomicBool,
}

/// One start of a program on a desktop of its own, in a job, with pipes for its stdin and stdout.
pub struct Run {
    pub pid: u32,
    process: isize,
    job: isize,
    stdin: Mutex<Option<std::fs::File>>,
    events: Arc<EventsShared>,
    reader: Option<std::thread::JoinHandle<()>>,
    pub started: Instant,
}

impl Run {
    /// Starts `exe` with `args` on `desktop` (its folder `work`), with these variables set.
    pub fn start(exe: &str, args: &[&str], desktop: &Desktop, work: &Path, set: &[(String, String)]) -> Run {
        let temp = work.join("temp");
        std::fs::create_dir_all(&temp).expect("the run's temp folder");
        let mut set = set.to_vec();
        set.push(("TEMP".into(), temp.display().to_string()));
        set.push(("TMP".into(), temp.display().to_string()));
        let block = env_block(&set);
        let mut command: Vec<u16> = format!("\"{exe}\"").encode_utf16().collect();
        for a in args {
            command.extend(format!(" \"{a}\"").encode_utf16());
        }
        command.push(0);
        let mut desk: Vec<u16> = desktop.full_name().encode_utf16().chain([0]).collect();
        let lock = STARTING.lock().unwrap_or_else(|e| e.into_inner());
        let sa = SECURITY_ATTRIBUTES { nLength: size_of::<SECURITY_ATTRIBUTES>() as u32, ..Default::default() };
        let (mut out_read, mut out_write, mut in_read, mut in_write) =
            (HANDLE::default(), HANDLE::default(), HANDLE::default(), HANDLE::default());
        unsafe {
            CreatePipe(&mut out_read, &mut out_write, Some(&sa), 0).expect("the stdout pipe");
            CreatePipe(&mut in_read, &mut in_write, Some(&sa), 0).expect("the stdin pipe");
            SetHandleInformation(out_write, HANDLE_FLAG_INHERIT.0, HANDLE_FLAG_INHERIT).expect("inheritable");
            SetHandleInformation(in_read, HANDLE_FLAG_INHERIT.0, HANDLE_FLAG_INHERIT).expect("inheritable");
        }
        let si = STARTUPINFOW {
            cb: size_of::<STARTUPINFOW>() as u32,
            lpDesktop: PWSTR(desk.as_mut_ptr()),
            dwFlags: STARTF_USESTDHANDLES,
            hStdInput: in_read,
            hStdOutput: out_write,
            hStdError: out_write,
            ..Default::default()
        };
        let mut pi = PROCESS_INFORMATION::default();
        unsafe { SetErrorMode(SEM_FAILCRITICALERRORS | SEM_NOGPFAULTERRORBOX) };
        let started = Instant::now();
        unsafe {
            CreateProcessW(
                &HSTRING::from(exe),
                Some(PWSTR(command.as_mut_ptr())),
                None,
                None,
                true,
                CREATE_NO_WINDOW | CREATE_UNICODE_ENVIRONMENT | CREATE_SUSPENDED,
                Some(block.as_ptr().cast()),
                &HSTRING::from(work.display().to_string()),
                &si,
                &mut pi,
            )
        }
        .expect("the program starts");
        unsafe {
            let _ = CloseHandle(out_write);
            let _ = CloseHandle(in_read);
        }
        drop(lock);
        let job = unsafe { CreateJobObjectW(None, PCWSTR::null()) }.expect("a job object");
        let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        limits.BasicLimitInformation.LimitFlags =
            JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE | JOB_OBJECT_LIMIT_DIE_ON_UNHANDLED_EXCEPTION;
        unsafe {
            SetInformationJobObject(
                job,
                JobObjectExtendedLimitInformation,
                (&limits as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
                size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            )
            .expect("the job ends its processes");
            AssignProcessToJobObject(job, pi.hProcess).expect("the program in the job");
            ResumeThread(pi.hThread);
            let _ = CloseHandle(pi.hThread);
        }
        let events = Arc::new(EventsShared {
            list: Mutex::new(Vec::new()),
            changed: Condvar::new(),
            ended: AtomicBool::new(false),
        });
        let for_reader = events.clone();
        let out_file = unsafe { std::fs::File::from_raw_handle(out_read.0) };
        let reader = std::thread::spawn(move || {
            for line in BufReader::new(out_file).lines() {
                let Ok(line) = line else { break };
                let v: Value = serde_json::from_str(&line).unwrap_or_else(|_| json!({"event": "text", "line": line}));
                for_reader.list.lock().unwrap_or_else(|e| e.into_inner()).push(v);
                for_reader.changed.notify_all();
            }
            for_reader.ended.store(true, Ordering::SeqCst);
            for_reader.changed.notify_all();
        });
        Run {
            pid: pi.dwProcessId,
            process: pi.hProcess.0 as isize,
            job: job.0 as isize,
            stdin: Mutex::new(Some(unsafe { std::fs::File::from_raw_handle(in_write.0) })),
            events,
            reader: Some(reader),
            started,
        }
    }

    pub fn process(&self) -> HANDLE {
        HANDLE(self.process as *mut c_void)
    }

    fn job(&self) -> HANDLE {
        HANDLE(self.job as *mut c_void)
    }

    /// The job's handle as a number, for a watch on another thread.
    pub fn job_raw(&self) -> isize {
        self.job
    }

    /// A command to the program (one line on its stdin).
    pub fn send(&self, line: &str) {
        if let Some(f) = self.stdin.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
            let _ = writeln!(f, "{line}");
            let _ = f.flush();
        }
    }

    pub fn close_stdin(&self) {
        self.stdin.lock().unwrap_or_else(|e| e.into_inner()).take();
    }

    pub fn events(&self) -> Vec<Value> {
        self.events.list.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// The events so far that `pick` takes, in order.
    pub fn find(&self, pick: impl Fn(&Value) -> bool) -> Vec<Value> {
        self.events().into_iter().filter(|e| pick(e)).collect()
    }

    /// Waits for the `n`-th event (counting from 1) that `pick` takes; None when `within` ran out or the program
    /// ended first.
    pub fn wait_nth(&self, n: usize, within: Duration, pick: impl Fn(&Value) -> bool) -> Option<Value> {
        let end = Instant::now() + within;
        let mut list = self.events.list.lock().unwrap_or_else(|e| e.into_inner());
        loop {
            if let Some(v) = list.iter().filter(|e| pick(e)).nth(n - 1) {
                return Some(v.clone());
            }
            let now = Instant::now();
            if now >= end || self.events.ended.load(Ordering::SeqCst) {
                return None;
            }
            list = self.events.changed.wait_timeout(list, end - now).unwrap_or_else(|e| e.into_inner()).0;
        }
    }

    pub fn wait_event(&self, name: &str, within: Duration) -> Option<Value> {
        self.wait_nth(1, within, |e| e["event"] == json!(name))
    }

    /// The program's own memory numbers now.
    pub fn memory(&self) -> Value {
        s7_tray::mem::of(self.process()).map(|m| m.json()).unwrap_or(Value::Null)
    }

    /// Every process of the run: its id, program name and memory.
    pub fn processes(&self) -> Vec<(u32, String, Value)> {
        job_pids(self.job())
            .into_iter()
            .map(|pid| {
                let (name, mem) = match unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) } {
                    Ok(h) => {
                        let mut buf = [0u16; 520];
                        let mut size = buf.len() as u32;
                        let name = unsafe {
                            QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut size)
                        }
                        .map(|_| {
                            let full = String::from_utf16_lossy(&buf[..size as usize]);
                            full.rsplit('\\').next().unwrap_or_default().to_owned()
                        })
                        .unwrap_or_default();
                        let mem = s7_tray::mem::of(h).map(|m| m.json()).unwrap_or(Value::Null);
                        let _ = unsafe { CloseHandle(h) };
                        (name, mem)
                    }
                    Err(_) => (String::new(), Value::Null),
                };
                (pid, name, mem)
            })
            .collect()
    }

    pub fn process_count(&self) -> usize {
        job_pids(self.job()).len()
    }

    /// Waits until `done` says yes of the run's process count, looking every 10 ms; the ms it took, or None.
    pub fn wait_processes(&self, within: Duration, done: impl Fn(usize) -> bool) -> Option<f64> {
        let t = Instant::now();
        loop {
            if done(self.process_count()) {
                return Some(t.elapsed().as_secs_f64() * 1000.0);
            }
            if t.elapsed() >= within {
                return None;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// Waits for the program to end by itself; its exit code, or None.
    pub fn wait_exit(&self, within: Duration) -> Option<u32> {
        let ended = unsafe { WaitForSingleObject(self.process(), within.as_millis() as u32) } == WAIT_OBJECT_0;
        if !ended {
            return None;
        }
        let mut code = 0u32;
        unsafe { GetExitCodeProcess(self.process(), &mut code) }.ok()?;
        Some(code)
    }
}

impl Drop for Run {
    fn drop(&mut self) {
        self.close_stdin();
        // (closing the job ends whatever of the run is left)
        unsafe {
            let _ = CloseHandle(self.job());
            let _ = WaitForSingleObject(self.process(), 5_000);
            let _ = CloseHandle(self.process());
        }
        if let Some(r) = self.reader.take() {
            let _ = r.join();
        }
    }
}

/// The processes of a job given as a number.
pub fn pids_of(job: isize) -> Vec<u32> {
    job_pids(HANDLE(job as *mut c_void))
}

fn job_pids(job: HANDLE) -> Vec<u32> {
    #[repr(C)]
    struct List {
        assigned: u32,
        listed: u32,
        ids: [usize; 256],
    }
    let mut list = List { assigned: 0, listed: 0, ids: [0; 256] };
    let read = unsafe {
        QueryInformationJobObject(
            Some(job),
            JobObjectBasicProcessIdList,
            (&mut list as *mut List).cast(),
            size_of::<List>() as u32,
            None,
        )
    };
    if read.is_err() {
        return Vec::new();
    }
    list.ids[..(list.listed as usize).min(256)].iter().map(|&p| p as u32).collect()
}

/// A menu window (#32768) of `pid` shown on the desktop, waited for.
pub fn find_menu(desktop: &Desktop, pid: u32, within: Duration) -> Option<isize> {
    let t = Instant::now();
    loop {
        let menu = desktop.windows_of(&[pid]).into_iter().find(|(_, class, _, shown)| class == "#32768" && *shown);
        if let Some((h, ..)) = menu {
            return Some(h);
        }
        if t.elapsed() >= within {
            return None;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Waits until no menu window of `pid` shows.
pub fn menu_gone(desktop: &Desktop, pid: u32, within: Duration) -> bool {
    let t = Instant::now();
    loop {
        if !desktop.windows_of(&[pid]).iter().any(|(_, class, _, shown)| class == "#32768" && *shown) {
            return true;
        }
        if t.elapsed() >= within {
            return false;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// A menu window's items as Windows keeps them: their words, type and state flags, id and rectangle.
pub fn menu_items(menu_window: isize) -> Vec<Value> {
    let hwnd = HWND(menu_window as *mut c_void);
    let hmenu = unsafe { SendMessageW(hwnd, MN_GETHMENU, None, None) }.0;
    let menu = HMENU(hmenu as *mut c_void);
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
            let ok = unsafe { GetMenuItemInfoW(menu, i, true, &mut mii) }.is_ok();
            let mut r = RECT::default();
            let _ = unsafe { GetMenuItemRect(Some(hwnd), menu, i, &mut r) };
            json!({
                "ok": ok,
                "text": String::from_utf16_lossy(&text[..mii.cch as usize]),
                "type": mii.fType.0,
                "state": mii.fState.0,
                "id": mii.wID,
                "rect": [r.left, r.top, r.right, r.bottom],
            })
        })
        .collect()
}

fn int_variant(i: i32) -> VARIANT {
    let mut v = VARIANT::default();
    unsafe {
        let inner = &mut *v.Anonymous.Anonymous;
        inner.vt = VT_I4;
        inner.Anonymous.lVal = i;
    }
    v
}

fn variant_int(v: &VARIANT) -> i32 {
    unsafe { v.Anonymous.Anonymous.Anonymous.lVal }
}

/// What a screen reader gets from the menu window (MSAA, as Narrator and NVDA read Windows' menus): each item's
/// name, role, state and keyboard shortcut.
pub fn screen_reader(menu_window: isize) -> Value {
    std::thread::spawn(move || {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        }
        let mut raw: *mut c_void = std::ptr::null_mut();
        // (OBJID_CLIENT)
        let got = unsafe {
            AccessibleObjectFromWindow(HWND(menu_window as *mut c_void), 0xFFFF_FFFC, &IAccessible::IID, &mut raw)
        };
        if got.is_err() || raw.is_null() {
            return json!({"error": got.err().map(|e| e.message())});
        }
        let acc = unsafe { IAccessible::from_raw(raw) };
        let count = unsafe { acc.accChildCount() }.unwrap_or(0);
        let items: Vec<Value> = (1..=count)
            .map(|i| {
                let child = int_variant(i);
                let name = unsafe { acc.get_accName(&child) }.map(|b| b.display().to_string()).unwrap_or_default();
                let role = unsafe { acc.get_accRole(&child) }.map(|v| variant_int(&v)).unwrap_or(-1);
                let state = unsafe { acc.get_accState(&child) }.map(|v| variant_int(&v)).unwrap_or(-1);
                let keys =
                    unsafe { acc.get_accKeyboardShortcut(&child) }.map(|b| b.display().to_string()).unwrap_or_default();
                json!({"name": name, "role": role, "state": state, "shortcut": keys})
            })
            .collect();
        json!({"count": count, "items": items})
    })
    .join()
    .unwrap_or(Value::Null)
}

/// A key pressed in the menu (posted to its window, as the menu's own loop reads keys).
pub fn menu_key(menu_window: isize, vk: u16) {
    let hwnd = Some(HWND(menu_window as *mut c_void));
    unsafe {
        let _ = PostMessageW(hwnd, WM_KEYDOWN, WPARAM(vk as usize), LPARAM(1));
        let _ = PostMessageW(hwnd, WM_KEYUP, WPARAM(vk as usize), LPARAM(1 | (0xC000_0000u32 as isize)));
    }
}

pub const VK_DOWN: u16 = 0x28;
pub const VK_RETURN: u16 = 0x0D;

/// The place in a menu the keys are on now (Windows' MFS_HILITE on the item), -1 when none.
pub fn lit(menu_window: isize) -> i64 {
    menu_items(menu_window)
        .iter()
        .position(|i| i["state"].as_u64().unwrap_or(0) & 0x80 != 0)
        .map(|p| p as i64)
        .unwrap_or(-1)
}

/// Down until the item at `target` is lit, then Enter: the places lit after each Down. `press` sends a key, `lit`
/// reads the place lit now (-1: none). Stops when an item doesn't light within `step` of a Down, or after 20.
pub fn walk(target: i64, step: Duration, mut press: impl FnMut(u16), mut lit: impl FnMut() -> i64) -> Vec<i64> {
    let mut path = Vec::new();
    let mut at = lit();
    for _ in 0..20 {
        press(VK_DOWN);
        let asked = Instant::now();
        let moved = loop {
            let now = lit();
            // (none lit is the moment between the old item's light going and the new one's coming, not a move:
            // counted as one, the next Down went too early and the keys passed the target, or Enter chose another)
            if now >= 0 && now != at {
                break Some(now);
            }
            if asked.elapsed() >= step {
                break None;
            }
            std::thread::sleep(Duration::from_millis(2));
        };
        let Some(now) = moved else { break };
        path.push(now);
        at = now;
        if now == target {
            press(VK_RETURN);
            break;
        }
    }
    path
}

/// `walk` in a menu window of the test build: keys posted to it, its lit item read back from outside.
pub fn walk_menu(menu_window: isize, target: usize) -> Vec<i64> {
    walk(target as i64, limit(5.0), |vk| menu_key(menu_window, vk), || lit(menu_window))
}

/// Waits until a menu window has faded in: while Windows' menu fade runs, the window is layered (WS_EX_LAYERED: 120
/// to 170 ms after the right-click, measured with the fade on), and a picture taken then once held pixels that no
/// item of the menu drew. False when it is still layered after `within`.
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

/// The colour of a picture's pixel.
pub fn pixel(rgba: &[u8], w: u32, x: u32, y: u32) -> [u8; 3] {
    let i = ((y * w + x) * 4) as usize;
    [rgba[i], rgba[i + 1], rgba[i + 2]]
}

pub fn near(a: [u8; 3], b: [u8; 3], within: i32) -> bool {
    a.iter().zip(b).all(|(&x, y)| (x as i32 - y as i32).abs() <= within)
}

/// How many pixels in a box are near a colour.
pub fn count_near(rgba: &[u8], w: u32, area: (u32, u32, u32, u32), colour: [u8; 3], within: i32) -> usize {
    let (x0, y0, x1, y1) = area;
    let mut n = 0;
    for y in y0..y1 {
        for x in x0..x1 {
            if near(pixel(rgba, w, x, y), colour, within) {
                n += 1;
            }
        }
    }
    n
}

/// The watch: every 50 ms, that no window of the run's processes is on the owner's desktop and that the owner's
/// foreground window is never one of them (S1's watch).
pub struct Watch {
    stop: Arc<AtomicBool>,
    seen: Arc<Mutex<BTreeMap<&'static str, u64>>>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Watch {
    pub fn start(pids: impl Fn() -> Vec<u32> + Send + 'static) -> Watch {
        let stop = Arc::new(AtomicBool::new(false));
        let seen = Arc::new(Mutex::new(BTreeMap::<&'static str, u64>::new()));
        let (s2, seen2) = (stop.clone(), seen.clone());
        let thread = std::thread::spawn(move || {
            while !s2.load(Ordering::Relaxed) {
                let list = pids();
                let fg = unsafe { GetForegroundWindow() };
                let fg_ours = !fg.is_invalid() && list.contains(&pid_of(fg));
                let mut owners = 0u64;
                struct F<'a> {
                    pids: &'a [u32],
                    n: u64,
                }
                unsafe extern "system" fn each(hwnd: HWND, l: LPARAM) -> BOOL {
                    let f = unsafe { &mut *(l.0 as *mut F<'_>) };
                    if f.pids.contains(&pid_of(hwnd)) {
                        f.n += 1;
                    }
                    BOOL(1)
                }
                let mut f = F { pids: &list, n: 0 };
                let _ = unsafe { EnumWindows(Some(each), LPARAM(&mut f as *mut F<'_> as isize)) };
                owners += f.n;
                {
                    let mut s = seen2.lock().unwrap_or_else(|e| e.into_inner());
                    *s.entry("looks").or_default() += 1;
                    *s.entry("focus_taken").or_default() += u64::from(fg_ours);
                    let w = s.entry("owner_desktop_windows").or_default();
                    *w = (*w).max(owners);
                }
                std::thread::sleep(Duration::from_millis(50));
            }
        });
        Watch { stop, seen, thread: Some(thread) }
    }

    pub fn end(mut self) -> BTreeMap<&'static str, u64> {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
        self.seen.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
}

/// A window of the run's process by class on the desktop (the Tauri window).
pub fn window_by_class(desktop: &Desktop, pid: u32, class: &str) -> Option<(isize, bool)> {
    desktop.windows_of(&[pid]).into_iter().find(|(_, c, _, _)| c == class).map(|(h, _, _, shown)| (h, shown))
}

pub fn post_close(window: isize) {
    let _ = unsafe { PostMessageW(Some(HWND(window as *mut c_void)), WM_CLOSE, WPARAM(0), LPARAM(0)) };
}
