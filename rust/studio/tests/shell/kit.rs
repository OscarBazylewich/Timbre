//! The shell's tests' kit: a studio of the test's own with the shell started on stand-ins: its own data folder, files'
//! folder and Equalizer APO folder (the self-test's three files byte for byte, with AutoEQ Studio's line in config.txt
//! unless a test asks for none), EQ Switcher's stand-in settings place, Windows' devices (switcher's StandIn: one
//! device, Headset (EarPods), connected and playing), the registry (winsys's StandIn), Windows' shell (winsys's
//! Recorder: nothing is opened or started), the hotkeys, the tray, the restart and EQ Switcher's running copy as
//! recorders. Nothing here reaches the PC's own Equalizer APO, registry, hotkeys or tray.

// (each test module uses its own part of these)
#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use base::files;
use serde_json::{Value as J, json};
use studio::eq::{Emitter, Studio, World};
use studio::shell::{self, Keys, Life, OldSwitcher, ShellPart, ShellWorld, TrayHook};
use switcher::devices::{ACTIVE, UNPLUGGED};
use switcher::{Apo, Endpoint, Switcher};
use winsys::hotkey::Which;

pub const KEY: &str = "Headset|EarPods";
pub const KEY2: &str = "Speakers|Realtek";
pub const EQ: &str = "Preamp: -3 dB\r\nFilter 1: ON PK Fc 1000 Hz Gain 3 dB Q 1\r\n# a note\r\n";

pub fn headset() -> Endpoint {
    Endpoint::new("{5}", "Headset", "EarPods", ACTIVE, true)
}

pub fn speakers() -> Endpoint {
    Endpoint::new("{6}", "Speakers", "Realtek", ACTIVE, true)
}

pub fn away(guid: &str, name: &str, conn: &str) -> Endpoint {
    Endpoint::new(guid, name, conn, UNPLUGGED, true)
}

// ---------------------------------------------------------------- the stand-ins

/// The events a studio sent, in order.
#[derive(Default)]
pub struct Events {
    seen: Mutex<Vec<(String, J)>>,
    moved: Condvar,
}

impl Emitter for Events {
    fn emit(&self, event: &str, payload: J) {
        self.seen.lock().unwrap().push((event.to_owned(), payload));
        self.moved.notify_all();
    }
}

impl Events {
    pub fn of(&self, event: &str) -> Vec<J> {
        self.seen.lock().unwrap().iter().filter(|(e, _)| e == event).map(|(_, p)| p.clone()).collect()
    }

    pub fn clear(&self) {
        self.seen.lock().unwrap().clear();
    }
}

/// The tray: how often it was told of a change, and its notifications.
#[derive(Default)]
pub struct Tray {
    pub changes: AtomicUsize,
    pub balloons: Mutex<Vec<(String, String)>>,
}

impl TrayHook for Tray {
    fn changed(&self, _sw: &Switcher) {
        self.changes.fetch_add(1, Ordering::SeqCst);
    }

    fn balloon(&self, title: &str, text: &str) {
        self.balloons.lock().unwrap().push((title.to_owned(), text.to_owned()));
    }
}

impl Tray {
    pub fn said(&self) -> Vec<(String, String)> {
        self.balloons.lock().unwrap().clone()
    }
}

/// The restart and Listen's sound, counted.
#[derive(Default)]
pub struct LifeRec {
    pub restarts: AtomicUsize,
    pub stops: AtomicUsize,
}

impl Life for LifeRec {
    fn restart(&self) {
        self.restarts.fetch_add(1, Ordering::SeqCst);
    }

    fn stop_sound(&self) {
        self.stops.fetch_add(1, Ordering::SeqCst);
    }
}

/// EQ Switcher's running copy: whether it runs, whether it quits when asked, and the times it was asked.
#[derive(Default)]
pub struct OldSw {
    pub runs: AtomicBool,
    pub quits: AtomicBool,
    pub asked: AtomicUsize,
}

impl OldSwitcher for OldSw {
    fn running(&self) -> bool {
        self.runs.load(Ordering::SeqCst)
    }

