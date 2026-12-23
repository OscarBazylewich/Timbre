//! The switcher's actions against what the Python app does today (tests/fixtures/actions.json, recorded by
//! rust/tools/record_switcher_actions_fixtures.py from a copy of python-final): scenarios of steps on one Switcher (EQ
//! off for now, a device removed and its Undo, a profile updated and its Undo, renamed and deleted, EQ Switcher's
//! settings brought over, read-only settings), each step's answer, what was told, what the screens read, and
//! switcher.txt, settings.json, the compare file and the files of the profiles folder and of the folder the EQ files
//! came from compared byte for byte; Benchmark's lines read and its answers said; the on/off hotkey's notices. Each
//! case runs in a folder of its own ("{TOP}" in the recording). A scenario that goes otherwise with the owner's
//! decision of 2026-12-21 (a profile switched on ends its device's EQ off for now; 1.7.17 kept it off until the
//! hotkey) is replayed against its recording with that decision ("scenarios decided").

mod common;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use base::clock::FixedClock;
use base::files;
use base::pyjson::{self, Dict, Style, Value};
use common::{counted, fake_apo, folder, put};
use switcher::check::{Found, Look};
use switcher::compare::{NO_PROFILES, Toggled, compare_text};
use switcher::profile_update::{Restore, Update};
use switcher::remove::{Removed, Restored};
use switcher::{Apo, Compare, Endpoint, Error, StandIn, Switcher, Told, What};
use testkit::checks;

fn fx() -> &'static Value {
    // (the owner's decision: no "…" where a text names a control, as 1.7.17's do)
    static READ: OnceLock<Value> = OnceLock::new();
    READ.get_or_init(|| {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures").join("actions.json");
        let text = files::read(&path).expect("the fixture");
        pyjson::loads(&text.replace("Studio to APO… at", "Studio to APO at")).expect("the fixture's JSON")
    })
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

