//! exports against what the Python app does today (tests/fixtures/exports.json, recorded by
//! rust/tools/record_exports_fixtures.py from a copy of python-final): every file Save filters writes, byte for byte,
//! each format's text and notes for chosen and random EQs, what each EQ app does to the filters, the pre-amp rule,
//! the file names, the files a save would replace, and the convolution WAV. Words, bytes and rounded values are
//! compared exactly (a text of the random EQs by its length and CRC-32); maths (the WAV's samples, the filters'
//! coefficients and dB) within 1e-6.

use std::collections::BTreeMap;
use std::path::Path;

use base::pyjson::Value;
use exports::apps::{self, App};
use exports::response::{biquad, eq_gain, note_grid};
use exports::*;
use testkit::{checks, session};

fn fx() -> &'static Value {
    testkit::fixture(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures").join("exports.json"))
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

fn number(v: &Value) -> f64 {
    v.as_f64().expect("a number in the fixture")
}

fn strings(v: &Value) -> Vec<String> {
    list(v).iter().map(|t| text(t).to_owned()).collect()
}

/// The fixture's text of a file's bytes (one character per byte) as the bytes.
fn latin1(v: &Value) -> Vec<u8> {
    text(v).chars().map(|c| u8::try_from(u32::from(c)).expect("a byte")).collect()
}

/// zlib's CRC-32, as the recorder keeps a text.
fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in bytes {
        crc ^= u32::from(b);
        for _ in 0..8 {
            crc = if crc & 1 == 1 { (crc >> 1) ^ 0xEDB8_8320 } else { crc >> 1 };
        }
    }
    !crc
}

fn base64(text: &str) -> Vec<u8> {
    const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = Vec::with_capacity(text.len() / 4 * 3);
    let (mut acc, mut bits) = (0u32, 0);
    for c in text.bytes().filter(|&c| c != b'=') {
        acc = (acc << 6) | ALPHABET.iter().position(|&a| a == c).expect("base64") as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    out
}

fn floats(v: &Value, size: usize) -> Vec<f64> {
    base64(text(v))
        .chunks(size)
        .map(|c| {
            if size == 4 {
                f64::from(f32::from_le_bytes(c.try_into().unwrap()))
            } else {
                f64::from_le_bytes(c.try_into().unwrap())
            }
        })
        .collect()
}

/// Whether a difference is within the tolerance (a NaN never is).
fn within(d: f64, tolerance: f64) -> bool {
    d <= tolerance
}

/// The larger of two differences, a NaN kept (f64::max would drop it).
fn worse(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() { f64::NAN } else { a.max(b) }
}

/// The samples the fixture kept of a response (the start, every n-th, the end) beside ours at the same places:
/// (frames, the largest difference, where).
fn kept_differ(kept: &Value, ours: &[f64], size: usize) -> (usize, f64, String) {
    let frames = kept.get("frames").and_then(Value::as_i64).unwrap() as usize;
    let stride = kept.get("stride").and_then(Value::as_i64).unwrap() as usize;
    let start = floats(kept.get("start").unwrap(), size);
    let every = floats(kept.get("every").unwrap(), size);
    let end = floats(kept.get("end").unwrap(), size);
    let mut worst = (0.0f64, String::new());
    let mut at = |what: &str, i: usize, want: f64| {
        let d = ours.get(i).map_or(f64::INFINITY, |o| (o - want).abs());
        if !worst.0.is_nan() && (d.is_nan() || d > worst.0) {
            worst = (d, format!("{what} sample {i}: ours {:?}, the Python app {want}", ours.get(i)));
        }
    };
    for (i, &w) in start.iter().enumerate() {
        at("start", i, w);
    }
    for (j, &w) in every.iter().enumerate() {
        at("every", j * stride, w);
    }
    for (j, &w) in end.iter().enumerate() {
        at("end", frames - end.len() + j, w);
    }
    (frames, worst.0, worst.1)
}

/// What the recorder keeps of an error: Python's type and its words.
fn as_python(e: &ExportError) -> (&'static str, String) {
    let kind = match e {
        ExportError::Words(_) => "ValueError",
        ExportError::TooLarge(_) => "OverflowError",
        ExportError::Io { .. } => "OSError",
    };
    (kind, e.to_string())
}

fn same_error(recorded: &Value, e: &ExportError) -> bool {
    let (kind, words) = as_python(e);
    recorded.get("error").and_then(Value::as_str) == Some(kind)
        && recorded.get("words").and_then(Value::as_str) == Some(&words)
}

/// A filter as given, unchecked (as impulse_response and engines.eq_gain take it): PK and on unless said.
fn raw_filter(v: &Value) -> Filter {
    Filter {
        kind: Kind::from_code(v.get("type").and_then(Value::as_str).unwrap_or("PK")).unwrap(),
        freq: number(v.get("freq").unwrap()),
        gain: number(v.get("gain").unwrap()),
        q: number(v.get("q").unwrap()),
        enabled: v.get("enabled").and_then(Value::as_bool).unwrap_or(true),
    }
}

/// The recorded EQs by label: (filters as checked, the pre-amp written, the name made safe).
fn eqs() -> BTreeMap<String, (Vec<Filter>, f64, String)> {
    list(part("eqs"))
        .iter()
        .map(|e| {
            let label = text(e.get("label").unwrap()).to_owned();
            let filters = filters_from(e.get("filters")).unwrap_or_else(|err| panic!("{label}: {err}"));
            let preamp = preamp_value(clean_preamp(e.get("preamp")).unwrap()).unwrap();
            let name = file_base(text(e.get("name").unwrap()), NAME_MAX);
            (label, (filters, preamp, name))
        })
        .collect()
}

/// The first few differences of a comparison, for a check's detail.
#[derive(Default)]
struct Differences {
    found: Vec<String>,
    count: usize,
}

impl Differences {
    fn add(&mut self, what: String) {
        self.count += 1;
        if self.found.len() < 4 {
            self.found.push(what);
        }
    }

    fn none(&self) -> bool {
        self.count == 0
    }
}

impl std::fmt::Debug for Differences {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(out, "{} difference(s): {}", self.count, self.found.join(" | "))
    }
}

