//! Sources' table with its changes (test_sources.py's checks that Rust decides, their labels kept: the window's own,
//! its tabs, focus and bubbles, are the page's), and This PC's gray line.

use base::pyjson::Value;
use library::LibraryStatus;
use serde_json::{Value as J, json};

use crate::common::Test;
use crate::{ask, load_lists, studio};

/// A Sources request on the settings `s`.
fn view(t: &Test, s: &J, more: J) -> J {
    let mut body = json!({ "settings": s });
    for (k, v) in more.as_object().into_iter().flatten() {
        body[k] = v.clone();
    }
    ask(t, "sources_view", body).unwrap_or_else(|e| json!({ "error": e }))
}

/// A change made to the view's settings.
fn change(t: &Test, v: &J, c: J) -> J {
    view(t, &v["settings"], json!({ "change": c }))
}

fn settings(t: &Test) -> J {
    serde_json::to_value(t.studio.load_settings().unwrap()).unwrap()
}

fn groups(v: &J) -> &[J] {
    v["groups"].as_array().map(Vec::as_slice).unwrap_or_default()
}

fn group_of<'a>(v: &'a J, url: &str) -> Option<&'a J> {
    groups(v).iter().find(|g| g["rows"].as_array().is_some_and(|r| r.iter().any(|r| r["url"] == url)))
}

fn row(v: &J, url: &str) -> J {
    group_of(v, url).and_then(|g| g["rows"].as_array()?.iter().find(|r| r["url"] == url).cloned()).unwrap_or_default()
}

/// The addresses a view lists, in its order.
fn urls(v: &J) -> Vec<&str> {
    groups(v)
        .iter()
        .flat_map(|g| g["rows"].as_array().into_iter().flatten())
        .filter_map(|r| r["url"].as_str())
        .collect()
}

const MINE: &str = "https://example.squig.link/";

#[test]
fn the_table() {
    let mut c = testkit::checks();
    let (t, _) = studio("sources");
    load_lists(&t);
    let s = settings(&t);
    let v = view(&t, &s, json!({}));
    let st = t.studio.lists.status();
    let on = groups(&v).iter().flat_map(|g| g["rows"].as_array().into_iter().flatten()).filter(|r| r["on"] == true);
    let on = on.count();
    let url = st.sites.iter().find(|x| x.url.contains("hangout") && x.count > 0).map(|x| x.url.clone());
    let url = url.unwrap_or_default();
    let hangout = row(&v, &url);
    let cells: Vec<&str> = groups(&v)
        .iter()
        .flat_map(|g| g["rows"].as_array().into_iter().flatten())
        .filter_map(|r| r["curves"].as_str())
        .collect();
    c.check(
        "sources: a database that the app traces from a picture says “· from image” after its count",
        hangout["curves"].as_str().is_some_and(|w| w.ends_with(" · from image"))
            && !cells.iter().any(|w| w.contains("only in the list")),
        &hangout,
    );
    let first = groups(&v).first().cloned().unwrap_or_default();
    c.check(
        "sources: each database with its type and rig, each group with how many are on and their curves, the line \"N on \
         · N curves\"",
        hangout["type"] == "IEM"
            && hangout["rig"] == "5128"
            && first["title"] == "Groups (many measurement sources)"
            && first["line"].as_str().is_some_and(|l| l.contains(" on"))
            && first["tick"] == "on"
            && v["db_line"] == format!("{on} on · {} curves", find::commas(st.count)),
        &(&hangout, &first["line"], &v["db_line"]),
    );
    let name = hangout["name"].clone();
    let off = change(&t, &v, json!({ "do": "turn", "urls": [url], "on": false }));
    let back = change(&t, &off, json!({ "do": "turn", "urls": [url], "on": true }));
    let refused: Vec<J> = ["example.squig.link", MINE, "https://example.squig.link", &url]
        .iter()
        .scan(v.clone(), |v, u| {
            let next = change(&t, v, json!({ "do": "add", "url": u }));
            v["settings"] = next["settings"].clone();
            Some(next["refused"].clone())
        })
        .collect();
    let there = json!("Database already added");
    c.check(
        "sources: a database's tick off puts its name in the settings' disabled list (its Curves cell says off), on again \
         takes it out; an address added is refused when it isn't a web one or is listed already, in their words",
        off["settings"]["databases"]["disabled"] == json!([name])
            && row(&off, &url)["curves"] == "off"
            && group_of(&off, &url).is_some_and(|g| g["tick"] == "mixed")
            && back["settings"]["databases"]["disabled"] == json!([])
            && refused
                == [json!("Enter a database URL starting with https:// or http://"), J::Null, there.clone(), there],
        &(&off["settings"]["databases"], &refused),
    );
    let none = [json!({ "search": "zzzz" }), json!({ "show": "off" })].map(|m| view(&t, &s, m)["nothing"].clone());
    // (no databases at all: only in a copy of the app without its own, so asked of the words)
    let empty = studio::find::nothing_words(false);
    c.check(
        "sources: with nothing to show, the list says why",
        none.iter().all(|w| w == "No matches. Try a different search or select All.")
            && v["nothing"].is_null()
            && empty == "No databases yet. Click Add a database.",
        &(&none, empty),
    );
    c.done();
}

