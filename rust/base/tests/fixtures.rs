//! base against what the Python app does today (tests/fixtures/base.json, recorded by
//! rust/tools/record_base_fixtures.py from a copy of the app): every folder of each kind of copy under each stand-in
//! variable, file names, one-step writes, set-aside files, JSON written and read, Python's text rules, natural order,
//! sentences and the log.

use std::path::{Path, PathBuf};

use base::clock::{FixedClock, Moment};
use base::files::{self, Encoding, Errors, Kind, Newline, TextOptions};
use base::log::{Log, stamped};
use base::places::{Env, Facts, Places, read_chosen, test_channel_crc};
use base::pyjson::{self, Style, Value};
use base::words::{self, NaturalKey};
use testkit::{StandIns, checks, session};

fn fx() -> &'static Value {
    testkit::fixture(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests")
            .join("fixtures")
            .join("base.json"),
    )
}

fn part(name: &str) -> &'static Value {
    fx().get(name)
        .unwrap_or_else(|| panic!("the fixture has no {name}"))
}

fn list(v: &Value) -> &Vec<Value> {
    v.as_list().expect("a list in the fixture")
}

fn text(v: &Value) -> &str {
    v.as_str().expect("a text in the fixture")
}

fn bytes_of_hex(h: &str) -> Vec<u8> {
    (0..h.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&h[i..i + 2], 16).expect("hex"))
        .collect()
}

/// A long input kept short in the fixture: its pieces, each so many times.
fn made(spec: &Value) -> String {
    list(spec)
        .iter()
        .map(|p| text(&list(p)[0]).repeat(list(p)[1].as_i64().unwrap_or(0) as usize))
        .collect()
}

/// A value read from JSON against the recorded one (non-finite numbers recorded as {"$float": word}, integers past
/// 2**64 as {"$int": digits}).
fn same_as_recorded(got: &Value, want: &Value) -> bool {
    if let Some(d) = want.as_dict().filter(|d| d.len() == 1) {
        if let Some(word) = d.get("$float").and_then(Value::as_str) {
            return matches!(got, Value::Float(x) if pyjson::float_json(*x) == word);
        }
        if let Some(digits) = d.get("$int").and_then(Value::as_str) {
            return matches!(got, Value::BigInt(t) if t == digits);
        }
    }
    match (got, want) {
        (Value::Float(a), Value::Float(b)) => a.to_bits() == b.to_bits(),
        (Value::List(a), Value::List(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(x, y)| same_as_recorded(x, y))
        }
        (Value::Dict(a), Value::Dict(b)) => {
            a.len() == b.len()
                && a.iter()
                    .zip(b)
                    .all(|((ka, va), (kb, vb))| ka == kb && same_as_recorded(va, vb))
        }
        _ => got == want,
    }
}

// ---------------------------------------------------------------- places

const DOCS: &str = r"Q:\Stand-in Documents";
const APO_INSTALL: &str = r"Q:\Stand-in APO";
const APO_CONFIG: &str = r"Q:\Stand-in APO\config here";

struct Marks {
    case: String,
    program: String,
    nodrive: String,
}

impl Marks {
    fn fill(&self, t: &str) -> String {
        t.replace("{program}", &self.program)
            .replace("{case}", &self.case)
            .replace("{nodrive}", &self.nodrive)
            .replace("{drive}", "C:")
            .replace("{documents}", DOCS)
            .replace("{apo}", APO_INSTALL)
    }

    fn fill_value(&self, v: &Value) -> Value {
        match v {
            Value::Str(s) => Value::Str(self.fill(s)),
            Value::List(l) => Value::List(l.iter().map(|x| self.fill_value(x)).collect()),
            Value::Dict(d) => Value::Dict(
                d.iter()
                    .map(|(k, x)| (k.clone(), self.fill_value(x)))
                    .collect(),
            ),
            other => other.clone(),
        }
    }
}

