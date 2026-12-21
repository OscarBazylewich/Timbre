//! What the tracer's checks against python-final share: the recorded fixture (fixtures\core.json, made by
//! rust\tools\record_tracer_fixtures.py), the recorded pictures, and a Tracer's state compared with a recorded one.

#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::sync::Arc;

use base::pyjson::Value;
use base::text_reader::{ReadError, Word};
use tracer::labels::{Part, Reader};
use tracer::{Curve, Rgb, Setting, Snapshot, Tracer};

pub fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures")
}

pub fn fx() -> &'static Value {
    testkit::fixture(&fixtures().join("core.json"))
}

pub fn part(name: &str) -> &'static Value {
    fx().get(name).unwrap_or_else(|| panic!("the fixture has no {name}"))
}

pub fn list(v: &Value) -> &Vec<Value> {
    v.as_list().expect("a list in the fixture")
}

pub fn text(v: &Value) -> &str {
    v.as_str().expect("a text in the fixture")
}

pub fn field<'a>(v: &'a Value, key: &str) -> &'a Value {
    v.get(key).unwrap_or_else(|| panic!("the fixture has no {key} here"))
}

/// A recorded number (NaN and the infinities recorded as their words).
pub fn number(v: &Value) -> f64 {
    match v.as_str() {
        Some("NaN") => f64::NAN,
        Some("Infinity") => f64::INFINITY,
        Some("-Infinity") => f64::NEG_INFINITY,
        _ => v.as_f64().expect("a number in the fixture"),
    }
}

pub fn numbers(v: &Value) -> Vec<f64> {
    list(v).iter().map(number).collect()
}

/// A recorded number or None (null).
pub fn maybe(v: &Value) -> Option<f64> {
    (!v.is_null()).then(|| number(v))
}

/// The same number to the last bit (NaN as NaN, -0 as -0).
pub fn same(a: f64, b: f64) -> bool {
    a.to_bits() == b.to_bits() || (a.is_nan() && b.is_nan())
}

pub fn same_maybe(a: Option<f64>, b: Option<f64>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => same(a, b),
        (None, None) => true,
        _ => false,
    }
}

/// A recorded word (the text reader's: its text and box).
pub fn word(v: &Value) -> Word {
    Word {
        text: text(field(v, "text")).to_owned(),
        x0: number(field(v, "x0")),
        y0: number(field(v, "y0")),
        x1: number(field(v, "x1")),
        y1: number(field(v, "y1")),
    }
}

pub fn same_word(a: &Word, b: &Word) -> bool {
    a.text == b.text && same(a.x0, b.x0) && same(a.y0, b.y0) && same(a.x1, b.x1) && same(a.y1, b.y1)
}

/// A recorded picture (PNG, lossless) as the tracer's RGB picture.
pub fn png(file: &str) -> Arc<Rgb> {
    let img = image::open(fixtures().join(file)).unwrap_or_else(|e| panic!("{file}: {e}")).to_rgb8();
    Arc::new(Rgb::new(img.width() as usize, img.height() as usize, img.into_raw()))
}

/// A picture of one colour.
pub fn filled(w: usize, h: usize, c: u8) -> Arc<Rgb> {
    Arc::new(Rgb::filled(w, h, [c, c, c]))
}

fn setting(name: &str) -> Setting {
    match name {
        "tol" => Setting::Tol,
        "ppo" => Setting::Ppo,
        "fmin" => Setting::Fmin,
        "fmax" => Setting::Fmax,
        "dashed" => Setting::Dashed,
        other => panic!("no setting {other}"),
    }
}

