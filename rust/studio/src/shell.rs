//! The shell's back end (plan 3.5's R26b; ui\app.py's App without its windows): the one Switcher of the app inside the
//! Studio, its start, the 1.5 s poll, the quit and the restart, what the tray and the hotkeys do, and every command
//! of Devices, Profiles, Settings, Set up, the backups and Use on device (devices.rs, profiles.rs, settings.rs,
//! apo.rs, backup.rs, live.rs), called from the page's JSON by `call`.
//!
//! The Switcher holds settings.json for the whole app (inventory 7 §4: two writers would overwrite each other): every
//! part reaches it through `ShellPart::with_sw`, which then tells the page what changed (the `switcher` event), keeps
//! the tray's icon, tooltip and menu in step (`TrayHook::changed`) and says, in the tray, the EQ of a device that
//! starts playing (SH-TR-14).
//!
//! What only the app has comes in as traits at start (`ShellWorld`): the hotkeys live on the tray's thread (`Keys`),
//! the tray itself (`TrayHook`), the restart (`Life`), EQ Switcher's running copy (`OldSwitcher`); Windows' devices
//! and registry are winsys's (their stand-ins in tests).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError, RwLock, Weak};
use std::time::SystemTime;

use base::pyjson::Value;
use serde::{Deserialize, Serialize};
use switcher::check::{Answer, CheckSig};
use switcher::py::truthy;
use switcher::{Apo, DeviceReader, Switcher, Told, What};
use ts_rs::TS;
use winsys::hotkey::{Hotkeys, Registrar, Which};
use winsys::registry::Registry;

use crate::contract::CmdError;
use crate::eq::{Edit, EditFollower, LiveWrite, ProfileFiles, Studio, lock, site_of};

// ---------------------------------------------------------------- what the app gives the shell

/// The two hotkeys. They are registered on the tray's own thread (winsys's Hotkeys on the tray's window: W1 hands
/// each call there); tests give Hotkeys on a stand-in registrar.
pub trait Keys: Send + Sync {
    /// At start: the saved key registered, nothing saved; a refusal noted for Settings.
    fn start(&self, which: Which, saved: &str);
    /// A new key from Settings: what to save (the new key, or the saved one when Windows refused the new).
    fn change(&self, which: Which, text: &str, saved: &str) -> String;
    /// The poll: a saved key that Windows refused tried again; true when it was taken now and its note went.
    fn retry(&self, which: Which, saved: &str) -> bool;
    /// The note under the key's box in Settings ("" when none).
    fn note(&self, which: Which) -> String;
    /// Both let go (the quit).
    fn release(&self);
}

impl<R: Registrar + Send> Keys for Mutex<Hotkeys<R>> {
    fn start(&self, which: Which, saved: &str) {
        lock(self).start(which, saved);
    }

    fn change(&self, which: Which, text: &str, saved: &str) -> String {
        lock(self).change(which, text, saved)
    }

    fn retry(&self, which: Which, saved: &str) -> bool {
        lock(self).retry(which, saved)
    }

    fn note(&self, which: Which) -> String {
        lock(self).problem(which).to_owned()
    }

    fn release(&self) {
        lock(self).release();
    }
}

/// The tray (winsys's Tray in the app, W1's wiring; a recorder in tests).
pub trait TrayHook: Send + Sync {
    /// After every change of the switcher: the icon, the tooltip and the menu follow (TrayState::of(sw)).
    fn changed(&self, sw: &Switcher);
    /// A notification from the tray icon: its title and its words.
    fn balloon(&self, title: &str, text: &str);
}

/// The app's own life (W1).
pub trait Life: Send + Sync {
    /// The app starts again (after Load a backup, or a new folder for your files): a new copy, then this one quits.
    fn restart(&self);
    /// Listen's sound stopped (before a backup is restored).
    fn stop_sound(&self);
}

/// EQ Switcher, which Timbre replaces: its running copy, asked over its own channel.
pub trait OldSwitcher: Send + Sync {
    fn running(&self) -> bool;
    /// Asked to quit; false when it still runs after 2 s (an older EQ Switcher doesn't know the word).
    fn quit(&self) -> bool;
}

