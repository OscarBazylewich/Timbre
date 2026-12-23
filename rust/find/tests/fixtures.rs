//! Find…'s drawing checked against 1.7.17's (rust/tools/record_library_fixtures.py's find.json): for each recorded ask
//! (kind, tab, words, filters, the tick, files shown, previews, a Use downloading, lists loading, This PC searched,
//! offline), every line of the list with each row's words, tooltips, marks and buttons, the three filters' lists,
//! the ticks, Clear filters, the tabs and the line under the filters, as 1.7.17's window showed them.

mod common;

use base::pyjson::{Dict, Value};
use common::{data, find, inputs_of, list, part, text, view};
use find::{Choices, Filters, FindAnswer, FindAsk, Line, Mark, Tab};
use store::Kind;
use testkit::checks;

fn s(t: &str) -> Value {
    Value::from(t)
}

fn pair(a: &str, b: &str) -> Value {
    Value::List(vec![s(a), s(b)])
}

fn opt(v: Option<Value>) -> Value {
    v.unwrap_or(Value::Null)
}

fn dict(items: Vec<(&str, Value)>) -> Value {
    Value::Dict(items.into_iter().map(|(k, v)| (k.to_owned(), v)).collect::<Dict>())
}

/// A line as the recorder read it from 1.7.17's window (the ⋯ menus' words are the page's: here by their kind).
fn line_value(l: &Line) -> Value {
    match l {
        Line::Heading { words } => pair("heading", words),
        Line::Note { words } => pair("note", words),
        Line::File { file } => Value::List(vec![
            s("file"),
            dict(vec![
                ("name", s(&file.name)),
                ("included", Value::Bool(file.included)),
                ("tip", s(&file.tip)),
                (
                    "more",
                    Value::List(vec![s(&file.more), Value::List(vec![s("Move to Target"), s("|"), s("Delete…")])]),
                ),
            ]),
        ]),
        Line::Row { row } => {
            let src = match row.src {
                find::Src::App => "app",
                find::Src::Pc => "pc",
                find::Src::Db => "db",
            };
            let names = Value::List(row.names.iter().map(|n| s(n)).collect());
            let body = match (row.src, row.files_shown) {
                (find::Src::App, Some(_)) => {
                    dict(vec![("src", s("app")), ("kind", s("measurement")), ("names", names), ("name", s(&row.name))])
                }
                (find::Src::App, None) => dict(vec![("src", s("app")), ("kind", s("target")), ("names", names)]),
                _ => dict(vec![("src", s(src)), ("id", opt(row.id.as_deref().map(s)))]),
            };
            let menu = match row.files_shown {
                Some(shown) => vec![s(if shown { "Hide files" } else { "Show files" }), s("|"), s("Delete…")],
                None => vec![s("Move to Measurement"), s("|"), s("Delete…")],
            };
            let mark = row.mark.as_ref().map(|m| match m {
                Mark::Download { tip } => Value::List(vec![s("download"), s(tip), s(tip)]),
                Mark::Trace { words, tip } => Value::List(vec![s("trace"), s(words), s(tip)]),
            });
            Value::List(vec![
                s("row"),
                dict(vec![
                    ("key", s(&row.key)),
                    ("src", s(src)),
                    ("id", opt(row.id.as_deref().map(s))),
                    ("body", body),
                    ("title", s(&row.title)),
                    ("name", s(&row.name)),
                    ("sub", s(&row.sub)),
                    ("sub_tip", s(&row.sub_tip)),
                    ("tag", pair(&row.tag.words, &row.tag.tip)),
                    ("other", opt(row.other.as_ref().map(|o| pair(&o.words, &o.tip)))),
                    ("mark", opt(mark)),
                    ("preview", opt(row.preview.as_ref().map(|p| pair(&p.words, &p.tip)))),
                    ("use_on", Value::Bool(row.use_on)),
                    (
                        "more",
                        opt(row.more.as_ref().map(|m| Value::List(vec![s(m), s("More actions"), Value::List(menu)]))),
                    ),
                ]),
            ])
        }
    }
}

fn box_value(c: &Choices) -> Value {
    Value::List(vec![
        Value::List(c.choices.iter().map(|ch| pair(&ch.words, &ch.value)).collect()),
        Value::Int(c.chosen as i64),
    ])
}

fn tab_key(t: Tab) -> &'static str {
    match t {
        Tab::All => "",
        Tab::App => "app",
        Tab::Pc => "pc",
        Tab::Db => "db",
    }
}

/// The recorded ask, as Find… takes it.
fn ask_of(v: &Value) -> FindAsk {
    let f = v.get("filters").expect("filters");
    let words = |k: &str| f.get(k).and_then(Value::as_str).unwrap_or("").to_owned();
    let tick = |k: &str| f.get(k).and_then(Value::as_bool).unwrap_or(false);
    let names = |k: &str| -> Vec<String> {
        v.get(k).and_then(Value::as_list).map(|l| l.iter().map(|n| text(n).to_owned()).collect()).unwrap_or_default()
    };
    FindAsk {
        kind: Kind::parse(text(v.get("kind").expect("kind"))).expect("a kind"),
        tab: match text(v.get("tab").expect("tab")) {
            "app" => Tab::App,
            "pc" => Tab::Pc,
            "db" => Tab::Db,
            _ => Tab::All,
        },
        words: text(v.get("words").expect("words")).to_owned(),
        filters: Filters {
            rig: words("rig"),
            form: words("form"),
            site: words("site"),
            sure: tick("sure"),
            dl: tick("dl"),
        },
        any_kind: v.get("any_kind").and_then(Value::as_bool).unwrap_or(false),
        expanded: names("expanded"),
        previews: names("previews"),
        busy: v.get("busy").and_then(Value::as_str).map(str::to_owned),
    }
}

