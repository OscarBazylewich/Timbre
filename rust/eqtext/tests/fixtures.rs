//! eqtext against what the Python app does today (tests/fixtures/eqtext.json, recorded by
//! rust/tools/record_eqtext_fixtures.py from a copy of python-final): Python's own rules that reading EQ text depends
//! on, every recorded Filter line as APO reads and plays it, each form's dB on the grid, whole texts read as Make an
//! EQ reads them, profiles' summaries and names, and the loudness of EQ files beside Listen's measure. Numbers are
//! compared bit for bit, words exactly; Listen's measure (NumPy's sums there) within 1e-9 dB, the drawn dB within
//! 1e-6 dB.

use std::path::Path;

use base::pyjson::{Dict, Value};
use eqtext::apoline::{self, Coefficients, Parsed};
use eqtext::py::{self, Arith};
use eqtext::text::{EDIT_FREQ, EDIT_GAIN, EDIT_Q, Limit, PlainFilter};
use eqtext::{EqFilter, EqText, FilterLine, Level, NotAnEqFile, Summary};
use regex::Regex;
use testkit::checks;

fn fx() -> &'static Value {
    testkit::fixture(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures").join("eqtext.json"))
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

/// A recorded number (NaN and the infinities recorded as their words).
fn number(v: &Value) -> f64 {
    match v.as_str() {
        Some("NaN") => f64::NAN,
        Some("Infinity") => f64::INFINITY,
        Some("-Infinity") => f64::NEG_INFINITY,
        _ => v.as_f64().expect("a number in the fixture"),
    }
}

fn num(x: f64) -> Value {
    if x.is_nan() {
        Value::Str("NaN".into())
    } else if x.is_infinite() {
        Value::Str(if x > 0.0 { "Infinity" } else { "-Infinity" }.into())
    } else {
        Value::Float(x)
    }
}

fn s(t: &str) -> Value {
    Value::Str(t.to_owned())
}

fn dict(pairs: Vec<(&str, Value)>) -> Value {
    Value::Dict(pairs.into_iter().map(|(k, v)| (k.to_owned(), v)).collect::<Dict>())
}

/// What Python raised, as the recorder keeps it.
fn raised(e: Arith) -> Value {
    dict(vec![("raises", s(if e == Arith::ZeroDivision { "ZeroDivisionError" } else { "OverflowError" }))])
}

/// Whether a value is the recorded one: numbers bit for bit (an integer and the same float alike, NaN as NaN),
/// objects with the same keys.
fn same(got: &Value, want: &Value) -> bool {
    match (got, want) {
        (Value::Float(_) | Value::Int(_), Value::Float(_) | Value::Int(_)) => {
            got.as_f64().map(f64::to_bits) == want.as_f64().map(f64::to_bits)
        }
        (Value::List(a), Value::List(b)) => a.len() == b.len() && a.iter().zip(b).all(|(x, y)| same(x, y)),
        (Value::Dict(a), Value::Dict(b)) => {
            a.len() == b.len() && a.iter().all(|(k, v)| b.get(k).is_some_and(|w| same(v, w)))
        }
        _ => got == want,
    }
}

/// The first few differences of a comparison, for a check's detail.
struct Differences {
    found: Vec<String>,
    count: usize,
}

impl Differences {
    fn new() -> Differences {
        Differences { found: Vec::new(), count: 0 }
    }

    fn compare(&mut self, what: &str, got: &Value, want: &Value) {
        if !same(got, want) {
            self.count += 1;
            if self.found.len() < 4 {
                self.found.push(format!("{what:?}: got {got:?}, the Python app {want:?}"));
            }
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

// ---------------------------------------------------------------- the results as the recorder writes them

fn parsed(p: &Parsed) -> Value {
    match p {
        Parsed::Biquad(b) => Value::List(vec![
            s("biquad"),
            dict(vec![
                ("kind", s(b.kind.code())),
                ("on", Value::Bool(b.on)),
                ("freq", num(b.freq)),
                ("gain", num(b.gain)),
                ("value", num(b.value)),
                ("by_width", Value::Bool(b.by_width)),
                ("corner", Value::Bool(b.corner)),
            ]),
        ]),
        Parsed::Nothing => Value::List(vec![s("none"), Value::Null]),
        Parsed::Other(what) => Value::List(vec![s("other"), s(what)]),
        Parsed::Bad(why) => Value::List(vec![s("bad"), s(why)]),
    }
}

fn eq_filter(f: &EqFilter) -> Value {
    dict(vec![
        ("type", s(&f.kind)),
        ("freq", num(f.freq)),
        ("gain", num(f.gain)),
        ("q", num(f.q)),
        ("enabled", Value::Bool(f.enabled)),
    ])
}

fn filter_line(r: Result<FilterLine, Arith>) -> Value {
    match r {
        Ok(FilterLine::Filter(f)) => Value::List(vec![s("filter"), eq_filter(&f)]),
        Ok(FilterLine::Nothing) => Value::List(vec![s("none"), Value::Null]),
        Ok(FilterLine::Other(what)) => Value::List(vec![s("other"), s(&what)]),
        Ok(FilterLine::Bad(why)) => Value::List(vec![s("bad"), s(why)]),
        Err(e) => raised(e),
    }
}

fn eq_text(r: &EqText) -> Value {
    dict(vec![
        ("filters", Value::List(r.filters.iter().map(eq_filter).collect())),
        ("preamp", r.preamp.map_or(Value::Null, num)),
        ("left_out", Value::List(r.left_out.iter().map(|w| s(w)).collect())),
        ("format", s(&r.format)),
    ])
}

fn summary(r: &Result<Summary, NotAnEqFile>) -> Value {
    match r {
        Ok(sm) => dict(vec![
            ("filters", Value::Int(sm.filters as i64)),
            ("preamp", num(sm.preamp)),
            ("graphic", Value::Bool(sm.graphic)),
        ]),
        Err(e) => dict(vec![("refused", s(&e.0))]),
    }
}

fn level(l: &Level) -> Value {
    dict(vec![("db", num(l.db)), ("peak", num(l.peak)), ("complete", Value::Bool(l.complete))])
}

fn coefficients(c: &Coefficients) -> Value {
    Value::List([c.b0, c.b1, c.b2, c.a1, c.a2].into_iter().map(num).collect())
}

fn or_raised(r: Result<f64, Arith>) -> Value {
    r.map_or_else(raised, num)
}

fn plain(p: Option<PlainFilter>) -> Value {
    p.map_or(Value::Null, |p| {
        dict(vec![("type", s(p.kind)), ("freq", num(p.freq)), ("gain", num(p.gain)), ("q", num(p.q))])
    })
}

/// A recorded answer that was an error of the Python app (it stopped there; this crate answers).
fn python_raised(v: &Value) -> bool {
    v.get("raises").is_some()
}

// ---------------------------------------------------------------- the checks

#[test]
fn the_limits_the_grid_and_the_weights() {
    let mut c = checks();
    let limits = part("limits");
    let limit_is = |key: &str, lim: Limit| {
        let l = limits.get(key).expect("a limit");
        l.get("min").map(number) == Some(lim.min)
            && l.get("max").map(number) == Some(lim.max)
            && l.get("unit").and_then(Value::as_str).unwrap_or("") == lim.unit
    };
    c.check(
        "eqtext: the filter editor's limits and the sample rate a width in octaves is read at are the Python app's",
        limit_is("freq", EDIT_FREQ)
            && limit_is("gain", EDIT_GAIN)
            && limit_is("q", EDIT_Q)
            && number(part("fs")) == eqtext::FS,
        &limits,
    );
    let grid: Vec<f64> = list(part("grid")).iter().map(number).collect();
    let aw: Vec<f64> = list(part("aw")).iter().map(number).collect();
    let bits = |a: &[f64], b: &[f64]| a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.to_bits() == y.to_bits());
    c.check(
        "level: the 241 frequencies and their A-weights are the Python app's, bit for bit",
        bits(eqtext::level::grid(), &grid) && bits(eqtext::level::weights(), &aw),
        &(grid.len(), aw.len()),
    );
}

#[test]
fn python_s_rules() {
    let mut c = checks();
    let py_part = part("python");
    let get = |k: &str| list(py_part.get(k).expect("a part of python"));
    let mut floats = Differences::new();
    for case in get("float") {
        let [t, want] = &list(case)[..] else { panic!("a float case") };
        let got = py::float(text(t)).map_or_else(|| dict(vec![("raises", s("ValueError"))]), num);
        floats.compare(text(t), &got, want);
    }
    c.check(
        "py: float() of odd texts reads as Python's (Unicode digits and spaces, \"_\" between digits, inf and nan, \
         extreme values, refusals)",
        floats.none(),
        &floats,
    );
    let mut written = Differences::new();
    for case in get("round") {
        let [x, places, want] = &list(case)[..] else { panic!("a round case") };
        let places = places.as_i64().expect("places") as usize;
        written.compare(&format!("round({:?}, {places})", number(x)), &num(py::round(number(x), places)), want);
    }
    for case in get("g") {
        let [x, want] = &list(case)[..] else { panic!("a g case") };
        written.compare(&format!("{:?}:g", number(x)), &s(&py::format_g(number(x))), want);
    }
    c.check(
        "py: round(x, n) and format(x, \"g\") give Python's digits (the decimal nearest the exact value, a tie to the \
         even digit)",
        written.none(),
        &written,
    );
    let mut lines = Differences::new();
    for case in get("splitlines") {
        let [t, want] = &list(case)[..] else { panic!("a splitlines case") };
        lines.compare(text(t), &Value::List(py::splitlines(text(t)).into_iter().map(s).collect()), want);
    }
    c.check("py: str.splitlines() breaks lines where Python does", lines.none(), &lines);
    let mut maths = Differences::new();
    for case in get("squares") {
        let [x, want] = &list(case)[..] else { panic!("a square") };
        maths.compare(&format!("{:?} ** 2", number(x)), &or_raised(py::pow(number(x), 2.0)), want);
    }
    for case in get("pow10") {
        let [y, want] = &list(case)[..] else { panic!("a power of 10") };
        maths.compare(&format!("10 ** {:?}", number(y)), &or_raised(py::pow(10.0, number(y))), want);
    }
    for case in get("sum") {
        let [values, want] = &list(case)[..] else { panic!("a sum") };
        let values: Vec<f64> = list(values).iter().map(number).collect();
        maths.compare(&format!("sum of {}", values.len()), &num(py::sum(values.iter().copied())), want);
    }
    c.check(
        "py: x ** 2 and 10 ** x are the C library's pow, with Python's errors, and sum() Python's compensated sum",
        maths.none() && get("squares").len() > 40,
        &maths,
    );
}

/// Every character (surrogates can't be one in Rust), with whether a set of [first, last] runs holds it.
fn sweep(runs: &Value, mut each: impl FnMut(char, bool)) {
    let runs: Vec<(u32, u32)> = list(runs)
        .iter()
        .map(|r| (list(r)[0].as_i64().expect("a code") as u32, list(r)[1].as_i64().expect("a code") as u32))
        .collect();
    let mut at = 0;
    for code in 0..=0x10FFFFu32 {
        while at < runs.len() && runs[at].1 < code {
            at += 1;
        }
        if let Some(ch) = char::from_u32(code) {
            each(ch, at < runs.len() && runs[at].0 <= code);
        }
    }
}

#[test]
fn python_s_character_classes() {
    let mut c = checks();
    let classes = part("python").get("classes").expect("the classes");
    let one = |p: &str| Regex::new(&format!("^(?:{p})$")).expect("a valid pattern");
    let mut buf = [0u8; 4];
    let (space, digit) = (one(&format!("[{}]", base::words::SPACE_CLASS)), one(r"\d"));
    let (mut spaces, mut digits, mut words) = (Vec::new(), Vec::new(), Vec::new());
    sweep(classes.get("space").expect("space"), |ch, python| {
        if space.is_match(ch.encode_utf8(&mut buf)) != python || base::words::is_space(ch) != python {
            spaces.push(ch as u32);
        }
    });
    sweep(classes.get("digit").expect("digit"), |ch, python| {
        if digit.is_match(ch.encode_utf8(&mut buf)) != python || base::words::is_digit(ch) != python {
            digits.push(ch as u32);
        }
    });
    sweep(classes.get("word").expect("word"), |ch, python| {
        if py::is_word(ch) != python {
            words.push(ch as u32);
        }
    });
    c.check(
        "py: Python's \\s and \\d over every character are the patterns' (and base's), and its \\w the word characters \
         after \"ON\" in a profile's Filter line",
        spaces.is_empty() && digits.is_empty() && words.is_empty(),
        &(spaces, digits, words.len(), words.iter().take(20).collect::<Vec<_>>()),
    );
    let letters = classes.get("letters").and_then(Value::as_dict).expect("the letters");
    let any_letter = one(py::LETTER_CI);
    let mut past_ascii = Vec::new();
    for code in 128..=0x10FFFFu32 {
        if let Some(ch) = char::from_u32(code)
            && any_letter.is_match(ch.encode_utf8(&mut buf))
        {
            past_ascii.push(ch);
        }
    }
    let mut wrong = Vec::new();
    for (letter, extra) in letters {
        let pattern = one(&py::ci(letter));
        let extra: Vec<u32> = list(extra).iter().map(|v| v.as_i64().expect("a code") as u32).collect();
        for ch in past_ascii.iter().copied().chain(('a'..='z').chain('A'..='Z')) {
            let python =
                ch.eq_ignore_ascii_case(&letter.chars().next().expect("a letter")) || extra.contains(&(ch as u32));
            if pattern.is_match(ch.encode_utf8(&mut buf)) != python {
                wrong.push(format!("{letter} {ch:?}"));
            }
        }
    }
    let python_past_ascii: Vec<u32> = {
        let mut all: Vec<u32> =
            letters.values().flat_map(|v| list(v).iter().map(|c| c.as_i64().expect("a code") as u32)).collect();
        all.sort_unstable();
        all.dedup();
        all
    };
    c.check(
        "py: a letter under Python's re.IGNORECASE is the patterns' (the Turkish i's, the long s and the Kelvin sign \
         too), and [A-Za-z] matches no other character past ASCII",
        wrong.is_empty() && past_ascii.iter().map(|ch| *ch as u32).collect::<Vec<_>>() == python_past_ascii,
        &(wrong, past_ascii, python_past_ascii),
    );
}

#[test]
fn filter_lines_as_apo_reads_and_plays_them() {
    let mut c = checks();
    let (mut read, mut played) = (Differences::new(), Differences::new());
    let lines = list(part("lines"));
    for case in lines {
        let line = text(case.get("line").expect("a line"));
        let p = apoline::parse(line);
        read.compare(line, &parsed(&p), case.get("parse").expect("parse"));
        let fl = case.get("filter_line").map(list).expect("filter_line");
        read.compare(line, &filter_line(eqtext::filter_line(line, 48000.0)), &fl[0]);
        read.compare(&format!("{line} at 44.1 kHz"), &filter_line(eqtext::filter_line(line, 44100.0)), &fl[1]);
        let Parsed::Biquad(b) = p else { continue };
        played.compare(line, &or_raised(apoline::centre(&b)), case.get("centre").expect("centre"));
        let shelf = if matches!(b.kind, apoline::Kind::Ls | apoline::Kind::Hs) {
            or_raised(apoline::shelf_s(&b))
        } else {
            Value::Null
        };
        played.compare(line, &shelf, case.get("shelf_s").expect("shelf_s"));
        for fs in [48000.0, 44100.0] {
            let got = apoline::coefficients(&b, fs);
            let want = case.get(&format!("coefficients {fs}")).expect("coefficients");
            played.compare(line, &got.map_or_else(raised, |c| c.as_ref().map_or(Value::Null, coefficients)), want);
            if let (Ok(Some(co)), Some(gains)) = (got, case.get(&format!("gain_db {fs}"))) {
                let ours = [20.0, 100.0, 1000.0, 10000.0, 20000.0].map(|f| or_raised(apoline::gain_db(&co, f, fs)));
                played.compare(line, &Value::List(ours.to_vec()), gains);
            }
        }
    }
    c.check(
        &format!(
            "apoline: every recorded Filter line ({} of them, chosen and made at random) is read as the Python app's \
             apoline.parse and eqtext.filter_line read it, at 48 and 44.1 kHz",
            lines.len()
        ),
        read.none() && lines.len() > 300,
        &read,
    );
    c.check(
        "apoline: each of those filters' centre, shelf steepness, coefficients and gain at 20 Hz to 20 kHz are the \
         Python app's, bit for bit, and so are the errors it raised",
        played.none(),
        &played,
    );
}

#[test]
fn each_form_s_db_on_the_grid() {
    let mut c = checks();
    let forms = part("forms");
    let f: Vec<f64> = list(forms.get("f").expect("f")).iter().map(number).collect();
    let (mut drawn, mut played) = (0.0f64, 0.0f64);
    let mut wrong = Vec::new();
    for case in list(forms.get("cases").expect("cases")) {
        let line = text(case.get("line").expect("a line"));
        let Ok(FilterLine::Filter(flt)) = eqtext::filter_line(line, eqtext::FS) else {
            wrong.push(line.to_owned());
            continue;
        };
        let db = curves::filters::filters_db(&f, &[flt.curve()], eqtext::FS);
        let want: Vec<f64> = list(case.get("db").expect("db")).iter().map(number).collect();
        drawn = db.iter().zip(&want).map(|(a, b)| (a - b).abs()).fold(drawn, f64::max);
        let Parsed::Biquad(b) = apoline::parse(line) else { continue };
        let Ok(Some(co)) = apoline::coefficients(&b, eqtext::FS) else { continue };
        let apo: Vec<f64> = list(case.get("apo_db").expect("apo_db")).iter().map(number).collect();
        played = f
            .iter()
            .zip(&apo)
            .map(|(at, a)| (apoline::gain_db(&co, *at, eqtext::FS).unwrap_or(f64::NAN) - a).abs())
            .fold(played, |m, d| if d.is_nan() { f64::INFINITY } else { m.max(d) });
    }
    c.check(
        "eqtext: each form of a Filter line draws the dB the Python app draws for it, within 1e-6 dB on the grid, and \
         APO plays it as the test's transcription of APO's maths says",
        wrong.is_empty() && drawn <= 1e-6 && played <= 1e-6,
        &(wrong, drawn, played),
    );
}

#[test]
fn plain_lines() {
    let mut c = checks();
    let mut d = Differences::new();
    let cases = list(part("plain"));
    for case in cases {
        let [line, want] = &list(case)[..] else { panic!("a plain line") };
        d.compare(text(line), &plain(eqtext::plain_line(text(line))), want);
    }
    c.check(
        &format!(
            "eqtext: every recorded line ({}) is a filter by its numbers, or not, as the Python app's plain_line says",
            cases.len()
        ),
        d.none(),
        &d,
    );
}

#[test]
fn whole_texts() {
    let mut c = checks();
    let (mut read, mut summaries, mut levels) = (Differences::new(), Differences::new(), Differences::new());
    let texts = list(part("texts"));
    for case in texts {
        let (name, t) = (text(case.get("name").expect("a name")), text(case.get("text").expect("a text")));
        for (key, fs) in [("read", 48000.0), ("read 44100", 44100.0)] {
            read.compare(&format!("{name} ({key})"), &eq_text(&eqtext::read(t, fs)), case.get(key).expect("read"));
        }
        summaries.compare(name, &summary(&eqtext::summary(t)), case.get("summary").expect("summary"));
        for (key, fs) in [("level", 48000.0), ("level 44100", 44100.0)] {
            levels.compare(&format!("{name} ({key})"), &level(&eqtext::level(t, fs)), case.get(key).expect("level"));
        }
    }
    c.check(
        &format!(
            "eqtext: every recorded text ({}: APO's, REW's, Peace's, the stand-in files, odd and made at random) reads \
             as the Python app's read() reads it, at 48 and 44.1 kHz (filters, pre-amp, what's left out, format)",
            texts.len()
        ),
        read.none(),
        &read,
    );
    c.check("eqfile: those texts' summaries or refusals are the Python app's", summaries.none(), &summaries);
    c.check(
        "level: those texts' loudness, highest boost and completeness are the Python app's",
        levels.none(),
        &levels,
    );
}

#[test]
fn single_lines() {
    let mut c = checks();
    let mut d = Differences::new();
    let cases = list(part("lines read"));
    for case in cases {
        let [line, read, sm, lv] = &list(case)[..] else { panic!("a line read") };
        let line = text(line);
        d.compare(&format!("read {line}"), &eq_text(&eqtext::read(line, eqtext::FS)), read);
        d.compare(&format!("summary {line}"), &summary(&eqtext::summary(line)), sm);
        d.compare(&format!("level {line}"), &level(&eqtext::level(line, eqtext::FS)), lv);
    }
    c.check(
        &format!(
            "eqtext: each of {} lines made at random reads, sums up as a profile and measures as the Python app's",
            cases.len()
        ),
        d.none() && cases.len() >= 600,
        &d,
    );
}

#[test]
fn profiles_summaries_and_names() {
    let mut c = checks();
    let mut d = Differences::new();
    for case in list(part("summaries")) {
        let [t, want] = &list(case)[..] else { panic!("a summary") };
        d.compare(text(t), &summary(&eqtext::summary(text(t))), want);
    }
    c.check(
        "eqfile: every recorded profile text's summary (filters on, pre-amp, GraphicEQ) or refusal, line by line, is \
         the Python app's",
        d.none(),
        &d,
    );
    let mut names = Differences::new();
    for case in list(part("names")) {
        let [path, want] = &list(case)[..] else { panic!("a name") };
        names.compare(text(path), &s(&eqtext::name_from_file(text(path))), want);
    }
    c.check("eqfile: every recorded file name gives the Python app's profile name", names.none(), &names);
}

#[test]
fn levels_of_eq_files() {
    let mut c = checks();
    let mut d = Differences::new();
    let mut not_python = Vec::new();
    for case in list(part("levels")) {
        let [t, at48, at44] = &list(case)[..] else { panic!("a level") };
        let t = text(t);
        for (want, fs) in [(at48, 48000.0), (at44, 44100.0)] {
            let got = eqtext::level(t, fs);
            if python_raised(want) {
                not_python.push((t.to_owned(), fs, got));
            } else {
                d.compare(&format!("{t} at {fs}"), &level(&got), want);
            }
        }
    }
    c.check(
        "level: every recorded EQ text's loudness, highest boost and completeness are the Python app's, at 48 and 44.1 \
         kHz",
        d.none(),
        &d,
    );
    c.check(
        "level: where the Python app stopped with an error (a filter's gain too large to square), the loudness is \
         finite and said to be incomplete",
        not_python.len() == 1 && not_python.iter().all(|(_, _, l)| l.db.is_finite() && !l.complete),
        &not_python,
    );
}

#[test]
fn listen_s_measure() {
    let mut c = checks();
    let mut worst = 0.0f64;
    let mut wrong = Vec::new();
    for case in list(part("listen")) {
        let [filters, rate, want] = &list(case)[..] else { panic!("a Listen case") };
        let filters: Vec<EqFilter> = list(filters)
            .iter()
            .map(|f| EqFilter {
                kind: f.get("type").and_then(Value::as_str).unwrap_or("PK").to_owned(),
                freq: number(f.get("freq").expect("freq")),
                gain: number(f.get("gain").expect("gain")),
                q: number(f.get("q").expect("q")),
                enabled: f.get("enabled").and_then(Value::as_bool).unwrap_or(true),
            })
            .collect();
        let got = eqtext::listen_levels(&filters, number(rate));
        let want = list(want);
        let off = (got.peak - number(&want[0])).abs().max((got.loud - number(&want[1])).abs());
        worst = worst.max(off);
        if off.is_nan() || off > 1e-9 {
            wrong.push((filters.len(), number(rate), got, number(&want[0]), number(&want[1])));
        }
    }
    c.check(
        "level: Listen's measure of each recorded EQ (its highest boost and loudness) is the Python app's \
         (ui\\audio.py's levels) within 1e-9 dB",
        wrong.is_empty(),
        &(wrong, worst),
    );
}
