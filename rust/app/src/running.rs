//! The app at work (ui\app.py's App, without its windows): the one Studio with the parts of this PC joined to it
//! (parts.rs), the poll every 1.5 s, what the tray and the hotkeys do, the first close's notification, the restart
//! and the quit. Everything here runs off the thread of the windows: the switcher writes files, and Windows' devices
//! are asked with COM.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Weak};
use std::time::Duration;

use base::clock::SystemClock;
use base::log;
use base::places::{Env, Places};
use base::pyjson::Value;
use studio::eq::{Studio, World};
use studio::listen::{self, DeviceEq, DeviceEqs, PlayingEq, Sound};
use studio::shell::{self, Life, ShellWorld};
use studio::wait::{Captured, CapturedNotice, WaitSystem};
use studio::windows::{Nav, Screen};
use switcher::Apo;
use tauri::{AppHandle, Emitter, Listener, Manager};
use winsys::hotkey::Which;
use winsys::tray::words::RUNNING_IN_THE_TRAY;
use winsys::tray::{Action, Event};

use crate::parts::Parts;
use crate::{events, life, names, process, start, win, windows};

/// How often Windows' devices, a refused hotkey and Equalizer APO's files are looked at again (ui\app.py: 1500 ms).
const POLL: Duration = Duration::from_millis(1500);
/// How often a tray icon whose thread ended by itself is put in again, for the whole run: one that keeps ending is
/// left out, so the app doesn't fight whatever closes it.
const TRAY_AGAIN: u32 = 3;
/// The longest a quit waits for the main window's page to end its saves: a page that hangs doesn't hold it up.
const PAGE_SAVES: Duration = Duration::from_secs(1);

pub struct Running {
    pub studio: Arc<Studio>,
    pub parts: Parts,
    quitting: AtomicBool,
}

/// The running app's parts, from any command or thread.
pub fn running(app: &AppHandle) -> tauri::State<'_, Running> {
    app.state::<Running>()
}

/// The Studio's events, to every window's page; dropped until the app is up (no page listens then).
struct ToPages;

impl studio::eq::Emitter for ToPages {
    fn emit(&self, event: &str, payload: serde_json::Value) {
        if let Some(app) = start::app() {
            let _ = app.emit(event, payload);
        }
    }
}

/// The Studio made and joined to this copy's parts, with the switcher started (switcher.txt written as the settings
/// say, both hotkeys registered, the tray's state): everything a command needs. An error is a failed start. Called on
/// a thread of its own, beside Tauri's own start (Windows' devices need COM another way than its windows do).
pub fn make(places: &Places, env: &Env, exe: &Path, events: Sender<Event>) -> Result<Running, String> {
    let parts = Parts::of(places, env, events);
    let studio = Arc::new(Studio::new(World {
        places: places.clone(),
        clock: Arc::new(SystemClock),
        net: parts.net.clone(),
        shell: parts.programs.clone(),
        clipboard: parts.clipboard.clone(),
        emit: Arc::new(ToPages),
    }));
    if let Some(output) = parts.sound() {
        studio.put(Arc::new(Sound::new(output)));
    }
    studio.put(Arc::new(WaitSystem(parts.system.clone())));
    studio.put(Arc::new(CapturedNotice(Arc::new(PictureCame))));
    studio.put(Arc::new(DeviceEqs(Arc::new(OfTheSwitcher(Arc::downgrade(&studio))))));
    studio::eq_windows::wire(&studio);
    let (install, config) = places.apo_folders(&*parts.system).map_or((None, None), |(i, c)| (Some(i), Some(c)));
    let world = ShellWorld {
        version: names::VERSION.to_owned(),
        exe: exe.to_path_buf(),
        apo: Apo::new(config, install).named(places.old_name),
        devices: parts.devices(),
        registry: parts.registry.clone(),
        keys: parts.keys.clone(),
        tray: parts.tray.clone(),
        life: Arc::new(AppLife),
        old_switcher: parts.old_switcher.clone(),
    };
    shell::start(&studio, world)?;
    process::give_back();
    Ok(Running { studio, parts, quitting: AtomicBool::new(false) })
}

/// `make` on its own thread, and the tray's events for `at_work`.
pub fn make_apart(places: &Places, env: &Env, exe: &Path) -> (Making, Receiver<Event>) {
    let (tx, rx) = channel();
    let (places, env, exe) = (places.clone(), env.clone(), exe.to_path_buf());
    let making = std::thread::Builder::new()
        .name("the studio's start".into())
        .spawn(move || make(&places, &env, &exe, tx))
        .map_err(|e| e.to_string());
    (Making(making), rx)
}

