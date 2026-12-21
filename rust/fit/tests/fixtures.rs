//! The fit's pieces against what the Python app does (tests/fixtures/fit.json, recorded by
//! rust/tools/record_fit_fixtures.py from a copy of python-final): the fit's parameters made into filters, the shelves'
//! Q range and the fit's bounds, the number of fits a run makes and its tasks. Filters and numbers are compared
//! exactly.

use std::path::Path;

use base::pyjson::{Dict, Value};
use fit::{Kind, Shelves, Task, bounds, fit_count, params_to_filters, shelf_q, tasks};
use testkit::checks;

fn fx() -> &'static Value {
    testkit::fixture(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures").join("fit.json"))
}

fn get<'a>(v: &'a Value, key: &str) -> &'a Value {
    v.get(key).unwrap_or_else(|| panic!("the fixture has no {key}"))
}

fn list(v: &Value) -> &Vec<Value> {
    v.as_list().expect("a list in the fixture")
}

fn numbers(v: &Value) -> Vec<f64> {
    list(v).iter().map(|x| x.as_f64().expect("a number in the fixture")).collect()
}

fn kinds(v: &Value) -> Vec<Kind> {
    list(v).iter().map(|k| Kind::of(k.as_str().expect("a type")).expect("a filter type")).collect()
}

/// A filter as fit.json holds it: [type, frequency, gain, Q].
fn filter_row(f: &curves::Filter) -> (String, f64, f64, f64) {
    (f.kind.clone(), f.freq, f.gain, f.q)
}

fn recorded_row(v: &Value) -> (String, f64, f64, f64) {
    let row = list(v);
    let n = |i: usize| row[i].as_f64().expect("a number");
    (row[0].as_str().expect("a type").to_owned(), n(1), n(2), n(3))
}

/// A task as fit.json's bounds cases hold it.
fn task(t: &Value) -> Task {
    let num = |key: &str| get(t, key).as_f64().expect("a number");
    let sh = get(t, "shelves");
    let pair = |key: &str| {
        let v = numbers(get(sh, key));
        [v[0], v[1]]
    };
    Task {
        counts: vec![1],
        freq_low: num("freq_low"),
        freq_high: num("freq_high"),
        gain_min: num("gain_min"),
        gain_max: num("gain_max"),
        q_min: num("q_min"),
        q_max: num("q_max"),
        shelves: Shelves {
            low: get(sh, "low").as_bool() == Some(true),
            high: get(sh, "high").as_bool() == Some(true),
            low_freq: pair("low_freq"),
            high_freq: pair("high_freq"),
        },
        fight: num("fight"),
        seed: 0,
    }
}

#[test]
fn parameters_made_filters_as_python() {
    let mut c = checks();
    let cases = list(get(fx(), "params_to_filters"));
    let mut wrong = Vec::new();
    for case in cases {
        let (lb, ub) = (get(case, "lb"), get(case, "ub"));
        let (lb, ub) =
            (if lb.is_null() { None } else { Some(numbers(lb)) }, if ub.is_null() { None } else { Some(numbers(ub)) });
        let got: Vec<_> =
            params_to_filters(&kinds(get(case, "types")), &numbers(get(case, "x")), lb.as_deref(), ub.as_deref())
                .iter()
                .map(filter_row)
                .collect();
        let want: Vec<_> = list(get(case, "filters")).iter().map(recorded_row).collect();
        if got != want {
            wrong.push((get(case, "what").as_str().unwrap_or("?").to_owned(), got, want));
        }
    }
    c.check(
        "the fit's parameters made filters as Python makes them (by frequency, near-identical peaking filters merged \
         within the gain limits, rounded, under 0.1 dB left out): every recorded case, the bench's and crafted ones",
        wrong.is_empty() && cases.len() >= 60,
        &(cases.len(), &wrong[..wrong.len().min(3)]),
    );
}

#[test]
fn shelf_q_and_bounds_as_python() {
    let mut c = checks();
    let cases = list(get(fx(), "shelf_q"));
    let wrong: Vec<_> = cases
        .iter()
        .filter_map(|case| {
            let (lo, hi) = (get(case, "q_min").as_f64()?, get(case, "q_max").as_f64()?);
            let got = shelf_q(lo, hi);
            let want = numbers(get(case, "range"));
            (got != (want[0], want[1])).then_some((lo, hi, got, want))
        })
        .collect();
    c.check(
        "a shelf's Q range as Python's: AutoEq's 0.4 to 0.7 within the app's Q range, the app's nearest Q when they \
         don't overlap (every recorded pair of Q limits)",
        wrong.is_empty() && cases.len() >= 30,
        &(cases.len(), &wrong),
    );
    let cases = list(get(fx(), "bounds"));
    let wrong: Vec<_> = cases
        .iter()
        .filter_map(|case| {
            let got = bounds(&kinds(get(case, "types")), &task(get(case, "task")));
            let want = (numbers(get(case, "lb")), numbers(get(case, "ub")), numbers(get(case, "scale")));
            (got != want).then_some((got, want))
        })
        .collect();
    c.check(
        "the fit's bounds and scales as Python's for shelves and peaking filters (log10 frequency, gain, ln Q; scaled \
         0.1, 1, 0.3)",
        wrong.is_empty() && cases.len() == 2,
        &wrong,
    );
}

