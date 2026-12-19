//! The EQ apps and devices an EQ can be made for (the setting "eq_app": Your EQ app), with each one's limits as its
//! maker states them (app\eq\eq_apps.py). The table is data: `data\eq_apps.json`, written once from eq_apps.py
//! (rust\tools\record_eqset_fixtures.py --export-apps, 2026-12-19) and the table from then on.
//!
//! Each app is one of these kinds:
//! - "parametric": filters anywhere, within the app's limits (a number of bands, gain, Q, frequency): Best fit keeps
//!   within them (the app becomes a layout: layouts' device "app:<key>"); with no limits, the layout "any".
//! - "graphic": fixed bands; only their gains are fitted, within the app's range and steps (layouts' fixed bands
//!   "app:<key>", or a shared band layout named by "layout").
//! - "curve": the app takes a whole response curve (a GraphicEQ line or an impulse response): any filters.
//!
//! "file" is the one of Save filters' file types the app takes (null: typed in by hand from the filter editor).
//! Limits are only what the app's maker (its source code, manual, help pages or store listing) states, with the
//! source in "source"; a limit nobody states is left out, so the app's own measured limits (the settings' limits)
//! apply there. Checked September 2026. "approx": the band shapes (Q) aren't stated, so the fit uses the usual ones
//! for that spacing and the result can differ a little in the app (the ⓘ after Your EQ app says so, after "note").
//! "comment": where a value was read and when (eq_apps.py's comments); not shown.
//!
//! "note" is the whole text of the ⓘ after Your EQ app for that app: one line of limits, in the owner's own words
//! (the text survey, 2026-11-23): "Up to N" for a parametric EQ, "N fixed bands" for a graphic EQ, or "No limits".
//! By the owner's decision it has no steps to load the EQ, no words about what the maker does not state and no end
//! period: don't add them back (the sentence about band shapes of "approx" is not part of it: the page adds that
//! one). A number in a note that differs from the limit the fit uses (Poweramp "5–32 bands", Neutron "4–130
//! bands") is what the app can be set to, not what Best fit does.
//!
//! "band_sets": a graphic EQ app with more than one band count (FxSound): {count: its centre frequencies and each
//! band's Q}, and "band_default", the count the app starts with. Best fit fits every count in one run and Best result
//! selects one; you select another in Number of filters. There is no setting for the counts (the owner, 2026-11-24:
//! no new control).
//!
//! The steps to load the EQ in each app are in Help, by the key and the name of the app here (the owner,
//! 2026-11-24): an app added, renamed or moved to another first platform here changes there too.
//!
//! The entries for an EQ that isn't listed ("generic"), pinned at the top of the list in this order (the owner,
//! 2026-12-05: they replaced the Layout setting of More settings › Best fit, so each layout that no listed app gives
//! is here; Spotify's is the app Spotify's). Each saves the Equalizer APO file, as "other" always did. "spec" is the
//! list row's words after the name; "note" is the ⓘ's line, in the apps' form. A graphic entry's sliders (range and
//! step) are the defaults, set in Settings › Limits; "bands" adds your own frequencies and Q there.
//!
//! The shared fixed-band layouts ("band_layouts"): AutoEq's presets, and 15 bands at ISO 266's 2/3-octave centres.

use std::sync::OnceLock;

use base::pyjson::{self, Dict, Value};
use base::words;
use serde::Serialize;
use ts_rs::TS;

use crate::py::{Num, fmt_g};

/// The generic entry for an EQ that isn't listed, or when you're not sure: any filters, the Equalizer APO file.
pub const OTHER: &str = "other";

const TABLE_TEXT: &str = include_str!("../data/eq_apps.json");

/// What filters an app takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Parametric,
    Graphic,
    Curve,
}

impl Kind {
    fn of(word: &str) -> Kind {
        match word {
            "parametric" => Kind::Parametric,
            "graphic" => Kind::Graphic,
            "curve" => Kind::Curve,
            other => panic!("eq_apps.json: no kind {other:?}"),
        }
    }
}

/// A shared fixed-band layout: its name, its bands' centre frequencies and each band's Q.
#[derive(Clone, Debug, PartialEq)]
pub struct BandLayout {
    pub key: String,
    pub name: String,
    pub freqs: Vec<Num>,
    pub q: Num,
}

