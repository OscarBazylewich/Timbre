//! eqset against what the Python app does today (tests/fixtures/eqset.json, recorded by
//! rust/tools/record_eqset_fixtures.py from a copy of the app): the defaults and every table of the settings, with_auto
//! and clamp of hundreds of settings (the tests' and edge_probe.py's bad ones, older files, seeded random ones),
//! settings files loaded and saved, the EQ apps' and the layouts' lists, lines and bands, device_settings, and the
//! settings boxes' rules (lists read and shown, limits, a box typed in, left and stepped).
//!
//! A result is compared as its JSON text (json.dumps'), so key order and 20 against 20.0 count. Where Python stopped
//! with an error, the check says what Rust answers instead (forms.rs and py.rs say why).

use std::path::Path;
use std::sync::OnceLock;
use std::time::Duration;

use base::files;
use base::pyjson::{self, Style, Value};
use eqset::forms::{self, BoxKind, Limits, Stepped, Typed};
use eqset::py::{self, Num};
use eqset::settings::{self, LIMIT_PAIRS, Rules};
use eqset::{eq_apps, layouts};
use testkit::{checks, session};

fn fx() -> &'static Value {
    testkit::fixture(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures").join("eqset.json"))
}

fn part(a: &str, b: &str) -> &'static Value {
    fx().get(a).and_then(|x| x.get(b)).unwrap_or_else(|| panic!("the fixture has no {a}.{b}"))
}

fn list(v: &Value) -> &[Value] {
    v.as_list().expect("a list in the fixture")
}

fn text(v: &Value) -> &str {
    v.as_str().expect("a text in the fixture")
}

fn loads(t: &str) -> Value {
    pyjson::loads(t).expect("JSON in the fixture")
}

fn dumps(v: &Value) -> String {
    pyjson::dumps(v, &Style::COMPACT)
}

fn error(v: &Value) -> Option<&str> {
    v.get("error").and_then(Value::as_str)
}

/// The rules for the PC the fixtures were recorded for (its CPU count stood in).
fn rules() -> &'static Rules {
    static RULES: OnceLock<Rules> = OnceLock::new();
    RULES.get_or_init(|| Rules::for_cpus(fx().get("cpu_count").and_then(Value::as_i64).expect("cpu_count") as usize))
}

/// A result recorded as its changes from `base`: base with each change in its place (a key base hasn't goes after
/// base's keys, as Python's merge puts it).
fn with_changes(base: &Value, changes: &Value) -> Value {
    let mut out = base.clone();
    for change in list(changes) {
        let c = list(change);
        let keys: Vec<&str> = list(&c[0]).iter().map(text).collect();
        let (last, way) = keys.split_last().expect("a key");
        let mut at = &mut out;
        for k in way {
            at = match at {
                Value::Dict(d) => d.get_mut(*k).expect("a section the change goes in"),
                _ => panic!("a section the change goes in"),
            };
        }
        if let Value::Dict(d) = at {
            d.insert((*last).to_owned(), c[1].clone());
        }
    }
    out
}

/// A recorded result's JSON text (from its changes from `base`, or as recorded); None for an error.
fn recorded_text(outcome: &Value, base: &Value) -> Option<String> {
    if let Some(ch) = outcome.get("changes") {
        return Some(dumps(&with_changes(base, &loads(text(ch)))));
    }
    outcome.get("text").map(|t| text(t).to_owned())
}

/// The cases that differ: (what, got, wanted), the first few written out.
struct Diffs(Vec<String>, usize);

impl Diffs {
    fn new() -> Diffs {
        Diffs(Vec::new(), 0)
    }

    fn same(&mut self, what: &str, got: &str, want: &str) {
        self.1 += 1;
        if got != want {
            self.0.push(format!("{what}: got {got} wanted {want}"));
        }
    }

    fn ok(&self) -> bool {
        self.0.is_empty() && self.1 > 0
    }

    fn detail(&self) -> String {
        format!(
            "{} of {} differ: {}",
            self.0.len(),
            self.1,
            self.0.iter().take(4).cloned().collect::<Vec<_>>().join(" | ")
        )
    }
}

// ---------------------------------------------------------------- settings

