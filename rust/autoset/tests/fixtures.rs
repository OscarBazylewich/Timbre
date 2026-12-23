//! autoset against what the Python app does today (tests/fixtures/autoset.json, recorded by
//! rust/tools/record_autoset_fixtures.py from a copy of python-final): SciPy's peaks and widths, the top of a file's
//! data, the analysis of every sample pair and of odd curves (from the curves Python saw, and from the files as Rust
//! loads them), its key, the plans and eq_auto's answers for those, for every EQ app and layout and for made-up
//! analyses that make every kind of note, the texts of what a run tries, the time estimate and its learning in
//! timing.json, and the time's words.
//!
//! Values and words are compared as their JSON text (json.dumps'), so key order and 20 against 20.0 count; numbers
//! that are maths within 1e-9 (the correction and the spread, recorded to 10 places, within 1e-9 of their value).

use std::path::Path;

use autoset::peaks::{find_peaks, local_maxima, peak_widths, prominences};
use autoset::{Analysis, Costs, Timing, analyse, analysis_key, auto_result_on, describe, describe_short, plan};
use base::files;
use base::pyjson::{self, Style, Value};
use eqset::settings::{self, set_path};
use testkit::{checks, session};

fn fx() -> &'static Value {
    testkit::fixture_as_recorded(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures").join("autoset.json"),
    )
}

fn get<'a>(v: &'a Value, key: &str) -> &'a Value {
    v.get(key).unwrap_or_else(|| panic!("the fixture has no {key}"))
}

fn list(v: &Value) -> &[Value] {
    v.as_list().expect("a list in the fixture")
}

fn text(v: &Value) -> &str {
    v.as_str().expect("a text in the fixture")
}

/// A recorded number: a number, or the words NaN, Infinity and -Infinity.
fn number(v: &Value) -> f64 {
    match v {
        Value::Str(s) if s == "NaN" => f64::NAN,
        Value::Str(s) if s == "Infinity" => f64::INFINITY,
        Value::Str(s) if s == "-Infinity" => f64::NEG_INFINITY,
        v => eqset::py::as_f64(v).expect("a number in the fixture"),
    }
}

fn numbers(v: &Value) -> Vec<f64> {
    list(v).iter().map(number).collect()
}

fn indexes(v: &Value) -> Vec<usize> {
    list(v).iter().map(|x| x.as_i64().expect("an index") as usize).collect()
}

fn dumps(v: &Value) -> String {
    pyjson::dumps(v, &Style::COMPACT)
}

fn json_of<T: serde::Serialize>(t: &T) -> Value {
    pyjson::to_value(t).expect("a value")
}

/// Settings as a run gets them: with_auto of the settings given.
fn settings_of(user: &Value) -> Value {
    settings::with_auto(user)
}

fn with_cores(cfg: &Value) -> Value {
    let mut cfg = cfg.clone();
    set_path(&mut cfg, "performance.cores", Value::Int(get(fx(), "cores").as_i64().expect("cores")));
    cfg
}

/// How far apart two numbers are: 0 when equal (two NaNs too), infinite when only one is NaN.
fn gap(x: f64, y: f64) -> f64 {
    if x == y || (x.is_nan() && y.is_nan()) {
        0.0
    } else {
        let d = (x - y).abs();
        if d.is_nan() { f64::INFINITY } else { d }
    }
}

/// The largest difference between two lists of numbers (infinite when their lengths differ).
fn apart(a: &[f64], b: &[f64]) -> f64 {
    if a.len() != b.len() {
        return f64::INFINITY;
    }
    a.iter().zip(b).map(|(x, y)| gap(*x, *y)).fold(0.0, f64::max)
}

/// A timing.json that isn't there: the costs' own factors.
fn no_timing() -> &'static Timing {
    static NONE: std::sync::OnceLock<Timing> = std::sync::OnceLock::new();
    NONE.get_or_init(|| Timing::new(session().folder("no timing").join(autoset::TIMING_FILE), Costs::PYTHON))
}

