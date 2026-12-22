//! The parts of this PC that the app joins: Windows' registry, playback devices, clipboard and programs, the sound
//! card, the tray's icon and the two hotkeys. Only the released app takes the real ones (`real`). A test build, a test
//! copy and every debug build get stand-ins (`Parts::stand_ins`): the owner's AutoEQ Studio may be running on the same
//! PC with its own tray icon, hotkeys and Equalizer APO, and nothing started beside it may show an icon or a
//! notification, take a key, make a sound, open a program or write the registry.
//!
//! The stand-ins keep what they are asked, so the e2e tests see it (commands\test.rs): the tray's state and its
//! notifications, the programs and web pages asked for, the playback devices a test plugs in.
//!
//! The UI review tool's copy is a test build on the owner's own desktop, where the test commands refuse to work, and
//! Devices would show no device. So a debug build that is the test build plugs in the devices named in
//! review-devices.json beside its exe (`review_devices`); a release build has no code that reads it.
//!
//! The try-out (try_it.rs) has some of the real ones: `Parts::to_try`.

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
    /// Where the playback devices are read (never written); the stand-in devices need none.
    hardware: Arc<dyn Registry>,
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
        if crate::try_it::ON {
            Parts::to_try(
                env,
                Arc::new(RealTray::start(crate::try_it::NAME, events)),
                Arc::new(winsys::registry::Windows),
            )
        } else if Copy::of(places).real() {
            Parts::of_this_pc(env, events)
        } else {
            Parts::stand_ins(places, env)
        }
    }

    /// The real ones: the released app's.
    fn of_this_pc(env: &Env, events: Sender<Event>) -> Parts {
        let registry: Arc<dyn Registry> = Arc::new(winsys::registry::Windows);
        let tray = Arc::new(RealTray::start(names::NAME, events));
        Parts {
            real: true,
            system: Arc::new(WindowsSystem::new(env, registry.clone())),
            programs: Arc::new(winsys::programs::Windows),
            clipboard: Arc::new(winsys::clipboard::Windows),
            keys: tray.clone(),
            tray,
            old_switcher: Arc::new(WindowsOldSwitcher),
            net: Net::with_windows_proxy(names::VERSION, winsys::proxy::windows_proxy(&*registry)),
            hardware: registry.clone(),
            registry,
            stand_ins: None,
        }
    }

    /// The try-out's: the real tray, sound card, clipboard, programs and internet, and the devices and the proxy read
    /// from `hardware`. Its hotkeys, its registry and Windows' word on Equalizer APO are stand-ins, and EQ Switcher
    /// never runs for it: those are the installed app's.
    fn to_try(env: &Env, tray: Arc<dyn AppTray>, hardware: Arc<dyn Registry>) -> Parts {
        Parts {
            real: false,
            registry: Arc::new(stand_in_registry()),
            system: Arc::new(stand_in_system(env)),
            programs: Arc::new(winsys::programs::Windows),
            clipboard: Arc::new(winsys::clipboard::Windows),
            tray,
            keys: Arc::new(Mutex::new(Hotkeys::new(NoKeys))),
            old_switcher: Arc::new(NoOldSwitcher),
            net: Net::with_windows_proxy(names::VERSION, winsys::proxy::windows_proxy(&*hardware)),
            hardware,
            stand_ins: None,
        }
    }

    fn stand_ins(places: &Places, env: &Env) -> Parts {
        let stand_ins = Arc::new(StandIns {
            devices: devices_at_the_start(places),
            programs: Arc::new(Recorder::new()),
            clipboard: Arc::new(winsys::clipboard::StandIn::new()),
            tray: Arc::new(StandInTray::default()),
        });
        let registry: Arc<dyn Registry> = Arc::new(stand_in_registry());
        Parts {
            real: false,
            hardware: registry.clone(),
            registry,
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
            None => Box::new(winsys::devices::WindowsDevices::new(self.hardware.clone())),
        }
    }

    /// Listen's way to the sound card; none for the silent stand-in.
    pub fn sound(&self) -> Option<Output> {
        self.stand_ins.is_none().then(Output::device)
    }
}