/// EQ Switcher's running copy over its channel "EQSwitcher-<USERNAME>" (winsys's instance part).
pub struct WindowsOldSwitcher;

impl OldSwitcher for WindowsOldSwitcher {
    fn running(&self) -> bool {
        winsys::instance::Channel::eq_switcher().is_ok_and(|c| winsys::instance::eq_switcher_running(&c))
    }

    fn quit(&self) -> bool {
        winsys::instance::Channel::eq_switcher()
            .is_ok_and(|c| winsys::instance::eq_switcher_quit(&c, std::time::Duration::from_secs(2)))
    }
}

/// What the app gives the shell as it starts (after the Studio is made).
pub struct ShellWorld {
    /// The app's version (Settings' version line).
    pub version: String,
    /// This program: Start with Windows' value names it, and the restart starts it again.
    pub exe: PathBuf,
    /// Equalizer APO's folders (base::places' apo_folders: the stand-in folder in tests).
    pub apo: Apo,
    /// Windows' playback devices (winsys's WindowsDevices; switcher's StandIn in tests).
    pub devices: Box<dyn DeviceReader>,
    /// The registry (winsys's: the Run values of Timbre and EQ Switcher; its stand-in in tests).
    pub registry: Arc<dyn Registry>,
    pub keys: Arc<dyn Keys>,
    pub tray: Arc<dyn TrayHook>,
    pub life: Arc<dyn Life>,
    pub old_switcher: Arc<dyn OldSwitcher>,
}

impl ShellWorld {
    /// What the app gives the shell on a real PC, but for the hotkeys, the tray and the app's own life (W1's): APO's
    /// folders as Windows (or the stand-in variables) name them, Windows' playback devices and registry, and EQ
    /// Switcher's channel.
    pub fn on_this_pc(
        places: &base::places::Places,
        system: &dyn base::places::System,
        version: &str,
        exe: &Path,
        keys: Arc<dyn Keys>,
        tray: Arc<dyn TrayHook>,
        life: Arc<dyn Life>,
    ) -> ShellWorld {
        let registry: Arc<dyn Registry> = Arc::new(winsys::registry::Windows);
        let (install, config) = places.apo_folders(system).map_or((None, None), |(i, c)| (Some(i), Some(c)));
        ShellWorld {
            version: version.to_owned(),
            exe: exe.to_path_buf(),
            apo: Apo::new(config, install).named(places.old_name),
            devices: Box::new(winsys::devices::WindowsDevices::new(registry.clone())),
            registry,
            keys,
            tray,
            life,
            old_switcher: Arc::new(WindowsOldSwitcher),
        }
    }
}

// ---------------------------------------------------------------- the shell's state

/// The shell's part of the Studio.
pub struct ShellPart {
    /// The Studio it belongs to (the live edit writes a waiting edit from a timer).
    pub(crate) studio: Weak<Studio>,
    sw: Mutex<Switcher>,
    /// The changes the switcher told since the last look (its one listener keeps them here).
    told: Arc<Mutex<Vec<Told>>>,
    pub(crate) version: String,
    pub(crate) exe: PathBuf,
    pub(crate) registry: Arc<dyn Registry>,
    pub(crate) keys: Arc<dyn Keys>,
    pub(crate) tray: Arc<dyn TrayHook>,
    pub(crate) life: Arc<dyn Life>,
    pub(crate) old_switcher: Arc<dyn OldSwitcher>,
    /// The settings' problem at start, until the main page takes it (said once).
    problem: Mutex<Option<String>>,
    /// Whether this Windows user may write in APO's config folder: a probe file is written and removed to know, so
    /// it is asked only when a window shows and after an APO change (plan 6.2), and kept between.
    pub(crate) writable: Mutex<Option<bool>>,
    /// config.txt's and switcher.txt's last-written times at the last poll.
    times: Mutex<Option<[Option<SystemTime>; 2]>>,
    /// After Load a backup: nothing more is saved before the restart, and the poll stops.
    pub(crate) stopped: AtomicBool,
    /// The APO check's answer for each device, with what it depended on (asked again when that changes).
    pub(crate) checks: Mutex<HashMap<String, (CheckSig, Answer)>>,
    /// One APO check at a time for each device: Check again waits for the one running for it.
    pub(crate) asking: Mutex<HashMap<String, Arc<Mutex<()>>>>,
    pub(crate) live: Mutex<crate::live::LiveState>,
}

