//! e2e_launch: starts one test build of the app for an e2e test (web\tests\e2e\harness.mts starts it, one per test
//! file), never on the owner's screen (spikes\S1-e2e\DECISION.md's "Rules for G5's harness", S6's launcher):
//!
//!     e2e_launch --app <autoeq-studio.exe> --session <folder> [--env NAME=value]... [--arg <app option>]... [--test-copy | --installed]
//!
//! - The test build is a copy of the exe in <session>\program\ with test-build.txt beside it: its own names (the
//!   test build's channel, mutex and app id, "Timbre (test)"), never the owner's app. With --test-copy there is no
//!   test-build.txt: the app runs as the released one does, its folders in the session all the same (no port then).
//! - With --installed the exe is one that the test build's installer put inside the session (rust\check's trial of the
//!   installer): it starts where it is, with its own marks beside it (test-build.txt or no start), and keeps its data
//!   where an installed app does, in the session's APPDATA and LOCALAPPDATA.
//! - With --old <Python's exe> <start.py> the run also has AutoEQ Studio 1.7.17 (the take-over's tests): started beside
//!   the test build by "run-old" and "begin-old" on stdin, or in its place with --old-first. Only a test build of it
//!   whose start.py is inside the session, by the project's .venv or by its own "AutoEQ Studio.exe" there; and, as it
//!   knows none of the test build's guards, only with settings.json there saying no hotkeys and Offline.
//! - Every folder the app uses is inside the session (TS-B19): its data, your files, Documents, Downloads, APPDATA,
//!   LOCALAPPDATA, TEMP, Equalizer APO's config folder (a stand-in, empty) and EQ Switcher's settings; the app's own
//!   write guard is on for the session (AUTOEQSTUDIO_TEST_ROOTS); it registers no hotkey and shows no message box.
//!   The launcher refuses to start it when one of those isn't inside the session. The environment is this process's
//!   less every WEBVIEW2_* and AUTOEQSTUDIO_* variable, then the session's, then WebView2's debugging port.
//! - It holds <session>\launcher.lock (no sharing) while it runs, so the next e2e run's sweep leaves the session alone
//!   (web\tests\e2e\sweep.mts).
//! - It makes a Windows desktop of its own (never switched to; no desktop, no start) and checks that Windows refuses
//!   input sent from it; it starts the test build there, suspended, in a job object that ends it and every web view
//!   process with the run (no crash box anywhere), then lets it go.
//! - Once the browser has written its port for this start (<data>\WebView2\EBWebView\DevToolsActivePort), one JSON
//!   line goes to stdout: {"event": "port", "ws": "ws://127.0.0.1:<port>/devtools/browser/<id>", …}.
//! - "run --quit" on stdin starts the app once more in the same session, on the same desktop and in the same job, and
//!   says how it ended: {"event": "ran", "exit_code", …} (a second start, --quit, --uninstall). "begin --restarted"
//!   starts one that is to stay, and only says {"event": "begun", "pid"}; "begun" asks how the last one of these is:
//!   {"event": "begun", "exit_code"} (null while it runs).
//! - Then it watches the run (the owner's foreground window, the run's windows on the owner's desktop and its own)
//!   until a line "stop" comes on stdin or stdin ends (the test's process gone). After "stop" it waits for the test
//!   build to end by itself (the test asked it to quit), then closes the job and prints {"event": "ended", …}.
//!   A start that ends before the port (exit code, the start failed) prints {"event": "ended", …} at once.

use std::ffi::{OsStr, OsString, c_void};
use std::io::{BufRead, Write};
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

use base::files;
use serde_json::{Value, json};
use windows::Win32::Foundation::{CloseHandle, FILETIME, GetLastError, HANDLE, HWND, LPARAM, RECT, WAIT_OBJECT_0};
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::System::Diagnostics::Debug::{SEM_FAILCRITICALERRORS, SEM_NOGPFAULTERRORBOX, SetErrorMode};
use windows::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_DIE_ON_UNHANDLED_EXCEPTION,
    JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE, JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectBasicProcessIdList,
    JobObjectExtendedLimitInformation, QueryInformationJobObject, SetInformationJobObject,
};
use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX2};
use windows::Win32::System::StationsAndDesktops::{
    CloseDesktop, CreateDesktopW, DESKTOP_CONTROL_FLAGS, EnumDesktopWindows, GetProcessWindowStation,
    GetUserObjectInformationW, HDESK, SetThreadDesktop, UOI_NAME,
};
use windows::Win32::System::Threading::{
    CREATE_NO_WINDOW, CREATE_SUSPENDED, CREATE_UNICODE_ENVIRONMENT, CreateProcessW, GetExitCodeProcess,
    GetProcessTimes, OpenProcess, PROCESS_INFORMATION, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
    QueryFullProcessImageNameW, ResumeThread, STARTUPINFOW, TerminateProcess, WaitForSingleObject,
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
/// The settings of the test build a test may give (--env): its shorter waits and its fault at the start.
const TEST_SETTINGS: &[&str] =
    &["AUTOEQSTUDIO_READY_LIMIT_MS", "AUTOEQSTUDIO_WEBVIEW_LIFE_MS", "AUTOEQSTUDIO_FAIL_AT_START"];
/// --no-webview2: WebView2 looked for in a folder of the session that isn't there, as on a PC without it.
const BROWSER_FOLDER: &str = "WEBVIEW2_BROWSER_EXECUTABLE_FOLDER";
/// The app's options a test may give (--arg).
const APP_OPTIONS: &[&str] = &["--tray", "--restarted", "--quit", "--uninstall"];

#[derive(Debug, PartialEq)]
struct Args {
    app: PathBuf,
    session: PathBuf,
    env: Vec<(String, String)>,
    app_args: Vec<String>,
    /// A test copy rather than the test build: no test-build.txt, so the app runs as the released one does (its
    /// WEBVIEW2_* variables taken out, no test commands), with every folder in the session all the same.
    test_copy: bool,
    /// The exe is the test build's as its installer put it in the session.
    installed: bool,
    no_webview2: bool,
    old: Option<Old>,
    /// The run is 1.7.17's: the test build isn't started.
    old_first: bool,
}

/// AutoEQ Studio 1.7.17 in the run: the Python that runs it, and its start.py.
#[derive(Clone, Debug, PartialEq)]
struct Old {
    exe: PathBuf,
    start: PathBuf,
}

/// The project's Python for 1.7.17 from its folder: what its path ends with.
const VENV_PYTHON: &str = r"\.venv\scripts\pythonw.exe";
/// 1.7.17's own exe when it is installed (its Python, named and with the app's icon).
const OLD_EXE: &str = "AutoEQ Studio.exe";

impl Old {
    /// Its two files when it may start: a test build of 1.7.17 inside the session, by a Python that is its own or the
    /// project's.
    fn checked(&self, session: &Path) -> Result<Old, String> {
        let old = Old { exe: base::guard::long_path(&self.exe), start: base::guard::long_path(&self.start) };
        if !is_inside(&old.start, session) || !old.start.ends_with(r"app\start.py") || !old.start.is_file() {
            return Err(format!(
                "1.7.17 starts only from an app\\start.py inside the session, not {}",
                old.start.display()
            ));
        }
        if !old.start.with_file_name(base::places::TEST_BUILD_MARK).is_file() {
            return Err("1.7.17 starts only as a test build (no test-build.txt is beside its start.py)".to_owned());
        }
        let own = is_inside(&old.exe, session) && old.exe.ends_with(OLD_EXE);
        if !(own || old.exe.display().to_string().to_lowercase().ends_with(VENV_PYTHON)) || !old.exe.is_file() {
            return Err(format!(
                "{} is neither 1.7.17's own exe in the session nor the project's Python",
                old.exe.display()
            ));
        }
        Ok(old)
    }

    /// Why it may not start with the settings in this data folder (None: it may). It would take its two usual hotkeys
    /// from the owner's app, and go online for the lists, unless they say otherwise.
    fn settings_problem(data: &Path) -> Option<String> {
        let path = data.join("settings.json");
        let Some(settings) = std::fs::read(&path).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()) else {
            return Some(format!("1.7.17 isn't started without its settings ({})", path.display()));
        };
        let quiet = settings["hotkey"] == "" && settings["onoff_hotkey"] == "" && settings["offline"] == true;
        (!quiet).then(|| "1.7.17 starts only with both hotkeys empty and Offline on in its settings.json".to_owned())
    }

    /// Its command line's first two parts.
    fn command(&self) -> Vec<String> {
        [&self.exe, &self.start].map(|p| format!("\"{}\"", p.display())).to_vec()
    }
}

