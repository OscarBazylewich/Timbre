//! History (tests\eq\test_history.py, ported): the same EQ saved again updates its entry (and it stays saved), an EQ
//! without a name or with bad filters is refused, past its size the oldest unsaved EQs go first, one entry or all
//! removed, Undo puts one back in its place, a damaged file kept aside as history.json.bad (never written over), and
//! 12 saves at the same moment all kept. Also History's parts of tests\eq\test_files_survive.py (a power cut, damaged
//! files), test_local_files_hostile.py (entries of another form) and test_settings.py (an entry keeps none of the six
//! removed settings), a file another program holds, and the page's History key.
//!
//! Each test works on a history.json of its own (tests run side by side); Python's chains of tests are one test each.

mod common;

use std::os::windows::fs::OpenOptionsExt;
use std::path::PathBuf;
use std::sync::Arc;

use base::files;
use base::pyjson::{self, Value};
use common::{TickClock, damaged};
use store::history::{self, History};
use testkit::{checks, saved_under_cut, session};

fn v(json: &str) -> Value {
    pyjson::loads(json).expect("JSON")
}

/// A saved EQ (history.add changes nothing in it; made new for each use all the same).
fn entry() -> Value {
    v(r#"{"key": "a-1", "device": "IEM", "target": "T", "mode": "best_fit",
          "filters": [{"type": "PK", "freq": 100, "gain": 2, "q": 1}],
          "rms": 0.3, "preamp": -2.1, "n_filters": 1, "saved": true}"#)
}

/// The entry with these parts set.
fn with(parts: &[(&str, Value)]) -> Value {
    let mut e = entry();
    if let Value::Dict(d) = &mut e {
        for (k, x) in parts {
            d.insert((*k).to_owned(), x.clone());
        }
    }
    e
}

fn keys(items: &[Value]) -> Vec<String> {
    history::keys(items)
}

fn history_in(name: &str) -> (History, PathBuf) {
    let folder = session().folder(name);
    (History::new(folder.join("history.json"), Arc::new(TickClock::new())), folder)
}