/// An entry for an EQ that isn't listed.
#[derive(Clone, Debug, PartialEq)]
pub struct Generic {
    pub key: String,
    pub name: String,
    pub spec: String,
    pub kind: Kind,
    pub layout: String,
    pub note: String,
}

/// A band count of a graphic app with several: its centre frequencies and each band's Q.
#[derive(Clone, Debug, PartialEq)]
pub struct BandSet {
    pub count: usize,
    pub freqs: Vec<Num>,
    pub q: Num,
}

/// An EQ app or device, with the limits its maker states.
#[derive(Clone, Debug, PartialEq)]
pub struct App {
    pub key: String,
    pub name: String,
    pub platforms: Vec<String>,
    pub kind: Kind,
    pub file: Option<String>,
    pub source: String,
    pub note: String,
    pub approx: bool,
    /// A shared band layout's key (Boom 3D's 31 bands, Spotify's 6).
    pub layout: Option<String>,
    /// Filters in all, its shelves among them.
    pub bands: Option<i64>,
    /// Peaking filters, its shelves apart.
    pub peaks: Option<i64>,
    pub shelves: Option<bool>,
    /// Gain range (a graphic app's: its sliders'), dB.
    pub gain: Option<(Num, Num)>,
    /// A parametric app's Q range.
    pub q_range: Option<(Num, Num)>,
    pub freq: Option<(Num, Num)>,
    /// A graphic app's bands and each band's Q.
    pub freqs: Option<Vec<Num>>,
    pub band_q: Option<Num>,
    /// A graphic app's slider step, dB.
    pub step: Option<Num>,
    pub band_sets: Vec<BandSet>,
    pub band_default: Option<usize>,
    pub comment: Option<String>,
}

/// The whole table.
#[derive(Clone, Debug, PartialEq)]
pub struct Table {
    pub platforms: Vec<String>,
    pub band_layouts: Vec<BandLayout>,
    pub generic: Vec<Generic>,
    pub apps: Vec<App>,
}

/// The table, read once from data\eq_apps.json.
pub fn table() -> &'static Table {
    static TABLE: OnceLock<Table> = OnceLock::new();
    TABLE.get_or_init(|| read_table(TABLE_TEXT))
}

fn dict(v: &Value) -> &Dict {
    v.as_dict().expect("eq_apps.json: an object")
}

fn text(d: &Dict, key: &str) -> String {
    d.get(key).and_then(Value::as_str).unwrap_or_else(|| panic!("eq_apps.json: no text {key:?}")).to_owned()
}

fn num(v: &Value) -> Num {
    Num::of(v).expect("eq_apps.json: a number")
}

fn nums(v: &Value) -> Vec<Num> {
    v.as_list().expect("eq_apps.json: a list").iter().map(num).collect()
}

fn two(v: &Value) -> (Num, Num) {
    match nums(v)[..] {
        [a, b] => (a, b),
        _ => panic!("eq_apps.json: a range is two numbers"),
    }
}

fn read_table(json: &str) -> Table {
    let all = pyjson::loads(json).expect("eq_apps.json is JSON");
    let top = dict(&all);
    let platforms = top["platforms"].as_list().expect("platforms").iter().map(|p| p.as_str().unwrap().to_owned());
    let band_layouts = dict(&top["band_layouts"])
        .iter()
        .map(|(key, v)| {
            let d = dict(v);
            BandLayout { key: key.clone(), name: text(d, "name"), freqs: nums(&d["freqs"]), q: num(&d["q"]) }
        })
        .collect();
    let generic = dict(&top["generic"])
        .iter()
        .map(|(key, v)| {
            let d = dict(v);
            Generic {
                key: key.clone(),
                name: text(d, "name"),
                spec: text(d, "spec"),
                kind: Kind::of(&text(d, "kind")),
                layout: text(d, "layout"),
                note: text(d, "note"),
            }
        })
        .collect();
    let apps = dict(&top["apps"]).iter().map(|(key, v)| read_app(key, dict(v))).collect();
    Table { platforms: platforms.collect(), band_layouts, generic, apps }
}

