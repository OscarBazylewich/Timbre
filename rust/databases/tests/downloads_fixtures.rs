//! The downloads against what the Python app does today (tests/fixtures/downloads.json, recorded by
//! rust/tools/record_downloads_fixtures.py from a copy of python-final, with answers made there in place of the
//! internet): each recorded case's downloads (the files and their names in the downloads folder, cut to the length of
//! its path; the addresses asked; the bytes written; the words of each failure; refusals, marks and links), db_entry's
//! answers, and Find…'s rows. Words, names, addresses, bytes and ids exactly. Three edges have a check of their own: a
//! page that is not a curve beside refusals, an old mark beside the copies on this PC, and the 32 points of a whole
//! curve.

mod downloads_kit;
mod lists_kit;

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use base::pyjson::{self, Dict, Style, Value};
use databases::{DownloadError, Entry, LIST_VERSION, Rows, Site};
use downloads_kit::*;
use lists_kit::{FIXED_TIME, same, site_of};
use testkit::checks;

fn fx() -> &'static Value {
    testkit::fixture(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures").join("downloads.json"))
}

fn part(name: &str) -> &'static Value {
    fx().get(name).unwrap_or_else(|| panic!("the fixture has no {name}"))
}

fn s(v: &Value) -> &str {
    v.as_str().expect("a text in the fixture")
}

fn text(v: &Value) -> String {
    pyjson::dumps(v, &Style { ensure_ascii: false, ..Style::COMPACT })
}

/// A recorded answer as the stand-in gives it ({"curve": true} is the fixture's curve).
fn reply(a: &Value) -> Reply {
    if a.get("curve").is_some() {
        Reply::Text(s(part("curve")).to_owned())
    } else if let Some(t) = a.get("text") {
        Reply::Text(s(t).to_owned())
    } else if let Some(code) = a.get("status").and_then(Value::as_i64) {
        Reply::Status(code as u16)
    } else {
        Reply::Fails(s(a.get("words").expect("an answer's words")).to_owned())
    }
}

/// An error as the recorder kept it: (kind, the service's words, the entry of a list-only answer).
fn error_of(e: &DownloadError) -> (String, String, Option<String>) {
    match e {
        DownloadError::ListOnly(lo) => ("ListOnly".to_owned(), lo.message.clone(), Some(lo.id.clone())),
        DownloadError::Offline(words) => ("Offline".to_owned(), words.clone(), None),
        DownloadError::Missing(_) => ("KeyError".to_owned(), e.to_string(), None),
        // (the app's words and Python's ValueError, TypeError and OSError alike: their words are what is said)
        DownloadError::Words(words) => ("Words".to_owned(), words.clone(), None),
    }
}

/// 1.7.17's words with what the owner changed in them: Trace on the rows without a download (2026-12-18), which
/// 1.7.17's words call Use; and no "…" after a control's name (Find, Sources).
fn as_now(words: &str) -> String {
    words
        .replace("blocks direct downloads. Click Use to open", "blocks direct downloads. Click Trace to open")
        .replace("Find… › Sources…", "Find › Sources")
}

fn same_error(got: &DownloadError, want: &Value) -> bool {
    let (kind, words, id) = error_of(got);
    let raised = s(want.get("raises").unwrap());
    let kind_ok = match kind.as_str() {
        "Words" => !matches!(raised, "ListOnly" | "Offline" | "KeyError"),
        other => other == raised,
    };
    kind_ok && words == as_now(s(want.get("words").unwrap())) && id.as_deref() == want.get("id").and_then(Value::as_str)
}

/// The case's database's list written into the lists file as the recorder wrote it, and loaded.
fn load_case(t: &TestDownloads, site: &Site, items: &Value, conf: &Value) {
    let mut record = Dict::new();
    record.insert("time".to_owned(), Value::Float(FIXED_TIME));
    record.insert("items".to_owned(), items.clone());
    record.insert("conf".to_owned(), conf.clone());
    record.insert("v".to_owned(), Value::Int(LIST_VERSION));
    let mut cache = Dict::new();
    cache.insert(site.url.clone(), Value::Dict(record));
    base::files::write_json(&t.lists.files().lists, &Value::Dict(cache), None).unwrap();
    t.lists.refresh_now(std::slice::from_ref(site), false);
}

