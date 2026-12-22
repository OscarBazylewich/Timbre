//! List-only databases and the downloads of the online entries' files (tests\eq\test_list_only.py, ported, with the
//! downloads' checks of test_downloads_hostile.py, test_databases.py and test_files_survive.py): the measurements and
//! the targets of a database that doesn't let other programs download are listed with the links that open them on
//! the website; a download the website refuses (HTTP 401 or 403 for each address) makes a graph site list only at once
//! (kept with its time, read again, tried again after 7 days), a 404, a network error or AutoEq's refusal doesn't; Use
//! and Preview answer such an entry with the entry to trace; a download asks a capped number of addresses, its names
//! fit Windows' path limit inside the database's folder, a site's channel names stay inside it, entries of one name
//! get files of their own, a cut-off copy is fetched again and a power cut leaves no file. Nothing goes online: each
//! test's lists fetch through a stand-in internet, and keep their files, the marks and the downloads in the test's
//! own folder.
//!
//! Not here: the checks of Other measurements (test_which_measurement_lists_refused_entries_with_links: the compare
//! crate's), of the app's state (test_state_marks_a_learned_database: studio's eq_open) and of download_all.py (its
//! successor is the runner's download-all, built at X5). test_refusal_while_the_lists_load_keeps_the_links is a test
//! inside the crate (src\downloads.rs): it holds the lists between the refresh's reading of the marks and its new
//! entries, which only the crate's own code can.

mod downloads_kit;
mod lists_kit;

use std::os::windows::fs::OpenOptionsExt;

use base::pyjson::Value;
use databases::{
    DownloadError, Downloads, Entry, ListOnly, MAX_CHANNELS, MAX_SAMPLES, PATH_MAX, Site, browse_note, entry_link,
    folder_name, norm_url, refused_note,
};
use downloads_kit::*;
use testkit::checks;

/// test_list_only.py's _refused: the made database's lists loaded, every address answering HTTP `code`, then a Use of
/// Truthear Gate; its answer, and the entry.
fn refused(t: &TestDownloads, code: u16, s: &Site) -> (Result<(Vec<std::path::PathBuf>, Entry), DownloadError>, Entry) {
    let entries = t.load(&[s], None, None, true);
    t.web.otherwise(Reply::Status(code));
    let gate = named(&entries, "Truthear Gate").clone();
    (t.downloads.download(&gate.id, &|_| 99), gate)
}

fn marked() -> Site {
    Site { browse: true, ..site() }
}

/// The links of the entries, by (kind, name).
fn links(entries: &[Entry]) -> Vec<((String, String), Option<String>)> {
    let mut out: Vec<_> = entries.iter().map(|e| ((e.kind.clone(), e.name.clone()), e.link.clone())).collect();
    out.sort();
    out
}

fn key(kind: &str, name: &str) -> (String, String) {
    (kind.to_owned(), name.to_owned())
}

#[test]
fn test_targets_of_a_marked_database_with_links() {
    let mut c = checks();
    // (the lists of 1.6.1 left the targets of such a database out: they are added from its config)
    let t = TestDownloads::new("marked database's targets");
    let got = by_name(&t.load(&[&marked()], Some(&meas()), None, true));
    let link = |kind: &str, name: &str| got.get(&key(kind, name)).and_then(|e| e.link.clone());
    let ief = got.get(&key("target", "IEF Neutral 2023"));
    c.check(
        "list only: each target of a database that does not let other programs download (its config) is in the lists \
         as a target, with the share link of its file \"<name> Target\"",
        link("target", "IEF Neutral 2023").as_deref() == Some("https://fake.squig.link/?share=IEF_Neutral_2023_Target")
            && link("target", "Harman IE 2019").as_deref()
                == Some("https://fake.squig.link/?share=Harman_IE_2019_Target")
            && ief.is_some_and(|e| e.tag == "Fake" && e.sub == "Reference"),
        &links(&got.values().cloned().collect::<Vec<_>>()),
    );
    c.check(
        "list only: each measurement of such a database has the share link of its file",
        link("measurement", "Truthear Gate").as_deref() == Some("https://fake.squig.link/?share=Gate")
            && link("measurement", "Moondrop Aria (2023)").as_deref()
                == Some("https://fake.squig.link/?share=Aria_2023"),
        &links(&got.values().cloned().collect::<Vec<_>>()),
    );
    let mut with_target = meas();
    with_target.push(target());
    let again = by_name(&t.load(&[&marked()], Some(&with_target), None, true));
    let harman = t.lists.items().iter().filter(|e| e.name == "Harman IE 2019").count();
    c.check(
        "list only: a target that the list already has is there one time",
        harman == 1
            && again.get(&key("target", "Harman IE 2019")).map(|e| &e.id)
                == got.get(&key("target", "Harman IE 2019")).map(|e| &e.id),
        &t.lists.items().iter().map(|e| e.name.clone()).collect::<Vec<_>>(),
    );
    let line = t.line(URL);
    c.check(
        "list only: the status of the lists says list only, and counts its targets",
        line.as_ref().is_some_and(|l| l.list_only && l.count == 4),
        &line,
    );
}