fn parse_args(mut it: impl Iterator<Item = String>) -> Result<Args, String> {
    let (mut app, mut session) = (None, None);
    let (mut env, mut app_args) = (Vec::new(), Vec::new());
    let (mut test_copy, mut installed, mut no_webview2) = (false, false, false);
    let (mut old, mut old_first) = (None, false);
    while let Some(k) = it.next() {
        let mut v = || it.next().ok_or_else(|| format!("{k} needs a value"));
        match k.as_str() {
            "--app" => app = Some(PathBuf::from(v()?)),
            "--session" => session = Some(PathBuf::from(v()?)),
            "--env" => {
                let pair = v()?;
                match pair.split_once('=') {
                    Some((name, value)) if TEST_SETTINGS.contains(&name) => {
                        env.push((name.to_owned(), value.to_owned()))
                    }
                    _ => {
                        return Err(format!(
                            "--env takes one of {} as NAME=value, not {pair}",
                            TEST_SETTINGS.join(", ")
                        ));
                    }
                }
            }
            "--old" => old = Some(Old { exe: PathBuf::from(v()?), start: PathBuf::from(v()?) }),
            "--old-first" => old_first = true,
            "--test-copy" => test_copy = true,
            "--installed" => installed = true,
            "--no-webview2" => no_webview2 = true,
            "--arg" => {
                let a = v()?;
                if !APP_OPTIONS.contains(&a.as_str()) {
                    return Err(format!("--arg takes one of {}, not {a}", APP_OPTIONS.join(", ")));
                }
                app_args.push(a);
            }
            _ => return Err(format!("unknown option {k}")),
        }
    }
    if test_copy && installed {
        return Err("--test-copy and --installed: give one of them".to_owned());
    }
    if old_first && old.is_none() {
        return Err("--old-first needs --old".to_owned());
    }
    Ok(Args {
        app: app.ok_or("--app is needed")?,
        session: session.ok_or("--session is needed")?,
        env,
        app_args,
        test_copy,
        installed,
        no_webview2,
        old,
        old_first,
    })
}

/// AUTOEQSTUDIO_TIME_FACTOR (testkit's rule): a finite number of at least 1 makes every wait that many times longer.
fn time_factor() -> f64 {
    std::env::var("AUTOEQSTUDIO_TIME_FACTOR")
        .ok()
        .and_then(|v| v.trim().parse::<f64>().ok())
        .filter(|f| f.is_finite() && *f >= 1.0)
        .unwrap_or(1.0)
}

/// The session's folders: what the test build is given as each of its places.
struct Folders {
    program: PathBuf,
    studio: PathBuf,
    data: PathBuf,
    home: PathBuf,
    tmp: PathBuf,
    apo: PathBuf,
}

impl Folders {
    fn of(session: &Path) -> Folders {
        let studio = session.join("studio");
        Folders {
            program: session.join("program"),
            data: studio.join("data"),
            studio,
            home: session.join("home"),
            tmp: session.join("tmp"),
            apo: session.join("apo"),
        }
    }

    /// The test build's variables for its places (as testkit's session and tests\helpers\session.py set them), its
    /// guard, and no hotkeys and no message box.
    fn variables(&self, session: &Path) -> Vec<(String, String)> {
        let t = |p: PathBuf| p.display().to_string();
        let roaming = self.home.join("AppData").join("Roaming");
        let local = self.home.join("AppData").join("Local");
        vec![
            ("USERPROFILE".into(), t(self.home.clone())),
            ("APPDATA".into(), t(roaming)),
            ("LOCALAPPDATA".into(), t(local)),
            ("TEMP".into(), t(self.tmp.clone())),
            ("TMP".into(), t(self.tmp.clone())),
            ("AUTOEQSTUDIO_ROOT".into(), t(self.studio.clone())),
            ("AUTOEQSTUDIO_DATA".into(), t(self.data.clone())),
            ("AUTOEQSTUDIO_DOCUMENTS".into(), t(self.home.join("Documents"))),
            ("AUTOEQSTUDIO_DOWNLOADS".into(), t(self.home.join("Downloads"))),
            ("AUTOEQSTUDIO_APO_CONFIG".into(), t(self.apo.join("config"))),
            ("AUTOEQSTUDIO_APO_INSTALL".into(), t(self.apo.clone())),
            ("AUTOEQSTUDIO_OLD_SETTINGS".into(), t(session.join("old").join("settings.json"))),
            ("AUTOEQSTUDIO_TEST_ROOTS".into(), t(session.to_path_buf())),
            ("AUTOEQSTUDIO_NO_HOTKEYS".into(), "1".into()),
            ("AUTOEQSTUDIO_NO_MESSAGE_BOX".into(), "1".into()),
        ]
    }

    /// The installed test build's folder in AppData's `part`: over 1.7.17 it is the one with 1.7.17's name (base::places).
    fn installed(&self, part: &str) -> PathBuf {
        let top = self.home.join("AppData").join(part);
        let old = top.join(base::places::OLD_TEST_NAME);
        if old.is_dir() { old } else { top.join(base::places::TEST_NAME) }
    }

    /// Where the app keeps its settings: its data folder, or the installed app's.
    fn settings(&self, installed: bool) -> PathBuf {
        if installed { self.installed("Roaming") } else { self.data.clone() }
    }

    /// Where the test build's browser writes its port: its web view folder (the app's names::webview_folder: in its
    /// local folder when installed, else in its data folder).
    fn port_file(&self, installed: bool) -> PathBuf {
        let data = if installed { self.installed("Local") } else { self.data.clone() };
        data.join("WebView2").join("EBWebView").join("DevToolsActivePort")
    }
}

/// The variables that must each name a folder inside the session (TS-B19: data, your files, APO's config folder, EQ
/// Switcher's settings, Documents, Downloads, APPDATA, LOCALAPPDATA, TEMP).
const MUST_BE_INSIDE: &[&str] = &[
    "AUTOEQSTUDIO_DATA",
    "AUTOEQSTUDIO_ROOT",
    "AUTOEQSTUDIO_APO_CONFIG",
    "AUTOEQSTUDIO_OLD_SETTINGS",
    "AUTOEQSTUDIO_DOCUMENTS",
    "AUTOEQSTUDIO_DOWNLOADS",
    "APPDATA",
    "LOCALAPPDATA",
    "TEMP",
    "TMP",
    "USERPROFILE",
    "AUTOEQSTUDIO_TEST_ROOTS",
];

