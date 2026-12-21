//! The online databases (tests\eq\test_databases.py, ported): an entry's device type, the lists kept on this PC read
//! without being written again, graph-tool sites' settings read (a moved page, 3 moves at most, comments,
//! modernGraphTool), phone-book entries, ids that stay the same through a refresh, a refresh asked for during one (and
//! its newest settings), 10 databases at a time, squig.link's list (only web addresses, fetched in the background, a
//! failed try not repeated for 10 minutes, kept 3 days), the errors of a list that fails and of a whole refresh that
//! fails, and an added database switched off. Nothing is downloaded: every test fetches through net's stand-in. The
//! checks of
//! downloads (a site's channel names kept inside its folder, same-named entries' files, a cut-off copy fetched again)
//! are the downloads' unit's to port.

mod lists_kit;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant, SystemTime};

use base::clock::{Clock, Moment};
use base::pyjson::{self, Dict, Value};
use databases::{
    Entry, LIST_VERSION, ListFiles, Lists, Site, assign_ids, entry_base, graph_config, load_cache, name_form,
    phone_variants,
};
use lists_kit::*;
use net::{Kind, Net, StandIn};
use testkit::checks;

fn v(json: &str) -> Value {
    pyjson::loads(json).expect("JSON")
}

fn test_site() -> Site {
    Site::new("Test", "T", "https://example.invalid/")
}

/// The lists file's modification time set to 1 second after 1970, so a test sees whether it is written again.
fn mark_unwritten(path: &std::path::Path) {
    let one = SystemTime::UNIX_EPOCH + Duration::from_secs(1);
    base::files::set_times(path, one, one).unwrap();
}

fn modified(path: &std::path::Path) -> SystemTime {
    std::fs::metadata(path).unwrap().modified().unwrap()
}

#[test]
fn test_device_type_from_folders_database_and_names() {
    let mut c = checks();
    // (with squig.link's saved list, squigsites.json, beside the lists, from the session's small lists; without it,
    // see test_device_type_without_squiglinks_list)
    let t = studio_lists("device types");
    assert!(t.folder.join("squigsites.json").is_file(), "squig.link's saved list (squigsites.json) is missing");
    let ae = "https://github.com/jaakkopasanen/AutoEq";
    let entry = |kind: &str, name: &str, sub: &str, site_url: &str| Entry {
        kind: kind.into(),
        name: name.into(),
        sub: sub.into(),
        site_url: site_url.into(),
        ..entry_of(&v("{}"))
    };
    let mut forms: Vec<&str> =
        ["Harman IE 2019", "Harman over-ear 2018", "HD600", "Tie T3"].iter().map(|n| name_form(n)).collect();
    forms.push(t.lists.item_form(&entry("measurement", "HD600", "oratory1990 · over-ear", ae)));
    forms.push(t.lists.item_form(&entry("measurement", "X", "B", "https://earphonesarchive.squig.link/headphones/")));
    forms.push(t.lists.item_form(&entry("target", "Harman IE 2019", "target", ae)));
    c.check(
        "search filters: device type from AutoEq's folders, the database and names",
        forms == ["iem", "hp", "", "", "hp", "hp", "iem"],
        &forms,
    );
}

#[test]
fn test_device_type_without_squiglinks_list() {
    let mut c = checks();
    // (a fault this caught: without squig.link's saved list, a first start offline, the index of the databases was
    // never built, not even of the built-in ones, so AutoEq's and Earphones Archive's entries had no device type or
    // rig)
    let t = TestLists::new(&testkit::session().folder("never saved"));
    let ae = "https://github.com/jaakkopasanen/AutoEq";
    let entry = |sub: &str, site_url: &str| Entry {
        kind: "measurement".into(),
        name: "HD600".into(),
        sub: sub.into(),
        site_url: site_url.into(),
        ..entry_of(&v("{}"))
    };
    let forms = [
        t.lists.item_form(&entry("oratory1990 · over-ear", ae)),
        t.lists.item_form(&entry("B", "https://earphonesarchive.squig.link/headphones/")),
    ];
    let known = databases::known_sites();
    let found: Vec<Option<String>> = known.iter().map(|s| t.lists.find_site(&s.url).map(|f| f.name)).collect();
    let names: Vec<Option<String>> = known.iter().map(|s| Some(s.name.clone())).collect();
    c.check(
        "search filters: without squig.link's saved list (a first start offline), the built-in databases still give \
         their entries' device type, and every built-in database is found by its address",
        forms == ["hp", "hp"] && found == names,
        &(forms, found),
    );
}

