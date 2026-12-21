//! s7-tray: spike S7's test build. The tray (src\tray.rs, as winsys will have it) runs from the start on a thread
//! of its own; Tauri runs with no window until "Open AutoEQ Studio" (or a click on the icon) makes the main window,
//! whose web view is destroyed a while after the window closes to the tray (30 s in the app, T4) and made again
//! when it opens. The app's answers to the tray (an EQ chosen, off to compare, the hotkey) are 1.7.17's
//! (app.py), with a stand-in device instead of the switcher.
//!
//!     s7-tray            the test build, started by tests\ on a Windows desktop of its own (S7_WORK set)
//!     s7-tray --bare     the same tray with no Tauri at all (what Tauri's runtime costs with no window)
//!     s7-tray --look     the owner's look at the menu and the balloons (look.ps1; asked of the owner first):
//!                        on the owner's own desktop, a test AppUserModelID, demo J's device, no hotkey, no window
//!
//! Settings (test modes) by environment variables: S7_WORK (the run's folder; the web view's data goes in
//! S7_WORK\webview), S7_AUMID (a test AppUserModelID), S7_HOTKEY (test keys only, F13 to F24), S7_HIDE_MS (how long
//! after the window closes its web view is destroyed: 30000 in the app), S7_MODE (light, dark or contrast: the
//! menu's colours; else Windows'), S7_DPI=late (no DPI awareness set before the tray: the trap DECISION.md shows).
//! Commands come on stdin, one a line (state, balloon, mode, picture, open, memory, trim, quit); every event goes to
//! stdout as one JSON line.
// (no console window either: a console program would open one)
#![windows_subsystem = "windows"]

use std::io::{BufRead, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use s7_tray::menu::{Action, Playing, Profile, TrayState};
use s7_tray::theme::Mode;
use s7_tray::tray::{self, Event, Tray};
use s7_tray::words::{self, Level};
use s7_tray::{guard, hotkey, mem};
use serde_json::{Value, json};
use tauri::{AppHandle, Manager, RunEvent, WebviewUrl, WebviewWindowBuilder, WindowEvent};
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetAwarenessFromDpiAwarenessContext, GetDpiForWindow,
    GetWindowDpiAwarenessContext, SetProcessDpiAwarenessContext,
};
use windows::Win32::UI::Shell::{GetCurrentProcessExplicitAppUserModelID, SetCurrentProcessExplicitAppUserModelID};
use windows::core::HSTRING;

/// The browser's options: Tauri's own (wry keeps them when a program gives its own) and no graphics card (S2: with
/// it, the graphics driver kept shaders of the test build in %LOCALAPPDATA%\AMD\DxCache).
const BROWSER_ARGS: &str = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --disable-gpu";
/// The hotkey ids on the tray's window: next EQ and EQ off and on (1.7.17's two).
const NEXT_EQ: i32 = 1;
const ON_OFF: i32 = 2;

/// One JSON line an event on stdout, with the time since the program started.
#[derive(Clone)]
struct Out {
    started: Instant,
    lock: Arc<Mutex<()>>,
    quiet: bool,
}

impl Out {
    fn say(&self, event: &str, mut more: Value) {
        if self.quiet {
            return;
        }
        let _guard = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        more["event"] = json!(event);
        more["ms"] = json!((self.started.elapsed().as_secs_f64() * 10_000.0).round() / 10.0);
        let mut out = std::io::stdout().lock();
        let _ = writeln!(out, "{more}");
        let _ = out.flush();
    }
}

fn level_of(v: &Value) -> Option<Level> {
    match v.as_str()? {
        "same" => Some(Level::Same),
        "skipped" => Some(Level::Skipped),
        _ => Some(Level::None),
    }
}

