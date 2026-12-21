//! s6-launch: S1's launcher (spikes\S1-e2e\src\launch\main.rs) for spike S6's test build, with S6's variables and
//! --env. Started by e2e\harness.ts, one per run:
//!
//!     s6-launch --app <test build .exe> --work <run folder> [--env S6_NAME=value]... [--browser-args "<switches>"]
//!
//! - It makes a Windows desktop of its own (CreateDesktop; nothing ever switches to it) and starts the test build
//!   there, suspended, in a job object that ends it and every web view process with the run, then lets it go. No
//!   crash box can show: the error mode and the job say so for every process of the run.
//! - The test build gets S6_WORK (the run's folder), TEMP and TMP inside it, and each --env variable (only S6_ names);
//!   its WebView2 gets WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS="--remote-debugging-port=0": the browser
//!   picks a free port on 127.0.0.1 and writes it in <data folder>\EBWebView\DevToolsActivePort. Once that file of
//!   this start is there, one JSON line goes to stdout: {"event": "port", "ws": …}; the driver connects there.
//! - Then it watches the run until a line "stop" comes on stdin, or stdin ends (the driver's process is gone): the
//!   owner's foreground window, the run's windows on the owner's desktop and on its own, the run's processes.
//! - After "stop" it waits for the test build to end by itself (the driver asked it to quit) and for its web view
//!   processes; after the end of stdin it waits for nothing. Then it closes the job, which ends whatever is left,
//!   and prints a last JSON line, {"event": "ended", …}, with what it saw.

use std::ffi::{OsStr, OsString, c_void};
use std::io::{BufRead, Write};
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

use serde_json::{Value, json};
use windows::Win32::Foundation::{CloseHandle, GetLastError, HANDLE, HWND, LPARAM, RECT, WAIT_OBJECT_0};
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::System::Diagnostics::Debug::{SEM_FAILCRITICALERRORS, SEM_NOGPFAULTERRORBOX, SetErrorMode};
use windows::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_DIE_ON_UNHANDLED_EXCEPTION,
    JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE, JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectBasicProcessIdList,
    JobObjectExtendedLimitInformation, QueryInformationJobObject, SetInformationJobObject,
};
use windows::Win32::System::StationsAndDesktops::{
    CloseDesktop, CreateDesktopW, DESKTOP_CONTROL_FLAGS, EnumDesktopWindows, GetProcessWindowStation,
    GetUserObjectInformationW, HDESK, SetThreadDesktop, UOI_NAME,
};
use windows::Win32::System::Threading::{
    CREATE_NO_WINDOW, CREATE_SUSPENDED, CREATE_UNICODE_ENVIRONMENT, CreateProcessW, GetExitCodeProcess,
    PROCESS_INFORMATION, ResumeThread, STARTUPINFOW, WaitForSingleObject,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_MOUSE, MOUSEEVENTF_MOVE, MOUSEINPUT, SendInput,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetClassNameW, GetForegroundWindow, GetWindowRect, GetWindowThreadProcessId, IsWindowVisible,
};
use windows::core::{BOOL, HSTRING, PCWSTR, PWSTR};

// (GENERIC_ALL: the test build makes its windows and gets its input there as on any desktop)
const DESKTOP_ALL: u32 = 0x1000_0000;
/// How often the watch looks (ms): often enough to see a window that flashes, cheap enough to cost nothing.
const WATCH_MS: u64 = 50;

#[derive(Debug, PartialEq)]
struct Args {
    app: PathBuf,
    work: PathBuf,
    /// The test build's own settings (S6_ names only).
    env: Vec<(String, String)>,
    browser_args: String,
}

fn parse_args(mut it: impl Iterator<Item = String>) -> Result<Args, String> {
    let (mut app, mut work) = (None, None);
    let mut a = Args { app: PathBuf::new(), work: PathBuf::new(), env: Vec::new(), browser_args: String::new() };
    while let Some(k) = it.next() {
        let mut v = || it.next().ok_or_else(|| format!("{k} needs a value"));
        match k.as_str() {
            "--app" => app = Some(PathBuf::from(v()?)),
            "--work" => work = Some(PathBuf::from(v()?)),
            "--env" => {
                let pair = v()?;
                match pair.split_once('=') {
                    Some((name, value)) if name.starts_with("S6_") && name != "S6_WORK" => {
                        a.env.push((name.to_owned(), value.to_owned()))
                    }
                    _ => return Err(format!("--env takes S6_NAME=value (not S6_WORK), not {pair}")),
                }
            }
            "--browser-args" => a.browser_args = v()?,
            _ => return Err(format!("unknown option {k}")),
        }
    }
    a.app = app.ok_or("--app is needed")?;
    a.work = work.ok_or("--work is needed")?;
    Ok(a)
}

