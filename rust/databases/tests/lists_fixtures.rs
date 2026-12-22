//! The online lists against what the Python app does today (tests/fixtures/lists.json, recorded by
//! rust/tools/record_databases_fixtures.py from a copy of python-final, with hand-made saved answers in place of the
//! internet): graph sites' configs and lists, phone-book entries, JavaScript read as the app reads it, AutoEq's tree,
//! squig.link's list, the databases the app knows and the ones you add, device types, entry ids (TS-T34), the lists
//! file read and written, json.loads' words, the list-only marks and links, and whole refreshes of the tests' lists.
//! Words, ids, addresses and files exactly; numbers by value.

mod lists_kit;

use std::path::Path;

use base::pyjson::{self, Dict, Style, Value};
use databases::{
    Entry, assign_ids, bracketed, clean_targets, entry_base, entry_link, folder_name, graph_config, js_literal_to_json,
    json_loads, load_cache, name_form, norm_url, phone_variants, read_autoeq, read_graph_site, save_cache, site_form,
    strip_comments,
};
use lists_kit::*;
use testkit::{checks, session};

fn fx() -> &'static Value {
    testkit::fixture(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures").join("lists.json"))
}

fn part(name: &str) -> &'static Value {
    fx().get(name).unwrap_or_else(|| panic!("the fixture has no {name}"))
}

fn rows(name: &str) -> &'static [Value] {
    part(name).as_list().unwrap_or_else(|| panic!("{name} is no list"))
}

fn s(v: &Value) -> &str {
    v.as_str().expect("a text in the fixture")
}

/// The recorded answer: Ok(value) or Err(the words the app showed).
fn want(v: &Value) -> Result<&Value, String> {
    match shown(v) {
        Some(words) => Err(words),
        None => Ok(v),
    }
}

fn text(v: &Value) -> String {
    pyjson::dumps(v, &Style { ensure_ascii: false, ..Style::COMPACT })
}

fn lists(name: &str) -> TestLists {
    let t = TestLists::new(&session().folder(name));
    t.serve(part("saved"));
    t
}

#[test]
fn graph_sites_read_as_today() {
    let mut c = checks();
    let t = lists("graph sites");
    let mut wrong = Vec::new();
    for row in rows("configs") {
        let r = row.as_list().unwrap();
        let got = graph_config(t.lists.net(), s(&r[0])).map_err(|e| e.0);
        match (&got, want(&r[1])) {
            (Ok(g), Ok(w)) if same(g, w) && text(g) == text(w) => {}
            (Err(g), Err(w)) if *g == w => {}
            (g, w) => wrong.push(format!("{}: {g:?} / {w:?}", s(&r[0]))),
        }
    }
    c.check(
        "lists: each saved graph site's settings read as the app reads them today (a moved page followed, comments \
         out, modernGraphTool, the page without a graph and the failures in their words)",
        wrong.is_empty(),
        &wrong,
    );
    let mut wrong = Vec::new();
    let mut fixed = Vec::new();
    let mut unlinked: Option<Value> = None;
    for row in rows("graph lists") {
        let site = lists_kit::site_of(row.get("site").unwrap());
        let got =
            read_graph_site(t.lists.net(), &site).map(|(items, conf)| Value::List(vec![Value::List(items), conf]));
        match (&got.map_err(|e| e.0), want(row.get("got").unwrap())) {
            (Ok(g), Ok(w)) if text(g) == text(w) => unlinked = Some(g.clone()),
            (Err(g), Err(w)) if *g == w => {}
            // (a fault of 1.7.17 this app doesn't have: a list-only database whose config names a target with an
            // escaped emoji failed whole, its share link unable to quote half a character; here the pair is one
            // character, and the list is the one without links, each entry with its link)
            (Ok(g), Err(w)) if w.contains("surrogates not allowed") => {
                let same_but_links = unlinked.as_ref().is_some_and(|u| {
                    let strip = |v: &Value| -> Vec<String> {
                        v.as_list().unwrap()[0]
                            .as_list()
                            .unwrap()
                            .iter()
                            .map(|it| {
                                let mut d = it.as_dict().unwrap().clone();
                                d.shift_remove("link");
                                text(&Value::Dict(d))
                            })
                            .collect()
                    };
                    strip(g) == strip(u)
                        && g.as_list().unwrap()[0].as_list().unwrap().iter().all(|it| it.get("link").is_some())
                });
                fixed.push((site.url.clone(), same_but_links));
            }
            (g, w) => wrong.push(format!("{} {}: {g:?} / {w:?}", site.url, site.browse)),
        }
    }
    c.check(
        "lists: each saved graph site's list as the app makes it today: its entries in order, each part in its \
         place, the links of a list-only one, and the words of a list that fails",
        wrong.is_empty() && fixed == [("https://crin.test/".to_owned(), true)],
        &(wrong, fixed),
    );
    let mut wrong = Vec::new();
    for row in rows("phone variants") {
        let r = row.as_list().unwrap();
        let got = phone_variants(&r[0])
            .map(|v| Value::List(v.into_iter().map(|(n, rf)| Value::List(vec![Value::Str(n), rf])).collect()));
        match (&got.map_err(|e| e.0), want(&r[1])) {
            (Ok(g), Ok(w)) if text(g) == text(w) => {}
            (Err(g), Err(w)) if *g == w => {}
            (g, w) => wrong.push(format!("{}: {g:?} / {w:?}", text(&r[0]))),
        }
    }
    c.check(
        "lists: phone-book entries of every recorded form (own samples, suffixes, prefixes, seating sets, variants, \
         values of other types) as the app reads them, and Python's words where it stopped",
        wrong.is_empty(),
        &wrong,
    );
}

