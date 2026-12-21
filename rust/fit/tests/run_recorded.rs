//! A run against the Python app's own runs (tests/fixtures/fit.json's "runs", recorded by rust/tools/record_fit_fixtures.py
//! from a copy of python-final, each run with one fitting worker, so repeatable): 17 growing runs (the automatic
//! settings on every sample pair, 3 EQ apps with limits, settings by hand, Peace's 31 bands) and 10 on fixed bands.
//!
//! - Every recorded result's scores are worked out again from its filters (all 27 runs, at each run's own fit range
//!   and sample rate), and every run's pick is made again from them, under each recorded choice of Best result.
//! - The fixed-band runs are made again whole and must give Python's results exactly: the gains sit on the sliders'
//!   steps, so a run gives the same EQ or another one, nothing in between.
//! - Growing runs are made again on one thread, as recorded. A fit is a search whose last digits depend on the order of
//!   the maths (the bench in bench.rs: 95.7 % of EQs within 0.01 dB of Python's), so these are compared by what
//!   the owner's rule names (plan 6.2, I6 q7): which counts each task made, each run's pick case and picked filter
//!   count, the progress's first and last words, and each EQ's error. 4 small ones run in every full check
//!   (#[ignore = "slow: ..."]); all 17 are a measurement run on demand (#[ignore = "bench: ..."], on
//!   AUTOEQSTUDIO_MAX_WORKERS threads: `cargo test -p fit --test run_recorded -- --ignored every_growing_run`).
//!
//! Scores are compared within 1e-6 (the fixture keeps 7 places), everything else exactly, an int and a float kept
//! apart as Python wrote them.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::AtomicBool;
use std::time::Instant;

use base::pyjson::{Dict, Value};
use curves::Filter;
use fit::{Engine, Method, Progress, RunCurves, RunError, RunResult, pick, run, score};
use testkit::checks;

/// The values a fixture rounds to 7 places (the rest are kept as the app has them).
const SCORES: [&str; 4] = ["preamp", "rms", "ear", "ear_at"];
/// How near a score must be to the fixture's.
const WITHIN: f64 = 1e-6;

fn fx() -> &'static Value {
    testkit::fixture(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures").join("fit.json"))
}

fn get<'a>(v: &'a Value, key: &str) -> &'a Value {
    v.get(key).unwrap_or_else(|| panic!("the fixture has no {key}"))
}

fn numbers(v: &Value) -> Vec<f64> {
    v.as_list().expect("a list in the fixture").iter().map(|x| x.as_f64().expect("a number")).collect()
}

fn num(v: &Value) -> f64 {
    eqset::py::as_f64(v).unwrap_or(f64::NAN)
}

/// One recorded run: its settings, its curves and its results as rows of values.
struct Recorded {
    name: String,
    run: &'static Value,
    settings: &'static Value,
    f: Vec<f64>,
    meas: Vec<f64>,
    target: Vec<f64>,
    rows: Vec<Dict>,
}

