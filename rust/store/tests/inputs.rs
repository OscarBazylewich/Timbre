//! Your targets and measurements (tests\eq\test_inputs.py, ported): the device's name read from its files' names,
//! targets told apart from measurements by name, files added under names Windows accepts (a different file of the same
//! name never replaced: the new set is numbered as one device), files that aren't curves refused, removing and moving
//! only by a file's name (never the folder) and never onto a different file, and a file in use for a moment still
//! removed. Also the curve files' parts of tests\eq\test_files_survive.py (a power cut while files are added) and
//! test_local_files_hostile.py (no free number left; a file you chose of gigabytes, read as a Use reads its files),
//! and the settings and records an add, a Use and a move leave.
//!
//! Each test works in a Targets and Measurements folder pair of its own (tests run side by side).

mod common;

use std::os::windows::fs::OpenOptionsExt;
use std::path::Path;
use std::time::Duration;

use base::files;
use base::pyjson::{self, Dict, Value};
use common::curve;
use store::inputs::{self, Added, Inputs, Kind};
use store::sources::Sources;
use testkit::{checks, saved_under_cut, session};

/// Targets and Measurements of a test's own.
fn folders(name: &str) -> (Inputs, std::path::PathBuf) {
    let top = session().folder(name);
    (Inputs::new(top.join("Targets"), top.join("Measurements")), top)
}

fn add(inp: &Inputs, kind: Kind, files: &[(&str, &str)]) -> Result<Vec<String>, String> {
    let files: Vec<(String, String)> = files.iter().map(|(n, c)| ((*n).to_owned(), (*c).to_owned())).collect();
    inp.add_files(kind, &files).map_err(|e| e.to_string())
}

fn names(folder: &Path) -> Vec<String> {
    let mut out: Vec<String> = std::fs::read_dir(folder)
        .map(|r| r.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect())
        .unwrap_or_default();
    out.sort();
    out
}

#[test]
fn device_name_from_seating_files() {
    let mut c = checks();
    c.check(
        "files: device name from seating files",
        inputs::device_name(&["GATe Wide L1.txt", "GATe Wide R5.txt"]) == "GATe Wide"
            && inputs::device_name::<&str>(&[]).is_empty(),
        &(),
    );
    // (one ticked file of an IEM is still that IEM)
    c.check(
        "files: one seating file names its device like several do",
        inputs::device_name(&["GATe Wide L1.txt"]) == "GATe Wide" && inputs::device_name(&["HD 600.txt"]) == "HD 600",
        &inputs::device_name(&["GATe Wide L1.txt"]),
    );
}

#[test]
fn targets_told_apart_by_name() {
    let mut c = checks();
    let kinds: Vec<Kind> =
        ["Harman IE 2019.txt", "JM-1.txt", "HD600.txt"].iter().map(|n| inputs::guess_kind(n)).collect();
    c.check("files: targets told apart by name", kinds == [Kind::Target, Kind::Target, Kind::Measurement], &kinds);
}

#[test]
fn odd_names_stored_safely() {
    let mut c = checks();
    let (inp, _) = folders("odd names");
    let curve = curve();
    let stored: Vec<Result<Vec<String>, String>> =
        [" .txt", "CON", "x.exe"].iter().map(|n| add(&inp, Kind::Measurement, &[(n, &curve)])).collect();
    c.check(
        "files: odd names stored safely",
        stored == [Ok(vec!["file.txt".to_owned()]), Ok(vec!["_CON.txt".to_owned()]), Ok(vec!["x.exe.txt".to_owned()])],
        &stored,
    );
}

#[test]
fn not_a_curve_refused() {
    let mut c = checks();
    let (inp, _) = folders("not a curve");
    c.check(
        "files: a file that isn't a curve is refused",
        add(&inp, Kind::Measurement, &[("x.txt", "hello")]).is_err(),
        &(),
    );
}