    fn quit(&self) -> bool {
        self.asked.fetch_add(1, Ordering::SeqCst);
        self.quits.load(Ordering::SeqCst)
    }
}

/// The hotkeys as winsys keeps them, on a registrar that takes every key but those "another program" holds.
#[derive(Default)]
pub struct StandKeys {
    pub held: Mutex<Vec<String>>,
    current: Mutex<[String; 2]>,
    notes: Mutex<[String; 2]>,
    pub released: AtomicBool,
}

fn slot(which: Which) -> usize {
    match which {
        Which::Next => 0,
        Which::OnOff => 1,
    }
}

impl StandKeys {
    fn set(&self, which: Which, text: &str) -> bool {
        let ok = text.is_empty() || !self.held.lock().unwrap().iter().any(|h| h == text);
        self.current.lock().unwrap()[slot(which)] = if ok { text.to_owned() } else { String::new() };
        ok
    }

    pub fn current(&self, which: Which) -> String {
        self.current.lock().unwrap()[slot(which)].clone()
    }
}

impl Keys for StandKeys {
    fn start(&self, which: Which, saved: &str) {
        let ok = self.set(which, saved);
        self.notes.lock().unwrap()[slot(which)] = if ok { String::new() } else { winsys::hotkey::refusal(saved) };
    }

    fn change(&self, which: Which, text: &str, saved: &str) -> String {
        let ok = self.set(which, text);
        self.notes.lock().unwrap()[slot(which)] = if ok { String::new() } else { winsys::hotkey::refusal(text) };
        if ok {
            text.to_owned()
        } else {
            self.set(which, saved);
            saved.to_owned()
        }
    }

    fn retry(&self, which: Which, saved: &str) -> bool {
        if self.notes.lock().unwrap()[slot(which)].is_empty() || saved.is_empty() || self.current(which) == saved {
            return false;
        }
        if self.set(which, saved) {
            self.notes.lock().unwrap()[slot(which)].clear();
            return true;
        }
        false
    }

    fn note(&self, which: Which) -> String {
        self.notes.lock().unwrap()[slot(which)].clone()
    }

    fn release(&self) {
        self.released.store(true, Ordering::SeqCst);
        *self.current.lock().unwrap() = [String::new(), String::new()];
    }
}

// ---------------------------------------------------------------- a test's studio with its shell

pub struct Kit {
    pub studio: Arc<Studio>,
    pub part: Arc<ShellPart>,
    pub folder: PathBuf,
    pub conf: PathBuf,
    pub install: PathBuf,
    pub old_settings: PathBuf,
    pub events: Arc<Events>,
    pub shell: Arc<winsys::programs::Recorder>,
    pub registry: Arc<winsys::registry::StandIn>,
    pub devices: switcher::StandIn,
    pub tray: Arc<Tray>,
    pub keys: Arc<StandKeys>,
    pub life: Arc<LifeRec>,
    pub old: Arc<OldSw>,
}

/// What a test's shell starts with.
pub struct Setup {
    pub endpoints: Vec<Endpoint>,
    pub playing: Option<&'static str>,
    /// settings.json before the start (none: a first start).
    pub settings: Option<J>,
    /// config.txt has AutoEQ Studio's line.
    pub linked: bool,
    /// Equalizer APO's config folder is there (else APO isn't installed).
    pub apo: bool,
    /// Hotkeys the kit's stand-in refuses (another program holds them).
    pub held: Vec<String>,
    /// The hotkeys given (none: the kit's stand-in).
    pub keys: Option<Arc<dyn Keys>>,
    /// EQ Switcher's settings.json, with its profile file EarPods.txt in APO's "EQ Switcher\\profiles".
    pub old: Option<J>,
    /// The registry as it is before the start (none: an empty one).
    pub registry: Option<Arc<winsys::registry::StandIn>>,
}

