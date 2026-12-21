//! The time estimate's costs for the app's method (fit::Method::Best), measured on this PC (Costs::APP holds them).
//! A measurement run on demand, not in every check:
//!
//!     cargo test -p autoset --test costs -- --ignored --nocapture
//!
//! (or the runner's --bench). It prints what it measured and the costs it proposes; set Costs::APP from them. It
//! takes about 3.5 minutes on 2 threads (AUTOEQSTUDIO_MAX_WORKERS, 2 unless set; the runner's --bench gives every
//! processor, as the app's runs have). Measure on a quiet PC: other work on it slows the runs, and the factor follows
//! the threads (2 threads crowd each other less than 31, and share the early stop otherwise).
//!
//! - grow_c: as 1.7.17's grow_timing.py measured it: one task (boost to 9 dB, Q to 5, filters from 20 Hz to 16 kHz,
//!   no shelves) grown from 1 to 32 filters with no early stop, for 4 sample pairs and both penalties (8 tasks), each
//!   on one thread; its time to 32 filters divided by 32³, averaged. Each count's step time is printed too, to see
//!   how far the n³ rule holds for the app's method.
//! - grow_fixed: a run's time besides its fits: a run of one task of one filter.
//! - bands_fixed and per_band_count: a 10-band graphic EQ's run, and FxSound's 5 counts.
//! - grow_k: whole runs of the 4 pairs' automatic settings, the time each took against the work the estimate counts
//!   for it (learn's own rule, without its 40 % steps). The pairs differ a lot (a run that reaches the target soon
//!   stops soon), so the factor proposed is their geometric mean: as often too high as too low, by the same ratio.
//!
//! Each is measured REPEATS times; the spread between the repeats is printed (how noisy the numbers are), and the
//! median is used.

use std::sync::atomic::AtomicBool;
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

use autoset::{Costs, Factors, Timing, analyse, apply, plan};
use base::files;
use base::pyjson::{self, Value};
use fit::{FitData, Method, Penalties, Progress, RunCurves, Shelves, Task, Watch};
use testkit::{checks, session};

const REPEATS: usize = 3;

/// The 4 sample measurements, each with the target of its rig family (the two 5128 measurements with the 5128 target).
const PAIRS: [(&str, &str); 4] = [
    ("Truthear GATe - B&K 5128, 10 seatings", "Diffuse field 5128 -1dB per octave (AutoEq).csv"),
    ("Apple EarPods - B&K 5128", "Diffuse field 5128 -1dB per octave (AutoEq).csv"),
    ("Truthear Gate - 711 coupler (oratory1990)", "HMS II.3 AutoEq in-ear (AutoEq).csv"),
    ("Astro A20X headset - Gadgetry", "HMS II.3 AutoEq in-ear (AutoEq).csv"),
];

/// A pair's curves as Calculate loads them (no rig conversion), and its measurement texts.
fn pair(i: usize) -> &'static (curves::Curves, Vec<String>) {
    static PAIRS_READ: OnceLock<Vec<(curves::Curves, Vec<String>)>> = OnceLock::new();
    &PAIRS_READ.get_or_init(|| {
        PAIRS
            .iter()
            .map(|(device, target)| {
                let folder = testkit::samples().join("measurements").join(device);
                let mut names: Vec<_> =
                    std::fs::read_dir(&folder).expect("a sample folder").flatten().map(|e| e.path()).collect();
                names.sort();
                let texts: Vec<String> = names.iter().map(|p| files::read_fr(p).expect("a sample file")).collect();
                let target = files::read_fr(&testkit::samples().join("targets").join(target)).expect("a target");
                let refs: Vec<&str> = texts.iter().map(String::as_str).collect();
                let curves =
                    curves::load_curves(&curves::Site::default(), &curves::TargetAdjust::default(), &refs, &target)
                        .expect("a pair's curves");
                (curves, texts)
            })
            .collect()
    })[i]
}

fn settings(user: &str) -> Value {
    eqset::settings::with_auto(&pyjson::loads(user).expect("JSON"))
}

/// The median and the spread (largest less smallest, as a share of the median) of some times.
fn median(xs: &[f64]) -> (f64, f64) {
    let mut s = xs.to_vec();
    s.sort_by(f64::total_cmp);
    let m = s[s.len() / 2];
    (m, (s[s.len() - 1] - s[0]) / m)
}

/// Each count's step time of one task as it grows.
struct Steps {
    last: Instant,
    times: Vec<f64>,
}

