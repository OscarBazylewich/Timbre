//! What the checks of the measurement's band share: the recorded fixtures (fixtures\band\band.json and its committed
//! look-alikes; fixtures\local\band-local.json and the look-alikes kept on this PC only), made by
//! rust\tools\record_band_fixtures.py; a look-alike read again here, read by read, and how each step differs from
//! python-final's; and drawn pictures for the rules' checks.

#![allow(dead_code)]

use std::path::PathBuf;
use std::sync::Arc;

use base::pyjson::Value;
use tracer::Rgb;
use tracer::auto::band::{Band, Limits, Loose};
use tracer::auto::band_checks::{Step, curve_read, measured, px_db, single_check};
use tracer::auto::band_colour::Measurement;
use tracer::auto::{Want, axes};

use crate::auto_kit::{Truth, auto_dir, int, local_dir, near, rules};
use crate::common::{field, fixtures, list, number, text, word};

pub fn band_dir() -> PathBuf {
    fixtures().join("band")
}

pub fn fx() -> &'static Value {
    testkit::fixture(&band_dir().join("band.json"))
}

/// band-local.json, or None where the local folder isn't (as on GitHub).
pub fn local() -> Option<&'static Value> {
    let path = local_dir().join("band-local.json");
    path.is_file().then(|| testkit::fixture(&path))
}

/// Why the local look-alikes' checks skip here.
pub const NO_LOCAL: &str = "the look-alikes kept on this PC only (tests\\fixtures\\local, git-ignored: the owner's \
                            decision O2) aren't here; record_band_fixtures.py (the git tag python-tools) records them";

/// A recorded array of numbers: one text, the numbers parted by commas, an empty place for NaN.
pub fn floats(v: &Value) -> Vec<f64> {
    let s = text(v);
    if s.is_empty() {
        return Vec::new();
    }
    s.split(',').map(|p| if p.is_empty() { f64::NAN } else { p.parse().expect("a number") }).collect()
}

/// A recorded array of whole numbers: runs "value*count" parted by commas.
pub fn counts(v: &Value) -> Vec<i64> {
    let s = text(v);
    let mut out = Vec::new();
    for run in s.split(',').filter(|p| !p.is_empty()) {
        let (value, n) = run.split_once('*').expect("value*count");
        let (value, n): (i64, usize) = (value.parse().expect("a value"), n.parse().expect("a count"));
        out.extend(std::iter::repeat_n(value, n));
    }
    out
}

/// The runs of places with a number, as the recorder writes them ("a-b", b not included, parted by commas).
pub fn runs_text(a: &[f64]) -> String {
    let mut out = Vec::new();
    let mut start = None;
    for (i, v) in a.iter().chain([f64::NAN].iter()).enumerate() {
        match (v.is_finite(), start) {
            (true, None) => start = Some(i),
            (false, Some(s)) => {
                out.push(format!("{s}-{i}"));
                start = None;
            }
            _ => {}
        }
    }
    out.join(",")
}

/// How an array here differs from the recorded one, whole (each number within 1e-6, NaN at the same places) or in
/// short (its count, its runs, and its sum in order within 1e-6).
fn floats_diff(name: &str, got: &[f64], want: &Value, d: &mut Vec<String>) {
    if want.as_str().is_some() {
        let want = floats(want);
        let bad: Vec<usize> = (0..got.len().max(want.len()))
            .filter(|&i| !matches!((got.get(i), want.get(i)), (Some(a), Some(b)) if near(*a, *b)))
            .collect();
        if let Some(&first) = bad.first() {
            d.push(format!(
                "{name}: {} columns differ, the first {first} ({:?} against {:?})",
                bad.len(),
                got.get(first),
                want.get(first)
            ));
        }
        return;
    }
    let finite: Vec<f64> = got.iter().copied().filter(|v| v.is_finite()).collect();
    let mut sum = 0.0;
    for v in &finite {
        sum += v;
    }
    let (n, s, r) = (int(field(want, "n")), number(field(want, "sum")), text(field(want, "runs")));
    if finite.len() as i64 != n || runs_text(got) != r || (sum - s).abs() > 1e-6 {
        d.push(format!(
            "{name}: {} numbers summing to {sum} in {}, against {n}, {s} in {r}",
            finite.len(),
            runs_text(got)
        ));
    }
}

