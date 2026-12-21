//! A run as Calculate makes it (tests\eq\test_engines.py's and test_pipeline.py's checks of the run, ported; each
//! keeps its Python name): fixed bands, FxSound's band counts and Cancel between them, a graphic layout's one result,
//! the pick, absurd dB values, the curves loaded, Best fit grown with its progress and the audible pick where the
//! growing stops, the fit range's messages, the settings refused before a run. Then the run's own checks: Cancel
//! within 100 ms, one thread repeatable, the threads, a result as the page gets it, a band past the sample rate left
//! out. (run_recorded.rs holds the run against Python's recorded runs, the settings refused in Python's words and the
//! EQ with no filters.)
//!
//! The curves are the app's sample target and device as Calculate loads them (fit.json's curves, recorded from
//! python-final). Runs fit by the app's method (Method::Best), growing ones on testkit::max_workers() threads unless
//! a check says otherwise; Cancel is checked with 1.7.17's method too.

use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use base::pyjson::Value;
use curves::Filter;
use fit::{
    Engine, Method, PickCase, Progress, Run, RunCurves, RunError, RunResult, band_problem, check_run, ear_error, pick,
    rms_error, run, threads_of,
};
use testkit::checks;

fn fx() -> &'static Value {
    testkit::fixture(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures").join("fit.json"))
}

fn numbers(v: &Value) -> Vec<f64> {
    v.as_list().expect("a list").iter().map(|x| x.as_f64().expect("a number")).collect()
}

/// The grid and the app's sample curves (the sample device against the sample target): f, meas, target.
fn sample() -> (Vec<f64>, Vec<f64>, Vec<f64>) {
    let name = format!("{} | {}", testkit::SAMPLE_DEVICE, testkit::SAMPLE_TARGET);
    let c = fx().get("curves").and_then(|c| c.get(&name)).expect("the sample's curves in fit.json");
    let get = |key: &str| numbers(c.get(key).expect("a curve"));
    (numbers(fx().get("grid").expect("the grid")), get("meas"), get("target"))
}

/// Make an EQ's settings from these settings of yours (JSON), as a run cleans them (settings.with_auto).
fn settings(user: &str) -> Value {
    eqset::settings::with_auto(&base::pyjson::loads(user).expect("JSON"))
}

/// A run of these settings on the sample's curves: its answer and every progress line it said.
fn sample_run(cfg: &Value, threads: usize, stop: &AtomicBool) -> (Result<Run, RunError>, Vec<Progress>) {
    let (f, meas, target) = sample();
    let said = Mutex::new(Vec::new());
    let curves = RunCurves { f: &f, meas: &meas, target: &target };
    let got = run(cfg, curves, Method::Best, threads, stop, &|p: &Progress| {
        said.lock().unwrap_or_else(|e| e.into_inner()).push(p.clone());
    });
    (got, said.into_inner().unwrap_or_else(|e| e.into_inner()))
}

fn steps_of(r: &RunResult, step: f64) -> bool {
    r.filters.iter().all(|f| ((f.gain / step).round() * step - f.gain).abs() < 1e-9)
}

fn number(v: &Value) -> f64 {
    eqset::py::as_f64(v).unwrap_or(f64::NAN)
}

#[test]
fn fixed_bands() {
    // (Best fit's fixed-band layouts: gains only, in the sliders' steps and range; your own bands too)
    let mut c = checks();
    for lay in ["graphic_10", "spotify", "bands"] {
        let cfg = settings(&format!(
            r#"{{"mode": "best_fit", "best_fit": {{"layout": "{lay}", "bands": {{"freqs": [100, 1000, 5000], "q": 1,
                "step": 0.5, "gain_min": -6, "gain_max": 6}}}}}}"#
        ));
        let (got, _) = sample_run(&cfg, 1, &AtomicBool::new(false));
        let run = got.expect("the run");
        let picked = &run.results[run.pick];
        let (want, q) = eqset::layouts::bands(cfg.get("best_fit").expect("best_fit"), None).expect("the bands");
        let fl = &picked.filters;
        c.check(
            &format!("methods: Best fit, fixed bands ({lay}): its bands, only the gains, in 0.5 dB steps within ±6 dB"),
            fl.iter().map(|f| f.freq).collect::<Vec<_>>() == want
                && fl.iter().all(|f| f.q == q && f.kind == "PK" && (-6.0..=6.0).contains(&f.gain))
                && steps_of(picked, 0.5),
            fl,
        );
    }
}

