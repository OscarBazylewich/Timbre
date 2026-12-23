//! The switcher against what the Python app does today (tests/fixtures/switcher.json, recorded by
//! rust/tools/record_switcher_fixtures.py from a copy of python-final): settings.json files read, started and saved;
//! config.txt through Set up and Remove; switcher.txt's text, ids, plain file names, profiles' file names and checked
//! records; devices grouped and ordered, and Windows' answers made endpoints; scenarios of steps on one Switcher, each
//! step's answer, what was told, what the screens read, switcher.txt and settings.json compared byte for byte; the
//! trial file at a start. Each case runs in a folder of its own ("{TOP}" in the recording); where 1.7.17 stopped with
//! an error, the case says what the new app does instead.

mod common;

use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use base::clock::FixedClock;
use base::files::{self, Kind};
use base::pyjson::{self, Dict, Style, Value};
use common::{counted, fake_apo, folder, put};
use switcher::devices::Device;
use switcher::{
    Apo, Endpoint, RenderKey, Section, StandIn, Switcher, Told, What, endpoints_from, file_name, group, playing_id,
    shown, sort_key, switcher_text,
};
use testkit::checks;

fn fx() -> &'static Value {
    testkit::fixture(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures").join("switcher.json"))
}

fn part(name: &str) -> &'static Value {
    fx().get(name).unwrap_or_else(|| panic!("the fixture has no {name}"))
}

fn list(v: &Value) -> &Vec<Value> {
    v.as_list().expect("a list in the fixture")
}

fn text(v: &Value) -> &str {
    v.as_str().expect("a text in the fixture")
}

fn field<'a>(v: &'a Value, key: &str) -> &'a Value {
    static NULL: Value = Value::Null;
    v.get(key).unwrap_or(&NULL)
}

fn s(t: &str) -> Value {
    Value::from(t)
}

fn dict(pairs: Vec<(&str, Value)>) -> Value {
    Value::Dict(pairs.into_iter().map(|(k, v)| (k.to_owned(), v)).collect::<Dict>())
}

fn texts<T: AsRef<str>>(items: &[T]) -> Value {
    Value::List(items.iter().map(|t| s(t.as_ref())).collect())
}

fn opt(t: Option<&str>) -> Value {
    t.map_or(Value::Null, s)
}

/// Whether two values are alike: numbers by value (an integer and the same float alike), objects with the same keys
/// in the same order.
fn same(got: &Value, want: &Value) -> bool {
    match (got, want) {
        (Value::Float(_) | Value::Int(_), Value::Float(_) | Value::Int(_)) => got.as_f64() == want.as_f64(),
        (Value::List(a), Value::List(b)) => a.len() == b.len() && a.iter().zip(b).all(|(x, y)| same(x, y)),
        (Value::Dict(a), Value::Dict(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|((ka, va), (kb, vb))| ka == kb && same(va, vb))
        }
        _ => got == want,
    }
}

fn shown_value(v: &Value) -> String {
    pyjson::dumps(v, &Style { ensure_ascii: false, ..Style::COMPACT })
}

/// The case's own folder in the forms the recorder wrote as "{TOP_JSON}", "{TOP_REPR}" and "{TOP}".
struct Top {
    plain: String,
    json: String,
    repr: String,
}

impl Top {
    fn new(top: &Path) -> Top {
        let plain = top.to_string_lossy().into_owned();
        let json = pyjson::dumps(&s(&plain), &Style::COMPACT);
        let repr = switcher::py::repr(&plain);
        Top { json: json[1..json.len() - 1].to_owned(), repr: repr[1..repr.len() - 1].to_owned(), plain }
    }

    fn unmask(&self, t: &str) -> String {
        t.replace("{TOP_JSON}", &self.json).replace("{TOP_REPR}", &self.repr).replace("{TOP}", &self.plain)
    }

    fn mask(&self, t: &str) -> String {
        t.replace(&self.json, "{TOP_JSON}").replace(&self.repr, "{TOP_REPR}").replace(&self.plain, "{TOP}")
    }
}

fn hex(t: &str) -> Vec<u8> {
    (0..t.len()).step_by(2).map(|i| u8::from_str_radix(&t[i..i + 2], 16).expect("hex in the fixture")).collect()
}

/// A recorded file's bytes ({"text": …} with the case's folder masked, or {"hex": …}); none for no file.
fn blob(v: &Value, top: &Top) -> Option<Vec<u8>> {
    if let Some(t) = v.get("text").and_then(Value::as_str) {
        return Some(top.unmask(t).into_bytes());
    }
    v.get("hex").and_then(Value::as_str).map(hex)
}