/// How a Tracer's state differs from the recorded one, part by part (empty: none). Numbers to the last bit.
pub fn state_diff(t: &Tracer, want: &Value) -> Vec<String> {
    let mut d = Vec::new();
    let mut part = |name: &str, ok: bool, got: String| {
        if !ok {
            d.push(format!("{name}: {got}"));
        }
    };
    part(
        "size",
        (t.width as i64, t.height as i64)
            == (field(want, "W").as_i64().unwrap_or(-1), field(want, "H").as_i64().unwrap_or(-1)),
        format!("{}x{}", t.width, t.height),
    );
    let bg: Vec<i64> = list(field(want, "bg")).iter().map(|v| v.as_i64().unwrap_or(-1)).collect();
    part("bg", t.bg.iter().map(|&c| i64::from(c)).collect::<Vec<_>>() == bg, format!("{:?}", t.bg));
    for (name, lines) in [("h_lines", &t.h_lines), ("v_lines", &t.v_lines)] {
        let rec = list(field(want, name));
        let ok = rec.len() == lines.len()
            && rec.iter().zip(lines.iter()).all(|(r, l)| {
                let r = list(r);
                same(number(&r[0]), l.pos) && r[1].as_i64() == Some(l.a) && r[2].as_i64() == Some(l.b)
            });
        part(name, ok, format!("{} lines {:?}", lines.len(), lines.iter().take(4).collect::<Vec<_>>()));
    }
    let gx = list(field(want, "grid_x"));
    let ok = gx.len() == t.grid_x.len()
        && gx.iter().zip(&t.grid_x).all(|(r, g)| same(number(&list(r)[0]), g.p) && same(number(&list(r)[1]), g.v));
    part("grid_x", ok, format!("{:?}", t.grid_x));
    let frame = field(want, "box");
    let ok = match (t.frame, frame.as_list()) {
        (None, None) => true,
        (Some(f), Some(b)) => b.iter().map(|v| v.as_i64()).collect::<Vec<_>>() == [f.x0, f.x1, f.y0, f.y1].map(Some),
        _ => false,
    };
    part("box", ok, format!("{:?}", t.frame));
    let cal = numbers(field(want, "cal"));
    part(
        "cal",
        [t.cal.y1, t.cal.y2, t.cal.x1, t.cal.x2].iter().zip(&cal).all(|(a, b)| same(*a, *b)),
        format!("{:?}", t.cal),
    );
    let v = field(want, "v");
    let texts = [("d1", &t.v.d1), ("d2", &t.v.d2), ("f1", &t.v.f1), ("f2", &t.v.f2), ("fmin", &t.v.fmin)];
    for (k, got) in texts.into_iter().chain([("fmax", &t.v.fmax), ("name", &t.v.name)]) {
        part(&format!("v.{k}"), text(field(v, k)) == got.as_str(), format!("{got:?}"));
    }
    part("v.tol", field(v, "tol").as_i64() == Some(t.v.tol), t.v.tol.to_string());
    part("v.ppo", field(v, "ppo").as_i64() == Some(t.v.ppo), t.v.ppo.to_string());
    for (k, got) in [("dashed", t.v.dashed), ("snap", t.v.snap), ("every", t.v.every)] {
        part(&format!("v.{k}"), field(v, k).as_bool() == Some(got), got.to_string());
    }
    let ta = field(want, "ta");
    part("ta.enabled", field(ta, "enabled").as_bool() == Some(t.ta.enabled), t.ta.enabled.to_string());
    // (as sets: Python's names sorted, here the settings')
    let mut manual: Vec<Setting> = list(field(ta, "manual")).iter().map(|m| setting(text(m))).collect();
    manual.sort();
    part("ta.manual", t.ta.manual.iter().copied().collect::<Vec<_>>() == manual, format!("{:?}", t.ta.manual));
    part("ta.noise", same(number(field(ta, "noise")), t.ta.noise), format!("{:?}", t.ta.noise));
    part("ta.jpeg", field(ta, "jpeg").as_bool() == Some(t.ta.jpeg), t.ta.jpeg.to_string());
    part("ta.px_oct", same(number(field(ta, "px_oct")), t.ta.px_oct), format!("{:?}", t.ta.px_oct));
    part("ta.dashed_found", field(ta, "dashed_found").as_bool() == Some(t.ta.dashed_found), String::new());
    let notes = field(ta, "notes").as_dict().expect("notes");
    let n = &t.ta.notes;
    let ours = [("dashed", &n.dashed), ("fmax", &n.fmax), ("fmin", &n.fmin), ("ppo", &n.ppo), ("tol", &n.tol)];
    for (k, got) in ours {
        let want = notes.get(k).map(|v| v.as_str().map(str::to_owned));
        // (a note Python never set and one set to None are both no note)
        let ok = match (&want, got) {
            (Some(Some(w)), Some(g)) => w == g,
            (None | Some(None), None) => true,
            _ => false,
        };
        part(&format!("ta.notes.{k}"), ok, format!("{got:?}"));
    }
    let auto = field(ta, "auto").as_dict().expect("auto");
    let a = &t.ta.auto;
    for (k, got) in [("fmax", a.fmax), ("fmin", a.fmin), ("ppo", a.ppo), ("tol", a.tol)] {
        part(&format!("ta.auto.{k}"), auto.get(k).and_then(Value::as_i64) == got, format!("{got:?}"));
    }
    for (k, got) in [("axis_note", &t.axis_note), ("detect_note", &t.detect_note), ("src_name", &t.src_name)] {
        part(k, text(field(want, k)) == got.as_str(), format!("{got:?}"));
    }
    let lw = list(field(want, "label_words"));
    let ok = lw.len() == t.label_words.len() && lw.iter().zip(&t.label_words).all(|(r, w)| same_word(&word(r), w));
    part("label_words", ok, format!("{:?}", t.label_words));
    let curves = list(field(want, "curves"));
    let ok = curves.len() == t.curves.len()
        && curves.iter().zip(&t.curves).all(|(r, c)| {
            let r = list(r);
            text(&r[0]) == c.label && r[1].as_i64() == Some(c.ys.len() as i64)
        });
    part("curves", ok, format!("{:?}", t.curves.iter().map(|c| (&c.label, c.ys.len())).collect::<Vec<_>>()));
    part("cur", field(want, "cur").as_i64() == Some(t.cur as i64), t.cur.to_string());
    let typed = list(field(want, "typed"));
    part(
        "typed",
        typed[0].as_bool() == Some(t.typed.d) && typed[1].as_bool() == Some(t.typed.f),
        format!("{:?}", t.typed),
    );
    let moved = list(field(want, "moved"));
    part(
        "moved",
        moved[0].as_bool() == Some(t.moved.d) && moved[1].as_bool() == Some(t.moved.f),
        format!("{:?}", t.moved),
    );
    let dbg_sum = t.dbg.as_ref().map(|d| d.iter().map(|&x| u64::from(x)).sum::<u64>() as i64);
    part("dbg_sum", field(want, "dbg_sum").as_i64() == dbg_sum, format!("{dbg_sum:?}"));
    d
}

