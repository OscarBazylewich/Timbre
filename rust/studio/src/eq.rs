//! Make an EQ's state and its own commands (plan 2.5, app\eq\service.py): the one `Studio` every command works on,
//! and eq_open, eq_state, eq_save_settings, eq_curves, eq_preview, eq_numbers, eq_edit and eq_example_filters.
//!
//! The Studio holds what 1.7.17 kept in its modules while the app ran (inventory 6 §3.4): your files (store), the
//! online lists and their downloads, This PC's list, the rigs, the time estimate's file, the run, the last curves the
//! graph shows, the words kept to be said once (a file set aside), and the main page's snapshot. What only Windows does
//! (opening a folder, the clipboard) comes in as winsys's traits, so a test gives its stand-ins. Every file is written
//! through base, every download goes through net.
//!
//! What another part adds to the Studio without changing this file (plan 3.2: R26a and R26b edit no shared file):
//! - `put` and `part`: a part's own state, kept by its type (the switcher, Find, Other measurements, Listen's sound);
//! - `set_profile_files`: where a profile's EQ file is (the switcher's), for eq_read_profile;
//! - `follow_edits`: what follows each edit of the EQ shown (Listen's Selected EQ, the live write into a profile).
//!
//! A command's arguments are read as 1.7.17's service read its body: a value of the wrong kind is treated as missing
//! and said in plain words ("Missing name"), never a fault (`args`). `call` runs any of these commands from the
//! page's JSON, for the app and for the tests of malformed requests.

use std::any::{Any, TypeId};
use std::collections::HashMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError, RwLock};

use base::clock::Clock;
use base::files;
use base::places::Places;
use base::pyjson::{Dict, Value};
use databases::{Downloads, ListFiles, Lists};
use eqset::py;
use eqset::settings::{self, Rules};
use indexmap::IndexMap;
use library::{Folders, Library};
use net::Net;
use rigs::{Databases, EntryRef, Rig, RigStatus, Rigs};
use serde::{Deserialize, Serialize};
use store::inputs::InputsState;
use store::{Kind, Store, StoreError};
use ts_rs::TS;
use winsys::clipboard::Clipboard;
use winsys::programs::Shell;

use crate::contract::{CmdError, Command, Event, NoArgs};

// (R26a's and R26b's crates: listed in Cargo.toml by R25, plan 3.2, and used once their parts are built)
use {audio as _, compare as _, find as _, tracer as _};

// ---------------------------------------------------------------- what the app gives the Studio

/// Where the Studio's events go (plan 2.9): Tauri's emit in the app, a recorder in tests.
pub trait Emitter: Send + Sync {
    fn emit(&self, event: &str, payload: serde_json::Value);
}

/// An Emitter that drops every event (a Studio no page listens to).
pub struct Quiet;

impl Emitter for Quiet {
    fn emit(&self, _event: &str, _payload: serde_json::Value) {}
}

/// What the app gives the Studio at start: the places, the clock, the one Net (set online or offline by the app as it
/// starts), Windows' shell and clipboard (winsys's, or their stand-ins in tests), where events go, and the log's path
/// for "Check <log> for details.".
pub struct World {
    pub places: Places,
    pub clock: Arc<dyn Clock>,
    pub net: Net,
    pub shell: Arc<dyn Shell>,
    pub clipboard: Arc<dyn Clipboard>,
    pub emit: Arc<dyn Emitter>,
}

/// Where a profile's EQ file is: the switcher's settings know it (R26b gives it with `set_profile_files`).
pub trait ProfileFiles: Send + Sync {
    /// A profile's name and its file's whole path; None when it has no record (Make an EQ then does nothing, as
    /// 1.7.17's manual_from_profile).
    fn profile_file(&self, id: &str) -> Option<(String, PathBuf)>;
}

/// One edit of the EQ shown, as eq_edit hands it on (`follow_edits`).
#[derive(Clone, Debug, PartialEq)]
pub struct Edit {
    /// The page's name for the EQ shown (a run's result, a manual EQ): the live edit knows by it which profile it is in.
    pub id: Option<String>,
    /// Every filter as the page sent it (switched-off ones too), checked loosely: {type, freq, gain, q, enabled}.
    pub filters: Vec<Value>,
    /// The pre-amp the page sent, if any.
    pub preamp: Option<f64>,
}

/// What a follower of the edits has to say after one (the live edit: its first write's words and that Undo changes
/// now shows, or why the write failed).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct LiveWrite {
    pub say: Option<String>,
    pub undo: bool,
}

/// What follows each edit of the EQ shown: Listen's Selected EQ (R26a), the live write into an applied profile
/// (R26b, EQ-LIVE-01).
pub trait EditFollower: Send + Sync {
    fn edited(&self, studio: &Studio, edit: &Edit) -> Option<LiveWrite>;
}

// ---------------------------------------------------------------- the online lists as the rigs ask them

/// The online lists as rigs::Databases (plan 3.9, R8's note): a database by its address, every database (the app's
/// table, squig.link's list, the ones you added), the entries, the downloads folder.
pub struct ListsForRigs {
    pub lists: Arc<Lists>,
    pub downloads: PathBuf,
}

fn rig_site(s: databases::Site) -> rigs::Site {
    rigs::Site { name: s.name, short: s.short, url: s.url, rig: s.rig.map(|(key, sure)| Rig { key, sure }) }
}

impl Databases for ListsForRigs {
    fn find_site(&self, url: &str) -> Option<rigs::Site> {
        self.lists.find_site(url).map(rig_site)
    }

    fn sites(&self) -> Arc<[rigs::Site]> {
        let mut all = self.lists.all_sites();
        all.extend(self.lists.added_sites());
        all.into_iter().map(rig_site).collect()
    }

    fn version(&self) -> u64 {
        self.lists.status().changes
    }

