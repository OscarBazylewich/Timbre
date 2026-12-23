//! The app's windows (plan 1.4, T3; spikes\S6-modal's rules): each a Tauri window made from Rust by its label, all
//! loading the same page (the label picks its screen), hidden until its page says ready, sized by fit_to_screen
//! against its monitor's work area, owned by the window it opens from.
//!
//! - One record per window and one stack of the windows that block the others (rules::Stack), decided together under
//!   one lock: a second request while a window is being made brings nothing new; a request for an open window
//!   brings it to the front.
//! - While a window blocks the others, every other window of the app waits (Windows' EnableWindow), from before the
//!   blocking window is made; the waiting window gives up the keyboard in the same step and its watch drops the keys
//!   Windows sends it (win.rs). tao writes a window's styles anew at a show, hide or maximize, which takes WS_DISABLED
//!   away (tao 0.38.0 window_state.rs), so the inputs are applied again after each.
//! - On a close (only ever through CloseRequested, never destroy(): Windows takes a window's owned windows down with
//!   it), the windows under take input first, then the window that takes input gets the activation (SetActiveWindow
//!   on the window thread). Never Tauri's set_focus: tao's presses Alt when Windows won't bring a window forward
//!   (tests\rules.rs checks that no code calls it).
//! - Help is made once, with no owner (its own taskbar button); over a blocking window it gets that window as its
//!   owner and blocks too, never hiding to change what it blocks.
//! - The main window has no Windows title bar (the page draws it, with titlebar.rs's parts); it hides when closed and
//!   its web view goes a while later (life.rs).

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Condvar, Mutex, MutexGuard};
use std::time::Duration;

use base::places::Places;
use serde_json::{Value, json};
use tauri::{AppHandle, Emitter, LogicalSize, Manager, WebviewUrl, WebviewWindowBuilder, Window};

use studio::windows::{Opened, OverPage};

use crate::names::Identity;
use crate::rules::{self, HelpMove, Kind, Rect, Stack};
use crate::win::{self, hwnd, raw};
use crate::{events, life, titlebar};

/// How long a request for a window waits for that window's last close to end (Tauri destroys a window right after its
/// close request; its label can't be used again before).
const GONE_LIMIT: Duration = Duration::from_secs(2);
/// The most entries the shell's own record keeps (the test build's `log` command reads them).
const LOG_KEPT: usize = 2000;

/// Where a window is in its life.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// Asked for: being made and placed, hidden.
    Making,
    /// Made and placed: shown once its page has said ready.
    Made,
    /// Its close request has run: Tauri destroys it next.
    Closing,
}

/// What the shell keeps of each window, from the request that asks for it until Tauri has destroyed it.
pub struct Open {
    pub phase: Phase,
    /// The window it was asked from: the owner of the lowest blocking window (rules::Stack::under).
    pub from: String,
    /// What it was opened with (its page reads them with win_args).
    pub args: Value,
    /// The size it opened at and its smallest, as fit_to_screen gave them for its monitor.
    pub fit: Option<rules::Fit>,
    /// When it was asked to be made (the shell's clock): its show after the limit belongs to this making only.
    pub created_ms: Option<f64>,
    pub ready_ms: Option<f64>,
    pub shown_ms: Option<f64>,
    /// It showed because its page never said ready within the limit.
    pub shown_without_ready: bool,
}

impl Open {
    fn asked(from: &str, args: Value) -> Open {
        Open {
            phase: Phase::Making,
            from: from.to_owned(),
            args,
            fit: None,
            created_ms: None,
            ready_ms: None,
            shown_ms: None,
            shown_without_ready: false,
        }
    }
}