#[test]
fn a_database_that_refused_a_download() {
    let mut c = testkit::checks();
    let (t, _) = studio("sources refused");
    load_lists(&t);
    let url = "https://squig.link/";
    let before = row(&view(&t, &settings(&t), json!({})), url);
    let entry = t.studio.lists.items().iter().find(|e| e.site_url == url && e.name == "Truthear Gate").cloned();
    let id = entry.map(|e| e.id).unwrap_or_default();
    let use_it = || ask(&t, "files_use", json!({ "src": "db", "id": id, "kind": "measurement" }));
    t.studio.lists.net().set_offline(false);
    // (the first try, with no internet, tells which addresses the entry's files are asked for)
    let _ = use_it();
    let asked = t.web.asked();
    for address in &asked {
        t.web.fails(address, net::Kind::Status(403), "HTTP Error 403: Forbidden");
    }
    let refused = use_it();
    t.studio.lists.net().set_offline(true);
    let after = row(&view(&t, &settings(&t), json!({})), url);
    let count = |r: &J| r["curves"].as_str().unwrap_or_default().to_owned();
    c.check(
        "website lists: Sources says “· from image” for the database that refused the download",
        !asked.is_empty()
            && refused.as_ref().is_ok_and(|a| a["list_only"]["id"] == json!(id))
            && !count(&before).is_empty()
            && !count(&before).contains("image")
            && count(&after) == format!("{} \u{b7} from image", count(&before)),
        &(asked, refused, before, after),
    );
    c.done();
}