    fn each_entry(&self, f: &mut dyn FnMut(&EntryRef<'_>)) {
        for e in self.lists.items().iter() {
            f(&EntryRef { kind: &e.kind, name: &e.name, sub: &e.sub, site: &e.site, site_url: &e.site_url });
        }
    }

    fn download_dir(&self) -> PathBuf {
        self.downloads.clone()
    }
}

// ---------------------------------------------------------------- the Studio

/// The curves the graph shows now: eq_numbers, eq_edit and the Guide's example work on them, as 1.7.17's page did on
/// the curves it held.
#[derive(Clone, Debug)]
pub(crate) struct Shown {
    pub(crate) f: Vec<f64>,
    pub(crate) meas: Vec<f64>,
    pub(crate) target: Vec<f64>,
    pub(crate) band: [f64; 2],
    pub(crate) rate: f64,
}

/// The curves shown and the page's number of the request they answer.
#[derive(Default)]
pub(crate) struct ShownNow {
    pub(crate) curves: Option<Shown>,
    seq: Option<f64>,
}

impl ShownNow {
    /// An eq_curves answer (none: it failed, and the graph shows no curves) kept as the curves shown, unless the page
    /// has already had the answer to a newer request: it drops an older one that arrives late (EQ-GRAPH-22). A
    /// request with no number is always kept.
    fn answered(&mut self, seq: Option<&Value>, curves: Option<Shown>) {
        let seq = seq.and_then(Value::as_f64);
        if let (Some(n), Some(newest)) = (seq, self.seq)
            && n < newest
        {
            return;
        }
        self.curves = curves;
        self.seq = seq.or(self.seq);
    }
}

/// Make an EQ's state, one for the app.
pub struct Studio {
    pub places: Places,
    pub clock: Arc<dyn Clock>,
    pub rules: &'static Rules,
    pub store: Arc<Store>,
    pub lists: Arc<Lists>,
    pub downloads: Arc<Downloads>,
    pub library: Arc<Library>,
    pub rigs: Arc<Rigs>,
    pub timing: Arc<autoset::Timing>,
    pub shell: Arc<dyn Shell>,
    pub clipboard: Arc<dyn Clipboard>,
    pub emit: Arc<dyn Emitter>,
    pub(crate) run: Arc<crate::run::RunShared>,
    pub(crate) shown: Mutex<ShownNow>,
    notices: Mutex<Vec<String>>,
    session: Mutex<Option<serde_json::Value>>,
    profile_files: RwLock<Option<Arc<dyn ProfileFiles>>>,
    followers: RwLock<Vec<Arc<dyn EditFollower>>>,
    parts: Mutex<HashMap<TypeId, Arc<dyn Any + Send + Sync>>>,
}

pub(crate) fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Studio {
    /// The Studio of these places (nothing is read or written yet: eq_open does the opening's work).
    pub fn new(world: World) -> Studio {
        let World { places, clock, net, shell, clipboard, emit } = world;
        let lists = Lists::new(ListFiles::in_folder(&places.cache), net, clock.clone());
        let downloads = Arc::new(Downloads::new(lists.clone(), places.downloads.clone()));
        let vars_places = places.clone();
        let vars: library::Vars = Arc::new(move |n| vars_places.var(n).map(str::to_owned));
        let library = Library::new(Folders::of(&places), vars, clock.clone());
        let store = Arc::new(Store::new(&places, clock.clone()));
        let dbs = Arc::new(ListsForRigs { lists: lists.clone(), downloads: places.downloads.clone() });
        let rigs = Arc::new(Rigs::new(Arc::new(store::Sources::of(&places)), dbs));
        let timing = Arc::new(autoset::Timing::in_folder(&places.cache));
        Studio {
            places,
            clock,
            rules: Rules::this_pc(),
            store,
            lists,
            downloads,
            library,
            rigs,
            timing,
            shell,
            clipboard,
            emit,
            run: Arc::new(crate::run::RunShared::default()),
            shown: Mutex::new(ShownNow::default()),
            notices: Mutex::new(Vec::new()),
            session: Mutex::new(None),
            profile_files: RwLock::new(None),
            followers: RwLock::new(Vec::new()),
            parts: Mutex::new(HashMap::new()),
        }
    }

    /// A part's own state kept in the Studio by its type (another part of the app puts it at start).
    pub fn put<T: Any + Send + Sync>(&self, part: Arc<T>) {
        lock(&self.parts).insert(TypeId::of::<T>(), part);
    }

    /// A part's state put there before, or made now by `make` and kept.
    pub fn part<T: Any + Send + Sync>(&self, make: impl FnOnce(&Studio) -> T) -> Arc<T> {
        if let Some(found) = lock(&self.parts).get(&TypeId::of::<T>()).cloned()
            && let Ok(part) = found.downcast::<T>()
        {
            return part;
        }
        let made = Arc::new(make(self));
        lock(&self.parts)
            .entry(TypeId::of::<T>())
            .or_insert_with(|| made.clone())
            .clone()
            .downcast::<T>()
            .unwrap_or(made)
    }

    pub fn set_profile_files(&self, profiles: Arc<dyn ProfileFiles>) {
        *self.profile_files.write().unwrap_or_else(PoisonError::into_inner) = Some(profiles);
    }

    pub(crate) fn profile_files(&self) -> Option<Arc<dyn ProfileFiles>> {
        self.profile_files.read().unwrap_or_else(PoisonError::into_inner).clone()
    }

    pub fn follow_edits(&self, follower: Arc<dyn EditFollower>) {
        self.followers.write().unwrap_or_else(PoisonError::into_inner).push(follower);
    }

    // ------------------------------------------------------------ settings

    /// The settings the page sent, completed and checked (with_auto: the automatic settings are not forced on here),
    /// else the saved ones (service.cfg_from).
    pub fn cfg_from(&self, sent: Option<&Value>) -> Result<Value, CmdError> {
        match sent {
            Some(v @ Value::Dict(_)) => Ok(self.rules.with_auto(v)),
            _ => self.load_settings(),
        }
    }

    /// data\eq\settings.json (a broken one set aside and said once; one another program holds: its words).
    pub fn load_settings(&self) -> Result<Value, CmdError> {
        let cfg = self.rules.load(&self.places.eq_settings).map_err(|e| words(e.to_string()));
        self.keep_set_aside();
        cfg
    }

    pub fn save_settings(&self, cfg: &Value) -> Result<(), CmdError> {
        settings::save(cfg, &self.places.eq_settings).map_err(|e| words(e.to_string()))
    }

    /// The lists of your files with every file's rig tag (service.handle's inputs["rigs"]).
    pub fn inputs(&self, cfg: &Value) -> Result<InputsRigs, CmdError> {
        let list = self.store.inputs.state(cfg).map_err(|e| words(e.to_string()))?;
        let rigs = self.rigs.inputs_rigs(&list);
        Ok(InputsRigs { list, rigs })
    }

    // ------------------------------------------------------------ words said once

    /// Each file of yours set aside since the last look (settings, History, EQs to compare): its words kept until the
    /// main page takes them (notices_take), and the set-aside event (plan 2.3).
    pub fn keep_set_aside(&self) {
        let aside = files::take_set_aside_files_under(&self.places.data);
        for (path, bad) in aside {
            let said = files::set_aside_words(&path, &bad);
            lock(&self.notices).push(said.clone());
            if let Ok(payload) = serde_json::to_value(SetAside { words: said }) {
                self.emit.emit("set-aside", payload);
            }
        }
    }

    /// The words kept to be said once (notices_take): the main page says them in one box titled "AutoEQ Studio".
    pub fn notices_take(&self) -> Vec<String> {
        self.keep_set_aside();
        std::mem::take(&mut *lock(&self.notices))
    }

    // ------------------------------------------------------------ the main page's snapshot (T4)

    /// The main page's snapshot, kept in memory only (its web view is made again when the window shows).
    pub fn session_save(&self, snapshot: serde_json::Value) {
        *lock(&self.session) = Some(snapshot);
    }

    pub fn session_load(&self) -> Option<serde_json::Value> {
        lock(&self.session).clone()
    }

    /// "Check <log> for details." (EQ-OPEN-08, BE-RUN-06).
    pub fn check_log(&self) -> String {
        format!("Check {} for details.", self.places.log.display())
    }
}

/// What Other measurements answers while the online lists load (service.LISTS_NOT_READY): its window waits and asks
/// again when it gets exactly these words (BE-CMP-08).
pub const LISTS_NOT_READY: &str = "Online database lists are unavailable. Try again in a few seconds.";

/// The set-aside event's payload: a file of yours set aside, in words (plan 2.3).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SetAside {
    pub words: String,
}

