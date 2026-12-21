//! The tests' isolation (tests\infra\test_isolation.py, rebuilt for Rust): every folder the app's code is given is
//! in the session's folder, the one-copy channel is a test copy's own, stale session folders are cleaned away (and
//! kept ones left), the session is spelled the long way, the stand-in Equalizer APO files are tests\helpers\apo.py's
//! byte for byte, and the studio holds the samples by name and the small database lists. Python's checks of module
//! imports, child processes' variables and Inno Setup's place have no Rust counterpart. Rust's session folders are
//! named aeq-rust-tests-*, and a folder's owner is told by its owner.lock (held open while the owner runs) rather
//! than by a process id.

use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime};

use base::files;
use base::guard::long_form;
use base::pyjson::Value;
use testkit::{KEEP_VAR, KEPT, PREFIX, mark_kept, owner_line, session, short, sweep_stale};

fn inside(path: &Path, folder: &Path) -> bool {
    let (p, f) = (long_form(path), long_form(folder));
    p == f || p.starts_with(&format!("{}\\", f.trim_end_matches('\\')))
}

#[test]
fn every_folder_in_the_session() {
    let mut c = testkit::checks();
    let s = session();
    let env = s.env();
    let names = [
        "AUTOEQSTUDIO_ROOT",
        "AUTOEQSTUDIO_DATA",
        "AUTOEQSTUDIO_DOCUMENTS",
        "AUTOEQSTUDIO_DOWNLOADS",
        "AUTOEQSTUDIO_APO_CONFIG",
        "AUTOEQSTUDIO_OLD_SETTINGS",
        "TEMP",
        "TMP",
        "USERPROFILE",
        "APPDATA",
        "LOCALAPPDATA",
    ];
    let outside: Vec<(&str, Option<&str>)> = names
        .iter()
        .map(|n| (*n, env.get(n)))
        .filter(|(_, v)| !v.is_some_and(|v| inside(Path::new(v), &s.root)))
        .collect();
    c.check(
        "isolation: every AUTOEQSTUDIO_* folder, TEMP, the home and AppData are inside the session folder",
        outside.is_empty() && env.get("AUTOEQSTUDIO_APO_INSTALL").is_none(),
        &outside,
    );
    let p = s.places();
    let apo = p.apo_folders(&s.system());
    let wanted: Vec<(&str, PathBuf, PathBuf)> = vec![
        ("ROOT", p.root.clone(), s.studio.clone()),
        ("DATA", p.data.clone(), s.data.clone()),
        ("TARGET_DIR", p.targets.clone(), s.studio.join("Targets")),
        ("MEAS_DIR", p.measurements.clone(), s.studio.join("Measurements")),
        ("CACHE", p.cache.clone(), s.data.join("eq").join("cache")),
        ("apo_folders()", apo.map(|a| a.1).unwrap_or_default(), s.apo_config.clone()),
    ];
    let wrong: Vec<_> = wanted.iter().filter(|(_, got, want)| long_form(got) != long_form(want)).collect();
    c.check(
        "isolation: paths and eq.paths point at the session's studio and stand-in APO folder",
        wrong.is_empty(),
        &wrong,
    );
    let beside = s.studio.parent().unwrap();
    let there: Vec<&str> = ["AutoEQ Local", "EQ Switcher"].into_iter().filter(|n| beside.join(n).exists()).collect();
    let looked = [p.old_app("AutoEQ Local"), p.old_app("EQ Switcher")];
    c.check(
        "isolation: nothing named AutoEQ Local or EQ Switcher beside the copy, and the bring-overs look only there",
        there.is_empty() && looked.iter().all(|l| inside(l, &s.root)) && inside(&p.eq_switcher_settings, &s.root),
        &(there, looked),
    );
    let users = format!("AutoEQStudio-{}", std::env::var("USERNAME").unwrap_or_else(|_| "user".to_owned()));
    c.check(
        "isolation: the session's one-copy channel isn't the user's (a test copy's own)",
        p.channel != users && p.channel.starts_with(&format!("{users}-test")) && p.mutex.is_none(),
        &p.channel,
    );
}