fn read_app(key: &str, d: &Dict) -> App {
    let kind = Kind::of(&text(d, "kind"));
    let int = |k: &str| d.get(k).map(|v| v.as_i64().expect("eq_apps.json: a whole number"));
    let q = d.get("q");
    App {
        key: key.to_owned(),
        name: text(d, "name"),
        platforms: d["platforms"]
            .as_list()
            .expect("platforms")
            .iter()
            .map(|p| p.as_str().unwrap().to_owned())
            .collect(),
        kind,
        file: d.get("file").and_then(Value::as_str).map(str::to_owned),
        source: d.get("source").and_then(Value::as_str).unwrap_or_default().to_owned(),
        note: d.get("note").and_then(Value::as_str).unwrap_or_default().to_owned(),
        approx: d.get("approx").and_then(Value::as_bool).unwrap_or(false),
        layout: d.get("layout").and_then(Value::as_str).map(str::to_owned),
        bands: int("bands"),
        peaks: int("peaks"),
        shelves: d.get("shelves").map(|v| v.as_bool().expect("eq_apps.json: shelves on or off")),
        gain: d.get("gain").map(two),
        // ("q" is a parametric app's Q range, and a graphic app's Q of each band)
        q_range: q.filter(|v| v.as_list().is_some()).map(two),
        band_q: q.filter(|v| v.as_list().is_none()).map(num),
        freq: d.get("freq").map(two),
        freqs: d.get("freqs").map(nums),
        step: d.get("step").map(num),
        band_sets: d.get("band_sets").map_or_else(Vec::new, |sets| {
            dict(sets)
                .iter()
                .map(|(n, set)| BandSet {
                    count: n.parse().expect("eq_apps.json: a band count"),
                    freqs: nums(&dict(set)["freqs"]),
                    q: num(&dict(set)["q"]),
                })
                .collect()
        }),
        band_default: int("band_default").map(|n| n as usize),
        comment: d.get("comment").and_then(Value::as_str).map(str::to_owned),
    }
}

/// An app by its key.
pub fn app(key: &str) -> Option<&'static App> {
    table().apps.iter().find(|a| a.key == key)
}

/// A generic entry by its key.
pub fn generic(key: &str) -> Option<&'static Generic> {
    table().generic.iter().find(|g| g.key == key)
}

/// A shared band layout by its key.
pub fn band_layout(key: &str) -> Option<&'static BandLayout> {
    table().band_layouts.iter().find(|b| b.key == key)
}

/// The values the setting eq_app may take: "" (not chosen yet), the generic entries, the apps.
pub fn choices() -> Vec<String> {
    let t = table();
    std::iter::once(String::new())
        .chain(t.generic.iter().map(|g| g.key.clone()))
        .chain(t.apps.iter().map(|a| a.key.clone()))
        .collect()
}

/// The entry of Your EQ app that sets this layout: a generic entry first, then a listed app; None for a layout that
/// none sets.
pub fn for_layout(layout: &str) -> Option<&'static str> {
    let t = table();
    t.generic
        .iter()
        .map(|g| g.key.as_str())
        .chain(t.apps.iter().map(|a| a.key.as_str()))
        .find(|k| layout_key(k) == layout)
}

/// The Best fit layout an entry sets: "any" for apps without limits or that take a curve (and for a key that is no
/// entry), a shared band layout, or the app's own ("app:<key>"); a generic entry's.
pub fn layout_key(key: &str) -> String {
    if let Some(g) = generic(key) {
        return g.layout.clone();
    }
    let Some(a) = app(key) else {
        return "any".to_owned();
    };
    if let Some(layout) = a.layout.as_ref().filter(|l| !l.is_empty()) {
        return layout.clone();
    }
    let limited = a.bands.is_some()
        || a.peaks.is_some()
        || a.gain.is_some()
        || a.q_range.is_some()
        || a.band_q.is_some()
        || a.freq.is_some();
    if a.kind == Kind::Curve || (a.kind == Kind::Parametric && !limited) {
        return "any".to_owned();
    }
    format!("app:{key}")
}

/// A graphic app's band counts with their bands, when it has more than one; else none.
pub fn band_sets(key: &str) -> &'static [BandSet] {
    app(key).map_or(&[], |a| a.band_sets.as_slice())
}