/// The app's own words as a command's error.
pub fn words(w: impl Into<String>) -> CmdError {
    CmdError::Words { words: w.into() }
}

impl From<StoreError> for CmdError {
    fn from(e: StoreError) -> CmdError {
        words(e.to_string())
    }
}

impl From<exports::ExportError> for CmdError {
    fn from(e: exports::ExportError) -> CmdError {
        words(e.to_string())
    }
}

/// A download's failure: offline (no log entry, as 1.7.17), a part the page left out, or its words.
pub fn download_error(e: databases::DownloadError) -> CmdError {
    match e {
        databases::DownloadError::Offline(w) => CmdError::Offline { words: w },
        databases::DownloadError::Missing(field) => CmdError::Missing { field },
        other => words(other.to_string()),
    }
}

// ---------------------------------------------------------------- the page's arguments, read as 1.7.17 read them

/// Reading a request's parts as service.py did: text_of, names_of, kind_of.
pub mod args {
    use super::*;

    /// A text part ("Missing <key>" when it is missing or isn't text).
    pub fn text(v: Option<&Value>, key: &str) -> Result<String, CmdError> {
        match v {
            Some(Value::Str(s)) => Ok(s.clone()),
            _ => Err(words(format!("Missing {key}"))),
        }
    }

    /// The names: "names" when it holds anything, else [name]; "Missing names" when they aren't all text.
    pub fn names(names: Option<&Value>, name: Option<&Value>) -> Result<Vec<String>, CmdError> {
        let list = match names.filter(|n| py::truthy(n)) {
            Some(n) => n.clone(),
            None => Value::List(vec![Value::from(text(name, "name")?)]),
        };
        match list {
            Value::List(items) if items.iter().all(|i| matches!(i, Value::Str(_))) => {
                Ok(items.iter().filter_map(|i| i.as_str().map(str::to_owned)).collect())
            }
            _ => Err(words("Missing names")),
        }
    }

    /// "target" or "measurement".
    pub fn kind(v: Option<&Value>) -> Result<Kind, CmdError> {
        v.and_then(Value::as_str)
            .and_then(Kind::parse)
            .ok_or_else(|| words("Internal error: missing file type (target or measurement)"))
    }

    /// A truthy part (Python's bool(body.get(key))).
    pub fn on(v: Option<&Value>) -> bool {
        v.is_some_and(py::truthy)
    }
}

// ---------------------------------------------------------------- the answers

/// The lists of your files with each file's rig tag ({file name: "5128", "711?", ""}).
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct InputsRigs {
    #[serde(flatten)]
    pub list: InputsState,
    pub rigs: IndexMap<String, String>,
}

/// A database as Sources and Find… list it.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct DatabaseSite {
    pub name: String,
    pub url: String,
    pub on: bool,
    /// List only: its entries open on the website.
    pub browse: bool,
    pub group: String,
    pub short: String,
    /// "iem", "hp", "earbud" or "".
    pub form: String,
    /// Its folder in the downloads folder.
    pub folder: String,
}

/// What the page needs to start (/api/state), and again after file changes, the lists loaded or the tracer's add.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct EqState {
    /// Make an EQ's settings, loaded (automatic settings on).
    #[ts(type = "Record<string, unknown>")]
    pub settings: Value,
    #[ts(type = "Record<string, unknown>")]
    pub defaults: Value,
    /// Every number box's limits ({path: {min, max, unit?, int?, list?}}).
    #[ts(type = "Record<string, unknown>")]
    pub limits: Value,
    /// The from/to pairs: [from, to, strict].
    #[ts(type = "Array<[string, string, boolean]>")]
    pub limit_pairs: Value,
    /// Each setting's choices.
    #[ts(type = "Record<string, unknown[]>")]
    pub choices: Value,
    /// The automatic settings' paths by method.
    pub auto_paths: IndexMap<String, Vec<String>>,
    pub modes: IndexMap<String, String>,
    pub inputs: InputsRigs,
    pub layouts: Vec<eqset::layouts::LayoutRow>,
    pub eq_apps: Vec<eqset::eq_apps::AppRow>,
    pub cpu_count: usize,
    /// Your Saved EQs folder.
    pub output_dir: String,
    /// The downloads of the online databases.
    pub downloads_dir: String,
    pub home: String,
    /// This PC's usual folders (Sources' list when none is chosen).
    pub library_defaults: Vec<String>,
    pub database_sites: Vec<DatabaseSite>,
    /// Sources' groups in their order: [key, words].
    pub database_groups: Vec<(String, String)>,
    /// The rigs {key: name}, the rig tags' tooltip notes by database, and the databases' own conversions.
    pub rigs: IndexMap<String, String>,
    pub rig_notes: IndexMap<String, String>,
    pub unit_convs: IndexMap<String, Vec<rigs::UnitConv>>,
    /// The file types of Save filters, in their order.
    pub formats: Vec<exports::Format>,
}

/// What opening Make an EQ says once (EQ-OPEN-04, 09).
#[derive(Clone, Debug, Default, PartialEq, Serialize, TS)]
pub struct OpenNotices {
    /// "Imported N files from AutoEQ Local. …" (the status line, 12 s).
    pub imported: Option<String>,
    /// Files of yours set aside ("Couldn't read history.json. Backed up as …"): one box titled "AutoEQ Studio".
    pub set_aside: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct EqOpened {
    pub state: EqState,
    /// History's entries, oldest first.
    #[ts(type = "Array<Record<string, unknown>>")]
    pub history: Vec<Value>,
    pub notices: OpenNotices,
}

/// A command that takes only Make an EQ's settings (none: the saved ones).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
pub struct WithSettings {
    #[serde(default)]
    #[ts(optional, type = "Record<string, unknown>")]
    pub settings: Option<Value>,
}

#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct InputsAnswer {
    pub inputs: InputsRigs,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
pub struct CurvesArgs {
    #[serde(default)]
    #[ts(optional, type = "Record<string, unknown>")]
    pub settings: Option<Value>,
    /// The page's number for this request, given back: an older answer arriving late is dropped (EQ-GRAPH-22).
    #[serde(default)]
    #[ts(optional, type = "number")]
    pub seq: Option<Value>,
}

/// The rig state the curves carry, its arrays on the curves' grid (0.01 dB), and the rigs' names.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct RigNote {
    #[serde(flatten)]
    pub status: RigStatus,
    pub names: IndexMap<String, String>,
}

