//! Make an EQ's settings (app\eq\settings.py): their defaults, the limits and choices each one allows, and reading and
//! saving them (data\eq\settings.json). A settings object ("cfg") always has every key of the defaults, with values
//! in range: `load`, `with_auto` and `clamp` make sure of that, whatever a hand edit or an older version left in the
//! file; every other key a file has is kept and written back.
//!
//! Settings are addressed by dotted paths ("best_fit.q_max", "scoring.band_hz.1": the second item of a list): the
//! settings boxes, the limits, the choices and the automatic settings use them.
//!
//! The CPU cores' ceiling is this PC's count of logical processors (`Rules::this_pc`); a test or a fixture names its
//! own (`Rules::for_cpus`).

use std::io;
use std::path::Path;
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use base::files;
use base::pyjson::{self, Dict, Value};
use serde::Serialize;
use ts_rs::TS;

use crate::py::{self, Num};
use crate::{eq_apps, layouts};

pub use crate::py::{get_path, set_path};

/// The EQ methods: (key, name). A History run made with an earlier method keeps its "mode" ("site_sweep",
/// "site_single").
pub const MODES: &[(&str, &str)] = &[("best_fit", "Best fit")];

/// The defaults, as json.dumps of settings.py's DEFAULTS reads them back (an int and a float kept apart: 0.0, 105).
/// - eq_app: the EQ app or device the EQ is for (eq_apps); "" = not chosen yet, "other" and the other generic
///   entries = not listed.
/// - site: how the curves are made before a fit (the level of the two curves set equal around norm_hz, a light
///   smoothing). Only the sample rate has a box: the others are fixed (`clamp`); no other value did better for Best
///   fit (BENCHMARKS.md, the curve values, 2026-12-04).
/// - best_fit.low_shelf_freq (where the low shelf's corner can go) and fight_penalty (each value is tried with every
///   boost and Q limit; the automatic settings set it for each run) are fixed (FIXED); gain_penalty, treble_guard,
///   high_shelf and scoring.priority have no box (the tests never found better values).
/// - best_fit.layout: what the filters are for (layouts): "any" (a parametric EQ), fixed bands (a graphic EQ: only
///   the gains are fitted, within its sliders' range and step; "bands": your own frequencies and Q) or a device (its
///   number of filters and ranges). Only Your EQ app sets it (`app_sets_layout`).
/// - export: the file types Save filters writes; preamp_rounding, extra_headroom, q_decimals and convolution_rate
///   are fixed (FIXED).
/// - rig_convert: a measurement and a target from different rigs (a 711 measurement, a 5128 target): the target
///   is converted to the measurement's rig when the rig data has that pair.
/// - library.folders: the folders This PC's search looks in; none: Downloads, Documents, Desktop, Music.
/// - databases: those turned off, optional ones turned on (none today), pages you added, the added ones turned off.
/// - history: keep the saved EQs or every run's; say under Measurement when it was EQ'd before.
/// - auto: the settings fitted to the measurement and target (autoset); manual: those you changed, which keep their
///   values.
const DEFAULTS_TEXT: &str = r#"{
 "mode": "best_fit",
 "eq_app": "",
 "files": {"active_target": "", "excluded": []},
 "site": {"scale_smoothing": 0.2, "smooth_level": 3, "normalization": "Hz~", "norm_hz": 500, "norm_db": 60,
          "phon_table": "ISO 226:2023", "sample_rate": 48000},
 "target_adjust": {"tilt": 0.0, "bass_gain": 0.0, "bass_freq": 105, "bass_q": 0.707, "halftilt_gain": 0.0,
                   "halftilt_freq": 630, "ear_gain": 0.0, "ear_freq": 3000, "ear_q": 1.0, "treble_gain": 0.0,
                   "treble_freq": 2500, "treble_q": 0.42, "air_gain": 0.0, "air_freq": 10000, "air_q": 0.707},
 "scoring": {"band_hz": [20, 10000], "pick": "audible", "ear_db": 0.25, "priority": ["n_filters", "max_q", "max_boost"]},
 "best_fit": {"filter_counts": [1, 2, 3, 4, 5, 6, 7, 8, 9, 10], "freq_range": [20, 16000], "gain_min": -12,
              "gain_max": [6, 9], "q_min": 0.5, "q_max": [1, 2, 3, 5], "low_shelf": false, "high_shelf": false,
              "low_shelf_freq": [20, 400], "high_shelf_freq": [1000, 16000], "gain_penalty": 5e-05,
              "treble_guard": 0.02, "fight_penalty": [0.003, 0.01], "layout": "any",
              "bands": {"freqs": [31.25, 62.5, 125, 250, 500, 1000, 2000, 4000, 8000, 16000], "q": 1.41, "gain_min": -12,
                        "gain_max": 12, "step": 0.1}},
 "export": {"apo": true, "graphic": false, "preamp_rounding": "safe", "extra_headroom": 0.0, "q_decimals": 3,
            "poweramp": false, "uapp": false, "soundsource": false, "voicemeeter": false, "rockbox": false,
            "convolution": false, "convolution_rate": 48000},
 "performance": {"cores": 0},
 "rig_convert": {"enabled": true},
 "library": {"folders": []},
 "databases": {"disabled": [], "enabled": [], "extra": [], "extra_off": []},
 "history": {"keep": "saved", "eqd_before": true},
 "auto": {"enabled": true, "manual": []}
}"#;