impl Recorded {
    fn curves(&self) -> RunCurves<'_> {
        RunCurves { f: &self.f, meas: &self.meas, target: &self.target }
    }

    fn band(&self) -> [f64; 2] {
        let b = numbers(get(get(self.settings, "scoring"), "band_hz"));
        [b[0], b[1]]
    }

    fn fs(&self) -> f64 {
        num(get(get(self.settings, "site"), "sample_rate"))
    }

    fn grows(&self) -> bool {
        get(self.run, "grows").as_bool() == Some(true)
    }

    /// Its recorded results as the run's results, each scored again from its filters.
    fn results(&self) -> Vec<RunResult> {
        self.rows.iter().map(|row| self.result_of(row)).collect()
    }

    fn result_of(&self, row: &Dict) -> RunResult {
        let filters = filters_of(&row["filters"]);
        let s = score(&filters, self.curves(), self.band(), self.fs()).expect("a fit range with points");
        let opt = |key: &str| row.get(key).filter(|v| !v.is_null()).cloned();
        RunResult {
            id: row["id"].as_i64().expect("an id") as usize,
            engine: if row["engine"].as_str() == Some("graphic") { Engine::Graphic } else { Engine::BestFit },
            rows: row["rows"].as_i64().expect("a count") as usize,
            freq_low: opt("freq_low"),
            freq_high: opt("freq_high"),
            gain_min: row["gain_min"].clone(),
            gain_max: row["gain_max"].clone(),
            q_min: row["q_min"].clone(),
            q_max: row["q_max"].clone(),
            layout: row["layout"].clone(),
            step: opt("step").map(|v| num(&v)),
            low_shelf: opt("low_shelf"),
            high_shelf: opt("high_shelf"),
            fight: opt("fight"),
            n_filters: filters.len(),
            max_q: row["max_q"].clone(),
            filters,
            eq: s.eq,
            preamp: s.preamp,
            rms: s.rms,
            ear: s.ear,
            ear_at: s.ear_at,
            max_boost: s.max_boost,
        }
    }
}

/// Filters as fit.json holds them: [type, frequency, gain, Q].
fn filters_of(v: &Value) -> Vec<Filter> {
    v.as_list()
        .expect("filters")
        .iter()
        .map(|f| {
            let f = f.as_list().expect("a filter");
            Filter::new(f[0].as_str().expect("a type"), num(&f[1]), num(&f[2]), num(&f[3]))
        })
        .collect()
}

/// A results table's rows as values: what every row shares, then each row's own.
fn table(results: &Value) -> Vec<Dict> {
    let same = get(results, "same").as_dict().expect("same");
    let columns: Vec<&str> =
        get(results, "columns").as_list().expect("columns").iter().map(|x| x.as_str().expect("a key")).collect();
    get(results, "rows")
        .as_list()
        .expect("rows")
        .iter()
        .enumerate()
        .map(|(i, row)| {
            let mut d = same.clone();
            for (key, v) in columns.iter().zip(row.as_list().expect("a row")) {
                d.insert((*key).to_owned(), v.clone());
            }
            d.insert("id".to_owned(), Value::Int(i as i64));
            d
        })
        .collect()
}

fn recorded() -> Vec<Recorded> {
    let fx = fx();
    let grid = numbers(get(fx, "grid"));
    get(fx, "runs")
        .as_list()
        .expect("runs")
        .iter()
        .map(|run| {
            let curves = get(get(fx, "curves"), get(run, "curves").as_str().expect("the curves' name"));
            Recorded {
                name: get(run, "name").as_str().expect("a name").to_owned(),
                run,
                settings: get(run, "settings"),
                f: grid.clone(),
                meas: numbers(get(curves, "meas")),
                target: numbers(get(curves, "target")),
                rows: table(get(run, "results")),
            }
        })
        .collect()
}

/// A result as the fixture holds it: the summary with the penalty for filters that fight, the filters as rows.
fn as_recorded(r: &RunResult) -> Dict {
    let mut d = r.summary().as_dict().expect("a summary").clone();
    let filters: Vec<Value> = d["filters"]
        .as_list()
        .expect("filters")
        .iter()
        .map(|f| {
            Value::List(["type", "freq", "gain", "q"].iter().map(|k| f.get(k).cloned().unwrap_or_default()).collect())
        })
        .collect();
    d.insert("filters".to_owned(), Value::List(filters));
    d.insert("fight".to_owned(), r.fight.clone().unwrap_or_default());
    d
}

