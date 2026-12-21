//! Settings › Backup (tests\app\test_backup.py, test_backup_hostile.py and test_files_survive.py's backup part,
//! ported): everything of yours in one .zip (by the names backups have always had; not the log, downloads or an old
//! version's trial file) and back again, keeping how things were first and this PC's folder for your files; a
//! backup's odd names never written outside its parts, and a file that isn't a backup, or one from a newer AutoEQ
//! Studio, said plainly. Backups made by hand or by another program: nothing written before every file is read and
//! checked, and its place on this PC (no restore half done: a drive that isn't there, a read-only file there, one
//! another program holds open, a folder you may not add to, a folder link whose folder is gone), a zip bomb refused by
//! its size, names that are a file and a folder refused, names Windows refuses or changes left out (its device names,
//! < > " | ? *, names longer than it takes), a profile's file must be an EQ file as one imported in Profiles. And a
//! backup made and one restored through a power cut: each file whole, no temporary file left. (Very deep names:
//! deep_names.rs, a program of its own.)
//!
//! Each test has its own place (the app's folders in a folder of the test's own, as the Python tests pointed them
//! there); test_backup.py's three tests ran as a chain on one place, and run so here, in one test.

mod common;

use std::collections::BTreeSet;
use std::fs::OpenOptions;
use std::os::windows::fs::OpenOptionsExt;
use std::path::PathBuf;

use backup::restore::{DAMAGED, NOT_A_BACKUP, restorable};
use backup::{Error, MAX_FILE};
use base::files;
use common::{Place, a_drive_that_isnt_there, junction, may_not_add_to, names, put, tree, zip_of};
use testkit::{checks, saved_under_cut, session};

const MANIFEST: &[u8] = br#"{"app": "AutoEQ Studio", "format": 1}"#;

/// A hand-made backup's files: (name, bytes).
type Members<'a> = Vec<(&'a str, &'a [u8])>;

fn words(r: Result<impl std::fmt::Debug, Error>) -> String {
    match r {
        Ok(x) => format!("{x:?}"),
        Err(e) => e.to_string(),
    }
}

/// The names in a .zip, A to Z.
fn zip_names(path: &std::path::Path) -> Vec<String> {
    let z = zip::ZipArchive::new(std::fs::File::open(path).expect("the zip")).expect("a zip");
    let mut names: Vec<String> = z.file_names().map(|n| n.expect("a name").into_owned()).collect();
    names.sort();
    names
}

