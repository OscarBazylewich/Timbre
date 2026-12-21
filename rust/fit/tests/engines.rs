//! Best fit's maths (tests\eq\test_engines.py's and test_layouts.py's checks of the fit, ported; each keeps its
//! Python name): a filter's own response against known values and the textbook curve, split filters merged within
//! the gain limit, a shelf's Q, the fits counted, a failed fit stopping the others, a fall-off at 20 kHz followed, a
//! device's limits kept. Then the fit's own checks: every count a result, a start with no room passed over, no
//! frequency in the scored range, a stop read at every step, a task's end told also when it fails or stops, the fast
//! method.
//!
//! The curves are the app's sample target and device as Calculate loads them (fit.json's curves, recorded from
//! python-final). Fits run on testkit::max_workers() threads.

use std::cell::Cell;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

use base::pyjson::Value;
use curves::Filter;
use fit::{
    Every, FitData, FitError, Kind, Method, Penalties, Shelves, Task, Watch, eq_gain, fit_count, grow, grow_all,
    params_to_filters, shelf_q, tasks,
};
use testkit::checks;

/// The app's sample rate.
const FS: f64 = 48000.0;

fn fx() -> &'static Value {
    testkit::fixture(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures").join("fit.json"))
}

fn get<'a>(v: &'a Value, key: &str) -> &'a Value {
    v.get(key).unwrap_or_else(|| panic!("no {key}"))
}

fn numbers(v: &Value) -> Vec<f64> {
    v.as_list().expect("a list").iter().map(|x| x.as_f64().expect("a number")).collect()
}

/// The grid and the app's sample curves (the sample device against the sample target): f, meas, target.
fn sample() -> (Vec<f64>, Vec<f64>, Vec<f64>) {
    let name = format!("{} | {}", testkit::SAMPLE_DEVICE, testkit::SAMPLE_TARGET);
    let c = fx().get("curves").and_then(|c| c.get(&name)).expect("the sample's curves in fit.json");
    (numbers(get(fx(), "grid")), numbers(get(c, "meas")), numbers(get(c, "target")))
}

fn penalties(bf: &Value) -> Penalties {
    let number = |key: &str| get(bf, key).as_f64().expect("a number");
    Penalties { gain: number("gain_penalty"), treble_guard: number("treble_guard") }
}

/// Make an EQ's settings from these settings of yours, as a run cleans them (settings.with_auto).
fn settings(user: Value) -> Value {
    eqset::settings::with_auto(&user)
}

/// A settings object from JSON text.
fn json(text: &str) -> Value {
    base::pyjson::loads(text).expect("JSON")
}

/// The app's own response (eq_gain at the app's sample rate) of one +6 dB filter at 1 kHz, as the app writes filters
/// ("PK" with Q 1; the shelves with AutoEq's Q 0.7), in dB at each frequency, to 3 places.
fn one_filter(kind: &str, at: &[f64]) -> Vec<f64> {
    let q = if kind == "PK" { 1.0 } else { 0.7 };
    eq_gain(at, &[Filter::new(kind, 1000.0, 6.0, q)], FS).iter().map(|g| (g * 1000.0).round() / 1000.0).collect()
}

fn near(got: &[f64], want: &[f64], within: f64) -> bool {
    got.len() == want.len() && got.iter().zip(want).all(|(g, w)| (g - w).abs() <= within)
}

#[test]
fn a_filters_own_response_against_known_values() {
    // (every other check compares filters with filters, so a mistake in the formula itself would show only by luck:
    // known values instead, a peak gives exactly its gain at its own frequency, and a shelf its whole gain far on its
    // side, half of it at its own frequency and nothing far on the other side)
    let mut c = checks();
    let got = one_filter("PK", &[1000.0, 10.0]);
    c.check(
        "filters: a +6 dB peaking filter at 1 kHz (Q 1) gives +6.0 dB at 1 kHz and about 0 dB two decades below (10 \
         Hz), at the app's sample rate",
        near(&got, &[6.0, 0.0], 0.05),
        &got,
    );
    let got = one_filter("LSQ", &[10.0, 1000.0, 20000.0]);
    c.check(
        "filters: a +6 dB low shelf at 1 kHz (Q 0.7) gives about +6 dB far below it (10 Hz), +3 dB at 1 kHz and about \
         0 dB far above it (20 kHz)",
        near(&got, &[6.0, 3.0, 0.0], 0.05),
        &got,
    );
    let got = one_filter("HSQ", &[10.0, 1000.0, 20000.0]);
    c.check(
        "filters: a +6 dB high shelf at 1 kHz (Q 0.7) gives about 0 dB far below it (10 Hz), +3 dB at 1 kHz and about \
         +6 dB far above it (20 kHz)",
        near(&got, &[0.0, 3.0, 6.0], 0.05),
        &got,
    );
}

