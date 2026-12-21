//! Spike S6's test build: the app's ten windows (plan 1.4), each a Tauri 2 web view made from Rust by its label, all
//! from one page (page\: the label picks what it shows), with the window rules of rules.rs: owned windows, windows
//! that block the others (Windows' own EnableWindow, as its dialogs do to their owner), Help over a blocking window,
//! F1 in each window's page, the focus given back when a window closes, taskbar buttons, each window hidden until its
//! page says ready, fit_to_screen's sizes.
//!
//! Started by s6-launch on a Windows desktop of its own (nothing shows on the owner's screen, nothing takes the
//! owner's focus) and driven by Playwright over WebView2's debugging port (e2e\). With --look it runs on the person's
//! own desktop for the owner's one look (DECISION.md, look.cmd); every command that sends input refuses there.
//!
//! Settings by environment variables (s6-launch sets them):
//! - S6_WORK: the run's folder; the web views' data go in S6_WORK\webview (never %LOCALAPPDATA%);
//! - S6_READY_LIMIT_MS: how long a window waits for its page to say ready before it shows anyway (5000);
//! - S6_NEVER_READY: labels (comma-separated) whose page's "ready" is ignored, for that limit's test;
//! - S6_WRONG_ORDER: "1" gives the windows under a closing window their input back only after it has gone, for the
//!   test that shows why the order matters;
//! - S6_NO_ACTIVATE: "1" leaves the activation after a close to Windows alone (what Windows does by itself);
//! - WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: the driver's `--remote-debugging-port=0`, read by WebView2 itself.
// (no console window either: a console program would open one)
#![windows_subsystem = "windows"]

mod rules;
mod win;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use tauri::{
    AppHandle, Emitter, LogicalSize, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder, Window, WindowEvent,
};
use windows::Win32::UI::WindowsAndMessaging::{SC_CLOSE, WM_SYSCOMMAND};

use rules::{HelpMove, Kind, Rect, Stack};
use win::{hwnd, raw};

/// The browser's options: Tauri's own (wry 0.58.2 uses them only when a program gives none) and no graphics card (S2:
/// with it, the graphics driver kept shaders of the test build in %LOCALAPPDATA%\AMD\DxCache). Every window gets the
/// same options and data folder, so all share one browser and one debugging port (S2).
const BROWSER_ARGS: &str = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --disable-gpu";
const VK_F1: u16 = 0x70;

/// What the program keeps of each open window.
struct Open {
    args: Value,
    /// The size it opened at and its smallest, as fit_to_screen gave them for its monitor.
    fit: rules::Fit,
    created_ms: f64,
    /// Windows said it wasn't shown right after it was made.
    hidden_at_build: bool,
    ready_ms: Option<f64>,
    shown_ms: Option<f64>,
    /// It showed because its page never said ready within the limit.
    shown_without_ready: bool,
}

#[derive(Default)]
struct State {
    stack: Stack,
    open: HashMap<String, Open>,
    /// A stand-in for the monitor's free room, in logical pixels (the tests' small screens), at the real one's corner.
    stand_in: Option<(f64, f64)>,
    log: Vec<Value>,
}

struct Conf {
    webview: PathBuf,
    look: bool,
    wrong_order: bool,
    /// Windows alone gives the activation back after a close (S6_NO_ACTIVATE=1: measured against the app's own).
    no_activate: bool,
    ready_limit: Duration,
    never_ready: Vec<String>,
    state: Mutex<State>,
}

fn st(conf: &Conf) -> MutexGuard<'_, State> {
    conf.state.lock().unwrap_or_else(|e| e.into_inner())
}

fn note(conf: &Conf, mut what: Value) {
    what["ms"] = json!((win::ms() * 10.0).round() / 10.0);
    st(conf).log.push(what);
}

/// Runs `f` on the thread that made the windows (Windows asks that of SetActiveWindow, SetWindowSubclass and an owner's
/// change) and gives its answer; right away when called there.
fn on_main<T: Send + 'static>(app: &AppHandle, f: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    let (tx, rx) = std::sync::mpsc::channel();
    app.run_on_main_thread(move || {
        let _ = tx.send(f());
    })
    .ok()?;
    rx.recv_timeout(Duration::from_secs(10)).ok()
}