#[test]
fn javascript_and_json_read_as_today() {
    let mut c = checks();
    let mut wrong = Vec::new();
    for row in rows("js") {
        let r = row.as_list().unwrap();
        let got = js_literal_to_json(s(&r[0]));
        if want(&r[1]).map(|w| s(w).to_owned()) != Ok(got.clone()) {
            wrong.push(format!("{:?} -> {got:?}", s(&r[0])));
        }
        match (json_loads(&got), want(&r[2])) {
            (Ok(g), Ok(w)) if text(&g) == text(w) => {}
            (Err(g), Err(w)) if g.0 == w => {}
            (g, w) => wrong.push(format!("{:?} read: {g:?} / {w:?}", s(&r[0]))),
        }
    }
    for row in rows("strip") {
        let r = row.as_list().unwrap();
        if strip_comments(s(&r[0])) != s(&r[1]) {
            wrong.push(format!("strip {:?} -> {:?}", s(&r[0]), strip_comments(s(&r[0]))));
        }
    }
    for row in rows("bracketed") {
        let r = row.as_list().unwrap();
        let got = bracketed(s(&r[0]), r[1].as_i64().unwrap() as usize).map(str::to_owned).map_err(|e| e.0);
        let w = want(&r[2]).map(|v| s(v).to_owned());
        if got != w {
            wrong.push(format!("bracketed {:?}: {got:?} / {w:?}", s(&r[0])));
        }
    }
    for row in rows("clean targets") {
        let r = row.as_list().unwrap();
        if text(&clean_targets(&r[0])) != text(&r[1]) {
            wrong.push(format!("targets {}", text(&r[0])));
        }
    }
    c.check(
        "lists: a config's JavaScript read as the app reads it: literals made JSON (bare keys, quotes, escapes, \
         comments, commas before a bracket), comments taken out, brackets matched, target groups cleaned",
        wrong.is_empty(),
        &wrong,
    );
    let mut wrong = Vec::new();
    for row in rows("json errors") {
        let r = row.as_list().unwrap();
        match (json_loads(s(&r[0])), want(&r[1])) {
            (Ok(g), Ok(w)) if text(&g) == text(w) => {}
            (Err(g), Err(w)) if g.0 == w => {}
            (g, w) => wrong.push(format!("{:?}: {g:?} / {w:?}", base::words::cut(s(&r[0]), 30))),
        }
    }
    let deep = json_loads(&"[".repeat(100_000)).err().map(|e| e.0);
    c.check(
        "lists: a site's JSON read as json.loads reads it, its errors in Python's words with their line, column and \
         character (nesting too deep for the app is Python's RecursionError)",
        wrong.is_empty() && deep.as_deref().is_some_and(|d| d.starts_with("RecursionError: ")),
        &(wrong, deep),
    );
}