/// A file's bytes now, or none.
fn file(p: &Path) -> Option<Vec<u8>> {
    std::fs::read(p).ok()
}

fn lossy(b: &Option<Vec<u8>>) -> String {
    b.as_ref().map_or_else(|| "(no file)".to_owned(), |b| String::from_utf8_lossy(b).into_owned())
}

/// The fixed clock at the recorder's own time (its local minute, as recorded).
fn clock() -> Arc<FixedClock> {
    let stamp = text(part("stamp"));
    let n: Vec<u32> = stamp.split(['-', ' ', ':']).map(|p| p.parse().expect("a stamp's number")).collect();
    testkit::clock_at(n[0] as i32, n[1], n[2], n[3], n[4], 0)
}

/// A recorded endpoint [guid, name, conn, state, apo].
fn endpoint(v: &Value) -> Endpoint {
    let e = list(v);
    Endpoint::new(text(&e[0]), text(&e[1]), text(&e[2]), e[3].as_i64().unwrap_or(0) as u32, e[4] == Value::Bool(true))
}

fn endpoints(v: &Value) -> Vec<Endpoint> {
    v.as_list().map_or_else(Vec::new, |l| l.iter().map(endpoint).collect())
}

/// What went differently in one case, said once.
fn note(wrong: &mut Vec<String>, case: &str, what: &str, got: impl std::fmt::Debug, want: impl std::fmt::Debug) {
    wrong.push(format!("{case}: {what}: got {got:?}, recorded {want:?}"));
}

// ---------------------------------------------------------------- settings.json

/// The case where 1.7.17 kept a lone surrogate of a \u escape in a name: Rust text can't hold one, so it is U+FFFD here
/// (base::pyjson's one difference), and switcher.txt, which 1.7.17 then failed to write, is written with it.
const SURROGATE: &str = "a lone surrogate in a name";

/// `run` over every item on a few threads (testkit's pool size: the cases share nothing, each has its own folder), the
/// answers in the items' order.
fn in_parallel<R: Send>(items: &[Value], run: impl Fn(usize, &Value) -> R + Sync) -> Vec<R> {
    let next = AtomicUsize::new(0);
    let answers: Mutex<Vec<Option<R>>> = Mutex::new((0..items.len()).map(|_| None).collect());
    std::thread::scope(|scope| {
        for _ in 0..testkit::max_workers().clamp(1, items.len().max(1)) {
            scope.spawn(|| {
                loop {
                    let i = next.fetch_add(1, Ordering::SeqCst);
                    let Some(item) = items.get(i) else { break };
                    let answer = run(i, item);
                    answers.lock().unwrap()[i] = Some(answer);
                }
            });
        }
    });
    answers.into_inner().unwrap().into_iter().map(|a| a.expect("each case ran")).collect()
}