#[derive(Default)]
pub struct State {
    pub stack: Stack,
    pub open: HashMap<String, Open>,
    /// The setting under the pointer in each window's page, as its page told it (the window's label and the Help
    /// entry): F1 in another window opens that entry (GH-F01).
    pub hover: Vec<(String, String)>,
    /// The test build's stand-in for the monitor's free room, in logical pixels (the tests' small screens).
    pub stand_in: Option<(f64, f64)>,
    /// The test build's stand-in for the person's pointer on the screen (physical pixels): on a desktop of its own the
    /// real one is on another desktop.
    pub stand_in_pointer: Option<(i32, i32)>,
    /// The test build's stand-in for how long the person has used no key or mouse (ms).
    pub stand_in_idle: Option<u64>,
    /// Counts the main window's hides and the requests for it: a hide's later step (life.rs) belongs to it only while
    /// it is the last of them.
    pub main_hides: u64,
    /// The main window was asked for from outside the app's windows (the tray, a second start): it comes before other
    /// programs' windows once it shows.
    pub main_to_front: bool,
    /// The test build's hold on a named moment (`moment`): what comes to it waits until the test lets go.
    pub held: Option<&'static str>,
    pub log: Vec<Value>,
}

/// The shell: where things are, the names it runs under, its settings and the windows' state.
pub struct Shell {
    pub places: Places,
    pub identity: Identity,
    /// The web views' data folder (names::webview_folder): every window has the same one and the same browser
    /// options, so all share one browser (S2).
    pub webview: PathBuf,
    pub test_build: bool,
    /// How long a window waits for its page to say ready before it shows anyway.
    pub ready_limit: Duration,
    /// How long the main window's web view stays after the window hides (T4).
    pub hidden_life: Duration,
    state: Mutex<State>,
    /// Told each time a window has gone: a request for a window that is still closing waits for it.
    gone: Condvar,
    /// Told when the test build's hold ends.
    let_go: Condvar,
}

impl Shell {
    pub fn new(
        places: Places,
        identity: Identity,
        webview: PathBuf,
        ready_limit: Duration,
        hidden_life: Duration,
    ) -> Shell {
        Shell {
            test_build: places.test_build,
            places,
            identity,
            webview,
            ready_limit,
            hidden_life,
            state: Mutex::new(State::default()),
            gone: Condvar::new(),
            let_go: Condvar::new(),
        }
    }

    pub fn st(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// One entry in the shell's own record, with its time (the test build's `log` reads it).
    pub fn note(&self, mut what: Value) {
        what["ms"] = json!((win::ms() * 10.0).round() / 10.0);
        let mut s = self.st();
        if s.log.len() >= LOG_KEPT {
            s.log.drain(..LOG_KEPT / 2);
        }
        s.log.push(what);
    }

    /// A moment between two steps that another thread may come into: the test build's e2e tests can hold it there, in
    /// place of a race they would seldom meet. Nothing in the app itself.
    pub fn moment(&self, name: &'static str) {
        if !self.test_build || self.st().held != Some(name) {
            return;
        }
        self.note(json!({"event": "held", "at": name}));
        let _s = self.let_go.wait_while(self.st(), |s| s.held == Some(name)).unwrap_or_else(|e| e.into_inner());
    }

    /// The test build holds this moment from now on (None: lets go).
    pub fn hold(&self, name: Option<&'static str>) {
        self.st().held = name;
        self.let_go.notify_all();
    }
}

pub fn shell(app: &AppHandle) -> tauri::State<'_, Shell> {
    app.state::<Shell>()
}

/// Runs `f` on the thread that made the windows (Windows asks that of SetActiveWindow, SetWindowSubclass and an
/// owner's change) and gives its answer; at once when called there (Tauri runs it straight away on that thread).
pub fn on_main<T: Send + 'static>(app: &AppHandle, f: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    let (tx, rx) = std::sync::mpsc::channel();
    app.run_on_main_thread(move || {
        let _ = tx.send(f());
    })
    .ok()?;
    rx.recv_timeout(Duration::from_secs(10)).ok()
}

pub fn hwnd_of(app: &AppHandle, label: &str) -> Option<isize> {
    app.get_webview_window(label).and_then(|w| w.hwnd().ok()).map(raw)
}

/// A window's label, from Windows' handle: "" for none, "another window" for one that isn't the app's.
pub fn label_of(app: &AppHandle, h: Option<isize>) -> String {
    let Some(h) = h else { return String::new() };
    rules::SPECS
        .iter()
        .find(|s| hwnd_of(app, s.label) == Some(h))
        .map_or_else(|| "another window".to_owned(), |s| s.label.to_owned())
}

