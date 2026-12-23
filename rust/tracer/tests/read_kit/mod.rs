//! What the checks of the whole automatic read share: the recorded fixtures (fixtures\read\read.json, its committed
//! look-alikes and those of fixtures\auto and fixtures\band; fixtures\local\read-local.json and the look-alikes kept on
//! this PC only), made by rust\tools\record_read_fixtures.py; each look-alike read here once for its test program (in
//! parallel); how each read differs from python-final's, step by step; and the true curves, for the checks of a read's
//! points against the truth.

#![allow(dead_code)]

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};

use base::pyjson::Value;
use base::text_reader::{ReadError, Word};
use tracer::Rgb;
use tracer::auto::read::{Prepared, Read, Way, auto_reads, prepare, read_once};
use tracer::auto::{Strip, StripWord, Strips, Want};

use crate::auto_kit::{Truth, auto_dir, int, local_dir, near, rules};
use crate::band_kit::{band_dir, floats, runs_text, way_of};
use crate::common::{field, fixtures, list, number, text, word};

pub fn read_dir() -> PathBuf {
    fixtures().join("read")
}

pub fn fx() -> &'static Value {
    testkit::fixture(&read_dir().join("read.json"))
}

/// read-local.json, or None where the local folder isn't (as on GitHub).
pub fn local() -> Option<&'static Value> {
    let path = local_dir().join("read-local.json");
    path.is_file().then(|| testkit::fixture(&path))
}

/// Why the local look-alikes' checks skip here.
pub const NO_LOCAL: &str = "the look-alikes kept on this PC only (tests\\fixtures\\local, git-ignored: the owner's \
                            decision O2) aren't here; record_read_fixtures.py (the git tag python-tools) records them";

/// The first place of the true curves: the points' frequencies are 1000 × 2^(n / 48) Hz from n = N0.
pub const N0: i64 = -270;

/// A recorded case by name, committed or local (None: a local one, not here).
pub fn case(name: &str) -> Option<&'static Value> {
    static BY_NAME: OnceLock<HashMap<String, &'static Value>> = OnceLock::new();
    let by = BY_NAME.get_or_init(|| {
        let mut m = HashMap::new();
        for c in list(field(fx(), "cases"))
            .iter()
            .chain(local().map(|l| list(field(l, "cases")).iter()).into_iter().flatten())
        {
            m.insert(text(field(c, "name")).to_owned(), c);
        }
        m
    });
    by.get(name).copied()
}

/// Whether a case is a committed one.
pub fn committed(name: &str) -> bool {
    list(field(fx(), "cases")).iter().any(|c| text(field(c, "name")) == name)
}

/// A case's picture (None: a look-alike kept on this PC only, not here), checked by its mark.
pub fn picture(c: &Value) -> Option<Arc<Rgb>> {
    let dir = match text(field(c, "dir")) {
        "auto" => auto_dir(),
        "band" => band_dir(),
        "read" => read_dir(),
        _ => local_dir(),
    };
    let path = dir.join(text(field(c, "file")));
    if !path.is_file() {
        return None;
    }
    let img = image::open(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display())).to_rgb8();
    let rgb = Rgb::new(img.width() as usize, img.height() as usize, img.into_raw());
    let m = rgb.mark();
    let want = field(c, "mark");
    let marks = [m.width as i64, m.height as i64, i64::from(m.crc32), i64::from(m.adler32)];
    let wanted = ["width", "height", "crc32", "adler32"].map(|k| int(field(want, k)));
    assert_eq!(marks, wanted, "{} is not the picture its fixture recorded", path.display());
    Some(Arc::new(rgb))
}

/// A text reader that isn't there (test_no_text_reader's stand-in).
pub struct Unavailable;

impl Strips for Unavailable {
    fn read(&self, _rgb: &Rgb, _s: Strip) -> Result<Vec<StripWord>, ReadError> {
        Err(ReadError::Unavailable("no text reader for this language (a stand-in for the test)".to_owned()))
    }
}

/// test_db_labels_written_on_their_grid_lines' reader: the true words, but a dB label only in a part under 1.2 grid
/// rows high that has the word's middle in its middle third (a text reader that needs each small label by itself).
pub struct OnLines {
    pub truth: Truth,
    pub gap: f64,
}