/// The default settings.
pub fn defaults() -> &'static Value {
    static DEFAULTS: OnceLock<Value> = OnceLock::new();
    DEFAULTS.get_or_init(|| pyjson::loads(DEFAULTS_TEXT).expect("the defaults are JSON (the fixtures check them)"))
}

/// A setting's default value (None for a path the defaults don't have).
pub fn default_of(path: &str) -> Option<&'static Value> {
    get_path(defaults(), path)
}

/// The settings the automatic configuration sets, per EQ method ("all": every method).
pub const AUTO_PATHS: &[(&str, &[&str])] = &[
    ("all", &["scoring.band_hz.1"]),
    (
        "best_fit",
        &[
            "best_fit.filter_counts",
            "best_fit.freq_range.1",
            "best_fit.gain_min",
            "best_fit.gain_max",
            "best_fit.q_max",
            "best_fit.low_shelf",
            "best_fit.high_shelf",
            "best_fit.fight_penalty",
            "scoring.pick",
            "scoring.ear_db",
        ],
    ),
];

/// Every automatic setting, once each, in AUTO_PATHS' order.
pub fn all_auto_paths() -> &'static [&'static str] {
    static ALL: OnceLock<Vec<&'static str>> = OnceLock::new();
    ALL.get_or_init(|| {
        let mut out: Vec<&'static str> = Vec::new();
        for path in AUTO_PATHS.iter().flat_map(|(_, paths)| paths.iter()) {
            if !out.contains(path) {
                out.push(path);
            }
        }
        out
    })
}

/// Settings with no box (the owner decided, 2026-12-05): each has its default value, whatever a settings file or a
/// backup has (`clamp`), and none is yours (`with_auto`). The penalties stay automatic: the automatic settings set
/// them for each run. (Values put aside by Features come back only into boxes there are.)
pub const FIXED: &[&str] = &[
    "best_fit.low_shelf_freq",
    "best_fit.fight_penalty",
    "export.convolution_rate",
    "export.preamp_rounding",
    "export.extra_headroom",
    "export.q_decimals",
];

// ---------------------------------------------------------------- limits and choices

/// A number setting's floor and ceiling, its unit, and whether it is whole ("int": rounded to whole numbers) or a
/// list ("list": the limits apply to each value).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, TS)]
pub struct Limit {
    #[ts(type = "number")]
    pub min: Num,
    #[ts(type = "number")]
    pub max: Num,
    #[ts(type = "string | null")]
    pub unit: Option<&'static str>,
    pub int: bool,
    pub list: bool,
}

impl Limit {
    const fn new(min: Num, max: Num, unit: Option<&'static str>) -> Limit {
        Limit { min, max, unit, int: false, list: false }
    }

    const fn int(self) -> Limit {
        Limit { int: true, ..self }
    }

    const fn list(self) -> Limit {
        Limit { list: true, ..self }
    }

    /// The limit as settings.py writes it for the page: {"min", "max"}, then "unit", "int" and "list" when it has them.
    pub fn value(&self) -> Value {
        let mut d = Dict::new();
        d.insert("min".to_owned(), self.min.value());
        d.insert("max".to_owned(), self.max.value());
        if let Some(unit) = self.unit {
            d.insert("unit".to_owned(), Value::from(unit));
        }
        if self.int {
            d.insert("int".to_owned(), Value::Bool(true));
        }
        if self.list {
            d.insert("list".to_owned(), Value::Bool(true));
        }
        Value::Dict(d)
    }
}

use Num::{Float as F, Int as I};