/// FxSound, every band count fitted in a run, with no setting for the counts (the owner decided this).
fn fxsound(pick: &str) -> Value {
    settings(&format!(
        r#"{{"mode": "best_fit", "auto": {{"enabled": false}}, "scoring": {{"pick": "{pick}"}},
            "best_fit": {{"layout": "app:fxsound"}}}}"#
    ))
}

fn fx_bands(n: usize) -> (Vec<f64>, f64) {
    let bf = base::pyjson::loads(r#"{"layout": "app:fxsound"}"#).expect("JSON");
    eqset::layouts::bands(&bf, Some(n)).expect("FxSound's bands")
}

#[test]
fn one_result_for_each_band_count() {
    let mut c = checks();
    let (got, said) = sample_run(&fxsound("audible"), 1, &AtomicBool::new(false));
    let rs = got.expect("the run").results;
    let counts = [5, 10, 15, 20, 31];
    let rows: Vec<_> = rs.iter().map(|r| (r.rows, r.n_filters, r.engine, r.layout.as_str().unwrap_or(""))).collect();
    c.check(
        "methods: Best fit, FxSound: 5 results with 5, 10, 15, 20 and 31 bands",
        rows == counts.map(|n| (n, n, Engine::Graphic, "app:fxsound")),
        &rows,
    );
    c.check(
        "methods: Best fit, FxSound: each result at the frequencies and the Q of its band count",
        rs.iter().all(|r| {
            let (freqs, q) = fx_bands(r.rows);
            r.filters.iter().map(|f| f.freq).collect::<Vec<_>>() == freqs
                && number(&r.q_min) == q
                && number(&r.q_max) == q
                && r.filters.iter().all(|f| f.q == q && f.kind == "PK")
        }),
        &rs.iter().map(|r| (r.rows, r.q_max.clone())).collect::<Vec<_>>(),
    );
    c.check(
        "methods: Best fit, FxSound: gains in 1 dB steps within ±12 dB, each result scored",
        rs.iter().all(|r| {
            r.filters.iter().all(|f| (-12.0..=12.0).contains(&f.gain) && f.gain == f.gain.round())
                && r.rms > 0.0
                && r.eq.len() == sample().0.len()
                && r.ear_at.is_some()
                && (number(&r.gain_min), number(&r.gain_max), r.step) == (-12.0, 12.0, Some(1.0))
        }),
        &rs.iter().map(|r| r.filters.iter().map(|f| f.gain).collect::<Vec<_>>()).collect::<Vec<_>>(),
    );
    let calls: Vec<(usize, usize)> = said.iter().map(|p| (p.done, p.total)).collect();
    c.check(
        "methods: Best fit, FxSound: the progress counts the band counts",
        calls == (0..=5).map(|i| (i, 5)).collect::<Vec<_>>(),
        &calls,
    );
}

#[test]
fn band_counts_stop_when_cancelled() {
    // (told to stop before the run: no band count is fitted; told while saying the second count: that fit stops)
    let mut c = checks();
    let cfg = fxsound("audible");
    let (at_once, said_at_once) = sample_run(&cfg, 1, &AtomicBool::new(true));
    let (f, meas, target) = sample();
    let later = AtomicBool::new(false);
    let calls = Mutex::new(Vec::new());
    let after_one = run(&cfg, RunCurves { f: &f, meas: &meas, target: &target }, Method::Best, 1, &later, &|p| {
        calls.lock().unwrap_or_else(|e| e.into_inner()).push(p.done);
        if p.done == 1 {
            later.store(true, Ordering::SeqCst);
        }
    });
    let calls = calls.into_inner().unwrap_or_else(|e| e.into_inner());
    c.check(
        "methods: Best fit, FxSound: a run that is cancelled stops between two band counts (engines.Cancelled)",
        at_once == Err(RunError::Canceled)
            && said_at_once.is_empty()
            && after_one == Err(RunError::Canceled)
            && calls == [0, 1],
        &(at_once.err(), after_one.err(), calls),
    );
}

#[test]
fn layout_without_counts_is_one_result() {
    let mut c = checks();
    let cfg = settings(r#"{"mode": "best_fit", "best_fit": {"layout": "graphic_10"}}"#);
    let (got, said) = sample_run(&cfg, 1, &AtomicBool::new(false));
    let rs = got.expect("the run").results;
    let want = eqset::layouts::bands(cfg.get("best_fit").expect("best_fit"), None).expect("the bands").0;
    let calls: Vec<(usize, usize)> = said.iter().map(|p| (p.done, p.total)).collect();
    c.check(
        "methods: Best fit, a graphic layout without band counts: one result",
        rs.len() == 1
            && rs[0].rows == 10
            && rs[0].filters.iter().map(|f| f.freq).collect::<Vec<_>>() == want
            && calls == [(0, 1), (1, 1)],
        &(rs.len(), calls),
    );
}

/// np.geomspace(20, 20000, n).
fn geomspace(n: usize) -> Vec<f64> {
    let (a, b) = (20f64.log10(), 20000f64.log10());
    let mut f: Vec<f64> = (0..n).map(|i| 10f64.powf(a + (b - a) * i as f64 / (n - 1) as f64)).collect();
    (f[0], f[n - 1]) = (20.0, 20000.0);
    f
}

#[test]
fn pick_target_first() {
    // (pick itself: the target first; out of reach, the simplest that sounds the same as the closest)
    let mut c = checks();
    let f = geomspace(400);
    let band = [20.0, 10000.0];
    let zeros = vec![0.0; f.len()];
    let bump = |db: f64, at: f64| -> Vec<f64> {
        f.iter().map(|&x| db * (-0.5 * ((x / at).log2() / 0.5).powi(2)).exp()).collect()
    };
    let res = |i: usize, n: usize, eq: Vec<f64>| {
        let (ear, ear_at) = ear_error(&f, &eq, band);
        RunResult {
            id: i,
            rows: n,
            n_filters: n,
            max_q: Value::Int(1),
            max_boost: 1.0,
            rms: rms_error(&f, &eq, &zeros, band).expect("a range with points"),
            ear,
            ear_at,
            eq,
            ..RunResult::default()
        }
    };
    let sc = base::pyjson::loads(
        r#"{"pick": "audible", "ear_db": 0.25, "tolerance_db": 0.1, "priority": ["n_filters", "max_q", "max_boost"]}"#,
    )
    .expect("JSON");
    let plus = |v: Vec<f64>, by: f64| v.iter().map(|x| x + by).collect::<Vec<f64>>();
    let near = [res(0, 3, bump(0.6, 1000.0)), res(1, 5, plus(bump(0.1, 1000.0), 0.4)), res(2, 8, zeros.clone())];
    let far = [res(0, 3, bump(1.0, 5000.0)), res(1, 5, bump(0.95, 1000.0)), res(2, 8, bump(0.8, 1000.0))];
    let (a, _, a_case) = pick(&near, &sc, Some((&f, band)));
    let (b, _, b_case) = pick(&far, &sc, Some((&f, band)));
    let above: Vec<f64> = f.iter().map(|&x| if x > 10000.0 { 3.0 } else { 0.0 }).collect();
    let high = ear_error(&f, &above, band).0;
    c.check(
        "pick: the target first (a level offset isn't a difference); out of reach, the simplest close to the closest; \
         the ear error only within the scored range",
        (near[a].id, a_case, far[b].id, b_case) == (1, Some(PickCase::Target), 1, Some(PickCase::Best)) && high < 0.05,
        &(near[a].id, a_case, far[b].id, b_case, high),
    );
}

/// The text of a file of the app's samples.
fn sample_text(parts: &[&str]) -> String {
    let path = parts.iter().fold(testkit::samples(), |p, part| p.join(part));
    curves::read_curve_file(&std::fs::read(&path).expect("a sample file")).expect("a curve file")
}

#[test]
fn absurd_db_values_said() {
    let mut c = checks();
    let huge: String = (0..80)
        .map(|i| format!("{:.2}\t{}\n", 20.0 * 1.1f64.powf(i as f64), if i == 40 { 900000 } else { 80 }))
        .collect();
    let target = sample_text(&["targets", testkit::SAMPLE_TARGET]);
    let got = curves::load_curves(&curves::Site::default(), &curves::TargetAdjust::default(), &[&huge], &target)
        .map(|_| ())
        .map_err(|e| e.to_string());
    c.check(
        "curves: absurd dB values give a clear message",
        got == Err("Invalid measurement data. Check that the file contains valid frequency/dB pairs.".to_owned()),
        &got,
    );
}

#[test]
fn curves_loaded_averaged_finite() {
    // (the sample target and the sample device's 10 seatings, loaded as a run loads them)
    let mut c = checks();
    let folder = testkit::samples().join("measurements").join(testkit::SAMPLE_DEVICE);
    let mut names: Vec<String> = std::fs::read_dir(&folder)
        .expect("the sample device's folder")
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.to_lowercase().ends_with(".txt") || n.to_lowercase().ends_with(".csv"))
        .collect();
    names.sort();
    let texts: Vec<String> =
        names.iter().map(|n| sample_text(&["measurements", testkit::SAMPLE_DEVICE, n.as_str()])).collect();
    let refs: Vec<&str> = texts.iter().map(String::as_str).collect();
    let target = sample_text(&["targets", testkit::SAMPLE_TARGET]);
    let got = curves::load_curves(&curves::Site::default(), &curves::TargetAdjust::default(), &refs, &target);
    let finite = got.as_ref().is_ok_and(|cv| {
        [&cv.f, &cv.meas, &cv.target].iter().all(|a| a.iter().all(|v| v.is_finite()))
            && cv.channels.len() == names.len()
    });
    c.check("curves: loaded, averaged, finite", finite && names.len() == 10, &(names.len(), got.err()));
}

#[test]
fn fxsound_band_counts_one_run() {
    let mut c = checks();
    for pick_word in ["audible", "lowest"] {
        let cfg = fxsound(pick_word);
        let (got, said) = sample_run(&cfg, 1, &AtomicBool::new(false));
        let out = got.expect("the run");
        let rs = &out.results;
        let rows: Vec<_> = rs.iter().map(|r| (r.id, r.rows, r.engine)).collect();
        c.check(
            &format!("FxSound: a run with its 5 band counts gives 5 results in the order of the counts ({pick_word})"),
            rows == [5, 10, 15, 20, 31].iter().enumerate().map(|(i, &n)| (i, n, Engine::Graphic)).collect::<Vec<_>>()
                && rs.iter().all(|r| r.summary().get("mode") == Some(&Value::from("best_fit"))),
            &rows,
        );
        let (f, _, _) = sample();
        let (chosen, best, case) = pick(rs, cfg.get("scoring").expect("scoring"), Some((&f, [20.0, 10000.0])));
        let least = rs.iter().map(|r| r.rms).fold(f64::INFINITY, f64::min);
        c.check(
            &format!(
                "FxSound: the result of the run is the one that Best result selects among the 5, by the rule of every \
                 layout ({pick_word})"
            ),
            out.pick == rs[chosen].id
                && out.best == rs[best].id
                && out.pick_case == case
                && rs[out.best].rms == least
                && (pick_word != "lowest" || out.pick == out.best)
                && (pick_word != "audible" || case.is_some()),
            &(rs[out.pick].rows, rs[out.best].rows, case),
        );
        let message = "Best fit: adjusting band gains (FxSound)";
        let calls: Vec<(usize, usize, &str)> = said.iter().map(|p| (p.done, p.total, p.message.as_str())).collect();
        c.check(
            &format!(
                "FxSound: the progress counts the band counts, with the message of every graphic EQ ({pick_word})"
            ),
            calls == (0..=5).map(|i| (i, 5, message)).collect::<Vec<_>>(),
            &calls,
        );
    }
}

/// These settings of yours with one penalty for filters that fight (no setting takes it since 1.7.16).
fn one_penalty(user: &str) -> Value {
    let mut cfg = settings(user);
    eqset::py::set_path(&mut cfg, "best_fit.fight_penalty", Value::List(vec![Value::Float(0.01)]));
    cfg
}

#[test]
fn growing_every_count_a_result() {
    // (every count a result, closer with more filters; the progress counts the filters added)
    let mut c = checks();
    let cfg = one_penalty(
        r#"{"mode": "best_fit", "auto": {"enabled": false}, "scoring": {"pick": "lowest"}, "best_fit": {
            "filter_counts": [1, 2, 3, 4, 5, 6], "gain_max": [6], "q_max": [3], "low_shelf": false,
            "high_shelf": false}}"#,
    );
    let (got, said) = sample_run(&cfg, testkit::max_workers(), &AtomicBool::new(false));
    let mut rs = got.expect("the run").results;
    rs.sort_by_key(|r| r.rows);
    let grew = said.iter().any(|p| p.message.starts_with("Best fit (adding filters): "));
    let last = said.last().map(|p| (p.done, p.total));
    c.check(
        "Best fit, growing: every count is a result, each closer than the first; the progress counts the filters added",
        rs.iter().map(|r| r.rows).collect::<Vec<_>>() == [1, 2, 3, 4, 5, 6]
            && rs.iter().all(|r| r.filters.len() <= r.rows)
            && rs[5].rms < rs[0].rms
            && grew
            && last == Some((6, 6)),
        &(rs.iter().map(|r| (r.rows, r.rms)).collect::<Vec<_>>(), last),
    );
}