/// The parts in which two tracers differ (empty: none). Every part of the state is named, so a part added to the
/// Tracer stops this from building until it is compared here; numbers to the last bit.
pub fn tracer_diff(a: &Tracer, b: &Tracer) -> Vec<&'static str> {
    let Tracer {
        ta,
        v,
        px,
        width,
        height,
        h_lines,
        v_lines,
        grid_x,
        frame,
        label_words,
        src_name,
        curves,
        cur,
        undo_stack,
        redo_stack,
        cal,
        bg,
        dbg,
        axis_note,
        detect_note,
        cache,
        typed,
        moved,
        label_token,
    } = a;
    let same_curves = |x: &[Curve], y: &[Curve]| {
        x.len() == y.len()
            && x.iter().zip(y).all(|(p, q)| {
                (&p.label, p.colour, p.target, p.website_line) == (&q.label, q.colour, q.target, q.website_line)
                    && p.ys.len() == q.ys.len()
                    && p.ys.iter().zip(&q.ys).all(|(m, n)| same(*m, *n))
            })
    };
    let same_snapshots = |x: &[Snapshot], y: &[Snapshot]| {
        x.len() == y.len() && x.iter().zip(y).all(|(p, q)| p.cur == q.cur && same_curves(&p.curves, &q.curves))
    };
    let same_ta = *ta == b.ta && same(ta.noise, b.ta.noise) && same(ta.px_oct, b.ta.px_oct);
    let same_cal =
        [cal.y1, cal.y2, cal.x1, cal.x2].iter().zip([b.cal.y1, b.cal.y2, b.cal.x1, b.cal.x2]).all(|(m, n)| same(*m, n));
    [
        ("ta", same_ta),
        ("v", *v == b.v),
        ("px", *px == b.px),
        ("size", (*width, *height) == (b.width, b.height)),
        ("h_lines", *h_lines == b.h_lines),
        ("v_lines", *v_lines == b.v_lines),
        ("grid_x", *grid_x == b.grid_x),
        ("frame", *frame == b.frame),
        ("label_words", *label_words == b.label_words),
        ("src_name", *src_name == b.src_name),
        ("curves", same_curves(curves, &b.curves)),
        ("cur", *cur == b.cur),
        ("undo_stack", same_snapshots(undo_stack, &b.undo_stack)),
        ("redo_stack", same_snapshots(redo_stack, &b.redo_stack)),
        ("cal", same_cal),
        ("bg", *bg == b.bg),
        ("dbg", *dbg == b.dbg),
        ("axis_note", *axis_note == b.axis_note),
        ("detect_note", *detect_note == b.detect_note),
        ("cache", format!("{cache:?}") == format!("{:?}", b.cache)),
        ("typed", *typed == b.typed),
        ("moved", *moved == b.moved),
        ("label_token", *label_token == b.label_token),
    ]
    .into_iter()
    .filter(|(_, alike)| !alike)
    .map(|(name, _)| name)
    .collect()
}

