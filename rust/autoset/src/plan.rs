//! The automatic values from the analysis, each with its reason (autoset.plan, _Plan): Fit up to, then Best fit's
//! filter counts up to where fits stop improving (32 filters), the boost, cut and Q limits the curves need, the low
//! shelf and the penalties, then the pick. An EQ app's limits lower them in the notes, which then say "(app limit)";
//! a value the app can't take gets no note. A value beside a from/to value you set moves to stay on its side, with a
//! note "Auto-adjusted …". Every value stays within its setting's floor and ceiling (eqset's limits).
//!
//! Values keep Python's kinds (20 and 20.0 apart), as 1.7.17 wrote them into the settings.

use base::pyjson::{Dict, Value};
use eqset::layouts;
use eqset::py::{self, fmt_g, fmt_g_signed};
use eqset::settings::{AUTO_NAMES, LIMIT_PAIRS, Rules, get_path, set_path};
use serde::Serialize;
use ts_rs::TS;

use crate::analyse::{Analysis, BandWhy};
use crate::max_py;

/// dB: the audible limit, below which two EQs sound the same (the pick, "Same sound below").
pub const EAR_DB: f64 = 0.25;

/// The fighting-filter penalties a growing run tries, each with every boost and Q limit.
pub const FIGHTS: [f64; 2] = [0.003, 0.01];

/// A note: which setting it is about, and its line (80 characters at most).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
pub struct Note {
    pub path: String,
    pub text: String,
}

/// The automatic values ({path: value}, in the order they were made) and their notes.
#[derive(Clone, Debug, Default, PartialEq, Serialize, TS)]
pub struct Plan {
    #[ts(type = "Record<string, unknown>")]
    pub values: Values,
    pub notes: Vec<Note>,
}

/// Settings' values by their paths, in their order (written as a JSON object).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Values(pub Dict);

impl std::ops::Deref for Values {
    type Target = Dict;
    fn deref(&self) -> &Dict {
        &self.0
    }
}

impl std::ops::DerefMut for Values {
    fn deref_mut(&mut self) -> &mut Dict {
        &mut self.0
    }
}

impl Serialize for Values {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_map(self.0.iter())
    }
}

/// How a value is rounded: to whole numbers, or to halves (Q).
#[derive(Clone, Copy, PartialEq)]
enum Step {
    One,
    Half,
}

/// A setting's floor and ceiling (its list's, for an item of a list: "scoring.band_hz.1"), none: unbounded.
fn setting_range(path: &str) -> (Value, Value) {
    let rules = Rules::this_pc();
    let parent = path.rsplit_once('.').map_or(path, |(p, _)| p);
    match rules.limit(path).or_else(|| rules.limit(parent)) {
        Some(l) => (l.min.value(), l.max.value()),
        None => (Value::Float(f64::NEG_INFINITY), Value::Float(f64::INFINITY)),
    }
}

/// The unit of a setting's own limit ("Hz", "dB"), if it has one.
fn unit_of(path: &str) -> Option<&'static str> {
    Rules::this_pc().limit(path).and_then(|l| l.unit)
}

/// Within a setting's floor and ceiling, in Python's order: max(x, lo) keeps x unless lo is greater, min likewise.
fn within(x: Value, path: &str) -> Value {
    let (lo, hi) = setting_range(path);
    py::min2(&py::max2(&x, &lo), &hi)
}

/// A value rounded to whole numbers or halves (a half to the even), within the setting's floor and ceiling
/// (_round_within): whole numbers as ints, halves as floats of 3 places at most.
fn round_within(path: &str, v: f64, step: Step) -> Value {
    let x = match step {
        Step::One => Value::Int(v.round_ties_even() as i64),
        Step::Half => Value::Float((v / 0.5).round_ties_even() * 0.5),
    };
    match (within(x, path), step) {
        (Value::Float(r), Step::One) => Value::Int(r.trunc() as i64),
        (Value::Float(r), Step::Half) => Value::Float(py::round_places(r, 3)),
        (r, _) => r,
    }
}