#[test]
fn the_defaults_and_the_tables_as_recorded() {
    let mut c = checks();
    let want = text(part("settings", "defaults"));
    let got = pyjson::dumps(settings::defaults(), &Style::indent(2));
    c.check("settings: the defaults, as json.dumps writes them (key order, 20 and 20.0 apart)", got == want, &got);
    let t = part("settings", "tables");
    let table = |rows: &[(&str, settings::Limit)]| {
        Value::Dict(rows.iter().map(|(k, l)| ((*k).to_owned(), l.value())).collect())
    };
    let dict_of =
        |rows: &[(&str, &str)]| Value::Dict(rows.iter().map(|(k, v)| ((*k).to_owned(), Value::from(*v))).collect());
    let texts = |xs: &[&str]| Value::List(xs.iter().map(|&x| Value::from(x)).collect());
    let got: Vec<(&str, Value)> = vec![
        ("limits", table(rules().limits())),
        ("ui_limits", table(settings::UI_LIMITS)),
        ("limit_pairs", Value::List(LIMIT_PAIRS.iter().map(|p| p.value()).collect())),
        ("pair_names", dict_of(settings::PAIR_NAMES)),
        ("auto_names", dict_of(settings::AUTO_NAMES)),
        (
            "choices",
            Value::Dict(settings::choices().iter().map(|(k, v)| ((*k).to_owned(), Value::List(v.clone()))).collect()),
        ),
        ("text_lists", texts(settings::TEXT_LISTS)),
        ("priorities", texts(settings::PRIORITIES)),
        ("auto_paths", Value::Dict(settings::AUTO_PATHS.iter().map(|(k, p)| ((*k).to_owned(), texts(p))).collect())),
        ("all_auto_paths", texts(settings::all_auto_paths())),
        ("fixed", texts(settings::FIXED)),
        ("modes", dict_of(settings::MODES)),
    ];
    let mut d = Diffs::new();
    for (name, v) in &got {
        d.same(name, &dumps(v), &dumps(t.get(name).expect("a table")));
    }
    c.check(
        "settings: the limits, the other boxes' limits, pairs, names, choices, lists, automatic and fixed settings and \
         methods, as recorded",
        d.ok() && d.1 == t.as_dict().map_or(0, |x| x.len()),
        &d.detail(),
    );
}

#[test]
fn with_auto_and_clamp_as_recorded() {
    let mut c = checks();
    let defaults = settings::defaults();
    for (name, label, run) in [
        (
            "with_auto",
            "settings: with_auto of the tests' and edge_probe's settings, older files and seeded random ones gives \
             Python's settings, text for text",
            &(|user: &Value| rules().with_auto(user)) as &dyn Fn(&Value) -> Value,
        ),
        (
            "clamp",
            "settings: clamp of settings as they are (sections missing too) gives Python's settings, text for text",
            &|user: &Value| {
                let mut cfg = user.clone();
                rules().clamp(&mut cfg);
                cfg
            },
        ),
    ] {
        let mut d = Diffs::new();
        for case in list(part("settings", name)) {
            let case = list(case);
            let input = loads(text(&case[0]));
            let want = recorded_text(&case[1], defaults).expect("no error recorded");
            d.same(text(&case[0]), &dumps(&run(&input)), &want);
        }
        c.check(label, d.ok(), &d.detail());
    }
    // (Python stopped with OverflowError on a whole number past a float's range: the load of such a file failed)
    let huge = Value::BigInt(format!("1{}", "0".repeat(400)));
    let recorded: Vec<Option<&str>> = list(part("settings", "overflow")).iter().map(|x| error(&list(x)[1])).collect();
    let mut cores = Value::Dict(Default::default());
    py::set_path(&mut cores, "performance", Value::Dict(Default::default()));
    py::set_path(&mut cores, "performance.cores", huge.clone());
    let mut gains = Value::Dict(Default::default());
    py::set_path(&mut gains, "best_fit", Value::Dict(Default::default()));
    py::set_path(&mut gains, "best_fit.gain_max", Value::List(vec![Value::Int(6), huge]));
    let got = (
        py::get_path(&rules().with_auto(&cores), "performance.cores").cloned(),
        py::get_path(&rules().with_auto(&gains), "best_fit.gain_max").cloned(),
    );
    c.check(
        "settings: a whole number past a float's range (Python raised OverflowError there) is no number: the default",
        recorded == [Some("OverflowError"); 2]
            && got == (Some(Value::Int(0)), Some(Value::List(vec![Value::Int(6), Value::Int(9)]))),
        &(recorded, got),
    );
}