// ---------------------------------------------------------------- the tables

#[test]
fn tables_as_recorded() {
    let mut c = checks();
    let t = part("tables");
    let endings: Vec<(String, String)> =
        Format::ALL.iter().filter_map(|f| f.ending().map(|e| (f.key().to_owned(), e.to_owned()))).collect();
    let recorded_endings: Vec<(String, String)> =
        t.get("endings").unwrap().as_dict().unwrap().iter().map(|(k, v)| (k.clone(), text(v).to_owned())).collect();
    c.check(
        "tables: the formats, their order and the endings of their files' names are 1.7.17's",
        strings(t.get("formats").unwrap()) == FORMATS
            && endings == recorded_endings
            && Format::ALL.iter().all(|f| Format::from_key(f.key()) == Some(*f)),
        &(endings, recorded_endings),
    );
    let digits = |d: &apps::Digits| match d {
        apps::Digits::Places(n) => Value::Int(*n as i64),
        apps::Digits::QDecimals => Value::from("q"),
        apps::Digits::All => Value::Null,
    };
    let mut wrong = Differences::default();
    let recorded = t.get("apps").unwrap().as_dict().unwrap();
    for app in apps::APPS {
        let Some(r) = recorded.get(app.key) else {
            wrong.add(format!("{} not recorded", app.key));
            continue;
        };
        let range = |key: &str, ours: Option<(f64, f64)>| {
            let theirs = r.get(key).map(|v| (number(&list(v)[0]), number(&list(v)[1])));
            theirs == ours
        };
        let ok = text(r.get("name").unwrap()) == app.name
            && range("freq", app.freq)
            && range("gain", app.gain)
            && range("q", app.q)
            && list(r.get("digits").unwrap()).iter().zip(&app.digits).all(|(w, d)| *w == digits(d));
        if !ok {
            wrong.add(format!("{}: {r:?}", app.key));
        }
    }
    let limits: Vec<i64> = list(t.get("limits").unwrap()).iter().map(|v| v.as_i64().unwrap()).collect();
    let ours = [
        SQUIGLINK_FILTERS,
        EASYEFFECTS_FILTERS,
        texts::UAPP_BANDS,
        texts::SOUNDSOURCE_FILTERS,
        texts::VOICEMEETER_CELLS,
        texts::ROCKBOX_PEAKS,
    ]
    .map(|n| n as i64);
    c.check(
        "tables: each EQ app's name, ranges and file precision, and the formats' filter limits, are 1.7.17's",
        wrong.none()
            && recorded.len() == apps::APPS.len()
            && limits == ours
            && NAME_MAX as i64 == t.get("name_max").and_then(Value::as_i64).unwrap(),
        &(wrong, limits),
    );
}