/// A round value just above (up) or below a, within the setting's floor and ceiling (_round_beyond): frequencies a
/// quarter further (in round tens, hundreds or thousands), gains 1 dB, Q 0.5.
pub(crate) fn round_beyond(path: &str, a: &Value, up: bool) -> Value {
    let a = py::as_f64(a).unwrap_or(f64::NAN);
    let x = match unit_of(path) {
        Some("Hz") => {
            let step = if a >= 2000.0 {
                1000.0
            } else if a >= 200.0 {
                100.0
            } else {
                10.0
            };
            let n = if up { (a * 1.25 / step).ceil() } else { (a / 1.25 / step).floor() };
            Value::Int((n * step) as i64)
        }
        Some("dB") => Value::Int(if up { a.floor() as i64 + 1 } else { a.ceil() as i64 - 1 }),
        _ => Value::Float(if up { (a * 2.0).floor() / 2.0 + 0.5 } else { (a * 2.0).ceil() / 2.0 - 0.5 }),
    };
    within(x, path)
}

/// A frequency as a note says it: "8.5 kHz", "500 Hz".
pub(crate) fn fmt_hz(v: f64) -> String {
    if v >= 1000.0 {
        format!("{} kHz", fmt_g(py::round_places(v / 1000.0, 1)))
    } else {
        format!("{} Hz", fmt_g(v.round_ties_even()))
    }
}

/// A setting's value as a note says it, with the setting's unit ("15 kHz", "+7 dB", "2.5"; a list: each value).
fn fmt_value(path: &str, v: &Value) -> String {
    if let Value::List(items) = v {
        return items.iter().map(|x| fmt_value(path, x)).collect::<Vec<_>>().join(", ");
    }
    let x = py::as_f64(v).unwrap_or(f64::NAN);
    match unit_of(path) {
        Some("Hz") => fmt_hz(x),
        Some("dB") => format!("{} dB", fmt_g_signed(x)),
        _ => fmt_g(x),
    }
}

/// What Settings calls an automatic setting (the path itself for one without a name).
fn auto_name(path: &str) -> &str {
    AUTO_NAMES.iter().find(|(p, _)| *p == path).map_or(path, |(_, name)| name)
}

/// The settings you set yourself (auto.manual).
pub(crate) fn manual_of(cfg: &Value) -> Vec<String> {
    let list = cfg.get("auto").and_then(|a| a.get("manual")).and_then(Value::as_list);
    list.map_or(Vec::new(), |l| l.iter().filter_map(Value::as_str).map(str::to_owned).collect())
}

/// The values of `ladder` at most `top` (with 1e-9 to spare), each once, the first k of them, in rising order.
fn first_within(ladder: &[Value], k: usize, top: &Value) -> Vec<Value> {
    let top = py::as_f64(top).unwrap_or(f64::NAN) + 1e-9;
    let mut out: Vec<Value> = Vec::new();
    for v in ladder {
        if py::as_f64(v).is_some_and(|x| x <= top) && !out.iter().any(|o| py::eq(o, v)) {
            out.push(v.clone());
        }
        if out.len() >= k {
            break;
        }
    }
    py::sorted(out)
}

/// Python's `a < b or (not strict and a == b)` (False where Python can't compare them).
fn in_order(a: &Value, b: &Value, strict: bool) -> bool {
    py::lt(a, b) == Some(true) || (!strict && py::eq(a, b))
}

