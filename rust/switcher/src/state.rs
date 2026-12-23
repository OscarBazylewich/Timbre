//! The Switcher (app\switcher\core.py): what AutoEQ Studio knows and does without any window: your profiles, the
//! devices and the profiles each one has, the one switched on for each, and keeping APO's switcher.txt in step with
//! them. One Switcher holds settings.json for the whole app (inventory 7 §4: two writers would overwrite each other).
//!
//! A device is remembered once seen, so its EQ is in switcher.txt even while it's not plugged in: plugging it in then
//! switches by itself, with or without AutoEQ Studio running. A device's record is never forgotten by itself; only
//! Remove takes it away.
//!
//! A start removes OLD_TRIAL_FILE, an EQ tried for a few minutes by a version before 1.7.16, once switcher.txt is
//! written without it.
//!
//! Every "off" is level-matched while "Match loudness when EQ is off" is on (onoff_matched; the owner, 2026-12-06):
//! a device switched off plays a pre-amp alone at the loudness of the EQ it had on last (off_level), in its part of
//! switcher.txt. Without the setting, or with no such EQ among its profiles, "off" is nothing at all.
//!
//! A device's profiles at the same loudness ("Match loudness of a device's profiles", profiles_matched, off at first;
//! the owner, 2026-12-01): the device's part of switcher.txt gets a pre-amp before its profile that turns it down to
//! the loudness of the device's quietest profile (profile_cut). Never up: nothing can clip for it. The profiles' own
//! files stay as they are.
//!
//! EQ off for now, to compare (the on/off hotkey) is `compare`: the toggle itself is compare.rs's; here it is read
//! (sections) and ended by any other choice for the device (set_active, remove_from_device).
//!
//! Listeners are told after every change, with what changed (`Told`): devices (plugged in or out, another one
//! playing), profiles, active (an EQ switched), settings, apo.

use std::hash::{BuildHasher, RandomState};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering as Atomic};

use base::clock::{Clock, SystemClock};
use base::files;
use base::log;
use base::pyjson::{Dict, Value};
use base::words::{self, NaturalKey};
use eqtext::{Level, LevelCache};
use serde::Serialize;
use ts_rs::TS;

use crate::apo::{Apo, OLD_TRIAL_FILE, Section};
use crate::devices::{Device, DeviceReader};
use crate::py::{self, Call, py_str, truthy};
use crate::settings;

/// The file in profiles\ that the on/off hotkey's level-matched "off" plays: a pre-amp alone.
pub const COMPARE_FILE: &str = "_compare.txt";

/// What changed, for the listeners (the page's "switcher" event).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum What {
    /// A device plugged in or out, another one playing, one removed or renamed.
    Devices,
    Profiles,
    /// An EQ switched, a profile added to or taken off a device, off for now.
    Active,
    Settings,
    /// Set up, Remove, or switcher.txt not written (with the error).
    Apo,
}

/// One change told to the listeners.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct Told {
    pub what: What,
    /// Devices: whether another device plays now (none when not said).
    pub playing_changed: Option<bool>,
    /// Active: the device.
    pub key: Option<String>,
    /// Apo: why switcher.txt couldn't be written.
    pub error: Option<String>,
}

impl Told {
    pub fn new(what: What) -> Told {
        Told { what, playing_changed: None, key: None, error: None }
    }

    pub fn devices(playing_changed: bool) -> Told {
        Told { playing_changed: Some(playing_changed), ..Told::new(What::Devices) }
    }

    pub fn active(key: &str) -> Told {
        Told { key: Some(key.to_owned()), ..Told::new(What::Active) }
    }

    pub fn apo_error(error: String) -> Told {
        Told { error: Some(error), ..Told::new(What::Apo) }
    }
}

/// A device's EQ off for now, to compare (never saved).
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct Compare {
    pub key: String,
    /// Level-matched: the device plays COMPARE_FILE, a pre-amp alone; else no EQ at all.
    pub matched: bool,
    /// The pre-amp, in dB (0 or less), when level-matched.
    pub db: Option<f64>,
    /// The EQ plays louder than none: no pre-amp ("off" is never turned up).
    pub louder: bool,
    /// The EQ's loudness took in all of it.
    pub complete: bool,
}

/// How a device that is off plays while "Match loudness when EQ is off" is on.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct OffLevel {
    /// The pre-amp, in dB (0 or less).
    pub db: f64,
    /// The EQ it had on last plays louder than none: no pre-amp ("off" is never turned up).
    pub louder: bool,
    pub complete: bool,
    /// The name of the EQ it had on last.
    pub name: String,
}