// Floors and ceilings: each one is a measured need, a hard limit of the code or file that uses the value, or a
// standard's range (the tools named are AutoEQ Local's, in Downloads\AutoEQ Local\app\tools\ with their data, so a
// limit can be checked again).
// - Frequencies: 20 Hz to 20 kHz, the range every curve in the app is on (a value outside it acts on no data).
// - Boost, cut and Q for Best fit, its fixed bands and the filter editor: what 99.9 % of 3,000 real measurements
//   need to reach their rig's target over the range the app scores (tools/limits_survey.py: boost 34.4 dB, cut
//   15.5 dB, the narrowest peak or dip Q 27.0). The editor also takes every EQ app's own range (Voicemeeter's cut to
//   -36 dB), so any EQ file can be loaded. The broadest Q: a peak as wide as 20 Hz to 20 kHz (10 octaves, Q 0.03).
// - Target adjustments: what 99.9 % of 3,120 pairs of published targets from the same database differ by
//   (tools/target_spread.py: tilt 3.63 dB/oct, bass 10.6, ear 13.2, treble 19.3, half-tilt 19.8, air 23.6 dB).
// - Picking: the audible limit 0.05 to 2 dB (closer than any EQ app keeps its numbers; plainly audible).
// - Best fit's filter counts: up to 32 (filter_count_test.py, fitted with up to 40: the simplest result within 0.1 dB
//   never took more than 22, and 36 to 40 changed what another unit gets by 0.003 dB).
// - Penalties: 1 is where a dB of penalty costs as much as a dB of error (beyond it the fit stops correcting).
const HZ: Limit = Limit::new(I(20), I(20000), Some("Hz"));
const Q: Limit = Limit::new(F(0.03), I(27), None);
const CUT: Limit = Limit::new(I(-16), I(0), Some("dB"));
const BOOST: Limit = Limit::new(I(0), I(35), Some("dB"));
const fn adjust(most: Num, unit: &'static str) -> Limit {
    let min = match most {
        I(i) => I(-i),
        F(x) => F(-x),
    };
    Limit::new(min, most, Some(unit))
}

/// The settings' limits (settings.LIMITS), with this many CPU cores at most.
fn settings_limits(cpus: usize) -> Vec<(&'static str, Limit)> {
    vec![
        ("target_adjust.tilt", adjust(F(3.7), "dB/oct")),
        ("target_adjust.bass_gain", adjust(I(11), "dB")),
        ("target_adjust.halftilt_gain", adjust(I(20), "dB")),
        ("target_adjust.ear_gain", adjust(I(14), "dB")),
        ("target_adjust.treble_gain", adjust(I(20), "dB")),
        ("target_adjust.air_gain", adjust(I(24), "dB")),
        ("target_adjust.bass_freq", HZ),
        ("target_adjust.halftilt_freq", HZ),
        ("target_adjust.ear_freq", HZ),
        ("target_adjust.treble_freq", HZ),
        ("target_adjust.air_freq", HZ),
        ("best_fit.filter_counts", Limit::new(I(1), I(32), None).int().list()),
        ("best_fit.freq_range.0", HZ),
        ("best_fit.freq_range.1", HZ),
        ("best_fit.gain_min", CUT),
        ("best_fit.gain_max", BOOST.list()),
        ("best_fit.q_min", Q),
        ("best_fit.q_max", Q.list()),
        ("best_fit.high_shelf_freq.0", HZ),
        ("best_fit.high_shelf_freq.1", HZ),
        ("best_fit.gain_penalty", Limit::new(I(0), I(1), None)),
        ("best_fit.treble_guard", Limit::new(I(0), I(1), None)),
        ("best_fit.bands.freqs", HZ.list()),
        ("best_fit.bands.q", Q),
        ("best_fit.bands.gain_min", CUT),
        ("best_fit.bands.gain_max", BOOST),
        ("scoring.ear_db", Limit::new(F(0.05), I(2), Some("dB"))),
        ("scoring.band_hz.0", HZ),
        ("scoring.band_hz.1", HZ),
        // (0 = all but one)
        ("performance.cores", Limit::new(I(0), I(cpus as i64), None).int()),
    ]
}

