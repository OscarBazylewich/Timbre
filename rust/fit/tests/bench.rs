//! Best fit's EQs against the Python app's (tests/fixtures/fit.json's "bench", recorded by
//! rust/tools/record_fit_fixtures.py from a copy of python-final, as rust-fit's bench.py "ref" did): the 4 sample
//! measurements against the 2 sample targets (8 problems), the tasks of the automatic settings of the app's sample
//! (each boost limit × Q limit × penalty, peaking filters only) and 3 with shelves, each grown from 1 to 16 filters
//! with no early stop. Each EQ is scored by the app's rule (RMS error over the fit range, dB) and set against
//! Python's EQ of the same task and count: a fit is a search, so its EQs are compared by their error, not value by
//! value. The rule is the owner's measured one (2026-12-20, plan.md 6.2, I6 q7): at least 95 % within 0.01 dB of
//! Python's error, at most 2 % worse by more than 0.05 dB, none worse by more than 0.3 dB, the mean difference within
//! 0.002 dB, every count made. The plan's first rule ("none worse by more than 0.05 dB") can't be kept by any copy,
//! Python's own included.
//!
//! Python's own EQs move as much from one PC to another (measured 2026-12-20: the bench run again in Python on a copy of
//! python-final with the math-library kernels of other PCs, OpenBLAS's Haswell and Sandybridge, against the recording,
//! made with this PC's): 96.3 % and 95.5 % within 0.01 dB, 43 and 36 EQs worse by more than 0.05 dB (worst +0.27 and
//! +0.16 dB), 37 and 47 better. Rust's: 95.7 %, 50 worse (worst +0.25), 30 better. Most of the spread is problem 2's,
//! in Python's runs too. Rust's one difference of its own is the first
//! fit of a task with shelves (model.rs says why): problem 6's task 38 at 1 to 4 filters.
//!
//! The whole bench (4,992 EQs, about 5 minutes on 8 threads) is a measurement run on demand, not in every full check
//! (#[ignore = "bench: ..."]: `cargo test -p fit --test bench -- --ignored`), for a change to the fit's method. 3 of
//! its problems, 6 tasks to 6 filters, run in the normal run: the sample's, its measurement against the other target,
//! and the 711 coupler's against that target. Their 108 EQs are within 6.4e-5 dB of Python's (measured 2026-12-20), so
//! that check holds each of them within 0.001 dB: a change to how the app fits (a penalty, a step's rule, a tolerance,
//! the most steps) shows there, where the whole bench's rule would let most such changes through. A tolerance of 1e-6
//! and 100,000 steps at most show only on the second problem, a step's rule of 0.99 instead of 0.995 only on the
//! third (measured).

use std::path::Path;
use std::time::Instant;

use base::pyjson::Value;
use fit::{Every, FitData, Method, Penalties, Shelves, Task, eq_gain, grow_all};
use testkit::checks;

/// The owner's measured rule (plan 6.2, I6 q7, 2026-12-20). Python against itself with other PCs' math kernels:
/// 96.3 % and 95.5 % within, 0.86 % and 0.72 % worse, worst +0.27 and +0.16 dB, mean +0.0000 and -0.0004 dB.
const WITHIN_DB: f64 = 0.01;
const WITHIN_SHARE: f64 = 0.95;
const WORSE_DB: f64 = 0.05;
const WORSE_SHARE: f64 = 0.02;
const WORST_DB: f64 = 0.3;
const MEAN_DB: f64 = 0.002;
/// The quick check's rule: each of its EQs within this of Python's error (dB).
const SAMPLE_DB: f64 = 0.001;

fn fx() -> &'static Value {
    testkit::fixture(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures").join("fit.json"))
}

fn get<'a>(v: &'a Value, key: &str) -> &'a Value {
    v.get(key).unwrap_or_else(|| panic!("the fixture has no {key}"))
}

fn numbers(v: &Value) -> Vec<f64> {
    v.as_list().expect("a list in the fixture").iter().map(|x| x.as_f64().expect("a number")).collect()
}

fn pair(v: &Value) -> [f64; 2] {
    let n = numbers(v);
    [n[0], n[1]]
}

/// A bench task as fit.json holds it, grown to `top` filters.
fn task(t: &Value, top: usize) -> Task {
    let num = |key: &str| get(t, key).as_f64().expect("a number");
    let shelves = get(t, "shelves");
    Task {
        counts: (1..=top).collect(),
        freq_low: num("freq_low"),
        freq_high: num("freq_high"),
        gain_min: num("gain_min"),
        gain_max: num("gain_max"),
        q_min: num("q_min"),
        q_max: num("q_max"),
        shelves: Shelves {
            low: get(shelves, "low").as_bool() == Some(true),
            high: get(shelves, "high").as_bool() == Some(true),
            low_freq: pair(get(shelves, "low_freq")),
            high_freq: pair(get(shelves, "high_freq")),
        },
        fight: num("fight"),
        seed: 0,
    }
}