fn hwnd_of(app: &AppHandle, label: &str) -> Option<isize> {
    app.get_webview_window(label).and_then(|w| w.hwnd().ok()).map(raw)
}

/// A window's label, from Windows' handle: "" for none, "another window" for one that isn't the app's.
fn label_of(app: &AppHandle, h: Option<isize>) -> String {
    let Some(h) = h else { return String::new() };
    rules::SPECS
        .iter()
        .find(|s| hwnd_of(app, s.label) == Some(h))
        .map_or_else(|| "another window".to_owned(), |s| s.label.to_owned())
}

/// Every window takes input or waits as the stack says. Windows' EnableWindow, as its own dialogs do to their owner:
/// a window that waits takes no click and no key, and Windows brings the blocking window forward when it is clicked.
fn apply_inputs(app: &AppHandle, stack: &Stack) {
    let conf = app.state::<Conf>();
    for s in &rules::SPECS {
        let Some(h) = hwnd_of(app, s.label) else { continue };
        let want = stack.takes_input(s.label);
        if win::enabled(hwnd(h)) != want {
            win::enable(hwnd(h), want);
            note(&conf, json!({"event": if want { "takes input" } else { "waits" }, "window": s.label}));
        }
    }
}

/// The monitor a window opens on (the window it opens from, or the main one) as its work area in physical pixels and
/// its scale; the tests' stand-in replaces the work area's size.
fn area_of(app: &AppHandle, near: &str) -> (Rect, f64) {
    let monitor = app
        .get_webview_window(near)
        .or_else(|| app.get_webview_window("main"))
        .and_then(|w| w.current_monitor().ok().flatten())
        .or_else(|| app.primary_monitor().ok().flatten());
    let (mut area, scale) = match monitor {
        Some(m) => {
            let a = m.work_area();
            (
                Rect { x: a.position.x, y: a.position.y, w: a.size.width as i32, h: a.size.height as i32 },
                m.scale_factor(),
            )
        }
        None => (Rect { x: 0, y: 0, w: 0, h: 0 }, 1.0),
    };
    if let Some((w, h)) = st(&app.state::<Conf>()).stand_in {
        area.w = (w * scale).round() as i32;
        area.h = (h * scale).round() as i32;
    }
    (area, scale)
}