/// Number boxes outside the settings (the filter editor, Listen's tone, the tracer), for the same hints and checks.
/// The filter editor takes what Best fit makes and every EQ app's range (Voicemeeter cuts to -36 dB). The tracer's
/// axis boxes are a picture's gridline values, which can go past the audible range: up to 96 kHz (the highest a
/// 192 kHz recording holds) and ±194 dB (the loudest sound air carries undistorted); the range it saves is 20 Hz to
/// 20 kHz.
pub const UI_LIMITS: &[(&str, Limit)] = &[
    ("edit.freq", HZ),
    ("edit.gain", Limit::new(I(-36), I(35), Some("dB"))),
    ("edit.q", Q),
    ("tone.from", HZ.int()),
    ("tone.to", HZ.int()),
    ("trace.hz", Limit::new(I(1), I(96000), Some("Hz"))),
    ("trace.save", HZ),
    ("trace.db", Limit::new(I(-194), I(194), Some("dB"))),
];

/// A pair of "from" and "to" settings: from must be below to (strictly, when `strict`).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, TS)]
pub struct Pair {
    #[ts(type = "string")]
    pub lo: &'static str,
    #[ts(type = "string")]
    pub hi: &'static str,
    pub strict: bool,
}

impl Pair {
    /// As settings.py writes it for the page: [from, to, strict].
    pub fn value(&self) -> Value {
        Value::List(vec![Value::from(self.lo), Value::from(self.hi), Value::Bool(self.strict)])
    }
}

const fn strict(lo: &'static str, hi: &'static str) -> Pair {
    Pair { lo, hi, strict: true }
}

/// The settings' from/to pairs (a list of "to" values counts by its smallest).
pub const LIMIT_PAIRS: &[Pair] = &[
    strict("best_fit.freq_range.0", "best_fit.freq_range.1"),
    strict("best_fit.gain_min", "best_fit.gain_max"),
    strict("best_fit.q_min", "best_fit.q_max"),
    strict("best_fit.high_shelf_freq.0", "best_fit.high_shelf_freq.1"),
    strict("best_fit.bands.gain_min", "best_fit.bands.gain_max"),
    strict("scoring.band_hz.0", "scoring.band_hz.1"),
];

/// What each pair is called, for the message when a run can't use it.
pub const PAIR_NAMES: &[(&str, &str)] = &[
    ("best_fit.freq_range.0", "Filter frequency range"),
    ("best_fit.gain_min", "Gain range"),
    ("best_fit.q_min", "Q range"),
    ("best_fit.high_shelf_freq.0", "High shelf frequencies"),
    ("best_fit.bands.gain_min", "The sliders' range"),
    ("scoring.band_hz.0", "Fit range"),
];

/// What Settings calls each setting that can be automatic (Revert to defaults counts them, and the notes of the
/// automatic settings name them).
pub const AUTO_NAMES: &[(&str, &str)] = &[
    ("scoring.band_hz.1", "Fit up to"),
    ("best_fit.filter_counts", "Filter counts"),
    ("best_fit.freq_range.1", "Filters up to"),
    ("best_fit.gain_min", "Gain from"),
    ("best_fit.gain_max", "Gain \u{201c}to\u{201d} values"),
    ("best_fit.q_max", "Q \u{201c}to\u{201d} values"),
    ("best_fit.low_shelf", "Low shelf"),
    ("best_fit.high_shelf", "High shelf"),
    ("scoring.pick", "Best result"),
    ("scoring.ear_db", "Same sound below"),
];

/// The settings that are lists of texts: anything in them that isn't a text goes.
pub const TEXT_LISTS: &[&str] = &[
    "files.excluded",
    "library.folders",
    "databases.disabled",
    "databases.enabled",
    "databases.extra",
    "databases.extra_off",
    "auto.manual",
];

/// The three names of scoring.priority, in any order.
pub const PRIORITIES: &[&str] = &["n_filters", "max_q", "max_boost"];