/// A device's record, as the screens read it.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct DeviceRecord {
    pub key: String,
    /// Windows' name: "Headset (EarPods)".
    pub label: String,
    /// Yours, if you gave one.
    pub nickname: Option<String>,
    /// Every endpoint id seen for it.
    pub guids: Vec<String>,
    /// Its profiles, in the hotkey's order.
    pub profiles: Vec<String>,
    pub active: Option<String>,
    /// The EQ it had on before it was switched off.
    pub last: Option<String>,
}

/// The name to show for a device record: yours, or Windows'.
pub fn shown(rec: Option<&Dict>) -> String {
    let Some(rec) = rec.filter(|r| !r.is_empty()) else { return String::new() };
    match rec.get("nickname").filter(|n| truthy(n)).or(rec.get("label")) {
        Some(v) => py_str(v),
        None => String::new(),
    }
}

/// A device's place in the lists of devices from the name shown and whether it is connected: connected ones first,
/// then A to Z, case and runs of spaces ignored, numbers as numbers.
pub fn sort_key(shown_name: &str, connected: bool) -> (bool, NaturalKey) {
    (!connected, NaturalKey::whole_numbers(shown_name))
}

/// A text of a record ("label", "active", a profile's "file"…), when it is one.
pub(crate) fn text_of<'a>(rec: &'a Dict, key: &str) -> Option<&'a str> {
    rec.get(key).and_then(Value::as_str)
}

/// The texts of a record's list ("profiles", "guids"), in their order.
pub(crate) fn texts_of(rec: &Dict, key: &str) -> Vec<String> {
    rec.get(key)
        .and_then(Value::as_list)
        .map_or_else(Vec::new, |l| l.iter().filter_map(Value::as_str).map(str::to_owned).collect())
}

/// A record's list, made a list if it isn't one.
pub(crate) fn list_mut<'a>(rec: &'a mut Dict, key: &str) -> &'a mut Vec<Value> {
    let entry = rec.entry(key.to_owned()).or_insert_with(|| Value::List(Vec::new()));
    if !matches!(entry, Value::List(_)) {
        *entry = Value::List(Vec::new());
    }
    match entry {
        Value::List(l) => l,
        _ => unreachable!("made a list just above"),
    }
}

/// A new profile id: 10 random hex characters (uuid4().hex[:10] in 1.7.17).
fn random_id() -> String {
    static COUNT: AtomicU64 = AtomicU64::new(0);
    let n = RandomState::new().hash_one(COUNT.fetch_add(1, Atomic::Relaxed));
    format!("{:010x}", n >> 24)
}

/// Round to one decimal as Python's round(x, 1).
pub(crate) fn round1(x: f64) -> f64 {
    eqtext::py::round(x, 1)
}

/// min(0.0, x) as Python gives it: 0.0 unless x is below it.
pub(crate) fn at_most_zero(x: f64) -> f64 {
    if x < 0.0 { x } else { 0.0 }
}

/// What a listener is: told of each change as it happens.
pub type Listener = Box<dyn FnMut(&Told) + Send>;

pub struct Switcher {
    pub(crate) path: PathBuf,
    pub(crate) apo: Apo,
    pub(crate) reader: Box<dyn DeviceReader>,
    /// settings.json's keys and values, in its order.
    pub(crate) s: Dict,
    pub(crate) problem: String,
    pub(crate) read_only: bool,
    pub(crate) hold: bool,
    pub(crate) first_start: bool,
    /// The devices Windows lists now (not those you removed while Windows still lists them).
    pub(crate) devices: Vec<Device>,
    pub(crate) playing_key: Option<String>,
    pub(crate) listeners: Vec<Listener>,
    pub(crate) compare: Option<Compare>,
    /// Each profile file's loudness, measured again only when it changed: switcher.txt is written at every change of
    /// any device.
    pub(crate) levels: LevelCache,
    pub(crate) clock: Arc<dyn Clock>,
    pub(crate) new_id: Box<dyn FnMut() -> String + Send>,
}