#[test]
fn autoeq_read_as_today() {
    let mut c = checks();
    let mut wrong = Vec::new();
    for case in rows("autoeq") {
        let t = TestLists::new(&session().folder("autoeq"));
        for (url, answer) in case.get("saved").and_then(Value::as_dict).into_iter().flatten() {
            t.stand_in.page(url, s(answer));
        }
        let got = read_autoeq(t.lists.net()).map(|(items, conf)| Value::List(vec![Value::List(items), conf]));
        match (&got.map_err(|e| e.0), want(case.get("got").unwrap())) {
            (Ok(g), Ok(w)) if text(g) == text(w) => {}
            (Err(g), Err(w)) if *g == w => {}
            (g, w) => wrong.push(format!("{}: {g:?} / {w:?}", s(case.get("name").unwrap()))),
        }
    }
    c.check(
        "lists: AutoEq's list from GitHub's file tree as the app makes it (a cut answer walked a folder at a time, \
         paths that leave the folder left out), and an answer of another form failing that list in Python's words",
        wrong.is_empty() && rows("autoeq").len() >= 15,
        &wrong,
    );
}

#[test]
fn squiglinks_list_as_today() {
    let mut c = checks();
    let mut wrong = Vec::new();
    for case in rows("directory") {
        let t = TestLists::new(&session().folder("squig.link's list"));
        lists_kit::serve_one(&t.stand_in, databases::DIRECTORY_URL, case.get("answer").unwrap());
        let got = t.lists.directory(true);
        let got_value = pyjson::to_value(&got).unwrap();
        let saved = t.read("squigsites.json");
        let asked_before = t.stand_in.asked().len();
        let again = t.lists.directory(false);
        let asked_again = t.stand_in.asked().len() > asked_before;
        let failed = case.get("failed").and_then(Value::as_f64).unwrap_or(0.0);
        let expect_again = failed == 0.0 && case.get("saved").is_some_and(Value::is_null);
        let ok = want(case.get("got").unwrap()).is_ok_and(|w| text(&got_value) == text(w))
            && saved.as_deref() == case.get("saved").and_then(Value::as_str)
            && asked_again == expect_again
            && again.len() == if saved.is_some() { got.len() } else { 0 };
        if !ok {
            wrong.push(format!(
                "{}: {} / saved {saved:?} / asked again {asked_again}",
                s(case.get("name").unwrap()),
                text(&got_value)
            ));
        }
    }
    c.check(
        "lists: squig.link's list read as the app reads it (each database of a site, its address by the site's kind, \
         web addresses only, entries of another form left out), saved as 1.7.17 saves it, and a failed try not \
         repeated at once (offline is no failed try)",
        wrong.is_empty(),
        &wrong,
    );
}

/// Lists with the tests' squig.link list in their folder.
fn with_squig(name: &str) -> TestLists {
    let t = lists(name);
    t.write("squigsites.json", s(part("tests squigsites")));
    t
}