/// Settings with a fixed set of values (the page's drop-downs): anything else goes back to the default.
pub fn choices() -> &'static [(&'static str, Vec<Value>)] {
    static CHOICES: OnceLock<Vec<(&'static str, Vec<Value>)>> = OnceLock::new();
    CHOICES.get_or_init(|| {
        let texts = |xs: &[&str]| xs.iter().map(|&x| Value::from(x)).collect::<Vec<_>>();
        let nums = |xs: &[Num]| xs.iter().map(|x| x.value()).collect::<Vec<_>>();
        vec![
            ("mode", MODES.iter().map(|(k, _)| Value::from(*k)).collect()),
            ("eq_app", eq_apps::choices().into_iter().map(Value::from).collect()),
            ("scoring.pick", texts(&["audible", "lowest"])),
            ("site.sample_rate", nums(&[I(44100), I(48000), I(88200), I(96000)])),
            ("history.keep", texts(&["saved", "all"])),
            ("best_fit.layout", layouts::keys().iter().map(|k| Value::from(k.as_str())).collect()),
            ("best_fit.bands.step", nums(&[F(0.1), F(0.5), I(1)])),
            ("target_adjust.bass_q", nums(&[F(0.4), F(0.5), F(0.6), F(0.707), F(0.8)])),
            ("target_adjust.ear_q", nums(&[F(0.4), F(0.707), I(1), F(1.414), I(2)])),
            ("target_adjust.treble_q", nums(&[F(0.42), F(0.5), F(0.6), F(0.707), F(0.8)])),
            ("target_adjust.air_q", nums(&[F(0.4), F(0.707), I(1), F(1.414), I(2)])),
        ]
    })
}

/// The values a setting may take, when it has a fixed set.
pub fn choices_of(path: &str) -> Option<&'static [Value]> {
    choices().iter().find(|(p, _)| *p == path).map(|(_, v)| v.as_slice())
}

/// This PC's count of logical processors (Python's os.cpu_count()): the CPU cores box's ceiling.
pub fn cpu_count() -> usize {
    std::thread::available_parallelism().map_or(1, |n| n.get())
}

// ---------------------------------------------------------------- the rules

/// The settings' rules for a PC with this many logical processors (the CPU cores box's ceiling).
#[derive(Clone, Debug)]
pub struct Rules {
    cpus: usize,
    limits: Vec<(&'static str, Limit)>,
}

/// Keys older versions saved, taken out at each load: the AutoEq method and the Website methods (out in 1.7.16),
/// the shell's own settings that once sat here, and settings that went.
const REMOVED: &[(&str, &[&str])] = &[
    ("best_fit", &["build", "random_starts", "seed_with_site", "start_filters", "start_keep", "start_add"]),
    ("scoring", &["tolerance_db"]),
    ("export", &["apo_folder", "apo_on_save", "apo_enable"]),
];

impl Rules {
    pub fn for_cpus(cpus: usize) -> Rules {
        Rules { cpus, limits: settings_limits(cpus) }
    }

    /// The rules for this PC.
    pub fn this_pc() -> &'static Rules {
        static THIS_PC: OnceLock<Rules> = OnceLock::new();
        THIS_PC.get_or_init(|| Rules::for_cpus(cpu_count()))
    }

    pub fn cpus(&self) -> usize {
        self.cpus
    }

