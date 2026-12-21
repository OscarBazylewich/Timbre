//! store against what the Python app does today (tests/fixtures/store.json, recorded by
//! rust/tools/record_store_fixtures.py from a copy of the app): device names, targets told by name, the numbered
//! names, sequences of adds, removes, moves and lists on a folder pair with every file each step changed; filters
//! checked; History's entries cleaned, its sequences with history.json after each step, damaged files set aside and
//! said, the page's History keys; EQs to compare cleaned and their sequences with listen.json after each step;
//! sources.json through records and forgets; AutoEQ Local brought over and its records merged; texts with characters
//! that don't print, in the filters' words, history.json and listen.json; Delete and Move of a read-only file.
//!
//! Results are compared as their JSON text (json.dumps', so key order and 20 against 20.0 count) and files byte for
//! byte. Where 1.7.17 is at fault the check says what this app does instead (a CRLF file added again; a hand-edited
//! number of more than 308 digits that stopped History or an EQ list from opening).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use base::clock::{Clock, Moment};
use base::files;
use base::pyjson::{self, Style, Value};
use base::words;
use sha1::{Digest, Sha1};
use store::StoreError;
use store::bring_over::{self, Destinations};
use store::filters::clean_filters;
use store::history::{self, History};
use store::inputs::{self, Inputs, Kind};
use store::listening::{self, Listening};
use store::sources::Sources;
use testkit::{checks, session};