#[test]
fn one_line_repeated_refused() {
    let mut c = checks();
    let (inp, _) = folders("one line");
    let text = "1000 80\n".repeat(500);
    c.check("files: one line repeated isn't a curve", add(&inp, Kind::Measurement, &[("x.txt", &text)]).is_err(), &());
}

#[test]
fn remove_or_move_needs_a_name() {
    let mut c = checks();
    let (inp, _) = folders("needs a name");
    add(&inp, Kind::Target, &[("T.txt", &curve())]).unwrap();
    let blank: Vec<String> = ["", ".", ".."]
        .iter()
        .flat_map(|n| {
            [inp.remove_file(Kind::Target, n).err(), inp.move_file(Kind::Target, n).err()]
                .into_iter()
                .map(|e| e.map(|e| e.to_string()).unwrap_or_default())
        })
        .collect();
    let left = names(inp.folder(Kind::Target));
    c.check(
        "files: removing or moving needs a file name (never the folder itself)",
        blank.iter().all(|w| w == "Missing file name") && inp.folder(Kind::Target).is_dir() && !left.is_empty(),
        &(blank, left),
    );
}

#[test]
fn database_measurements_named() {
    let mut c = checks();
    let named = [
        inputs::device_name(&["Foo (Bar) 1 L.txt", "Foo (Bar) 1 R.txt", "Foo (Bar) 2 L.txt"]),
        inputs::device_name(&["Foo (Bar) 1 L.txt", "Foo (Bar) 1 R.txt"]),
        inputs::device_name(&["IE 900 L.txt", "IE 900 R.txt"]),
    ];
    c.check(
        "files: a database's several measurements (\"Foo 1 L\", \"Foo 2 L\"), or one of them, are named Foo; a \
         model's own number stays",
        named == ["Foo (Bar)", "Foo (Bar)", "IE 900"],
        &named,
    );
}

#[test]
fn file_in_use_removed_once_free() {
    let mut c = checks();
    // A file in use for a moment (a curves load reading it) is still removed: Undo's removal failed so once. (As the old
    // check was: the file held open by this process and let go after 0.3 s, while remove_file tries again for about a
    // second.)
    let (inp, _) = folders("in use");
    let folder = inp.folder(Kind::Measurement).to_path_buf();
    files::make_folder(&folder).unwrap();
    let p = folder.join("Busy for a moment L.txt");
    files::write_atomic(&p, b"20 0\n20000 0\n").unwrap();
    // (held as a program reading it holds it: others may read and write it, not remove it)
    let held = std::fs::OpenOptions::new().read(true).share_mode(0x1 | 0x2).open(&p).unwrap();
    let let_go = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(300));
        drop(held);
    });
    let gone = inp.remove_file(Kind::Measurement, "Busy for a moment L.txt").map(|()| !p.exists());
    let_go.join().unwrap();
    c.check(
        "files: one in use for a moment (being read) is removed once it's free, not left behind",
        matches!(gone, Ok(true)),
        &gone,
    );
}