/// The textbook curve of a filter (the analog prototypes of Robert Bristow-Johnson's "Audio EQ Cookbook", which the
/// app's filters follow), worked out here on its own, in dB: |H(jΩ)|² as the ratio of |numerator|² and
/// |denominator|², Ω = f / f0.
fn cookbook_db(kind: &str, f: f64, f0: f64, gain: f64, q: f64) -> f64 {
    let a = 10f64.powf(gain / 40.0);
    let w = f / f0;
    let size = |re: f64, im: f64| re * re + im * im;
    let (num, den) = match kind {
        "PK" => (size(1.0 - w * w, w * a / q), size(1.0 - w * w, w / (a * q))),
        "LSQ" => {
            let k = w * a.sqrt() / q;
            (a * a * size(a - w * w, k), size(1.0 - a * w * w, k))
        }
        _ => {
            let k = w * a.sqrt() / q;
            (a * a * size(1.0 - a * w * w, k), size(a - w * w, k))
        }
    };
    10.0 * (num / den).log10()
}

#[test]
fn filter_widths_match_the_textbook() {
    // (the known values can't see a filter's width: at a peak's own frequency and at a shelf's middle and far ends
    // every Q gives the same answer. Off the centre the width shows: a filter of the wrong width is off by 1.5 dB or
    // more there, while the app's digital filter stays within 0.02 dB of the textbook's analog curve up to 2 kHz)
    let mut c = checks();
    let at = [250.0, 500.0, 707.0, 1414.0, 2000.0];
    let mut worst = Vec::new();
    for (kind, q) in [("PK", 0.5), ("PK", 1.0), ("PK", 4.0), ("LSQ", 0.7), ("LSQ", 2.0), ("HSQ", 0.7), ("HSQ", 2.0)] {
        let got = eq_gain(&at, &[Filter::new(kind, 1000.0, 6.0, q)], FS);
        let off = got.iter().zip(at).map(|(g, f)| (g - cookbook_db(kind, f, 1000.0, 6.0, q)).abs()).fold(0.0, f64::max);
        worst.push((kind, q, (off * 1e4).round() / 1e4));
    }
    c.check(
        "filters: peaking filters and shelves of several widths (Q 0.5 to 4) at 1 kHz follow the textbook curve within \
         0.05 dB from 250 Hz to 2 kHz, at the app's sample rate (a filter of the wrong width is off by 1.5 dB or more \
         there)",
        worst.iter().all(|(_, _, d)| *d <= 0.05),
        &worst,
    );
}

#[test]
fn split_filters_merged_within_the_gain_limit() {
    // (two filters at one spot are merged only while the sum keeps within the gain limits: a +3 dB device got +6)
    let mut c = checks();
    let two = [3000f64.log10(), 3.0, 2f64.ln(), 3010f64.log10(), 3.0, 2.02f64.ln()];
    let (lb, ub) = ([1.0, -12.0, -3.0, 1.0, -12.0, -3.0], [5.0, 3.0, 3.0, 5.0, 3.0, 3.0]);
    let wider = [5.0, 9.0, 3.0, 5.0, 9.0, 3.0];
    let kinds = [Kind::Peak, Kind::Peak];
    let gains = |f: Vec<Filter>| f.iter().map(|f| f.gain).collect::<Vec<_>>();
    let kept_two = gains(params_to_filters(&kinds, &two, Some(&lb), Some(&ub)));
    let merged = gains(params_to_filters(&kinds, &two, Some(&lb), Some(&wider)));
    c.check(
        "fits: split filters merged only within the gain limit (two +3 dB stay two at a +3 dB limit)",
        kept_two == [3.0, 3.0] && merged == [6.0],
        &(kept_two, merged),
    );
}

#[test]
fn shelf_q_within_the_apps() {
    let mut c = checks();
    c.check(
        "best fit: a shelf's Q stays within the EQ app's (0.5-6 took shelves at 0.44), AutoEq's 0.4-0.7 otherwise",
        shelf_q(0.5, 6.0) == (0.5, 0.7) && shelf_q(0.18, 6.0) == (0.4, 0.7) && shelf_q(1.0, 6.0).0 == 1.0,
        &(shelf_q(0.5, 6.0), shelf_q(0.18, 6.0), shelf_q(1.0, 6.0)),
    );
}