fn fx() -> &'static Value {
    testkit::fixture(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures").join("store.json"))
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

fn strings(v: &[String]) -> Value {
    Value::List(v.iter().map(|s| Value::from(s.as_str())).collect())
}

/// The fixed clock of the recording, plus a step's offset.
fn base_time() -> f64 {
    fx().get("when").and_then(Value::as_f64).expect("when")
}

/// A clock set step by step, as the recorder set Python's.
struct StepClock(Mutex<f64>);

impl StepClock {
    fn at(&self, unix: f64) {
        *self.0.lock().unwrap() = unix;
    }
}

impl Clock for StepClock {
    fn now(&self) -> Moment {
        let unix = *self.0.lock().unwrap();
        Moment { unix, year: 1970, month: 1, day: 1, hour: 0, minute: 0, second: 0 }
    }
}

fn sha1_hex(bytes: &[u8]) -> String {
    Sha1::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

/// A recorded text (whole, or its sha1 and length in characters) against ours.
fn same_text(kept: &Value, ours: &str) -> bool {
    if let Some(t) = kept.get("text").and_then(Value::as_str) {
        return t == ours;
    }
    let sha = kept.get("sha1").and_then(Value::as_str);
    let size = kept.get("size").and_then(Value::as_i64);
    sha == Some(sha1_hex(ours.as_bytes()).as_str()) && size == Some(ours.chars().count() as i64)
}

/// A recorded file (text, sha1 or hex) against its bytes; None: no file.
fn same_file(kept: &Value, bytes: Option<&[u8]>) -> bool {
    match (kept, bytes) {
        (Value::Null, None) => true,
        (Value::Null, Some(_)) | (_, None) => false,
        (k, Some(b)) => match k.get("hex").and_then(Value::as_str) {
            Some(h) => h == b.iter().map(|x| format!("{x:02x}")).collect::<String>(),
            None => std::str::from_utf8(b).is_ok_and(|t| same_text(k, t)),
        },
    }
}

/// What a step gave, as the recorder kept it: {"ok": JSON text} or {"error", "words"}.
fn same_outcome(recorded: &Value, ours: &Result<Value, StoreError>) -> bool {
    match (recorded.get("ok"), ours) {
        (Some(ok), Ok(v)) => same_text(ok, &dumps(v)),
        (None, Err(e)) => {
            let kind = recorded.get("error").and_then(Value::as_str);
            let words = recorded.get("words").and_then(Value::as_str);
            let kind_ok = match e {
                StoreError::Words(_) => kind == Some("ValueError"),
                StoreError::TooLarge => kind == Some("OverflowError"),
                StoreError::Io(_) => false,
            };
            kind_ok && words == Some(e.to_string().as_str())
        }
        _ => false,
    }
}

fn shown(ours: &Result<Value, StoreError>) -> String {
    match ours {
        Ok(v) => dumps(v).chars().take(300).collect(),
        Err(e) => format!("error: {e}"),
    }
}

/// {path below top, "\" between its parts: its bytes, or None for a folder}.
fn snapshot(top: &Path) -> BTreeMap<String, Option<Vec<u8>>> {
    let mut out = BTreeMap::new();
    let mut todo = vec![top.to_path_buf()];
    while let Some(dir) = todo.pop() {
        for entry in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            let path = entry.path();
            let rel = path.strip_prefix(top).expect("below top").to_string_lossy().into_owned();
            if path.is_dir() {
                out.insert(rel, None);
                todo.push(path);
            } else {
                out.insert(rel, Some(std::fs::read(&path).unwrap_or_default()));
            }
        }
    }
    out
}

/// Each path whose bytes changed between two snapshots, against the recorded [[path, blob|{"folder"}|null]].
fn same_changes(
    recorded: &Value,
    before: &BTreeMap<String, Option<Vec<u8>>>,
    after: &BTreeMap<String, Option<Vec<u8>>>,
) -> Result<(), String> {
    let mut ours: Vec<(&String, Option<&Option<Vec<u8>>>)> = Vec::new();
    for p in before.keys().chain(after.keys()).collect::<std::collections::BTreeSet<_>>() {
        if before.get(p) != after.get(p) {
            ours.push((p, after.get(p)));
        }
    }
    let rec = list(recorded);
    if rec.len() != ours.len() {
        return Err(format!(
            "changed {:?}, recorded {}",
            ours.iter().map(|o| o.0).collect::<Vec<_>>(),
            dumps(recorded)
        ));
    }
    for (r, (p, now)) in rec.iter().zip(&ours) {
        let r = list(r);
        let fine = text(&r[0]) == p.as_str()
            && match now {
                None => r[1].is_null(),
                Some(None) => r[1].get("folder").is_some(),
                Some(Some(bytes)) => same_file(&r[1], Some(bytes)),
            };
        if !fine {
            return Err(format!("{p}: {}", dumps(&r[1]).chars().take(200).collect::<String>()));
        }
    }
    Ok(())
}

fn kind_of(step: &Value) -> Kind {
    Kind::parse(step.get("kind").and_then(Value::as_str).unwrap_or_default()).expect("a kind")
}

fn rel(top: &Path, p: &Path) -> Value {
    Value::from(p.strip_prefix(top).expect("below top").to_string_lossy().into_owned())
}

/// One step of an inputs sequence, run on our folders.
fn inputs_step(inp: &Inputs, top: &Path, step: &Value) -> Result<Value, StoreError> {
    let name = || step.get("name").and_then(Value::as_str).unwrap_or_default();
    match step.get("op").and_then(Value::as_str).unwrap_or_default() {
        "add" => {
            let files: Vec<(String, String)> = list(step.get("files").expect("files"))
                .iter()
                .map(|f| (text(&list(f)[0]).to_owned(), text(&list(f)[1]).to_owned()))
                .collect();
            inp.add_files(kind_of(step), &files).map(|n| strings(&n))
        }
        "remove" => inp.remove_file(kind_of(step), name()).map(|()| Value::Null),
        "move" => inp.move_file(kind_of(step), name()).map(Value::from),
        "state" => {
            inp.state(step.get("cfg").expect("cfg")).map(|s| pyjson::to_value(&s).expect("a state")).map_err(Into::into)
        }
        "selected" => inp
            .selected(step.get("cfg").expect("cfg"))
            .map(|(t, ms)| Value::List(vec![rel(top, &t), Value::List(ms.iter().map(|m| rel(top, m)).collect())])),
        "write" | "folder" => {
            let folder = inp.folder(kind_of(step));
            files::make_folder(folder).expect("the folder");
            let path = folder.join(name());
            if step.get("op").and_then(Value::as_str) == Some("write") {
                let hex = text(step.get("hex").expect("hex"));
                let bytes: Vec<u8> =
                    (0..hex.len()).step_by(2).map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap()).collect();
                files::write_atomic(&path, &bytes).expect("a file");
            } else {
                files::make_folder(&path).expect("a folder");
            }
            Ok(Value::Null)
        }
        other => panic!("an op {other}"),
    }
}