    /// The settings' limits (settings.LIMITS), in their order.
    pub fn limits(&self) -> &[(&'static str, Limit)] {
        &self.limits
    }

    /// A setting's limit.
    pub fn limit(&self, path: &str) -> Option<&Limit> {
        self.limits.iter().find(|(p, _)| *p == path).map(|(_, l)| l)
    }

    /// Every number box's limits: the settings', then the other boxes' (what the page gets: settings.py's
    /// {**LIMITS, **UI_LIMITS}).
    pub fn box_limits(&self) -> Vec<(&'static str, Limit)> {
        self.limits.iter().chain(UI_LIMITS).copied().collect()
    }

    /// Every number setting kept within its limits, values of the wrong kind or not one of the choices and from/to
    /// pairs in the wrong order back to their defaults, the keys older versions saved taken out (settings.clamp).
    pub fn clamp(&self, cfg: &mut Value) {
        if !matches!(cfg, Value::Dict(_)) {
            return;
        }
        let defaults = defaults();
        py::pop(cfg, "autoeq");
        if let Some(auto @ Value::Dict(_)) = dict_get_mut(cfg, "auto") {
            py::pop(auto, "level");
        }
        for key in ["app", "site_single", "site_sweep", "panel"] {
            py::pop(cfg, key);
        }
        for (section, keys) in REMOVED {
            if let Some(sec @ Value::Dict(_)) = dict_get_mut(cfg, section) {
                for key in *keys {
                    py::pop(sec, key);
                }
            }
        }
        conform(cfg, defaults);
        for path in FIXED {
            set_path(cfg, path, default_of(path).cloned().unwrap_or_default());
        }
        for path in TEXT_LISTS {
            if let Some(Value::List(items)) = get_path(cfg, path) {
                let texts: Vec<Value> = items.iter().filter(|x| matches!(x, Value::Str(_))).cloned().collect();
                set_path(cfg, path, Value::List(texts));
            }
        }
        // (from/to lists, "band_hz": [20, 10000], have exactly two numbers)
        for (path, _) in &self.limits {
            if let Some(parent) = path.strip_suffix(".0")
                && !matches!(get_path(cfg, parent), Some(Value::List(items)) if items.len() == 2)
            {
                set_path(cfg, parent, default_of(parent).cloned().unwrap_or_default());
            }
        }
        // (a device of older settings: now its EQ app's)
        if let Some(new) = get_path(cfg, "best_fit.layout").and_then(Value::as_str).and_then(layouts::old_key) {
            set_path(cfg, "best_fit.layout", Value::from(new));
        }
        // (the curves' values are the app's own, whatever a settings file has: only the sample rate is yours)
        let rate = get_path(cfg, "site").and_then(|s| s.get("sample_rate")).cloned().unwrap_or_default();
        let mut site = defaults.get("site").cloned().unwrap_or_default();
        set_path(&mut site, "sample_rate", rate);
        set_path(cfg, "site", site);
        for (path, options) in choices() {
            let v = get_path(cfg, path);
            let wrong = match v {
                None | Some(Value::Bool(_)) => true,
                Some(v) => !options.iter().any(|o| py::eq(o, v)),
            };
            if wrong {
                set_path(cfg, path, default_of(path).cloned().unwrap_or_default());
            }
        }
        app_sets_layout(cfg);
        let priority_ok = match get_path(cfg, "scoring.priority") {
            Some(Value::List(items)) if items.len() == PRIORITIES.len() => {
                let mut names: Vec<String> = items.iter().map(py::str_of).collect();
                names.sort();
                let mut wanted: Vec<&str> = PRIORITIES.to_vec();
                wanted.sort();
                names == wanted
            }
            _ => false,
        };
        if !priority_ok {
            set_path(cfg, "scoring.priority", default_of("scoring.priority").cloned().unwrap_or_default());
        }
        for (path, lim) in &self.limits {
            let v = get_path(cfg, path);
            let new = clamped_limit(lim, v, default_of(path).unwrap_or(&Value::Null));
            if !v.is_some_and(|v| py::eq(&new, v)) {
                set_path(cfg, path, new);
            }
        }
        for pair in LIMIT_PAIRS {
            if pair_wrong(cfg, pair.lo, pair.hi, pair.strict) == Some(true) {
                set_path(cfg, pair.lo, default_of(pair.lo).cloned().unwrap_or_default());
                set_path(cfg, pair.hi, default_of(pair.hi).cloned().unwrap_or_default());
            }
        }
    }

    /// Complete, valid settings from your settings (possibly partial; anything else gives the defaults). Settings
    /// from before automatic settings existed (no "auto"): whatever differs from the defaults was your choice, so it
    /// stays yours; the rest becomes automatic. Which settings are yours ("auto.manual"): only automatic ones that
    /// aren't fixed (settings.with_auto).
    pub fn with_auto(&self, user: &Value) -> Value {
        let empty = Value::Dict(Dict::new());
        let user = if matches!(user, Value::Dict(_)) { user } else { &empty };
        let mut cfg = merge(defaults(), user);
        self.clamp(&mut cfg);
        let given = user.as_dict().map_or(0, Dict::len);
        if given > 0 && !user.as_dict().is_some_and(|d| d.contains_key("auto")) {
            let changed: Vec<Value> = all_auto_paths()
                .iter()
                .filter(|p| !same(get_path(&cfg, p), get_path(defaults(), p)))
                .map(|&p| Value::from(p))
                .collect();
            set_path(&mut cfg, "auto.manual", Value::List(changed));
        }
        let mut manual: Vec<Value> = Vec::new();
        if let Some(Value::List(items)) = cfg.get("auto").and_then(|a| a.get("manual")) {
            for item in items {
                let keep = item
                    .as_str()
                    .is_some_and(|p| all_auto_paths().contains(&p) && !FIXED.contains(&p) && !manual.contains(item));
                if keep {
                    manual.push(item.clone());
                }
            }
        }
        set_path(&mut cfg, "auto.manual", Value::List(manual));
        cfg
    }

    /// The settings in a settings.json (settings.load): any encoding (Notepad may have saved it as UTF-16); tried 40
    /// times 50 ms apart while another request replaces it or another program has it open (an antivirus, a backup
    /// program), then an error with words ("…because another program is using it"), never taken for a broken file.
    /// One that can't be read as settings (a hand edit gone wrong) is kept as settings.json.bad (never over an
    /// earlier .bad: base::files::set_aside, said once on the page) and the defaults are used. The automatic
    /// settings are on after every load (no control turns them off): only a file whose "auto" has "fixed": true (the
    /// tests' starting settings) keeps them as it has them. No file: the defaults.
    pub fn load(&self, path: &Path) -> io::Result<Value> {
        self.load_waiting(path, LOAD_WAIT)
    }

    /// `load`, its tries this far apart (a test's stand-in for 50 ms).
    pub fn load_waiting(&self, path: &Path, wait: Duration) -> io::Result<Value> {
        self.load_pausing(path, &mut |_| std::thread::sleep(wait))
    }

    /// `load`, with `pause` run between two tries in place of the wait, given the number of the try that just failed
    /// (0 first): a test counts the tries, or changes the file between them. A broken file is read 3 times (2 pauses),
    /// as another request may be replacing it.
    pub fn load_pausing(&self, path: &Path, pause: &mut dyn FnMut(usize)) -> io::Result<Value> {
        let empty = || Value::Dict(Dict::new());
        let mut user = Some(empty());
        if path.exists() {
            for attempt in 0..LOAD_TRIES {
                match files::read(path) {
                    Ok(text) => match pyjson::loads(&text) {
                        Ok(v) => {
                            user = Some(v);
                            break;
                        }
                        // (a broken text: read twice more, as another request may be replacing the file)
                        Err(_) => {
                            user = None;
                            if attempt >= 2 {
                                break;
                            }
                        }
                    },
                    Err(e) if e.kind() == io::ErrorKind::NotFound => {
                        user = Some(empty());
                        break;
                    }
                    Err(e) => {
                        if attempt == LOAD_TRIES - 1 {
                            return Err(io::Error::new(e.kind(), held_words(path, &e)));
                        }
                    }
                }
                pause(attempt);
            }
            if !matches!(user, Some(Value::Dict(_))) {
                let _ = files::set_aside(path);
                user = Some(empty());
            }
        }
        let mut cfg = self.with_auto(&user.unwrap_or_else(empty));
        always_automatic(&mut cfg);
        Ok(cfg)
    }
}

/// How many times load tries a file another program holds, and how far apart: up to 2 s.
pub const LOAD_TRIES: usize = 40;
pub const LOAD_WAIT: Duration = Duration::from_millis(50);

/// The words of a settings file another program holds. Python said the reason of its open() ("Permission denied",
/// as its C library words Windows' sharing violation), so these say it too.
fn held_words(path: &Path, e: &io::Error) -> String {
    let reason = if e.kind() == io::ErrorKind::PermissionDenied || matches!(e.raw_os_error(), Some(5 | 32 | 33)) {
        "Permission denied".to_owned()
    } else {
        let text = e.to_string();
        let text = text.split(" (os error").next().unwrap_or(&text);
        text.trim_end_matches(['.', ' ']).to_owned()
    };
    format!(
        "Couldn't read {} ({reason}) because another program is using it. Close it there or wait a moment, then try again.",
        path.display()
    )
}

/// The settings saved to a settings.json in one step (json.dumps with an indent of 2 and \u escapes, CRLF line ends:
/// 1.7.17's bytes), its folder made when missing; one save at a time.
pub fn save(cfg: &Value, path: &Path) -> io::Result<()> {
    static SAVING: Mutex<()> = Mutex::new(());
    let _one_at_a_time = SAVING.lock().unwrap_or_else(|e| e.into_inner());
    files::write_json(path, cfg, Some(2))
}

/// `Rules::this_pc().with_auto`.
pub fn with_auto(user: &Value) -> Value {
    Rules::this_pc().with_auto(user)
}

/// `Rules::this_pc().clamp`.
pub fn clamp(cfg: &mut Value) {
    Rules::this_pc().clamp(cfg)
}

/// `Rules::this_pc().load`.
pub fn load(path: &Path) -> io::Result<Value> {
    Rules::this_pc().load(path)
}

fn dict_get_mut<'a>(v: &'a mut Value, key: &str) -> Option<&'a mut Value> {
    match v {
        Value::Dict(d) => d.get_mut(key),
        _ => None,
    }
}

