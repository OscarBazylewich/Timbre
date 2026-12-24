//! The backup crate against what the Python app does today (tests/fixtures/backup.json and python-backup.zip,
//! recorded by rust/tools/record_backup_fixtures.py from a copy of python-final): a backup made of the same files (the
//! same names in the same order, the same bytes, manifest and dates), python-final's own backup read and restored into
//! places of their own, backups made by hand read and restored (the very .zip files python-final read), the name and
//! profile rules one by one, the settings restored byte for byte, your files' moves and merges with every file and
//! folder after each, the messages, and the first start in each case.
//!
//! Files are compared byte for byte, words exactly. Where 1.7.17 is at fault, or this app can't do the same, the check
//! says what this app does instead.

mod common;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use backup::first_start::{Seed, first_start_from};
use backup::restore::{DAMAGED, NOT_A_BACKUP, restorable, runs_other_files, settings_here};
use backup::userfiles::{self, Moved};
use backup::{Error, Manifest, Restored, words};
use base::clock::Moment;
use base::files;
use base::pyjson::Value;
use common::*;
use testkit::{checks, session};

/// A read's answer: (made, files, profiles, names), or the words of its refusal.
type ReadSaid = (Option<(String, i64, i64, Vec<String>)>, Option<String>);

/// What read gave, as the recorder kept Python's: {"ok": {made, files, profiles, names}} or the words of its refusal.
fn read_as_recorded(got: &Result<Manifest, Error>) -> ReadSaid {
    match got {
        Ok(m) => (Some((m.made.clone(), m.files, m.profiles, m.names.clone())), None),
        Err(e) => (None, Some(e.to_string())),
    }
}

fn recorded_read(v: &Value) -> ReadSaid {
    match v.get("ok") {
        Some(ok) => (
            Some((
                text(get(ok, "made")).to_owned(),
                int(get(ok, "files")),
                int(get(ok, "profiles")),
                list(get(ok, "names")).iter().map(|n| text(n).to_owned()).collect(),
            )),
            None,
        ),
        None => (None, Some(text(get(v, "words")).to_owned())),
    }
}

type RestoreSaid = (Option<(usize, usize, String, Vec<String>)>, Option<String>);

/// What restore gave: (files, profiles, kept below top, skipped) or the words of its refusal.
fn restore_as_recorded(got: &Result<Restored, Error>, top: &Path) -> RestoreSaid {
    match got {
        Ok(r) => {
            let kept = Path::new(&r.kept).strip_prefix(top).map(|k| k.to_string_lossy().replace('\\', "/"));
            (Some((r.files, r.profiles, kept.unwrap_or_default(), r.skipped.clone())), None)
        }
        Err(e) => (None, Some(e.to_string())),
    }
}

fn recorded_restore(v: &Value) -> RestoreSaid {
    match v.get("ok") {
        Some(ok) => (
            Some((
                int(get(ok, "files")) as usize,
                int(get(ok, "profiles")) as usize,
                text(get(ok, "kept")).to_owned(),
                list(get(ok, "skipped")).iter().map(|n| text(n).to_owned()).collect(),
            )),
            None,
        ),
        None => (None, Some(text(get(v, "words")).to_owned())),
    }
}

/// A .zip's (name, bytes, date [y, m, d, h, min, s], method) in its order, and its manifest's text.
fn zip_entries(path: &Path) -> Vec<(String, Vec<u8>, [u32; 6], u16)> {
    use std::io::Read;
    let mut z = zip::ZipArchive::new(std::fs::File::open(path).expect("the zip")).expect("a zip");
    (0..z.len())
        .map(|i| {
            let mut f = z.by_index(i).expect("an entry");
            let mut raw = Vec::new();
            f.read_to_end(&mut raw).expect("its bytes");
            let d = f.last_modified().unwrap_or_default();
            let date = [
                u32::from(d.year()),
                u32::from(d.month()),
                u32::from(d.day()),
                u32::from(d.hour()),
                u32::from(d.minute()),
                u32::from(d.second()),
            ];
            let method = match f.compression() {
                zip::CompressionMethod::Stored => 0,
                zip::CompressionMethod::Deflated => 8,
                _ => 99,
            };
            (f.name().expect("a name").into_owned(), raw, date, method)
        })
        .collect()
}