/// Where a result differs from the recorded one (scores within WITHIN, the rest exactly): (key, ours, Python's).
fn differences(ours: &Dict, theirs: &Dict) -> Vec<(String, String, String)> {
    let mut keys: Vec<&String> = ours.keys().chain(theirs.keys()).collect();
    keys.sort();
    keys.dedup();
    keys.into_iter()
        .filter(|k| {
            let (a, b) = (ours.get(*k), theirs.get(*k));
            if SCORES.contains(&k.as_str()) {
                match (a, b) {
                    (Some(Value::Null), Some(Value::Null)) => false,
                    (Some(a), Some(b)) => {
                        let close = (num(a) - num(b)).abs() <= WITHIN;
                        !close
                    }
                    _ => true,
                }
            } else {
                a != b
            }
        })
        .map(|k| (k.clone(), short(ours.get(k)), short(theirs.get(k))))
        .collect()
}

fn short(v: Option<&Value>) -> String {
    let text = v.map_or_else(|| "(none)".to_owned(), |v| base::pyjson::dumps(v, &base::pyjson::Style::default()));
    testkit::short(&text)
}

/// A run made again on one thread, as recorded: its answer and its progress lines.
fn again(rec: &Recorded) -> (Result<fit::Run, RunError>, Vec<Progress>) {
    again_by(rec, Method::Scipy)
}

fn again_by(rec: &Recorded, method: Method) -> (Result<fit::Run, RunError>, Vec<Progress>) {
    let said = Mutex::new(Vec::new());
    let got = run(rec.settings, rec.curves(), method, 1, &AtomicBool::new(false), &|p: &Progress| {
        said.lock().unwrap_or_else(|e| e.into_inner()).push(p.clone());
    });
    (got, said.into_inner().unwrap_or_else(|e| e.into_inner()))
}

fn progress_line(p: &Progress) -> Value {
    Value::List(vec![Value::Int(p.done as i64), Value::Int(p.total as i64), Value::from(p.message.as_str())])
}

fn case_word(case: Option<fit::PickCase>) -> Value {
    case.map_or(Value::Null, |c| Value::from(c.word()))
}

#[test]
fn every_results_scores_as_python() {
    // (BE-FIT-09, BE-PICK-04, BE-RUN-11: each EQ's pre-amp, error, ear error and where, largest Q and boost, at its
    // run's sample rate: one run is at 44.1 kHz)
    let mut c = checks();
    let (mut count, mut wrong) = (0, Vec::new());
    let mut rates = Vec::new();
    for rec in recorded() {
        rates.push(rec.fs());
        for row in &rec.rows {
            count += 1;
            let filters = filters_of(&row["filters"]);
            let s = score(&filters, rec.curves(), rec.band(), rec.fs()).expect("a fit range with points");
            let near = |key: &str, ours: f64| (num(&row[key]) - ours).abs() <= WITHIN;
            let at = match (&row["ear_at"], s.ear_at) {
                (Value::Null, None) => true,
                (v, Some(x)) => (num(v) - x).abs() <= WITHIN,
                _ => false,
            };
            let ok = near("preamp", s.preamp)
                && near("rms", s.rms)
                && near("ear", s.ear)
                && at
                && row["n_filters"].as_i64() == Some(filters.len() as i64)
                && num(&row["max_q"]) == s.max_q
                && num(&row["max_boost"]) == s.max_boost;
            if !ok && wrong.len() < 4 {
                wrong.push((rec.name.clone(), short(row.get("id")), s.preamp, s.rms, s.ear, s.ear_at, s.max_boost));
            }
        }
    }
    c.check(
        "each recorded result's scores worked out again from its filters as Python's: pre-amp, RMS error, ear error and \
         where it is largest, filter count, largest Q and boost (every result of the 27 runs, at each run's own fit \
         range and sample rate)",
        wrong.is_empty() && count >= 4500 && rates.contains(&44100.0),
        &(count, &wrong),
    );
}

