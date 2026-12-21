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
//! - S6_NO_ACTIVATE: "1" leaves the activation after a close, and the keyboard, to Windows alone (what Windows does
//!   by itself);
//! - WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: the driver's `--remote-debugging-port=0`, read by WebView2 itself.
// (no console window either: a console program would open one)
#![windows_subsystem = "windows"]

mod rules;
mod win;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Condvar, Mutex, MutexGuard, OnceLock};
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
/// How long a request for a window waits for that window's last close to end (Tauri destroys a window right after its
/// close request; its label can't be used again before).
const GONE_LIMIT: Duration = Duration::from_secs(2);

/// Where a window is in its life. Decided under one lock together with the stack of blocking windows, so a second
/// request for a window that is being made finds the first request's record: one window, and the first request's
/// change of the stack stays (S6's verifier: two requests for Find at once took Find out of the stack, and two for
/// Help made two Help windows).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    /// Asked for: being made and placed, hidden.
    Making,
    /// Made and placed: shown once its page has said ready.
    Made,
    /// Its close request has run: Tauri destroys it next.
    Closing,
}

/// What the program keeps of each window, from the request that asks for it until Tauri has destroyed it.
struct Open {
    phase: Phase,
    /// The window it was asked from: the owner of the lowest blocking window (rules::Stack::under).
    from: String,
    args: Value,
    /// The size it opened at and its smallest, as fit_to_screen gave them for its monitor.
    fit: Option<rules::Fit>,
    created_ms: Option<f64>,
    /// Windows said it wasn't shown right after it was made.
    hidden_at_build: Option<bool>,
    ready_ms: Option<f64>,
    shown_ms: Option<f64>,
    /// It showed because its page never said ready within the limit.
    shown_without_ready: bool,
}

impl Open {
    fn asked(from: &str, args: Value) -> Open {
        Open {
            phase: Phase::Making,
            from: from.to_owned(),
            args,
            fit: None,
            created_ms: None,
            hidden_at_build: None,
            ready_ms: None,
            shown_ms: None,
            shown_without_ready: false,
        }
    }
}

#[derive(Default)]
struct State {
    stack: Stack,
    open: HashMap<String, Open>,
    /// The setting under the pointer in each window's page, as its page told it (the window's label and the Help
    /// entry), the latest last: F1 in another window opens that entry (GH-F01).
    hover: Vec<(String, String)>,
    /// A stand-in for the monitor's free room, in logical pixels (the tests' small screens), at the real one's corner.
    stand_in: Option<(f64, f64)>,
    /// A stand-in for the person's pointer on the screen (physical pixels): on a desktop of its own the real one is on
    /// another desktop.
    stand_in_pointer: Option<(i32, i32)>,
    log: Vec<Value>,
}