#[test]
fn databases_you_added() {
    let mut c = testkit::checks();
    let (t, _) = studio("sources added");
    load_lists(&t);
    let s = settings(&t);
    let offline = view(&t, &s, json!({ "change": { "do": "add", "url": format!(" {MINE} ") } }));
    t.studio.lists.net().set_offline(false);
    let online = view(&t, &s, json!({ "change": { "do": "add", "url": MINE } }));
    t.studio.lists.net().set_offline(true);
    c.check(
        "sources: a database added says “Database added” offline, and “Database added. Loading list…” online",
        offline["said"] == "Database added"
            && online["said"] == "Database added. Loading list…"
            && offline["settings"]["databases"]["extra"] == json!([MINE])
            && row(&offline, MINE)["name"] == "example.squig.link",
        &(&offline["said"], &online["said"], row(&offline, MINE)),
    );
    let in_group: Vec<&J> = group_of(&offline, MINE).and_then(|g| g["rows"].as_array()).into_iter().flatten().collect();
    let in_group: Vec<&J> = in_group.into_iter().map(|r| &r["url"]).collect();
    let group_off = change(&t, &offline, json!({ "do": "turn", "urls": in_group, "on": false }));
    c.check(
        "sources: switching off a group with ones you added asks nothing, and they stay in the list, off",
        group_off["settings"]["databases"]["extra"] == json!([MINE])
            && group_off["settings"]["databases"]["extra_off"] == json!([MINE])
            && row(&group_off, MINE)["on"] == false,
        &group_off["settings"]["databases"],
    );

    let mine = ["https://first.example.org/", "https://second.example.org/", "https://third.example.org/"];
    let mut three = s.clone();
    three["databases"]["extra"] = json!(mine);
    // (saved before 1.7.17's Off mark: no "extra_off")
    three["databases"].as_object_mut().unwrap().remove("extra_off");
    let v = view(&t, &three, json!({}));
    let file = t.folder.join("data").join("eq").join("settings.json");
    base::files::write_json(&file, &base::pyjson::loads(&three.to_string()).unwrap(), None).unwrap();
    let read = ask(&t, "sources_view", json!({})).unwrap_or_default();
    let on = [&v, &read].map(|v| mine.map(|u| row(v, u)["on"] == true));
    c.check(
        "sources: settings from before the Off mark of added databases open the window",
        on == [[true; 3]; 2] && read["settings"]["databases"]["extra"] == json!(mine),
        &(&on, &read["settings"]["databases"]),
    );
    let off = change(&t, &v, json!({ "do": "turn", "urls": [mine[1]], "on": false }));
    let r = row(&off, mine[1]);
    c.check(
        "sources: unticking a database that you added only switches it off: it stays in the list, unticked, “off”",
        off["settings"]["databases"]["extra"] == json!(mine)
            && off["settings"]["databases"]["extra_off"] == json!([mine[1]])
            && r["on"] == false
            && r["curves"] == "off",
        &(&off["settings"]["databases"], &r),
    );
    let only_off = view(&t, &off["settings"], json!({ "show": "off" }));
    c.check(
        "sources: the Off list shows a database that you added and switched off",
        urls(&only_off) == [mine[1]] && row(&only_off, mine[1])["name"] == "second.example.org",
        &urls(&only_off),
    );
    let gone = change(&t, &off, json!({ "do": "remove", "url": mine[1] }));
    let undone = change(&t, &gone, gone["undo"].clone());
    let twice = change(&t, &undone, gone["undo"].clone());
    c.check(
        "sources: a database's ✕ removes it, with “Removed …” and Undo; Undo puts it back in its place, still off",
        gone["settings"]["databases"]["extra"] == json!([mine[0], mine[2]])
            && gone["settings"]["databases"]["extra_off"] == json!([])
            && gone["said"] == "Removed “second.example.org”"
            && undone["settings"]["databases"]["extra"] == json!(mine)
            && undone["settings"]["databases"]["extra_off"] == json!([mine[1]])
            && twice["settings"]["databases"] == undone["settings"]["databases"],
        &(&gone["said"], &gone["undo"], &undone["settings"]["databases"]),
    );
    let mut odd = s.clone();
    odd["databases"]["extra"] = json!(["file:///C:/Windows/System32/calc.exe", "\\\\attacker.example\\share\\x.exe"]);
    let v = view(&t, &odd, json!({}));
    c.check(
        "sources: an added address that is no web page has no row, and is never opened",
        !urls(&v).iter().any(|u| u.contains("calc.exe") || u.contains("attacker")) && t.shell.asked().is_empty(),
        &t.shell.asked(),
    );
    c.done();
}

#[test]
fn sources_puts_no_database_in_use() {
    let mut c = testkit::checks();
    let (t, _) = studio("sources reads only");
    load_lists(&t);
    let on = "https://other.example.org/";
    let mut s = settings(&t);
    s["databases"]["extra"] = json!([MINE, on]);
    s["databases"]["extra_off"] = json!([MINE]);
    // (only the ones a load of the lists put in use)
    let sites = || -> Vec<J> { t.studio.lists.added_sites().into_iter().map(|x| json!(x.url)).collect() };
    let v = view(&t, &s, json!({}));
    change(&t, &v, json!({ "do": "turn", "urls": [MINE, on], "on": false }));
    let seen = sites();
    let cfg = base::pyjson::loads(&s.to_string()).unwrap();
    t.studio.lists.refresh_now(&t.studio.lists.sites_for(&cfg), false);
    let after = view(&t, &s, json!({}));
    let loaded = sites();
    c.check(
        "sources: opening it, or a tick, puts no database that you added in use: one switched off isn't among the app's \
         databases afterwards, one that is on only once the lists have loaded it",
        seen.is_empty()
            && loaded == [json!(on)]
            && [&v, &after].iter().all(|v| row(v, MINE)["on"] == false && row(v, on)["on"] == true)
            && t.studio.lists.find_site(MINE).is_none(),
        &(seen, loaded, row(&after, MINE), row(&after, on)),
    );
    let state = t.ask("eq_state", json!({})).unwrap_or_default();
    let given: Vec<&str> =
        state["database_sites"].as_array().into_iter().flatten().filter_map(|x| x["url"].as_str()).collect();
    let known: Vec<String> = t.studio.lists.all_sites().into_iter().map(|x| x.url).collect();
    c.check(
        "state: the databases are the app's own and squig.link's, not the ones you added (Sources lists those itself), \
         as in 1.7.17",
        !given.is_empty() && given == known && !given.contains(&on) && row(&after, on)["on"] == true,
        &(given.len(), known.len(), given.contains(&on)),
    );
    c.done();
}