/// The Studio's place for the shell: empty until the app starts it.
#[derive(Default)]
struct Slot(RwLock<Option<Arc<ShellPart>>>);

/// The shell, once started.
pub fn shell(s: &Studio) -> Result<Arc<ShellPart>, CmdError> {
    s.part(|_| Slot::default())
        .0
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
        .ok_or_else(|| CmdError::Internal { words: "The switcher isn't started".to_owned() })
}

/// A setting's text ("" when it isn't one).
pub(crate) fn text_of(sw: &Switcher, key: &str) -> String {
    sw.get(key).and_then(Value::as_str).unwrap_or("").to_owned()
}

/// "Show a notification when the EQ changes".
pub(crate) fn notify(sw: &Switcher) -> bool {
    sw.get("notify").is_some_and(truthy)
}

/// When config.txt and Timbre's switcher.txt were last written (none: not there).
fn apo_times(apo: &Apo) -> [Option<SystemTime>; 2] {
    let time = |p: &Path| std::fs::metadata(p).and_then(|m| m.modified()).ok();
    [time(&apo.config_txt()), time(&apo.own().join(switcher::apo::SWITCHER))]
}

impl ShellPart {
    /// Anything done with the switcher: the page told what changed, the tray kept in step, and a device that starts
    /// playing said in the tray (with notifications on, when it has profiles or an EQ on: SH-TR-14).
    pub fn with_sw<R>(&self, s: &Studio, f: impl FnOnce(&mut Switcher) -> R) -> R {
        let mut sw = lock(&self.sw);
        let out = f(&mut sw);
        let told = std::mem::take(&mut *lock(&self.told));
        if !told.is_empty() {
            if told.iter().any(|t| t.what == What::Apo) {
                *lock(&self.writable) = None;
            }
            for t in &told {
                emit(s, "switcher", &SwitcherChange::from(t));
            }
            self.tray.changed(&sw);
            if told.iter().any(|t| t.playing_changed == Some(true)) && notify(&sw) {
                let speak = match sw.playing() {
                    (Some(key), Some(rec)) => {
                        let has = |k: &str| rec.get(k).is_some_and(truthy);
                        (has("profiles") || has("active")).then(|| winsys::tray::menu::eq_notice(&sw, key)).flatten()
                    }
                    _ => None,
                };
                if let Some(n) = speak {
                    self.tray.balloon(&n.title, &n.text);
                }
            }
        }
        out
    }

    /// Whether the settings had a problem at start that the page hasn't said yet.
    pub fn has_problem(&self) -> bool {
        lock(&self.problem).as_ref().is_some_and(|p| !p.is_empty())
    }

    /// The settings' problem at start, once ("" afterwards).
    pub fn take_problem(&self) -> Option<String> {
        lock(&self.problem).take().filter(|p| !p.is_empty())
    }
}

/// The `switcher` event: what changed (devices, profiles, active, settings, apo), and the switcher's info of it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
pub struct SwitcherChange {
    pub what: What,
    /// Devices: another device plays now.
    pub playing_changed: Option<bool>,
    /// Active: the device whose EQ changed.
    pub key: Option<String>,
    /// Apo: why switcher.txt couldn't be written.
    pub error: Option<String>,
}

impl From<&Told> for SwitcherChange {
    fn from(t: &Told) -> SwitcherChange {
        SwitcherChange { what: t.what, playing_changed: t.playing_changed, key: t.key.clone(), error: t.error.clone() }
    }
}

/// An event for the page (plan 2.9).
pub(crate) fn emit<T: Serialize>(s: &Studio, event: &str, payload: &T) {
    if let Ok(p) = serde_json::to_value(payload) {
        s.emit.emit(event, p);
    }
}

