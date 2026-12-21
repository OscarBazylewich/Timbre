//! What the checks of the tracing, the curves and the saving share: the recorded fixture (fixtures\trace.json, made by
//! rust\tools\record_trace_fixtures.py), a tracer set up as the recorder set it up, the recorder's steps replayed, and
//! a tracer's curves and settings compared with a recorded state.

#![allow(dead_code)]

use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

use base::pyjson::Value;
use tracer::trace::Seed;
use tracer::{Curve, Rgb, Setting, Tracer};

use crate::common::{field, fixtures, list, number, png, same, text};

pub fn tx() -> &'static Value {
    testkit::fixture(&fixtures().join("trace.json"))
}

pub fn part(name: &str) -> &'static Value {
    tx().get(name).unwrap_or_else(|| panic!("trace.json has no {name}"))
}

/// A form of the sample graph as the tracer gets it, and whether it is a JPEG; each read once.
pub fn form(name: &str) -> (Arc<Rgb>, bool) {
    static READ: OnceLock<HashMap<String, (Arc<Rgb>, bool)>> = OnceLock::new();
    let forms = READ.get_or_init(|| {
        list(part("forms"))
            .iter()
            .map(|f| {
                let f = list(f);
                let name = text(&f[0]).to_owned();
                let picture = png(&format!("sample-{name}.png"));
                (name, (picture, f[1].as_bool() == Some(true)))
            })
            .collect()
    });
    forms.get(name).unwrap_or_else(|| panic!("no form {name}")).clone()
}

pub fn setting(name: &str) -> Setting {
    match name {
        "tol" => Setting::Tol,
        "ppo" => Setting::Ppo,
        "fmin" => Setting::Fmin,
        "fmax" => Setting::Fmax,
        "dashed" => Setting::Dashed,
        other => panic!("no setting {other}"),
    }
}

/// A tracer as the recorder's setup_tracer makes it: the automatic settings on or off, the picture loaded, the dB
/// values typed (the defaults fitted), then the values and marks given.
pub fn set_up(form_name: &str, setup: &Value) -> Tracer {
    let (rgb, jpeg) = form(form_name);
    let mut t = Tracer::new();
    t.ta.enabled = setup.get("enabled").and_then(Value::as_bool).unwrap_or(true);
    t.load(rgb, setup.get("name").and_then(Value::as_str).unwrap_or("Sample IEM"), jpeg);
    t.v.d1 = setup.get("d1").and_then(Value::as_str).unwrap_or("90").to_owned();
    t.v.d2 = setup.get("d2").and_then(Value::as_str).unwrap_or("40").to_owned();
    t.typed.d = true;
    t.fit_settings();
    if let Some(v) = setup.get("tol") {
        t.v.tol = v.as_i64().expect("a whole tolerance");
    }
    if let Some(v) = setup.get("dashed") {
        t.v.dashed = v.as_bool() == Some(true);
    }
    if let Some(v) = setup.get("ppo") {
        t.v.ppo = v.as_i64().expect("whole points per octave");
    }
    if let Some(v) = setup.get("fmin") {
        t.v.fmin = text(v).to_owned();
    }
    if let Some(v) = setup.get("fmax") {
        t.v.fmax = text(v).to_owned();
    }
    if let Some(v) = setup.get("every") {
        t.v.every = v.as_bool() == Some(true);
    }
    if let Some(v) = setup.get("manual") {
        t.ta.manual = list(v).iter().map(|m| setting(text(m))).collect();
    }
    t
}

/// What a step gave: its words, a count, a seed, or nothing.
#[derive(Debug, PartialEq)]
pub enum Said {
    Words(String),
    Count(usize),
    Seed(Option<Seed>),
    Nothing,
}

/// One of the recorder's steps (its act()) on the tracer.
pub fn act(t: &mut Tracer, a: &[Value]) -> Said {
    let n = |i: usize| number(&a[i]);
    let at = |i: usize| a[i].as_i64().expect("a whole number") as usize;
    match text(&a[0]) {
        "auto" => Said::Words(t.auto_trace()),
        "click" => Said::Words(t.trace_at(n(1), n(2), a[3].as_i64())),
        "add" => Said::Words(t.add_curve()),
        "select" => {
            t.select_curve(at(1));
            Said::Nothing
        }
        "rename" => {
            t.rename_curve(at(1), text(&a[2]));
            Said::Nothing
        }
        // (what the automatic read marks: its target line)
        "mark" => {
            let c = &mut t.curves[at(1)];
            (c.target, c.website_line) = (true, true);
            Said::Nothing
        }
        "remove" => {
            t.remove_curve(at(1));
            Said::Nothing
        }
        "undo" => {
            t.undo();
            Said::Nothing
        }
        "redo" => {
            t.redo();
            Said::Nothing
        }
        "smooth" => {
            t.smooth();
            Said::Nothing
        }
        "clear" => Said::Words(t.clear()),
        // (Draw's press: one Undo step, then a piece of no length)
        "press" => {
            t.push_undo();
            t.draw_segment(n(1), n(2), n(1), n(2));
            Said::Nothing
        }
        "draw" => {
            t.draw_segment(n(1), n(2), n(3), n(4));
            Said::Nothing
        }
        "erase" => Said::Count(t.erase(n(1), n(2), n(3), n(4))),
        "seed" => {
            let skip = if a[1].as_str() == Some("cur") { Some(t.cur) } else { None };
            Said::Seed(t.auto_seed(skip))
        }
        other => panic!("no step {other}"),
    }
}