/// Makes a window, hidden until its page says ready: its title and its size by fit_to_screen against the work area of
/// its monitor, owned by `owner` (no taskbar button then). An owned window is made on its owner's monitor and centred
/// over it; a window of its own goes where Windows puts it, on the monitor of `near` (the window it opens from) or,
/// when Windows puts it on another one, fitted to that one. Either way its frame stays inside the work area.
fn make(app: &AppHandle, label: &str, owner: Option<&str>, near: &str, args: Value) -> Result<WebviewWindow, String> {
    let spec = rules::spec(label).ok_or_else(|| format!("no window {label}"))?;
    let conf = app.state::<Conf>();
    let (mut area, scale) = area_of(app, near);
    let mut fit = rules::fit(spec.size, spec.smallest, (area.w as f64 / scale, area.h as f64 / scale));
    let title = rules::title(label, args["kind"].as_str(), (2, 1));
    let mut b = WebviewWindowBuilder::new(app, label, WebviewUrl::App("index.html".into()))
        .title(title)
        .inner_size(fit.open.0, fit.open.1)
        .visible(false)
        // (a window made hidden takes no focus; it takes it when it shows: tao 0.38.0 shows it with SW_SHOW then)
        .focused(false)
        .data_directory(conf.webview.clone())
        .additional_browser_args(BROWSER_ARGS)
        // (S2: with WebView2's own keys, F5 and Ctrl+R reload a window's page and its state is gone)
        .browser_accelerator_keys(false);
    if fit.smallest.0.is_some() || fit.smallest.1.is_some() {
        b = b.min_inner_size(fit.smallest.0.unwrap_or(0.0), fit.smallest.1.unwrap_or(0.0));
    }
    if let Some(o) = owner {
        let ow = app.get_webview_window(o).ok_or_else(|| format!("no window {o} to own {label}"))?;
        // (made at the owner's corner, so on the owner's monitor and at its scale from the start: an owned window
        // Windows places itself starts at the main monitor's corner)
        if let (Ok(p), Ok(s)) = (ow.outer_position(), ow.scale_factor()) {
            b = b.position(p.x as f64 / s, p.y as f64 / s);
        }
        b = b.owner(&ow).map_err(|e| e.to_string())?;
    }
    if spec.kind == Kind::Main {
        b = b.decorations(false);
    }
    let created_ms = win::ms();
    let w = b.build().map_err(|e| e.to_string())?;
    let h = raw(w.hwnd().map_err(|e| e.to_string())?);
    if owner.is_none() {
        let (own, own_scale) = area_of(app, label);
        if own != area {
            fit = rules::fit(spec.size, spec.smallest, (own.w as f64 / own_scale, own.h as f64 / own_scale));
            let _ = w.set_size(LogicalSize::new(fit.open.0, fit.open.1));
            if fit.smallest.0.is_some() || fit.smallest.1.is_some() {
                let smallest = LogicalSize::new(fit.smallest.0.unwrap_or(0.0), fit.smallest.1.unwrap_or(0.0));
                let _ = w.set_min_size(Some(smallest));
            }
            area = own;
        }
    }
    let over = owner.and_then(|o| hwnd_of(app, o));
    let (hidden, at_build) = on_main(app, move || {
        win::count_shows(hwnd(h));
        let hidden = !win::shown(hwnd(h));
        let (frame, whole) = (win::frame(hwnd(h)), win::window_rect(hwnd(h)));
        let over = over.map_or(frame, |o| win::frame(hwnd(o)));
        let (x, y) = rules::place(over, (frame.w, frame.h), area);
        win::move_to(hwnd(h), x - (frame.x - whole.x), y - (frame.y - whole.y));
        let seen = json!({"frame": [frame.x, frame.y, frame.w, frame.h], "whole": [whole.x, whole.y, whole.w, whole.h],
                          "over": [over.x, over.y, over.w, over.h], "to": [x, y]});
        (hidden, seen)
    })
    .unwrap_or((false, Value::Null));
    let open = Open {
        args,
        fit,
        created_ms,
        hidden_at_build: hidden,
        ready_ms: None,
        shown_ms: None,
        shown_without_ready: false,
    };
    st(&conf).open.insert(label.to_owned(), open);
    note(&conf, json!({"event": "made", "window": label, "owner": owner, "hidden": hidden, "at_build": at_build}));
    show_if_late(app.clone(), label.to_owned(), created_ms, conf.ready_limit);
    Ok(w)
}

/// A window whose page never says ready shows anyway after the limit, so no window is left waiting behind a window
/// that never comes.
fn show_if_late(app: AppHandle, label: String, created_ms: f64, limit: Duration) {
    std::thread::spawn(move || {
        std::thread::sleep(limit);
        let conf = app.state::<Conf>();
        let late = st(&conf)
            .open
            .get(&label)
            .is_some_and(|o| o.created_ms == created_ms && o.ready_ms.is_none() && o.shown_ms.is_none());
        if late && let Some(w) = app.get_webview_window(&label) {
            let _ = w.show();
            if let Some(o) = st(&conf).open.get_mut(&label) {
                o.shown_ms = Some(win::ms());
                o.shown_without_ready = true;
            }
            note(&conf, json!({"event": "shown without its page ready", "window": label}));
        }
    });
}

/// A window that is open already comes to the front, un-minimized as it was. No input is sent (never Tauri's
/// set_focus); Windows lets the program activate its own window while the program is the one in use.
fn front(app: &AppHandle, w: &WebviewWindow) {
    if w.is_minimized().unwrap_or(false) {
        let _ = w.unminimize();
    }
    if let Ok(h) = w.hwnd().map(raw) {
        on_main(app, move || win::activate(hwnd(h)));
    }
}

