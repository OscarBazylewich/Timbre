//! Best fit's filter layouts (the setting best_fit.layout): what kind of EQ the filters are for (app\eq\layouts.py).
//! - "any": a parametric EQ that takes any filters (Equalizer APO…): Best fit places them freely.
//! - Fixed bands (a graphic EQ): the bands' frequencies and Q are set, only their gains are fitted, within the
//!   sliders' range and in their steps (best_fit.bands: gain_min, gain_max, step; "bands": your own frequencies and
//!   Q too). The shared ones are the EQ apps' band layouts.
//! - The EQ apps add their own (Your EQ app): "app:<key>", fixed bands for a graphic EQ (its sliders' stated range
//!   and steps kept: `sliders`) or, for an app with a set number of filters and ranges, a device: Best fit's own
//!   settings are kept within them (`device_settings`; an app's "bands" are peaking filters and shelves together).
//!
//! A graphic EQ app with more than one band count (FxSound: `counts`) is fitted at each of its counts in one run.

use std::sync::OnceLock;

use base::pyjson::{Dict, Value};
use serde::Serialize;
use ts_rs::TS;

use crate::eq_apps::{self, BandSet, Kind};
use crate::py::{self, Num, fmt_g};
use crate::settings;

/// Your own frequencies and Q (best_fit.bands.freqs, .q).
pub const OWN_BANDS: &str = "bands";

/// The devices this list had before the EQ apps (AutoEq's presets): a saved layout with one of these keys is the
/// app's now.
pub const OLD_KEYS: &[&str] =
    &["qudelix_5k", "poweramp", "uapp", "neutron", "minidsp_2x4hd", "minidsp_il_dsp", "moondrop_free_dsp", "aunbandeq"];

/// A fixed-band layout: its name, its bands' centre frequencies and each band's Q (a layout with several band
/// counts: the count it starts with).
#[derive(Clone, Debug, PartialEq)]
pub struct Fixed {
    pub key: String,
    pub name: String,
    pub freqs: Vec<Num>,
    pub q: Num,
}

/// An EQ app with a set number of filters and ranges, as Best fit keeps within it.
#[derive(Clone, Debug, PartialEq)]
pub struct Device {
    pub key: String,
    pub name: String,
    /// Filters in all, its shelves among them.
    pub bands: Option<i64>,
    /// Peaking filters (its "bands" when it states those, else 32 at most).
    pub peaks: i64,
    pub shelves: bool,
    pub gain: Option<(Num, Num)>,
    pub q: Option<(Num, Num)>,
    pub freq: Option<(Num, Num)>,
    /// No stated count: as many filters as the filter counts allow.
    pub open: bool,
}

impl Device {
    /// The device as layouts.py's DEVICES holds it (for the fixtures).
    pub fn value(&self) -> Value {
        let mut d = Dict::new();
        let pair = |(a, b): (Num, Num)| Value::List(vec![a.value(), b.value()]);
        d.insert("name".to_owned(), Value::from(self.name.as_str()));
        if let Some(b) = self.bands {
            d.insert("bands".to_owned(), Value::Int(b));
        }
        d.insert("peaks".to_owned(), Value::Int(self.peaks));
        d.insert("shelves".to_owned(), Value::Bool(self.shelves));
        for (key, range) in [("gain", self.gain), ("q", self.q), ("freq", self.freq)] {
            if let Some(r) = range {
                d.insert(key.to_owned(), pair(r));
            }
        }
        if self.open {
            d.insert("open".to_owned(), Value::Bool(true));
        }
        Value::Dict(d)
    }
}

/// A graphic EQ app's stated sliders: their range and step, when stated.
#[derive(Clone, Debug, PartialEq)]
pub struct Sliders {
    pub gain: Option<(Num, Num)>,
    pub step: Option<Num>,
}

/// Every layout, made once from the EQ apps' table.
#[derive(Clone, Debug, PartialEq)]
pub struct Tables {
    pub fixed: Vec<Fixed>,
    pub devices: Vec<Device>,
    pub sliders: Vec<(String, Sliders)>,
    /// The layouts with more than one band count, each count's bands.
    pub counts: Vec<(String, Vec<BandSet>)>,
    /// The EQ apps' own layouts: fixed bands first, then devices.
    pub app_keys: Vec<String>,
    /// Every layout: "any", the shared fixed bands, your own bands, the EQ apps'.
    pub keys: Vec<String>,
}

pub fn tables() -> &'static Tables {
    static TABLES: OnceLock<Tables> = OnceLock::new();
    TABLES.get_or_init(make_tables)
}