#[test]
fn inputs_as_recorded() {
    let mut c = checks();
    let inp_fx = fx().get("inputs").expect("inputs");
    let wrong: Vec<String> = list(part("inputs", "device_name"))
        .iter()
        .filter_map(|case| {
            let case = list(case);
            let names: Vec<&str> = list(&case[0]).iter().map(text).collect();
            let ours = inputs::device_name(&names);
            (ours != text(&case[1])).then(|| format!("{names:?}: {ours:?}, recorded {:?}", text(&case[1])))
        })
        .collect();
    c.check(
        "inputs: device names from file names as recorded (the tests', odd ones, 300 seeded sets)",
        wrong.is_empty(),
        &wrong,
    );
    let wrong: Vec<String> = list(part("inputs", "guess_kind"))
        .iter()
        .filter_map(|case| {
            let case = list(case);
            let ours = inputs::guess_kind(text(&case[0])).name();
            (ours != text(&case[1])).then(|| format!("{:?}: {ours}", text(&case[0])))
        })
        .collect();
    c.check(
        "inputs: targets told apart by name as recorded (Python's word edges, spaces and ignore-case)",
        wrong.is_empty(),
        &wrong,
    );
    let wrong: Vec<String> = list(part("inputs", "numbered"))
        .iter()
        .filter_map(|case| {
            let case = list(case);
            let ours = inputs::numbered(text(&case[0]), case[1].as_i64().unwrap() as usize);
            (ours != text(&case[2])).then(|| format!("{:?}: {ours:?}", text(&case[0])))
        })
        .collect();
    c.check("inputs: the k-th file of a name as recorded (\"GATe (2) L1.txt\")", wrong.is_empty(), &wrong);
    c.check(
        "inputs: the curve files' endings and the fewest points as recorded",
        dumps(inp_fx.get("exts").unwrap()) == dumps(&strings(&inputs::EXTS.map(str::to_owned)))
            && inp_fx.get("min_points").and_then(Value::as_i64) == Some(inputs::MIN_POINTS as i64),
        &(),
    );

    let mut problems = Vec::new();
    let mut line_ends = None;
    for seq in list(part("inputs", "sequences")) {
        let name = text(seq.get("name").unwrap());
        let top = session().folder(&format!("inputs {name}"));
        let inp = Inputs::new(top.join("Targets"), top.join("Measurements"));
        let mut before = snapshot(&top);
        let mut results = Vec::new();
        for (i, step) in list(seq.get("steps").unwrap()).iter().enumerate() {
            let ours = inputs_step(&inp, &top, step);
            let after = snapshot(&top);
            if name == "line ends" {
                results.push((shown(&ours), after.get("Targets\\C.txt").cloned().flatten()));
                if i == 0 && !(same_outcome(step.get("result").unwrap(), &ours)) {
                    problems.push(format!("{name} {i}: {}", shown(&ours)));
                }
            } else {
                if !same_outcome(step.get("result").unwrap(), &ours) {
                    problems.push(format!(
                        "{name} {i}: {} recorded {}",
                        shown(&ours),
                        dumps(step.get("result").unwrap())
                    ));
                }
                if let Err(e) = same_changes(step.get("changes").unwrap(), &before, &after) {
                    problems.push(format!("{name} {i}: {e}"));
                }
            }
            before = after;
        }
        if name == "line ends" {
            line_ends = Some(results);
        }
    }
    c.check(
        "inputs: adds, removes, moves and the lists as recorded, with every file each step changed, byte for byte",
        problems.is_empty(),
        &problems,
    );
    let curve = text(inp_fx.get("curve").unwrap());
    let crlf_bytes = curve.replace('\n', "\r\n").into_bytes();
    let expected_first = curve.replace('\n', "\r\r\n").into_bytes();
    let got = line_ends.unwrap_or_default();
    c.check(
        "inputs: a file with Windows' line ends is stored as 1.7.17 stores it, and the same curve added again (with \
         either line ends) is that file, not \"C (2).txt\" and \"C (3).txt\" as in 1.7.17",
        got.len() == 3
            && got[0].1.as_deref() == Some(expected_first.as_slice())
            && got.iter().all(|(r, _)| r == "[\"C.txt\"]")
            && got[2].1.as_deref() == Some(crlf_bytes.as_slice()),
        &got.iter().map(|(r, _)| r.clone()).collect::<Vec<_>>(),
    );

    let top = session().folder("inputs 999");
    let inp = Inputs::new(top.join("Targets"), top.join("Measurements"));
    let ours = inp.add_files_checked(Kind::Target, &[("T.txt".to_owned(), curve.to_owned())], &|_, _| false);
    let rec = inp_fx.get("no_number_left").unwrap();
    c.check(
        "inputs: with no free number left, the refusal's words as recorded and nothing written",
        same_outcome(rec.get("result").unwrap(), &ours.map(|n| strings(&n)))
            && same_changes(rec.get("files").unwrap(), &BTreeMap::new(), &snapshot(&top)).is_ok(),
        &snapshot(&top).keys().collect::<Vec<_>>(),
    );
}