#[test]
fn every_runs_pick_as_python() {
    // (BE-PICK-01 to 03: the run's own choice of Best result, and the recorded others: Lowest error, Same sound below
    // 0.1, 0.5 and 1 dB, and other orders of "simplest")
    let mut c = checks();
    let (mut picks, mut wrong) = (0, Vec::new());
    for rec in recorded() {
        let results = rec.results();
        let scoring = get(rec.settings, "scoring").as_dict().expect("scoring");
        let mut choices = vec![(
            Value::Dict(scoring.clone()),
            (rec.run.get("pick").cloned(), rec.run.get("best").cloned(), get(rec.run, "pick_case").clone()),
        )];
        for p in get(rec.run, "picks").as_list().expect("picks") {
            let mut s = scoring.clone();
            for (k, v) in get(p, "scoring").as_dict().expect("a choice") {
                s.insert(k.clone(), v.clone());
            }
            choices.push((Value::Dict(s), (p.get("pick").cloned(), p.get("best").cloned(), get(p, "case").clone())));
        }
        for (s, want) in choices {
            picks += 1;
            let (chosen, best, case) = pick(&results, &s, Some((&rec.f, rec.band())));
            let ids = |i: usize| Some(Value::Int(results[i].id as i64));
            let got = (ids(chosen), ids(best), case_word(case));
            if got != want && wrong.len() < 4 {
                wrong.push((rec.name.clone(), short(Some(&s)), got, want));
            }
        }
    }
    c.check(
        "each recorded run's Best result made again from its results as Python's: the pick, the lowest error and the \
         audible pick's case, under the run's own choice and the 6 others recorded (27 runs)",
        wrong.is_empty() && picks == 27 * 7,
        &(picks, &wrong),
    );
}

#[test]
fn fixed_bands_exactly_as_python() {
    // (BE-APP-03, 04: the fixed-band runs made again whole: every graphic layout, FxSound's 5 band counts, your own
    // bands; their gains, scores, order, pick and every progress line)
    let mut c = checks();
    let mut wrong = Vec::new();
    let mut runs = 0;
    let started = Instant::now();
    for rec in recorded().into_iter().filter(|r| !r.grows()) {
        runs += 1;
        let (got, said) = again(&rec);
        let out = match got {
            Ok(out) => out,
            Err(e) => {
                wrong.push((rec.name.clone(), format!("{e}")));
                continue;
            }
        };
        let ours: Vec<Dict> = out.results.iter().map(as_recorded).collect();
        if ours.len() != rec.rows.len() {
            wrong.push((rec.name.clone(), format!("{} results, Python {}", ours.len(), rec.rows.len())));
        }
        for (a, b) in ours.iter().zip(&rec.rows) {
            let d = differences(a, b);
            if !d.is_empty() {
                wrong.push((rec.name.clone(), format!("result {}: {d:?}", short(a.get("id")))));
            }
        }
        let lines: Vec<Value> = said.iter().map(progress_line).collect();
        let picked = (Some(Value::Int(out.pick as i64)), Some(Value::Int(out.best as i64)), case_word(out.pick_case));
        let want = (rec.run.get("pick").cloned(), rec.run.get("best").cloned(), get(rec.run, "pick_case").clone());
        if picked != want || Some(&lines) != get(rec.run, "progress").as_list() {
            wrong.push((rec.name.clone(), format!("pick {picked:?}, Python {want:?}; progress {}", lines.len())));
        }
    }
    c.check(
        "fixed bands made again exactly as Python: each run's band gains on the sliders' steps, every result's scores, \
         their order, the pick and every progress line (10 runs: 8 graphic layouts, FxSound's 5 band counts, your own \
         bands)",
        wrong.is_empty() && runs == 10,
        &(runs, started.elapsed(), &wrong[..wrong.len().min(6)]),
    );
}