/// The two of them that an installed app isn't given: it works its folders out from APPDATA, LOCALAPPDATA and Documents.
const NOT_INSTALLED: &[&str] = &["AUTOEQSTUDIO_DATA", "AUTOEQSTUDIO_ROOT"];

fn is_inside(path: &Path, session: &Path) -> bool {
    let (p, s) = (base::guard::long_form(path), base::guard::long_form(session));
    p == s || p.starts_with(&format!("{}\\", s.trim_end_matches('\\')))
}

/// Why the test build may not start with these variables (None: it may): one of MUST_BE_INSIDE missing or outside the
/// session (copy_env_problem's successor).
fn env_problem(vars: &[(String, String)], session: &Path, installed: bool) -> Option<String> {
    let inside = |v: &str| is_inside(Path::new(v), session);
    for name in MUST_BE_INSIDE.iter().filter(|n| !installed || !NOT_INSTALLED.contains(n)) {
        match vars.iter().rev().find(|(k, _)| k.eq_ignore_ascii_case(name)) {
            None => return Some(format!("{name} isn't given")),
            Some((_, v)) if !inside(v) => return Some(format!("{name} is outside the session: {v}")),
            _ => {}
        }
    }
    None
}

/// What Chromium writes in DevToolsActivePort: the port on the first line, the browser's own path on the second.
fn parse_port_file(text: &str) -> Option<(u16, String)> {
    let mut lines = text.lines().map(str::trim);
    let port = lines.next()?.parse::<u16>().ok().filter(|p| *p > 0)?;
    let path = lines.next()?.to_owned();
    path.starts_with("/devtools/browser/").then_some((port, path))
}