/// Windows' own errors as the page shows them: Python's words with the file named, as 1.7.17 said them ("Access is
/// denied. (os error 5)" named none).
#[test]
fn a_file_windows_refuses_is_named() {
    let mut c = checks();
    // (no folder can be made where a file is)
    let top = session().folder("words of refusals");
    let in_the_way = top.join("Targets");
    files::write_atomic(&in_the_way, b"a file").unwrap();
    let inp = Inputs::new(in_the_way.clone(), top.join("Measurements"));
    let curve = curve();
    let q = |p: &Path| base::words::repr(&p.to_string_lossy());
    let no_folder = add(&inp, Kind::Target, &[("Flat.txt", &curve)]);
    add(&inp, Kind::Measurement, &[("Held L.txt", &curve)]).unwrap();
    let held_path = top.join("Measurements").join("Held L.txt");
    let no_move_to = inp.move_file(Kind::Measurement, "Held L.txt").map_err(|e| e.to_string());
    let exists = format!("[WinError 183] Cannot create a file when that file already exists: {}", q(&in_the_way));
    c.check(
        "files: an add or a move into a folder that can't be made is said in Python's words, naming the folder",
        no_folder.as_ref().err() == Some(&exists) && no_move_to.as_ref().err() == Some(&exists),
        &(&no_folder, &no_move_to),
    );
    // (held as a program reading it holds it: others may read and write it, not remove or replace it)
    let inp = Inputs::new(top.join("Targets 2"), top.join("Measurements"));
    let held = std::fs::OpenOptions::new().read(true).share_mode(0x1 | 0x2).open(&held_path).unwrap();
    let added = add(&inp, Kind::Measurement, &[("Held L.txt", &curve)]);
    let removed = inp.remove_file(Kind::Measurement, "Held L.txt").map_err(|e| e.to_string());
    let moved = inp.move_file(Kind::Measurement, "Held L.txt").map_err(|e| e.to_string());
    drop(held);
    let in_use = "The process cannot access the file because it is being used by another process";
    let to = top.join("Targets 2").join("Held L.txt");
    c.check(
        "files: a file another program holds is said in Python's words, naming it, when it can't be written, removed \
         or moved (a move names both)",
        added.as_ref().err() == Some(&format!("[WinError 5] Access is denied: {}", q(&held_path)))
            && removed.as_ref().err() == Some(&format!("[WinError 32] {in_use}: {}", q(&held_path)))
            && moved.as_ref().err() == Some(&format!("[WinError 32] {in_use}: {} -> {}", q(&held_path), q(&to))),
        &(&added, &removed, &moved),
    );
    let held = files::open_exclusive(&held_path).unwrap();
    let unread = inputs::read_text(&held_path).map_err(|e| e.to_string());
    drop(held);
    let gone = top.join("Gone.txt");
    let missing = inputs::read_text(&gone).map_err(|e| e.to_string());
    c.check(
        "files: a file you chose that can't be read is said in the words of Python's open(), naming it",
        unread.as_ref().err() == Some(&format!("[Errno 13] Permission denied: {}", q(&held_path)))
            && missing.as_ref().err() == Some(&format!("[Errno 2] No such file or directory: {}", q(&gone))),
        &(&unread, &missing),
    );
}

/// The chain of files of the same name: a set of two "Dup" files added, one of them again (the same file: kept as it
/// is), then a set holding a different file of that name (numbered as one device); then one moved onto Targets.
#[test]
fn files_of_the_same_name() {
    let mut c = checks();
    let (inp, _) = folders("same names");
    let curve = curve();
    let other = curve.replacen("\t8", "\t7", 5);
    let first = add(&inp, Kind::Measurement, &[("Dup L1.txt", &curve), ("Dup R1.txt", &curve)]);
    let again = add(&inp, Kind::Measurement, &[("Dup L1.txt", &curve)]);
    let second =
        add(&inp, Kind::Measurement, &[("Dup L1.txt", &other), ("Dup R1.txt", &curve), ("Dup L2.txt", &other)]);
    let second_names = second.clone().unwrap_or_default();
    // a different file of the same name is never replaced: the new set is "<name> (2)", before the channel
    c.check(
        "files: a different file of the same name is kept; the new set is numbered as one device (the same file: as it is)",
        first == Ok(vec!["Dup L1.txt".to_owned(), "Dup R1.txt".to_owned()])
            && again == Ok(vec!["Dup L1.txt".to_owned()])
            && second_names == ["Dup (2) L1.txt", "Dup (2) R1.txt", "Dup (2) L2.txt"]
            && inputs::device_name(&second_names) == "Dup (2)",
        &(first, again, second),
    );
    // moving never replaces a different file of that name in the other folder
    add(&inp, Kind::Target, &[("Dup L1.txt", &other)]).unwrap();
    let moved = inp.move_file(Kind::Measurement, "Dup L1.txt").err().map(|e| e.to_string()).unwrap_or_default();
    c.check(
        "files: moving onto a different file of that name is refused, both kept",
        moved.contains("has a different")
            && inp.folder(Kind::Measurement).join("Dup L1.txt").exists()
            && inp.folder(Kind::Target).join("Dup L1.txt").exists(),
        &moved,
    );
}