#[test]
fn fits_counted_growing() {
    // (test_engines.py's check also counted the build that fitted each count on its own: not ported, T6)
    let mut c = checks();
    let mut bf = get(
        &settings(json(r#"{"best_fit": {"filter_counts": [4, 6], "gain_max": [6, 9], "q_max": [2, 3]}}"#)),
        "best_fit",
    )
    .clone();
    let set = |bf: &mut Value, penalties: Vec<f64>| {
        if let Value::Dict(d) = bf {
            d.insert("fight_penalty".to_owned(), Value::List(penalties.into_iter().map(Value::Float).collect()));
        }
    };
    set(&mut bf, vec![0.01]);
    let one = fit_count(&bf);
    set(&mut bf, vec![0.003, 0.01]);
    let two = fit_count(&bf);
    c.check(
        "fits: growing (the app's way, with no setting for it), one per limit; two penalties, twice the fits",
        (one, two) == (4, 8) && tasks(&bf).len() == 8,
        &(one, two),
    );
}

/// A task's watch that ends it with a panic before its 3rd count, as a fit that fails.
struct Breaks;

impl Watch for Breaks {
    fn go_on(&mut self, n: usize) -> bool {
        assert!(n < 3, "broken fit");
        true
    }
}

/// A task's watch: one that breaks, or one that lets its task make every count.
enum Either {
    Breaks(Breaks),
    Every(Every),
}

impl Watch for Either {
    fn go_on(&mut self, n: usize) -> bool {
        match self {
            Either::Breaks(w) => w.go_on(n),
            Either::Every(w) => w.go_on(n),
        }
    }
}

/// A task of the sample's widest limits, grown to `top` filters.
fn sample_task(top: usize, fight: f64) -> Task {
    Task {
        counts: (1..=top).collect(),
        freq_low: 20.0,
        freq_high: 16000.0,
        gain_min: -12.0,
        gain_max: 12.0,
        q_min: 0.5,
        q_max: 5.0,
        shelves: Shelves { low: false, high: false, low_freq: [20.0, 400.0], high_freq: [1000.0, 16000.0] },
        fight,
        seed: 0,
    }
}

fn sample_data(band: [f64; 2]) -> FitData {
    let (f, meas, target) = sample();
    FitData::new(&f, &meas, &target, band, FS, Penalties { gain: 5e-5, treble_guard: 0.02 })
}

#[test]
fn a_failed_fit_stops_the_others() {
    // (a task that fails stops the rest: the others, long fits of up to 32 filters that take seconds each, end at
    // their next least-squares step, and the run ends with the failure's words)
    let mut c = checks();
    let data = sample_data([20.0, 10000.0]);
    let tasks: Vec<Task> = (0..5).map(|i| sample_task(32, 0.003 + 0.001 * i as f64)).collect();
    let started = Instant::now();
    let got = grow_all(&data, &tasks, Method::Scipy, testkit::max_workers(), |i| {
        if i == 0 { Either::Breaks(Breaks) } else { Either::Every(Every) }
    });
    let took = started.elapsed();
    c.check(
        "runs: one failed fit stops the others (the error shows at once)",
        got == Err(FitError::Failed("broken fit".to_owned())) && took < testkit::seconds(2.5),
        &(got.as_ref().err(), took),
    );
}

/// A watch that answers "stop" at its `at`-th read, counting its reads and the counts its task fitted.
struct StopsAtRead {
    at: usize,
    reads: Cell<usize>,
    fitted: usize,
}

impl StopsAtRead {
    fn new(at: usize) -> StopsAtRead {
        StopsAtRead { at, reads: Cell::new(0), fitted: 0 }
    }
}

impl Watch for StopsAtRead {
    fn stopped(&self) -> bool {
        self.reads.set(self.reads.get() + 1);
        self.reads.get() >= self.at
    }

    fn fitted(&mut self, _n: usize) {
        self.fitted += 1;
    }
}

/// A watch that reads the run's stop and asks for it once its task has fitted a count (the moment noted).
struct StopsAfterACount<'a> {
    stop: &'a AtomicBool,
    asked: &'a OnceLock<Instant>,
}

impl Watch for StopsAfterACount<'_> {
    fn stopped(&self) -> bool {
        self.stop.load(Ordering::SeqCst)
    }

    fn fitted(&mut self, _n: usize) {
        self.asked.get_or_init(Instant::now);
        self.stop.store(true, Ordering::SeqCst);
    }
}

