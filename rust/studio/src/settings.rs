//! Settings (plan 2.7; ui\settings_screen.py, ui\app.py's setters, ui\features.py and ui\eq_page_kept.py): the shell's
//! state for every window (app_state), notifications, Start with Windows, the hotkeys, Offline, both Match loudness
//! ticks, your files' folder, Features and the values hidden features put aside, and settings.json's inner keys of
//! the screens (graph, listen, picker and the window's own). For W1 and W3.
//!
//! The inner keys' rules (SW-179 to 182): a value of the wrong kind or out of its range reads as its default (or the
//! nearest end); keys the app doesn't know are kept as they are.

use std::path::{Path, PathBuf};

use base::pyjson::{Dict, Value};
use eqset::py::{self, get_path, set_path};
use serde::{Deserialize, Serialize};
use switcher::Switcher;
use switcher::py::truthy;
use ts_rs::TS;
use winsys::hotkey::Which;
use winsys::programs::{self, Target};

use crate::contract::{CmdError, Command, Event, NoArgs};
use crate::eq::{Studio, words};
use crate::shell::{Hotkey, HotkeyNote, ShellPart, emit, notify, shell, text_of};

// ---------------------------------------------------------------- the inner keys of settings.json

/// Make an EQ's graph views ("graph": SW-179).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct GraphViews {
    /// "abs" (Frequency response) or "rel" (Difference from target).
    pub view: String,
    /// "auto", "30", "40", "50" or "60" (Y range: Automatic or that many dB).
    pub y: String,
    pub channels: bool,
    /// The curves hidden by a click on their names ("target", "meas", "with", "preview:<name>", "pin:<name>"; "mine"
    /// is read too).
    pub hidden: Vec<String>,
}

const VIEWS: [&str; 2] = ["abs", "rel"];
const Y_RANGES: [&str; 5] = ["auto", "30", "40", "50", "60"];

/// The graph's views as saved, each as Make an EQ shows it.
pub fn graph_of(saved: Option<&Value>) -> GraphViews {
    let text = |k: &str, of: &[&str]| {
        saved.and_then(|g| g.get(k)).and_then(Value::as_str).filter(|v| of.contains(v)).unwrap_or(of[0]).to_owned()
    };
    let hidden = saved
        .and_then(|g| g.get("hidden"))
        .and_then(Value::as_list)
        .map(|l| l.iter().filter_map(Value::as_str).map(str::to_owned).collect())
        .unwrap_or_default();
    GraphViews {
        view: text("view", &VIEWS),
        y: text("y", &Y_RANGES),
        channels: saved.and_then(|g| g.get("channels")).is_some_and(truthy),
        hidden,
    }
}

/// Listen's choices ("listen": SW-180).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct ListenChoices {
    /// "music", "pink", "white", "sweep" or "tone" (a saved "file" reads back as music).
    pub src: String,
    /// Volume, dB: -60 to 0.
    pub vol: i64,
    /// Same level.
    pub lm: bool,
    /// The Tone slider's place in its range, 0 to 1 (in steps of 1/10,000).
    pub tone: f64,
    /// The tone's range, whole Hz from 20 to 20,000.
    pub tone_from: i64,
    pub tone_to: i64,
}

const SOUNDS: [&str; 5] = ["music", "pink", "white", "sweep", "tone"];

/// A saved number, when it is a finite one (Python's isinstance(v, (int, float)), true excepted).
fn number(v: Option<&Value>) -> Option<f64> {
    match v {
        Some(Value::Int(i)) => Some(*i as f64),
        Some(Value::Float(f)) if f.is_finite() => Some(*f),
        _ => None,
    }
}

/// Listen's choices as saved, each as Listen shows it.
pub fn listen_of(saved: Option<&Value>) -> ListenChoices {
    let get = |k: &str| saved.and_then(|l| l.get(k));
    let src = get("src").and_then(Value::as_str).filter(|s| SOUNDS.contains(s)).unwrap_or("music");
    // (the sliders' own steps: the volume in whole dB, the tone's place in 10,000 steps, as int() cut them)
    let vol = number(get("vol")).map_or(-24, |v| (v.trunc() as i64).clamp(-60, 0));
    let tone = number(get("tone")).map_or(5000, |v| ((v * 10000.0).trunc() as i64).clamp(0, 10000)) as f64 / 10000.0;
    let hz = |k: &str, d: i64| number(get(k)).map_or(d, |v| (v.trunc() as i64).clamp(20, 20000));
    ListenChoices {
        src: src.to_owned(),
        vol,
        lm: get("lm").is_none_or(truthy),
        tone,
        tone_from: hz("tone_from", 20),
        tone_to: hz("tone_to", 20000),
    }
}

/// Find…'s filters, one set per window ("picker": SW-181).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
pub struct PickerFilters {
    pub target: find::Filters,
    pub measurement: find::Filters,
}

pub fn picker_of(saved: Option<&Value>) -> PickerFilters {
    PickerFilters {
        target: find::Filters::saved(saved, store::Kind::Target),
        measurement: find::Filters::saved(saved, store::Kind::Measurement),
    }
}

/// The window's own settings, as the screens read them.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct UiSettings {
    pub graph: GraphViews,
    pub listen: ListenChoices,
    pub picker: PickerFilters,
    /// Make an EQ's way: "auto" or "hand".
    pub make_way: String,
    /// "The graph while you edit" shows, and where (x, y, width, height in the page's view), or none.
    pub live_graph: bool,
    pub live_graph_place: Option<[f64; 4]>,
    /// "Running in the system tray" was said (once ever).
    pub told_tray: bool,
}

