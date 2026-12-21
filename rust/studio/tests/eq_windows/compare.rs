//! Other measurements of this model: the model and rig it opens with, a search while the lists load, odd queries,
//! a search dropped when the window closes, and Undo after averaging (test_service.py's checks of /api/compare*).

use std::time::Duration;

use serde_json::json;

use crate::{ask, load_lists, part, studio};

#[test]
fn which_measurement_says_when_the_lists_load() {
    let mut c = testkit::checks();
    let (t, _) = studio("lists loading");
    t.web.hold();
    t.studio.lists.net().set_offline(false);
    ask(&t, "db_refresh", json!({ "force": true })).unwrap();
    let held = t.web.wait_for_waiting(1, testkit::seconds(10.0));
    let loading = ask(&t, "cmp_search", json!({ "query": "Some IEM" }));
    t.web.release();
    t.events.wait_for("lists", testkit::seconds(30.0), |p| p["loading"] == false);
    t.studio.lists.net().set_offline(true);
    c.check(
        "Which measurement: while the database lists load, the answer is the message that the window waits on",
        held.is_ok()
            && loading.as_ref().err().map(String::as_str) == Some(studio::eq::LISTS_NOT_READY)
            && part("compare")["lists_not_ready"] == studio::eq::LISTS_NOT_READY
            && studio::eq::LISTS_NOT_READY == "Online database lists are unavailable. Try again in a few seconds.",
        &(held, loading),
    );
    c.done();
}

#[test]
fn the_model_and_rig_it_opens_with() {
    let mut c = testkit::checks();
    let (t, _) = studio("compare query");
    let q = ask(&t, "cmp_query", json!({}));
    c.check(
        "compare: the model, the target and its rig that Other measurements opens with are python-final's",
        q.as_ref().ok() == Some(&part("compare")["query"]),
        &q,
    );
    c.done();
}

#[test]
fn odd_queries() {
    // (each odd query must be answered exactly as a blank one is: a search for the model in use, without an error)
    let mut c = testkit::checks();
    let (t, _) = studio("compare odd queries");
    load_lists(&t);
    let blank = ask(&t, "cmp_search", json!({ "query": "" }));
    let odd: Vec<Result<serde_json::Value, String>> = [json!(5), json!(["x"]), json!(null)]
        .into_iter()
        .map(|q| ask(&t, "cmp_search", json!({ "query": q })))
        .collect();
    let avg = ask(&t, "cmp_average", json!({ "keys": "x", "name": 3 }));
    let q = blank.as_ref().map(|b| b["query"].clone()).unwrap_or_default();
    c.check(
        "compare: a query that isn't text is answered (no crash); average with odd keys says what to choose",
        q.as_str().is_some_and(|q| !q.is_empty())
            && std::iter::once(&blank)
                .chain(&odd)
                .all(|r| r.as_ref().is_ok_and(|a| a["items"].is_array() && a["query"] == q))
            && avg.as_ref().err().map(String::as_str) == Some("Select measurements to average")
            && part("compare")["average_odd"]["error"] == "Select measurements to average",
        &(blank.as_ref().map(|b| &b["query"]), &odd.iter().map(|r| r.is_ok()).collect::<Vec<_>>(), &avg),
    );
    c.done();
}

#[test]
fn a_search_dropped_when_the_window_closes() {
    let mut c = testkit::checks();
    let (t, _) = studio("compare dropped");
    load_lists(&t);
    t.web.hold();
    t.studio.lists.net().set_offline(false);
    let (answer, downloading, wait) = std::thread::scope(|sc| {
        let search = sc.spawn(|| ask(&t, "cmp_search", json!({ "query": "Truthear Gate" })));
        let downloading = t.web.wait_for_waiting(1, testkit::seconds(20.0));
        studio::compare::cmp_stop(&t.studio);
        t.web.release();
        let t0 = std::time::Instant::now();
        let answer = search.join().unwrap();
        (answer, downloading, t0.elapsed())
    });
    t.studio.lists.net().set_offline(true);
    c.check(
        "compare: a search under way when Other measurements closes stops at its downloads, and its answer is dropped",
        downloading.is_ok() && answer == Ok(json!(null)) && wait < Duration::from_secs(20),
        &(downloading, &answer, wait),
    );
    c.done();
}

