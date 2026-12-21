//! The app's method (`Method::Best`, best.rs) against the fit-method study's harness (reports\fit-methods-2026-12-20;
//! the harness at aa78935 with U-p4g2-1e4-all-r2's options). For each problem, task and count the harness wrote the
//! EQ's error and ear error (on the curves' grid, over the fit range), the objective of the filters as saved, the
//! fit's objective before the saving, and how many filters were saved; the method here must give each one bit for
//! bit. The one difference is by design: the rounding finish keeps clear of near twins that the saving merges
//! (best.rs says why). An EQ whose finish the harness took through such twins keeps the harness's fit (its objective
//! bit for bit) and is finished otherwise; the bench checks list each one with its error beside the harness's, count
//! them (35 on round 2's bench, 41 on its hold-out, 262 on the new devices: 338 of 29,952) and check that each is
//! one whose plain finish, the harness's EQ to the last bit, left those twins.
//!
//! - In every run: a sample of the bench (tests\fixtures\best.json, which rust\tools\record_fit_best_fixtures.py copies
//!   from the study's files, its tasks chosen with a fixed seed; the bench's curves are fit.json's, equal to the
//!   study's): tasks with and without shelves, grown to 8 filters. In every full check (#[ignore = "slow: ..."]): the
//!   app's sample pair's automatic run picks the harness's EQ.
//! - On demand (#[ignore = "bench: ..."]; each reads the study's folder and is skipped with a note when it isn't
//!   there): every EQ of round 2's bench and hold-out (4,992 each) and of the new devices (19,968), with the study's
//!   measures against 1.7.17 made again from them; the app-like runs' picks (16 of round 2, 32 of the new devices),
//!   made by fit::run.
//!
//! The random jumps' seeds are the harness's: a bench task's is its problem's place in its set × 2³² + its own place;
//! an app-like run's tasks are numbered by the run's place in the harness's list (run.rs's run_numbered).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Instant;

use base::pyjson::{self, Dict, Value};
use curves::Filter;
use testkit::{Checks, checks};

use crate::best;
use crate::data::{FitData, Penalties};
use crate::grow::{ByCount, Every, Method};
use crate::lsq::Fitter;
use crate::model::Model;
use crate::params::merge_twins;
use crate::response::{Kind, eq_gain};
use crate::run::{RunCurves, run_numbered};
use crate::task::{Shelves, Task};

/// The study's measures (RULE.md): an audible difference, and a small one (dB).
const AUDIBLE: f64 = 0.25;
const SMALL: f64 = 0.05;
/// How near this method's M1 must stay to the study's (dB).
const M1_WITHIN: f64 = 0.0005;
/// The winner's name in the study's files.
const WINNER: &str = "U-p4g2-1e4-all-r2";

/// The study's folder in the project's main folder (a worktree is inside it), if this PC has it.
fn study_folder() -> Option<PathBuf> {
    testkit::project().ancestors().map(|p| p.join("reports").join("fit-methods-2026-12-20")).find(|p| p.is_dir())
}

/// The study's folder, or a note that these checks can't run here.
fn study_or_skip(c: &mut Checks, names: &[&str]) -> Option<PathBuf> {
    let folder = study_folder();
    if folder.is_none() {
        c.skipped("the fit-method study's folder (reports\\fit-methods-2026-12-20) isn't on this PC", names);
    }
    folder
}

fn fixture(name: &str) -> &'static Value {
    testkit::fixture(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures").join(name))
}