/// The measurement and target as the graph shows them (/api/curves).
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct CurvesAnswer {
    #[ts(type = "number | null")]
    pub seq: Value,
    pub f: Vec<f64>,
    pub meas: Vec<f64>,
    pub target: Vec<f64>,
    pub channels: Vec<Vec<f64>>,
    pub channel_names: Vec<String>,
    /// The device's name and the target's (the title "<device> → <target>").
    pub name: String,
    pub target_name: String,
    /// Error without EQ over the fit range (none when the range can't be used).
    pub no_eq_rms: Option<f64>,
    pub band_problem: Option<String>,
    pub rig: RigNote,
}

/// The files of a row of Find… or of the app: (paths, name, kind), else the entry the app can't download, or the error.
type SourceFiles = Result<(Vec<PathBuf>, String, Kind), Result<databases::ListOnly, CmdError>>;

/// A row of Find… or a file of the app to draw (eq_preview) or put in use (files_use).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
pub struct SourceArgs {
    #[serde(default)]
    #[ts(optional, type = "Record<string, unknown>")]
    pub settings: Option<Value>,
    /// "app", "pc" or "db".
    #[serde(default)]
    #[ts(optional, type = "\"app\" | \"pc\" | \"db\"")]
    pub src: Option<Value>,
    /// This PC's row or the database entry.
    #[serde(default)]
    #[ts(optional, type = "string")]
    pub id: Option<Value>,
    /// The app's files (src "app"), of this kind.
    #[serde(default)]
    #[ts(optional, type = "string[]")]
    pub names: Option<Value>,
    #[serde(default)]
    #[ts(optional, type = "string")]
    pub name: Option<Value>,
    #[serde(default)]
    #[ts(optional, type = "\"target\" | \"measurement\"")]
    pub kind: Option<Value>,
    /// Use: as a target or a measurement ("" or none: as it is).
    #[serde(default, rename = "as")]
    #[ts(optional, rename = "as", type = "\"target\" | \"measurement\" | \"\"")]
    pub as_kind: Option<Value>,
    /// Preview: the curve as its file has it (the tracer's target of a graph).
    #[serde(default)]
    #[ts(optional, type = "boolean")]
    pub unsmoothed: Option<Value>,
}

/// What Preview and Use answer for an entry the app can't download: the entry, and the words.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct ListOnlyAnswer {
    pub list_only: databases::ListOnly,
}

/// A preview's curve, or the entry to trace from its website.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(untagged)]
pub enum PreviewAnswer {
    Curve {
        name: String,
        #[ts(type = "\"target\" | \"measurement\"")]
        kind: Kind,
        /// 480 values on the grid (null where a value isn't a number).
        vals: Vec<f64>,
    },
    ListOnly(ListOnlyAnswer),
}

/// The filters of the EQ shown, for its numbers (eq_numbers) or after an edit (eq_edit).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
pub struct NumbersArgs {
    #[serde(default)]
    #[ts(optional, type = "Array<{ type: string; freq: number; gain: number; q: number; enabled?: boolean }>")]
    pub filters: Option<Value>,
    #[serde(default)]
    #[ts(optional, type = "number")]
    pub preamp: Option<Value>,
    /// The settings now (the fit range, the sample rate); none: those of the curves shown.
    #[serde(default)]
    #[ts(optional, type = "Record<string, unknown>")]
    pub settings: Option<Value>,
    /// eq_edit: the page's name for the EQ shown.
    #[serde(default)]
    #[ts(optional, type = "string")]
    pub id: Option<Value>,
}

/// The EQ's numbers as Your result and the graph show them (the page's stats(), worked out here).
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct Numbers {
    /// The frequencies: the curves' grid, or 480 from 20 Hz to 20 kHz with no curves.
    pub f: Vec<f64>,
    /// What the switched-on filters do (dB).
    pub eq: Vec<f64>,
    /// The measurement with the EQ (none with no curves).
    pub with_eq: Option<Vec<f64>>,
    /// Error over the fit range, and how it sounds (ear error) and where it is largest (none with no curves).
    pub rms: Option<f64>,
    pub ear: Option<f64>,
    pub ear_at: Option<f64>,
    /// Minus the highest boost; and as saved: rounded down to 0.1 dB.
    pub preamp_raw: f64,
    pub preamp: f64,
    /// Switched-on filters, the largest Q and boost among them (0 with none).
    pub n: usize,
    pub max_q: f64,
    pub max_boost: f64,
}

/// eq_edit's answer: the numbers, and what the live edit of an applied EQ has to say.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct Edited {
    #[serde(flatten)]
    pub numbers: Numbers,
    pub live: Option<LiveWrite>,
}

/// A filter of the app's EQs as the page sends and gets them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct PageFilter {
    #[serde(rename = "type")]
    pub kind: String,
    pub freq: f64,
    pub gain: f64,
    pub q: f64,
}

pub const COMMANDS: &[Command] = &[
    Command::new::<NoArgs, EqOpened>("eq_open"),
    Command::new::<NoArgs, EqState>("eq_state"),
    Command::new::<WithSettings, InputsAnswer>("eq_save_settings"),
    Command::new::<CurvesArgs, CurvesAnswer>("eq_curves"),
    Command::new::<SourceArgs, PreviewAnswer>("eq_preview"),
    Command::new::<NumbersArgs, Numbers>("eq_numbers"),
    Command::new::<NumbersArgs, Edited>("eq_edit"),
    Command::new::<WithSettings, Vec<PageFilter>>("eq_example_filters"),
];

pub const EVENTS: &[Event] = &[];

// ---------------------------------------------------------------- the curves (pipeline.load)

/// The curves as a run and the graph use them, with the files' texts (the analysis's key) and the rig state.
pub struct Loaded {
    pub target: PathBuf,
    pub measurements: Vec<PathBuf>,
    pub curves: curves::Curves,
    pub meas_texts: Vec<String>,
    /// The target's text, converted for the measurement's rig when Rig change applies.
    pub target_text: String,
    pub rig: RigStatus,
}