/// A recorded line with the one word the owner changed: Trace on the rows without a download (2026-12-18), which 1.7.17's
/// tooltip calls Use.
fn with_trace(line: &Value) -> Value {
    match line {
        Value::Str(t) if t.starts_with("This site blocks direct downloads.") => {
            s(&t.replace("Click Use", "Click Trace"))
        }
        Value::List(l) => Value::List(l.iter().map(with_trace).collect()),
        Value::Dict(d) => Value::Dict(d.iter().map(|(k, v)| (k.to_owned(), with_trace(v))).collect::<Dict>()),
        other => other.clone(),
    }
}

/// The recorded lines in the order the owner chose (2026-12-22): of the online rows, those of the model typed itself
/// first, where 1.7.17 had only the names that start with the first word first.
fn model_first(lines: &[Value], words: &str) -> Vec<Value> {
    let models: &[&str] = match words {
        "gate" => &[
            "Linked Gate",
            "Tangzu XuanWu Gate",
            "Truthear Gate",
            "Truthear GATe (Narrow Bore Tips)",
            "Truthear GATe (Wide Bore Tips)",
        ],
        _ => &[],
    };
    let of = |l: &Value, k: &str| list(l).get(1).and_then(|r| r.get(k)).and_then(Value::as_str).map(str::to_owned);
    let online = |l: &Value| of(l, "src").as_deref() == Some("db");
    let mut lines = lines.to_vec();
    if let Some(from) = lines.iter().position(online) {
        let to = from + lines[from..].iter().take_while(|l| online(l)).count();
        lines[from..to].sort_by_key(|l| !of(l, "name").is_some_and(|n| models.contains(&n.as_str())));
    }
    lines
}

/// What differs between Find…'s answer and the recorded window, in words ([] when nothing).
fn differences(a: &FindAnswer, case: &Value) -> Vec<String> {
    let mut out = Vec::new();
    let got: Vec<Value> = a.lines.iter().map(line_value).collect();
    let words = case.get("ask").and_then(|a| a.get("words")).map_or("", text);
    let want = model_first(list(case.get("lines").expect("lines")), words);
    if got.len() != want.len() {
        out.push(format!("{} lines, not {}", got.len(), want.len()));
    }
    for (i, (g, w)) in got.iter().zip(&want).enumerate() {
        let w = with_trace(w);
        if *g != w {
            out.push(format!("line {i}: {g:?}\n  not {w:?}"));
            break;
        }
    }
    let boxes = Value::List(vec![box_value(&a.rig), box_value(&a.form), box_value(&a.site)]);
    if boxes != *case.get("boxes").expect("boxes") {
        out.push(format!("the filters' lists: {boxes:?}\n  not {:?}", case.get("boxes")));
    }
    let ticks = (a.sure, a.dl, a.clear);
    let want_ticks = (
        case.get("sure").and_then(Value::as_bool),
        case.get("dl").and_then(Value::as_bool),
        case.get("clear").and_then(Value::as_bool),
    );
    if (Some(ticks.0), Some(ticks.1), Some(ticks.2)) != want_ticks {
        out.push(format!("the ticks and Clear filters: {ticks:?}, not {want_ticks:?}"));
    }
    let tabs = Value::List(a.tabs.iter().map(|t| pair(tab_key(t.tab), &t.words)).collect());
    if tabs != *case.get("tabs").expect("tabs") {
        out.push(format!("the tabs: {tabs:?}, not {:?}", case.get("tabs")));
    }
    let status = Value::List(vec![s(&a.status), Value::Bool(!a.status.is_empty())]);
    if status != *case.get("status").expect("status") {
        out.push(format!("the line under the filters: {status:?}, not {:?}", case.get("status")));
    }
    out
}

#[test]
fn find_s_drawing_as_1_7_17_s() {
    let mut c = checks();
    let d = data();
    let mut wrong: Vec<String> = Vec::new();
    let cases = list(part("cases"));
    for case in cases {
        let ask = ask_of(case.get("ask").expect("ask"));
        let empty = case.get("empty").and_then(Value::as_bool).unwrap_or(false);
        let flag = |k: &str| case.get(k).and_then(Value::as_bool).unwrap_or(false);
        let mut inputs = if empty { d.empty_inputs.clone() } else { inputs_of(part("inputs")) };
        inputs.active_target = text(case.get("active").expect("active")).to_owned();
        let v = view(d, &inputs, empty, flag("loading"), flag("scanning"), flag("offline"));
        let answer = find().rows(&ask, &v);
        let diff = differences(&answer, case);
        if !diff.is_empty() {
            wrong.push(format!("{:?} {:?} {:?}: {}", ask.kind, ask.tab, ask.words, diff.join("; ")));
        }
    }
    c.check(
        "find: each drawing of Find… (its lines, rows, rig tags, marks, buttons, filters' lists, tabs and the line \
         under the filters) is 1.7.17's, but the model typed comes first",
        wrong.is_empty() && cases.len() >= 50,
        &wrong,
    );
}