fn make_tables() -> Tables {
    let t = eq_apps::table();
    let mut fixed: Vec<Fixed> = t
        .band_layouts
        .iter()
        .map(|b| Fixed { key: b.key.clone(), name: b.name.clone(), freqs: b.freqs.clone(), q: b.q })
        .collect();
    let (mut devices, mut sliders, mut counts) = (Vec::new(), Vec::new(), Vec::new());
    for a in &t.apps {
        let key = format!("app:{}", a.key);
        if eq_apps::layout_key(&a.key) != key {
            continue;
        }
        if a.kind == Kind::Graphic {
            if !a.band_sets.is_empty() {
                counts.push((key.clone(), a.band_sets.clone()));
            }
            let start = a.band_sets.iter().find(|s| Some(s.count) == a.band_default);
            let (freqs, q) = match start {
                Some(s) => (s.freqs.clone(), s.q),
                None => (a.freqs.clone().unwrap_or_default(), a.band_q.unwrap_or(Num::Int(0))),
            };
            fixed.push(Fixed { key: key.clone(), name: a.name.clone(), freqs, q });
            sliders.push((key, Sliders { gain: a.gain, step: a.step }));
        } else {
            devices.push(Device {
                key,
                name: a.name.clone(),
                bands: a.bands,
                peaks: a.peaks.or(a.bands).unwrap_or(32),
                // (an app's "bands" hold its shelves too)
                shelves: a.bands.is_some() || a.shelves.unwrap_or(true),
                gain: a.gain,
                q: a.q_range,
                freq: a.freq,
                open: a.bands.is_none() && a.peaks.is_none(),
            });
        }
    }
    let app_keys: Vec<String> = fixed
        .iter()
        .map(|f| &f.key)
        .chain(devices.iter().map(|d| &d.key))
        .filter(|k| k.starts_with("app:"))
        .cloned()
        .collect();
    let mut keys = vec!["any".to_owned()];
    keys.extend(fixed.iter().map(|f| f.key.clone()).filter(|k| !app_keys.contains(k)));
    keys.push(OWN_BANDS.to_owned());
    keys.extend(app_keys.iter().cloned());
    Tables { fixed, devices, sliders, counts, app_keys, keys }
}

/// Every layout's key, in the list's order.
pub fn keys() -> &'static [String] {
    &tables().keys
}

/// The EQ app's layout of an older device key ("poweramp" → "app:poweramp").
pub fn old_key(layout: &str) -> Option<&'static str> {
    static APPS: OnceLock<Vec<(&'static str, String)>> = OnceLock::new();
    let apps = APPS.get_or_init(|| OLD_KEYS.iter().map(|&k| (k, format!("app:{k}"))).collect());
    apps.iter().find(|(k, _)| *k == layout).map(|(_, app)| app.as_str())
}

pub fn fixed(key: &str) -> Option<&'static Fixed> {
    tables().fixed.iter().find(|f| f.key == key)
}

pub fn device(key: &str) -> Option<&'static Device> {
    tables().devices.iter().find(|d| d.key == key)
}

pub fn sliders_of(key: &str) -> Option<&'static Sliders> {
    tables().sliders.iter().find(|(k, _)| k == key).map(|(_, s)| s)
}

/// Whether a layout has fixed bands (a graphic EQ, or your own bands).
pub fn is_fixed(key: &str) -> bool {
    fixed(key).is_some() || key == OWN_BANDS
}

/// A layout's name in the list.
pub fn name(key: &str) -> String {
    if key == "any" {
        "Parametric filters".to_owned()
    } else if key == OWN_BANDS {
        "Your bands".to_owned()
    } else if let Some(f) = fixed(key) {
        f.name.clone()
    } else if let Some(d) = device(key) {
        d.name.clone()
    } else {
        key.to_owned()
    }
}

/// The band counts a layout offers, in rising order (none for a layout with one set of bands).
pub fn counts(key: &str) -> Vec<usize> {
    let mut out: Vec<usize> = tables()
        .counts
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, sets)| sets.iter().map(|s| s.count).collect())
        .unwrap_or_default();
    out.sort_unstable();
    out
}

/// Numbers in words: "5", "10 and 31", "5, 10, 15, 20, and 31" (word: "and" or "or").
pub fn listed(values: &[f64], word: &str) -> String {
    let v: Vec<String> = values.iter().map(|&x| fmt_g(x)).collect();
    match v.len() {
        0 => String::new(),
        1 => v[0].clone(),
        2 => format!("{} {word} {}", v[0], v[1]),
        n => format!("{}, {word} {}", v[..n - 1].join(", "), v[n - 1]),
    }
}

fn layout_of(bf: &Value) -> Option<&str> {
    bf.get("layout").and_then(Value::as_str)
}