/// The curve settings of Make an EQ's settings (site.*, the app's own but the sample rate).
pub fn site_of(cfg: &Value) -> curves::Site {
    let rate = py::get_path(cfg, "site.sample_rate").and_then(py::as_f64).unwrap_or(48000.0);
    curves::Site { sample_rate: rate, ..curves::Site::default() }
}

/// The target adjustments of the settings (target_adjust.*; a value that isn't a number: the default's).
pub fn adjust_of(cfg: &Value) -> curves::TargetAdjust {
    let mut a = curves::TargetAdjust::default();
    let get = |k: &str, d: f64| py::get_path(cfg, &format!("target_adjust.{k}")).and_then(py::as_f64).unwrap_or(d);
    a.tilt = get("tilt", a.tilt);
    a.bass_gain = get("bass_gain", a.bass_gain);
    a.bass_freq = get("bass_freq", a.bass_freq);
    a.bass_q = get("bass_q", a.bass_q);
    a.halftilt_gain = get("halftilt_gain", a.halftilt_gain);
    a.halftilt_freq = get("halftilt_freq", a.halftilt_freq);
    a.ear_gain = get("ear_gain", a.ear_gain);
    a.ear_freq = get("ear_freq", a.ear_freq);
    a.ear_q = get("ear_q", a.ear_q);
    a.treble_gain = get("treble_gain", a.treble_gain);
    a.treble_freq = get("treble_freq", a.treble_freq);
    a.treble_q = get("treble_q", a.treble_q);
    a.air_gain = get("air_gain", a.air_gain);
    a.air_freq = get("air_freq", a.air_freq);
    a.air_q = get("air_q", a.air_q);
    a
}

/// The fit range (scoring.band_hz).
pub fn band_of(cfg: &Value) -> [f64; 2] {
    let at = |i: usize| py::get_path(cfg, &format!("scoring.band_hz.{i}")).and_then(py::as_f64);
    [at(0).unwrap_or(20.0), at(1).unwrap_or(10000.0)]
}