fn ui_of(sw: &Switcher) -> UiSettings {
    let place = sw.get("live_graph_place").and_then(Value::as_list).and_then(|l| {
        let n: Vec<f64> = l.iter().filter_map(|v| number(Some(v))).collect();
        (l.len() == 4 && n.len() == 4).then(|| [n[0], n[1], n[2], n[3]])
    });
    UiSettings {
        graph: graph_of(sw.get("graph")),
        listen: listen_of(sw.get("listen")),
        picker: picker_of(sw.get("picker")),
        make_way: sw.get("make_way").and_then(Value::as_str).filter(|w| *w == "hand").unwrap_or("auto").to_owned(),
        live_graph: sw.get("live_graph").is_none_or(truthy),
        live_graph_place: place,
        told_tray: sw.get("told_tray").is_some_and(truthy),
    }
}

// ---------------------------------------------------------------- Features

/// The 14 features: (key, the name in Select features, its part of the app). All of them show in Advanced, none in
/// Simple.
pub const FEATURES: [(&str, &str, &str); 14] = [
    ("adjust", "Adjust", "Target and Measurement"),
    ("other_meas", "Other measurements of this model", "Target and Measurement"),
    ("sources", "Sources (in Find)", "Target and Measurement"),
    ("trace", "Trace a graph image", "Target and Measurement"),
    ("graph_views", "View, Y range, Channels and Files", "Graph"),
    ("history", "History", "Graph"),
    ("manual", "Manual", "EQ method"),
    ("settings", "Settings", "EQ method"),
    ("handles", "The handles on the EQ graph", "Your result"),
    ("all_results", "All results", "Your result"),
    ("compare", "Keep to compare", "Your result"),
    ("update_profile", "Update a profile", "Your result"),
    ("hide_names", "Blind test", "Listen"),
    ("edit_profile", "Edit in Make an EQ", "Profiles"),
];

const MODES: [&str; 3] = ["simple", "advanced", "custom"];

/// The selection of features in use ("features" of settings.json).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
pub struct Features {
    /// "simple", "advanced" or "custom".
    pub mode: String,
    /// Custom's ticks.
    pub on: Vec<String>,
    /// "Hidden features use their default values".
    pub defaults: bool,
    /// The features in sight now.
    pub shown: Vec<String>,
}

fn known(key: &str) -> bool {
    FEATURES.iter().any(|(k, _, _)| *k == key)
}

/// The settings' selection (features.read): anything else in there reads as Advanced (older installs keep every
/// part); a key no longer a feature (an older version's "sliders") is left out.
fn read_mode(s: &Dict) -> (String, Vec<String>) {
    let f = s.get("features").and_then(Value::as_dict);
    let mode =
        f.and_then(|f| f.get("mode")).and_then(Value::as_str).filter(|m| MODES.contains(m)).unwrap_or("advanced");
    let mut on: Vec<String> = f
        .and_then(|f| f.get("on"))
        .and_then(Value::as_list)
        .map(|l| l.iter().filter_map(Value::as_str).filter(|k| known(k)).map(str::to_owned).collect())
        .unwrap_or_default();
    on.sort();
    on.dedup();
    (mode.to_owned(), on)
}

/// "Hidden features use their default values" (features.read_defaults): an older version's pair {"simple", "custom"}
/// reads as Custom's tick when Custom is the selection; else ticked.
fn read_defaults(s: &Dict) -> bool {
    let f = s.get("features").and_then(Value::as_dict);
    match f.and_then(|f| f.get("defaults")) {
        Some(Value::Bool(b)) => *b,
        Some(Value::Dict(d))
            if f.and_then(|f| f.get("mode")).and_then(Value::as_str) == Some("custom")
                && matches!(d.get("custom"), Some(Value::Bool(_))) =>
        {
            d.get("custom").is_some_and(truthy)
        }
        _ => true,
    }
}

fn shown_of(mode: &str, on: &[String]) -> Vec<String> {
    match mode {
        "advanced" => FEATURES.iter().map(|(k, _, _)| (*k).to_owned()).collect(),
        "custom" => on.to_vec(),
        _ => Vec::new(),
    }
}

pub fn features_of(s: &Dict) -> Features {
    let (mode, on) = read_mode(s);
    Features { shown: shown_of(&mode, &on), defaults: read_defaults(s), mode, on }
}

/// The boxes of Make an EQ's Settings fold, in their order (eq_settings.py's form and adv_form): what "eq settings"
/// puts aside.
pub fn settings_paths() -> Vec<String> {
    let mut out: Vec<String> = [
        "scoring.band_hz.0",
        "scoring.band_hz.1",
        "scoring.pick",
        "scoring.ear_db",
        "best_fit.filter_counts",
        "best_fit.low_shelf",
        "best_fit.bands.freqs",
        "best_fit.bands.q",
        "best_fit.bands.gain_min",
        "best_fit.bands.gain_max",
        "best_fit.bands.step",
        "best_fit.freq_range.0",
        "best_fit.freq_range.1",
        "best_fit.gain_min",
        "best_fit.gain_max",
        "best_fit.q_min",
        "best_fit.q_max",
    ]
    .iter()
    .map(|p| (*p).to_owned())
    .collect();
    out.extend(exports::FORMATS.iter().map(|f| format!("export.{f}")));
    out.extend(["site.sample_rate".to_owned(), "performance.cores".to_owned()]);
    out
}