/// An automatic value next to a "from" or "to" value you set stays on its side of it ("Fit from" set to 12 kHz while
/// the automatic "to" would be 10 kHz: "to" moves up to 15 kHz), so every pair stays in order
/// (_keep_pairs_in_order).
fn keep_pairs_in_order(cfg: &Value, values: &mut Dict, notes: &mut Vec<Note>) {
    let manual = manual_of(cfg);
    for pair in LIMIT_PAIRS {
        let auto = |values: &Dict, p: &str| values.contains_key(p) && !manual.iter().any(|m| m == p);
        let get = |values: &Dict, p: &str| {
            if auto(values, p) { values.get(p).cloned() } else { get_path(cfg, p).cloned() }
        };
        let (Some(a), Some(b)) = (get(values, pair.lo), get(values, pair.hi)) else {
            continue;
        };
        if auto(values, pair.lo) == auto(values, pair.hi) {
            continue;
        }
        let ok = |x: &Value, y: &Value| in_order(x, y, pair.strict);
        if auto(values, pair.hi) {
            let new = match &b {
                Value::List(items) => {
                    let kept: Vec<Value> = items.iter().filter(|x| ok(&a, x)).cloned().collect();
                    Value::List(if kept.is_empty() { vec![round_beyond(pair.hi, &a, true)] } else { kept })
                }
                _ if ok(&a, &b) => b.clone(),
                _ => round_beyond(pair.hi, &a, true),
            };
            let least = match &new {
                Value::List(items) => py::min_of(items).unwrap_or_default(),
                v => v.clone(),
            };
            if !py::eq(&new, &b) && ok(&a, &least) {
                let text = format!(
                    "Auto-adjusted {}: {} (your minimum is {})",
                    auto_name(pair.hi),
                    fmt_value(pair.hi, &new),
                    fmt_value(pair.lo, &a)
                );
                values.insert(pair.hi.to_owned(), new);
                notes.push(Note { path: pair.hi.to_owned(), text });
            }
        } else {
            let least = match &b {
                Value::List(items) => py::min_of(items).unwrap_or_default(),
                v => v.clone(),
            };
            let below = round_beyond(pair.lo, &least, false);
            if !ok(&a, &least) && ok(&below, &least) {
                let text = format!(
                    "Auto-adjusted {}: {} (your maximum is {})",
                    auto_name(pair.lo),
                    fmt_value(pair.lo, &below),
                    fmt_value(pair.hi, &least)
                );
                values.insert(pair.lo.to_owned(), below);
                notes.push(Note { path: pair.lo.to_owned(), text });
            }
        }
    }
}

/// The automatic values written into the settings, but those you set yourself (autoset.apply).
pub fn apply(cfg: &mut Value, values: &Dict) {
    let manual = manual_of(cfg);
    for (path, value) in values {
        if !manual.iter().any(|m| m == path) {
            set_path(cfg, path, value.clone());
        }
    }
}

/// The automatic values for these settings and analysis, with their notes (autoset.plan): for Make an EQ's method
/// (the settings' "mode"; Best fit is the only one).
pub fn plan(cfg: &Value, an: &Analysis) -> Plan {
    let mut p = Planner { cfg, an, out: Plan::default() };
    let mode = cfg.get("mode").and_then(Value::as_str).unwrap_or("best_fit");
    p.scored_range();
    let lay = cfg.get("best_fit").and_then(|b| b.get("layout")).and_then(Value::as_str).unwrap_or("any");
    if mode == "best_fit" {
        p.best_fit(lay);
        if !layouts::is_fixed(lay) {
            p.picking(false);
        } else if !layouts::counts(lay).is_empty() {
            // (a graphic EQ app with several band counts: one result each)
            p.picking(true);
        }
    }
    let Plan { mut values, mut notes } = p.out;
    keep_pairs_in_order(cfg, &mut values, &mut notes);
    Plan { values, notes }
}

struct Planner<'a> {
    cfg: &'a Value,
    an: &'a Analysis,
    out: Plan,
}