/// AUTOEQSTUDIO_TIME_FACTOR (testkit's rule): a finite number of at least 1 makes every wait that many times longer.
fn time_factor() -> f64 {
    std::env::var("AUTOEQSTUDIO_TIME_FACTOR")
        .ok()
        .and_then(|v| v.trim().parse::<f64>().ok())
        .filter(|f| f.is_finite() && *f >= 1.0)
        .unwrap_or(1.0)
}

/// What Chromium writes in DevToolsActivePort: the port on the first line, the browser's own path on the second.
fn parse_port_file(text: &str) -> Option<(u16, String)> {
    let mut lines = text.lines().map(str::trim);
    let port = lines.next()?.parse::<u16>().ok().filter(|p| *p > 0)?;
    let path = lines.next()?.to_owned();
    path.starts_with("/devtools/browser/").then_some((port, path))
}

/// The test build's environment block: this process's variables less any WEBVIEW2_* or S6_* one (they would change
/// its browser or its run), plus `set`; sorted by name without regard to case, as CreateProcess asks. Windows' own
/// strings throughout, so a value that isn't valid Unicode goes on unchanged.
fn env_block(base: impl Iterator<Item = (OsString, OsString)>, set: &[(String, String)]) -> Vec<u16> {
    let upper = |k: &OsStr| k.to_string_lossy().to_uppercase();
    let taken = |k: &OsStr| {
        let up = upper(k);
        up.starts_with("WEBVIEW2_") || up.starts_with("S6_") || set.iter().any(|(s, _)| s.to_uppercase() == up)
    };
    let mut vars: Vec<(OsString, OsString)> = base.filter(|(k, _)| !taken(k)).collect();
    vars.extend(set.iter().map(|(k, v)| (OsString::from(k), OsString::from(v))));
    vars.sort_by_key(|(k, _)| upper(k));
    let mut block: Vec<u16> = Vec::new();
    for (k, v) in vars {
        block.extend(k.encode_wide());
        block.push(u16::from(b'='));
        block.extend(v.encode_wide());
        block.push(0);
    }
    block.push(0);
    block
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

/// The WebView2 Runtime's version, as the test build's loader would pick it (empty: none installed).
fn webview2_version() -> String {
    let mut v = PWSTR::null();
    let got = unsafe {
        webview2_com::Microsoft::Web::WebView2::Win32::GetAvailableCoreWebView2BrowserVersionString(
            PCWSTR::null(),
            &mut v,
        )
    };
    if got.is_err() || v.is_null() {
        return String::new();
    }
    let text = unsafe { v.to_string() }.unwrap_or_default();
    unsafe { CoTaskMemFree(Some(v.0 as *const c_void)) };
    text
}

/// Whether Windows refuses input sent from the test desktop: (inputs sent, Windows' error code). Tauri's set_focus,
/// when Windows won't make its window the foreground one, sends an Alt press and release to make it so (tao 0.38.0
/// window.rs, force_window_active); from the test desktop that must reach nobody, above all not the owner's
/// foreground window. Tried with the most harmless input there is, a mouse move of 0 pixels, from a thread of this
/// program put on the test desktop: (0, 5) is "refused, access denied".
fn input_from(desk: HDESK) -> Result<(u32, u32), String> {
    let raw = desk.0 as isize;
    std::thread::spawn(move || {
        unsafe { SetThreadDesktop(HDESK(raw as *mut c_void)) }
            .map_err(|e| format!("SetThreadDesktop: {}", e.message()))?;
        let nothing = INPUT {
            r#type: INPUT_MOUSE,
            Anonymous: INPUT_0 {
                mi: MOUSEINPUT { dx: 0, dy: 0, mouseData: 0, dwFlags: MOUSEEVENTF_MOVE, time: 0, dwExtraInfo: 0 },
            },
        };
        let sent = unsafe { SendInput(&[nothing], size_of::<INPUT>() as i32) };
        Ok((sent, unsafe { GetLastError() }.0))
    })
    .join()
    .map_err(|_| "the input check's thread failed".to_owned())?
}

fn job_pids(job: HANDLE) -> Vec<u32> {
    // (room for 256 processes: a run has about 7)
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

fn class_name(hwnd: HWND) -> String {
    let mut buf = [0u16; 128];
    let n = unsafe { GetClassNameW(hwnd, &mut buf) } as usize;
    String::from_utf16_lossy(&buf[..n])
}

struct Found<'a> {
    pids: &'a [u32],
    all: usize,
    /// Each shown window: its class and size in pixels.
    shown: Vec<String>,
}

unsafe extern "system" fn each_window(hwnd: HWND, l: LPARAM) -> BOOL {
    let found = unsafe { &mut *(l.0 as *mut Found<'_>) };
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    if found.pids.contains(&pid) {
        found.all += 1;
        if unsafe { IsWindowVisible(hwnd) }.as_bool() {
            let mut r = RECT::default();
            let _ = unsafe { GetWindowRect(hwnd, &mut r) };
            found.shown.push(format!("{} {}x{}", class_name(hwnd), r.right - r.left, r.bottom - r.top));
        }
    }
    BOOL(1)
}

/// The top-level windows of the run's processes on a desktop (None: this thread's own, the owner's): how many, and
/// the shown ones.
fn windows_of(desk: Option<HDESK>, pids: &[u32]) -> (usize, Vec<String>) {
    let mut found = Found { pids, all: 0, shown: Vec::new() };
    let l = LPARAM(&mut found as *mut Found<'_> as isize);
    let _ = unsafe {
        match desk {
            Some(d) => EnumDesktopWindows(Some(d), Some(each_window), l),
            None => EnumWindows(Some(each_window), l),
        }
    };
    (found.all, found.shown)
}

/// What the watch saw over the whole run.
#[derive(Default)]
struct Seen {
    polls: u64,
    processes: usize,
    focus_taken: u64,
    focus_classes: Vec<String>,
    owner_desktop_windows: usize,
    test_desktop_windows: usize,
    test_desktop_shown: usize,
    /// Every shown window seen on the test desktop (class and size), each once.
    test_desktop_shown_kinds: Vec<String>,
}

/// Looks every WATCH_MS ms until `stop`: never on the owner's screen (no window of the run on the owner's desktop),
/// never the focus (the owner's foreground window never one of the run's).
fn watch(job: isize, desk: isize, stop: Arc<AtomicBool>, seen: Arc<Mutex<Seen>>) {
    let job = HANDLE(job as *mut c_void);
    let desk = HDESK(desk as *mut c_void);
    while !stop.load(Ordering::Relaxed) {
        let pids = job_pids(job);
        let fg = unsafe { GetForegroundWindow() };
        let mut fg_pid = 0u32;
        if !fg.is_invalid() {
            unsafe { GetWindowThreadProcessId(fg, Some(&mut fg_pid)) };
        }
        let (owner_all, _) = windows_of(None, &pids);
        let (test_all, test_shown) = windows_of(Some(desk), &pids);
        {
            let mut s = seen.lock().unwrap_or_else(|e| e.into_inner());
            s.polls += 1;
            s.processes = s.processes.max(pids.len());
            if fg_pid != 0 && pids.contains(&fg_pid) {
                s.focus_taken += 1;
                let class = class_name(fg);
                if !s.focus_classes.contains(&class) {
                    s.focus_classes.push(class);
                }
            }
            s.owner_desktop_windows = s.owner_desktop_windows.max(owner_all);
            s.test_desktop_windows = s.test_desktop_windows.max(test_all);
            s.test_desktop_shown = s.test_desktop_shown.max(test_shown.len());
            for kind in test_shown {
                if !s.test_desktop_shown_kinds.contains(&kind) {
                    s.test_desktop_shown_kinds.push(kind);
                }
            }
        }
        std::thread::sleep(Duration::from_millis(WATCH_MS));
    }
}

fn say(line: &Value) {
    // (the driver may be gone: nothing to tell then)
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "{line}");
    let _ = out.flush();
}

fn fail(why: String) -> ! {
    say(&json!({"event": "failed", "why": why}));
    std::process::exit(1);
}

fn ms_since(t: Instant) -> u64 {
    t.elapsed().as_millis() as u64
}

/// Waits until `done` says so, looking every 10 ms, for up to `limit`; Some(ms waited) or None when it ran out.
fn wait_for(limit: Duration, mut done: impl FnMut() -> bool) -> Option<u64> {
    let t = Instant::now();
    loop {
        if done() {
            return Some(ms_since(t));
        }
        if t.elapsed() >= limit {
            return None;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn port_file(work: &Path) -> PathBuf {
    work.join("webview").join("EBWebView").join("DevToolsActivePort")
}

fn main() {
    let args = parse_args(std::env::args().skip(1)).unwrap_or_else(|e| fail(e));
    let tf = time_factor();
    if !args.app.is_file() {
        fail(format!("no test build at {} (build it: cargo build in spikes\\S6-modal)", args.app.display()));
    }
    std::fs::create_dir_all(args.work.join("temp")).unwrap_or_else(|e| fail(format!("the run's folder: {e}")));

    // A desktop of its own, in this process's window station (WinSta0 on a person's session).
    let station = unsafe { GetProcessWindowStation() }.map(|s| object_name(HANDLE(s.0))).unwrap_or_default();
    let nanos = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map(|d| d.subsec_nanos()).unwrap_or(0);
    let name = format!("aeq-s6-{}-{nanos}", std::process::id());
    let desk = unsafe {
        CreateDesktopW(&HSTRING::from(name.as_str()), PCWSTR::null(), None, DESKTOP_CONTROL_FLAGS(0), DESKTOP_ALL, None)
    }
    .unwrap_or_else(|e| fail(format!("no desktop of its own for the test build ({}): not started", e.message())));
    let mut desktop: Vec<u16> = format!("{station}\\{name}").encode_utf16().chain([0]).collect();
    // Nothing the test build sends from its desktop may reach the owner's: else it doesn't start.
    let (sent, error) = input_from(desk).unwrap_or_else(|e| fail(e));
    if sent != 0 {
        let _ = unsafe { CloseDesktop(desk) };
        fail("input sent from the test desktop isn't refused by Windows: the test build is not started".to_owned());
    }

    let mut browser = String::from("--remote-debugging-port=0");
    if !args.browser_args.is_empty() {
        browser = format!("{browser} {}", args.browser_args);
    }
    let temp = args.work.join("temp").display().to_string();
    let mut set: Vec<(String, String)> = vec![
        ("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS".into(), browser),
        ("S6_WORK".into(), args.work.display().to_string()),
        ("TEMP".into(), temp.clone()),
        ("TMP".into(), temp),
    ];
    set.extend(args.env.iter().cloned());
    let block = env_block(std::env::vars_os(), &set);
    let exe = args.app.display().to_string();
    let mut command: Vec<u16> = format!("\"{exe}\"").encode_utf16().chain([0]).collect();
    let si = STARTUPINFOW {
        cb: size_of::<STARTUPINFOW>() as u32,
        lpDesktop: PWSTR(desktop.as_mut_ptr()),
        ..Default::default()
    };
    let mut pi = PROCESS_INFORMATION::default();
    // (no crash box anywhere: the run's processes inherit this error mode; the job sets it for any that resets it)
    unsafe { SetErrorMode(SEM_FAILCRITICALERRORS | SEM_NOGPFAULTERRORBOX) };
    let since = SystemTime::now();
    let started = Instant::now();
    unsafe {
        CreateProcessW(
            &HSTRING::from(exe.as_str()),
            Some(PWSTR(command.as_mut_ptr())),
            None,
            None,
            false,
            CREATE_NO_WINDOW | CREATE_UNICODE_ENVIRONMENT | CREATE_SUSPENDED,
            Some(block.as_ptr().cast()),
            &HSTRING::from(args.work.display().to_string()),
            &si,
            &mut pi,
        )
    }
    .unwrap_or_else(|e| fail(format!("the test build didn't start: {}", e.message())));
    let job = unsafe { CreateJobObjectW(None, PCWSTR::null()) }.unwrap_or_else(|e| fail(e.message()));
    let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
    limits.BasicLimitInformation.LimitFlags =
        JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE | JOB_OBJECT_LIMIT_DIE_ON_UNHANDLED_EXCEPTION;
    let joined = unsafe {
        SetInformationJobObject(
            job,
            JobObjectExtendedLimitInformation,
            (&limits as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
            size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
        )
        .and_then(|_| AssignProcessToJobObject(job, pi.hProcess))
    };
    if let Err(e) = joined {
        // (closing the job ends the suspended test build: it never ran outside a job)
        let _ = unsafe { CloseHandle(job) };
        fail(format!("the job object: {}", e.message()));
    }
    unsafe { ResumeThread(pi.hThread) };

    let seen = Arc::new(Mutex::new(Seen::default()));
    let stop = Arc::new(AtomicBool::new(false));
    let watcher = {
        let (seen, stop) = (seen.clone(), stop.clone());
        let (job, desk) = (job.0 as isize, desk.0 as isize);
        std::thread::spawn(move || watch(job, desk, stop, seen))
    };

    // The port of this start: a file from an earlier start in the same folder is older than `since`.
    let file = port_file(&args.work);
    let mut port = None;
    let found = wait_for(Duration::from_secs_f64(60.0 * tf), || {
        let fresh = std::fs::metadata(&file).and_then(|m| m.modified()).is_ok_and(|m| m >= since);
        if fresh {
            port = std::fs::read_to_string(&file).ok().as_deref().and_then(parse_port_file);
        }
        port.is_some() || unsafe { WaitForSingleObject(pi.hProcess, 0) } == WAIT_OBJECT_0
    });
    let Some((port, path)) = port else {
        let mut code = 0u32;
        let _ = unsafe { GetExitCodeProcess(pi.hProcess, &mut code) };
        stop.store(true, Ordering::Relaxed);
        let _ = watcher.join();
        let _ = unsafe { CloseHandle(job) };
        let why = if found.is_some() {
            format!("the test build ended (exit code {code}) before its browser opened the debugging port")
        } else {
            format!("no debugging port within {:.0} s ({})", 60.0 * tf, file.display())
        };
        fail(why);
    };
    say(&json!({
        "event": "port",
        "pid": pi.dwProcessId,
        "station": station,
        "desktop": name,
        "webview2": webview2_version(),
        "input_refused_error": error,
        "port": port,
        "ws": format!("ws://127.0.0.1:{port}{path}"),
        "ms_to_port": ms_since(started),
    }));

    // Until "stop", or the end of stdin (the driver's process gone, or it closed its end).
    let mut how = "input closed";
    for line in std::io::stdin().lock().lines() {
        match line.as_deref().map(str::trim) {
            Ok("stop") => {
                how = "stop";
                break;
            }
            Ok(_) => {}
            Err(_) => break,
        }
    }
    let asked = Instant::now();
    let mut ended_by_itself = unsafe { WaitForSingleObject(pi.hProcess, 0) } == WAIT_OBJECT_0;
    if how == "stop" && !ended_by_itself {
        let grace = (5_000.0 * tf) as u32;
        ended_by_itself = unsafe { WaitForSingleObject(pi.hProcess, grace) } == WAIT_OBJECT_0;
    }
    let ms_to_exit = ended_by_itself.then(|| ms_since(asked));
    let left_at_exit = job_pids(job).len();
    // (the web view's processes end by themselves once the test build has; the job ends any that don't)
    let ms_all_gone =
        if ended_by_itself { wait_for(Duration::from_secs_f64(3.0 * tf), || job_pids(job).is_empty()) } else { None };
    stop.store(true, Ordering::Relaxed);
    let _ = watcher.join();
    let mut code = 0u32;
    let exit_code = if ended_by_itself && unsafe { GetExitCodeProcess(pi.hProcess, &mut code) }.is_ok() {
        Some(code)
    } else {
        None
    };
    let _ = unsafe { CloseHandle(job) };
    let gone =
        wait_for(Duration::from_secs_f64(5.0 * tf), || unsafe { WaitForSingleObject(pi.hProcess, 0) == WAIT_OBJECT_0 })
            .is_some();
    let _ = unsafe { CloseHandle(pi.hThread) };
    let _ = unsafe { CloseHandle(pi.hProcess) };
    let _ = unsafe { CloseDesktop(desk) };
    let s = seen.lock().unwrap_or_else(|e| e.into_inner());
    say(&json!({
        "event": "ended",
        "how": how,
        "ended_by_itself": ended_by_itself,
        "exit_code": exit_code,
        "ms_to_exit": ms_to_exit,
        "left_at_exit": left_at_exit,
        "ms_all_gone": ms_all_gone,
        "test_build_gone": gone,
        "processes": s.processes,
        "polls": s.polls,
        "focus_taken": s.focus_taken,
        "focus_classes": s.focus_classes,
        "owner_desktop_windows": s.owner_desktop_windows,
        "test_desktop_windows": s.test_desktop_windows,
        "test_desktop_shown": s.test_desktop_shown,
        "test_desktop_shown_kinds": s.test_desktop_shown_kinds,
        "ms_alive": ms_since(started),
    }));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Result<Args, String> {
        parse_args(list.iter().map(|s| s.to_string()))
    }

    #[test]
    fn options_are_read_and_checked() {
        let a =
            args(&["--app", "C:/x/a.exe", "--work", "C:/w", "--env", "S6_NEVER_READY=find", "--browser-args", "--a"]);
        let a = a.expect("good options");
        assert_eq!(
            (a.env.as_slice(), a.browser_args.as_str()),
            (&[("S6_NEVER_READY".into(), "find".into())][..], "--a")
        );
        assert_eq!(args(&["--work", "C:/w"]), Err("--app is needed".into()));
        for bad in ["PATH=C:/x", "S6_WORK=C:/elsewhere", "S6_NO_VALUE"] {
            assert_eq!(
                args(&["--app", "a", "--work", "w", "--env", bad]),
                Err(format!("--env takes S6_NAME=value (not S6_WORK), not {bad}"))
            );
        }
        assert_eq!(args(&["--app"]), Err("--app needs a value".into()));
        assert_eq!(args(&["--quick"]), Err("unknown option --quick".into()));
    }

    #[test]
    fn the_port_file_is_read_only_when_whole() {
        let ws = "/devtools/browser/2c6f0b6e-0d0b-4b6a-9d43-0a4c1f2b9d11";
        assert_eq!(parse_port_file(&format!("53211\n{ws}\n")), Some((53211, ws.to_owned())));
        assert_eq!(parse_port_file(&format!("53211\r\n{ws}")), Some((53211, ws.to_owned())));
        // (half written, or not Chromium's)
        assert_eq!(parse_port_file("53211\n"), None);
        assert_eq!(parse_port_file("53211"), None);
        assert_eq!(parse_port_file(""), None);
        assert_eq!(parse_port_file(&format!("0\n{ws}")), None);
        assert_eq!(parse_port_file(&format!("port\n{ws}")), None);
        assert_eq!(parse_port_file("53211\n/json/version"), None);
    }

    #[test]
    fn the_environment_drops_webview2_and_s6_variables_and_is_sorted() {
        let base = [
            ("Path", "C:/bin"),
            ("webview2_user_data_folder", "C:/elsewhere"),
            ("S6_WRONG_ORDER", "1"),
            ("temp", "C:/t"),
        ]
        .map(|(k, v)| (OsString::from(k), OsString::from(v)));
        let set = [("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS", "--remote-debugging-port=0"), ("TEMP", "C:/w/temp")]
            .map(|(k, v)| (k.to_owned(), v.to_owned()));
        let block = env_block(base.into_iter(), &set);
        assert_eq!(&block[block.len() - 2..], &[0, 0], "the block ends with two NULs");
        let text = String::from_utf16(&block[..block.len() - 2]).expect("UTF-16");
        let vars: Vec<&str> = text.split('\0').collect();
        assert_eq!(
            vars,
            ["Path=C:/bin", "TEMP=C:/w/temp", "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=0"]
        );
    }

    #[test]
    fn a_value_that_isnt_unicode_goes_on_unchanged() {
        use std::os::windows::ffi::OsStringExt;
        // ("A", a lone half of a UTF-16 pair, "B")
        let odd = OsString::from_wide(&[0x41, 0xD800, 0x42]);
        let block = env_block([(OsString::from("ODD"), odd)].into_iter(), &[]);
        assert_eq!(block, [0x4F, 0x44, 0x44, 0x3D, 0x41, 0xD800, 0x42, 0, 0]);
    }
}