/// How a band here differs from the recorded one (empty: none).
pub fn band_diff(b: &Band, want: &Value) -> Vec<String> {
    let mut d = Vec::new();
    if b.x0 as i64 != int(field(want, "x0")) || !near(b.lw, number(field(want, "lw"))) {
        d.push(format!("x0, lw {} {}", b.x0, b.lw));
    }
    let c = field(want, "cut");
    let cut = [b.cut.edge, b.cut.exit, b.cut.ends, b.cut.lost, b.cut.text, b.cut.alone, b.cut.clipped];
    let names = ["edge", "exit", "ends", "lost", "text", "alone", "clipped"];
    let wanted: Vec<i64> = names.iter().map(|k| int(field(c, k))).collect();
    if cut.iter().map(|&v| v as i64).collect::<Vec<_>>() != wanted {
        d.push(format!("cut {cut:?} against {wanted:?} (edge, exit, ends, lost, text, alone, clipped)"));
    }
    let clip: Vec<i64> = list(field(want, "clip")).iter().map(int).collect();
    if b.clip.iter().map(|&v| i64::from(v)).collect::<Vec<_>>() != clip {
        d.push(format!("clip {:?}", b.clip));
    }
    if b.pieces as i64 != int(field(want, "pieces")) || !near(b.apart, number(field(want, "apart"))) {
        d.push(format!("pieces {}, apart {}", b.pieces, b.apart));
    }
    for (name, got) in [
        ("top", &b.top),
        ("bot", &b.bot),
        ("mid", &b.mid),
        ("first", &b.first),
        ("c1", &b.c1),
        ("c2", &b.c2),
        ("m1", &b.m1),
        ("m2", &b.m2),
        ("full_top", &b.full_top),
        ("full_bot", &b.full_bot),
    ] {
        floats_diff(name, got, field(want, name), &mut d);
    }
    for (name, got) in [
        ("runs", b.runs.iter().map(|&v| v as i64).collect::<Vec<_>>()),
        ("mruns", b.mruns.iter().map(|&v| v as i64).collect()),
        ("touch", b.touch.iter().map(|&v| i64::from(v)).collect()),
    ] {
        if got != counts(field(want, name)) {
            d.push(name.to_owned());
        }
    }
    d
}

fn measurement_diff(mc: &Option<Measurement>, want: &Value) -> Vec<String> {
    match (mc, want.is_null()) {
        (None, true) => Vec::new(),
        (Some(m), false) => {
            let colour: Vec<f64> = list(field(want, "colour")).iter().map(number).collect();
            let ok = colour == m.colour
                && near(m.share, number(field(want, "share")))
                && m.hue as i64 == int(field(want, "hue"))
                && near(m.second, number(field(want, "second")));
            if ok { Vec::new() } else { vec![format!("measurement colour {m:?}")] }
        }
        _ => vec![format!("measurement colour {mc:?} against {want:?}")],
    }
}

/// The limits and the paler limit of a recorded read's way (auto_read's later reads).
pub fn way_of(way: &Value) -> (Limits, Option<(i64, f64)>) {
    let mut limits = Limits::default();
    if way.is_null() {
        return (limits, None);
    }
    if let Some(v) = field(way, "beside").as_f64() {
        limits.cover_off = v;
    }
    let loose = field(way, "loose");
    if !loose.is_null() {
        let l = list(loose);
        limits = limits.loosened(match text(&l[0]) {
            "STEP_LINE" => Loose::StepLine(number(&l[1])),
            "ENDS_ZONE" => Loose::EndsZone(number(&l[1])),
            "TEXT_RUNS" => Loose::TextRuns(int(&l[1]) as usize),
            other => panic!("no looser limit {other}"),
        });
    }
    let pale = field(way, "pale");
    let pale = (!pale.is_null()).then(|| {
        let p = list(pale);
        (int(&p[0]), number(&p[1]))
    });
    (limits, pale)
}