/// The moment that this PC's clock shows as the recorder's PC showed `mtime` (a .zip holds local times, so the recorded
/// dates hold in every time zone): the zones are whole quarters of an hour apart, at most 26 hours.
fn same_on_the_clock(mtime: f64, shown: [u32; 6]) -> f64 {
    (-104..=104)
        .map(|quarters| mtime + f64::from(quarters) * 900.0)
        .find(|unix| {
            let m = Moment::local(*unix);
            [m.year as u32, m.month, m.day, m.hour, m.minute, m.second] == shown
        })
        .expect("a moment with the recorded local time")
}

#[test]
fn a_backup_made_as_python_final_made_it() {
    let mut c = checks();
    let m = get(fx(), "make");
    let p = Place::new("made as python-final");
    let mtime = same_on_the_clock(get(fx(), "mtime").as_f64().expect("mtime"), local(get(fx(), "mtime_local")));
    for (rel, raw) in files_of(get(m, "inputs")) {
        put(&p.top, &rel, &raw, Some(mtime));
    }
    for f in list(get(m, "empty_folders")) {
        files::make_folder(&p.path(text(f))).unwrap();
    }
    let clock = recorded_clock();
    let dest = p.path("out/b.zip");
    let made = backup::make(&dest, &p.yours(true), &clock).expect("the backup");
    let no_apo = backup::make(&p.path("out/no apo.zip"), &p.yours(false), &clock).expect("the backup without APO");
    let info = get(m, "info");
    let want_info =
        (text(get(info, "made")).to_owned(), int(get(info, "files")) as usize, int(get(info, "profiles")) as usize);
    let entries = zip_entries(&dest);
    let want: Vec<(String, Vec<u8>, [u32; 6], u16)> = list(get(m, "entries"))
        .iter()
        .map(|e| {
            let e = list(e);
            (text(&e[0]).to_owned(), bytes_of(&e[1]), local(&e[2]), int(&e[3]) as u16)
        })
        .collect();
    let first_difference = entries.iter().zip(&want).position(|(a, b)| a != b);
    c.check(
        "backup: a backup made of the same files as python-final's holds the same files under the same names, in the \
         same order, deflated, with the same manifest and the same dates",
        (made.made.clone(), made.files, made.profiles) == want_info
            && entries.len() == want.len()
            && first_difference.is_none()
            && entries.first().map(|e| e.1.as_slice()) == Some(text(get(m, "manifest")).as_bytes()),
        &(&made, &want_info, entries.iter().map(|e| (&e.0, e.2)).collect::<Vec<_>>(), first_difference),
    );
    let no_apo_names: Vec<String> = zip_entries(&p.path("out/no apo.zip")).into_iter().map(|e| e.0).collect();
    let want_no_apo: Vec<String> = list(get(m, "no_apo_names")).iter().map(|n| text(n).to_owned()).collect();
    let out = names(&tree(&p.path("out"), &[]).0);
    let want_out: Vec<String> = list(get(m, "out")).iter().map(|n| text(n).to_owned()).collect();
    c.check(
        "backup: without Equalizer APO a backup holds no profiles' files, as python-final's; no .part is left beside \
         either",
        no_apo_names == want_no_apo
            && (no_apo.files as i64, no_apo.profiles as i64) == (int(get(get(m, "no_apo"), "files")), 0)
            && out == want_out,
        &(&no_apo_names, &out),
    );
}