impl Planner<'_> {
    fn note(&mut self, path: &str, text: String) {
        self.out.notes.push(Note { path: path.to_owned(), text });
    }

    fn value(&mut self, path: &str, v: Value) {
        self.out.values.insert(path.to_owned(), v);
    }

    fn scored_range(&mut self) {
        let an = self.an;
        let top = an.band_top as f64;
        self.value("scoring.band_hz.1", round_within("scoring.band_hz.1", top, Step::One));
        let text = match an.band_why {
            BandWhy::Agree => {
                format!("Fit up to {}: your {} files stay consistent until here", fmt_hz(top), an.n_files)
            }
            BandWhy::Data => {
                format!("Fit up to {}: no measurement data above {}", fmt_hz(top), fmt_hz(an.data_top as f64))
            }
            _ if an.unstable_from.is_some_and(|u| u != 0) => format!(
                "Fit up to {}: your {} files diverge above {}",
                fmt_hz(top),
                an.n_files,
                fmt_hz(an.unstable_from.unwrap_or_default() as f64)
            ),
            // (the default, 10 kHz: above it a measurement changes with how the IEM or headphone sits)
            _ => format!("Fit up to {} (default): measurements above {} vary with fit", fmt_hz(top), fmt_hz(top)),
        };
        self.note("scoring.band_hz.1", text);
    }

    /// The filter counts to try: every count up to the setting's ceiling (the EQs are grown, so each count is made
    /// on the way to the next anyway).
    fn counts(&self) -> Vec<Value> {
        let top = py::as_f64(&setting_range("best_fit.filter_counts").1).unwrap_or(32.0) as i64;
        (1..=top).map(Value::Int).collect()
    }

    fn gain_top(&self) -> Value {
        let want = max_py(4.0, self.an.need_boost + 2.0).ceil();
        round_within("best_fit.gain_max", want, Step::One)
    }

    fn cut_floor(&self) -> Value {
        let need = max_py(6.0, -self.an.need_cut + 2.0).ceil();
        round_within("best_fit.gain_min", -need, Step::One)
    }

    fn q_top(&self) -> Value {
        round_within("best_fit.q_max", max_py(2.0, self.an.q_need * 1.25), Step::Half)
    }

    /// The Q limits to try at a search width (0.5: Standard's, 1: Thorough's): the ladder reaches Q 3 or 5 whatever
    /// the narrowest peak is (with 8 to 16 filters Q 3 to 5 matched closer on real measurements), k of them at most.
    fn q_list(&self, qt: &Value, width: f64, k: usize) -> Vec<Value> {
        let path = "best_fit.q_max";
        let half = |q: &Value| round_within(path, py::as_f64(q).unwrap_or(f64::NAN), Step::Half);
        let reach = Value::Float(if width < 0.67 { 3.0 } else { 5.0 });
        let hi = half(&py::max2(qt, &reach));
        let f = |x: f64| Value::Float(x);
        let ladder: Vec<Value> = if width < 0.67 {
            vec![hi.clone(), qt.clone(), Value::Int(2), Value::Int(1), f(1.5)]
        } else {
            vec![hi.clone(), Value::Int(3), Value::Int(4), qt.clone(), Value::Int(2)]
        };
        first_within(&ladder.iter().map(half).collect::<Vec<_>>(), k, &hi)
    }

    fn best_fit(&mut self, lay: &str) {
        // (fixed bands: only the bands' gains are fitted, so none of these is used; the gray line below Best fit in
        // Settings says so)
        if layouts::is_fixed(lay) {
            return;
        }
        let an = self.an;
        let counts = self.counts();
        let mut nmax = py::max_of(&counts).unwrap_or_default();
        let (mut gt, mut qt) = (self.gain_top(), self.q_top());
        // One search (2026-10-13, 15 IEMs and headphones): every boost and Q limit Standard and Thorough tried, each
        // with both fighting-filter penalties: the fewest filters any of them found for every pair
        let qm = py::sorted_set([self.q_list(&qt, 0.5, 4), self.q_list(&qt, 1.0, 5)].concat());
        let ladder = [gt.clone(), Value::Int(6), Value::Int(9), Value::Int(3)];
        let gains = first_within(&ladder, 3, &gt);
        let mut qhi = py::max_of(&qm).unwrap_or_default();
        let span = an.span();
        self.value("best_fit.filter_counts", Value::List(counts));
        self.value("best_fit.freq_range.1", Value::Int(if span <= 12000 { 16000 } else { 20000 }));
        let cut = self.cut_floor();
        self.value("best_fit.gain_min", cut);
        self.value("best_fit.gain_max", Value::List(gains));
        self.value("best_fit.q_max", Value::List(qm));
        let mut shelf = an.bass_step.abs() >= 3.0;
        self.value("best_fit.low_shelf", Value::Bool(shelf));
        // High shelf: tested on and off on five measurement/target pairs, it helped about as often as it hurt, and how
        // far off the treble is didn't predict which; the peaking filters cover the treble, so it stays off
        self.value("best_fit.high_shelf", Value::Bool(false));
        self.value("best_fit.fight_penalty", Value::List(FIGHTS.iter().map(|&x| Value::Float(x)).collect()));
        let (mut cap_g, mut cap_q) = ("", "");
        if let Some(d) = layouts::device(lay) {
            // (the EQ app's own limit below the value the curves ask for: the note says so, or "Max gain +3 dB:
            // largest needed is +8.0 dB" looks like a mistake)
            if d.gain.is_some_and(|(_, hi)| py::lt(&hi.value(), &gt) == Some(true)) {
                cap_g = " (app limit)";
            }
            if d.q.is_some_and(|(_, hi)| py::lt(&hi.value(), &qt) == Some(true)) {
                cap_q = " (app limit)";
            }
            let mut applied = self.cfg.clone();
            apply(&mut applied, &self.out.values);
            let dev = layouts::device_settings(applied.get("best_fit").unwrap_or(&Value::Null));
            let most =
                |key: &str| dev.get(key).and_then(Value::as_list).and_then(|l| py::max_of(l)).unwrap_or_default();
            nmax = py::min2(&nmax, &most("filter_counts"));
            gt = py::min2(&gt, &most("gain_max"));
            qt = py::min2(&qt, &most("q_max"));
            qhi = py::min2(&qhi, &most("q_max"));
            // (the app has no shelves: no line "Low shelf on")
            shelf = shelf && dev.get("low_shelf").is_some_and(py::truthy);
        }
        let n = py::str_of(&nmax);
        let needs = if an.features > 0 {
            format!("{} peaks/dips to correct", an.features)
        } else {
            "overall shape only".to_owned()
        };
        let s = if py::eq(&nmax, &Value::Int(1)) { "" } else { "s" };
        self.note("best_fit.filter_counts", format!("Maximum {n} filter{s}: {needs}"));
        self.note(
            "best_fit.gain_max",
            format!("Max gain +{} dB{cap_g}: largest needed is +{:.1} dB", py::str_of(&gt), an.need_boost),
        );
        self.note_q(&qt, &qhi, cap_q);
        // (no line for the penalties: they have no box, and Settings to try says how many a run tries)
        if shelf {
            let side = if an.bass_step > 0.0 { "below" } else { "above" };
            self.note(
                "best_fit.low_shelf",
                format!("Low shelf on: bass is {:.1} dB {side} target", an.bass_step.abs()),
            );
        }
        if layouts::device(lay).is_some()
            && let Some(line) = layouts::summary(lay)
        {
            self.note("best_fit.layout", line);
        }
    }

    /// "Max Q 4 (also tries Q 5): sharpest peak/dip is Q 3.0": a second limit the app tries is in the line; without
    /// one, the Q needed is "~Q 3.0" (a line stays 80 characters at most).
    fn note_q(&mut self, qt: &Value, hi: &Value, cap: &str) {
        let an = self.an;
        let also = py::truthy(hi) && py::lt(qt, hi) == Some(true);
        let mut text = format!("Max Q {}{cap}", fmt_g(py::as_f64(qt).unwrap_or(f64::NAN)));
        if also {
            text += &format!(" (also tries Q {})", fmt_g(py::as_f64(hi).unwrap_or(f64::NAN)));
        }
        if an.q_at.is_some_and(|q| q != 0) {
            text += &format!(": sharpest peak/dip is {}Q {:.1}", if also { "" } else { "~" }, an.q_need);
        } else {
            text += ": no sharp peaks or dips";
        }
        self.note("best_fit.q_max", text);
    }

    /// The pick: the simplest result that sounds the same as the target (within EAR_DB everywhere, ear-smoothed);
    /// bands: in the words for a graphic EQ app with several band counts.
    fn picking(&mut self, bands: bool) {
        self.value("scoring.pick", Value::from("audible"));
        self.value("scoring.ear_db", Value::Float(EAR_DB));
        let what = if bands { "bands" } else { "filters" };
        self.note("scoring.pick", format!("Fewest {what} for the same sound (≤ {} dB)", fmt_g(EAR_DB)));
    }
}