#[test]
fn a_stop_is_read_at_every_step() {
    // (Cancel: a run's fits read the stop before every least-squares step, so a long run ends within moments. The
    // first count's two fits read it at each of their steps: told to stop at the last of those reads, a task ends
    // there, before its first count is fitted. Then 4 long tasks, asked to stop as soon as one of them has fitted a
    // count)
    let mut c = checks();
    let data = sample_data([20.0, 10000.0]);
    let mut first = StopsAtRead::new(usize::MAX);
    let whole = grow(&data, &sample_task(1, 0.003), Method::Scipy, &mut first);
    let reads = first.reads.get();
    let mut told = StopsAtRead::new(reads);
    let got = grow(&data, &sample_task(32, 0.003), Method::Scipy, &mut told);
    c.check(
        "a fit told to stop between two of its least-squares steps ends there, before its first count is fitted",
        whole.is_ok_and(|b| b.len() == 1)
            && reads > 2
            && got == Err(FitError::Stopped)
            && told.reads.get() == reads
            && told.fitted == 0,
        &(reads, got.as_ref().err(), told.reads.get(), told.fitted),
    );
    let tasks: Vec<Task> = (0..4).map(|i| sample_task(32, 0.003 + 0.001 * i as f64)).collect();
    let stop = AtomicBool::new(false);
    let asked = OnceLock::new();
    let got = grow_all(&data, &tasks, Method::Scipy, testkit::max_workers(), |_| StopsAfterACount {
        stop: &stop,
        asked: &asked,
    });
    let took = asked.get().map(Instant::elapsed);
    c.check(
        "a run asked to stop ends at its fits' next least-squares step, with no results",
        got == Err(FitError::Stopped) && took.is_some_and(|t| t < testkit::seconds(0.1)),
        &(got.as_ref().err(), took),
    );
}

/// A task's watch that ends it with a panic before its 3rd count, as a fit that fails, noting the end it is told of.
struct BreaksAndEnds<'a> {
    ended: &'a Mutex<Vec<usize>>,
}

impl Watch for BreaksAndEnds<'_> {
    fn go_on(&mut self, n: usize) -> bool {
        assert!(n < 3, "broken fit");
        true
    }

    fn ended(&mut self, fitted: usize) {
        self.ended.lock().unwrap_or_else(|e| e.into_inner()).push(fitted);
    }
}

/// A task's watch that asks it to stop once it has fitted a count, noting the end it is told of.
struct StopsAndEnds<'a> {
    fitted: usize,
    ended: &'a Mutex<Vec<usize>>,
}

impl Watch for StopsAndEnds<'_> {
    fn stopped(&self) -> bool {
        self.fitted >= 1
    }

    fn fitted(&mut self, _n: usize) {
        self.fitted += 1;
    }

    fn ended(&mut self, fitted: usize) {
        self.ended.lock().unwrap_or_else(|e| e.into_inner()).push(fitted);
    }
}

#[test]
fn a_task_ends_also_when_it_fails_or_stops() {
    // (the run around a task counts what each task fitted when it ends, for the progress bar: a task that fails, by a
    // panic of the code, or is stopped still tells its end, with the fits it made)
    let mut c = checks();
    let data = sample_data([20.0, 10000.0]);
    let task = [sample_task(4, 0.003)];
    let ended = Mutex::new(Vec::new());
    let got = grow_all(&data, &task, Method::Scipy, 1, |_| BreaksAndEnds { ended: &ended });
    let told = ended.lock().unwrap_or_else(|e| e.into_inner()).clone();
    c.check(
        "a task that fails (a panic before its 3rd count) still tells its end, with the 2 fits it made",
        got == Err(FitError::Failed("broken fit".to_owned())) && told == [2],
        &(got.as_ref().err(), told),
    );
    let ended = Mutex::new(Vec::new());
    let got = grow_all(&data, &task, Method::Scipy, 1, |_| StopsAndEnds { fitted: 0, ended: &ended });
    let told = ended.lock().unwrap_or_else(|e| e.into_inner()).clone();
    c.check(
        "a task stopped after its first count tells its end, with the 1 fit it made",
        got == Err(FitError::Stopped) && told == [1],
        &(got.as_ref().err(), told),
    );
}