/// A state from a "state" command: {"key": the device's key (else its name), "device": name or null, "profiles":
/// [names, each its own id], "active": the profile's id or its place, or null, "comparing": null, "none", "same" or
/// "skipped", "hotkey": "...", "notify": bool}.
fn state_of(v: &Value) -> TrayState {
    let playing = v["device"].as_str().map(|name| {
        let profiles: Vec<Profile> = v["profiles"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(|p| Profile { id: p.to_owned(), name: p.to_owned() })
            .collect();
        let active = match &v["active"] {
            Value::String(id) => Some(id.clone()),
            other => other.as_u64().and_then(|i| profiles.get(i as usize)).map(|p| p.id.clone()),
        };
        Playing {
            key: v["key"].as_str().unwrap_or(name).to_owned(),
            name: name.to_owned(),
            profiles,
            active,
            comparing: if v["comparing"].is_null() { None } else { level_of(&v["comparing"]) },
            off_level: Level::None,
        }
    });
    TrayState {
        playing,
        onoff_hotkey: v["hotkey"].as_str().unwrap_or("Ctrl+Alt+Space").to_owned(),
        notify: v["notify"].as_bool().unwrap_or(true),
    }
}

/// Demo J's tray menu: its device and its two EQs (cards-2026-12-10\demos\j-windows.html).
fn demo_state() -> TrayState {
    state_of(&json!({
        "device": "Headphones (FiiO KA17)",
        "profiles": ["Truthear GATe (Diffuse field)", "Truthear GATe (HMS II.3)"],
        "active": 0,
        "hotkey": "Ctrl+Alt+Space",
        "notify": true
    }))
}

/// What the app must do after an event of the tray.
enum Do {
    Nothing,
    Open,
    Exit,
}

/// The app's side of the tray: 1.7.17's answers (app.py set_active_profile, on_hotkey, on_onoff), with the
/// switcher's records stood in by the devices the tray has shown.
struct App {
    state: TrayState,
    /// The devices that played before the one playing now, by key: a menu opened for one of them still names it.
    others: Vec<Playing>,
    tray: Option<Tray>,
    out: Out,
    /// The run's folder (pictures go in its "pictures" folder).
    work: PathBuf,
}

impl App {
    fn tray(&self) -> &Tray {
        self.tray.as_ref().expect("the tray runs")
    }

    fn show_state(&self) {
        self.tray().set_state(self.state.clone());
    }

    fn device(&self) -> Option<&Playing> {
        self.state.playing.as_ref()
    }

    /// A device's record by its key, playing or not.
    fn record_mut(&mut self, key: &str) -> Option<&mut Playing> {
        if self.state.playing.as_ref().is_some_and(|p| p.key == key) {
            return self.state.playing.as_mut();
        }
        self.others.iter_mut().find(|p| p.key == key)
    }

    /// A new state: the device that played until now stays known by its key.
    fn set_state(&mut self, state: TrayState) {
        if let Some(old) = self.state.playing.take()
            && state.playing.as_ref().is_none_or(|p| p.key != old.key)
        {
            self.others.retain(|o| o.key != old.key);
            self.others.push(old);
        }
        if let Some(p) = &state.playing {
            self.others.retain(|o| o.key != p.key);
        }
        self.state = state;
        self.show_state();
    }

    fn tell(&self, text: &str) {
        if let Some(p) = self.device() {
            self.tray().balloon(&p.name.clone(), text);
        }
    }

    fn eq_changed(&self) {
        if self.state.notify
            && let Some(line) = self.state.eq_line()
        {
            self.tell(&line);
        }
    }

    /// A choice from the menu (app.py set_active_profile and switcher\core.py set_active): the profile, or Off, on
    /// the device the menu showed, playing or not; ignored when that device or profile is gone, but an EQ off to
    /// compare ends; the balloon says that device.
    fn choose(&mut self, device: &str, profile: Option<&str>) {
        let notify = self.state.notify;
        let Some(d) = self.record_mut(device) else { return };
        let ended = d.comparing.take().is_some();
        let still_there = profile.is_none_or(|id| d.profiles.iter().any(|p| p.id == id));
        let changed = if still_there && d.active.as_deref() != profile {
            d.active = profile.map(str::to_owned);
            true
        } else {
            ended
        };
        let told = (changed && notify).then(|| (d.name.clone(), d.eq_line()));
        if changed {
            self.show_state();
        }
        if let Some((title, text)) = told {
            self.tray().balloon(&title, &text);
        }
        self.out.say("chose", json!({"device": device, "profile": profile, "changed": changed}));
    }

    fn next_eq(&mut self) {
        let Some(p) = self.state.playing.as_mut() else { return };
        if p.profiles.is_empty() {
            self.tell(words::NO_PROFILES);
            return;
        }
        // (the next profile, after the last one Off, then the first again: switcher\core.py cycle)
        let at = p.active.as_ref().and_then(|id| p.profiles.iter().position(|x| &x.id == id));
        p.active = match at {
            None => Some(p.profiles[0].id.clone()),
            Some(i) => p.profiles.get(i + 1).map(|x| x.id.clone()),
        };
        p.comparing = None;
        self.show_state();
        self.eq_changed();
    }

    fn on_off(&mut self) {
        let hotkey = self.state.onoff_hotkey.clone();
        let notify = self.state.notify;
        let Some(p) = self.state.playing.as_mut() else { return };
        if p.profiles.is_empty() {
            self.tell(words::NO_PROFILES);
            return;
        }
        let said = if p.comparing.is_some() {
            p.comparing = None;
            words::eq_on(p.active_name())
        } else if p.active_name().is_none() {
            // (no EQ on: its first profile goes on instead, as 1.7.17's compare_toggle does without a last one)
            p.active = p.profiles.first().map(|x| x.id.clone());
            words::eq_on(p.active_name())
        } else {
            // (the stand-in device plays its EQ 2.1 dB louder than none, level-matched: no switcher to ask)
            p.comparing = Some(Level::Same);
            words::eq_off_to_compare(&hotkey, true, -2.1, false, true)
        };
        self.show_state();
        if notify {
            self.tell(&said);
        }
    }

    fn on_event(&mut self, e: Event) -> Do {
        let report = match &e {
            Event::Added { ok, version_ok, ms, tray_dpi, per_monitor_v2, icon_px } => json!({"what": "added", "ok": ok,
                "version_ok": version_ok, "tray_ms": ms, "tray_dpi": tray_dpi, "per_monitor_v2": per_monitor_v2,
                "icon_px": icon_px}),
            Event::Drawn { ms_after_click, font, fonts_ms, fallback_why, inset } => json!({"what": "drawn",
                "ms_after_click": ms_after_click, "font": font, "fonts_ms": fonts_ms, "fallback_why": fallback_why,
                "inset": inset}),
            Event::MenuOpening { items, scale, mode, x, y } => {
                json!({"what": "menu-opening", "items": items, "scale": scale, "mode": mode, "x": x, "y": y})
            }
            Event::Frame { report, gap_top, edge_left, pad } => json!({"what": "frame",
                "subclassed": report.subclassed, "dwm_corners": report.dwm_corners, "dwm_border": report.dwm_border,
                "frames_painted": report.frames_painted, "gap_top": gap_top, "edge_left": edge_left, "pad": pad}),
            Event::HotkeyRegistered { id, ok, error } => {
                json!({"what": "hotkey-registered", "id": id, "ok": ok, "error": error})
            }
            other => json!({"what": format!("{other:?}")}),
        };
        self.out.say("tray", report);
        match e {
            Event::Open | Event::Chosen(Action::Open) => Do::Open,
            // (the window opens on Devices with that device chosen: W1's; the spike opens the window)
            Event::Chosen(Action::AddProfile { .. }) => Do::Open,
            Event::Chosen(Action::Choose { device, profile }) => {
                self.choose(&device, profile.as_deref());
                Do::Nothing
            }
            Event::Chosen(Action::Compare) | Event::Hotkey(ON_OFF) => {
                self.on_off();
                Do::Nothing
            }
            Event::Hotkey(NEXT_EQ) => {
                self.next_eq();
                Do::Nothing
            }
            Event::Chosen(Action::Exit) => Do::Exit,
            _ => Do::Nothing,
        }
    }

    /// A command from stdin (test modes); Do::Exit for "quit".
    fn on_command(&mut self, line: &str) -> Do {
        let (word, rest) = line.split_once(' ').unwrap_or((line, ""));
        match word {
            "state" => {
                if let Ok(v) = serde_json::from_str::<Value>(rest) {
                    self.set_state(state_of(&v));
                }
            }
            "balloon" => {
                let (title, text) = rest.split_once('\t').unwrap_or((rest, ""));
                self.tray().balloon(title, text);
            }
            "mode" => {
                self.tray().set_mode(Mode::from_name(rest));
                self.out.say("mode-set", json!({"mode": rest}));
            }
            "memory" => self.out.say("memory", mem::own().map(|m| m.json()).unwrap_or(Value::Null)),
            "trim" => {
                let done = mem::trim();
                self.out.say("trimmed", json!({"done": done, "after": mem::own().map(|m| m.json())}));
            }
            "picture" => {
                let pictures = self.work.join("pictures");
                let _ = std::fs::create_dir_all(&pictures);
                let got = self.tray().menu_picture();
                let report = match got {
                    Some((w, h, rgba, r)) => {
                        let path = pictures.join(format!("menu-{rest}.png"));
                        let ok = std::fs::write(&path, s7_tray::png::encode(w, h, &rgba)).is_ok();
                        json!({"name": rest, "ok": ok, "path": path, "w": w, "h": h,
                               "window": [r.left, r.top, r.right, r.bottom]})
                    }
                    None => json!({"name": rest, "ok": false}),
                };
                self.out.say("picture", report);
            }
            "open" => return Do::Open,
            "quit" => return Do::Exit,
            _ => self.out.say("unknown-command", json!({"line": line})),
        }
        Do::Nothing
    }
}

enum Input {
    Tray(Event),
    Line(String),
    StdinEnded,
}

fn read_stdin(to: Sender<Input>) {
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines() {
            match line {
                Ok(l) => {
                    if to.send(Input::Line(l.trim().to_owned())).is_err() {
                        return;
                    }
                }
                Err(_) => break,
            }
        }
        let _ = to.send(Input::StdinEnded);
    });
}