/// "x kHz" from 1000 Hz up, else "x Hz".
fn hz(v: Num) -> String {
    let v = v.f64();
    if v >= 1000.0 { format!("{} kHz", fmt_g(v / 1000.0)) } else { format!("{} Hz", fmt_g(v)) }
}

/// What the app takes, in a line (eq_apps.summary).
pub fn summary(key: &str) -> String {
    let Some(a) = app(key) else {
        return "No limits on the filters. The app saves an Equalizer APO file (most apps can read it).".to_owned();
    };
    if a.kind == Kind::Curve {
        return "It uses a full response curve: no limits on the filters.".to_owned();
    }
    let mut parts = Vec::new();
    if a.kind == Kind::Graphic {
        // (an app with more than one band count: the count it starts with)
        let n = if a.band_sets.is_empty() {
            a.freqs.as_ref().map(Vec::len).or_else(|| a.layout.as_deref().and_then(band_layout).map(|b| b.freqs.len()))
        } else {
            a.band_default
        };
        parts.push(format!("{} graphic EQ bands", n.unwrap_or(0)));
    } else {
        let counted = a.bands.filter(|&b| b != 0).or(a.peaks).is_some_and(|n| n != 0);
        parts.push(match (counted, a.bands, a.peaks) {
            (true, Some(b), _) => format!("maximum {b} bands"),
            (true, None, Some(p)) => {
                let shelves = if a.shelves == Some(true) { " and two shelves" } else { ", no shelves" };
                format!("{p} peaking filters{shelves}")
            }
            _ => "no limit on the number of filters".to_owned(),
        });
    }
    if let Some((lo, hi)) = a.gain {
        parts.push(format!("{} to {} dB", fmt_g(lo.f64()), fmt_g(hi.f64())));
    }
    if let Some(step) = a.step {
        parts.push(format!("{} dB steps", fmt_g(step.f64())));
    }
    if let Some((lo, hi)) = a.q_range.filter(|_| a.kind == Kind::Parametric) {
        parts.push(format!("Q {}-{}", fmt_g(lo.f64()), fmt_g(hi.f64())));
    }
    if let Some((lo, hi)) = a.freq {
        parts.push(format!("{}-{}", hz(lo), hz(hi)));
    }
    let text = format!("{}.", parts.join(", "));
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => format!("{}{}", words::upper(&first.to_string()), chars.as_str()),
        None => text,
    }
}

/// A row of Your EQ app's list, for the page (eq_apps.listing): a generic entry has "spec" and no platforms.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct AppRow {
    pub key: String,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub spec: Option<String>,
    pub platforms: Vec<String>,
    pub kind: Kind,
    pub layout: String,
    pub file: Option<String>,
    pub summary: String,
    pub note: String,
    pub source: String,
    pub approx: bool,
    /// A graphic app's sliders' range.
    #[ts(type = "[number, number] | null")]
    pub bands_gain: Option<[Num; 2]>,
    #[ts(type = "number | null")]
    pub bands_step: Option<Num>,
    pub generic: bool,
}

/// Your EQ app's list: the generic entries, then the apps.
pub fn listing() -> Vec<AppRow> {
    let t = table();
    let generic = t.generic.iter().map(|g| AppRow {
        key: g.key.clone(),
        name: g.name.clone(),
        spec: Some(g.spec.clone()),
        platforms: Vec::new(),
        kind: g.kind,
        layout: g.layout.clone(),
        file: None,
        summary: g.note.clone(),
        note: g.note.clone(),
        source: String::new(),
        approx: false,
        bands_gain: None,
        bands_step: None,
        generic: true,
    });
    let apps = t.apps.iter().map(|a| AppRow {
        key: a.key.clone(),
        name: a.name.clone(),
        spec: None,
        platforms: a.platforms.clone(),
        kind: a.kind,
        layout: layout_key(&a.key),
        file: a.file.clone(),
        summary: summary(&a.key),
        note: a.note.clone(),
        source: a.source.clone(),
        approx: a.approx,
        bands_gain: a.gain.filter(|_| a.kind == Kind::Graphic).map(|(lo, hi)| [lo, hi]),
        bands_step: a.step,
        generic: false,
    });
    generic.chain(apps).collect()
}