impl Watch for Steps {
    fn fitted(&mut self, _n: usize) {
        let now = Instant::now();
        self.times.push((now - self.last).as_secs_f64());
        self.last = now;
    }
}

/// A job for a thread.
type Job<'a, T> = Box<dyn FnOnce() -> T + Send + 'a>;

/// Jobs run on this many threads at a time, each answer in the jobs' order.
fn on_threads<T: Send>(threads: usize, jobs: Vec<Job<'_, T>>) -> Vec<T> {
    let n = jobs.len();
    let queue = Mutex::new(jobs.into_iter().enumerate().collect::<Vec<_>>());
    let out: Mutex<Vec<Option<T>>> = Mutex::new((0..n).map(|_| None).collect());
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| {
                loop {
                    let next = queue.lock().unwrap_or_else(|e| e.into_inner()).pop();
                    let Some((i, job)) = next else { break };
                    let got = job();
                    out.lock().unwrap_or_else(|e| e.into_inner())[i] = Some(got);
                }
            });
        }
    });
    out.into_inner().unwrap_or_else(|e| e.into_inner()).into_iter().map(|x| x.expect("every job ran")).collect()
}

/// One task grown to 32 filters with no early stop on one thread: its time, and each count's step time.
fn grown(i: usize, fight: f64) -> (f64, Vec<f64>) {
    let (c, _) = pair(i);
    let data =
        FitData::new(&c.f, &c.meas, &c.target, [20.0, 10000.0], 48000.0, Penalties { gain: 5e-5, treble_guard: 0.02 });
    let task = Task {
        counts: (1..=32).collect(),
        freq_low: 20.0,
        freq_high: 16000.0,
        gain_min: -12.0,
        gain_max: 9.0,
        q_min: 0.5,
        q_max: 5.0,
        shelves: Shelves { low: false, high: false, low_freq: [20.0, 400.0], high_freq: [1000.0, 16000.0] },
        fight,
        seed: 0,
    };
    let start = Instant::now();
    let mut steps = Steps { last: start, times: Vec::new() };
    fit::grow(&data, &task, Method::Best, &mut steps).expect("the task grown");
    (start.elapsed().as_secs_f64(), steps.times)
}

/// A whole run of these settings on a pair's curves, on this many threads: its time.
fn run_time(cfg: &Value, i: usize, threads: usize) -> f64 {
    let (c, _) = pair(i);
    let stop = AtomicBool::new(false);
    let start = Instant::now();
    fit::run(cfg, RunCurves::of(c), Method::Best, threads, &stop, &|_: &Progress| {}).expect("the run");
    start.elapsed().as_secs_f64()
}