#[test]
fn pair_wrong_as_recorded() {
    let mut c = checks();
    let mut d = Diffs::new();
    for case in list(part("settings", "pair_wrong")) {
        let case = list(case);
        let mut cfg = rules().with_auto(&Value::Dict(Default::default()));
        for (path, v) in loads(text(&case[0])).as_dict().expect("the values set") {
            py::set_path(&mut cfg, path, v.clone());
        }
        for (pair, want) in LIMIT_PAIRS.iter().zip(list(&case[1])) {
            let got = settings::pair_wrong(&cfg, pair.lo, pair.hi, pair.strict);
            let want = if error(want).is_some() { None } else { want.as_bool() };
            d.same(&format!("{} {}", text(&case[0]), pair.lo), &format!("{got:?}"), &format!("{want:?}"));
        }
    }
    c.check("settings: which from/to pairs are in the wrong order, as recorded", d.ok(), &d.detail());
}

fn hex_bytes(h: &str) -> Vec<u8> {
    (0..h.len()).step_by(2).map(|i| u8::from_str_radix(&h[i..i + 2], 16).expect("hex")).collect()
}

fn names_in(folder: &Path) -> Vec<String> {
    let mut out: Vec<String> =
        std::fs::read_dir(folder).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    out.sort();
    out
}

fn said_under(folder: &Path) -> String {
    files::take_set_aside_files_under(folder)
        .iter()
        .map(|(p, b)| files::set_aside_words(p, b))
        .collect::<Vec<_>>()
        .join(" ")
}