fn read(path: &Path) -> Value {
    let text = base::files::read(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    pyjson::loads(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn get<'a>(v: &'a Value, key: &str) -> &'a Value {
    v.get(key).unwrap_or_else(|| panic!("no {key}"))
}

fn list(v: &Value) -> &Vec<Value> {
    v.as_list().expect("a list")
}

fn numbers(v: &Value) -> Vec<f64> {
    list(v).iter().map(|x| x.as_f64().expect("a number")).collect()
}

fn number(v: &Value) -> f64 {
    v.as_f64().unwrap_or(f64::NAN)
}

fn pair(v: &Value) -> [f64; 2] {
    let n = numbers(v);
    [n[0], n[1]]
}

fn whole(v: &Value) -> usize {
    usize::try_from(v.as_i64().expect("a whole number")).expect("not negative")
}

fn text(v: &Value) -> &str {
    v.as_str().expect("a text")
}

// ---------------------------------------------------------------- the problems and the study's scores

/// One problem: a measurement against a target, and 1.7.17's error for each task and count it recorded.
struct Problem {
    name: String,
    meas: Vec<f64>,
    target: Vec<f64>,
    data: FitData,
    python: Vec<Option<Vec<f64>>>,
}

/// A set of problems with the tasks each of them grows.
struct Set {
    grid: Vec<f64>,
    band: [f64; 2],
    fs: f64,
    penalties: Penalties,
    tasks: Vec<Value>,
    problems: Vec<Problem>,
}

impl Set {
    /// A set from what fit.json's bench and the study's python-ref.json files share: grid, band, fs, penalties,
    /// tasks.
    fn new(grid: &Value, head: &Value) -> Set {
        let p = get(head, "penalties");
        Set {
            grid: numbers(grid),
            band: pair(get(head, "band")),
            fs: number(get(head, "fs")),
            penalties: Penalties { gain: number(get(p, "gain_penalty")), treble_guard: number(get(p, "treble_guard")) },
            tasks: list(get(head, "tasks")).clone(),
            problems: Vec::new(),
        }
    }

    fn add(&mut self, name: &str, meas: Vec<f64>, target: Vec<f64>, python: &Value) {
        let data = FitData::new(&self.grid, &meas, &target, self.band, self.fs, self.penalties);
        let python = list(python).iter().map(|v| (!v.is_null()).then(|| numbers(v))).collect();
        self.problems.push(Problem { name: name.to_owned(), meas, target, data, python });
    }

    /// Task t of problem p, seeded as the harness seeded it.
    fn task(&self, p: usize, t: usize) -> Task {
        let v = &self.tasks[t];
        let num = |key: &str| number(get(v, key));
        let sh = get(v, "shelves");
        Task {
            counts: list(get(v, "counts")).iter().map(whole).collect(),
            freq_low: num("freq_low"),
            freq_high: num("freq_high"),
            gain_min: num("gain_min"),
            gain_max: num("gain_max"),
            q_min: num("q_min"),
            q_max: num("q_max"),
            shelves: Shelves {
                low: get(sh, "low").as_bool() == Some(true),
                high: get(sh, "high").as_bool() == Some(true),
                low_freq: pair(get(sh, "low_freq")),
                high_freq: pair(get(sh, "high_freq")),
            },
            fight: num("fight"),
            seed: (p as u64) << 32 | t as u64,
        }
    }

    /// How many shelves task t fits.
    fn shelves(&self, t: usize) -> usize {
        let s = get(&self.tasks[t], "shelves");
        usize::from(get(s, "low").as_bool() == Some(true)) + usize::from(get(s, "high").as_bool() == Some(true))
    }
}

/// The bench as fit.json holds it (the study's bench set, problem for problem).
fn bench_of_fixture() -> Set {
    let fx = fixture("fit.json");
    let b = get(fx, "bench");
    let mut set = Set::new(get(fx, "grid"), b);
    for pr in list(get(b, "problems")) {
        let curves = get(get(fx, "curves"), text(get(pr, "curves")));
        set.add(text(get(pr, "name")), numbers(get(curves, "meas")), numbers(get(curves, "target")), get(pr, "rms"));
    }
    set
}

/// A set ("bench" or "holdout") of one of the study's python-ref.json files.
fn set_of_ref(r: &Value, which: &str) -> Set {
    let mut set = Set::new(get(r, "grid"), r);
    for pr in list(get(r, "problems")).iter().filter(|pr| get(pr, "set").as_str() == Some(which)) {
        set.add(text(get(pr, "name")), numbers(get(pr, "meas")), numbers(get(pr, "target")), get(pr, "rms"));
    }
    set
}

/// The study's error of an EQ (its harness's: engines.rms_error over the fit range, on the grid, summed in order).
fn rms(set: &Set, pr: &Problem, filters: &[Filter]) -> f64 {
    let eq = eq_gain(&set.grid, filters, set.fs);
    let d: Vec<f64> = (0..set.grid.len())
        .filter(|&i| set.grid[i] >= set.band[0] && set.grid[i] <= set.band[1])
        .map(|i| (pr.meas[i] + eq[i] - pr.target[i]).powi(2))
        .collect();
    (d.iter().sum::<f64>() / d.len() as f64).sqrt()
}

/// The study's ear error of an EQ (its harness's: the difference in the fit range, its mean taken off, averaged over
/// 1 ERB around each frequency, the largest of it).
fn ear(set: &Set, pr: &Problem, filters: &[Filter]) -> f64 {
    let eq = eq_gain(&set.grid, filters, set.fs);
    let f = &set.grid;
    let idx: Vec<usize> = (0..f.len()).filter(|&i| f[i] >= set.band[0] && f[i] <= set.band[1]).collect();
    if idx.is_empty() {
        return 0.0;
    }
    let fi: Vec<f64> = idx.iter().map(|&i| f[i]).collect();
    let d: Vec<f64> = idx.iter().map(|&i| pr.meas[i] + eq[i] - pr.target[i]).collect();
    let mean = d.iter().sum::<f64>() / d.len() as f64;
    let mut c = vec![0.0; d.len() + 1];
    for (k, v) in d.iter().enumerate() {
        c[k + 1] = c[k] + (v - mean);
    }
    let mut worst = 0.0f64;
    for &fk in &fi {
        let erb = 24.7 * (4.37 * fk / 1000.0 + 1.0);
        let lo = fi.partition_point(|&v| v < fk - erb / 2.0);
        let hi = fi.partition_point(|&v| v <= fk + erb / 2.0);
        worst = worst.max(((c[hi] - c[lo]) / (hi - lo).max(1) as f64).abs());
    }
    worst
}

/// The objective of saved filters (their own types and values).
fn objective_of(data: &FitData, filters: &[Filter], mu: f64) -> f64 {
    if filters.is_empty() {
        return 0.5 * data.d0.iter().map(|v| v * v).sum::<f64>();
    }
    let kinds: Vec<Kind> = filters.iter().map(|f| Kind::of(&f.kind).unwrap_or(Kind::Peak)).collect();
    let x: Vec<f64> = filters.iter().flat_map(|f| [f.freq.log10(), f.gain, f.q.ln()]).collect();
    let f = Model::new(data, &kinds, mu).residual(&x);
    0.5 * f.iter().map(|v| v * v).sum::<f64>()
}

// ---------------------------------------------------------------- EQs against the harness's

/// An EQ's figures as the harness wrote them: error, ear error, the saved filters' objective, the fit's objective
/// and the filters saved.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Figures {
    rms: f64,
    ear: f64,
    cost_saved: f64,
    cost: f64,
    saved: usize,
}