/// The Studio being made.
pub struct Making(Result<std::thread::JoinHandle<Result<Running, String>>, String>);

impl Making {
    pub fn wait(self) -> Result<Running, String> {
        // (a panic there has said its words in the failed-start box already, and ended the app)
        self.0?.join().unwrap_or_else(|_| Err("a fault while the app's parts were made".to_owned()))
    }
}

/// The app is up: the poll and the tray's events run from now on.
pub fn at_work(app: &AppHandle, tray: Receiver<Event>) {
    let poll_app = app.clone();
    named("poll", move || {
        loop {
            std::thread::sleep(POLL);
            let r = running(&poll_app);
            if r.quitting.load(Ordering::SeqCst) {
                return;
            }
            kept("The poll", || shell::poll(&r.studio));
        }
    });
    let app = app.clone();
    named("tray events", move || {
        let mut again = 0;
        for e in tray {
            match e {
                Event::Open => act(&app, Action::Open),
                Event::Chosen(action) => act(&app, action),
                Event::Hotkey(which) => hotkey(&app, which),
                Event::Added { ok: false, .. } => {
                    log::say("The tray icon wasn't taken by Windows yet: it goes in when the taskbar starts");
                }
                Event::Stopped { .. } if !running(&app).quitting.load(Ordering::SeqCst) => {
                    again += 1;
                    log::say("The tray icon's window closed by itself");
                    if again <= TRAY_AGAIN && running(&app).parts.tray.again() {
                        start_keys(&running(&app));
                    } else {
                        // (no icon to open the app from: its window shows)
                        if let Err(e) = life::show_main(&app) {
                            start::window_failed(&e);
                        }
                    }
                }
                _ => {}
            }
        }
    });
}

/// A thread of the app's by name (its name is in the log when it faults); one that can't start is only logged.
pub fn named(name: &str, body: impl FnOnce() + Send + 'static) {
    if let Err(e) = std::thread::Builder::new().name(name.to_owned()).spawn(body) {
        log::say(&format!("The thread {name} couldn't start: {e}"));
    }
}

/// A piece of work whose fault doesn't end its thread (the panic hook has logged it).
fn kept(what: &str, body: impl FnOnce()) {
    if catch_unwind(AssertUnwindSafe(body)).is_err() {
        log::say(&format!("{what} went on after a fault"));
    }
}

/// Both hotkeys registered on a new tray window, as saved.
fn start_keys(r: &Running) {
    let Ok(part) = shell::shell(&r.studio) else { return };
    let saved = part.with_sw(&r.studio, |sw| {
        Which::BOTH.map(|w| (w, sw.get(w.setting()).and_then(Value::as_str).unwrap_or("").to_owned()))
    });
    for (which, key) in saved {
        r.parts.keys.start(which, &key);
    }
}

/// What an item of the tray's menu does, and a click on the icon (Open).
pub fn act(app: &AppHandle, action: Action) {
    kept("The tray", || {
        let r = running(app);
        match action {
            Action::Open => {
                if let Err(e) = life::show_main(app) {
                    start::window_failed(&e);
                }
            }
            Action::Choose { device, profile } => shell::tray_choose(&r.studio, &device, profile.as_deref()),
            Action::AddProfile { device } => {
                nav(app, Nav { screen: Screen::Devices, device: Some(device), profile: None });
            }
            Action::Compare => shell::hotkey_onoff(&r.studio),
            Action::Exit => quit(app),
        }
    });
}

pub fn hotkey(app: &AppHandle, which: Which) {
    kept("A hotkey", || {
        let r = running(app);
        match which {
            Which::Next => shell::hotkey_next(&r.studio),
            Which::OnOff => shell::hotkey_onoff(&r.studio),
        }
    });
}

/// The main window in front, on a screen (and a device or profile of it): the event `nav`, and for a page that isn't
/// there yet the same in its window's arguments (win_args), which its page reads once it listens.
pub fn nav(app: &AppHandle, to: Nav) {
    if let Err(e) = life::show_main_at(app, Some(&to)) {
        start::window_failed(&e);
    }
    let _ = app.emit_to("main", events::NAV, to);
}