/// One bench problem: its name, its curves on the grid and Python's error for each task and count.
struct Problem {
    name: String,
    meas: Vec<f64>,
    target: Vec<f64>,
    rms: Vec<Vec<f64>>,
}

struct Bench {
    grid: Vec<f64>,
    band: [f64; 2],
    fs: f64,
    penalties: Penalties,
    tasks: Vec<Value>,
    problems: Vec<Problem>,
}

fn bench() -> Bench {
    let fx = fx();
    let b = get(fx, "bench");
    let p = get(b, "penalties");
    let problems = get(b, "problems")
        .as_list()
        .expect("the bench's problems")
        .iter()
        .map(|pr| {
            let curves = get(get(fx, "curves"), get(pr, "curves").as_str().expect("a curves name"));
            Problem {
                name: get(pr, "name").as_str().expect("a name").to_owned(),
                meas: numbers(get(curves, "meas")),
                target: numbers(get(curves, "target")),
                rms: get(pr, "rms").as_list().expect("errors").iter().map(numbers).collect(),
            }
        })
        .collect();
    Bench {
        grid: numbers(get(fx, "grid")),
        band: pair(get(b, "band")),
        fs: get(b, "fs").as_f64().expect("the sample rate"),
        penalties: Penalties {
            gain: get(p, "gain_penalty").as_f64().expect("a number"),
            treble_guard: get(p, "treble_guard").as_f64().expect("a number"),
        },
        tasks: get(b, "tasks").as_list().expect("the bench's tasks").clone(),
        problems,
    }
}

/// The app's error of an EQ (engines.rms_error of the measurement with the EQ against the target, over the fit
/// range).
fn rms(bench: &Bench, pr: &Problem, filters: &[curves::Filter]) -> f64 {
    let eq = eq_gain(&bench.grid, filters, bench.fs);
    let d: Vec<f64> = (0..bench.grid.len())
        .filter(|&i| bench.grid[i] >= bench.band[0] && bench.grid[i] <= bench.band[1])
        .map(|i| (pr.meas[i] + eq[i] - pr.target[i]).powi(2))
        .collect();
    (d.iter().sum::<f64>() / d.len() as f64).sqrt()
}

/// Rust's EQs against Python's: each EQ's error minus Python's (dB), and the counts Rust didn't make.
struct Compared {
    differences: Vec<(String, f64)>,
    missing: Vec<String>,
    seconds: f64,
}

impl Compared {
    fn share_within(&self, db: f64) -> f64 {
        self.differences.iter().filter(|(_, d)| d.abs() <= db).count() as f64 / self.differences.len().max(1) as f64
    }

    fn worse(&self, db: f64) -> Vec<&(String, f64)> {
        self.differences.iter().filter(|(_, d)| *d > db).collect()
    }

    /// The EQs further than db from Python's error, better or worse (or with no error to compare).
    fn apart(&self, db: f64) -> Vec<&(String, f64)> {
        self.differences.iter().filter(|(_, d)| d.is_nan() || d.abs() > db).collect()
    }

    fn mean(&self) -> f64 {
        self.differences.iter().map(|(_, d)| *d).sum::<f64>() / self.differences.len().max(1) as f64
    }

    fn passes(&self) -> bool {
        let n = self.differences.len();
        n > 0
            && self.share_within(WITHIN_DB) >= WITHIN_SHARE
            && self.worse(WORSE_DB).len() as f64 <= WORSE_SHARE * n as f64
            && self.worse(WORST_DB).is_empty()
            && self.differences.iter().all(|(_, d)| !d.is_nan())
            && self.mean().abs() <= MEAN_DB
            && self.missing.is_empty()
    }

    fn summary(&self) -> String {
        let n = self.differences.len();
        let d = || self.differences.iter().map(|(_, d)| *d);
        format!(
            "{n} EQs in {:.1} s: {:.1} % within {WITHIN_DB} dB, mean {:+.4} dB, worst {:+.3}, best {:+.3}, largest \
             difference {:.1e} dB, worse by more than {WORSE_DB} dB: {}, better by more than {WORSE_DB} dB: {}, counts \
             missing: {}",
            self.seconds,
            100.0 * self.share_within(WITHIN_DB),
            self.mean(),
            d().fold(f64::NEG_INFINITY, f64::max),
            d().fold(f64::INFINITY, f64::min),
            d().fold(0.0, |m: f64, d| m.max(d.abs())),
            self.worse(WORSE_DB).len(),
            d().filter(|d| *d < -WORSE_DB).count(),
            self.missing.len()
        )
    }

    /// The check's detail: the summary, the first EQs worse than the rule allows and the first counts missing.
    fn detail(&self) -> (String, Vec<&(String, f64)>, Vec<&String>) {
        (self.summary(), self.worse(WORSE_DB).into_iter().take(8).collect(), self.missing.iter().take(4).collect())
    }
}

