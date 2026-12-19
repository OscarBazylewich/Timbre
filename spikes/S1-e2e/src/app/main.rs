//! Spike S1's test build: a main window and a modal Find window, each a Tauri 2 web view, both from page\ (one page;
//! the window's label picks what it shows, as the app's index.html will). Driven from outside by Playwright over
//! WebView2's debugging port (e2e\), and started by s1-launch on a Windows desktop of its own: nothing of it shows on
//! the owner's screen and nothing of it takes the focus.
//!
//! Settings by environment variables (s1-launch sets them):
//! - S1_WORK: the run's folder; the web view's data goes in S1_WORK\webview (Tauri would make
//!   %LOCALAPPDATA%\<identifier> otherwise: tauri 2.13.1 manager\webview.rs);
//! - S1_CASE: "shown" (the windows show on the test desktop once their page is ready, as the app's will) or
//!   "hidden" (never shown);
//! - S1_APP_ARGS: "own" (the default: the program gives the browser its options, as S2's test build does) or "none"
//!   (wry's own options);
//! - WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: the driver's `--remote-debugging-port=0`, read by WebView2 itself.
// (no console window either: a console program would open one)
#![windows_subsystem = "windows"]

use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Instant;

use serde_json::{Value, json};
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent};
use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
use windows::Win32::System::StationsAndDesktops::{
    CloseDesktop, DESKTOP_CONTROL_FLAGS, DESKTOP_READOBJECTS, GetThreadDesktop, GetUserObjectInformationW,
    OpenInputDesktop, UOI_NAME,
};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::WindowsAndMessaging::{GW_OWNER, GetWindow};

/// The browser's options when the program gives its own: Tauri's (wry 0.58.2 webview2\mod.rs uses them only when a
/// program gives none) and no graphics card (S2: with it, the graphics driver kept shaders of the test build in
/// %LOCALAPPDATA%\AMD\DxCache).
const BROWSER_ARGS: &str = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --disable-gpu";

/// The size of each window, in CSS pixels.
const MAIN_SIZE: (f64, f64) = (900.0, 640.0);
const FIND_SIZE: (f64, f64) = (520.0, 420.0);

struct Conf {
    started: Instant,
    webview: PathBuf,
    hidden: bool,
    own_args: bool,
    /// When the program got to Tauri's setup, and when each window's page said ready (ms after the start).
    times: Mutex<Value>,
}

fn ms(conf: &Conf) -> u64 {
    conf.started.elapsed().as_millis() as u64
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

/// The desktop this program's windows are made on, and the one that gets the person's keys and mouse (its name is
/// only read).
fn desktops() -> (String, String) {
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

/// Windows' app mode, light or dark, as Tauri's tao reads it (the registry value; tao 0.38.0 dark_mode.rs): Some(true)
/// for dark. Only read.
fn windows_dark() -> Option<bool> {
    let mut light = 0u32;
    let mut size = 4u32;
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            windows::core::w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"),
            windows::core::w!("AppsUseLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some((&mut light as *mut u32).cast()),
            Some(&mut size),
        )
    }
    .ok()
    .ok()
    .map(|_| light == 0)
}

fn window<'a>(
    app: &'a AppHandle,
    conf: &Conf,
    label: &str,
    title: &str,
    size: (f64, f64),
) -> WebviewWindowBuilder<'a, tauri::Wry, AppHandle> {
    // (the same data folder and options for every window: two windows share one WebView2 environment, and so one
    // browser and one debugging port, only then; S2 measured it)
    let mut b = WebviewWindowBuilder::new(app, label, WebviewUrl::App("index.html".into()))
        .title(title)
        .inner_size(size.0, size.1)
        .visible(false)
        .data_directory(conf.webview.clone());
    if conf.own_args {
        b = b.additional_browser_args(BROWSER_ARGS);
    }
    b
}

/// A page says it is ready: its window shows (on the test desktop) and takes the focus there, as the app's windows
/// will once their page is ready. (set_focus sends an Alt press when Windows refuses the window the foreground: tao
/// 0.38.0 window.rs, force_window_active. Windows refuses input sent from the test desktop too: s1-launch checks that
/// before each start.)
#[tauri::command]
fn win_ready(window: WebviewWindow, conf: tauri::State<'_, Conf>) -> Result<u64, String> {
    let at = ms(&conf);
    if let Some(list) = conf.times.lock().unwrap_or_else(|e| e.into_inner())["ready"].as_array_mut() {
        list.push(json!({"label": window.label(), "ms": at}));
    }
    if !conf.hidden {
        window.show().map_err(|e| e.to_string())?;
        window.set_focus().map_err(|e| e.to_string())?;
    }
    Ok(at)
}