#[test]
fn an_address_twice_is_one_row() {
    let mut c = testkit::checks();
    let (t, _) = studio("sources twice");
    let mut s = settings(&t);
    s["databases"]["extra"] = json!([MINE, "https://example.squig.link", " https://EXAMPLE.squig.link// ", MINE]);
    let rows = |v: &J| urls(v).into_iter().filter(|u| u.to_lowercase().contains("example.squig")).count();
    let before = rows(&view(&t, &s, json!({})));
    let cfg = base::pyjson::loads(&s.to_string()).unwrap();
    t.studio.lists.refresh_now(&t.studio.lists.sites_for(&cfg), false);
    let v = view(&t, &s, json!({}));
    let added: Vec<&J> = groups(&v).iter().filter(|g| g["key"] == "added").map(|g| &g["line"]).collect();
    c.check(
        "sources: the same address twice (with or without its last “/”, in capitals) is one row, before the lists load \
         and after",
        before == 1 && rows(&v) == 1 && added == ["1 of 1 on"],
        &(before, rows(&v), added),
    );
    c.done();
}

#[test]
fn cells_while_the_lists_load_and_after_they_fail() {
    let mut c = testkit::checks();
    let (t, _) = studio("sources loading");
    let s = settings(&t);
    let all = |v: &J| -> Vec<J> {
        groups(v).iter().flat_map(|g| g["rows"].as_array().cloned().unwrap_or_default()).collect()
    };
    let one = all(&view(&t, &s, json!({}))).iter().find(|r| r["on"] == true).map(|r| r["url"].clone());
    let s = view(&t, &s, json!({ "change": { "do": "turn", "urls": [one], "on": false } }))["settings"].clone();
    let split = |v: &J| all(v).into_iter().partition::<Vec<J>, _>(|r| r["on"] == true);
    let unloaded = split(&view(&t, &s, json!({}))).0;
    t.web.hold();
    t.studio.lists.net().set_offline(false);
    ask(&t, "db_refresh", json!({ "settings": s, "force": true })).unwrap();
    let held = t.web.wait_for_waiting(1, testkit::seconds(10.0));
    let loading = view(&t, &s, json!({}));
    t.web.release();
    let ended = t.events.wait_for("lists", testkit::seconds(30.0), |p| p["loading"] == false);
    t.studio.lists.net().set_offline(true);
    let failed = view(&t, &s, json!({}));
    let (on, off) = split(&loading);
    c.check(
        "sources: while the lists load, a database that is on says “loading…”, one that is off says “off”, and the line \
         says “In progress…”; before any load its cell is empty",
        held.is_ok()
            && !on.is_empty()
            && on.iter().all(|r| r["curves"] == "loading…" && r["error"].is_null())
            && !off.is_empty()
            && off.iter().all(|r| r["curves"] == "off")
            && loading["db_line"] == "In progress…"
            && unloaded.iter().all(|r| r["curves"] == ""),
        &(held, on.first(), off.first(), &loading["db_line"], unloaded.first()),
    );
    let (on, off) = split(&failed);
    c.check(
        "sources: a database whose list couldn't be loaded says “failed to load”, with the reason for its tooltip; one \
         that is off says only “off”; the line then has its numbers",
        ended.is_some()
            && on.iter().all(|r| r["curves"] == "failed to load" && r["error"] == "no internet in the tests")
            && off.iter().all(|r| r["curves"] == "off" && r["error"].is_null())
            && failed["db_line"] == format!("{} on · {} curves", on.len(), find::commas(t.studio.lists.status().count)),
        &(ended, on.iter().find(|r| r["curves"] != "failed to load"), off.first(), &failed["db_line"]),
    );
    c.done();
}