/// Opens a window (or brings it to the front): `from` is the window it opens from. Help goes through help_open.
/// (async: a window made in a plain command never comes, as the command holds the thread that makes windows: S1)
#[tauri::command]
async fn win_open(app: AppHandle, label: String, from: String, args: Option<Value>) -> Result<(), String> {
    if label == "help" {
        let entry = args.as_ref().and_then(|a| a["entry"].as_str()).map(str::to_owned);
        return help_open(app, entry, from).await;
    }
    let spec = rules::spec(&label).ok_or_else(|| format!("no window {label}"))?;
    if let Some(w) = app.get_webview_window(&label) {
        front(&app, &w);
        return Ok(());
    }
    let conf = app.state::<Conf>();
    let owner = match spec.kind {
        Kind::Modal => Some(st(&conf).stack.top().unwrap_or(&from).to_owned()),
        Kind::Owned => Some(from.clone()),
        Kind::Main | Kind::Own | Kind::Help => None,
    };
    let near = owner.clone().unwrap_or_else(|| from.clone());
    // (the other windows wait before it is made, as Windows' dialogs disable their owner first: no click, a second one
    // on the same button too, gets in while its page loads)
    if spec.kind == Kind::Modal {
        let stack = {
            let mut s = st(&conf);
            s.stack.open(&label, &near);
            s.stack.clone()
        };
        apply_inputs(&app, &stack);
    }
    if let Err(e) = make(&app, &label, owner.as_deref(), &near, args.unwrap_or_else(|| json!({}))) {
        let stack = {
            let mut s = st(&conf);
            s.stack.close(&label);
            s.stack.clone()
        };
        apply_inputs(&app, &stack);
        return Err(e);
    }
    Ok(())
}

/// Help at an entry (None: at its page), asked for from the window `from` (F1 there, or a Help button). One Help for
/// the whole app. While a window blocks the others, Help goes over the top one, owned by it, and blocks too; else it
/// is a window of its own; F1 in Help keeps it where it is (rules::Stack::help).
#[tauri::command]
async fn help_open(app: AppHandle, entry: Option<String>, from: String) -> Result<(), String> {
    let conf = app.state::<Conf>();
    let (mv, stack) = {
        let mut s = st(&conf);
        let mv = s.stack.help();
        (mv, s.stack.clone())
    };
    let existing = app.get_webview_window("help");
    // (the window under Help waits before Help is made or comes over it)
    apply_inputs(&app, &stack);
    if existing.is_none() {
        let near = match &mv {
            HelpMove::Over(t) => t.clone(),
            _ => from.clone(),
        };
        // (made with no owner, so tao gives it WS_EX_APPWINDOW: its taskbar button stays with any owner it gets)
        if let Err(e) = make(&app, "help", None, &near, json!({"entry": entry})) {
            let stack = {
                let mut s = st(&conf);
                s.stack.close("help");
                s.stack.clone()
            };
            apply_inputs(&app, &stack);
            return Err(e);
        }
    }
    let help = app.get_webview_window("help").ok_or("Help didn't open")?;
    let h = raw(help.hwnd().map_err(|e| e.to_string())?);
    let owner = match &mv {
        HelpMove::Over(t) => Some(hwnd_of(&app, t)),
        HelpMove::Own => Some(None),
        HelpMove::Stays => None,
    };
    if let Some(o) = owner {
        on_main(&app, move || win::set_owner(hwnd(h), o.map(hwnd)));
    }
    note(&conf, json!({"event": "help", "entry": entry, "from": from, "move": format!("{mv:?}")}));
    if existing.is_some() {
        let _ = app.emit_to("help", "help-entry", &entry);
        if !win::shown(hwnd(h)) {
            help.show().map_err(|e| e.to_string())?;
        }
        // (in front, un-minimized as it was, maximized or not: help_window.py open_at)
        front(&app, &help);
    }
    Ok(())
}

