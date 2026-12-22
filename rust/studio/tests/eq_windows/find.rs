//! Find: Find's list through its command, This PC's search and the online lists started and heard of,
//! squig.link's list, the names of databases you added, and one entry for the wait (test_service.py's two /api/db/entry
//! checks).

use serde_json::json;

use crate::{ask, common, gate_id, load_lists, part, studio};

#[test]
fn db_entry() {
    let mut c = testkit::checks();
    let (t, _) = studio("db entry");
    load_lists(&t);
    let id = gate_id(&t);
    let r = ask(&t, "db_entry", json!({ "id": id }));
    let e = r.as_ref().map(|a| a["entry"].clone()).unwrap_or_default();
    let keys: Vec<&String> = e.as_object().map(|o| o.keys().collect()).unwrap_or_default();
    let mut want = ["id", "kind", "name", "sub", "tag", "site", "site_url", "link", "site_page"];
    want.sort();
    let mut have: Vec<&str> = keys.iter().map(|k| k.as_str()).collect();
    have.sort();
    let hangout = "https://graph.hangout.audio/iem/5128/";
    c.check(
        "service: /api/db/entry gives the entry's name, tag, website and link",
        e["id"] == json!(id)
            && e["name"] == "Truthear Gate"
            && e["tag"] == "Hangout 5128"
            && e["site_url"] == hangout
            && e["link"] == format!("{hangout}?share=Gate")
            && e["kind"] == "measurement"
            && e["site_page"] == false
            && have == want
            && r.as_ref().ok() == Some(&part("db_entry")["found"]),
        &r,
    );
    let bad = ask(&t, "db_entry", json!({ "id": "no-such-entry" }));
    c.check(
        "service: /api/db/entry with an id that is not there gives a plain error",
        bad.as_ref().is_err_and(|w| {
            // (1.7.17's words, less its "…" after a control's name)
            let today = part("db_entry")["missing"]["error"].as_str().unwrap_or_default().to_owned();
            w.contains("Entry not found in the database lists")
                && *w == today.replace("Find… › Sources…", "Find › Sources")
        }),
        &bad,
    );
    let odd = ask(&t, "db_entry", json!({ "id": ["x"] }));
    c.check(
        "db entry: an id that isn't text is an entry not found, in the same words",
        odd.as_ref().err() == bad.as_ref().err(),
        &odd,
    );
    c.done();
}

#[test]
fn find_rows_through_its_command() {
    let mut c = testkit::checks();
    let (t, _) = studio("find rows");
    load_lists(&t);
    t.studio.library.scan(&[]);
    let r = ask(&t, "find_rows", json!({ "kind": "measurement", "tab": "all", "words": "gate" }));
    let a = r.clone().unwrap_or_default();
    let srcs: Vec<String> = a["lines"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|l| l["line"] == "row")
        .map(|l| l["row"]["src"].as_str().unwrap_or("").to_owned())
        .collect();
    c.check(
        "find: Find…'s list through its command searches the app's files and the online lists (offline: the saved \
         ones), with the four tabs' counts and the offline line",
        srcs.iter().any(|s| s == "app")
            && srcs.iter().any(|s| s == "db")
            && a["tabs"].as_array().map(Vec::len) == Some(4)
            && a["status"].as_str().is_some_and(|s| s.contains("Offline")),
        &(srcs, &a["status"]),
    );
    let one = ask(
        &t,
        "find_rows",
        json!({ "kind": "measurement", "tab": "db", "words": "truthear gate", "filters": { "rig": "5128", "form": 3 } }),
    )
    .unwrap_or_default();
    let tags: Vec<String> = one["lines"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|l| l["line"] == "row")
        .map(|l| l["row"]["tag"]["words"].as_str().unwrap_or("").to_owned())
        .collect();
    c.check(
        "find: the filters sent are used (a value of the wrong kind counts as none), and only the tab's rows are drawn",
        !tags.is_empty() && tags.iter().all(|w| w.trim_end_matches(" ⇄").trim_end_matches('?') == "5128"),
        &tags,
    );
    let no_kind = ask(&t, "find_rows", json!({ "words": "gate" }));
    c.check(
        "find: a request without its kind says so in plain words",
        no_kind.as_ref().is_err_and(|e| e == "Internal error: missing file type (target or measurement)"),
        &no_kind,
    );
    c.done();
}

