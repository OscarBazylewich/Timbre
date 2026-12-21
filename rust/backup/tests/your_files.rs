//! Your files' folder (tests\app\test_userfiles.py, tests\ui\test_your_files_words.py, test_files_survive.py's parts
//! for the first start and the moves, test_paths.py's first start of an installed copy, and test_settings_screen.py's
//! backup messages, ported): an older copy's targets, measurements and saved EQs moved into your files' folders (a
//! different file of the same name kept as "(2)", the same one not twice, the old records merged), a folder moved onto
//! itself (also by a junction) losing nothing, Change… moving them all to a new folder, which can't be the program's
//! own or one of your files' folders; the messages' "file" or "files", "was" or "were" and "(2), (3) …"; the first
//! start's samples and lists, whole through a power cut.

mod common;

use std::path::{Path, PathBuf};

use backup::first_start::{Seed, first_start, first_start_from};
use backup::userfiles::{self, Moved};
use backup::words;
use backup::{Made, Manifest, Restored};
use base::files;
use base::places::{Env, Places};
use common::{Place, junction, names, put, tree};
use testkit::{StandIns, checks, other_drive, saved_under_cut, session, snapshot};

/// Every file below a folder (rel with "\"), A to Z.
fn have(root: &Path) -> Vec<String> {
    names(&tree(root, &[]).0).into_iter().map(|n| n.replace('/', "\\")).collect()
}

