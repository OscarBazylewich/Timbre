//! The parts of this PC that the app joins: Windows' registry, playback devices, clipboard and programs, the sound
//! card, the tray's icon and the two hotkeys. Only the released app takes the real ones (`real`). A test build, a test
//! copy and every debug build get stand-ins (`Parts::stand_ins`): the owner's AutoEQ Studio may be running on the same
//! PC with its own tray icon, hotkeys and Equalizer APO, and nothing started beside it may show an icon or a
//! notification, take a key, make a sound, open a program or write the registry.
//!
//! The stand-ins keep what they are asked, so the e2e tests see it (commands\test.rs): the tray's state and its
//! notifications, the programs and web pages asked for, the playback devices a test plugs in.

use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use audio::device::Output;
use base::places::{Env, Places, System};
use net::Net;
use studio::shell::{Keys, OldSwitcher, TrayHook, WindowsOldSwitcher};
use switcher::{DeviceReader, Switcher};
use winsys::clipboard::Clipboard;
use winsys::folders::WindowsSystem;
use winsys::hotkey::{Hotkeys, Registrar, Which};
use winsys::programs::{Recorder, Shell};
use winsys::registry::Registry;
use winsys::tray::{Assets, Config, Event, Tray, TrayState};

use crate::names;

/// What kind of copy this is, as far as it decides which parts it gets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Copy {
    /// test-build.txt is beside the exe.
    pub test_build: bool,
    /// Its folders are stand-ins (AUTOEQSTUDIO_ROOT or AUTOEQSTUDIO_DATA).
    pub stand_in_folders: bool,
    /// The tests' write guard is on (AUTOEQSTUDIO_TEST_ROOTS).
    pub guard: bool,
    /// Built without --release.
    pub debug_build: bool,
}

impl Copy {
    pub fn of(places: &Places) -> Copy {
        Copy {
            test_build: places.test_build,
            stand_in_folders: places.stand_in_folders(),
            guard: base::guard::is_on(),
            debug_build: cfg!(debug_assertions),
        }
    }

    /// Whether this copy joins the real parts: the released app only.
    pub fn real(self) -> bool {
        self == Copy { test_build: false, stand_in_folders: false, guard: false, debug_build: false }
    }
}

/// The tray as the app uses it, the real one or its stand-in.
pub trait AppTray: TrayHook {
    /// Whether an icon is there (the stand-in's always is): without one the window shows at the start.
    fn there(&self) -> bool;
    /// The icon put in again after its thread ended by itself; whether it is there now.
    fn again(&self) -> bool;
    /// The icon taken out, its thread ended.
    fn stop(&self);
}

pub struct Parts {
    /// Whether these are the real parts.
    pub real: bool,
    pub registry: Arc<dyn Registry>,
    /// What Windows says for the places (Documents, Downloads, Equalizer APO's registry keys).
    pub system: Arc<dyn System + Send + Sync>,
    pub programs: Arc<dyn Shell>,
    pub clipboard: Arc<dyn Clipboard>,
    pub tray: Arc<dyn AppTray>,
    pub keys: Arc<dyn Keys>,
    pub old_switcher: Arc<dyn OldSwitcher>,
    pub net: Net,
    /// The stand-ins themselves, for the test build's commands (none in the released app).
    pub stand_ins: Option<Arc<StandIns>>,
}

/// What the test build's commands read and change.
pub struct StandIns {
    pub devices: switcher::devices::StandIn,
    pub programs: Arc<Recorder>,
    pub clipboard: Arc<winsys::clipboard::StandIn>,
    pub tray: Arc<StandInTray>,
}

impl Parts {
    /// This copy's parts; what happens in the tray and at a hotkey goes to `events`.
    pub fn of(places: &Places, env: &Env, events: Sender<Event>) -> Parts {
        if Copy::of(places).real() { Parts::of_this_pc(env, events) } else { Parts::stand_ins(env) }
    }