#[test]
fn filters_as_recorded() {
    let mut c = checks();
    let cases = list(fx().get("filters").unwrap());
    let wrong: Vec<String> = cases
        .iter()
        .filter_map(|case| {
            let case = list(case);
            let ours = clean_filters(Some(&loads(text(&case[0])))).map(Value::List);
            (!same_outcome(&case[1], &ours)).then(|| format!("{}: {}", text(&case[0]), shown(&ours)))
        })
        .collect();
    c.check(
        &format!(
            "filters: {} filters checked as recorded: the values kept as they came, each refusal's words",
            cases.len()
        ),
        wrong.is_empty(),
        &wrong,
    );
}

/// History's sequences replayed: (problems, the special step's result).
fn history_sequence(seq: &Value, clock: &Arc<StepClock>) -> Vec<String> {
    let name = text(seq.get("name").unwrap());
    let folder = session().folder(&format!("history {name}"));
    let path = folder.join("history.json");
    let mut max = history::MAX;
    let mut memory: Vec<Value> = Vec::new();
    let mut problems = Vec::new();
    for (i, step) in list(seq.get("steps").unwrap()).iter().enumerate() {
        let h = History::new(&path, clock.clone()).with_max(max);
        if let Some(at) = step.get("at").and_then(Value::as_f64) {
            clock.at(base_time() + at);
        }
        let op = step.get("op").and_then(Value::as_str).unwrap_or_default();
        let ours: Result<Value, StoreError> = match op {
            "max" => {
                max = step.get("n").and_then(Value::as_i64).unwrap() as usize;
                Ok(Value::Null)
            }
            "write" => {
                files::write_atomic(&path, text(step.get("text").unwrap()).as_bytes()).unwrap();
                Ok(Value::Null)
            }
            "remember" => {
                let key = step.get("key").and_then(Value::as_str);
                memory =
                    h.entries().unwrap().into_iter().filter(|x| x.get("key").and_then(Value::as_str) == key).collect();
                Ok(Value::List(memory.clone()))
            }
            "add" => h.add(&loads(text(step.get("entry").unwrap()))).map(Value::List),
            "remove" => {
                let keys: Option<Vec<String>> =
                    step.get("keys").and_then(Value::as_list).map(|l| l.iter().map(|k| text(k).to_owned()).collect());
                h.remove(keys.as_deref()).map(Value::List)
            }
            "restore" => {
                let back = match text(step.get("back").unwrap()) {
                    "remembered" => Value::List(memory.clone()),
                    t => loads(t),
                };
                h.restore(&back).map(Value::List)
            }
            "entries" => h.entries().map(Value::List),
            other => panic!("an op {other}"),
        };
        let said: Vec<String> =
            files::take_set_aside_files_under(&folder).iter().map(|(p, b)| files::set_aside_words(p, b)).collect();
        let mut names: Vec<String> = std::fs::read_dir(&folder)
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        let recorded = step.get("result").unwrap();
        // (a time of more than 308 digits: 1.7.17's History stopped opening; here the entry's time is 0)
        let special = recorded.get("error").and_then(Value::as_str) == Some("OverflowError") && op == "entries";
        let result_ok = if special {
            matches!(&ours, Ok(Value::List(l)) if l.len() == 1
                && l[0].get("key").and_then(Value::as_str) == Some("big")
                && l[0].get("when").and_then(Value::as_f64) == Some(0.0))
        } else {
            same_outcome(recorded, &ours)
        };
        if !result_ok {
            problems.push(format!("{name} {i} {op}: {} recorded {}", shown(&ours), dumps(recorded)));
        }
        let file = std::fs::read(&path).ok();
        if !same_file(step.get("file").unwrap(), file.as_deref()) {
            problems.push(format!("{name} {i} {op}: the file differs"));
        }
        let recorded_names: Vec<&str> = list(step.get("files").unwrap()).iter().map(text).collect();
        if names != recorded_names || said.join(" ") != text(step.get("said").unwrap()) {
            problems.push(format!("{name} {i} {op}: files {names:?}, said {said:?}"));
        }
    }
    problems
}