#[test]
fn settings_files_loaded_as_recorded() {
    let mut c = checks();
    let root = session().folder("load");
    let mut d = Diffs::new();
    for case in list(part("settings", "load")) {
        let name = text(case.get("name").expect("a name"));
        let folder = root.join(name);
        files::make_folder(&folder).unwrap();
        let path = folder.join("settings.json");
        match name {
            "held by another program" => {
                let user = loads(r#"{"scoring": {"ear_db": 0.3}}"#);
                settings::save(&rules().with_auto(&user), &path).unwrap();
                let held = files::open_exclusive(&path).unwrap();
                let got = rules().load_waiting(&path, Duration::ZERO).err().map(|e| e.to_string());
                drop(held);
                let got = got.map(|w| w.replace(&path.display().to_string(), "{path}"));
                let want = case.get("said_error").and_then(Value::as_str).map(str::to_owned);
                d.same(name, &format!("{got:?}"), &format!("{want:?}"));
                let after = py::get_path(&rules().load(&path).unwrap(), "scoring.ear_db").cloned();
                d.same(&format!("{name}: after"), &format!("{after:?}"), &format!("{:?}", case.get("after").cloned()));
            }
            "missing" => {
                d.same(name, &dumps(&rules().load(&path).unwrap()), text(case.get("result").expect("result")));
            }
            "broken twice" => {
                for _ in 0..2 {
                    files::write_atomic(&path, b"{broken").unwrap();
                    rules().load_waiting(&path, Duration::ZERO).unwrap();
                }
                let want = dumps(case.get("said").expect("said"));
                d.same(&format!("{name}: said"), &dumps(&Value::from(said_under(&folder))), &want);
            }
            _ => {
                let raw = match case.get("hex").and_then(Value::as_str) {
                    Some(h) => hex_bytes(h),
                    None => {
                        let r = list(case.get("repeat").expect("repeat"));
                        text(&r[0]).repeat(r[1].as_i64().unwrap() as usize).into_bytes()
                    }
                };
                files::write_atomic(&path, &raw).unwrap();
                let got =
                    rules().load_waiting(&path, Duration::ZERO).map(|v| dumps(&v)).unwrap_or_else(|e| e.to_string());
                d.same(name, &got, text(case.get("result").expect("result")));
                d.same(
                    &format!("{name}: said"),
                    &dumps(&Value::from(said_under(&folder))),
                    &dumps(case.get("said").unwrap()),
                );
            }
        }
        let files: Vec<Value> = names_in(&folder).into_iter().map(Value::from).collect();
        d.same(&format!("{name}: files"), &dumps(&Value::List(files)), &dumps(case.get("files").expect("files")));
    }
    c.check(
        "settings: settings.json read in each encoding, broken, of another kind, nested too deep and held by another \
         program as recorded: the settings, the files left beside it and the words said",
        d.ok(),
        &d.detail(),
    );
}

#[test]
fn settings_saved_byte_for_byte() {
    let mut c = checks();
    let root = session().folder("save");
    let mut d = Diffs::new();
    for (i, case) in list(part("settings", "save")).iter().enumerate() {
        let path = root.join(i.to_string()).join("settings.json");
        settings::save(&loads(text(case.get("settings").unwrap())), &path).unwrap();
        let got = String::from_utf8_lossy(&std::fs::read(&path).unwrap()).into_owned();
        d.same(&i.to_string(), &got, text(case.get("bytes").unwrap()));
    }
    c.check(
        "settings: saved as 1.7.17 saves them, byte for byte (an indent of 2, \\u escapes, CRLF), the folder made",
        d.ok(),
        &d.detail(),
    );
}

// ---------------------------------------------------------------- the EQ apps and the layouts

fn opt_text(v: Option<&str>) -> Value {
    v.map_or(Value::Null, Value::from)
}

fn nums(xs: &[Num]) -> Value {
    Value::List(xs.iter().map(|x| x.value()).collect())
}

#[test]
fn eq_apps_as_recorded() {
    let mut c = checks();
    let fx_apps = fx().get("eq_apps").unwrap();
    let mut d = Diffs::new();
    let listing = pyjson::to_value(&eq_apps::listing()).unwrap();
    d.same("listing", &dumps(&listing), &dumps(fx_apps.get("listing").unwrap()));
    let choices = Value::List(eq_apps::choices().into_iter().map(Value::from).collect());
    d.same("choices", &dumps(&choices), &dumps(fx_apps.get("choices").unwrap()));
    for (key, want) in fx_apps.get("summary").unwrap().as_dict().unwrap() {
        d.same(&format!("summary {key}"), &eq_apps::summary(key), text(want));
    }
    for (key, want) in fx_apps.get("layout_key").unwrap().as_dict().unwrap() {
        d.same(&format!("layout_key {key}"), &eq_apps::layout_key(key), text(want));
    }
    for (key, want) in fx_apps.get("for_layout").unwrap().as_dict().unwrap() {
        d.same(&format!("for_layout {key}"), &dumps(&opt_text(eq_apps::for_layout(key))), &dumps(want));
    }
    for (key, want) in fx_apps.get("band_sets").unwrap().as_dict().unwrap() {
        let got = Value::Dict(
            eq_apps::band_sets(key)
                .iter()
                .map(|s| (s.count.to_string(), Value::List(vec![nums(&s.freqs), s.q.value()])))
                .collect(),
        );
        d.same(&format!("band_sets {key}"), &dumps(&got), &dumps(want));
    }
    c.check(
        "EQ apps: the list (every entry's words, kind, layout, file, note, source and sliders), the summaries, the \
         layouts the entries set and the entries that set each layout, and FxSound's band sets, as recorded",
        d.ok(),
        &d.detail(),
    );
}

#[test]
fn layouts_as_recorded() {
    let mut c = checks();
    let fl = fx().get("layouts").unwrap();
    let t = layouts::tables();
    let mut d = Diffs::new();
    let keys = |xs: &[String]| Value::List(xs.iter().map(|k| Value::from(k.as_str())).collect());
    d.same("keys", &dumps(&keys(&t.keys)), &dumps(fl.get("keys").unwrap()));
    d.same("app_keys", &dumps(&keys(&t.app_keys)), &dumps(fl.get("app_keys").unwrap()));
    let old = Value::Dict(
        layouts::OLD_KEYS.iter().map(|&k| (k.to_owned(), Value::from(layouts::old_key(k).unwrap()))).collect(),
    );
    d.same("old_keys", &dumps(&old), &dumps(fl.get("old_keys").unwrap()));
    let fixed = Value::Dict(
        t.fixed
            .iter()
            .map(|f| (f.key.clone(), Value::List(vec![Value::from(f.name.as_str()), nums(&f.freqs), f.q.value()])))
            .collect(),
    );
    d.same("fixed", &dumps(&fixed), &dumps(fl.get("fixed").unwrap()));
    for (key, want) in fl.get("devices").unwrap().as_dict().unwrap() {
        let got = layouts::device(key).map(layouts::Device::value).unwrap_or_default();
        d.same(&format!("device {key}"), &format!("{}", py::eq(&got, want)), "true");
    }
    d.same("devices", &t.devices.len().to_string(), &fl.get("devices").unwrap().as_dict().unwrap().len().to_string());
    let sliders = Value::Dict(
        t.sliders
            .iter()
            .map(|(k, s)| {
                let mut v = Value::Dict(Default::default());
                if let Some((lo, hi)) = s.gain {
                    py::set_path(&mut v, "gain", Value::List(vec![lo.value(), hi.value()]));
                }
                if let Some(step) = s.step {
                    py::set_path(&mut v, "step", step.value());
                }
                (k.clone(), v)
            })
            .collect(),
    );
    d.same("sliders_table", &dumps(&sliders), &dumps(fl.get("sliders_table").unwrap()));
    let counts = Value::Dict(
        t.counts
            .iter()
            .map(|(k, sets)| {
                let v = sets.iter().map(|s| (s.count.to_string(), Value::List(vec![nums(&s.freqs), s.q.value()])));
                (k.clone(), Value::Dict(v.collect()))
            })
            .collect(),
    );
    d.same("counts_table", &dumps(&counts), &dumps(fl.get("counts_table").unwrap()));
    d.same("listing", &dumps(&pyjson::to_value(&layouts::listing()).unwrap()), &dumps(fl.get("listing").unwrap()));
    for (key, want) in fl.get("per_key").unwrap().as_dict().unwrap() {
        let summary = layouts::summary(key).map_or(Value::Null, Value::from);
        let want_summary = match want.get("summary").unwrap() {
            s @ Value::Str(_) => s.clone(),
            // (Python raised KeyError for a key that is no layout)
            _ => Value::Null,
        };
        let got = [
            Value::from(layouts::name(key)),
            summary,
            Value::List(layouts::counts(key).into_iter().map(|n| Value::Int(n as i64)).collect()),
            Value::Bool(layouts::is_fixed(key)),
        ];
        let wanted = [
            want.get("name").unwrap().clone(),
            want_summary,
            want.get("counts").unwrap().clone(),
            want.get("is_fixed").unwrap().clone(),
        ];
        d.same(&format!("per_key {key}"), &dumps(&Value::List(got.to_vec())), &dumps(&Value::List(wanted.to_vec())));
    }
    for case in list(fl.get("listed").unwrap()) {
        let case = list(case);
        let values: Vec<f64> = list(&case[0]).iter().map(|v| py::as_f64(v).unwrap()).collect();
        d.same("listed", &layouts::listed(&values, text(&case[1])), text(&case[2]));
    }
    let base = loads(text(fl.get("device_base").unwrap()));
    let bf_of = |layout: &str, bands: &Value| {
        let mut bf = base.clone();
        py::set_path(&mut bf, "layout", Value::from(layout));
        py::set_path(&mut bf, "bands", bands.clone());
        bf
    };
    for case in list(fl.get("bands").unwrap()) {
        let case = list(case);
        let n = case[2].as_i64().map(|n| n as usize);
        let got = layouts::bands(&bf_of(text(&case[0]), &case[1]), n)
            .map(|(f, q)| Value::List(vec![Value::List(f.into_iter().map(Value::Float).collect()), Value::Float(q)]));
        d.same(&format!("bands {}", text(&case[0])), &format!("{}", got.is_some_and(|g| py::eq(&g, &case[3]))), "true");
    }
    for case in list(fl.get("sliders").unwrap()) {
        let case = list(case);
        let got = layouts::sliders(&bf_of(text(&case[0]), &case[1]))
            .map(|(lo, hi, step)| Value::List(vec![Value::Float(lo), Value::Float(hi), Value::Float(step)]));
        d.same(
            &format!("sliders {}", text(&case[0])),
            &format!("{}", got.is_some_and(|g| py::eq(&g, &case[2]))),
            "true",
        );
    }
    for case in list(fl.get("device_settings").unwrap()) {
        let case = list(case);
        let mut bf = with_changes(&base, &loads(text(&case[0])));
        for gone in list(&case[1]) {
            py::pop(&mut bf, text(gone));
        }
        let want = recorded_text(&case[2], &bf).expect("no error recorded");
        d.same(&format!("device_settings {}", text(&case[0])), &dumps(&layouts::device_settings(&bf)), &want);
    }
    c.check(
        "layouts: the keys, fixed bands, devices, sliders and band counts, the list, every layout's name, line and band \
         counts, bands and sliders of each fixed layout, and Best fit's settings kept within each device (216 cases \
         and every range moved past the device's), as recorded",
        d.ok(),
        &d.detail(),
    );
}

// ---------------------------------------------------------------- the settings boxes

fn box_limits() -> &'static [(&'static str, settings::Limit)] {
    static TABLE: OnceLock<Vec<(&'static str, settings::Limit)>> = OnceLock::new();
    TABLE.get_or_init(|| rules().box_limits())
}

fn limits_of(pairs: &str) -> Limits<'static> {
    let pairs = match pairs {
        "settings" => LIMIT_PAIRS,
        "tone" => forms::TONE_PAIRS,
        _ => &[],
    };
    Limits { table: box_limits(), pairs }
}