/// The window's page is ready: the window shows (Windows activates it, and wry then gives its web view the keyboard).
#[tauri::command]
fn win_ready(window: WebviewWindow, conf: tauri::State<'_, Conf>) -> Result<f64, String> {
    let label = window.label().to_owned();
    if conf.never_ready.contains(&label) {
        return Ok(-1.0);
    }
    let at = win::ms();
    let show = {
        let mut s = st(&conf);
        let Some(o) = s.open.get_mut(&label) else { return Ok(at) };
        o.ready_ms = Some(at);
        o.shown_ms.is_none()
    };
    if show {
        window.show().map_err(|e| e.to_string())?;
        if let Some(o) = st(&conf).open.get_mut(&label) {
            o.shown_ms = Some(win::ms());
        }
    }
    Ok(at)
}

/// What the window was opened with (Find's kind, Help's entry, the main window's look).
#[tauri::command]
fn win_args(window: WebviewWindow, conf: tauri::State<'_, Conf>) -> Value {
    st(&conf).open.get(window.label()).map_or_else(|| json!({}), |o| o.args.clone())
}

/// A window closes as its own Esc, Cancel or the title bar's X close it (the close request below runs).
#[tauri::command]
async fn win_close(app: AppHandle, label: String) -> Result<(), String> {
    match app.get_webview_window(&label) {
        Some(w) => w.close().map_err(|e| e.to_string()),
        None => Ok(()),
    }
}

/// The wait for a picture got one (the stand-in for picture_wait's picture, for the owner's look): the wait closes,
/// then the window it was over, as eq_page_files.py's _wait_done does.
#[tauri::command]
async fn wait_got_picture(app: AppHandle) -> Result<(), String> {
    let over = hwnd_of(&app, "wait").and_then(|h| win::owner(hwnd(h)).map(raw));
    let over = label_of(&app, over);
    win_close(app.clone(), "wait".into()).await?;
    win_close(app, over).await
}

/// After a close, the window that takes input gets the activation (and so wry gives its web view the keyboard): the
/// new top blocking window, else the first of `then` that is shown, takes input and isn't minimized. SetActiveWindow on
/// the window thread, which sends no input and never takes the foreground from another program.
fn give_back(app: &AppHandle, stack: &Stack, then: &[Option<isize>]) {
    let conf = app.state::<Conf>();
    if conf.no_activate {
        return;
    }
    let mut candidates =
        std::iter::once(stack.top().and_then(|t| hwnd_of(app, t))).chain(then.iter().copied()).flatten();
    let usable = |&t: &isize| win::enabled(hwnd(t)) && win::shown(hwnd(t)) && !win::minimized(hwnd(t));
    if let Some(to) = candidates.find(usable) {
        win::activate(hwnd(to));
        note(&conf, json!({"event": "activated", "window": label_of(app, Some(to))}));
    }
}

/// A window is closing: the windows it blocked take input again before it goes, and the window under it gets the
/// activation, as Windows' own dialogs give it to their owner (Raymond Chen, "The correct order for disabling and
/// enabling windows", 2004). Windows destroys the windows it owns with it: they get another owner first. Help hides
/// rather than closes (one Help for the whole app, kept with its page).
fn closing(window: &Window, api: &tauri::CloseRequestApi) {
    let app = window.app_handle();
    let conf = app.state::<Conf>();
    let label = window.label().to_owned();
    let Ok(h) = window.hwnd().map(raw) else { return };
    note(&conf, json!({"event": "closing", "window": label}));
    if label == "main" {
        app.exit(0);
        return;
    }
    if label == "help" {
        api.prevent_close();
        let stack = {
            let mut s = st(&conf);
            s.stack.close("help");
            s.stack.clone()
        };
        if !conf.wrong_order {
            apply_inputs(app, &stack);
        }
        // (as a window of its own, the window under it in Windows' order takes the activation, as Windows gives it
        // when the window in use hides; measured: on the test desktop Windows gave it to no window after Help hid)
        let ours: Vec<isize> = rules::SPECS.iter().filter_map(|s| hwnd_of(app, s.label)).collect();
        let below = win::next_below(hwnd(h), &ours);
        let _ = window.hide();
        // (a hidden Help is owned by nothing: no window takes it down with itself)
        win::set_owner(hwnd(h), None);
        if conf.wrong_order {
            apply_inputs(app, &stack);
        } else {
            give_back(app, &stack, &[below]);
        }
        return;
    }
    let (mv, stack) = {
        let mut s = st(&conf);
        (s.stack.close(&label), s.stack.clone())
    };
    let help = app.get_webview_window("help");
    let mut help_moved = None;
    if let (Some(mv), Some(help)) = (mv, help.as_ref())
        && let Ok(hh) = help.hwnd().map(raw)
    {
        help_moved = Some(hh);
        match mv {
            HelpMove::Over(t) => {
                win::set_owner(hwnd(hh), hwnd_of(app, &t).map(hwnd));
                // (minimized over a window that it blocks, Help comes back: else that window takes no input and nothing
                // on the screen says why; as a window of its own it stays minimized: help_window.py _under_gone)
                if win::minimized(hwnd(hh)) {
                    let _ = help.unminimize();
                }
            }
            HelpMove::Own => win::set_owner(hwnd(hh), None),
            HelpMove::Stays => {}
        }
        note(&conf, json!({"event": "help follows", "under": label}));
    }
    let up = win::owner(hwnd(h));
    for s in &rules::SPECS {
        if let Some(o) = hwnd_of(app, s.label).filter(|&o| s.label != "help" && win::owner(hwnd(o)).map(raw) == Some(h))
        {
            win::set_owner(hwnd(o), up);
        }
    }
    if !conf.wrong_order {
        apply_inputs(app, &stack);
        // (Help that was over it keeps the activation, unless it stays minimized; else its owner takes it)
        give_back(app, &stack, &[help_moved, up.map(raw)]);
    }
}