#[test]
fn a_file_added_when_999_of_its_name_are_there() {
    let mut c = checks();
    // (with every number up to 999 taken by other files, the 999th was written over)
    let (inp, _) = folders("999");
    let said =
        inp.add_files_checked(Kind::Target, &[("T.txt".to_owned(), curve())], &|_, _| false).map_err(|e| e.to_string());
    let left = names(inp.folder(Kind::Target));
    c.check(
        "inputs: with no free number left the file is refused with words, nothing written over",
        said.as_ref().is_err_and(|w| w.contains("999 files of this name")) && left.is_empty(),
        &(said, left),
    );
}

#[test]
fn curve_files_added() {
    let mut c = checks();
    let (inp, _) = folders("added curve");
    let where_ = inp.folder(Kind::Target).to_path_buf();
    let curve = curve();
    add(&inp, Kind::Target, &[("T.txt", &curve)]).unwrap();
    c.check("added curve: the save writes the file", where_.join("T.txt").is_file(), &where_);
    let cut = saved_under_cut(&where_, || {
        add(&inp, Kind::Target, &[("U.txt", &curve)]).map(|_| ()).map_err(std::io::Error::other)
    });
    c.check(
        "added curve: a power cut in the middle of a save leaves the file as it was, and no temporary file",
        cut.changed.is_empty() && cut.left.is_empty(),
        &cut,
    );
}

#[test]
fn two_curve_files_added_at_once() {
    let mut c = checks();
    // (a measurement's two files are written one after the other: a cut leaves neither half)
    let (inp, top) = folders("two at once");
    let curve = curve();
    let cut = saved_under_cut(&top, || {
        add(&inp, Kind::Measurement, &[("M L.txt", &curve), ("M R.txt", &curve)])
            .map(|_| ())
            .map_err(std::io::Error::other)
    });
    c.check(
        "added curves: a power cut while two files are added leaves no half file and no temporary file",
        cut.changed.is_empty() && cut.left.is_empty(),
        &cut,
    );
}

fn settings(active: &str, excluded: &[&str]) -> Value {
    pyjson::loads(&format!(
        r#"{{"mode": "best_fit", "files": {{"active_target": "{active}", "excluded": [{}]}}}}"#,
        excluded.iter().map(|e| format!("\"{e}\"")).collect::<Vec<_>>().join(", ")
    ))
    .unwrap()
}

fn files_of(cfg: &Value) -> String {
    pyjson::dumps(cfg.get("files").unwrap(), &pyjson::Style::COMPACT)
}