#[test]
fn the_databases_as_today() {
    let mut c = checks();
    let t = with_squig("the databases");
    let known: Vec<Value> = databases::known_sites().iter().map(site_value).collect();
    let all: Vec<Value> = t.lists.all_sites().iter().map(site_value).collect();
    let want_known: Vec<Value> = rows("known sites").iter().map(site_dict_value).collect();
    let want_all: Vec<Value> = rows("all sites").iter().map(site_dict_value).collect();
    let groups: Vec<Value> =
        databases::GROUPS.iter().map(|(k, w)| Value::List(vec![Value::from(*k), Value::from(*w)])).collect();
    let saved = pyjson::to_value(&t.lists.saved_directory()).unwrap();
    c.check(
        "lists: the databases the app knows, then squig.link's (the tests' list), each with its name, short name, \
         group, rig and marks; the groups in Sources' order",
        known == want_known
            && all == want_all
            && Value::List(groups) == *part("groups")
            && text(&saved) == text(part("directory saved")),
        &(all.len(), want_all.len()),
    );
    let mut wrong = Vec::new();
    let mut twice = Vec::new();
    for row in rows("sites for") {
        let r = row.as_list().unwrap();
        let fresh = with_squig("sites for");
        let got: Vec<Value> = fresh.lists.sites_for(&r[0]).iter().map(site_value).collect();
        let mut w: Vec<Value> = r[1].as_list().unwrap().iter().map(site_dict_value).collect();
        // (an address the settings hold twice is one database here; 1.7.17 gave it twice, as recorded)
        let mut seen: Vec<Value> = Vec::new();
        w.retain(|site| {
            let new = !seen.contains(site);
            if new {
                seen.push(site.clone())
            } else {
                twice.push(text(site))
            }
            new
        });
        if got != w {
            wrong.push(format!("{}: {} sites, not {}", text(&r[0]), got.len(), w.len()));
        }
    }
    c.check(
        "lists: the databases a Make an EQ's settings use: those on, then each web address added (not one switched \
         off, not one the app knows)",
        wrong.is_empty() && twice.len() == 1 && twice[0].contains("https://on.example.org/"),
        &(wrong, twice),
    );
    // (in the recorder's order: added databases first, then names, then lookups, on the same lists)
    let mut wrong = Vec::new();
    for row in rows("added") {
        let r = row.as_list().unwrap();
        let got = site_value(&t.lists.added_site(s(&r[0])));
        if got != site_dict_value(&r[1]) {
            wrong.push(format!("{}: {}", s(&r[0]), text(&got)));
        }
    }
    let urls: Vec<String> = rows("added").iter().map(|r| s(&r.as_list().unwrap()[0]).to_owned()).collect();
    let mut asked = urls.clone();
    asked.push(urls[0].clone());
    let names: Dict =
        t.lists.added_names(&asked).into_iter().map(|(u, n)| (u, pyjson::to_value(&n).unwrap())).collect();
    if text(&Value::Dict(names.clone())) != text(part("added names")) {
        wrong.push(format!("names {}", text(&Value::Dict(names))));
    }
    for row in rows("find") {
        let r = row.as_list().unwrap();
        let got = t.lists.find_site(s(&r[0])).map(|x| x.name);
        if got.as_deref() != r[1].as_str() {
            wrong.push(format!("find {}: {got:?}", s(&r[0])));
        }
    }
    for row in rows("norm") {
        let r = row.as_list().unwrap();
        if norm_url(s(&r[0])) != s(&r[1]) {
            wrong.push(format!("norm {:?}", s(&r[0])));
        }
    }
    for row in rows("folders") {
        let r = row.as_list().unwrap();
        if folder_name(s(&r[0]), r[1].as_i64().unwrap() as usize) != s(&r[2]) {
            wrong.push(format!("folder {:?}", s(&r[0])));
        }
    }
    c.check(
        "lists: a database you add named and grouped from squig.link's list or by its address, Sources' names of \
         added ones, a database found by its address in any case, addresses compared as the app compares them, and \
         the downloads folder's name of a database",
        wrong.is_empty(),
        &wrong,
    );
}

#[test]
fn device_types_as_today() {
    let mut c = checks();
    let mut wrong = Vec::new();
    for row in rows("names") {
        let r = row.as_list().unwrap();
        if name_form(s(&r[0])) != s(&r[1]) {
            wrong.push(format!("name {:?}: {}", s(&r[0]), name_form(s(&r[0]))));
        }
    }
    for row in rows("site forms") {
        let r = row.as_list().unwrap();
        let site = lists_kit::site_of(&r[0]);
        if site_form(&site) != s(&r[1]) {
            wrong.push(format!("site {}: {}", site.name, site_form(&site)));
        }
    }
    let t = with_squig("device types");
    let bare = lists("device types without squig.link's list");
    for (name, which) in [("item forms", &t), ("item forms without squig.link's list", &bare)] {
        for row in rows(name) {
            let r = row.as_list().unwrap();
            let e = entry_of(&r[0]);
            if which.lists.item_form(&e) != s(&r[1]) {
                wrong.push(format!("{name} {}: {}", e.name, which.lists.item_form(&e)));
            }
        }
    }
    c.check(
        "lists: device types as the app tells them: from a name's words (whole words, any case as Python's), a \
         database's group, name or address, and an entry's AutoEq folder, with and without squig.link's saved list",
        wrong.is_empty(),
        &wrong,
    );
}

#[test]
fn entry_ids_as_today() {
    let mut c = checks();
    // (TS-T34: an id is sha1 of Python's JSON text; written otherwise, Use buttons, saved records and the list-only
    // marks would no longer match)
    let wrong: Vec<String> = rows("ids")
        .iter()
        .filter_map(|row| {
            let r = row.as_list().unwrap();
            let got = entry_base(s(&r[0]), &r[1]);
            (got != s(&r[2])).then(|| format!("{}: {got}", text(&r[1])))
        })
        .collect();
    let given = rows("assigned")[0].as_list().unwrap();
    let after = rows("assigned")[1].as_list().unwrap();
    let mut entries: Vec<Entry> = given.iter().map(entry_of).collect();
    assign_ids(&mut entries);
    let got: Vec<(String, bool)> = entries.iter().map(|e| (e.id.clone(), e.dup)).collect();
    let w: Vec<(String, bool)> = after
        .iter()
        .map(|e| (s(e.get("id").unwrap()).to_owned(), e.get("dup").and_then(Value::as_bool).unwrap_or(false)))
        .collect();
    c.check(
        "lists: each entry's id is 1.7.17's (sha1 of Python's JSON text of its database, kind, name and ref, names \
         outside ASCII included); a first part met twice gets \"-2\", and entries of one name in one database are told \
         apart",
        wrong.is_empty() && got == w,
        &(wrong, got, w),
    );
}