/// The settings file of a case, as the recorder wrote it.
fn settings_bytes(marks: &Marks, settings: &Value) -> Vec<u8> {
    let payload = marks.fill_value(settings.get("payload").expect("payload"));
    let mode = text(settings.get("mode").expect("mode"));
    let body = if mode == "raw" {
        text(&payload).to_owned()
    } else {
        pyjson::dumps(&payload, &Style::COMPACT)
    };
    match mode {
        "bom" => [&[0xEF, 0xBB, 0xBF][..], body.as_bytes()].concat(),
        "utf16" => files::encode(
            &body,
            &TextOptions {
                encoding: Encoding::Utf16,
                newline: Newline::Keep,
                errors: Errors::Strict,
            },
        )
        .expect("UTF-16"),
        _ => body.into_bytes(),
    }
}

fn shown(p: &Path) -> Value {
    Value::Str(p.to_string_lossy().into_owned())
}

fn opt(p: &Option<PathBuf>) -> Value {
    p.as_deref().map_or(Value::Null, shown)
}

#[test]
fn places_of_each_kind_of_copy() {
    let mut c = checks();
    let folder = session().folder("places");
    let (mut wrong, mut decided) = (Vec::new(), Vec::new());
    for (n, case) in list(part("places")).iter().enumerate() {
        let case_dir = format!(r"C:\T\c{n:02}");
        let marks = Marks {
            program: format!(r"{case_dir}\AutoEQ Studio"),
            nodrive: case_dir[2..].to_owned(),
            case: case_dir,
        };
        let mut env = Env::default();
        for (k, v) in case.get("env").and_then(Value::as_dict).expect("env") {
            if let Some(v) = v.as_str() {
                env.set(k, &marks.fill(v));
            }
        }
        let kind = text(case.get("kind").expect("kind"));
        let (installed, test_build) = (
            kind == "installed" || kind == "test build",
            kind.starts_with("test build"),
        );
        let out = case.get("out").expect("out");
        let want = |k: &str| marks.fill_value(out.get(k).unwrap_or(&Value::Null));
        let mut chosen = None;
        if let Some(settings) = case.get("settings").filter(|s| !s.is_null()) {
            let path = folder.join(format!("settings {n}.json"));
            files::write_atomic(&path, &settings_bytes(&marks, settings)).expect("a settings file");
            let read = read_chosen(&path);
            if matches!(text(settings.get("mode").expect("mode")), "bom" | "utf16") {
                // (1.7.17's paths.py read settings.json as plain UTF-8 only; this app reads it in any encoding)
                decided.push((n, read.clone()));
            } else {
                if read
                    .as_deref()
                    .map(|s| Value::Str(s.to_owned()))
                    .unwrap_or(Value::Null)
                    != want("chosen_folder")
                {
                    wrong.push(format!("case {n}: chosen folder {read:?}"));
                }
                chosen = read;
            }
        }
        let documents =
            (text(case.get("docs").expect("docs")) == "answer").then(|| DOCS.to_owned());
        let beside: Vec<&str> = list(case.get("beside").expect("beside"))
            .iter()
            .map(text)
            .collect();
        let is_beside = |name: &str| beside.contains(&name);
        let facts = Facts {
            env: &env,
            program: &marks.program,
            installed,
            test_build,
            chosen,
            documents,
            beside: &is_beside,
        };
        let p = Places::work_out(&facts);
        let apo = match text(case.get("apo").expect("apo")) {
            "both" => Some((APO_INSTALL.to_owned(), Some(APO_CONFIG.to_owned()))),
            "install" => Some((APO_INSTALL.to_owned(), None)),
            _ => None,
        };
        let apo_folders = match p.apo_folders(&StandIns {
            apo,
            ..Default::default()
        }) {
            Some((i, c)) => Value::List(vec![shown(&i), shown(&c)]),
            None => Value::List(vec![Value::Null, Value::Null]),
        };
        let channel = match case.get("test_key").and_then(Value::as_str) {
            Some(key) => text(out.get("SERVER").expect("SERVER")).replace(
                "{crc}",
                &format!("{:08x}", test_channel_crc(&marks.fill(key))),
            ),
            None => text(out.get("SERVER").expect("SERVER")).to_owned(),
        };
        let mutex_held = out
            .get("mutex_held")
            .and_then(Value::as_bool)
            .expect("mutex_held");
        let mut got: Vec<(&str, Value, Value)> = vec![
            ("NAME", Value::from(p.name), want("NAME")),
            ("INSTALLED", Value::Bool(p.installed), want("INSTALLED")),
            ("TEST_BUILD", Value::Bool(p.test_build), want("TEST_BUILD")),
            ("PROGRAM", shown(&p.program), want("PROGRAM")),
            ("DATA", shown(&p.data), want("DATA")),
            ("LOCAL", opt(&p.local), want("LOCAL")),
            ("SETTINGS", shown(&p.settings), want("SETTINGS")),
            ("LOG", shown(&p.log), want("LOG")),
            (
                "DEFAULT_FILES",
                shown(&p.default_files),
                want("DEFAULT_FILES"),
            ),
            ("ROOT", shown(&p.root), want("ROOT")),
            ("TARGETS", shown(&p.targets), want("TARGETS")),
            ("MEASUREMENTS", shown(&p.measurements), want("MEASUREMENTS")),
            ("SAVED_EQS", shown(&p.saved_eqs), want("SAVED_EQS")),
            ("SOURCES", shown(&p.sources), want("SOURCES")),
            ("CACHE", shown(&p.cache), want("CACHE")),
            ("DOWNLOADS", shown(&p.downloads), want("DOWNLOADS")),
            ("SEED", shown(&p.seed), want("SEED")),
            (
                "AUTOEQ_OUTPUT",
                shown(&p.autoeq_output),
                want("AUTOEQ_OUTPUT"),
            ),
            (
                "EQ_SWITCHER_SETTINGS",
                shown(&p.eq_switcher_settings),
                want("EQ_SWITCHER_SETTINGS"),
            ),
            ("apo_folders", apo_folders, want("apo_folders")),
            ("SERVER", Value::Str(p.channel.clone()), Value::Str(channel)),
            (
                "MUTEX",
                Value::Bool(p.mutex.is_some()),
                Value::Bool(mutex_held),
            ),
        ];
        if p.mutex.is_some() {
            got.push((
                "MUTEX name",
                Value::from(p.mutex.clone().unwrap_or_default()),
                want("MUTEX"),
            ));
        }
        if let Some(eq) = out.get("eq") {
            let eq = marks.fill_value(eq);
            let e = |k: &str| eq.get(k).cloned().unwrap_or(Value::Null);
            got.extend([
                ("eq DATA", shown(&p.eq_data), e("DATA")),
                (
                    "eq SETTINGS_PATH",
                    shown(&p.eq_settings),
                    e("SETTINGS_PATH"),
                ),
                ("eq CACHE", shown(&p.cache), e("CACHE")),
                ("eq TARGET_DIR", shown(&p.targets), e("TARGET_DIR")),
                ("eq MEAS_DIR", shown(&p.measurements), e("MEAS_DIR")),
                ("eq OUTPUT_DIR", shown(&p.saved_eqs), e("OUTPUT_DIR")),
                ("eq SOURCES_PATH", shown(&p.sources), e("SOURCES_PATH")),
                ("eq DOWNLOAD_DIR", shown(&p.downloads), e("DOWNLOAD_DIR")),
                ("eq ROOT", shown(&p.root), e("ROOT")),
                ("eq STUDIO_DATA", shown(&p.data), e("STUDIO_DATA")),
            ]);
            // (bring_over.needed: its rule of the variables, where AutoEQ Local is there to bring)
            let bring = out.get("bring").expect("bring");
            if !bring.get("default_source").is_none_or(Value::is_null) {
                got.push((
                    "bring over",
                    Value::Bool(p.bring_over_allowed()),
                    bring.get("needed").cloned().unwrap_or_default(),
                ));
            }
        }
        for (k, g, w) in got {
            if g != w {
                wrong.push(format!(
                    "case {n} ({kind}, {}): {k} is {g:?}, Python's {w:?}",
                    text(case.get("name").expect("name"))
                ));
            }
        }
    }
    c.check(
        "places: every folder of each recorded copy (run from its folder, installed, the test build) under each stand-in \
         variable is the Python app's, with its one-copy channel and mutex",
        wrong.is_empty() && list(part("places")).len() == 88,
        &wrong,
    );
    c.check(
        "places: a settings file saved with a byte-order mark or as UTF-16 still names the folder chosen for your files \
         (1.7.17 read only plain UTF-8 there)",
        decided.len() == 4 && decided.iter().all(|(_, r)| r.as_deref().is_some_and(|f| f.ends_with(r"\chosen"))),
        &decided,
    );
    let crc: Vec<(String, String)> = list(part("crc_names"))
        .iter()
        .map(|p| {
            (
                text(&list(p)[1]).to_owned(),
                format!("{:08x}", test_channel_crc(text(&list(p)[0]))),
            )
        })
        .collect();
    c.check(
        "places: a test copy's channel name has the CRC-32 Python's start.py gives its folder (any case, either slash)",
        crc.iter().all(|(a, b)| a == b) && crc.len() == 10,
        &crc,
    );
}