#[test]
fn audible_pick_where_growing_stops() {
    // (the audible pick: the fewest filters that sound the same as the target; the growing stops there)
    let mut c = checks();
    let counts: Vec<String> = (1..=32).map(|n| n.to_string()).collect();
    let cfg = settings(&format!(
        r#"{{"mode": "best_fit", "auto": {{"enabled": false}}, "best_fit": {{"filter_counts": [{}],
            "gain_max": [6, 9], "q_max": [3, 5]}}}}"#,
        counts.join(", ")
    ));
    let started = Instant::now();
    let (got, _) = sample_run(&cfg, testkit::max_workers(), &AtomicBool::new(false));
    let out = got.expect("the run");
    let p = &out.results[out.pick];
    let lim = 0.25;
    let fewer: Vec<usize> = out
        .results
        .iter()
        .filter(|r| r.ear <= lim && (r.n_filters, r.rows) < (p.n_filters, p.rows))
        .map(|r| r.id)
        .collect();
    let most = out.results.iter().map(|r| r.rows).max().unwrap_or(0);
    c.check(
        "pick: the fewest filters that sound the same as the target (ear error within 0.25 dB); growing stops there",
        out.pick_case == Some(PickCase::Target) && p.ear <= lim && fewer.is_empty() && most < 32 && p.ear_at.is_some(),
        &(out.pick_case, p.n_filters, p.ear, started.elapsed(), fewer),
    );
}