/// A window has gone: forgotten; one that Windows destroyed without a close request (with its owner) leaves the stack.
fn gone(window: &Window) {
    let app = window.app_handle();
    let conf = app.state::<Conf>();
    let label = window.label().to_owned();
    let stack = {
        let mut s = st(&conf);
        s.open.remove(&label);
        s.stack.close(&label);
        s.stack.clone()
    };
    note(&conf, json!({"event": "gone", "window": label}));
    apply_inputs(app, &stack);
}

// ---- test commands: what Windows says, and real Windows input (only on a desktop of its own)

static BROWSER_THREAD: OnceLock<u32> = OnceLock::new();

/// The browser's input thread, shared by every web view of the program (S2): its window with the keyboard is where
/// Windows sends a key now.
fn browser_thread(app: &AppHandle) -> Option<u32> {
    if let Some(t) = BROWSER_THREAD.get() {
        return Some(*t);
    }
    let t = rules::SPECS
        .iter()
        .filter_map(|s| hwnd_of(app, s.label))
        .find_map(|h| win::find_child(hwnd(h), "Chrome_RenderWidgetHostHWND"))
        .map(win::thread_of)?;
    Some(*BROWSER_THREAD.get_or_init(|| t))
}

/// What Windows says of every window, and of the app's input: the active window and the window with the keyboard.
#[tauri::command]
fn wins(app: AppHandle, conf: tauri::State<'_, Conf>) -> Value {
    let mut out = serde_json::Map::new();
    for s in &rules::SPECS {
        let Some(w) = app.get_webview_window(s.label) else { continue };
        let Ok(h) = w.hwnd() else { continue };
        let scale = w.scale_factor().unwrap_or(1.0);
        let (cw, ch) = win::client_size(h);
        let (mw, mh) = win::smallest_inside(h);
        let (app_style, tool_style) = win::taskbar_styles(h);
        let f = win::frame(h);
        let shows = win::shows_of(h);
        let (area, _) = area_of(&app, s.label);
        let state = st(&conf);
        let o = state.open.get(s.label);
        out.insert(
            s.label.to_owned(),
            json!({
                "title": w.title().unwrap_or_default(),
                "shown": win::shown(h),
                "enabled": win::enabled(h),
                "minimized": win::minimized(h),
                "maximized": win::maximized(h),
                "owner": label_of(&app, win::owner(h).map(raw)),
                "taskbar_button": win::has_taskbar_button(h),
                "appwindow": app_style,
                "toolwindow": tool_style,
                "inner": [(cw as f64 / scale * 100.0).round() / 100.0, (ch as f64 / scale * 100.0).round() / 100.0],
                "smallest_inner": [(mw as f64 / scale * 100.0).round() / 100.0, (mh as f64 / scale * 100.0).round() / 100.0],
                "frame": [f.x, f.y, f.w, f.h],
                "area": [area.x, area.y, area.w, area.h],
                "frame_inside_area": area.contains(&f),
                "scale": scale,
                "shows": shows.shows,
                "hides": shows.hides,
                "first_show_ms": shows.first_show_ms,
                "fit": o.map(|o| json!({"open": [o.fit.open.0, o.fit.open.1], "smallest": [o.fit.smallest.0, o.fit.smallest.1]})),
                "created_ms": o.map(|o| o.created_ms),
                "ready_ms": o.and_then(|o| o.ready_ms),
                "shown_ms": o.and_then(|o| o.shown_ms),
                "hidden_at_build": o.map(|o| o.hidden_at_build),
                "shown_without_ready": o.map(|o| o.shown_without_ready),
            }),
        );
    }
    let main_thread = hwnd_of(&app, "main").map(|h| win::thread_of(hwnd(h)));
    let active = main_thread.and_then(win::active_of).map(raw);
    let keyboard = browser_thread(&app).and_then(win::keyboard_of).map(|k| raw(win::root(k)));
    let (desktop, input_desktop) = win::desktops();
    json!({
        "windows": out,
        "stack": st(&conf).stack.labels(),
        "active": label_of(&app, active),
        "keyboard": label_of(&app, keyboard),
        "desktop": desktop,
        "input_desktop": input_desktop,
    })
}