struct Conf {
    webview: PathBuf,
    look: bool,
    wrong_order: bool,
    /// Windows alone gives the activation back after a close, and moves the keyboard (S6_NO_ACTIVATE=1: measured
    /// against the app's own).
    no_activate: bool,
    ready_limit: Duration,
    never_ready: Vec<String>,
    state: Mutex<State>,
    /// Told each time a window has gone: a request for a window that is still closing waits for it.
    gone: Condvar,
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

/// The labels of the windows whose close is under way: left as they are until they have gone.
fn closing_labels(conf: &Conf) -> Vec<String> {
    st(conf).open.iter().filter(|(_, o)| o.phase == Phase::Closing).map(|(l, _)| l.clone()).collect()
}

/// Each window's owner as the stack says, on the window thread (Windows asks that of an owner's change): each blocking
/// window owned by the window under it, the lowest one by the window it was asked from (the main window when that one
/// is gone, closing or Help), and Help by nothing while it blocks nothing. The lowest first, so a window is never
/// given an owner that it owns itself (S6's verifier: a blocking window asked for over Help is owned by Help, and Help
/// then goes over it).
fn sync_owners(app: &AppHandle) {
    let conf = app.state::<Conf>();
    let (stack, froms) = {
        let s = st(&conf);
        let froms: HashMap<String, String> = s.open.iter().map(|(l, o)| (l.clone(), o.from.clone())).collect();
        (s.stack.clone(), froms)
    };
    let closing = closing_labels(&conf);
    let usable = |l: &str| l != "help" && !closing.iter().any(|c| c == l) && hwnd_of(app, l).is_some();
    let mut wants: Vec<(&str, Option<String>)> = Vec::new();
    for label in stack.labels() {
        let owner = match stack.under(label) {
            Some(Some(below)) => Some(below.to_owned()),
            _ if label == "help" => None,
            _ => Some(froms.get(label).filter(|f| *f != label && usable(f)).cloned().unwrap_or_else(|| "main".into())),
        };
        wants.push((label, owner));
    }
    if stack.under("help").is_none() {
        wants.push(("help", None));
    }
    for (label, owner) in wants {
        let Some(h) = hwnd_of(app, label) else { continue };
        // (an owner still being made has no window yet: the window keeps its owner until the next settle)
        let want = match owner {
            Some(o) => match hwnd_of(app, &o) {
                Some(oh) => Some(oh),
                None => continue,
            },
            None => None,
        };
        if win::owner(hwnd(h)).map(raw) != want {
            win::set_owner(hwnd(h), want.map(hwnd));
            note(&conf, json!({"event": "owner", "window": label, "owner": label_of(app, want)}));
        }
    }
}

/// Every window takes input or waits as the stack says: Windows' EnableWindow, as its own dialogs do to their owner.
/// A window that waits takes no click, and Windows brings the blocking window forward when it is clicked; the keyboard
/// follows (keyboard_follows). A window whose close is under way is left as it is.
fn apply_inputs(app: &AppHandle) {
    let conf = app.state::<Conf>();
    let stack = st(&conf).stack.clone();
    let closing = closing_labels(&conf);
    for s in &rules::SPECS {
        let Some(h) = hwnd_of(app, s.label) else { continue };
        if closing.iter().any(|c| c == s.label) {
            continue;
        }
        let want = stack.takes_input(s.label);
        if win::enabled(hwnd(h)) != want {
            win::enable(hwnd(h), want);
            note(&conf, json!({"event": if want { "takes input" } else { "waits" }, "window": s.label}));
        }
    }
    if !conf.no_activate {
        keyboard_follows(app);
    }
}

/// The keyboard follows the inputs, on the window thread. Windows leaves the keyboard with a window it disables, so
/// until the blocking window shows (about 0.1 s, its web view being made) a key typed reached the page of the window
/// that waits (measured: Esc in Find closed Find and the window being made). So the active window that waits gives
/// the keyboard up: a key typed then goes to that window itself, whose watch drops it (win.rs). The active window that
/// takes input again with no keyboard gets it back, and wry passes it on to its web view (a failed making's undo;
/// Windows does this itself when it activates a window).
fn keyboard_follows(app: &AppHandle) {
    let Some(a) = win::active().map(raw) else { return };
    let label = label_of(app, Some(a));
    if label == "another window" {
        return;
    }
    let has = win::keyboard().is_some();
    if !win::enabled(hwnd(a)) && has {
        win::give_keyboard(None);
        note(&app.state::<Conf>(), json!({"event": "keyboard taken", "window": label}));
    } else if win::enabled(hwnd(a)) && !has && win::shown(hwnd(a)) && !win::minimized(hwnd(a)) {
        win::give_keyboard(Some(hwnd(a)));
        note(&app.state::<Conf>(), json!({"event": "keyboard given back", "window": label}));
    }
}

/// Owners, then inputs, as the stack says now, on the window thread.
fn settle(app: &AppHandle) {
    let handle = app.clone();
    on_main(app, move || {
        sync_owners(&handle);
        apply_inputs(&handle);
    });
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

/// Makes a window whose record its request made, hidden until its page says ready: its title and its size by
/// fit_to_screen against the work area of its monitor, Windows' minimize and maximize buttons only where 1.7.17 has
/// them, owned by `owner` (no taskbar button then). An owned window is made on its owner's monitor and centred over
/// it; a window of its own goes where Windows puts it, on the monitor of `near` (the window it opens from) or, when
/// Windows puts it on another one, fitted to that one. Either way its frame stays inside the work area. Before it can
/// show, its owner and its input follow the stack as it is then (it may have changed while the window was made).
fn make(app: &AppHandle, label: &str, owner: Option<&str>, near: &str) -> Result<WebviewWindow, String> {
    let spec = rules::spec(label).ok_or_else(|| format!("no window {label}"))?;
    let conf = app.state::<Conf>();
    let (mut area, scale) = area_of(app, near);
    let mut fit = rules::fit(spec.size, spec.smallest, (area.w as f64 / scale, area.h as f64 / scale));
    let kind = st(&conf).open.get(label).and_then(|o| o.args["kind"].as_str().map(str::to_owned));
    let title = rules::title(label, kind.as_deref(), (2, 1));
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
    if !spec.kind.title_buttons() {
        b = b.minimizable(false).maximizable(false);
    }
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
    // (in its record before it exists: its page may ask for its args and say ready as soon as it has loaded)
    if let Some(o) = st(&conf).open.get_mut(label) {
        o.created_ms = Some(created_ms);
        o.fit = Some(fit);
    }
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
    let handle = app.clone();
    let (hidden, at_build) = on_main(app, move || {
        win::watch(hwnd(h));
        let hidden = !win::shown(hwnd(h));
        let (frame, whole) = (win::frame(hwnd(h)), win::window_rect(hwnd(h)));
        let over = over.map_or(frame, |o| win::frame(hwnd(o)));
        let (x, y) = rules::place(over, (frame.w, frame.h), area);
        win::move_to(hwnd(h), x - (frame.x - whole.x), y - (frame.y - whole.y));
        sync_owners(&handle);
        apply_inputs(&handle);
        let seen = json!({"frame": [frame.x, frame.y, frame.w, frame.h], "whole": [whole.x, whole.y, whole.w, whole.h],
                          "over": [over.x, over.y, over.w, over.h], "to": [x, y]});
        (hidden, seen)
    })
    .unwrap_or((false, Value::Null));
    // (placed: it shows now if its page said ready meanwhile, else when it does)
    let show = {
        let mut s = st(&conf);
        match s.open.get_mut(label) {
            Some(o) if o.phase == Phase::Making => {
                o.phase = Phase::Made;
                o.fit = Some(fit);
                o.hidden_at_build = Some(hidden);
                let show = o.ready_ms.is_some() && o.shown_ms.is_none();
                if show {
                    o.shown_ms = Some(win::ms());
                }
                show
            }
            _ => false,
        }
    };
    note(&conf, json!({"event": "made", "window": label, "owner": owner, "hidden": hidden, "at_build": at_build}));
    if show && let Err(e) = show_now(app, label) {
        note(&conf, json!({"event": "not shown", "window": label, "why": e}));
    }
    show_late(app.clone(), label.to_owned(), created_ms, conf.ready_limit);
    Ok(w)
}

/// A window whose page never says ready shows anyway after the limit, so no window is left waiting behind a window
/// that never comes.
fn show_late(app: AppHandle, label: String, created_ms: f64, limit: Duration) {
    std::thread::spawn(move || {
        std::thread::sleep(limit);
        let conf = app.state::<Conf>();
        let late = {
            let mut s = st(&conf);
            match s.open.get_mut(&label) {
                Some(o)
                    if o.created_ms == Some(created_ms)
                        && o.phase == Phase::Made
                        && o.ready_ms.is_none()
                        && o.shown_ms.is_none() =>
                {
                    o.shown_ms = Some(win::ms());
                    o.shown_without_ready = true;
                    true
                }
                _ => false,
            }
        };
        if late {
            let _ = show_now(&app, &label);
            note(&conf, json!({"event": "shown without its page ready", "window": label}));
        }
    });
}

/// Shows a window whose page is ready (each window once; Help again after its close): Windows activates it and wry
/// gives its web view the keyboard. A window that waits (made while a blocking window is open) shows right under the
/// top blocking window, which keeps the activation: only the stack's top takes input (rule 3), as 1.7.17's Qt gives the
/// activation back to its modal window.
fn show_now(app: &AppHandle, label: &str) -> Result<(), String> {
    let w = app.get_webview_window(label).ok_or_else(|| format!("no window {label}"))?;
    let h = raw(w.hwnd().map_err(|e| e.to_string())?);
    let top = st(&app.state::<Conf>()).stack.top().filter(|t| *t != label).map(str::to_owned);
    let top = top.and_then(|t| hwnd_of(app, &t));
    let handle = app.clone();
    on_main(app, move || {
        if let Some(t) = top {
            win::place_below(hwnd(h), hwnd(t));
        }
        // (tao's show is SW_SHOW, which activates the window, also one made WS_EX_NOACTIVATE for the time of its show
        // (measured): a window that waits is the active one for a moment, in this step only, as under 1.7.17's Qt)
        let shown = w.show().map_err(|e| e.to_string());
        note(&handle.state::<Conf>(), json!({"event": "shown", "window": label_of(&handle, Some(h))}));
        // (tao writes a window's styles anew at each change of its flags, a show, hide or maximize among them (only a
        // minimize or a restore from it alone doesn't), which takes Windows' WS_DISABLED away: tao 0.38.0
        // window_state.rs apply_diff. So the stack's inputs again)
        apply_inputs(&handle);
        if let Some(t) = top.filter(|&t| win::shown(hwnd(t))) {
            win::activate(hwnd(t));
        }
        shown
    })
    .unwrap_or_else(|| Err("the window thread didn't answer".into()))
}

/// A window asked for again comes to the front, un-minimized as it was, with the windows that own it (a minimized
/// owner hides the windows it owns). No input is sent (never Tauri's set_focus); Windows lets the program activate its
/// own window while the program is the one in use. A window that waits comes up right under the top blocking window,
/// which takes the activation, as Windows does when a window that waits is clicked.
fn front(app: &AppHandle, label: &str) {
    let Some(h) = hwnd_of(app, label) else { return };
    let top = st(&app.state::<Conf>()).stack.top().filter(|t| *t != label).map(str::to_owned);
    let to = top.and_then(|t| hwnd_of(app, &t)).unwrap_or(h);
    let handle = app.clone();
    on_main(app, move || {
        // (the owners first: the window itself shows only once they do)
        for start in [h, to] {
            let mut chain = vec![start];
            let mut at = start;
            while let Some(o) = win::owner(hwnd(at)).map(raw) {
                if chain.len() > rules::SPECS.len() {
                    break;
                }
                chain.push(o);
                at = o;
            }
            for x in chain.into_iter().rev().filter(|&x| win::minimized(hwnd(x))) {
                if let Some(w) = handle.get_webview_window(&label_of(&handle, Some(x))) {
                    let _ = w.unminimize();
                }
            }
        }
        if to != h {
            win::place_below(hwnd(h), hwnd(to));
        }
        apply_inputs(&handle);
        if win::shown(hwnd(to)) {
            win::activate(hwnd(to));
        }
    });
}

/// Waits (up to GONE_LIMIT) until a window whose close is under way has gone, so its label can be used again.
fn wait_gone(conf: &Conf, label: &str) {
    let s = st(conf);
    let _ =
        conf.gone.wait_timeout_while(s, GONE_LIMIT, |s| s.open.get(label).is_some_and(|o| o.phase == Phase::Closing));
}

/// What a request for a window does, decided under the lock.
enum Step {
    /// It is open and shown: to the front.
    Front,
    /// It is being made: nothing more (it shows, and takes the activation, once its page is ready).
    Nothing,
    /// Its last close is under way: wait for it to go, then ask again.
    Gone,
    /// Its record is made: make it, with this owner.
    Make(Option<String>),
}

/// Opens a window, or brings it to the front: `from` is the window it opens from (Help: help_open's way). Answers
/// "made", "being made" or "in front"; the log keeps each answer.
/// (async: a window made in a plain command never comes, as the command holds the thread that makes windows: S1)
#[tauri::command]
async fn win_open(app: AppHandle, label: String, from: String, args: Option<Value>) -> Result<String, String> {
    note(&app.state::<Conf>(), json!({"event": "request", "window": label, "from": from}));
    let answer = if label == "help" {
        let entry = args.as_ref().and_then(|a| a["entry"].as_str()).map(str::to_owned);
        open_help(&app, entry, &from)
    } else {
        open(&app, &label, &from, args)
    };
    note(
        &app.state::<Conf>(),
        json!({"event": "asked", "window": label, "from": from, "answer": format!("{answer:?}")}),
    );
    answer
}

/// A window opened or brought to the front. The check whether it is open or being made, its record and the stack's
/// change are one step under the lock, so a second request while it is made (a double-click, two pages asking) brings
/// nothing new.
fn open(app: &AppHandle, label: &str, from: &str, args: Option<Value>) -> Result<String, String> {
    let (app, label, from) = (app.clone(), label.to_owned(), from.to_owned());
    let spec = rules::spec(&label).ok_or_else(|| format!("no window {label}"))?;
    let conf = app.state::<Conf>();
    let mut args = Some(args.unwrap_or_else(|| json!({})));
    let mut waited = false;
    let owner = loop {
        let step = {
            let mut s = st(&conf);
            match s.open.get(&label).map(|o| (o.phase, o.shown_ms.is_some())) {
                Some((Phase::Made, true)) => Step::Front,
                Some((Phase::Making | Phase::Made, _)) => Step::Nothing,
                Some((Phase::Closing, _)) => Step::Gone,
                None => {
                    // (a blocking window goes over the top one: Stack::open gives its owner)
                    let owner = match spec.kind {
                        Kind::Modal => Some(s.stack.open(&label, &from)),
                        Kind::Owned => Some(from.clone()),
                        Kind::Main | Kind::Own | Kind::Help => None,
                    };
                    s.open.insert(label.clone(), Open::asked(&from, args.take().unwrap_or_default()));
                    Step::Make(owner)
                }
            }
        };
        match step {
            Step::Front => {
                front(&app, &label);
                return Ok("in front".into());
            }
            Step::Nothing => return Ok("being made".into()),
            Step::Gone if !waited => {
                waited = true;
                note(&conf, json!({"event": "waits for its close", "window": label}));
                wait_gone(&conf, &label);
            }
            Step::Gone => return Err(format!("the window {label} is still closing")),
            Step::Make(owner) => break owner,
        }
    };
    let near = owner.clone().unwrap_or_else(|| from.clone());
    // (the other windows wait before it is made, as Windows' dialogs disable their owner first: no click gets in
    // while its page loads)
    if spec.kind == Kind::Modal {
        settle(&app);
    }
    if let Err(e) = make(&app, &label, owner.as_deref(), &near) {
        // (only its own change is undone: its record and its place in the stack)
        {
            let mut s = st(&conf);
            s.open.remove(&label);
            s.stack.close(&label);
        }
        settle(&app);
        conf.gone.notify_all();
        note(&conf, json!({"event": "not made", "window": label, "why": e}));
        return Err(e);
    }
    Ok("made".into())
}

/// The window of the app that Windows finds under the pointer. On a desktop of its own the person's pointer is on
/// another desktop, so only the tests' stand-in counts there (none: no window).
fn pointer_window(app: &AppHandle) -> Option<String> {
    let at = if win::on_own_desktop() { st(&app.state::<Conf>()).stand_in_pointer } else { win::pointer() }?;
    let label = label_of(app, win::window_at(at).map(raw));
    (label != "another window").then_some(label)
}

/// The setting under the pointer when the pointer is over another window of the app that takes input: the entry that
/// window's page told last (help_hover), counted only while Windows finds that window under the pointer, so an entry
/// left by a page that never heard the pointer leave (it waited, or another window came over it) doesn't count.
/// 1.7.17 asks Qt for the widget under the pointer anywhere in the app (window.py help_here), but not in a window
/// that waits behind a blocking one (GH-F03). None when the pointer is over `from` itself (its page's own entry
/// counts then), over no setting, or over no window of the app.
fn pointer_entry(app: &AppHandle, from: &str) -> Option<String> {
    let under = pointer_window(app).filter(|u| u != from)?;
    let conf = app.state::<Conf>();
    let (hover, stack) = {
        let s = st(&conf);
        (s.hover.clone(), s.stack.clone())
    };
    let usable = hwnd_of(app, &under).is_some_and(|h| win::shown(hwnd(h)) && !win::minimized(hwnd(h)));
    if !usable || !stack.takes_input(&under) {
        return None;
    }
    hover.into_iter().find(|(l, _)| *l == under).map(|(_, e)| e)
}

/// What a request for Help does, decided under the lock.
enum HelpStep {
    /// Help is made now.
    Make,
    /// Help is being made: it shows when its page is ready, at the newest entry.
    Wait,
    /// Help is made: the entry, and Help in front (shown again after a close).
    Front,
}

/// Help at an entry (None: at its page), asked for from the window `from` (F1 there, or a Help button). Answers as
/// win_open; the log keeps each answer.
#[tauri::command]
async fn help_open(app: AppHandle, entry: Option<String>, from: String) -> Result<String, String> {
    note(&app.state::<Conf>(), json!({"event": "request", "window": "help", "from": from}));
    let answer = open_help(&app, entry, &from);
    note(
        &app.state::<Conf>(),
        json!({"event": "asked", "window": "help", "from": from, "answer": format!("{answer:?}")}),
    );
    answer
}

/// One Help for the whole app, also for two requests at once. While a window blocks the others, Help goes over the top
/// one, owned by it, and blocks too; else it is a window of its own; F1 in Help keeps it where it is
/// (rules::Stack::help). The setting under the pointer in another window that takes input comes before the page's own
/// entry (GH-F01).
fn open_help(app: &AppHandle, entry: Option<String>, from: &str) -> Result<String, String> {
    let (app, from) = (app.clone(), from.to_owned());
    let conf = app.state::<Conf>();
    let entry = pointer_entry(&app, &from).or(entry);
    let mut waited = false;
    let (step, mv) = loop {
        let step = {
            let mut s = st(&conf);
            match s.open.get("help").map(|o| (o.phase, o.shown_ms.is_some())) {
                Some((Phase::Closing, _)) => None,
                found => {
                    let mv = s.stack.help();
                    let step = match found {
                        None => {
                            s.open.insert("help".into(), Open::asked(&from, json!({"entry": entry})));
                            HelpStep::Make
                        }
                        Some((_, shown)) => {
                            if let Some(o) = s.open.get_mut("help") {
                                o.args["entry"] = json!(entry);
                            }
                            if shown { HelpStep::Front } else { HelpStep::Wait }
                        }
                    };
                    Some((step, mv))
                }
            }
        };
        match step {
            Some(x) => break x,
            None if !waited => {
                waited = true;
                wait_gone(&conf, "help");
            }
            None => return Err("Help is still closing".into()),
        }
    };
    note(&conf, json!({"event": "help", "entry": entry, "from": from, "move": format!("{mv:?}")}));
    // (the window under Help waits before Help is made or comes over it; Help's owner follows the stack)
    settle(&app);
    match step {
        HelpStep::Make => {
            let near = match &mv {
                HelpMove::Over(t) => t.clone(),
                _ => from.clone(),
            };
            // (made with no owner, so tao gives it WS_EX_APPWINDOW: its taskbar button stays with any owner it gets)
            if let Err(e) = make(&app, "help", None, &near) {
                {
                    let mut s = st(&conf);
                    s.open.remove("help");
                    s.stack.close("help");
                }
                settle(&app);
                conf.gone.notify_all();
                return Err(e);
            }
            Ok("made".into())
        }
        HelpStep::Wait => {
            // (its page may have asked for its args already: the newest entry goes to it too)
            let _ = app.emit_to("help", "help-entry", &entry);
            Ok("being made".into())
        }
        HelpStep::Front => {
            let _ = app.emit_to("help", "help-entry", &entry);
            if !hwnd_of(&app, "help").is_some_and(|h| win::shown(hwnd(h))) {
                show_now(&app, "help")?;
            }
            // (in front, un-minimized as it was, maximized or not: help_window.py open_at)
            front(&app, "help");
            Ok("in front".into())
        }
    }
}

/// The setting under the pointer in this window's page changed: its Help entry, or None (no setting there, or the
/// pointer left the page). Kept for F1 in another window (pointer_entry).
#[tauri::command]
fn help_hover(window: WebviewWindow, entry: Option<String>, conf: tauri::State<'_, Conf>) {
    let label = window.label();
    let mut s = st(&conf);
    s.hover.retain(|(l, _)| l != label);
    if let Some(e) = entry {
        s.hover.push((label.to_owned(), e));
    }
}

/// The window's page is ready: the window shows once it is placed (Windows activates it, and wry then gives its web
/// view the keyboard).
#[tauri::command]
fn win_ready(app: AppHandle, window: WebviewWindow, conf: tauri::State<'_, Conf>) -> Result<f64, String> {
    let label = window.label().to_owned();
    if conf.never_ready.contains(&label) {
        return Ok(-1.0);
    }
    let at = win::ms();
    let show = {
        let mut s = st(&conf);
        let Some(o) = s.open.get_mut(&label) else { return Ok(at) };
        o.ready_ms.get_or_insert(at);
        let show = o.phase == Phase::Made && o.shown_ms.is_none();
        if show {
            o.shown_ms = Some(at);
        }
        show
    };
    if show {
        show_now(&app, &label)?;
        if let Some(o) = st(&conf).open.get_mut(&label) {
            o.shown_ms = Some(win::ms());
        }
    }
    Ok(at)
}

/// What the window was opened with (Find's kind, Help's newest entry, the main window's look).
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
            apply_inputs(app);
        }
        // (as a window of its own, the window under it in Windows' order takes the activation, as Windows gives it
        // when the window in use hides; measured: on the test desktop Windows gave it to no window after Help hid)
        let ours: Vec<isize> = rules::SPECS.iter().filter_map(|s| hwnd_of(app, s.label)).collect();
        let below = win::next_below(hwnd(h), &ours);
        let _ = window.hide();
        // (a hidden Help is owned by nothing, and a blocking window that went over it gets the window under it; the
        // hide wrote Help's styles anew: see show_now)
        sync_owners(app);
        apply_inputs(app);
        if !conf.wrong_order {
            give_back(app, &stack, &[below]);
        }
        return;
    }
    let (mv, stack) = {
        let mut s = st(&conf);
        if let Some(o) = s.open.get_mut(&label) {
            o.phase = Phase::Closing;
        }
        (s.stack.close(&label), s.stack.clone())
    };
    let help = app.get_webview_window("help");
    let mut help_moved = None;
    if let (Some(mv), Some(help)) = (mv, help.as_ref())
        && let Ok(hh) = help.hwnd().map(raw)
    {
        help_moved = Some(hh);
        // (minimized over a window that it blocks, Help comes back: else that window takes no input and nothing on
        // the screen says why; as a window of its own it stays minimized: help_window.py _under_gone)
        if matches!(mv, HelpMove::Over(_)) && win::minimized(hwnd(hh)) {
            let _ = help.unminimize();
        }
        note(&conf, json!({"event": "help follows", "under": label}));
    }
    let up = win::owner(hwnd(h));
    sync_owners(app);
    // (any other window it owns gets its owner)
    for s in &rules::SPECS {
        if let Some(o) = hwnd_of(app, s.label).filter(|&o| win::owner(hwnd(o)).map(raw) == Some(h)) {
            win::set_owner(hwnd(o), up);
        }
    }
    if !conf.wrong_order {
        apply_inputs(app);
        // (Help that was over it keeps the activation, unless it stays minimized; else its owner takes it)
        give_back(app, &stack, &[help_moved, up.map(raw)]);
    }
}