impl Default for Setup {
    fn default() -> Setup {
        Setup {
            endpoints: vec![headset()],
            playing: Some("{5}"),
            settings: Some(json!({ "hotkey": "F13", "onoff_hotkey": "F14" })),
            linked: true,
            apo: true,
            held: Vec::new(),
            keys: None,
            old: None,
            registry: None,
        }
    }
}

pub fn write(path: &Path, bytes: &[u8]) {
    files::make_folder(path.parent().unwrap()).unwrap();
    files::write_atomic(path, bytes).unwrap();
}

pub fn kit(name: &str) -> Kit {
    kit_with(name, Setup::default())
}

pub fn kit_with(name: &str, setup: Setup) -> Kit {
    let folder = testkit::session().folder(name);
    prepare(&folder, &setup);
    open(&folder, setup)
}

/// The test's files before a start: APO's folder (with AutoEQ Studio's line, unless `linked` is false), EQ
/// Switcher's settings and profile file (`old`), settings.json.
pub fn prepare(folder: &Path, setup: &Setup) {
    let conf = folder.join("apo").join("config");
    if setup.apo {
        let config: Vec<u8> = if setup.linked {
            [testkit::apo::CONFIG, b"Include: AutoEQ Studio\\switcher.txt\r\n"].concat()
        } else {
            testkit::apo::CONFIG.to_vec()
        };
        write(&conf.join("config.txt"), &config);
        write(&conf.join("EarPods.txt"), testkit::apo::EARPODS);
        write(&conf.join("Samson.txt"), &testkit::apo::samson());
        files::make_folder(&folder.join("apo").join("install")).unwrap();
    }
    if let Some(old) = &setup.old {
        write(&conf.join("EQ Switcher").join("profiles").join("EarPods.txt"), testkit::apo::EARPODS);
        write(&folder.join("old").join("settings.json"), old.to_string().as_bytes());
    }
    if let Some(s) = &setup.settings {
        write(&folder.join("data").join("settings.json"), s.to_string().as_bytes());
    }
}

/// The studio and its shell started on this folder's files (again, for a second start).
pub fn open(folder: &Path, setup: Setup) -> Kit {
    let session = testkit::session();
    let folder = folder.to_path_buf();
    let conf = folder.join("apo").join("config");
    let install = folder.join("apo").join("install");
    let old_settings = folder.join("old").join("settings.json");
    let mut env = session.env();
    env.set("AUTOEQSTUDIO_ROOT", &folder.to_string_lossy());
    env.set("AUTOEQSTUDIO_DATA", &folder.join("data").to_string_lossy());
    env.set("AUTOEQSTUDIO_APO_CONFIG", &conf.to_string_lossy());
    env.set("AUTOEQSTUDIO_OLD_SETTINGS", &old_settings.to_string_lossy());
    let places = base::places::Places::locate(&env, &folder.join("app"), &folder, &session.system());
    let events = Arc::new(Events::default());
    let shell = Arc::new(winsys::programs::Recorder::new());
    let studio = Arc::new(Studio::new(World {
        places,
        clock: testkit::clock_at(2026, 12, 21, 12, 0, 0),
        net: net::Net::with_fetcher("2.0.0", Arc::new(net::StandIn::new())),
        shell: shell.clone(),
        clipboard: Arc::new(winsys::clipboard::StandIn::new()),
        emit: events.clone(),
    }));
    let devices = switcher::StandIn::new(setup.endpoints.clone(), setup.playing);
    let registry = setup.registry.clone().unwrap_or_default();
    let tray = Arc::new(Tray::default());
    let stand_keys = Arc::new(StandKeys::default());
    *stand_keys.held.lock().unwrap() = setup.held.clone();
    let keys: Arc<dyn Keys> = setup.keys.clone().unwrap_or_else(|| stand_keys.clone());
    let life = Arc::new(LifeRec::default());
    let old = Arc::new(OldSw::default());
    let apo = if setup.apo { Apo::new(Some(conf.clone()), Some(install.clone())) } else { Apo::new(None, None) };
    let part = shell::start(
        &studio,
        ShellWorld {
            version: "2.0.0".to_owned(),
            exe: folder.join("runtime").join("AutoEQ Studio.exe"),
            apo,
            devices: Box::new(devices.clone()),
            registry: registry.clone(),
            keys,
            tray: tray.clone(),
            life: life.clone(),
            old_switcher: old.clone(),
        },
    )
    .unwrap_or_else(|e| panic!("the shell couldn't start: {e}"));
    Kit {
        studio,
        part,
        folder,
        conf,
        install,
        old_settings,
        events,
        shell,
        registry,
        devices,
        tray,
        keys: stand_keys,
        life,
        old,
    }
}