fn forward_tray(events: Receiver<Event>, to: Sender<Input>) {
    std::thread::spawn(move || {
        for e in events {
            if to.send(Input::Tray(e)).is_err() {
                return;
            }
        }
    });
}

/// The app's AppUserModelID (a test one), set before any window, as start.py does; read back.
fn set_app_id(id: &str) -> Value {
    let set = unsafe { SetCurrentProcessExplicitAppUserModelID(&HSTRING::from(id)) };
    let read = unsafe { GetCurrentProcessExplicitAppUserModelID() }
        .ok()
        .map(|p| {
            let text = unsafe { p.to_string() }.unwrap_or_default();
            unsafe { windows::Win32::System::Com::CoTaskMemFree(Some(p.0 as *const _)) };
            text
        })
        .unwrap_or_default();
    json!({"set": set.is_ok(), "read_back": read})
}

struct Window {
    work: PathBuf,
    hide_ms: u64,
    /// Each show and each hide counts one up: a destroy waits only for its own hide.
    turn: AtomicU64,
    opened_at: Mutex<Option<Instant>>,
    out: Out,
}

/// The main window: shown if it exists, else made (hidden until its page says ready).
fn open_window(app: &AppHandle) {
    let w = app.state::<Window>();
    w.turn.fetch_add(1, Ordering::SeqCst);
    if let Some(main) = app.get_webview_window("main") {
        let _ = main.unminimize();
        let _ = main.show();
        w.out.say("window-shown", json!({"made": false}));
        return;
    }
    *w.opened_at.lock().unwrap_or_else(|e| e.into_inner()) = Some(Instant::now());
    let built = WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
        .title("AutoEQ Studio S7 test")
        .inner_size(900.0, 640.0)
        .visible(false)
        .data_directory(w.work.join("webview"))
        .additional_browser_args(BROWSER_ARGS)
        .build();
    w.out.say("window-made", json!({"ok": built.is_ok(), "error": built.err().map(|e| e.to_string())}));
}