/// A window has gone: forgotten; one that Windows destroyed without a close request (with its owner) leaves the stack.
/// A request that waits for it goes on.
fn gone(window: &Window) {
    let app = window.app_handle();
    let conf = app.state::<Conf>();
    let label = window.label().to_owned();
    {
        let mut s = st(&conf);
        s.open.remove(&label);
        s.hover.retain(|(l, _)| *l != label);
        s.stack.close(&label);
    }
    note(&conf, json!({"event": "gone", "window": label}));
    sync_owners(app);
    apply_inputs(app);
    conf.gone.notify_all();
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
    let ours: Vec<isize> = rules::SPECS.iter().filter_map(|s| hwnd_of(&app, s.label)).collect();
    for s in &rules::SPECS {
        let Some(w) = app.get_webview_window(s.label) else { continue };
        let Ok(h) = w.hwnd() else { continue };
        let scale = w.scale_factor().unwrap_or(1.0);
        let (cw, ch) = win::client_size(h);
        let (mw, mh) = win::smallest_inside(h);
        let (app_style, tool_style) = win::taskbar_styles(h);
        let (min_box, max_box) = win::title_bar_buttons(h);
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
                "minimize_box": min_box,
                "maximize_box": max_box,
                "z": win::z_rank(h, &ours),
                "inner": [(cw as f64 / scale * 100.0).round() / 100.0, (ch as f64 / scale * 100.0).round() / 100.0],
                "smallest_inner": [(mw as f64 / scale * 100.0).round() / 100.0, (mh as f64 / scale * 100.0).round() / 100.0],
                "frame": [f.x, f.y, f.w, f.h],
                "area": [area.x, area.y, area.w, area.h],
                "frame_inside_area": area.contains(&f),
                "scale": scale,
                "shows": shows.shows,
                "hides": shows.hides,
                "activations": shows.activations,
                "keys_dropped": shows.keys_dropped,
                "first_show_ms": shows.first_show_ms,
                "fit": o.and_then(|o| o.fit).map(|f| json!({"open": [f.open.0, f.open.1], "smallest": [f.smallest.0, f.smallest.1]})),
                "created_ms": o.and_then(|o| o.created_ms),
                "ready_ms": o.and_then(|o| o.ready_ms),
                "shown_ms": o.and_then(|o| o.shown_ms),
                "hidden_at_build": o.and_then(|o| o.hidden_at_build),
                "shown_without_ready": o.map(|o| o.shown_without_ready),
            }),
        );
    }
    let main_thread = hwnd_of(&app, "main").map(|h| win::thread_of(hwnd(h)));
    let active = main_thread.and_then(win::active_of).map(raw);
    let keyboard = browser_thread(&app).and_then(win::keyboard_of).map(|k| raw(win::root(k)));
    let (desktop, input_desktop) = win::desktops();
    let pointer = pointer_window(&app).unwrap_or_default();
    let s = st(&conf);
    json!({
        "windows": out,
        "pointer": pointer,
        "stack": s.stack.labels(),
        "hover": s.hover,
        "active": label_of(&app, active),
        "keyboard": label_of(&app, keyboard),
        "desktop": desktop,
        "input_desktop": input_desktop,
    })
}