/// A pair's automatic settings, as a run gets them (the analysis's values put in).
fn automatic(i: usize) -> Value {
    let (c, texts) = pair(i);
    let mut cfg = settings(r#"{"mode": "best_fit"}"#);
    let refs: Vec<&str> = texts.iter().map(String::as_str).collect();
    let an = analyse(&cfg, c, &refs).expect("the analysis");
    let values = plan(&cfg, &an).values;
    apply(&mut cfg, &values);
    cfg
}

#[test]
#[ignore = "bench: measures the time estimate's costs for the app's method on this PC (about 3.5 minutes on 2 threads)"]
fn costs_of_the_apps_method_on_this_pc() {
    let mut c = checks();
    let threads = testkit::max_workers();
    println!("threads: {threads}; repeats: {REPEATS}");

    // grow_c: 8 tasks grown to 32 filters, each on one thread
    let mut totals = vec![Vec::new(); 8];
    let mut steps = vec![vec![0.0; 32]; 8];
    for _ in 0..REPEATS {
        let jobs: Vec<Job<(f64, Vec<f64>)>> =
            (0..8).map(|j| Box::new(move || grown(j / 2, if j % 2 == 0 { 0.01 } else { 0.003 })) as Job<_>).collect();
        for (j, (total, s)) in on_threads(threads, jobs).into_iter().enumerate() {
            totals[j].push(total);
            for (k, t) in s.iter().enumerate().take(32) {
                steps[j][k] += t / REPEATS as f64;
            }
        }
    }
    let mut cs = Vec::new();
    for (j, t) in totals.iter().enumerate() {
        let (m, spread) = median(t);
        cs.push(m / 32f64.powi(3));
        println!(
            "task {} at penalty {}: {m:.2} s to 32 filters (repeats {:.0} % apart); step s at 1, 8, 16, 24, 32: {}",
            PAIRS[j / 2].0,
            if j % 2 == 0 { 0.01 } else { 0.003 },
            spread * 100.0,
            [0, 7, 15, 23, 31].iter().map(|&k| format!("{:.3}", steps[j][k])).collect::<Vec<_>>().join(", ")
        );
    }
    let grow_c = cs.iter().sum::<f64>() / cs.len() as f64;
    // (how the time to n filters grows: the exponent between 16 and 32 filters, n³ in 1.7.17's rule)
    let to = |j: usize, n: usize| steps[j][..n].iter().sum::<f64>();
    let exponent = (0..8).map(|j| (to(j, 32) / to(j, 16)).log2()).sum::<f64>() / 8.0;
    println!("grow_c {grow_c:.3e} (1.7.17's 1.13e-3); time to n filters grows as n^{exponent:.2} from 16 to 32");

    // grow_fixed: a run of one task of one filter
    let tiny = settings(
        r#"{"mode": "best_fit", "auto": {"enabled": false}, "scoring": {"pick": "lowest"},
            "best_fit": {"filter_counts": [1], "gain_max": [6], "q_max": [2], "fight_penalty": [0.01]}}"#,
    );
    let fixed: Vec<f64> = (0..REPEATS * 4).map(|r| run_time(&tiny, r % 4, threads)).collect();
    let (grow_fixed, fixed_spread) = median(&fixed);
    println!("a run besides its fits: {grow_fixed:.3} s (repeats {:.0} % apart)", fixed_spread * 100.0);

    // the fixed bands: 10 bands, then FxSound's 5 counts
    let g10 = settings(r#"{"mode": "best_fit", "auto": {"enabled": false}, "best_fit": {"layout": "graphic_10"}}"#);
    let fx = settings(r#"{"mode": "best_fit", "auto": {"enabled": false}, "best_fit": {"layout": "app:fxsound"}}"#);
    let (bands, bands_spread) = median(&(0..REPEATS * 4).map(|r| run_time(&g10, r % 4, threads)).collect::<Vec<_>>());
    let (five, five_spread) = median(&(0..REPEATS * 4).map(|r| run_time(&fx, r % 4, threads)).collect::<Vec<_>>());
    println!(
        "10 bands: {bands:.3} s (repeats {:.0} % apart); FxSound's 5 counts: {five:.3} s ({:.0} % apart)",
        bands_spread * 100.0,
        five_spread * 100.0
    );

    // grow_k: the 4 pairs' automatic runs, the time each took against the work the estimate counts (with grow_k 1)
    let measured = Costs {
        grow_fixed,
        grow_c,
        grow_stop: Costs::PYTHON.grow_stop,
        bands_fixed: bands,
        per_band_count: ((five - bands) / 5.0).max(0.0),
        factors: Factors { fit_k: Costs::PYTHON.factors.fit_k, grow_k: 1.0 },
    };
    let unit = Timing::new(session().folder("costs").join(autoset::TIMING_FILE), measured);
    let app = Timing::new(session().folder("costs").join(autoset::TIMING_FILE), Costs::APP);
    let (mut ks, mut off) = (Vec::new(), Vec::new());
    for (i, (device, _)) in PAIRS.iter().enumerate() {
        let cfg = automatic(i);
        let times: Vec<f64> = (0..REPEATS).map(|_| run_time(&cfg, i, threads)).collect();
        let (wall, spread) = median(&times);
        let counted = unit.estimate_on(&cfg, threads) - grow_fixed;
        let k = (wall - grow_fixed) / counted;
        let est = app.estimate_on(&cfg, threads);
        ks.push(k);
        off.push(est / wall);
        println!(
            "{}: the automatic run took {wall:.2} s (repeats {:.0} % apart); its counted work {counted:.2} s: grow_k \
             {k:.2}; the app's estimate {est:.2} s",
            device,
            spread * 100.0
        );
    }
    let geometric = |xs: &[f64]| (xs.iter().map(|x| x.ln()).sum::<f64>() / xs.len() as f64).exp();
    let grow_k = geometric(&ks);
    println!(
        "proposed: Costs {{ grow_fixed: {grow_fixed:.3}, grow_c: {grow_c:.3e}, grow_stop: 16, bands_fixed: {bands:.3}, \
         per_band_count: {:.4}, factors: Factors {{ fit_k: 3.4, grow_k: {grow_k:.2} }} }}",
        measured.per_band_count
    );
    c.check(
        "the app's costs are this PC's: the time estimate with them is within half and twice the sample pairs' \
         automatic runs on this PC (their geometric mean)",
        (0.5..=2.0).contains(&geometric(&off)),
        &off,
    );
}