/// Best fit's settings as a run has them: the base with the keys that device_settings changed.
fn with(base: &Value, out: &Value) -> Value {
    let mut bf: Dict = base.as_dict().expect("settings").clone();
    for (k, v) in out.as_dict().expect("settings") {
        bf.insert(k.clone(), v.clone());
    }
    Value::Dict(bf)
}

#[test]
fn fits_counted_as_python() {
    let mut c = checks();
    let ds = get(fx(), "device_settings");
    let base = get(ds, "base");
    let cases = list(get(ds, "cases"));
    let wrong: Vec<_> = cases
        .iter()
        .filter_map(|case| {
            let bf = with(base, get(case, "out"));
            let (got, want) = (fit_count(&bf), get(case, "fit_count").as_i64()?);
            let grows = get(case, "grows").as_bool() == Some(true);
            (got as i64 != want || !grows || tasks(&bf).len() != got).then_some((
                get(case, "layout").clone(),
                got,
                want,
            ))
        })
        .collect();
    c.check(
        "the fits of a run counted as Python counts them, one task each, for every EQ app with limits (each pair of \
         shelves, 3 lists of filter counts)",
        wrong.is_empty() && cases.len() == 216,
        &(cases.len(), &wrong),
    );
}

/// A result row's value (from the run's "same" when every row shares it).
fn row_value<'a>(results: &'a Value, row: &'a [Value], key: &str) -> Option<&'a Value> {
    match list(get(results, "columns")).iter().position(|c| c.as_str() == Some(key)) {
        Some(i) => row.get(i),
        None => get(results, "same").get(key),
    }
}

#[test]
fn a_runs_tasks_as_its_results() {
    // (each growing run's results: one task for each boost limit, Q limit and penalty its results were made with)
    let mut c = checks();
    let mut wrong = Vec::new();
    let mut runs = 0;
    for run in list(get(fx(), "runs")) {
        let bf = get(run, "fit_settings");
        if bf.is_null() {
            continue;
        }
        runs += 1;
        let results = get(run, "results");
        let rows = list(get(results, "rows"));
        let sorted = |mut v: Vec<(f64, f64, f64)>| {
            v.sort_by(|x, y| x.partial_cmp(y).expect("numbers"));
            v.dedup();
            v
        };
        let made = sorted(
            rows.iter()
                .filter_map(|row| {
                    let row = list(row);
                    let num = |key: &str| row_value(results, row, key).and_then(Value::as_f64);
                    Some((num("gain_max")?, num("q_max")?, num("fight")?))
                })
                .collect(),
        );
        let ours = sorted(tasks(bf).iter().map(|t| (t.gain_max, t.q_max, t.fight)).collect());
        let first = rows.first().map_or(&[][..], |r| &list(r)[..]);
        let shelf = |key: &str| row_value(results, first, key).and_then(Value::as_bool).unwrap_or(false);
        let shelves = tasks(bf).first().map(|t| (t.shelves.low, t.shelves.high));
        let count = get(run, "fit_count").as_i64().unwrap_or(-1);
        if made != ours || fit_count(bf) as i64 != count || shelves != Some((shelf("low_shelf"), shelf("high_shelf"))) {
            wrong.push((get(run, "name").clone(), made, ours));
        }
    }
    c.check(
        "a run's tasks: one for each boost limit, Q limit and penalty of its settings (as an EQ app's limits leave \
         them), the shelves it fits, as many as Python's fits (every recorded growing run)",
        wrong.is_empty() && runs >= 15,
        &(runs, &wrong),
    );
}

#[test]
fn the_widest_limits_first() {
    // (the bench's peaking tasks were made from the sample's automatic settings in the run's order)
    let mut c = checks();
    let b = get(fx(), "bench");
    let ours = tasks(get(b, "settings"));
    let recorded: Vec<Task> =
        list(get(b, "tasks")).iter().map(task).filter(|t| !t.shelves.low && !t.shelves.high).collect();
    let limits = |t: &Task| (t.freq_low, t.freq_high, t.gain_min, t.gain_max, t.q_min, t.q_max, t.fight);
    let got: Vec<_> = ours.iter().map(limits).collect();
    let want: Vec<_> = recorded.iter().map(limits).collect();
    let widest = got.windows(2).all(|w| (w[0].3, w[0].5) >= (w[1].3, w[1].5));
    c.check(
        "Best fit's tasks in the run's order: each boost limit from the largest, each Q limit from the largest, then \
         each penalty (the bench's 36 tasks)",
        got == want && widest && want.len() == 36,
        &(got.len(), want.len(), &got[..got.len().min(4)]),
    );
}