fn refuse_on_the_person_s_desktop() -> Result<(), String> {
    if win::on_own_desktop() { Ok(()) } else { Err("refused: not on a desktop of its own".into()) }
}

/// A key pressed (F1 by default) where Windows sends keys now, held for `repeats` repeats: answers the window that
/// got it.
#[tauri::command]
fn post_key(app: AppHandle, vk: Option<u16>, repeats: Option<u32>) -> Result<String, String> {
    refuse_on_the_person_s_desktop()?;
    let k = browser_thread(&app).and_then(win::keyboard_of).ok_or("no window has the keyboard")?;
    if !win::press(k, vk.unwrap_or(VK_F1), repeats.unwrap_or(0)) {
        return Err("the key wasn't posted".into());
    }
    Ok(label_of(&app, Some(raw(win::root(k)))))
}

/// Text typed where Windows sends keys now: answers the window that got it.
#[tauri::command]
fn post_text(app: AppHandle, text: String) -> Result<String, String> {
    refuse_on_the_person_s_desktop()?;
    let k = browser_thread(&app).and_then(win::keyboard_of).ok_or("no window has the keyboard")?;
    if !win::type_text(k, &text) {
        return Err("the text wasn't posted".into());
    }
    Ok(label_of(&app, Some(raw(win::root(k)))))
}

/// The title bar's X of a window, as Windows carries it out (WM_SYSCOMMAND SC_CLOSE, then WM_CLOSE).
#[tauri::command]
fn post_close(app: AppHandle, label: String) -> Result<bool, String> {
    refuse_on_the_person_s_desktop()?;
    let h = hwnd_of(&app, &label).ok_or_else(|| format!("no window {label}"))?;
    Ok(win::post(hwnd(h), WM_SYSCOMMAND, SC_CLOSE as usize, 0))
}

/// Minimizes, maximizes or restores a window, as its title bar's buttons do.
#[tauri::command]
async fn set_state(app: AppHandle, label: String, state: String) -> Result<(), String> {
    refuse_on_the_person_s_desktop()?;
    let w = app.get_webview_window(&label).ok_or_else(|| format!("no window {label}"))?;
    match state.as_str() {
        "minimized" => w.minimize(),
        "maximized" => w.maximize(),
        "normal" => w.unmaximize(),
        "restored" => w.unminimize(),
        other => return Err(format!("no state {other}")),
    }
    .map_err(|e| e.to_string())
}

