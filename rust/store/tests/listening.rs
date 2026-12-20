//! Your EQs to compare (tests\eq\test_listening.py, ported): one list per IEM or headphone, kept cleaned (names,
//! filters, shown on the graph or not, colour), at most 12 per IEM, an EQ without filters or an IEM without a name
//! refused, an emptied list removed, hand-edited entries checked on the way out, looking at a list counted as using
//! it, and a damaged file kept aside as listen.json.bad (never written over). Also the lists' parts of
//! tests\eq\test_files_survive.py (a power cut, damaged files) and the 300-list limit.
//!
//! Each test works on a listen.json of its own (tests run side by side); Python's chains of tests are one test each.

mod common;

use std::path::PathBuf;
use std::sync::Arc;

use base::clock::SystemClock;
use base::files;
use base::pyjson::{self, Dict, Style, Value};
use common::damaged;
use store::listening::{self, Listening};
use testkit::{checks, saved_under_cut, session};

fn v(json: &str) -> Value {
    pyjson::loads(json).expect("JSON")
}

/// Filters of an EQ to compare.
const ONE_FILTER: &str = r#"[{"type": "PK", "freq": 1000, "gain": -2, "q": 1}]"#;

fn lists_in(name: &str) -> (Listening, PathBuf) {
    let folder = session().folder(name);
    (Listening::new(folder.join("listen.json"), Arc::new(SystemClock)), folder)
}

fn said(r: Result<Vec<Value>, store::StoreError>) -> String {
    r.err().map(|e| e.to_string()).unwrap_or_default()
}

fn str_of<'a>(e: &'a Value, k: &str) -> &'a str {
    e.get(k).and_then(Value::as_str).unwrap_or_default()
}