/// The `hotkey-note` event: a hotkey's note in Settings changed (a refused key, or one freed at a poll).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct HotkeyNote {
    pub which: Hotkey,
    pub note: String,
}

/// The two hotkeys, as the page names them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum Hotkey {
    /// "Next EQ of the active device".
    Next,
    /// "EQ off and on, to compare".
    Onoff,
}

impl Hotkey {
    pub fn which(self) -> Which {
        match self {
            Hotkey::Next => Which::Next,
            Hotkey::Onoff => Which::OnOff,
        }
    }

    pub fn of(which: Which) -> Hotkey {
        match which {
            Which::Next => Hotkey::Next,
            Which::OnOff => Hotkey::Onoff,
        }
    }
}

// ---------------------------------------------------------------- the start, the poll, the quit

/// The shell's start (ui\app.py's App.__init__): the switcher made from settings.json (its error is a failed start);
/// at the very first start (no settings.json) the simple form of the app (Settings › Features) saved at once and EQ
/// Switcher's profiles and choices brought over (with APO found); Offline as saved; switcher.txt written again as
/// the settings say (not when they couldn't be read: every EQ would go off), and their problem kept to be said once
/// (notices_take); Start with Windows brought up to date; both hotkeys registered without saving; the tray's state.
pub fn start(s: &Arc<Studio>, world: ShellWorld) -> Result<Arc<ShellPart>, String> {
    let places = &s.places;
    let mut sw = Switcher::new(&places.settings, world.apo, world.devices).map_err(|e| e.to_string())?;
    sw.set_clock(s.clock.clone());
    let told = Arc::new(Mutex::new(Vec::new()));
    let kept = told.clone();
    sw.on_change(move |t| lock(&kept).push(t.clone()));
    if sw.is_first_start() {
        if let Err(e) = sw.first_start() {
            base::log::say(&format!("The first start's settings couldn't be saved: {e}"));
        }
        sw.bring_over_at_start(&places.eq_switcher_settings);
    }
    s.lists.net().set_offline(sw.get("offline").is_some_and(truthy));
    let problem = sw.problem().to_owned();
    if !problem.is_empty() {
        base::log::say(&problem);
    }
    sw.apply_at_start();
    if let Err(e) = winsys::autostart::refresh(&*world.registry, &world.exe) {
        base::log::say(&format!("Start with Windows couldn't be brought up to date: {e}"));
    }
    let saved: Vec<(Which, String)> = Which::BOTH.iter().map(|w| (*w, text_of(&sw, w.setting()))).collect();
    let part = Arc::new(ShellPart {
        studio: Arc::downgrade(s),
        sw: Mutex::new(sw),
        told,
        version: world.version,
        exe: world.exe,
        registry: world.registry,
        keys: world.keys,
        tray: world.tray,
        life: world.life,
        old_switcher: world.old_switcher,
        problem: Mutex::new(Some(problem)),
        writable: Mutex::new(None),
        times: Mutex::new(None),
        stopped: AtomicBool::new(false),
        checks: Mutex::new(HashMap::new()),
        asking: Mutex::new(HashMap::new()),
        live: Mutex::new(crate::live::LiveState::default()),
    });
    for (which, key) in &saved {
        part.keys.start(*which, key);
    }
    part.with_sw(s, |sw| {
        *lock(&part.times) = Some(apo_times(sw.apo()));
        part.tray.changed(sw);
    });
    *s.part(|_| Slot::default()).0.write().unwrap_or_else(PoisonError::into_inner) = Some(part.clone());
    s.set_profile_files(part.clone());
    s.follow_edits(Arc::new(LiveFollower));
    Ok(part)
}