/// Opens Find over the main window, as the app's modal windows will be (plan 1.4; S6 decides the details): owned by
/// the main window, which takes no input while Find is open. (async: a window made in a plain command never comes on
/// Windows, as the command holds the thread that makes windows)
#[tauri::command]
async fn find_open(app: AppHandle) -> Result<(), String> {
    if let Some(find) = app.get_webview_window("find") {
        return find.set_focus().map_err(|e| e.to_string());
    }
    let conf = app.state::<Conf>();
    let main = app.get_webview_window("main").ok_or_else(|| "no main window".to_owned())?;
    window(&app, &conf, "find", "Find", FIND_SIZE)
        .owner(&main)
        .map_err(|e| e.to_string())?
        .skip_taskbar(true)
        .build()
        .map_err(|e| e.to_string())?;
    main.set_enabled(false).map_err(|e| e.to_string())
}

/// Find's Use: the main window shows the name, and Find closes.
#[tauri::command]
async fn find_use(app: AppHandle, name: String) -> Result<(), String> {
    app.emit_to("main", "used", &name).map_err(|e| e.to_string())?;
    find_close(app).await
}

#[tauri::command]
async fn find_close(app: AppHandle) -> Result<(), String> {
    match app.get_webview_window("find") {
        Some(find) => find.close().map_err(|e| e.to_string()),
        None => Ok(()),
    }
}

/// What Windows says of a window: shown, taking input, active, its owner, its size, the monitor's work area, the
/// desktop it is on, and Windows' app mode.
#[tauri::command]
fn win_info(app: AppHandle, label: String) -> Value {
    let Some(w) = app.get_webview_window(&label) else { return json!({"open": false}) };
    let main = app.get_webview_window("main").and_then(|m| m.hwnd().ok());
    let owner = w.hwnd().ok().and_then(|h| unsafe { GetWindow(h, GW_OWNER) }.ok());
    let owner = match (owner, main) {
        (Some(o), Some(m)) if o == m => "main",
        (Some(_), _) => "another window",
        (None, _) => "none",
    };
    let monitor = w.current_monitor().ok().flatten();
    let (desktop, input_desktop) = desktops();
    json!({
        "open": true,
        "shown": w.is_visible().unwrap_or(false),
        "enabled": w.is_enabled().unwrap_or(false),
        "focused": w.is_focused().unwrap_or(false),
        "owner": owner,
        "inner_size": w.inner_size().ok().map(|s| [s.width, s.height]),
        "scale": w.scale_factor().ok(),
        "work_area": monitor.as_ref().map(|m| {
            let a = m.work_area();
            [a.position.x, a.position.y, a.size.width as i32, a.size.height as i32]
        }),
        "monitor_size": monitor.as_ref().map(|m| [m.size().width, m.size().height]),
        "desktop": desktop,
        "input_desktop": input_desktop,
        "windows_dark": windows_dark(),
    })
}

/// The program's own clock: when it got to Tauri's setup, and when each window's page said ready (ms after its start).
#[tauri::command]
fn times(conf: tauri::State<'_, Conf>) -> Value {
    conf.times.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// Ends the program, as the app's own quit will (the driver's way to end a run cleanly).
#[tauri::command]
fn quit(app: AppHandle) {
    app.exit(0);
}

/// The main window takes input again when Find closes, and gets the focus back (on the test desktop), as Windows'
/// own dialogs give it: before Find goes, so that Windows activates the main window and no other.
fn main_back(app: &AppHandle) {
    let Some(main) = app.get_webview_window("main") else { return };
    let _ = main.set_enabled(true);
    if !app.state::<Conf>().hidden {
        let _ = main.set_focus();
    }
}

fn main() {
    let started = Instant::now();
    let var = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
    let Some(work) = var("S1_WORK") else {
        // (run by hand: nothing to do, and no window to show)
        return;
    };
    // Never on the owner's screen: the test build runs only on a desktop of its own (s1-launch makes one). On the
    // person's desktop ("Default", or whichever gets the keys) it ends at once, before any window is made.
    let (desktop, input_desktop) = desktops();
    if desktop.is_empty() || desktop.eq_ignore_ascii_case("Default") || desktop == input_desktop {
        std::process::exit(3);
    }
    let conf = Conf {
        started,
        webview: PathBuf::from(work).join("webview"),
        hidden: var("S1_CASE").as_deref() == Some("hidden"),
        own_args: var("S1_APP_ARGS").as_deref() != Some("none"),
        times: Mutex::new(json!({"setup_ms": null, "ready": []})),
    };
    tauri::Builder::default()
        .manage(conf)
        .invoke_handler(tauri::generate_handler![win_ready, find_open, find_use, find_close, win_info, times, quit])
        .on_window_event(|window, event| {
            if window.label() == "find" && matches!(event, WindowEvent::CloseRequested { .. } | WindowEvent::Destroyed)
            {
                main_back(window.app_handle());
            }
        })
        .setup(|app| {
            let handle = app.handle().clone();
            let conf = handle.state::<Conf>();
            conf.times.lock().unwrap_or_else(|e| e.into_inner())["setup_ms"] = json!(ms(&conf));
            window(&handle, &conf, "main", "S1 main", MAIN_SIZE).decorations(false).build()?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("the test build");
}