    /// The real ones: the released app's.
    fn of_this_pc(env: &Env, events: Sender<Event>) -> Parts {
        let registry: Arc<dyn Registry> = Arc::new(winsys::registry::Windows);
        let tray = Arc::new(RealTray::start(events));
        Parts {
            real: true,
            system: Arc::new(WindowsSystem::new(env, registry.clone())),
            programs: Arc::new(winsys::programs::Windows),
            clipboard: Arc::new(winsys::clipboard::Windows),
            keys: tray.clone(),
            tray,
            old_switcher: Arc::new(WindowsOldSwitcher),
            net: Net::with_windows_proxy(names::VERSION, winsys::proxy::windows_proxy(&*registry)),
            registry,
            stand_ins: None,
        }
    }

    fn stand_ins(env: &Env) -> Parts {
        let stand_ins = Arc::new(StandIns {
            devices: switcher::devices::StandIn::default(),
            programs: Arc::new(Recorder::new()),
            clipboard: Arc::new(winsys::clipboard::StandIn::new()),
            tray: Arc::new(StandInTray::default()),
        });
        let registry = winsys::registry::StandIn::new();
        // (Windows always has this key: without it Start with Windows couldn't be switched on)
        registry.make_key(winsys::registry::Hive::CurrentUser, winsys::autostart::RUN_KEY);
        Parts {
            real: false,
            registry: Arc::new(registry),
            system: Arc::new(stand_in_system(env)),
            programs: stand_ins.programs.clone(),
            clipboard: stand_ins.clipboard.clone(),
            tray: stand_ins.tray.clone(),
            keys: Arc::new(Mutex::new(Hotkeys::new(NoKeys))),
            old_switcher: Arc::new(NoOldSwitcher),
            net: Net::new(names::VERSION),
            stand_ins: Some(stand_ins),
        }
    }

    /// What `--uninstall` needs of this copy's parts (no tray and no hotkey is made for it): the registry, and what
    /// Windows says of Equalizer APO's folders.
    pub fn for_uninstall(places: &Places, env: &Env) -> (Arc<dyn Registry>, Box<dyn System>) {
        if Copy::of(places).real() {
            let registry: Arc<dyn Registry> = Arc::new(winsys::registry::Windows);
            (registry.clone(), Box::new(WindowsSystem::new(env, registry)))
        } else {
            (Arc::new(winsys::registry::StandIn::new()), Box::new(stand_in_system(env)))
        }
    }

    /// The playback devices' reader. (Windows' own uses COM on the thread that asks: never made or asked on the
    /// thread of the windows, which needs COM its own way.)
    pub fn devices(&self) -> Box<dyn DeviceReader> {
        match &self.stand_ins {
            Some(s) => Box::new(s.devices.clone()),
            None => Box::new(winsys::devices::WindowsDevices::new(self.registry.clone())),
        }
    }

    /// Listen's way to the sound card; none for the silent stand-in.
    pub fn sound(&self) -> Option<Output> {
        self.real.then(Output::device)
    }
}

/// What Windows says for the places before the copy's marks are read. A debug build and a test copy are told nothing
/// but the stand-in variables.
pub fn system(env: &Env) -> Box<dyn System> {
    if cfg!(debug_assertions) || base::guard::is_on() {
        Box::new(stand_in_system(env))
    } else {
        Box::new(WindowsSystem::new(env, Arc::new(winsys::registry::Windows)))
    }
}