impl Strips for OnLines {
    fn read(&self, rgb: &Rgb, s: Strip) -> Result<Vec<StripWord>, ReadError> {
        let ws = self.truth.read(rgb, s)?;
        if s.x1 - s.x0 > 0.2 * rgb.width as f64 {
            return Ok(ws);
        }
        if s.y1 - s.y0 > 1.2 * self.gap {
            return Ok(Vec::new());
        }
        let mid = (s.y0 + s.y1) / 2.0;
        Ok(ws.into_iter().filter(|w| ((w.word.y0 + w.word.y1) / 2.0 - mid).abs() <= (s.y1 - s.y0) / 6.0).collect())
    }
}

/// A case's true words.
pub fn words(c: &Value) -> Vec<Word> {
    list(field(c, "words")).iter().map(word).collect()
}

/// The reader a case is read with (None: no reader).
pub fn strips(c: &Value) -> Option<Box<dyn Strips>> {
    let truth = Truth::new(words(c));
    match text(field(c, "strips")) {
        "none" => None,
        "unavailable" => Some(Box::new(Unavailable)),
        "on-lines" => {
            let rows: Vec<f64> = list(field(field(c, "truth"), "db_rows")).iter().map(number).collect();
            Some(Box::new(OnLines { truth, gap: (rows[1] - rows[0]).abs() }))
        }
        _ => Some(Box::new(truth)),
    }
}

/// The entry's kind a case is read for.
pub fn want(c: &Value) -> Want {
    Want::of_kind(field(c, "want").as_str())
}

/// A case read here: its picture, every read auto_read made and which is the result.
pub struct CaseRead {
    pub rgb: Arc<Rgb>,
    pub reads: Vec<Read>,
    pub result: usize,
}

impl CaseRead {
    pub fn r(&self) -> &tracer::auto::AutoRead {
        &self.reads[self.result].result
    }
}

/// The picture prepared for its reads (the axes and the Tracer on the crop), with the case's reader.
pub fn prepared<'a>(c: &Value, rgb: &'a Rgb) -> Prepared<'a> {
    let s = strips(c);
    let jpeg = !field(c, "jpeg").is_null();
    prepare(rgb, s.as_deref(), jpeg, text(field(c, "label")), want(c), &rules(), None)
}

/// A case read as auto_read reads it (once for the test program; None: its picture isn't here).
pub fn read(name: &str) -> Option<Arc<CaseRead>> {
    type Kept = Mutex<HashMap<String, Arc<OnceLock<Option<Arc<CaseRead>>>>>>;
    static KEPT: OnceLock<Kept> = OnceLock::new();
    let slot = KEPT
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .entry(name.to_owned())
        .or_default()
        .clone();
    slot.get_or_init(|| {
        let c = case(name)?;
        let rgb = picture(c)?;
        let p = prepared(c, &rgb);
        let (reads, result) = auto_reads(&p);
        Some(Arc::new(CaseRead { rgb: rgb.clone(), reads, result }))
    })
    .clone()
}

/// Several cases read at once, a few at a time (each on its own thread), in their order.
pub fn read_many(names: &[&str]) -> Vec<Option<Arc<CaseRead>>> {
    let threads = std::env::var("RUST_TEST_THREADS").ok().and_then(|v| v.parse().ok()).unwrap_or(4usize).clamp(1, 8);
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| {
                loop {
                    let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    let Some(n) = names.get(i) else { break };
                    read(n);
                }
            });
        }
    });
    names.iter().map(|n| read(n)).collect()
}

/// One read of a case in a way of the tests' own (a rule turned off), from the same prepared picture.
pub fn read_in(name: &str, way: Way) -> Option<Read> {
    let c = case(name)?;
    let rgb = picture(c)?;
    let p = prepared(c, &rgb);
    Some(read_once(&p, way))
}

// ---------------------------------------------------------------- the truth

/// A true curve of a case ("avg", "tgt", "other", or a channel "chans0" / "chans1") at the points' frequencies.
pub fn truth(c: &Value, which: &str) -> Option<Vec<f64>> {
    let t = field(c, "truth");
    let v = match which {
        "chans0" | "chans1" => {
            let ch = field(t, "chans");
            if ch.is_null() {
                return None;
            }
            &list(ch)[usize::from(which == "chans1")]
        }
        _ => field(t, which),
    };
    (!v.is_null()).then(|| floats(v))
}

/// The place of a point's frequency in the true curves.
pub fn place(f: f64) -> Option<usize> {
    let n = (48.0 * (f / 1000.0).log2()).round() as i64;
    let i = n - N0;
    ((0..478).contains(&i) && (1000.0 * 2f64.powf(n as f64 / 48.0) / f - 1.0).abs() < 1e-9).then_some(i as usize)
}