/// The test build's environment block: this process's variables less any WEBVIEW2_* or AUTOEQSTUDIO_* one and the
/// OneDrive folders (they would change its browser, its places or its run), plus `set`; sorted by name without regard
/// to case, as CreateProcess asks. Windows' own strings throughout.
fn env_block(base: impl Iterator<Item = (OsString, OsString)>, set: &[(String, String)]) -> Vec<u16> {
    let upper = |k: &OsStr| k.to_string_lossy().to_uppercase();
    let taken = |k: &OsStr| {
        let up = upper(k);
        up.starts_with("WEBVIEW2_")
            || up.starts_with("PYTHON")
            || up.starts_with("AUTOEQSTUDIO_")
            || up.starts_with("ONEDRIVE")
            || matches!(up.as_str(), "HOMEDRIVE" | "HOMEPATH" | "TMPDIR")
            || set.iter().any(|(s, _)| s.to_uppercase() == up)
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
/// when Windows won't make its window the foreground one, sends an Alt press and release (tao 0.38.0 window.rs,
/// force_window_active); from the test desktop that must reach nobody. Tried with the most harmless input there is,
/// a mouse move of 0 pixels, from a thread of this program put on the test desktop: (0, 5) is "refused, access denied".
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

/// A program of the run, as the watch found it when it was new: what it is can't be asked any more once it ends.
#[derive(Clone, Debug, PartialEq)]
struct Program {
    pid: u32,
    /// The exe's name.
    name: String,
    /// What its command line says it is there for (`role_of`); the rest of the command line is never kept.
    role: String,
    parent: u32,
    /// When Windows made it (100 ns since 1601; 0: not known).
    made: u64,
    /// How long after the run's start the watch missed it for the first time (ms; None: it is there).
    gone: Option<u64>,
}

/// What the watch saw over the whole run.
#[derive(Default)]
struct Seen {
    programs: Vec<Program>,
    polls: u64,
    processes: usize,
    focus_taken: u64,
    owner_desktop_windows: usize,
    test_desktop_shown: usize,
    /// Every shown window seen on the test desktop (class and size), each once.
    test_desktop_shown_kinds: Vec<String>,
}

/// Looks every WATCH_MS ms until `stop`: never on the owner's screen (no window of the run on the owner's desktop),
/// never the focus (the owner's foreground window never one of the run's); and which programs the run has.
fn watch(job: isize, desk: isize, started: Instant, stop: Arc<AtomicBool>, seen: Arc<Mutex<Seen>>) {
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
        let (_, test_shown) = windows_of(Some(desk), &pids);
        {
            let mut s = seen.lock().unwrap_or_else(|e| e.into_inner());
            note_programs(&mut s.programs, &pids, ms_since(started), program);
            s.polls += 1;
            s.processes = s.processes.max(pids.len());
            s.focus_taken += u64::from(fg_pid != 0 && pids.contains(&fg_pid));
            s.owner_desktop_windows = s.owner_desktop_windows.max(owner_all);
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
    // (the test may be gone: nothing to tell then)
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

#[link(name = "ntdll")]
unsafe extern "system" {
    /// Windows' own answer about another process, its command line and its parent among it, with no right to read its
    /// memory (winternl.h; the command line since Windows 8.1).
    fn NtQueryInformationProcess(
        process: HANDLE,
        class: u32,
        information: *mut c_void,
        length: u32,
        needed: *mut u32,
    ) -> i32;
}

/// The process that started this one, and its base priority (8 is Windows' usual one; at 4 it runs only when no other
/// program wants the processor).
fn parent_and_priority(process: HANDLE) -> Option<(u32, i32)> {
    // (PROCESS_BASIC_INFORMATION: six words, the priority the fourth, the parent's number the last)
    let mut words = [0usize; 6];
    let (class, size) = (0, size_of_val(&words) as u32);
    // SAFETY: the buffer is that structure's size, and the answer is written there only.
    let status =
        unsafe { NtQueryInformationProcess(process, class, words.as_mut_ptr().cast(), size, std::ptr::null_mut()) };
    (status >= 0).then_some((words[5] as u32, words[3] as i32))
}

/// A program's base priority now (a web view's browser lowers its page's while the window is hidden).
fn priority(pid: u32) -> Option<i32> {
    let p = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.ok()?;
    let got = parent_and_priority(p);
    let _ = unsafe { CloseHandle(p) };
    got.map(|(_, priority)| priority)
}

/// The command line of a process that runs (none once it has ended).
fn command_line(process: HANDLE) -> Option<String> {
    // (ProcessCommandLineInformation: a UNICODE_STRING, its text in the same buffer; 64 KB hold the longest there is)
    let mut words = vec![0usize; 9_000];
    let (class, size) = (60, (words.len() * size_of::<usize>()) as u32);
    // SAFETY: the buffer is as long as said, aligned as UNICODE_STRING asks, and the answer is written there only.
    let status =
        unsafe { NtQueryInformationProcess(process, class, words.as_mut_ptr().cast(), size, std::ptr::null_mut()) };
    if status < 0 {
        return None;
    }
    let bytes = words[0] & 0xffff;
    // (the text follows the UNICODE_STRING, which is 16 bytes long)
    let text: Vec<u16> = words[2..].iter().flat_map(|w| (0..4).map(move |i| (w >> (16 * i)) as u16)).collect();
    Some(String::from_utf16_lossy(&text[..(bytes / 2).min(text.len())]))
}

/// What a program is there for, by its command line's --type (and --utility-sub-type), and nothing else of it: the
/// folders and names in it are nobody's business. A web view's browser itself has no --type.
fn role_of(command: &str) -> String {
    let after = |option: &str| {
        let rest = &command[command.find(option)? + option.len()..];
        let word: String = rest.chars().take_while(|c| c.is_ascii_alphanumeric() || "-_.".contains(*c)).collect();
        Some(format!("{}{word}", &option[1..]))
    };
    match (after(" --type="), after(" --utility-sub-type=")) {
        (None, _) => "no --type".to_owned(),
        (Some(kind), None) => kind,
        (Some(kind), Some(sub)) => format!("{kind} {sub}"),
    }
}

fn program(pid: u32) -> Program {
    let mut found = Program { pid, name: "(gone)".to_owned(), role: String::new(), parent: 0, made: 0, gone: None };
    let Ok(p) = (unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }) else { return found };
    let mut name = [0u16; 1024];
    let mut len = name.len() as u32;
    let got = unsafe { QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(name.as_mut_ptr()), &mut len) };
    let name = String::from_utf16_lossy(&name[..if got.is_ok() { len as usize } else { 0 }]);
    found.name = name.rsplit('\\').next().unwrap_or_default().to_owned();
    found.role = command_line(p).map_or_else(|| "ending".to_owned(), |c| role_of(&c));
    found.parent = parent_and_priority(p).map_or(0, |(parent, _)| parent);
    let mut times = [FILETIME::default(); 4];
    let [made, exit, kernel, user] = &mut times;
    if unsafe { GetProcessTimes(p, made, exit, kernel, user) }.is_ok() {
        found.made = u64::from(made.dwHighDateTime) << 32 | u64::from(made.dwLowDateTime);
    }
    let _ = unsafe { CloseHandle(p) };
    found
}

/// The run's programs brought up to date: a new number asked about once, one that isn't there any more noted as gone.
fn note_programs(programs: &mut Vec<Program>, pids: &[u32], at: u64, ask: impl Fn(u32) -> Program) {
    for p in programs.iter_mut().filter(|p| p.gone.is_none() && !pids.contains(&p.pid)) {
        p.gone = Some(at);
    }
    for &pid in pids {
        if !programs.iter().any(|p| p.pid == pid && p.gone.is_none()) {
            programs.push(ask(pid));
        }
    }
}

/// Now, as Windows counts a process's time (100 ns since 1601).
fn windows_now() -> u64 {
    // (1970 is 11,644,473,600 s after 1601)
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |d| (d.as_nanos() / 100) as u64 + 11_644_473_600 * 10_000_000)
}

/// The programs of the run that are there now, in words: "msedgewebview2.exe 4312 (--type=crashpad-handler), started by
/// msedgewebview2.exe 4100, 12.3 s old, priority 8".
fn there(programs: &[Program], now: u64, priority: impl Fn(u32) -> Option<i32>) -> Vec<String> {
    let parent = |pid: u32| match programs.iter().rev().find(|p| p.pid == pid) {
        Some(p) => format!("{} {pid}{}", p.name, if p.gone.is_some() { " (gone)" } else { "" }),
        None => format!("{pid}, not of the run"),
    };
    programs
        .iter()
        .filter(|p| p.gone.is_none())
        .map(|p| {
            let age =
                if p.made == 0 { "?".to_owned() } else { format!("{:.1}", now.saturating_sub(p.made) as f64 / 1e7) };
            let level = priority(p.pid).map_or_else(|| "?".to_owned(), |n| n.to_string());
            let by = parent(p.parent);
            format!("{} {} ({}), started by {by}, {age} s old, priority {level}", p.name, p.pid, p.role)
        })
        .collect()
}

/// The run's processes and windows shown, and the test build's memory, measured from outside as Task Manager does:
/// its private bytes (commit), its working set and its private working set (Task Manager's "Memory" column), in bytes.
fn measure(job: HANDLE, process: HANDLE, desk: HDESK, seen: &Mutex<Seen>, started: Instant) -> Value {
    let pids = job_pids(job);
    let programs = {
        let mut s = seen.lock().unwrap_or_else(|e| e.into_inner());
        note_programs(&mut s.programs, &pids, ms_since(started), program);
        there(&s.programs, windows_now(), priority)
    };
    let (_, shown) = windows_of(Some(desk), &pids);
    let mut m =
        PROCESS_MEMORY_COUNTERS_EX2 { cb: size_of::<PROCESS_MEMORY_COUNTERS_EX2>() as u32, ..Default::default() };
    let read = unsafe { GetProcessMemoryInfo(process, (&mut m as *mut PROCESS_MEMORY_COUNTERS_EX2).cast(), m.cb) };
    json!({
        "event": "measure",
        "processes": pids.len(),
        "programs": programs,
        // (the run's windows shown on its desktop now, each its class and size)
        "shown": shown,
        "private": read.is_ok().then_some(m.PrivateUsage),
        "working_set": read.is_ok().then_some(m.WorkingSetSize),
        "private_working_set": read.is_ok().then_some(m.PrivateWorkingSetSize),
        "alive": unsafe { WaitForSingleObject(process, 0) } != WAIT_OBJECT_0,
    })
}

/// The app started once more, for "run" and "begin" on stdin (`start` starts it, suspended or not, in the run's job).
struct Again {
    pi: PROCESS_INFORMATION,
    started: Instant,
}

impl Again {
    /// Its exit code once it has ended, waited for up to `limit`.
    fn ended(&self, limit: Duration) -> Option<u32> {
        let mut code = 0u32;
        // SAFETY: the handle is this value's own, open until it is dropped.
        let done = unsafe { WaitForSingleObject(self.pi.hProcess, limit.as_millis() as u32) } == WAIT_OBJECT_0;
        (done && unsafe { GetExitCodeProcess(self.pi.hProcess, &mut code) }.is_ok()).then_some(code)
    }
}

impl Drop for Again {
    fn drop(&mut self) {
        // SAFETY: both handles came from CreateProcessW and are closed here only.
        let _ = unsafe { CloseHandle(self.pi.hThread) };
        let _ = unsafe { CloseHandle(self.pi.hProcess) };
    }
}

/// The options after "run" or "begin", each one that the app has.
fn again_options(line: &str) -> Result<Vec<&str>, String> {
    let options: Vec<&str> = line.split_whitespace().skip(1).collect();
    match options.iter().find(|a| !APP_OPTIONS.contains(a)) {
        Some(a) => Err(format!("{a} isn't an option of the app")),
        None => Ok(options),
    }
}

/// A program started suspended on the run's desktop, with this environment, in its exe's folder.
fn start_suspended(
    exe: &Path,
    command: &[String],
    block: &[u16],
    desktop: &mut [u16],
) -> Result<PROCESS_INFORMATION, String> {
    let mut line: Vec<u16> = command.join(" ").encode_utf16().chain([0]).collect();
    let si = STARTUPINFOW {
        cb: size_of::<STARTUPINFOW>() as u32,
        lpDesktop: PWSTR(desktop.as_mut_ptr()),
        ..Default::default()
    };
    let mut pi = PROCESS_INFORMATION::default();
    unsafe {
        CreateProcessW(
            &HSTRING::from(exe.as_os_str()),
            Some(PWSTR(line.as_mut_ptr())),
            None,
            None,
            false,
            CREATE_NO_WINDOW | CREATE_UNICODE_ENVIRONMENT | CREATE_SUSPENDED,
            Some(block.as_ptr().cast()),
            &HSTRING::from(exe.parent().unwrap_or(exe).as_os_str()),
            &si,
            &mut pi,
        )
    }
    .map(|()| pi)
    .map_err(|e| format!("{} didn't start: {}", exe.display(), e.message()))
}

/// The suspended test build put in the job that ends it, and every process it starts, with the run. When Windows
/// refuses, the test build is ended there and then (it never ran a line), and its handles and the job's are closed:
/// the refusal's words.
fn contain(job: HANDLE, pi: &PROCESS_INFORMATION) -> Result<(), String> {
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
    let Err(e) = joined else { return Ok(()) };
    // (closing the job wouldn't end it: a process the job refused isn't in it. TerminateProcess only starts the end,
    // so it is waited for: nothing of the test build is left when the launcher says it failed)
    let ended = unsafe { TerminateProcess(pi.hProcess, 1) }
        .map(|()| unsafe { WaitForSingleObject(pi.hProcess, 5_000) } == WAIT_OBJECT_0);
    let _ = unsafe { CloseHandle(pi.hThread) };
    let _ = unsafe { CloseHandle(pi.hProcess) };
    let _ = unsafe { CloseHandle(job) };
    Err(match ended {
        Ok(true) => format!("the job object: {}", e.message()),
        Ok(false) => format!("the job object: {}; the suspended test build didn't end within 5 s", e.message()),
        Err(t) => {
            format!("the job object: {}; the suspended test build couldn't be ended: {}", e.message(), t.message())
        }
    })
}

/// The test build in the session: a copy of the exe in program\ with test-build.txt beside it, and the session's
/// folders made.
fn prepare(args: &Args, f: &Folders, session: &Path) -> Result<PathBuf, String> {
    if args.installed {
        let exe = base::guard::long_path(&args.app);
        if !is_inside(&exe, session) {
            return Err(format!("--installed starts only an exe inside the session, not {}", exe.display()));
        }
        if !exe.with_file_name(base::places::TEST_BUILD_MARK).is_file() {
            return Err("--installed starts only the test build (no test-build.txt is beside the exe)".to_owned());
        }
        return Ok(exe);
    }
    let name = args.app.file_name().ok_or("the app has no file name")?;
    let exe = f.program.join(name);
    for folder in [
        &f.program,
        &f.data,
        &f.tmp,
        &f.home.join("Documents"),
        &f.home.join("Downloads"),
        &f.home.join("AppData").join("Roaming"),
        &f.home.join("AppData").join("Local"),
        &f.apo.join("config"),
    ] {
        files::make_folder(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    }
    files::copy_atomic(&args.app, &exe, 3).map_err(|e| format!("the test build's copy: {e}"))?;
    if !args.test_copy {
        files::write_atomic(&f.program.join("test-build.txt"), b"The e2e tests' test build\r\n")
            .map_err(|e| format!("test-build.txt: {e}"))?;
    }
    Ok(exe)
}

fn main() {
    base::guard::start();
    let args = parse_args(std::env::args().skip(1)).unwrap_or_else(|e| fail(e));
    let tf = time_factor();
    if !args.app.is_file() {
        fail(format!("no app at {} (cargo build -p autoeq-studio --features custom-protocol)", args.app.display()));
    }
    let session = base::guard::long_path(&args.session);
    let f = Folders::of(&session);
    let mut set = f.variables(&session);
    if args.installed {
        set.retain(|(k, _)| !NOT_INSTALLED.contains(&k.as_str()));
    }
    if let Some(why) = env_problem(&set, &session, args.installed) {
        fail(format!("not started: {why}"));
    }
    if args.no_webview2 {
        set.push((BROWSER_FOLDER.into(), session.join("no WebView2 here").display().to_string()));
    }
    let old = args.old.as_ref().map(|o| o.checked(&session).unwrap_or_else(|e| fail(e)));
    let exe = match &old {
        Some(old) if args.old_first => old.exe.clone(),
        _ => prepare(&args, &f, &session).unwrap_or_else(|e| fail(e)),
    };
    // (held until the launcher ends, however it ends: the next e2e run's sweep never takes the session of a run whose
    // test build may still run, web\tests\e2e\sweep.mts)
    let _held =
        files::open_exclusive(&session.join("launcher.lock")).unwrap_or_else(|e| fail(format!("launcher.lock: {e}")));

    // A desktop of its own, in this process's window station (WinSta0 on a person's session).
    let station = unsafe { GetProcessWindowStation() }.map(|s| object_name(HANDLE(s.0))).unwrap_or_default();
    let nanos = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map(|d| d.subsec_nanos()).unwrap_or(0);
    let name = format!("aeq-e2e-{}-{nanos}", std::process::id());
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

    set.push((
        "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS".into(),
        // (no graphics card: with it, the driver kept the test build's shaders in %LOCALAPPDATA%: S2)
        "--remote-debugging-port=0 --disable-gpu".into(),
    ));
    set.extend(args.env.iter().cloned());
    let block = env_block(std::env::vars_os(), &set);
    // (no crash box anywhere: the run's processes inherit this error mode; the job sets it for any that resets it)
    unsafe { SetErrorMode(SEM_FAILCRITICALERRORS | SEM_NOGPFAULTERRORBOX) };
    let since = SystemTime::now();
    let started = Instant::now();
    // (1.7.17's: no worker processes started ahead, and no __pycache__ in its folder)
    set.extend([("AUTOEQSTUDIO_PRELOAD".into(), "0".into()), ("PYTHONDONTWRITEBYTECODE".into(), "1".into())]);
    let old_block = env_block(std::env::vars_os(), &set);
    // The test build, or 1.7.17, started on the run's desktop with its environment, suspended.
    let data = f.settings(args.installed);
    let mut start = |old_app: bool, options: &[&str]| {
        let options = options.iter().map(|o| (*o).to_owned());
        if !old_app {
            let command: Vec<String> = std::iter::once(format!("\"{}\"", exe.display())).chain(options).collect();
            return start_suspended(&exe, &command, &block, &mut desktop);
        }
        let old = old.as_ref().ok_or("this run has no 1.7.17 (--old)")?;
        if let Some(why) = Old::settings_problem(&data) {
            return Err(why);
        }
        let command: Vec<String> = old.command().into_iter().chain(options).collect();
        start_suspended(&old.exe, &command, &old_block, &mut desktop)
    };
    let options: Vec<&str> = args.app_args.iter().map(String::as_str).collect();
    let pi = start(args.old_first, &options).unwrap_or_else(|e| fail(e));
    let job = unsafe { CreateJobObjectW(None, PCWSTR::null()) }.unwrap_or_else(|e| fail(e.message()));
    if let Err(why) = contain(job, &pi) {
        let _ = unsafe { CloseDesktop(desk) };
        fail(why);
    }
    unsafe { ResumeThread(pi.hThread) };

    let seen = Arc::new(Mutex::new(Seen::default()));
    let stop = Arc::new(AtomicBool::new(false));
    let watcher = {
        let (seen, stop) = (seen.clone(), stop.clone());
        let (job, desk) = (job.0 as isize, desk.0 as isize);
        std::thread::spawn(move || watch(job, desk, started, stop, seen))
    };
    let exited = || unsafe { WaitForSingleObject(pi.hProcess, 0) } == WAIT_OBJECT_0;
    let exit_code = || {
        let mut code = 0u32;
        unsafe { GetExitCodeProcess(pi.hProcess, &mut code) }.ok().map(|()| code)
    };

    // The port of this start (a file from an earlier start in the same folder is older than `since`), or the test
    // build's end (a start with no window, or one that failed).
    let mut port = None;
    // (no port comes with --tray, which makes no window, nor from a test copy, which takes WebView2's variables out of
    // its environment as the released app does: it is told started at once; --quit and --uninstall make no window
    // either, and end by themselves)
    let no_port = args.app_args.iter().any(|a| a == "--tray") || args.test_copy || args.old_first;
    let waits_for_port = !no_port && !args.app_args.iter().any(|a| a == "--quit" || a == "--uninstall");
    let found = wait_for(Duration::from_secs_f64(60.0 * tf), || {
        if no_port {
            return true;
        }
        // (asked each time: the app's first start makes its folder)
        let file = f.port_file(args.installed);
        if waits_for_port && std::fs::metadata(&file).and_then(|m| m.modified()).is_ok_and(|m| m >= since) {
            port = std::fs::read_to_string(&file).ok().as_deref().and_then(parse_port_file);
        }
        port.is_some() || exited()
    });
    let first = match &port {
        Some((p, path)) => json!({
            "event": "port",
            "pid": pi.dwProcessId,
            "desktop": name,
            "webview2": webview2_version(),
            "input_refused_error": error,
            "port": p,
            "ws": format!("ws://127.0.0.1:{p}{path}"),
            "ms_to_port": ms_since(started),
        }),
        None if no_port => json!({"event": "started", "pid": pi.dwProcessId, "desktop": name, "ms": ms_since(started)}),
        None if found.is_some() => json!({"event": "exited", "exit_code": exit_code(), "ms": ms_since(started)}),
        None => {
            stop.store(true, Ordering::Relaxed);
            let _ = watcher.join();
            let _ = unsafe { CloseHandle(job) };
            fail(format!("no debugging port within {:.0} s ({})", 60.0 * tf, f.port_file(args.installed).display()));
        }
    };
    say(&first);

    // Until "stop" (the test asked the test build to quit: it gets time to end by itself) or "end" (it is ended with
    // the job at once), or the end of stdin (the test's process gone, or it closed its end). "measure" asks for the
    // run's processes and the test build's memory (the tray's budget, TS-A163).
    // ("run" and "begin": the test build started once more; "run-old" and "begin-old": 1.7.17)
    let mut again = |line: &str| {
        let old_app = line.split_whitespace().next().is_some_and(|w| w.ends_with("-old"));
        let pi = start(old_app, &again_options(line)?)?;
        if let Err(e) = unsafe { AssignProcessToJobObject(job, pi.hProcess) } {
            let _ = unsafe { TerminateProcess(pi.hProcess, 1) };
            return Err(format!("the job object: {}", e.message()));
        }
        unsafe { ResumeThread(pi.hThread) };
        Ok(Again { pi, started: Instant::now() })
    };
    let mut begun: Option<Again> = None;
    let mut how = "input closed";
    for line in std::io::stdin().lock().lines() {
        match line.as_deref().map(str::trim) {
            Ok("stop") => {
                how = "stop";
                break;
            }
            Ok("end") => {
                how = "end";
                break;
            }
            Ok("measure") => say(&measure(job, pi.hProcess, desk, &seen, started)),
            Ok("begun") => {
                let code = begun.as_ref().and_then(|a| a.ended(Duration::ZERO));
                say(&json!({"event": "begun", "pid": begun.as_ref().map(|a| a.pi.dwProcessId), "exit_code": code}));
            }
            Ok(more) if more.starts_with("begin") => match again(more) {
                Ok(a) => {
                    say(&json!({"event": "begun", "pid": a.pi.dwProcessId, "exit_code": null}));
                    begun = Some(a);
                }
                Err(why) => say(&json!({"event": "refused", "why": why})),
            },
            Ok(more) if more.starts_with("run") => match again(more) {
                Ok(a) => {
                    let code = a.ended(Duration::from_secs_f64(30.0 * tf));
                    say(&json!({"event": "ran", "exit_code": code, "ms": ms_since(a.started)}));
                }
                Err(why) => say(&json!({"event": "refused", "why": why})),
            },
            Ok(_) => {}
            Err(_) => break,
        }
    }
    let asked = Instant::now();
    let mut ended_by_itself = exited();
    if how == "stop" && !ended_by_itself {
        let grace = (5_000.0 * tf) as u32;
        ended_by_itself = unsafe { WaitForSingleObject(pi.hProcess, grace) } == WAIT_OBJECT_0;
    }
    let ms_to_exit = ended_by_itself.then(|| ms_since(asked));
    // (the web view's processes end by themselves once the test build has; the job ends any that don't)
    let asked_at = asked.duration_since(started).as_millis() as u64;
    let look = || {
        let pids = job_pids(job);
        let mut s = seen.lock().unwrap_or_else(|e| e.into_inner());
        note_programs(&mut s.programs, &pids, ms_since(started), program);
        pids.is_empty()
    };
    let ms_all_gone = if ended_by_itself { wait_for(Duration::from_secs_f64(3.0 * tf), look) } else { None };
    let (left, went) = {
        let s = seen.lock().unwrap_or_else(|e| e.into_inner());
        let left = if ended_by_itself { there(&s.programs, windows_now(), priority) } else { Vec::new() };
        let went: Vec<Value> = (s.programs.iter())
            .filter_map(|p| Some(json!([format!("{} ({})", p.name, p.role), p.gone?.checked_sub(asked_at)?])))
            .collect();
        (left, went)
    };
    stop.store(true, Ordering::Relaxed);
    let _ = watcher.join();
    let code = if ended_by_itself { exit_code() } else { None };
    let _ = unsafe { CloseHandle(job) };
    let gone = wait_for(Duration::from_secs_f64(5.0 * tf), exited).is_some();
    let _ = unsafe { CloseHandle(pi.hThread) };
    let _ = unsafe { CloseHandle(pi.hProcess) };
    let _ = unsafe { CloseDesktop(desk) };
    let s = seen.lock().unwrap_or_else(|e| e.into_inner());
    say(&json!({
        "event": "ended",
        "how": how,
        "ended_by_itself": ended_by_itself,
        "exit_code": code,
        "ms_to_exit": ms_to_exit,
        "ms_all_gone": ms_all_gone,
        "left": left,
        // (which programs ended after the end was asked for, and how long after, in ms)
        "went": went,
        "test_build_gone": gone,
        "processes": s.processes,
        "polls": s.polls,
        "focus_taken": s.focus_taken,
        "owner_desktop_windows": s.owner_desktop_windows,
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
        let mut c = testkit::checks();
        let good = args(&[
            "--app",
            "C:/x/a.exe",
            "--session",
            "C:/s",
            "--env",
            "AUTOEQSTUDIO_WEBVIEW_LIFE_MS=1500",
            "--arg",
            "--tray",
            "--test-copy",
        ]);
        let refused = [
            args(&["--session", "C:/s"]),
            args(&["--app", "a", "--session", "s", "--env", "AUTOEQSTUDIO_DATA=C:/elsewhere"]),
            args(&["--app", "a", "--session", "s", "--env", "PATH=C:/x"]),
            args(&["--app", "a", "--session", "s", "--arg", "-stylesheet"]),
            args(&["--app"]),
            args(&["--quick"]),
            args(&["--app", "a", "--session", "s", "--test-copy", "--installed"]),
            args(&["--app", "a", "--session", "s", "--old", "C:/x/pythonw.exe"]),
            args(&["--app", "a", "--session", "s", "--old-first"]),
        ];
        c.check(
            "e2e launcher: its options are read, and a folder, an unknown setting or option is refused",
            good.as_ref().is_ok_and(|a| {
                a.env == [("AUTOEQSTUDIO_WEBVIEW_LIFE_MS".to_owned(), "1500".to_owned())]
                    && a.app_args == ["--tray"]
                    && a.test_copy
            }) && refused.iter().all(Result::is_err),
            &(good, refused),
        );
    }

    #[test]
    fn a_program_is_named_by_its_type_alone() {
        let mut c = testkit::checks();
        let edge = r#""C:\Edge\msedgewebview2.exe" --type="#;
        let user = r#"--user-data-dir="C:\Users\someone\AppData" --webview-exe-name=app.exe"#;
        let roles = [
            role_of(&format!("{edge}crashpad-handler {user}")),
            role_of(&format!("{edge}utility --utility-sub-type=network.mojom.NetworkService --lang=en {user}")),
            role_of(&format!(r#""C:\Edge\msedgewebview2.exe" --embedded-browser-webview=1 {user}"#)),
        ];
        c.check(
            "e2e launcher: a program that is left is named by its command line's --type alone, never by the folders or \
             names in it",
            roles
                == [
                    "--type=crashpad-handler",
                    "--type=utility --utility-sub-type=network.mojom.NetworkService",
                    "no --type",
                ],
            &roles,
        );
        // (this test program's own process: what Windows says of it)
        let me = program(std::process::id());
        let made = |pid, parent, gone| Program { pid, parent, gone, name: "a.exe".into(), role: "r".into(), made: 5 };
        let mut programs = vec![made(10, 7, None), made(11, 10, None)];
        // (10 ends; its number comes back later as another program)
        note_programs(&mut programs, &[11], 40, |_| unreachable!());
        note_programs(&mut programs, &[11, 12], 90, |pid| made(pid, 10, None));
        let words = there(&programs, 5 + 15_000_000, |pid| (pid == 12).then_some(4));
        c.check(
            "e2e launcher: what is left is said with its parent and its age, and what went with when it did",
            words
                == [
                    "a.exe 11 (r), started by a.exe 10 (gone), 1.5 s old, priority ?",
                    "a.exe 12 (r), started by a.exe 10 (gone), 1.5 s old, priority 4",
                ]
                && programs[0].gone == Some(40)
                && me.name.ends_with(".exe")
                && me.role == "no --type"
                && me.parent != 0
                && priority(me.pid).is_some_and(|n| (1..=31).contains(&n))
                && (1..600 * 10_000_000).contains(&(windows_now().saturating_sub(me.made))),
            &(words, &programs, me),
        );
    }

    #[test]
    fn another_start_takes_the_app_s_options_only() {
        let mut c = testkit::checks();
        let got = [again_options("run"), again_options("run --quit"), again_options("begin --restarted --tray")];
        let refused = [again_options("run C:/elsewhere.exe"), again_options("run --quit --app x")];
        c.check(
            "e2e launcher: the app started once more in a run gets only options that the app has",
            got == [Ok(vec![]), Ok(vec!["--quit"]), Ok(vec!["--restarted", "--tray"])]
                && refused.iter().all(Result::is_err),
            &(got, refused),
        );
    }

    #[test]
    fn only_a_quiet_test_build_of_1_7_17_inside_the_session_starts() {
        let mut c = testkit::checks();
        let session = testkit::session().folder("e2e old");
        let elsewhere = testkit::session().folder("e2e old elsewhere");
        let put = |path: PathBuf, text: &str| {
            files::make_folder(path.parent().unwrap()).unwrap();
            files::write_atomic(&path, text.as_bytes()).unwrap();
            path
        };
        let venv = put(elsewhere.join(r".venv\Scripts\pythonw.exe"), "a stand-in");
        let own = put(session.join(r"Programs\runtime\AutoEQ Studio.exe"), "a stand-in");
        let start = put(session.join(r"1.7.17\app\start.py"), "");
        let checked = |exe: &Path, start: &Path| {
            Old { exe: exe.to_path_buf(), start: start.to_path_buf() }.checked(&session).is_ok()
        };
        let unmarked = checked(&venv, &start);
        put(start.with_file_name("test-build.txt"), "a test build\r\n");
        let good = [checked(&venv, &start), checked(&own, &start)];
        let outside = put(elsewhere.join(r"app\start.py"), "");
        put(outside.with_file_name("test-build.txt"), "a test build\r\n");
        let other = put(session.join(r"1.7.17\app\other.py"), "");
        let refused = [
            unmarked,
            checked(&venv, &outside),
            checked(&venv, &other),
            checked(&put(elsewhere.join("AutoEQ Studio.exe"), "the owner's"), &start),
            checked(&put(session.join("python.exe"), "another"), &start),
        ];
        c.check(
            "e2e launcher: 1.7.17 starts only as a test build inside the session, by its own exe there or the project's \
             Python: never the owner's",
            good == [true; 2] && refused == [false; 5],
            &(good, refused),
        );
        let data = session.join("data");
        let none = Old::settings_problem(&data).is_some();
        let said: Vec<bool> = [
            r#"{"hotkey": "", "onoff_hotkey": "", "offline": true}"#,
            r#"{"offline": true}"#,
            r#"{"hotkey": "", "onoff_hotkey": "Ctrl+Alt+Space", "offline": true}"#,
            r#"{"hotkey": "", "onoff_hotkey": ""}"#,
            "{",
        ]
        .iter()
        .map(|text| {
            put(data.join("settings.json"), text);
            Old::settings_problem(&data).is_some()
        })
        .collect();
        c.check(
            "e2e launcher: 1.7.17 starts only with settings that take no hotkey (its two usual ones are the owner's) and \
             never go online",
            none && said == [false, true, true, true, true],
            &(none, said),
        );
    }

    #[test]
    fn a_refused_job_ends_the_suspended_test_build() {
        use windows::Win32::Foundation::{DUPLICATE_HANDLE_OPTIONS, DuplicateHandle};
        use windows::Win32::System::Threading::{
            GetCurrentProcess, OpenProcess, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE,
        };
        // (winnt.h's JOB_OBJECT_QUERY: a handle to a job with it alone may ask about the job, not set it up)
        const JOB_OBJECT_QUERY: u32 = 0x0004;
        let mut c = testkit::checks();
        // (this test program itself, started suspended and with no window: it never runs a line)
        let exe = std::env::current_exe().expect("this test program");
        let mut command: Vec<u16> = format!("\"{}\"", exe.display()).encode_utf16().chain([0]).collect();
        let si = STARTUPINFOW { cb: size_of::<STARTUPINFOW>() as u32, ..Default::default() };
        let mut pi = PROCESS_INFORMATION::default();
        unsafe {
            CreateProcessW(
                &HSTRING::from(exe.as_os_str()),
                Some(PWSTR(command.as_mut_ptr())),
                None,
                None,
                false,
                CREATE_NO_WINDOW | CREATE_SUSPENDED,
                None,
                None,
                &si,
                &mut pi,
            )
        }
        .expect("a suspended process");
        let watch = unsafe { OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_TERMINATE, false, pi.dwProcessId) }
            .expect("a handle to watch it with");
        // (a job Windows refuses to set up: a handle to it that may only ask, not set)
        let job = unsafe { CreateJobObjectW(None, PCWSTR::null()) }.expect("a job");
        let mut asks_only = HANDLE::default();
        unsafe {
            DuplicateHandle(
                GetCurrentProcess(),
                job,
                GetCurrentProcess(),
                &mut asks_only,
                JOB_OBJECT_QUERY,
                false,
                DUPLICATE_HANDLE_OPTIONS(0),
            )
        }
        .expect("a handle that only asks");
        let refused = contain(asks_only, &pi);
        let ended = unsafe { WaitForSingleObject(watch, (5_000.0 * time_factor()) as u32) } == WAIT_OBJECT_0;
        if !ended {
            let _ = unsafe { TerminateProcess(watch, 1) };
        }
        let _ = unsafe { CloseHandle(watch) };
        let _ = unsafe { CloseHandle(job) };
        c.check(
            "e2e launcher: when Windows refuses the job object, the suspended test build is ended there and then, \
             never left running outside a job",
            refused.is_err() && ended,
            &(refused, ended),
        );
    }

    #[test]
    fn the_port_file_is_read_only_when_whole() {
        let mut c = testkit::checks();
        let ws = "/devtools/browser/2c6f0b6e-0d0b-4b6a-9d43-0a4c1f2b9d11";
        let whole = [parse_port_file(&format!("53211\n{ws}\n")), parse_port_file(&format!("53211\r\n{ws}"))];
        let half = [
            parse_port_file("53211\n"),
            parse_port_file("53211"),
            parse_port_file(""),
            parse_port_file(&format!("0\n{ws}")),
            parse_port_file(&format!("port\n{ws}")),
            parse_port_file("53211\n/json/version"),
        ];
        c.check(
            "e2e launcher: the browser's port is taken only from a whole DevToolsActivePort file",
            whole.iter().all(|w| *w == Some((53211, ws.to_owned()))) && half.iter().all(Option::is_none),
            &(whole, half),
        );
    }

    #[test]
    fn over_1_7_17_the_installed_app_s_folders_have_its_name() {
        let mut c = testkit::checks();
        let session = testkit::session().folder("e2e names");
        let f = Folders::of(&session);
        let named = |name: &str| {
            let has = |p: PathBuf| p.components().any(|part| part.as_os_str() == name);
            (has(f.settings(true)), has(f.port_file(true)))
        };
        let new = named(base::places::TEST_NAME);
        for part in ["Roaming", "Local"] {
            std::fs::create_dir_all(f.home.join("AppData").join(part).join(base::places::OLD_TEST_NAME)).unwrap();
        }
        let old = named(base::places::OLD_TEST_NAME);
        c.check(
            "e2e launcher: the installed app's settings and its browser's port are looked for in the folders with \
             1.7.17's name where they are, else in Timbre's",
            new == (true, true) && old == (true, true),
            &(new, old),
        );
    }

    #[test]
    fn every_folder_of_the_test_build_is_inside_its_session() {
        let mut c = testkit::checks();
        let session = testkit::session().folder("e2e session");
        let vars = Folders::of(&session).variables(&session);
        let good = env_problem(&vars, &session, false);
        // (each folder variable in turn pointed outside, then left out: each refused)
        let outside = testkit::session().folder("elsewhere");
        let mut refusals = Vec::new();
        for name in MUST_BE_INSIDE {
            let mut moved = vars.clone();
            moved.push(((*name).to_owned(), outside.display().to_string()));
            let mut left_out = vars.clone();
            left_out.retain(|(k, _)| k != name);
            let refused = |v: &[(String, String)]| env_problem(v, &session, false).is_some();
            refusals.push((name, refused(&moved), refused(&left_out)));
        }
        c.check(
            "e2e launcher: a test build starts only with its data, your files, APO's config, EQ Switcher's settings, \
             Documents, Downloads, APPDATA, LOCALAPPDATA and TEMP all inside the session, and its guard on there",
            good.is_none() && refusals.iter().all(|(_, moved, left)| *moved && *left),
            &(good, refusals),
        );
        let mut installed = vars.clone();
        installed.retain(|(k, _)| !NOT_INSTALLED.contains(&k.as_str()));
        let mut moved = installed.clone();
        moved.push(("LOCALAPPDATA".to_owned(), outside.display().to_string()));
        c.check(
            "e2e launcher: an installed test build is given no data folder of its own, and starts only with the rest \
             inside the session",
            env_problem(&installed, &session, true).is_none()
                && env_problem(&installed, &session, false).is_some()
                && env_problem(&moved, &session, true).is_some(),
            &installed,
        );
        let named: Vec<&str> = vars.iter().map(|(k, _)| k.as_str()).collect();
        c.check(
            "e2e launcher: the test build registers no hotkey and shows no message box",
            named.contains(&"AUTOEQSTUDIO_NO_HOTKEYS") && named.contains(&"AUTOEQSTUDIO_NO_MESSAGE_BOX"),
            &named,
        );
    }

    #[test]
    fn only_the_installed_test_build_starts_where_it_is() {
        let mut c = testkit::checks();
        let session = testkit::session().folder("e2e installed");
        let f = Folders::of(&session);
        let asked = |app: &Path| Args {
            app: app.to_path_buf(),
            session: session.clone(),
            env: Vec::new(),
            app_args: Vec::new(),
            test_copy: false,
            installed: true,
            no_webview2: false,
            old: None,
            old_first: false,
        };
        let exe = session.join("Programs").join("runtime").join("AutoEQ Studio.exe");
        files::make_folder(exe.parent().unwrap()).unwrap();
        let unmarked = prepare(&asked(&exe), &f, &session);
        files::write_atomic(&exe.with_file_name("test-build.txt"), b"a test build\r\n").unwrap();
        let marked = prepare(&asked(&exe), &f, &session);
        let elsewhere = testkit::session().folder("e2e elsewhere").join("AutoEQ Studio.exe");
        files::write_atomic(&elsewhere.with_file_name("test-build.txt"), b"a test build\r\n").unwrap();
        let outside = prepare(&asked(&elsewhere), &f, &session);
        c.check(
            "e2e launcher: an installed app is started only inside the session and with test-build.txt beside it: \
             never the owner's",
            unmarked.is_err() && outside.is_err() && marked.as_ref().is_ok_and(|p| p.ends_with("AutoEQ Studio.exe")),
            &(unmarked, marked, outside),
        );
    }

    #[test]
    fn the_environment_drops_webview2_and_the_app_s_own_variables() {
        let mut c = testkit::checks();
        let base = [
            ("Path", "C:/bin"),
            ("webview2_user_data_folder", "C:/elsewhere"),
            ("AUTOEQSTUDIO_DATA", "C:/real"),
            ("OneDrive", "C:/Users/x/OneDrive"),
            ("HOMEPATH", "\\Users\\x"),
            ("temp", "C:/t"),
        ]
        .map(|(k, v)| (OsString::from(k), OsString::from(v)));
        let set = [("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS", "--remote-debugging-port=0"), ("TEMP", "C:/s/tmp")]
            .map(|(k, v)| (k.to_owned(), v.to_owned()));
        let block = env_block(base.into_iter(), &set);
        let text = String::from_utf16(&block[..block.len() - 2]).unwrap_or_default();
        let vars: Vec<&str> = text.split('\0').collect();
        c.check(
            "e2e launcher: the test build's environment has none of the owner's WebView2, Timbre or OneDrive \
             variables, the session's in their place, sorted as Windows asks",
            block.ends_with(&[0, 0])
                && vars
                    == [
                        "Path=C:/bin",
                        "TEMP=C:/s/tmp",
                        "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=0",
                    ],
            &vars,
        );
    }
}