const NO_DATA: &str = "Frequency range ({}–{} Hz) has no curve data (curves cover 20 Hz–20 kHz). Adjust the range.";
const NARROW: &str = "Frequency range ({}–{} Hz) is too narrow and needs at least 2 curve points. Widen the range.";

fn said_of(form: &str, a: &str, b: &str) -> Option<String> {
    Some(form.replacen("{}", a, 1).replacen("{}", b, 1))
}

#[test]
fn scored_range_message_fits_its_cause() {
    // (a range between two points of the curves, inside 20 Hz-20 kHz, said "has no curve data (curves cover 20
    // Hz-20 kHz)": that hint does not explain it. The curves have points at 19,897 and 20,186 Hz and none between)
    let mut c = checks();
    let (f, meas, target) = sample();
    let one = [f[100] - 0.01, f[100] + 0.01];
    let said = |band: [f64; 2]| (band_problem(&f, band), rms_error(&f, &meas, &target, band).err());
    let g = eqset::py::fmt_g;
    let between = said([19900.0, 19950.0]);
    let one_point = said(one);
    let narrow_between = said_of(NARROW, "19900", "19950");
    let narrow_one = said_of(NARROW, &g(one[0]), &g(one[1]));
    c.check(
        "scoring: a range inside the curves with no point or 1 point is too narrow, to the check before a run and to \
         the score alike",
        between == (narrow_between.clone(), narrow_between) && one_point == (narrow_one.clone(), narrow_one),
        &(between, one_point),
    );
    let (above, below) = (said([30000.0, 40000.0]), said([5.0, 10.0]));
    let (no_above, no_below) = (said_of(NO_DATA, "30000", "40000"), said_of(NO_DATA, "5", "10"));
    c.check(
        "scoring: a range outside the curves has no curve data, to the check before a run and to the score alike",
        above == (no_above.clone(), no_above) && below == (no_below.clone(), no_below),
        &(above, below),
    );
    let good = said([20.0, 10000.0]);
    c.check("scoring: a range with 2 or more points of the curves is accepted", good == (None, None), &good);
}