/// One settings case: what went differently, and the words of a case whose start 1.7.17 couldn't make.
fn settings_case(i: usize, case: &Value) -> (Vec<String>, Option<String>) {
    let mut wrong = Vec::new();
    let name = text(field(case, "name"));
    let top = folder(&format!("settings {i}"));
    let forms = Top::new(&top);
    let conf = fake_apo(&top);
    let data = top.join("data");
    files::make_folder(&data).unwrap();
    let path = data.join("settings.json");
    if let Some(input) = blob(field(case, "input"), &forms) {
        put(&path, &input);
    }
    if field(case, "aside") == &Value::Bool(true) {
        let history = put(&data.join("history.json"), b"{ damaged");
        files::read_json_kept(&history, Kind::List).unwrap();
    }
    let held = (field(case, "lock") == &Value::Bool(true)).then(|| files::open_exclusive(&path).unwrap());
    let playing = field(case, "playing").as_str();
    let devices = StandIn::new(endpoints(field(case, "endpoints")), playing);
    let made = Switcher::new(&path, Apo::new(Some(conf.clone()), None), Box::new(devices));
    drop(held);
    if let Some(raised) = case.get("raises") {
        // (1.7.17's start stopped with this error: here the settings are read, the value that stopped it dropped)
        let said = format!("{name}: 1.7.17 {}, here {}", text(raised), if made.is_ok() { "starts" } else { "fails" });
        if made.is_err() {
            note(&mut wrong, name, "the start", made.err(), text(raised));
        }
        return (wrong, Some(said));
    }
    let mut sw = made.unwrap_or_else(|e| panic!("{name}: the switcher didn't start: {e}"));
    sw.set_ids(counted());
    let problem = forms.mask(sw.problem());
    if problem != text(field(case, "problem")) {
        note(&mut wrong, name, "the problem's words", &problem, field(case, "problem"));
    }
    for (what, got) in [("read_only", sw.read_only()), ("hold", sw.hold())] {
        if Value::Bool(got) != *field(case, what) {
            note(&mut wrong, name, what, got, field(case, what));
        }
    }
    if file(&path) != blob(field(case, "after_start"), &forms) {
        note(&mut wrong, name, "the file after the start", lossy(&file(&path)), field(case, "after_start"));
    }
    if !same(&texts(&sw.listed()), field(case, "listed")) {
        note(&mut wrong, name, "the devices listed", sw.listed(), field(case, "listed"));
    }
    if opt(sw.playing_key()) != *field(case, "playing_key") {
        note(&mut wrong, name, "the device playing", sw.playing_key(), field(case, "playing_key"));
    }
    // (the start writes switcher.txt as the settings say, unless they couldn't be read)
    let start = if sw.problem().is_empty() { Value::Bool(sw.apply(false)) } else { Value::Null };
    let own = sw.apo().own().join("switcher.txt");
    let written = file(&own).map(|b| String::from_utf8_lossy(&b).into_owned());
    if name == SURROGATE {
        if start != Value::Bool(true) || !written.as_deref().is_some_and(|w| w.contains("# x\u{fffd}y: off")) {
            note(&mut wrong, name, "switcher.txt written with U+FFFD", &written, "a name with U+FFFD");
        }
    } else {
        if start != *field(case, "start") {
            note(&mut wrong, name, "the start's switcher.txt written", &start, field(case, "start"));
        }
        if opt(written.as_deref()) != *field(case, "switcher") {
            note(&mut wrong, name, "switcher.txt", &written, field(case, "switcher"));
        }
    }
    if field(case, "first") == &Value::Bool(true) {
        sw.first_start().unwrap();
    }
    let saved = sw.save().map(|()| s("saved"));
    if saved.as_ref().ok() != Some(field(case, "save")) {
        note(&mut wrong, name, "the save", saved.map_err(|e| e.to_string()), field(case, "save"));
    }
    let mut want = blob(field(case, "saved"), &forms);
    if name == SURROGATE {
        want = want.map(|w| String::from_utf8_lossy(&w).replace("\\ud800", "\\ufffd").into_bytes());
    }
    if file(&path) != want {
        note(&mut wrong, name, "the file saved", lossy(&file(&path)), lossy(&want));
    }
    let mut names: Vec<String> =
        std::fs::read_dir(&data).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    if !same(&texts(&names), field(case, "files")) {
        note(&mut wrong, name, "the data folder's files", names, field(case, "files"));
    }
    (wrong, None)
}

#[test]
fn settings_files_as_1_7_17_reads_starts_and_saves_them() {
    let mut c = checks();
    let answers = in_parallel(list(part("settings")), settings_case);
    let wrong: Vec<String> = answers.iter().flat_map(|(w, _)| w.clone()).collect();
    let stopped: Vec<String> = answers.iter().filter_map(|(_, s)| s.clone()).collect();
    c.check(
        "settings: each settings.json that 1.7.17 may find is read, started with and saved as 1.7.17 does it: the \
         problem's words, read-only and hold, the file after the start, the devices listed, switcher.txt at the start, \
         the first start's Features, the file saved, the .bad copies (recorded from 1.7.17)",
        wrong.is_empty(),
        &wrong,
    );
    c.check(
        "settings: the two files that stopped 1.7.17's start (a pre-amp too large for a float, a list among a device's \
         profiles) start here",
        stopped.len() == 2 && stopped.iter().all(|s| s.ends_with("starts")),
        &stopped,
    );
}

// ---------------------------------------------------------------- config.txt

/// The files the "includes" case's config.txt names (the recorder's INCLUDED and OUTSIDE).
fn included(conf: &Path) {
    for (name, eq) in [
        ("Mine.txt", "Preamp: -2 dB\n"),
        ("sub\\Deep.txt", "Filter 1: ON PK Fc 100 Hz Gain 1 dB Q 1\n"),
        ("NotEq.txt", "hello\n"),
        ("Device.txt", "Device: Speakers\nPreamp: -1 dB\n"),
        ("Spaced.txt", "Preamp: -4 dB\n"),
        ("EQ Switcher\\switcher.txt", "Device: {5}\nInclude: profiles\\EarPods.txt\n"),
    ] {
        put(&conf.join(name), eq.as_bytes());
    }
    let apo = conf.parent().unwrap();
    put(&apo.join("Outside.txt"), b"Preamp: -1 dB\n");
    put(&apo.parent().unwrap().join("Outside.txt"), b"Preamp: -1 dB\n");
    put(&conf.join("Big.txt"), &vec![0u8; 3_000_000]);
}