#[test]
fn history_as_recorded() {
    let mut c = checks();
    let clean_cases = list(part("history", "clean"));
    let wrong: Vec<String> = clean_cases
        .iter()
        .filter_map(|case| {
            let case = list(case);
            let ours = history::clean(&loads(text(&case[0])), base_time()).map(Value::Dict);
            (!same_outcome(&case[1], &ours))
                .then(|| format!("{}: {}", text(&case[0]).chars().take(120).collect::<String>(), shown(&ours)))
        })
        .collect();
    c.check(
        &format!(
            "history: {} entries of every form cleaned as recorded (words cut, numbers as floats, parts plain)",
            clean_cases.len()
        ),
        wrong.is_empty(),
        &wrong,
    );
    let clock = Arc::new(StepClock(Mutex::new(base_time())));
    let problems: Vec<String> =
        list(part("history", "sequences")).iter().flat_map(|seq| history_sequence(seq, &clock)).collect();
    c.check(
        "history: adds, removes, Undo and reads as recorded, history.json byte for byte after each step, damaged files \
         set aside and said",
        problems.is_empty(),
        &problems,
    );
    let wrong: Vec<String> = list(part("history", "fingerprints"))
        .iter()
        .filter_map(|case| {
            let case = list(case);
            let filters = loads(text(&case[0]));
            let ours = history::fingerprint(filters.as_list().unwrap())
                .map(Value::from)
                .ok_or_else(|| StoreError::Words("none".into()));
            (!same_outcome(&case[1], &ours)).then(|| format!("{}: {}", text(&case[0]), shown(&ours)))
        })
        .collect();
    c.check(
        "history: the page's History keys of filters as recorded (sha1 of the sorted rows)",
        wrong.is_empty(),
        &wrong,
    );
    c.check(
        "history: the limit as recorded",
        part("history", "max").as_i64() == Some(history::MAX as i64),
        &part("history", "max"),
    );
}

fn listening_sequence(seq: &Value, clock: &Arc<StepClock>) -> Vec<String> {
    let name = text(seq.get("name").unwrap());
    let folder = session().folder(&format!("listen {name}"));
    let path = folder.join("listen.json");
    let mut max = listening::MAX_LISTS;
    let mut problems = Vec::new();
    for (i, step) in list(seq.get("steps").unwrap()).iter().enumerate() {
        let l = Listening::new(&path, clock.clone()).with_max_lists(max);
        if let Some(at) = step.get("at").and_then(Value::as_f64) {
            clock.at(base_time() + at);
        }
        let op = step.get("op").and_then(Value::as_str).unwrap_or_default();
        let device = step.get("device").and_then(Value::as_str).unwrap_or_default();
        let ours: Result<Value, StoreError> = match op {
            "max" => {
                max = step.get("n").and_then(Value::as_i64).unwrap() as usize;
                Ok(Value::Null)
            }
            "write" => {
                files::write_atomic(&path, text(step.get("text").unwrap()).as_bytes()).unwrap();
                Ok(Value::Null)
            }
            "put" => l.put(device, &loads(text(step.get("eqs").unwrap()))).map(Value::List),
            "get" => l.get(device).map(Value::List),
            other => panic!("an op {other}"),
        };
        let said: Vec<String> =
            files::take_set_aside_files_under(&folder).iter().map(|(p, b)| files::set_aside_words(p, b)).collect();
        let mut names: Vec<String> = std::fs::read_dir(&folder)
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        let recorded = step.get("result").unwrap();
        // (an EQ "added" at a time of more than 308 digits: 1.7.17's list stopped opening; here that EQ is left out)
        let special = recorded.get("error").and_then(Value::as_str) == Some("OverflowError") && op == "get";
        let result_ok =
            if special { matches!(&ours, Ok(Value::List(l)) if l.is_empty()) } else { same_outcome(recorded, &ours) };
        if !result_ok {
            problems.push(format!("{name} {i} {op} {device:?}: {} recorded {}", shown(&ours), dumps(recorded)));
        }
        let file = std::fs::read(&path).ok();
        if !same_file(step.get("file").unwrap(), file.as_deref()) {
            problems.push(format!("{name} {i} {op} {device:?}: the file differs"));
        }
        let recorded_names: Vec<&str> = list(step.get("files").unwrap()).iter().map(text).collect();
        if names != recorded_names || said.join(" ") != text(step.get("said").unwrap()) {
            problems.push(format!("{name} {i} {op}: files {names:?}, said {said:?}"));
        }
    }
    problems
}