#[test]
fn fit_range_in_the_wrong_order_said_first() {
    // (Fit from 10005 with Fit up to 10000 gave the message of a range with no curve points: that check ran before
    // the one of minimum and maximum)
    let mut c = checks();
    let mut cfg = settings(r#"{"mode": "best_fit"}"#);
    eqset::py::set_path(&mut cfg, "scoring.band_hz", Value::List(vec![Value::Int(10005), Value::Int(10000)]));
    let said = check_run(&cfg, &sample().0);
    c.check(
        "runs: Fit from larger than Fit up to gives the message of minimum and maximum, not one of the curve points",
        said == Err("Fit range: minimum (10005) must be less than maximum (10000)".to_owned()),
        &said,
    );
}

#[test]
fn a_run_refuses_a_fit_range_with_no_curve_points() {
    // (the check before a run says so in the range's own words: without it the method failed deep inside)
    let mut c = checks();
    let mut cfg = settings(r#"{"mode": "best_fit"}"#);
    eqset::py::set_path(&mut cfg, "scoring.band_hz", Value::List(vec![Value::Int(19900), Value::Int(19950)]));
    let said = check_run(&cfg, &sample().0);
    let (whole, _) = sample_run(&cfg, 1, &AtomicBool::new(false));
    let narrow = said_of(NARROW, "19900", "19950").expect("words");
    c.check(
        "runs: a fit range between two points of the curves is refused before the run, as too narrow",
        said == Err(narrow.clone()) && whole == Err(RunError::Refused(narrow)),
        &said,
    );
}

// ---------------------------------------------------------------- the run's own checks

/// The sample's widest limits grown to 32 filters by 8 tasks: a long run.
fn long_run() -> Value {
    let counts: Vec<String> = (1..=32).map(|n| n.to_string()).collect();
    settings(&format!(
        r#"{{"mode": "best_fit", "auto": {{"enabled": false}}, "scoring": {{"pick": "lowest"}},
            "best_fit": {{"filter_counts": [{}], "gain_max": [9, 12], "q_max": [4, 6]}}}}"#,
        counts.join(", ")
    ))
}