impl Switcher {
    /// The switcher of this settings file and APO's folders, reading Windows' devices through `reader`: the settings
    /// read and checked, the devices read (new ones remembered: the settings saved and switcher.txt written then), and
    /// an older version's trial file removed once switcher.txt is written without it. An error: the settings couldn't
    /// be saved after a new device was seen.
    pub fn new(path: &Path, apo: Apo, reader: Box<dyn DeviceReader>) -> io::Result<Switcher> {
        let loaded = settings::load(path);
        let mut sw = Switcher {
            path: path.to_path_buf(),
            apo,
            reader,
            s: loaded.s,
            problem: loaded.problem,
            read_only: loaded.read_only,
            hold: loaded.hold,
            first_start: !loaded.existed,
            devices: Vec::new(),
            playing_key: None,
            listeners: Vec::new(),
            compare: None,
            levels: LevelCache::new(),
            clock: Arc::new(SystemClock),
            new_id: Box::new(random_id),
        };
        sw.refresh(true)?;
        let old = sw.apo.profiles().join(OLD_TRIAL_FILE);
        let mine = sw
            .profiles()
            .values()
            .filter_map(Value::as_dict)
            .any(|p| text_of(p, "file").is_some_and(|f| words::lower(f) == OLD_TRIAL_FILE));
        // (a file of older versions, unless a profile of yours has that name: it goes once APO's file is written
        // without it. Not written (the settings read-only, or the same text there already): it stays)
        if old.is_file() && !sw.hold && !mine && sw.apply(false) {
            let _ = files::remove_file(&old);
        }
        Ok(sw)
    }

    /// The clock for a profile's "added" (a fixed one in tests).
    pub fn set_clock(&mut self, clock: Arc<dyn Clock>) {
        self.clock = clock;
    }

