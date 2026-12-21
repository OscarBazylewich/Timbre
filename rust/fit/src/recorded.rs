//! The fit against Python's own fits, step by step (fit.json's "starts", recorded by rust/tools/record_fit_fixtures.py
//! from a copy of python-final: a few tasks grown as the app grows them, with every least-squares fit they made). Each
//! count's starts from Python's fit before it, the residual and the Jacobian at some starts bit for bit, each fit from
//! Python's start, and each task grown whole.

use std::path::Path;

use base::pyjson::Value;
use curves::Filter;
use testkit::checks;

use crate::data::{FitData, Penalties};
use crate::grow::{Every, Growing, Method, grow};
use crate::lsq::{Fitter, Halt};
use crate::model::Model;
use crate::params::params_to_filters;
use crate::response::Kind;
use crate::task::{Shelves, Task};

fn fx() -> &'static Value {
    testkit::fixture(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures").join("fit.json"))
}

fn get<'a>(v: &'a Value, key: &str) -> &'a Value {
    v.get(key).unwrap_or_else(|| panic!("the fixture has no {key}"))
}

fn list(v: &Value) -> &Vec<Value> {
    v.as_list().expect("a list in the fixture")
}

fn number(v: &Value, key: &str) -> f64 {
    get(v, key).as_f64().expect("a number in the fixture")
}

fn numbers(v: &Value) -> Vec<f64> {
    list(v).iter().map(|x| x.as_f64().expect("a number in the fixture")).collect()
}

fn pair(v: &Value) -> [f64; 2] {
    let n = numbers(v);
    [n[0], n[1]]
}

/// One of Python's least-squares fits: its count, its filters' types, its start, and where it ended (None: it hit
/// numerical trouble, which the app passed over).
struct Fit {
    n: usize,
    kinds: Vec<Kind>,
    x0: Vec<f64>,
    end: Option<End>,
}

struct End {
    x: Vec<f64>,
    cost: f64,
    nfev: usize,
    /// SciPy's reason for the end (0: it used all the residuals it may).
    status: i64,
}

/// A recorded case: the curves its fits saw, its task, Python's fits in their order, and the residuals and
/// Jacobians noted at some of their starts.
struct Case {
    what: String,
    data: FitData,
    task: Task,
    fits: Vec<Fit>,
    model: Vec<&'static Value>,
}

impl Case {
    /// The counts Python fitted, from 1.
    fn counts(&self) -> usize {
        self.fits.iter().map(|f| f.n).max().unwrap_or(0)
    }

    /// Python's fits of n filters, in the order of their places.
    fn of(&self, n: usize) -> impl Iterator<Item = &Fit> {
        self.fits.iter().filter(move |f| f.n == n)
    }

    /// The fit Python kept for n filters: the lowest cost (the first of equals), or None when every place hit
    /// trouble.
    fn kept(&self, n: usize) -> Option<&End> {
        let mut best: Option<&End> = None;
        for end in self.of(n).filter_map(|f| f.end.as_ref()) {
            if end.cost.is_finite() && best.is_none_or(|b| end.cost < b.cost) {
                best = Some(end);
            }
        }
        best
    }
}

fn cases() -> Vec<Case> {
    let fx = fx();
    let grid = numbers(get(fx, "grid"));
    list(get(fx, "starts"))
        .iter()
        .map(|c| {
            let curves = get(get(fx, "curves"), get(c, "curves").as_str().expect("the curves' name"));
            let mut meas = numbers(get(curves, "meas"));
            if !get(c, "hole").is_null() {
                let hole = numbers(get(c, "hole"));
                for (m, f) in meas.iter_mut().zip(&grid) {
                    if *f >= hole[0] && *f <= hole[1] {
                        *m += hole[2];
                    }
                }
            }
            let p = get(c, "penalties");
            let penalties = Penalties { gain: number(p, "gain_penalty"), treble_guard: number(p, "treble_guard") };
            let band = pair(get(c, "band"));
            let data = FitData::new(&grid, &meas, &numbers(get(curves, "target")), band, number(c, "fs"), penalties);
            let t = get(c, "task");
            let sh = get(t, "shelves");
            let task = Task {
                counts: list(get(t, "counts")).iter().map(|n| n.as_i64().expect("a count") as usize).collect(),
                freq_low: number(t, "freq_low"),
                freq_high: number(t, "freq_high"),
                gain_min: number(t, "gain_min"),
                gain_max: number(t, "gain_max"),
                q_min: number(t, "q_min"),
                q_max: number(t, "q_max"),
                shelves: Shelves {
                    low: get(sh, "low").as_bool() == Some(true),
                    high: get(sh, "high").as_bool() == Some(true),
                    low_freq: pair(get(sh, "low_freq")),
                    high_freq: pair(get(sh, "high_freq")),
                },
                fight: number(t, "fight"),
                seed: 0,
            };
            let fits = list(get(c, "fits"))
                .iter()
                .map(|f| Fit {
                    n: get(f, "n").as_i64().expect("a count") as usize,
                    kinds: list(get(f, "types"))
                        .iter()
                        .map(|k| Kind::of(k.as_str().expect("a type")).expect("a filter type"))
                        .collect(),
                    x0: numbers(get(f, "x0")),
                    end: f.get("x").map(|x| End {
                        x: numbers(x),
                        cost: number(f, "cost"),
                        nfev: get(f, "nfev").as_i64().expect("a number of residuals") as usize,
                        status: get(f, "status").as_i64().expect("SciPy's status"),
                    }),
                })
                .collect();
            Case {
                what: get(c, "what").as_str().expect("what the case shows").to_owned(),
                data,
                task,
                fits,
                model: list(get(c, "model")).iter().collect(),
            }
        })
        .collect()
}