/// The sample pair's automatic settings as the Python app recorded them (fit.json): 36 tasks, a low shelf in each.
fn sample_auto() -> &'static Value {
    let name = format!("auto | {} | {}", testkit::SAMPLE_DEVICE, testkit::SAMPLE_TARGET);
    let runs = fx().get("runs").and_then(Value::as_list).expect("fit.json's runs");
    let rec = runs.iter().find(|r| r.get("name").and_then(Value::as_str) == Some(name.as_str()));
    rec.and_then(|r| r.get("settings")).expect("the sample pair's automatic run in fit.json")
}

#[test]
fn cancel_ends_a_run_within_100_ms() {
    // (BE-RUN-05: Rust's threads can't be ended as Python ended its worker processes, so every fit reads the flag at
    // each least-squares step, and the app's method's rounding finish at each pass; told to stop once the run has
    // fitted a count, the run ends at once, saying Canceled. The app's method and 1.7.17's)
    let mut c = checks();
    let (f, meas, target) = sample();
    let cancelled = |cfg: &Value, method: Method, threads: usize| {
        let stop = AtomicBool::new(false);
        let asked: Mutex<Option<Instant>> = Mutex::new(None);
        let got = run(cfg, RunCurves { f: &f, meas: &meas, target: &target }, method, threads, &stop, &|p| {
            if p.done >= 1 {
                stop.store(true, Ordering::SeqCst);
                asked.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(Instant::now);
            }
        });
        let took = asked.into_inner().unwrap_or_else(|e| e.into_inner()).map(|at| at.elapsed());
        (got.err(), took)
    };
    let ok = |(got, took): &(Option<RunError>, Option<std::time::Duration>)| {
        *got == Some(RunError::Canceled) && took.is_some_and(|t| t < testkit::seconds(0.1))
    };
    let workers = testkit::max_workers();
    let (best, scipy) = (cancelled(&long_run(), Method::Best, workers), cancelled(&long_run(), Method::Scipy, workers));
    c.check(
        "a run asked to stop (Cancel) ends within 100 ms, with no results, and its line says Canceled",
        ok(&best) && ok(&scipy) && RunError::Canceled.to_string() == "Canceled",
        &(best, scipy),
    );
    // (the tasks not started yet when Cancel comes begin no work: 'CPU cores' at 1, or the default on a 2-core PC,
    // runs the sample pair's 36 automatic tasks one after another)
    let (best, scipy) = (cancelled(sample_auto(), Method::Best, 1), cancelled(sample_auto(), Method::Scipy, 1));
    c.check(
        "a run of many tasks on one thread asked to stop (Cancel) ends within 100 ms: the tasks still to come don't start",
        ok(&best) && ok(&scipy),
        &(best, scipy),
    );
}