/// A file's name without its folder ("a\b.txt" -> "b.txt").
pub fn base_name(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

/// A file's name without its folder or extension.
pub fn stem_of(p: &Path) -> String {
    base::ntpath::splitext(&base_name(p)).0.to_owned()
}

/// A curve file's text as the app reads one (within 20 MB, decimal commas made points); a file that can't be read is
/// said in Python's words, as 1.7.17 said its OSError ("[Errno 2] No such file or directory: '…'").
pub fn read_curve_text(p: &Path) -> Result<String, CmdError> {
    store::inputs::read_text(p).map_err(|e| words(e.to_string()))
}

/// The selected files' curves (pipeline.load): each file read, the rig state (never failing), the target converted
/// for the measurement's rig when Rig change applies, then the curves on the grid.
pub fn load_curves(rigs: &Rigs, cfg: &Value, target: PathBuf, measurements: Vec<PathBuf>) -> Result<Loaded, CmdError> {
    let read = |p: &Path| read_curve_text(p);
    let meas_texts = measurements.iter().map(|p| read(p)).collect::<Result<Vec<_>, _>>()?;
    let mut target_text = read(&target)?;
    let rig = rigs.rig_status(rigs::convert_enabled(cfg), &target, &measurements);
    if rig.applied
        && let Some(conversion) = &rig.conversion
    {
        target_text = rigs.data().convert_text(&target_text, conversion);
    }
    let texts: Vec<&str> = meas_texts.iter().map(String::as_str).collect();
    let curves =
        curves::load_curves(&site_of(cfg), &adjust_of(cfg), &texts, &target_text).map_err(|e| words(e.to_string()))?;
    Ok(Loaded { target, measurements, curves, meas_texts, target_text, rig })
}

impl Studio {
    /// The selected files' curves (inputs.selected, then pipeline.load).
    pub fn load_selected(&self, cfg: &Value) -> Result<Loaded, CmdError> {
        let (target, measurements) = self.store.inputs.selected(cfg)?;
        load_curves(&self.rigs, cfg, target, measurements)
    }

    /// The opening's state (/api/state): the Targets and Measurements folders made when missing.
    pub fn eq_state(&self) -> Result<EqState, CmdError> {
        let cfg = self.load_settings()?;
        let state = self.state_of(cfg);
        self.keep_set_aside();
        state
    }

    fn state_of(&self, cfg: Value) -> Result<EqState, CmdError> {
        let inputs = self.inputs(&cfg)?;
        let limits: Dict = self.rules.box_limits().iter().map(|(k, l)| ((*k).to_owned(), l.value())).collect();
        let pairs = settings::LIMIT_PAIRS.iter().map(settings::Pair::value).collect();
        let choices: Dict =
            settings::choices().iter().map(|(k, v)| ((*k).to_owned(), Value::List(v.clone()))).collect();
        let auto_paths = settings::AUTO_PATHS
            .iter()
            .map(|(k, paths)| ((*k).to_owned(), paths.iter().map(|p| (*p).to_owned()).collect()))
            .collect();
        let sites = {
            let mut all = self.lists.all_sites();
            all.extend(self.lists.added_sites());
            all
        };
        let database_sites = sites
            .iter()
            .map(|s| DatabaseSite {
                name: s.name.clone(),
                url: s.url.clone(),
                on: s.on,
                browse: self.lists.list_only(s),
                group: s.group.clone(),
                short: s.short.clone(),
                form: databases::site_form(s).to_owned(),
                folder: databases::folder_name(&s.name, 110),
            })
            .collect();
        Ok(EqState {
            defaults: settings::defaults().clone(),
            limits: Value::Dict(limits),
            limit_pairs: Value::List(pairs),
            choices: Value::Dict(choices),
            auto_paths,
            modes: settings::MODES.iter().map(|(k, v)| ((*k).to_owned(), (*v).to_owned())).collect(),
            inputs,
            layouts: eqset::layouts::listing(),
            eq_apps: eqset::eq_apps::listing(),
            cpu_count: self.rules.cpus(),
            output_dir: self.places.saved_eqs.to_string_lossy().into_owned(),
            downloads_dir: self.places.downloads.to_string_lossy().into_owned(),
            // (os.path.expanduser("~") of the places' own variables, as 1.7.17 gave it)
            home: library::expanduser("~", &|n| self.places.var(n).map(str::to_owned)),
            library_defaults: self.library.default_folders(),
            database_sites,
            database_groups: databases::GROUPS.iter().map(|(k, w)| ((*k).to_owned(), (*w).to_owned())).collect(),
            rigs: rigs::rig_names(),
            rig_notes: self.rigs.map().site_notes(),
            unit_convs: self.rigs.data().page_units(),
            formats: exports::Format::ALL.to_vec(),
            settings: cfg,
        })
    }

    /// Opening Make an EQ (EQ-OPEN-03 to 05, 09; BE-OPEN-01 to 05): a new copy's samples and lists, AutoEQ Local's
    /// files brought over once, the online lists start loading, then the state and History (empty when it can't be
    /// read).
    pub fn eq_open(&self) -> Result<EqOpened, CmdError> {
        if let Err(e) = backup::first_start::first_start(&self.places) {
            base::log::say(&format!("The first start's files couldn't be put in place: {e}"));
        }
        let mut notices = OpenNotices::default();
        if store::bring_over::needed(&self.places) {
            let done = store::bring_over::bring_over(&self.places).map_err(|e| words(e.to_string()))?;
            if !done.is_empty() {
                notices.imported = Some(store::bring_over::imported_words(done.len()));
            }
        }
        let cfg = self.load_settings()?;
        self.lists.start_refresh(&cfg, false);
        let state = self.state_of(cfg)?;
        // (1.7.17 opened with History empty when it couldn't be read: its words went to the log only)
        let history = self.store.history.entries().unwrap_or_else(|e| {
            base::log::say(&format!("History couldn't be read: {e}"));
            Vec::new()
        });
        notices.set_aside = self.notices_take();
        // (a page made again counts its curve requests from 1)
        lock(&self.shown).seq = None;
        Ok(EqOpened { state, history, notices })
    }

    /// The settings saved (/api/settings): the lists of your files as they now are.
    pub fn eq_save_settings(&self, a: WithSettings) -> Result<InputsAnswer, CmdError> {
        let cfg = self.cfg_from(a.settings.as_ref())?;
        self.save_settings(&cfg)?;
        Ok(InputsAnswer { inputs: self.inputs(&cfg)? })
    }

    /// The measurement and target as the graph shows them, the error without EQ and the rig note (/api/curves); kept
    /// as the curves shown when no newer request has been answered, for the EQ's numbers.
    pub fn eq_curves(&self, a: CurvesArgs) -> Result<CurvesAnswer, CmdError> {
        let curves = self.curves_of(&a);
        let shown = curves.as_ref().ok().map(|(_, shown)| shown.clone());
        lock(&self.shown).answered(a.seq.as_ref(), shown);
        curves.map(|(answer, _)| answer)
    }

    fn curves_of(&self, a: &CurvesArgs) -> Result<(CurvesAnswer, Shown), CmdError> {
        let cfg = self.cfg_from(a.settings.as_ref())?;
        let l = self.load_selected(&cfg)?;
        let band = band_of(&cfg);
        let c = &l.curves;
        let problem = fit::band_problem(&c.f, band);
        let no_eq_rms = if problem.is_some() { None } else { fit::rms_error(&c.f, &c.meas, &c.target, band).ok() };
        let mut status = l.rig.clone();
        for values in [&mut status.conversion, &mut status.uncertainty, &mut status.mismatch].into_iter().flatten() {
            *values = self.rigs.data().on_grid(values, &c.f).into_iter().map(|v| py::round_places(v, 2)).collect();
        }
        let names: Vec<String> = l.measurements.iter().map(|p| base_name(p)).collect();
        let shown = Shown {
            f: c.f.clone(),
            meas: c.meas.clone(),
            target: c.target.clone(),
            band,
            rate: site_of(&cfg).sample_rate,
        };
        let answer = CurvesAnswer {
            seq: a.seq.clone().unwrap_or_default(),
            f: c.f.clone(),
            meas: c.meas.clone(),
            target: c.target.clone(),
            channels: c.channels.clone(),
            name: store::inputs::device_name(&names),
            channel_names: names,
            target_name: stem_of(&l.target),
            no_eq_rms,
            band_problem: problem,
            rig: RigNote { status, names: rigs::rig_names() },
        };
        Ok((answer, shown))
    }

    /// The files of a row of Find… or of the app (service._source_files): (paths, name, kind). A database entry is
    /// downloaded first; one the app can't download is Err(Ok(ListOnly)). An error goes to the log too (plan 2.3), as
    /// 1.7.17's did, but for Offline.
    pub(crate) fn source_files(&self, a: &SourceArgs) -> SourceFiles {
        let found = self.find_source_files(a);
        if let Err(Err(e)) = &found
            && !matches!(e, CmdError::Offline { .. })
        {
            base::log::say(&format!("The files of a row (Use, the preview): {e}"));
        }
        found
    }

    fn find_source_files(&self, a: &SourceArgs) -> SourceFiles {
        match a.src.as_ref().and_then(Value::as_str) {
            Some("app") => {
                let kind = args::kind(a.kind.as_ref()).map_err(Err)?;
                let folder = self.store.inputs.folder(kind).to_path_buf();
                let names = args::names(a.names.as_ref(), a.name.as_ref()).map_err(Err)?;
                let files: Vec<PathBuf> = names.iter().map(|n| folder.join(base::ntpath::basename(n))).collect();
                if let Some(missing) = files.iter().find(|p| !p.exists()) {
                    return Err(Err(words(format!("{} is not in the app.", base_name(missing)))));
                }
                let name = match a.name.as_ref() {
                    Some(n) if py::truthy(n) => py::str_of(n),
                    _ => stem_of(&files[0]),
                };
                Ok((files, name, kind))
            }
            Some("pc") => {
                let id = a.id.as_ref().and_then(Value::as_str).ok_or(Err(CmdError::Missing { field: "id".into() }))?;
                let g = self.library.item(id).map_err(|w| Err(words(w)))?;
                Ok((g.files.iter().map(PathBuf::from).collect(), g.name, g.kind))
            }
            Some("db") => {
                let id = a.id.as_ref().and_then(Value::as_str).ok_or(Err(CmdError::Missing { field: "id".into() }))?;
                match self.downloads.download(id, &library::points) {
                    Ok((files, it)) => {
                        let kind = Kind::parse(&it.kind).unwrap_or(Kind::Measurement);
                        Ok((files, it.name, kind))
                    }
                    Err(databases::DownloadError::ListOnly(lo)) => Err(Ok(lo)),
                    Err(e) => Err(Err(download_error(e))),
                }
            }
            _ => Err(Err(words("Unknown source"))),
        }
    }

    /// A row's curve for the graph, without putting it in use (/api/preview); "unsmoothed": as its file has it.
    pub fn eq_preview(&self, a: SourceArgs) -> Result<PreviewAnswer, CmdError> {
        let (files, name, kind) = match self.source_files(&a) {
            Ok(found) => found,
            Err(Ok(lo)) => {
                let lo = self.lists.preview_list_only(&lo).map_err(words)?;
                return Ok(PreviewAnswer::ListOnly(ListOnlyAnswer { list_only: lo }));
            }
            Err(Err(e)) => return Err(e),
        };
        let cfg = self.cfg_from(a.settings.as_ref())?;
        let mut site = site_of(&cfg);
        if args::on(a.unsmoothed.as_ref()) {
            site.smooth_level = 0.0;
        }
        let texts = files.iter().map(|f| read_curve_text(f)).collect::<Result<Vec<_>, _>>()?;
        let texts: Vec<&str> = texts.iter().map(String::as_str).collect();
        let vals = curves::preview_curve(&site, &texts).map_err(|e| words(e.to_string()))?;
        Ok(PreviewAnswer::Curve { name, kind, vals })
    }

    /// The EQ's numbers on the curves shown (no side effect: History, the Guide).
    pub fn eq_numbers(&self, a: NumbersArgs) -> Result<Numbers, CmdError> {
        let shown = lock(&self.shown).curves.clone();
        let sent = match a.settings.as_ref() {
            Some(v @ Value::Dict(_)) => Some(self.rules.with_auto(v)),
            _ => None,
        };
        let band = sent.as_ref().map(band_of).or(shown.as_ref().map(|s| s.band)).unwrap_or([20.0, 10000.0]);
        let rate = sent.as_ref().map(|c| site_of(c).sample_rate).or(shown.as_ref().map(|s| s.rate)).unwrap_or(48000.0);
        let on = switched_on(a.filters.as_ref());
        Ok(numbers(shown.as_ref(), &on, band, rate))
    }

    /// The numbers after an edit, handed on to what follows each edit (Listen's Selected EQ, the live write of an
    /// applied EQ: EQ-LIVE-01).
    pub fn eq_edit(&self, a: NumbersArgs) -> Result<Edited, CmdError> {
        let edit = Edit {
            id: a.id.as_ref().and_then(Value::as_str).map(str::to_owned),
            filters: match a.filters.as_ref() {
                Some(Value::List(l)) => l.iter().filter(|f| matches!(f, Value::Dict(_))).cloned().collect(),
                _ => Vec::new(),
            },
            preamp: a.preamp.as_ref().and_then(py::as_f64).filter(|p| p.is_finite()),
        };
        let numbers = self.eq_numbers(a)?;
        let followers = self.followers.read().unwrap_or_else(PoisonError::into_inner).clone();
        // Every follower is handed the edit (Listen and the live write both need it); the last one with words answers.
        let live = followers.iter().fold(None, |kept, f| f.edited(self, &edit).or(kept));
        Ok(Edited { numbers, live })
    }

    /// Example filters for your measurement (the Guide's example result before a run, guide_demos.demo_filters): up
    /// to 8 peaking filters, each where the measurement is furthest from the target, levelled at 300 Hz to 3 kHz.
    pub fn eq_example_filters(&self, a: WithSettings) -> Result<Vec<PageFilter>, CmdError> {
        let Some(shown) = lock(&self.shown).curves.clone() else { return Ok(Vec::new()) };
        let cfg = self.cfg_from(a.settings.as_ref())?;
        Ok(example_filters(&shown.f, &shown.meas, &shown.target, band_of(&cfg)[1], site_of(&cfg).sample_rate))
    }
}

/// The switched-on filters of the page's list, read loosely (one without its numbers is left out, as the EQ's curve
/// can't draw it).
pub fn switched_on(filters: Option<&Value>) -> Vec<curves::Filter> {
    let Some(Value::List(list)) = filters else { return Vec::new() };
    list.iter()
        .filter(|f| f.get("enabled") != Some(&Value::Bool(false)))
        .filter_map(|f| {
            let num = |k: &str| f.get(k).and_then(py::as_f64);
            let kind = f.get("type").and_then(Value::as_str).unwrap_or("PK");
            Some(curves::Filter::new(kind, num("freq")?, num("gain")?, num("q")?))
        })
        .collect()
}

/// 480 frequencies from 20 Hz to 20 kHz, log-spaced (the EQ graph of an EQ by hand with no measurement).
pub fn eq_grid() -> Vec<f64> {
    let (lo, hi) = (20f64.log10(), 20000f64.log10());
    (0..480).map(|i| 10f64.powf(lo + (hi - lo) * i as f64 / 479.0)).collect()
}

fn numbers(shown: Option<&Shown>, on: &[curves::Filter], band: [f64; 2], rate: f64) -> Numbers {
    let f = shown.map_or_else(eq_grid, |s| s.f.clone());
    let eq = fit::eq_gain(&f, on, rate);
    let (mut with_eq, mut rms, mut ear, mut ear_at) = (None, None, None, None);
    if let Some(s) = shown {
        let full: Vec<f64> = (0..f.len()).map(|i| s.meas[i] + eq[i] - s.target[i]).collect();
        let inside: Vec<f64> = (0..f.len()).filter(|&i| f[i] >= band[0] && f[i] <= band[1]).map(|i| full[i]).collect();
        if !inside.is_empty() {
            rms = Some((inside.iter().map(|d| d * d).sum::<f64>() / inside.len() as f64).sqrt());
            let (e, at) = fit::ear_error(&f, &full, band);
            (ear, ear_at) = (Some(e), at);
        }
        with_eq = Some((0..f.len()).map(|i| s.meas[i] + eq[i]).collect());
    }
    let preamp_raw = if on.is_empty() { 0.0 } else { -eq.iter().copied().fold(f64::NEG_INFINITY, f64::max) };
    let preamp = exports::preamp_value(preamp_raw).unwrap_or(preamp_raw);
    Numbers {
        f,
        eq,
        with_eq,
        rms,
        ear,
        ear_at,
        preamp_raw,
        preamp: if preamp == 0.0 { 0.0 } else { preamp },
        n: on.len(),
        max_q: on.iter().map(|x| x.q).fold(0.0, f64::max),
        max_boost: on.iter().map(|x| x.gain).fold(0.0, f64::max),
    }
}

/// guide_demos.demo_filters on the curves shown.
pub fn example_filters(f: &[f64], meas: &[f64], target: &[f64], top: f64, rate: f64) -> Vec<PageFilter> {
    let n = f.len();
    if n == 0 {
        return Vec::new();
    }
    let mid: Vec<usize> = (0..n).filter(|&i| f[i] >= 300.0 && f[i] <= 3000.0).collect();
    let off =
        if mid.is_empty() { 0.0 } else { mid.iter().map(|&i| target[i] - meas[i]).sum::<f64>() / mid.len() as f64 };
    // (the difference padded by 3 at each end with its end values, then averaged over 7 points)
    let d: Vec<f64> = (0..n).map(|i| target[i] - meas[i] - off).collect();
    let padded: Vec<f64> = (0..n + 6).map(|k| d[k.saturating_sub(3).min(n - 1)]).collect();
    let mut want: Vec<f64> = (0..n).map(|i| padded[i..i + 7].iter().sum::<f64>() / 7.0).collect();
    let mut out: Vec<PageFilter> = Vec::new();
    for _ in 0..8 {
        let free: Vec<bool> = (0..n)
            .map(|i| f[i] >= 20.0 && f[i] <= top && out.iter().all(|o| (f[i] / o.freq).log2().abs() > 0.6))
            .collect();
        if !free.iter().any(|x| *x) {
            break;
        }
        let score = |i: usize| if free[i] { want[i].abs() } else { -1.0 };
        let i = (0..n).fold(0, |b, i| if score(i) > score(b) { i } else { b });
        let v = want[i];
        if v.abs() < 0.7 {
            break;
        }
        let half = |k: usize| want[k].signum() == v.signum() && want[k].abs() > v.abs() / 2.0;
        let (mut a, mut b) = (i, i);
        while a > 0 && half(a - 1) {
            a -= 1;
        }
        while b < n - 1 && half(b + 1) {
            b += 1;
        }
        let bw = 2f64.powf((f[b] / f[a]).log2().max(0.2));
        let flt = PageFilter {
            kind: "PK".to_owned(),
            freq: f[i].round_ties_even(),
            gain: py::round_places(v.clamp(-12.0, 6.0), 1),
            q: py::round_places((bw.sqrt() / (bw - 1.0)).clamp(0.5, 5.0), 2),
        };
        let g = fit::eq_gain(f, &[curves::Filter::new("PK", flt.freq, flt.gain, flt.q)], rate);
        for (w, gi) in want.iter_mut().zip(g) {
            *w -= gi;
        }
        out.push(flt);
    }
    out.sort_by(|x, y| x.freq.total_cmp(&y.freq));
    out
}

// ---------------------------------------------------------------- every command from the page's JSON

/// A request's JSON as an argument: a body that isn't an object is read as an empty one (service.call), and a part
/// of the wrong kind is left for the command to say.
fn read<T: serde::de::DeserializeOwned + Default>(args: serde_json::Value) -> T {
    let args = if args.is_object() { args } else { serde_json::Value::Object(serde_json::Map::new()) };
    serde_json::from_value(args).unwrap_or_default()
}

fn answer<T: Serialize>(r: Result<T, CmdError>) -> Result<serde_json::Value, CmdError> {
    r.and_then(|v| serde_json::to_value(v).map_err(|e| CmdError::Internal { words: e.to_string() }))
}

/// The words of a fault (a panic's message).
pub fn fault_words(fault: &(dyn Any + Send)) -> String {
    fault
        .downcast_ref::<&str>()
        .map(|w| (*w).to_owned())
        .or_else(|| fault.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "a fault of the code".to_owned())
}

/// Any of Make an EQ's commands (this part's, files', run's, result's and history's, and the main page's notices and
/// snapshot), from the page's JSON to its answer's: the app's commands and the tests of malformed requests call it.
/// A fault of the code is an internal error with its words (logged), never a promise that never ends (plan 2.1).
pub fn call(studio: &Studio, command: &str, args: serde_json::Value) -> Result<serde_json::Value, CmdError> {
    let out = catch_unwind(AssertUnwindSafe(|| dispatch(studio, command, args))).unwrap_or_else(|fault| {
        let said = fault_words(&*fault);
        base::log::say(&format!("{command}: {said}"));
        Err(CmdError::Internal { words: format!("{said}. {}", studio.check_log()) })
    });
    studio.keep_set_aside();
    out
}

fn dispatch(s: &Studio, command: &str, a: serde_json::Value) -> Result<serde_json::Value, CmdError> {
    use crate::{files as fl, history as hi, result as re, run as ru};
    match command {
        "eq_open" => answer(s.eq_open()),
        "eq_state" => answer(s.eq_state()),
        "eq_save_settings" => answer(s.eq_save_settings(read(a))),
        "eq_curves" => answer(s.eq_curves(read(a))),
        "eq_preview" => answer(s.eq_preview(read(a))),
        "eq_numbers" => answer(s.eq_numbers(read(a))),
        "eq_edit" => answer(s.eq_edit(read(a))),
        "eq_example_filters" => answer(s.eq_example_filters(read(a))),
        "files_add" => answer(fl::files_add(s, read(a))),
        "files_remove" => answer(fl::files_remove(s, read(a))),
        "files_move" => answer(fl::files_move(s, read(a))),
        "files_use" => answer(fl::files_use(s, read(a))),
        "target_save" => answer(fl::target_save(s, read(a))),
        "files_old_places" => answer(fl::files_old_places(s)),
        "files_move_old" => answer(fl::files_move_old(s, read(a))),
        "eq_analysis" => answer(ru::eq_analysis(s, read(a))),
        "eq_auto" => answer(ru::eq_auto(s, read(a))),
        "run_start" => answer(ru::run_start(s, read(a))),
        "run_state" => answer(Ok(ru::run_state(s))),
        "run_cancel" => {
            ru::run_cancel(s);
            answer(Ok(()))
        }
        "eq_read_filters" => answer(ru::eq_read_filters(s, read(a))),
        "eq_read_profile" => answer(ru::eq_read_profile(s, read(a))),
        "form_typed" => answer(ru::form_typed(s, read(a))),
        "form_left" => answer(ru::form_left(s, read(a))),
        "form_step" => answer(ru::form_step(s, read(a))),
        "eq_copy" => answer(re::eq_copy(s, read(a))),
        "eq_export" => answer(re::eq_export(s, read(a))),
        "eq_open_folder" => answer(re::eq_open_folder(s, read(a))),
        "hist_list" => answer(hi::hist_list(s)),
        "hist_add" => answer(hi::hist_add(s, read(a))),
        "hist_remove" => answer(hi::hist_remove(s, read(a))),
        "hist_restore" => answer(hi::hist_restore(s, read(a))),
        "notices_take" => answer(Ok(s.notices_take())),
        "session_save" => {
            s.session_save(a);
            answer(Ok(()))
        }
        "session_load" => answer(Ok(s.session_load())),
        _ => Err(words(format!("Unknown {command}"))),
    }
}

/// The commands `call` knows.
pub const CALLED: &[&str] = &[
    "eq_open",
    "eq_state",
    "eq_save_settings",
    "eq_curves",
    "eq_preview",
    "eq_numbers",
    "eq_edit",
    "eq_example_filters",
    "files_add",
    "files_remove",
    "files_move",
    "files_use",
    "target_save",
    "files_old_places",
    "files_move_old",
    "eq_analysis",
    "eq_auto",
    "run_start",
    "run_state",
    "run_cancel",
    "eq_read_filters",
    "eq_read_profile",
    "form_typed",
    "form_left",
    "form_step",
    "eq_copy",
    "eq_export",
    "eq_open_folder",
    "hist_list",
    "hist_add",
    "hist_remove",
    "hist_restore",
    "notices_take",
    "session_save",
    "session_load",
];
