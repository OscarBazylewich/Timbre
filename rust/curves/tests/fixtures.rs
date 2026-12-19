//! Every result the app gave today (tests/fixtures/curves.json, made by rust/tools/record_curve_fixtures.py) made
//! again by this library: the same grid, every dB value within DB_TOLERANCE, the same rows and point counts, the
//! same GraphicEQ text, and the same files refused (the same file named). Every difference is listed, with the
//! largest one of each kind.

use std::collections::HashMap;
use std::path::PathBuf;

use curves::filters::{coefficients, filters_db, Filter};
use curves::grid::grid;
use curves::{count_points, graphic_bands, graphic_eq_text, load_curves, preview_curve, read_curve_file, rows};
use curves::{CurveError, Site, TargetAdjust};
use serde_json::Value;

/// The goal allows 0.001 dB; the check is kept far tighter (the values are recorded to 1e-7 dB), so a small real
/// change in the maths still shows.
const DB_TOLERANCE: f64 = 1e-6;

fn project_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join("..")
}

fn fixtures() -> Value {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures").join("curves.json");
    serde_json::from_str(&std::fs::read_to_string(path).expect("the fixtures")).expect("the fixtures' JSON")
}

/// A recorded number: None for null (a value the engine gave as "not a finite number"), else the number.
fn recorded(v: &Value) -> Option<f64> {
    match v {
        Value::Null => None,
        Value::String(s) => Some(match s.as_str() {
            "Infinity" => f64::INFINITY,
            "-Infinity" => f64::NEG_INFINITY,
            _ => f64::NAN,
        }),
        _ => v.as_f64(),
    }
}

fn fnv1a64(text: &str) -> String {
    let mut h: u64 = 0xCBF29CE484222325;
    for b in text.bytes() {
        h = (h ^ b as u64).wrapping_mul(0x100000001B3);
    }
    format!("{h:016x}")
}

fn base64(s: &str) -> Vec<u8> {
    let val = |c: u8| match c {
        b'A'..=b'Z' => c - b'A',
        b'a'..=b'z' => c - b'a' + 26,
        b'0'..=b'9' => c - b'0' + 52,
        b'+' => 62,
        _ => 63,
    };
    let clean: Vec<u8> = s.bytes().filter(|&c| c != b'=').collect();
    let mut out = Vec::new();
    for chunk in clean.chunks(4) {
        let n = chunk.iter().enumerate().fold(0u32, |acc, (i, &c)| acc | (val(c) as u32) << (18 - 6 * i));
        out.extend_from_slice(&n.to_be_bytes()[1..chunk.len()]);
    }
    out
}

/// The differences found, and the largest one of each kind.
#[derive(Default)]
struct Report {
    problems: Vec<String>,
    largest: HashMap<&'static str, f64>,
    checked: HashMap<&'static str, usize>,
}

impl Report {
    fn count(&mut self, kind: &'static str) {
        *self.checked.entry(kind).or_default() += 1;
    }

    /// Recorded values against made ones: a null must be made non-finite, text (an infinity) the same, a number
    /// within `tolerance`.
    fn values(&mut self, kind: &'static str, case: &str, want: &[Value], got: &[f64], tolerance: f64) {
        self.count(kind);
        if want.len() != got.len() {
            self.problems.push(format!("{kind} {case}: {} values recorded, {} made", want.len(), got.len()));
            return;
        }
        let mut worst: Option<(usize, f64)> = None;
        for (i, (w, &g)) in want.iter().zip(got).enumerate() {
            // (NaN must count as not within the tolerance: a difference that is no number is a fault)
            #[allow(clippy::neg_cmp_op_on_partial_ord)]
            let bad = match recorded(w) {
                None => g.is_finite(),
                Some(x) if !x.is_finite() => !(x.is_nan() && g.is_nan() || x == g),
                Some(x) => {
                    let d = (x - g).abs();
                    let largest = self.largest.entry(kind).or_insert(0.0);
                    if d.is_finite() && d > *largest {
                        *largest = d;
                    }
                    !(d <= tolerance)
                }
            };
            if bad && worst.is_none() {
                worst = Some((i, g));
            }
        }
        if let Some((i, g)) = worst {
            self.problems.push(format!("{kind} {case}: point {i} recorded {} made {g}", want[i]));
        }
    }

    fn same<T: PartialEq + std::fmt::Debug>(&mut self, kind: &'static str, case: &str, want: T, got: T) {
        self.count(kind);
        if want != got {
            self.problems.push(format!("{kind} {case}: recorded {want:?}, made {got:?}"));
        }
    }
}

struct Texts {
    fx: Value,
    files: HashMap<String, String>,
}