/// A session folder made for a sweep: its owner.txt (or none) and its owner.lock.
fn session_like(top: &Path, name: &str, owner: Option<&str>) -> PathBuf {
    let path = top.join(name);
    files::make_folder(&path).unwrap();
    files::write_atomic(&path.join("owner.lock"), b"").unwrap();
    if let Some(o) = owner {
        files::write_atomic(&path.join("owner.txt"), o.as_bytes()).unwrap();
    }
    path
}

fn left(top: &Path) -> Vec<String> {
    let mut l: Vec<String> =
        std::fs::read_dir(top).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    l.sort();
    l
}

fn names(paths: &[PathBuf]) -> Vec<String> {
    let mut n: Vec<String> = paths.iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect();
    n.sort();
    n
}

#[test]
fn stale_folders_cleaned() {
    let mut c = testkit::checks();
    let top = session().folder("stale");
    let ended = "4294967294 1"; // (no process has this id)
    session_like(&top, &format!("{PREFIX}gone"), Some(ended));
    let alive = session_like(&top, &format!("{PREFIX}alive"), Some(&owner_line(false)));
    session_like(&top, &format!("{PREFIX}reused"), Some(&format!("{} 1", std::process::id())));
    files::make_folder(&top.join(format!("{PREFIX}nobody"))).unwrap();
    session_like(&top, "other-gone", Some(ended));
    let held = files::open_exclusive(&alive.join("owner.lock")).unwrap();
    let gone = sweep_stale(&top);
    drop(held);
    c.check(
        "isolation: a stale session folder (its process gone, or its id taken by another) is deleted; a live one, one \
         without owner.txt and anything not named aeqs-tests-* are kept",
        names(&gone) == [format!("{PREFIX}gone"), format!("{PREFIX}reused")]
            && left(&top) == [format!("{PREFIX}alive"), format!("{PREFIX}nobody"), "other-gone".to_owned()],
        &(names(&gone), left(&top)),
    );
}

/// A read-only file in a read-only folder inside, as git leaves its object files (Windows won't delete them as they
/// are).
fn read_only_inside(folder: &Path) {
    let sub = folder.join("objects").join("ab");
    files::make_folder(&sub).unwrap();
    files::write_atomic(&sub.join("cdef"), b"x").unwrap();
    files::set_read_only(&sub.join("cdef"), true).unwrap();
    files::set_read_only(&sub, true).unwrap();
}

#[test]
fn left_over_and_kept_folders() {
    let mut c = testkit::checks();
    let top = session().folder("left over");
    let two_days_ago = SystemTime::now() - Duration::from_secs(2 * 24 * 3600);
    let ended = "4294967294 1";
    let gone = session_like(&top, &format!("{PREFIX}gone-read-only"), Some(ended));
    read_only_inside(&gone);
    let old_nobody = top.join(format!("{PREFIX}nobody-old"));
    files::make_folder(&old_nobody).unwrap();
    files::make_folder(&top.join(format!("{PREFIX}nobody-new"))).unwrap();
    let kept = session_like(&top, &format!("{PREFIX}kept"), Some(&format!("{ended} {KEPT}")));
    let marked = session_like(&top, &format!("{PREFIX}marked"), Some(ended));
    let other = top.join("other-old");
    files::make_folder(&other).unwrap();
    for p in [&old_nobody, &kept, &marked, &other] {
        files::set_times(p, two_days_ago, two_days_ago).unwrap();
    }
    mark_kept(&marked).unwrap(); // (as a run kept with AUTOEQSTUDIO_KEEP_TEST_FOLDER=1 marks its folder)
    files::set_times(&marked, two_days_ago, two_days_ago).unwrap();
    let swept = sweep_stale(&top);
    c.check(
        "isolation: a stale session folder holding read-only files (git's object files) is deleted all the same, and \
         one without owner.txt untouched for over a day (what a run that couldn't delete its folder left); one kept \
         with AUTOEQSTUDIO_KEEP_TEST_FOLDER=1 (\"kept\" in its owner.txt, from the start or marked at the end), a newer \
         one without owner.txt and anything not named aeqs-tests-* are left alone",
        names(&swept) == [format!("{PREFIX}gone-read-only"), format!("{PREFIX}nobody-old")]
            && left(&top) == [format!("{PREFIX}kept"), format!("{PREFIX}marked"), format!("{PREFIX}nobody-new"), "other-old".to_owned()]
            && owner_line(true).split_whitespace().skip(2).collect::<Vec<_>>() == [KEPT]
            && owner_line(false).split_whitespace().count() == 2,
        &(names(&swept), left(&top)),
    );
    let folder = top.join("a session folder");
    files::make_folder(&folder).unwrap();
    read_only_inside(&folder);
    c.check(
        "isolation: the session folder is deleted at the end with its read-only files and folders too \
         (session.remove_tree, which cleanup() uses)",
        files::remove_tree(&folder).is_ok() && !folder.exists(),
        &folder,
    );
}