fn yes(v: &Value) -> bool {
    v == &Value::Bool(true)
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

    /// A value with every text masked, as the recorder masked what it kept.
    fn masked(&self, v: &Value) -> Value {
        match v {
            Value::Str(t) => Value::Str(self.mask(t)),
            Value::List(l) => Value::List(l.iter().map(|x| self.masked(x)).collect()),
            Value::Dict(d) => Value::Dict(d.iter().map(|(k, x)| (k.clone(), self.masked(x))).collect()),
            other => other.clone(),
        }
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

/// The names in a folder, sorted, or none when it isn't there.
fn listing(folder: &Path) -> Value {
    let Ok(entries) = std::fs::read_dir(folder) else { return Value::Null };
    let mut names: Vec<String> = entries.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    texts(&names)
}

/// What went differently in one case, said once.
fn note(wrong: &mut Vec<String>, case: &str, what: &str, got: impl std::fmt::Debug, want: impl std::fmt::Debug) {
    wrong.push(format!("{case}: {what}: got {got:?}, recorded {want:?}"));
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
    Endpoint::new(text(&e[0]), text(&e[1]), text(&e[2]), e[3].as_i64().unwrap_or(0) as u32, yes(&e[4]))
}

fn endpoints(v: &Value) -> Vec<Endpoint> {
    v.as_list().map_or_else(Vec::new, |l| l.iter().map(endpoint).collect())
}

/// `run` over every item on a few threads (the cases share nothing, each has its own folder), the answers in the
/// items' order.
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

fn compare_value(c: &Compare) -> Value {
    dict(vec![
        ("key", s(&c.key)),
        ("matched", Value::Bool(c.matched)),
        ("db", c.db.map_or(Value::Null, Value::Float)),
        ("louder", Value::Bool(c.louder)),
        ("complete", Value::Bool(c.complete)),
    ])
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
    let devices = sw
        .devices()
        .iter()
        .map(|d| Value::List(vec![s(&d.key), Value::Bool(d.connected()), Value::Bool(d.apo())]))
        .collect();
    let files =
        per_key(&|k| opt(sw.eq_file(k).as_ref().and_then(|f| f.file_name()).map(|n| n.to_string_lossy()).as_deref()));
    dict(vec![
        ("listed", texts(&sw.listed())),
        ("playing", opt(sw.playing_key())),
        ("devices", Value::List(devices)),
        ("off", off),
        ("cut", per_key(&|k| Value::Float(sw.profile_cut(k, None)))),
        ("files", files),
        ("names", per_key(&|k| opt(sw.eq_name(k).as_deref()))),
        ("profiles", profiles),
        ("compare", sw.compare().map_or(Value::Null, compare_value)),
        ("hidden", sw.get("hidden_devices").cloned().unwrap_or(Value::Null)),
    ])
}

/// An error as the recorder kept it: its kind (NotAnEqFile, or any OSError) and its words, masked.
fn failed(kind: &str, words: &str, top: &Top) -> Value {
    dict(vec![("raises", s(kind)), ("words", s(&top.mask(words)))])
}

fn io_failed(e: &std::io::Error, top: &Top) -> Value {
    failed("OSError", &e.to_string(), top)
}

/// Whether an answer is the recorded one; for an error, its words and whether it is NotAnEqFile (Python's OSError,
/// FileNotFoundError and PermissionError are all one kind here).
fn alike(got: &Value, want: &Value) -> bool {
    match (got.get("raises"), want.get("raises")) {
        (Some(g), Some(w)) => {
            (g == &s("NotAnEqFile")) == (w == &s("NotAnEqFile")) && got.get("words") == want.get("words")
        }
        _ => same(got, want),
    }
}

/// One case's places and what it keeps between steps.
struct Case {
    top: Top,
    conf: PathBuf,
    src: PathBuf,
    old_settings: PathBuf,
    old_profiles: PathBuf,
    devices: StandIn,
    removals: Vec<Option<Removed>>,
    updates: Vec<Option<Update>>,
}

fn data_blob(bytes: &[u8], top: &Top) -> Value {
    match std::str::from_utf8(bytes) {
        Ok(t) => dict(vec![("text", s(&top.mask(t)))]),
        Err(_) => dict(vec![("hex", s(&bytes.iter().map(|b| format!("{b:02x}")).collect::<String>()))]),
    }
}

/// One step on the switcher, its answer as the recorder kept it.
fn step(sw: &mut Switcher, case: &mut Case, st: &Value) -> Value {
    let key = || text(field(st, "key"));
    let pid = || field(st, "pid").as_str();
    let top = Top::new(Path::new(&case.top.plain));
    let nothing = |r: std::io::Result<()>| r.map_or_else(|e| io_failed(&e, &top), |()| Value::Null);
    let truth = |r: std::io::Result<bool>| r.map_or_else(|e| io_failed(&e, &top), Value::Bool);
    let profile_error = |e: Error| match e {
        Error::NotAnEqFile(n) => failed("NotAnEqFile", &n.to_string(), &top),
        Error::Io(e) => io_failed(&e, &top),
    };
    match text(field(st, "do")) {
        "import" => {
            let path = match text(field(st, "where")) {
                "src" => put(&case.src.join(text(field(st, "file"))), text(field(st, "text")).as_bytes()),
                "apo" => put(&case.conf.join(text(field(st, "file"))), text(field(st, "text")).as_bytes()),
                _ => case.conf.join(text(field(st, "file"))),
            };
            sw.import_profile(&path, field(st, "as").as_str()).map_or_else(profile_error, |p| s(&p))
        }
        "add" => {
            let (on, at, last) = (yes(field(st, "on")), field(st, "at").as_i64(), yes(field(st, "last")));
            nothing(sw.add_to_device(key(), pid().unwrap_or(""), on, at, last))
        }
        "take_off" => nothing(sw.remove_from_device(key(), pid().unwrap_or(""))),
        "set_active" => truth(sw.set_active(key(), pid())),
        "onoff_matched" => nothing(sw.set_onoff_matched(yes(field(st, "on")))),
        "profiles_matched" => nothing(sw.set_profiles_matched(yes(field(st, "on")))),
        "nickname" => nothing(sw.set_nickname(key(), text(field(st, "name")))),
        "endpoints" => {
            let eps = endpoints(field(st, "list"));
            case.devices.change(|now| *now = eps);
            Value::Null
        }
        "state" => {
            let index = field(st, "index").as_i64().unwrap_or(0) as usize;
            let value = field(st, "value").as_i64().unwrap_or(0) as u32;
            case.devices.change(|now| now[index].state = value);
            Value::Null
        }
        "playing" => {
            case.devices.set_playing(field(st, "guid").as_str());
            Value::Null
        }
        "refresh" => truth(sw.refresh(false)),
        "record" => {
            let rec = dict(vec![
                ("label", s(text(field(st, "label")))),
                ("guids", texts(&[text(field(st, "guid"))])),
                ("profiles", Value::List(Vec::new())),
                ("active", Value::Null),
            ]);
            if let Some(Value::Dict(records)) = sw.settings_mut().get_mut("devices") {
                records.insert(key().to_owned(), rec);
            }
            Value::Null
        }
        "write" => {
            let folder = if text(field(st, "where")) == "src" { case.src.clone() } else { sw.apo().profiles() };
            put(&folder.join(text(field(st, "file"))), text(field(st, "text")).as_bytes());
            Value::Null
        }
        "compare" => match sw.compare_toggle(field(st, "key").as_str()) {
            Ok(Some(Toggled::Off { compare })) => Value::List(vec![s("off"), compare_value(&compare)]),
            Ok(Some(Toggled::On { name })) => Value::List(vec![s("on"), opt(name.as_deref())]),
            Ok(None) => Value::Null,
            Err(e) => io_failed(&e, &top),
        },
        "compare_end" => {
            sw.compare_end();
            Value::Null
        }
        "remove_device" => match sw.remove_device(key()) {
            Ok(got) => {
                let answer = got.as_ref().map_or(Value::Null, |r| {
                    dict(vec![
                        ("key", s(&r.key)),
                        ("rec", r.rec.clone()),
                        ("order", texts(&r.order)),
                        ("hidden", Value::Bool(r.hidden)),
                    ])
                });
                case.removals.push(got);
                answer
            }
            Err(e) => {
                case.removals.push(None);
                io_failed(&e, &top)
            }
        },
        "restore_device" => {
            let index = field(st, "index").as_i64().unwrap_or(0) as usize;
            match case.removals.get(index).cloned().flatten() {
                None => s("no removal"),
                Some(before) => match sw.restore_device(&before) {
                    Ok(Restored::Done) => s(""),
                    Ok(Restored::Reconnected) => s("back"),
                    Err(e) => io_failed(&e, &top),
                },
            }
        }
        "update" => {
            let path = case.src.join(text(field(st, "file")));
            match field(st, "text").as_str() {
                Some(t) => {
                    put(&path, t.as_bytes());
                }
                None if path.exists() => files::remove_file(&path).unwrap(),
                None => {}
            }
            let source = match field(st, "source").as_str() {
                Some("abs") => Some(switcher::py::abspath(&path).to_string_lossy().into_owned()),
                other => other.map(str::to_owned),
            };
            match sw.update_profile(pid().unwrap_or(""), &path, source.as_deref()) {
                Ok(got) => {
                    let answer = dict(vec![
                        ("raw", got.raw.as_deref().map_or(Value::Null, |r| data_blob(r, &top))),
                        ("written", data_blob(&got.written, &top)),
                        ("rec", got.rec.clone()),
                    ]);
                    case.updates.push(Some(got));
                    answer
                }
                Err(e) => {
                    case.updates.push(None);
                    profile_error(e)
                }
            }
        }
        "restore_profile" => {
            let index = field(st, "index").as_i64().unwrap_or(0) as usize;
            match case.updates.get(index).cloned().flatten() {
                None => s("no update"),
                Some(before) => match sw.restore_profile(pid().unwrap_or(""), &before) {
                    Ok(Restore::Done) => s(""),
                    Ok(Restore::Deleted) => s("deleted"),
                    Ok(Restore::Changed) => s("changed"),
                    Err(e) => io_failed(&e, &top),
                },
            }
        }
        "rename" => truth(sw.rename_profile(pid().unwrap_or(""), text(field(st, "name")))),
        "remove_profile" => nothing(sw.remove_profile(pid().unwrap_or(""))),
        "touch_profile" => {
            if let Some(p) = sw.profile(pid().unwrap_or("")) {
                let path = sw.apo().profiles().join(p.file);
                match text(field(st, "how")) {
                    "append" if path.is_file() => {
                        files::append(&path, b"Filter 9: ON PK Fc 200 Hz Gain 1 dB Q 1\r\n").unwrap()
                    }
                    "delete" if path.is_file() => files::remove_file(&path).unwrap(),
                    _ => {}
                }
            }
            Value::Null
        }
        "delete_source" => {
            if let Some(source) = sw.profile(pid().unwrap_or("")).and_then(|p| p.source)
                && Path::new(&source).is_file()
            {
                files::remove_file(Path::new(&source)).unwrap();
            }
            Value::Null
        }
        "bring_over" => {
            files::make_folder(&case.old_profiles).unwrap();
            match field(st, "settings").as_str() {
                Some(t) => {
                    put(&case.old_settings, t.as_bytes());
                }
                None if case.old_settings.exists() => files::remove_file(&case.old_settings).unwrap(),
                None => {}
            }
            if let Some(Value::Dict(written)) = st.get("files") {
                for (name, t) in written {
                    put(&case.old_profiles.join(name), text(t).as_bytes());
                }
            }
            sw.bring_over(&case.old_settings, &case.old_profiles)
                .map_or_else(|e| io_failed(&e, &top), |n| Value::Int(n as i64))
        }
        "has_profiles_from" => Value::Bool(sw.has_profiles_from(&case.old_settings)),
        "read_only" => {
            sw.stop_writing();
            Value::Null
        }
        other => panic!("a step the fixture's reader doesn't know: {other}"),
    }
}

/// The files the recorder kept after each step: (its name, their bytes or their names now).
fn files_now(sw: &Switcher, case: &Case, path: &Path) -> Vec<(&'static str, Value)> {
    let as_blob = |p: &Path| file(p).map_or(Value::Null, |b| data_blob(&b, &case.top));
    vec![
        ("switcher", as_blob(&sw.apo().own().join("switcher.txt"))),
        ("settings", as_blob(path)),
        ("compare", as_blob(&sw.compare_path())),
        ("profiles", listing(&sw.apo().profiles())),
        ("src", listing(&case.src)),
    ]
}

/// The files now against the ones recorded: bytes compared as bytes, the recorded text with this case's folder.
fn compare_files(now: &[(&str, Value)], want: &[(&str, Value)], at: &str, top: &Top, wrong: &mut Vec<String>) {
    for ((which, got), (_, recorded)) in now.iter().zip(want) {
        let alike = match (got, recorded) {
            (Value::Null, Value::Null) => true,
            (Value::List(_), _) => same(got, recorded),
            _ => blob(got, top) == blob(recorded, top),
        };
        if !alike {
            note(wrong, at, which, shown_value(got), shown_value(recorded));
        }
    }
}

/// A scenario run, and what went differently in it.
fn scenario(index: usize, sc: &Value, clock: Arc<FixedClock>) -> Vec<String> {
    let name = text(field(sc, "name"));
    let top = folder(&format!("actions {index}"));
    let conf = fake_apo(&top);
    let src = top.join("src");
    files::make_folder(&src).unwrap();
    let path = top.join("data").join("settings.json");
    let devices = StandIn::new(endpoints(field(sc, "endpoints")), field(sc, "playing").as_str());
    let apo_folder = if yes(field(sc, "apo")) { conf.clone() } else { top.join("nowhere") };
    let mut sw = Switcher::new(&path, Apo::new(Some(apo_folder), None), Box::new(devices.clone())).unwrap();
    sw.set_ids(counted());
    sw.set_clock(clock);
    let told = Arc::new(Mutex::new(Vec::new()));
    let keep = told.clone();
    sw.on_change(move |t| keep.lock().unwrap().push(told_value(t)));
    let mut case = Case {
        top: Top::new(&top),
        conf,
        src,
        old_settings: top.join("eq switcher").join("settings.json"),
        old_profiles: top.join("eq switcher").join("profiles"),
        devices,
        removals: Vec::new(),
        updates: Vec::new(),
    };
    let mut wrong = Vec::new();
    let mut want: Vec<(&str, Value)> = ["switcher", "settings", "compare", "profiles", "src"]
        .map(|w| (w, field(field(sc, "start"), w).clone()))
        .into();
    let start = format!("{name}, at the start");
    compare_files(&files_now(&sw, &case, &path), &want, &start, &case.top, &mut wrong);
    for (n, st) in list(field(sc, "steps")).iter().enumerate() {
        let shown_step = shown_value(field(st, "step")).chars().take(120).collect::<String>();
        let at = format!("{name}, step {n} {shown_step}");
        told.lock().unwrap().clear();
        let answer = step(&mut sw, &mut case, field(st, "step"));
        let got = case.top.masked(&answer);
        if !alike(&got, field(st, "answer")) {
            note(&mut wrong, &at, "the answer", shown_value(&got), shown_value(field(st, "answer")));
        }
        let said = Value::List(told.lock().unwrap().clone());
        if !same(&case.top.masked(&said), field(st, "told")) {
            note(&mut wrong, &at, "what was told", shown_value(&said), shown_value(field(st, "told")));
        }
        let now = case.top.masked(&state(&sw));
        if !same(&now, field(st, "state")) {
            note(&mut wrong, &at, "what the screens read", shown_value(&now), shown_value(field(st, "state")));
        }
        for (which, recorded) in &mut want {
            if !field(st, which).is_null() {
                *recorded = field(st, which).clone();
            }
        }
        compare_files(&files_now(&sw, &case, &path), &want, &at, &case.top, &mut wrong);
        if wrong.len() > 3 {
            break;
        }
    }
    wrong
}

/// A scenario's recording with the owner's decision, when it goes otherwise with it.
fn decided(name: &str) -> Option<&'static Value> {
    list(part("scenarios decided")).iter().find(|d| text(field(d, "name")) == name)
}

/// The recorded scenarios made by hand, or at random, each run (with the owner's decision, see the top); what went
/// differently.
fn scenarios(at_random: bool) -> Vec<String> {
    let clock = clock();
    let chosen: Vec<Value> = list(part("scenarios"))
        .iter()
        .filter(|sc| text(field(sc, "name")).starts_with("random ") == at_random)
        .map(|sc| match (decided(text(field(sc, "name"))), sc) {
            (Some(d), Value::Dict(sc)) => {
                let mut sc = sc.clone();
                sc.insert("steps".to_owned(), field(d, "steps").clone());
                Value::Dict(sc)
            }
            _ => sc.clone(),
        })
        .collect();
    // (each its own folder: the random ones numbered after the hand-made ones)
    let first = if at_random { 100 } else { 0 };
    in_parallel(&chosen, |i, sc| scenario(first + i, sc, clock.clone())).concat()
}

// (two tests, so that the scenarios run side by side: each step saves files, and Windows takes a while to put each on
// the disk)
#[test]
fn the_actions_as_1_7_17_does_them() {
    let mut c = checks();
    let wrong = scenarios(false);
    c.check(
        "actions: steps on one switcher (EQ off for now and its end, devices removed and put back, profiles updated and \
         put back, renamed with the files they were made from, deleted, a profile's file changed or gone, EQ \
         Switcher's settings brought over, read-only settings) give 1.7.17's answers, tell the same, show the same and \
         write switcher.txt, settings.json, the compare file and the files of each folder as 1.7.17 (recorded from \
         1.7.17, hand-made; a profile switched on ends its device's EQ off for now: the owner, 2026-12-21)",
        wrong.is_empty(),
        &wrong,
    );
}

#[test]
fn only_a_profile_switched_on_while_off_for_now_goes_otherwise() {
    let mut c = checks();
    // (each scenario recorded with the owner's decision: the first step that went otherwise switched a profile on
    // while its device's EQ was off for now, which 1.7.17 kept off and the decision ends)
    let mut seen = Vec::new();
    for d in list(part("scenarios decided")) {
        let name = text(field(d, "name"));
        let was = list(part("scenarios")).iter().find(|sc| text(field(sc, "name")) == name).expect("the scenario");
        let (old, new) = (list(field(was, "steps")), list(field(d, "steps")));
        let first = old.iter().zip(new).position(|(a, b)| a != b);
        let fits = first.is_some_and(|n| {
            let st = field(&old[n], "step");
            let compare_of = |s: &Value| field(field(s, "state"), "compare").get("key").cloned();
            text(field(st, "do")) == "add"
                && compare_of(&old[n]) == Some(field(st, "key").clone())
                && compare_of(&new[n]).is_none()
        });
        seen.push((name.to_owned(), first, fits));
    }
    c.check(
        "actions: with the owner's decision, a scenario goes otherwise from 1.7.17 only from a step that switched a \
         profile on while its device's EQ was off for now: 1.7.17 kept it off for now, the new app ends it",
        !seen.is_empty()
            && seen.iter().all(|(_, _, fits)| *fits)
            && seen.len() == list(part("scenarios decided")).len(),
        &seen,
    );
}

#[test]
fn the_actions_at_random_as_1_7_17_does_them() {
    let mut c = checks();
    let wrong = scenarios(true);
    c.check(
        "actions: steps chosen at random on one switcher (imports, devices' profiles, EQ off for now, devices removed \
         and put back, profiles updated, put back, renamed and deleted) give 1.7.17's answers, tell the same, show the \
         same and write the same files as 1.7.17 (recorded from 1.7.17, at random; a profile switched on ends its \
         device's EQ off for now: the owner, 2026-12-21)",
        wrong.is_empty(),
        &wrong,
    );
}

// ---------------------------------------------------------------- the check

fn found_of(v: &Value, top: &Top) -> Found {
    let paths = |key: &str| list(field(v, key)).iter().map(|p| top.unmask(text(p))).collect();
    Found { loaded: paths("loaded"), matched: paths("matched") }
}

fn look_word(look: Look) -> &'static str {
    match look {
        Look::Good => "good",
        Look::Warn => "warn",
        Look::Muted => "muted",
    }
}