/// What Your EQ app sets (eq_page_kept.app_values): its layout, a graphic app's sliders and the file types; nothing
/// with no app chosen yet.
fn app_values(cfg: &Value) -> Vec<(String, Value)> {
    let key = cfg.get("eq_app").and_then(Value::as_str).unwrap_or("");
    if key.is_empty() {
        return Vec::new();
    }
    let row = eqset::eq_apps::listing().into_iter().find(|a| a.key == key);
    let mut out = vec![("best_fit.layout".to_owned(), Value::from(row.as_ref().map_or("any", |a| a.layout.as_str())))];
    if let Some(a) = row.as_ref().filter(|a| a.kind == eqset::eq_apps::Kind::Graphic) {
        let d = |k: &str| eqset::settings::default_of(&format!("best_fit.bands.{k}")).cloned().unwrap_or_default();
        let rules = eqset::settings::Rules::this_pc();
        let lim =
            |p: &str, min: bool, or: f64| rules.limit(p).map_or(or, |l| if min { l.min.f64() } else { l.max.f64() });
        let (g0, g1) = match a.bands_gain {
            Some([lo, hi]) => (lo.value(), hi.value()),
            None => (d("gain_min"), d("gain_max")),
        };
        let lo = lim("best_fit.bands.gain_min", true, -1e9);
        let hi = lim("best_fit.bands.gain_max", false, 1e9);
        let gain_min = if py::as_f64(&g0).is_some_and(|g| g >= lo) { g0 } else { Value::from(lo) };
        let gain_max = if py::as_f64(&g1).is_some_and(|g| g <= hi) { g1 } else { Value::from(hi) };
        out.push(("best_fit.bands.gain_min".to_owned(), gain_min));
        out.push(("best_fit.bands.gain_max".to_owned(), gain_max));
        let step = a.bands_step.map_or_else(|| d("step"), |s| s.value());
        out.push(("best_fit.bands.step".to_owned(), step));
    }
    let file = row.as_ref().and_then(|a| a.file.clone()).unwrap_or_else(|| "apo".to_owned());
    out.extend(exports::FORMATS.iter().map(|f| (format!("export.{f}"), Value::Bool(*f == file))));
    out
}

/// The paths that choosing another EQ app forgets among the values put aside (eq_page_kept.APP_PATHS and the file
/// types): the new app's own stay when Settings shows.
fn app_paths() -> Vec<String> {
    let mut out: Vec<String> =
        ["best_fit.layout", "best_fit.bands.gain_min", "best_fit.bands.gain_max", "best_fit.bands.step"]
            .iter()
            .map(|p| (*p).to_owned())
            .collect();
    out.extend(exports::FORMATS.iter().map(|f| format!("export.{f}")));
    out
}

/// "eq adjust": the target adjustments put aside when any differs from the defaults (eq_page_kept._take_adjust).
fn take_adjust(cfg: &mut Value) -> Option<Value> {
    let d = eqset::settings::default_of("target_adjust")?.clone();
    let mine = cfg.get("target_adjust").cloned()?;
    if py::eq(&mine, &d) {
        return None;
    }
    set_path(cfg, "target_adjust", d);
    Some(mine)
}

fn give_adjust(cfg: &mut Value, mine: &Value) {
    let (Some(Value::Dict(d)), Value::Dict(mine)) = (eqset::settings::default_of("target_adjust"), mine) else {
        return;
    };
    let mut back = d.clone();
    for (k, v) in mine {
        if back.contains_key(k) {
            back.insert(k.clone(), v.clone());
        }
    }
    set_path(cfg, "target_adjust", Value::Dict(back));
}

/// "eq settings" (eq_page_kept._take_settings): only what differs from the defaults (or from what Your EQ app sets),
/// and not an automatic value the automatic settings fill; the automatic settings' tick and your own values of them.
fn take_settings(cfg: &mut Value) -> Option<Value> {
    let defaults = eqset::settings::defaults();
    let app = app_values(cfg);
    let auto = cfg.get("auto").cloned().unwrap_or_default();
    let manual: Vec<String> = auto
        .get("manual")
        .and_then(Value::as_list)
        .map(|l| l.iter().filter_map(Value::as_str).map(str::to_owned).collect())
        .unwrap_or_default();
    let enabled = auto.get("enabled").is_some_and(truthy);
    let filled: Vec<&str> = if enabled {
        eqset::settings::AUTO_PATHS
            .iter()
            .flat_map(|(_, ps)| ps.iter().copied())
            .filter(|p| !manual.iter().any(|m| m == p))
            .collect()
    } else {
        Vec::new()
    };
    let default =
        |p: &str| app.iter().find(|(k, _)| k == p).map(|(_, v)| v.clone()).or_else(|| get_path(defaults, p).cloned());
    let mut mine = Dict::new();
    for p in settings_paths() {
        if filled.contains(&p.as_str()) {
            continue;
        }
        let now = get_path(cfg, &p).cloned();
        let differs = match (&now, default(&p)) {
            (Some(a), Some(b)) => !py::eq(a, &b),
            (None, None) => false,
            _ => true,
        };
        if differs {
            mine.insert(p.clone(), now.unwrap_or_default());
        }
    }
    let d_enabled = get_path(defaults, "auto.enabled").is_some_and(truthy);
    if mine.is_empty() && manual.is_empty() && enabled == d_enabled {
        return None;
    }
    for p in mine.keys().cloned().chain(manual.iter().cloned()).collect::<Vec<_>>() {
        if let Some(d) = default(&p) {
            set_path(cfg, &p, d);
        }
    }
    let mut was = Dict::new();
    was.insert("enabled".to_owned(), Value::Bool(enabled));
    was.insert("manual".to_owned(), Value::List(manual.iter().map(|m| Value::from(m.as_str())).collect()));
    was.insert("values".to_owned(), Value::Dict(mine));
    let mut a = auto.as_dict().cloned().unwrap_or_default();
    a.insert("enabled".to_owned(), Value::Bool(d_enabled));
    a.insert("manual".to_owned(), Value::List(Vec::new()));
    set_path(cfg, "auto", Value::Dict(a));
    Some(Value::Dict(was))
}