// ---------------------------------------------------------------- the texts

/// One format's text and notes as `write` makes them.
fn text_of(key: &str, cfg: &Value, filters: &[Filter], preamp: f64, name: &str) -> (Option<String>, Vec<String>) {
    let mut notes = Vec::new();
    let t = match key {
        "apo" => Some(apo_text(cfg, filters, preamp, &mut notes)),
        "soundsource" => soundsource_text(cfg, filters, preamp, &mut notes),
        "poweramp" => Some(poweramp_json(filters, preamp, name, &mut notes)),
        "uapp" => uapp_xml(filters, preamp, name, &mut notes),
        "voicemeeter" => voicemeeter_xml(filters, preamp, &mut notes),
        "rockbox" => rockbox_cfg(filters, preamp, &mut notes),
        other => panic!("no format {other}"),
    };
    (t, notes)
}

#[test]
fn texts_and_notes_as_recorded() {
    let mut c = checks();
    let eqs = eqs();
    let cfgs = part("text_cfgs");
    let (mut wrong, mut count) = (Differences::default(), 0);
    for entry in list(part("texts")) {
        let label = text(entry.get("label").unwrap());
        let (filters, preamp, name) = &eqs[label];
        for (key, want) in entry.get("texts").unwrap().as_dict().unwrap() {
            let (format, qd) = key.split_once(' ').unwrap();
            let (got, notes) = text_of(format, cfgs.get(qd).unwrap(), filters, *preamp, name);
            let kept = got.as_ref().map(|t| (t.len() as i64, i64::from(crc32(t.as_bytes()))));
            let recorded = match want.get("text").unwrap() {
                Value::Null => None,
                t => Some((t.get("len").unwrap().as_i64().unwrap(), t.get("crc32").unwrap().as_i64().unwrap())),
            };
            count += 1;
            if kept != recorded || notes != strings(want.get("notes").unwrap()) {
                wrong.add(format!("{label}, {key}: ours {got:?} {notes:?}; the Python app {want:?}"));
            }
        }
    }
    c.check(
        &format!(
            "texts: {count} texts of the six formats for {} EQs, with their notes, as 1.7.17 writes them (Q decimals 3 \
             and 1)",
            list(part("texts")).len()
        ),
        wrong.none() && count > 900,
        &wrong,
    );
}

#[test]
fn what_each_app_gets_as_recorded() {
    let mut c = checks();
    let eqs = eqs();
    let mut wrong = Differences::default();
    let cases = list(part("for_app"));
    for case in cases {
        let label = text(case.get("label").unwrap());
        let app: &App = apps::APPS.iter().find(|a| a.key == text(case.get("app").unwrap())).unwrap();
        let qd = case.get("q_decimals").and_then(Value::as_i64).unwrap() as usize;
        let (applied, past) = for_app(app, &eqs[label].0, qd);
        let want = list(case.get("applied").unwrap());
        let same = applied.len() == want.len()
            && applied.iter().zip(want).all(|(f, w)| {
                let bits = |key: &str| number(w.get(key).unwrap()).to_bits();
                f.kind.code() == text(w.get("type").unwrap())
                    && f.enabled == w.get("enabled").and_then(Value::as_bool).unwrap()
                    && f.freq.to_bits() == bits("freq")
                    && f.gain.to_bits() == bits("gain")
                    && f.q.to_bits() == bits("q")
            });
        let past: Vec<&str> = past.iter().map(|p| p.key()).collect();
        if !same || past != strings(case.get("past").unwrap()) {
            wrong.add(format!("{label}, {}: ours {applied:?} {past:?}", app.key));
        }
    }
    c.check(
        &format!("for_app: {} EQs as each EQ app gets them, and the values past its ranges, as recorded", cases.len()),
        wrong.none() && !cases.is_empty(),
        &wrong,
    );
}

// ---------------------------------------------------------------- numbers and names