type Key = (usize, usize, usize);

/// What the app's method made of some (problem, task) jobs: each EQ's figures, the EQs saved with near twins the
/// saving merges (none may be), and the EQs the near-twin rule finished otherwise, each with the figures of the plain
/// finish that left the twins (the harness's EQ).
struct Grown {
    eqs: BTreeMap<Key, Figures>,
    with_twins: Vec<Key>,
    twin_finishes: BTreeMap<Key, Figures>,
    seconds: f64,
}

/// The jobs grown by the app's method on `threads` threads, each thread taking the next job, each task to `top`
/// filters at most.
fn grow_jobs(set: &Set, jobs: &[(usize, usize)], top: Option<usize>, threads: usize) -> Grown {
    let started = Instant::now();
    let next = AtomicUsize::new(0);
    let out = Mutex::new((BTreeMap::new(), Vec::new(), BTreeMap::new()));
    std::thread::scope(|scope| {
        for _ in 0..threads.clamp(1, jobs.len().max(1)) {
            scope.spawn(|| {
                while let Some(&(p, t)) = jobs.get(next.fetch_add(1, Ordering::SeqCst)) {
                    let mut task = set.task(p, t);
                    if let Some(top) = top {
                        task.counts.retain(|&n| n <= top);
                    }
                    let pr = &set.problems[p];
                    let (mut fitted, mut seen) = (0, best::Seen::default());
                    let by_count: ByCount =
                        best::grow(&pr.data, &task, &mut Every, &mut fitted, &mut seen).expect("the fits");
                    let figures = |n: usize, filters: &[Filter]| Figures {
                        rms: rms(set, pr, filters),
                        ear: ear(set, pr, filters),
                        cost_saved: objective_of(&pr.data, filters, task.fight),
                        cost: seen.costs[n - 1],
                        saved: filters.len(),
                    };
                    let mut eqs = Vec::new();
                    let mut twins = Vec::new();
                    for (&n, filters) in &by_count {
                        eqs.push(((p, t, n), figures(n, filters)));
                        if merge_twins(filters.clone(), &task).len() != filters.len() {
                            twins.push((p, t, n));
                        }
                    }
                    let finishes: Vec<(Key, Figures)> =
                        seen.twin_finishes.iter().map(|(&n, plain)| ((p, t, n), figures(n, plain))).collect();
                    let mut out = out.lock().unwrap_or_else(|e| e.into_inner());
                    out.0.extend(eqs);
                    out.1.extend(twins);
                    out.2.extend(finishes);
                }
            });
        }
    });
    let (eqs, with_twins, twin_finishes) = out.into_inner().unwrap_or_else(|e| e.into_inner());
    Grown { eqs, with_twins, twin_finishes, seconds: started.elapsed().as_secs_f64() }
}

/// Every task of every problem of the set grown to 16 filters, the slow tasks first (both shelves, one, none), so
/// the threads end together.
fn grow_set(set: &Set) -> Grown {
    let mut jobs: Vec<(usize, usize)> =
        (0..set.problems.len()).flat_map(|p| (0..set.tasks.len()).map(move |t| (p, t))).collect();
    jobs.sort_by_key(|&(p, t)| (std::cmp::Reverse(set.shelves(t)), t, p));
    grow_jobs(set, &jobs, None, testkit::max_workers())
}