#[test]
fn an_added_database_of_squig_link_s_list() {
    // (squig.link's list saved after the databases were last looked at: the settings hold one of it as added, which the
    // app doesn't list yet as its own)
    let mut c = testkit::checks();
    let (t, _) = studio("sources from squig.link");
    let before = view(&t, &settings(&t), json!({}));
    let file = &t.studio.lists.files().directory;
    let mut saved = base::files::read_json(file).unwrap();
    let url = "https://new.squig.link/";
    let new =
        base::pyjson::loads(&json!({ "name": "New one", "type": "IEMs", "group": "iem", "url": url }).to_string());
    let Value::Dict(d) = &mut saved else { panic!("squig.link's saved list") };
    let Some(Value::List(items)) = d.get_mut("items") else { panic!("its items") };
    items.push(new.unwrap());
    base::files::write_json(file, &saved, None).unwrap();
    let mut s = before["settings"].clone();
    s["databases"]["extra"] = json!([url]);
    s["databases"]["extra_off"] = json!([url]);
    let v = view(&t, &s, json!({}));
    let r = row(&v, url);
    let group = group_of(&v, url).cloned().unwrap_or_default();
    c.check(
        "sources: a database added from squig.link's list and switched off keeps its name and group from that list",
        r["name"] == "New one" && r["on"] == false && r["extra"] == true && group["key"] == "iem",
        &(&r, &group["key"]),
    );
    c.check(
        "sources: its type and rig are those of squig.link's list too",
        r["type"] == "IEM" && r["rig"] == "711",
        &(&r, &group["key"]),
    );
    let of_group: Vec<&J> = group["rows"].as_array().into_iter().flatten().map(|r| &r["url"]).collect();
    let on = change(&t, &v, json!({ "do": "turn", "urls": of_group, "on": true }));
    c.check(
        "sources: its group's tick box switches it on again",
        on["settings"]["databases"]["extra_off"] == json!([]) && row(&on, url)["on"] == true,
        &on["settings"]["databases"],
    );
    c.done();
}