fn kind_of(word: &str) -> BoxKind {
    match word {
        "num" => BoxKind::Num,
        "intlist" => BoxKind::IntList,
        _ => BoxKind::NumList,
    }
}

fn event(name: &str, v: Value) -> Value {
    Value::List(vec![Value::from(name), v])
}

/// What Rust does where Python raised (or took "nan" as a list of numbers): the box's words for a text that isn't
/// a value of its kind.
fn bad_words(kind: BoxKind) -> &'static str {
    match kind {
        BoxKind::Num => forms::NUMBER_WORDS,
        BoxKind::IntList => forms::INTEGERS_WORDS,
        BoxKind::NumList => forms::NUMBERS_WORDS,
    }
}

/// Python stopped there with an error, or took "nan" in a list of numbers as a value.
fn python_wrong(events: &str) -> bool {
    events.contains("\"error\"") || events.contains("NaN")
}

fn typed_events(t: &Typed) -> Value {
    Value::List(match t {
        Typed::Bad { words } => vec![event("mark", Value::from(words.as_str()))],
        Typed::Use { value } => vec![event("mark", Value::Null), event("commit", value.clone())],
    })
}

fn left_events(l: &forms::Left) -> Value {
    let mut out = Vec::new();
    if let Some(v) = &l.value {
        out.push(event("commit", v.clone()));
    }
    if let Some(v) = &l.show {
        out.push(Value::List(vec![Value::from("show"), v.clone(), Value::Bool(false)]));
    }
    if let Some(w) = &l.say {
        out.push(event("say", Value::from(w.as_str())));
    }
    Value::List(out)
}