#[test]
fn python_final_s_backup_read_and_restored() {
    let mut c = checks();
    let read = backup::read(&python_zip());
    c.check(
        "backup: python-final's backup reads as 1.7.17 read it (its date, counts and the names that may be restored)",
        read_as_recorded(&read) == recorded_read(get(fx(), "read")),
        &read,
    );
    let clock = recorded_clock();
    for scenario in list(get(fx(), "restore")) {
        let name = text(get(scenario, "name"));
        let p = Place::new(name);
        for (rel, raw) in files_of(get(scenario, "before")) {
            put(&p.top, &rel, &raw, None);
        }
        let apo = get(scenario, "apo").as_bool().expect("apo");
        let got = backup::restore(&python_zip(), &p.yours(apo), None, &clock);
        let said = restore_as_recorded(&got, &p.top);
        let after = tree(&p.top, &["data/backups", "prog"]);
        let want_after = tree_of(get(scenario, "after"));
        let kept = get(scenario, "kept");
        let kept_names: Vec<String> = got
            .as_ref()
            .map(|r| zip_entries(Path::new(&r.kept)).into_iter().map(|e| e.0).collect())
            .unwrap_or_default();
        let want_kept: Vec<String> = list(get(kept, "names")).iter().map(|n| text(n).to_owned()).collect();
        c.check(
            &format!(
                "backup: python-final's backup restored {name} gives the files 1.7.17 gave, byte for byte, and keeps \
                 the same files first"
            ),
            said == recorded_restore(get(scenario, "result")) && after == want_after && kept_names == want_kept,
            &(&said, names(&after.0), &after.1, &kept_names),
        );
    }
}

/// Each backup made by hand, read and restored by this app from the very .zip python-final read.
#[test]
fn backups_made_by_hand() {
    let mut c = checks();
    let clock = recorded_clock();
    let zips = session().folder("hand-made zips");
    let mut wrong = Vec::new();
    let mut bzip2 = Vec::new();
    for (i, case) in list(get(fx(), "odd")).iter().enumerate() {
        let name = text(get(case, "name"));
        let p = Place::new(&format!("hand-made {i}"));
        for (rel, raw) in files_of(get(case, "before")) {
            put(&p.top, &rel, &raw, None);
        }
        files::make_folder(&p.prof).unwrap();
        let src = zips.join(format!("{i}.zip"));
        files::write_atomic(&src, &hex(text(get(case, "zip")))).unwrap();
        let before: BTreeSet<(String, Vec<u8>)> = tree(&p.top, &["prog"]).0.into_iter().collect();
        let read = backup::read(&src);
        let apo = get(case, "apo").as_bool().expect("apo");
        let restored = backup::restore(&src, &p.yours(apo), None, &clock);
        let after: BTreeSet<(String, Vec<u8>)> = tree(&p.top, &["data/backups", "prog"]).0.into_iter().collect();
        let changed: Vec<(String, Vec<u8>)> = after.difference(&before).cloned().collect();
        let gone: Vec<(String, Vec<u8>)> = before.difference(&after).cloned().collect();
        if text(get(case, "method")).starts_with("bzip2") {
            bzip2.push((name, read.is_ok(), restore_as_recorded(&restored, &p.top).1, changed.len()));
            continue;
        }
        let same = read_as_recorded(&read) == recorded_read(get(case, "read"))
            && restore_as_recorded(&restored, &p.top) == recorded_restore(get(case, "restore"))
            && changed == files_of(get(case, "changed"))
            && gone == files_of(get(case, "gone"));
        if !same {
            wrong.push(format!(
                "{name}: read {:?}, restore {:?}, changed {:?}, gone {:?}",
                read_as_recorded(&read),
                restore_as_recorded(&restored, &p.top),
                names(&changed),
                names(&gone)
            ));
        }
    }
    c.check(
        "backup: backups made by hand read and restore as in 1.7.17: the same refusals in the same words, the same \
         files written, byte for byte",
        wrong.is_empty(),
        &wrong,
    );
    c.check(
        "backup: a backup packed another way than deflate (bzip2) is refused, nothing written: as no backup when its \
         manifest is packed so, as damaged when only a file of it is (this app unpacks deflate only, as 1.7.17's own \
         backups are; 1.7.17 restored both)",
        bzip2
            == [
                ("a backup packed with bzip2", false, Some(NOT_A_BACKUP.to_owned()), 0),
                ("a profile packed with bzip2", true, Some(DAMAGED.to_owned()), 0),
            ],
        &bzip2,
    );
}