/// The app's error of an EQ: RMS of the measurement with the EQ minus the target, over the fit range.
fn rms(f: &[f64], meas: &[f64], target: &[f64], filters: &[Filter], band: [f64; 2]) -> f64 {
    let eq = eq_gain(f, filters, FS);
    let d: Vec<f64> = (0..f.len())
        .filter(|&i| f[i] >= band[0] && f[i] <= band[1])
        .map(|i| (meas[i] + eq[i] - target[i]).powi(2))
        .collect();
    (d.iter().sum::<f64>() / d.len() as f64).sqrt()
}

#[test]
fn falloff_at_20k_followed() {
    // (scored to 20 kHz, a measurement falling off at the top: the grid's point past 20 kHz (no data) isn't guarded,
    // so the EQ isn't pulled back to 0 dB there (a filter was spent cutting at 20 kHz: 0.35 dB left, now 0.05))
    let mut c = checks();
    let (f, _, target) = sample();
    let meas: Vec<f64> = f.iter().zip(&target).map(|(f, t)| t - ((f - 16000.0) / 400.0).clamp(0.0, 10.0)).collect();
    let cfg = settings(json(
        r#"{"mode": "best_fit", "auto": {"enabled": false}, "scoring": {"band_hz": [20, 20000]},
            "best_fit": {"filter_counts": [4], "gain_max": [12], "q_max": [4], "freq_range": [20, 20000]}}"#,
    ));
    let bf = get(&cfg, "best_fit");
    let band = [20.0, 20000.0];
    let data = FitData::new(&f, &meas, &target, band, FS, penalties(bf));
    let grown = grow_all(&data, &tasks(bf), Method::Scipy, testkit::max_workers(), |_| Every).expect("the fits");
    let best = grown
        .iter()
        .filter_map(|by_count| by_count.get(&4))
        .map(|filters| (rms(&f, &meas, &target, filters, band), filters.clone()))
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .expect("a result");
    c.check(
        "methods: Best fit scored to 20 kHz follows a fall-off there (the grid's point past 20 kHz isn't guarded)",
        best.0 < 0.15 && !best.1.iter().any(|f| f.freq > 19500.0 && f.gain < 0.0) && data.na() == 0,
        &best,
    );
}

/// The results of a run of these settings of yours on the app's sample: each task's counts.
fn sample_run(user: &str) -> Vec<fit::ByCount> {
    let cfg = settings(json(user));
    let bf = eqset::layouts::device_settings(get(&cfg, "best_fit"));
    let (f, meas, target) = sample();
    let band = numbers(get(get(&cfg, "scoring"), "band_hz"));
    let data = FitData::new(&f, &meas, &target, [band[0], band[1]], FS, penalties(&bf));
    grow_all(&data, &tasks(&bf), Method::Scipy, testkit::max_workers(), |_| Every).expect("the fits")
}

#[test]
fn device_layout_kept() {
    let mut c = checks();
    let grown = sample_run(
        r#"{"mode": "best_fit", "auto": {"enabled": false}, "scoring": {"pick": "lowest"}, "best_fit": {
            "layout": "app:moondrop_free_dsp", "filter_counts": [4, 12], "gain_max": [6, 9], "q_max": [8],
            "low_shelf": true, "high_shelf": false}}"#,
    );
    let results: Vec<(usize, &Vec<Filter>)> = grown.iter().flat_map(|b| b.iter().map(|(n, f)| (*n, f))).collect();
    c.check(
        "methods: Best fit, a device layout keeps to it (Moondrop Free DSP: 9 peaking filters, -12..+3 dB, Q 8 of its \
         10, 40 Hz up)",
        !results.is_empty()
            && results.iter().all(|(_, fl)| {
                fl.len() <= 9
                    && fl
                        .iter()
                        .all(|f| f.kind == "PK" && (-12.0..=3.0).contains(&f.gain) && f.q <= 8.0 && f.freq >= 40.0)
            })
            && results.iter().map(|(n, _)| *n).max() == Some(9),
        &results.iter().map(|(n, f)| (n, f.len())).collect::<Vec<_>>(),
    );
}

#[test]
fn a_run_outside_the_device_makes_filters() {
    let mut c = checks();
    let grown = sample_run(
        r#"{"mode": "best_fit", "auto": {"enabled": false}, "best_fit": {"layout": "app:moondrop_free_dsp",
            "freq_range": [12000, 20000], "filter_counts": [3], "gain_max": [3], "q_max": [2]}}"#,
    );
    c.check(
        "devices: a run with a range outside the device's makes filters",
        !grown.is_empty() && grown.iter().all(|b| b.get(&3).is_some_and(|f| !f.is_empty())),
        &grown,
    );
}