/// One recorded case replayed: a line for each thing that differs (None: the test's folder is too long for the case's
/// downloads folder).
fn replay(case: &Value) -> Option<Vec<String>> {
    let name = s(case.get("name").unwrap());
    let len = case.get("folder").and_then(Value::as_i64).unwrap() as usize;
    let t = TestDownloads::with_downloads_folder("case", len)?;
    let mut wrong = Vec::new();
    if let Some(marks) = case.get("marks").filter(|m| !m.is_null()) {
        let style = Style::COMPACT;
        base::files::write_atomic(&t.lists.files().marks, pyjson::dumps(marks, &style).as_bytes()).unwrap();
    }
    for (rel, body) in case.get("before").and_then(Value::as_dict).into_iter().flatten() {
        let path = t.downloads.folder().join(rel);
        base::files::make_folder(path.parent().unwrap()).unwrap();
        base::files::write_atomic(&path, s(body).as_bytes()).unwrap();
    }
    let site = site_of(case.get("site").unwrap());
    load_case(&t, &site, case.get("items").unwrap(), case.get("conf").unwrap());
    let ids: Vec<String> = t.lists.items().iter().map(|e| e.id.clone()).collect();
    let want_ids: Vec<&str> = case.get("ids").and_then(Value::as_list).unwrap().iter().map(s).collect();
    if ids != want_ids {
        wrong.push(format!("{name}: ids {ids:?}"));
    }
    let set = |change: &Value| {
        if let Some(answers) = change.get("answers").and_then(Value::as_dict) {
            t.web.set_answers(answers.iter().map(|(u, a)| (u.clone(), reply(a))).collect());
        }
        if let Some(a) = change.get("otherwise") {
            t.web.otherwise(reply(a));
        }
        if let Some(off) = change.get("offline").and_then(Value::as_bool) {
            t.lists.net().set_offline(off);
        }
    };
    set(case);
    let written = s(part("written"));
    for (n, step) in case.get("steps").and_then(Value::as_list).unwrap().iter().enumerate() {
        let at = format!("{name}, step {n}");
        set(step.get("set").unwrap());
        t.web.take_asked();
        let entry = step.get("entry").unwrap();
        let id = match entry.as_i64() {
            Some(i) => ids.get(i as usize).cloned().unwrap_or_default(),
            None => s(entry).to_owned(),
        };
        if id != s(step.get("id").unwrap()) {
            wrong.push(format!("{at}: the entry's id {id}"));
        }
        let got = t.downloads.download(&id, &|text| text.matches('\n').count());
        let want = step.get("got").unwrap();
        match (&got, want.get("files").and_then(Value::as_list), want.get("error")) {
            (Ok((paths, _)), Some(files), None) => {
                let names: Vec<String> = paths.iter().map(|p| rel(p, t.downloads.folder())).collect();
                if names.iter().map(String::as_str).ne(files.iter().map(s)) {
                    wrong.push(format!("{at}: files {names:?}"));
                }
            }
            (Err(e), None, Some(err)) if same_error(e, err) => {}
            (g, _, _) => wrong.push(format!("{at}: got {:?}", g.as_ref().map(|(p, _)| p))),
        }
        let asked = t.web.take_asked();
        if asked.iter().map(String::as_str).ne(step.get("asked").and_then(Value::as_list).unwrap().iter().map(s)) {
            wrong.push(format!("{at}: asked {asked:?}"));
        }
        let (files, folders) = tree(t.downloads.folder());
        let want_files: BTreeMap<String, String> = step
            .get("files")
            .and_then(Value::as_dict)
            .unwrap()
            .iter()
            .map(|(p, body)| (p.clone(), body.as_str().unwrap_or(written).to_owned()))
            .collect();
        let got_files: BTreeMap<String, String> =
            files.into_iter().map(|(p, b)| (p, String::from_utf8_lossy(&b).into_owned())).collect();
        if got_files != want_files {
            wrong.push(format!("{at}: files there {:?}", got_files.keys().collect::<Vec<_>>()));
        }
        if folders.iter().map(String::as_str).ne(step.get("folders").and_then(Value::as_list).unwrap().iter().map(s)) {
            wrong.push(format!("{at}: folders {folders:?}"));
        }
        let marks = std::fs::read(&t.lists.files().marks).ok().map(|b| String::from_utf8_lossy(&b).into_owned());
        if marks.as_deref() != step.get("marks").and_then(Value::as_str) {
            wrong.push(format!("{at}: marks {marks:?}"));
        }
        let links: Vec<Value> = t
            .lists
            .items()
            .iter()
            .map(|e| {
                Value::List(vec![
                    Value::from(e.kind.as_str()),
                    Value::from(e.name.as_str()),
                    e.link.as_deref().map_or(Value::Null, Value::from),
                ])
            })
            .collect();
        if text(&Value::List(links.clone())) != text(step.get("links").unwrap()) {
            wrong.push(format!("{at}: links {}", text(&Value::List(links))));
        }
        let lines: Vec<Value> = t.lists.status().sites.iter().map(|l| Value::Bool(l.list_only)).collect();
        if Value::List(lines.clone()) != *step.get("list only").unwrap() {
            wrong.push(format!("{at}: list only {lines:?}"));
        }
    }
    Some(wrong)
}