/// The owner's measured rule for EQs against Python's (plan 6.2, I6 q7, 2026-12-20; bench.rs holds the whole bench
/// to it): at least 95 % within 0.01 dB of Python's error, at most 2 % worse by more than 0.05 dB, none worse by more
/// than 0.3 dB, the mean within 0.002 dB. Whether they keep it, and the numbers.
fn measured_rule(errors: &[f64]) -> (bool, String) {
    let n = errors.len();
    let within = errors.iter().filter(|d| d.abs() <= 0.01).count();
    let worse = errors.iter().filter(|d| **d > 0.05).count();
    let worst = errors.iter().fold(f64::NEG_INFINITY, |m, d| m.max(*d));
    let mean = errors.iter().sum::<f64>() / n.max(1) as f64;
    let ok = n > 0
        && within as f64 >= 0.95 * n as f64
        && worse as f64 <= 0.02 * n as f64
        && worst <= 0.3
        && mean.abs() <= 0.002
        && errors.iter().all(|d| !d.is_nan());
    let share = 100.0 * within as f64 / n.max(1) as f64;
    (
        ok,
        format!(
            "{n} EQs: {share:.1} % within 0.01 dB of Python's error, {worse} worse by more than 0.05 dB, worst {worst:+.3} \
             dB, mean {mean:+.4} dB"
        ),
    )
}

/// A growing run made again against Python's.
struct Grown {
    name: String,
    seconds: f64,
    /// Which counts each task made: (rows, boost limit, Q limit, penalty) of each result, in order.
    made_same: bool,
    /// The pick's case and filter count: (ours, Python's).
    pick: (Value, usize, Value, usize),
    progress_same: bool,
    /// Each EQ's error minus Python's (dB), for the results both made.
    errors: Vec<f64>,
    filters_same: usize,
    failed: Option<String>,
}

impl Grown {
    fn pick_same(&self) -> bool {
        self.pick.0 == self.pick.2 && self.pick.1 == self.pick.3
    }

    /// The largest difference from Python's error either way (dB).
    fn largest(&self) -> f64 {
        self.errors.iter().fold(0.0, |m: f64, d| m.max(d.abs()))
    }

    fn summary(&self) -> String {
        let same = |b: bool| if b { "the same" } else { "OTHER" };
        format!(
            "{}: {:.1} s, counts made {}, pick {} {:?}, progress {}, {} of {} EQs with Python's filters; {}{}",
            self.name,
            self.seconds,
            same(self.made_same),
            same(self.pick_same()),
            self.pick,
            same(self.progress_same),
            self.filters_same,
            self.errors.len(),
            measured_rule(&self.errors).1,
            self.failed.as_ref().map_or(String::new(), |e| format!(", FAILED: {e}"))
        )
    }
}

/// Which task's count a result is: its filter count, boost limit, Q limit and penalty, as JSON text.
fn made_key(d: &Dict) -> String {
    let key: Vec<Value> =
        ["rows", "gain_max", "q_max", "fight"].iter().map(|k| d.get(*k).cloned().unwrap_or_default()).collect();
    base::pyjson::dumps(&Value::List(key), &base::pyjson::Style::default())
}

fn grown_again(rec: &Recorded) -> Grown {
    let started = Instant::now();
    let (got, said) = again(rec);
    let mut out = Grown {
        name: rec.name.clone(),
        seconds: started.elapsed().as_secs_f64(),
        made_same: false,
        pick: (Value::Null, 0, Value::Null, 0),
        progress_same: false,
        errors: Vec::new(),
        filters_same: 0,
        failed: None,
    };
    let run = match got {
        Ok(run) => run,
        Err(e) => {
            out.failed = Some(e.to_string());
            return out;
        }
    };
    let ours: Vec<Dict> = run.results.iter().map(as_recorded).collect();
    out.made_same = ours.iter().map(made_key).eq(rec.rows.iter().map(made_key));
    let theirs: BTreeMap<String, &Dict> = rec.rows.iter().map(|d| (made_key(d), d)).collect();
    for d in &ours {
        if let Some(t) = theirs.get(&made_key(d)) {
            out.errors.push(num(&d["rms"]) - num(&t["rms"]));
            out.filters_same += usize::from(d["filters"] == t["filters"]);
        }
    }
    let python_pick = get(rec.run, "pick").as_i64().expect("a pick") as usize;
    out.pick = (
        case_word(run.pick_case),
        run.results[run.pick].n_filters,
        get(rec.run, "pick_case").clone(),
        rec.rows[python_pick]["n_filters"].as_i64().expect("a count") as usize,
    );
    let ends: Vec<Value> = [said.first(), said.last()].into_iter().flatten().map(progress_line).collect();
    out.progress_same = Some(&ends) == get(rec.run, "progress").as_list();
    out
}