/// Two values from get_path the same (Python's ==; a missing one is None).
fn same(a: Option<&Value>, b: Option<&Value>) -> bool {
    match (a, b) {
        (Some(x), Some(y)) => py::eq(x, y),
        (None, None) => true,
        _ => false,
    }
}

/// Values of the wrong kind (a hand-edited settings.json) back to the default: a section that isn't a section, a
/// switch that isn't on/off, text that isn't text, a list that isn't a list (numbers: the limits check them).
fn conform(cfg: &mut Value, defaults: &Value) {
    let (Value::Dict(c), Value::Dict(d)) = (cfg, defaults) else {
        return;
    };
    for (key, default) in d {
        let keep = match (default, c.get_mut(key)) {
            (Value::Dict(_), Some(v @ Value::Dict(_))) => {
                conform(v, default);
                true
            }
            (Value::Bool(_), Some(Value::Bool(_)))
            | (Value::Str(_), Some(Value::Str(_)))
            | (Value::List(_), Some(Value::List(_))) => true,
            (Value::Dict(_) | Value::Bool(_) | Value::Str(_) | Value::List(_), _) => false,
            _ => true,
        };
        if !keep {
            c.insert(key.clone(), default.clone());
        }
    }
}

/// A limited setting's value within its floor and ceiling (a list: every value, sorted, each once; not a number: the
/// default).
fn clamped_limit(lim: &Limit, v: Option<&Value>, default: &Value) -> Value {
    if !lim.list {
        return match v {
            Some(v) if py::is_number(v) => clamp_value(v, lim),
            _ => default.clone(),
        };
    }
    match v {
        Some(Value::List(items)) if !items.is_empty() && items.iter().all(py::is_number) => {
            Value::List(py::sorted_set(items.iter().map(|x| clamp_value(x, lim)).collect()))
        }
        _ => default.clone(),
    }
}