/// Whether what a step gave is what the recorder's gave.
pub fn said_alike(got: &Said, want: &Value) -> bool {
    match got {
        Said::Words(w) => want.as_str() == Some(w.as_str()),
        Said::Count(k) => want.as_i64() == Some(*k as i64),
        Said::Nothing => want.is_null(),
        Said::Seed(None) => want.is_null(),
        Said::Seed(Some(s)) => want
            .as_list()
            .is_some_and(|w| w[0].as_i64() == Some(s.x) && same(number(&w[1]), s.y) && w[2].as_i64() == s.hue),
    }
}

/// CRC-32 of a curve's rows as little-endian float64, every NaN as one NaN (the recorder's crc_of).
pub fn crc_of(ys: &[f64]) -> u32 {
    let bytes: Vec<u8> = ys.iter().flat_map(|&y| if y.is_nan() { f64::NAN } else { y }.to_le_bytes()).collect();
    crc32fast::hash(&bytes)
}

/// CRC-32 of pairs of numbers as little-endian float64, two by two (the recorder's crc of a points list).
pub fn crc_of_pairs(pairs: &[(f64, f64)]) -> u32 {
    let bytes: Vec<u8> = pairs.iter().flat_map(|&(a, b)| [a.to_le_bytes(), b.to_le_bytes()]).flatten().collect();
    crc32fast::hash(&bytes)
}

/// How a curve's rows differ from the recorded ones (empty: none), to the last bit.
pub fn rows_diff(c: &Curve, want: &Value) -> Vec<String> {
    let mut d = Vec::new();
    let fin: Vec<usize> = (0..c.ys.len()).filter(|&i| c.ys[i].is_finite()).collect();
    let got = (fin.len() as i64, fin.first().map(|&i| i as i64), fin.last().map(|&i| i as i64), c.ys.len() as i64);
    let rec = (
        field(want, "n").as_i64().unwrap_or(-1),
        field(want, "first").as_i64(),
        field(want, "last").as_i64(),
        field(want, "len").as_i64().unwrap_or(-1),
    );
    if got != rec {
        d.push(format!(
            "{}: {} traced, columns {:?} to {:?} of {} (1.7.17 {rec:?})",
            c.label, got.0, got.1, got.2, got.3
        ));
    }
    if field(want, "crc").as_i64() != Some(i64::from(crc_of(&c.ys))) {
        let far = match want.get("ys") {
            Some(ys) => {
                let rec: Vec<f64> = list(ys).iter().map(number).collect();
                let off: Vec<(usize, f64, f64)> = rec
                    .iter()
                    .zip(&c.ys)
                    .enumerate()
                    .filter(|(_, (a, b))| !same(**a, **b))
                    .map(|(i, (a, b))| (i, *b, *a))
                    .take(4)
                    .collect();
                format!("{off:?}")
            }
            None => String::new(),
        };
        d.push(format!("{}: other rows than 1.7.17's {far}", c.label));
    }
    d
}