fn give_settings(cfg: &mut Value, was: &Value) {
    let Value::Dict(was) = was else { return };
    let paths = settings_paths();
    let empty = Dict::new();
    let values = was.get("values").and_then(Value::as_dict).unwrap_or(&empty);
    for (p, v) in values {
        if paths.contains(p) {
            set_path(cfg, p, v.clone());
        }
    }
    // (a layout put aside by an older version, which had a control for it: with no app or "other", the entry of Your
    // EQ app that sets it; a listed app keeps its own)
    let layout = values.get("best_fit.layout").cloned();
    let app = cfg.get("eq_app").and_then(Value::as_str).unwrap_or("").to_owned();
    let listed =
        eqset::settings::choices_of("best_fit.layout").is_some_and(|c| layout.as_ref().is_some_and(|l| c.contains(l)));
    if listed && (app.is_empty() || app == eqset::eq_apps::OTHER) {
        if let Some(l) = layout {
            set_path(cfg, "best_fit.layout", l);
        }
        eqset::settings::app_sets_layout(cfg);
    }
    let manual: Vec<Value> = was
        .get("manual")
        .and_then(Value::as_list)
        .map(|l| l.iter().filter(|m| m.as_str().is_some_and(|m| paths.iter().any(|p| p == m))).cloned().collect())
        .unwrap_or_default();
    let mut auto = cfg.get("auto").and_then(Value::as_dict).cloned().unwrap_or_default();
    // (values put aside by an older version may have them off)
    auto.insert("enabled".to_owned(), Value::Bool(true));
    auto.insert("manual".to_owned(), Value::List(manual));
    set_path(cfg, "auto", Value::Dict(auto));
}

const GRAPH_DEFAULTS: [(&str, &str); 2] = [("view", "abs"), ("y", "auto")];

/// "eq graph" (eq_page_kept._take_graph): View, Y range and Channels that differ from the defaults.
fn take_graph(sw: &mut Switcher) -> Option<Value> {
    let g = sw.get("graph").and_then(Value::as_dict).cloned().unwrap_or_default();
    let mut mine = Dict::new();
    for (k, d) in GRAPH_DEFAULTS {
        if let Some(v) = g.get(k).filter(|v| v.as_str() != Some(d)) {
            mine.insert(k.to_owned(), v.clone());
        }
    }
    if let Some(v) = g.get("channels").filter(|v| !matches!(v, Value::Bool(false))) {
        mine.insert("channels".to_owned(), v.clone());
    }
    if mine.is_empty() {
        return None;
    }
    let mut g = g;
    for (k, d) in GRAPH_DEFAULTS {
        g.insert(k.to_owned(), Value::from(d));
    }
    g.insert("channels".to_owned(), Value::Bool(false));
    sw.settings_mut().insert("graph".to_owned(), Value::Dict(g));
    Some(Value::Dict(mine))
}

fn give_graph(sw: &mut Switcher, mine: &Value) {
    let Value::Dict(mine) = mine else { return };
    let mut g = sw.get("graph").and_then(Value::as_dict).cloned().unwrap_or_default();
    for (k, v) in mine {
        if ["view", "y", "channels"].contains(&k.as_str()) {
            g.insert(k.clone(), v.clone());
        }
    }
    sw.settings_mut().insert("graph".to_owned(), Value::Dict(g));
}

/// The kept values (features.settle): each feature's own values follow the selection: hidden, with "Hidden features
/// use their default values" ticked, its defaults in use and yours put aside (the first ones put aside stay); shown
/// again, or the box cleared, yours back. `cfg`: Make an EQ's settings (none when Make an EQ has never opened: its
/// values stay as they are until a later features_set). The names that changed.
fn settle(sw: &mut Switcher, mut cfg: Option<&mut Value>) -> Vec<String> {
    let f = features_of(sw.settings());
    let mut kept = sw.get("features_kept").and_then(Value::as_dict).cloned().unwrap_or_default();
    let mut changed = Vec::new();
    for (name, key) in [("eq adjust", "adjust"), ("eq settings", "settings"), ("eq graph", "graph_views")] {
        let graph = name == "eq graph";
        if f.defaults && !f.shown.iter().any(|k| k == key) {
            let mine = match name {
                "eq graph" => take_graph(sw),
                "eq adjust" => cfg.as_deref_mut().and_then(take_adjust),
                _ => cfg.as_deref_mut().and_then(take_settings),
            };
            if let Some(mine) = mine {
                kept.entry(name.to_owned()).or_insert(mine);
                changed.push(name.to_owned());
            }
        } else if (graph || cfg.is_some())
            && let Some(mine) = kept.shift_remove(name)
        {
            match (name, cfg.as_deref_mut()) {
                ("eq graph", _) => give_graph(sw, &mine),
                ("eq adjust", Some(c)) => give_adjust(c, &mine),
                (_, Some(c)) => give_settings(c, &mine),
                _ => {}
            }
            changed.push(name.to_owned());
        }
    }
    sw.settings_mut().insert("features_kept".to_owned(), Value::Dict(kept));
    changed
}

/// features_set's argument: a selection chosen (mode, with Custom's ticks or the ones it had), the tick "Hidden
/// features use their default values", or Your EQ app chosen.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
pub struct FeaturesArgs {
    /// "simple", "advanced" or "custom" (none: the selection stays).
    #[serde(default)]
    #[ts(optional)]
    pub mode: Option<String>,
    /// Custom's ticks (none: the ones it had; a first Custom starts from what was in sight).
    #[serde(default)]
    #[ts(optional)]
    pub on: Option<Vec<String>>,
    #[serde(default)]
    #[ts(optional)]
    pub defaults: Option<bool>,
    /// Your EQ app was chosen: the layout, sliders and file types put aside are forgotten (the new app's stay).
    #[serde(default)]
    #[ts(optional)]
    pub app_chosen: Option<bool>,
    /// Make an EQ's settings shown now (none: the saved ones).
    #[serde(default)]
    #[ts(optional, type = "Record<string, unknown>")]
    pub settings: Option<Value>,
}

/// What a selection changed: the selection in use, and Make an EQ's settings with the values put aside or given back
/// (none when Make an EQ has never opened).
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct FeaturesSet {
    pub features: Features,
    #[ts(type = "Record<string, unknown> | null")]
    pub settings: Option<Value>,
    /// The kept values that were put aside or given back ("eq adjust", "eq settings", "eq graph").
    pub changed: Vec<String>,
}