#[test]
fn preamps_and_names_as_recorded() {
    let mut c = checks();
    let numbers = part("numbers");
    let mut wrong = Differences::default();
    for case in list(numbers.get("preamp_value").unwrap()) {
        let (v, want) = (&list(case)[0], &list(case)[1]);
        let ok = match preamp_value(number(v)) {
            Ok(p) => want.get("ok").is_some_and(|w| number(w).to_bits() == p.to_bits()),
            Err(e) => same_error(want, &e),
        };
        if !ok {
            wrong.add(format!("{v:?}: ours {:?}, the Python app {want:?}", preamp_value(number(v))));
        }
    }
    c.check("numbers: the pre-amp written (rounded down to 0.1 dB) and its refusal as recorded", wrong.none(), &wrong);
    let mut wrong = Differences::default();
    for case in list(numbers.get("clean_preamp").unwrap()) {
        let (v, want) = (&list(case)[0], &list(case)[1]);
        let ok = match clean_preamp(Some(v)) {
            Ok(p) => want.get("ok").is_some_and(|w| number(w).to_bits() == p.to_bits()),
            Err(e) => same_error(want, &e),
        };
        if !ok {
            wrong.add(format!("{v:?}: ours {:?}, the Python app {want:?}", clean_preamp(Some(v))));
        }
    }
    c.check("numbers: the pre-amp the page sends, read as a number or refused, as recorded", wrong.none(), &wrong);

    let names = part("names");
    let mut wrong = Differences::default();
    let bases = list(names.get("file_base").unwrap());
    for case in bases {
        let case = list(case);
        let max_len = case[1].as_i64().map_or(NAME_MAX, |n| n as usize);
        let ours = file_base(text(&case[0]), max_len);
        if ours != text(&case[2]) {
            wrong.add(format!("{:?} ({max_len}): ours {ours:?}, the Python app {:?}", case[0], case[2]));
        }
    }
    c.check(
        &format!(
            "names: {} names made into file names (safe, long ones cut at a word with …) as recorded",
            bases.len()
        ),
        wrong.none(),
        &wrong,
    );
    let mut wrong = Differences::default();
    for case in list(names.get("file_names").unwrap()) {
        let case = list(case);
        let got = file_names(&case[0], text(&case[1]), Some(&case[2]));
        let ok = match &got {
            Ok(pairs) => case[3].get("ok").is_some_and(|w| {
                let want: Vec<(String, String)> =
                    list(w).iter().map(|p| (text(&list(p)[0]).to_owned(), text(&list(p)[1]).to_owned())).collect();
                pairs.iter().map(|(f, n)| (f.key().to_owned(), n.clone())).collect::<Vec<_>>() == want
            }),
            Err(e) => same_error(&case[3], e),
        };
        if !ok {
            wrong.add(format!("{:?} {:?}: ours {got:?}, the Python app {:?}", case[1], case[2], case[3]));
        }
    }
    c.check(
        "names: each format's file name, the formats asked for and their refusal (\"Unknown file format: …\") as recorded",
        wrong.none(),
        &wrong,
    );
}

// ---------------------------------------------------------------- the files

/// What `write` left in a folder: {name: bytes}, or None when there is no folder.
fn folder_files(folder: &Path) -> Option<BTreeMap<String, Vec<u8>>> {
    folder.is_dir().then(|| {
        testkit::snapshot(folder)
            .into_iter()
            .map(|(p, bytes)| (p.file_name().unwrap().to_string_lossy().into_owned(), bytes))
            .collect()
    })
}