fn read_fr(path: &Path) -> String {
    files::read_fr(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// A case's measurement texts and target text, as the app read them: the sample files (read here as the app reads
/// them), or the texts the recorder made; the target's converted text when the rig conversion applied.
fn texts_of(case: &Value) -> (Vec<String>, String) {
    let samples = testkit::samples();
    let meas = match case.get("texts") {
        Some(Value::List(texts)) => texts.iter().map(|t| text(t).to_owned()).collect(),
        _ => {
            let files = list(get(case, "files"));
            let folder = samples.join("measurements").join(text(&files[0]));
            list(&files[1]).iter().map(|n| read_fr(&folder.join(text(n)))).collect()
        }
    };
    let target = match case.get("target_text") {
        Some(Value::Str(t)) => t.clone(),
        _ => read_fr(&samples.join("targets").join(text(get(case, "target")))),
    };
    (meas, target)
}

/// The curves a case's analysis saw (recorded to 10 places).
fn recorded_curves(case: &Value) -> curves::Curves {
    let c = get(get(fx(), "curves"), text(get(case, "curves")));
    let channels: Vec<Vec<f64>> = list(get(c, "channels")).iter().map(numbers).collect();
    curves::Curves {
        f: numbers(get(fx(), "grid")),
        meas: numbers(get(c, "meas")),
        target: numbers(get(get(fx(), "targets"), text(get(case, "target_curve")))),
        n_files: channels.len(),
        channels,
        p_norm: 0.0,
        t_norm: 0.0,
    }
}

/// An analysis as JSON, its key left out (the recorder keeps it beside).
fn analysis_json(an: &Analysis) -> String {
    dumps(&json_of(&Analysis { key: None, ..an.clone() }))
}

#[test]
fn peaks_and_widths_as_scipy_finds_them() {
    let mut c = checks();
    let recs = list(get(fx(), "peaks"));
    let mut wrong = Vec::new();
    for (i, r) in recs.iter().enumerate() {
        let x = numbers(get(r, "x"));
        let maxima = local_maxima(&x);
        let prom = prominences(&x, &maxima);
        let found = find_peaks(&x, 1.0);
        let peaks: Vec<usize> = found.iter().map(|(p, _)| *p).collect();
        let kept: Vec<f64> = found.iter().map(|(_, p)| p.prominence).collect();
        let mut ok = maxima == indexes(get(r, "maxima"))
            && prom.iter().map(|p| p.prominence).collect::<Vec<_>>() == numbers(get(r, "prominences"))
            && prom.iter().map(|p| p.left_base).collect::<Vec<_>>() == indexes(get(r, "left_bases"))
            && prom.iter().map(|p| p.right_base).collect::<Vec<_>>() == indexes(get(r, "right_bases"))
            && peaks == indexes(get(r, "peaks"))
            && kept == numbers(get(r, "kept"));
        for rel in ["0.5", "1.0"] {
            let w = peak_widths(&x, &peaks, rel.parse().expect("a number"));
            let want: Vec<Vec<f64>> = list(get(r, &format!("widths {rel}"))).iter().map(numbers).collect();
            let got = [
                w.iter().map(|w| w.width).collect::<Vec<_>>(),
                w.iter().map(|w| w.height).collect(),
                w.iter().map(|w| w.left).collect(),
                w.iter().map(|w| w.right).collect(),
            ];
            ok &= want.len() == 4 && got.iter().zip(&want).all(|(g, w)| apart(g, w) <= 1e-9);
        }
        if !ok {
            wrong.push(i);
        }
    }
    c.check(
        "the peaks of every recorded array, their prominences and bases, those of prominence 1 or more, and their \
         widths at half and full height are SciPy's (within 1e-9)",
        wrong.is_empty() && recs.len() > 30,
        &wrong,
    );
}

#[test]
fn top_of_a_files_data() {
    let mut c = checks();
    let wrong: Vec<(String, f64, f64)> = list(get(fx(), "file_tops"))
        .iter()
        .map(|pair| {
            let p = list(pair);
            (text(&p[0]).to_owned(), autoset::file_top(text(&p[0])), number(&p[1]))
        })
        .filter(|(_, got, want)| got != want)
        .collect();
    c.check(
        "the top of a file's data: the first number of each line that has a second, as Python's expression finds it \
         (Unicode spaces and digits, one column, exponents, separators, none found: 20 kHz)",
        wrong.is_empty(),
        &wrong,
    );
}

#[test]
fn analyses_of_the_curves_python_saw() {
    let mut c = checks();
    let mut wrong = Vec::new();
    for case in list(get(fx(), "cases")) {
        let what = text(get(case, "what"));
        let cfg = settings_of(get(case, "settings"));
        let (meas, _) = texts_of(case);
        let refs: Vec<&str> = meas.iter().map(String::as_str).collect();
        let tops: Vec<f64> = refs.iter().map(|t| autoset::file_top(t)).collect();
        let got = analyse(&cfg, &recorded_curves(case), &refs);
        let want = match case.get("error") {
            Some(Value::Str(words)) => Err(words.clone()),
            _ => Ok(dumps(get(case, "analysis"))),
        };
        let got_json = got.as_ref().map(analysis_json).map_err(Clone::clone);
        if got_json != want || tops != numbers(get(case, "tops")) {
            wrong.push((what.to_owned(), got_json, want));
        }
    }
    c.check(
        "the analysis of every sample pair (its settings variants too) and of the odd curves, from the curves Python \
         saw: Python's, value for value",
        wrong.is_empty(),
        &wrong,
    );
}

#[test]
fn correction_and_spread_as_numpy_works_them_out() {
    let mut c = checks();
    let mut worst = (0.0f64, 0.0f64);
    for case in list(get(fx(), "cases")) {
        let curves = recorded_curves(case);
        let want = numbers(get(
            get(fx(), "devs"),
            &format!("{} | {}", text(get(case, "curves")), text(get(case, "target_curve"))),
        ));
        worst.0 = worst.0.max(apart(&autoset::correction(&curves), &want));
        if let Some(spread) = get(get(get(fx(), "curves"), text(get(case, "curves"))), "spread").as_list() {
            let want: Vec<f64> = spread.iter().map(number).collect();
            let got = autoset::spread(&curves).unwrap_or_default();
            worst.1 = worst.1.max(apart(&got, &want));
        }
    }
    c.check(
        "the correction smoothed over 1/12 octave and the files' spread smoothed over 1/3 octave are NumPy's within \
         1e-9",
        worst.0 <= 1e-9 && worst.1 <= 1e-9,
        &worst,
    );
}

#[test]
fn analyses_of_the_files_as_rust_loads_them() {
    // (the app's way: the files read and their curves made by the curves crate, then analysed)
    let mut c = checks();
    let mut wrong = Vec::new();
    let mut tried = 0;
    for case in list(get(fx(), "cases")) {
        let cfg = settings_of(get(case, "settings"));
        let default_site = cfg.get("site") == settings::defaults().get("site")
            && cfg.get("target_adjust") == settings::defaults().get("target_adjust");
        if !default_site || case.get("error").is_some_and(|e| !e.is_null()) {
            continue;
        }
        tried += 1;
        let (meas, target) = texts_of(case);
        let refs: Vec<&str> = meas.iter().map(String::as_str).collect();
        let curves = curves::load_curves(&curves::Site::default(), &curves::TargetAdjust::default(), &refs, &target)
            .expect("the case's curves");
        let got = analyse(&cfg, &curves, &refs).map(|a| analysis_json(&a));
        let want = dumps(get(case, "analysis"));
        if got.as_ref() != Ok(&want) {
            wrong.push((text(get(case, "what")).to_owned(), got, want));
        }
    }
    c.check(
        "the analysis of every sample pair and of the odd curves, from the files as the app reads and loads them: \
         Python's",
        wrong.is_empty() && tried >= 15,
        &(tried, wrong),
    );
}

#[test]
fn analysis_keys() {
    let mut c = checks();
    let wrong: Vec<(String, String, String)> = list(get(fx(), "cases"))
        .iter()
        .filter_map(|case| {
            let cfg = settings_of(get(case, "settings"));
            let (meas, target) = texts_of(case);
            let refs: Vec<&str> = meas.iter().map(String::as_str).collect();
            let got = analysis_key(&cfg, &refs, &target);
            let want = text(get(case, "key")).to_owned();
            (got != want).then(|| (text(get(case, "what")).to_owned(), got, want))
        })
        .collect();
    c.check("the analysis's key of every case is 1.7.17's (sha1 of the same JSON text)", wrong.is_empty(), &wrong);
}

/// The shelves of a run of these settings.
fn shelves_of(cfg: &Value) -> i64 {
    let bf = eqset::layouts::device_settings(get(cfg, "best_fit"));
    ["low_shelf", "high_shelf"].iter().filter(|k| bf.get(k) == Some(&Value::Bool(true))).count() as i64
}

/// A text of what a run tries as 1.7.17 wrote it: its numbers of filters without the shelves, which it left out.
fn without_shelves(said: &str, shelves: i64) -> String {
    let words: Vec<&str> = said.split(' ').collect();
    let of_filters = |i: usize| words.get(i + 1).is_some_and(|w| w.starts_with("filter"));
    let mut out: Vec<String> = Vec::new();
    for (i, word) in words.iter().enumerate() {
        let counts = of_filters(i) || (words.get(i + 1) == Some(&"to") && of_filters(i + 2));
        out.push(match word.parse::<i64>() {
            Ok(n) if counts => (n - shelves).to_string(),
            _ if *word == "filters" && out.last().is_some_and(|n| n == "1") => "filter".to_owned(),
            _ => (*word).to_owned(),
        });
    }
    out.join(" ")
}

/// eq_auto's answer as recorded: without the values, notes and analysis (the plan and the analysis hold them), with
/// the workers Python counted.
fn auto_json(cfg: &Value, an: &Analysis, workers: usize, plan_values: &Value) -> Result<String, String> {
    let got = auto_result_on(cfg, Some(an), no_timing(), workers);
    let mut v = json_of(&got);
    let Value::Dict(d) = &mut v else { return Err("not an object".to_owned()) };
    let values = d.shift_remove("values").unwrap_or_default();
    let want_values = if got.enabled { plan_values.clone() } else { Value::Dict(Default::default()) };
    if values != want_values || d.shift_remove("analysis") != Some(json_of(an)) {
        return Err(format!("values or analysis not the plan's: {}", dumps(&values)));
    }
    d.shift_remove("notes");
    let mut run = cfg.clone();
    if let Value::Dict(values) = &want_values {
        for (k, v) in values {
            set_path(&mut run, k, v.clone());
        }
    }
    for key in ["search", "short"] {
        let said = without_shelves(d.get(key).and_then(Value::as_str).unwrap_or(""), shelves_of(&run));
        d.insert(key.to_owned(), Value::from(said));
    }
    d.insert("workers".to_owned(), Value::Int(workers as i64));
    Ok(dumps(&v))
}

fn workers_of(auto: &Value) -> usize {
    get(auto, "workers").as_i64().expect("workers") as usize
}

fn analysis_from(v: &Value) -> Analysis {
    pyjson::from_value(v.clone()).expect("an analysis")
}

#[test]
fn plans_and_automatic_answers_of_the_cases() {
    let mut c = checks();
    let mut wrong = Vec::new();
    for case in list(get(fx(), "cases")) {
        let Some(want_plan) = case.get("plan") else { continue };
        let cfg = settings_of(get(case, "settings"));
        let an = analysis_from(get(case, "analysis"));
        let p = json_of(&plan(&cfg, &an));
        let auto = get(case, "auto");
        let got_auto = auto_json(&with_cores(&cfg), &an, workers_of(auto), get(want_plan, "values"));
        if dumps(&p) != dumps(want_plan) || got_auto.as_ref() != Ok(&dumps(auto)) {
            wrong.push((text(get(case, "what")).to_owned(), dumps(&p), got_auto));
        }
    }
    c.check(
        "the automatic values and notes, and eq_auto's answer (what a run tries, its time), of every sample pair and \
         odd curves: Python's",
        wrong.is_empty(),
        &wrong,
    );
}

#[test]
fn plans_for_every_eq_app_and_layout() {
    let mut c = checks();
    let cases: Vec<(String, Value)> = list(get(fx(), "cases"))
        .iter()
        .filter(|k| text(get(k, "what")).ends_with("| the defaults"))
        .map(|k| (text(get(k, "what")).trim_end_matches(" | the defaults").to_owned(), get(k, "analysis").clone()))
        .collect();
    let mut wrong = Vec::new();
    let apps = list(get(fx(), "apps"));
    for rec in apps {
        let pair = text(get(rec, "pair"));
        let an = analysis_from(&cases.iter().find(|(w, _)| w == pair).expect("the pair's analysis").1);
        let cfg = settings_of(get(rec, "settings"));
        let p = json_of(&plan(&cfg, &an));
        let auto = get(rec, "auto");
        let got_auto = auto_json(&with_cores(&cfg), &an, workers_of(auto), get(get(rec, "plan"), "values"));
        if dumps(&p) != dumps(get(rec, "plan")) || got_auto.as_ref() != Ok(&dumps(auto)) {
            wrong.push((dumps(get(rec, "settings")), dumps(&p), got_auto));
        }
    }
    c.check(
        "the automatic values, notes and eq_auto's answer of two sample pairs for every EQ app and every layout: \
         Python's",
        wrong.is_empty() && apps.len() > 100,
        &wrong,
    );
}

#[test]
fn every_kind_of_note() {
    let mut c = checks();
    let made_up = list(get(fx(), "made_up"));
    let users = list(get(fx(), "note_settings"));
    let mut wrong = Vec::new();
    for rec in list(get(fx(), "notes")) {
        let an = analysis_from(&made_up[get(rec, "analysis").as_i64().expect("an index") as usize]);
        let cfg = settings_of(&users[get(rec, "settings").as_i64().expect("an index") as usize]);
        let p = json_of(&plan(&cfg, &an));
        let auto = get(rec, "auto");
        let got_auto = auto_json(&with_cores(&cfg), &an, workers_of(auto), get(get(rec, "plan"), "values"));
        if dumps(&p) != dumps(get(rec, "plan")) || got_auto.as_ref() != Ok(&dumps(auto)) {
            wrong.push((dumps(get(rec, "analysis")), dumps(get(rec, "settings")), dumps(&p), got_auto));
        }
    }
    c.check(
        "the automatic values and every kind of note (fit ranges, peaks, Q, gains, the low shelf, an EQ app's limits, \
         graphic layouts, FxSound, values moved past yours) of made-up analyses: Python's",
        wrong.is_empty(),
        &wrong,
    );
}

#[test]
fn texts_of_what_a_run_tries() {
    let mut c = checks();
    let mut wrong = Vec::new();
    for rec in list(get(fx(), "describe")) {
        let mut cfg = with_cores(&settings_of(get(rec, "settings")));
        if let Some(Value::Dict(then)) = rec.get("then") {
            for (k, v) in then {
                set_path(&mut cfg, &format!("best_fit.{k}"), v.clone());
            }
        }
        let est = no_timing().estimate_on(&cfg, get(rec, "workers").as_i64().expect("workers") as usize);
        let [search, short] = [describe(&cfg), describe_short(&cfg)].map(|s| without_shelves(&s, shelves_of(&cfg)));
        // (where Python stopped with an error, max() of no filter counts, Rust says words: what a run of no filter
        // counts would be)
        let ok = |want: &Value, got: &str| want.as_str().is_some_and(|w| w.starts_with("error: ") || w == got);
        let est_ok = match get(rec, "estimate") {
            Value::Str(w) => w.starts_with("error: ") && est.is_finite(),
            v => gap(number(v), est) <= 1e-9,
        };
        if !(ok(get(rec, "search"), &search) && ok(get(rec, "short"), &short) && est_ok) {
            wrong.push((text(get(rec, "what")).to_owned(), search, short, est));
        }
    }
    c.check(
        "the whole and the short text of what a run tries, and its time, for test_autoset.py's settings: Python's \
         (where Python stopped with an error, words)",
        wrong.is_empty(),
        &wrong,
    );
}

#[test]
fn time_estimate_learned_and_read_as_python_does() {
    let mut c = checks();
    let t = get(fx(), "timing");
    let path = session().folder("timing").join(autoset::TIMING_FILE);
    let timing = Timing::new(path.clone(), Costs::PYTHON);
    let runs = get(t, "runs");
    let run = |name: &str| {
        let r = get(runs, name);
        (get(r, "settings").clone(), get(r, "workers").as_i64().expect("workers") as usize)
    };
    let estimates_apart = |want: &Value| -> f64 {
        let Value::Dict(d) = want else { return f64::INFINITY };
        d.iter()
            .map(|(name, v)| {
                let (cfg, workers) = run(name);
                gap(timing.estimate_on(&cfg, workers), number(v))
            })
            .fold(0.0, f64::max)
    };
    let mut wrong = Vec::new();
    for step in list(get(t, "steps")) {
        if let Some(name) = get(step, "learned").as_str() {
            let (cfg, workers) = run(name);
            timing.learn_on(&cfg, workers, number(get(step, "seconds"))).expect("timing.json saved");
        }
        let file = files::read(&path).ok();
        let want_file = get(step, "file").as_str().map(str::to_owned);
        let off = estimates_apart(get(step, "estimates"));
        if file != want_file || off > 1e-9 {
            wrong.push((dumps(get(step, "learned")), file, want_file, off));
        }
    }
    c.check(
        "the time estimates before and after each run learned from (a short run and fixed bands not; the factor kept \
         between 0.3 and 60), and timing.json's bytes after each: 1.7.17's",
        wrong.is_empty(),
        &wrong,
    );
    let mut wrong = Vec::new();
    for rec in list(get(t, "read")) {
        files::write_atomic(&path, text(get(rec, "text")).as_bytes()).expect("a file written");
        let k = timing.factors();
        let want = get(rec, "factors");
        let off = estimates_apart(get(rec, "estimates"));
        if !(gap(k.fit_k, number(get(want, "fit_k"))) == 0.0
            && gap(k.grow_k, number(get(want, "grow_k"))) == 0.0
            && off <= 1e-9)
        {
            wrong.push((text(get(rec, "text")).to_owned(), k, off));
        }
    }
    c.check(
        "the factors read from timing.json of every form (an old key, true, a text, not an object, broken, past any \
         float, NaN, another key, a byte-order mark, negative, empty): 1.7.17's",
        wrong.is_empty(),
        &wrong,
    );
}

#[test]
fn time_in_words() {
    let mut c = checks();
    let wrong: Vec<(f64, String, String)> = list(get(fx(), "fmt_time"))
        .iter()
        .map(|p| {
            let p = list(p);
            (number(&p[0]), autoset::fmt_time(number(&p[0])), text(&p[1]).to_owned())
        })
        .filter(|(_, got, want)| got != want)
        .collect();
    c.check("the time of a run in words, around each of its limits: 1.7.17's", wrong.is_empty(), &wrong);
}