/// Settings › Features (SH-FE-01 to 09, SW-182): a selection chosen, or the tick of "Hidden features use their
/// default values", applies at once and is saved; each hidden feature's values put aside or given back.
pub fn features_set(s: &Studio, a: FeaturesArgs) -> Result<FeaturesSet, CmdError> {
    let part = shell(s)?;
    let mut cfg = match a.settings.as_ref() {
        Some(v @ Value::Dict(_)) => Some(s.rules.with_auto(v)),
        _ if s.places.eq_settings.is_file() => Some(s.load_settings()?),
        _ => None,
    };
    let (features, changed) = part.with_sw(s, |sw| {
        let before = features_of(sw.settings());
        if a.mode.is_some() || a.on.is_some() || a.defaults.is_some() {
            let mode = a.mode.clone().filter(|m| MODES.contains(&m.as_str())).unwrap_or(before.mode.clone());
            let mut on: Vec<String> = match &a.on {
                Some(on) => on.iter().filter(|k| known(k)).cloned().collect(),
                None if mode == "custom" && before.on.is_empty() => before.shown.clone(),
                None => before.on.clone(),
            };
            on.sort();
            on.dedup();
            let mut f = Dict::new();
            f.insert("mode".to_owned(), Value::from(mode.as_str()));
            f.insert("on".to_owned(), Value::List(on.iter().map(|k| Value::from(k.as_str())).collect()));
            f.insert("defaults".to_owned(), Value::Bool(a.defaults.unwrap_or(before.defaults)));
            sw.settings_mut().insert("features".to_owned(), Value::Dict(f));
        }
        if a.app_chosen.unwrap_or(false)
            && let Some(Value::Dict(kept)) = sw.settings_mut().get_mut("features_kept")
            && let Some(Value::Dict(mine)) = kept.get_mut("eq settings")
            && let Some(Value::Dict(values)) = mine.get_mut("values")
        {
            for p in app_paths() {
                values.shift_remove(&p);
            }
        }
        let changed = settle(sw, cfg.as_mut());
        // (saved whole, the kept values with it, and every window told)
        let f = sw.get("features").cloned().unwrap_or_default();
        let saved = sw.set("features", f, true);
        (saved.map(|()| features_of(sw.settings())), changed)
    });
    let features = features.map_err(|e| words(e.to_string()))?;
    // (after Load a backup its own settings of Make an EQ stay as they are too, until the restart)
    let stopped = part.stopped.load(std::sync::atomic::Ordering::SeqCst);
    if let Some(c) = cfg.as_ref().filter(|_| !stopped && changed.iter().any(|n| n != "eq graph")) {
        s.save_settings(c)?;
    }
    Ok(FeaturesSet { features, settings: cfg, changed })
}

// ---------------------------------------------------------------- the shell's state for every window

/// app_state's argument: the window shows now (Equalizer APO's folder is probed for writing only then and after an
/// APO change).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct AppStateArgs {
    #[serde(default)]
    #[ts(optional)]
    pub probe: Option<bool>,
}

/// Equalizer APO as the screens show it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
pub struct ApoState {
    pub found: bool,
    pub writable: bool,
    /// config.txt includes AutoEQ Studio.
    pub linked: bool,
    pub config: Option<String>,
    pub profiles: Option<String>,
    pub configurator: bool,
    /// Settings' card: its state line, green when linked (else with the warning symbol), and "Config folder: …".
    pub state: String,
    pub folder_line: Option<String>,
}

/// The banner over the screens, and its button.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
pub struct Banner {
    pub words: String,
    pub button: String,
    /// "download", "folder", "setup" or "configurator".
    pub action: String,
    /// Settings shows it too (its card doesn't say it): "isn't linked" shows on Devices and Profiles only.
    pub on_settings: bool,
}

/// The compare bar over every screen while a device's EQ is off for now.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
pub struct CompareBar {
    pub title: String,
    pub words: String,
    pub button: String,
}

/// Everything the shell's windows show of the app (SH-WN-02, SH-BN, SH-SE, SW-003 to 009).
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct AppState {
    /// The screen shown last ("eq", "devices", "profiles", "settings").
    pub page: String,
    /// "Version <v> · installed" or "· portable (<folder>)".
    pub version: String,
    pub offline: bool,
    pub notify: bool,
    pub hotkey: String,
    pub hotkey_note: String,
    pub onoff_hotkey: String,
    pub onoff_note: String,
    pub onoff_matched: bool,
    pub profiles_matched: bool,
    /// Start with Windows: this copy's Run value is there (the registry is the truth).
    pub autostart: bool,
    /// Your files' folder, and whether it is the default (Documents\AutoEQ Studio) or one you chose.
    pub files_folder: String,
    pub files_custom: bool,
    pub features: Features,
    pub apo: ApoState,
    /// Devices', Profiles' and Settings' banner.
    pub banner: Option<Banner>,
    /// Make an EQ's: only while the device that plays has an EQ on that can't play, so that who only makes files never
    /// sees it.
    pub eq_banner: Option<Banner>,
    pub compare: Option<CompareBar>,
    pub ui: UiSettings,
    /// The file pickers' start folders and names: Documents (backups), Save a backup's name, Import EQ files' folder.
    pub documents: String,
    pub backup_name: String,
    pub import_folder: String,
}

fn apo_state(part: &ShellPart, sw: &Switcher, probe: bool) -> ApoState {
    let apo = sw.apo();
    let found = apo.found();
    let writable = {
        let mut known = crate::eq::lock(&part.writable);
        match *known {
            Some(w) if !probe => w,
            _ => {
                let w = found && apo.writable();
                *known = Some(w);
                w
            }
        }
    };
    let linked = found && apo.includes_studio().unwrap_or(false);
    let state = if !found {
        switcher::compare::NO_APO_FOLDER
    } else if linked {
        "✓ Linked to Equalizer APO"
    } else {
        "Not linked to Equalizer APO"
    };
    let config = apo.config.as_ref().map(|c| c.to_string_lossy().into_owned());
    ApoState {
        found,
        writable,
        linked,
        folder_line: config.as_ref().filter(|_| found).map(|c| format!("Config folder: {c}")),
        profiles: found.then(|| apo.profiles().to_string_lossy().into_owned()),
        config,
        configurator: apo.configurator().is_some(),
        state: state.to_owned(),
    }
}