#[test]
fn test_recent_lists_read_not_written() {
    let mut c = checks();
    // the database lists: the saved copy isn't written again when no list was downloaded (it's large: that slowed
    // the start)
    let t = TestLists::new(&testkit::session().folder("recent lists"));
    let site = test_site();
    let mut item = v(r#"{"kind": "measurement", "name": "X", "sub": ""}"#);
    let h = entry_base(&site.url, &item);
    if let Value::Dict(d) = &mut item {
        d.insert("h".into(), Value::Str(h));
    }
    let mut record = Dict::new();
    record.insert("time".into(), Value::Float(lists_kit::FIXED_TIME));
    record.insert("conf".into(), v("{}"));
    record.insert("v".into(), Value::Int(LIST_VERSION));
    record.insert("items".into(), Value::List(vec![item]));
    let path = t.lists.files().lists.clone();
    base::files::write_json(&path, &Value::Dict([(site.url.clone(), Value::Dict(record))].into_iter().collect()), None)
        .unwrap();
    mark_unwritten(&path);
    t.lists.refresh_now(&[site], false);
    let st = t.lists.status();
    c.check(
        "databases: recent lists read, not written again",
        modified(&path) == SystemTime::UNIX_EPOCH + Duration::from_secs(1) && st.count == 1,
        &st,
    );
}

#[test]
fn test_lists_saved_before_given_their_ids_once() {
    let mut c = checks();
    // (each entry's id was worked out at every start, 55,000 hashes, ~146 ms of Python's time shared with the window;
    // it's kept in the lists file now. A file saved before has none: they're worked out and written once)
    let t = TestLists::new(&testkit::session().folder("lists saved before ids"));
    let site = test_site();
    let path = t.lists.files().lists.clone();
    let text = format!(
        r#"{{"{}": {{"time": {}, "conf": {{}}, "v": {LIST_VERSION}, "items": [{{"kind": "measurement", "name": "X", "sub": ""}}]}}}}"#,
        site.url,
        pyjson::float_repr(lists_kit::FIXED_TIME)
    );
    t.write("databases.json", &text);
    mark_unwritten(&path);
    t.lists.refresh_now(std::slice::from_ref(&site), false);
    let first = modified(&path) != SystemTime::UNIX_EPOCH + Duration::from_secs(1);
    let saved = load_cache(&path)
        .get(&site.url)
        .and_then(|c| c.get("items"))
        .and_then(Value::as_list)
        .and_then(|l| l.first())
        .and_then(|it| it.get("h"))
        .and_then(Value::as_str)
        .map(str::to_owned);
    mark_unwritten(&path);
    t.lists.refresh_now(std::slice::from_ref(&site), false);
    let again = modified(&path);
    c.check(
        "databases: lists saved before the ids were kept get them written once (worked out as before, the same ids), \
         then aren't written again",
        first
            && saved.as_deref() == Some(entry_base(&site.url, &v(r#"{"kind": "measurement", "name": "X"}"#)).as_str())
            && again == SystemTime::UNIX_EPOCH + Duration::from_secs(1)
            && t.lists.status().count == 1,
        &(first, saved, again),
    );
}

#[test]
fn test_lists_read_a_site_at_a_time() {
    let mut c = checks();
    // (1.7.17 read the 9 MB lists file a site at a time so that Python's lock was let go between them, for the window;
    // Rust has no such lock, and reads it whole on the lists' own thread. What stays: the same as read whole, any
    // spacing, written back as the same text. The session's own lists, as installed for the tests)
    let t = studio_lists("lists read");
    let path = t.lists.files().lists.clone();
    let text = base::files::read(&path).unwrap();
    let whole = match pyjson::loads(&text).unwrap() {
        Value::Dict(d) => d,
        _ => panic!("the session's lists are an object"),
    };
    let pieces = load_cache(&path);
    t.write("odd.json", " \n{ \"a\" : {\"time\": 1, \"items\": [{\"kind\": \"k\", \"name\": \"n\"}]} ,\t\"b\":{\"time\": 2, \"items\": []} }\n");
    let odd = load_cache(&t.folder.join("odd.json"));
    databases::save_cache(&t.folder.join("saved.json"), &whole).unwrap();
    let saved = t.read("saved.json").unwrap();
    c.check(
        "databases: the lists file is read a site at a time (Python's lock let go after each), the same as read \
         whole; any spacing; written back as the same text",
        pieces == whole
            && whole.len() >= 2
            && odd.keys().collect::<Vec<_>>() == ["a", "b"]
            && saved == pyjson::dumps(&Value::Dict(whole.clone()), &pyjson::Style::COMPACT),
        &(whole.len(), odd),
    );
}

#[test]
fn test_lists_ids_the_same() {
    let mut c = checks();
    // (the ids kept in the lists file are the ones worked out at every start before: a Use button, a History entry or
    // a download named by one finds the same entry)
    let t = studio_lists("ids the same");
    let cache = load_cache(&t.lists.files().lists);
    let mut without: Vec<Entry> = Vec::new();
    for (url, record) in &cache {
        for it in record.get("items").and_then(Value::as_list).into_iter().flatten() {
            let mut e = entry_of(it);
            e.site_url = url.clone();
            e.h.clear();
            without.push(e);
        }
    }
    let mut stored: Vec<Entry> = without
        .iter()
        .map(|e| {
            let mut item = Dict::new();
            item.insert("kind".into(), Value::from(e.kind.as_str()));
            item.insert("name".into(), Value::from(e.name.as_str()));
            item.insert("ref".into(), e.ref_value());
            Entry { h: entry_base(&e.site_url, &Value::Dict(item)), ..e.clone() }
        })
        .collect();
    assign_ids(&mut without);
    assign_ids(&mut stored);
    let a: Vec<&str> = without.iter().map(|e| e.id.as_str()).collect();
    let b: Vec<&str> = stored.iter().map(|e| e.id.as_str()).collect();
    c.check(
        "databases: the ids from the first parts kept with the entries are the ones worked out before, for every entry \
         of the session's lists",
        without.len() >= 10 && a == b,
        &without.len(),
    );
}

/// Two graph-tool sites' settings read from pages served from here (nothing downloaded): a page that moved (a meta
/// refresh) to an older graph tool's page, and a modernGraphTool page.
fn graph_configs() -> (Result<Value, String>, Result<Value, String>) {
    let t = TestLists::new(&testkit::session().folder("graph configs"));
    let s = &t.stand_in;
    s.page("https://a.test/", r#"<meta http-equiv="refresh" content="0; url=https://b.test/hp/">"#);
    s.page("https://b.test/hp/", r#"<script src="assets/js/config.js"></script>"#);
    s.page(
        "https://b.test/hp/assets/js/config.js",
        "const init = [\"x\"], DIR = \"data/\", // Where \"files\" live\n   // PHONE_BOOK = \"phone_book.json\", /* old */\n   url = \"https://x.test/a//b\";",
    );
    s.page("https://m.test/", r#"<script src="./config.js?cachebust"></script>"#);
    s.page(
        "https://m.test/config.js?cachebust",
        "const CONFIG = { PATH: { PHONE_MEASUREMENT: \"./data/phones\", // c\nTARGET_MEASUREMENT: \"./data/targets\" },\n\
         TARGET_MANIFEST: { default: [ { type: \"Harman\", files: [\"Harman IE 2019v2\", \"A \\\"b\\\"\"] } ], i18n: { ko: [ { type: \"하만\" } ] } } };",
    );
    let old = graph_config(t.lists.net(), "https://a.test/").map_err(|e| e.0);
    let new = graph_config(t.lists.net(), "https://m.test/").map_err(|e| e.0);
    (old, new)
}

fn got<'a>(conf: &'a Result<Value, String>, key: &str) -> Option<&'a Value> {
    conf.as_ref().ok().and_then(|c| c.get(key))
}

#[test]
fn test_moved_page_followed() {
    let mut c = checks();
    let (old, _) = graph_configs();
    c.check(
        "databases: a moved page followed, a commented-out setting ignored",
        got(&old, "base").and_then(Value::as_str) == Some("https://b.test/hp/data/")
            && got(&old, "phone_book").and_then(Value::as_str) == Some("https://b.test/hp/data/phone_book.json"),
        &old,
    );
}

#[test]
fn a_page_that_moved_is_followed_three_times_at_most() {
    let mut c = checks();
    // (BE-DB-08: a meta refresh is followed 3 times at most, as 1.7.17 followed it: the page after a fourth isn't
    // fetched, and the third's page names no graph)
    let t = TestLists::new(&testkit::session().folder("moves"));
    for i in 0..4 {
        t.stand_in.page(
            &format!("https://m.test/{i}"),
            &format!(r#"<meta http-equiv="refresh" content="0; url=/{}">"#, i + 1),
        );
    }
    t.stand_in.page("https://m.test/4", r#"<script src="config.js"></script>"#);
    t.stand_in.page("https://m.test/config.js", r#"DIR = "data/";"#);
    let mut seen = Vec::new();
    for start in [1, 0] {
        let before = t.stand_in.asked().len();
        let conf = graph_config(t.lists.net(), &format!("https://m.test/{start}")).map_err(|e| e.0);
        seen.push((conf.map(|c| c.get("base").cloned()), t.stand_in.asked()[before..].to_vec()));
    }
    let asked = |pages: &[u32]| pages.iter().map(|p| format!("https://m.test/{p}")).collect::<Vec<_>>();
    let mut three = asked(&[1, 2, 3, 4]);
    three.push("https://m.test/config.js".to_owned());
    c.check(
        "lists: a page that moved is followed 3 times at most; after a fourth move its page names no graph",
        seen == [
            (Ok(Some(Value::from("https://m.test/data/"))), three),
            (Err("no squig.link graph found on that page".to_owned()), asked(&[0, 1, 2, 3])),
        ],
        &seen,
    );
}

#[test]
fn test_modern_graph_tool_config() {
    let mut c = checks();
    let (_, new) = graph_configs();
    c.check(
        "databases: modernGraphTool's config (folders, targets)",
        got(&new, "base").and_then(Value::as_str) == Some("https://m.test/data/phones/")
            && got(&new, "targets_base").and_then(Value::as_str) == Some("https://m.test/data/targets/")
            && got(&new, "phone_book").and_then(Value::as_str) == Some("https://m.test/data/phone_book.json")
            && got(&new, "targets") == Some(&v(r#"[{"type": "Harman", "files": ["Harman IE 2019v2", "A \"b\""]}]"#)),
        &new,
    );
}

#[test]
fn test_phone_book_entries() {
    let mut c = checks();
    let pv = |p: &str| -> Vec<(String, Value)> { phone_variants(&v(p)).unwrap() };
    let got = [
        pv(r#""X1""#),
        pv(r#"{"name": "Maxwell", "file": ["M (EQ A)", "M (EQ B)"], "prefix": "M", "samples": 3}"#),
        pv(r#"{"name": "R50x", "hptfs": [{"suffix": "", "files": ["R Center", "R Front"]}]}"#),
        pv(
            r#"{"name": "Y", "file": ["Y a"], "suffix": ["(a)"], "variants": [{"suffix": "(a)", "file": "Y a", "samples": {"count": 4}}]}"#,
        ),
    ];
    let want = [
        vec![("X1".to_owned(), v(r#"{"file": "X1"}"#))],
        vec![
            ("Maxwell (EQ A)".to_owned(), v(r#"{"file": "M (EQ A)", "samples": 3}"#)),
            ("Maxwell (EQ B)".to_owned(), v(r#"{"file": "M (EQ B)", "samples": 3}"#)),
        ],
        vec![("R50x".to_owned(), v(r#"{"file": "R Center", "files": ["R Center", "R Front"]}"#))],
        vec![("Y (a)".to_owned(), v(r#"{"file": "Y a", "samples": 4}"#))],
    ];
    c.check("databases: phone-book entries (own samples, seating sets, variants)", got == want, &got);
}

/// A made-up squig.link site whose phone book the stand-in serves.
fn fake_site(t: &TestLists, book: &str) {
    t.stand_in.page("https://fake.squig.link/", r#"<script src="config.js"></script>"#);
    t.stand_in.page("https://fake.squig.link/config.js", r#"DIR = "data/";"#);
    t.stand_in.page("https://fake.squig.link/data/phone_book.json", book);
}

#[test]
fn test_entry_keeps_its_id() {
    let mut c = checks();
    // (a made-up squig.link site whose list is read twice, an entry added before the others in between)
    let t = TestLists::new(&testkit::session().folder("fake site"));
    let site = Site::new("Fake site", "Fake", "https://fake.squig.link/");
    fake_site(
        &t,
        r#"[{"name": "Moondrop", "phones": [{"name": "Aria", "file": "Aria 2021"}, {"name": "Aria", "file": "Aria 2023"}]}]"#,
    );
    t.lists.refresh_now(std::slice::from_ref(&site), true);
    let ids1: Vec<String> = t.lists.items().iter().map(|e| e.id.clone()).collect();
    fake_site(
        &t,
        r#"[{"name": "Moondrop", "phones": [{"name": "Blessing", "file": "B"}, {"name": "Aria", "file": "Aria 2021"}, {"name": "Aria", "file": "Aria 2023"}]}]"#,
    );
    t.lists.refresh_now(std::slice::from_ref(&site), true);
    let ids2: Vec<String> = t.lists.items().iter().map(|e| e.id.clone()).collect();
    c.check(
        "databases: an entry keeps its id when a database adds entries before it",
        ids2.len() == 3 && ids1[..] == ids2[1..] && !ids1.contains(&ids2[0]),
        &(ids1, ids2),
    );
}

#[test]
fn test_refresh_asked_during_one_runs_after() {
    let mut c = checks();
    // a refresh asked for during one runs right after it (a database added then wasn't loaded). The first one waits
    // at the stand-in (squig.link's list) while the second is asked for
    let t = TestLists::new(&testkit::session().folder("refresh during one"));
    let news = listen(&t);
    let cfg = v("{}");
    t.stand_in.hold();
    let first = t.lists.start_refresh(&cfg, false);
    let waiting = t.stand_in.wait_for_waiting(1, testkit::seconds(5.0));
    let second = t.lists.start_refresh(&cfg, false);
    t.stand_in.release();
    let pages = || t.stand_in.asked().iter().filter(|u| *u == "https://squig.link/").count();
    let ended = wait_for(&t, &news, testkit::seconds(10.0), || pages() == 2);
    c.check(
        "databases: a refresh asked for during one runs right after it",
        first && waiting.is_ok() && !second && ended && pages() == 2,
        &(first, waiting, second, ended, pages()),
    );
}

#[test]
fn a_refresh_asked_during_one_runs_after_with_the_newest_settings() {
    let mut c = checks();
    // (BE-DB-06: the first refresh (database A) waits at the stand-in, at squig.link's list; meanwhile one with A and
    // B is asked for, then one with B alone: the refresh after it has the newest settings, B alone)
    let t = TestLists::new(&testkit::session().folder("newest settings"));
    let news = listen(&t);
    graph_site(&t.stand_in, "https://a.test/", r#"[{"name": "A", "phones": ["One"]}]"#);
    graph_site(&t.stand_in, "https://b.test/", r#"[{"name": "B", "phones": ["One", "Two"]}]"#);
    t.stand_in.hold();
    let first = t.lists.start_refresh(&only_added(&["https://a.test/"]), false);
    let waiting = t.stand_in.wait_for_waiting(1, testkit::seconds(5.0));
    let second = t.lists.start_refresh(&only_added(&["https://a.test/", "https://b.test/"]), false);
    let third = t.lists.start_refresh(&only_added(&["https://b.test/"]), false);
    t.stand_in.release();
    let lines = || t.lists.status().sites.iter().map(|s| s.url.clone()).collect::<Vec<_>>();
    let ended = wait_for(&t, &news, testkit::seconds(10.0), || lines() == ["https://b.test/"]);
    let names: Vec<String> = t.lists.items().iter().map(|e| e.name.clone()).collect();
    c.check(
        "lists: a refresh asked for during one runs right after it with the newest settings asked for",
        first && waiting.is_ok() && !second && !third && ended && names == ["B One", "B Two"],
        &(first, waiting, second, third, ended, lines(), names),
    );
}

#[test]
fn ten_databases_load_at_a_time() {
    let mut c = checks();
    // (BE-DB-06: 10 databases at a time, as 1.7.17's pool of 10. The stand-in holds every fetch: 10 wait, and no 11th
    // starts until one of them ends)
    let t = TestLists::new(&testkit::session().folder("ten at a time"));
    let sites: Vec<Site> =
        (0..15).map(|i| Site::new(&format!("S{i}"), &format!("S{i}"), &format!("https://s{i}.test/"))).collect();
    for s in &sites {
        graph_site(&t.stand_in, &s.url, r#"[{"name": "B", "phones": ["One"]}]"#);
    }
    t.stand_in.hold();
    let lists = t.lists.clone();
    let all = sites.clone();
    let refresh = std::thread::spawn(move || lists.refresh_now(&all, true));
    let ten = t.stand_in.wait_for_waiting(10, testkit::seconds(5.0));
    // (a wait for what must not happen: an 11th fetch would join the 10 at once)
    let eleven = t.stand_in.wait_for_waiting(11, testkit::seconds(0.2));
    t.stand_in.release();
    let ended = refresh.join().is_ok();
    let st = t.lists.status();
    c.check(
        "lists: the databases' lists load 10 at a time",
        ten.is_ok() && eleven == Err(10) && ended && st.count == 15 && st.sites.iter().all(|s| s.error.is_none()),
        &(ten, eleven, ended, st.count),
    );
}

#[test]
fn squiglinks_list_kept_three_days_and_asked_again_ten_minutes_after_a_failure() {
    let mut c = checks();
    // (BE-DB-03: kept 3 days; after a failed try not asked for again for 10 minutes (each try waits up to 20 s);
    // offline the saved one is used, and that is no failed try, so going online asks again at once)
    let t = TestLists::new(&testkit::session().folder("squig.link times"));
    let url = databases::DIRECTORY_URL;
    let answer =
        r#"[{"username": "a", "urlType": "subdomain", "name": "A", "dbs": [{"type": "IEMs", "folder": "/"}]}]"#;
    t.stand_in.page(url, answer);
    let mut asks = Vec::new();
    let mut at = |time: f64, label: &str| {
        t.clock.set(time);
        let got = t.lists.directory(false).len();
        asks.push((label.to_owned(), t.stand_in.asked().iter().filter(|u| *u == url).count(), got));
    };
    let day = 24.0 * 3600.0;
    at(FIXED_TIME, "none saved");
    at(FIXED_TIME + 3.0 * day - 1.0, "saved 1 s under 3 days ago");
    at(FIXED_TIME + 3.0 * day + 1.0, "saved 1 s over 3 days ago");
    let failed = FIXED_TIME + 7.0 * day;
    t.stand_in.fails(url, Kind::Failed, "<urlopen error no answer>");
    at(failed, "old, the try fails");
    at(failed + databases::RETRY_AFTER - 1.0, "1 s under 10 minutes after");
    at(failed + databases::RETRY_AFTER + 1.0, "1 s over 10 minutes after, fails again");
    t.lists.net().set_offline(true);
    let offline = failed + 2.0 * databases::RETRY_AFTER + 2.0;
    at(offline, "offline, 10 minutes after the last failure");
    t.lists.net().set_offline(false);
    t.stand_in.page(url, answer);
    at(offline + 1.0, "online again a second later");
    let want: Vec<(String, usize, usize)> = [
        ("none saved", 1),
        ("saved 1 s under 3 days ago", 1),
        ("saved 1 s over 3 days ago", 2),
        ("old, the try fails", 3),
        ("1 s under 10 minutes after", 3),
        ("1 s over 10 minutes after, fails again", 4),
        ("offline, 10 minutes after the last failure", 4),
        ("online again a second later", 5),
    ]
    .iter()
    .map(|(label, n)| ((*label).to_owned(), *n, 1))
    .collect();
    c.check(
        "lists: squig.link's list is kept 3 days; after a failed try it isn't asked for again for 10 minutes; offline \
         the saved one is used, and going online asks again at once",
        asks == want,
        &asks,
    );
}

#[test]
fn test_only_web_addresses_from_squiglink_list() {
    let mut c = checks();
    // squig.link's list is another site's: only web addresses are kept (they become links and downloads)
    let t = TestLists::new(&testkit::session().folder("odd squigsites"));
    let item = r#"{"name": "x", "url": "https://x.squig.link/", "type": "", "group": "added"}"#;
    t.write(
        "squigsites.json",
        &format!(
            r#"{{"time": {}, "items": [{item}, {{"name": "x", "url": "javascript:alert(1)", "type": "", "group": "added"}}, {{"name": "x", "url": "file:///C:/x", "type": "", "group": "added"}}]}}"#,
            pyjson::float_repr(lists_kit::FIXED_TIME)
        ),
    );
    let odd = pyjson::to_value(&t.lists.directory(false)).unwrap();
    c.check("databases: only web addresses from squig.link's list", odd == Value::List(vec![v(item)]), &odd);
}

#[test]
fn test_squiglink_list_in_background() {
    let mut c = checks();
    // the database lists start in the background: squig.link's list (the network) never holds up the window; a
    // failed try isn't repeated for a while. The stand-in holds the list's fetch until the test lets it go
    let t = TestLists::new(&testkit::session().folder("squig.link in background"));
    let news = listen(&t);
    t.stand_in.hold();
    let started = Instant::now();
    let began = t.lists.start_refresh(&v(r#"{"databases": {"disabled": []}}"#), false);
    let quick = started.elapsed();
    let on_another_thread = t.stand_in.wait_for_waiting(1, testkit::seconds(5.0)).is_ok();
    t.stand_in.release();
    let ended = wait_for(&t, &news, testkit::seconds(10.0), || true);
    // (squig.link's list as saved long ago; fetching it fails, as offline)
    let old = TestLists::new(&testkit::session().folder("old squigsites"));
    let item = r#"{"name": "x", "url": "https://x.squig.link/", "type": "", "group": "added"}"#;
    old.write("squigsites.json", &format!(r#"{{"time": 0, "items": [{item}]}}"#));
    old.stand_in.fails(databases::DIRECTORY_URL, Kind::Failed, "offline");
    let lists = [old.lists.directory(false), old.lists.directory(false)];
    old.lists.added_site("https://a.squig.link/");
    let tries = old.stand_in.asked().iter().filter(|u| *u == databases::DIRECTORY_URL).count();
    c.check(
        "databases: squig.link's list is fetched in the background (the window doesn't wait); a failed try isn't \
         repeated at once",
        began
            && quick < testkit::seconds(0.3)
            && on_another_thread
            && ended
            && tries == 1
            && pyjson::to_value(&lists[0]).unwrap() == Value::List(vec![v(item)]),
        &(quick, on_another_thread, tries),
    );
}

#[test]
fn test_offline_list_error_has_no_doubled_word() {
    let mut c = checks();
    // (Sources shows this error as the tooltip of "failed to load". With the name of the error's type before it, as
    // the other errors have, it started "Offline: Offline.")
    let t = TestLists::new(&testkit::session().folder("offline list"));
    t.lists.net().set_offline(true);
    t.lists.refresh_now(&[test_site()], true);
    let errors: Vec<Option<String>> = t.lists.status().sites.iter().map(|s| s.error.clone()).collect();
    c.check(
        "databases: offline, the error of a list that failed to load is “Offline. Untick Offline in Settings to download.” alone",
        errors == [Some("Offline. Untick Offline in Settings to download.".to_owned())],
        &errors,
    );
}

#[test]
fn test_list_error_has_no_python_type_name() {
    let mut c = checks();
    // (Sources shows this error as the tooltip of "failed to load". It started with the Python name of the error's
    // type: "ValueError: file is too large (over 20 MB)". Every failure of a fetch here has words; one without, which
    // only a stand-in can make, gives the name of what failed: all there is)
    let mut said = Vec::new();
    for words in ["file is too large (over 20 MB)", ""] {
        let t = TestLists::new(&testkit::session().folder("list error"));
        t.stand_in.fails("https://example.invalid/", Kind::Failed, words);
        t.lists.refresh_now(&[test_site()], true);
        said.push(t.lists.status().sites.iter().map(|s| s.error.clone()).collect::<Vec<_>>());
    }
    c.check(
        "databases: the error of a list that failed to load is the message of the error alone, without the Python name \
         of its type; an error with no message gives that name (all there is)",
        said == [vec![Some("file is too large (over 20 MB)".to_owned())], vec![Some("OSError".to_owned())]],
        &said,
    );
}

/// An address and what the stand-in answers for it: a page, or a failure of this kind with these words.
type Served<'a> = (&'a str, Result<&'a str, (Kind, &'a str)>);

#[test]
fn test_list_error_of_the_code_keeps_its_type_name() {
    let mut c = checks();
    // (with the message alone, a KeyError (a site list with a field missing) was only a quoted word in the tooltip of
    // "failed to load": 'items'. The message of such an error is not a sentence: the name of its type stays before
    // it. An error of the app's own checks or of the connection has a sentence. A fault of the code here is a site's
    // answer of another form; the connection's failures come from the fetcher)
    let mut said = Vec::new();
    let page = r#"<script src="config.js"></script>"#;
    let cases: [(&str, &[Served]); 5] = [
        (
            "type",
            &[
                ("https://example.invalid/", Ok(page)),
                ("https://example.invalid/config.js", Ok("DIR = 'data/';")),
                (
                    "https://example.invalid/data/phone_book.json",
                    Ok(r#"[{"name": "B", "phones": [{"name": "M", "hptfs": {"a": 1}}]}]"#),
                ),
            ],
        ),
        ("http", &[("https://example.invalid/", Err((Kind::Status(404), "HTTP Error 404: Not Found")))]),
        ("connection", &[("https://example.invalid/", Err((Kind::Failed, "<urlopen error no answer>")))]),
        ("offline", &[("https://example.invalid/", Err((Kind::Offline, "Offline.")))]),
        (
            "json",
            &[
                ("https://example.invalid/", Ok(page)),
                ("https://example.invalid/config.js", Ok("DIR = 'data/';")),
                ("https://example.invalid/data/phone_book.json", Ok("[1,")),
            ],
        ),
    ];
    for (name, answers) in cases {
        let t = TestLists::new(&testkit::session().folder("code error"));
        for (url, a) in answers {
            match a {
                Ok(text) => t.stand_in.page(url, text),
                Err((kind, words)) => t.stand_in.fails(url, *kind, words),
            }
        }
        t.lists.refresh_now(&[test_site()], true);
        said.push((
            name,
            t.lists.status().sites.iter().map(|s| s.error.clone().unwrap_or_default()).collect::<Vec<_>>(),
        ));
    }
    // (a list of AutoEq's of another form: its tree's entry without "sha", Python's KeyError)
    let t = TestLists::new(&testkit::session().folder("code error"));
    t.stand_in.page(
        "https://api.github.com/repos/jaakkopasanen/AutoEq/git/trees/master",
        r#"{"tree": [{"path": "measurements"}]}"#,
    );
    let autoeq = databases::known_sites().into_iter().find(|s| s.autoeq).unwrap();
    t.lists.refresh_now(&[autoeq], true);
    said.push(("key", t.lists.status().sites.iter().map(|s| s.error.clone().unwrap_or_default()).collect()));
    let want: Vec<(&str, Vec<String>)> = vec![
        ("type", vec!["TypeError: unsupported operand type(s) for +: 'dict' and 'list'".into()]),
        ("http", vec!["HTTP Error 404: Not Found".into()]),
        ("connection", vec!["<urlopen error no answer>".into()]),
        ("offline", vec!["Offline.".into()]),
        ("json", vec!["Expecting value: line 1 column 4 (char 3)".into()]),
        ("key", vec!["KeyError: 'sha'".into()]),
    ];
    c.check(
        "databases: an error of the code (a missing field) keeps the name of its type before its message, an error \
         of the connection or of the app's own checks is its message alone",
        said == want,
        &said,
    );
}

#[test]
fn test_added_database_switched_off_not_loaded() {
    let mut c = checks();
    // (an added database switched off in Sources stays in "extra" and is listed in "extra_off": its list is not
    // loaded, so Find… does not show its entries. Nothing is downloaded: sites_for only names the databases)
    let t = TestLists::new(&testkit::session().folder("added off"));
    let cfg = v(
        r#"{"databases": {"extra": ["https://on.example.org/", "https://off.example.org/"], "extra_off": ["https://off.example.org"]}}"#,
    );
    let urls: Vec<String> = t.lists.sites_for(&cfg).into_iter().filter(|s| s.extra).map(|s| s.url).collect();
    c.check(
        "databases: an added database that is switched off is not loaded; the other added one is",
        urls == ["https://on.example.org/"],
        &urls,
    );
}

#[test]
fn an_address_the_settings_hold_twice_is_one_database() {
    let mut c = checks();
    // (a hand edit of the settings, or two addresses that differ in capitals or the last "/" only: 1.7.17 loaded the
    // database twice and counted and listed it twice)
    let t = TestLists::new(&testkit::session().folder("added twice"));
    let cfg = v(
        r#"{"databases": {"extra": ["https://twice.example.org/", "https://other.example.org/", "https://twice.example.org", "https://twice.example.org/"]}}"#,
    );
    let urls: Vec<String> = t.lists.sites_for(&cfg).into_iter().filter(|s| s.extra).map(|s| s.url).collect();
    c.check(
        "databases: an address the settings hold twice is one database, in its first place",
        urls == ["https://twice.example.org/", "https://other.example.org/"],
        &urls,
    );
}

#[test]
fn a_refresh_soon_after_another_is_skipped() {
    let mut c = checks();
    // (BE-DB-06 and 13: each Find… asked for the lists, and loading 55,000 entries again held the window up. One
    // database here, added by address, every database of the app's switched off)
    let t = TestLists::new(&testkit::session().folder("refresh soon after"));
    let news = listen(&t);
    let names: Vec<String> = databases::known_sites().into_iter().map(|s| format!("\"{}\"", s.name)).collect();
    let cfg_with =
        |extra: &str| v(&format!(r#"{{"databases": {{"disabled": [{}], "extra": [{extra}]}}}}"#, names.join(", ")));
    let cfg = cfg_with(r#""https://fake.squig.link/""#);
    fake_site(&t, r#"[{"name": "B", "phones": ["One", "Two"]}]"#);
    let mut runs = Vec::new();
    let mut run = |cfg: &Value, force: bool, label: &str| {
        let began = t.lists.start_refresh(cfg, force);
        let ended = wait_for(&t, &news, testkit::seconds(10.0), || true);
        let st = t.lists.status();
        runs.push((
            label.to_owned(),
            began,
            ended,
            st.count,
            st.sites.iter().filter_map(|s| s.error.clone()).collect::<Vec<_>>(),
        ));
    };
    run(&cfg, false, "first");
    run(&cfg, false, "again at once, no errors");
    t.clock.set(FIXED_TIME + 31.0 * 60.0);
    run(&cfg, false, "31 minutes later");
    t.stand_in.fails("https://fake.squig.link/", Kind::Failed, "<urlopen error no answer>");
    run(&cfg, true, "forced, the site fails");
    // (offline while that error is still the last refresh's: skipped. Online, the refresh after an error runs, and
    // the list it keeps, recent, clears the error)
    t.lists.net().set_offline(true);
    run(&cfg, false, "again with an error, offline");
    t.lists.net().set_offline(false);
    run(&cfg, false, "again with an error, online");
    t.lists.net().set_offline(true);
    run(
        &cfg_with(r#""https://fake.squig.link/", "https://other.squig.link/""#),
        false,
        "another database added, offline",
    );
    let began: Vec<bool> = runs.iter().map(|r| r.1).collect();
    let all_ended = runs.iter().all(|r| r.2);
    let kept = runs.iter().all(|r| r.3 == 2);
    let error_offline = runs[4].4.clone();
    let last = runs.last().map(|r| r.4.clone()).unwrap_or_default();
    c.check(
        "lists: a refresh asked for within 30 minutes of the last, for the same databases, is skipped when the last had \
         no errors, or offline; it runs when forced, after 30 minutes, online after an error, or for other databases; \
         a list that fails, or can't be fetched offline, keeps the one saved before",
        began == [true, false, true, true, false, true, true]
            && error_offline == ["<urlopen error no answer>"]
            && all_ended
            && kept
            && last.iter().any(|e| e == "Offline. Untick Offline in Settings to download."),
        &runs,
    );
}

/// The lists' clock, which stops the refresh's own thread ("lists") with a fault of the code while `broken`.
struct BreakingClock {
    broken: AtomicBool,
}

impl Clock for BreakingClock {
    fn now(&self) -> Moment {
        if self.broken.load(Ordering::SeqCst) && std::thread::current().name() == Some("lists") {
            panic!("the clock broke");
        }
        Moment { unix: FIXED_TIME, year: 2026, month: 12, day: 19, hour: 12, minute: 0, second: 0 }
    }
}

#[test]
fn a_failure_of_the_whole_refresh_is_one_line_all_and_loading_ends() {
    let mut c = checks();
    // (BE-DB-07: a fault of the code outside each database's own list, here the clock the refresh asks first, stops
    // the whole refresh, as any error did in 1.7.17's: Sources has one line "all" with its error, and the loading
    // ends, so the next refresh isn't held up behind it)
    let stand_in = Arc::new(StandIn::new());
    graph_site(&stand_in, "https://a.test/", r#"[{"name": "A", "phones": ["One"]}]"#);
    let net = Net::with_fetcher("2.0.0", stand_in);
    net.set_offline(false);
    let clock = Arc::new(BreakingClock { broken: AtomicBool::new(true) });
    let folder = testkit::session().folder("whole refresh fails");
    let lists = Lists::new(ListFiles::in_folder(&folder), net, clock.clone());
    let news = listen_to(&lists);
    let cfg = only_added(&["https://a.test/"]);
    let first = lists.start_refresh(&cfg, false);
    let ended = wait_on(&lists, &news, testkit::seconds(10.0), || true);
    let failed = lists.status();
    clock.broken.store(false, Ordering::SeqCst);
    let second = lists.start_refresh(&cfg, false);
    let ended_again = wait_on(&lists, &news, testkit::seconds(10.0), || true);
    let after = lists.status();
    let lines = |st: &databases::ListsStatus| {
        st.sites.iter().map(|s| (s.name.clone(), s.url.clone(), s.error.clone())).collect::<Vec<_>>()
    };
    c.check(
        "lists: a failure of the whole refresh is one line \"all\" with its error, and the loading ends, so the next \
         refresh runs",
        first
            && ended
            && !failed.loading
            && lines(&failed) == [("all".to_owned(), String::new(), Some("the clock broke".to_owned()))]
            && second
            && ended_again
            && lines(&after) == [("a.test".to_owned(), "https://a.test/".to_owned(), None)]
            && after.count == 1,
        &(first, ended, lines(&failed), second, ended_again, lines(&after), after.count),
    );
}

#[test]
fn a_listener_may_ask_the_lists_anything() {
    let mut c = checks();
    // (the studio's listener tells the windows and may ask the lists for their state, or a download that was refused
    // may make a database list only, while a refresh ends: nothing of the lists is held while a listener is told)
    let t = TestLists::new(&testkit::session().folder("listener asks"));
    fake_site(&t, r#"[{"name": "B", "phones": ["One"]}]"#);
    let weak = std::sync::Arc::downgrade(&t.lists);
    let seen = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let seen2 = seen.clone();
    t.lists.on_change(move |news| {
        if let Some(lists) = weak.upgrade() {
            let count = lists.status().count;
            if news.count == 1 && !news.loading {
                lists.keep_refusal("https://fake.squig.link/", true);
            }
            seen2.lock().unwrap().push((news.loading, count));
        }
    });
    let site = Site::new("Fake site", "Fake", "https://fake.squig.link/");
    let (done_tx, done_rx) = mpsc::channel();
    let lists = t.lists.clone();
    std::thread::spawn(move || {
        lists.refresh_now(std::slice::from_ref(&site), true);
        lists.learn_refusal(&site.url);
        let _ = done_tx.send(());
    });
    let finished = done_rx.recv_timeout(testkit::seconds(10.0)).is_ok();
    let seen = seen.lock().unwrap().clone();
    c.check(
        "lists: a listener told of a change may ask the lists anything, even to keep a refusal (nothing of the lists is \
         held while it is told)",
        finished && seen.len() == 2 && t.lists.items().iter().all(|e| e.link.is_some()),
        &(finished, seen),
    );
}