/// These recorded runs made again, each on one thread, `threads` runs at a time.
fn all_again(recs: &[Recorded], threads: usize) -> Vec<Grown> {
    let next = std::sync::atomic::AtomicUsize::new(0);
    let done: Mutex<Vec<Grown>> = Mutex::new(Vec::new());
    std::thread::scope(|s| {
        for _ in 0..threads.clamp(1, recs.len().max(1)) {
            s.spawn(|| {
                while let Some(rec) = recs.get(next.fetch_add(1, std::sync::atomic::Ordering::SeqCst)) {
                    let g = grown_again(rec);
                    println!("{}", g.summary());
                    done.lock().unwrap_or_else(|e| e.into_inner()).push(g);
                }
            });
        }
    });
    done.into_inner().unwrap_or_else(|e| e.into_inner())
}

/// The 4 smaller growing runs, settings by hand: both shelves at 44.1 kHz, outside an EQ app's ranges, a low shelf
/// with the lowest error picked, and the app's sample with the audible pick, whose 8 tasks all stop where the widest
/// reached the target.
const SMALL: [&str; 4] = [
    "by hand | audible, both shelves, 44.1 kHz",
    "by hand | the app's sample, audible: stops at the target",
    "by hand | grow, lowest error",
    "by hand | outside Moondrop Free DSP's ranges",
];

/// Of SMALL, the runs of peaking filters only. The run passes each fit's filters on as they are, so these EQs are held
/// as closely as R4's check of the sample (within 6.4e-5 dB, measured 2026-12-20). A task with shelves starts them at
/// 0 dB, where Rust can't follow Python's first step (model.rs says why): in the run with both shelves the tasks with
/// a 6 dB boost limit end their first fit with the high shelf at 5.6 kHz where Python's is at 1.06 kHz, and each later
/// count grows from there (measured 2026-12-20: 85.9 % of its 64 EQs within 0.01 dB of Python's error, 6 worse by more
/// than 0.05 dB, worst +0.232 dB, mean +0.0148 dB; its counts made and its pick the same). Those EQs are the fit's
/// (bench.rs holds the whole bench to the owner's measured rule), so here they are printed, not held.
const PEAKING_ONLY: [&str; 2] =
    ["by hand | the app's sample, audible: stops at the target", "by hand | outside Moondrop Free DSP's ranges"];
const PEAKING_DB: f64 = 0.001;

#[test]
#[ignore = "slow: 4 growing runs on one thread each, the longest about 9 s"]
fn small_growing_runs_as_python() {
    // (BE-FIT-04, BE-RUN-04, BE-RUN-11: the early stop where a task reached the target, the shared count, the
    // progress's shrinking total, a fit at 44.1 kHz; the counts made, the pick and the EQs against Python's run)
    let mut c = checks();
    let recs: Vec<Recorded> = recorded().into_iter().filter(|r| SMALL.contains(&r.name.as_str())).collect();
    let grown = all_again(&recs, SMALL.len());
    let other: Vec<String> = grown
        .iter()
        .filter(|g| !(g.made_same && g.pick_same() && g.progress_same && g.failed.is_none()))
        .map(Grown::summary)
        .collect();
    c.check(
        "growing runs made again on one thread as Python's: which counts each task made (the early stop at the target \
         and the shared count), the pick's case and filter count, the progress's first and last words (4 runs by \
         hand: both shelves at 44.1 kHz, the sample stopping at the target, a low shelf, outside an EQ app's ranges)",
        other.is_empty() && grown.len() == 4,
        &other,
    );
    let peaking: Vec<&Grown> = grown.iter().filter(|g| PEAKING_ONLY.contains(&g.name.as_str())).collect();
    c.check(
        "the EQs of the growing runs of peaking filters only made again within 0.001 dB of Python's error (the sample \
         stopping at the target, outside an EQ app's ranges)",
        peaking.len() == 2 && peaking.iter().all(|g| !g.errors.is_empty() && g.largest() <= PEAKING_DB),
        &peaking.iter().map(|g| g.summary()).collect::<Vec<_>>(),
    );
}