/// A harness result file's EQs (a fixture copies some): (problem, task, count) → figures.
fn harness_eqs(file: &Value) -> BTreeMap<Key, Figures> {
    let cols: Vec<&str> = list(get(file, "columns")).iter().map(text).collect();
    let at = |key: &str| cols.iter().position(|c| *c == key).expect("a column");
    let (p, t, n) = (at("problem"), at("task"), at("count"));
    let (r, e, cs, c, s) = (at("rms"), at("ear"), at("cost_saved"), at("cost"), at("saved"));
    list(get(file, "eqs"))
        .iter()
        .map(|row| {
            let row = list(row);
            let figures = Figures {
                rms: number(&row[r]),
                ear: number(&row[e]),
                cost_saved: number(&row[cs]),
                cost: number(&row[c]),
                saved: whole(&row[s]),
            };
            ((whole(&row[p]), whole(&row[t]), whole(&row[n])), figures)
        })
        .collect()
}

/// One EQ finished otherwise than the harness finished it: where, the harness's figures and ours.
struct Otherwise {
    key: Key,
    problem: String,
    task: usize,
    count: usize,
    theirs: Figures,
    ours: Figures,
}

/// This method's EQs against the harness's: those equal bit for bit, those with the harness's fit (its objective bit
/// for bit) finished otherwise, and any other difference.
#[derive(Default)]
struct Compared {
    same: usize,
    otherwise: Vec<Otherwise>,
    other: Vec<(Key, Option<Figures>, Option<Figures>)>,
}

impl Compared {
    fn of(set: &Set, ours: &BTreeMap<Key, Figures>, theirs: &BTreeMap<Key, Figures>) -> Compared {
        let mut out = Compared::default();
        let mut keys: Vec<&Key> = ours.keys().chain(theirs.keys()).collect();
        keys.sort();
        keys.dedup();
        for &key in keys {
            let (p, task, count) = key;
            match (theirs.get(&key), ours.get(&key)) {
                (Some(a), Some(b)) if a == b => out.same += 1,
                (Some(a), Some(b)) if a.cost.to_bits() == b.cost.to_bits() => out.otherwise.push(Otherwise {
                    key,
                    problem: set.problems[p].name.clone(),
                    task,
                    count,
                    theirs: *a,
                    ours: *b,
                }),
                (a, b) => out.other.push((key, a.copied(), b.copied())),
            }
        }
        out
    }

    /// The EQs finished otherwise whose ear error passed the audible limit where the harness's was within it.
    fn lost_the_target(&self) -> Vec<&Otherwise> {
        self.otherwise.iter().filter(|o| o.theirs.ear <= AUDIBLE && o.ours.ear > AUDIBLE).collect()
    }

    fn summary(&self) -> String {
        if self.otherwise.is_empty() {
            return format!("{} EQs bit for bit, {} other", self.same, self.other.len());
        }
        let d = |key: fn(&Figures) -> f64| -> Vec<f64> {
            self.otherwise.iter().map(|o| key(&o.ours) - key(&o.theirs)).collect()
        };
        let (dr, de) = (d(|f| f.rms), d(|f| f.ear));
        let most = |v: &[f64]| v.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let least = |v: &[f64]| v.iter().copied().fold(f64::INFINITY, f64::min);
        format!(
            "{} EQs bit for bit, {} finished otherwise ({} with fewer filters; error {:+.4} to {:+.4} dB, mean {:+.5}; \
             ear error {:+.4} to {:+.4} dB), {} other",
            self.same,
            self.otherwise.len(),
            self.otherwise.iter().filter(|o| o.ours.saved < o.theirs.saved).count(),
            least(&dr),
            most(&dr),
            dr.iter().sum::<f64>() / dr.len().max(1) as f64,
            least(&de),
            most(&de),
            self.other.len()
        )
    }

    /// The EQs finished otherwise, one line each, for the report.
    fn lines(&self) -> Vec<String> {
        self.otherwise
            .iter()
            .map(|o| {
                format!(
                    "{}, task {}, {} filters: {} → {} filters saved, error {:.4} → {:.4} dB ({:+.4}), ear error {:.4} → \
                     {:.4} dB ({:+.4})",
                    o.problem,
                    o.task,
                    o.count,
                    o.theirs.saved,
                    o.ours.saved,
                    o.theirs.rms,
                    o.ours.rms,
                    o.ours.rms - o.theirs.rms,
                    o.theirs.ear,
                    o.ours.ear,
                    o.ours.ear - o.theirs.ear
                )
            })
            .collect()
    }
}

// ---------------------------------------------------------------- the study's measures