/// The main window has hidden (its close): Listen stops, and the first time ever a notification says that the app
/// runs on in the tray.
pub fn hidden(app: &AppHandle) {
    let app = app.clone();
    named("the window's close", move || {
        let r = running(&app);
        listen::audio_stop(&r.studio);
        let Ok(part) = shell::shell(&r.studio) else { return };
        let first = part.with_sw(&r.studio, |sw| {
            if sw.get("told_tray").is_some_and(switcher::py::truthy) {
                return false;
            }
            if let Err(e) = sw.set("told_tray", Value::from(true), true) {
                log::say(&format!("told_tray couldn't be saved: {e}"));
            }
            true
        });
        if first {
            let (title, words) = RUNNING_IN_THE_TRAY;
            r.parts.tray.balloon(title, words);
        }
    });
}

/// The app's own quit (Exit in the tray's menu, the installer's "quit"): the page's last changes are saved, a device's
/// EQ off for now goes back on in Equalizer APO's file, the hotkeys and the sound end, the tray's icon goes, then the
/// app. Once.
pub fn quit(app: &AppHandle) {
    ends(app, true);
}

/// The quit; `saves`: the page's saves are waited for.
fn ends(app: &AppHandle, saves: bool) {
    if running(app).quitting.swap(true, Ordering::SeqCst) {
        return;
    }
    let app = app.clone();
    named("quit", move || {
        let r = running(&app);
        if saves {
            kept("The quit", || page_saves(&app));
        }
        kept("The quit", || shell::quit(&r.studio));
        kept("The quit", || listen::audio_stop(&r.studio));
        kept("The quit", || r.parts.tray.stop());
        app.exit(0);
    });
}

/// The main window's page saves one change at a time, so the last ones may still wait in it for the answer to the one
/// before: it is asked to end them, and waited for.
fn page_saves(app: &AppHandle) {
    // (its handle would wait for the main thread, with no limit when that hangs)
    if app.get_webview_window("main").is_none() {
        return;
    }
    let (tx, rx) = channel();
    let answer = app.once_any(events::SAVES_DONE, move |_| {
        let _ = tx.send(());
    });
    if app.emit_to("main", events::QUITTING, ()).is_ok() && rx.recv_timeout(PAGE_SAVES).is_err() {
        log::say("The quit didn't wait longer for the page's saves");
    }
    app.unlisten(answer);
}

/// A new copy started, which waits for this one to end; then this one quits, also when the new one couldn't start
/// (1.7.17's: the settings on disk aren't this copy's any more, so the page isn't asked to save). Its window comes
/// back only if it shows now.
pub fn restart(app: &AppHandle) {
    let app = app.clone();
    named("restart", move || {
        let shows = windows::hwnd_of(&app, "main").is_some_and(|h| win::shown(win::hwnd(h)));
        let r = running(&app);
        let exe = std::env::current_exe().unwrap_or_default();
        log::say(if shows { "The app starts again, with its window" } else { "The app starts again, with no window" });
        if let Err(e) = winsys::programs::restart(&*r.parts.programs, &exe, !shows) {
            log::say(&format!("The app couldn't start again: {e}"));
        }
        ends(&app, false);
    });
}

struct AppLife;

impl Life for AppLife {
    fn restart(&self) {
        if let Some(app) = start::app() {
            restart(app);
        }
    }

    fn stop_sound(&self) {
        if let Some(app) = start::app() {
            listen::audio_stop(&running(app).studio);
        }
    }
}

/// The playing device's own EQ, as Listen warns of it.
struct OfTheSwitcher(Weak<Studio>);

impl PlayingEq for OfTheSwitcher {
    fn device_eq(&self) -> Option<DeviceEq> {
        let studio = self.0.upgrade()?;
        let part = shell::shell(&studio).ok()?;
        part.with_sw(&studio, |sw| listen::device_eq_of(sw))
    }
}

/// A picture from a website came while another program is in use (commands\wait.rs asks which, before it opens the
/// tracer): the tracer's taskbar button flashes and a notification says it.
struct PictureCame;

impl Captured for PictureCame {
    fn captured(&self, title: &str, message: &str) {
        let Some(app) = start::app() else { return };
        let r = running(app);
        if let Some(h) = windows::hwnd_of(app, "tracer")
            && let Err(e) = winsys::system::flash(h)
        {
            log::say(&format!("The tracer's taskbar button didn't flash: {e}"));
        }
        r.parts.tray.balloon(title, message);
    }
}