#[test]
fn box_words_and_lists_as_recorded() {
    let mut c = checks();
    let ff = fx().get("forms").unwrap();
    let mut d = Diffs::new();
    for case in list(ff.get("number_text").unwrap()) {
        let case = list(case);
        d.same(&format!("number_text {}", text(&case[0])), &forms::number_text(&loads(text(&case[0]))), text(&case[1]));
    }
    for case in list(ff.get("fmt_list").unwrap()) {
        let case = list(case);
        d.same(&format!("fmt_list {}", text(&case[0])), &forms::fmt_list(&loads(text(&case[0]))), text(&case[1]));
    }
    let mut raised = 0;
    for case in list(ff.get("parse_list").unwrap()) {
        let case = list(case);
        let got = forms::parse_list(text(&case[0]), case[1].as_bool().unwrap()).map_or(Value::Null, Value::List);
        let mut want = text(&case[2]).to_owned();
        if want.contains("\"error\"") {
            // (Python raised on "nan" and "inf" among whole numbers: no list)
            raised += 1;
            want = "null".to_owned();
        }
        d.same(&format!("parse_list {} {}", text(&case[0]), dumps(&case[1])), &dumps(&got), &want);
    }
    for (key, want) in ff.get("limits_text").unwrap().as_dict().unwrap() {
        d.same(&format!("limits_text {key}"), &limits_of("settings").text(key), text(want));
    }
    c.check(
        "settings boxes: numbers and lists as their boxes show them, lists read (\"4-10\", \"4, 6, 8\", digits and \
         spaces of any script, ranges of at most 61), and each box's limits in words, as recorded",
        d.ok() && raised == 7,
        &(d.detail(), raised),
    );
}