/// (centre frequencies, Q) of a fixed-band layout; `n`: of that band count, for a layout with counts (without one:
/// its starting set). Your own bands: best_fit.bands' frequencies, sorted, each once. None for a count the layout
/// doesn't have or bands that aren't numbers (Python raised).
pub fn bands(bf: &Value, n: Option<usize>) -> Option<(Vec<f64>, f64)> {
    let layout = layout_of(bf).unwrap_or("");
    let f64s = |xs: &[Num]| xs.iter().map(|x| x.f64()).collect::<Vec<f64>>();
    if let Some(n) = n
        && let Some((_, sets)) = tables().counts.iter().find(|(k, _)| k == layout)
    {
        let set = sets.iter().find(|s| s.count == n)?;
        return Some((f64s(&set.freqs), set.q.f64()));
    }
    if let Some(f) = fixed(layout) {
        return Some((f64s(&f.freqs), f.q.f64()));
    }
    let own = bf.get("bands")?;
    let mut freqs: Vec<f64> = Vec::new();
    for x in own.get("freqs")?.as_list()? {
        let v = float_of_value(x)?;
        if !freqs.contains(&v) {
            freqs.push(v);
        }
    }
    freqs.sort_by(f64::total_cmp);
    Some((freqs, float_of_value(own.get("q")?)?))
}

/// Python's float(v) of a setting's value: a number, a bool, or a number's text.
fn float_of_value(v: &Value) -> Option<f64> {
    match v {
        Value::Str(s) => py::float_of(s),
        other => py::as_f64(other),
    }
}

/// (lowest, highest, step) of a fixed-band layout's sliders: best_fit.bands', kept within a graphic EQ app's stated
/// range and in its steps (as device_settings keeps a parametric app's: a range left from another app, or set in
/// Settings, can't go past what the app's sliders do), and within the settings' own limits.
pub fn sliders(bf: &Value) -> Option<(f64, f64, f64)> {
    let b = bf.get("bands")?;
    let own = layout_of(bf).and_then(sliders_of);
    let (lo, hi) = own.and_then(|s| s.gain).map_or((f64::NEG_INFINITY, f64::INFINITY), |(a, b)| (a.f64(), b.f64()));
    let floor = settings::Rules::this_pc().limit("best_fit.bands.gain_min").map_or(-16.0, |l| l.min.f64());
    let ceiling = settings::Rules::this_pc().limit("best_fit.bands.gain_max").map_or(35.0, |l| l.max.f64());
    let lo = float_of_value(b.get("gain_min")?)?.max(lo).max(floor);
    let hi = float_of_value(b.get("gain_max")?)?.min(hi).min(ceiling);
    let step = match own.and_then(|s| s.step) {
        Some(step) => step.f64(),
        None => float_of_value(b.get("step")?)?,
    };
    Some((lo, hi, step))
}

/// Best fit's settings kept within a device's: at most its peaking filters (its "bands" hold the shelves in use
/// too), shelves only if it has them, gains, Q and frequencies within its ranges (a range of yours outside the
/// device's: the device's own; a Q "to" equal to Q from goes, as every start failed then, an EQ with no filters).
/// Other layouts: as they are (layouts.device_settings).
pub fn device_settings(bf: &Value) -> Value {
    let Some(d) = layout_of(bf).and_then(device) else {
        return bf.clone();
    };
    let mut bf = bf.clone();
    let get = |bf: &Value, key: &str| bf.get(key).cloned().unwrap_or_default();
    let put = |bf: &mut Value, key: &str, v: Value| {
        py::set_path(bf, key, v);
    };
    if !d.shelves {
        put(&mut bf, "low_shelf", Value::Bool(false));
        put(&mut bf, "high_shelf", Value::Bool(false));
    }
    let used = if d.bands.is_some() {
        i64::from(py::truthy(&get(&bf, "low_shelf"))) + i64::from(py::truthy(&get(&bf, "high_shelf")))
    } else {
        0
    };
    let room = Value::Int(d.bands.map_or(d.peaks, |b| b - used).max(1));
    if let Value::List(counts) = get(&bf, "filter_counts") {
        let kept = counts.iter().map(|n| py::min2(n, &room)).collect();
        put(&mut bf, "filter_counts", Value::List(py::sorted_set(kept)));
    }
    if let Some((lo, hi)) = d.gain {
        let gain_min = py::max2(&get(&bf, "gain_min"), &lo.value());
        put(&mut bf, "gain_min", gain_min);
        if let Value::List(gains) = get(&bf, "gain_max") {
            let kept = gains.iter().map(|g| py::min2(&py::max2(g, &Value::Float(0.5)), &hi.value())).collect();
            put(&mut bf, "gain_max", Value::List(py::sorted_set(kept)));
        }
    }
    if let Some((lo, hi)) = d.q {
        let mut q_min = py::min2(&py::max2(&get(&bf, "q_min"), &lo.value()), &hi.value());
        // (your Q from at or past the device's top: from its bottom, so there's a range)
        if py::ge(&q_min, &hi.value()) == Some(true) {
            q_min = lo.value();
        }
        put(&mut bf, "q_min", q_min.clone());
        if let Value::List(qs) = get(&bf, "q_max") {
            let kept: Vec<Value> = qs.iter().map(|q| py::min2(&py::max2(q, &q_min), &hi.value())).collect();
            let kept: Vec<Value> = py::sorted_set(kept).into_iter().filter(|q| !py::eq(q, &q_min)).collect();
            put(&mut bf, "q_max", Value::List(if kept.is_empty() { vec![hi.value()] } else { kept }));
        }
    }
    if let Some((lo, hi)) = d.freq
        && let Some(Value::List(range)) = bf.get("freq_range").cloned()
        && range.len() >= 2
    {
        let mut new = vec![py::max2(&range[0], &lo.value()), py::min2(&range[1], &hi.value())];
        // (yours outside the device's: the device's own)
        if py::ge(&new[0], &new[1]) == Some(true) {
            new = vec![py::max2(&lo.value(), &Value::Int(20)), py::min2(&hi.value(), &Value::Int(20000))];
        }
        put(&mut bf, "freq_range", Value::List(new));
    }
    bf
}