impl Texts {
    fn get(&self, r: &Value) -> String {
        if let Some(p) = r.get("file").and_then(Value::as_str) {
            return self.files[p].clone();
        }
        if let Some(c) = r.get("crafted").and_then(Value::as_str) {
            return self.fx["crafted"][c].as_str().unwrap().to_owned();
        }
        let name = r["bytes"].as_str().unwrap();
        let case = self.fx["bytes"].as_array().unwrap().iter().find(|b| b["name"] == name).unwrap();
        case["text"].as_str().unwrap().to_owned()
    }
}

/// The refusal a recorded "which file" stands for: a measurement's place, "target" or "no files".
fn refusal(which: &Value) -> Option<CurveError> {
    match which {
        Value::Number(n) => Some(CurveError::NoRows { file: Some(n.as_u64()? as usize) }),
        Value::String(s) if s == "target" => Some(CurveError::NoRows { file: None }),
        Value::String(s) if s == "no files" => Some(CurveError::NoMeasurements),
        _ => None,
    }
}

fn filter_of(v: &Value) -> Filter {
    let n = |k: &str| recorded(&v[k]).unwrap_or(f64::NAN);
    Filter::new(v["type"].as_str().unwrap(), n("freq"), n("gain"), n("q"))
}

#[test]
fn every_recorded_result_is_made_again() {
    let fx = fixtures();
    let mut r = Report::default();

    // the grid and the GraphicEQ's bands
    let want_grid: Vec<f64> = fx["grid"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect();
    r.same("grid length", "", want_grid.len(), grid().len());
    for (i, (w, g)) in want_grid.iter().zip(grid()).enumerate() {
        r.count("grid point");
        if ((w - g) / w).abs() > 1e-12 {
            r.problems.push(format!("grid point {i}: recorded {w}, made {g}"));
        }
    }
    // the loudness tables: every number equal to the engine's
    let tables = &fx["loudness_tables"];
    let list = |v: &Value| -> Vec<f64> { v.as_array().unwrap().iter().map(|x| x.as_f64().unwrap()).collect() };
    for (name, iso, ff) in [
        ("2023", &curves::loudness::tables::ISO_2023, &curves::loudness::tables::FREE_FIELD_2023[..]),
        ("2003", &curves::loudness::tables::ISO_2003, &curves::loudness::tables::FREE_FIELD_2003[..]),
    ] {
        let want_iso: Vec<Vec<f64>> = tables[format!("iso_{name}")].as_array().unwrap().iter().map(list).collect();
        let got_iso: Vec<Vec<f64>> = iso.iter().map(|r| r.to_vec()).collect();
        r.same("loudness table", name, want_iso, got_iso);
        r.same("free-field table", name, list(&tables[format!("free_field_{name}")]), ff.to_vec());
    }
    let bands: Vec<f64> = fx["graphic_bands"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect();
    r.same("GraphicEQ bands", "", bands, graphic_bands().to_vec());

    // the sample files, read from their bytes
    let mut files = HashMap::new();
    for f in fx["files"].as_array().unwrap() {
        let path = f["path"].as_str().unwrap();
        let bytes = std::fs::read(project_root().join(path)).expect("a sample file");
        let text = read_curve_file(&bytes).expect("a sample file's text");
        r.same(
            "file text",
            path,
            (f["text_fnv"].as_str().unwrap().to_owned(), f["text_chars"].as_u64().unwrap() as usize),
            (fnv1a64(&text), text.chars().count()),
        );
        files.insert(path.to_owned(), text);
    }
    for b in fx["bytes"].as_array().unwrap() {
        let text = read_curve_file(&base64(b["b64"].as_str().unwrap())).unwrap();
        r.same("bytes to text", b["name"].as_str().unwrap(), b["text"].as_str().unwrap(), text.as_str());
    }
    let texts = Texts { fx: fx.clone(), files };

    for c in fx["rows"].as_array().unwrap() {
        let text = texts.get(c);
        let got = rows(&text);
        let want: Vec<(f64, f64)> = c["rows"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| (recorded(&p[0]).unwrap(), recorded(&p[1]).unwrap()))
            .collect();
        let same = want.len() == got.len()
            && want.iter().zip(&got).all(|(a, b)| a.0.to_bits() == b.0.to_bits() && a.1.to_bits() == b.1.to_bits());
        r.count("rows");
        if !same {
            r.problems.push(format!(
                "rows {c}: {} rows recorded, {} made, first {:?} / {:?}",
                want.len(),
                got.len(),
                want.first(),
                got.first()
            ));
        }
    }
    for c in fx["count_points"].as_array().unwrap() {
        r.same(
            "point count",
            &c.to_string()[..60.min(c.to_string().len())],
            c["points"].as_u64().unwrap() as usize,
            count_points(&texts.get(c)),
        );
    }

    for p in fx["previews"].as_array().unwrap() {
        let name = p["name"].as_str().unwrap();
        let site: Site = serde_json::from_value(p["site"].clone()).unwrap();
        let owned: Vec<String> = p["texts"].as_array().unwrap().iter().map(|t| texts.get(t)).collect();
        let refs: Vec<&str> = owned.iter().map(String::as_str).collect();
        match (preview_curve(&site, &refs), p["refused"].as_bool().unwrap()) {
            (Ok(v), false) => r.values("preview dB", name, p["vals"].as_array().unwrap(), &v, DB_TOLERANCE),
            (Err(e), true) => r.same("preview refused", name, refusal(&p["refused_file"]), Some(e)),
            (got, _) => {
                r.problems.push(format!("preview {name}: refused {} recorded, made {:?}", p["refused"], got.err()))
            }
        }
    }

    for l in fx["loads"].as_array().unwrap() {
        let name = l["name"].as_str().unwrap();
        let site: Site = serde_json::from_value(l["site"].clone()).unwrap();
        let adjust: TargetAdjust = serde_json::from_value(l["adjust"].clone()).unwrap();
        let owned: Vec<String> = l["measurements"].as_array().unwrap().iter().map(|t| texts.get(t)).collect();
        let refs: Vec<&str> = owned.iter().map(String::as_str).collect();
        let target = texts.get(&l["target"]);
        let got = load_curves(&site, &adjust, &refs, &target);
        match (l["refused"].as_str(), got) {
            (None, Ok(c)) => {
                r.values("measurement dB", name, l["meas"].as_array().unwrap(), &c.meas, DB_TOLERANCE);
                r.values("target dB", name, l["target_db"].as_array().unwrap(), &c.target, DB_TOLERANCE);
                r.values(
                    "offsets",
                    name,
                    &[l["p_norm"].clone(), l["t_norm"].clone()],
                    &[c.p_norm, c.t_norm],
                    DB_TOLERANCE,
                );
                r.same("file count", name, l["n_files"].as_u64().unwrap() as usize, c.n_files);
                if let Some(chs) = l.get("channels").and_then(Value::as_array) {
                    r.same("channel count", name, chs.len(), c.channels.len());
                    for (w, g) in chs.iter().zip(&c.channels) {
                        r.values("channel dB", name, w.as_array().unwrap(), g, DB_TOLERANCE);
                    }
                }
            }
            (Some("invalid measurement"), Err(CurveError::InvalidMeasurement))
            | (Some("invalid target"), Err(CurveError::InvalidTarget)) => r.count("load refused"),
            (Some("no curve"), Err(e)) => r.same("load refused", name, refusal(&l["refused_file"]), Some(e)),
            (want, got) => r.problems.push(format!("load {name}: recorded {want:?}, made {:?}", got.map(|_| "curves"))),
        }
    }

    for c in fx["responses"].as_array().unwrap() {
        let filters: Vec<Filter> = c["filters"].as_array().unwrap().iter().map(filter_of).collect();
        let rate = c["rate"].as_f64().unwrap();
        let got = filters_db(grid(), &filters, rate);
        r.values("filter dB", &format!("{} at {rate}", c["name"]), c["db"].as_array().unwrap(), &got, DB_TOLERANCE);
    }
    for c in fx["coefficients"].as_array().unwrap() {
        let f = filter_of(&c["filter"]);
        let rate = c["rate"].as_f64().unwrap();
        let got = coefficients(&f, rate).map(|k| k.to_vec()).unwrap_or_default();
        r.values("coefficients", &format!("{f:?} at {rate}"), c["coefficients"].as_array().unwrap(), &got, 1e-12);
    }
    for c in fx["graphic"].as_array().unwrap() {
        let filters: Vec<Filter> = c["filters"].as_array().unwrap().iter().map(filter_of).collect();
        let name = format!("{} at {}", c["name"], c["rate"]);
        r.same(
            "GraphicEQ text",
            &name,
            c["text"].as_str().unwrap().to_owned(),
            graphic_eq_text(&filters, c["rate"].as_f64().unwrap()),
        );
    }

    for c in fx["to_fixed"].as_array().unwrap() {
        let (x, places) = (c["x"].as_f64().unwrap(), c["places"].as_u64().unwrap() as usize);
        r.same(
            "toFixed text",
            &format!("{x:?} to {places}"),
            c["text"].as_str().unwrap().to_owned(),
            curves::number::to_fixed(x, places),
        );
    }

    let mut checked: Vec<_> = r.checked.iter().collect();
    checked.sort();
    println!("checked: {checked:?}");
    let mut largest: Vec<_> = r.largest.iter().collect();
    largest.sort_by(|a, b| a.0.cmp(b.0));
    println!("largest differences: {largest:?}");
    for p in &r.problems {
        println!("DIFFERENT {p}");
    }
    assert!(r.problems.is_empty(), "{} differences (listed above)", r.problems.len());
}