/// An answer as the recorder kept it: the value, or {"raises": …} for an error (compared as "an error").
fn answer<T>(got: std::io::Result<T>, value: impl FnOnce(T) -> Value) -> Value {
    match got {
        Ok(v) => value(v),
        Err(_) => dict(vec![("raises", s("an error"))]),
    }
}

fn alike(got: &Value, want: &Value) -> bool {
    match (got.get("raises"), want.get("raises")) {
        (Some(_), Some(_)) => true,
        _ => same(got, want),
    }
}

/// One config.txt case under 1.7.17's own names (some are recorded as UTF-16 bytes), set up and taken out, and set up without turning lines off: what went differently.
fn config_case(i: usize, case: &Value) -> Vec<String> {
    let mut wrong = Vec::new();
    let name = text(field(case, "name"));
    for way in ["install", "keep"] {
        let Some(want) = case.get(way) else { continue };
        let top = folder(&format!("config {i} {way}"));
        let forms = Top::new(&top);
        let conf = if name == "no config.txt" {
            let conf = top.join("apo").join("config");
            files::make_folder(&conf).unwrap();
            conf
        } else {
            fake_apo(&top)
        };
        if name == "includes" {
            included(&conf);
        }
        let a = Apo::new(Some(conf.clone()), None).named(true);
        if let Some(input) = blob(field(case, "input"), &forms) {
            put(&a.config_txt(), &input);
        }
        let backup = conf.join("config.txt.autoeq-studio-backup");
        // (answers, and files' bytes as they were at that point)
        let mut got: Vec<(&str, Value)> = Vec::new();
        let mut files_then: Vec<(&str, Option<Vec<u8>>)> = Vec::new();
        // (lines and paths with this case's folder written as the recorder wrote it)
        let lines = |l: Vec<String>| texts(&l.iter().map(|x| forms.mask(x)).collect::<Vec<_>>());
        if way == "install" {
            got.push(("found", Value::Bool(a.found())));
            got.push(("includes", answer(a.includes_studio(), Value::Bool)));
            got.push(("others", answer(a.read_config().map(|t| Apo::others_on(&t)), lines)));
            let referenced = a.referenced_files().map(|l| l.iter().map(|p| p.to_string_lossy().into_owned()).collect());
            got.push(("referenced", answer(referenced, lines)));
            got.push(("off", answer(a.install_line(true), lines)));
            files_then.push(("after", file(&a.config_txt())));
            files_then.push(("backup", file(&backup)));
            got.push(("again", answer(a.install_line(true), lines)));
            files_then.push(("after again", file(&a.config_txt())));
            got.push(("removed", answer(a.remove_line(), |()| s("done"))));
            files_then.push(("after remove", file(&a.config_txt())));
        } else {
            got.push(("off", answer(a.install_line(false), lines)));
            files_then.push(("after", file(&a.config_txt())));
        }
        let case_name = format!("{name} ({way})");
        for (what, value) in got {
            let Some(recorded) = want.get(what) else { continue };
            if !alike(&value, recorded) {
                note(&mut wrong, &case_name, what, shown_value(&value), shown_value(recorded));
            }
        }
        // (a file's bytes: compared as bytes, the recorded text with this case's folder)
        for (what, bytes) in files_then {
            let Some(recorded) = want.get(what) else { continue };
            let expected = blob(recorded, &forms);
            if bytes != expected {
                note(&mut wrong, &case_name, what, lossy(&bytes), lossy(&expected));
            }
        }
    }
    wrong
}

#[test]
fn config_txt_as_1_7_17_sets_it_up_and_takes_it_out() {
    let recorded = testkit::fixture_as_recorded(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures").join("switcher.json"),
    );
    let mut c = checks();
    let wrong: Vec<String> = in_parallel(list(recorded.get("config").expect("config")), config_case).concat();
    c.check(
        "config.txt: each config.txt (encodings, line ends, Timbre's line in any spelling, lines on and off, \
         includes) is read, set up twice, set up without turning lines off, and taken out as 1.7.17 does it, byte for \
         byte, with the copy kept and the EQ files offered (recorded from 1.7.17)",
        wrong.is_empty(),
        &wrong,
    );
}

// ---------------------------------------------------------------- texts

/// A recorded number (NaN and the infinities as their words).
fn number(v: &Value) -> f64 {
    match v.as_str() {
        Some("NaN") => f64::NAN,
        Some("Infinity") => f64::INFINITY,
        Some("-Infinity") => f64::NEG_INFINITY,
        _ => v.as_f64().expect("a number in the fixture"),
    }
}