/// M1, M2 and M4 of RULE.md against 1.7.17 over sets of EQs: each problem and count's lowest error of any task, ours
/// minus 1.7.17's (M1 their mean, M2 how many are audibly and how many slightly worse), and the EQs slightly worse
/// than 1.7.17's own (M4).
#[derive(Debug, Default)]
struct Measures {
    pairs: usize,
    sum: f64,
    audible: usize,
    small: usize,
    worst: f64,
    m4: usize,
}

impl Measures {
    fn add(&mut self, set: &Set, eqs: &BTreeMap<Key, Figures>) {
        let mut ours: BTreeMap<(usize, usize), f64> = BTreeMap::new();
        let mut python: BTreeMap<(usize, usize), f64> = BTreeMap::new();
        for (&(p, t, n), f) in eqs {
            let best = ours.entry((p, n)).or_insert(f64::INFINITY);
            *best = best.min(f.rms);
            let counts = list(get(&set.tasks[t], "counts"));
            let k = counts.iter().position(|c| whole(c) == n).expect("a count of the task");
            if let Some(py) = set.problems[p].python[t].as_ref().map(|v| v[k]) {
                let best = python.entry((p, n)).or_insert(f64::INFINITY);
                *best = best.min(py);
                self.m4 += usize::from(f.rms - py > SMALL);
            }
        }
        for (key, py) in &python {
            let d = ours[key] - py;
            self.pairs += 1;
            self.sum += d;
            self.audible += usize::from(d >= AUDIBLE);
            self.small += usize::from(d > SMALL);
            self.worst = self.worst.max(d);
        }
    }

    fn m1(&self) -> f64 {
        self.sum / self.pairs.max(1) as f64
    }
}

// ---------------------------------------------------------------- every run: a sample of the bench

#[test]
fn a_sample_of_the_bench_as_the_studys_harness() {
    let mut c = checks();
    let set = bench_of_fixture();
    let fx = fixture("best.json");
    let jobs: Vec<(usize, usize)> =
        list(get(fx, "jobs")).iter().map(|j| (whole(&list(j)[0]), whole(&list(j)[1]))).collect();
    let top = whole(get(fx, "top"));
    let theirs = harness_eqs(fx);
    let grown = grow_jobs(&set, &jobs, Some(top), testkit::max_workers());
    let got = Compared::of(&set, &grown.eqs, &theirs);
    println!("{} in {:.1} s", got.summary(), grown.seconds);
    let shelves: Vec<usize> = jobs.iter().map(|&(_, t)| set.shelves(t)).collect();
    c.check(
        "Best fit's EQs by the app's method on a sample of the bench (tasks with no shelf, one and two, 1 to 8 \
         filters) equal the fit-method study's harness, bit for bit: error, ear error, the objective as saved and as \
         fitted, the filters saved",
        got.other.is_empty()
            && got.otherwise.is_empty()
            && got.same == theirs.len()
            && got.same == jobs.len() * top
            && [0, 1, 2].iter().all(|n| shelves.contains(n)),
        &(got.summary(), &got.other[..got.other.len().min(4)]),
    );
}

// ---------------------------------------------------------------- on demand: the study's files

const ROUND2_SAME: &str = "Best fit's EQs by the app's method on round 2's 16 problems (the bench and the hold-out, 39 \
                           tasks each, 1 to 16 filters) equal the fit-method study's harness bit for bit, but for \
                           those whose rounding finish keeps clear of near twins: these keep the harness's fit, and \
                           none loses the target's sound (ear error within 0.25 dB) that the harness's had";
const ROUND2_TWINS: &str = "no EQ of round 2's problems is saved with near twins that the saving makes one";
const ROUND2_FINISHED: &str = "the EQs of round 2's problems that the near-twin rule finished otherwise are 35 on the \
                               bench and 41 on the hold-out, each one whose plain rounding finish (the harness's EQ, \
                               to the last bit) left near twins that the saving makes one";
const ROUND2_MEASURES: &str = "the study's measures made again from round 2's EQs by the app's method: no filter \
                               count's best EQ audibly worse than 1.7.17's (0.25 dB or more), M1 within 0.0005 dB of \
                               the study's";
const NEW_SAME: &str = "Best fit's EQs by the app's method on the new devices' 32 problems (39 tasks each, 1 to 16 \
                        filters) equal the fit-method study's harness bit for bit, but for those whose rounding finish \
                        keeps clear of near twins: these keep the harness's fit, and none loses the target's sound \
                        (ear error within 0.25 dB) that the harness's had";
const NEW_TWINS: &str = "no EQ of the new devices' problems is saved with near twins that the saving makes one";
const NEW_FINISHED: &str = "the EQs of the new devices' problems that the near-twin rule finished otherwise are 262, \
                            each one whose plain rounding finish (the harness's EQ, to the last bit) left near twins \
                            that the saving makes one";