/// Python's first chain: each check on what the one before left.
#[test]
fn the_first_chain() {
    let mut c = checks();
    let (h, folder) = history_in("history first chain");
    let e = entry();
    h.add(&e).unwrap();
    let items = h.add(&with(&[("saved", Value::Bool(false)), ("rms", Value::Float(0.25))])).unwrap();
    c.check(
        "history: the same EQ again updates it, and it stays saved",
        items.len() == 1
            && items[0].get("saved") == Some(&Value::Bool(true))
            && items[0].get("rms").and_then(Value::as_f64) == Some(0.25),
        &items,
    );
    let no_name = h.add(&with(&[("key", Value::from(""))]));
    let bad = h.add(&with(&[("key", Value::from("b")), ("filters", v(r#"[{"q": 0}]"#))]));
    c.check(
        "history: an EQ without a name or with bad filters is refused",
        no_name.is_err() && bad.is_err(),
        &(no_name, bad),
    );
    // (History holds the saved "a-1")
    let small = History::new(h.path(), Arc::new(TickClock::new())).with_max(3);
    for i in 0..5 {
        small.add(&with(&[("key", Value::from(format!("u{i}"))), ("saved", Value::Bool(false))])).unwrap();
    }
    let kept = keys(&h.entries().unwrap());
    c.check("history: past its size, the oldest unsaved EQs go first", kept == ["a-1", "u3", "u4"], &kept);
    let one = keys(&h.remove(Some(&["u3".to_owned()])).unwrap());
    let all = h.remove(None).unwrap();
    c.check("history: one removed, then all", one == ["a-1", "u4"] && all.is_empty(), &(one, all));
    // (History's ✕ with Undo: the entry back as it was, its time too, in its place; one whose key is there again
    // meanwhile isn't doubled. History is empty now)
    for k in ["r1", "r2", "r3"] {
        h.add(&with(&[("key", Value::from(k))])).unwrap();
    }
    let gone = h.entries().unwrap().into_iter().find(|x| x.get("key").and_then(Value::as_str) == Some("r2")).unwrap();
    h.remove(Some(&["r2".to_owned()])).unwrap();
    let back = h.restore(&Value::List(vec![gone.clone()])).unwrap();
    let again = h.restore(&Value::List(vec![gone.clone()])).unwrap();
    let put = back.iter().find(|x| x.get("key").and_then(Value::as_str) == Some("r2")).cloned().unwrap_or_default();
    h.remove(None).unwrap();
    c.check(
        "history: Undo of a removed entry puts it back as it was (its time too) in its place, once",
        keys(&back) == ["r1", "r2", "r3"] && put.get("when") == gone.get("when") && keys(&again) == ["r1", "r2", "r3"],
        &(keys(&back), put.get("when"), gone.get("when")),
    );
    // (a fault this caught: an entry put back after others were added could leave one over the limit until the next
    // add)
    for k in ["m1", "m2", "m3"] {
        small.add(&with(&[("key", Value::from(k))])).unwrap();
    }
    let gone =
        small.entries().unwrap().into_iter().find(|x| x.get("key").and_then(Value::as_str) == Some("m3")).unwrap();
    small.remove(Some(&["m3".to_owned()])).unwrap();
    small.add(&with(&[("key", Value::from("m4"))])).unwrap();
    let back = keys(&small.restore(&Value::List(vec![gone])).unwrap());
    c.check(
        "history: an entry put back keeps History to its limit (the oldest unsaved one goes)",
        back == ["m2", "m3", "m4"],
        &back,
    );
    let left: Vec<String> =
        std::fs::read_dir(&folder).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    c.check("history: no file left beside history.json by the chain", left == ["history.json"], &left);
}

#[test]
fn damaged_file_kept_aside() {
    let mut c = checks();
    let (h, folder) = history_in("history damaged");
    // a damaged history.json is kept aside (.bad), never written over (the next save wiped every entry)
    h.add(&entry()).unwrap();
    let whole = files::read(h.path()).unwrap();
    let cut: String = whole.chars().take(whole.chars().count() - 5).collect();
    files::write_atomic(h.path(), cut.as_bytes()).unwrap();
    let items = h.add(&with(&[("key", Value::from("after"))])).unwrap();
    let bad = files::read(&folder.join("history.json.bad")).unwrap_or_default();
    let said: Vec<String> =
        files::take_set_aside_files_under(&folder).iter().map(|(p, b)| files::set_aside_words(p, b)).collect();
    c.check(
        "history: a damaged file is kept as history.json.bad, and a new one started",
        keys(&items) == ["after"] && bad == cut,
        &items,
    );
    c.check(
        "history: the damaged file is said once: \"Couldn't read history.json. Backed up as history.json.bad and created \
         a new file.\"",
        said == ["Couldn't read history.json. Backed up as history.json.bad and created a new file."],
        &said,
    );
}

#[test]
fn twelve_saves_at_once() {
    let mut c = checks();
    let (h, folder) = history_in("history twelve");
    let h = Arc::new(h);
    // (the commands run on several threads at once: neither save is lost, no temporary file left)
    let threads: Vec<_> = (0..12)
        .map(|i| {
            let h = h.clone();
            std::thread::spawn(move || h.add(&with(&[("key", Value::from(format!("t{i}")))])).map(|_| ()))
        })
        .collect();
    let failed: Vec<String> =
        threads.into_iter().filter_map(|t| t.join().unwrap().err().map(|e| e.to_string())).collect();
    let left: Vec<String> = std::fs::read_dir(&folder)
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".tmp"))
        .collect();
    let n = h.entries().unwrap().len();
    c.check(
        "history: 12 saves at the same moment are all kept",
        n == 12 && left.is_empty() && failed.is_empty(),
        &(n, left, failed),
    );
}

#[test]
fn history_through_a_power_cut_and_damaged() {
    let mut c = checks();
    let (h, folder) = history_in("history survives");
    let e = v(r#"{"key": "k", "filters": [{"type": "PK", "freq": 1000, "gain": -2.0, "q": 1.0, "enabled": true}],
                 "label": "A"}"#);
    h.add(&e).unwrap();
    c.check("history: the save writes the file", h.path().is_file(), &h.path());
    let mut k2 = e.clone();
    if let Value::Dict(d) = &mut k2 {
        d.insert("key".to_owned(), Value::from("k2"));
    }
    let cut = saved_under_cut(&folder, || h.add(&k2).map(|_| ()).map_err(std::io::Error::other));
    c.check(
        "history: a power cut in the middle of a save leaves the file as it was, and no temporary file",
        cut.changed.is_empty() && cut.left.is_empty(),
        &cut,
    );
    let said: Vec<String> = damaged()
        .iter()
        .map(|text| {
            files::write_atomic(h.path(), text.as_bytes()).unwrap();
            match h.entries() {
                Ok(_) => "ok".to_owned(),
                Err(e) => e.to_string(),
            }
        })
        .collect();
    files::take_set_aside_files_under(&folder);
    c.check("history: a damaged file loads with no error", said.iter().all(|s| s == "ok"), &said);
}

#[test]
fn history_of_another_form() {
    let mut c = checks();
    // (a key that is a list, an entry without its time or filters: History failed as it opened, Show too)
    let (h, folder) = history_in("history of another form");
    let f = r#"[{"type": "PK", "freq": 100, "gain": 2, "q": 1, "enabled": true}]"#;
    let text = format!(
        r#"[{{"key": ["a"]}}, {{"key": "nofilters", "when": 1}}, {{"key": "bad", "filters": "x"}},
            {{"key": "inf", "filters": {f}, "n_filters": Infinity, "when": Infinity}},
            {{"key": "ok", "filters": {f}, "when": 5, "n_filters": 1}}, 5, null]"#
    );
    files::write_json(h.path(), &v(&text), None).unwrap();
    let said: Vec<(String, Option<f64>, usize, Option<i64>)> = h
        .entries()
        .unwrap()
        .iter()
        .map(|e| {
            (
                e.get("key").and_then(Value::as_str).unwrap_or_default().to_owned(),
                e.get("when").and_then(Value::as_f64),
                e.get("filters").and_then(Value::as_list).map_or(0, Vec::len),
                e.get("n_filters").and_then(Value::as_i64),
            )
        })
        .collect();
    c.check(
        "history: entries of another form are left out or made usable: each kept one has a time, filters and a count",
        said == [("inf".to_owned(), Some(0.0), 1, Some(0)), ("ok".to_owned(), Some(5.0), 1, Some(1))],
        &said,
    );
    files::write_atomic(h.path(), "[".repeat(100_000).as_bytes()).unwrap();
    let deep = h.entries();
    files::take_set_aside_files_under(&folder);
    c.check(
        "history: a file nested too deep gives no entries and no error",
        matches!(&deep, Ok(e) if e.is_empty()),
        &deep,
    );
    // (1.7.17's History stopped opening on a time of more than 308 digits: math.isfinite raised OverflowError)
    let huge = format!(r#"[{{"key": "big", "filters": [], "when": 1{}}}]"#, "0".repeat(400));
    files::write_atomic(h.path(), huge.as_bytes()).unwrap();
    let opened = h.entries().map(|e| e.iter().map(|x| x.get("when").and_then(Value::as_f64)).collect::<Vec<_>>());
    c.check(
        "history: an entry whose time is a number no float holds opens with the time 0",
        matches!(&opened, Ok(w) if w == &[Some(0.0)]),
        &opened,
    );
}

#[test]
fn a_history_entry_keeps_none_of_the_six() {
    let mut c = checks();
    let (h, _) = history_in("history six");
    let six = v(r#"{"key": "six", "filters": [{"type": "PK", "freq": 1000, "gain": 4.0, "q": 1.2345},
                                            {"type": "PK", "freq": 105, "gain": -3.0, "q": 0.04}],
                    "preamp": -4.04,
                    "settings": {"best_fit": {"low_shelf_freq": [100, 300], "fight_penalty": [0.0]},
                                 "export": {"convolution_rate": 96000, "preamp_rounding": "site",
                                            "extra_headroom": 6.0, "q_decimals": 1}},
                    "export": {"convolution_rate": 96000, "preamp_rounding": "site", "extra_headroom": 6.0,
                               "q_decimals": 1}}"#);
    h.add(&six).unwrap();
    let kept = h.entries().unwrap().into_iter().find(|e| e.get("key").and_then(Value::as_str) == Some("six")).unwrap();
    let parts: Vec<&String> = kept.as_dict().unwrap().keys().collect();
    c.check(
        "settings: a History entry keeps none of the six (only its EQ, its pre-amp and what shaped its curves)",
        ["settings", "export", "best_fit"].iter().all(|k| kept.get(k).is_none())
            && kept.get("preamp").and_then(Value::as_f64) == Some(-4.04),
        &parts,
    );
}

#[test]
fn a_history_another_program_holds_is_left_as_it_is() {
    let mut c = checks();
    // (one held with no sharing at all can't be read: an error, and nothing written over it)
    let (h, _) = history_in("history held");
    h.add(&entry()).unwrap();
    let before = std::fs::read(h.path()).unwrap();
    let held = files::open_exclusive(h.path()).unwrap();
    let added = h.add(&with(&[("key", Value::from("while held"))]));
    drop(held);
    let after = std::fs::read(h.path()).unwrap();
    c.check(
        "history: a history.json another program holds open is an error, and nothing is written over it",
        added.is_err() && before == after,
        &added,
    );
    let name = base::words::repr(&h.path().to_string_lossy());
    // (one that others may read and write but not replace, as an editor's reading holds it)
    let held = std::fs::OpenOptions::new().read(true).share_mode(0x1 | 0x2).open(h.path()).unwrap();
    let unsaved = h.add(&with(&[("key", Value::from("while read"))]));
    drop(held);
    let said = [added.map_err(|e| e.to_string()).err(), unsaved.map_err(|e| e.to_string()).err()];
    c.check(
        "history: a history.json that can't be read, or can't be written, is said in Python's words, naming the file",
        said == [
            Some(format!("[Errno 13] Permission denied: {name}")),
            Some(format!("[WinError 5] Access is denied: {name}")),
        ],
        &said,
    );
}

#[test]
fn the_keys_of_history() {
    let mut c = checks();
    let filters = |json: &str| v(json).as_list().unwrap().clone();
    let one =
        filters(r#"[{"type": "PK", "freq": 100, "gain": 2, "q": 1}, {"type": "PK", "freq": 200, "gain": -1, "q": 2}]"#);
    let turned = filters(
        r#"[{"type": "PK", "freq": 200, "gain": -1.0, "q": 2}, {"type": "PK", "freq": "100", "gain": 2, "q": 1}]"#,
    );
    let edited = filters(
        r#"[{"type": "PK", "freq": 100, "gain": 2.5, "q": 1}, {"type": "PK", "freq": 200, "gain": -1, "q": 2}]"#,
    );
    let off = filters(
        r#"[{"type": "PK", "freq": 100, "gain": 2, "q": 1, "enabled": false}, {"type": "PK", "freq": 200, "gain": -1, "q": 2}]"#,
    );
    let key = history::key_of("s1-2-7", &one);
    c.check(
        "history: an entry's key names its run and its filters: the same filters in another order are one key, an edited \
         or switched-off filter another",
        key.as_deref().is_some_and(|k| k.starts_with("s1-2-7-") && k.len() == "s1-2-7-".len() + 8)
            && history::key_of("s1-2-7", &turned) == key
            && history::key_of("s1-2-7", &edited) != key
            && history::key_of("s1-2-7", &off) != key
            && history::fingerprint(&filters(r#"[{"type": "PK", "gain": 2, "q": 1}]"#)).is_none(),
        &key,
    );
    c.check(
        "history: a saved or copied EQ always goes into History; a run's result only when History keeps all, and not \
         one shown again from History",
        history::should_add(true, "saved", true)
            && !history::should_add(false, "saved", false)
            && history::should_add(false, "all", false)
            && !history::should_add(false, "all", true),
        &(),
    );
    let entries = vec![
        v(r#"{"device": "IEM", "when": 5.0}"#),
        v(r#"{"device": "Other", "when": 9.0}"#),
        v(r#"{"device": "IEM", "when": 7.5}"#),
    ];
    c.check(
        "history: \"Previously EQ'd\" counts the device's entries and gives the last one's time",
        history::previously(&entries, "IEM") == Some((2, 7.5)) && history::previously(&entries, "New").is_none(),
        &history::previously(&entries, "IEM"),
    );
}