/// The stand-in playback devices there from the start: none, but in the UI review tool's copy.
fn devices_at_the_start(places: &Places) -> switcher::devices::StandIn {
    #[cfg(debug_assertions)]
    if places.test_build {
        return review_devices::read(&places.program);
    }
    let _ = places;
    switcher::devices::StandIn::default()
}

/// The playback devices of the UI review tool's copy, made up or named as in its copy of the settings.
#[cfg(debug_assertions)]
mod review_devices {
    use std::path::Path;

    use base::pyjson::Value;
    use switcher::devices::{ACTIVE, Endpoint, StandIn, UNPLUGGED};

    /// {"devices": [{"guid", "name", "conn", "connected"}], "playing": guid}, beside test-build.txt.
    pub const FILE: &str = "review-devices.json";

    /// The devices of the file, Equalizer APO installed on each; none without the file. One without a guid is left out.
    pub fn read(program: &Path) -> StandIn {
        let Some(file) = base::files::read_json(&program.join(FILE)) else { return StandIn::default() };
        let text = |v: &Value, key: &str| v.get(key).and_then(Value::as_str).unwrap_or_default().to_owned();
        let devices = match file.get("devices") {
            Some(Value::List(list)) => list.as_slice(),
            _ => &[],
        };
        let endpoints = devices
            .iter()
            .filter(|d| !text(d, "guid").is_empty())
            .map(|d| {
                let there = d.get("connected").is_none_or(switcher::py::truthy);
                let state = if there { ACTIVE } else { UNPLUGGED };
                Endpoint::new(&text(d, "guid"), &text(d, "name"), &text(d, "conn"), state, true)
            })
            .collect();
        StandIn::new(endpoints, file.get("playing").and_then(Value::as_str))
    }
}

/// What Windows says for the places before the copy's marks are read. A debug build and a test copy are told nothing
/// but the stand-in variables.
pub fn system(env: &Env) -> Box<dyn System> {
    if cfg!(debug_assertions) || base::guard::is_on() || crate::try_it::ON {
        Box::new(stand_in_system(env))
    } else {
        Box::new(WindowsSystem::new(env, Arc::new(winsys::registry::Windows)))
    }
}

fn stand_in_system(env: &Env) -> WindowsSystem {
    WindowsSystem::with_asker(env, Arc::new(winsys::registry::StandIn::new()), |_| None)
}

fn stand_in_registry() -> winsys::registry::StandIn {
    let registry = winsys::registry::StandIn::new();
    // (Windows always has this key: without it Start with Windows couldn't be switched on)
    registry.make_key(winsys::registry::Hive::CurrentUser, winsys::autostart::RUN_KEY);
    registry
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
    /// The app's name in it.
    name: &'static str,
    /// The running tray (none: it couldn't start, or it was stopped). Held only to be read or changed, never while
    /// its thread is asked something.
    tray: Mutex<Option<Arc<Tray>>>,
    /// The state it was last given, for a tray put in again.
    state: Mutex<TrayState>,
    events: Sender<Event>,
}