#[test]
fn a_newer_search_drops_the_older() {
    let mut c = testkit::checks();
    let (t, _) = studio("compare newer");
    load_lists(&t);
    t.web.hold();
    t.studio.lists.net().set_offline(false);
    let (older, newer, downloading) = std::thread::scope(|sc| {
        let older = sc.spawn(|| ask(&t, "cmp_search", json!({ "query": "Truthear Gate" })));
        let downloading = t.web.wait_for_waiting(1, testkit::seconds(20.0));
        let newer = ask(&t, "cmp_search", json!({ "query": "no such model zzzz" }));
        t.web.release();
        (older.join().unwrap(), newer, downloading)
    });
    t.studio.lists.net().set_offline(true);
    c.check(
        "compare: a newer search answers at once and drops the older one's answer, still at its downloads",
        downloading.is_ok()
            && older == Ok(json!(null))
            && newer.as_ref().is_ok_and(|a| a["query"] == "no such model zzzz" && a["items"] == json!([])),
        &(downloading, &older, &newer),
    );
    c.done();
}

/// test_service.py's made average: 80 points from 20 Hz at `level` dB with a small wave.
fn average(level: i32) -> compare::Average {
    let text = (0..80).map(|k| format!("{:.2}\t{}\n", 20.0 * 1.1f64.powi(k), level + k % 5)).collect();
    compare::Average {
        file_name: "Avg test.txt".to_owned(),
        text,
        rig: "711".to_owned(),
        of: vec!["a".to_owned(), "b".to_owned()],
    }
}

#[test]
fn undo_after_averaging() {
    let mut c = testkit::checks();
    let (t, _) = studio("undo after averaging");
    let cfg = t.studio.load_settings().unwrap();
    // (two different averages of one name: the second is kept as "Avg test (2).txt")
    let first = studio::compare::save_average(&t.studio, cfg.clone(), &average(80));
    let second = studio::compare::save_average(&t.studio, cfg, &average(83));
    let ok = second.as_ref().is_ok_and(|a| a.names == ["Avg test (2).txt"] && a.created == ["Avg test (2).txt"]);
    c.check(
        "files: Undo after averaging removes the new file, also when it was saved as \"… (2)\"",
        first.is_ok() && ok,
        &(first.map(|a| a.created), second.as_ref().map(|a| (&a.names, &a.created))),
    );
    let used = second.unwrap_or_else(|e| panic!("{e}"));
    let rec = t.studio.store.sources.read();
    c.check(
        "compare: an average is the only measurement in use, recorded with its rig, and its answer is a Use's",
        used.inputs.list.measurements.iter().filter(|m| m.included).map(|m| m.name.as_str()).collect::<Vec<_>>()
            == ["Avg test (2).txt"]
            && used.name == "Avg test (2)"
            && rec.get("Avg test (2).txt").and_then(|r| r.get("rig")).and_then(|r| r.as_str()) == Some("711"),
        &(&used.name, rec.get("Avg test (2).txt")),
    );
    c.done();
}