#[test]
fn files_dated_outside_a_zip_s_years() {
    let mut c = checks();
    let recorded = get(fx(), "old_date");
    let p = Place::new("dated outside a zip's years");
    put(&p.top, "Targets/Old.txt", b"20 1\n", Some(365.0 * 86400.0));
    // (2200-01-01: Python's zipfile stopped with struct.error there, 1.7.17's box caught only OSError)
    put(&p.top, "Targets/Late.txt", b"20 2\n", Some(7_258_118_400.0));
    let got = backup::make(&p.path("out/b.zip"), &p.yours(true), &recorded_clock());
    let dated: Vec<(String, [u32; 6])> = match &got {
        Ok(_) => zip_entries(&p.path("out/b.zip")).into_iter().map(|e| (e.0, e.2)).collect(),
        Err(_) => Vec::new(),
    };
    c.check(
        "backup: a file dated before 1980 or after 2107 goes into the backup with the nearest date a .zip holds \
         (1980-01-01, 2107-12-31; 1.7.17's Save a backup stopped there with an error no box showed)",
        text(get(get(recorded, "result"), "words")) == "ZIP does not support timestamps before 1980"
            && dated.iter().any(|(n, d)| n == "inputs/target/Old.txt" && *d == [1980, 1, 1, 0, 0, 0])
            && dated.iter().any(|(n, d)| n == "inputs/target/Late.txt" && *d == [2107, 12, 31, 23, 59, 58]),
        &(&got, &dated),
    );
}

#[test]
fn the_rules_one_by_one() {
    let mut c = checks();
    let wrong: Vec<(String, bool)> = list(get(fx(), "safe"))
        .iter()
        .map(|pair| (text(&list(pair)[0]).to_owned(), list(pair)[1].as_bool().expect("a verdict")))
        .filter(|(name, python)| restorable(name) != *python)
        .collect();
    c.check("backup: every odd name is restorable or not as 1.7.17 decided", wrong.is_empty(), &wrong);
    let wrong: Vec<(String, bool)> = list(get(fx(), "runs_other_files"))
        .iter()
        .map(|pair| (text(&list(pair)[0]).to_owned(), list(pair)[1].as_bool().expect("a verdict")))
        .filter(|(t, python)| runs_other_files(t) != *python)
        .collect();
    c.check(
        "backup: a profile's file runs other files (an Include: or a Device: line) as 1.7.17 read it",
        wrong.is_empty(),
        &wrong,
    );
    let sh = get(fx(), "settings_here");
    let here_of = |v: &Value| v.as_str().map(str::to_owned);
    let wrong: Vec<String> = list(get(sh, "plain"))
        .iter()
        .filter_map(|case| {
            let case = list(case);
            let got = settings_here(&bytes_of(&case[0]), here_of(&case[1]).as_deref());
            (got != bytes_of(&case[2])).then(|| String::from_utf8_lossy(&got).into_owned())
        })
        .collect();
    c.check(
        "backup: a backup's settings are restored with this PC's folder for your files and without the profiles' \
         sources, byte for byte as 1.7.17 wrote them",
        wrong.is_empty(),
        &wrong,
    );
    let wrong: Vec<String> = list(get(sh, "encoded"))
        .iter()
        .filter_map(|case| {
            let got = settings_here(&bytes_of(get(case, "raw")), here_of(get(case, "here")).as_deref());
            (got != bytes_of(get(case, "as_utf8"))).then(|| text(get(case, "encoding")).to_owned())
        })
        .collect();
    c.check(
        "backup: a backup's settings saved with a byte-order mark, as UTF-16 or in Windows-1252 get this PC's folder \
         and lose the profiles' sources as in plain UTF-8 (1.7.17 restored them as they were)",
        wrong.is_empty(),
        &wrong,
    );
    let name = backup::default_name(&recorded_clock());
    c.check(
        "backup: the default name is \"Timbre backup YYYY-MM-DD.zip\" of today",
        name == text(get(fx(), "default_name")),
        &name,
    );
}

/// The first start's places below top (your files in top\files, the data in top\fdata, the seed in top\seed).
fn first_start_place(top: &Path) -> Seed {
    Seed { seed: top.join("seed"), ..Seed::of(&places_at(top, "fdata", "files")) }
}