#[test]
#[ignore = "bench: the 17 recorded growing runs made again on one thread each (minutes: the automatic settings make 36 tasks of up to 32 filters)"]
fn every_growing_run_as_python() {
    // (the owner's rule, plan 6.2, I6 q7: each run's pick case and picked filter count the same as Python's; the
    // EQs by the measured rule, as the bench's)
    let mut c = checks();
    let recs: Vec<Recorded> = recorded().into_iter().filter(Recorded::grows).collect();
    let grown = all_again(&recs, testkit::max_workers());
    let other: Vec<String> =
        grown.iter().filter(|g| !g.pick_same() || g.failed.is_some()).map(Grown::summary).collect();
    let made = grown.iter().filter(|g| g.made_same).count();
    let errors: Vec<f64> = grown.iter().flat_map(|g| g.errors.iter().copied()).collect();
    let (rule_kept, numbers) = measured_rule(&errors);
    println!("{made} of {} runs made the same counts as Python's; {numbers}", grown.len());
    c.check(
        "every recorded growing run made again on one thread picks as Python's run: the same pick case and the same \
         picked filter count (17 runs)",
        other.is_empty() && grown.len() == 17,
        &(made, &other),
    );
    c.check(
        "the EQs of every recorded growing run made again, against Python's: the owner's measured rule (at least 95 % \
         within 0.01 dB of Python's error, at most 2 % worse by more than 0.05 dB, none worse by more than 0.3 dB, the \
         mean within 0.002 dB)",
        rule_kept,
        &numbers,
    );
}

// ---------------------------------------------------------------- run.json: crafted runs and the refused settings

/// rust/tools/record_run_fixtures.py's runs and check_run cases, on fit.json's curves of the app's sample.
fn run_fx() -> &'static Value {
    testkit::fixture(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures").join("run.json"))
}

/// run.json's runs, each on the sample's curves with its measurement moved by its "shift" (dB).
fn crafted() -> Vec<Recorded> {
    let curves = get(get(fx(), "curves"), get(run_fx(), "curves").as_str().expect("the curves' name"));
    get(run_fx(), "runs")
        .as_list()
        .expect("runs")
        .iter()
        .map(|run| {
            let shift = num(get(run, "shift"));
            Recorded {
                name: get(run, "what").as_str().expect("a name").to_owned(),
                run,
                settings: get(run, "settings"),
                f: numbers(get(fx(), "grid")),
                meas: numbers(get(curves, "meas")).iter().map(|m| m + shift).collect(),
                target: numbers(get(curves, "target")),
                rows: table(get(run, "results")),
            }
        })
        .collect()
}