#[test]
fn this_pc_s_rows_have_their_rig_tags() {
    let mut c = testkit::checks();
    let (t, _) = studio("this pc rig tags");
    let own = t.folder.join("My curves");
    let site = |rig: &str| {
        let name = format!("Hangout.Audio IEMs (Crinacle, {rig})");
        t.studio.lists.all_sites().iter().find(|s| s.name == name).cloned().unwrap()
    };
    // (the folder that the app would download this database's entries into)
    let database = t.studio.places.downloads.join(base::files::safe_name(&site("5128").name, "file", 110, true));
    for (folder, name) in [
        (&own, "A plain one.txt"),
        (&own, "B named 711.txt"),
        (&own, "C tagged (Hangout 5128).txt"),
        (&own, "D recorded.txt"),
        (&own, "E Harman IE 2019 target.txt"),
        (&database, "F downloaded.txt"),
    ] {
        base::files::make_folder(folder).unwrap();
        base::files::write_atomic(&folder.join(name), common::curve().as_bytes()).unwrap();
    }
    let record = [("site_url", site("711").url), ("name", "Truthear Gate".to_owned())];
    let record = record.into_iter().map(|(k, v)| (k.to_owned(), base::pyjson::Value::from(v.as_str()))).collect();
    t.studio.store.sources.record(&["D recorded.txt".to_owned()], &record);
    t.studio.library.scan(&[&own, &database].map(|f| f.to_string_lossy().into_owned()));
    let found = ask(&t, "find_rows", json!({ "kind": "measurement", "tab": "pc", "any_kind": true }));
    let tags: Vec<(String, String)> = found
        .as_ref()
        .ok()
        .and_then(|a| a["lines"].as_array())
        .into_iter()
        .flatten()
        .filter(|l| l["line"] == "row")
        .map(|l| {
            let text = |v: &serde_json::Value| v.as_str().unwrap_or("-").to_owned();
            (text(&l["row"]["name"]), text(&l["row"]["tag"]["words"]))
        })
        .collect();
    let want = [
        ("A plain one", "rig ?"),
        ("B named 711", "711?"),
        ("C tagged (Hangout 5128)", "5128"),
        ("D recorded", "711"),
        ("E Harman IE 2019 target", "711?"),
        ("F downloaded", "5128"),
    ];
    c.check(
        "find: each This PC row has its own rig tag, from its record, its database's folder or \"(tag)\", or a rig in its \
         name (BE-PC-11)",
        tags == want.map(|(n, w)| (n.to_owned(), w.to_owned())),
        &tags,
    );
    c.done();
}

#[test]
fn searches_and_lists_are_heard_of() {
    let mut c = testkit::checks();
    let (t, _) = studio("lists and library events");
    // (wired twice: each change is still sent once)
    studio::eq_windows::wire(&t.studio);
    let started = ask(&t, "db_refresh", json!({ "force": true }));
    let loaded = t.events.wait_for("lists", testkit::seconds(30.0), |p| p["loading"] == false);
    let st = ask(&t, "db_status", json!({})).unwrap_or_default();
    let loading_told = t.events.of("lists").iter().filter(|p| p["loading"] == true).count();
    c.check(
        "lists: Update the lists starts their load on a thread of its own; the page hears when it starts and ends (each \
         change once), with the count and the change number only",
        started.as_ref().is_ok_and(|s| s["loading"] == true)
            && loaded.as_ref().is_some_and(|p| {
                p["count"].as_u64().is_some_and(|n| n > 0)
                    && p.as_object().map(|o| o.len()) == Some(3)
                    && p["changes"] == st["changes"]
            })
            && loading_told == 1
            && st["count"] == loaded.clone().unwrap_or_default()["count"],
        &(started, loaded, loading_told),
    );
    let scan = ask(&t, "lib_scan", json!({ "force": true }));
    let ended = t.events.wait_for("library", testkit::seconds(30.0), |p| p["scanning"] == false);
    let status = ask(&t, "lib_status", json!({})).unwrap_or_default();
    c.check(
        "This PC: Search again starts the search on a thread of its own, and the page hears when it ends, with its \
         counts (never the rows)",
        scan.is_ok()
            && ended.as_ref().is_some_and(|p| p.get("folders").is_none() && p["count"] == status["count"])
            && status["scanning"] == false
            && status["finished"].is_number(),
        &(scan, ended, status),
    );
    c.done();
}

#[test]
fn the_first_command_s_lists_are_heard_of() {
    let mut c = testkit::checks();
    let (t, _) = studio("first command");
    let opened = ask(&t, "eq_open", json!({}));
    let loaded = t.events.wait_for("lists", testkit::seconds(30.0), |p| p["loading"] == false);
    c.check(
        "lists: the load that Make an EQ's opening starts is heard of, also when the opening is the app's first command",
        opened.is_ok() && loaded.as_ref().is_some_and(|p| p["count"].as_u64().is_some_and(|n| n > 0)),
        &(opened.is_ok(), loaded, t.events.all().iter().map(|(e, _)| e.clone()).collect::<Vec<_>>()),
    );
    c.done();
}

#[test]
fn directory_and_added_names() {
    let mut c = testkit::checks();
    let (t, _) = studio("directory");
    let dir = ask(&t, "db_directory", json!({ "refresh": true })).unwrap_or_default();
    let saved = serde_json::to_value(t.studio.lists.saved_directory()).unwrap();
    c.check(
        "sources: squig.link's list offline is the copy kept on this PC, nothing fetched",
        dir["items"] == saved && t.web.asked().is_empty(),
        &(dir["items"].as_array().map(Vec::len), t.web.asked()),
    );
    let named =
        ask(&t, "db_added", json!({ "urls": ["https://example.squig.link/x/", 5, "https://example.squig.link/x/"] }))
            .unwrap_or_default();
    c.check(
        "sources: a database you added is named by its address in Added by you (no internet); a part that isn't text is \
         left out, an address given twice is one answer",
        named["sites"] == json!([["https://example.squig.link/x/", { "name": "example.squig.link/x", "group": "added" }]]),
        &named,
    );
    c.done();
}