// ---------------------------------------------------------------- file names, writes, set-aside files

#[test]
fn safe_names_as_python_makes_them() {
    let mut c = checks();
    let cases = list(part("safe_name"));
    let wrong: Vec<String> = cases
        .iter()
        .filter_map(|case| {
            let a = list(case);
            let (name, fb, max, keep) = (
                text(&a[0]),
                text(&a[1]),
                a[2].as_i64().unwrap_or(0) as usize,
                a[3] == Value::Bool(true),
            );
            let got = files::safe_name(name, fb, max, keep);
            (got != text(&a[4])).then(|| {
                format!(
                    "{name:?} ({fb:?}, {max}, {keep}): {got:?}, Python's {:?}",
                    text(&a[4])
                )
            })
        })
        .collect();
    c.check(
        "files: safe names of the odd names list are the Python app's",
        wrong.is_empty() && cases.len() > 1000,
        &wrong,
    );
}

fn options(case: &Value) -> TextOptions {
    let encoding = match text(case.get("encoding").expect("encoding")) {
        "utf-8-sig" => Encoding::Utf8Sig,
        "utf-16" => Encoding::Utf16,
        "cp1252" => Encoding::Cp1252,
        "latin-1" => Encoding::Latin1,
        "ascii" => Encoding::Ascii,
        _ => Encoding::Utf8,
    };
    let newline = match case.get("newline").and_then(Value::as_str) {
        None | Some("\r\n") => Newline::Crlf,
        Some("\r") => Newline::Cr,
        Some(_) => Newline::Keep,
    };
    let errors = match text(case.get("errors").expect("errors")) {
        "replace" => Errors::Replace,
        "xmlcharrefreplace" => Errors::XmlCharRefReplace,
        _ => Errors::Strict,
    };
    TextOptions {
        encoding,
        newline,
        errors,
    }
}