impl RealTray {
    fn start(name: &'static str, events: Sender<Event>) -> RealTray {
        // (nothing known yet: the shell's start gives the switcher's state)
        let state = Mutex::new(TrayState { playing: None, onoff_hotkey: String::new(), notify: false });
        let tray = RealTray { name, tray: Mutex::new(None), state, events };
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
        let config = Config { app_name: self.name.to_owned(), mode: None, assets: Arc::new(assets()), desktop: None };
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
    use switcher::devices::{ACTIVE, Endpoint, UNPLUGGED};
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
    fn the_try_out_s_registry_and_equalizer_apo_are_not_the_installed_app_s() {
        let mut c = testkit::checks();
        let hardware = Arc::new(winsys::registry::StandIn::new());
        let run_key = winsys::autostart::RUN_KEY;
        hardware.make_key(Hive::CurrentUser, run_key);
        let parts =
            Parts::to_try(&Env::from_pairs([("HOME", "x")]), Arc::new(StandInTray::default()), hardware.clone());
        let written = parts.registry.set_text(Hive::CurrentUser, run_key, "AutoEQ Studio", "x");
        parts.keys.start(Which::Next, "F13");
        c.check(
            "parts: the try-out writes to a stand-in registry, never to the one its devices are read from",
            written.is_ok()
                && parts.registry.value(Hive::CurrentUser, run_key, "AutoEQ Studio").is_some()
                && hardware.value(Hive::CurrentUser, run_key, "AutoEQ Studio").is_none(),
            &written,
        );
        c.check(
            "parts: the try-out doesn't ask Windows where Equalizer APO is, never sees EQ Switcher run, has no note on \
             its hotkeys, and has none of the stand-ins that take the place of the sound card and the devices",
            parts.keys.note(Which::Next).is_empty()
                && parts.system.apo_keys().is_none()
                && !parts.old_switcher.running()
                && parts.stand_ins.is_none(),
            &parts.keys.note(Which::Next),
        );
    }

    #[test]
    fn the_review_copy_s_devices_are_a_debug_test_build_s_only() {
        let mut c = testkit::checks();
        let folder = testkit::session().folder("review-devices");
        let write = |name: &str, text: &str| base::files::write_atomic(&folder.join(name), text.as_bytes());
        write(
            "review-devices.json",
            r#"{"devices": [{"guid": "{a}", "name": "Headphones", "conn": "Example DAC"},
                {"guid": "{b}", "name": "Headset", "conn": "Example Buds", "connected": false}, {"name": "No guid"}],
                "playing": "{a}"}"#,
        )
        .expect("the devices' file");
        let plugged = |test_build: bool| {
            let mut places = testkit::session().places();
            (places.test_build, places.program) = (test_build, folder.clone());
            let parts = Parts::of(&places, &Env::from_pairs([("HOME", "x")]), std::sync::mpsc::channel().0);
            let mut devices = parts.devices();
            (devices.endpoints(), devices.playing())
        };
        let none = (Vec::new(), None);
        let two = (
            vec![
                Endpoint::new("{a}", "Headphones", "Example DAC", ACTIVE, true),
                Endpoint::new("{b}", "Headset", "Example Buds", UNPLUGGED, true),
            ],
            Some("{a}".to_owned()),
        );
        let (test_build, test_copy) = (plugged(true), plugged(false));
        c.check(
            "parts: the UI review tool's playback devices (review-devices.json beside the exe) are there in a debug \
             build that is the test build; a release build never reads the file, nor does a copy without test-build.txt",
            test_build == (if cfg!(debug_assertions) { two } else { none.clone() }) && test_copy == none,
            &(&test_build, &test_copy),
        );
        write("review-devices.json", "not JSON").expect("the devices' file");
        c.check(
            "parts: a review-devices.json that can't be read plugs in no device",
            plugged(true) == none,
            &plugged(true),
        );
        // (the released app is built with --release: what is left out there must not depend on this test's own build)
        let source = include_str!("parts.rs");
        let left_out = |item: &str| source.contains(&format!("#[cfg(debug_assertions)]\n{item}"));
        let code = source.split("#[cfg(test)]").next().unwrap_or_default();
        c.check(
            "parts: the code that reads the review copy's devices is left out of a release build (its module and its \
             only call are under debug_assertions)",
            left_out("mod review_devices {")
                && left_out("    if places.test_build {\n        return review_devices::read(")
                && code.matches("review_devices::").count() == 1,
            &code.matches("review_devices").count(),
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