#[test]
fn an_average_of_the_measurements_found() {
    let mut c = testkit::checks();
    let (t, _) = studio("compare average");
    load_lists(&t);
    // (AutoEq's three of the model, each from its own source; the other databases answer nothing)
    let sources = ["Fahryst", "Filk", "Jaytiss"];
    for (i, source) in sources.iter().enumerate() {
        let url = format!(
            "https://raw.githubusercontent.com/jaakkopasanen/AutoEq/master/measurements/{source}/data/in-ear/\
             Truthear%20Gate.csv"
        );
        let text: String =
            (0..80).map(|k| format!("{:.2}\t{}\n", 20.0 * 1.1f64.powi(k), 80 + (k + i as i32) % 5)).collect();
        t.web.page(&url, &text);
    }
    t.studio.lists.net().set_offline(false);
    let found = ask(&t, "cmp_search", json!({ "query": "Truthear Gate" })).unwrap_or_default();
    t.studio.lists.net().set_offline(true);
    let items = found["items"].as_array().cloned().unwrap_or_default();
    let mut of: Vec<&str> = items.iter().filter_map(|i| i["source"].as_str()).collect();
    of.sort();
    let keys: Vec<&serde_json::Value> = items.iter().map(|i| &i["hash"]).collect();
    let body = json!({ "keys": keys, "name": "Truthear Gate" });
    let files = || t.studio.store.inputs.names(store::Kind::Measurement).unwrap().len();
    let in_use = |a: &serde_json::Value| -> Vec<serde_json::Value> {
        let rows = a["inputs"]["measurements"].as_array().cloned().unwrap_or_default();
        rows.into_iter().filter(|m| m["included"] == true).map(|m| m["name"].clone()).collect()
    };
    let (n, was) = (files(), in_use(&json!({ "inputs": ask(&t, "eq_state", json!({})).unwrap()["inputs"] })));
    let file = "Truthear Gate (average of 3, 711).txt";
    // (This PC's list as a search left it before the average: whether it has the file, and its changes of the app's
    // files, which the page hears of)
    t.studio.library.refresh_app();
    let listed = || t.studio.library.items().iter().any(|g| g.files.iter().any(|f| f.ends_with(file)));
    let changes = || t.studio.library.status().app_changes;
    let heard = |n: u64| t.events.of("library").iter().any(|p| p["app_changes"] == n);
    let (not_yet, at_first) = (listed(), changes());
    let used = ask(&t, "cmp_average", body.clone()).unwrap_or_default();
    let (listed_then, changes_then) = (listed(), changes());
    c.check(
        "compare: This PC's list has a saved average at once, with no search, and the page hears of the change",
        !not_yet && listed_then && changes_then > at_first && heard(changes_then),
        &(not_yet, listed_then, at_first, changes_then, t.events.of("library").last()),
    );
    let text = std::fs::read_to_string(t.folder.join("Measurements").join(file)).unwrap_or_default();
    c.check(
        "compare: Use the average saves the ticked measurements of the search as \"<model> (average of N, <rig>)\", \
         named in its first lines, and puts only it in use",
        of == sources
            && used["names"] == json!([file])
            && used["created"] == json!([file])
            && used["name"] == "Truthear Gate (average of 3, 711)"
            && in_use(&used) == [json!(file)]
            && files() == n + 1
            && sources.iter().all(|s| text.lines().any(|l| l == format!("*   Truthear Gate ({s})"))),
        &(of, &used["names"], &used["created"], in_use(&used), files(), text.lines().take(4).collect::<Vec<_>>()),
    );
    let again = ask(&t, "cmp_average", body).unwrap_or_default();
    c.check(
        "compare: the same average again adds no file, and its Undo would remove none",
        again["names"] == json!([file]) && again["created"] == json!([]) && files() == n + 1,
        &(&again["names"], &again["created"]),
    );
    // (what the page's Undo asks: the file made removed, the file choice before it)
    let mut before = used["settings"].clone();
    before["files"] = used["before"].clone();
    let undone =
        ask(&t, "files_remove", json!({ "kind": "measurement", "names": used["created"], "settings": before }))
            .unwrap_or_default();
    c.check(
        "compare: Undo of an average removes its file, also from This PC's list, and puts the measurement before it in \
         use again",
        files() == n && !listed() && !was.is_empty() && in_use(&undone) == was,
        &(was, in_use(&undone), listed()),
    );
    c.done();
}