#[test]
fn one_step_writes_give_python_s_bytes() {
    let mut c = checks();
    let folder = session().folder("writes");
    let mut wrong = Vec::new();
    for (i, case) in list(part("writes")).iter().enumerate() {
        let name = text(case.get("name").expect("name"));
        let path = folder.join(format!("w{i:03}.txt"));
        let want = case.get("bytes").and_then(Value::as_str).map(bytes_of_hex);
        if let Some(indent) = case.get("json_indent") {
            let mut d = pyjson::Dict::new();
            d.insert(
                "b".into(),
                Value::List(vec![
                    Value::Int(1),
                    Value::Float(2.5),
                    Value::from("\u{e9}"),
                ]),
            );
            d.insert("a".into(), Value::Null);
            d.insert("n".into(), Value::Float(f64::NAN));
            d.insert("e".into(), Value::Dict(pyjson::Dict::new()));
            d.insert("l".into(), Value::List(Vec::new()));
            files::write_json(&path, &Value::Dict(d), indent.as_i64().map(|n| n as usize))
                .expect("write_json");
            if std::fs::read(&path).ok() != want {
                wrong.push(name.to_owned());
            }
            continue;
        }
        if let Some(before) = case.get("before").and_then(Value::as_str) {
            files::write_atomic(&path, &bytes_of_hex(before)).expect("the file there before");
        }
        let done = match case.get("text").and_then(Value::as_str) {
            Some(t) => files::write_text(&path, t, &options(case)),
            None => files::write_atomic(
                &path,
                &bytes_of_hex(text(case.get("text_hex").expect("text_hex"))),
            ),
        };
        let refused = !case.get("error").is_none_or(Value::is_null);
        if done.is_err() != refused || std::fs::read(&path).ok() != want {
            wrong.push(format!("{name}: {done:?}"));
        }
    }
    let left: Vec<_> = std::fs::read_dir(&folder)
        .unwrap()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
        .collect();
    c.check(
        "files: one-step writes give the Python app's bytes (line ends, encodings, refusals) and leave no temporary file",
        wrong.is_empty() && left.is_empty(),
        &(wrong, left.len()),
    );
    let mut enc_wrong = Vec::new();
    for case in list(part("encoding_of")) {
        let path = folder.join(format!("enc {}.txt", text(case.get("name").expect("name"))));
        if let Some(h) = case.get("bytes").and_then(Value::as_str) {
            files::write_atomic(&path, &bytes_of_hex(h)).expect("a file");
        }
        let got = (
            files::encoding_of(&path, Encoding::Utf8).name(),
            files::encoding_of(&path, Encoding::Cp1252).name(),
        );
        if got
            != (
                text(case.get("encoding").expect("e")),
                text(case.get("with_default").expect("d")),
            )
        {
            enc_wrong.push((text(case.get("name").expect("name")).to_owned(), got));
        }
    }
    c.check(
        "files: the encoding to write a file back in is the Python app's",
        enc_wrong.is_empty(),
        &enc_wrong,
    );
}