    /// Where new profile ids come from (counted ones in tests, to compare with 1.7.17's recorded ids).
    pub fn set_ids(&mut self, ids: Box<dyn FnMut() -> String + Send>) {
        self.new_id = ids;
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn apo(&self) -> &Apo {
        &self.apo
    }

    /// The words to say once at start: a settings file that couldn't be read ("" when none).
    pub fn problem(&self) -> &str {
        &self.problem
    }

    /// Another program held the settings file at start: nothing is saved, and nothing of APO's changed, until the next
    /// start (changes still happen in memory, as in 1.7.17).
    pub fn read_only(&self) -> bool {
        self.read_only
    }

    /// The settings were damaged and set aside at start: switcher.txt isn't written by itself until you change
    /// something.
    pub fn hold(&self) -> bool {
        self.hold
    }

    /// Nothing saved and nothing of APO's changed from now on (read-only until the next start): after Load a backup,
    /// so that the app, as it quits for its restart, writes nothing over the files just restored.
    pub fn stop_writing(&mut self) {
        self.read_only = true;
    }

    /// There was no settings.json before this start.
    pub fn is_first_start(&self) -> bool {
        self.first_start
    }

    /// The settings, every key, in their order.
    pub fn settings(&self) -> &Dict {
        &self.s
    }

    /// The settings to change: for the keys of other parts (the switcher's own change through its own calls, which
    /// save, write switcher.txt and tell the listeners). Saved by `save`.
    pub fn settings_mut(&mut self) -> &mut Dict {
        &mut self.s
    }

    /// A setting's value (none when it isn't there).
    pub fn get(&self, key: &str) -> Option<&Value> {
        self.s.get(key)
    }

    pub fn devices(&self) -> &[Device] {
        &self.devices
    }

    pub fn playing_key(&self) -> Option<&str> {
        self.playing_key.as_deref()
    }

    /// A device's EQ off for now, if one is.
    pub fn compare(&self) -> Option<&Compare> {
        self.compare.as_ref()
    }

    /// A listener, told after every change.
    pub fn on_change(&mut self, listener: impl FnMut(&Told) + Send + 'static) {
        self.listeners.push(Box::new(listener));
    }

    pub(crate) fn tell(&mut self, told: Told) {
        for listener in &mut self.listeners {
            listener(&told);
        }
    }

    // ---------------------------------------------------------------- settings

    /// The whole settings file, in one step: JSON with an indent of 1 (non-ASCII as \u escapes, Windows' line ends,
    /// as 1.7.17 wrote it). Nothing while read-only.
    pub fn save(&self) -> io::Result<()> {
        if self.read_only {
            return Ok(());
        }
        files::write_json(&self.path, &Value::Dict(self.s.clone()), Some(1))
            .map_err(py::worded(Call::Windows, &self.path))
    }

    /// A setting changed and saved; the listeners told, unless `tell` is false (a setting nothing shows: the page,
    /// make_way, live_graph…, whose telling made the window draw every screen again at each tab's click).
    pub fn set(&mut self, key: &str, value: Value, tell: bool) -> io::Result<()> {
        self.s.insert(key.to_owned(), value);
        self.save()?;
        if tell {
            self.tell(Told::new(What::Settings));
        }
        Ok(())
    }

    /// A first start (no settings.json before): the app shows its simple form (Settings › Features), saved at once, as
    /// nothing else may save before the app closes. Settings that have a selection of features keep it.
    pub fn first_start(&mut self) -> io::Result<()> {
        if !self.s.contains_key("features") {
            let mut features = Dict::new();
            features.insert("mode".to_owned(), Value::from("simple"));
            features.insert("on".to_owned(), Value::List(Vec::new()));
            features.insert("defaults".to_owned(), Value::Bool(true));
            self.s.insert("features".to_owned(), Value::Dict(features));
        }
        self.save()
    }

    /// Read-only (the settings file held by another program): nothing of APO's is changed either (Set up and imports
    /// too).
    pub(crate) fn require_writable(&self) -> io::Result<()> {
        if !self.read_only {
            return Ok(());
        }
        let words = if self.problem.is_empty() { "Couldn't read settings" } else { self.problem.as_str() };
        Err(io::Error::other(words.to_owned()))
    }

    // ---------------------------------------------------------------- devices

    /// The device records, in their order (switcher.txt's).
    pub(crate) fn device_records(&self) -> Option<&Dict> {
        self.s.get("devices").and_then(Value::as_dict)
    }

    pub(crate) fn device_records_mut(&mut self) -> &mut Dict {
        let entry = self.s.entry("devices".to_owned()).or_insert_with(|| Value::Dict(Dict::new()));
        if !matches!(entry, Value::Dict(_)) {
            *entry = Value::Dict(Dict::new());
        }
        match entry {
            Value::Dict(d) => d,
            _ => unreachable!("made a record list just above"),
        }
    }

    /// The keys of the devices you removed while Windows still lists them.
    pub(crate) fn hidden_devices(&self) -> Vec<String> {
        self.s
            .get("hidden_devices")
            .and_then(Value::as_list)
            .map_or_else(Vec::new, |l| l.iter().filter_map(Value::as_str).map(str::to_owned).collect())
    }

    /// Read the devices again: new ones are remembered, endpoints seen are added to their device, a label follows
    /// Windows'; if any of that changed, the settings are saved and switcher.txt written. The listeners are told when
    /// something they show changed (returned too): a device's connected or APO state, or the device playing. A device
    /// that you removed (hidden_devices) stays out while it is not connected; connected again, it is a new device; no
    /// longer in Windows' list, its key goes from hidden_devices (as does a key that has a record again).
    pub fn refresh(&mut self, quiet: bool) -> io::Result<bool> {
        let found = crate::devices::group(&self.reader.endpoints());
        let before_hidden = self.hidden_devices();
        let records: Vec<String> = self.device_records().map_or_else(Vec::new, |d| d.keys().cloned().collect());
        let hidden: Vec<String> = before_hidden
            .iter()
            .filter(|k| !records.contains(k) && found.iter().any(|d| d.key == **k && !d.connected()))
            .cloned()
            .collect();
        let mut changed_settings = self.s.get("hidden_devices") != Some(&texts(&hidden));
        self.s.insert("hidden_devices".to_owned(), texts(&hidden));
        let found: Vec<Device> = found.into_iter().filter(|d| !hidden.contains(&d.key)).collect();
        let playing = self.reader.playing().filter(|p| !p.is_empty());
        let key = found.iter().find(|d| playing.as_ref().is_some_and(|p| d.guids().contains(p))).map(|d| d.key.clone());
        let before = (self.states(&self.devices), self.playing_key.clone());
        let records = self.device_records_mut();
        for d in &found {
            let rec = records.entry(d.key.clone()).or_insert_with(|| {
                let mut rec = Dict::new();
                rec.insert("label".to_owned(), Value::Str(d.label()));
                rec.insert("guids".to_owned(), Value::List(Vec::new()));
                rec.insert("profiles".to_owned(), Value::List(Vec::new()));
                rec.insert("active".to_owned(), Value::Null);
                Value::Dict(rec)
            });
            let Value::Dict(rec) = rec else { continue };
            let seen = texts_of(rec, "guids");
            let new: Vec<Value> = d.guids().into_iter().filter(|g| !seen.contains(g)).map(Value::Str).collect();
            if !new.is_empty() || text_of(rec, "label") != Some(d.label().as_str()) {
                list_mut(rec, "guids").extend(new);
                rec.insert("label".to_owned(), Value::Str(d.label()));
                changed_settings = true;
            }
        }
        let now = (self.states(&found), key.clone());
        self.devices = found;
        let old_key = std::mem::replace(&mut self.playing_key, key.clone());
        if changed_settings {
            self.save()?;
            self.apply(true);
        }
        let changed = before != now;
        if changed && !quiet {
            self.tell(Told::devices(old_key != key));
        }
        Ok(changed)
    }

    fn states(&self, devices: &[Device]) -> Vec<(String, bool, bool)> {
        devices.iter().map(|d| (d.key.clone(), d.connected(), d.apo())).collect()
    }

    /// A device Windows lists now.
    pub fn device(&self, key: &str) -> Option<&Device> {
        self.devices.iter().find(|d| d.key == key)
    }

    /// A device's place in the lists of devices (Devices, Use on device): connected ones first, then A to Z by the
    /// name shown, your name for it or Windows' (numbers as numbers: UI-RULES.md 22).
    pub fn device_sort_key(&self, key: &str) -> (bool, NaturalKey) {
        let connected = self.device(key).is_some_and(Device::connected);
        let name = match self.record(key).filter(|r| !r.is_empty()) {
            Some(rec) => shown(Some(rec)),
            None => key.to_owned(),
        };
        sort_key(&name, connected)
    }

    /// A device's record in the settings.
    pub fn record(&self, key: &str) -> Option<&Dict> {
        self.device_records()?.get(key).and_then(Value::as_dict)
    }

    pub(crate) fn record_mut(&mut self, key: &str) -> Option<&mut Dict> {
        match self.s.get_mut("devices")? {
            Value::Dict(records) => match records.get_mut(key)? {
                Value::Dict(d) => Some(d),
                _ => None,
            },
            _ => None,
        }
    }

    /// A device's record, as the screens read it.
    pub fn device_record(&self, key: &str) -> Option<DeviceRecord> {
        let rec = self.record(key)?;
        Some(DeviceRecord {
            key: key.to_owned(),
            label: rec.get("label").map(py_str).unwrap_or_default(),
            nickname: text_of(rec, "nickname").map(str::to_owned),
            guids: texts_of(rec, "guids"),
            profiles: texts_of(rec, "profiles"),
            active: text_of(rec, "active").map(str::to_owned),
            last: text_of(rec, "last").map(str::to_owned),
        })
    }

    /// The keys of the lists of devices (Devices, Use on device and its Guide picture: one list for all, so a device
    /// is in each or in none): each device that Windows lists (not one that you removed), and each one that Windows
    /// doesn't list but that has profiles, in the order of device_sort_key.
    pub fn listed(&self) -> Vec<String> {
        let mut keys: Vec<String> = self.devices.iter().map(|d| d.key.clone()).collect();
        if let Some(records) = self.device_records() {
            for (k, d) in records {
                let has_profiles = d.as_dict().and_then(|d| d.get("profiles")).is_some_and(truthy);
                if !keys.contains(k) && has_profiles {
                    keys.push(k.clone());
                }
            }
        }
        let mut sorted: Vec<((bool, NaturalKey), String)> =
            keys.into_iter().map(|k| (self.device_sort_key(&k), k)).collect();
        sorted.sort_by(|a, b| a.0.cmp(&b.0));
        sorted.into_iter().map(|(_, k)| k).collect()
    }

    /// Your name for a device (60 characters at most); blank, or Windows' own name, takes yours away.
    pub fn set_nickname(&mut self, key: &str, name: &str) -> io::Result<()> {
        let Some(rec) = self.record_mut(key).filter(|r| !r.is_empty()) else { return Ok(()) };
        let name = words::cut(words::strip(name), 60);
        if !name.is_empty() && Some(name) != text_of(rec, "label") {
            rec.insert("nickname".to_owned(), Value::from(name));
        } else {
            rec.shift_remove("nickname");
        }
        self.save()?;
        self.tell(Told::new(What::Devices));
        Ok(())
    }

    /// The device playing now and its record.
    pub fn playing(&self) -> (Option<&str>, Option<&Dict>) {
        match self.playing_key.as_deref() {
            Some(key) => (Some(key), self.record(key)),
            None => (None, None),
        }
    }

    // ---------------------------------------------------------------- a device's profiles

    /// A profile on a device's list: at its end, switched on when `switch_on` (or when it's the device's only one and
    /// none is on); `at` (Undo after taking it off): back in its place, on only if it was, and the EQ the device had
    /// last again if it was (`last`: the on/off hotkey's way back), so the device is exactly as it was. A profile
    /// switched on ends the device's EQ off for now, as choosing an EQ does (the owner, 2026-12-21: 1.7.17 kept it off
    /// until the on/off hotkey).
    pub fn add_to_device(
        &mut self,
        key: &str,
        pid: &str,
        switch_on: bool,
        at: Option<i64>,
        last: bool,
    ) -> io::Result<()> {
        if !self.profiles().contains_key(pid) {
            return Ok(());
        }
        let Some(d) = self.record_mut(key).filter(|d| !d.is_empty()) else { return Ok(()) };
        let id = Value::from(pid);
        let ids = list_mut(d, "profiles");
        if !ids.contains(&id) {
            match at {
                None => ids.push(id.clone()),
                Some(n) => {
                    let place = n.clamp(0, ids.len() as i64) as usize;
                    ids.insert(place, id.clone());
                }
            }
        }
        let only = ids.len() == 1;
        let none_on = d.get("active").is_none_or(Value::is_null);
        let switched_on = switch_on || (at.is_none() && none_on && only);
        if switched_on {
            d.insert("active".to_owned(), id.clone());
        }
        if last {
            d.insert("last".to_owned(), id);
        }
        if switched_on {
            self.clear_compare(key);
        }
        self.save()?;
        self.apply(false);
        self.tell(Told::active(key));
        Ok(())
    }

    /// A profile off a device's list (it stays in Profiles). If it was on, the device goes off and forgets it as its
    /// last EQ ("off" is not matched to it), and its EQ off for now ends.
    pub fn remove_from_device(&mut self, key: &str, pid: &str) -> io::Result<()> {
        let id = Value::from(pid);
        let Some(d) = self.record_mut(key).filter(|d| !d.is_empty()) else { return Ok(()) };
        let ids = list_mut(d, "profiles");
        let Some(at) = ids.iter().position(|i| *i == id) else { return Ok(()) };
        ids.remove(at);
        let was_on = d.get("active") == Some(&id);
        if was_on {
            d.insert("active".to_owned(), Value::Null);
            d.shift_remove("last");
        }
        if d.get("last") == Some(&id) {
            d.shift_remove("last");
        }
        if was_on {
            self.clear_compare(key);
        }
        self.save()?;
        self.apply(false);
        self.tell(Told::active(key));
        Ok(())
    }

    /// A device's EQ chosen: a profile of its list, or none (Off: the EQ it had on is kept as its "last"). Its EQ off
    /// for now ends (also when the same EQ is chosen again). Returns whether anything changed.
    pub fn set_active(&mut self, key: &str, pid: Option<&str>) -> io::Result<bool> {
        let ended = self.clear_compare(key);
        let unchanged = match self.record(key).filter(|d| !d.is_empty()) {
            None => true,
            Some(d) => {
                let active = d.get("active");
                let listed = pid.is_none_or(|p| texts_of(d, "profiles").iter().any(|i| i == p));
                let same = match pid {
                    Some(p) => active.and_then(Value::as_str) == Some(p),
                    None => active.is_none_or(Value::is_null),
                };
                !listed || same
            }
        };
        if unchanged {
            if ended {
                self.apply(false);
                self.tell(Told::active(key));
            }
            return Ok(ended);
        }
        let Some(d) = self.record_mut(key) else { return Ok(ended) };
        if pid.is_none()
            && let Some(was) = d.get("active").filter(|a| !a.is_null()).cloned()
        {
            d.insert("last".to_owned(), was);
        }
        d.insert("active".to_owned(), pid.map_or(Value::Null, Value::from));
        self.save()?;
        self.apply(false);
        self.tell(Told::active(key));
        Ok(true)
    }

    /// The next of a device's choices (its profiles, then Off, then the first again), for the Next EQ hotkey: the
    /// playing device's when `key` is none. Returns (the device, the profile on now or none), or none when there's
    /// nothing to switch between.
    pub fn cycle(&mut self, key: Option<&str>) -> io::Result<Option<(String, Option<String>)>> {
        let Some(key) = key.filter(|k| !k.is_empty()).map(str::to_owned).or_else(|| self.playing_key.clone()) else {
            return Ok(None);
        };
        let Some(d) = self.record(&key).filter(|d| !d.is_empty()) else { return Ok(None) };
        let mut order: Vec<Option<String>> = texts_of(d, "profiles").into_iter().map(Some).collect();
        if order.is_empty() {
            return Ok(None);
        }
        order.push(None);
        let active = text_of(d, "active").map(str::to_owned);
        // (the one on is always in the list, or none; were it not, the first comes next)
        let at = order.iter().position(|o| *o == active).unwrap_or(order.len() - 1);
        let next = order[(at + 1) % order.len()].clone();
        self.set_active(&key, next.as_deref())?;
        Ok(Some((key, next)))
    }

    /// The file a device plays (its profile switched on), or none.
    pub fn eq_file(&self, key: &str) -> Option<PathBuf> {
        let active = text_of(self.record(key)?, "active")?;
        let file = text_of(self.profiles().get(active)?.as_dict()?, "file")?;
        Some(self.apo.profiles().join(file))
    }

    /// The name of the profile a device has on, or none.
    pub fn eq_name(&self, key: &str) -> Option<String> {
        self.profile_name(text_of(self.record(key)?, "active")?)
    }

    /// Whether a connected device has an EQ on that can't play: Equalizer APO isn't on the device, or config.txt
    /// doesn't include AutoEQ Studio (one that can't be read just now says nothing).
    pub fn eq_blocked(&self, key: &str) -> bool {
        self.eq_name(key).is_some_and(|name| !name.is_empty())
            && self
                .device(key)
                .is_some_and(|d| d.connected() && !(d.apo() && self.apo.includes_studio().unwrap_or(true)))
    }

    /// The device's EQ off for now ended, quietly (another choice for it): true when it was.
    pub(crate) fn clear_compare(&mut self, key: &str) -> bool {
        if self.compare.as_ref().is_some_and(|c| c.key == key) {
            self.compare = None;
            return true;
        }
        false
    }

    // ---------------------------------------------------------------- loudness

    /// The loudness of a profile's file, or none (no file).
    pub(crate) fn level_of(&self, file: &str) -> Option<Level> {
        self.levels.level_of(&self.apo.profiles().join(file))
    }

    /// How much the device's profile is turned down (dB, 0 or less) to play as loud as the quietest of the device's
    /// profiles (profiles_matched). 0: the setting off, one profile only, no profile on. `as_on`: for this one of its
    /// profiles, as if it were on.
    pub fn profile_cut(&self, key: &str, as_on: Option<&str>) -> f64 {
        let Some(d) = self.record(key).filter(|d| !d.is_empty()) else { return 0.0 };
        if !self.s.get("profiles_matched").is_some_and(truthy) {
            return 0.0;
        }
        let mut dbs: Vec<(String, f64)> = Vec::new();
        for pid in texts_of(d, "profiles") {
            let Some(file) = self.profile_file(&pid) else { continue };
            if let Some(level) = self.level_of(&file) {
                match dbs.iter_mut().find(|(p, _)| *p == pid) {
                    Some(entry) => entry.1 = level.db,
                    None => dbs.push((pid, level.db)),
                }
            }
        }
        let on = as_on.map(str::to_owned).or_else(|| text_of(d, "active").map(str::to_owned));
        let Some(on_db) = on.and_then(|on| dbs.iter().find(|(p, _)| *p == on).map(|(_, db)| *db)) else { return 0.0 };
        if dbs.len() < 2 {
            return 0.0;
        }
        let quietest = dbs.iter().map(|(_, db)| *db).fold(f64::INFINITY, |a, b| if b < a { b } else { a });
        round1(at_most_zero(quietest - on_db))
    }

    /// "Match loudness of a device's profiles" on or off: saved, and switcher.txt written.
    pub fn set_profiles_matched(&mut self, on: bool) -> io::Result<()> {
        self.set("profiles_matched", Value::Bool(on), true)?;
        self.apply(false);
        Ok(())
    }

    /// A device that is off, with "Match loudness when EQ is off": how "off" plays, at the loudness of the EQ it had
    /// on last, as that EQ played. None: plainly off (the setting off, an EQ on, no last EQ among its profiles).
    pub fn off_level(&self, key: &str) -> Option<OffLevel> {
        let d = self.record(key).filter(|d| !d.is_empty())?;
        if !d.get("active").is_none_or(Value::is_null) || !self.s.get("onoff_matched").is_none_or(truthy) {
            return None;
        }
        let last = text_of(d, "last").filter(|l| texts_of(d, "profiles").iter().any(|p| p == l))?;
        let level = self.level_of(&self.profile_file(last)?)?;
        let db = level.db + self.profile_cut(key, Some(last));
        Some(OffLevel {
            db: round1(at_most_zero(db)),
            louder: db > 0.05,
            complete: level.complete,
            name: self.profile_name(last).unwrap_or_default(),
        })
    }

    /// "Match loudness when EQ is off" on or off: saved, and switcher.txt written.
    pub fn set_onoff_matched(&mut self, on: bool) -> io::Result<()> {
        self.set("onoff_matched", Value::Bool(on), true)?;
        self.apply(false);
        Ok(())
    }

    // ---------------------------------------------------------------- switcher.txt

    /// Each device's part of switcher.txt, in the order of the records: Windows' name, its ids, the file it plays or
    /// none, the pre-amp before it.
    pub fn sections(&self) -> Vec<Section> {
        let Some(records) = self.device_records() else { return Vec::new() };
        let mut out = Vec::new();
        for (key, d) in records {
            let empty = Dict::new();
            let d = d.as_dict().unwrap_or(&empty);
            let file = text_of(d, "active").and_then(|a| self.profile_file(a));
            let off = if file.is_some() { None } else { self.off_level(key) };
            let mut cut = match (&file, &off) {
                (Some(_), _) => self.profile_cut(key, None),
                (None, Some(off)) => off.db,
                (None, None) => 0.0,
            };
            let mut file = file;
            if let Some(c) = self.compare.as_ref().filter(|c| c.key == *key) {
                file = c.matched.then(|| COMPARE_FILE.to_owned());
                cut = 0.0;
            }
            let label = d.get("label").map(py_str).unwrap_or_default();
            out.push(Section { label, guids: texts_of(d, "guids"), file, preamp: cut });
        }
        out
    }

    /// Write switcher.txt when APO is there (it changes nothing until config.txt includes it). Not by itself (`auto`:
    /// devices seen) after the settings were set aside, until you change something. Returns whether it was written; a
    /// write that fails is logged and told ("apo"), as 1.7.17 did, not shown.
    pub fn apply(&mut self, auto: bool) -> bool {
        if !self.apo.found() || self.read_only || (auto && self.hold) {
            return false;
        }
        self.hold = false;
        match self.apo.write_switcher(&self.sections()) {
            Ok(written) => written,
            Err(e) => {
                log::say(&format!("Couldn't write {}\\switcher.txt: {e}", self.apo.own().display()));
                self.tell(Told::apo_error(e.to_string()));
                false
            }
        }
    }

    /// Each start writes switcher.txt as the settings say (in case it was changed or removed), unless the settings
    /// couldn't be read: every EQ would go off.
    pub fn apply_at_start(&mut self) -> bool {
        self.problem.is_empty() && self.apply(false)
    }

    // ---------------------------------------------------------------- config.txt

    /// Set up: config.txt's other lines turned off (`turn_off`) and AutoEQ Studio's line added (apo.rs), then
    /// switcher.txt written. Returns the lines turned off. Refused while read-only.
    pub fn add_to_apo(&mut self, turn_off: bool) -> io::Result<Vec<String>> {
        self.require_writable()?;
        let off = self.apo.install_line(turn_off)?;
        self.apply(false);
        self.tell(Told::new(What::Apo));
        Ok(off)
    }

    /// Remove AutoEQ Studio from APO: its line out of config.txt and the lines it turned off on again; switcher.txt
    /// and the profiles stay. Refused while read-only.
    pub fn remove_from_apo(&mut self) -> io::Result<()> {
        self.require_writable()?;
        self.apo.remove_line()?;
        self.tell(Told::new(What::Apo));
        Ok(())
    }
}

/// Texts as a list value.
fn texts(items: &[String]) -> Value {
    Value::List(items.iter().map(|k| Value::from(k.as_str())).collect())
}

impl std::fmt::Debug for Switcher {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Switcher")
            .field("path", &self.path)
            .field("apo", &self.apo)
            .field("devices", &self.devices)
            .field("playing_key", &self.playing_key)
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    /// The app keeps one Switcher behind a lock that every window's commands, the poll, the tray and the hotkeys use,
    /// each on a thread of its own: it must be able to go to another thread (this fails to build otherwise).
    #[test]
    fn a_switcher_can_go_to_another_thread() {
        fn sendable<T: Send>() {}
        sendable::<super::Switcher>();
    }
}