/// The page says it is ready: its window shows (on the test desktop).
#[tauri::command]
fn win_ready(window: tauri::WebviewWindow, w: tauri::State<'_, Window>) {
    let since =
        w.opened_at.lock().unwrap_or_else(|e| e.into_inner()).take().map(|t| t.elapsed().as_secs_f64() * 1000.0);
    let _ = window.show();
    // (how the window draws: per monitor v2 is awareness 2, and its DPI)
    let (awareness, dpi) = window
        .hwnd()
        .map(|h| {
            let hwnd = windows::Win32::Foundation::HWND(h.0);
            unsafe {
                (GetAwarenessFromDpiAwarenessContext(GetWindowDpiAwarenessContext(hwnd)).0, GetDpiForWindow(hwnd))
            }
        })
        .unwrap_or((-1, 0));
    w.out.say(
        "page-ready",
        json!({"ms_after_open": since.map(|m| (m * 10.0).round() / 10.0), "awareness": awareness, "dpi": dpi}),
    );
}

fn run_bare(mut app: App, inputs: Receiver<Input>) {
    for input in inputs {
        let what = match input {
            Input::Tray(e) => app.on_event(e),
            Input::Line(l) => app.on_command(&l),
            Input::StdinEnded => Do::Exit,
        };
        match what {
            Do::Open => app.out.say("open-asked", json!({})),
            Do::Exit => break,
            Do::Nothing => {}
        }
    }
    if let Some(t) = app.tray.take() {
        t.stop();
    }
    app.out.say("exit", json!({}));
}