const NEW_MEASURES: &str = "the study's measures made again from the new devices' EQs by the app's method: no filter \
                            count's best EQ audibly worse than 1.7.17's (0.25 dB or more), M1 within 0.0005 dB of the \
                            study's";

/// One of the study's sets with the harness's file of it and how many of its EQs the near-twin rule finishes
/// otherwise.
struct StudySet {
    name: &'static str,
    set: Set,
    file: Value,
    finished: usize,
}

/// The checks of whole sets against the harness's files and the study's M1: each set's EQs compared, the measures
/// over all of them.
fn sets_as_the_harness(c: &mut Checks, names: [&str; 4], sets: &[StudySet], study_m1: f64) {
    let mut compared = Vec::new();
    let mut twins = Vec::new();
    let mut finished = Vec::new();
    let mut measures = Measures::default();
    let (mut n, mut whole_files) = (0, true);
    for StudySet { name, set, file, finished: want } in sets {
        let theirs = harness_eqs(file);
        let grown = grow_set(set);
        let got = Compared::of(set, &grown.eqs, &theirs);
        println!("{name}, {} problems: {} in {:.1} s", set.problems.len(), got.summary(), grown.seconds);
        for line in got.lines() {
            println!("    finished otherwise ({name}): {line}");
        }
        // (each EQ finished otherwise is one the near-twin rule finished, and the other way round; the harness's EQ
        // is the finish that left the twins, to the last bit)
        let otherwise: BTreeSet<Key> = got.otherwise.iter().map(|o| o.key).collect();
        let by_the_rule: BTreeSet<Key> = grown.twin_finishes.keys().copied().collect();
        let not_the_harness: Vec<Key> =
            grown.twin_finishes.iter().filter(|(k, f)| theirs.get(k) != Some(f)).map(|(k, _)| *k).collect();
        finished.push((*name, otherwise.len(), *want, otherwise == by_the_rule, not_the_harness));
        measures.add(set, &grown.eqs);
        twins.extend(grown.with_twins);
        n += theirs.len();
        let names: Vec<&str> = list(get(file, "problems")).iter().map(text).collect();
        whole_files &= theirs.len() == set.problems.len() * set.tasks.len() * 16
            && names.iter().zip(&set.problems).all(|(a, b)| *a == b.name)
            && names.len() == set.problems.len();
        compared.push(got);
    }
    let same: usize = compared.iter().map(|g| g.same + g.otherwise.len()).sum();
    let other: Vec<_> = compared.iter().flat_map(|g| g.other.iter().take(2)).collect();
    let lost: Vec<String> = compared
        .iter()
        .flat_map(|g| g.lost_the_target())
        .map(|o| format!("{}, task {}, {} filters", o.problem, o.task, o.count))
        .collect();
    c.check(names[0], other.is_empty() && lost.is_empty() && same == n && whole_files, &(same, n, &other, &lost));
    c.check(names[1], twins.is_empty(), &twins);
    c.check(
        names[3],
        finished.iter().all(|(_, got, want, same_eqs, wrong)| got == want && *same_eqs && wrong.is_empty()),
        &finished,
    );
    println!(
        "measures: M1 {:+.6} dB (the study's {study_m1:+.6}) over {} pairs, worst pair {:+.4} dB, M2 {} / {}, M4 {}",
        measures.m1(),
        measures.pairs,
        measures.worst,
        measures.audible,
        measures.small,
        measures.m4
    );
    c.check(
        names[2],
        measures.audible == 0 && (measures.m1() - study_m1).abs() <= M1_WITHIN && measures.pairs > 0,
        &(measures.m1(), study_m1, &measures),
    );
}

#[test]
#[ignore = "bench: round 2's bench and hold-out, 9,984 EQs by the app's method against the study's files (about 80 s \
            on 8 threads)"]
fn round_twos_problems_as_the_studys_harness() {
    let mut c = checks();
    let names = [ROUND2_SAME, ROUND2_TWINS, ROUND2_MEASURES, ROUND2_FINISHED];
    let Some(folder) = study_or_skip(&mut c, &names) else { return };
    let r = read(&folder.join("methods").join("python-ref.json"));
    let round2 = folder.join("round2");
    let sets = [
        StudySet {
            name: "round 2's bench",
            set: set_of_ref(&r, "bench"),
            file: read(&round2.join(format!("{WINNER}__bench.json"))),
            finished: 35,
        },
        StudySet {
            name: "round 2's hold-out",
            set: set_of_ref(&r, "holdout"),
            file: read(&round2.join(format!("{WINNER}__holdout.json"))),
            finished: 41,
        },
    ];
    let study_m1 = number(get(get(get(&read(&round2.join("summary.json")), "measures"), WINNER), "M1"));
    sets_as_the_harness(&mut c, names, &sets, study_m1);
}