/// The handles of the app's windows.
pub fn ours(app: &AppHandle) -> Vec<isize> {
    rules::SPECS.iter().filter_map(|s| hwnd_of(app, s.label)).collect()
}

/// The labels of the windows whose close is under way: left as they are until they have gone.
fn closing_labels(shell: &Shell) -> Vec<String> {
    shell.st().open.iter().filter(|(_, o)| o.phase == Phase::Closing).map(|(l, _)| l.clone()).collect()
}

/// Each window's owner as the stack says, on the window thread: each blocking window owned by the window under it,
/// the lowest one by the window it was asked from (the main window when that one is gone, closing or Help), and Help
/// by nothing while it blocks nothing. The lowest first, so a window is never given an owner that it owns itself.
fn sync_owners(app: &AppHandle) {
    let shell = shell(app);
    let (stack, froms) = {
        let s = shell.st();
        let froms: HashMap<String, String> = s.open.iter().map(|(l, o)| (l.clone(), o.from.clone())).collect();
        (s.stack.clone(), froms)
    };
    let closing = closing_labels(&shell);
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
            shell.note(json!({"event": "owner", "window": label, "owner": label_of(app, want)}));
        }
    }
}

/// Every window takes input or waits as the stack says (Windows' EnableWindow, as its own dialogs do to their owner);
/// the keyboard follows. A window whose close is under way is left as it is. Call on the window thread.
pub fn apply_inputs(app: &AppHandle) {
    let shell = shell(app);
    let stack = shell.st().stack.clone();
    let closing = closing_labels(&shell);
    for s in &rules::SPECS {
        let Some(h) = hwnd_of(app, s.label) else { continue };
        if closing.iter().any(|c| c == s.label) {
            continue;
        }
        let want = stack.takes_input(s.label);
        if win::enabled(hwnd(h)) != want {
            win::enable(hwnd(h), want);
            shell.note(json!({"event": if want { "takes input" } else { "waits" }, "window": s.label}));
        }
    }
    keyboard_follows(app);
}

/// The keyboard follows the inputs, on the window thread. Windows leaves the keyboard with a window it disables, so
/// until a blocking window shows (about 0.1 s, its web view being made) a key typed reached the page of the window
/// that waits (S6, measured). So the active window that waits gives the keyboard up; the active window that takes
/// input again with no keyboard gets it back, and wry passes it on to its web view.
fn keyboard_follows(app: &AppHandle) {
    let Some(a) = win::active().map(raw) else { return };
    let label = label_of(app, Some(a));
    if label == "another window" {
        return;
    }
    let has = win::keyboard().is_some();
    if !win::enabled(hwnd(a)) && has {
        win::give_keyboard(None);
        shell(app).note(json!({"event": "keyboard taken", "window": label}));
    } else if win::enabled(hwnd(a)) && !has && win::shown(hwnd(a)) && !win::minimized(hwnd(a)) {
        win::give_keyboard(Some(hwnd(a)));
        shell(app).note(json!({"event": "keyboard given back", "window": label}));
    }
}

/// Owners, then inputs, as the stack says now, on the window thread (also after any call that changes a window's
/// flags: a show, hide or maximize).
pub fn settle(app: &AppHandle) {
    let handle = app.clone();
    on_main(app, move || {
        sync_owners(&handle);
        apply_inputs(&handle);
    });
}

/// The monitor a window opens on (the window it opens from, or the main one) as its work area in physical pixels and
/// its scale; the test build's stand-in replaces the work area's size.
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
    if let Some((w, h)) = shell(app).st().stand_in {
        area.w = (w * scale).round() as i32;
        area.h = (h * scale).round() as i32;
    }
    (area, scale)
}

/// The bars over the main window's screens are this high (win_bars): its smallest height is that much more, as far as
/// its monitor has room, and a window lower than that grows, as 1.7.17's window grew with its parts. A bar that goes
/// leaves the window's size as it is.
pub fn bars(app: &AppHandle, high: f64) {
    let Some(h) = hwnd_of(app, "main") else { return };
    let (area, scale) = area_of(app, "main");
    let more = rules::room_for_bars(high, (area.w as f64 / scale, area.h as f64 / scale));
    on_main(app, move || titlebar::room_for_bars(hwnd(h), high, more));
}

