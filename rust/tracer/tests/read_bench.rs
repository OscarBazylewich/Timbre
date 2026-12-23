//! bench.py's set of the automatic read (.claude\notes\tracer-2026-12-15\bench.py: 1,500 seeded look-alikes, recorded
//! by rust\tools\record_read_bench.py into fixtures\local\bench, on this PC only), graded as bench.py grades a read:
//! "good" (every check passed, each point within 0.5 dB of the true curve within one pixel), "soft" (passed, 0.5 to 1
//! dB), "wrong" (passed, more than 1 dB off), "lost" (passed as a target line alone, the measurement not seen),
//! "refused" (a check failed). Read as bench.py reads them (the true words stand in for the text reader), the counts
//! are not worse than python-final's and none is wrong; read with no dB label (the drawn numbers read each dB axis,
//! spikes\S9-digits\DECISION.md's rule 8), at least as many good and as few refused as S9 measured, and none wrong.

mod auto_kit;
mod band_kit;
mod common;
mod read_kit;

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

use base::pyjson::Value;
use base::text_reader::Word;
use read_kit::place;
use testkit::{Checks, checks};
use tracer::Rgb;
use tracer::auto::digits::{DrawnNumbers, FONTS};
use tracer::auto::{AutoRead, DRAWN, Rules, Want, auto_read};

use crate::auto_kit::{Truth, int, local_dir, rules};
use crate::common::{field, list, number, text};

fn bench_dir() -> PathBuf {
    local_dir().join("bench")
}

const NO_BENCH: &str = "bench.py's look-alikes (tests\\fixtures\\local\\bench, kept on this PC only) aren't here; \
                        record_read_bench.py (the git tag python-tools) records them";

/// S9's counts with no dB label read, fontdue's numbers in python-final's read (DECISION.md, rule 8).
const S9_GOOD: usize = 1119;
const S9_REFUSED: usize = 365;

fn floats(path: PathBuf) -> Vec<f64> {
    std::fs::read(&path)
        .unwrap_or_else(|e| panic!("{}: {e}", path.display()))
        .as_chunks::<8>()
        .0
        .iter()
        .map(|b| f64::from_le_bytes(*b))
        .collect()
}

/// A read's grade as bench.py's run and grade give it.
fn grade(r: &AutoRead, measurement: bool, near: &[f64]) -> &'static str {
    let pts: Vec<(f64, f64)> =
        r.points.as_deref().unwrap_or(&[]).iter().copied().filter(|p| 20.5 <= p.0 && p.0 <= 19500.0).collect();
    if !r.ok || pts.is_empty() {
        return "refused";
    }
    if measurement && r.target_only {
        return "lost";
    }
    let worst = pts
        .iter()
        .map(|&(f, v)| {
            place(f).map_or(f64::INFINITY, |i| {
                near[i * 9..i * 9 + 9].iter().map(|t| (v - t).abs()).fold(f64::INFINITY, f64::min)
            })
        })
        .fold(0.0, f64::max);
    if worst <= 0.5 {
        "good"
    } else if worst <= 1.0 {
        "soft"
    } else {
        "wrong"
    }
}

/// Every case graded in one way: [(case, grade)], read on a few threads.
fn graded(
    cases: &[Value],
    words_of: &(dyn Fn(&Value) -> Vec<Word> + Sync),
    drawn: Option<&DrawnNumbers>,
    rules: &Rules,
) -> Vec<&'static str> {
    let threads = std::env::var("RUST_TEST_THREADS").ok().and_then(|v| v.parse().ok()).unwrap_or(4usize).clamp(1, 8);
    let next = std::sync::atomic::AtomicUsize::new(0);
    let out: Vec<OnceLock<&'static str>> = cases.iter().map(|_| OnceLock::new()).collect();
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| {
                loop {
                    let k = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    let Some(c) = cases.get(k) else { break };
                    let i = int(field(c, "i"));
                    let img = image::open(bench_dir().join(format!("{i}.png"))).expect("a bench picture").to_rgb8();
                    let rgb = Rgb::new(img.width() as usize, img.height() as usize, img.into_raw());
                    let m = rgb.mark();
                    let want = field(c, "mark");
                    assert_eq!(
                        [m.width as i64, m.height as i64, i64::from(m.crc32), i64::from(m.adler32)],
                        ["width", "height", "crc32", "adler32"].map(|q| int(field(want, q))),
                        "bench case {i} is not the picture recorded"
                    );
                    let near = floats(bench_dir().join(format!("{i}.near")));
                    let truth = Truth::new(words_of(c));
                    let jpeg = !field(c, "jpeg").is_null();
                    let r = auto_read(&rgb, Some(&truth), jpeg, "Traced graph", Want::Any, rules, drawn);
                    let measurement = text(field(c, "kind")) == "measurement";
                    let _ = out[k].set(grade(&r, measurement, &near));
                }
            });
        }
    });
    out.into_iter().map(|g| g.into_inner().expect("a grade")).collect()
}