#[test]
fn the_lists_file_as_today() {
    let mut c = checks();
    let folder = session().folder("the lists file");
    let path = folder.join("databases.json");
    let mut wrong = Vec::new();
    for row in rows("cache loads") {
        let r = row.as_list().unwrap();
        base::files::write_atomic(&path, s(&r[0]).as_bytes()).unwrap();
        let got = Value::Dict(load_cache(&path));
        if !same(&got, &r[1]) || text(&got) != text(&r[1]) {
            wrong.push(format!("{:?}: {}", base::words::cut(s(&r[0]), 60), base::words::cut(&text(&got), 200)));
        }
    }
    for row in rows("cache saves") {
        let r = row.as_list().unwrap();
        let cache: Dict = r[0].as_dict().cloned().unwrap();
        save_cache(&path, &cache).unwrap();
        let written = String::from_utf8(std::fs::read(&path).unwrap()).unwrap();
        if written != s(&r[1]) {
            wrong.push(format!("saved {written:?}"));
        }
    }
    c.check(
        "lists: the lists file read as the app reads it (its usable lists only, each entry's parts of their type, \
         text after the object ignored) and written as the same text 1.7.17 writes",
        wrong.is_empty(),
        &wrong,
    );
}

#[test]
fn the_list_only_marks_and_links_as_today() {
    let mut c = checks();
    let t = lists("marks");
    let mut wrong = Vec::new();
    for row in rows("marks read") {
        let r = row.as_list().unwrap();
        t.write("list_only.json", s(&r[0]));
        let got = Value::Dict(t.lists.load_refusals());
        if text(&got) != text(&r[1]) {
            wrong.push(format!("read {:?}: {}", s(&r[0]), text(&got)));
        }
    }
    let site = databases::Site::new("P", "P", "https://precog.squig.link/");
    for row in rows("list only") {
        let r = row.as_list().unwrap();
        let at = r[1].as_f64().unwrap();
        t.write(
            "list_only.json",
            &format!("{{\"sites\": {{\"https://precog.squig.link\": {}}}}}", pyjson::float_repr(at)),
        );
        t.lists.load_refusals();
        let autoeq = databases::Site { autoeq: true, ..site.clone() };
        let browse = databases::Site { browse: true, url: "https://other.test/".into(), ..site.clone() };
        let got = [t.lists.list_only(&site), t.lists.list_only(&autoeq), t.lists.list_only(&browse)];
        let w = [r[2].as_bool().unwrap(), r[3].as_bool().unwrap(), r[4].as_bool().unwrap()];
        if got != w {
            wrong.push(format!("{}: {got:?}", s(&r[0])));
        }
    }
    c.check(
        "list only: a refusal keeps a database list only for 7 days, a mark dated in the future isn't valid, AutoEq \
         never is, a database the app marks always is; the marks file read as the app reads it",
        wrong.is_empty(),
        &wrong,
    );
    let fresh = lists("keeping marks");
    let mut wrong = Vec::new();
    let steps = rows("keep refusal");
    let calls: [(&str, bool); 4] = [
        ("https://a.test/", true),
        ("https://C.TEST/ ", true),
        ("https://b.test/", false),
        ("https://never.test/", false),
    ];
    for (step, (url, on)) in steps.iter().zip(calls) {
        let r = step.as_list().unwrap();
        if let Some(other) = r[1].as_str() {
            fresh.write("list_only.json", other);
        }
        fresh.lists.keep_refusal(url, on);
        let file = fresh.read("list_only.json");
        let memory = Value::Dict(fresh.lists.refusals());
        if file.as_deref() != r[2].as_str() || text(&memory) != text(&r[3]) {
            wrong.push(format!("{}: {file:?} {}", s(&r[0]), text(&memory)));
        }
    }
    c.check(
        "list only: a refusal kept with its time; marks another process kept meanwhile stay (a mark in both: the \
         later); one taken away is written without it; one that wasn't there writes nothing",
        wrong.is_empty(),
        &wrong,
    );
    let wrong: Vec<String> = rows("links")
        .iter()
        .filter_map(|row| {
            let r = row.as_list().unwrap();
            let file = r[1].get("ref").and_then(|x| x.get("file")).and_then(Value::as_str);
            let conf = (!r[2].is_null()).then_some(&r[2]);
            let got = entry_link(s(&r[0]), file, conf);
            (got != s(&r[3])).then(|| format!("{file:?}: {got}"))
        })
        .collect();
    c.check(
        "list only: an entry's link is its graph tool's share link (\"_\" for spaces, quoted, \"&share=\" after a \
         query), or the database's page for modernGraphTool and a name with a comma",
        wrong.is_empty(),
        &wrong,
    );
}