#[test]
fn what_an_add_a_use_and_a_move_choose() {
    let mut c = checks();
    // (service.files_add, use and files_move: the settings they save)
    let (inp, _) = folders("what an add chooses");
    let curve = curve();
    let there = ["A L.txt", "A R.txt", "B L.txt", "B R.txt", "C L.txt", "C R.txt"].map(|n| (n, curve.as_str()));
    add(&inp, Kind::Measurement, &there).unwrap();
    let mut cfg = settings("Old.txt", &["B L.txt", "B R.txt", "C L.txt", "C R.txt"]);
    let mut after = |names: &[&str]| {
        let names: Vec<String> = names.iter().map(|n| (*n).to_owned()).collect();
        inp.use_added(&mut cfg, Kind::Measurement, &names).unwrap();
        files_of(&cfg)
    };
    let seen = [after(&["C L.txt"]), after(&["C R.txt"]), after(&["B L.txt", "C L.txt"]), after(&[])];
    c.check(
        "inputs: a measurement added is the one in use, the ticked files of its own device with it and no other's; files \
         added together are all ticked; none added changes nothing",
        seen == [
            r#"{"active_target": "Old.txt", "excluded": ["A L.txt", "A R.txt", "B L.txt", "B R.txt", "C R.txt"]}"#,
            r#"{"active_target": "Old.txt", "excluded": ["A L.txt", "A R.txt", "B L.txt", "B R.txt"]}"#,
            r#"{"active_target": "Old.txt", "excluded": ["A L.txt", "A R.txt", "B R.txt"]}"#,
            r#"{"active_target": "Old.txt", "excluded": ["A L.txt", "A R.txt", "B R.txt"]}"#,
        ],
        &seen,
    );
    let mut cfg = settings("Old.txt", &["A L.txt"]);
    inp.use_added(&mut cfg, Kind::Target, &["New.txt".to_owned()]).unwrap();
    let in_use = files_of(&cfg);
    inp.use_moved(&mut cfg, Kind::Measurement, "A L.txt").unwrap();
    let now_target = files_of(&cfg);
    c.check(
        "inputs: a target added, or a file moved to Targets, becomes the target in use",
        in_use == r#"{"active_target": "New.txt", "excluded": ["A L.txt"]}"#
            && now_target == r#"{"active_target": "A L.txt", "excluded": ["A L.txt"]}"#,
        &(in_use, now_target),
    );
    inp.use_moved(&mut cfg, Kind::Target, "C L.txt").unwrap();
    c.check(
        "inputs: a file moved to Measurements is in use as one added is",
        files_of(&cfg) == r#"{"active_target": "A L.txt", "excluded": ["A L.txt", "A R.txt", "B L.txt", "B R.txt"]}"#,
        &files_of(&cfg),
    );
    let (inp, _) = folders("use only");
    add(&inp, Kind::Measurement, &[("A L.txt", &curve), ("A R.txt", &curve), ("B L.txt", &curve)]).unwrap();
    let mut cfg = settings("T.txt", &["A R.txt"]);
    inp.use_only(&mut cfg, &["B L.txt".to_owned()]).unwrap();
    c.check(
        "inputs: a Use of a measurement ticks only its files",
        files_of(&cfg) == r#"{"active_target": "T.txt", "excluded": ["A L.txt", "A R.txt"]}"#,
        &files_of(&cfg),
    );
}

#[test]
fn an_add_keeps_or_forgets_where_its_files_came_from() {
    let mut c = checks();
    // (service.files_add and use: a source records the files' database; with none, a new file loses an old record of
    // its name, and a file the app had already keeps its record)
    let (inp, top) = folders("sources of an add");
    let sources = Sources::new(top.join("sources.json"));
    let curve = curve();
    let source: Dict = [("site_url", "https://graph.example/"), ("site", "Example 5128"), ("name", "Gate")]
        .iter()
        .map(|(k, v)| ((*k).to_owned(), Value::from(*v)))
        .collect();
    let first =
        inp.add_recorded(Kind::Measurement, &[("Traced L.txt".to_owned(), curve.clone())], Some(&source), &sources);
    let recorded = sources.read().contains_key("Traced L.txt");
    let fake: Dict = [("site", Value::from("Fake DB")), ("rig", Value::from("711"))]
        .into_iter()
        .map(|(k, v)| (k.to_owned(), v))
        .collect();
    sources.record(&["Dropped L.txt".to_owned(), "Traced L.txt".to_owned()], &fake);
    let dropped = inp.add_recorded(Kind::Measurement, &[("Dropped L.txt".to_owned(), curve.clone())], None, &sources);
    let again = inp.add_recorded(Kind::Measurement, &[("Traced L.txt".to_owned(), curve)], None, &sources);
    let after = sources.read();
    c.check(
        "inputs: an add with a source records it; a new file dropped loses an old record of its name; a file the app \
         had already keeps its record",
        recorded
            && matches!(&first, Ok(Added { created, .. }) if created == &["Traced L.txt"])
            && matches!(&dropped, Ok(Added { created, .. }) if created == &["Dropped L.txt"])
            && matches!(&again, Ok(Added { created, .. }) if created.is_empty())
            && !after.contains_key("Dropped L.txt")
            && after.contains_key("Traced L.txt"),
        &(first, dropped, again, after.keys().collect::<Vec<_>>()),
    );
    let odd: Vec<Option<Dict>> = [
        r#"{"site_url": "https://a/", "site": "A", "name": ["not", "text"], "rig": 5}"#,
        r#"{"site_url": ["x"]}"#,
        r#"{"site_url": {"x": 1}}"#,
        "5",
        "{}",
    ]
    .iter()
    .map(|t| inputs::source_of(Some(&pyjson::loads(t).unwrap())))
    .collect();
    c.check(
        "inputs: a source sent with an add keeps only its text values, and is none without a database's address",
        odd[0].as_ref().is_some_and(|d| d.keys().collect::<Vec<_>>() == ["site_url", "site"])
            && odd[1..].iter().all(Option::is_none),
        &odd,
    );
    // (Delete, and the Undo of an add: the files go for good, and their records with them)
    let removed = inp.remove_recorded(
        Kind::Measurement,
        &["Traced L.txt".to_owned(), "Dropped L.txt".to_owned(), "Never there.txt".to_owned()],
        &sources,
    );
    let left = names(inp.folder(Kind::Measurement));
    c.check(
        "inputs: files removed take their records of where they came from with them",
        removed.is_ok() && left.is_empty() && sources.read().is_empty(),
        &(removed, left, sources.read()),
    );
}