#[test]
fn the_first_start_in_each_case() {
    let mut c = checks();
    let mut wrong = Vec::new();
    for case in list(get(fx(), "first_start")) {
        let name = text(get(case, "name"));
        let top = session().folder(&format!("first start {name}"));
        for (rel, raw) in files_of(get(case, "seed")) {
            put(&top.join("seed"), &rel, &raw, None);
        }
        for (rel, raw) in files_of(get(case, "before")) {
            put(&top, &rel, &raw, None);
        }
        files::make_folder(&top.join("files")).unwrap();
        let got = first_start_from(&first_start_place(&top));
        let after = tree(&top, &["seed", "prog"]);
        if got.is_err() || after != tree_of(get(case, "after")) {
            wrong.push(format!("{name}: {got:?} {:?} {:?}", names(&after.0), after.1));
        }
    }
    c.check(
        "first start: the samples, their record and the lists copied as 1.7.17 copied them, in every case (a new \
         copy, a start cut between its folders, a cut copy left, files of yours there, an installed copy's seed, \
         none)",
        wrong.is_empty(),
        &wrong,
    );
}

fn moved_of(v: &Value) -> Moved {
    let l: Vec<usize> = list(v).iter().map(|x| int(x) as usize).collect();
    Moved { moved: l[0], renamed: l[1], highest: l[2] }
}

#[test]
fn your_files_as_python_final_moved_them() {
    let mut c = checks();
    let u = get(fx(), "userfiles");
    let p = Place::with_data("userfiles as python-final", "fdata", "files");
    let (top, places) = (&p.top, &p.places);
    let (before, _) = tree_of(get(u, "before"));
    for (rel, raw) in &before {
        put(top, rel, raw, None);
    }
    let rel = |q: &Path| q.strip_prefix(top).map(|r| r.to_string_lossy().replace('\\', "/")).unwrap_or_default();
    let pairs_text = |pairs: &[userfiles::Pair]| pairs.iter().map(|(o, n)| vec![rel(o), rel(n)]).collect::<Vec<_>>();
    let recorded_pairs = |v: &Value| {
        list(v).iter().map(|pr| list(pr).iter().map(|x| text(x).to_owned()).collect::<Vec<_>>()).collect::<Vec<_>>()
    };
    let skip = ["prog", "blocked"];
    let mut wrong = Vec::new();
    let (pairs, sources) = userfiles::old_places(places, Some(&[top.join("old")]));
    let op = get(u, "old_places");
    if pairs_text(&pairs) != recorded_pairs(get(op, "pairs"))
        || sources.iter().map(|s| rel(s)).collect::<Vec<_>>()
            != list(get(op, "sources")).iter().map(|s| text(s).to_owned()).collect::<Vec<_>>()
        || userfiles::count_files(&pairs) as i64 != int(get(u, "count"))
    {
        wrong.push(format!("old places {:?} {sources:?}", pairs_text(&pairs)));
    }
    let moved = userfiles::move_all(&pairs, &sources, &places.sources);
    if moved.as_ref().ok() != Some(&moved_of(get(u, "moved_in")))
        || tree(top, &skip) != tree_of(get(u, "after_moved_in"))
    {
        wrong.push(format!("moved in {moved:?} {:?}", tree(top, &skip).1));
    }
    let onto = userfiles::move_tree(&places.targets, &places.targets);
    if onto.as_ref().ok() != Some(&moved_of(get(u, "onto_itself")))
        || tree(top, &skip) != tree_of(get(u, "after_onto_itself"))
    {
        wrong.push(format!("onto itself {onto:?}"));
    }
    let new = top.join("elsewhere");
    let pairs = userfiles::change_pairs(&places.root, &new);
    let n = userfiles::count_files(&pairs);
    let changed = userfiles::move_all(&pairs, &[], &places.sources);
    if pairs_text(&pairs) != recorded_pairs(get(u, "change_pairs"))
        || n as i64 != int(get(u, "change_count"))
        || changed.as_ref().ok() != Some(&moved_of(get(u, "changed")))
        || tree(top, &skip) != tree_of(get(u, "after_change"))
    {
        wrong.push(format!("changed {changed:?} {:?}", names(&tree(top, &skip).0)));
    }
    let blocked = top.join("blocked");
    files::make_folder(&blocked.join(format!(".timbre-probe-{}", std::process::id()))).unwrap();
    let root = places.root.to_string_lossy().into_owned();
    let cases: Vec<(&str, PathBuf)> = vec![
        ("inside the program", places.program.join("mine")),
        ("the program", places.program.clone()),
        ("inside Targets", places.targets.join("x")),
        ("Targets", places.targets.clone()),
        ("inside Saved EQs in other capitals", PathBuf::from(base::words::upper(&root)).join("SAVED EQS").join("y")),
        ("beside Targets", places.root.join("Targets2")),
        ("a new folder", top.join("fine").join("new")),
        ("your files' folder", places.root.clone()),
        ("a folder where the probe file can't be made", blocked),
    ];
    let problems: Vec<(String, Option<String>)> =
        cases.iter().map(|(name, f)| ((*name).to_owned(), userfiles::problem_with(places, f))).collect();
    let recorded: Vec<(String, Option<String>)> = list(get(u, "problems"))
        .iter()
        .map(|pr| (text(&list(pr)[0]).to_owned(), list(pr)[1].as_str().map(str::to_owned)))
        .collect();
    if problems != recorded || tree(top, &skip) != tree_of(get(u, "after_problems")) {
        wrong.push(format!("problems {problems:?} {:?}", tree(top, &skip).1));
    }
    c.check(
        "your files: python-final's chain (an older copy's files moved in, a folder moved onto itself, Change… to a \
         new folder, the folders refused) gives the same files, folders and words",
        wrong.is_empty(),
        &wrong,
    );
}