/// The recorded cases of a group replayed: what differs (a group with no recorded case too), and the cases this PC's
/// test folder is too long for.
fn group(name: &str) -> (Vec<String>, Vec<String>) {
    let mut wrong = Vec::new();
    let mut skipped = Vec::new();
    let cases: Vec<&Value> = part("downloads")
        .as_list()
        .unwrap()
        .iter()
        .filter(|c| c.get("group").and_then(Value::as_str) == Some(name))
        .collect();
    if cases.is_empty() {
        wrong.push(format!("no recorded case in the group {name:?}"));
    }
    for case in cases {
        match replay(case) {
            Some(w) => wrong.extend(w),
            None => skipped.push(s(case.get("name").unwrap()).to_owned()),
        }
    }
    (wrong, skipped)
}

/// A group's check, or its skip when this PC's test folder is too long for one of its cases' downloads folders.
fn check_group(c: &mut testkit::Checks, group_name: &str, check_name: &str) {
    let (wrong, skipped) = group(group_name);
    if skipped.is_empty() {
        c.check(check_name, wrong.is_empty(), &wrong);
    } else {
        c.skipped(
            &format!("this PC's test folder is too long for the downloads folders of {skipped:?}"),
            &[check_name],
        );
    }
}

#[test]
fn downloaded_files_as_today() {
    let mut c = checks();
    check_group(
        &mut c,
        "files",
        "downloads: each recorded download's files as 1.7.17 makes them: channels, numbered samples then plain names, \
         the measurements/ folder tried first once found, seating sets, entries of one name, AutoEq's CSV, targets, \
         channel names made safe, names cut to Windows' 259 characters (outside ASCII too), whole copies used again, a \
         cut-off one fetched again; the addresses asked and the bytes written",
    );
}

#[test]
fn download_failures_as_today() {
    let mut c = checks();
    check_group(
        &mut c,
        "failures",
        "downloads: each recorded failure in 1.7.17's words: missing there, couldn't download, offline with no copy, \
         the entry gone from the lists, the database's settings missing, parts missing or of another type in a damaged \
         lists file; nothing asked that 1.7.17 didn't ask",
    );
}

#[test]
fn refusals_as_today() {
    let mut c = checks();
    check_group(
        &mut c,
        "refusals",
        "list only: each recorded refusal as 1.7.17 takes it: HTTP 401 or 403 for every address makes the database \
         list only at once with its entries' links and its mark (beside another process's), some addresses only or \
         AutoEq's is an error, a mark 8 days old goes when the website answers a download that works, a database \
         marked by the app or of a recent mark answers before anything is asked",
    );
}

#[test]
fn a_page_that_is_not_a_curve_beside_refusals_is_no_refusal() {
    let mut c = checks();
    check_group(
        &mut c,
        "page beside refusals",
        "list only: a page that is not a curve from one address, with HTTP 403 from the others, is no refusal, as \
         1.7.17 takes it: \"Couldn't download …\", no mark and no links",
    );
}

#[test]
fn an_old_mark_stays_when_only_the_copies_on_this_pc_are_used() {
    let mut c = checks();
    check_group(
        &mut c,
        "old mark and copies",
        "list only: a mark 8 days old stays when a download uses only the copies on this PC and asks the site \
         nothing, as 1.7.17 keeps it",
    );
}

#[test]
fn an_old_mark_stays_when_the_site_answers_only_a_failure() {
    let mut c = checks();
    check_group(
        &mut c,
        "old mark, a copy and a failure",
        "list only: a mark 8 days old stays when a download takes one channel from a whole copy on this PC and the \
         site answers HTTP 404 for the other, as 1.7.17 keeps it (the copy's channel is the download)",
    );
}

#[test]
fn a_whole_curve_is_32_points() {
    let mut c = checks();
    check_group(
        &mut c,
        "whole at 32 points",
        "downloads: 32 points make a whole curve, as 1.7.17 counts them: a copy of 32 points is used again and one of \
         31 fetched again; a page of 32 points is kept and one of 31 is not",
    );
}

/// The tests' lists (tests\fixtures\db) in use, as the recorder had them: the databases the app knows for each.
fn tests_lists(name: &str) -> lists_kit::TestLists {
    let t = lists_kit::studio_lists(name);
    let known = databases::known_sites();
    let sites: Vec<Site> = databases::load_cache(&t.lists.files().lists)
        .keys()
        .map(|u| known.iter().find(|s| s.url == *u).unwrap_or_else(|| panic!("no database {u}")).clone())
        .collect();
    t.lists.refresh_now(&sites, false);
    t
}