fn refuse_on_the_person_s_desktop() -> Result<(), String> {
    if win::on_own_desktop() { Ok(()) } else { Err("refused: not on a desktop of its own".into()) }
}

/// A key pressed (F1 by default) where Windows sends keys now, held for `repeats` repeats, and `then` a second key
/// pressed right after it in the same step (two keys typed before the app can act on the first): answers the window
/// that got it, with ", then <label>" for the second. When no window has the keyboard, Windows sends a key to the
/// active window itself: the answer is then that window's label with " (no keyboard)", and `alt` holds Alt.
#[tauri::command]
fn post_key(
    app: AppHandle,
    vk: Option<u16>,
    repeats: Option<u32>,
    then: Option<u16>,
    alt: Option<bool>,
) -> Result<String, String> {
    refuse_on_the_person_s_desktop()?;
    let vk = vk.unwrap_or(VK_F1);
    let (to, posted) = if let Some(k) = browser_thread(&app).and_then(win::keyboard_of) {
        if alt == Some(true) {
            return Err("Alt needs the browser thread's key state (S2's way) while a web view has the keyboard".into());
        }
        let posted = win::press(k, vk, repeats.unwrap_or(0)) && then.is_none_or(|t| win::press(k, t, 0));
        (label_of(&app, Some(raw(win::root(k)))), posted)
    } else {
        let main_thread = hwnd_of(&app, "main").map(|h| win::thread_of(hwnd(h)));
        let a = main_thread.and_then(win::active_of).ok_or("no window has the keyboard, and none is active")?;
        let alt = alt == Some(true);
        let posted =
            win::press_with_no_keyboard(a, vk, alt) && then.is_none_or(|t| win::press_with_no_keyboard(a, t, alt));
        (format!("{} (no keyboard)", label_of(&app, Some(raw(a)))), posted)
    };
    if !posted {
        return Err("the key wasn't posted".into());
    }
    Ok(if then.is_some() { format!("{to}, then {to}") } else { to })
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
    .map_err(|e| e.to_string())?;
    // (tao's maximize writes the window's styles anew: see show_now)
    settle(&app);
    Ok(())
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

/// Moves a window's frame (what shows of it) to a point of its monitor's work area (logical pixels from the area's
/// top-left), as the person drags it there; answers the frame Windows then gives it (physical pixels).
#[tauri::command]
async fn place(app: AppHandle, label: String, x: f64, y: f64) -> Result<[i32; 4], String> {
    refuse_on_the_person_s_desktop()?;
    let w = app.get_webview_window(&label).ok_or_else(|| format!("no window {label}"))?;
    let scale = w.scale_factor().map_err(|e| e.to_string())?;
    let h = raw(w.hwnd().map_err(|e| e.to_string())?);
    let (area, _) = area_of(&app, &label);
    let to = (area.x + (x * scale).round() as i32, area.y + (y * scale).round() as i32);
    on_main(&app, move || {
        let (frame, whole) = (win::frame(hwnd(h)), win::window_rect(hwnd(h)));
        win::move_to(hwnd(h), to.0 - (frame.x - whole.x), to.1 - (frame.y - whole.y));
        let f = win::frame(hwnd(h));
        [f.x, f.y, f.w, f.h]
    })
    .ok_or_else(|| "the window thread didn't answer".to_owned())
}

/// A stand-in for the monitor's free room (logical pixels), as the Python tests stand in QScreen.availableGeometry;
/// None: the real one.
#[tauri::command]
fn stand_in(size: Option<[f64; 2]>, conf: tauri::State<'_, Conf>) -> Result<(), String> {
    refuse_on_the_person_s_desktop()?;
    st(&conf).stand_in = size.map(|[w, h]| (w, h));
    Ok(())
}

/// A stand-in for the person's pointer at a point of a window's page (CSS pixels from its top-left), or nowhere.
#[tauri::command]
fn stand_in_pointer(
    app: AppHandle,
    at: Option<(String, f64, f64)>,
    conf: tauri::State<'_, Conf>,
) -> Result<(), String> {
    refuse_on_the_person_s_desktop()?;
    let point = match at {
        None => None,
        Some((label, x, y)) => {
            let w = app.get_webview_window(&label).ok_or_else(|| format!("no window {label}"))?;
            let scale = w.scale_factor().map_err(|e| e.to_string())?;
            let h = w.hwnd().map_err(|e| e.to_string())?;
            Some(win::on_screen(h, ((x * scale).round() as i32, (y * scale).round() as i32)))
        }
    };
    st(&conf).stand_in_pointer = point;
    Ok(())
}

/// Help's window goes for good, so the next F1 makes it again (the size checks make it on each stand-in screen).
#[tauri::command]
async fn drop_help(app: AppHandle) -> Result<(), String> {
    refuse_on_the_person_s_desktop()?;
    if let Some(help) = app.get_webview_window("help") {
        if let Some(o) = st(&app.state::<Conf>()).open.get_mut("help") {
            o.phase = Phase::Closing;
        }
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
        gone: Condvar::new(),
    };
    tauri::Builder::default()
        .manage(conf)
        .invoke_handler(tauri::generate_handler![
            win_open,
            help_open,
            help_hover,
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
            place,
            stand_in,
            stand_in_pointer,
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
            let conf = handle.state::<Conf>();
            note(&conf, json!({"event": "setup"}));
            let look = conf.look;
            st(&conf).open.insert("main".into(), Open::asked("main", json!({"look": look})));
            make(&handle, "main", None, "main")?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("the test build");
}