#[test]
fn texts_as_1_7_17_writes_them() {
    let mut c = checks();
    let t = part("texts");
    let mut wrong = Vec::new();
    for group_ in list(field(t, "sections")) {
        let g = list(group_);
        let sections: Vec<Section> = list(&g[0])
            .iter()
            .map(|sec| {
                let p = list(sec);
                Section {
                    label: text(&p[0]).to_owned(),
                    guids: list(&p[1]).iter().map(|g| text(g).to_owned()).collect(),
                    file: p[2].as_str().map(str::to_owned),
                    preamp: p.get(3).map_or(0.0, number),
                }
            })
            .collect();
        let got = switcher_text(&sections, &switcher::apo::NEW);
        if got != text(&g[1]) {
            note(&mut wrong, "switcher.txt", "text", &got, text(&g[1]));
        }
    }
    c.check(
        "texts: switcher.txt's text of odd sections (names with line breaks, ids of other forms, files that aren't plain, \
         pre-amps near 0.05 dB, ties, NaN and the infinities) as 1.7.17 writes it",
        wrong.is_empty(),
        &wrong,
    );
    let ids: Vec<String> = list(field(t, "ids"))
        .iter()
        .filter(|p| Value::Bool(switcher::device_id_ok(text(&list(p)[0]))) != list(p)[1])
        .map(|p| text(&list(p)[0]).to_owned())
        .collect();
    c.check("texts: a device's id is one Windows gives as 1.7.17 tells it", ids.is_empty(), &ids);
    let plain: Vec<String> = list(field(t, "plain"))
        .iter()
        .filter(|p| Value::Bool(switcher::plain_profile_file(text(&list(p)[0]))) != list(p)[1])
        .map(|p| text(&list(p)[0]).to_owned())
        .collect();
    c.check(
        "texts: a profile's file is a plain name in the profiles folder as 1.7.17 tells it",
        plain.is_empty(),
        &plain,
    );
    let mut names = Vec::new();
    for p in list(field(t, "file names")) {
        let p = list(p);
        let got = file_name(text(&p[0]), text(&p[1]));
        if Value::from(got.as_str()) != p[2] {
            names.push(format!("{:?} {:?}: got {got:?}, recorded {:?}", text(&p[0]), text(&p[1]), p[2]));
        }
    }
    c.check(
        "texts: a profile's file name from its name (cut to 80 characters with its number after the cut, made safe, \
         never the switcher's own) as 1.7.17 makes it",
        names.is_empty(),
        &names,
    );
    let mut records = Vec::new();
    for p in list(field(t, "checked profiles")) {
        let p = list(p);
        let input = pyjson::loads(text(&p[1])).expect("a record in the fixture");
        let got = pyjson::dumps(
            &Value::Dict(switcher::settings::checked_profile(input.as_dict().unwrap())),
            &Style::indent(1),
        );
        if got != text(&p[2]) {
            records.push(format!("{}: got {got}, recorded {}", text(&p[0]), text(&p[2])));
        }
    }
    c.check(
        "texts: a profile's record from a settings file, its values of the types the app uses and its other keys in \
         their order, as 1.7.17 checks it",
        records.is_empty(),
        &records,
    );
    let defaults: Vec<Value> =
        switcher::settings::defaults().into_iter().map(|(k, v)| Value::List(vec![s(k), v])).collect();
    c.check(
        "texts: the switcher's own settings and their values at first, in 1.7.17's order",
        same(&Value::List(defaults.clone()), field(t, "defaults")),
        &defaults,
    );
}

// ---------------------------------------------------------------- devices

fn device_row(d: &Device) -> Value {
    Value::List(vec![s(&d.key), s(&d.label()), texts(&d.guids()), Value::Bool(d.connected()), Value::Bool(d.apo())])
}