/// A number within the limit (the limit's own value when past it); a whole-number setting rounds halves up.
fn clamp_value(v: &Value, lim: &Limit) -> Value {
    let y = py::min2(&py::max2(v, &lim.min.value()), &lim.max.value());
    if lim.int { py::floor_half_up(&y).unwrap_or(y) } else { y }
}

/// Defaults with your values on top, section by section; your other keys after the defaults' (settings.merge).
pub fn merge(defaults: &Value, user: &Value) -> Value {
    let mut out = defaults.clone();
    if let (Value::Dict(o), Value::Dict(u)) = (&mut out, user) {
        for (key, v) in u {
            let merged = match (v, o.get(key)) {
                (Value::Dict(_), Some(d @ Value::Dict(_))) => merge(d, v),
                _ => v.clone(),
            };
            o.insert(key.clone(), merged);
        }
    }
    out
}

/// Your EQ app is the one control of the layout (the owner decided, 2026-12-05). Older settings, with no app or
/// "other" and a layout chosen in the former Layout setting, get the entry that sets that layout (an "Other graphic
/// EQ" entry, or the listed app whose layout it was), so a run gives the same EQ. Any other entry gets its own
/// layout (settings.app_sets_layout).
pub fn app_sets_layout(cfg: &mut Value) {
    let Some(mut key) = cfg.get("eq_app").and_then(Value::as_str).map(str::to_owned) else {
        return;
    };
    let layout = get_path(cfg, "best_fit.layout");
    if (key.is_empty() || key == eq_apps::OTHER) && !layout.is_some_and(|l| l.as_str() == Some("any")) {
        if let Some(found) = layout.and_then(Value::as_str).and_then(eq_apps::for_layout) {
            key = found.to_owned();
        }
        set_path(cfg, "eq_app", Value::from(key.as_str()));
    }
    if !key.is_empty() {
        set_path(cfg, "best_fit.layout", Value::from(eq_apps::layout_key(&key)));
    }
}

/// Is a from/to pair in the wrong order? (A list of "to" values counts by its smallest.) None where Python raised:
/// a value missing or not a number, an empty list.
pub fn pair_wrong(cfg: &Value, lo: &str, hi: &str, strict: bool) -> Option<bool> {
    let a = get_path(cfg, lo)?;
    let b = match get_path(cfg, hi)? {
        Value::List(items) => py::min_of(items)?,
        b => b.clone(),
    };
    Some(py::lt(&b, a)? || (strict && py::eq(a, &b)))
}

/// Settings that are loaded have the automatic settings on: no control turns them off (the owner decided,
/// 2026-12-03), so a file that had them off would have no control to turn them on. A file whose "auto" has "fixed":
/// true keeps them as it has them (the tests' starting settings: no screen writes it).
fn always_automatic(cfg: &mut Value) {
    let fixed = cfg.get("auto").and_then(|a| a.get("fixed")).is_some_and(py::truthy);
    if !fixed {
        set_path(cfg, "auto.enabled", Value::Bool(true));
    }
}