#[test]
fn damaged_files_set_aside_as_python_does() {
    let mut c = checks();
    let folder = session().folder("aside");
    let path = folder.join("twice.json");
    let aside = part("aside");
    let mut wrong = Vec::new();
    let mut taken_first = Vec::new();
    for (i, step) in list(aside.get("steps").expect("steps")).iter().enumerate() {
        let name = text(step.get("name").expect("name"));
        match (
            step.get("bytes").and_then(Value::as_str),
            step.get("made").filter(|m| !m.is_null()),
        ) {
            (Some(h), _) => files::write_atomic(&path, &bytes_of_hex(h)).expect("a file"),
            (None, Some(spec)) => {
                files::write_atomic(&path, made(spec).as_bytes()).expect("a file")
            }
            (None, None) => {
                if path.exists() {
                    files::remove_file(&path).expect("removed");
                }
            }
        }
        let kind = if text(step.get("kind").expect("kind")) == "list" {
            Kind::List
        } else {
            Kind::Dict
        };
        let got = if text(step.get("reader").expect("reader")) == "kept" {
            files::read_json_kept(&path, kind).expect("read_json_kept")
        } else {
            files::read_json(&path).unwrap_or(Value::from("default"))
        };
        let mut names: Vec<String> = std::fs::read_dir(&folder)
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        let want_names: Vec<&str> = list(step.get("files").expect("files"))
            .iter()
            .map(text)
            .collect();
        let taken = files::take_set_aside_files_under(&folder);
        let log: String = taken
            .iter()
            .map(|(p, b)| format!("{}\n", files::set_aside_log_line(p, b)))
            .collect();
        let want_log =
            text(step.get("log").expect("log")).replace("{dir}", &folder.to_string_lossy());
        if !same_as_recorded(&got, step.get("value").expect("value"))
            || names != want_names
            || log != want_log
        {
            wrong.push(format!("{name}: {got:?}, {names:?}, {log:?}"));
        }
        if i < 2 {
            taken_first.extend(taken);
        }
    }
    let words: Vec<String> = taken_first
        .iter()
        .map(|(p, b)| files::set_aside_words(p, b))
        .collect();
    let want_words: Vec<&str> = list(aside.get("words").expect("words"))
        .iter()
        .map(text)
        .collect();
    c.check(
        "files: a damaged data file of yours is set aside as the Python app does (.bad, then .2.bad, never over an \
         earlier copy; read in any encoding; NaN words read back; the cache reader gives nothing instead), said in the \
         log and in the same words",
        wrong.is_empty() && words == want_words,
        &(wrong, words),
    );
}

// ---------------------------------------------------------------- JSON