/// Each point's difference from a true curve, for the points from lo to hi Hz.
pub fn errors(pts: Option<&[(f64, f64)]>, fn_at: &[f64], lo: f64, hi: f64) -> Vec<f64> {
    pts.unwrap_or(&[])
        .iter()
        .filter(|p| lo <= p.0 && p.0 <= hi)
        .map(|&(f, v)| place(f).map_or(f64::INFINITY, |i| (v - fn_at[i]).abs()))
        .collect()
}

/// The largest of some differences (None: none).
pub fn worst(e: &[f64]) -> Option<f64> {
    e.iter().copied().reduce(f64::max)
}

/// The mean of some differences, as NumPy's (np.mean: pairwise).
pub fn mean(e: &[f64]) -> Option<f64> {
    (!e.is_empty()).then(|| tracer::core_axes::np_sum(e) / e.len() as f64)
}

/// The largest difference of the points (20.5 Hz to 19.5 kHz) from the true curve, each the nearest of the 9 values
/// from a pixel to its left to a pixel to its right (test_trace_band_rules.py's and test_trace_real_page.py's _read).
pub fn near_worst(c: &Value, pts: Option<&[(f64, f64)]>) -> Option<f64> {
    let near = floats(field(field(c, "truth"), "near"));
    let e: Vec<f64> = pts
        .unwrap_or(&[])
        .iter()
        .filter(|p| 20.5 <= p.0 && p.0 <= 19500.0)
        .map(|&(f, v)| {
            place(f).map_or(f64::INFINITY, |i| {
                near[i * 9..i * 9 + 9].iter().map(|t| (v - t).abs()).fold(f64::INFINITY, f64::min)
            })
        })
        .collect();
    worst(&e)
}

/// The names of the failed checks of a read.
pub fn failed(r: &tracer::auto::AutoRead) -> Vec<&'static str> {
    r.checks.iter().filter(|c| !c.ok).map(|c| c.name).collect()
}

/// The reason of a check of a read ("": no such check).
pub fn reason<'a>(r: &'a tracer::auto::AutoRead, name: &str) -> &'a str {
    r.checks.iter().find(|c| c.name == name).map_or("", |c| c.reason.as_str())
}

/// (name, reason) of each failed check.
pub fn failures(r: &tracer::auto::AutoRead) -> Vec<(&'static str, String)> {
    r.checks.iter().filter(|c| !c.ok).map(|c| (c.name, c.reason.clone())).collect()
}

// ---------------------------------------------------------------- read by read against python-final