#[test]
fn devices_as_1_7_17_groups_and_orders_them() {
    let mut c = checks();
    let d = part("devices");
    let mut wrong = Vec::new();
    for g in list(field(d, "groups")) {
        let g = list(g);
        let got = Value::List(group(&endpoints(&g[0])).iter().map(device_row).collect());
        if !same(&got, &g[1]) {
            note(&mut wrong, "groups", &shown_value(&g[0]), shown_value(&got), shown_value(&g[1]));
        }
    }
    c.check(
        "devices: Windows' endpoints grouped as 1.7.17 groups them (made at random: names, connections, Hands-Free, \
         states, APO), the devices' order and APO judged as it judges them",
        wrong.is_empty(),
        &wrong,
    );
    let mut orders = Vec::new();
    for o in list(field(d, "orders")) {
        let o = list(o);
        let mut entries: Vec<(_, String)> = list(&o[0])
            .iter()
            .map(|e| {
                let e = list(e);
                let key = text(&e[0]).to_owned();
                let name = match e[1].as_dict().filter(|r| !r.is_empty()) {
                    Some(rec) => shown(Some(rec)),
                    None => key.clone(),
                };
                (sort_key(&name, e[2] == Value::Bool(true)), key)
            })
            .collect();
        entries.sort_by(|a, b| a.0.cmp(&b.0));
        let got: Vec<String> = entries.into_iter().map(|(_, k)| k).collect();
        if !same(&texts(&got), &o[1]) {
            note(&mut orders, "order", &shown_value(&o[0]), got, shown_value(&o[1]));
        }
    }
    c.check(
        "devices: the lists' order as 1.7.17 sorts it: connected first, then the name shown (yours or Windows') with \
         case and spaces left out and numbers as numbers",
        orders.is_empty(),
        &orders,
    );
    let mut read = Vec::new();
    for r in list(field(d, "registry")) {
        let r = list(r);
        let keys: Vec<RenderKey> = list(&r[0])
            .iter()
            .map(|k| {
                let k = list(k);
                RenderKey {
                    id: text(&k[0]).to_owned(),
                    state: k[1].as_i64().map(|v| v as u32),
                    name: k[2].as_str().map(str::to_owned),
                    conn: k[3].as_str().map(str::to_owned),
                }
            })
            .collect();
        let children: Vec<String> =
            r[1].as_list().map_or_else(Vec::new, |l| l.iter().map(|c| text(c).to_owned()).collect());
        let got: Vec<Value> = endpoints_from(&keys, &children)
            .into_iter()
            .map(|e| {
                Value::List(vec![s(&e.guid), s(&e.name), s(&e.conn), Value::Int(e.state.into()), Value::Bool(e.apo)])
            })
            .collect();
        if !same(&Value::List(got.clone()), &r[2]) {
            note(&mut read, "registry", &shown_value(&r[0]), shown_value(&Value::List(got)), shown_value(&r[2]));
        }
    }
    for p in list(field(d, "playing")) {
        let p = list(p);
        let got = opt(playing_id(text(&p[0])).as_deref());
        if got != p[1] {
            note(&mut read, "playing", text(&p[0]), got, &p[1]);
        }
    }
    c.check(
        "devices: Windows' list of playback endpoints and its default device made endpoints and the device playing as \
         1.7.17 makes them",
        read.is_empty(),
        &read,
    );
}

// ---------------------------------------------------------------- scenarios

fn told_value(t: &Told) -> Value {
    let what = match t.what {
        What::Devices => "devices",
        What::Profiles => "profiles",
        What::Active => "active",
        What::Settings => "settings",
        What::Apo => "apo",
    };
    let mut info = Vec::new();
    if let Some(p) = t.playing_changed {
        info.push(("playing_changed", Value::Bool(p)));
    }
    if let Some(k) = &t.key {
        info.push(("key", s(k)));
    }
    if let Some(e) = &t.error {
        info.push(("error", s(e)));
    }
    Value::List(vec![s(what), dict(info)])
}

/// What the screens read after a step, as the recorder kept it.
fn state(sw: &Switcher) -> Value {
    let keys: Vec<String> =
        sw.settings().get("devices").and_then(Value::as_dict).map_or_else(Vec::new, |d| d.keys().cloned().collect());
    let per_key = |f: &dyn Fn(&str) -> Value| Value::Dict(keys.iter().map(|k| (k.clone(), f(k))).collect::<Dict>());
    let off = per_key(&|k| match sw.off_level(k) {
        Some(o) => dict(vec![
            ("db", Value::Float(o.db)),
            ("louder", Value::Bool(o.louder)),
            ("complete", Value::Bool(o.complete)),
            ("name", s(&o.name)),
        ]),
        None => Value::Null,
    });
    let profiles = Value::Dict(
        sw.profiles()
            .keys()
            .map(|p| {
                let row = vec![Value::Bool(sw.profile_missing(p)), texts(&sw.used_by(p)), texts(&sw.on_for(p))];
                (p.clone(), Value::List(row))
            })
            .collect::<Dict>(),
    );
    dict(vec![
        ("listed", texts(&sw.listed())),
        ("playing", opt(sw.playing_key())),
        (
            "devices",
            Value::List(
                sw.devices()
                    .iter()
                    .map(|d| Value::List(vec![s(&d.key), Value::Bool(d.connected()), Value::Bool(d.apo())]))
                    .collect(),
            ),
        ),
        ("off", off),
        ("cut", per_key(&|k| Value::Float(sw.profile_cut(k, None)))),
        (
            "files",
            per_key(&|k| {
                opt(sw.eq_file(k).as_ref().and_then(|f| f.file_name()).map(|n| n.to_string_lossy()).as_deref())
            }),
        ),
        ("names", per_key(&|k| opt(sw.eq_name(k).as_deref()))),
        ("profiles", profiles),
    ])
}