/// "x kHz" from 1000 Hz up, else "x Hz".
fn hz(v: f64) -> String {
    if v >= 1000.0 { format!("{} kHz", fmt_g(v / 1000.0)) } else { format!("{} Hz", fmt_g(v)) }
}

/// A line on what the layout holds (the page shows it under the layout); None for a key that is no layout.
pub fn summary(key: &str) -> Option<String> {
    if key == "any" {
        return Some(
            "Filters at all frequencies, with the filter counts that you set: for EQ apps with no limits on the \
             filters."
                .to_owned(),
        );
    }
    let offered = counts(key);
    if !offered.is_empty() {
        // (each count has its own ends and Q: only the counts are said)
        let n: Vec<f64> = offered.iter().map(|&c| c as f64).collect();
        return Some(format!("{} bands: Best fit adjusts only their gains.", listed(&n, "or")));
    }
    if let Some(f) = fixed(key) {
        let (first, last) = (f.freqs.first()?.f64(), f.freqs.last()?.f64());
        return Some(format!(
            "{} bands, {} to {}, Q {}: Best fit adjusts only their gains.",
            f.freqs.len(),
            hz(first),
            hz(last),
            fmt_g(f.q.f64())
        ));
    }
    if key == OWN_BANDS {
        return Some("The frequencies and Q that you set: Best fit adjusts only their gains.".to_owned());
    }
    let d = device(key)?;
    let mut parts = vec![if d.open {
        "unlimited filters".to_owned()
    } else if let Some(b) = d.bands {
        format!("up to {b} peaking/shelf filters")
    } else {
        format!("up to {} peaking filters{}", d.peaks, if d.shelves { " + low/high shelves" } else { "" })
    }];
    if let Some((lo, hi)) = d.gain {
        parts.push(format!("gain {} to {} dB", fmt_g(lo.f64()), fmt_g(hi.f64())));
    }
    if let Some((lo, hi)) = d.q {
        parts.push(format!("Q {} to {}", fmt_g(lo.f64()), fmt_g(hi.f64())));
    }
    if let Some((lo, hi)) = d.freq {
        parts.push(format!("frequency {} to {}", hz(lo.f64()), hz(hi.f64())));
    }
    Some(format!("{} limits: {}", d.name, parts.join(", ")))
}

/// A row of the layouts' list, for the page (layouts.listing).
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct LayoutRow {
    pub key: String,
    pub name: String,
    pub group: String,
    pub summary: String,
    pub fixed: bool,
    pub shelves: bool,
}

/// Every layout in the list's order.
pub fn listing() -> Vec<LayoutRow> {
    keys()
        .iter()
        .map(|k| LayoutRow {
            key: k.clone(),
            name: name(k),
            group: if k == "any" {
                "Any"
            } else if k.starts_with("app:") {
                "EQ apps (Your EQ app)"
            } else {
                "Graphic EQ"
            }
            .to_owned(),
            summary: summary(k).unwrap_or_default(),
            fixed: is_fixed(k),
            shelves: device(k).map_or(!is_fixed(k), |d| d.shelves),
        })
        .collect()
}