/// The script every window's page runs first: it says when the page is ready (ready.js).
const READY_SCRIPT: &str = include_str!("ready.js");

/// Makes a window whose record its request made, hidden until its page says ready: its title and its size by
/// fit_to_screen against the work area of its monitor, Windows' minimize and maximize buttons only where 1.7.17 has
/// them, owned by `owner` (no taskbar button then). An owned window is made at its owner's corner (on its monitor, at
/// its scale) and centred over it; a window of its own goes where Windows puts it, fitted to that monitor. Either way
/// its frame stays inside the work area. Before it can show, its owner and its input follow the stack as it is then.
fn make(app: &AppHandle, label: &str, owner: Option<&str>, near: &str) -> Result<(), String> {
    let spec = rules::spec(label).ok_or_else(|| format!("no window {label}"))?;
    let shell = shell(app);
    let (mut area, scale) = area_of(app, near);
    let mut fit = rules::fit(spec.size, spec.smallest, (area.w as f64 / scale, area.h as f64 / scale));
    let args = shell.st().open.get(label).map(|o| o.args.clone()).unwrap_or_default();
    let mut b = WebviewWindowBuilder::new(app, label, WebviewUrl::App("index.html".into()))
        .title(rules::title(label, &args))
        .inner_size(fit.open.0, fit.open.1)
        .visible(false)
        // (a window made hidden takes no focus; it takes it when it shows: tao shows it with SW_SHOW then)
        .focused(false)
        .data_directory(shell.webview.clone())
        // (S2: with WebView2's own keys, F5 and Ctrl+R reload a window's page and its state is gone)
        .browser_accelerator_keys(false)
        .initialization_script(READY_SCRIPT);
    if !spec.kind.title_buttons() {
        b = b.minimizable(false).maximizable(false);
    }
    if fit.smallest.0.is_some() || fit.smallest.1.is_some() {
        b = b.min_inner_size(fit.smallest.0.unwrap_or(0.0), fit.smallest.1.unwrap_or(0.0));
    }
    if let Some(o) = owner {
        let ow = app.get_webview_window(o).ok_or_else(|| format!("no window {o} to own {label}"))?;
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
    if let Some(o) = shell.st().open.get_mut(label) {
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
    let _ = w.with_webview(move |view| {
        titlebar::watch_keys(&view.controller(), hwnd(h));
    });
    let over = owner.and_then(|o| hwnd_of(app, o));
    let handle = app.clone();
    let (is_main, named) = (spec.kind == Kind::Main, spec.label);
    on_main(app, move || {
        win::watch(hwnd(h));
        if is_main {
            titlebar::watch_main(hwnd(h));
        }
        let (frame, whole) = (win::frame(hwnd(h)), win::window_rect(hwnd(h)));
        let over = over.map_or(frame, |o| win::frame(hwnd(o)));
        let (x, y) = rules::opens_at(named, over, (frame.w, frame.h), area, titlebar::bars_high(), scale);
        win::move_to(hwnd(h), x - (frame.x - whole.x), y - (frame.y - whole.y));
        sync_owners(&handle);
        apply_inputs(&handle);
    });
    // (placed: it shows now if its page said ready meanwhile, else when it does)
    let show = {
        let mut s = shell.st();
        match s.open.get_mut(label) {
            Some(o) if o.phase == Phase::Making => {
                o.phase = Phase::Made;
                o.fit = Some(fit);
                let show = o.ready_ms.is_some() && o.shown_ms.is_none();
                if show {
                    o.shown_ms = Some(win::ms());
                }
                show
            }
            _ => false,
        }
    };
    shell.note(json!({"event": "made", "window": label, "owner": owner}));
    if show && let Err(e) = show_now(app, label) {
        shell.note(json!({"event": "not shown", "window": label, "why": e}));
    }
    show_late(app.clone(), label.to_owned(), created_ms, shell.ready_limit);
    Ok(())
}

/// A window whose page never says ready shows anyway after the limit, so no window is left waiting behind a window
/// that never comes (logged).
fn show_late(app: AppHandle, label: String, created_ms: f64, limit: Duration) {
    std::thread::spawn(move || {
        std::thread::sleep(limit);
        let shell = shell(&app);
        let late = {
            let mut s = shell.st();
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
            base::log::say(&format!("The {label} window's page didn't say it was ready: shown anyway"));
            shell.note(json!({"event": "shown without its page ready", "window": label}));
            let _ = show_now(&app, &label);
        }
    });
}

/// Shows a window whose page is ready (each window once; Help and the main window again after they hid): Windows
/// activates it and wry gives its web view the keyboard. A window that waits (made while a blocking window is open)
/// shows right under the top blocking window, which keeps the activation, as 1.7.17's Qt gives it back to its modal
/// window.
pub fn show_now(app: &AppHandle, label: &str) -> Result<(), String> {
    let w = app.get_webview_window(label).ok_or_else(|| format!("no window {label}"))?;
    let h = raw(w.hwnd().map_err(|e| e.to_string())?);
    let top = shell(app).st().stack.top().filter(|t| *t != label).map(str::to_owned);
    let top = top.and_then(|t| hwnd_of(app, &t));
    let to_front = label == "main" && std::mem::take(&mut shell(app).st().main_to_front);
    let handle = app.clone();
    on_main(app, move || {
        if let Some(t) = top {
            win::place_below(hwnd(h), hwnd(t));
        }
        // (tao's show is SW_SHOW, which activates the window: a window that waits is the active one for a moment,
        // in this step only, as under 1.7.17's Qt)
        let shown = w.show().map_err(|e| e.to_string());
        shell(&handle).note(json!({"event": "shown", "window": label_of(&handle, Some(h))}));
        placed(&handle, &label_of(&handle, Some(h)));
        // (tao wrote the window's styles anew: the inputs again)
        apply_inputs(&handle);
        if let Some(t) = top.filter(|&t| win::shown(hwnd(t))) {
            win::activate(hwnd(t));
        }
        if to_front {
            win::to_front(hwnd(top.filter(|&t| win::shown(hwnd(t))).unwrap_or(h)));
        }
        shown
    })
    .unwrap_or_else(|| Err("the window thread didn't answer".into()))
}

/// A window asked for again comes to the front, un-minimized as it was, with the windows that own it (a minimized
/// owner hides the windows it owns). No input is sent (never Tauri's set_focus): Windows lets the program activate its
/// own window while the program is the one in use. A window that waits comes up right under the top blocking window,
/// which takes the activation, as Windows does when a window that waits is clicked.
pub fn front(app: &AppHandle, label: &str) {
    let Some(h) = hwnd_of(app, label) else { return };
    let top = shell(app).st().stack.top().filter(|t| *t != label).map(str::to_owned);
    let to = top.and_then(|t| hwnd_of(app, &t)).unwrap_or(h);
    let to_front = label == "main" && std::mem::take(&mut shell(app).st().main_to_front);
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
            if to_front {
                win::to_front(hwnd(to));
            }
        }
    });
}