#[test]
fn listening_as_recorded() {
    let mut c = checks();
    let cases = list(part("listening", "clean"));
    let wrong: Vec<String> = cases
        .iter()
        .filter_map(|case| {
            let case = list(case);
            let i = case[1].as_i64().unwrap() as usize;
            let ours = listening::clean(&loads(text(&case[0])), i, base_time()).map(Value::Dict);
            let recorded = &case[2];
            // (an "added" of more than 308 digits: Python's float() raised OverflowError, so does this app's)
            (!same_outcome(recorded, &ours))
                .then(|| format!("{} {i}: {}", text(&case[0]).chars().take(100).collect::<String>(), shown(&ours)))
        })
        .collect();
    c.check(
        &format!(
            "EQs to compare: {} EQs of every form cleaned as recorded (names, keys, colours, the graphic engine)",
            cases.len()
        ),
        wrong.is_empty(),
        &wrong,
    );
    let clock = Arc::new(StepClock(Mutex::new(base_time())));
    let problems: Vec<String> =
        list(part("listening", "sequences")).iter().flat_map(|seq| listening_sequence(seq, &clock)).collect();
    c.check(
        "EQs to compare: puts and gets as recorded (the limits, a list looked at once a day, files of another form), \
         listen.json byte for byte after each step",
        problems.is_empty(),
        &problems,
    );
    c.check(
        "EQs to compare: the limits as recorded",
        part("listening", "max_eqs").as_i64() == Some(listening::MAX_EQS as i64)
            && part("listening", "max_lists").as_i64() == Some(listening::MAX_LISTS as i64),
        &(),
    );
}

#[test]
fn sources_as_recorded() {
    let mut c = checks();
    let folder = session().folder("sources");
    let s = Sources::new(folder.join("sources.json"));
    let mut problems = Vec::new();
    for (i, step) in list(part("sources", "steps")).iter().enumerate() {
        let names: Vec<String> = step
            .get("names")
            .and_then(Value::as_list)
            .map(|l| l.iter().map(|n| text(n).to_owned()).collect())
            .unwrap_or_default();
        match step.get("op").and_then(Value::as_str).unwrap_or_default() {
            "write" => files::write_atomic(s.path(), text(step.get("text").unwrap()).as_bytes()).unwrap(),
            "record" => match loads(text(step.get("it").unwrap())) {
                Value::Dict(it) => s.record(&names, &it),
                other => panic!("a source {other:?}"),
            },
            _ => s.forget(&names),
        }
        let file = std::fs::read(s.path()).ok();
        if !same_file(step.get("file").unwrap(), file.as_deref()) {
            problems.push(format!(
                "{i}: the file {:?}",
                file.map(|f| String::from_utf8_lossy(&f).chars().take(200).collect::<String>())
            ));
        }
        if !same_text(step.get("read").unwrap(), &dumps(&Value::Dict(s.read()))) {
            problems.push(format!("{i}: read {}", dumps(&Value::Dict(s.read()))));
        }
    }
    c.check(
        "sources: records and forgets as recorded, sources.json byte for byte (indent 1, CRLF), a damaged file read as \
         no records and written again",
        problems.is_empty(),
        &problems,
    );
}

fn make_tree(top: &Path, tree: &Value) {
    for (rel, body) in tree.as_dict().expect("a tree") {
        let path = top.join(rel);
        files::make_folder(path.parent().unwrap()).unwrap();
        files::write_atomic(&path, text(body).as_bytes()).unwrap();
    }
}