/// The picture of a recorded look-alike (None: a look-alike kept on this PC only, not here), with the columns the
/// case erased (the curve's pixels made the background's colour), checked by its mark.
pub fn case_picture(c: &Value) -> Option<Arc<Rgb>> {
    let dir = match text(field(c, "dir")) {
        "auto" => auto_dir(),
        "band" => band_dir(),
        _ => local_dir(),
    };
    let path = dir.join(text(field(c, "file")));
    if !path.is_file() {
        return None;
    }
    let img = image::open(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display())).to_rgb8();
    let mut rgb = Rgb::new(img.width() as usize, img.height() as usize, img.into_raw());
    let erase = field(c, "erase");
    if !erase.is_null() {
        let colour: Vec<u8> = list(field(erase, "colour")).iter().map(|v| int(v) as u8).collect();
        for x in list(field(erase, "cols")).iter().map(|v| int(v) as usize) {
            for y in 0..rgb.height {
                let i = (y * rgb.width + x) * 3;
                // (as test_trace_website.py's _erase_curve: the pixels blue over red by 40 or more)
                if i32::from(rgb.data[i + 2]) - i32::from(rgb.data[i]) >= 40 {
                    rgb.data[i..i + 3].copy_from_slice(&colour);
                }
            }
        }
    }
    let m = rgb.mark();
    let want = field(c, "mark");
    let marks = [m.width as i64, m.height as i64, i64::from(m.crc32), i64::from(m.adler32)];
    let wanted = ["width", "height", "crc32", "adler32"].map(|k| int(field(want, k)));
    assert_eq!(marks, wanted, "{} is not the picture its fixture recorded", path.display());
    Some(Arc::new(rgb))
}

/// How each recorded read of a look-alike, read again here step by step, differs from python-final's: the
/// measurement's colour, band's px_db and result, and for a read with a curve, the parts out of the grid, the steps of
/// the band's height, the straight-line tests, the checks trace_curve, trace_gaps, trace_band, trace_steps and
/// trace_single (with find_target's answer as recorded: that search is part 3's) and the words of the ends.
pub fn case_diff(c: &Value, rgb: &Rgb) -> Vec<String> {
    let truth = Truth::new(list(field(c, "words")).iter().map(word).collect());
    let ax = axes(rgb, Some(&truth), Want::Any, &rules(), None);
    let mut d = Vec::new();
    for (k, read) in list(field(c, "reads")).iter().enumerate() {
        let mut say = |what: String| d.push(format!("read {k}: {what}"));
        let (limits, pale) = way_of(field(read, "way"));
        let (mc, b) = measured(rgb, &ax, &limits, pale);
        measurement_diff(&mc, field(read, "mc")).into_iter().for_each(&mut say);
        let want_band = field(read, "band");
        match (&b, want_band.is_null()) {
            (None, true) => continue,
            (Some(b), false) => {
                let want_px = field(read, "px_db");
                if !(want_px.is_null() && px_db(&ax).is_none()
                    || px_db(&ax).is_some_and(|p| !want_px.is_null() && near(p, number(want_px))))
                {
                    say(format!("px_db {:?}", px_db(&ax)));
                }
                band_diff(b, want_band).into_iter().for_each(&mut say);
            }
            _ => {
                say(format!("a band {} here", b.is_some()));
                continue;
            }
        }
        let (Some(mc), Some(b)) = (mc, b) else { continue };
        if field(read, "out_parts").is_null() {
            continue; // (no curve in the band: the target line alone, part 3's)
        }
        let Some(cr) = curve_read(&ax, &mc, &b, &limits) else {
            say("no curve read".into());
            continue;
        };
        let parts = list(field(read, "out_parts"));
        let part = |v: &Value| -> Vec<Vec<i64>> { list(v).iter().map(|q| list(q).iter().map(int).collect()).collect() };
        let mine = |ps: &[(usize, usize, i8, usize, usize)]| -> Vec<Vec<i64>> {
            ps.iter().map(|&(a, e, s, f, l)| vec![a as i64, e as i64, i64::from(s), f as i64, l as i64]).collect()
        };
        if mine(&cr.ends) != part(&parts[0]) || mine(&cr.middle) != part(&parts[1]) {
            say(format!("out_parts {:?} {:?}", cr.ends, cr.middle));
        }
        let steps: Vec<(i64, String)> =
            list(field(read, "steps")).iter().map(|s| (int(&list(s)[0]), text(&list(s)[1]).to_owned())).collect();
        let my_steps: Vec<(i64, String)> = cr
            .steps
            .iter()
            .map(|&(x, k)| (x as i64, if k == Step::Text { "text" } else { "line" }.to_owned()))
            .collect();
        if my_steps != steps {
            say(format!("height_steps {my_steps:?} against {steps:?}"));
        }
        let gaps: Vec<(i64, i64, bool)> = list(field(read, "gaps"))
            .iter()
            .map(|g| {
                let g = list(g);
                (int(&g[0]), int(&g[1]), g[2].as_bool() == Some(true))
            })
            .collect();
        let my_gaps: Vec<(i64, i64, bool)> = cr.straight.iter().map(|&(a, e, ok)| (a as i64, e as i64, ok)).collect();
        if my_gaps != gaps {
            say(format!("straight_gap {my_gaps:?} against {gaps:?}"));
        }
        // trace_single with find_target's first answer beside the curve, as recorded
        let strong = list(field(read, "targets"))
            .iter()
            .map(list)
            .find(|t| t[0].as_bool() == Some(false))
            .is_some_and(|t| t[1].as_bool() == Some(true));
        let mut checks = cr.checks.clone();
        checks.push(single_check(mc.second, strong, b.apart));
        for want in list(field(read, "checks")) {
            let w = list(want);
            let Some(got) = checks.iter().find(|k| k.name == text(&w[0])) else { continue };
            if got.ok != (w[1].as_bool() == Some(true)) || got.reason != text(&w[2]) {
                say(format!("{} {} {:?} against {:?}", got.name, got.ok, got.reason, text(&w[2])));
            }
        }
        let wanted = list(field(read, "checks")).iter().filter(|w| text(&list(w)[0]).starts_with("trace_")).count();
        if wanted < 5 && !field(read, "target_only").as_bool().unwrap_or(false) {
            say(format!("only {wanted} checks of the curve recorded"));
        }
        if !field(read, "target_only").as_bool().unwrap_or(false) && cr.out_words != text(field(read, "out_words")) {
            say(format!("out_words {:?}", cr.out_words));
        }
    }
    d
}