/// Set for the inner run below (a test binary started by another test).
const INNER: &str = "AEQ_INNER_SESSION";

#[test]
#[ignore = "run by a_kept_run_s_folder_stays_and_an_ended_one_is_swept"]
fn inner_a_session() {
    if std::env::var_os(INNER).is_some() {
        println!("root: {}", session().root.display());
    }
}

#[test]
fn a_kept_run_s_folder_stays_and_an_ended_one_is_swept() {
    let mut c = testkit::checks();
    let tmp = session().folder("keep flag");
    // (each run is this test binary started again with its TEMP here: its session folder is made here, and its
    // start sweeps here)
    let run = |keep: bool| {
        let mut command = Command::new(std::env::current_exe().unwrap());
        command
            .args(["inner_a_session", "--exact", "--ignored", "--test-threads=1", "--nocapture"])
            .env(INNER, "1")
            .env("TEMP", &tmp)
            .env("TMP", &tmp)
            .env_remove("AUTOEQSTUDIO_CHECK_LOG")
            .env_remove(base::guard::TEST_ROOTS_VAR)
            .creation_flags(0x0800_0000); // (CREATE_NO_WINDOW)
        if keep {
            command.env(KEEP_VAR, "1");
        } else {
            command.env_remove(KEEP_VAR);
        }
        let out = command.output().unwrap();
        let said = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
        // (the test runner writes "test <name> ... " before what the test prints, on the same line)
        let root =
            said.lines().find_map(|l| l.find("root: ").map(|at| PathBuf::from(&l[at + 6..]))).unwrap_or_default();
        (root, said)
    };
    let (kept, kept_said) = run(true);
    let (ended, _) = run(false);
    let ended_after_its_run = ended.is_dir();
    let (last, _) = run(false);
    let owner = files::read(&kept.join("owner.txt")).unwrap_or_default();
    c.check(
        "isolation: a run with AUTOEQSTUDIO_KEEP_TEST_FOLDER=1 keeps its session folder (\"kept\" in its owner.txt, its \
         place said on the error output); the next run's start deletes an ended run's folder and leaves the kept one",
        kept.is_dir()
            && owner.split_whitespace().skip(2).any(|w| w == KEPT)
            && kept_said.contains(&format!("The test folder is kept ({KEEP_VAR}=1"))
            && ended_after_its_run
            && !ended.exists()
            && last.is_dir()
            && [&kept, &ended, &last].iter().all(|r| r.starts_with(&tmp)),
        &(short(&kept_said), &kept, &ended, &last),
    );
}

#[test]
fn session_root_spelled_the_long_way() {
    let mut c = testkit::checks();
    let s = session();
    let long = |p: &Path| base::guard::long_path(p) == p;
    c.check(
        "isolation: the session folder is spelled the long way (its own realpath), as are TEMP and the home",
        long(&s.root) && long(&s.tmp) && long(&s.home) && long(&s.real_temp) && s.root.starts_with(&s.real_temp),
        &(&s.root, &s.tmp, &s.home),
    );
}

fn hex(h: &str) -> Vec<u8> {
    (0..h.len()).step_by(2).map(|i| u8::from_str_radix(&h[i..i + 2], 16).unwrap()).collect()
}