fn banner_of(apo: &ApoState) -> Option<Banner> {
    let (words, button, action, on_settings) = if !apo.found {
        (
            "Equalizer APO is required. Install it, select your playback devices in its Configurator, then restart \
             Windows."
                .to_owned(),
            "Get Equalizer APO",
            "download",
            true,
        )
    } else if !apo.writable {
        (
            format!(
                "Cannot write to Equalizer APO's config folder ({}). Check your Windows folder permissions, then \
                 restart AutoEQ Studio.",
                apo.config.clone().unwrap_or_default()
            ),
            "Open APO's config folder",
            "folder",
            true,
        )
    } else if !apo.linked {
        (
            "Equalizer APO isn't linked to AutoEQ Studio, so EQ won't apply.".to_owned(),
            "Add AutoEQ Studio to APO",
            "setup",
            false,
        )
    } else {
        return None;
    };
    Some(Banner { words, button: button.to_owned(), action: action.to_owned(), on_settings })
}

/// Make an EQ's banner: none unless the device that plays has an EQ on that can't play (one off to compare isn't on).
fn eq_banner_of(sw: &Switcher, apo: &ApoState) -> Option<Banner> {
    let key = sw.playing_key()?;
    if !sw.eq_blocked(key) || sw.compare().is_some_and(|c| c.key == key) {
        return None;
    }
    banner_of(apo).or_else(|| {
        // (its card in Devices says this, so the other screens have no banner for it)
        let device = switcher::shown(sw.record(key));
        let (button, action) = if apo.configurator {
            ("Open APO's Configurator", "configurator")
        } else {
            ("Get Equalizer APO", "download")
        };
        Some(Banner {
            words: format!("Equalizer APO isn't installed on {device}, so EQ won't apply."),
            button: button.to_owned(),
            action: action.to_owned(),
            on_settings: false,
        })
    })
}

/// The shell's state for the windows: the settings screen's values, APO's state and banners, the compare bar, the
/// screens' own settings.
pub fn app_state(s: &Studio, a: AppStateArgs) -> Result<AppState, CmdError> {
    let part = shell(s)?;
    let notes = [part.keys.note(Which::Next), part.keys.note(Which::OnOff)];
    let autostart = winsys::autostart::is_on(&*part.registry, &part.exe);
    let places = &s.places;
    Ok(part.with_sw(s, |sw| {
        let apo = apo_state(&part, sw, a.probe.unwrap_or(false));
        let import_folder = if places.saved_eqs.is_dir() {
            places.saved_eqs.to_string_lossy().into_owned()
        } else if places.autoeq_output.is_dir() {
            places.autoeq_output.to_string_lossy().into_owned()
        } else {
            apo.config.clone().unwrap_or_default()
        };
        let page = sw.get("page").and_then(Value::as_str).filter(|p| PAGES.contains(p)).unwrap_or("eq");
        AppState {
            page: page.to_owned(),
            version: places.version_line(&part.version),
            offline: s.lists.net().offline(),
            notify: notify(sw),
            hotkey: text_of(sw, "hotkey"),
            onoff_hotkey: text_of(sw, "onoff_hotkey"),
            hotkey_note: notes[0].clone(),
            onoff_note: notes[1].clone(),
            onoff_matched: sw.get("onoff_matched").is_none_or(truthy),
            profiles_matched: sw.get("profiles_matched").is_some_and(truthy),
            autostart,
            files_folder: places.root.to_string_lossy().into_owned(),
            files_custom: !backup::userfiles::same_folder(&places.root, &places.default_files),
            features: features_of(sw.settings()),
            banner: banner_of(&apo),
            eq_banner: eq_banner_of(sw, &apo),
            apo,
            compare: sw.compare_bar().map(|words| CompareBar {
                title: switcher::compare::BAR_TITLE.to_owned(),
                words,
                button: switcher::compare::ENABLE_AGAIN.to_owned(),
            }),
            ui: ui_of(sw),
            documents: places.default_files.parent().map(|d| d.to_string_lossy().into_owned()).unwrap_or_default(),
            backup_name: backup::default_name(&*s.clock),
            import_folder,
        }
    }))
}

const PAGES: [&str; 4] = ["eq", "devices", "profiles", "settings"];

/// app_set_ui's argument: one of the window's own settings and its new value.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
pub struct SetUi {
    /// "page", "graph", "make_way", "live_graph", "live_graph_place", "picker", "listen" or "told_tray".
    pub key: String,
    /// graph and listen: their keys that change (the others kept); picker: a window's filters ({"target": {…}}).
    #[serde(default)]
    #[ts(type = "unknown")]
    pub value: Value,
}

/// A dict's own keys merged over the saved ones (the keys the app doesn't know are kept).
fn merged(saved: Option<&Value>, new: &Dict) -> Value {
    let mut out = saved.and_then(Value::as_dict).cloned().unwrap_or_default();
    for (k, v) in new {
        out.insert(k.clone(), v.clone());
    }
    Value::Dict(out)
}