#[test]
fn every_count_a_result() {
    // (BE-FIT-01: a task grown one filter at a time keeps each count it is given, and more filters come closer)
    let mut c = checks();
    let (f, meas, target) = sample();
    let band = [20.0, 10000.0];
    let data = sample_data(band);
    let mut task = sample_task(6, 0.01);
    task.counts = vec![1, 2, 4, 6];
    let got = grow(&data, &task, Method::Scipy, &mut Every).expect("the fits");
    let errors: Vec<(usize, usize, f64)> =
        got.iter().map(|(n, fl)| (*n, fl.len(), rms(&f, &meas, &target, fl, band))).collect();
    c.check(
        "Best fit, growing: each count asked for is a result (1, 2, 4 and 6 filters, none more than its count), each \
         closer than the one before",
        errors.iter().map(|e| e.0).collect::<Vec<_>>() == [1, 2, 4, 6]
            && errors.iter().all(|(n, len, _)| len <= n)
            && errors.windows(2).all(|w| w[1].2 < w[0].2),
        &errors,
    );
}

#[test]
fn no_room_is_passed_over() {
    // (BE-FIT-08: a start whose fit can't run, here bounds with no room, is passed over as the app passes over a start
    // with numerical trouble: no filters, and no error. The app's method and 1.7.17's)
    let mut c = checks();
    let data = sample_data([20.0, 10000.0]);
    let task = sample_task(3, 0.01);
    let no_q_room = Task { q_max: task.q_min, ..task.clone() };
    let with_shelf = Task { shelves: Shelves { low: true, ..task.shelves }, ..no_q_room.clone() };
    let no_gain_room = Task { gain_min: 3.0, gain_max: 3.0, ..task };
    let mut wrong = Vec::new();
    for method in [Method::Best, Method::Scipy] {
        for (what, task) in [("Q", &no_q_room), ("Q, a low shelf", &with_shelf), ("gain", &no_gain_room)] {
            let got = grow(&data, task, method, &mut Every);
            if got != Ok(fit::ByCount::new()) {
                wrong.push((method, what, got));
            }
        }
    }
    c.check(
        "a task whose fits have no room (Q from equal to Q up to, with or without a low shelf; Gain from equal to Gain \
         up to) makes no filters and no error, by the app's method and 1.7.17's",
        wrong.is_empty(),
        &wrong,
    );
}

#[test]
fn no_frequency_in_the_scored_range_is_no_filter() {
    // (fit::grow called on its own: a run refuses such a range first, check_run. The app's method panicked setting
    // up its grid of new filters on no frequencies, and with a shelf both methods did, working out the shelf's dB)
    let mut c = checks();
    let data = sample_data([30000.0, 40000.0]);
    let task = sample_task(3, 0.01);
    let with_shelf = Task { shelves: Shelves { low: true, ..task.shelves }, ..task.clone() };
    let mut wrong = Vec::new();
    for method in [Method::Best, Method::Scipy] {
        for task in [&task, &with_shelf] {
            let got = std::panic::catch_unwind(|| grow(&data, task, method, &mut Every));
            if !matches!(&got, Ok(Ok(by_count)) if by_count.is_empty()) {
                wrong.push((method, task.shelves.low, got.map_err(|_| "a panic")));
            }
        }
    }
    c.check(
        "a task with no frequency in the scored range (30-40 kHz) makes no filters and no error, with or without a \
         low shelf, by the app's method and 1.7.17's",
        data.nb() == 0 && wrong.is_empty(),
        &wrong,
    );
}

#[test]
fn the_fast_method_fits_too() {
    // (Method::Fast, kept behind the switch: on the sample its EQs are about as close as the app's)
    let mut c = checks();
    let (f, meas, target) = sample();
    let band = [20.0, 10000.0];
    let data = sample_data(band);
    let task = sample_task(8, 0.003);
    let error = |method| {
        let got = grow(&data, &task, method, &mut Every).expect("the fits");
        got.values().map(|fl| rms(&f, &meas, &target, fl, band)).collect::<Vec<_>>()
    };
    let (scipy, fast) = (error(Method::Scipy), error(Method::Fast));
    c.check(
        "the fast method grows every count too, each within 0.1 dB of the app's method's error",
        fast.len() == 8 && scipy.len() == 8 && fast.iter().zip(&scipy).all(|(a, b)| (a - b).abs() <= 0.1),
        &(scipy, fast),
    );
}