/// How the calibration at the recorded places differs (empty: none).
pub fn calib_diff(t: &Tracer, want: &Value) -> Vec<String> {
    let k = t.calib();
    match (k, want.is_null()) {
        (None, true) => Vec::new(),
        (None, false) => vec!["no calibration here".into()],
        (Some(_), true) => vec!["a calibration here, none in 1.7.17".into()],
        (Some(k), false) => {
            let mut d = Vec::new();
            let xs: Vec<f64> = (0..9).map(|i| t.width as f64 * i as f64 / 8.0).collect();
            let ys: Vec<f64> = (0..9).map(|i| t.height as f64 * i as f64 / 8.0).collect();
            let fs = [20.0, 50.0, 100.0, 1000.0, 2000.0, 9876.0, 20000.0];
            let got_hz: Vec<f64> = xs.iter().map(|&x| k.hz_at(x)).collect();
            let got_x: Vec<f64> = fs.iter().map(|&f| k.x_at(f)).collect();
            let got_db: Vec<f64> = ys.iter().map(|&y| k.db_at(y)).collect();
            for (name, got) in [("hz_at", got_hz), ("x_at", got_x), ("db_at", got_db)] {
                let rec = numbers(field(want, name));
                if rec.len() != got.len() || !rec.iter().zip(&got).all(|(a, b)| same(*a, *b)) {
                    d.push(format!("{name}: {got:?} (1.7.17 {rec:?})"));
                }
            }
            d
        }
    }
}

/// A stand-in for the text reader that gives the words Windows' reader gave python-final for each part, found by
/// the part's place and enlargement (not by its pixels), and checks that the enlarged part has 1.7.17's size.
pub struct Recorded {
    pub reads: &'static Vec<Value>,
    /// The parts asked for, in order ("[x0, y0, x1, y1] at 4").
    pub asked: std::sync::Mutex<Vec<String>>,
    /// Parts asked for that 1.7.17 never gave the reader, or enlarged to another size than 1.7.17's.
    pub wrong: std::sync::Mutex<Vec<String>>,
}

impl Recorded {
    pub fn new(reads: &'static Value) -> Recorded {
        Recorded { reads: list(reads), asked: Default::default(), wrong: Default::default() }
    }

    /// The parts 1.7.17 gave the reader, in order.
    pub fn recorded(&self) -> Vec<String> {
        self.reads
            .iter()
            .map(|r| {
                let region: Vec<i64> = list(field(r, "region")).iter().map(|v| v.as_i64().unwrap_or(-1)).collect();
                format!("{region:?} at {}", number(field(r, "scale")))
            })
            .collect()
    }
}

impl Reader for Recorded {
    fn words(&self, part: &Part, rgb: &[u8], width: usize, height: usize) -> Result<Vec<Word>, ReadError> {
        let region = [part.x0, part.y0, part.x1, part.y1].map(|v| v as i64);
        let key = format!("{region:?} at {}", part.scale);
        self.asked.lock().unwrap_or_else(|e| e.into_inner()).push(key.clone());
        let found = self.reads.iter().find(|r| {
            list(field(r, "region")).iter().map(|v| v.as_i64().unwrap_or(-1)).collect::<Vec<_>>() == region
                && same(number(field(r, "scale")), part.scale)
        });
        let mut wrong = self.wrong.lock().unwrap_or_else(|e| e.into_inner());
        let Some(r) = found else {
            wrong.push(format!("{key} was never read by 1.7.17"));
            return Ok(Vec::new());
        };
        let shape: Vec<i64> = list(field(r, "shape")).iter().map(|v| v.as_i64().unwrap_or(-1)).collect();
        if shape != [height as i64, width as i64] || !same(number(field(r, "k")), part.k) {
            wrong.push(format!("{key}: {height}x{width} at {}, 1.7.17 {shape:?}", part.k));
        }
        if field(r, "crc").as_i64() != Some(i64::from(crc32fast::hash(rgb))) {
            wrong.push(format!("{key}: the enlarged pixels differ from 1.7.17's (CRC-32)"));
        }
        Ok(list(field(r, "words")).iter().map(word).collect())
    }
}