fn counts(grades: &[&str]) -> BTreeMap<&'static str, usize> {
    ["good", "soft", "wrong", "lost", "refused"]
        .into_iter()
        .map(|g| (g, grades.iter().filter(|&&x| x == g).count()))
        .collect()
}

fn word(v: &Value) -> Word {
    Word {
        text: text(field(v, "text")).to_owned(),
        x0: number(field(v, "x0")),
        y0: number(field(v, "y0")),
        x1: number(field(v, "x1")),
        y1: number(field(v, "y1")),
    }
}

fn bench() -> Option<&'static Value> {
    let path = bench_dir().join("bench.json");
    path.is_file().then(|| testkit::fixture(&path))
}

#[test]
#[ignore = "slow: bench.py's 1,500 look-alikes of 500 to 2400 px read as bench.py reads them (about 20 s on 8 threads)"]
fn bench_as_bench_py_reads_it() {
    let mut c: Checks = checks();
    let names = [
        "automatic read: bench.py's 1,500 look-alikes read with the true words: as many good as python-final or more, \
         none wrong, and no more lost",
    ];
    let Some(b) = bench() else { return c.skipped(NO_BENCH, &names) };
    let cases = list(field(b, "cases"));
    let grades = graded(cases, &|k| list(field(k, "words")).iter().map(word).collect(), None, &rules());
    let got = counts(&grades);
    let py: BTreeMap<&str, usize> = ["good", "soft", "wrong", "lost", "refused"]
        .into_iter()
        .map(|g| (g, int(field(field(b, "counts"), g)) as usize))
        .collect();
    let changed: Vec<(i64, &str, &str)> = cases
        .iter()
        .zip(&grades)
        .filter(|(k, g)| text(field(field(k, "py"), "grade")) != **g)
        .map(|(k, g)| (int(field(k, "i")), text(field(field(k, "py"), "grade")), *g))
        .collect();
    eprintln!("bench.py's set: {got:?}, python-final {py:?}, {} graded otherwise: {changed:?}", changed.len());
    c.check(
        names[0],
        cases.len() == 1500 && got["good"] >= py["good"] && got["wrong"] == 0 && got["lost"] <= py["lost"],
        &(&got, &py, &changed),
    );
}

/// The drawn numbers from Windows' font folder, or why they can't be made here.
fn drawn() -> Result<&'static DrawnNumbers, String> {
    static DRAWN_NUMBERS: OnceLock<Arc<DrawnNumbers>> = OnceLock::new();
    let folder = testkit::session().places().fonts;
    let missing: Vec<&str> = FONTS
        .iter()
        .filter(|(_, file)| !folder.as_ref().is_some_and(|f| f.join(file).is_file()))
        .map(|(name, _)| *name)
        .collect();
    if !missing.is_empty() {
        return Err(format!(
            "Windows' font folder lacks {} here (the drawn numbers need all four)",
            missing.join(", ")
        ));
    }
    Ok(DRAWN_NUMBERS.get_or_init(|| Arc::new(DrawnNumbers::new(folder))).as_ref())
}

#[test]
#[ignore = "bench: bench.py's 1,500 look-alikes read with no dB label, the drawn numbers reading each dB axis (about 18 min on 8 threads: a drawn-numbers search for each picture)"]
fn bench_with_no_db_label_read() {
    let mut c = checks();
    let names =
        ["automatic read: bench.py's 1,500 look-alikes with no dB label read (the drawn numbers read each dB axis): \
         1,119 good or more, none wrong, 365 refused or fewer (S9's counts with fontdue's numbers in python-final's \
         read)"];
    let Some(b) = bench() else { return c.skipped(NO_BENCH, &names) };
    let drawn = match drawn() {
        Ok(d) => d,
        Err(why) => return c.skipped(&why, &names),
    };
    let cases = list(field(b, "cases"));
    let hz = |k: &Value| {
        list(field(k, "words")).iter().filter(|w| field(w, "hz").as_bool() == Some(true)).map(word).collect()
    };
    let rules = Rules { drawn: Some(DRAWN), ..Rules::default() };
    let got = counts(&graded(cases, &hz, Some(drawn), &rules));
    eprintln!("bench.py's set with no dB label read: {got:?}");
    c.check(
        names[0],
        cases.len() == 1500 && got["good"] >= S9_GOOD && got["wrong"] == 0 && got["refused"] <= S9_REFUSED,
        &got,
    );
}