impl Kit {
    /// A command of the shell as the page calls it: its answer as JSON, or its error's words.
    pub fn ask(&self, command: &str, args: J) -> Result<J, String> {
        shell::call(&self.studio, command, args).map_err(|e| e.to_string())
    }

    pub fn must(&self, command: &str, args: J) -> J {
        self.ask(command, args).unwrap_or_else(|e| panic!("{command}: {e}"))
    }

    /// A command of Make an EQ's (eq_edit, eq_read_profile …).
    pub fn eq(&self, command: &str, args: J) -> Result<J, String> {
        studio::eq::call(&self.studio, command, args).map_err(|e| e.to_string())
    }

    pub fn sw<R>(&self, f: impl FnOnce(&mut Switcher) -> R) -> R {
        self.part.with_sw(&self.studio, f)
    }

    /// Windows' devices now these, and read again.
    pub fn endpoints(&self, eps: Vec<Endpoint>) {
        self.devices.change(|e| *e = eps);
        self.sw(|sw| sw.refresh(true).unwrap());
    }

    /// Every profile removed, then these made from `text`: (name, [(device key, "on" or "list")]). Ids by name.
    pub fn profiles(&self, specs: &[(&str, &[(&str, &str)])], text: &str) -> Vec<String> {
        let ids: Vec<String> = self.sw(|sw| {
            for pid in sw.profiles().keys().cloned().collect::<Vec<_>>() {
                sw.remove_profile(&pid).unwrap();
            }
            specs
                .iter()
                .map(|(name, _)| {
                    let file =
                        self.folder.join("made").join(format!("{}.txt", files::safe_name(name, "EQ", 80, false)));
                    write(&file, text.as_bytes());
                    sw.import_profile(&file, Some(name)).unwrap()
                })
                .collect()
        });
        // (on first: a device's only profile is switched on whatever was asked)
        for want in ["on", "list"] {
            for ((_, where_), id) in specs.iter().zip(&ids) {
                for (key, how) in where_.iter() {
                    if *how == want {
                        self.sw(|sw| sw.add_to_device(key, id, *how == "on", None, false).unwrap());
                    }
                }
            }
        }
        ids
    }

    /// A profile's file's bytes.
    pub fn raw(&self, pid: &str) -> Vec<u8> {
        std::fs::read(self.file(pid)).unwrap_or_default()
    }

    pub fn file(&self, pid: &str) -> PathBuf {
        let file = self.sw(|sw| sw.profile(pid).map(|p| p.file)).unwrap_or_default();
        self.conf.join("AutoEQ Studio").join("profiles").join(file)
    }

    pub fn switcher_txt(&self) -> String {
        files::read(&self.conf.join("AutoEQ Studio").join("switcher.txt")).unwrap_or_default()
    }

    pub fn active(&self, key: &str) -> Option<String> {
        self.sw(|sw| sw.device_record(key).and_then(|r| r.active))
    }
}

/// Filters of one peak, as the page sends them.
pub fn peak(freq: f64, gain: f64) -> J {
    json!([{ "type": "PK", "freq": freq, "gain": gain, "q": 1.0 }])
}

/// Waits until `done` is true, or `limit` passed (the time factor applies); true when it was.
pub fn until(limit: f64, done: impl Fn() -> bool) -> bool {
    let end = Instant::now() + testkit::seconds(limit);
    while !done() {
        if Instant::now() >= end {
            return false;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    true
}