#[test]
fn json_written_as_python_writes_it() {
    let mut c = checks();
    let mut wrong = Vec::new();
    let mut styles = 0;
    for case in list(part("dumps")) {
        let source = text(case.get("value").expect("value"));
        let v = match pyjson::loads(source) {
            Ok(v) => v,
            Err(e) => {
                wrong.push(format!("{source}: {e}"));
                continue;
            }
        };
        for s in list(case.get("styles").expect("styles")) {
            let s = list(s);
            let style = Style {
                indent: s[0].as_i64().map(|n| n as usize),
                ensure_ascii: s[1] == Value::Bool(true),
                sort_keys: s[2] == Value::Bool(true),
            };
            styles += 1;
            let got = pyjson::dumps(&v, &style);
            if got != text(&s[3]) {
                wrong.push(format!("{style:?}: {got:?}, Python's {:?}", text(&s[3])));
            }
        }
    }
    c.check(
        "json: json.dumps' text of odd strings and numbers, with indent 1 and 2 or none, ensure_ascii, NaN and sort_keys",
        wrong.is_empty() && styles == 65 * 12,
        &wrong,
    );
    let floats = list(part("floats"));
    let wrong_floats: Vec<String> = floats
        .iter()
        .filter_map(|f| {
            let f = list(f);
            let raw = bytes_of_hex(text(&f[0]));
            let x = f64::from_le_bytes(raw.try_into().ok()?);
            let back = pyjson::loads(text(&f[1])).ok().and_then(|v| v.as_f64());
            let got = pyjson::float_json(x);
            (got != text(&f[1]) || back.map(f64::to_bits) != Some(x.to_bits()))
                .then(|| format!("{x:e}: {got}, Python's {}", text(&f[1])))
        })
        .collect();
    c.check(
        "json: floats are written as Python's repr writes them and read back to the same number",
        wrong_floats.is_empty() && floats.len() > 4000,
        &wrong_floats,
    );
    let ties = list(part("float_ties"));
    let wrong_ties: Vec<String> = ties
        .iter()
        .filter_map(|f| {
            let f = list(f);
            let x = f64::from_le_bytes(bytes_of_hex(text(&f[0])).try_into().ok()?);
            let got = pyjson::float_json(x);
            (got != text(&f[1])).then(|| format!("{got}, Python's {}", text(&f[1])))
        })
        .collect();
    c.check(
        "json: a float halfway between two shortest texts is written as Python's repr writes it (the one ending in an \
         even digit), so ids and fingerprints over JSON stay the same",
        wrong_ties.is_empty() && ties.len() == 400,
        &wrong_ties,
    );
}

#[test]
fn json_read_as_python_reads_it() {
    let mut c = checks();
    let mut wrong = Vec::new();
    for case in list(part("loads")) {
        let t = match case.get("made").filter(|m| !m.is_null()) {
            Some(spec) => made(spec),
            None => text(case.get("text").expect("text")).to_owned(),
        };
        let got = pyjson::loads(&t);
        let ok = case.get("ok") == Some(&Value::Bool(true));
        let right = match (&got, ok) {
            (Ok(v), true) => same_as_recorded(v, case.get("value").expect("value")),
            (Err(_), false) => true,
            _ => false,
        };
        if !right {
            wrong.push(format!("{:?}: {got:?}", words::cut(&t, 60)));
        }
    }
    c.check(
        "json: what json.loads reads (NaN words, a key given twice, numbers, escapes) and what it refuses (trailing \
         commas, control characters, a byte-order mark, nesting far too deep, an integer of more than 4300 digits)",
        wrong.is_empty(),
        &wrong,
    );
}

// ---------------------------------------------------------------- Python's text rules, natural order, sentences

fn ranges(name: &str) -> Vec<(u32, u32)> {
    list(part("unicode").get(name).expect("ranges"))
        .iter()
        .map(|r| {
            (
                list(r)[0].as_i64().unwrap_or(0) as u32,
                list(r)[1].as_i64().unwrap_or(0) as u32,
            )
        })
        .collect()
}

fn mapping(name: &str) -> std::collections::HashMap<u32, String> {
    part("unicode")
        .get(name)
        .and_then(Value::as_dict)
        .expect("a mapping")
        .iter()
        .map(|(k, v)| (u32::from_str_radix(k, 16).unwrap_or(0), text(v).to_owned()))
        .collect()
}