/// Python's first chain: "IEM A"'s list kept (two EQs, both to be cleaned), checked, then emptied.
#[test]
fn kept_per_iem() {
    let mut c = checks();
    let (l, _) = lists_in("listen first chain");
    let eqs = v(&format!(
        r#"[{{"key": "a", "name": "  My   EQ ", "filters": {ONE_FILTER}, "shown": false, "color": 3}},
            {{"name": "{}", "filters": [{{"type": "PK", "freq": 1000, "gain": -2, "q": 1}},
                                        {{"type": "LSQ", "freq": 100, "gain": 3, "q": 0.7}}]}}]"#,
        "x".repeat(200)
    ));
    let kept = l.put("IEM A", &eqs).unwrap();
    let back = l.get("IEM A").unwrap();
    c.check(
        "EQs to compare: kept per IEM, cleaned (names, filters, graph on/off, colour)",
        back == kept
            && str_of(&kept[0], "name") == "My EQ"
            && kept[0].get("shown") == Some(&Value::Bool(false))
            && kept[0].get("color") == Some(&Value::Int(3))
            && str_of(&kept[1], "name").chars().count() == 80
            && kept[1].get("shown") == Some(&Value::Bool(true))
            && l.get("IEM B").unwrap().is_empty(),
        &kept,
    );
    let thirteen = Value::List(vec![v(&format!(r#"{{"filters": {ONE_FILTER}}}"#)); 13]);
    c.check(
        "EQs to compare: at most 12 per IEM; an EQ without filters or an IEM without a name is refused (and named)",
        said(l.put("IEM A", &thirteen)).contains("Limit of 12 EQs")
            && said(l.put("IEM A", &v(r#"[{"name": "E", "filters": []}]"#))).contains("has no filters")
            && said(l.get("  ")) == "Select a measurement first"
            && l.get("IEM A").unwrap() == kept,
        &(),
    );
    l.put("IEM A", &Value::List(Vec::new())).unwrap();
    let file = files::read_json(l.path()).unwrap_or_default();
    c.check("EQs to compare: an emptied list goes", file.get("IEM A").is_none(), &file);
}

/// Python's second chain: a hand-edited listen.json (two EQs under one key, a colour that isn't a number, an entry
/// that isn't an EQ, one whose filters aren't filters; last used long ago), then "Clean IEM"'s list read back.
#[test]
fn stored_entries_checked_on_the_way_out() {
    let mut c = checks();
    let (l, _) = lists_in("listen second chain");
    let stored = v(&format!(
        r#"{{"Clean IEM": {{"used": 1000.0, "eqs": [{{"key": "a", "name": "Fine", "filters": {ONE_FILTER}, "color": 2}},
                                                   {{"key": "a", "name": "Same key", "filters": {ONE_FILTER}, "color": "red"}},
                                                   "not an EQ", {{"name": "No filters", "filters": "x"}}]}}}}"#
    ));
    files::write_json(l.path(), &stored, None).unwrap();
    let got = l.get("Clean IEM").unwrap();
    // EQs to compare read back cleaned (a hand-edited entry broke the page)
    let keys: std::collections::HashSet<&str> = got.iter().map(|e| str_of(e, "key")).collect();
    c.check(
        "EQs to compare: stored entries are checked on the way out (bad ones left out, keys unique, colours numbers)",
        got.iter().map(|e| str_of(e, "name")).collect::<Vec<_>>() == ["Fine", "Same key"]
            && keys.len() == 2
            && got.iter().all(|e| matches!(e.get("color"), Some(Value::Int(_)))),
        &got,
    );
    // looking at a list (the get above) counts as using it
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs_f64();
    let used = files::read_json(l.path()).and_then(|f| f.get("Clean IEM")?.get("used")?.as_f64()).unwrap_or(0.0);
    c.check(
        "EQs to compare: looking at a list counts as using it (the 300-list limit drops the unused)",
        used > now - 60.0,
        &used,
    );
}

#[test]
fn damaged_file_kept_aside() {
    let mut c = checks();
    let (l, folder) = lists_in("listen damaged");
    let eq = |name: &str| v(&format!(r#"[{{"name": "{name}", "filters": {ONE_FILTER}}}]"#));
    l.put("IEM A", &eq("a")).unwrap();
    files::write_atomic(l.path(), br#"{"IEM A": "#).unwrap();
    l.put("IEM C", &eq("c")).unwrap();
    let file = files::read_json(l.path()).unwrap_or_default();
    let lists: Vec<&String> = file.as_dict().map(|d| d.keys().collect()).unwrap_or_default();
    let said: Vec<String> =
        files::take_set_aside_files_under(&folder).iter().map(|(p, b)| files::set_aside_words(p, b)).collect();
    c.check(
        "EQs to compare: a damaged file is kept as listen.json.bad, not written over",
        folder.join("listen.json.bad").exists() && lists == ["IEM C"],
        &(lists, &said),
    );
    c.check(
        "EQs to compare: the damaged file is said once: \"Couldn't read listen.json. Backed up as listen.json.bad and \
         created a new file.\"",
        said == ["Couldn't read listen.json. Backed up as listen.json.bad and created a new file."],
        &said,
    );
}

#[test]
fn a_graphic_eqs_engine_kept() {
    let mut c = checks();
    // (a graphic EQ's result in EQs to compare said "10 filters" on its row, and its name "10 bands". Its engine is
    // kept, so the row says "bands"; another engine or a value that is no engine is not kept)
    let (l, _) = lists_in("listen graphic");
    let kept = l
        .put(
            "IEM G",
            &v(&format!(
                r#"[{{"name": "g", "filters": {ONE_FILTER}, "engine": "graphic"}},
                    {{"name": "p", "filters": {ONE_FILTER}, "engine": "peq"}},
                    {{"name": "x", "filters": {ONE_FILTER}, "engine": ["graphic"]}}]"#
            )),
        )
        .unwrap();
    let back = l.get("IEM G").unwrap();
    let engines: Vec<Option<&str>> = kept.iter().map(|e| e.get("engine").and_then(Value::as_str)).collect();
    c.check(
        "EQs to compare: a graphic EQ's engine is kept with it, and no other engine",
        engines == [Some("graphic"), None, None] && back == kept,
        &kept,
    );
}

#[test]
fn no_filters_and_no_name_said_with_the_name_it_would_get() {
    let mut c = checks();
    // (an EQ with no name and no filters gave “” has no filters. An EQ needs no name here: it gets "EQ 1", "EQ 2", by
    // its place, and the message uses that name)
    let (l, _) = lists_in("listen no name");
    let said: Vec<String> = [
        r#"[{"filters": []}]"#.to_owned(),
        r#"[{"name": "  ", "filters": []}]"#.to_owned(),
        format!(r#"[{{"name": "A", "filters": {ONE_FILTER}}}, {{"filters": []}}]"#),
    ]
    .iter()
    .map(|eqs| said(l.put("IEM N", &v(eqs))))
    .collect();
    c.check(
        "EQs to compare: an EQ with no filters and no name is refused with the name of its place, not empty quotes",
        said == [
            "\u{201c}EQ 1\u{201d} has no filters",
            "\u{201c}EQ 1\u{201d} has no filters",
            "\u{201c}EQ 2\u{201d} has no filters",
        ] && l.get("IEM N").unwrap().is_empty(),
        &said,
    );
}

#[test]
fn listen_lists_through_a_power_cut_and_damaged() {
    let mut c = checks();
    let (l, folder) = lists_in("listen survives");
    let one = v(&format!(r#"[{{"name": "A", "filters": {ONE_FILTER}, "preamp": -2.0}}]"#));
    let two = v(&format!(
        r#"[{{"name": "A", "filters": {ONE_FILTER}, "preamp": -2.0}}, {{"name": "B", "filters": {ONE_FILTER}}}]"#
    ));
    l.put("IEM", &one).unwrap();
    c.check("listen: the save writes the file", l.path().is_file(), &l.path());
    let cut = saved_under_cut(&folder, || l.put("IEM", &two).map(|_| ()).map_err(std::io::Error::other));
    c.check(
        "listen: a power cut in the middle of a save leaves the file as it was, and no temporary file",
        cut.changed.is_empty() && cut.left.is_empty(),
        &cut,
    );
    let said: Vec<String> = damaged()
        .iter()
        .map(|text| {
            files::write_atomic(l.path(), text.as_bytes()).unwrap();
            match l.get("IEM") {
                Ok(_) => "ok".to_owned(),
                Err(e) => e.to_string(),
            }
        })
        .collect();
    files::take_set_aside_files_under(&folder);
    c.check("listen: a damaged file loads with no error", said.iter().all(|s| s == "ok"), &said);
}

#[test]
fn many_eqs_have_their_keys_told_apart_at_once() {
    let mut c = checks();
    // (listening.py kept the keys in a set; searched through a list for each EQ, 40,000 hand-edited EQs took 4 s.
    // Every key here 40 characters long, the longest kept, and different only at its end)
    const EQS: usize = 40_000;
    let eqs: Vec<(usize, Dict)> = (0..EQS)
        .map(|i| {
            let mut eq = Dict::new();
            eq.insert("key".to_owned(), Value::from(format!("{i:0>40}")));
            (i, eq)
        })
        .collect();
    let started = std::time::Instant::now();
    let told = listening::keys_told_apart(eqs);
    let took = started.elapsed();
    // (two with one key, and a key that an earlier one got for its place)
    let same = |key: &str| {
        let mut eq = Dict::new();
        eq.insert("key".to_owned(), Value::from(key));
        eq
    };
    let pairs = listening::keys_told_apart([(0, same("a")), (1, same("a")), (3, same("a-1")), (4, same("b"))]);
    let keys: Vec<&str> = pairs.iter().map(|e| str_of(e, "key")).collect();
    c.check(
        "EQs to compare: a hand-edited list of 40,000 EQs has its keys told apart in a moment (kept in a set, as \
         listening.py kept them), two with one key as listening.py tells them apart",
        told.len() == EQS && took < testkit::seconds(0.25) && keys == ["a", "a-1", "a-1-3", "b"],
        &(took, keys),
    );
}

#[test]
fn past_300_lists_the_one_used_longest_ago_goes() {
    let mut c = checks();
    let (l, _) = lists_in("listen 300");
    // (300 lists written at once, list 7 used longest ago; then one more saved)
    let mut all = Dict::new();
    for i in 0..listening::MAX_LISTS {
        let mut list = Dict::new();
        list.insert("used".to_owned(), Value::Float(if i == 7 { 5.0 } else { 1_000_000.0 + i as f64 }));
        list.insert("eqs".to_owned(), v(&format!(r#"[{{"name": "e", "filters": {ONE_FILTER}}}]"#)));
        all.insert(format!("IEM {i}"), Value::Dict(list));
    }
    files::write_json(l.path(), &Value::Dict(all), None).unwrap();
    l.put("New IEM", &v(&format!(r#"[{{"name": "n", "filters": {ONE_FILTER}}}]"#))).unwrap();
    let file = files::read_json(l.path()).unwrap_or_default();
    let names: Vec<&String> = file.as_dict().map(|d| d.keys().collect()).unwrap_or_default();
    c.check(
        "EQs to compare: past 300 lists, the one used longest ago goes",
        names.len() == listening::MAX_LISTS
            && !names.iter().any(|n| *n == "IEM 7")
            && names.last().is_some_and(|n| *n == "New IEM"),
        &pyjson::dumps(&Value::List(names.iter().take(10).map(|n| Value::from(n.as_str())).collect()), &Style::COMPACT),
    );
}