#[test]
#[ignore = "bench: the new devices, 19,968 EQs by the app's method against the study's files (3 to 4 minutes on 8 \
            threads)"]
fn the_new_devices_as_the_studys_harness() {
    let mut c = checks();
    let names = [NEW_SAME, NEW_TWINS, NEW_MEASURES, NEW_FINISHED];
    let Some(folder) = study_or_skip(&mut c, &names) else { return };
    let nd = folder.join("new-devices");
    let r = read(&nd.join("python-ref.json"));
    let sets = [StudySet {
        name: "the new devices",
        set: set_of_ref(&r, "holdout"),
        file: read(&nd.join("runs").join(format!("{WINNER}__holdout.json"))),
        finished: 262,
    }];
    let scores = read(&nd.join("scores.json"));
    let study_m1 = number(get(get(get(get(&scores, "candidates"), WINNER), "all"), "M1"));
    sets_as_the_harness(&mut c, names, &sets, study_m1);
}

// ---------------------------------------------------------------- on demand: the app-like runs

/// One app-like run: the settings fit::run gets, the curves, and the harness's pick.
struct AppRun {
    name: String,
    number: u64,
    cfg: Value,
    f: Vec<f64>,
    meas: Vec<f64>,
    target: Vec<f64>,
    pick: Value,
}

/// The harness's app runs of fit.json's automatic runs, each with its place in the harness's list, and with its pick
/// from the harness's file `app` when there is one.
fn sample_runs(app: Option<&Value>) -> Vec<AppRun> {
    let fx = fixture("fit.json");
    let grid = numbers(get(fx, "grid"));
    let none = Vec::new();
    let theirs = app.map_or(&none, |a| list(get(a, "runs")));
    list(get(fx, "runs"))
        .iter()
        .filter(|r| {
            text(get(r, "name")).starts_with("auto | ")
                && !["Peace", "your own"].iter().any(|w| text(get(r, "name")).contains(w))
        })
        .enumerate()
        .map(|(i, r)| {
            let name = text(get(r, "name")).to_owned();
            let pick = theirs.get(i).map_or(Value::Null, |h| {
                assert_eq!(text(get(h, "run")), name, "the harness's runs in fit.json's order");
                get(h, "pick").clone()
            });
            let curves = get(get(fx, "curves"), text(get(r, "curves")));
            AppRun {
                name,
                number: i as u64,
                cfg: get(r, "settings").clone(),
                f: grid.clone(),
                meas: numbers(get(curves, "meas")),
                target: numbers(get(curves, "target")),
                pick,
            }
        })
        .collect()
}

/// The harness's app runs of a python-run(s).json file's hold-out runs (its file `app`), each with its place.
fn holdout_runs(runs: &Value, app: &Value) -> Vec<AppRun> {
    let grid = numbers(get(runs, "grid"));
    let theirs = list(get(app, "runs"));
    list(get(runs, "runs"))
        .iter()
        .filter(|r| get(r, "set").as_str() == Some("holdout"))
        .enumerate()
        .map(|(i, r)| {
            let name = format!("auto | {}", text(get(r, "name")));
            let h = &theirs[i];
            assert_eq!(text(get(h, "run")), name, "the harness's runs in the runs file's order");
            let mut cfg = Dict::new();
            cfg.insert("best_fit".to_owned(), get(r, "fit_settings").clone());
            cfg.insert("scoring".to_owned(), get(r, "scoring").clone());
            let mut site = Dict::new();
            site.insert("sample_rate".to_owned(), get(r, "sample_rate").clone());
            cfg.insert("site".to_owned(), Value::Dict(site));
            AppRun {
                name,
                number: i as u64,
                cfg: Value::Dict(cfg),
                f: grid.clone(),
                meas: numbers(get(r, "meas")),
                target: numbers(get(r, "target")),
                pick: get(h, "pick").clone(),
            }
        })
        .collect()
}