#[test]
fn one_zip_of_whats_yours_restored_and_odd_backups() {
    let mut c = checks();
    let clock = testkit::clock_at(2026, 12, 19, 12, 0, 0);
    let p = Place::new("backup");
    // (nine files of the kinds a backup takes or leaves out; a profile named Aux: Windows' reserved name, so "_")
    for (rel, text) in [
        ("data/settings.json", r#"{"profiles": {"a": 1}, "files_folder": "Z:/gone"}"#),
        ("data/eq/history.json", "[1]"),
        ("data/app.log", "log"),
        ("Targets/T.csv", "20 0"),
        ("Saved EQs/My EQ.txt", "Preamp: -3 dB"),
        ("downloads/site/M.txt", "20 0"),
        ("apo/AutoEQ Studio/profiles/P.txt", "Preamp: -1 dB"),
        ("apo/AutoEQ Studio/profiles/_trying.txt", "Preamp: 0 dB"),
        ("apo/AutoEQ Studio/profiles/_Aux.txt", "Preamp: -2 dB"),
    ] {
        put(&p.top, rel, text.as_bytes(), None);
    }
    let yours = p.yours(true);

    let z = p.path("b.zip");
    let info = backup::make(&z, &yours, &*clock).expect("the backup");
    let in_zip = zip_names(&z);
    c.check(
        "backup: one .zip of what's yours (settings, History, targets, saved EQs, the profiles' files; by the names \
         backups have always had), not the log, downloads or an old trial file",
        in_zip
            == [
                "apo-profiles/P.txt",
                "apo-profiles/_Aux.txt",
                "backup.json",
                "data/eq/history.json",
                "data/settings.json",
                "inputs/target/T.csv",
                "output/My EQ.txt",
            ]
            && (info.files, info.profiles) == (6, 2),
        &(&in_zip, &info),
    );

    put(&p.top, "data/settings.json", br#"{"profiles": {}}"#, None);
    files::remove_file(&p.path("Targets/T.csv")).unwrap();
    files::remove_file(&p.prof.join("P.txt")).unwrap();
    put(&p.top, "Targets/New.csv", b"20 1", None);
    let got = backup::restore(&z, &yours, Some(&p.path("kept")), &*clock).expect("the restore");
    let settings = base::pyjson::loads(&files::read(&p.path("data/settings.json")).unwrap()).unwrap();
    let back = (
        base::pyjson::dumps(&settings, &Default::default()),
        p.path("Targets/T.csv").is_file(),
        p.path("Targets/New.csv").is_file(),
        p.prof.join("P.txt").is_file(),
    );
    let kept = zip_names(std::path::Path::new(&got.kept));
    c.check(
        "backup: restoring puts the files back (settings, a deleted target, a profile), keeps the others, and keeps \
         how things were first; your files' folder stays this PC's (review 2)",
        back == (r#"{"profiles": {"a": 1}}"#.to_owned(), true, true, true)
            && got.files == 6
            && kept.iter().any(|n| n == "inputs/target/New.csv"),
        &(&back, &got),
    );

    // (odd backups: not one, a newer one, names reaching outside its parts. Outside: <top>\..\evil.txt and <top's
    // parent>\evil2.txt, the session's folder of the tests' own folders)
    let odd = zip_of(
        &p.path("odd.zip"),
        &[
            ("backup.json", br#"{"app": "AutoEQ Studio", "format": 1, "made": "x", "files": 3, "profiles": 0}"#),
            ("../evil.txt", b"x"),
            ("data/../../evil2.txt", b"x"),
            ("data/other.json", b"x"),
            ("inputs/target/Ok.csv", b"20 0"),
        ],
        false,
    );
    let r = backup::restore(&odd, &yours, Some(&p.path("kept")), &*clock).expect("the odd restore");
    let newer = zip_of(&p.path("newer.zip"), &[("backup.json", br#"{"app": "AutoEQ Studio", "format": 99}"#)], false);
    let said: Vec<String> = [p.path("Targets/Ok.csv"), newer].iter().map(|b| words(backup::read(b))).collect();
    let parent = p.top.parent().expect("the tests' folder");
    c.check(
        "backup: a backup's odd names are never written outside its parts; a file that isn't a backup, or one from a \
         newer AutoEQ Studio, is said",
        r.files == 1
            && !p.top.join("..").join("evil.txt").exists()
            && !parent.join("evil2.txt").exists()
            && !p.path("data/other.json").exists()
            && said.len() == 2
            && said[0].contains("isn't an AutoEQ Studio backup")
            && said[1].contains("newer"),
        &(&r, &said),
    );
}

/// Every file below a place's top, but the backups kept before a restore and the test's program folder.
fn files_there(p: &Place) -> BTreeSet<String> {
    names(&tree(&p.top, &["prog"]).0).into_iter().filter(|n| !n.contains("backups/")).collect()
}

#[test]
fn a_backup_that_cant_be_restored_whole_changes_nothing() {
    let mut c = checks();
    // (a member with a bad checksum, a member's name that is also a folder, one past 50 MB: a restore stopped
    // halfway, with some files already written)
    let clock = testkit::clock_at(2026, 12, 19, 12, 0, 0);
    let p = Place::new("cant be restored whole");
    files::make_folder(&p.prof).unwrap();
    files::make_folder(&p.path("data")).unwrap();
    let before = files_there(&p);
    let good: Members =
        vec![("backup.json", MANIFEST), ("data/settings.json", b"{}"), ("inputs/target/A.txt", b"20 1\n")];
    let big = vec![b'0'; MAX_FILE as usize + 1];
    let cases: Vec<(&str, Members)> = vec![
        (
            "a file and a folder",
            [good.clone(), vec![("inputs/target/x", b"1"), ("inputs/target/x/y.txt", b"2")]].concat(),
        ),
        ("too large", [good.clone(), vec![("inputs/target/big.txt", &big[..])]].concat()),
    ];
    let mut seen = Vec::new();
    for (name, members) in &cases {
        let z = zip_of(&p.path(&format!("{name}.zip")), members, false);
        seen.push((*name, words(backup::restore(&z, &p.yours(true), None, &*clock))));
    }
    let crc = zip_of(&p.path("crc.zip"), &good, true);
    // (one byte of A.txt's data changed: its checksum no longer fits)
    let mut raw = std::fs::read(&crc).unwrap();
    let at = raw.windows(5).position(|w| w == b"20 1\n").expect("A.txt's bytes, stored");
    raw[at..at + 2].copy_from_slice(b"21");
    files::write_atomic(&crc, &raw).unwrap();
    seen.push(("bad checksum", words(backup::restore(&crc, &p.yours(true), None, &*clock))));
    c.check(
        "backup: a backup that is damaged, too large or has a name that is a file and a folder is refused whole",
        seen.iter().all(|(_, w)| w.split(':').next() == Some(DAMAGED)),
        &seen,
    );
    let written: Vec<String> = files_there(&p).difference(&before).cloned().collect();
    c.check(
        "backup: nothing was written",
        written.iter().all(|n| ["a file and a folder.zip", "too large.zip", "crc.zip"].contains(&n.as_str())),
        &written,
    );
}

#[test]
fn a_file_and_a_folder_of_one_name_to_windows() {
    let mut c = checks();
    // (Windows takes "y" and "Y" as one name: a restore wrote settings.json and the file, then stopped at the folder, as
    // 1.7.17's did; so did a file whose place on this PC is a folder, and a folder whose place is a file)
    let clock = testkit::clock_at(2026, 12, 19, 12, 0, 0);
    let p = Place::new("one name to windows");
    files::make_folder(&p.prof).unwrap();
    put(&p.top, "data/settings.json", br#"{"profiles": {}}"#, None);
    put(&p.top, "Targets/x/keep.txt", b"20 1\n", None);
    put(&p.top, "Measurements/m", b"20 2\n", None);
    let before = tree(&p.top, &["prog"]);
    let zips = session().folder("one name to windows, the backups");
    let good: Members = vec![("backup.json", MANIFEST), ("data/settings.json", br#"{"a": 1}"#)];
    let cases: Vec<(&str, Members)> = vec![
        ("a file first", vec![("inputs/target/y", b"1"), ("inputs/target/Y/z.txt", b"2")]),
        ("a folder first", vec![("inputs/target/Y/z.txt", b"2"), ("inputs/target/y", b"1")]),
        ("a folder here", vec![("inputs/target/X", b"1")]),
        ("a file here", vec![("inputs/measurement/M/L.txt", b"1")]),
    ];
    let mut said = Vec::new();
    for (name, members) in &cases {
        let z = zip_of(&zips.join(format!("{name}.zip")), &[good.clone(), members.clone()].concat(), false);
        said.push(words(backup::restore(&z, &p.yours(true), None, &*clock)));
    }
    let unchanged = tree(&p.top, &["prog"]) == before && !p.path("data/backups").exists();
    let repr = |q: std::path::PathBuf| base::words::repr(&q.to_string_lossy());
    c.check(
        "backup: a backup holding a file and a folder of one name to Windows (\"y\" and \"Y\") is refused whole as \
         damaged, nothing written (1.7.17 wrote some files, then stopped)",
        said[..2] == [DAMAGED, DAMAGED] && unchanged,
        &(&said[..2], unchanged),
    );
    c.check(
        "backup: a backup whose file goes where this PC has a folder, or whose folder goes where it has a file, is \
         refused before anything is written, in the words its write gave (1.7.17 wrote the files before it, then \
         stopped)",
        said[2..]
            == [
                format!("[WinError 5] Access is denied: {}", repr(p.path("Targets/X"))),
                format!(
                    "[WinError 183] Cannot create a file when that file already exists: {}",
                    repr(p.path("Measurements/M"))
                ),
            ]
            && unchanged,
        &(&said[2..], unchanged),
    );
}

#[test]
fn a_folder_link_whose_folder_is_gone() {
    let mut c = checks();
    // (a folder link (a junction) left where Targets and Measurements go, its folder deleted or on a drive taken away:
    // no folder can be made in its place, and the restore wrote the copy kept before it and settings.json, then
    // stopped)
    let clock = testkit::clock_at(2026, 12, 19, 12, 0, 0);
    let p = Place::new("a link whose folder is gone");
    files::make_folder(&p.prof).unwrap();
    let settings = put(&p.top, "data/settings.json", br#"{"before": 1}"#, None);
    let gone = p.path("gone");
    files::make_folder(&gone).unwrap();
    let links = [p.path("Targets"), p.path("Measurements")];
    let made = links.iter().all(|link| junction(&gone, link));
    files::remove_tree(&gone).unwrap();
    let zips = session().folder("a link whose folder is gone, the backups");
    let good: Members = vec![("backup.json", MANIFEST), ("data/settings.json", br#"{"x": 1}"#)];
    let cases: [(&str, Members); 2] = [
        ("its folder", vec![("inputs/target/A.txt", b"20 1\n")]),
        ("a folder in it", vec![("inputs/measurement/M/L.txt", b"20 2\n")]),
    ];
    let said: Vec<String> = cases
        .iter()
        .map(|(name, members)| {
            let z = zip_of(&zips.join(format!("{name}.zip")), &[good.clone(), members.clone()].concat(), false);
            words(backup::restore(&z, &p.yours(true), None, &*clock))
        })
        .collect();
    let dangling = |link: &PathBuf| !link.exists() && std::fs::symlink_metadata(link).is_ok();
    let unchanged = files::read(&settings).ok().as_deref() == Some(r#"{"before": 1}"#)
        && !p.path("data/backups").exists()
        && links.iter().all(dangling);
    for link in &links {
        files::remove_tree(link).expect("the link only");
    }
    let exists = |q: PathBuf| format!("[WinError 183] Cannot create a file when that file already exists: {}", repr(q));
    c.check(
        "backup: a backup whose folder goes where a folder link (a junction) stands whose folder is gone is refused \
         before anything is written, in the words its write gave (1.7.17 wrote the files before it, then stopped)",
        made && said == [exists(p.path("Targets")), exists(p.path("Measurements/M"))] && unchanged,
        &(made, &said, unchanged),
    );
}

fn repr(q: PathBuf) -> String {
    base::words::repr(&q.to_string_lossy())
}

#[test]
fn a_file_here_that_cant_be_replaced() {
    let mut c = checks();
    // (found only as it was written: the restore wrote the copy kept before it, settings.json and the files before it,
    // then stopped, as 1.7.17's did, and the running app kept the settings it had)
    let clock = testkit::clock_at(2026, 12, 19, 12, 0, 0);
    let zips = session().folder("cant be replaced, the backups");
    let repr = |q: &std::path::Path| base::words::repr(&q.to_string_lossy());
    let mut seen = Vec::new();
    for case in ["read-only", "in use"] {
        let p = Place::new(&format!("cant be replaced, {case}"));
        files::make_folder(&p.prof).unwrap();
        put(&p.top, "data/settings.json", br#"{"before": 1}"#, None);
        let target = put(&p.top, "Targets/T.csv", b"20 1\n", None);
        let before = tree(&p.top, &["prog"]);
        let members: Members = vec![
            ("backup.json", MANIFEST),
            ("data/settings.json", br#"{"x": 1}"#),
            ("data/eq/history.json", b"[]"),
            ("inputs/target/A.txt", b"20 2\n"),
            ("inputs/target/T.csv", b"20 3\n"),
        ];
        let z = zip_of(&zips.join(format!("{case}.zip")), &members, false);
        let said = if case == "read-only" {
            files::set_read_only(&target, true).unwrap();
            let said = words(backup::restore(&z, &p.yours(true), None, &*clock));
            files::set_read_only(&target, false).unwrap();
            said
        } else {
            // (others may only read it, as Excel holds a .csv it has open)
            let held = OpenOptions::new().read(true).share_mode(0x1).open(&target).unwrap();
            let said = words(backup::restore(&z, &p.yours(true), None, &*clock));
            drop(held);
            said
        };
        let unchanged = tree(&p.top, &["prog"]) == before && !p.path("data/backups").exists();
        seen.push((said == format!("[WinError 5] Access is denied: {}", repr(&target)) && unchanged, said, unchanged));
    }
    c.check(
        "backup: a backup holding a file that is read-only on this PC is refused before anything is written (no copy \
         kept first, settings.json as it was), in the words its write gave (1.7.17 wrote the copy, settings.json and \
         the files before it, then stopped)",
        seen[0].0,
        &seen[0],
    );
    c.check(
        "backup: a backup holding a file that another program holds open on this PC, letting others only read it as \
         Excel holds a .csv, is refused before anything is written, in the words its write gave (1.7.17 wrote the \
         copy, settings.json and the files before it, then stopped)",
        seen[1].0,
        &seen[1],
    );
}

#[test]
fn a_folder_this_user_may_not_add_to() {
    let mut c = checks();
    // (Equalizer APO's profiles folder, when its installer didn't let every user write there: the restore wrote the copy
    // kept before it, settings.json and your files, then stopped at the first profile; so with a folder of yours)
    let clock = testkit::clock_at(2026, 12, 19, 12, 0, 0);
    let zips = session().folder("may not add to, the backups");
    let repr = |q: &std::path::Path| base::words::repr(&q.to_string_lossy());
    let mut seen = Vec::new();
    for case in ["a file", "a folder"] {
        let p = Place::new(&format!("may not add {case}"));
        files::make_folder(&p.prof).unwrap();
        files::make_folder(&p.places.targets).unwrap();
        put(&p.top, "data/settings.json", br#"{"before": 1}"#, None);
        let before = tree(&p.top, &["prog"]);
        let (denied, member, refused_at) = if case == "a file" {
            (p.prof.clone(), "apo-profiles/P.txt", p.prof.join("P.txt"))
        } else {
            (p.places.targets.clone(), "inputs/target/Sub/T.txt", p.places.targets.join("Sub"))
        };
        let members: Members = vec![
            ("backup.json", MANIFEST),
            ("data/settings.json", br#"{"x": 1}"#),
            ("output/My EQ.txt", b"Preamp: -1 dB\n"),
            (member, b"Preamp: -2 dB\n"),
        ];
        let z = zip_of(&zips.join(format!("{case}.zip")), &members, false);
        may_not_add_to(&denied, true);
        let said = words(backup::restore(&z, &p.yours(true), None, &*clock));
        may_not_add_to(&denied, false);
        let unchanged = tree(&p.top, &["prog"]) == before && !p.path("data/backups").exists();
        seen.push((
            said == format!("[WinError 5] Access is denied: {}", repr(&refused_at)) && unchanged,
            said,
            unchanged,
        ));
    }
    c.check(
        "backup: a backup whose files go into a folder this Windows user may not add a file or a folder to (as \
         Equalizer APO's in Program Files, when its installer didn't let every user write there) is refused before \
         anything is written, in the words its write gave (1.7.17 wrote the copy, settings.json and the files before \
         it, then stopped)",
        seen.iter().all(|s| s.0),
        &seen,
    );
}

#[test]
fn a_folder_on_a_drive_that_isnt_there() {
    let mut c = checks();
    // (your files' folder on a USB disk that isn't plugged in, or a network drive that is offline: no part of its path
    // is there. The restore wrote the copy kept before it, settings.json and History, then stopped at the first target,
    // as 1.7.17's did)
    let p = Place::new("a drive that isnt there");
    files::make_folder(&p.prof).unwrap();
    put(&p.top, "data/settings.json", br#"{"before": 1}"#, None);
    let members: Members = vec![
        ("backup.json", MANIFEST),
        ("data/settings.json", br#"{"x": 1}"#),
        ("data/eq/history.json", b"[]"),
        ("inputs/target/T.csv", b"20 1\n"),
    ];
    let z = zip_of(&session().folder("a drive that isnt there, the backup").join("b.zip"), &members, false);
    let mut yours = p.yours(true);
    yours.targets = PathBuf::from(format!("{}:\\AutoEQ files\\Targets", a_drive_that_isnt_there()));
    let before = tree(&p.top, &["prog"]);
    let said = words(backup::restore(&z, &yours, None, &*testkit::clock_at(2026, 12, 19, 12, 0, 0)));
    let unchanged = tree(&p.top, &["prog"]) == before && !p.path("data/backups").exists();
    let refused = format!(
        "[WinError 3] The system cannot find the path specified: {}",
        base::words::repr(&yours.targets.to_string_lossy())
    );
    c.check(
        "backup: a backup whose files go to a drive that isn't there (an unplugged USB disk, an offline network drive) \
         is refused before anything is written, in the words its write gave (1.7.17 wrote the copy, settings.json and \
         History, then stopped)",
        said == refused && unchanged,
        &(&said, unchanged),
    );
}

/// A name "inputs/target/<first>…" of `len` characters: parts of 200 characters (few folders), the last one a .txt.
fn long_name(first: &str, len: usize) -> String {
    let mut name = format!("inputs/target/{first}");
    while name.len() + 211 < len {
        name.push_str(&format!("{}/", "b".repeat(200)));
    }
    name.push_str(&format!("{}.txt", "c".repeat(len - name.len() - 4)));
    name
}

#[test]
fn names_longer_than_windows_takes_are_left_out() {
    let mut c = checks();
    // (a backup made by hand: Windows takes a whole path of up to about 32,700 characters, so the restore wrote the
    // copy kept before it, settings.json and the files before such a name, then stopped, as 1.7.17's did)
    let clock = testkit::clock_at(2026, 12, 19, 12, 0, 0);
    let p = Place::new("names too long");
    files::make_folder(&p.prof).unwrap();
    put(&p.top, "data/settings.json", br#"{"before": 1}"#, None);
    put(&p.top, "Targets/F", b"a file", None);
    let zips = session().folder("names too long, the backups");
    let longest = backup::LONGEST_PATH;
    // (a name whose place on this PC, the Targets folder, "\" and the name's rest, is `place` characters long)
    let here = p.places.targets.to_string_lossy().encode_utf16().count() + 1 - "inputs/target/".len();
    let placed = |place: usize, first: &str| long_name(first, place - here);
    let (alone, place_over, place_at) = (long_name("", longest + 1), placed(longest + 1, ""), placed(longest, "F/"));

    // (at the limit, a name goes on to the checks of its place: here a file is where one of its folders goes)
    let before = tree(&p.top, &["prog"]);
    let members: Members =
        vec![("backup.json", MANIFEST), ("data/settings.json", br#"{"x": 1}"#), (place_at.as_str(), b"20 1\n")];
    let said_at = words(backup::restore(&zip_of(&zips.join("at.zip"), &members, false), &p.yours(true), None, &*clock));
    let unchanged = tree(&p.top, &["prog"]) == before && !p.path("data/backups").exists();
    let folder = common::at(&p.places.targets, &place_at["inputs/target/".len()..]);
    let refused_at = format!(
        "[WinError 183] Cannot create a file when that file already exists: {}",
        base::words::repr(&folder.parent().expect("its folder").to_string_lossy())
    );

    let members: Members = vec![
        ("backup.json", MANIFEST),
        ("data/settings.json", br#"{"x": 1}"#),
        ("inputs/target/A.txt", b"20 1\n"),
        (alone.as_str(), b"20 2\n"),
        (place_over.as_str(), b"20 3\n"),
        ("inputs/target/Z.txt", b"20 4\n"),
    ];
    let z = zip_of(&zips.join("over.zip"), &members, false);
    let listed = backup::read(&z).map(|m| m.names.len()).map_err(|e| e.to_string());
    let got =
        backup::restore(&z, &p.yours(true), None, &*clock).map(|r| (r.files, r.skipped)).map_err(|e| e.to_string());
    let written = names(&tree(&p.top, &["prog", "data/backups"]).0);
    let lengths = [alone.len(), place_over.len() + here, place_at.len() + here];
    c.check(
        "backup: a name longer than Windows takes, by itself or with its folder on this PC (over 32,000 characters), is \
         left out and the rest of the backup is restored; one at the limit goes on to the checks of its place (1.7.17 \
         wrote the files before such a name, then stopped)",
        restorable(&long_name("", longest))
            && !restorable(&alone)
            && listed == Ok(4)
            && got == Ok((3, vec![place_over.clone()]))
            && written == ["Targets/A.txt", "Targets/F", "Targets/Z.txt", "data/settings.json"]
            && said_at == refused_at
            && unchanged,
        &(&listed, got.as_ref().map(|g| g.0), &written, said_at.chars().take(100).collect::<String>(), unchanged, lengths),
    );
}

#[test]
fn names_windows_refuses_are_left_out() {
    let mut c = checks();
    // (a backup made by hand or by another program, whose names hold a character Windows refuses: the restore wrote the
    // copy kept before it, settings.json and the files before such a name, then stopped, as 1.7.17's did)
    let p = Place::new("names windows refuses");
    files::make_folder(&p.prof).unwrap();
    put(&p.top, "data/settings.json", br#"{"before": 1}"#, None);
    let mut refused: Vec<String> = ["?", "*", "<", ">", "|", "\""]
        .iter()
        .flat_map(|ch| [format!("inputs/target/a{ch}b.txt"), format!("output/x{ch}y/z.txt")])
        .collect();
    // (Windows takes a name of 255 UTF-16 units at most: a face is two)
    let (longest, too_long) = (format!("{}a.txt", "\u{1F600}".repeat(125)), format!("{}.txt", "\u{1F600}".repeat(126)));
    refused.extend([format!("inputs/target/{too_long}"), format!("output/{}/z.txt", "b".repeat(256))]);
    let mut members: Members = vec![
        ("backup.json", MANIFEST),
        ("data/settings.json", br#"{"x": 1}"#),
        ("inputs/target/A.txt", b"20 1\n"),
        ("apo-profiles/P|Q.txt", b"Preamp: -1 dB\n"),
    ];
    members.extend(refused.iter().map(|n| (n.as_str(), &b"20 2\n"[..])));
    members.push(("inputs/target/Z.txt", b"20 3\n"));
    let z = zip_of(&p.path("refused names.zip"), &members, false);
    let listed = backup::read(&z).map(|m| m.names).map_err(|e| e.to_string());
    let got = backup::restore(&z, &p.yours(true), None, &*testkit::clock_at(2026, 12, 19, 12, 0, 0))
        .map(|r| (r.files, r.profiles, r.skipped))
        .map_err(|e| e.to_string());
    let written = names(&tree(&p.top, &["prog", "data/backups", "refused names.zip"]).0);
    let at_the_limit = [format!("inputs/target/{longest}"), format!("output/{}/z.txt", "b".repeat(255))];
    c.check(
        "backup: names that hold a character Windows refuses (? * < > | \"), or a part longer than Windows takes (255 \
         UTF-16 units), are left out, as Windows' device names are, and the rest of the backup is restored: nothing is \
         written by those names (1.7.17 wrote the files before one, then stopped)",
        listed == Ok(["data/settings.json", "inputs/target/A.txt", "inputs/target/Z.txt"].map(str::to_owned).to_vec())
            && got == Ok((3, 0, Vec::new()))
            && written == ["Targets/A.txt", "Targets/Z.txt", "data/settings.json"]
            && files::read(&p.path("data/settings.json")).is_ok_and(|s| s.contains("\"x\": 1"))
            && at_the_limit.iter().all(|n| restorable(n)),
        &(&listed, &got, &written),
    );
}

#[test]
fn odd_names_and_profiles_are_left_out() {
    let mut c = checks();
    // (inputs/target/NUL is Windows' NUL device; a profile's file had Include: and VSTPlugin: lines that APO runs,
    // and could go into a folder of the profiles folder)
    let p = Place::new("odd names");
    files::make_folder(&p.prof).unwrap();
    let members: Vec<(&str, &[u8])> = vec![
        ("backup.json", MANIFEST),
        ("inputs/target/NUL", b"1"),
        ("inputs/target/COM1.txt", b"1"),
        ("inputs/target/end.", b"1"),
        ("inputs/target/ok.txt", b"20 1\n"),
        ("apo-profiles/Inc.txt", b"Include: C:\\other.txt\nPreamp: -1 dB\n"),
        ("apo-profiles/Dev.txt", b"Device: all\nPreamp: -1 dB\n"),
        ("apo-profiles/sub/P.txt", b"Preamp: -1 dB\n"),
        ("apo-profiles/P.exe", b"MZ"),
        ("apo-profiles/Good.txt", b"Preamp: -2 dB\nFilter 1: ON PK Fc 100 Hz Gain 3 dB Q 1\n"),
        ("../evil.txt", b"x"),
        ("C:/evil.txt", b"x"),
        ("data/../../evil.txt", b"x"),
    ];
    let z = zip_of(&p.path("odd.zip"), &members, false);
    let got = backup::restore(&z, &p.yours(true), None, &*testkit::clock_at(2026, 12, 19, 12, 0, 0)).unwrap();
    let list = |d: &std::path::Path| {
        let mut l: Vec<String> = std::fs::read_dir(d)
            .map(|e| e.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect())
            .unwrap_or_default();
        l.sort();
        l
    };
    c.check(
        "backup: only the good target and the good profile are restored",
        list(&p.prof) == ["Good.txt"] && list(&p.places.targets) == ["ok.txt"] && got.files == 2,
        &(list(&p.prof), list(&p.places.targets), &got),
    );
    c.check(
        "backup: nothing outside the app's folders",
        !p.top.parent().unwrap().join("evil.txt").exists() && !p.path("evil.txt").exists(),
        &"",
    );
}

#[test]
fn a_zip_bomb_and_a_manifest_of_another_form() {
    let mut c = checks();
    // (members unpacked whole: a backup.json of gigabytes ran out of memory before the question; a manifest without
    // "made" made the question fail)
    let p = Place::new("zip bomb");
    let mut bomb = MANIFEST[..MANIFEST.len() - 1].to_vec();
    bomb.extend_from_slice(b", \"pad\": \"");
    bomb.extend(std::iter::repeat_n(b'0', 3_000_000));
    bomb.extend_from_slice(b"\"}");
    let said = words(backup::read(&zip_of(&p.path("bomb.zip"), &[("backup.json", &bomb)], false)));
    c.check("backup: a manifest past 1 MB is refused as no backup", said == NOT_A_BACKUP, &said);
    let info = backup::read(&zip_of(&p.path("plain.zip"), &[("backup.json", MANIFEST)], false)).unwrap();
    c.check(
        "backup: a manifest without its date and counts has words and numbers for the question",
        (info.made.as_str(), info.files, info.profiles) == ("an unknown date", 0, 0),
        &info,
    );
    let deep = "[".repeat(100_000);
    for (name, members) in [
        ("not json", vec![("backup.json", &b"{"[..])]),
        ("deep", vec![("backup.json", deep.as_bytes())]),
        ("no manifest", vec![("x.txt", &b"1"[..])]),
    ] {
        let said = words(backup::read(&zip_of(&p.path(&format!("{name}.zip")), &members, false)));
        c.check(&format!("backup: {name} is said as no backup"), said == NOT_A_BACKUP, &said);
    }
}

#[test]
fn a_backup_whose_settings_are_nested_too_deep() {
    let mut c = checks();
    // (the main settings are rewritten with this PC's folder as they are restored: json raised RecursionError there,
    // after files before them were written; and the app's start read them again for the folder and stopped)
    let p = Place::new("settings too deep");
    files::make_folder(&p.prof).unwrap();
    let deep = "[".repeat(100_000);
    let members: Vec<(&str, &[u8])> = vec![
        ("backup.json", MANIFEST),
        ("inputs/target/A.txt", b"20 1\n"),
        ("data/settings.json", deep.as_bytes()),
        ("apo-profiles/Real.txt", b"# made in AutoEQ Studio\n"),
        ("apo-profiles/Conv.txt", b"Convolution: room.wav\n"),
    ];
    let z = zip_of(&p.path("deep.zip"), &members, false);
    let got = backup::restore(&z, &p.yours(true), None, &*testkit::clock_at(2026, 12, 19, 12, 0, 0));
    let mut profiles: Vec<String> =
        std::fs::read_dir(&p.prof).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    profiles.sort();
    let files = got.as_ref().map(|g| g.files).map_err(ToString::to_string);
    c.check(
        "backup: a backup whose settings are nested too deep is restored whole, its settings as they are",
        files == Ok(4)
            && profiles == ["Conv.txt", "Real.txt"]
            && std::fs::read(p.path("data/settings.json")).unwrap() == deep.as_bytes(),
        &(&files, &profiles),
    );
    c.check(
        "paths: settings nested too deep give no chosen folder, no error",
        base::places::read_chosen(&p.places.settings).is_none(),
        &"",
    );
}

#[test]
fn a_restored_backups_profiles_have_no_source() {
    let mut c = checks();
    // (renaming a profile renames the file it was made from: a backup's settings could name any file of this PC as
    // that file. The owner, 2026-12-18: a restore drops it)
    let p = Place::new("profiles without source");
    files::make_folder(&p.prof).unwrap();
    let elsewhere = put(&p.top, "Elsewhere/Preset.txt", b"Preamp: -1 dB\n", None);
    let settings = format!(
        r#"{{"profiles": {{"p": {{"name": "P", "file": "P.txt", "filters": 1, "source": {}}}}}}}"#,
        base::pyjson::dumps(&base::pyjson::Value::from(elsewhere.to_string_lossy().into_owned()), &Default::default())
    );
    let members: Vec<(&str, &[u8])> = vec![
        ("backup.json", MANIFEST),
        ("data/settings.json", settings.as_bytes()),
        ("apo-profiles/P.txt", b"Preamp: -1 dB\n"),
    ];
    let z = zip_of(&p.path("src.zip"), &members, false);
    backup::restore(&z, &p.yours(true), None, &*testkit::clock_at(2026, 12, 19, 12, 0, 0)).unwrap();
    let restored = base::pyjson::loads(&files::read(&p.places.settings).unwrap()).unwrap();
    let profile = restored.get("profiles").and_then(|x| x.get("p")).cloned().unwrap_or_default();
    c.check(
        "backup: a restored profile keeps its values but not the file it was made from",
        profile.get("source").is_none()
            && profile.get("file").and_then(|f| f.as_str()) == Some("P.txt")
            && profile.get("filters").and_then(|f| f.as_i64()) == Some(1),
        &profile,
    );
}

#[test]
fn a_backup_made_and_one_restored() {
    let mut c = checks();
    // (the place below <test>\place, so that the copy kept before a restore can be kept outside the power cut: the
    // cut is then in the restore's own writes, as the Python test had it with backup.make stood in)
    let clock = testkit::clock_at(2026, 12, 19, 12, 0, 0);
    let top = session().folder("backup through a power cut");
    let p = Place::with_data("backup through a power cut, place", "data", "");
    files::make_folder(&p.prof).unwrap();
    put(&p.top, "data/settings.json", br#"{"profiles": {}}"#, None);
    let dest = top.join("backups").join("b.zip");
    backup::make(&dest, &p.yours(true), &*clock).unwrap();
    put(&p.top, "data/settings.json", br#"{"profiles": {}, "notify": false}"#, None);
    let cut = saved_under_cut(dest.parent().unwrap(), || {
        backup::make(&dest, &p.yours(true), &*clock).map(|_| ()).map_err(std::io::Error::other)
    });
    let still_a_zip = zip::ZipArchive::new(std::fs::File::open(&dest).unwrap()).is_ok();
    c.check(
        "backup: a power cut in the middle of making one leaves the backup before, whole, and no temporary file",
        cut.changed.is_empty() && cut.left.is_empty() && still_a_zip && cut.error.is_some(),
        &cut,
    );

    let src = zip_of(
        &top.join("in.zip"),
        &[("backup.json", MANIFEST), ("data/settings.json", br#"{"a": 1}"#), ("inputs/target/T.txt", b"20 1\n")],
        false,
    );
    let cut = saved_under_cut(&p.top, || {
        backup::restore(&src, &p.yours(true), Some(&top.join("kept")), &*clock)
            .map(|_| ())
            .map_err(std::io::Error::other)
    });
    c.check(
        "backup: a power cut in the middle of a restore leaves each file as it was, and no temporary file",
        cut.error.is_some() && cut.changed.is_empty() && cut.left.is_empty(),
        &cut,
    );

    files::write_atomic(&dest, b"PK\x03\x04 cut off").unwrap();
    let said = words(backup::read(&dest));
    c.check("backup: a damaged backup is said as no backup", said == NOT_A_BACKUP, &said);
}

#[test]
fn a_backup_that_cant_be_put_in_place_leaves_no_part() {
    let mut c = checks();
    // (the backup made whole as "<file>.part", then renamed over the file: a file there that can't be replaced, here
    // a read-only one, gives Python's words for the rename, and the .part goes)
    let p = Place::new("backup not put in place");
    put(&p.top, "Targets/T.csv", b"20 0", None);
    let dest = put(&p.top, "out/b.zip", b"the backup before", None);
    files::set_read_only(&dest, true).unwrap();
    let got = backup::make(&dest, &p.yours(false), &*testkit::clock_at(2026, 12, 19, 12, 0, 0));
    let part = backup::make::part_of(&dest);
    let said = words(got);
    let still = std::fs::read(&dest).unwrap_or_default();
    files::set_read_only(&dest, false).unwrap();
    let repr = |q: &std::path::Path| base::words::repr(&q.to_string_lossy());
    c.check(
        "backup: a backup that can't be renamed over the file there leaves that file as it was and no .part, and says \
         why in Python's words",
        said == format!("[WinError 5] Access is denied: {} -> {}", repr(&part), repr(&dest))
            && !part.exists()
            && still == b"the backup before",
        &(&said, part.exists()),
    );
}