#[test]
fn the_lists_and_what_is_in_use() {
    let mut c = checks();
    let (inp, _) = folders("lists");
    let none = inp.selected(&settings("", &[])).map_err(|e| e.to_string());
    let made = inp.folder(Kind::Target).is_dir() && inp.folder(Kind::Measurement).is_dir();
    let curve = curve();
    add(&inp, Kind::Target, &[("b.txt", &curve), ("A.csv", &curve)]).unwrap();
    let no_measurement = inp.selected(&settings("b.txt", &[])).map_err(|e| e.to_string());
    c.check(
        "inputs: the folders are made when missing; \"No target selected\" and \"No measurement selected\" when one is \
         missing",
        made && none.as_ref().is_err_and(|w| w == "No target selected")
            && no_measurement.as_ref().is_err_and(|w| w == "No measurement selected"),
        &(none, no_measurement),
    );
    add(&inp, Kind::Measurement, &[("GATe L1.txt", &curve), ("GATe R1.txt", &curve)]).unwrap();
    let st = inp.state(&settings("gone.txt", &["GATe R1.txt"])).unwrap();
    c.check(
        "inputs: the lists by name; a target that is gone gives the first one in use; every measurement ticked but \
         those left out; the device named by the ticked ones",
        st.targets == ["A.csv", "b.txt"]
            && st.active_target == "A.csv"
            && st.measurements.iter().map(|m| (m.name.as_str(), m.included)).collect::<Vec<_>>()
                == [("GATe L1.txt", true), ("GATe R1.txt", false)]
            && st.device == "GATe",
        &st,
    );
}

#[test]
fn a_chosen_file_of_gigabytes_is_refused_by_its_size() {
    let mut c = checks();
    // (a file chosen under "All files" was read whole on the window's thread: the app froze or ran out of memory; a Use
    // reads its files as one you chose)
    let folder = session().folder("a file of gigabytes");
    let big = folder.join("big.txt");
    files::write_atomic(&big, &vec![b'0'; files::TEXT_LIMIT + 11]).unwrap();
    let said = inputs::read_text(&big).map_err(|e| e.to_string());
    c.check(
        "files: a file over the limit is refused with words, before it is read whole",
        said.as_ref().is_err_and(|w| w.starts_with("the file is larger than 20 MB")),
        &said.map(|t| t.len()),
    );
    let small = folder.join("small.txt");
    files::write_atomic(&small, b"20 80\n").unwrap();
    c.check("files: a file under the limit is read", inputs::read_text(&small).ok().as_deref() == Some("20 80\n"), &());
    let deep = folder.join("deep.json");
    files::write_atomic(&deep, "[".repeat(100_000).as_bytes()).unwrap();
    c.check("files: json of a file nested too deep is the default", files::read_json(&deep).is_none(), &());
}