#[test]
fn python_s_text_rules_code_point_by_code_point() {
    let mut c = checks();
    let (space, digit, format) = (ranges("space"), ranges("digit"), ranges("format"));
    let (lower, upper, fold) = (mapping("lower"), mapping("upper"), mapping("casefold"));
    let within = |r: &[(u32, u32)], cp: u32| r.iter().any(|&(a, b)| (a..=b).contains(&cp));
    let mut wrong = Vec::new();
    for cp in 0..=0x10FFFFu32 {
        let Some(ch) = char::from_u32(cp) else {
            continue;
        };
        let one = ch.to_string();
        let same = |map: &std::collections::HashMap<u32, String>, got: String| {
            got == *map.get(&cp).unwrap_or(&one)
        };
        if words::is_space(ch) != within(&space, cp)
            || words::is_digit(ch) != within(&digit, cp)
            || words::is_format(ch) != within(&format, cp)
            || !same(&lower, words::lower(&one))
            || !same(&upper, words::upper(&one))
            || !same(&fold, words::casefold(&one))
        {
            wrong.push(format!("U+{cp:04X}"));
        }
    }
    let values_right = digit.iter().all(|&(lo, hi)| {
        (lo..=hi).all(|cp| char::from_u32(cp).and_then(words::digit_value) == Some((cp - lo) % 10))
    });
    c.check(
        "words: white space, digits, format characters and case (lower, upper, casefold) are Python 3.14's, code point \
         by code point",
        wrong.is_empty() && values_right,
        &wrong,
    );
    let normcase = mapping("normcase");
    let mut wrong_paths: Vec<String> = (0..=0x10FFFFu32)
        .filter_map(char::from_u32)
        .filter(|&ch| ch != '/')
        .filter(|&ch| {
            words::normcase(&ch.to_string())
                != *normcase.get(&(ch as u32)).unwrap_or(&ch.to_string())
        })
        .map(|ch| format!("U+{:04X}", ch as u32))
        .collect();
    let pairs = |name: &str| -> Vec<(String, String)> {
        list(part("unicode").get(name).expect("pairs"))
            .iter()
            .map(|p| (text(&list(p)[0]).to_owned(), text(&list(p)[1]).to_owned()))
            .collect()
    };
    let (sigmas, paths) = (pairs("lower_strings"), pairs("normcase_strings"));
    wrong_paths.extend(
        paths
            .iter()
            .filter(|(s, want)| words::normcase(s) != *want)
            .map(|(s, want)| {
                format!(
                    "normcase {s:?}: {:?}, Python's {want:?}",
                    words::normcase(s)
                )
            }),
    );
    let wrong_sigmas: Vec<String> = sigmas
        .iter()
        .filter(|(s, want)| words::lower(s) != *want)
        .map(|(s, want)| format!("{s:?}: {:?}, Python's {want:?}", words::lower(s)))
        .collect();
    c.check(
        "words: paths' case is os.path.normcase's (Windows' own lower case: İ, ẞ, Georgian and Cherokee capitals stay), \
         code point by code point, and \"/\" is \"\\\"",
        wrong_paths.is_empty() && normcase.len() == 1013 && words::normcase("C:/X") == r"c:\x",
        &wrong_paths,
    );
    c.check(
        "words: str.lower makes a capital sigma that ends a word \"ς\", as Python does",
        wrong_sigmas.is_empty() && sigmas.len() > 20,
        &wrong_sigmas,
    );
}

#[test]
fn inside_as_python_compares_paths() {
    let mut c = checks();
    let cases = list(part("inside"));
    let wrong: Vec<String> = cases
        .iter()
        .filter_map(|case| {
            let a = list(case);
            let (path, folder, want) = (text(&a[0]), text(&a[1]), a[2] == Value::Bool(true));
            let got = files::inside(Path::new(path), Path::new(folder));
            (got != want).then(|| format!("inside({path:?}, {folder:?}) is {got}, Python's {want}"))
        })
        .collect();
    c.check(
        "files: inside a folder compares the paths as os.path.normcase writes them (any case and slash, \"..\" taken \
         out), so two folders whose names only Python's str.lower makes alike stay apart",
        wrong.is_empty() && cases.len() == 26,
        &wrong,
    );
}