/// Each run made by fit::run with the app's method, its pick against the harness's: the case, the filters and
/// filter count, the task's limits, the largest Q and boost, and the error and ear error (within 1e-9 dB: the
/// run's scores add in NumPy's order, the harness's in order). The runs that differ, and the picks reaching the
/// target.
fn runs_as_the_harness(runs: &[AppRun]) -> (Vec<String>, usize, f64) {
    let started = Instant::now();
    let mut differ = Vec::new();
    let mut reached = 0;
    for r in runs {
        let curves = RunCurves { f: &r.f, meas: &r.meas, target: &r.target };
        let stop = AtomicBool::new(false);
        let got = run_numbered(&r.cfg, curves, Method::Best, testkit::max_workers(), &stop, &|_| {}, r.number)
            .unwrap_or_else(|e| panic!("{}: {e}", r.name));
        let p = &got.results[got.pick];
        let want = &r.pick;
        let near = |a: f64, b: &Value| (a - number(b)).abs() <= 1e-9;
        let num = |v: &Value| eqset::py::as_f64(v).unwrap_or(f64::NAN);
        let same = got.pick_case.map(|c| c.word()) == get(want, "case").as_str()
            && p.n_filters == whole(get(want, "n_filters"))
            && p.rows == whole(get(want, "rows"))
            && num(&p.gain_max) == number(get(want, "gain_max"))
            && num(&p.q_max) == number(get(want, "q_max"))
            && p.fight.as_ref().map(num) == Some(number(get(want, "fight")))
            && num(&p.max_q) == number(get(want, "max_q"))
            && p.max_boost == number(get(want, "max_boost"))
            && near(p.rms, get(want, "rms"))
            && near(p.ear, get(want, "ear"));
        reached += usize::from(p.ear <= AUDIBLE);
        println!(
            "{}: pick {} filters ({} peaks) ear {:.4} rms {:.4} [{}] | the harness's: {} filters, ear {:.4}",
            r.name,
            p.n_filters,
            p.rows,
            p.ear,
            p.rms,
            got.pick_case.map_or("", |c| c.word()),
            whole(get(want, "n_filters")),
            number(get(want, "ear"))
        );
        if !same {
            differ.push(format!("{}: ours {:?}, the harness's {want:?}", r.name, p.summary()));
        }
    }
    (differ, reached, started.elapsed().as_secs_f64())
}

const SAMPLE_PICK: &str = "the app's sample pair's automatic run (Truthear GATe on the B&K 5128 against its DF target), \
                           made by fit::run with the app's method, picks the fit-method study harness's EQ";

#[test]
#[ignore = "slow: one automatic run of the app's sample pair, about 5 s on 2 threads"]
fn the_sample_pairs_run_picks_as_the_studys_harness() {
    let mut c = checks();
    let app = get(fixture("best.json"), "app");
    let runs = sample_runs(None);
    let number = whole(get(app, "number"));
    let mut run = runs.into_iter().nth(number).expect("the sample pair's run");
    assert_eq!(run.name, text(get(app, "run")));
    run.pick = get(app, "pick").clone();
    let (differ, reached, seconds) = runs_as_the_harness(std::slice::from_ref(&run));
    println!("in {seconds:.1} s");
    c.check(SAMPLE_PICK, differ.is_empty() && reached == 1, &differ);
}

const ROUND2_PICKS: &str = "the app-like runs of round 2 (the 8 sample pairs and the 8 hold-out pairs, each with its \
                            automatic settings and the audible pick), made by fit::run with the app's method, pick the \
                            harness's EQs";
const NEW_PICKS: &str = "the app-like runs of the new devices (32 pairs, each with its automatic settings and the \
                         audible pick), made by fit::run with the app's method, pick the harness's EQs";

#[test]
#[ignore = "bench: round 2's 16 app-like runs by the app's method against the study's files (about a minute on 8 \
            threads)"]
fn round_twos_runs_pick_as_the_studys_harness() {
    let mut c = checks();
    let Some(folder) = study_or_skip(&mut c, &[ROUND2_PICKS]) else { return };
    let round2 = folder.join("round2");
    let mut runs = sample_runs(Some(&read(&round2.join(format!("{WINNER}__app.json")))));
    runs.extend(holdout_runs(
        &read(&folder.join("methods").join("python-run.json")),
        &read(&round2.join(format!("{WINNER}__app-holdout.json"))),
    ));
    let (differ, reached, seconds) = runs_as_the_harness(&runs);
    println!("{} runs in {seconds:.1} s, {reached} reaching the target's sound", runs.len());
    c.check(ROUND2_PICKS, differ.is_empty() && runs.len() == 16, &differ);
}

#[test]
#[ignore = "bench: the new devices' 32 app-like runs by the app's method against the study's files (about 3 minutes \
            on 8 threads)"]
fn the_new_devices_runs_pick_as_the_studys_harness() {
    let mut c = checks();
    let Some(folder) = study_or_skip(&mut c, &[NEW_PICKS]) else { return };
    let nd = folder.join("new-devices");
    let runs = holdout_runs(
        &read(&nd.join("python-runs.json")),
        &read(&nd.join("runs").join(format!("{WINNER}__app-holdout.json"))),
    );
    let (differ, reached, seconds) = runs_as_the_harness(&runs);
    println!("{} runs in {seconds:.1} s, {reached} reaching the target's sound", runs.len());
    c.check(NEW_PICKS, differ.is_empty() && runs.len() == 32, &differ);
}