#[test]
fn folders_to_search() {
    let mut c = testkit::checks();
    let (t, _) = studio("sources folders");
    let s = settings(&t);
    let empty = view(&t, &s, json!({}));
    let said = |v: &J| {
        v["folders_empty"]
            .as_str()
            .is_some_and(|w| w.starts_with("No folders added, so ") && w.ends_with(" are searched"))
    };
    c.check(
        "sources: an empty list of folders says that Downloads, Documents, Desktop and Music are searched",
        empty["folders"] == json!([]) && said(&empty),
        &empty["folders_empty"],
    );
    let one = change(&t, &empty, json!({ "do": "add_folder", "folder": "C:/Music" }));
    let two = change(&t, &one, json!({ "do": "add_folder", "folder": "D:\\Curves" }));
    let again = change(&t, &two, json!({ "do": "add_folder", "folder": "c:\\music\\" }));
    let folders = |v: &J| v["settings"]["library"]["folders"].clone();
    c.check(
        "sources: a folder chosen goes at the end of the list; one listed already is refused in its words",
        folders(&two) == json!(["C:\\Music", "D:\\Curves"])
            && two["refused"].is_null()
            && again["refused"] == "Folder already added"
            && folders(&again) == folders(&two),
        &(folders(&two), &again["refused"]),
    );
    // (the session's own home: USERPROFILE and "~" are its stand-in folder)
    let home = testkit::session().home.to_string_lossy().into_owned();
    let mut saved = s.clone();
    saved["library"]["folders"] = json!(["%UserProfile%\\Curves", "~\\Music"]);
    let saved = view(&t, &saved, json!({}));
    let already = ["curves", "MUSIC\\", "Other"]
        .map(|f| change(&t, &saved, json!({ "do": "add_folder", "folder": format!("{home}\\{f}") })));
    c.check(
        "sources: a folder listed already as %VAR% or ~ is refused in the same words, and the list keeps its paths as \
         saved",
        already[..2].iter().all(|v| v["refused"] == "Folder already added" && folders(v) == folders(&saved))
            && already[2]["refused"].is_null()
            && folders(&already[2]) == json!(["%UserProfile%\\Curves", "~\\Music", format!("{home}\\Other")])
            && saved["folders"][0]["path"] == "%UserProfile%\\Curves",
        &already.iter().map(|v| (folders(v), v["refused"].clone())).collect::<Vec<_>>(),
    );
    let percent = change(&t, &saved, json!({ "do": "remove_folder", "folder": "~\\Music" }));
    let starts = [&empty, &two, &saved, &percent].map(|v| v["folder_start"].clone());
    c.check(
        "sources: Windows' folder dialog starts at the last folder of the list, %VAR% and ~ made whole, or at your home \
         with none",
        starts == [json!(home), json!("D:\\Curves"), json!(format!("{home}\\Music")), json!(format!("{home}\\Curves"))],
        &starts,
    );
    let cancelled = ["", " "].map(|w| change(&t, &two, json!({ "do": "add_folder", "folder": w })));
    c.check(
        "sources: Windows' folder dialog closed with no folder chosen changes nothing and says nothing",
        cancelled.iter().all(|v| folders(v) == folders(&two) && v["refused"].is_null() && v["said"].is_null()),
        &cancelled.iter().map(|v| (folders(v), v["refused"].clone())).collect::<Vec<_>>(),
    );
    let gone = change(&t, &two, json!({ "do": "remove_folder", "folder": "C:\\Music" }));
    let undone = change(&t, &gone, gone["undo"].clone());
    let none = change(&t, &gone, json!({ "do": "remove_folder", "folder": "D:\\Curves" }));
    c.check(
        "sources: a folder's ✕ removes it, with “Removed …” and Undo; Undo puts it back in its place; with none left, the \
         list says what is searched",
        folders(&gone) == json!(["D:\\Curves"])
            && gone["said"] == "Removed “Music”"
            && folders(&undone) == json!(["C:\\Music", "D:\\Curves"])
            && folders(&none) == json!([])
            && said(&none),
        &(&gone["said"], folders(&undone), folders(&none)),
    );
    let mut twice = s.clone();
    twice["library"]["folders"] = json!(["C:\\Music", "D:\\Curves", "C:\\Music"]);
    let removed = view(&t, &twice, json!({ "change": { "do": "remove_folder", "folder": "C:\\Music" } }));
    let undone = change(&t, &removed, removed["undo"].clone());
    c.check(
        "sources: Undo puts back a folder that the list had twice, in its place",
        folders(&removed) == json!(["D:\\Curves", "C:\\Music"])
            && folders(&undone) == json!(["C:\\Music", "D:\\Curves", "C:\\Music"]),
        &(folders(&removed), folders(&undone)),
    );
    let measurements = t.folder.join("Measurements");
    let path = measurements.to_string_lossy().into_owned();
    let mut counted = s.clone();
    counted["library"]["folders"] = json!([path, format!("{path} 2")]);
    t.studio.library.scan(std::slice::from_ref(&path));
    let files = std::fs::read_dir(&measurements).unwrap().count();
    let v = view(&t, &counted, json!({}));
    c.check(
        "sources: each folder has the number of curve files that This PC's search found in it",
        files > 0
            && v["folders"] == json!([{ "path": path, "curves": files }, { "path": format!("{path} 2"), "curves": 0 }]),
        &(&v["folders"], files),
    );
    c.done();
}

#[test]
fn this_pc_s_gray_line() {
    let mut c = testkit::checks();
    let st = |scanning: bool, found: u64, cloud: u64, folders: &[&str], error: &str| {
        studio::find::search_line(&LibraryStatus {
            scanning,
            seen: 0,
            found,
            cloud,
            folders: folders.iter().map(|f| (*f).to_owned()).collect(),
            finished: None,
            error: error.to_owned(),
            count: 0,
            app_changes: 0,
            changes: 0,
        })
    };
    let said = [
        st(true, 1, 0, &[], ""),
        st(true, 2, 0, &[], ""),
        st(false, 1, 1, &["C:\\Music"], ""),
        st(false, 3, 2, &["C:\\Music"], ""),
    ];
    c.check(
        "sources: This PC's gray line says “1 curve file” and “1 cloud-only OneDrive file” for one, the plural for more",
        said == [
            "Searching… 1 curve file",
            "Searching… 2 curve files",
            "1 curve file in Music (1 cloud-only OneDrive file skipped; download to include)",
            "3 curve files in Music (2 cloud-only OneDrive files skipped; download to include)",
        ],
        &said,
    );
    let errors = [st(false, 0, 0, &[], "no answer"), st(false, 4, 0, &["C:\\Music"], "no answer")];
    c.check(
        "sources: This PC's gray line says a search that failed, or one interrupted, with its reason",
        errors == ["Search failed: no answer", "Search interrupted: no answer"],
        &errors,
    );
    c.done();
}