/// The chosen problems' chosen tasks grown to `top` filters by `method`, on the tests' threads.
fn compare(bench: &Bench, problems: &[usize], tasks: &[usize], top: usize, method: Method) -> Compared {
    let started = Instant::now();
    let mut out = Compared { differences: Vec::new(), missing: Vec::new(), seconds: 0.0 };
    for &p in problems {
        let pr = &bench.problems[p];
        let data = FitData::new(&bench.grid, &pr.meas, &pr.target, bench.band, bench.fs, bench.penalties);
        let chosen: Vec<Task> = tasks.iter().map(|&t| task(&bench.tasks[t], top)).collect();
        let grown = grow_all(&data, &chosen, method, testkit::max_workers(), |_| Every).expect("the bench's fits");
        for (&t, by_count) in tasks.iter().zip(&grown) {
            for n in 1..=top {
                let label = format!("{}, task {t}, {n} filters", pr.name);
                match by_count.get(&n) {
                    Some(filters) => out.differences.push((label, rms(bench, pr, filters) - pr.rms[t][n - 1])),
                    None => out.missing.push(label),
                }
            }
        }
    }
    out.seconds = started.elapsed().as_secs_f64();
    out
}

#[test]
fn the_sample_as_python() {
    // (the sample's measurement against both targets, and the same earbuds on the 711 coupler against the other: the
    // widest and the narrowest limits, a middle one and the three with shelves, 1 to 6 filters)
    let mut c = checks();
    let bench = bench();
    let sample_name = format!("{} | {}", testkit::SAMPLE_DEVICE, testkit::SAMPLE_TARGET);
    let sample = bench.problems.iter().position(|p| p.name == sample_name).expect("the sample");
    let other = bench
        .problems
        .iter()
        .position(|p| p.name.starts_with(testkit::SAMPLE_DEVICE) && p.name != sample_name)
        .expect("the sample's measurement against the other target");
    let other_target = bench.problems[other].name.split(" | ").nth(1).expect("a problem's target");
    let coupler_name = format!("Truthear Gate - 711 coupler (oratory1990) | {other_target}");
    let coupler = bench.problems.iter().position(|p| p.name == coupler_name).expect("the coupler's");
    let got = compare(&bench, &[sample, other, coupler], &[0, 18, 35, 36, 37, 38], 6, Method::Scipy);
    println!("{}", got.summary());
    let apart = got.apart(SAMPLE_DB);
    c.check(
        "Best fit's EQs on 3 of the bench's problems, the sample's among them (6 tasks, 1 to 6 filters): each within \
         0.001 dB of Python's error, every count made",
        apart.is_empty() && got.missing.is_empty() && got.differences.len() == 108,
        &(got.summary(), &apart[..apart.len().min(8)], &got.missing[..got.missing.len().min(4)]),
    );
}

#[test]
#[ignore = "bench: the whole bench, 8 problems × 39 tasks × 16 filter counts (about 5 minutes on 8 threads)"]
fn the_whole_bench_as_python() {
    let mut c = checks();
    let bench = bench();
    let all_tasks: Vec<usize> = (0..bench.tasks.len()).collect();
    let all_problems: Vec<usize> = (0..bench.problems.len()).collect();
    let got = compare(&bench, &all_problems, &all_tasks, 16, Method::Scipy);
    println!("{}", got.summary());
    c.check(
        "Best fit's EQs on the bench's 8 problems (every task, 1 to 16 filters): at least 95 % within 0.01 dB of \
         Python's error, at most 2 % worse by more than 0.05 dB, none worse by more than 0.3 dB, the mean within \
         0.002 dB, every count made",
        got.passes() && got.differences.len() == 4992,
        &got.detail(),
    );
}

#[test]
#[ignore = "bench: the fast method on the bench's 8 problems × 36 peaking tasks × 16 filter counts"]
fn the_fast_method_on_the_bench() {
    // (the method the app doesn't use, kept for a later choice: research.md measured it 0.010 dB better than Python on
    // average, with other EQs)
    let mut c = checks();
    let bench = bench();
    let shelf = |t: usize, key: &str| get(get(&bench.tasks[t], "shelves"), key).as_bool() == Some(true);
    let peaking: Vec<usize> = (0..bench.tasks.len()).filter(|&t| !shelf(t, "low") && !shelf(t, "high")).collect();
    let all_problems: Vec<usize> = (0..bench.problems.len()).collect();
    let got = compare(&bench, &all_problems, &peaking, 16, Method::Fast);
    println!("{}", got.summary());
    let mean = got.differences.iter().map(|(_, d)| d).sum::<f64>() / got.differences.len().max(1) as f64;
    c.check(
        "the fast method's EQs on the bench's peaking tasks (1 to 16 filters): every count made, on average no \
         worse than Python's",
        got.missing.is_empty() && got.differences.len() == 4608 && mean <= 0.0,
        &got.summary(),
    );
}