#[test]
fn older_copy_moved_in_onto_itself_and_changed() {
    let mut c = checks();
    // (test_userfiles.py's three tests ran as a chain on one set of folders: your files in top\files, the data in
    // top\fdata)
    let p = Place::with_data("userfiles", "fdata", "files");
    let (top, places) = (&p.top, &p.places);
    let old = top.join("old");
    for (rel, text) in [
        ("old/inputs/target/T.csv", "20 0"),
        ("old/inputs/measurement/M L.txt", "20 1"),
        ("old/output/My EQ.txt", "Preamp: -3 dB"),
        ("old/inputs/sources.json", r#"{"M L.txt": {"site": "Old"}, "T.csv": {"site": "Old"}}"#),
        ("files/Measurements/M L.txt", "20 9"), // (a different file of the same name: both kept)
        ("files/Targets/T.csv", "20 0"),        // (the same file: not kept twice)
        ("fdata/eq/sources.json", r#"{"T.csv": {"site": "Ours"}}"#),
    ] {
        put(top, rel, text.as_bytes(), None);
    }
    let (pairs, sources) = userfiles::old_places(places, Some(std::slice::from_ref(&old)));
    let n = userfiles::count_files(&pairs);
    let moved = userfiles::move_all(&pairs, &sources, &places.sources).expect("the move");
    let recs = files::read(&places.sources)
        .map(|t| base::pyjson::loads(&t).map(|v| base::pyjson::dumps(&v, &Default::default())));
    let old_left: Vec<String> = std::fs::read_dir(&old)
        .map(|e| e.flatten().map(|e| e.path().display().to_string()).collect())
        .unwrap_or_default();
    c.check(
        "your files: an older copy's targets, measurements and saved EQs moved into their folders; a different file \
         of the same name kept as (2), the same one not twice; the old records merged, ours first; the old folders \
         gone",
        (n, moved) == (3, Moved { moved: 2, renamed: 1, highest: 2 })
            && have(&places.root)
                == ["Measurements\\M L (2).txt", "Measurements\\M L.txt", "Saved EQs\\My EQ.txt", "Targets\\T.csv"]
            && recs.as_ref().ok().and_then(|r| r.as_ref().ok()).map(String::as_str)
                == Some(r#"{"T.csv": {"site": "Ours"}, "M L.txt": {"site": "Old"}}"#)
            && old_left.is_empty(),
        &(n, moved, have(&places.root), &recs, &old_left),
    );

    // (one folder reached by two paths, e.g. a mapped drive; first the same path: nothing removed)
    let same = userfiles::move_tree(&places.targets, &places.targets);
    let link = top.join("targets-link");
    let made = junction(&places.targets, &link);
    let linked = userfiles::same_folder(&link, &places.targets);
    let by_link = userfiles::move_tree(&link, &places.targets);
    if link.exists() {
        files::remove_tree(&link).expect("the junction only: its folder stays");
    }
    c.check(
        "your files: moving a folder onto itself, or onto itself by another path (a junction), removes nothing",
        made && same.as_ref().ok() == Some(&Moved::default())
            && by_link.as_ref().ok() == Some(&Moved::default())
            && linked
            && places.targets.join("T.csv").is_file(),
        &(made, &same, &by_link, linked),
    );

    // (to a new folder; folders that can't hold them: inside the program's folder, here the test's copy of it, and
    // inside one of your files' own folders)
    let new = top.join("elsewhere");
    let pairs = userfiles::change_pairs(&places.root, &new);
    let moved = userfiles::move_all(&pairs, &[], &places.sources).expect("the change");
    let there = have(&new);
    let why: Vec<Option<String>> = [places.program.join("mine"), places.targets.join("x"), top.join("fine")]
        .iter()
        .map(|f| userfiles::problem_with(places, f))
        .collect();
    c.check(
        "your files: Change… moves them all into the new folder's same folders; not into the program's folder or one \
         of your files' own",
        (moved.moved, moved.renamed) == (4, 0)
            && there.len() == 4
            && there.iter().any(|t| t.starts_with("Targets\\"))
            && why[0].as_deref().is_some_and(|w| w.contains("installation directory"))
            && why[1].as_deref().is_some_and(|w| w.contains("Targets"))
            && why[2].is_none(),
        &(moved, &there, &why),
    );
}

#[test]
fn move_gives_the_highest_copy_number() {
    let mut c = checks();
    // (the number that the message needs: a file with "name.txt" and "name (2).txt" already there becomes "(3)")
    let top = session().folder("highest copy number");
    for (rel, text) in [
        ("old/M.txt", "20 1"),
        ("old/N.txt", "20 5"),
        ("new/M.txt", "20 2"),
        ("new/M (2).txt", "20 3"),
        ("new/N.txt", "20 6"),
    ] {
        put(&top, rel, text.as_bytes(), None);
    }
    let got = userfiles::move_tree(&top.join("old"), &top.join("new")).expect("the move");
    let in_new = have(&top.join("new"));
    c.check(
        "your files: a move gives the highest copy number that a renamed file got (3 when (2) was taken)",
        got == Moved { moved: 2, renamed: 2, highest: 3 }
            && in_new == ["M (2).txt", "M (3).txt", "M.txt", "N (2).txt", "N.txt"],
        &(got, &in_new),
    );
}

/// The texts of the offer to move (Found …), of Change… (Move … to …?) and of the message after the move, for the
/// numbers of files found, moved and renamed and the highest copy number given (test_your_files_words.py's boxes).
fn texts(found: usize, moved: usize, renamed: usize, highest: usize) -> (Vec<String>, Vec<String>) {
    let root = Path::new("C:\\new");
    let offer = format!("{}\n{}", words::STORED_IN, words::offer(root, found, &["C:\\old\\inputs".to_owned()]));
    let change = format!("{}\n{}", words::move_question(found, Path::new("D:\\Mine")), words::MOVE_AND_RESTART);
    let after = words::moved_words(root, &Moved { moved, renamed, highest });
    (vec![offer, change], vec![after.clone(), after])
}

#[test]
fn your_files_words() {
    let mut c = checks();
    let root = "C:\\new";
    let (asked, infos) = texts(1, 1, 1, 2);
    c.check(
        "your files: one file is “1 file” in Found …, in Move … to …? and in Moved …, and one renamed copy “was renamed \
         with (2)”",
        asked.len() == 2
            && asked[0].contains("Found 1 file from a previous version in:")
            && asked[1].starts_with("Move 1 file to D:\\Mine?")
            && infos
                == vec![
                    format!(
                        "Moved 1 file to {root}.\n\n1 had duplicate names and was renamed with (2) to keep both copies."
                    );
                    2
                ]
            && !asked.iter().chain(&infos).any(|t| t.contains("file(s)")),
        &(&asked, &infos),
    );
    let (asked, infos) = texts(2, 2, 2, 2);
    c.check(
        "your files: two files are “2 files”, and two renamed copies “were renamed with (2)”",
        asked.len() == 2
            && asked[0].contains("Found 2 files from a previous version in:")
            && asked[1].starts_with("Move 2 files to D:\\Mine?")
            && infos
                == vec![
                    format!(
                        "Moved 2 files to {root}.\n\n2 had duplicate names and were renamed with (2) to keep both \
                         copies."
                    );
                    2
                ],
        &(&asked, &infos),
    );
    let (_, infos) = texts(3, 3, 2, 3);
    c.check(
        "your files: when a renamed copy got (3), the message says “renamed with (2), (3) …”",
        infos
            == vec![
                format!(
                    "Moved 3 files to {root}.\n\n2 had duplicate names and were renamed with (2), (3) … to keep both \
                     copies."
                );
                2
            ],
        &infos,
    );
}

#[test]
fn backup_messages_say_one_file_and_one_profile() {
    let mut c = checks();
    // (the owner typed "{n} files ({n} profiles)", the words for more than one; a count of 1 said "1 files" and
    // "1 profiles")
    let mut said: (Vec<String>, Vec<String>, Vec<String>) = Default::default();
    for (files, profiles) in [(1usize, 1usize), (2, 0)] {
        let made = Made { made: "today".to_owned(), files, profiles };
        said.0.push(words::saved(&made, Path::new("b.zip")));
        let info =
            Manifest { made: "today".to_owned(), files: files as i64, profiles: profiles as i64, names: Vec::new() };
        said.1.push(words::restore_question(&info).split('\n').next().unwrap_or("").to_owned());
        let got = Restored { files, profiles: 0, kept: "kept.zip".to_owned(), skipped: Vec::new(), no_apo: Vec::new() };
        said.2.push(words::restored(&got).split(" Your").next().unwrap_or("").to_owned());
    }
    c.check(
        "settings: the backup messages say \"1 file\" and \"1 profile\" for one, and keep the owner's \"files\" and \
         \"profiles\" for any other count",
        said == (
            vec!["Saved 1 file (1 profile) to b.zip".to_owned(), "Saved 2 files (0 profiles) to b.zip".to_owned()],
            vec![
                "Restore backup from today (1 file, 1 profile)?".to_owned(),
                "Restore backup from today (2 files, 0 profiles)?".to_owned(),
            ],
            vec!["Restored 1 file.".to_owned(), "Restored 2 files.".to_owned()],
        ),
        &said,
    );
}

#[test]
fn a_restore_names_equalizer_apo_only_for_its_own_files() {
    let mut c = checks();
    // (a file that is in no folder of the app, left out of the restore, was said to be a profile's EQ file left out
    // because Equalizer APO isn't installed)
    let restored = |skipped: &[&str], no_apo: &[&str]| {
        let owned = |l: &[&str]| l.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        words::restored(&Restored {
            files: 1,
            profiles: 0,
            kept: "kept.zip".to_owned(),
            skipped: owned(skipped),
            no_apo: owned(no_apo),
        })
    };
    let said = [
        restored(&["inputs/old/x.csv"], &[]),
        restored(&["apo-profiles/a.txt"], &["apo-profiles/a.txt"]),
        restored(&[], &[]),
    ];
    let got: Vec<bool> = said.iter().map(|t| t.contains("Equalizer APO isn't installed")).collect();
    c.check(
        "settings: after Load a backup…, the line about Equalizer APO shows only when a profile's EQ file was left \
         out, not for another file left out",
        got == [false, true, false],
        &(&got, &said),
    );
    let with_apo = restored(&["apo-profiles/Inc.txt"], &[]);
    c.check(
        "settings: after Load a backup…, the line about Equalizer APO doesn't show for a profile left out for its \
         Include: or Device: line while Equalizer APO is installed (1.7.17 showed it)",
        !with_apo.contains("Equalizer APO"),
        &with_apo,
    );
}

/// The first start's places for a test: your files in top\files, the data in top\data, the seed in top\seed.
fn seed_in(top: &Path) -> (Places, Seed) {
    let text = |p: PathBuf| p.to_string_lossy().into_owned();
    let env = Env::from_pairs([
        ("AUTOEQSTUDIO_ROOT", text(top.join("files"))),
        ("AUTOEQSTUDIO_DATA", text(top.join("data"))),
        ("AUTOEQSTUDIO_DOCUMENTS", text(top.join("docs"))),
    ]);
    let places = Places::locate(&env, &top.join("prog").join("app"), &top.join("prog"), &StandIns::default());
    let seed = Seed { seed: top.join("seed"), ..Seed::of(&places) };
    (places, seed)
}

#[test]
fn the_first_starts_samples_and_lists() {
    let mut c = checks();
    let top = session().folder("first start");
    for (rel, text) in [
        ("seed/Targets/T.txt", "20 1\n"),
        ("seed/Measurements/M.txt", "20 1\n"),
        ("seed/sources.json", "{}"),
        ("seed/cache/databases.json", "{}"),
    ] {
        put(&top, rel, text.as_bytes(), None);
    }
    let (places, seed) = seed_in(&top);
    let cut = saved_under_cut(&top, || first_start_from(&seed));
    let made: Vec<&PathBuf> = cut.changed.iter().filter(|p| !p.starts_with(top.join("seed"))).collect();
    let left: Vec<&PathBuf> = cut.left.iter().filter(|p| !p.to_string_lossy().ends_with(".part")).collect();
    c.check(
        "first start: a power cut in the middle leaves no half sample, list or record",
        made.is_empty() && left.is_empty() && cut.error.is_some(),
        &(&cut, &made, &left),
    );
    let again = first_start_from(&seed);
    c.check(
        "first start: the next start copies the samples and the lists whole",
        again.is_ok()
            && places.targets.join("T.txt").is_file()
            && places.measurements.join("M.txt").is_file()
            && places.sources.is_file()
            && !files_part(&places.targets).exists(),
        &(&again, have(&top)),
    );
}

fn files_part(folder: &Path) -> PathBuf {
    let mut p = folder.as_os_str().to_owned();
    p.push(".part");
    PathBuf::from(p)
}

#[test]
fn a_first_start_cut_between_its_folders() {
    let mut c = checks();
    // (Targets renamed, Measurements copied but not renamed yet: the next start renames it)
    let top = session().folder("first start cut between");
    for (rel, text) in [
        ("seed/Targets/T.txt", "20 1\n"),
        ("seed/Measurements/M.txt", "20 1\n"),
        ("files/Targets/Mine.txt", "mine"),
        ("files/Measurements.part/M.txt", "20 1\n"),
    ] {
        put(&top, rel, text.as_bytes(), None);
    }
    let (places, seed) = seed_in(&top);
    let got = first_start_from(&seed);
    c.check(
        "first start: a whole copy left before its rename is renamed; the folder there is left as it is",
        got.is_ok()
            && have(&places.measurements) == ["M.txt"]
            && have(&places.targets) == ["Mine.txt"]
            && !files_part(&places.measurements).exists(),
        &(&got, have(&top)),
    );
}

#[test]
fn installed_copy_s_first_start() {
    let mut c = checks();
    // (an installed copy with what its installer puts beside it for the first start: a target and the database
    // lists; AppData and Documents in the test's folder. The places themselves are base's check of the same name)
    let top = session().folder("installed first start");
    let prog = top.join("inst");
    put(&prog, "app/installed.txt", b"installed", None);
    for rel in ["first-start/Targets/T.txt", "first-start/cache/databases.json"] {
        put(&prog, rel, b"seed", None);
    }
    let text = |p: PathBuf| p.to_string_lossy().into_owned();
    let env = Env::from_pairs([
        ("APPDATA", text(top.join("roam"))),
        ("LOCALAPPDATA", text(top.join("local"))),
        ("AUTOEQSTUDIO_DOCUMENTS", text(top.join("docs"))),
        ("USERPROFILE", text(top.join("home"))),
    ]);
    let places = Places::locate(&env, &prog.join("app"), &prog, &StandIns::default());
    let got = first_start(&places);
    let seeded = have(&places.root);
    c.check(
        "installed: your files in Documents, settings and log in AppData\\Roaming, downloads and caches in \
         AppData\\Local, samples in the program; nothing brought over from the retired apps; the first start puts the \
         sample curves and the database lists in place",
        got.is_ok()
            && places.installed
            && files::inside(&places.root, &top.join("docs"))
            && files::inside(&places.cache, &top.join("local"))
            && seeded == ["Targets\\T.txt"]
            && places.cache.join("databases.json").is_file(),
        &(&got, &seeded, &places),
    );
}

#[test]
fn your_files_moved_to_a_new_folder() {
    let mut c = checks();
    // (a rename on the same drive goes in one step, with no fsync: the file is then at its new place, whole; across
    // drives the copy is cut, and the file stays where it was)
    let mut results = Vec::new();
    for across in [false, true] {
        let top = session().folder("moved to a new folder");
        let (old, new) = (top.join("old"), top.join("new"));
        put(&top, "old/Targets/T.txt", b"20 1\n", None);
        let before = snapshot(&top);
        let cut = if across {
            other_drive(&old, || saved_under_cut(&top, || userfiles::move_tree(&old, &new).map(|_| ())))
        } else {
            saved_under_cut(&top, || userfiles::move_tree(&old, &new).map(|_| ()))
        };
        let after = snapshot(&top);
        let kept = before.values().all(|data| after.values().any(|v| v == data));
        let half: Vec<&PathBuf> =
            after.iter().filter(|(_, d)| !before.values().any(|v| v == *d)).map(|(p, _)| p).collect();
        results.push((across, kept && half.is_empty() && cut.left.is_empty(), format!("{cut:?} {half:?}")));
    }
    c.check(
        "your files: a move cut off loses no file and leaves no half copy",
        results.iter().all(|(_, ok, _)| *ok),
        &results,
    );
}

#[test]
fn the_offer_and_change_words() {
    let mut c = checks();
    // (today's words of each box about your files' folder and of Backup's boxes, from the inventories: SW-106, SW-108,
    // SW-111, SW-114, SW-116, EW-Y01, EW-Y04, EW-Y06, EW-Y07)
    let (root, new) = (Path::new("C:\\Users\\me\\Documents\\AutoEQ Studio"), Path::new("D:\\Mine"));
    let places = ["C:\\old\\inputs".to_owned(), "C:\\old\\output".to_owned()];
    let failed = std::io::Error::other("[WinError 32] The process cannot access the file: 'x'");
    let said = [
        words::FILES_TITLE.to_owned(),
        words::STORED_IN.to_owned(),
        words::offer(root, 3, &places),
        words::move_question(2, new),
        words::MOVE_AND_RESTART.to_owned(),
        words::use_question(new),
        words::move_failed_at_start(&failed),
        words::move_failed_on_change(&failed, root, new),
        words::couldnt_save(&failed),
        words::couldnt_restore(&failed),
        words::BACKUP_TITLE.to_owned(),
        words::LOAD_TITLE.to_owned(),
        words::saved(&Made { made: "m".to_owned(), files: 3, profiles: 2 }, Path::new("C:\\b.zip")),
        words::restore_question(&Manifest {
            made: "2026-12-19 12:00".to_owned(),
            files: 3,
            profiles: 1,
            names: Vec::new(),
        }),
        words::restored(&Restored {
            files: 3,
            profiles: 0,
            kept: "C:\\kept.zip".to_owned(),
            skipped: vec!["apo-profiles/P.txt".to_owned()],
            no_apo: vec!["apo-profiles/P.txt".to_owned()],
        }),
    ];
    let want = [
        "Your AutoEQ Studio files",
        "Your targets, measurements, and saved EQs are stored in:",
        "C:\\Users\\me\\Documents\\AutoEQ Studio\n\nFound 3 files from a previous version in:\nC:\\old\\inputs\nC:\\old\\output\
         \n\nMove them to the current folder? Existing files won't be overwritten.",
        "Move 2 files to D:\\Mine?",
        "Existing files won't be overwritten. AutoEQ Studio will restart to apply the change.",
        "Use D:\\Mine for your files? AutoEQ Studio will restart to apply the change.",
        "Couldn't move all files ([WinError 32] The process cannot access the file: 'x'). You'll be prompted for the \
         remaining files next time AutoEQ Studio starts.",
        "Couldn't move all files ([WinError 32] The process cannot access the file: 'x'). Still using \
         C:\\Users\\me\\Documents\\AutoEQ Studio; files already moved are in D:\\Mine.",
        "Couldn't save backup: [WinError 32] The process cannot access the file: 'x'",
        "Couldn't restore backup: [WinError 32] The process cannot access the file: 'x'",
        "Backup",
        "Load a backup",
        "Saved 3 files (2 profiles) to C:\\b.zip",
        "Restore backup from 2026-12-19 12:00 (3 files, 1 profile)?\n\nThis replaces your current settings, History, \
         profiles, and matching files (other files are kept). Your current data is backed up first, then the app \
         restarts.",
        "Restored 3 files. Your previous data was backed up to C:\\kept.zip.\n\nProfile EQ files weren't restored \
         because Equalizer APO isn't installed. Install Equalizer APO, then restore the backup again.\n\nAutoEQ Studio \
         will now restart.",
    ];
    let wrong: Vec<(&String, &str)> = said.iter().zip(want).filter(|(s, w)| s.as_str() != *w).collect();
    c.check(
        "your files: the offer, Change…'s questions, a move that failed and Backup's boxes say today's words",
        wrong.is_empty(),
        &wrong,
    );
}

#[test]
fn older_places_only_for_a_copy_of_its_own() {
    let mut c = checks();
    // (a copy run from its folder: where older copies kept your files, below the program's folder, Documents\AutoEQ
    // Studio and your files' folder; a test copy, with folders of its own, is never asked)
    let top = session().folder("older places");
    let prog = top.join("prog");
    for rel in [
        "prog/inputs/target/T.txt",
        "prog/inputs/sources.json",
        "docs/AutoEQ Studio/output/E.txt",
        "prog/output/sub/F.txt",
        "docs/AutoEQ Studio/inputs/measurement/empty/.keep",
    ] {
        put(&top, rel, b"1", None);
    }
    files::remove_file(&top.join("docs/AutoEQ Studio/inputs/measurement/empty/.keep")).unwrap();
    let text = |p: PathBuf| p.to_string_lossy().into_owned();
    let env =
        Env::from_pairs([("AUTOEQSTUDIO_DOCUMENTS", text(top.join("docs"))), ("USERPROFILE", text(top.join("home")))]);
    files::make_folder(&prog.join("app")).unwrap();
    let places = Places::locate(&env, &prog.join("app"), &prog, &StandIns::default());
    let (pairs, sources) = userfiles::old_places(&places, None);
    let rel = |p: &Path| p.strip_prefix(&top).map(|r| r.display().to_string()).unwrap_or_default();
    let got: Vec<(String, String)> = pairs.iter().map(|(o, n)| (rel(o), rel(n))).collect();
    let offered: Vec<String> = userfiles::offered_places(&pairs, &sources).iter().map(|p| rel(Path::new(p))).collect();
    let test_copy = Place::new("older places, a test copy");
    put(&test_copy.places.program, "inputs/target/T.txt", b"1", None);
    let none = userfiles::old_places(&test_copy.places, None);
    c.check(
        "your files: older places are looked for below the program's folder, Documents\\AutoEQ Studio and your files' \
         folder of a copy of its own (folders with files only), never for a test copy",
        got == [
            ("prog\\inputs\\target".to_owned(), "docs\\AutoEQ Studio\\Targets".to_owned()),
            ("prog\\output".to_owned(), "docs\\AutoEQ Studio\\Saved EQs".to_owned()),
            ("docs\\AutoEQ Studio\\output".to_owned(), "docs\\AutoEQ Studio\\Saved EQs".to_owned()),
        ] && sources.iter().map(|s| rel(s)).collect::<Vec<_>>() == ["prog\\inputs\\sources.json"]
            && userfiles::count_files(&pairs) == 3
            && offered == ["docs\\AutoEQ Studio\\output", "prog\\inputs", "prog\\output"]
            && none == (Vec::new(), Vec::new()),
        &(&got, &sources, &offered, &none),
    );
}

#[test]
fn an_older_place_named_with_a_backslash_at_its_end() {
    let mut c = checks();
    // (your files' folder setting is kept as written, a "\" at its end too: Documents\AutoEQ Studio\ and Documents\AutoEQ
    // Studio were two older places, so each file was offered twice and the move failed on the record it had merged)
    let p = Place::with_data("older place with a backslash", "fdata", "files");
    put(&p.top, "old/inputs/target/T.csv", b"20 0", None);
    put(&p.top, "old/inputs/sources.json", br#"{"T.csv": {"site": "Old"}}"#, None);
    let old = p.top.join("old");
    let mut with_end = old.clone().into_os_string();
    with_end.push("\\");
    let (pairs, sources) = userfiles::old_places(&p.places, Some(&[PathBuf::from(with_end), old.clone()]));
    let n = userfiles::count_files(&pairs);
    let moved = userfiles::move_all(&pairs, &sources, &p.places.sources).map_err(|e| e.to_string());
    c.check(
        "your files: an older place named with and without a \"\\\" at its end is one place: its files offered and \
         moved once",
        (pairs.len(), sources.len(), n) == (1, 1, 1)
            && moved == Ok(Moved { moved: 1, renamed: 0, highest: 0 })
            && have(&p.places.root) == ["Targets\\T.csv"]
            && p.places.sources.is_file()
            && !old.join("inputs").exists(),
        &(pairs.len(), sources.len(), n, &moved, have(&p.places.root)),
    );
}

/// Targets\a\a\…\a\x.txt, `levels` folders deep, made from the bottom up by renames that name short paths only: the
/// tests' write guard refuses a path over 256 characters.
fn deep_tree(p: &Place, levels: usize) {
    let (mut from, mut to) = (p.top.join("s"), p.top.join("t"));
    put(&from, "a/x.txt", b"20 1\n", None);
    let step = (240usize.saturating_sub(to.as_os_str().len() + 2) / 2).max(1);
    let mut depth = 1;
    while depth < levels {
        let more = step.min(levels - depth);
        let bottom = (0..more).fold(to.clone(), |q, _| q.join("a"));
        files::make_folder(&bottom).unwrap();
        files::replace(&from.join("a"), &bottom.join("a")).unwrap();
        files::remove_tree(&from).unwrap();
        std::mem::swap(&mut from, &mut to);
        depth += more;
    }
    files::make_folder(&p.places.targets).unwrap();
    files::replace(&from.join("a"), &p.places.targets.join("a")).unwrap();
    files::remove_tree(&from).unwrap();
}

#[test]
fn a_deep_folder_tree() {
    let mut c = checks();
    // (a walk that called itself for each folder level used about 5 KB of its thread's stack a level: it ran out at 10
    // levels on a thread of 64 KB and at 700 on a command's of 2 MB, and the whole app ended (measured 2026-12-21).
    // This walk needs under 16 KB at any depth; the backup's deflate needs over 64 KB, so it runs on the test's thread)
    const LEVELS: usize = 100;
    let p = Place::with_data("a deep folder tree", "data", "files");
    deep_tree(&p, LEVELS);
    let (root, targets, new) = (p.places.root.clone(), p.places.targets.clone(), p.top.join("elsewhere"));
    let (pairs, n, onto_itself) = std::thread::Builder::new()
        .stack_size(128 << 10)
        .spawn(move || {
            let pairs = userfiles::change_pairs(&root, &new);
            let n = userfiles::count_files(&pairs);
            // (onto itself, which writes nothing: a move into a new folder this deep is refused by the write guard)
            let onto_itself = userfiles::move_tree(&targets, &targets).map_err(|e| e.to_string());
            (pairs.len(), n, onto_itself)
        })
        .expect("a thread")
        .join()
        .expect("the thread's answers");
    let made = backup::make(&p.path("b.zip"), &p.yours(false), &*testkit::clock_at(2026, 12, 19, 12, 0, 0))
        .map(|m| m.files)
        .map_err(|e| e.to_string());
    let in_zip: Vec<String> = zip::ZipArchive::new(std::fs::File::open(p.path("b.zip")).expect("the backup"))
        .map(|z| z.file_names().map(|n| n.map(|n| n.into_owned()).unwrap_or_default()).collect())
        .unwrap_or_default();
    let deepest = format!("inputs/target/{}x.txt", "a/".repeat(LEVELS));
    let still = (0..LEVELS).fold(p.places.targets.clone(), |q, _| q.join("a")).join("x.txt").is_file();
    c.check(
        "your files: a folder tree 100 levels deep is offered for a move and moved onto itself on a thread of 128 KB, \
         and backed up (a walk that called itself for each level ended the whole app at 700 levels on a command's \
         thread of 2 MB)",
        (pairs, n) == (1, 1)
            && onto_itself == Ok(Moved::default())
            && still
            && made == Ok(1)
            && in_zip == ["backup.json", deepest.as_str()],
        &(pairs, n, &onto_itself, still, &made, in_zip.len()),
    );
}