#[test]
fn box_limits_checked_and_clamped_as_recorded() {
    let mut c = checks();
    let ff = fx().get("forms").unwrap();
    let states: Vec<(String, Value)> =
        ff.get("states").unwrap().as_dict().unwrap().iter().map(|(k, v)| (k.clone(), loads(text(v)))).collect();
    let state = |name: &str| &states.iter().find(|(k, _)| k == name).expect("a state").1;
    let mut d = Diffs::new();
    let mut raised = 0;
    for case in list(ff.get("check").unwrap()) {
        let case = list(case);
        let (key, v) = (text(&case[0]), loads(text(&case[1])));
        let got = limits_of(text(&case[2])).check(key, &v, state(text(&case[3])));
        let got = got.map_or(Value::Null, |p| {
            Value::List(vec![
                Value::from(if p.kind == forms::ProblemKind::Range { "range" } else { "pair" }),
                Value::from(p.words),
            ])
        });
        let want = match error(&case[4]) {
            // (Python raised ValueError on an empty list in a pair: Rust finds no problem; on NaN in a whole-number
            // box: Rust says it isn't whole)
            Some(_) => {
                raised += 1;
                if dumps(&v).contains("NaN") {
                    format!("[\"range\", \"Integers only: {}\"]", limits_of("settings").text(key))
                } else {
                    "null".to_owned()
                }
            }
            None => text(&case[4]).to_owned(),
        };
        d.same(&format!("check {key} {} {} {}", text(&case[1]), text(&case[2]), text(&case[3])), &dumps(&got), &want);
    }
    for case in list(ff.get("clamp").unwrap()) {
        let case = list(case);
        let (key, v) = (text(&case[0]), loads(text(&case[1])));
        let got = dumps(&limits_of("settings").clamp(key, &v));
        let want = match error(&case[2]) {
            // (Python's round raised ValueError on NaN in a whole-number box: Rust leaves it)
            Some(_) => {
                raised += 1;
                text(&case[1]).to_owned()
            }
            None => text(&case[2]).to_owned(),
        };
        d.same(&format!("clamp {key} {}", text(&case[1])), &got, &want);
    }
    c.check(
        "settings boxes: a value's problem (past a limit, not whole, past its pair's other value, in Make an EQ's, \
         Listen's and the other boxes) and the value clamped, as recorded",
        d.ok() && raised == 28,
        &(d.detail(), raised),
    );
}

#[test]
fn boxes_typed_in_left_and_stepped_as_recorded() {
    let mut c = checks();
    let ff = fx().get("forms").unwrap();
    let states: Vec<(String, Value)> =
        ff.get("states").unwrap().as_dict().unwrap().iter().map(|(k, v)| (k.clone(), loads(text(v)))).collect();
    let state = |name: &str| &states.iter().find(|(k, _)| k == name).expect("a state").1;
    let mut d = Diffs::new();
    let mut differs = 0;
    for case in list(ff.get("reads").unwrap()) {
        let case = list(case);
        let kind = kind_of(text(&case[0]));
        let got = match forms::read_box(kind, text(&case[1])) {
            Ok(v) => event("read", v),
            Err(w) => event("read", Value::List(vec![Value::from("bad"), Value::from(w)])),
        };
        let mut want = text(&case[2]).to_owned();
        if python_wrong(&want) {
            differs += 1;
            want = format!("[[\"read\", [\"bad\", \"{}\"]]]", bad_words(kind));
        }
        d.same(&format!("read {} {:?}", text(&case[0]), text(&case[1])), &dumps(&Value::List(vec![got])), &want);
    }
    for case in list(ff.get("fields").unwrap()) {
        let case = list(case);
        let (path, kind, box_text) = (text(&case[0]), kind_of(text(&case[1])), text(&case[4]));
        let (limits, values) = (limits_of(text(&case[2])), state(text(&case[3])));
        let what = format!("{path} {:?} {}", box_text, text(&case[3]));
        let mut want = text(&case[5]).to_owned();
        if python_wrong(&want) {
            differs += 1;
            want = format!("[[\"mark\", \"{}\"]]", bad_words(kind));
        }
        d.same(
            &format!("typed {what}"),
            &dumps(&typed_events(&forms::typed(&limits, path, kind, box_text, values))),
            &want,
        );
        let mut want = text(&case[6]).to_owned();
        if python_wrong(&want) {
            want = "[]".to_owned();
        }
        d.same(
            &format!("left {what}"),
            &dumps(&left_events(&forms::left(&limits, path, kind, box_text, values))),
            &want,
        );
    }
    for case in list(ff.get("steps").unwrap()) {
        let case = list(case);
        let (path, box_text, n) = (text(&case[0]), text(&case[3]), case[4].as_i64().unwrap());
        let step = Num::of(&case[5]).unwrap();
        let got = forms::step(&limits_of(text(&case[1])), path, box_text, n, step, state(text(&case[2])));
        let events = Value::List(match got {
            Stepped::Nothing => Vec::new(),
            Stepped::ShowInUse { value } => {
                vec![Value::List(vec![Value::from("show"), value, Value::Bool(true)]), event("mark", Value::Null)]
            }
            Stepped::Use { text, value } => {
                vec![event("text", Value::from(text)), event("mark", Value::Null), event("commit", value)]
            }
        });
        d.same(&format!("step {path} {box_text:?} {n} {}", text(&case[2])), &dumps(&events), text(&case[6]));
    }
    c.check(
        "settings boxes: what a box does as you type in it, leave it (\"Adjusted to …\", an emptied box shows the value \
         in use) and step it with ↑ ↓, in Make an EQ's Settings, Adjust the target, Listen's tone, the filter editor \
         and the tracer, as recorded",
        d.ok(),
        &d.detail(),
    );
    // (inf in a number box, and nan or inf in a list of whole numbers, stopped Python's handler with an error;
    // nan in a list of numbers was taken as a value)
    c.check(
        "settings boxes: where Python's box handler stopped with an error, or took \"nan\" as a number, the box says \
         its words instead",
        differs == 83,
        &differs,
    );
}