/// The largest difference between two lists of numbers (infinite when their lengths differ or one isn't a number).
fn apart(a: &[f64], b: &[f64]) -> f64 {
    let mut most = if a.len() == b.len() { 0.0 } else { f64::INFINITY };
    for (x, y) in a.iter().zip(b) {
        let d = (x - y).abs();
        most = if d.is_nan() { f64::INFINITY } else { most.max(d) };
    }
    most
}

/// A new filter's Q when the error is narrower than a fifth of an octave.
fn floor_q() -> f64 {
    let bw = 2f64.powf(0.2);
    bw.sqrt() / (bw - 1.0)
}

#[test]
fn starts_as_python() {
    // (each count from the fit Python kept before it, so a start is compared with Python's own start)
    let mut c = checks();
    let (mut wrong, mut starts, mut floor, mut shelves) = (Vec::new(), 0, 0, 0);
    for case in cases() {
        let mut growing = Growing::new(&case.data, &case.task, Method::Scipy);
        for n in 1..=case.counts() {
            let count = growing.count(n);
            let ours = growing.starts(&count);
            let python: Vec<&Fit> = case.of(n).collect();
            for (i, fit) in python.iter().enumerate() {
                starts += 1;
                let lows = usize::from(case.task.shelves.low);
                let q = fit.x0[3 * (lows + n - 1) + 2].exp();
                floor += usize::from((q - floor_q()).abs() < 1e-9 && case.task.q_max > floor_q());
                shelves += usize::from(n == 1 && case.task.shelves.low && case.task.shelves.high);
                let d = ours.get(i).map_or(f64::INFINITY, |x| apart(x, &fit.x0));
                if d > 1e-12 {
                    wrong.push((case.what.clone(), n, i, d, ours.get(i).cloned(), fit.x0.clone()));
                }
            }
            if ours.len() != python.len() {
                wrong.push((case.what.clone(), n, ours.len(), f64::NAN, None, Vec::new()));
            }
            let Some(kept) = case.kept(n) else { break };
            growing.take(&count, &kept.x);
        }
    }
    c.check(
        "each count's starts as Python's: the places tried (where the error is largest, half an octave apart, up to \
         16 kHz), the new filter's gain and width (at least a fifth of an octave), the shelves from 105 Hz and 10 kHz, \
         0 dB, Q 0.7 (every recorded fit)",
        wrong.is_empty() && starts >= 20 && floor >= 1 && shelves >= 1,
        &(starts, floor, shelves, &wrong[..wrong.len().min(3)]),
    );
}

#[test]
fn residual_and_jacobian_as_python() {
    let mut c = checks();
    let (mut wrong, mut values) = (Vec::new(), 0);
    for case in cases() {
        for m in &case.model {
            let fit = &case.fits[get(m, "fit").as_i64().expect("a fit's place") as usize];
            let mut model = Model::new(&case.data, &fit.kinds, case.task.fight);
            let residual = model.residual(&fit.x0);
            let jacobian = model.jacobian(&fit.x0, &model.gains(&fit.x0));
            let python_residual = numbers(get(m, "residual"));
            let python_jacobian: Vec<Vec<f64>> = list(get(m, "jacobian")).iter().map(numbers).collect();
            if residual.len() != python_residual.len() || jacobian.nrows() != python_jacobian.len() {
                wrong.push((case.what.clone(), "sizes".to_owned(), f64::NAN, f64::NAN));
                continue;
            }
            for (i, (ours, python)) in residual.iter().zip(&python_residual).enumerate() {
                values += 1;
                if ours.to_bits() != python.to_bits() {
                    wrong.push((case.what.clone(), format!("residual {i}"), *ours, *python));
                }
            }
            for (i, row) in python_jacobian.iter().enumerate() {
                for (k, python) in row.iter().enumerate() {
                    values += 1;
                    let ours = jacobian.get((i, k)).copied().unwrap_or(f64::NAN);
                    if ours.to_bits() != python.to_bits() {
                        wrong.push((case.what.clone(), format!("Jacobian {i}, {k}"), ours, *python));
                    }
                }
            }
        }
    }
    c.check(
        "the residual and the Jacobian at Python's fit starts, bit for bit (a count's first start with the shelves at \
         0 dB, one with every filter fitted, one whose new filter starts at its Q limit)",
        wrong.is_empty() && values >= 3000,
        &(values, wrong.len(), &wrong[..wrong.len().min(4)]),
    );
}