/// One of the window's own settings saved without telling the other windows (a tab's click redrew every screen:
/// SH-WN-03).
pub fn app_set_ui(s: &Studio, a: SetUi) -> Result<(), CmdError> {
    let part = shell(s)?;
    let wrong = || CmdError::Missing { field: "value".to_owned() };
    part.with_sw(s, |sw| {
        let value = match (a.key.as_str(), &a.value) {
            ("page", Value::Str(p)) if PAGES.contains(&p.as_str()) => a.value.clone(),
            ("make_way", Value::Str(w)) if w == "auto" || w == "hand" => a.value.clone(),
            ("live_graph" | "told_tray", Value::Bool(_)) => a.value.clone(),
            ("live_graph_place", Value::Null) => Value::Null,
            ("live_graph_place", Value::List(l)) if l.len() == 4 && l.iter().all(|v| number(Some(v)).is_some()) => {
                a.value.clone()
            }
            ("graph" | "listen", Value::Dict(d)) => merged(sw.get(&a.key), d),
            ("picker", Value::Dict(_)) => {
                let mut now = sw.get("picker").cloned();
                for kind in [store::Kind::Target, store::Kind::Measurement] {
                    if a.value.get(kind.name()).is_some() {
                        now = Some(find::Filters::saved(Some(&a.value), kind).keep(now.as_ref(), kind));
                    }
                }
                now.unwrap_or_default()
            }
            (
                "page" | "make_way" | "live_graph" | "told_tray" | "live_graph_place" | "graph" | "listen" | "picker",
                _,
            ) => {
                return Err(wrong());
            }
            _ => return Err(words(format!("Unknown setting {}", a.key))),
        };
        sw.set(&a.key, value, false).map_err(|e| words(e.to_string()))
    })
}

// ---------------------------------------------------------------- Settings' tick boxes and keys

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct OnOff {
    pub on: bool,
}

/// The `offline` event: every window follows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct OfflineNow {
    pub offline: bool,
}

/// Offline (SH-ON-01, 02): no internet connection anywhere in the app; saved; every window told. No message.
pub fn app_set_offline(s: &Studio, a: OnOff) -> Result<(), CmdError> {
    let part = shell(s)?;
    s.lists.net().set_offline(a.on);
    part.with_sw(s, |sw| sw.set("offline", Value::Bool(a.on), true)).map_err(|e| words(e.to_string()))?;
    emit(s, "offline", &OfflineNow { offline: a.on });
    Ok(())
}

/// "Show a notification when the EQ changes": every EQ message in the tray follows it.
pub fn app_set_notify(s: &Studio, a: OnOff) -> Result<(), CmdError> {
    shell(s)?.with_sw(s, |sw| sw.set("notify", Value::Bool(a.on), true)).map_err(|e| words(e.to_string()))
}

/// Start with Windows' tick box: its outcome, and the box "Start with Windows"'s words when Windows refused.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
pub struct Autostart {
    pub on: bool,
    pub error: Option<String>,
}

