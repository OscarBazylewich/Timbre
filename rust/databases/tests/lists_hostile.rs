//! What the online databases send, broken or hostile, for their lists (tests\eq\test_downloads_hostile.py's list
//! parts, test_more_inputs_hostile.py's AutoEq parts and test_files_survive.py's lists parts, ported): a site's text
//! can't freeze the app, a phone book's long prefix and a fault of the code while one list is read stop no other list,
//! fields of the wrong type and huge counts are left out or capped, squig.link's list and the
//! lists' file keep their good entries, a long squig.link list is indexed at once, a site on a local network address
//! is refused, AutoEq's answers of another
//! form and its names that try to leave its folder; the lists' files through a power cut and damaged. Nothing is
//! downloaded. (The web client's own checks of the same file, only web addresses and a slow site, are net's; the
//! downloads' checks are the downloads unit's.)

mod lists_kit;

use std::sync::Arc;
use std::time::Instant;

use base::pyjson::{self, Value};
use databases::{
    LIST_VERSION, ListFiles, Lists, MAX_CHANNELS, MAX_SAMPLES, Site, graph_config, load_cache, read_autoeq,
    read_graph_site,
};
use lists_kit::*;
use net::{Net, StandIn};
use testkit::{checks, saved_under_cut, session};

fn v(json: &str) -> Value {
    pyjson::loads(json).expect("JSON")
}

#[test]
fn test_a_sites_text_cant_freeze_the_app() {
    let mut c = checks();
    // (patterns that read on to the end from each repeated opening: 2.8 s for 72 KB of "targets=[", and the window
    // waited. Each reading takes one scan)
    let n = 60_000;
    let t = TestLists::new(&session().folder("freeze"));
    t.stand_in.page("https://a.test/", &format!("{}<script src=\"config.js\"></script>", "<script ".repeat(n)));
    t.stand_in.page(
        "https://a.test/config.js",
        &format!("DIR = \"data/\"; {}{}", "targets=[".repeat(n), " default_channels=[".repeat(n)),
    );
    t.stand_in.page("https://m.test/", &format!("{}<p>no graph", "<meta ".repeat(n)));
    let mut took = Vec::new();
    for url in ["https://a.test/", "https://m.test/"] {
        let started = Instant::now();
        let _ = graph_config(t.lists.net(), url);
        took.push((url, started.elapsed()));
    }
    // (the limit longer on a busy PC, as the suite's other timings; the old patterns took more than 10 minutes)
    c.check(
        "downloads: a page and a config of 60,000 repeated openings are read in under 2 s each (more on a busy PC)",
        took.iter().all(|(_, d)| *d < testkit::seconds(2.0)),
        &took,
    );
}