#[test]
fn natural_order_sentences_and_names() {
    let mut c = checks();
    let w = part("words");
    let mut wrong = Vec::new();
    for case in list(w.get("natural").expect("natural")) {
        let names: Vec<&str> = list(case.get("names").expect("names"))
            .iter()
            .map(text)
            .collect();
        let mut natural = names.clone();
        natural.sort_by_key(|n| NaturalKey::new(n));
        let mut devices = names.clone();
        devices.sort_by_key(|n| NaturalKey::whole_numbers(n));
        let want = |k: &str| {
            list(case.get(k).expect("order"))
                .iter()
                .map(text)
                .collect::<Vec<_>>()
        };
        if natural != want("natural") || devices != want("devices") {
            wrong.push(format!("{names:?}: {natural:?} / {devices:?}"));
        }
    }
    c.check(
        "words: names sort as the Python app sorts them (natural order with decimals; the devices' with whole numbers)",
        wrong.is_empty(),
        &wrong,
    );
    let mut wrong = Vec::new();
    for case in list(w.get("sentences").expect("sentences")) {
        let parts: Vec<&str> = list(case.get("parts").expect("parts"))
            .iter()
            .map(text)
            .collect();
        let got = [
            words::sentences(&parts),
            words::tracer_sentences(&parts),
            words::join_lines(&parts),
        ];
        let want =
            ["make_an_eq", "tracer", "check"].map(|k| text(case.get(k).expect("words")).to_owned());
        if got != want {
            wrong.push(format!("{parts:?}: {got:?}"));
        }
    }
    for case in list(w.get("names").expect("names")) {
        let names: Vec<&str> = list(case.get("names").expect("names"))
            .iter()
            .map(text)
            .collect();
        let firsts: Vec<String> = (1..=3).map(|s| words::first_names(&names, s)).collect();
        let want: Vec<&str> = list(case.get("first").expect("first"))
            .iter()
            .map(text)
            .collect();
        if words::and_list(&names) != text(case.get("and_list").expect("and_list"))
            || firsts != want
        {
            wrong.push(format!("{names:?}: {firsts:?}"));
        }
    }
    c.check(
        "words: sentences and names are joined as the Python app joins them (a period between sentences, \"A, B, and C\", \
         \"A and 2 more devices\")",
        wrong.is_empty(),
        &wrong,
    );
}

// ---------------------------------------------------------------- the log

#[test]
fn the_log_as_python_writes_it() {
    let mut c = checks();
    let log = part("log");
    let st = log.get("stamped").expect("stamped");
    let mut at_start = true;
    let got: String = list(st.get("writes").expect("writes"))
        .iter()
        .map(|w| {
            stamped(
                text(w),
                &mut at_start,
                text(st.get("stamp").expect("stamp")),
            )
        })
        .collect();
    c.check(
        "log: every line starts with its time, also lines written in pieces",
        got == text(st.get("text").expect("text")),
        &got,
    );
    let moment = Moment {
        unix: 0.0,
        year: 2026,
        month: 12,
        day: 19,
        hour: 10,
        minute: 20,
        second: 30,
    };
    let mut wrong = Vec::new();
    for case in list(log.get("files").expect("files")) {
        let folder = session().folder("log");
        let path = folder.join("app.log");
        if let Some(size) = case.get("size_before").and_then(Value::as_i64) {
            files::write_atomic(&path, &vec![b'x'; size as usize]).expect("an old log");
        }
        let l = Log::open(&path, std::sync::Arc::new(FixedClock(moment))).expect("the log");
        l.line("hello")
            .and_then(|_| l.line("two\nlines"))
            .expect("written");
        drop(l);
        let raw = std::fs::read(&path).expect("app.log");
        let tail = &raw[raw.len().saturating_sub(200)..];
        let old = std::fs::metadata(folder.join("app.log.old"))
            .ok()
            .map(|m| m.len() as i64);
        if tail != bytes_of_hex(text(case.get("log").expect("log")))
            || raw.len() as i64 != case.get("log_size").and_then(Value::as_i64).unwrap_or(-1)
            || old != case.get("old_size").and_then(Value::as_i64)
        {
            wrong.push(format!(
                "{}: {} bytes, old {old:?}",
                text(case.get("name").expect("name")),
                raw.len()
            ));
        }
    }
    c.check(
        "log: a log over 1,000,000 bytes at start becomes app.log.old; lines end in CRLF, as the Python app wrote them",
        wrong.is_empty(),
        &wrong,
    );
}