/// Waits (up to GONE_LIMIT) until a window whose close is under way has gone, so its label can be used again.
fn wait_gone(shell: &Shell, label: &str) {
    let s = shell.st();
    let _ =
        shell.gone.wait_timeout_while(s, GONE_LIMIT, |s| s.open.get(label).is_some_and(|o| o.phase == Phase::Closing));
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

/// A window opened, or brought to the front, from the window `from` (win_open; the main window by the tray's Open).
/// The check whether it is open or being made, its record and the stack's change are one step under the lock, so a
/// second request while it is made (a double-click, two pages asking) brings nothing new. Help goes by open_help.
pub fn open(app: &AppHandle, label: &str, from: &str, args: Value) -> Result<Opened, String> {
    if label == "help" {
        let entry = args.get("entry").and_then(Value::as_str).map(str::to_owned);
        return open_help(app, entry, from);
    }
    let spec = rules::spec(label).ok_or_else(|| format!("no window {label}"))?;
    let shell = shell(app);
    shell.note(json!({"event": "request", "window": label, "from": from}));
    let mut args = Some(args);
    let mut waited = false;
    let owner = loop {
        let step = {
            let mut s = shell.st();
            if label == "main" {
                // (a hide's later step no longer takes its web view: life.rs)
                s.main_hides += 1;
            }
            match s.open.get(label).map(|o| (o.phase, o.shown_ms.is_some())) {
                Some((Phase::Made, true)) => Step::Front,
                Some((Phase::Making | Phase::Made, _)) => Step::Nothing,
                Some((Phase::Closing, _)) => Step::Gone,
                None => {
                    // (a blocking window goes over the top one: Stack::open gives its owner)
                    let owner = match spec.kind {
                        Kind::Modal => Some(s.stack.open(label, from)),
                        Kind::Owned => Some(from.to_owned()),
                        Kind::Main | Kind::Own | Kind::Help => None,
                    };
                    s.open.insert(label.to_owned(), Open::asked(from, args.take().unwrap_or_default()));
                    Step::Make(owner)
                }
            }
        };
        match step {
            Step::Front => {
                // (the main window hidden to the tray shows again: its page is still there)
                if label == "main" && !hwnd_of(app, "main").is_some_and(|h| win::shown(hwnd(h))) {
                    show_now(app, "main")?;
                }
                front(app, label);
                return Ok(Opened::InFront);
            }
            Step::Nothing => return Ok(Opened::BeingMade),
            Step::Gone if !waited => {
                waited = true;
                shell.note(json!({"event": "waits for its close", "window": label}));
                wait_gone(&shell, label);
            }
            Step::Gone => return Err(format!("the window {label} is still closing")),
            Step::Make(owner) => break owner,
        }
    };
    let near = owner.clone().unwrap_or_else(|| from.to_owned());
    // (the other windows wait before it is made, as Windows' dialogs disable their owner first: no click gets in
    // while its page loads)
    if spec.kind == Kind::Modal {
        settle(app);
    }
    if let Err(e) = make(app, label, owner.as_deref(), &near) {
        // (only its own change is undone: its record and its place in the stack)
        {
            let mut s = shell.st();
            s.open.remove(label);
            s.stack.close(label);
        }
        settle(app);
        shell.gone.notify_all();
        shell.note(json!({"event": "not made", "window": label, "why": e}));
        return Err(e);
    }
    Ok(Opened::Made)
}

/// The window of the app that Windows finds under the pointer. On a desktop of its own the person's pointer is on
/// another desktop, so only the test build's stand-in counts there (none: no window).
pub fn pointer_window(app: &AppHandle) -> Option<String> {
    let at = if win::on_own_desktop() { shell(app).st().stand_in_pointer } else { win::pointer() }?;
    let label = label_of(app, win::window_at(at).map(raw));
    (!label.is_empty() && label != "another window").then_some(label)
}

/// The setting under the pointer when the pointer is over another window of the app that takes input: the entry that
/// window's page told last (help_hover), counted only while Windows finds that window under the pointer (1.7.17 asks
/// Qt for the widget under the pointer anywhere in the app, window.py help_here, but not in a window that waits).
fn pointer_entry(app: &AppHandle, from: &str) -> Option<String> {
    let under = pointer_window(app).filter(|u| u != from)?;
    let shell = shell(app);
    let (hover, stack) = {
        let s = shell.st();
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
    Make,
    /// Help is being made: it shows when its page is ready, at the newest entry.
    Wait,
    /// Help is made: the entry, and Help in front (shown again after a close).
    Front,
}

/// One Help for the whole app, also for two requests at once (help_open). While a window blocks the others, Help goes
/// over the top one, owned by it, and blocks too; else it is a window of its own; F1 in Help keeps it where it is
/// (rules::Stack::help). The setting under the pointer in another window that takes input comes before the page's own
/// entry (GH-F01).
pub fn open_help(app: &AppHandle, entry: Option<String>, from: &str) -> Result<Opened, String> {
    let shell = shell(app);
    shell.note(json!({"event": "request", "window": "help", "from": from}));
    let entry = pointer_entry(app, from).or(entry);
    let mut waited = false;
    let (step, mv) = loop {
        let step = {
            let mut s = shell.st();
            match s.open.get("help").map(|o| (o.phase, o.shown_ms.is_some())) {
                Some((Phase::Closing, _)) => None,
                found => {
                    let mv = s.stack.help();
                    let step = match found {
                        None => {
                            s.open.insert("help".into(), Open::asked(from, json!({"entry": entry})));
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
                wait_gone(&shell, "help");
            }
            None => return Err("Help is still closing".into()),
        }
    };
    shell.note(json!({"event": "help", "entry": entry, "from": from, "move": format!("{mv:?}")}));
    // (the window under Help waits before Help is made or comes over it; Help's owner follows the stack)
    settle(app);
    match step {
        HelpStep::Make => {
            let near = match &mv {
                HelpMove::Over(t) => t.clone(),
                _ => from.to_owned(),
            };
            // (made with no owner, so tao gives it WS_EX_APPWINDOW: its taskbar button stays with any owner it gets)
            if let Err(e) = make(app, "help", None, &near) {
                {
                    let mut s = shell.st();
                    s.open.remove("help");
                    s.stack.close("help");
                }
                settle(app);
                shell.gone.notify_all();
                return Err(e);
            }
            Ok(Opened::Made)
        }
        HelpStep::Wait => {
            // (its page may have asked for its args already: the newest entry goes to it too)
            let _ = app.emit_to("help", events::HELP_ENTRY, &entry);
            Ok(Opened::BeingMade)
        }
        HelpStep::Front => {
            let _ = app.emit_to("help", events::HELP_ENTRY, &entry);
            if !hwnd_of(app, "help").is_some_and(|h| win::shown(hwnd(h))) {
                show_now(app, "help")?;
            }
            front(app, "help");
            Ok(Opened::InFront)
        }
    }
}

/// The setting under the pointer in a window's page changed (help_hover): its Help entry, or none.
pub fn hover(app: &AppHandle, label: &str, entry: Option<String>) {
    let shell = shell(app);
    let mut s = shell.st();
    s.hover.retain(|(l, _)| l != label);
    if let Some(e) = entry {
        s.hover.push((label.to_owned(), e));
    }
}

/// A window's page is ready (win_ready): the window shows once it is placed.
pub fn ready(app: &AppHandle, label: &str) -> Result<(), String> {
    let shell = shell(app);
    let at = win::ms();
    let show = {
        let mut s = shell.st();
        let Some(o) = s.open.get_mut(label) else { return Ok(()) };
        o.ready_ms.get_or_insert(at);
        let show = o.phase == Phase::Made && o.shown_ms.is_none();
        if show {
            o.shown_ms = Some(at);
        }
        show
    };
    shell.note(json!({"event": "ready", "window": label}));
    if show {
        show_now(app, label)?;
    }
    Ok(())
}

/// What a window was opened with (win_args).
pub fn args_of(app: &AppHandle, label: &str) -> Value {
    shell(app).st().open.get(label).map_or_else(|| json!({}), |o| o.args.clone())
}

/// After a close, the window that takes input gets the activation (and so wry gives its web view the keyboard): the
/// new top blocking window, else the first of `then` that is shown, takes input and isn't minimized.
fn give_back(app: &AppHandle, stack: &Stack, then: &[Option<isize>]) {
    let mut candidates =
        std::iter::once(stack.top().and_then(|t| hwnd_of(app, t))).chain(then.iter().copied()).flatten();
    let usable = |&t: &isize| win::enabled(hwnd(t)) && win::shown(hwnd(t)) && !win::minimized(hwnd(t));
    if let Some(to) = candidates.find(usable) {
        win::activate(hwnd(to));
        shell(app).note(json!({"event": "activated", "window": label_of(app, Some(to))}));
    }
}

/// A window is closing (CloseRequested, on the window thread): the windows it blocked take input again before it
/// goes, and the window under it gets the activation, as Windows' own dialogs give it to their owner (Raymond Chen,
/// "The correct order for disabling and enabling windows", 2004). Windows destroys the windows it owns with it: they
/// get another owner first. Help hides rather than closes (one Help for the whole app, kept with its page); the main
/// window hides to the tray (life.rs).
pub fn closing(window: &Window, api: &tauri::CloseRequestApi) {
    let app = window.app_handle();
    let shell = shell(app);
    let label = window.label().to_owned();
    let Ok(h) = window.hwnd().map(raw) else { return };
    shell.note(json!({"event": "closing", "window": label}));
    if label == "main" {
        api.prevent_close();
        life::hide_main(app);
        return;
    }
    if label == "help" {
        api.prevent_close();
        let stack = {
            let mut s = shell.st();
            s.stack.close("help");
            s.stack.clone()
        };
        apply_inputs(app);
        // (as a window of its own, the window under it in Windows' order takes the activation, as Windows gives it
        // when the window in use hides; S6 measured that Windows gave it to no window after Help hid)
        let below = win::next_below(hwnd(h), &ours(app));
        let _ = window.hide();
        sync_owners(app);
        apply_inputs(app);
        give_back(app, &stack, &[below]);
        return;
    }
    let (mv, stack) = {
        let mut s = shell.st();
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
        shell.note(json!({"event": "help follows", "under": label}));
    }
    let up = win::owner(hwnd(h));
    sync_owners(app);
    // (any other window it owns gets its owner)
    for s in &rules::SPECS {
        if let Some(o) = hwnd_of(app, s.label).filter(|&o| win::owner(hwnd(o)).map(raw) == Some(h)) {
            win::set_owner(hwnd(o), up);
        }
    }
    apply_inputs(app);
    // (Help that was over it keeps the activation, unless it stays minimized; else its owner takes it)
    give_back(app, &stack, &[help_moved, up.map(raw)]);
}

/// A window has gone (Destroyed): forgotten; one that Windows destroyed without a close request (with its owner)
/// leaves the stack. A request that waits for it goes on.
pub fn gone(window: &Window) {
    let app = window.app_handle();
    let shell = shell(app);
    let label = window.label().to_owned();
    {
        let mut s = shell.st();
        s.open.remove(&label);
        s.hover.retain(|(l, _)| *l != label);
        s.stack.close(&label);
    }
    shell.note(json!({"event": "gone", "window": label}));
    sync_owners(app);
    apply_inputs(app);
    shell.gone.notify_all();
    if label == "adjust" {
        let _ = app.emit_to("main", events::ADJUST_PLACE, None::<OverPage>);
    }
}

/// The window `label` shows, or has another place or size: Make an EQ's page is told where Adjust the target's window
/// now lies over it, so that the graph while you edit shows when that window covers the graph (EQ-FLOAT-06, 07). On the
/// window thread.
pub fn placed(app: &AppHandle, label: &str) {
    if label != "adjust" && label != "main" {
        return;
    }
    let (Some(main), Some(over)) = (app.get_webview_window("main"), hwnd_of(app, "adjust")) else { return };
    let (Ok(scale), Ok(page)) = (main.scale_factor(), main.hwnd()) else { return };
    if !win::shown(hwnd(over)) || win::minimized(page) {
        return;
    }
    let (at, frame) = (win::on_screen(page, (0, 0)), win::frame(hwnd(over)));
    let px = |v: i32| f64::from(v) / scale;
    let place = OverPage { x: px(frame.x - at.0), y: px(frame.y - at.1), w: px(frame.w), h: px(frame.h) };
    let _ = app.emit_to("main", events::ADJUST_PLACE, Some(place));
}

/// A message for another window (win_tell): Rust sends it the `told` event; dropped when that window isn't open.
pub fn tell(app: &AppHandle, from: &str, to: &str, message: studio::windows::Message) -> Result<(), String> {
    let (Some(from), Some(to_label)) =
        (studio::windows::WindowLabel::of(from), studio::windows::WindowLabel::of(to).map(|w| w.as_str()))
    else {
        return Err(format!("no window {to}"));
    };
    if app.get_webview_window(to_label).is_none() {
        shell(app).note(json!({"event": "told nobody", "to": to_label}));
        return Ok(());
    }
    app.emit_to(to_label, events::TOLD, studio::windows::Told { from, message }).map_err(|e| e.to_string())
}