#[test]
fn bring_over_as_recorded() {
    let mut c = checks();
    let base = session().folder("bring over");
    let (source, studio) = (base.join("AutoEQ Local"), base.join("AutoEQ Studio"));
    let b = fx().get("bring_over").unwrap();
    make_tree(&source, b.get("source").unwrap());
    make_tree(&studio, b.get("studio").unwrap());
    let data = studio.join("data").join("eq");
    let to = Destinations {
        eq_data: data.clone(),
        cache: data.join("cache"),
        sources: data.join("sources.json"),
        folders: vec![
            (r"inputs\target", studio.join("Targets")),
            (r"inputs\measurement", studio.join("Measurements")),
            ("output", studio.join("Saved EQs")),
            ("downloads", studio.join("downloads")),
        ],
    };
    let rel_all = |done: Vec<PathBuf>| -> Vec<String> {
        done.iter().map(|p| p.strip_prefix(&studio).unwrap().to_string_lossy().into_owned()).collect()
    };
    let before = snapshot(&studio);
    let first = rel_all(bring_over::bring_over_from(&source, &to).unwrap());
    let after = snapshot(&studio);
    let again = rel_all(bring_over::bring_over_from(&source, &to).unwrap());
    let recorded_first: Vec<&str> = list(b.get("first").unwrap()).iter().map(text).collect();
    let changes = same_changes(b.get("changes").unwrap(), &before, &after);
    c.check(
        "bring over: AutoEQ Local's files copied in the recorded order (the settings last), each byte for byte, its \
         records merged, a file already here kept; the second time nothing",
        first == recorded_first && changes.is_ok() && again.is_empty() && list(b.get("again").unwrap()).is_empty(),
        &(first, changes),
    );
    c.check(
        "bring over: the cache files that come along as recorded",
        dumps(b.get("cache_files").unwrap()) == dumps(&strings(&bring_over::CACHE_FILES.map(str::to_owned))),
        &(),
    );
    let mut wrong = Vec::new();
    for (i, m) in list(b.get("merges").unwrap()).iter().enumerate() {
        let folder = session().folder(&format!("merge {i}"));
        let (theirs, ours) = (folder.join("theirs.json"), folder.join("ours.json"));
        for (path, key) in [(&theirs, "theirs"), (&ours, "ours")] {
            if let Some(t) = m.get(key).and_then(Value::as_str) {
                files::write_atomic(path, t.as_bytes()).unwrap();
            }
        }
        let mut done = Vec::new();
        bring_over::merge_sources(&theirs, &ours, &mut done);
        let done: Vec<String> = done.iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect();
        let recorded: Vec<&str> = list(m.get("done").unwrap()).iter().map(text).collect();
        let file = std::fs::read(&ours).ok();
        if done != recorded || !same_file(m.get("file").unwrap(), file.as_deref()) {
            wrong.push(format!("{i}: {done:?}"));
        }
    }
    c.check(
        "bring over: records merged as recorded (the app's own first; nothing for a file of another form)",
        wrong.is_empty(),
        &wrong,
    );
}

#[test]
fn texts_that_dont_print_as_recorded() {
    let mut c = checks();
    // (str() of a list or an object writes a text's characters that don't print as Python escapes them: \x85,
    // \u200b, \U000e0001; each in its quotes as Python picks them)
    let odd = fx().get("odd_characters").expect("odd_characters");
    let cases = list(odd.get("filters").unwrap());
    let wrong: Vec<String> = cases
        .iter()
        .filter_map(|case| {
            let case = list(case);
            let ours = clean_filters(Some(&loads(text(&case[0])))).map(Value::List);
            (!same_outcome(&case[1], &ours)).then(|| format!("{}: {}", text(&case[0]), shown(&ours)))
        })
        .collect();
    c.check(
        "filters: a type that is a list or an object of texts with characters that don't print, or quotes, is refused \
         with its words as recorded (Python's escapes)",
        wrong.is_empty() && cases.len() > 15,
        &wrong,
    );
    let clock = Arc::new(StepClock(Mutex::new(base_time())));
    let problems: Vec<String> =
        list(odd.get("history").unwrap()).iter().flat_map(|seq| history_sequence(seq, &clock)).collect();
    c.check(
        "history: measurement files, words and a method that are lists or objects of such texts kept as recorded, \
         history.json byte for byte",
        problems.is_empty(),
        &problems,
    );
    let problems: Vec<String> =
        list(odd.get("listening").unwrap()).iter().flat_map(|seq| listening_sequence(seq, &clock)).collect();
    c.check(
        "EQs to compare: names, keys and notes that are lists or objects of such texts kept as recorded, listen.json \
         byte for byte",
        problems.is_empty(),
        &problems,
    );
}