#[test]
fn copies_numbered_and_records_merged_as_python_final_did() {
    let mut c = checks();
    let mut wrong = Vec::new();
    for case in list(get(fx(), "highest")) {
        let name = text(get(case, "name"));
        let top = session().folder(&format!("numbered {name}"));
        let (before, folders) = tree_of(get(case, "before"));
        for (rel, raw) in &before {
            put(&top, rel, raw, None);
        }
        for f in &folders {
            files::make_folder(&at(&top, f)).unwrap();
        }
        let got = userfiles::move_tree(&top.join("old"), &top.join("new"));
        if got.as_ref().ok() != Some(&moved_of(get(case, "result"))) || tree(&top, &[]) != tree_of(get(case, "after")) {
            wrong.push(format!("{name}: {got:?} {:?}", names(&tree(&top, &[]).0)));
        }
    }
    c.check(
        "your files: a move numbers its copies, keeps one of the same bytes and leaves emptied folders out as 1.7.17 \
         did (names of every form, a folder of a file's name)",
        wrong.is_empty(),
        &wrong,
    );
    let mut wrong = Vec::new();
    for case in list(get(fx(), "merges")) {
        let name = text(get(case, "name"));
        let p = Place::new(&format!("merged {name}"));
        let (before, _) = tree_of(get(case, "before"));
        for (rel, raw) in &before {
            put(&p.top, rel, raw, None);
        }
        let got = userfiles::merge_sources(&p.path("old/inputs/sources.json"), &p.places.sources);
        if got.is_err() || tree(&p.top, &["prog"]) != tree_of(get(case, "after")) {
            wrong.push(format!("{name}: {got:?} {:?}", tree(&p.top, &["prog"])));
        }
    }
    c.check(
        "your files: an older copy's record merged into ours as 1.7.17 merged it, in every case (ours missing or \
         damaged, either of another form, nothing new), and the older record and its emptied folder gone",
        wrong.is_empty(),
        &wrong,
    );
}

#[test]
fn the_moved_message_and_the_counts() {
    let mut c = checks();
    let w = get(fx(), "words");
    let root = PathBuf::from(text(get(w, "root")));
    let mut wrong: Vec<String> = list(get(w, "files"))
        .iter()
        .filter(|pair| words::files(int(&list(pair)[0]) as usize) != text(&list(pair)[1]))
        .map(|pair| format!("{pair:?}"))
        .collect();
    for pair in list(get(w, "moved")) {
        let said = words::moved_words(&root, &moved_of(&list(pair)[0]));
        if said != text(&list(pair)[1]) {
            wrong.push(said);
        }
    }
    c.check("your files: the moved message and the file counts in 1.7.17's words", wrong.is_empty(), &wrong);
}