/// How an array here differs from the recorded one, whole (each number within 1e-6, NaN at the same places) or in
/// short (its count, its runs, and its sum in order within 1e-6).
pub fn array_diff(name: &str, got: &[f64], want: &Value, d: &mut Vec<String>) {
    if want.is_null() {
        d.push(format!("{name}: recorded none"));
        return;
    }
    if want.as_str().is_some() {
        let want = floats(want);
        let bad: Vec<usize> = (0..got.len().max(want.len()))
            .filter(|&i| !matches!((got.get(i), want.get(i)), (Some(a), Some(b)) if near(*a, *b)))
            .collect();
        if let Some(&first) = bad.first() {
            d.push(format!(
                "{name}: {} differ, the first {first} ({:?} against {:?})",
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
    if finite.len() as i64 != n || runs_text(got) != r || (sum - s).abs() > 1e-6 * (1.0 + n as f64).sqrt() {
        d.push(format!(
            "{name}: {} numbers summing to {sum} in {}, against {n}, {s} in {r}",
            finite.len(),
            runs_text(got)
        ));
    }
}

/// Whole numbers in order as the recorder writes them: runs "a-b" (b not included).
pub fn cols_text(cols: impl IntoIterator<Item = i64>) -> String {
    let cols: Vec<i64> = cols.into_iter().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < cols.len() {
        let start = cols[i];
        while i + 1 < cols.len() && cols[i + 1] == cols[i] + 1 {
            i += 1;
        }
        out.push(format!("{start}-{}", cols[i] + 1));
        i += 1;
    }
    out.join(",")
}

fn points_diff(name: &str, got: Option<&[(f64, f64)]>, want: &Value, d: &mut Vec<String>) {
    match (got, want.is_null()) {
        (None, true) => {}
        (Some(p), false) => {
            array_diff(&format!("{name} Hz"), &p.iter().map(|q| q.0).collect::<Vec<_>>(), field(want, "f"), d);
            array_diff(&format!("{name} dB"), &p.iter().map(|q| q.1).collect::<Vec<_>>(), field(want, "v"), d);
        }
        _ => d.push(format!("{name}: {} here", got.map_or("none", |_| "some"))),
    }
}

/// How each read of a case here differs from python-final's: the way, the checks and words, the curves, their points,
/// the axis values and settings, the band's lost columns and each target line found (its points, hidden columns,
/// colour, all of the line), and which read is the result.
pub fn case_diff(c: &Value, got: &CaseRead) -> Vec<String> {
    let want = list(field(c, "reads"));
    let mut d = Vec::new();
    if got.reads.len() != want.len() || got.result as i64 != int(field(c, "result")) {
        d.push(format!(
            "{} reads, the result {}, against {} and {}",
            got.reads.len(),
            got.result,
            want.len(),
            int(field(c, "result"))
        ));
    }
    for (k, (g, w)) in got.reads.iter().zip(want).enumerate() {
        let mut e = Vec::new();
        let (limits, pale) = way_of(field(w, "way"));
        if g.way.limits != limits || g.way.pale != pale {
            e.push(format!("way {:?}", g.way));
        }
        let r = &g.result;
        let checks: Vec<(String, bool, String)> =
            r.checks.iter().map(|q| (q.name.to_owned(), q.ok, q.reason.clone())).collect();
        let wanted: Vec<(String, bool, String)> = list(field(w, "checks"))
            .iter()
            .map(|q| {
                let q = list(q);
                (text(&q[0]).to_owned(), q[1].as_bool() == Some(true), text(&q[2]).to_owned())
            })
            .collect();
        if checks != wanted || r.ok != (field(w, "ok").as_bool() == Some(true)) {
            e.push(format!("checks {checks:?}"));
        }
        if r.out_words != text(field(w, "out_words"))
            || r.target_only != (field(w, "target_only").as_bool() == Some(true))
        {
            e.push(format!("out_words {:?}, target_only {}", r.out_words, r.target_only));
        }
        let idx = |v: &Value| v.as_i64().map(|i| i as usize);
        if r.curve != idx(field(w, "curve")) || r.target != idx(field(w, "target")) {
            e.push(format!("curve {:?}, target {:?}", r.curve, r.target));
        }
        let t = &r.tracer;
        let curves: Vec<(String, bool, Option<Vec<i64>>)> = t
            .curves
            .iter()
            .map(|q| (q.label.clone(), q.target, q.colour.map(|c| c.iter().map(|&v| i64::from(v)).collect())))
            .collect();
        let wanted: Vec<(String, bool, Option<Vec<i64>>)> = list(field(w, "curves"))
            .iter()
            .map(|q| {
                let q = list(q);
                let col = (!q[2].is_null()).then(|| list(&q[2]).iter().map(int).collect());
                (text(&q[0]).to_owned(), q[1].as_bool() == Some(true), col)
            })
            .collect();
        if curves != wanted || t.cur as i64 != int(field(w, "cur")) {
            e.push(format!("curves {curves:?}, selected {}", t.cur));
        }
        if let Some(c0) = t.curves.first() {
            array_diff("curve", &c0.ys, field(w, "ys"), &mut e);
        }
        if let Some(i) = r.target {
            array_diff("target line", &t.curves[i].ys, field(w, "tys"), &mut e);
        }
        points_diff("points", r.points.as_deref(), field(w, "points"), &mut e);
        points_diff("target points", r.target_points.as_deref(), field(w, "target_points"), &mut e);
        let plot = field(w, "plot");
        let want_plot = (!plot.is_null()).then(|| list(plot).iter().map(|v| int(v) as usize).collect::<Vec<_>>());
        if r.plot.map(|p| vec![p.0, p.1, p.2, p.3]) != want_plot {
            e.push(format!("plot {:?}", r.plot));
        }
        let v = field(w, "v");
        let vals = (
            t.v.f1.as_str(),
            t.v.f2.as_str(),
            t.v.d1.as_str(),
            t.v.d2.as_str(),
            t.v.tol,
            t.v.ppo,
            t.v.fmin.as_str(),
            t.v.fmax.as_str(),
            t.v.dashed,
        );
        let wanted = (
            text(field(v, "f1")),
            text(field(v, "f2")),
            text(field(v, "d1")),
            text(field(v, "d2")),
            int(field(v, "tol")),
            int(field(v, "ppo")),
            text(field(v, "fmin")),
            text(field(v, "fmax")),
            field(v, "dashed").as_bool() == Some(true),
        );
        if vals != wanted || t.ta.jpeg != (field(w, "jpeg").as_bool() == Some(true)) {
            e.push(format!("values {vals:?}, JPEG {}", t.ta.jpeg));
        }
        if t.axis_note != text(field(w, "axis_note")) || t.detect_note != text(field(w, "detect_note")) {
            e.push(format!("notes {:?} {:?}", t.axis_note, t.detect_note));
        }
        let size = list(field(w, "size"));
        if t.label_words.len() as i64 != int(field(w, "label_words"))
            || [t.width as i64, t.height as i64] != [int(&size[0]), int(&size[1])]
        {
            e.push(format!("{} labels, {} x {}", t.label_words.len(), t.width, t.height));
        }
        let frame = field(w, "frame");
        let want_frame = (!frame.is_null()).then(|| list(frame).iter().map(int).collect::<Vec<_>>());
        let got_frame = t.has_image().then(|| t.frame.map(|f| vec![f.x0, f.x1, f.y0, f.y1]).unwrap_or_default());
        if got_frame != want_frame {
            e.push(format!("frame {got_frame:?}"));
        }
        let lost = field(w, "lost").as_i64().map(|v| v as usize);
        if g.lost != lost {
            e.push(format!("lost {:?}", g.lost));
        }
        let targets = list(field(w, "targets"));
        if g.targets.len() != targets.len() {
            e.push(format!("{} target lines looked for", g.targets.len()));
        }
        for (j, (tg, tw)) in g.targets.iter().zip(targets).enumerate() {
            let tw = list(tw);
            let what = format!("target line {j}");
            if tg.alone != (tw[0].as_bool() == Some(true)) || !near(tg.lw, number(&tw[1])) {
                e.push(format!("{what}: alone {}, line width {}", tg.alone, tg.lw));
            }
            match (&tg.line, tw[2].is_null()) {
                (None, true) => {}
                (Some(l), false) => {
                    let lw = &tw[2];
                    if cols_text(l.ys.keys().copied()) != text(field(lw, "cols")) {
                        e.push(format!("{what}: columns {}", cols_text(l.ys.keys().copied())));
                    }
                    array_diff(
                        &format!("{what} rows"),
                        &l.ys.values().copied().collect::<Vec<_>>(),
                        field(lw, "ys"),
                        &mut e,
                    );
                    if cols_text(l.hidden.iter().copied()) != text(field(lw, "hidden")) {
                        e.push(format!("{what}: hidden {}", cols_text(l.hidden.iter().copied())));
                    }
                    let colour: Vec<i64> = list(field(lw, "colour")).iter().map(int).collect();
                    if l.colour.iter().map(|&v| i64::from(v)).collect::<Vec<_>>() != colour
                        || l.strong != (field(lw, "strong").as_bool() == Some(true))
                        || l.fade != int(field(lw, "fade"))
                        || l.second != (field(lw, "second").as_bool() == Some(true))
                    {
                        e.push(format!(
                            "{what}: colour {:?}, strong {}, fade {}, second {}",
                            l.colour, l.strong, l.fade, l.second
                        ));
                    }
                    if cols_text(l.line.keys().copied()) != text(field(lw, "line_cols")) {
                        e.push(format!("{what}: all of the line's columns {}", cols_text(l.line.keys().copied())));
                    }
                    array_diff(
                        &format!("{what} all of the line"),
                        &l.line.values().copied().collect::<Vec<_>>(),
                        field(lw, "line"),
                        &mut e,
                    );
                }
                _ => e.push(format!("{what}: found {} here", tg.line.is_some())),
            }
        }
        d.extend(e.into_iter().map(|x| format!("read {k}: {x}")));
    }
    d
}

/// The differences of each case of a fixture: [(case, its differences)] for the cases that differ, and the count of
/// cases read (a case whose picture isn't here is not read).
pub fn cases_diff(cases: &[Value]) -> (Vec<(String, Vec<String>)>, usize) {
    let names: Vec<&str> = cases.iter().map(|c| text(field(c, "name"))).collect();
    let reads = read_many(&names);
    let mut wrong = Vec::new();
    let mut n = 0;
    for (c, r) in cases.iter().zip(reads) {
        let Some(r) = r else { continue };
        n += 1;
        let d = case_diff(c, &r);
        if !d.is_empty() {
            wrong.push((text(field(c, "name")).to_owned(), d));
        }
    }
    (wrong, n)
}

/// The cases of names that are here, read (for a check over several look-alikes), and whether all are here.
pub fn reads_of(names: &[&str]) -> (Vec<(String, Arc<CaseRead>)>, bool) {
    let got = read_many(names);
    let all = got.iter().all(Option::is_some);
    (names.iter().zip(got).filter_map(|(n, r)| r.map(|r| ((*n).to_owned(), r))).collect(), all)
}