/// How the tracer differs from a recorded state (empty: none): the selected curve, each curve (name, colour, marks,
/// rows), Dashed or dotted line, Color tolerance, the marks and notes of the automatic settings, Undo and Redo.
pub fn state_diff(t: &Tracer, want: &Value) -> Vec<String> {
    let mut d = Vec::new();
    if field(want, "cur").as_i64() != Some(t.cur as i64) {
        d.push(format!("selected {}", t.cur));
    }
    let curves = list(field(want, "curves"));
    if curves.len() != t.curves.len() {
        d.push(format!("{} curves, 1.7.17 {}", t.curves.len(), curves.len()));
    }
    for (c, w) in t.curves.iter().zip(curves) {
        if text(field(w, "label")) != c.label {
            d.push(format!("name {:?}", c.label));
        }
        let colour =
            field(w, "colour").as_list().map(|l| l.iter().map(|v| v.as_i64().unwrap_or(-1)).collect::<Vec<_>>());
        if colour != c.colour.map(|k| k.iter().map(|&v| i64::from(v)).collect()) {
            d.push(format!("{}: colour {:?}", c.label, c.colour));
        }
        if field(w, "target").as_bool() != Some(c.target) || field(w, "website_line").as_bool() != Some(c.website_line)
        {
            d.push(format!("{}: marks {} {}", c.label, c.target, c.website_line));
        }
        d.extend(rows_diff(c, field(w, "rows")));
    }
    let flags = [("dashed", t.v.dashed), ("dashed_found", t.ta.dashed_found)];
    for (k, got) in flags {
        if field(want, k).as_bool() != Some(got) {
            d.push(format!("{k} {got}"));
        }
    }
    if field(want, "tol").as_i64() != Some(t.v.tol) {
        d.push(format!("tol {}", t.v.tol));
    }
    let mut manual: Vec<Setting> = list(field(want, "manual")).iter().map(|m| setting(text(m))).collect();
    manual.sort();
    if t.ta.manual.iter().copied().collect::<Vec<_>>() != manual {
        d.push(format!("manual {:?}", t.ta.manual));
    }
    let notes = field(want, "notes").as_dict().expect("notes");
    let n = &t.ta.notes;
    for (k, got) in [("dashed", &n.dashed), ("fmax", &n.fmax), ("fmin", &n.fmin), ("ppo", &n.ppo), ("tol", &n.tol)] {
        let rec = notes.get(k).and_then(Value::as_str);
        if rec != got.as_deref() {
            d.push(format!("note {k}: {got:?}"));
        }
    }
    let auto = field(want, "auto").as_dict().expect("auto");
    let a = &t.ta.auto;
    for (k, got) in [("fmax", a.fmax), ("fmin", a.fmin), ("ppo", a.ppo), ("tol", a.tol)] {
        if auto.get(k).and_then(Value::as_i64) != got {
            d.push(format!("auto {k}: {got:?}"));
        }
    }
    let stacks = (t.undo_stack.len() as i64, t.redo_stack.len() as i64);
    if (field(want, "undo").as_i64(), field(want, "redo").as_i64()) != (Some(stacks.0), Some(stacks.1)) {
        d.push(format!("Undo and Redo {stacks:?}"));
    }
    d
}

/// A recorded case's steps replayed on a tracer set up as the recorder's: what differs at each step (empty: none),
/// and the tracer after.
pub fn replay(case: &Value) -> (Vec<String>, Tracer) {
    let mut t = set_up(text(field(case, "form")), case.get("setup").unwrap_or(&Value::Null));
    let mut wrong = Vec::new();
    for (i, (a, step)) in list(field(case, "actions")).iter().zip(list(field(case, "steps"))).enumerate() {
        let said = act(&mut t, list(a));
        let mut d = Vec::new();
        if !said_alike(&said, field(step, "said")) {
            d.push(format!("said {said:?}"));
        }
        if !field(step, "state").is_null() {
            d.extend(state_diff(&t, field(step, "state")));
        }
        if !d.is_empty() {
            wrong.push(format!("{}, step {} {:?}: {d:?}", text(field(case, "name")), i + 1, text(&list(a)[0])));
        }
    }
    (wrong, t)
}

/// The sample graph's true curves (trace_window.sample_image's, from which it is drawn): the left and right channels
/// and the target, dB at frequency f.
pub fn truth(which: usize, f: f64) -> f64 {
    let l2 = f64::log2;
    let iem = |f: f64| {
        62.0 + 6.0 / (1.0 + (f / 140.0).powi(2)) + 9.0 * (-(l2(f / 2700.0).powi(2)) / 0.7).exp()
            - 7.0 * (-(l2(f / 7800.0).powi(2)) / 0.06).exp()
            + 4.0 * (-(l2(f / 12500.0).powi(2)) / 0.12).exp()
            - 7.0 * 0f64.max(l2(f / 15000.0))
    };
    match which {
        0 => iem(f) + 0.6 * (l2(f) * 2.3).sin(),
        1 => iem(f) - 0.8 + 0.9 * (l2(f) * 3.1 + 1.0).sin(),
        _ => {
            60.0 + 4.0 / (1.0 + (f / 100.0).powi(2)) + 8.0 * (-(l2(f / 3000.0).powi(2)) / 1.3).exp()
                - 3.0 * 0f64.max(l2(f / 10000.0))
        }
    }
}

/// The largest difference in dB between a curve's points and a true curve, rounded to 2 places as the Python check
/// rounds it.
pub fn worst(pts: &[(f64, f64)], which: usize) -> f64 {
    eqset::py::round_places(pts.iter().map(|&(f, v)| (v - truth(which, f)).abs()).fold(0.0, f64::max), 2)
}