/// Start with Windows (SH-AS-01): this copy's Run value written or deleted; "Couldn't update setting: <error>"; the
/// outcome (the registry's) saved as "autostart".
pub fn app_set_autostart(s: &Studio, a: OnOff) -> Result<Autostart, CmdError> {
    let part = shell(s)?;
    let error =
        winsys::autostart::set(&*part.registry, &part.exe, a.on).err().map(|e| winsys::autostart::couldnt_update(&e));
    let on = winsys::autostart::is_on(&*part.registry, &part.exe);
    part.with_sw(s, |sw| sw.set("autostart", Value::Bool(on), true)).map_err(|e| words(e.to_string()))?;
    Ok(Autostart { on, error })
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SetHotkey {
    pub which: Hotkey,
    /// Qt's key text ("Ctrl+Alt+E"; "" for none).
    pub text: String,
}

impl Default for SetHotkey {
    fn default() -> SetHotkey {
        SetHotkey { which: Hotkey::Next, text: String::new() }
    }
}

/// What a key box keeps: the key saved (the new one, or the one before when Windows refused it), and its note.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
pub struct HotkeySet {
    pub key: String,
    pub note: String,
}

/// A new hotkey from Settings (SH-HK-06, 07): registered, or refused (the key before registered again, the box shows
/// it and its note says why); saved; the note told (hotkey-note).
pub fn app_set_hotkey(s: &Studio, a: SetHotkey) -> Result<HotkeySet, CmdError> {
    let part = shell(s)?;
    let which = a.which.which();
    let saved = part.with_sw(s, |sw| text_of(sw, which.setting()));
    let key = part.keys.change(which, &a.text, &saved);
    let note = part.keys.note(which);
    part.with_sw(s, |sw| sw.set(which.setting(), Value::from(key.as_str()), true)).map_err(|e| words(e.to_string()))?;
    emit(s, "hotkey-note", &HotkeyNote { which: a.which, note: note.clone() });
    Ok(HotkeySet { key, note })
}

/// Which Match loudness tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum Matched {
    /// "Match loudness when EQ is off".
    Onoff,
    /// "Match loudness of a device's profiles".
    Profiles,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SetMatched {
    pub which: Matched,
    pub on: bool,
}

impl Default for SetMatched {
    fn default() -> SetMatched {
        SetMatched { which: Matched::Onoff, on: true }
    }
}

/// Both Match loudness ticks (SH-SE-03, SW-057, 060, 061, 064): saved, and switcher.txt written again.
pub fn sw_set_matched(s: &Studio, a: SetMatched) -> Result<(), CmdError> {
    shell(s)?
        .with_sw(s, |sw| match a.which {
            Matched::Onoff => sw.set_onoff_matched(a.on),
            Matched::Profiles => sw.set_profiles_matched(a.on),
        })
        .map_err(|e| words(e.to_string()))
}

// ---------------------------------------------------------------- your files' folder

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct FolderArgs {
    pub folder: String,
}

/// Change…'s folder (SH-SE-13, SW-105): why it can't hold your files (inside the program's folder, inside one of your
/// folders, not writable), or none.
pub fn files_folder_check(s: &Studio, a: FolderArgs) -> Result<Option<String>, CmdError> {
    if a.folder.is_empty() {
        return Err(CmdError::Missing { field: "folder".to_owned() });
    }
    Ok(backup::userfiles::problem_with(&s.places, Path::new(&a.folder)))
}

/// What Change… would move: the files now in your folder (Targets, Measurements, Saved EQs), and whether the folder
/// chosen is the one in use (then nothing happens).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
pub struct FolderCount {
    pub same: bool,
    pub count: usize,
}

pub fn files_folder_count(s: &Studio, a: FolderArgs) -> Result<FolderCount, CmdError> {
    let new = PathBuf::from(&a.folder);
    let same = backup::userfiles::same_folder(&new, &s.places.root);
    let count =
        if same { 0 } else { backup::userfiles::count_files(&backup::userfiles::change_pairs(&s.places.root, &new)) };
    Ok(FolderCount { same, count })
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct FolderChange {
    pub folder: String,
    /// "Move and start again" (else "Use it and do not move them", or the folder had no files to move).
    #[serde(default, rename = "move")]
    #[ts(optional, rename = "move")]
    pub move_files: Option<bool>,
}

/// What Change… did: the counts of the move (the page says "Moved N file(s) to <folder>." and the renamed ones), and
/// whether the app starts again now (false: the same folder, nothing changed).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
pub struct FolderChanged {
    pub moved: backup::Moved,
    pub folder: String,
    pub restart: bool,
}

/// Change… of your files' folder (SH-SE-13, SW-106, 107), after the page's question: the files moved when asked (a
/// move never replaces a file; an error: "Couldn't move all files (<error>). Still using <old>; files already moved
/// are in <new>." and nothing is saved), the folder saved as "files_folder", then the app starts again (the page asks
/// for it after its message). Also the first opening's move to a folder you selected (files_move_old moved the files;
/// this saves the folder, move false).
pub fn files_folder_change(s: &Studio, a: FolderChange) -> Result<FolderChanged, CmdError> {
    let part = shell(s)?;
    let (old, new) = (s.places.root.clone(), PathBuf::from(&a.folder));
    if a.folder.is_empty() || backup::userfiles::same_folder(&new, &old) {
        return Ok(FolderChanged {
            moved: backup::Moved::default(),
            folder: old.to_string_lossy().into_owned(),
            restart: false,
        });
    }
    if let Some(problem) = backup::userfiles::problem_with(&s.places, &new) {
        return Err(words(problem));
    }
    let mut moved = backup::Moved::default();
    if a.move_files.unwrap_or(false) {
        let pairs = backup::userfiles::change_pairs(&old, &new);
        moved = backup::userfiles::move_all(&pairs, &[], &s.places.sources)
            .map_err(|e| words(backup::words::move_failed_on_change(&e, &old, &new)))?;
    }
    part.with_sw(s, |sw| sw.set(base::places::FILES_KEY, Value::from(a.folder.as_str()), true))
        .map_err(|e| words(e.to_string()))?;
    Ok(FolderChanged { moved, folder: a.folder, restart: true })
}

/// Your files' "Open the folder" (SH-SE-11): made if missing; "Couldn't open <folder>: <error>" (the box "Your files").
pub fn files_open_folder(s: &Studio) -> Result<(), CmdError> {
    let folder = s.places.root.clone();
    let say = |e: &dyn std::fmt::Display| words(format!("Couldn't open {}: {e}", folder.display()));
    base::files::make_folder(&folder)
        .map_err(|e| say(&base::words::os_words(&e, base::words::Call::Windows, &folder)))?;
    programs::open(&*s.shell, &Target::Folder(folder.clone())).map_err(|e| say(&e))
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct OpenUrl {
    pub url: String,
}

/// A web page in your browser (web addresses only); offline: "Offline: untick Offline in Settings to open websites"
/// (the window's message line), nothing opened.
pub fn open_url(s: &Studio, a: OpenUrl) -> Result<(), CmdError> {
    if s.lists.net().offline() {
        return Err(CmdError::Offline { words: net::OFFLINE_WEBSITES.to_owned() });
    }
    programs::open(&*s.shell, &Target::Web(a.url)).map_err(|e| words(e.to_string()))
}

/// The app started again: the page asks for it once its message about Load a backup, or about a new folder for your
/// files, is closed.
pub fn app_restart(s: &Studio) -> Result<(), CmdError> {
    shell(s)?;
    crate::shell::restart(s);
    Ok(())
}

// ---------------------------------------------------------------- the tables

pub const COMMANDS: &[Command] = &[
    Command::new::<OnOff, ()>("app_set_notify"),
    Command::new::<OnOff, Autostart>("app_set_autostart"),
    Command::new::<SetHotkey, HotkeySet>("app_set_hotkey"),
    Command::new::<SetMatched, ()>("sw_set_matched"),
    Command::new::<FolderArgs, Option<String>>("files_folder_check"),
    Command::new::<FolderArgs, FolderCount>("files_folder_count"),
    Command::new::<FolderChange, FolderChanged>("files_folder_change"),
    Command::new::<NoArgs, ()>("files_open_folder"),
    Command::new::<FeaturesArgs, FeaturesSet>("features_set"),
    Command::new::<NoArgs, ()>("app_restart"),
];

/// hotkey-note: a hotkey's note in Settings changed.
pub const EVENTS: &[Event] = &[Event::new::<HotkeyNote>("hotkey-note")];

/// The shell's commands whose rows are in windows.rs's table.
pub const APP_STATE: Command = Command::new::<AppStateArgs, AppState>("app_state");
pub const APP_SET_UI: Command = Command::new::<SetUi, ()>("app_set_ui");
pub const APP_SET_OFFLINE: Command = Command::new::<OnOff, ()>("app_set_offline");
pub const OPEN_URL: Command = Command::new::<OpenUrl, ()>("open_url");
pub const NOTICES_TAKE: Command = Command::new::<NoArgs, Vec<String>>("notices_take");
/// The `offline` event's payload (windows.rs's row).
pub const OFFLINE: Event = Event::new::<OfflineNow>("offline");
