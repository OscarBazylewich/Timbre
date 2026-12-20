//! The record of where the app's files came from, data\eq\sources.json (rigs.py's sources, record_source and
//! forget_source): its part of tests\eq\test_files_survive.py (a power cut in the middle of a save, damaged files),
//! and a damaged one read as no records with no error and nothing set aside (a cache of a kind: BE-SAFE-02).

mod common;

use base::files;
use base::pyjson::{self, Dict, Value};
use common::damaged;
use store::sources::Sources;
use testkit::{checks, saved_under_cut, session};

fn it() -> Dict {
    match pyjson::loads(r#"{"site_url": "https://a/", "site": "A", "sub": "", "name": "N", "kind": "measurement"}"#) {
        Ok(Value::Dict(d)) => d,
        _ => unreachable!("an object"),
    }
}

#[test]
fn sources_through_a_power_cut_and_damaged() {
    let mut c = checks();
    let folder = session().folder("sources survive");
    let s = Sources::new(folder.join("sources.json"));
    s.record(&["N.txt".to_owned()], &it());
    c.check("sources: the save writes the file", s.path().is_file(), &s.path());
    let cut = saved_under_cut(&folder, || {
        s.record(&["M.txt".to_owned()], &it());
        Ok(())
    });
    c.check(
        "sources: a power cut in the middle of a save leaves the file as it was, and no temporary file",
        cut.changed.is_empty() && cut.left.is_empty(),
        &cut,
    );
    let said: Vec<String> = damaged()
        .iter()
        .map(|text| {
            files::write_atomic(s.path(), text.as_bytes()).unwrap();
            // (a record never fails: a damaged file is read as none and written again)
            s.record(&["K.txt".to_owned()], &it());
            s.read().keys().cloned().collect::<Vec<_>>().join(",")
        })
        .collect();
    c.check("sources: a damaged file loads with no error", said.iter().all(|k| k == "K.txt"), &said);
}

#[test]
fn a_damaged_record_is_rebuilt_with_no_word() {
    let mut c = checks();
    let folder = session().folder("sources damaged");
    let s = Sources::new(folder.join("sources.json"));
    files::write_atomic(s.path(), b"{\"cut").unwrap();
    let read = s.read();
    s.forget(&["A.txt".to_owned()]);
    let untouched = files::read(s.path()).unwrap_or_default() == "{\"cut";
    s.record(&["A.txt".to_owned()], &it());
    let set_aside = files::take_set_aside_files_under(&folder);
    c.check(
        "sources: a damaged record of where files came from is read as none, left as it is until the next record \
         writes it again, and nothing is set aside or said",
        read.is_empty() && untouched && s.read().contains_key("A.txt") && set_aside.is_empty(),
        &(read, untouched, set_aside),
    );
    let rec = s.read();
    c.check(
        "sources: a record keeps the source's parts that aren't null, in their order (site_url, site, sub, name, rig, of)",
        rec.get("A.txt").and_then(Value::as_dict).map(|d| d.keys().cloned().collect::<Vec<_>>())
            == Some(vec!["site_url".to_owned(), "site".to_owned(), "sub".to_owned(), "name".to_owned()]),
        &rec,
    );
}