/// One step on the switcher, its answer as the recorder kept it.
fn step(sw: &mut Switcher, devices: &StandIn, st: &Value, conf: &Path, src: &Path, forms: &Top) -> Value {
    let key = || text(field(st, "key"));
    let pid = || field(st, "pid").as_str();
    let nothing = |r: std::io::Result<()>| answer(r, |()| Value::Null);
    match text(field(st, "do")) {
        "import" => {
            let path = match st.get("stand-in") {
                Some(name) => conf.join(text(name)),
                None => {
                    let path = src.join(text(field(st, "file")));
                    if let Some(zeros) = st.get("zeros").and_then(Value::as_i64) {
                        put(&path, &vec![0u8; zeros as usize]);
                    } else if let Some(eq) = st.get("text").and_then(Value::as_str) {
                        put(&path, eq.as_bytes());
                    }
                    path
                }
            };
            match sw.import_profile(&path, field(st, "as").as_str()) {
                Ok(pid) => s(&pid),
                Err(e) => dict(vec![("error", s(&forms.mask(&e.to_string())))]),
            }
        }
        "add" => {
            let at = field(st, "at").as_i64();
            let on = field(st, "on") == &Value::Bool(true);
            let last = field(st, "last") == &Value::Bool(true);
            nothing(sw.add_to_device(key(), pid().unwrap_or(""), on, at, last))
        }
        "take_off" => nothing(sw.remove_from_device(key(), pid().unwrap_or(""))),
        "set_active" => answer(sw.set_active(key(), pid()), Value::Bool),
        "cycle" => answer(sw.cycle(field(st, "key").as_str()), |got| match got {
            Some((k, p)) => Value::List(vec![s(&k), opt(p.as_deref())]),
            None => Value::Null,
        }),
        "profiles_matched" => nothing(sw.set_profiles_matched(field(st, "on") == &Value::Bool(true))),
        "onoff_matched" => nothing(sw.set_onoff_matched(field(st, "on") == &Value::Bool(true))),
        "nickname" => nothing(sw.set_nickname(key(), text(field(st, "name")))),
        "endpoints" => {
            let eps = endpoints(field(st, "list"));
            devices.change(|now| *now = eps);
            Value::Null
        }
        "state" => {
            let index = field(st, "index").as_i64().unwrap_or(0) as usize;
            let value = field(st, "value").as_i64().unwrap_or(0) as u32;
            devices.change(|now| now[index].state = value);
            Value::Null
        }
        "playing" => {
            devices.set_playing(field(st, "guid").as_str());
            Value::Null
        }
        "refresh" => answer(sw.refresh(false), Value::Bool),
        "rewrite" => {
            if let Some(p) = sw.profile(pid().unwrap_or("")) {
                put(&sw.apo().profiles().join(p.file), text(field(st, "text")).as_bytes());
            }
            Value::Null
        }
        other => panic!("a step the fixture's reader doesn't know: {other}"),
    }
}

/// A scenario run, and what went differently in it.
fn scenario(index: usize, sc: &Value, clock: Arc<FixedClock>) -> Vec<String> {
    let name = text(field(sc, "name"));
    let top = folder(&format!("scenario {index}"));
    let forms = Top::new(&top);
    let conf = fake_apo(&top);
    let src = top.join("src");
    files::make_folder(&src).unwrap();
    let path = top.join("data").join("settings.json");
    let devices = StandIn::new(endpoints(field(sc, "endpoints")), field(sc, "playing").as_str());
    let folder_of_apo = if field(sc, "apo") == &Value::Bool(false) { top.join("nowhere") } else { conf.clone() };
    let mut sw = Switcher::new(&path, Apo::new(Some(folder_of_apo), None), Box::new(devices.clone())).unwrap();
    sw.set_ids(counted());
    sw.set_clock(clock);
    let told = Arc::new(Mutex::new(Vec::new()));
    let keep = told.clone();
    sw.on_change(move |t| keep.lock().unwrap().push(told_value(t)));
    let own = sw.apo().own().join("switcher.txt");
    let start = field(sc, "start");
    let mut want_switcher = blob(field(start, "switcher"), &forms);
    let mut want_settings = blob(field(start, "settings"), &forms);
    let mut wrong = Vec::new();
    if file(&own) != want_switcher || file(&path) != want_settings {
        note(&mut wrong, name, "the files at the start", (lossy(&file(&own)), lossy(&file(&path))), start);
    }
    for (n, st) in list(field(sc, "steps")).iter().enumerate() {
        let at = format!("{name}, step {n} {}", shown_value(field(st, "step")).chars().take(120).collect::<String>());
        told.lock().unwrap().clear();
        let got = step(&mut sw, &devices, field(st, "step"), &conf, &src, &forms);
        if !alike(&got, field(st, "answer")) {
            note(&mut wrong, &at, "the answer", shown_value(&got), shown_value(field(st, "answer")));
        }
        let said = Value::List(told.lock().unwrap().clone());
        if !same(&said, field(st, "told")) {
            note(&mut wrong, &at, "what was told", shown_value(&said), shown_value(field(st, "told")));
        }
        let now = state(&sw);
        if !same(&now, field(st, "state")) {
            note(&mut wrong, &at, "what the screens read", shown_value(&now), shown_value(field(st, "state")));
        }
        if !field(st, "switcher").is_null() {
            want_switcher = blob(field(st, "switcher"), &forms);
        }
        if !field(st, "settings").is_null() {
            want_settings = blob(field(st, "settings"), &forms);
        }
        if file(&own) != want_switcher {
            note(&mut wrong, &at, "switcher.txt", lossy(&file(&own)), lossy(&want_switcher));
        }
        if file(&path) != want_settings {
            note(&mut wrong, &at, "settings.json", lossy(&file(&path)), lossy(&want_settings));
        }
        if wrong.len() > 3 {
            break;
        }
    }
    wrong
}