#[test]
fn stand_in_apo_files_and_the_studio() {
    let mut c = testkit::checks();
    let s = session();
    let recorded = testkit::fixture(
        &testkit::project().join("rust").join("base").join("tests").join("fixtures").join("base.json"),
    );
    let apo = recorded.get("apo_stand_in").and_then(Value::as_dict).unwrap();
    let wrong: Vec<&String> = apo
        .iter()
        .filter(|(name, bytes)| std::fs::read(s.apo_config.join(name.as_str())).ok() != bytes.as_str().map(hex))
        .map(|(name, _)| name)
        .collect();
    c.check(
        "isolation: the stand-in Equalizer APO folder holds tests\\helpers\\apo.py's three files byte for byte",
        wrong.is_empty() && apo.len() == 3 && std::fs::read_dir(&s.apo_config).unwrap().count() == 3,
        &wrong,
    );
    let studio = s.studio();
    let cache = s.data.join("eq").join("cache");
    let lists = files::read_json(&cache.join("databases.json"));
    let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap().as_secs_f64();
    let fresh = lists.as_ref().and_then(Value::as_dict).is_some_and(|d| {
        !d.is_empty()
            && d.values().all(|site| site.get("time").and_then(Value::as_f64).is_some_and(|t| (now - t).abs() < 3600.0))
    });
    let settings = files::read_json(&s.data.join("eq").join("settings.json"));
    let folders =
        settings.as_ref().and_then(|v| v.get("library")).and_then(|l| l.get("folders")).and_then(Value::as_list);
    c.check(
        "isolation: the studio holds the samples, the sample target and device by name, the small database lists \
         stamped now, and This PC's search set to the studio's samples",
        studio.join("samples").join("targets").join(testkit::SAMPLE_TARGET).is_file()
            && studio.join("Targets").join(testkit::SAMPLE_TARGET).is_file()
            && std::fs::read_dir(studio.join("Measurements")).map(|d| d.count()).unwrap_or(0) == 10
            && fresh
            && files::read_json(&cache.join("squigsites.json")).is_some()
            && folders
                .is_some_and(|f| f.len() == 1 && f[0].as_str().is_some_and(|p| Path::new(p) == studio.join("samples"))),
        &(lists.is_some(), folders),
    );
    // (until the Python app goes, its tests' small lists and the test kit's copy must stay the same)
    let python = testkit::project().join("tests").join("fixtures").join("db");
    if python.is_dir() {
        let mine = Path::new(env!("CARGO_MANIFEST_DIR")).join("lists");
        let same = ["databases.json", "squigsites.json"]
            .iter()
            .all(|n| std::fs::read(python.join(n)).ok() == std::fs::read(mine.join(n)).ok());
        c.check("isolation: the test kit's small database lists are tests\\fixtures\\db's, byte for byte", same, &mine);
    } else {
        c.skipped(
            "the Python app's tests are gone",
            &["isolation: the test kit's small database lists are tests\\fixtures\\db's, byte for byte"],
        );
    }
}

#[test]
fn time_factor_and_workers() {
    let mut c = testkit::checks();
    let factor = std::env::var("AUTOEQSTUDIO_TIME_FACTOR")
        .ok()
        .and_then(|v| v.parse::<f64>().ok())
        .filter(|f| *f >= 1.0)
        .unwrap_or(1.0);
    let workers = std::env::var("AUTOEQSTUDIO_MAX_WORKERS")
        .ok()
        .and_then(|v| v.parse::<usize>().ok())
        .filter(|n| *n >= 1)
        .unwrap_or(2);
    c.check(
        "timing: a timed check's limit is multiplied by AUTOEQSTUDIO_TIME_FACTOR, and thread pools take \
         AUTOEQSTUDIO_MAX_WORKERS (2 when it isn't set)",
        testkit::time_factor() == factor
            && testkit::seconds(2.0) == Duration::from_secs_f64(2.0 * factor)
            && testkit::max_workers() == workers,
        &(testkit::time_factor(), testkit::max_workers()),
    );
}

const TIMED: &str = "AEQ_INNER_TIMED";

#[test]
#[ignore = "run by a_time_factor_that_gives_no_limit_is_refused"]
fn inner_a_timed_check() {
    if std::env::var_os(TIMED).is_some() {
        println!("limit: {:?}", testkit::seconds(1.0));
    }
}