fn line_value(l: (String, String, Look)) -> Value {
    Value::List(vec![s(&l.0), s(&l.1), s(look_word(l.2))])
}

#[test]
fn the_apo_check_as_1_7_17_says_it() {
    let mut c = checks();
    let ch = part("check");
    let top = folder("the check");
    let forms = Top::new(&top);
    let conf = top.join("apo").join("config");
    put(&conf.join("AutoEQ Studio").join("profiles").join("There.txt"), b"Preamp: -1 dB\r\n");
    let apo = Apo::new(Some(conf.clone()), None);
    let mut parsed = Vec::new();
    for p in list(field(ch, "parse")) {
        let p = list(p);
        let got = switcher::check::parse(&forms.unmask(text(&p[0])));
        if got != found_of(&p[1], &forms) {
            note(&mut parsed, "parse", text(&p[0]), got, &p[1]);
        }
    }
    c.check(
        "check: Benchmark's lines read as 1.7.17 reads them (files loaded, sections matched but \"all\"; any line \
         ends, spaces, junk) (recorded from 1.7.17)",
        parsed.is_empty(),
        &parsed,
    );
    // (what 2.0 says otherwise, 2026-12-22: "isn't linked", as everywhere for that state; and under a card that says
    // that EQ won't apply, not that APO is using the EQ)
    let said_now = |words: &str, name: Option<&str>, on_card: bool| {
        let words = words
            .replace("isn't loading AutoEQ Studio: config.txt doesn't include it.", "isn't linked to AutoEQ Studio.");
        let name = name.filter(|_| on_card).unwrap_or_default();
        words.replace(
            &format!("APO is using “{name}”: device section found and EQ file loaded"),
            &format!("“{name}” will apply when APO is enabled on this device"),
        )
    };
    let mut explained = Vec::new();
    for e in list(field(ch, "explain")) {
        let e = list(e);
        let file = e[2].as_str().map(|f| PathBuf::from(forms.unmask(f)));
        let got = switcher::check::explain(
            &apo,
            &found_of(&e[0], &forms),
            e[1].as_str(),
            file.as_deref(),
            yes(&e[3]),
            yes(&e[4]),
        );
        let want = list(&e[5]);
        let words = said_now(text(&want[1]), e[1].as_str(), yes(&e[4]) && !yes(&e[3]));
        if (Value::Bool(got.0), &got.1) != (want[0].clone(), &words) {
            note(&mut explained, "explain", &shown_value(&Value::List(e[..5].to_vec())), got, &e[5]);
        }
    }
    let mut joined = Vec::new();
    for j in list(field(ch, "join")) {
        let j = list(j);
        let lines: Vec<String> = list(&j[0]).iter().map(|l| text(l).to_owned()).collect();
        if switcher::check::join(&lines) != text(&j[1]) {
            note(&mut joined, "join", &format!("{lines:?}"), switcher::check::join(&lines), &j[1]);
        }
    }
    c.check(
        "check: the answers said plainly as 1.7.17 says them (each finding, with and without APO on the device, with \
         its card saying so), and their sentences joined (recorded from 1.7.17)",
        explained.is_empty() && joined.is_empty(),
        &(explained, joined),
    );
    let mut lines = Vec::new();
    for l in list(field(ch, "lines")) {
        let l = list(l);
        let (t, ok) = (text(&l[0]), l[1].as_bool());
        let got = Value::List(vec![
            s(&switcher::check::check_line(ok, t)),
            line_value(switcher::check::device_line(ok, t, None)),
            line_value(switcher::check::device_line(ok, t, Some((ok != Some(false), t)))),
        ]);
        let want = Value::List(l[2..].to_vec());
        if got != want {
            note(&mut lines, "line", &format!("{t:?} {ok:?}"), shown_value(&got), shown_value(&want));
        }
    }
    let mut refused = Vec::new();
    for r in list(field(ch, "refused")) {
        let r = list(r);
        let said = switcher::check::benchmark(&apo, text(&r[0])).map_or_else(|e| e.to_string(), |_| "ran".to_owned());
        if said != text(&r[1]) {
            note(&mut refused, "Benchmark", text(&r[0]), said, &r[1]);
        }
    }
    c.check(
        "check: the device's one-line answer and its look, and the device ids refused before Benchmark runs, as 1.7.17 \
         has them (recorded from 1.7.17)",
        lines.is_empty() && refused.is_empty(),
        &(lines, refused),
    );
}