#[test]
fn crafted_runs_as_python() {
    // (BE-FIT-04: a task that can't reach the target stops once 6 more counts lowered its ear error by less than 0.02
    // dB, from 8 filters; here the filters may go only up to 200 Hz, where the largest difference isn't, so it stops
    // after 8. BE-FIT-07: no start of any task can be fitted, so the run's one result is an EQ with no filters)
    let mut c = checks();
    let recs = crafted();
    let grown: Vec<Grown> = recs.iter().map(grown_again).collect();
    let mut wrong: Vec<String> = grown
        .iter()
        .filter(|g| {
            !(g.made_same && g.pick_same() && g.progress_same && g.failed.is_none() && g.largest() <= PEAKING_DB)
        })
        .map(Grown::summary)
        .collect();
    // (no fit at all: the one result exactly as Python's)
    let one_result = |rec: &Recorded, method: Method| {
        let (got, _) = again_by(rec, method);
        let ours: Vec<Dict> = got.map(|run| run.results.iter().map(as_recorded).collect()).unwrap_or_default();
        let same = ours.len() == 1 && differences(&ours[0], &rec.rows[0]).is_empty();
        (!same).then(|| format!("{}: {:?}", rec.name, ours.first().map(|d| differences(d, &rec.rows[0]))))
    };
    let no_fit: Vec<&Recorded> = recs.iter().filter(|r| r.rows.len() == 1).collect();
    wrong.extend(no_fit.iter().filter_map(|rec| one_result(rec, Method::Scipy)));
    let counts: Vec<usize> = recs.iter().map(|r| r.rows.len()).collect();
    c.check(
        "crafted runs made again as Python's: a task that stops once more filters stop helping (after 8 filters, the \
         filters only up to 200 Hz), and a run where no filter can be placed, whose one result is an EQ with no \
         filters; the counts made, the pick, the progress's first and last words, each EQ within 0.001 dB of Python's",
        wrong.is_empty() && counts == [8, 1],
        &(counts, &wrong),
    );
    // (BE-FIT-07 by the app's method: no start fits there either, and an EQ with no filters is the same whatever
    // made it)
    let best_wrong: Vec<String> = no_fit.iter().filter_map(|rec| one_result(rec, Method::Best)).collect();
    c.check(
        "the app's method: a run where no filter can be placed has one result, Python's EQ with no filters",
        no_fit.len() == 1 && best_wrong.is_empty(),
        &best_wrong,
    );
}

#[test]
fn refused_settings_in_pythons_words() {
    // (BE-RUN-07, BE-CURV-04: what a run can't use, refused before any fit in Python's words, the pairs first; a run
    // refuses them the same way, at once)
    let mut c = checks();
    let (f, meas, target) = {
        let curves = get(get(fx(), "curves"), get(run_fx(), "curves").as_str().expect("the curves' name"));
        (numbers(get(fx(), "grid")), numbers(get(curves, "meas")), numbers(get(curves, "target")))
    };
    let cases = get(run_fx(), "check_run").as_list().expect("cases");
    let mut wrong = Vec::new();
    for case in cases {
        let mut cfg = eqset::settings::with_auto(&base::pyjson::loads(r#"{"mode": "best_fit"}"#).expect("JSON"));
        for (path, value) in get(case, "set").as_dict().expect("settings") {
            eqset::py::set_path(&mut cfg, path, value.clone());
        }
        let want = get(case, "words").as_str().map(str::to_owned);
        let said = fit::check_run(&cfg, &f).err();
        let refused = match &want {
            Some(words) => {
                let started = Instant::now();
                let curves = RunCurves { f: &f, meas: &meas, target: &target };
                let got = run(&cfg, curves, Method::Scipy, 1, &AtomicBool::new(false), &|_| {});
                got.err() == Some(RunError::Refused(words.clone())) && started.elapsed() < testkit::seconds(1.0)
            }
            None => true,
        };
        if said != want || !refused {
            wrong.push((get(case, "what").clone(), said, want));
        }
    }
    c.check(
        "settings a run can't use refused before any fit, in Python's words and by the run at once: every from/to pair \
         in the wrong order, the fit range's two messages, your bands with no frequency, too many EQs; 3 accepted \
         (16 cases)",
        wrong.is_empty() && cases.len() == 16,
        &wrong,
    );
}