/// A WAV of ours against the recorded one: its head exactly, both channels the same, the kept samples within 1e-6.
fn wav_problem(ours: &[u8], want: &Value) -> Option<String> {
    let head = latin1(want.get("head").unwrap());
    if ours.len() < head.len() || ours[..head.len()] != head[..] {
        return Some(format!("head: ours {:?}", &ours[..ours.len().min(head.len())]));
    }
    let data: Vec<f32> = ours[head.len()..].chunks(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect();
    let (left, right): (Vec<f64>, Vec<f64>) = data.chunks(2).map(|p| (f64::from(p[0]), f64::from(p[1]))).unzip();
    if left != right {
        return Some("the channels differ".to_owned());
    }
    let (frames, worst, at) = kept_differ(want, &left, 4);
    (frames != left.len() || !within(worst, 1e-6))
        .then(|| format!("{} frames (the Python app {frames}); {worst:e} at {at}", left.len()))
}

#[test]
fn every_file_saved_as_recorded() {
    let mut c = checks();
    let cases = list(part("writes"));
    let (mut wrong, mut files_seen, mut wavs_seen) = (Differences::default(), 0, 0);
    for (i, case) in cases.iter().enumerate() {
        let label = text(case.get("label").unwrap());
        let folder = session().folder(&format!("write {i}")).join("out");
        let mut notes = Vec::new();
        let got = filters_from(case.get("filters")).and_then(|f| {
            let p = clean_preamp(case.get("preamp"))?;
            write(
                case.get("cfg").unwrap(),
                &f,
                p,
                text(case.get("name").unwrap()),
                case.get("formats"),
                &folder,
                &mut notes,
            )
        });
        let want = case.get("outcome").unwrap();
        let same_outcome = match &got {
            Ok(w) => want.get("ok").is_some_and(|ok| {
                let names: Vec<(String, String)> = list(ok.get("written").unwrap())
                    .iter()
                    .map(|p| (text(&list(p)[0]).to_owned(), text(&list(p)[1]).to_owned()))
                    .collect();
                let ours: Vec<(String, String)> = w
                    .files
                    .iter()
                    .map(|(f, p)| (f.key().to_owned(), p.file_name().unwrap().to_string_lossy().into_owned()))
                    .collect();
                ours == names
                    && w.files.iter().all(|(_, p)| p.parent() == Some(folder.as_path()))
                    && number(ok.get("preamp").unwrap()).to_bits() == w.preamp.to_bits()
            }),
            Err(e) => same_error(want, e),
        };
        if !same_outcome || notes != strings(case.get("notes").unwrap()) {
            wrong.add(format!("{label}: ours {got:?} {notes:?}; the Python app {want:?} {:?}", case.get("notes")));
            continue;
        }
        let ours = folder_files(&folder);
        match (case.get("files").unwrap(), &ours) {
            (Value::Null, None) => {}
            (Value::Dict(recorded), Some(ours)) => {
                if recorded.keys().collect::<Vec<_>>() != ours.keys().collect::<Vec<_>>() {
                    wrong.add(format!("{label}: files {:?}", ours.keys().collect::<Vec<_>>()));
                    continue;
                }
                for (name, record) in recorded {
                    files_seen += 1;
                    let problem = match (record.get("bytes"), record.get("wav")) {
                        (Some(bytes), _) => (latin1(bytes) != ours[name])
                            .then(|| format!("ours {:?}", String::from_utf8_lossy(&ours[name]))),
                        (_, Some(wav)) => {
                            wavs_seen += 1;
                            wav_problem(&ours[name], wav)
                        }
                        _ => Some("not recorded".to_owned()),
                    };
                    if let Some(p) = problem {
                        wrong.add(format!("{label}, {name}: {p}"));
                    }
                }
            }
            (recorded, ours) => {
                wrong.add(format!("{label}: files {:?}, the Python app {recorded:?}", ours.as_ref().map(BTreeMap::len)))
            }
        }
    }
    c.check(
        &format!(
            "files: {} saves as 1.7.17 makes them: their answers, notes and refusals, and {files_seen} files byte for \
             byte (encodings, line ends, names), the {wavs_seen} convolution WAVs' heads exactly and samples within 1e-6",
            cases.len()
        ),
        wrong.none() && files_seen > 80 && wavs_seen >= 6,
        &wrong,
    );
}

#[test]
fn files_to_replace_as_recorded() {
    let mut c = checks();
    let replace = part("replace");
    let mut wrong = Differences::default();
    for (i, case) in list(replace.get("files_to_replace").unwrap()).iter().enumerate() {
        let label = text(case.get("label").unwrap());
        let folder = session().folder(&format!("replace {i}"));
        for name in strings(case.get("there").unwrap()) {
            base::files::write_atomic(&folder.join(name), b"").unwrap();
        }
        let filters = match case.get("filters").unwrap() {
            Value::Null => None,
            f => Some(filters_from(Some(f)).unwrap()),
        };
        let got = files_to_replace(
            case.get("cfg").unwrap(),
            text(case.get("name").unwrap()),
            case.get("formats"),
            &folder,
            filters.as_deref(),
        );
        let want = case.get("outcome").unwrap();
        let ok = match &got {
            Ok(names) => want.get("ok").is_some_and(|w| *names == strings(w)),
            Err(e) => same_error(want, e),
        };
        if !ok {
            wrong.add(format!("{label}: ours {got:?}, the Python app {want:?}"));
        }
    }
    c.check(
        "replace: the files a save would replace, asked about only for the formats that can hold the EQ, as recorded",
        wrong.none(),
        &wrong,
    );
    let eqs = eqs();
    let cfgs = list(replace.get("writable_cfgs").unwrap());
    let mut wrong = Differences::default();
    let cases = list(replace.get("writable").unwrap());
    for case in cases {
        let case = list(case);
        let cfg = &cfgs[case[0].as_i64().unwrap() as usize];
        let label = text(&case[1]);
        let format = Format::from_key(text(&case[2])).unwrap();
        if writable(cfg, format, &eqs[label].0) != case[3].as_bool().unwrap() {
            wrong.add(format!("{label}, {}", format.key()));
        }
    }
    c.check(
        &format!("replace: {} answers of whether a format can hold an EQ, as recorded", cases.len()),
        wrong.none() && cases.len() > 500,
        &wrong,
    );
}

// ---------------------------------------------------------------- the convolution and the maths

#[test]
fn impulse_responses_as_recorded() {
    let mut c = checks();
    let mut wrong = Differences::default();
    for case in list(part("impulses")) {
        let label = text(case.get("label").unwrap());
        let filters: Vec<Filter> = list(case.get("filters").unwrap()).iter().map(raw_filter).collect();
        let fs = case.get("fs").and_then(Value::as_i64).unwrap();
        let mut notes = Vec::new();
        let got = impulse_response(&filters, number(case.get("preamp").unwrap()), fs, &mut notes);
        let problem = match (got, case.get("response").unwrap()) {
            (Ok(None), Value::Null) => None,
            (Ok(Some(h)), kept @ Value::Dict(_)) => {
                let (frames, worst, at) = kept_differ(kept, &h, 8);
                (frames != h.len() || !within(worst, 1e-6))
                    .then(|| format!("{} frames (the Python app {frames}); {worst:e} at {at}", h.len()))
            }
            (other, _) => Some(format!("ours {other:?}")),
        };
        if problem.is_some() || notes != strings(case.get("notes").unwrap()) {
            wrong.add(format!("{label}: {problem:?} {notes:?}"));
        }
    }
    c.check(
        "convolution: impulse responses at 44.1, 48 and 96 kHz within 1e-6, their lengths, fades and notes, and the \
         filters refused, as recorded",
        wrong.none(),
        &wrong,
    );
}

#[test]
fn the_notes_maths_as_recorded() {
    let mut c = checks();
    let maths = part("maths");
    let grid: Vec<f64> = list(maths.get("grid").unwrap()).iter().map(number).collect();
    let worst_grid = grid.iter().zip(note_grid()).map(|(w, o)| ((w - o) / w).abs()).fold(0.0, worse);
    c.check(
        "maths: the notes' 1,000 frequencies from 20 Hz to 20 kHz (NumPy's geomspace), within 1e-6 of each",
        grid.len() == note_grid().len() && within(worst_grid, 1e-6),
        &worst_grid,
    );
    let mut wrong = Differences::default();
    for case in list(maths.get("biquad").unwrap()) {
        let case = list(case);
        let kind = Kind::from_code(text(&case[0])).unwrap();
        let ours = biquad(kind, number(&case[1]), number(&case[2]), number(&case[3]), number(&case[4]));
        let want: Vec<f64> = list(&case[5]).iter().map(number).collect();
        if ours.iter().zip(&want).any(|(o, w)| !within((o - w).abs(), 1e-6)) {
            wrong.add(format!("{case:?}: ours {ours:?}"));
        }
    }
    c.check("maths: each filter's coefficients (engines.biquad) within 1e-6", wrong.none(), &wrong);
    let mut wrong = Differences::default();
    for case in list(maths.get("eq_gain").unwrap()) {
        let filters: Vec<Filter> = list(&list(case)[0]).iter().map(raw_filter).collect();
        let want: Vec<f64> = list(&list(case)[1]).iter().map(number).collect();
        let ours = eq_gain(note_grid(), &filters, 48000.0);
        let worst = ours.iter().zip(&want).map(|(o, w)| (o - w).abs()).fold(0.0, worse);
        if ours.len() != want.len() || !within(worst, 1e-6) {
            wrong.add(format!("{filters:?}: {worst:e}"));
        }
    }
    c.check(
        "maths: what filters do on the notes' grid, in dB (engines.eq_gain: switched-off ones and a frequency of 0 do \
         nothing), within 1e-6",
        wrong.none(),
        &wrong,
    );
}