// ---------------------------------------------------------------- the words

#[test]
fn the_on_off_hotkeys_notices_as_1_7_17_says_them() {
    let mut c = checks();
    let w = part("words");
    let mut wrong = Vec::new();
    for n in list(field(w, "notices")) {
        let n = list(n);
        let hotkey = n[0].as_str().unwrap_or("");
        let got = list(&n[1]);
        let toggled = if text(&got[0]) == "on" {
            Toggled::On { name: got[1].as_str().map(str::to_owned) }
        } else {
            let v = &got[1];
            Toggled::Off {
                compare: Compare {
                    key: String::new(),
                    matched: yes(field(v, "matched")),
                    db: field(v, "db").as_f64(),
                    louder: yes(field(v, "louder")),
                    complete: yes(field(v, "complete")),
                },
            }
        };
        let said = compare_text(&toggled, hotkey);
        if said != text(&n[2]) {
            note(&mut wrong, "notice", &shown_value(&Value::List(n[..2].to_vec())), said, &n[2]);
        }
    }
    c.check(
        "onoff: the on/off hotkey's notices for every kind of answer (back on, off level-matched, truly off, louder \
         than none, not fully measured; with and without a hotkey) as 1.7.17 says them (recorded from 1.7.17)",
        wrong.is_empty() && text(field(w, "no profiles")) == NO_PROFILES,
        &wrong,
    );
}