/// An error's words with the folder `top` (as Python's repr shows it inside a file's name) written {top}, as the
/// recorder wrote them.
fn worded(e: &StoreError, top: &Path) -> String {
    let shown = words::repr(&top.to_string_lossy());
    e.to_string().replace(&shown[1..shown.len() - 1], "{top}")
}

#[test]
fn a_read_only_file_as_recorded() {
    let mut c = checks();
    // (Rust's own remove takes a file's read-only mark off and removes it: 1.7.17's Delete was refused by Windows)
    let top = session().folder("read only");
    let inp = Inputs::new(top.join("Targets"), top.join("Measurements"));
    let mut before = snapshot(&top);
    let mut problems = Vec::new();
    let mut delete = None;
    for (i, step) in list(part("read_only", "steps")).iter().enumerate() {
        let op = step.get("op").and_then(Value::as_str).unwrap_or_default();
        let started = Instant::now();
        let ours = match op {
            "mark" => {
                let name = step.get("name").and_then(Value::as_str).unwrap_or_default();
                files::set_read_only(&inp.folder(kind_of(step)).join(name), true)
                    .map(|()| Value::Null)
                    .map_err(Into::into)
            }
            _ => inputs_step(&inp, &top, step),
        };
        let took = started.elapsed();
        let recorded = step.get("result").unwrap();
        let fine = match (&ours, recorded.get("words").and_then(Value::as_str)) {
            // (the owner, 2026-12-21: Delete says so in plain words; 1.7.17's refusal, as recorded, said Windows')
            (Err(StoreError::Words(w)), Some(_)) if op == "remove" => {
                delete = Some((w.clone(), took));
                recorded.get("error").and_then(Value::as_str) == Some("PermissionError")
            }
            (Err(e @ StoreError::Io(io)), Some(words)) => {
                if op == "remove" {
                    delete = Some((worded(e, &top), took));
                }
                io.kind() == std::io::ErrorKind::PermissionDenied
                    && recorded.get("error").and_then(Value::as_str) == Some("PermissionError")
                    && worded(e, &top) == words
            }
            _ => same_outcome(recorded, &ours),
        };
        if !fine {
            problems.push(format!("{i} {op}: {} recorded {}", shown(&ours), dumps(recorded)));
        }
        let after = snapshot(&top);
        if let Err(e) = same_changes(step.get("changes").unwrap(), &before, &after) {
            problems.push(format!("{i} {op}: {e}"));
        }
        let mut marked: Vec<String> = after
            .iter()
            .filter(|(p, bytes)| {
                bytes.is_some() && std::fs::metadata(top.join(p)).is_ok_and(|m| m.permissions().readonly())
            })
            .map(|(p, _)| p.clone())
            .collect();
        marked.sort();
        let recorded_marked: Vec<&str> = list(step.get("read_only").unwrap()).iter().map(text).collect();
        if marked != recorded_marked {
            problems.push(format!("{i} {op}: read-only {marked:?}"));
        }
        before = after;
    }
    c.check(
        "inputs: Delete of a read-only file is refused, the file kept; Move of one is allowed, its mark kept (as recorded, \
         every file each step changed)",
        problems.is_empty(),
        &problems,
    );
    // (1.7.17 tried the file 11 times, 0.1 s apart, then said "[WinError 5] Access is denied: '<file>'")
    c.check(
        "inputs: Delete of a read-only file says so in plain words, without a second of tries: \"Couldn't delete \
         <name>: the file is read-only.\" (the owner, 2026-12-21)",
        delete.as_ref().is_some_and(|(words, took)| {
            words == "Couldn't delete RO L.txt: the file is read-only." && *took < Duration::from_millis(1000)
        }),
        &delete,
    );
}