/// The person makes a window of the app the one in use (the Python tests' activateWindow): it gets the activation.
#[tauri::command]
async fn activate(app: AppHandle, label: String) -> Result<(), String> {
    refuse_on_the_person_s_desktop()?;
    let h = hwnd_of(&app, &label).ok_or_else(|| format!("no window {label}"))?;
    on_main(&app, move || win::activate(hwnd(h))).ok_or_else(|| "the window thread didn't answer".to_owned())
}

/// Asks for a size (logical pixels) and answers the size Windows gave.
#[tauri::command]
async fn win_resize(app: AppHandle, label: String, w: f64, h: f64) -> Result<[f64; 2], String> {
    refuse_on_the_person_s_desktop()?;
    let win = app.get_webview_window(&label).ok_or_else(|| format!("no window {label}"))?;
    win.set_size(LogicalSize::new(w, h)).map_err(|e| e.to_string())?;
    let scale = win.scale_factor().map_err(|e| e.to_string())?;
    let size = win.inner_size().map_err(|e| e.to_string())?.to_logical::<f64>(scale);
    Ok([size.width, size.height])
}

/// A stand-in for the monitor's free room (logical pixels), as the Python tests stand in QScreen.availableGeometry;
/// None: the real one.
#[tauri::command]
fn stand_in(size: Option<[f64; 2]>, conf: tauri::State<'_, Conf>) -> Result<(), String> {
    refuse_on_the_person_s_desktop()?;
    st(&conf).stand_in = size.map(|[w, h]| (w, h));
    Ok(())
}

/// Help's window goes for good, so the next F1 makes it again (the size checks make it on each stand-in screen).
#[tauri::command]
async fn drop_help(app: AppHandle) -> Result<(), String> {
    refuse_on_the_person_s_desktop()?;
    if let Some(help) = app.get_webview_window("help") {
        help.close().map_err(|e| e.to_string())?;
        help.destroy().map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
fn log(conf: tauri::State<'_, Conf>) -> Value {
    Value::Array(st(&conf).log.clone())
}

/// Ends the program, as the app's own quit will (the driver's way to end a run cleanly).
#[tauri::command]
fn quit(app: AppHandle) {
    app.exit(0);
}

fn main() {
    let _ = win::STARTED.set(Instant::now());
    let look = std::env::args().skip(1).any(|a| a == "--look");
    let var = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
    let Some(work) = var("S6_WORK") else {
        // (run by hand without its folder: nothing to do, and no window to show)
        return;
    };
    // Never on the owner's screen unless the owner's look asks for it: the test build runs on a desktop of its own
    // (s6-launch makes one); on the person's desktop it ends at once, before any window is made.
    if !look && !win::on_own_desktop() {
        std::process::exit(3);
    }
    let conf = Conf {
        webview: PathBuf::from(work).join("webview"),
        look,
        wrong_order: var("S6_WRONG_ORDER").as_deref() == Some("1"),
        no_activate: var("S6_NO_ACTIVATE").as_deref() == Some("1"),
        ready_limit: Duration::from_millis(var("S6_READY_LIMIT_MS").and_then(|v| v.parse().ok()).unwrap_or(5000)),
        never_ready: var("S6_NEVER_READY").map(|v| v.split(',').map(str::to_owned).collect()).unwrap_or_default(),
        state: Mutex::new(State::default()),
    };
    tauri::Builder::default()
        .manage(conf)
        .invoke_handler(tauri::generate_handler![
            win_open,
            help_open,
            win_ready,
            win_args,
            win_close,
            wait_got_picture,
            wins,
            post_key,
            post_text,
            post_close,
            set_state,
            activate,
            win_resize,
            stand_in,
            drop_help,
            log,
            quit
        ])
        .on_window_event(|window, event| match event {
            WindowEvent::CloseRequested { api, .. } => closing(window, api),
            WindowEvent::Destroyed => gone(window),
            _ => {}
        })
        .setup(|app| {
            let handle = app.handle().clone();
            note(&handle.state::<Conf>(), json!({"event": "setup"}));
            let look = handle.state::<Conf>().look;
            make(&handle, "main", None, "main", json!({"look": look}))?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("the test build");
}