/// The differences of each case of a fixture, read in parallel (each case on its own thread, a few at once): [(case,
/// its differences)] for the cases that differ, and the count of cases read (a case whose picture isn't here is not
/// read).
pub fn cases_diff(cases: &[Value]) -> (Vec<(String, Vec<String>)>, usize) {
    let threads = std::env::var("RUST_TEST_THREADS").ok().and_then(|v| v.parse().ok()).unwrap_or(4usize).clamp(1, 8);
    let next = std::sync::atomic::AtomicUsize::new(0);
    let found = std::sync::Mutex::new((Vec::new(), 0usize));
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| {
                loop {
                    let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    let Some(c) = cases.get(i) else { break };
                    let Some(rgb) = case_picture(c) else { continue };
                    let d = case_diff(c, &rgb);
                    let mut f = found.lock().unwrap_or_else(|e| e.into_inner());
                    f.1 += 1;
                    if !d.is_empty() {
                        f.0.push((text(field(c, "name")).to_owned(), d));
                    }
                }
            });
        }
    });
    let (mut wrong, n) = found.into_inner().unwrap_or_else(|e| e.into_inner());
    wrong.sort();
    (wrong, n)
}

// ---------------------------------------------------------------- drawn pictures

/// A colour of the Python tests as RGB.
pub type Colour = [u8; 3];

pub const CREAM: Colour = [255, 247, 234];

/// A drawn picture: `w` by `h` in `paper`, then each block (rows a..b, columns c..d) in its colour.
pub fn drawn(w: usize, h: usize, paper: Colour, blocks: &[(usize, usize, usize, usize, Colour)]) -> Rgb {
    let mut rgb = Rgb::filled(w, h, paper);
    for &(r0, r1, c0, c1, col) in blocks {
        for y in r0..r1.min(h) {
            for x in c0..c1.min(w) {
                let i = (y * w + x) * 3;
                rgb.data[i..i + 3].copy_from_slice(&col);
            }
        }
    }
    rgb
}