#[test]
fn scenarios_as_1_7_17_runs_them() {
    let mut c = checks();
    let clock = clock();
    let wrong: Vec<String> = in_parallel(list(part("scenarios")), |i, sc| scenario(i, sc, clock.clone())).concat();
    c.check(
        "scenarios: steps on one switcher (EQ files imported, devices plugged in and playing, profiles put on and taken \
         off, EQs switched, Next EQ, both Match loudness settings, a profile's file changed) give 1.7.17's answers, tell \
         the same, show the same and write switcher.txt and settings.json byte for byte as 1.7.17 (recorded from \
         1.7.17, hand-made and at random)",
        wrong.is_empty(),
        &wrong,
    );
}

// ---------------------------------------------------------------- a start

#[test]
fn a_start_with_an_older_versions_trial_file_as_1_7_17() {
    let mut c = checks();
    let mut wrong = Vec::new();
    for (i, case) in list(part("starts")).iter().enumerate() {
        let name = text(field(case, "name"));
        let mine = name.contains("profile named");
        let top = folder(&format!("start {i}"));
        let forms = Top::new(&top);
        let conf = fake_apo(&top);
        let path = top.join("settings.json");
        let devices = StandIn::new(vec![common::headset()], Some("{5}"));
        let mut sw = common::switcher(&path, &conf, &devices);
        let pid = sw.import_profile(&conf.join("EarPods.txt"), mine.then_some("_trying")).unwrap();
        sw.add_to_device(common::EP, &pid, true, None, false).unwrap();
        let profiles = sw.apo().profiles();
        let old = profiles.join(switcher::apo::OLD_TRIAL_FILE);
        let own = sw.apo().own().join("switcher.txt");
        let made = sw.profile(&pid).unwrap().file;
        if mine {
            files::replace(&profiles.join(&made), &old).unwrap();
            if let Some(Value::Dict(p)) = sw.settings_mut().get_mut("profiles").and_then(|p| match p {
                Value::Dict(p) => p.get_mut(&pid),
                _ => None,
            }) {
                p.insert("file".to_owned(), s(switcher::apo::OLD_TRIAL_FILE));
            }
            sw.save().unwrap();
        } else {
            put(&old, b"Preamp: -1 dB\r\n");
            let was = String::from_utf8(file(&own).unwrap()).unwrap();
            put(&own, was.replace(&made, switcher::apo::OLD_TRIAL_FILE).as_bytes());
        }
        let before = file(&own).map(|b| forms.mask(&String::from_utf8_lossy(&b)));
        common::switcher(&path, &conf, &devices);
        let after = file(&own).map(|b| forms.mask(&String::from_utf8_lossy(&b)));
        let mut left: Vec<String> = std::fs::read_dir(&profiles)
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        left.sort();
        let got = dict(vec![
            ("name", s(name)),
            ("before", opt(before.as_deref())),
            ("after", opt(after.as_deref())),
            ("trial file", Value::Bool(old.is_file())),
            ("profiles", texts(&left)),
        ]);
        if !same(&got, case) {
            note(&mut wrong, name, "the start", shown_value(&got), shown_value(case));
        }
    }
    c.check(
        "start: an older version's trial file goes once switcher.txt is written without it, and a profile that has its \
         name keeps it, as at 1.7.17's start (recorded from 1.7.17)",
        wrong.is_empty(),
        &wrong,
    );
}
