//! The whole automatic read on the band's look-alikes (fixtures\band\band.json, and fixtures\local\band-local.json on
//! this PC), made by rust\tools\record_band_fixtures.py: each read of auto_read gives the checks and words python-final
//! gave, and the same read is the result (the band's own steps are compared in band_recorded.rs).

mod auto_kit;
mod band_kit;
mod common;

use auto_kit::{Truth, int, rules};
use band_kit::{NO_LOCAL, case_picture, fx, local};
use base::pyjson::Value;
use common::{field, list, text, word};
use testkit::checks;
use tracer::auto::Want;
use tracer::auto::read::{auto_reads, prepare};

/// How a case's reads differ from python-final's (None: its picture isn't here).
fn diff(c: &Value) -> Option<Vec<String>> {
    let rgb = case_picture(c)?;
    let truth = Truth::new(list(field(c, "words")).iter().map(word).collect());
    let p = prepare(&rgb, Some(&truth), !field(c, "jpeg").is_null(), "Sample IEM", Want::Any, &rules(), None);
    let (reads, i) = auto_reads(&p);
    let want = list(field(c, "reads"));
    let mut d = Vec::new();
    if reads.len() != want.len() || i as i64 != int(field(c, "result")) {
        d.push(format!(
            "{} reads, the result {i}, against {} and {}",
            reads.len(),
            want.len(),
            int(field(c, "result"))
        ));
    }
    for (k, (r, w)) in reads.iter().zip(want).enumerate() {
        let got: Vec<(&str, bool, &str)> = r.result.checks.iter().map(|q| (q.name, q.ok, q.reason.as_str())).collect();
        let wanted: Vec<(&str, bool, &str)> = list(field(w, "checks"))
            .iter()
            .map(|q| {
                let q = list(q);
                (text(&q[0]), q[1].as_bool() == Some(true), text(&q[2]))
            })
            .collect();
        if got != wanted || r.result.out_words != text(field(w, "out_words")) {
            d.push(format!("read {k}: {got:?} {:?}", r.result.out_words));
        }
    }
    Some(d)
}

/// The differences of each case, read on a few threads: [(case, differences)] and the count read.
fn cases_diff(cases: &[Value]) -> (Vec<(String, Vec<String>)>, usize) {
    let threads = std::env::var("RUST_TEST_THREADS").ok().and_then(|v| v.parse().ok()).unwrap_or(4usize).clamp(1, 8);
    let next = std::sync::atomic::AtomicUsize::new(0);
    let found = std::sync::Mutex::new((Vec::new(), 0usize));
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| {
                loop {
                    let k = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    let Some(c) = cases.get(k) else { break };
                    let Some(d) = diff(c) else { continue };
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

#[test]
fn each_band_look_alike_read_whole_as_1_7_17_read_it() {
    let mut c = checks();
    let cases = list(field(fx(), "cases"));
    let (wrong, n) = cases_diff(cases);
    c.check(
        "automatic read: each read of auto_read gives the checks and words 1.7.17 gave, and the same read is the result, \
         on each committed look-alike of the band",
        wrong.is_empty() && n == cases.len(),
        &(n, &wrong),
    );
    let names =
        ["automatic read: each read of auto_read gives the checks and words 1.7.17 gave, and the same read is \
                  the result, on each look-alike of the band kept on this PC"];
    match local() {
        None => c.skipped(NO_LOCAL, &names),
        Some(l) => {
            let cases = list(field(l, "cases"));
            let (wrong, n) = cases_diff(cases);
            c.check(names[0], wrong.is_empty() && n == cases.len(), &(n, &wrong));
        }
    }
}