#[test]
fn fits_as_python() {
    // (from the same start the two programs' fits end a little apart, as they add up in their own orders (numpy.rs)
    // and a fit's last steps change its cost by less than the tolerance: some end a few residuals sooner or later.
    // On the recorded fits the costs ended at most 1.5e-5 of Python's apart, the fit through the 20,000 dB hole;
    // 1.7e-6 the fit of 600 residuals; 1e-6 a first fit with shelves, which model.rs explains (measured 2026-12-20))
    let mut c = checks();
    let (mut wrong, mut fits, mut all_steps, mut trouble) = (Vec::new(), 0, 0, 0);
    let mut most = 0.0f64;
    for case in cases() {
        let growing = Growing::new(&case.data, &case.task, Method::Scipy);
        for (i, fit) in case.fits.iter().enumerate() {
            fits += 1;
            match (&fit.end, growing.fit(&growing.count(fit.n), &fit.x0, &|| false)) {
                (None, Err(Halt::Trouble)) => trouble += 1,
                (Some(end), Ok(s)) => {
                    let cost = (s.cost - end.cost).abs() / end.cost;
                    most = if cost.is_nan() { f64::INFINITY } else { most.max(cost) };
                    all_steps += usize::from(end.status == 0);
                    if cost.is_nan() || cost > 1e-4 || (end.status == 0 && s.nfev != end.nfev) {
                        wrong.push((case.what.clone(), i, s.nfev, end.nfev, cost));
                    }
                }
                (end, ours) => {
                    let nfev = ours.map_or(0, |s| s.nfev);
                    wrong.push((case.what.clone(), i, nfev, end.as_ref().map_or(0, |e| e.nfev), f64::NAN));
                }
            }
        }
    }
    println!("{fits} fits: their costs at most {most:.1e} of Python's apart");
    c.check(
        "each fit from Python's start ends near Python's end (its cost within 0.01 % of Python's), one that Python \
         stopped at its 600 residuals stops there too, and a start with numerical trouble is passed over as Python \
         passed it over (every recorded fit)",
        wrong.is_empty() && fits >= 25 && all_steps >= 1 && trouble >= 1,
        &(fits, all_steps, trouble, &wrong[..wrong.len().min(4)]),
    );
}

/// The filters of a fit's parameters as the app keeps them, within the count's bounds.
fn filters_of(case: &Case, n: usize, x: &[f64]) -> Vec<Filter> {
    let count = Growing::new(&case.data, &case.task, Method::Scipy).count(n);
    params_to_filters(&count.kinds, x, Some(&count.lb), Some(&count.ub))
}

/// Whether two counts' filters are alike: the same types in order, each frequency, gain and Q at most one rounding
/// step apart (1 Hz, 0.1 dB, 0.01).
fn alike(a: &[Filter], b: &[Filter]) -> bool {
    let near = |x: f64, y: f64, step: f64| (x - y).abs() <= step * 1.000001;
    a.len() == b.len()
        && a.iter().zip(b).all(|(x, y)| {
            x.kind == y.kind && near(x.freq, y.freq, 1.0) && near(x.gain, y.gain, 0.1) && near(x.q, y.q, 0.01)
        })
}

#[test]
fn grown_as_python() {
    // (each task grown by Rust from its own fits, not Python's. As the fits end a little apart, a value can round to
    // the next step: 4 of the 15 counts, measured 2026-12-20)
    let mut c = checks();
    let (mut wrong, mut counts, mut same, mut trouble) = (Vec::new(), 0, 0, 0);
    for case in cases() {
        let ours = grow(&case.data, &case.task, Method::Scipy, &mut Every).expect("the fits");
        for n in 1..=case.counts() {
            let python = case.kept(n).map(|e| filters_of(&case, n, &e.x));
            counts += 1;
            same += usize::from(ours.get(&n) == python.as_ref());
            trouble += usize::from(python.is_some() && case.of(n).any(|f| f.end.is_none()));
            let ok = match (ours.get(&n), &python) {
                (Some(a), Some(b)) => alike(a, b),
                (a, b) => a.is_none() && b.is_none(),
            };
            if !ok {
                wrong.push((case.what.clone(), n, ours.get(&n).cloned(), python));
            }
        }
        if ours.keys().any(|&n| n > case.counts()) {
            wrong.push((case.what.clone(), 0, None, None));
        }
    }
    println!("{counts} counts, {same} with exactly Python's filters");
    c.check(
        "each recorded task grown as Python grew it: the same counts, each with Python's filters (at most one rounding \
         step apart: 1 Hz, 0.1 dB, Q 0.01), also a count whose first place hit numerical trouble (its other place's \
         fit counts)",
        wrong.is_empty() && counts >= 15 && trouble >= 1,
        &(counts, trouble, &wrong[..wrong.len().min(2)]),
    );
}