#[test]
fn entries_for_the_wait_as_today() {
    let mut c = checks();
    let mut wrong = Vec::new();
    for case in part("entries").as_list().unwrap() {
        let name = s(case.get("name").unwrap());
        let lists = if case.get("site").is_some() {
            let t = TestDownloads::new("entries");
            load_case(&t, &site_of(case.get("site").unwrap()), case.get("items").unwrap(), case.get("conf").unwrap());
            t.lists.clone()
        } else {
            tests_lists("entries of the tests' lists").lists.clone()
        };
        for (id, want) in case
            .get("ids")
            .and_then(Value::as_list)
            .unwrap()
            .iter()
            .zip(case.get("answers").and_then(Value::as_list).unwrap())
        {
            let got = match lists.entry_info(s(id)) {
                Ok(e) => {
                    let mut d = Dict::new();
                    d.insert("entry".to_owned(), pyjson::to_value(&e).unwrap());
                    Value::Dict(d)
                }
                Err(words) => {
                    let mut d = Dict::new();
                    d.insert("error".to_owned(), Value::Str(words));
                    Value::Dict(d)
                }
            };
            let mut want = want.clone();
            if let Value::Dict(d) = &mut want
                && let Some(Value::Str(words)) = d.get("error").cloned()
            {
                d.insert("error".to_owned(), Value::Str(as_now(&words)));
            }
            if !same(&got, &want) {
                wrong.push(format!("{name}: {} / {}", text(&got), text(&want)));
            }
        }
    }
    c.check(
        "lists: one entry by its id for the wait for a graph screenshot as 1.7.17 gives it (its link, site_page for a \
         link that is only the database's page), and the words for an id the lists don't have",
        wrong.is_empty() && part("entries").as_list().is_some_and(|l| l.len() == 3),
        &wrong,
    );
}

/// Rows in the recorder's form: [id, kind, name, sub, site, link, rig, form].
fn rows_value(rows: &[databases::Row]) -> Value {
    Value::List(
        rows.iter()
            .map(|r| {
                Value::List(vec![
                    Value::from(r.id.as_str()),
                    Value::from(r.kind.as_str()),
                    Value::from(r.name.as_str()),
                    Value::from(r.sub.as_str()),
                    Value::from(r.site.as_str()),
                    r.link.as_deref().map_or(Value::Null, Value::from),
                    Value::from(r.rig.as_str()),
                    Value::from(r.form.as_str()),
                ])
            })
            .collect(),
    )
}

#[test]
fn finds_rows_as_today() {
    let mut c = checks();
    let recorded = part("rows");
    let t = tests_lists("rows");
    let rows = Rows::new();
    let plain = rows.of(&t.lists, None);
    let plain_again = rows.of(&t.lists, None);
    let rig = |e: &Entry| format!("{}?", base::words::cut(&e.tag, 2));
    let tagged = rows.of(&t.lists, Some(&rig));
    let tagged_again = rows.of(&t.lists, Some(&rig));
    // (the lists made again: new rows)
    let before = t.lists.status().changes;
    let sites: Vec<Site> = t
        .lists
        .status()
        .sites
        .iter()
        .map(|l| databases::known_sites().into_iter().find(|s| s.url == l.url).unwrap())
        .collect();
    t.lists.refresh_now(&sites, false);
    let remade = rows.of(&t.lists, Some(&rig));
    c.check(
        "lists: Find…'s rows of every entry as 1.7.17 makes them (id, kind, name, maker, database, link, rig tag, \
         device type), made once per list and again when the lists change",
        text(&rows_value(&plain)) == text(recorded.get("plain").unwrap())
            && text(&rows_value(&tagged)) == text(recorded.get("with rig").unwrap())
            && recorded.get("plain again is the same") == Some(&Value::Bool(true))
            && recorded.get("with rig again is the same") == Some(&Value::Bool(true))
            && Arc::ptr_eq(&plain, &plain_again)
            && Arc::ptr_eq(&tagged, &tagged_again)
            && t.lists.status().changes > before
            && !Arc::ptr_eq(&tagged, &remade)
            && *remade == *tagged
            && plain.len() > 40,
        &(plain.len(), tagged.first(), recorded.get("plain").and_then(Value::as_list).map(|l| l.len())),
    );
    let empty = recorded.get("empty kind").unwrap();
    let e = TestDownloads::new("empty kind");
    load_case(&e, &site(), empty.get("items").unwrap(), &conf());
    let rows = Rows::new().of(&e.lists, None);
    let kinds: Vec<&str> = rows.iter().map(|r| r.kind.as_str()).collect();
    c.check(
        "lists: an entry whose kind is empty text has its row in Find…, with no kind letter (1.7.17's rows stopped at \
         it with an IndexError, and Find… listed no online entry)",
        empty.get("error").and_then(|e| e.get("raises")).and_then(Value::as_str) == Some("IndexError")
            && kinds == ["m", "m", ""]
            && rows.iter().any(|r| r.name == "No kind" && r.kind.is_empty()),
        &kinds,
    );
}