/// The 1.5 s poll (ui\app.py's poll, on the app's poll thread): Windows' devices and the device playing read again
/// (plugged in or out, another one playing: the page, the tray and the menu follow); a saved hotkey that Windows
/// refused tried again (its note goes when it is free); config.txt or switcher.txt changed by anyone (APO's state,
/// the banner, the check line): the page told ("apo"). Nothing after Load a backup.
pub fn poll(s: &Studio) {
    let Ok(part) = shell(s) else { return };
    let saved = part.with_sw(s, |sw| {
        // (asked with the switcher in hand: a restore holds it, and a poll that waited for it must do nothing)
        if part.stopped.load(Ordering::SeqCst) {
            return None;
        }
        if let Err(e) = sw.refresh(false) {
            base::log::say(&format!("The devices couldn't be read again: {e}"));
        }
        Some(Which::BOTH.map(|w| text_of(sw, w.setting())))
    });
    let Some(saved) = saved else { return };
    for (which, key) in Which::BOTH.iter().zip(&saved) {
        if part.keys.retry(*which, key) {
            emit(s, "hotkey-note", &HotkeyNote { which: Hotkey::of(*which), note: String::new() });
        }
    }
    let now = part.with_sw(s, |sw| apo_times(sw.apo()));
    let changed = {
        let mut times = lock(&part.times);
        let changed = times.is_some_and(|was| was != now);
        *times = Some(now);
        changed
    };
    if changed {
        *lock(&part.writable) = None;
        emit(s, "switcher", &SwitcherChange::from(&Told::new(What::Apo)));
        // (whether the EQ can play is in the tray too)
        part.with_sw(s, |sw| part.tray.changed(sw));
    }
}

/// The quit (Exit Timbre, the installer's "quit": ui\app.py's quit): a device's EQ off for now back on in APO's
/// file (nothing written after Load a backup), both hotkeys let go. The app then takes the tray's icon away and ends.
pub fn quit(s: &Studio) {
    let Ok(part) = shell(s) else { return };
    // (an edit of the EQ shown still waiting for its turn)
    crate::live::flush(s, &part, &mut lock(&part.live));
    part.with_sw(s, Switcher::compare_end);
    part.keys.release();
}

/// The app started again (after Load a backup or a new folder for your files: the page's box said so first).
pub fn restart(s: &Studio) {
    if let Ok(part) = shell(s) {
        part.life.restart();
    }
}

// ---------------------------------------------------------------- the tray and the hotkeys

/// The tray menu's choice of an EQ for a device (its profile, or none: Off): set at once, ending its EQ off for now; a
/// notification says the new EQ (notifications on). A device or profile gone meanwhile is left alone.
pub fn tray_choose(s: &Studio, device: &str, profile: Option<&str>) {
    let Ok(part) = shell(s) else { return };
    part.with_sw(s, |sw| {
        let changed = sw.set_active(device, profile).unwrap_or_else(|e| {
            base::log::say(&format!("The EQ chosen in the tray couldn't be saved: {e}"));
            false
        });
        if changed
            && notify(sw)
            && let Some(n) = winsys::tray::menu::eq_notice(sw, device)
        {
            part.tray.balloon(&n.title, &n.text);
        }
    });
}

/// The hotkey "Next EQ of the active device" (ui\app.py's on_hotkey): the playing device's next profile, after the
/// last one Off, then the first again; its EQ line in a notification (notifications on). Nothing plays: nothing. A
/// device with no profiles always says how to give it one.
pub fn hotkey_next(s: &Studio) {
    let Ok(part) = shell(s) else { return };
    part.with_sw(s, |sw| {
        let (Some(key), Some(rec)) = sw.playing() else { return };
        let (key, title) = (key.to_owned(), switcher::shown(Some(rec)));
        if !rec.get("profiles").is_some_and(truthy) {
            part.tray.balloon(&title, switcher::compare::NO_PROFILES);
            return;
        }
        if let Err(e) = sw.cycle(Some(&key)) {
            base::log::say(&format!("The next EQ couldn't be saved: {e}"));
        }
        if notify(sw)
            && let Some(n) = winsys::tray::menu::eq_notice(sw, &key)
        {
            part.tray.balloon(&n.title, &n.text);
        }
    });
}