#[test]
fn whole_refreshes_as_today() {
    let mut c = checks();
    let mut wrong = Vec::new();
    for case in rows("refreshes") {
        let name = s(case.get("name").unwrap());
        let t = with_squig("a refresh");
        let before = s(case.get("cache before").unwrap());
        t.write("databases.json", before);
        if let Some(marks) = case.get("marks").filter(|m| !m.is_null()) {
            t.write("list_only.json", &text(marks));
        }
        let sites: Vec<databases::Site> =
            case.get("sites").and_then(Value::as_list).unwrap().iter().map(lists_kit::site_of).collect();
        t.lists.refresh_now(&sites, case.get("force").and_then(Value::as_bool).unwrap());
        let status = status_value(&t.lists.status());
        let items: Vec<Value> = t.lists.items().iter().map(entry_value).collect();
        let after = t.read("databases.json");
        let want_after = case.get("cache after").and_then(Value::as_str).unwrap_or(before);
        let confs: Dict =
            sites.iter().filter_map(|site| t.lists.conf(&site.url).map(|cf| (site.url.clone(), cf))).collect();
        let want_confs: Dict = case
            .get("confs")
            .and_then(Value::as_dict)
            .into_iter()
            .flatten()
            .filter(|(u, _)| sites.iter().any(|site| site.url == **u))
            .map(|(u, cf)| (u.clone(), cf.clone()))
            .collect();
        let items_ok = items.len() == case.get("items").and_then(Value::as_list).unwrap().len()
            && items.iter().zip(case.get("items").and_then(Value::as_list).unwrap()).all(|(g, w)| same(g, w));
        if !same(&status, case.get("status").unwrap()) {
            wrong.push(format!("{name}: status {}", text(&status)));
        }
        if !items_ok {
            let first = items
                .iter()
                .zip(case.get("items").and_then(Value::as_list).unwrap())
                .find(|(g, w)| !same(g, w))
                .map(|(g, w)| format!("{} / {}", text(g), text(w)));
            wrong.push(format!("{name}: {} entries; first different: {first:?}", items.len()));
        }
        if after.as_deref() != Some(want_after) {
            wrong.push(format!("{name}: the lists file differs"));
        }
        if !same(&Value::Dict(confs), &Value::Dict(want_confs)) {
            wrong.push(format!("{name}: confs differ"));
        }
    }
    c.check(
        "lists: whole refreshes of the tests' lists as 1.7.17 makes them: recent lists read and ids worked out once, \
         forced ones fetched (a failure keeps the older list, with its words), lists older than 3 days or of an older \
         version fetched again, list-only databases' links and targets, refusal marks (a recent one, an old one, one \
         in the future), a database twice; the status, every entry and its id, and the lists file's text",
        wrong.is_empty(),
        &wrong,
    );
    let case = part("learned refusal");
    let t = with_squig("a refusal learned");
    t.write("databases.json", s(case.get("cache before").unwrap()));
    let sites: Vec<databases::Site> =
        case.get("sites").and_then(Value::as_list).unwrap().iter().map(lists_kit::site_of).collect();
    t.lists.refresh_now(&sites, false);
    t.lists.learn_refusal(s(case.get("site").unwrap()));
    let status = status_value(&t.lists.status());
    let items: Vec<Value> = t.lists.items().iter().map(entry_value).collect();
    let want_items = case.get("items").and_then(Value::as_list).unwrap();
    c.check(
        "list only: a refusal learned while the lists are in use gives that database's entries their links at once, \
         its graph tool's targets too, and its line says list only; the mark is kept in the file",
        same(&status, case.get("status").unwrap())
            && items.len() == want_items.len()
            && items.iter().zip(want_items).all(|(g, w)| same(g, w))
            && t.read("list_only.json").as_deref() == case.get("marks").and_then(Value::as_str),
        &(text(&status), items.len(), want_items.len()),
    );
}