#[test]
fn box_steps_and_choice_words_as_recorded() {
    let mut c = checks();
    let ff = fx().get("forms").unwrap();
    let steps = Value::Dict(forms::KEY_STEPS.iter().map(|(k, s)| ((*k).to_owned(), s.value())).collect());
    c.check(
        "settings boxes: the step of ↑ ↓ and the wheel in each number box of Settings, as recorded",
        dumps(&steps) == dumps(ff.get("key_steps").unwrap()),
        &dumps(&steps),
    );
    // (Adjust's Value boxes: tilt by 0.1 dB/oct, the gains by 0.5 dB; their rows in the recorded order)
    let rows: Vec<String> =
        list(ff.get("adjust_gains").unwrap()).iter().map(|g| format!("target_adjust.{}", text(g))).collect();
    let ours: Vec<String> = forms::ADJUST_STEPS.iter().map(|(k, _)| (*k).to_owned()).collect();
    let values: Vec<Num> = forms::ADJUST_STEPS.iter().map(|(_, s)| *s).collect();
    c.check(
        "settings boxes: Adjust the target's Value boxes step by 0.1 (tilt) or 0.5 dB, one for each of its rows",
        ours == rows && values[0] == Num::Float(0.1) && values[1..].iter().all(|s| *s == Num::Float(0.5)),
        &(ours, values),
    );
    let mut d = Diffs::new();
    for (path, want) in ff.get("choice_labels").unwrap().as_dict().unwrap() {
        let got = Value::List(
            settings::choices_of(path)
                .unwrap_or_default()
                .iter()
                .map(|x| Value::List(vec![x.clone(), Value::from(forms::choice_label(x))]))
                .collect(),
        );
        d.same(path, &dumps(&got), &dumps(want));
    }
    c.check(
        "settings boxes: the drop-downs' words for their numbers (0.707, 1, 48000), as recorded",
        d.ok(),
        &d.detail(),
    );
}

#[test]
fn settings_row_words_as_recorded() {
    let mut c = checks();
    let mut d = Diffs::new();
    for case in list(fx().get("forms").unwrap().get("lines").unwrap()) {
        let case = list(case);
        let cfg = rules().with_auto(&loads(text(&case[0])));
        let want = &case[1];
        let got = [
            ("adjusted", forms::adjusted_line(&cfg)),
            ("fixed_note", forms::fixed_note(&cfg)),
            ("fit_range", forms::fit_range_line(&cfg)),
        ];
        for (name, words) in got {
            d.same(&format!("{name} {}", text(&case[0])), &words, text(want.get(name).unwrap()));
        }
    }
    c.check(
        "settings boxes: the line under the Target row (\"Adjusted: tilt −1 dB/oct, bass +4 dB\"), a fixed-band app's \
         note and the Settings row's fit range, as recorded",
        d.ok(),
        &d.detail(),
    );
}