fn stand_in_system(env: &Env) -> WindowsSystem {
    WindowsSystem::with_asker(env, Arc::new(winsys::registry::StandIn::new()), |_| None)
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The tray icon's pictures (rust\app\icons), built into the exe.
fn assets() -> Assets {
    let pictures: [(u32, bool, &[u8]); 18] = [
        (16, true, include_bytes!("../icons/blue-16.png")),
        (16, false, include_bytes!("../icons/grey-16.png")),
        (20, true, include_bytes!("../icons/blue-20.png")),
        (20, false, include_bytes!("../icons/grey-20.png")),
        (24, true, include_bytes!("../icons/blue-24.png")),
        (24, false, include_bytes!("../icons/grey-24.png")),
        (32, true, include_bytes!("../icons/blue-32.png")),
        (32, false, include_bytes!("../icons/grey-32.png")),
        (40, true, include_bytes!("../icons/blue-40.png")),
        (40, false, include_bytes!("../icons/grey-40.png")),
        (48, true, include_bytes!("../icons/blue-48.png")),
        (48, false, include_bytes!("../icons/grey-48.png")),
        (64, true, include_bytes!("../icons/blue-64.png")),
        (64, false, include_bytes!("../icons/grey-64.png")),
        (128, true, include_bytes!("../icons/blue-128.png")),
        (128, false, include_bytes!("../icons/grey-128.png")),
        (256, true, include_bytes!("../icons/blue-256.png")),
        (256, false, include_bytes!("../icons/grey-256.png")),
    ];
    Assets::new(pictures.into_iter().map(|(px, blue, png)| (px, blue, png.to_vec())).collect())
}

/// The real tray, and the two hotkeys, which live on its thread.
struct RealTray {
    /// The running tray (none: it couldn't start, or it was stopped). Held only to be read or changed, never while
    /// its thread is asked something.
    tray: Mutex<Option<Arc<Tray>>>,
    /// The state it was last given, for a tray put in again.
    state: Mutex<TrayState>,
    events: Sender<Event>,
}

impl RealTray {
    fn start(events: Sender<Event>) -> RealTray {
        // (nothing known yet: the shell's start gives the switcher's state)
        let state = Mutex::new(TrayState { playing: None, onoff_hotkey: String::new(), notify: false });
        let tray = RealTray { tray: Mutex::new(None), state, events };
        tray.again();
        tray
    }

    fn now(&self) -> Option<Arc<Tray>> {
        lock(&self.tray).clone()
    }
}

impl AppTray for RealTray {
    fn there(&self) -> bool {
        lock(&self.tray).is_some()
    }

    fn again(&self) -> bool {
        let config = Config { app_name: names::NAME.to_owned(), mode: None, assets: Arc::new(assets()), desktop: None };
        let state = lock(&self.state).clone();
        match Tray::start(config, state, self.events.clone()) {
            Ok(tray) => {
                *lock(&self.tray) = Some(Arc::new(tray));
                true
            }
            Err(e) => {
                base::log::say(&format!("The tray icon couldn't start: {e}"));
                *lock(&self.tray) = None;
                false
            }
        }
    }

    fn stop(&self) {
        // (dropping the last handle stops its thread and waits for it)
        let tray = lock(&self.tray).take();
        drop(tray);
    }
}

impl TrayHook for RealTray {
    fn changed(&self, sw: &Switcher) {
        let state = TrayState::of(sw);
        *lock(&self.state) = state.clone();
        if let Some(t) = self.now() {
            t.set_state(state);
        }
    }

    fn balloon(&self, title: &str, text: &str) {
        if let Some(t) = self.now() {
            t.balloon(title, text);
        }
    }
}

impl Keys for RealTray {
    fn start(&self, which: Which, saved: &str) {
        let saved = saved.to_owned();
        self.now().and_then(|t| t.hotkeys(move |h| h.start(which, &saved)));
    }

    fn change(&self, which: Which, text: &str, saved: &str) -> String {
        let (new, old) = (text.to_owned(), saved.to_owned());
        self.now().and_then(|t| t.hotkeys(move |h| h.change(which, &new, &old))).unwrap_or_else(|| saved.to_owned())
    }

    fn retry(&self, which: Which, saved: &str) -> bool {
        let saved = saved.to_owned();
        self.now().and_then(|t| t.hotkeys(move |h| h.retry(which, &saved))).unwrap_or(false)
    }

    fn note(&self, which: Which) -> String {
        self.now().and_then(|t| t.hotkeys(move |h| h.problem(which).to_owned())).unwrap_or_default()
    }

    fn release(&self) {
        self.now().and_then(|t| t.hotkeys(Hotkeys::release));
    }
}

/// The stand-in tray: no icon and no notification, but what they would show.
#[derive(Default)]
pub struct StandInTray {
    state: Mutex<Option<TrayState>>,
    balloons: Mutex<Vec<(String, String)>>,
}

impl StandInTray {
    pub fn state(&self) -> Option<TrayState> {
        lock(&self.state).clone()
    }

    /// Each notification so far: its title and its words.
    pub fn balloons(&self) -> Vec<(String, String)> {
        lock(&self.balloons).clone()
    }
}

impl TrayHook for StandInTray {
    fn changed(&self, sw: &Switcher) {
        *lock(&self.state) = Some(TrayState::of(sw));
    }

    fn balloon(&self, title: &str, text: &str) {
        lock(&self.balloons).push((title.to_owned(), text.to_owned()));
    }
}

impl AppTray for StandInTray {
    fn there(&self) -> bool {
        true
    }

    fn again(&self) -> bool {
        true
    }

    fn stop(&self) {}
}

/// Takes no key from Windows, and says that each was free.
struct NoKeys;

impl Registrar for NoKeys {
    fn register(&mut self, _id: i32, _mods: u32, _vk: u32) -> Result<(), u32> {
        Ok(())
    }
    fn unregister(&mut self, _id: i32) {}
}

/// EQ Switcher isn't running, whatever runs on this PC.
struct NoOldSwitcher;

impl OldSwitcher for NoOldSwitcher {
    fn running(&self) -> bool {
        false
    }
    fn quit(&self) -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use winsys::registry::Hive;

    #[test]
    fn only_the_released_app_joins_the_real_parts() {
        let mut c = testkit::checks();
        let released = Copy { test_build: false, stand_in_folders: false, guard: false, debug_build: false };
        let wrong: Vec<Copy> = (0..16u32)
            .map(|n| Copy {
                test_build: n & 1 != 0,
                stand_in_folders: n & 2 != 0,
                guard: n & 4 != 0,
                debug_build: n & 8 != 0,
            })
            .filter(|copy| copy.real() != (*copy == released))
            .collect();
        c.check(
            "parts: only the released app takes the real sound card, tray, hotkeys, registry and devices; a test build, \
             a test copy, a debug build and any run with the tests' guard on never do",
            released.real() && wrong.is_empty(),
            &wrong,
        );
    }

    #[test]
    fn a_test_build_s_parts_reach_nothing_of_this_pc() {
        let mut c = testkit::checks();
        let session = testkit::session();
        let (env, places) = (Env::from_pairs([("HOME", "x")]), session.places());
        let (tx, rx) = std::sync::mpsc::channel();
        let parts = Parts::of(&places, &env, tx);
        let run_key = r"Software\Microsoft\Windows\CurrentVersion\Run";
        c.check(
            "parts: a test build gets stand-ins for every part: no sound card, no tray icon, no device of this PC, no \
             registry value, and Windows isn't asked for Documents, Downloads or Equalizer APO",
            !parts.real
                && parts.sound().is_none()
                && parts.stand_ins.is_some()
                && parts.devices().endpoints().is_empty()
                && parts.devices().playing().is_none()
                && parts.registry.value(Hive::CurrentUser, run_key, "AutoEQ Studio").is_none()
                && parts.system.documents().is_none()
                && parts.system.downloads().is_none()
                && parts.system.apo_keys().is_none()
                && !parts.old_switcher.running()
                && rx.try_recv().is_err(),
            &parts.real,
        );
        let _ = parts.programs.open("https://example.org/");
        parts.tray.balloon("A title", "Some words");
        parts.keys.start(Which::Next, "F13");
        let s = parts.stand_ins.as_ref();
        c.check(
            "parts: the stand-ins keep what they are asked: a web page isn't opened, a notification isn't shown, a \
             hotkey isn't taken (no note either)",
            s.is_some_and(|s| {
                s.programs.asked().len() == 1 && s.tray.balloons() == [("A title".to_owned(), "Some words".to_owned())]
            }) && parts.keys.note(Which::Next).is_empty(),
            &s.map(|s| (s.programs.asked(), s.tray.balloons())),
        );
    }

    #[test]
    fn the_tray_has_its_pictures() {
        let mut c = testkit::checks();
        let a = assets();
        c.check(
            "parts: the tray icon's pictures, blue and grey in nine sizes, are built into the exe",
            a.has_icons() && a.icons.len() == 18 && a.icons.iter().all(|(_, _, png)| png.starts_with(b"\x89PNG")),
            &a.icons.len(),
        );
    }
}