#[test]
fn one_thread_is_repeatable() {
    // (I6 q4: with several threads which counts a growing run makes depends on timing; with one it is the same
    // every time, so the tests and the fixtures use one. Here 4 tasks with the filters only up to 200 Hz each stop
    // where more filters stopped helping)
    let mut c = checks();
    let counts: Vec<String> = (1..=16).map(|n| n.to_string()).collect();
    let cfg = settings(&format!(
        r#"{{"mode": "best_fit", "auto": {{"enabled": false}}, "best_fit": {{"filter_counts": [{}],
            "freq_range": [20, 200], "gain_max": [6, 9], "q_max": [2]}}}}"#,
        counts.join(", ")
    ));
    let summaries = || {
        let (got, said) = sample_run(&cfg, 1, &AtomicBool::new(false));
        let run = got.expect("the run");
        (run.results.iter().map(RunResult::summary).collect::<Vec<_>>(), run.pick, said)
    };
    let (first, second) = (summaries(), summaries());
    c.check(
        "a growing run on one thread makes the same results, pick and progress every time",
        first == second && !first.0.is_empty(),
        &(first.0.len(), second.0.len(), first.1, second.1),
    );
}

#[test]
fn threads_from_the_cpu_cores_setting() {
    // (BE-RUN-09; I6 q9: threads share the curves, so 1.7.17's cap of free memory per worker process and Windows' 61
    // go)
    let mut c = checks();
    let cores = |n: i64| settings(&format!(r#"{{"performance": {{"cores": {n}}}}}"#));
    let got = [
        threads_of(&cores(0), 16, None),
        threads_of(&cores(0), 1, None),
        threads_of(&cores(3), 16, None),
        threads_of(&cores(0), 16, Some("2")),
        threads_of(&cores(3), 16, Some("8")),
        threads_of(&cores(0), 96, Some("")),
        threads_of(&cores(0), 16, Some("0")),
        threads_of(&cores(0), 16, Some(" 2")),
        threads_of(&cores(0), 80, None),
    ];
    c.check(
        "runs: the threads of a run are the CPU cores setting (0: all of the PC's but one, at least 1), at most \
         AUTOEQSTUDIO_MAX_WORKERS when it is a number above 0, with no cap of 61",
        got == [15, 1, 3, 2, 3, 95, 15, 15, 79],
        &got,
    );
}

#[test]
fn a_result_as_the_page_gets_it() {
    // (pipeline.result_summary: its keys in order, a fixed band's frequency as an int when whole, the Q as the
    // layout's table writes it)
    let mut c = checks();
    let r = RunResult {
        engine: Engine::Graphic,
        rows: 2,
        gain_min: Value::Float(-12.0),
        gain_max: Value::Float(12.0),
        q_min: Value::Int(1),
        q_max: Value::Int(1),
        layout: Value::from("graphic_10"),
        step: Some(0.5),
        filters: vec![Filter::new("PK", 62.5, 1.5, 1.0), Filter::new("PK", 250.0, -0.5, 1.0)],
        max_q: Value::Int(1),
        ..RunResult::default()
    };
    let text = base::pyjson::dumps(&r.summary(), &base::pyjson::Style::default());
    c.check(
        "a fixed-band result as the page gets it: its keys in 1.7.17's order, a whole frequency and the table's Q as ints",
        text == "{\"id\": 0, \"mode\": \"best_fit\", \"engine\": \"graphic\", \"rows\": 2, \"gain_min\": -12.0, \
                 \"gain_max\": 12.0, \"q_min\": 1, \"q_max\": 1, \"layout\": \"graphic_10\", \"step\": 0.5, \
                 \"filters\": [{\"type\": \"PK\", \"freq\": 62.5, \"gain\": 1.5, \"q\": 1}, {\"type\": \"PK\", \
                 \"freq\": 250, \"gain\": -0.5, \"q\": 1}], \"preamp\": 0.0, \"rms\": 0.0, \"n_filters\": 0, \
                 \"max_q\": 1, \"max_boost\": 0.0, \"ear\": 0.0, \"ear_at\": null}",
        &text,
    );
}

#[test]
fn a_band_past_the_sample_rate_is_left_out() {
    // (BE-APP-03: a band at or above 0.49 × the sample rate can't be made: at 44.1 kHz, 21.7 kHz is past 21,609 Hz)
    let mut c = checks();
    let (f, meas, target) = sample();
    let loaded = curves::Curves { f, meas, target, channels: Vec::new(), p_norm: 0.0, t_norm: 0.0, n_files: 1 };
    let mut cfg = settings(r#"{"mode": "best_fit", "eq_app": "other_bands", "site": {"sample_rate": 44100}}"#);
    let bands = Value::List([100, 1000, 21700].map(Value::Int).to_vec());
    eqset::py::set_path(&mut cfg, "best_fit.bands.freqs", bands);
    let got = run(&cfg, RunCurves::of(&loaded), Method::Best, 1, &AtomicBool::new(false), &|_| {});
    let kept =
        got.as_ref().map(|r| (r.results[0].rows, r.results[0].filters.iter().map(|f| f.freq).collect::<Vec<_>>()));
    c.check(
        "fixed bands: a band at or above 0.49 × the sample rate is left out (21.7 kHz at 44.1 kHz)",
        kept == Ok((2, vec![100.0, 1000.0])),
        &kept,
    );
}