fn run_tauri(app: App, inputs: Receiver<Input>, work: PathBuf, hide_ms: u64, out: Out) {
    let app = Arc::new(Mutex::new(app));
    let for_exit = app.clone();
    let tauri_app = tauri::Builder::default()
        .manage(Window { work, hide_ms, turn: AtomicU64::new(0), opened_at: Mutex::new(None), out: out.clone() })
        .invoke_handler(tauri::generate_handler![win_ready])
        .on_window_event(|window, event| match event {
            WindowEvent::CloseRequested { api, .. } => {
                // (closing hides the window to the tray; its web view goes a while later, T4)
                api.prevent_close();
                let _ = window.hide();
                let handle = window.app_handle().clone();
                let w = handle.state::<Window>();
                let turn = w.turn.fetch_add(1, Ordering::SeqCst) + 1;
                let delay = Duration::from_millis(w.hide_ms);
                w.out.say("window-hidden", json!({"destroy_in_ms": w.hide_ms}));
                let label = window.label().to_owned();
                std::thread::spawn(move || {
                    std::thread::sleep(delay);
                    let w = handle.state::<Window>();
                    if w.turn.load(Ordering::SeqCst) == turn
                        && let Some(win) = handle.get_webview_window(&label)
                    {
                        let done = win.destroy();
                        w.out.say("destroy-asked", json!({"ok": done.is_ok()}));
                    }
                });
            }
            WindowEvent::Destroyed => {
                window.app_handle().state::<Window>().out.say("web-view-destroyed", json!({"label": window.label()}));
            }
            _ => {}
        })
        .setup(move |tauri_app| {
            let handle = tauri_app.handle().clone();
            std::thread::spawn(move || {
                for input in inputs {
                    let what = {
                        let mut a = app.lock().unwrap_or_else(|e| e.into_inner());
                        match input {
                            Input::Tray(e) => a.on_event(e),
                            Input::Line(l) => a.on_command(&l),
                            Input::StdinEnded => Do::Exit,
                        }
                    };
                    match what {
                        Do::Open => open_window(&handle),
                        Do::Exit => {
                            handle.exit(0);
                            return;
                        }
                        Do::Nothing => {}
                    }
                }
            });
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("the test build's Tauri");
    out.say("tauri-ready", json!({}));
    tauri_app.run(move |_, event| match event {
        // (the app keeps running with no window: only its own Exit ends it, T4)
        RunEvent::ExitRequested { code: None, api, .. } => api.prevent_exit(),
        RunEvent::Exit => {
            if let Some(t) = for_exit.lock().unwrap_or_else(|e| e.into_inner()).tray.take() {
                t.stop();
            }
            out.say("exit", json!({}));
        }
        _ => {}
    });
}

fn main() {
    let started = Instant::now();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let look = args.iter().any(|a| a == "--look");
    let bare = look || args.iter().any(|a| a == "--bare");
    let var = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
    let work = var("S7_WORK");
    if !look && (work.is_none() || !guard::on_a_desktop_of_its_own()) {
        // (run by hand, or on the person's desktop: nothing to do, and nothing shown)
        std::process::exit(3);
    }
    let out = Out { started, lock: Arc::new(Mutex::new(())), quiet: look };
    // (per monitor, before any window of the program's, as tao would set it when Tauri starts; S7_DPI=late leaves it,
    // and the tray thread's own, to Tauri: the tray's window is then made first)
    let late = var("S7_DPI").as_deref() == Some("late");
    let dpi_set = !late && unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) }.is_ok();
    let id = if look { "AutoEQStudio.S7Test.Look".to_owned() } else { var("S7_AUMID").unwrap_or_default() };
    let Ok(id) = guard::test_id(&id) else { std::process::exit(4) };
    let app_id = set_app_id(id);
    let mode = if look {
        args.iter().position(|a| a == "--mode").and_then(|i| args.get(i + 1)).and_then(|m| Mode::from_name(m))
    } else {
        var("S7_MODE").and_then(|m| Mode::from_name(&m))
    };
    let mut hotkeys = Vec::new();
    let mut hotkey_refused = None;
    if !look && let Some(text) = var("S7_HOTKEY") {
        match hotkey::test_key(&text) {
            Ok((mods, vk)) => hotkeys.push((NEXT_EQ, mods, vk)),
            Err(why) => hotkey_refused = Some(why),
        }
    }
    let state = demo_state();
    out.say(
        "start",
        json!({"bare": bare, "look": look, "app_id": app_id, "process_dpi_set": dpi_set, "desktop": guard::desktops().0,
               "hotkey_refused": hotkey_refused, "mode": mode.map(|m| m.name())}),
    );
    let (events_tx, events_rx) = channel();
    // (icon id 0, as 1.7.17's Qt icon has it (measured, tests\qt.rs): Windows hands the taskbar the program's path as
    // the icon is added, and keeps the owner's "show in the taskbar" choice by program and icon: from memory)
    // (the look's tooltip says "(test)", so the owner tells it from the running 1.7.17's icon, which looks the same)
    let app_name = if look { "AutoEQ Studio (test)" } else { "AutoEQ Studio" };
    let cfg = tray::Config { app_name: app_name.into(), uid: 0, hotkeys, mode, started, per_monitor_thread: !late };
    let tray = match Tray::start(cfg, state.clone(), events_tx) {
        Ok(t) => t,
        Err(why) => {
            out.say("tray-failed", json!({"why": why}));
            std::process::exit(5);
        }
    };
    let app = App {
        state,
        others: Vec::new(),
        tray: Some(tray),
        out: out.clone(),
        work: PathBuf::from(work.clone().unwrap_or_default()),
    };
    let (inputs_tx, inputs_rx) = channel();
    forward_tray(events_rx, inputs_tx.clone());
    if !look {
        read_stdin(inputs_tx);
    }
    if bare {
        run_bare(app, inputs_rx);
    } else {
        let hide_ms = var("S7_HIDE_MS").and_then(|v| v.parse().ok()).unwrap_or(30_000);
        run_tauri(app, inputs_rx, PathBuf::from(work.unwrap_or_default()), hide_ms, out);
    }
}