#[test]
fn a_phone_books_long_prefix_is_read_and_every_list_loads() {
    let mut c = checks();
    // (an entry's "prefix" was taken off its files' names by a pattern made from it, and a prefix of 200,000
    // characters passed the patterns' size limit: the reading stopped the whole refresh, and every database lost its
    // new list. 1.7.17 read it, and both lists loaded)
    let t = TestLists::new(&session().folder("long prefix"));
    let news = listen(&t);
    let p = "a".repeat(200_000);
    graph_site(
        &t.stand_in,
        "https://hostile.test/",
        &format!(r#"[{{"name": "B", "phones": [{{"name": "X", "file": ["{p} one", "two"], "prefix": "{p}"}}]}}]"#),
    );
    graph_site(&t.stand_in, "https://good.test/", r#"[{"name": "G", "phones": ["One", "Two"]}]"#);
    let began = t.lists.start_refresh(&only_added(&["https://hostile.test/", "https://good.test/"]), true);
    let ended = wait_for(&t, &news, testkit::seconds(10.0), || true);
    let st = t.lists.status();
    let mut names: Vec<String> = t.lists.items().iter().map(|e| e.name.clone()).collect();
    names.sort();
    c.check(
        "lists: a phone book's prefix of 200,000 characters is taken off its files' names, and every database's list \
         loads",
        began
            && ended
            && names == ["B X one", "B X two", "G One", "G Two"]
            && st.sites.iter().map(|s| (s.url.as_str(), s.error.is_none())).collect::<Vec<_>>()
                == [("https://hostile.test/", true), ("https://good.test/", true)],
        &(st, names),
    );
}

/// The stand-in's answers, but a fault of the code (a panic) while one address is fetched.
struct FaultAt {
    stand_in: Arc<StandIn>,
    url: &'static str,
}

impl net::Fetch for FaultAt {
    fn get(&self, url: &str, limits: &net::Limits, user_agent: &str) -> Result<net::Page, net::NetError> {
        if url == self.url {
            panic!("a fault of the code");
        }
        net::Fetch::get(&*self.stand_in, url, limits, user_agent)
    }
}

#[test]
fn a_fault_reading_one_list_keeps_the_others() {
    let mut c = checks();
    // (a fault of the code while one database's answer was read stopped the whole refresh: every database lost its
    // new list, and Sources had one line, "all". 1.7.17 caught any error of one database: that one kept its older
    // list, with its error in its line, and the others loaded)
    let folder = session().folder("fault in one list");
    let stand_in = Arc::new(StandIn::new());
    graph_site(&stand_in, "https://good.test/", r#"[{"name": "G", "phones": ["One"]}]"#);
    let net = Net::with_fetcher("2.0.0", Arc::new(FaultAt { stand_in, url: "https://bad.test/" }));
    net.set_offline(false);
    let lists = Lists::new(ListFiles::in_folder(&folder), net, TestClock::at(FIXED_TIME));
    let older = format!(
        r#"{{"https://bad.test/": {{"time": {}, "v": {LIST_VERSION}, "conf": {{}},
            "items": [{{"kind": "measurement", "name": "Older", "sub": "B", "tag": "Bad", "ref": {{"file": "Older"}}}}]}}}}"#,
        pyjson::float_repr(FIXED_TIME - 60.0)
    );
    base::files::write_atomic(&folder.join("databases.json"), older.as_bytes()).unwrap();
    let sites = [Site::new("Bad", "Bad", "https://bad.test/"), Site::new("Good", "Good", "https://good.test/")];
    lists.refresh_now(&sites, true);
    let lines: Vec<(String, usize, Option<String>)> =
        lists.status().sites.iter().map(|s| (s.name.clone(), s.count, s.error.clone())).collect();
    let names: Vec<String> = lists.items().iter().map(|e| e.name.clone()).collect();
    c.check(
        "lists: a fault of the code while one database's list is read is that database's error: it keeps its older \
         list, and the others load",
        lines == [("Bad".to_owned(), 1, Some("a fault of the code".to_owned())), ("Good".to_owned(), 1, None)]
            && names == ["Older", "G One"],
        &(lines, names),
    );
}