/// The hotkey "EQ off and on, to compare", and the tray's "EQ off, to compare" (ui\app.py's on_onoff): the playing
/// device's EQ off for now, or back on; what it did in a notification (its errors and "no profiles" always).
pub fn hotkey_onoff(s: &Studio) {
    let Ok(part) = shell(s) else { return };
    part.with_sw(s, |sw| {
        if let Some(n) = sw.on_onoff() {
            part.tray.balloon(&n.title, &n.text);
        }
    });
}

/// The tray's state now (its first drawing; after that TrayHook::changed brings each new one).
pub fn tray_state(s: &Studio) -> Option<winsys::tray::menu::TrayState> {
    let part = shell(s).ok()?;
    Some(part.with_sw(s, |sw| winsys::tray::menu::TrayState::of(sw)))
}

/// The words to say once in the main page's box titled "Timbre" (notices_take, for W1): files set aside since
/// the last look, and the settings' problem at start.
pub fn notices_take(s: &Studio) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(problem) = shell(s).ok().and_then(|p| p.take_problem()) {
        out.push(problem);
    }
    out.extend(s.notices_take());
    out
}

// ---------------------------------------------------------------- what the Studio asks of the switcher

impl ProfileFiles for ShellPart {
    /// A profile's name and file for Make an EQ's EQ by hand (eq_read_profile): its file as it is now is what an EQ
    /// begun from it started from (the live edit's Undo changes of a profile opened twice).
    fn profile_file(&self, id: &str) -> Option<(String, PathBuf)> {
        let (name, path) = {
            let sw = lock(&self.sw);
            let p = sw.profile(id)?;
            (p.name, sw.apo().profiles().join(p.file))
        };
        // (read at the Sample rate in Settings, as the page's EQ is: a width in octaves gives another Q at another rate)
        let rate = self.studio.upgrade().and_then(|s| s.load_settings().ok()).map(|cfg| site_of(&cfg).sample_rate);
        lock(&self.live).opened(id, std::fs::read(&path).ok(), rate.unwrap_or(eqtext::FS));
        Some((name, path))
    }
}

/// The live edit of an applied EQ, as a follower of Make an EQ's edits (live.rs).
struct LiveFollower;

impl EditFollower for LiveFollower {
    fn edited(&self, studio: &Studio, edit: &Edit) -> Option<LiveWrite> {
        let part = shell(studio).ok()?;
        crate::live::edited(studio, &part, edit)
    }
}

// ---------------------------------------------------------------- every command of the shell from the page's JSON

/// A request's JSON as an argument (a body that isn't an object is read as an empty one; a part of the wrong kind
/// is left for the command to say).
pub(crate) fn read<T: serde::de::DeserializeOwned + Default>(args: serde_json::Value) -> T {
    let args = if args.is_object() { args } else { serde_json::Value::Object(serde_json::Map::new()) };
    serde_json::from_value(args).unwrap_or_default()
}

fn answer<T: Serialize>(r: Result<T, CmdError>) -> Result<serde_json::Value, CmdError> {
    r.and_then(|v| serde_json::to_value(v).map_err(|e| CmdError::Internal { words: e.to_string() }))
}

/// Any command of the shell (Devices, Profiles, Settings, Set up, backups, Use on device and the live edit, and the
/// shell's own state), from the page's JSON to its answer's. A fault of the code is an internal error with its words
/// (logged), never a promise that never ends (plan 2.1).
pub fn call(s: &Studio, command: &str, args: serde_json::Value) -> Result<serde_json::Value, CmdError> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| dispatch(s, command, args))).unwrap_or_else(|fault| {
        let said = crate::eq::fault_words(&*fault);
        base::log::say(&format!("{command}: {said}"));
        Err(CmdError::Internal { words: format!("{said}. {}", s.check_log()) })
    })
}