#[test]
fn a_time_factor_that_gives_no_limit_is_refused() {
    let mut c = testkit::checks();
    // ("inf" made every timed check stop with Rust's own words about a duration, naming no variable)
    let refused: Vec<(&str, Result<f64, String>)> =
        ["inf", "-inf", "nan", "NaN", "0", "-0", "-3", "1e400", "1001", "x"].map(|v| (v, testkit::factor_of(v))).into();
    let taken: Vec<(&str, Result<f64, String>)> =
        ["", " ", "1", " 3 ", "2.5", "4", "0.5", "1000"].map(|v| (v, testkit::factor_of(v))).into();
    let factors: Vec<f64> = taken.iter().filter_map(|(_, r)| r.as_ref().ok().copied()).collect();
    let words = |v: &str| {
        format!(
            "AUTOEQSTUDIO_TIME_FACTOR is \"{v}\", which can't multiply a time limit: set it to a number from 1 to 1000 (3 \
             with several agents at once, 4 as on GitHub), or leave it out for 1"
        )
    };
    // (a test binary run with such a value: its first timed check stops it with those words)
    let tmp = session().folder("time factor");
    let run = |value: &str| {
        let out = Command::new(std::env::current_exe().unwrap())
            .args(["inner_a_timed_check", "--exact", "--ignored", "--test-threads=1", "--nocapture"])
            .env(TIMED, "1")
            .env(testkit::TIME_FACTOR_VAR, value)
            .env("TEMP", &tmp)
            .env("TMP", &tmp)
            .env_remove("AUTOEQSTUDIO_CHECK_LOG")
            .env_remove(base::guard::TEST_ROOTS_VAR)
            .creation_flags(0x0800_0000) // (CREATE_NO_WINDOW)
            .output()
            .unwrap();
        (
            out.status.success(),
            format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)),
        )
    };
    let (inf, three) = (run("inf"), run("3"));
    c.check(
        "timing: AUTOEQSTUDIO_TIME_FACTOR \"inf\", \"nan\", 0 or a negative number (or past 1000, or words) stops the test \
         with words saying what to set instead; an empty one counts as 1, one below 1 as 1",
        refused.iter().all(|(v, r)| r.as_ref().err() == Some(&words(v.trim())))
            && factors == [1.0, 1.0, 1.0, 3.0, 2.5, 4.0, 1.0, 1000.0]
            && !inf.0
            && inf.1.contains(&words("inf"))
            && three.0
            && three.1.contains("limit: 3s"),
        &(refused, taken, short(&inf.1), short(&three.1)),
    );
}

#[test]
fn a_fixed_clock_and_a_stand_in_reader() {
    let mut c = testkit::checks();
    use base::clock::Clock;
    let seconds: Vec<f64> =
        [(1970, 1, 1, 0, 0, 0), (2000, 1, 1, 0, 0, 0), (2024, 2, 29, 0, 0, 0), (2026, 12, 19, 10, 20, 30)]
            .iter()
            .map(|&(y, mo, d, h, mi, s)| testkit::clock_at(y, mo, d, h, mi, s).now().unix)
            .collect();
    let now = testkit::clock_at(2026, 12, 19, 10, 20, 30).now();
    c.check(
        "timing: a fixed clock says its date and time, and its seconds since 1970 (counted as UTC)",
        seconds == [0.0, 946_684_800.0, 1_709_164_800.0, 1_797_675_630.0]
            && now.stamp() == "2026-12-19 10:20:30"
            && now.minute_stamp() == "2026-12-19 10:20"
            && now.file_stamp() == "2026-12-19 102030",
        &(seconds, now),
    );
    use base::text_reader::{ReadError, TextReader, Word};
    let words = vec![Word { text: "-10".to_owned(), x0: 1.0, y0: 2.0, x1: 3.0, y1: 4.0 }];
    let knows = testkit::TruthReader(Some(words.clone()));
    let none = testkit::TruthReader(None);
    c.check(
        "text reader: the stand-in answers a picture's true words, or says it is unavailable",
        knows.words(&[0; 3], 1, 1) == Ok(words) && matches!(none.words(&[0; 3], 1, 1), Err(ReadError::Unavailable(_))),
        &none.words(&[0; 3], 1, 1),
    );
}