#[test]
fn test_a_config_of_the_wrong_types_and_sizes() {
    let mut c = checks();
    // (a target group's type null or a number broke Find…'s rows; 16,000 levels of nesting broke the saving of the
    // lists; num_samples 100000000 made a Use build 10^8 downloads)
    let deep = format!("{}{}", "[".repeat(16_000), "]".repeat(16_000));
    let channels: Vec<String> = (0..50).map(|i| format!("\"c{i}\"")).collect();
    let t = TestLists::new(&session().folder("wrong types"));
    t.stand_in.page("https://a.test/", r#"<script src="config.js"></script>"#);
    t.stand_in.page(
        "https://a.test/config.js",
        &format!(
            "DIR = \"data/\"; num_samples = 100000000; default_channels = [\"L\", \"R\", {}];\n\
             targets = [{{type: null, files: [\"A\", 5, null]}}, {{type: 5, files: \"B\"}}, {{type: \"T\", files: [\"C\"], d: {deep}}}, \"x\", null];",
            channels.join(", ")
        ),
    );
    let conf = graph_config(t.lists.net(), "https://a.test/").unwrap();
    c.check(
        "downloads: target groups keep words only, the samples and channels are capped",
        conf.get("targets")
            == Some(&v(r#"[{"type": "target", "files": ["A"]}, {"type": "target", "files": []}, {"type": "T", "files": ["C"]}]"#))
            && conf.get("samples").and_then(Value::as_i64) == Some(MAX_SAMPLES)
            && conf.get("channels").and_then(Value::as_list).map(Vec::len) == Some(MAX_CHANNELS),
        &conf,
    );
    let saved = pyjson::dumps(&conf, &pyjson::Style::COMPACT);
    c.check("downloads: the config can be saved", pyjson::loads(&saved).is_ok_and(|back| back == conf), &saved);
}

#[test]
fn test_a_phone_book_of_the_wrong_types() {
    let mut c = checks();
    // (a brand that is no object, a name null, phones that are no list: the list stopped at the first)
    let t = TestLists::new(&session().folder("phone book types"));
    t.stand_in.page("https://a.test/", r#"<script src="config.js"></script>"#);
    t.stand_in.page("https://a.test/config.js", r#"DIR = "data/";"#);
    t.stand_in.page(
        "https://a.test/data/phone_book.json",
        r#"[null, "x", {"name": null, "phones": "nope"}, {"name": 5, "phones": [{"name": null, "file": "F"}]}, {"name": "Good", "phones": ["One", {"name": ["Two"], "samples": 100000000}]}]"#,
    );
    let site = Site::new("A", "A", "https://a.test/");
    let (items, _conf) = read_graph_site(t.lists.net(), &site).unwrap();
    let mut names: Vec<&str> = items.iter().filter_map(|it| it.get("name").and_then(Value::as_str)).collect();
    names.sort_unstable();
    let two = items.iter().find(|it| it.get("name").and_then(Value::as_str) == Some("Good Two"));
    c.check(
        "downloads: a phone book's entries of the wrong types are left out, the good ones kept, samples capped",
        names == ["F", "Good One", "Good Two"]
            && two.and_then(|it| it.get("ref")).and_then(|r| r.get("samples")).and_then(Value::as_i64)
                == Some(MAX_SAMPLES)
            && items.iter().all(|it| matches!(it.get("sub"), Some(Value::Str(_)))),
        &items,
    );
    t.stand_in.page("https://a.test/data/phone_book.json", r#"{"not": "a list"}"#);
    let none = read_graph_site(t.lists.net(), &site).map(|(items, _)| items);
    c.check("downloads: a phone book that is no list gives no entries", none == Ok(Vec::new()), &none);
}

#[test]
fn test_squiglinks_list_of_the_wrong_types() {
    let mut c = checks();
    // (an entry without a username, a type null, an entry that is no object: the whole list failed, and was asked for
    // again at each opening of Sources)
    let t = TestLists::new(&session().folder("squig.link types"));
    t.stand_in.page(
        databases::DIRECTORY_URL,
        r#"[{"urlType": "subdomain", "dbs": [{"type": "iems", "folder": "/"}]},
            {"username": "good", "urlType": "subdomain", "name": "Good", "dbs": [{"type": null}, {"type": 5}]},
            "x", null, {"username": "f", "urlType": "altDomain", "altDomain": "file:///C:/", "dbs": [{"folder": "/"}]},
            {"username": "j", "urlType": "altDomain", "altDomain": null, "dbs": "nope"}]"#,
    );
    let got = t.lists.directory(true);
    let urls: Vec<&str> = got.iter().map(|d| d.url.as_str()).collect();
    c.check(
        "downloads: squig.link's list keeps its good entries, each name and type in words, web addresses only",
        urls == ["https://good.squig.link/", "https://good.squig.link/"],
        &got,
    );
    t.stand_in.page(databases::DIRECTORY_URL, r#"{"a": 1}"#);
    let again = t.lists.directory(true);
    c.check("downloads: squig.link's list that is no list gives the saved one", again == got, &again);
}

#[test]
fn a_long_squiglinks_list_is_indexed_at_once() {
    let mut c = checks();
    // (each database of squig.link's list was looked for among all those before it, its address and its short name:
    // a time that grew with the square of the list's length, the index's lock held while every entry of the lists
    // waits to look its database up: 16.7 s for 40,000 (measured on this PC, 2026-12-20), against about 0.5 s with
    // sets, as 1.7.17 kept them. Two named alike in their first 24 characters, one named as a database the app knows,
    // an address given twice and the address of one it knows)
    let n = 40_000;
    let t = TestLists::new(&session().folder("long squig.link list"));
    let item =
        |name: &str, url: &str| format!(r#"{{"name": "{name}", "type": "IEMs", "group": "iem", "url": "{url}"}}"#);
    let mut items: Vec<String> =
        (0..n).map(|i| item(&format!("Database {i:06}"), &format!("https://d{i:06}.squig.link/"))).collect();
    items.push(item("A name of more than 24 characters, one", "https://alike1.squig.link/"));
    items.push(item("A name of more than 24 characters, two", "https://alike2.squig.link/"));
    items.push(item("Super", "https://super2.squig.link/"));
    items.push(item("Twice", "https://D000001.squig.link"));
    items.push(item("Known", "https://squig.link/"));
    t.write(
        "squigsites.json",
        &format!(r#"{{"time": {}, "items": [{}]}}"#, pyjson::float_repr(FIXED_TIME), items.join(", ")),
    );
    let started = Instant::now();
    let sites = t.lists.directory_sites();
    let took = started.elapsed();
    let short_of = |url: &str| sites.iter().find(|s| s.url == url).map(|s| s.short.clone());
    let shorts: std::collections::HashSet<&str> = sites.iter().map(|s| s.short.as_str()).collect();
    c.check(
        "lists: squig.link's list of 40,000 databases is indexed at once, each address once and each short name its \
         own (a \"+\" for a name taken)",
        took < testkit::seconds(2.5)
            && sites.len() == n + 3
            && short_of("https://alike2.squig.link/").as_deref() == Some("A name of more than 24 c+")
            && short_of("https://super2.squig.link/").as_deref() == Some("Super+")
            && !sites.iter().any(|s| s.name == "Twice" || s.name == "Known")
            && shorts.len() == sites.len(),
        &(took, sites.len(), short_of("https://alike2.squig.link/"), short_of("https://super2.squig.link/")),
    );
}

#[test]
fn test_a_damaged_lists_cache() {
    let mut c = checks();
    // (a cache whose top or entries had the wrong types made every refresh fail until the file was deleted by hand)
    let folder = session().folder("damaged lists");
    let path = folder.join("databases.json");
    let good = r#"{"time": 1.0, "v": 2, "items": [{"kind": "target", "name": "N", "ref": {"file": "N"}}]}"#;
    let mut seen = Vec::new();
    for text in [
        "null".to_owned(),
        "[]".to_owned(),
        "[".repeat(200_000),
        format!(
            r#"{{"https://a/": {good}, "https://b/": {{"v": 2, "time": "x"}}, "https://c/": "x", "https://d/": {{"time": 1.0, "v": 2, "items": [null, {{"kind": 5}}, {{"kind": "target", "name": "N", "ref": {{"file": "N"}}}}]}}}}"#
        ),
    ] {
        base::files::write_atomic(&path, text.as_bytes()).unwrap();
        seen.push(load_cache(&path));
    }
    let d_items: Vec<(String, String, Value)> = seen[3]
        .get("https://d/")
        .and_then(|d| d.get("items"))
        .and_then(Value::as_list)
        .into_iter()
        .flatten()
        .map(|it| {
            (
                it.get("kind").and_then(Value::as_str).unwrap_or("").to_owned(),
                it.get("name").and_then(Value::as_str).unwrap_or("").to_owned(),
                it.get("ref").cloned().unwrap_or(Value::Null),
            )
        })
        .collect();
    c.check(
        "downloads: a damaged cache gives only its usable lists",
        seen[0].is_empty()
            && seen[1].is_empty()
            && seen[2].is_empty()
            && seen[3].keys().collect::<Vec<_>>() == ["https://a/", "https://d/"]
            && d_items == [("target".to_owned(), "N".to_owned(), v(r#"{"file": "N"}"#))],
        &seen,
    );
}

#[test]
fn test_a_cached_entry_with_parts_of_other_types() {
    let mut c = checks();
    // (a "h" that was a list made the ids fail, a ref's file of a list broke the links, a missing sub broke Find…)
    let folder = session().folder("cached entry types");
    let path = folder.join("databases.json");
    base::files::write_atomic(
        &path,
        br#"{"https://a/": {"time": 1.0, "items": [{"kind": "target", "name": "A", "h": ["x"], "ref": {"file": ["no"], "samples": "3", "url": 5}}, {"kind": "measurement", "name": "B", "sub": null, "tag": 5, "ref": {"file": "B", "samples": 3}}]}}"#,
    )
    .unwrap();
    let got = load_cache(&path).get("https://a/").and_then(|c| c.get("items")).cloned().unwrap_or(Value::Null);
    let mut entries: Vec<databases::Entry> = got
        .as_list()
        .into_iter()
        .flatten()
        .map(|it| databases::Entry { site_url: "https://a/".into(), site: "S".into(), ..entry_of(it) })
        .collect();
    databases::assign_ids(&mut entries);
    c.check(
        "downloads: a cached entry's parts of another type are reset: words for sub and tag, no id part, a ref of \
         words and a whole number only",
        got == v(r#"[{"kind": "target", "name": "A", "sub": "", "tag": "", "ref": {}},
                     {"kind": "measurement", "name": "B", "sub": "", "tag": "", "ref": {"file": "B", "samples": 3}}]"#)
            && entries.iter().all(|e| !e.id.is_empty()),
        &got,
    );
}

#[test]
fn test_a_site_on_a_local_network_address() {
    let mut c = checks();
    // (a site in the lists can point the app at an address of the local network; the tests never connect past this
    // PC, so the guard refuses it: the list fails as any list that can't be loaded, and nothing is written)
    let folder = session().folder("local network");
    let net = net::Net::new("2.0.0");
    net.set_offline(false);
    let lists = databases::Lists::new(databases::ListFiles::in_folder(&folder), net, TestClock::at(FIXED_TIME));
    let site = Site::new("LAN", "LAN", "http://192.168.1.1/");
    let before: Vec<_> = std::fs::read_dir(&folder).unwrap().flatten().map(|e| e.file_name()).collect();
    lists.refresh_now(&[site], true);
    let state = lists.status();
    let err = state.sites.iter().find(|s| s.url == "http://192.168.1.1/").and_then(|s| s.error.clone());
    let made: Vec<_> =
        std::fs::read_dir(&folder).unwrap().flatten().map(|e| e.file_name()).filter(|n| !before.contains(n)).collect();
    c.check(
        "downloads: a site on a local network address that can't be reached is that list's error, nothing written \
         but the lists' own file",
        err.as_deref() == Some("test guard: a connection outside this PC (192.168.1.1)")
            && made.iter().all(|n| n == "databases.json"),
        &(err, made),
    );
}

const TREES: &str = "https://api.github.com/repos/jaakkopasanen/AutoEq/git/trees/";

#[test]
fn test_autoeqs_list_of_another_form() {
    let mut c = checks();
    // (the repository's list of files from GitHub: an answer of another form fails that list with an error, and the
    // other databases go on; the Python test ran once for each answer)
    let mut said = Vec::new();
    for answer in ["[]", r#"{"tree": 5}"#, r#"{"tree": [{"path": "measurements"}]}"#, "not json"] {
        let t = TestLists::new(&session().folder("autoeq form"));
        t.stand_in.page(&format!("{TREES}master"), answer);
        said.push((answer, read_autoeq(t.lists.net()).map(|_| "read").map_err(|e| e.0)));
    }
    c.check(
        "autoeq: a list of another form is an error of that list, not of the app",
        said.iter().all(|(_, r)| r.is_err()),
        &said,
    );
}

#[test]
fn test_autoeqs_names_stay_in_its_folder() {
    let mut c = checks();
    // (a file's path in the list becomes part of a download address on raw.githubusercontent.com, quoted: never
    // another host, never outside the repository's folder)
    let t = TestLists::new(&session().folder("autoeq names"));
    t.stand_in.page(
        &format!("{TREES}master"),
        r#"{"tree": [{"path": "measurements", "sha": "m"}, {"path": "targets", "sha": "t"}]}"#,
    );
    t.stand_in.page(
        &format!("{TREES}m?recursive=1"),
        r#"{"tree": [{"path": "../../../x/evil.csv", "type": "blob"}, {"path": "src/in-ear/A.csv", "type": "blob"}, {"path": "//evil.example/b.csv", "type": "blob"}]}"#,
    );
    t.stand_in.page(&format!("{TREES}t?recursive=1"), r#"{"tree": []}"#);
    let (items, _conf) = read_autoeq(t.lists.net()).unwrap();
    let urls: Vec<&str> =
        items.iter().filter_map(|it| it.get("ref").and_then(|r| r.get("url")).and_then(Value::as_str)).collect();
    c.check(
        "autoeq: every address is on the repository's host, in its measurements folder, its path quoted; a path that \
         leaves the folder is no file of the list",
        urls == ["https://raw.githubusercontent.com/jaakkopasanen/AutoEq/master/measurements/src/in-ear/A.csv"],
        &urls,
    );
}

/// The damaged forms of a file (test_files_survive.py's DAMAGED): empty, cut off, binary, nested too deep.
fn damaged() -> [Vec<u8>; 4] {
    [Vec::new(), b"{\"cut off".to_vec(), [0u8, 0xFF].repeat(50), b"[".repeat(50_000)]
}

#[test]
fn test_database_lists_cache() {
    let mut c = checks();
    let folder = session().folder("lists cache survives");
    let path = folder.join("databases.json");
    let one = v(r#"{"https://a/": {"time": 1.0, "v": 2, "items": [{"kind": "target", "name": "N"}]}}"#);
    let one = one.as_dict().unwrap().clone();
    databases::save_cache(&path, &one).unwrap();
    c.check("lists' cache: the save writes the file", path.is_file(), &path);
    let mut two = one.clone();
    two.insert("https://b/".into(), one["https://a/"].clone());
    let cut = saved_under_cut(&folder, || databases::save_cache(&path, &two));
    c.check(
        "lists' cache: a power cut in the middle of a save leaves the file as it was, and no temporary file",
        cut.changed.is_empty() && cut.left.is_empty(),
        &cut,
    );
    let mut said = Vec::new();
    for raw in damaged() {
        base::files::write_atomic(&path, &raw).unwrap();
        said.push(std::panic::catch_unwind(|| load_cache(&path)).is_ok());
    }
    c.check("lists' cache: a damaged file loads with no error", said.iter().all(|ok| *ok), &said);
}

#[test]
fn test_squiglinks_list_and_the_list_only_marks() {
    let mut c = checks();
    let t = TestLists::new(&session().folder("squig.link and marks survive"));
    t.stand_in.page(
        databases::DIRECTORY_URL,
        r#"[{"username": "a", "urlType": "subdomain", "name": "A", "dbs": [{"type": "iems", "folder": "/"}]}]"#,
    );
    let path = t.lists.files().directory.clone();
    t.lists.directory(true);
    c.check("squig.link's list: the save writes the file", path.is_file(), &path);
    let cut = saved_under_cut(&t.folder, || {
        t.lists.directory(true);
        Ok(())
    });
    c.check(
        "squig.link's list: a power cut in the middle of a save leaves the file as it was, and no temporary file",
        cut.changed.is_empty() && cut.left.is_empty(),
        &cut,
    );
    let mut said = Vec::new();
    for raw in damaged() {
        base::files::write_atomic(&path, &raw).unwrap();
        said.push(std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| t.lists.saved_directory())).is_ok());
    }
    c.check("squig.link's list: a damaged file loads with no error", said.iter().all(|ok| *ok), &said);
    let marks = t.lists.files().marks.clone();
    t.lists.keep_refusal("https://a.squig.link/", true);
    c.check("list-only marks: the save writes the file", marks.is_file(), &marks);
    let cut = saved_under_cut(&t.folder, || {
        t.lists.keep_refusal("https://b.squig.link/", true);
        Ok(())
    });
    c.check(
        "list-only marks: a power cut in the middle of a save leaves the file as it was, and no temporary file",
        cut.changed.is_empty() && cut.left.is_empty(),
        &cut,
    );
    let mut said = Vec::new();
    for raw in damaged() {
        base::files::write_atomic(&marks, &raw).unwrap();
        said.push(std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| t.lists.load_refusals())).is_ok());
    }
    c.check("list-only marks: a damaged file loads with no error", said.iter().all(|ok| *ok), &said);
}