#[test]
fn test_modern_graph_tool_link_is_the_page() {
    let mut c = checks();
    let t = TestDownloads::new("modernGraphTool's links");
    let modern = with(&conf(), "targets_base", Value::from("https://fake.squig.link/data/target/"));
    let got = t.load(&[&marked()], None, Some(&modern), true);
    c.check(
        "list only: for modernGraphTool (no known share link) the link of each entry is the page of the database",
        !got.is_empty() && got.iter().all(|e| e.link.as_deref() == Some(URL)),
        &links(&got),
    );
    // (the only test that gives db_entry a link to the page of a database)
    let e = t.lists.entry_info(&got[0].id);
    c.check(
        "list only: /api/db/entry says site_page for a link to the page of the database (modernGraphTool)",
        e.as_ref().is_ok_and(|e| e.link.as_deref() == Some(URL) && e.site_page),
        &e,
    );
}

#[test]
fn test_saved_lists_keep_the_links_for_version_1_6_1() {
    let mut c = checks();
    // (a user can install 1.6.1 again. It reads the links only from the saved lists, and without them a Use of an
    // entry of Hangout.Audio gave HTTP 403 until its lists were 3 days old. Here the site's page, config and phone
    // book come from the stand-in, and the list is read as any graph site's)
    let t = TestDownloads::new("links saved for 1.6.1");
    t.web.answer(URL, Reply::Text(r#"<script src="config.js"></script>"#.to_owned()));
    t.web.answer(
        "https://fake.squig.link/config.js",
        Reply::Text(
            r#"DIR = "data/"; targets = [{type: "Reference", files: ["Harman IE 2019", "IEF Neutral 2023"]}];"#
                .to_owned(),
        ),
    );
    t.web.answer(
        "https://fake.squig.link/data/phone_book.json",
        Reply::Text(r#"[{"name": "Truthear", "phones": [{"name": "Gate", "file": "Gate"}]}]"#.to_owned()),
    );
    t.lists.refresh_now(&[marked()], true);
    // (1.6.1 loads the saved lists so: each entry of the file as it is)
    let cache = databases::load_cache(&t.lists.files().lists);
    let mut saved: Vec<((String, String), Option<String>)> = cache
        .get(URL)
        .and_then(|r| r.get("items"))
        .and_then(Value::as_list)
        .into_iter()
        .flatten()
        .map(|it| {
            let text = |k: &str| it.get(k).and_then(Value::as_str).unwrap_or("").to_owned();
            ((text("kind"), text("name")), it.get("link").and_then(Value::as_str).map(str::to_owned))
        })
        .collect();
    saved.sort();
    let want = vec![
        (key("measurement", "Truthear Gate"), Some("https://fake.squig.link/?share=Gate".to_owned())),
        (key("target", "Harman IE 2019"), Some("https://fake.squig.link/?share=Harman_IE_2019_Target".to_owned())),
        (key("target", "IEF Neutral 2023"), Some("https://fake.squig.link/?share=IEF_Neutral_2023_Target".to_owned())),
    ];
    c.check(
        "list only: the saved lists keep the links of a marked database (version 1.6.1 reads them from there)",
        saved == want,
        &saved,
    );
    let now = links(&t.lists.items());
    c.check("list only: this version gives the same links to the entries of the lists", now == saved, &now);
}

#[test]
fn test_link_of_an_address_with_a_query_and_of_a_name_with_a_comma() {
    let mut c = checks();
    // (an added address with a query got a second "?"; the graph tool divides the names of its share link at each
    // comma (from memory, not verified): such an entry gets the page of the database)
    let query = "https://graphs.example.org/iems/?lang=en";
    let link = entry_link(query, Some("Aria 2023"), Some(&conf()));
    c.check(
        "list only: the share link of an address with a query adds “&share=”, not a second “?”",
        link == format!("{query}&share=Aria_2023"),
        &link,
    );
    let t = TestDownloads::new("a name with a comma");
    let comma_conf = with(&conf(), "targets", v(r#"[{"type": "Reference", "files": ["Harman, 2019"]}]"#));
    let got = by_name(&t.load(&[&marked()], Some(&meas()), Some(&comma_conf), true));
    let comma = &got[&key("target", "Harman, 2019")];
    let e = t.lists.entry_info(&comma.id);
    c.check(
        "list only: an entry whose file name has a comma gets the page of the database, and the service says that the \
         link is the page (the wait window then tells the user to select the entry)",
        comma.link.as_deref() == Some(URL) && e.as_ref().is_ok_and(|e| e.link.as_deref() == Some(URL) && e.site_page),
        &e,
    );
    let gate = t.lists.entry_info(&got[&key("measurement", "Truthear Gate")].id);
    c.check(
        "list only: the other entries of that database keep their share links",
        gate.as_ref().is_ok_and(|g| g.link.as_deref() == Some("https://fake.squig.link/?share=Gate") && !g.site_page),
        &gate,
    );
    // (the final verification's L02: a test with only "Harman, 2019" did not see a check for a comma and a space)
    let tight: Vec<String> =
        ["Harman,2019", "A,B Target", "Gate"].iter().map(|f| entry_link(URL, Some(f), Some(&conf()))).collect();
    c.check(
        "list only: a file name with a comma and no space after it also gets the page of the database",
        tight == [URL, URL, "https://fake.squig.link/?share=Gate"],
        &tight,
    );
}

#[test]
fn test_a_downloadable_database_has_no_links() {
    let mut c = checks();
    let t = TestDownloads::new("a database that downloads");
    let got = t.load(&[&site()], None, None, true);
    let targets: Vec<&str> = got.iter().filter(|e| e.kind == "target").map(|e| e.name.as_str()).collect();
    c.check(
        "list only: the entries of a database that downloads have no link (its targets as usual)",
        !got.is_empty() && got.iter().all(|e| e.link.is_none()) && targets == ["Harman IE 2019"],
        &links(&got),
    );
}

#[test]
fn test_refusal_makes_the_database_list_only() {
    let mut c = checks();
    for code in [403, 401] {
        let t = TestDownloads::new(&format!("refused with {code}"));
        let changes = t.lists.status().changes;
        let (err, gate) = refused(&t, code, &site());
        let mine = t.of(&[&site()]);
        let mut kinds: Vec<(String, String)> = mine.iter().map(|e| (e.kind.clone(), e.name.clone())).collect();
        kinds.sort();
        let mut ids: Vec<&str> = mine.iter().map(|e| e.id.as_str()).collect();
        ids.sort_unstable();
        ids.dedup();
        // (with the links given only to the first entry, the other entries were in the lists two times, and a dict by
        // name did not show it)
        c.check(
            "list only: the refusal gives each entry of that database its link one time: no entry two times, no entry \
             lost, and the target of the config added",
            kinds
                == [
                    key("measurement", "Moondrop Aria (2023)"),
                    key("measurement", "Truthear Gate"),
                    key("target", "Harman IE 2019"),
                    key("target", "IEF Neutral 2023"),
                ]
                && ids.len() == mine.len(),
            &(kinds, ids.len(), mine.len()),
        );
        // (Find… asks for its rows again when this number changes; no new refresh of the lists occurs here)
        let now = t.lists.status().changes;
        c.check(
            "list only: the refusal changes the number of changes of the lists (Find… then shows the links)",
            now > changes + 1,
            &(changes, now),
        );
        c.check(
            &format!(
                "list only: a download refused with HTTP {code} for each address gives ListOnly, with the entry and \
                 the words of the message"
            ),
            err == Err(DownloadError::ListOnly(ListOnly { id: gate.id.clone(), message: refused_note("Fake site") })),
            &err,
        );
        let at = t.lists.refusals().get(&norm_url(URL)).and_then(Value::as_f64);
        c.check("list only: the refusal is kept with its time", at == Some(t.now()), &t.lists.refusals());
        let got = by_name(&mine);
        c.check(
            "list only: at once, each entry of that database (measurements and targets) has its link, the targets of \
             the config too",
            got.values().all(|e| e.link.is_some())
                && got[&key("measurement", "Truthear Gate")].link.as_deref()
                    == Some("https://fake.squig.link/?share=Gate")
                && got[&key("target", "IEF Neutral 2023")].link.as_deref()
                    == Some("https://fake.squig.link/?share=IEF_Neutral_2023_Target")
                && got[&key("measurement", "Truthear Gate")].id == gate.id,
            &links(&mine),
        );
        c.check(
            "list only: the status of the lists says list only at once",
            t.line(URL).is_some_and(|l| l.list_only),
            &t.lists.status().sites,
        );
    }
}

#[test]
fn test_two_refusals_of_two_databases_at_the_same_time() {
    let mut c = checks();
    // (each refusal read the entries, then gave them with the links of its own database only: the links of one
    // database were lost. Other measurements downloads in threads side by side. Here both Uses wait at the stand-in
    // until each has asked for its first two files, then both are refused at once)
    let t = TestDownloads::new("two refusals at once");
    let other = Site {
        name: "Other site".to_owned(),
        short: "Other".to_owned(),
        url: "https://other.squig.link/".to_owned(),
        ..site()
    };
    let entries = t.load(&[&site(), &other], None, None, true);
    t.web.otherwise(Reply::Status(403));
    let ids: Vec<String> = [URL, other.url.as_str()]
        .iter()
        .map(|u| entries.iter().find(|e| e.site_url == *u && e.name == "Truthear Gate").unwrap().id.clone())
        .collect();
    t.web.hold();
    let out: Vec<Result<_, DownloadError>> = std::thread::scope(|scope| {
        let uses: Vec<_> = ids.iter().map(|id| scope.spawn(|| t.downloads.download(id, &|_| 99))).collect();
        let waiting = t.web.wait_for_waiting(4, testkit::seconds(5.0));
        t.web.release();
        assert!(waiting.is_ok(), "the two Uses never asked for their files: {waiting:?}");
        uses.into_iter().map(|u| u.join().unwrap()).collect()
    });
    let with_links = |u: &str| t.lists.items().iter().filter(|e| e.site_url == u && e.link.is_some()).count();
    let count = |u: &str| t.lists.items().iter().filter(|e| e.site_url == u).count();
    let both_lines = t.line(URL).is_some_and(|l| l.list_only) && t.line(&other.url).is_some_and(|l| l.list_only);
    let marks = t.lists.refusals();
    c.check(
        "list only: two refusals of two databases at the same time give each database its links and its status",
        out.iter().all(|o| matches!(o, Err(DownloadError::ListOnly(_))))
            && with_links(URL) == count(URL)
            && with_links(&other.url) == count(&other.url)
            && count(URL) > 0
            && count(&other.url) > 0
            && both_lines
            && marks.contains_key(&norm_url(URL))
            && marks.contains_key(&norm_url(&other.url)),
        &(out, with_links(URL), with_links(&other.url), count(URL), count(&other.url), marks),
    );
}

#[test]
fn test_other_errors_are_not_a_refusal() {
    let mut c = checks();
    let t = TestDownloads::new("other errors");
    let entries = t.load(&[&site()], None, None, true);
    let gate = named(&entries, "Truthear Gate").id.clone();
    let mut seen = Vec::new();
    for (name, reply) in [
        ("404", Reply::Status(404)),
        ("500", Reply::Status(500)),
        ("network", Reply::Fails("no connection".to_owned())),
        ("time-out", Reply::Fails("The read operation timed out".to_owned())),
    ] {
        t.web.otherwise(reply);
        let err = t.downloads.download(&gate, &|_| 99).err();
        let link = t.of(&[&site()]).iter().any(|e| e.link.is_some());
        seen.push((name, err, !t.lists.refusals().is_empty(), link));
    }
    c.check(
        "list only: a 404, an HTTP 500, a network error and a time-out are errors as before (no mark, no link)",
        seen.iter().all(|(_, err, mark, link)| matches!(err, Some(DownloadError::Words(_))) && !mark && !link),
        &seen,
    );
    t.web.otherwise(Reply::Status(404));
    t.web.queue([Reply::Status(403), Reply::Status(404)].iter().cycle().take(16).cloned().collect());
    let err = t.downloads.download(&gate, &|_| 99);
    c.check(
        "list only: a refusal of some addresses only (the others 404) is not a refusal of the entry",
        matches!(err, Err(DownloadError::Words(_))) && t.lists.refusals().is_empty(),
        &err,
    );
}

#[test]
fn test_autoeq_refusal_stays_an_error() {
    let mut c = checks();
    let t = TestDownloads::new("AutoEq refuses");
    let auto = databases::known_sites().into_iter().find(|s| s.autoeq).unwrap();
    let item = v(r#"{"kind": "measurement", "name": "Truthear Gate", "sub": "Fahryst", "tag": "Fahryst",
                    "ref": {"url": "https://raw.githubusercontent.com/x/Truthear%20Gate.csv"}}"#);
    let entries = t.load(&[&auto], Some(&[item]), Some(&v("{}")), true);
    t.web.otherwise(Reply::Status(403));
    let err = t.downloads.download(&entries[0].id, &|_| 99);
    c.check(
        "list only: a refusal by AutoEq (GitHub, not a graph page) stays an error, with no mark",
        matches!(err, Err(DownloadError::Words(_)))
            && t.lists.refusals().is_empty()
            && !t.lists.list_only(&auto)
            && t.lists.items().iter().all(|e| e.link.is_none()),
        &err,
    );
}

#[test]
fn test_mark_saved_loaded_and_tried_again() {
    let mut c = checks();
    let t = TestDownloads::new("mark tried again");
    let _ = refused(&t, 403, &site());
    // (the lists made again from the saved list, not downloaded: the mark comes from its file)
    let again = t.load(&[&site()], None, None, false);
    c.check(
        "list only: the mark is saved and loaded: the next lists have the links",
        !again.is_empty() && again.iter().all(|e| e.link.is_some()),
        &links(&again),
    );
    t.write_marks(&[("https://fake.squig.link", t.now() - 8.0 * 24.0 * 3600.0)]);
    t.lists.load_refusals(); // (the app reads the file at the start and keeps the marks in memory)
    let old = t.load(&[&site()], None, None, false);
    c.check(
        "list only: 8 days after the mark, the lists have no links for it (the next Use tries the download)",
        !old.is_empty() && old.iter().all(|e| e.link.is_none()) && !t.lists.list_only(&site()),
        &links(&old),
    );
    t.web.otherwise(Reply::Text(curve()));
    let before = t.web.asked().len();
    let files = t.downloads.download(&named(&old, "Truthear Gate").id, &|_| 99);
    let fetched = t.web.asked().len() - before;
    c.check(
        "list only: a new try that works downloads the entry and removes the mark",
        files.as_ref().is_ok_and(|(f, _)| f.len() == 2)
            && fetched > 0
            && !t.lists.refusals().contains_key(&norm_url(URL)),
        &(files, fetched),
    );
    t.write_marks(&[("https://fake.squig.link", t.now() - 6.0 * 24.0 * 3600.0)]);
    t.lists.load_refusals();
    c.check(
        "list only: 6 days after the mark, the database is still list only",
        t.lists.list_only(&site()),
        &t.lists.refusals(),
    );
}

#[test]
fn test_a_mark_in_the_future_is_not_valid() {
    let mut c = checks();
    // (with the clock set back, a mark 30 days in the future kept the database list only for 37 days)
    let t = TestDownloads::new("mark in the future");
    let mut seen = Vec::new();
    for days in [30.0, 1.0, 0.0, -6.0] {
        t.write_marks(&[("https://fake.squig.link", t.now() + days * 24.0 * 3600.0)]);
        t.lists.load_refusals();
        seen.push((days, t.lists.list_only(&site())));
    }
    c.check(
        "list only: a mark with a time in the future is not valid (the clock set back); a mark of now or of 6 days ago \
         is",
        seen == [(30.0, false), (1.0, false), (0.0, true), (-6.0, true)],
        &seen,
    );
}

#[test]
fn test_a_damaged_mark_file_gives_no_error() {
    let mut c = checks();
    // (with a mark whose time is not a number, list_only() gave a TypeError in each state of the service; the file is
    // the user's, and a different program or a damaged disk can change it)
    let t = TestDownloads::new("damaged marks");
    let other = norm_url("https://other.squig.link/");
    let now = base::pyjson::float_repr(t.now());
    let mut seen = Vec::new();
    for (name, text) in [
        ("text", format!(r#"{{"sites": {{"https://fake.squig.link": "abc", "{other}": {now}}}}}"#)),
        ("none", format!(r#"{{"sites": {{"https://fake.squig.link": null, "{other}": {now}}}}}"#)),
        ("a list", r#"{"sites": ["https://fake.squig.link"]}"#.to_owned()),
        ("a list of all", "[1, 2]".to_owned()),
    ] {
        base::files::write_atomic(&t.lists.files().marks, text.as_bytes()).unwrap();
        t.lists.load_refusals();
        let mut marks: Vec<String> = t.lists.refusals().keys().cloned().collect();
        marks.sort();
        seen.push((name, t.lists.list_only(&site()), marks));
    }
    let good = vec![other.clone()];
    c.check(
        "list only: a damaged list_only.json (a time that is not a number, a list) gives no error: the damaged marks \
         are not used, the good marks are",
        seen == [
            ("text", false, good.clone()),
            ("none", false, good.clone()),
            ("a list", false, vec![]),
            ("a list of all", false, vec![]),
        ],
        &seen,
    );
}

#[test]
fn test_marks_are_read_from_the_file_only_at_the_start_and_kept_after_a_write() {
    let mut c = checks();
    // (list_only() read list_only.json at each call, 0.18 ms, for each database of each state and each refresh. Python
    // counted the reads; here the file changes after the first read: the memory doesn't see that change until a write
    // reads the file again)
    let t = TestDownloads::new("marks read once");
    t.write_marks(&[("https://fake.squig.link", t.now())]);
    let first = t.lists.list_only(&site());
    let another = "https://another.test";
    t.write_marks(&[("https://fake.squig.link", t.now()), (another, t.now())]);
    for _ in 0..100 {
        t.lists.list_only(&site());
    }
    let in_memory = t.lists.refusals();
    let other = Site {
        name: "Other site".to_owned(),
        short: "Other".to_owned(),
        url: "https://other.squig.link/".to_owned(),
        ..site()
    };
    // (a refused download writes its mark)
    let (err, _gate) = refused(&t, 403, &other);
    let after = matches!(err, Err(DownloadError::ListOnly(_))) && t.lists.list_only(&other);
    let written = t.lists.refusals();
    c.check(
        "list only: the marks are read from the file one time, then from the memory, and a written mark is in the \
         memory at once",
        first
            && after
            && !in_memory.contains_key(another)
            && written.contains_key(another)
            && written.contains_key(&norm_url(&other.url)),
        &(first, after, in_memory, written),
    );
}

#[test]
fn test_a_mark_of_a_second_process_is_kept() {
    let mut c = checks();
    // (download_all.py kept a mark in the file after the app read the marks; the next write of the app, from its
    // memory alone, removed that mark)
    let t = TestDownloads::new("second process's mark");
    t.load(&[&site()], None, None, true);
    t.lists.load_refusals();
    let other = norm_url("https://other.squig.link/");
    t.write_marks(&[(&other, t.now())]); // (the second process)
    let (err, _gate) = refused(&t, 403, &site());
    let mut saved: Vec<String> = base::files::read_json(&t.lists.files().marks)
        .and_then(|m| m.get("sites").and_then(Value::as_dict).map(|d| d.keys().cloned().collect()))
        .unwrap_or_default();
    saved.sort();
    let mut want = vec![other, norm_url(URL)];
    want.sort();
    c.check(
        "list only: a write of a mark keeps the mark that a second process kept in the file meanwhile",
        matches!(err, Err(DownloadError::ListOnly(_))) && saved == want,
        &saved,
    );
}

#[test]
fn test_added_database_learns_too() {
    let mut c = checks();
    let t = TestDownloads::new("added database refuses");
    let added = t.lists.added_site("https://graphs.example.org/iems/");
    let (err, _gate) = refused(&t, 403, &added);
    let got = t.of(&[&added]);
    c.check(
        "list only: a database that the user added gets the same: the mark and the links of its entries",
        matches!(err, Err(DownloadError::ListOnly(_)))
            && t.lists.list_only(&added)
            && !got.is_empty()
            && got.iter().all(|e| e.link.as_deref().is_some_and(|l| l.starts_with(&format!("{}?share=", added.url))))
            && got.iter().any(|e| e.kind == "target"),
        &links(&got),
    );
}

#[test]
fn test_service_answers_with_the_entry_to_trace() {
    let mut c = checks();
    let t = TestDownloads::new("Use answers with the entry");
    let (r, gate) = refused(&t, 403, &site());
    c.check(
        "list only: /api/use on a refused download answers with the entry to trace and the message (no error)",
        r == Err(DownloadError::ListOnly(ListOnly { id: gate.id.clone(), message: refused_note("Fake site") })),
        &r,
    );
    // (Preview's own download: the entry has its link now)
    let p = match t.downloads.download(&gate.id, &|_| 99) {
        Err(DownloadError::ListOnly(lo)) => t.lists.preview_list_only(&lo),
        other => Err(format!("{other:?}")),
    };
    c.check(
        "list only: /api/preview on such an entry answers list only with the words of Use in Find…",
        p == Ok(ListOnly { id: gate.id.clone(), message: browse_note("Fake site") }),
        &p,
    );
    let e = t.lists.entry_info(&gate.id);
    c.check(
        "list only: /api/db/entry gives the link (not the page of the database)",
        e.as_ref().is_ok_and(|e| e.link.as_deref() == Some("https://fake.squig.link/?share=Gate") && !e.site_page),
        &e,
    );
}

#[test]
fn test_first_refusal_from_preview_has_the_words_of_preview() {
    let mut c = checks();
    // (a refusal that came first from Preview gave the words of Use, "Opening the page…", but Preview opens nothing)
    let t = TestDownloads::new("first refusal from Preview");
    let (r, gate) = refused(&t, 403, &site());
    let p = match r {
        Err(DownloadError::ListOnly(lo)) => t.lists.preview_list_only(&lo),
        other => Err(format!("{other:?}")),
    };
    c.check(
        "list only: /api/preview with the first refusal of a database answers list only with the words of Use in \
         Find…, and the database is list only",
        p == Ok(ListOnly { id: gate.id.clone(), message: browse_note("Fake site") }) && t.lists.list_only(&site()),
        &p,
    );
}

/// A database "S" at https://s.test/ whose one measurement "N" (tag "S") has these parts of its ref, its graph tool's
/// data folder https://s.test/data/ with these channels: test_downloads_hostile.py's made entry.
fn s_entry(t: &TestDownloads, s: &Site, name: &str, tag: &str, reference: &str, channels: &[String]) -> Entry {
    let item = v(&format!(
        r#"{{"kind": "measurement", "name": {}, "sub": "", "tag": {}, "ref": {reference}}}"#,
        base::pyjson::dumps(&Value::from(name), &base::pyjson::Style::COMPACT),
        base::pyjson::dumps(&Value::from(tag), &base::pyjson::Style::COMPACT)
    ));
    let channels = Value::List(channels.iter().map(|c| Value::from(c.as_str())).collect());
    let conf = with(&v(r#"{"base": "https://s.test/data/", "samples": 0}"#), "channels", channels);
    t.load(&[s], Some(&[item]), Some(&conf), true).remove(0)
}

fn lr() -> Vec<String> {
    vec!["L".to_owned(), "R".to_owned()]
}

#[test]
fn test_a_download_makes_a_capped_number_of_requests() {
    let mut c = checks();
    // (an entry's samples from a site made one request each: 10^8 of them)
    for given in ["100000000", "\"x\"", "null"] {
        let t = TestDownloads::new("capped requests");
        let s = Site::new("S", "S", "https://s.test/");
        let mut channels = lr();
        channels.extend((0..50).map(|i| format!("c{i}")));
        let e = s_entry(&t, &s, "N", "S", &format!(r#"{{"file": "N", "samples": {given}}}"#), &channels);
        t.web.otherwise(Reply::Status(404));
        // (every file missing: the download fails, as for a real 404)
        let _ = t.downloads.download(&e.id, &|_| 0);
        let asked = t.web.asked();
        c.check(
            "downloads: at most samples × channels × folders requests, all on the site's own address",
            !asked.is_empty()
                && asked.len() <= MAX_SAMPLES as usize * MAX_CHANNELS * 2 * 2
                && asked.iter().all(|u| u.starts_with("https://s.test/data/")),
            &(given, asked.len()),
        );
    }
}

#[test]
fn test_a_download_with_a_long_name_stays_in_its_folder() {
    let mut c = checks();
    // (names of 110 characters made paths over Windows' 260: the download either fails with an error or is written,
    // and nothing goes outside the database's download folder. The downloads folder is 84 characters long, as the
    // Python test session's was about: the database's folder keeps its 110 characters there)
    let name =
        "downloads: a download with names past the path limit is written inside its folder or fails with an error";
    let Some(t) = TestDownloads::with_downloads_folder("long name", 84) else {
        c.skipped("this PC's test folder is longer than 84 characters", &[name]);
        return;
    };
    let site_name = "S".repeat(110);
    let s = Site::new(&site_name, "S", "https://s.test/");
    let e = s_entry(&t, &s, &"N".repeat(110), &"T".repeat(30), r#"{"file": "N"}"#, &lr());
    let top = t.downloads.folder().to_path_buf();
    let folder = top.join(folder_name(&site_name, 110));
    let (_, before) = tree(&top);
    let got = t.downloads.download(&e.id, &|_| 80);
    let paths = got.as_ref().map(|(p, _)| p.clone()).unwrap_or_default();
    let made: Vec<String> = std::fs::read_dir(&top)
        .into_iter()
        .flatten()
        .flatten()
        .map(|d| d.file_name().to_string_lossy().into_owned())
        .filter(|n| !before.contains(n))
        .collect();
    c.check(
        name,
        paths.iter().all(|p| base::files::inside(p, &folder))
            && made.iter().all(|m| *m == folder.file_name().unwrap().to_string_lossy()),
        &(got.as_ref().map(|_| "written").map_err(ToString::to_string), &paths, &made),
    );
}

#[test]
fn a_download_windows_refuses_to_write_names_the_file() {
    let mut c = checks();
    let t = TestDownloads::new("refused by Windows");
    let s = Site::new("Refused", "R", "https://s.test/");
    let e = s_entry(&t, &s, "Gate", "T", r#"{"file": "N"}"#, &lr());
    let q = |p: &std::path::Path| base::words::repr(&p.to_string_lossy());
    // (its first writing, to know its files' paths)
    let files = t.downloads.download(&e.id, &|_| 80).map(|(p, _)| p).unwrap_or_default();
    // (part of a copy, so it is downloaded again: one that others may read but not replace, as an editor's reading holds
    // it)
    let count = |text: &str| text.lines().count();
    base::files::write_atomic(&files[0], b"20 0\n").unwrap();
    let held = std::fs::OpenOptions::new().read(true).share_mode(0x1 | 0x2).open(&files[0]).unwrap();
    let unwritten = t.downloads.download(&e.id, &count).err().map(|e| e.to_string());
    drop(held);
    c.check(
        "downloads: a file that can't be written is said in Python's words, naming the file",
        unwritten == Some(format!("[WinError 5] Access is denied: {}", q(&files[0]))),
        &unwritten,
    );
    // (no folder can be made where a file is)
    let other = Downloads::new(t.lists.clone(), files[0].clone());
    let said = other.download(&e.id, &|_| 80).err().map(|e| e.to_string()).unwrap_or_default();
    c.check(
        "downloads: a folder that can't be made is said in Python's words, naming the folder",
        said.starts_with("[WinError ")
            && said.ends_with(&format!(": {}", q(&files[0].join(folder_name("Refused", 110))))),
        &said,
    );
}

#[test]
fn test_a_downloads_names_fit_windows_path_limit() {
    let mut c = checks();
    // (names of 110 characters in a deep folder made paths over 259 characters: Use failed with Windows' words)
    let folder = testkit::session().folder("path limit");
    let deep = folder.join("d".repeat(60)).join("downloads");
    let t = TestDownloads::at(folder.clone(), deep);
    let s = Site::new(&"S".repeat(110), "S", "https://s.test/");
    let e = s_entry(&t, &s, &"N".repeat(110), &"T".repeat(30), r#"{"file": "N"}"#, &lr());
    let got = t.downloads.download(&e.id, &|_| 80);
    let lengths: Vec<usize> =
        got.as_ref().map(|(p, _)| p.iter().map(|p| p.to_string_lossy().chars().count()).collect()).unwrap_or_default();
    let all_files = got.as_ref().is_ok_and(|(p, _)| p.iter().all(|p| p.is_file()));
    c.check(
        "downloads: each downloaded file's path fits Windows' 259 characters, its name cut to the room left",
        !lengths.is_empty() && lengths.iter().all(|&n| n <= PATH_MAX) && all_files,
        &(lengths, got.err()),
    );
    let too_deep = Downloads::new(t.lists.clone(), folder.join("x".repeat(240)));
    let said = too_deep.download(&e.id, &|_| 80).err().map(|e| e.to_string()).unwrap_or_default();
    c.check(
        "downloads: a downloads folder too deep for any name is said in the app's words",
        said.starts_with("The downloads folder's path is too long"),
        &said,
    );
}

/// test_databases.py's fake_site: a made squig.link site with two entries "Aria" (files "Aria 2021" and "Aria
/// 2023"), its list read twice, an entry added before the others in between; then its entries downloaded (each file a
/// whole curve), first with a channel name that tries to reach outside the site's download folder, then two entries
/// of one name. Returns the test's downloads, the ids after the second reading, the escape's answer and the two
/// entries' files.
struct FakeSite {
    t: TestDownloads,
    ids: Vec<String>,
    escape: Result<Vec<std::path::PathBuf>, DownloadError>,
    paths_a: Vec<std::path::PathBuf>,
    paths_b: Vec<std::path::PathBuf>,
}

fn fake_site() -> FakeSite {
    let t = TestDownloads::new("fake site");
    let aria = vec![
        v(r#"{"kind": "measurement", "name": "Aria", "sub": "Moondrop", "tag": "Fake", "ref": {"file": "Aria 2021"}}"#),
        v(r#"{"kind": "measurement", "name": "Aria", "sub": "Moondrop", "tag": "Fake", "ref": {"file": "Aria 2023"}}"#),
    ];
    let escape_conf = with(&conf(), "channels", v(r#"["L", "\\..\\..\\..\\escape"]"#));
    t.load(&[&site()], Some(&aria), Some(&escape_conf), true);
    let mut more = vec![v(
        r#"{"kind": "measurement", "name": "Blessing", "sub": "Moondrop", "tag": "Fake", "ref": {"file": "B"}}"#,
    )];
    more.extend(aria.iter().cloned());
    let ids: Vec<String> =
        t.load(&[&site()], Some(&more), Some(&escape_conf), true).iter().map(|e| e.id.clone()).collect();
    let escape = t.downloads.download(&ids[1], &|_| 99).map(|(p, _)| p);
    // (the channels changed in the site's settings: the lists made again with them)
    t.load(&[&site()], Some(&more), None, true);
    let paths_a = t.downloads.download(&ids[1], &|_| 99).map(|(p, _)| p).unwrap();
    let paths_b = t.downloads.download(&ids[2], &|_| 99).map(|(p, _)| p).unwrap();
    FakeSite { t, ids, escape, paths_a, paths_b }
}

#[test]
fn test_channel_names_kept_inside() {
    let mut c = checks();
    let f = fake_site();
    let site_dir = f.t.downloads.folder().join(folder_name("Fake site", 110));
    let msg_escape = match &f.escape {
        Ok(p) if !p.is_empty() && p.iter().all(|p| base::files::inside(p, &site_dir)) => "kept inside".to_owned(),
        other => format!("{other:?}"),
    };
    c.check(
        "databases: a site's channel names can't reach outside its download folder",
        msg_escape == "kept inside",
        &msg_escape,
    );
}

#[test]
fn test_same_named_entries_own_files() {
    let mut c = checks();
    let f = fake_site();
    let disjoint = f.paths_a.iter().all(|p| !f.paths_b.contains(p));
    c.check(
        "databases: two entries of one name get their own files",
        f.paths_a.len() == 2 && disjoint && f.paths_a.iter().all(|p| p.to_string_lossy().contains("Aria 2021")),
        &(&f.paths_a, &f.paths_b),
    );
}

#[test]
fn test_cut_off_copy_fetched_again() {
    let mut c = checks();
    // a copy from before that isn't a whole curve is fetched again (an interrupted download was reused forever)
    let f = fake_site();
    base::files::write_atomic(&f.paths_a[0], b"20 1\n30 2\n").unwrap();
    let before = f.t.web.asked().len();
    let got = f.t.downloads.download(&f.ids[1], &|t| t.lines().count());
    let fetched = f.t.web.asked().len() - before;
    let whole = base::files::read(&f.paths_a[0]).unwrap_or_default();
    c.check(
        "databases: a cut-off copy is fetched again (a whole one is reused)",
        got.is_ok() && fetched == 1 && whole.matches('\n').count() == 80,
        &(fetched, whole.matches('\n').count()),
    );
}

#[test]
fn test_curve_files_added_and_downloaded() {
    let mut c = checks();
    // (test_files_survive.py's downloads part: a download written in one step, and a damaged copy fetched again)
    let t = TestDownloads::new("downloaded curve");
    let s = Site::new("S", "S", "https://s.test/");
    let e = s_entry(&t, &s, "N", "S", r#"{"file": "N"}"#, &["L".to_owned()]);
    let cut = testkit::saved_under_cut(&t.folder, || {
        t.downloads.download(&e.id, &|_| 80).map(|_| ()).map_err(std::io::Error::other)
    });
    c.check(
        "downloaded curve: a power cut in the middle of a download leaves no file and no temporary file",
        cut.changed.is_empty() && cut.left.is_empty() && cut.error.is_some(),
        &cut,
    );
    let paths = t.downloads.download(&e.id, &|t| t.lines().count()).map(|(p, _)| p).unwrap();
    // (cut off: a copy from before the downloads were whole)
    base::files::write_atomic(&paths[0], &curve().as_bytes()[..30]).unwrap();
    let got = t.downloads.download(&e.id, &|t| t.lines().count()).map(|(p, _)| p).unwrap();
    let text = base::files::read(&got[0]).unwrap_or_default().replace("\r\n", "\n");
    c.check(
        "downloaded curve: a damaged copy is downloaded again whole",
        text == curve(),
        &base::words::cut(&text, 40),
    );
}

#[test]
fn an_entrys_files_download_eight_at_a_time() {
    let mut c = checks();
    // (BE-DL-02: 8 requests at a time, as 1.7.17's pool of 8. An entry with 3 numbered samples of 8 channels asks 24
    // files in its first try: the stand-in holds every fetch, 8 wait, and no 9th starts until one of them ends)
    let t = TestDownloads::new("eight at a time");
    let channels: Vec<String> = (1..=8).map(|i| format!("c{i}")).collect();
    let s = Site::new("S", "S", "https://s.test/");
    let e = s_entry(&t, &s, "N", "S", r#"{"file": "N", "samples": 3}"#, &channels);
    t.web.hold();
    let (eight, nine, got) = std::thread::scope(|scope| {
        let use_ = scope.spawn(|| t.downloads.download(&e.id, &|_| 99));
        let eight = t.web.wait_for_waiting(8, testkit::seconds(5.0));
        // (a wait for what must not happen: a 9th fetch would join the 8 at once)
        let nine = t.web.wait_for_waiting(9, testkit::seconds(0.2));
        t.web.release();
        (eight, nine, use_.join().unwrap())
    });
    c.check(
        "downloads: an entry's files download 8 at a time",
        eight.is_ok() && nine == Err(8) && got.as_ref().is_ok_and(|(p, _)| p.len() == 24),
        &(eight, nine, got.map(|(p, _)| p.len())),
    );
}

#[test]
fn use_of_an_entry_the_lists_no_longer_have_or_whose_database_has_no_settings() {
    let mut c = checks();
    // (BE-DB-12: no Python test had these words; the recorded cases of downloads.json hold 1.7.17's)
    let t = TestDownloads::new("entry gone");
    let gone = t.downloads.download("abcdef123456", &|_| 99).map(|_| ());
    let info = t.lists.entry_info("abcdef123456");
    let entries = t.load(&[&site()], None, Some(&Value::Null), true);
    let no_data = t.downloads.download(&named(&entries, "Truthear Gate").id, &|_| 99).map(|_| ());
    c.check(
        "downloads: Use of an entry the lists no longer have, or of a database whose lists hold no settings of its \
         graph tool, says how to update the lists",
        gone == Err(DownloadError::Words(databases::NOT_FOUND.to_owned()))
            && info == Err(databases::NOT_FOUND.to_owned())
            && no_data == Err(DownloadError::Words(databases::NO_DATA.to_owned()))
            && t.web.asked().is_empty(),
        &(gone, info, no_data),
    );
}

#[test]
fn a_list_only_entry_makes_no_folder_and_asks_nothing() {
    let mut c = checks();
    // (BE-DL-06: the app never goes around a refusal: an entry with a link is answered before anything is made or
    // asked, also when a copy downloaded before is on this PC)
    let t = TestDownloads::new("no folder for a list-only entry");
    let entries = t.load(&[&marked()], None, None, true);
    let gate = named(&entries, "Truthear Gate");
    let earlier = t.downloads.folder().join("Fake site");
    base::files::make_folder(&earlier).unwrap();
    let copy = earlier.join("Truthear Gate (Fake) L.txt");
    base::files::write_atomic(&copy, curve().as_bytes()).unwrap();
    let got = t.downloads.download(&gate.id, &|_| 99);
    let (files, folders) = tree(t.downloads.folder());
    c.check(
        "downloads: Use of an entry of a list-only database answers with the entry to trace before anything is made \
         or asked, a copy from before on this PC too",
        got == Err(DownloadError::ListOnly(ListOnly { id: gate.id.clone(), message: browse_note("Fake site") }))
            && t.web.asked().is_empty()
            && folders == ["Fake site"]
            && files.len() == 1,
        &(got, folders, files.keys().collect::<Vec<_>>()),
    );
}