fn dispatch(s: &Studio, command: &str, a: serde_json::Value) -> Result<serde_json::Value, CmdError> {
    use crate::{apo as ap, backup as bk, devices as dv, live as lv, profiles as pr, settings as st};
    match command {
        "app_state" => answer(st::app_state(s, read(a))),
        "app_set_ui" => answer(st::app_set_ui(s, read(a))),
        "app_set_offline" => answer(st::app_set_offline(s, read(a))),
        "app_set_notify" => answer(st::app_set_notify(s, read(a))),
        "app_set_autostart" => answer(st::app_set_autostart(s, read(a))),
        "app_set_hotkey" => answer(st::app_set_hotkey(s, read(a))),
        "sw_set_matched" => answer(st::sw_set_matched(s, read(a))),
        "files_folder_check" => answer(st::files_folder_check(s, read(a))),
        "files_folder_count" => answer(st::files_folder_count(s, read(a))),
        "files_folder_change" => answer(st::files_folder_change(s, read(a))),
        "files_open_folder" => answer(st::files_open_folder(s)),
        "features_set" => answer(st::features_set(s, read(a))),
        "app_restart" => answer(st::app_restart(s)),
        "open_url" => answer(st::open_url(s, read(a))),
        "notices_take" => answer(Ok(notices_take(s))),
        "sw_devices" => answer(dv::sw_devices(s, read(a))),
        "sw_set_active" => answer(dv::sw_set_active(s, read(a))),
        "sw_rename_device" => answer(dv::sw_rename_device(s, read(a))),
        "sw_remove_device" => answer(dv::sw_remove_device(s, read(a))),
        "sw_restore_device" => answer(dv::sw_restore_device(s, read(a))),
        "sw_add_to_device" => answer(dv::sw_add_to_device(s, read(a))),
        "sw_remove_from_device" => answer(dv::sw_remove_from_device(s, read(a))),
        "sw_check" => answer(dv::sw_check(s, read(a))),
        "sw_compare_toggle" => answer(dv::sw_compare_toggle(s)),
        "sw_compare_off" => answer(dv::sw_compare_off(s, read(a))),
        "sw_profiles" => answer(pr::sw_profiles(s)),
        "sw_import_profiles" => answer(pr::sw_import_profiles(s, read(a))),
        "sw_rename_profile" => answer(pr::sw_rename_profile(s, read(a))),
        "sw_delete_profile" => answer(pr::sw_delete_profile(s, read(a))),
        "apo_setup_info" => answer(ap::apo_setup_info(s)),
        "apo_add" => answer(ap::apo_add(s, read(a))),
        "apo_remove" => answer(ap::apo_remove(s)),
        "apo_open" => answer(ap::apo_open(s, read(a))),
        "backup_save" => answer(bk::backup_save(s, read(a))),
        "backup_read" => answer(bk::backup_read(s, read(a))),
        "backup_restore" => answer(bk::backup_restore(s, read(a))),
        "eq_use_menu" => answer(lv::eq_use_menu(s, read(a))),
        "eq_use_on_device" => answer(lv::eq_use_on_device(s, read(a))),
        "eq_update_profile" => answer(lv::eq_update_profile(s, read(a))),
        "eq_restore_profile" => answer(lv::eq_restore_profile(s, read(a))),
        "eq_live_undo" => answer(lv::eq_live_undo(s, read(a))),
        _ => Err(crate::eq::words(format!("Unknown {command}"))),
    }
}

/// The commands `call` knows.
pub const CALLED: &[&str] = &[
    "app_state",
    "app_set_ui",
    "app_set_offline",
    "app_set_notify",
    "app_set_autostart",
    "app_set_hotkey",
    "sw_set_matched",
    "files_folder_check",
    "files_folder_count",
    "files_folder_change",
    "files_open_folder",
    "features_set",
    "app_restart",
    "open_url",
    "notices_take",
    "sw_devices",
    "sw_set_active",
    "sw_rename_device",
    "sw_remove_device",
    "sw_restore_device",
    "sw_add_to_device",
    "sw_remove_from_device",
    "sw_check",
    "sw_compare_toggle",
    "sw_compare_off",
    "sw_profiles",
    "sw_import_profiles",
    "sw_rename_profile",
    "sw_delete_profile",
    "apo_setup_info",
    "apo_add",
    "apo_remove",
    "apo_open",
    "backup_save",
    "backup_read",
    "backup_restore",
    "eq_use_menu",
    "eq_use_on_device",
    "eq_update_profile",
    "eq_restore_profile",
    "eq_live_undo",
];
