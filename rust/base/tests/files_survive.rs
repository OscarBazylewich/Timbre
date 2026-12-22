//! The app's files through a crash or a power cut in the middle of a save (tests\app\test_files_survive.py's file
//! parts, ported): a process killed while it saves leaves the old file or the new one, whole; copies and moves whole
//! or not at all; the data on the disk before its rename; a copy keeps its read-only mark and its time; a file in use
//! is never left twice or half; whether a save could be done, asked before it (a read-only file, one in use, a folder
//! this user may not add to), as Load a backup asks it of every file; and the app's log (set aside past 1 MB, or added
//! to while another program holds it). Everything in the test's own folder (testkit's power cut: a save made to fail
//! just before its rename). Backups, the first start and your files' moves are the backup crate's.

use std::fs::OpenOptions;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant, UNIX_EPOCH};

use base::clock::SystemClock;
use base::files::{self, Kind, RETRIES};
use base::log::Log;
use base::pyjson::Value;
use testkit::{checks, other_drive, saved_under_cut, seconds, session};

/// Windows' share modes: others may read and write the file, but not rename or delete it (FILE_SHARE_DELETE left
/// out), as a running program holds its files.
const READ_WRITE_SHARING: u32 = 0x1 | 0x2;

const WRITER_PATH: &str = "AEQ_WRITER_PATH";

/// The writer another test starts and kills: saves a large JSON file again and again through write_atomic, in the
/// folder its parent gave it (the guard allows it: AUTOEQSTUDIO_TEST_ROOTS).
#[test]
#[ignore = "started by a_process_killed_while_it_saves_leaves_a_whole_file"]
fn writer_that_is_killed() {
    let Some(path) = std::env::var_os(WRITER_PATH) else {
        return;
    };
    session();
    let big = "x".repeat(2_000_000);
    let mut n = 0u64;
    loop {
        let _ = files::write_atomic(Path::new(&path), format!("{{\"n\": {n}, \"pad\": \"{big}\"}}").as_bytes());
        n += 1;
    }
}

/// The saved file's "n", or what's wrong with it; a file Windows still holds for a killed writer is read again.
fn saved_n(path: &Path) -> Result<i64, String> {
    let start = Instant::now();
    loop {
        match std::fs::read(path) {
            Ok(raw) => {
                let text = String::from_utf8(raw).map_err(|e| e.to_string())?;
                let v = base::pyjson::loads(&text).map_err(|e| format!("cut off: {e}"))?;
                return v.get("n").and_then(base::pyjson::Value::as_i64).ok_or_else(|| "no n".to_owned());
            }
            Err(_) if start.elapsed() < seconds(2.0) => std::thread::sleep(Duration::from_millis(25)),
            Err(e) => return Err(e.to_string()),
        }
    }
}

#[test]
fn a_process_killed_while_it_saves_leaves_a_whole_file() {
    let mut c = checks();
    // (a crash in the middle of a save: the file is the one before or the one after, never cut off)
    let s = session();
    let folder = s.folder("killed");
    let path = folder.join("settings.json");
    files::write_atomic(&path, b"{\"n\": -1, \"pad\": \"\"}").unwrap();
    let exe = std::env::current_exe().unwrap();
    let mut seen = Vec::new();
    for delay in [20, 45, 70, 95, 120] {
        let mut writer = Command::new(&exe)
            .args(["writer_that_is_killed", "--exact", "--ignored", "--test-threads=1"])
            .env(WRITER_PATH, &path)
            .env(base::guard::TEST_ROOTS_VAR, &folder)
            .env("TEMP", &s.tmp)
            .env("TMP", &s.tmp)
            .env_remove("AUTOEQSTUDIO_CHECK_LOG")
            .env_remove("AUTOEQSTUDIO_KEEP_TEST_FOLDER")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(0x0800_0000) // (CREATE_NO_WINDOW)
            .spawn()
            .unwrap();
        // the writer is saving once the file has changed; it is killed a while after that, at a different point of
        // its save each time
        let before = saved_n(&path);
        let started = Instant::now();
        while saved_n(&path) == before
            && started.elapsed() < seconds(10.0)
            && writer.try_wait().is_ok_and(|ended| ended.is_none())
        {
            std::thread::sleep(Duration::from_millis(5));
        }
        std::thread::sleep(Duration::from_millis(delay));
        writer.kill().unwrap();
        writer.wait().unwrap();
        seen.push(saved_n(&path));
    }
    // (the killed writer's own temporary files: it had no chance to remove them; Windows lets go a moment later)
    for entry in std::fs::read_dir(&folder).unwrap().flatten() {
        if entry.file_name().to_string_lossy().ends_with(".tmp") {
            let started = Instant::now();
            while files::remove_file(&entry.path()).is_err() && started.elapsed() < seconds(2.0) {
                std::thread::sleep(Duration::from_millis(25));
            }
        }
    }
    c.check(
        "files: a process killed while it saves leaves the file whole each time (the one before or after)",
        seen.iter().all(Result::is_ok) && seen.iter().any(|n| matches!(n, Ok(x) if *x >= 0)),
        &seen,
    );
}

#[test]
fn copies_and_moves() {
    let mut c = checks();
    let folder = session().folder("copies");
    let src = folder.join("a.txt");
    files::write_atomic(&src, b"the file").unwrap();
    let cut = saved_under_cut(&folder, || files::copy_atomic(&src, &folder.join("b.txt"), RETRIES));
    c.check(
        "files: a copy cut off leaves no copy and no temporary file",
        cut.changed.is_empty() && cut.left.is_empty(),
        &cut,
    );
    let other = folder.join("other drive"); // (a move to another drive: copied, then the source removed)
    files::make_folder(&other).unwrap();
    let cut = other_drive(&folder, || saved_under_cut(&folder, || files::move_file(&src, &other.join("a.txt"))));
    c.check(
        "files: a move to another drive cut off leaves the file where it was, whole, and no copy",
        cut.error.is_some() && cut.changed.is_empty() && cut.left.is_empty() && src.is_file(),
        &cut,
    );
    other_drive(&folder, || files::move_file(&src, &other.join("a.txt"))).unwrap();
    c.check(
        "files: the move then goes whole",
        !src.exists() && files::read(&other.join("a.txt")).ok().as_deref() == Some("the file"),
        &std::fs::read_dir(&other).map(|d| d.count()).ok(),
    );
}

#[test]
fn the_apps_log() {
    let mut c = checks();
    // (the log is only added to: a crash leaves its last line cut; a damaged log is added to, or set aside past 1 MB)
    let folder = session().folder("log");
    let log = folder.join("app.log");
    files::write_atomic(&log, &b"\x00\xff cut off line".repeat(100_000)).unwrap();
    let l = Log::open(&log, Arc::new(SystemClock)).unwrap();
    l.line("a line after the damaged log").unwrap();
    drop(l);
    let text = String::from_utf8_lossy(&std::fs::read(&log).unwrap()).into_owned();
    c.check(
        "log: a damaged log is set aside and a new one written",
        folder.join("app.log.old").is_file() && text.contains("a line after"),
        &text,
    );
}

#[test]
fn a_log_over_the_limit_that_another_program_holds_is_added_to() {
    let mut c = checks();
    // (1.7.17 left the log as it was when it couldn't rename it, and wrote on at its end)
    let folder = session().folder("log held");
    let log = folder.join("app.log");
    files::write_atomic(&log, &vec![b'x'; 1_000_001]).unwrap();
    let held = OpenOptions::new().read(true).share_mode(READ_WRITE_SHARING).open(&log).unwrap();
    let opened = Log::open(&log, Arc::new(SystemClock)).and_then(|l| l.line("a line while held"));
    drop(held);
    let raw = std::fs::read(&log).unwrap_or_default();
    c.check(
        "log: a log over the limit that another program holds open is kept as it is and added to (no app.log.old)",
        opened.is_ok()
            && !folder.join("app.log.old").exists()
            && raw.len() > 1_000_001
            && raw.starts_with(&[b'x'; 1000])
            && raw.ends_with(b"a line while held\r\n"),
        &(opened, raw.len()),
    );
}

#[test]
fn the_data_is_on_the_disk_before_its_rename() {
    let mut c = checks();
    // (the data must be in the file, not in a buffer, when it is forced to the disk: the power cut notes how much
    // the temporary file holds at that moment)
    let folder = session().folder("on the disk");
    let src = folder.join("src.bin");
    files::write_atomic(&src, &vec![b'y'; 2_500_000]).unwrap();
    let saver = saved_under_cut(&folder, || files::write_atomic(&folder.join("big.json"), &vec![b'x'; 3_000_000]));
    let copy = saved_under_cut(&folder, || files::copy_atomic(&src, &folder.join("copy.bin"), RETRIES));
    let sizes = [saver.sizes, copy.sizes].concat();
    c.check(
        "files: when the data is forced to the disk, the temporary file holds all of it (the saver and the copy)",
        sizes == [3_000_000, 2_500_000],
        &sizes,
    );
}

#[test]
fn a_copy_keeps_its_read_only_mark_and_its_time() {
    let mut c = checks();
    let folder = session().folder("read-only");
    let src = folder.join("ro.txt");
    files::write_atomic(&src, b"mine").unwrap();
    let when = UNIX_EPOCH + Duration::from_secs(1_000_000_000);
    files::set_times(&src, when, when).unwrap();
    files::set_read_only(&src, true).unwrap();
    let dst = folder.join("copy.txt");
    let copied = files::copy_atomic(&src, &dst, RETRIES);
    let meta = std::fs::metadata(&dst);
    let seen = meta.as_ref().map(|m| (m.permissions().readonly(), m.modified().ok())).ok();
    for p in [&src, &dst] {
        let _ = files::set_read_only(p, false);
    }
    c.check(
        "files: a copy keeps the read-only mark and the time, as shutil.copy2 kept them",
        copied.is_ok() && seen == Some((true, Some(when))),
        &(copied, seen.map(|(r, t)| (r, t.map(|t| t.duration_since(UNIX_EPOCH).ok())))),
    );
}

#[test]
fn a_copy_onto_a_file_in_use_gives_up_at_once_when_asked() {
    let mut c = checks();
    // (the launcher's copy while the launcher runs: it waited a second of tries, then gave up as before)
    let folder = session().folder("in use");
    let (src, dst) = (folder.join("new.exe"), folder.join("AutoEQ Studio.exe"));
    files::write_atomic(&src, b"new").unwrap();
    files::write_atomic(&dst, b"old").unwrap();
    let held = OpenOptions::new().read(true).share_mode(READ_WRITE_SHARING).open(&dst).unwrap();
    let started = Instant::now();
    let said = files::copy_atomic(&src, &dst, 0);
    let took = started.elapsed();
    drop(held);
    let left = std::fs::read_dir(&folder)
        .unwrap()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
        .count();
    c.check(
        "files: a copy onto a file in use, with no retries, gives up at once and leaves it as it was",
        said.is_err() && took < seconds(0.3) && std::fs::read(&dst).unwrap() == b"old" && left == 0,
        &(said, took),
    );
}

/// This user's right to add files and folders to `folder` taken away (as a folder of Program Files has it for a user
/// who isn't an administrator), or given back, by Windows' own icacls, inside the test's session folder only.
fn may_not_add_to(folder: &Path, taken: bool) {
    assert!(files::inside(folder, &session().root), "permissions changed only inside the session's folder");
    let mut icacls = Command::new("icacls");
    icacls.arg(folder);
    // (*S-1-1-0: everyone, this user too; WD and AD: adding a file, adding a folder)
    if taken {
        icacls.args(["/deny", "*S-1-1-0:(WD,AD)"]);
    } else {
        icacls.args(["/remove:d", "*S-1-1-0"]);
    }
    let done = icacls.creation_flags(0x0800_0000).output().is_ok_and(|o| o.status.success());
    assert!(done, "icacls on {}", folder.display());
}

#[test]
fn a_folder_with_a_link_that_nobody_may_list_is_removed() {
    let mut c = checks();
    // (Windows makes such a link in a user's AppData, INetCache\Content.IE5: the removal stopped at it, half done)
    let top = session().folder("removed with its link");
    let (folder, kept) = (top.join("folder"), top.join("kept"));
    for (dir, name) in [(&folder, "z.txt"), (&kept, "yours.txt")] {
        files::make_folder(dir).unwrap();
        files::write_atomic(&dir.join(name), b"x").unwrap();
    }
    let link = folder.join("Content.IE5");
    // (*S-1-1-0: everyone; RD: listing the folder; /L: the link's own permissions, not those of what it leads to)
    let run = |program: &str, args: &[&str], paths: &[&Path], more: &[&str]| {
        let mut command = Command::new(program);
        command.args(args).args(paths).args(more).creation_flags(0x0800_0000);
        command.output().is_ok_and(|o| o.status.success())
    };
    let made = run("cmd", &["/d", "/c", "mklink", "/J"], &[&link, &kept], &[])
        && run("icacls", &[], &[&link], &["/deny", "*S-1-1-0:(RD)", "/L"])
        && std::fs::read_dir(&link).is_err();
    let removed = files::remove_tree(&folder);
    c.check(
        "files: a folder is removed with a link in it that nobody may list; what the link leads to stays",
        made && removed.is_ok() && !folder.exists() && kept.join("yours.txt").is_file(),
        &(made, &removed),
    );
}

/// An answer as (Windows' error number, its words), to compare a question's with its save's.
fn said(r: &std::io::Result<()>) -> Option<(Option<i32>, String)> {
    r.as_ref().err().map(|e| (e.raw_os_error(), e.to_string()))
}

#[test]
fn whether_a_save_could_replace_a_file_is_asked_before_it() {
    let mut c = checks();
    // (Load a backup asks it of every file before its first write: a file found only as it was written left the
    // restore half done)
    let folder = session().folder("asked before a save");
    let file = |name: &str| {
        let p = folder.join(name);
        files::write_atomic(&p, b"old").unwrap();
        p
    };
    let (free, ro, held, shared) = (file("free.txt"), file("read-only.txt"), file("held.csv"), file("shared.txt"));
    let (missing, a_folder) = (folder.join("missing.txt"), folder.join("a folder"));
    files::make_folder(&a_folder).unwrap();
    files::set_read_only(&ro, true).unwrap();
    // (as Excel holds a .csv: others may only read it; and as a program that lets others delete its file)
    let holds = [
        OpenOptions::new().read(true).share_mode(0x1).open(&held).unwrap(),
        OpenOptions::new().read(true).share_mode(0x7).open(&shared).unwrap(),
    ];
    // (nothing to wait for: a read-only file or a folder stays so)
    let started = Instant::now();
    let at_once = [&ro, &a_folder].map(|p| files::replaceable(p).is_err());
    let took = started.elapsed();
    // (the questions, and beside them the saves that can't be done: each tries for about a second)
    let (asked, refused) = std::thread::scope(|s| {
        let saves = [&ro, &held, &a_folder].map(|p| s.spawn(move || files::write_atomic(p, b"new")));
        let asked = [&ro, &held, &a_folder, &free, &shared, &missing].map(|p| files::replaceable(p));
        (asked, saves.map(|save| save.join().unwrap()))
    });
    let done = [&free, &shared, &missing].map(|p| files::write_atomic(p, b"new"));
    drop(holds);
    files::set_read_only(&ro, false).unwrap();
    let same_words = (0..3).all(|i| said(&asked[i]).is_some() && said(&asked[i]) == said(&refused[i]));
    c.check(
        "files: whether a save could replace what is at its place is asked before it, in the save's own words: a \
         read-only file, one another program holds open letting others only read it (as Excel holds a .csv) and a \
         folder are refused as the save is (the read-only file and the folder at once); a free file, one held by a \
         program that lets others delete it, and no file at all are not",
        same_words
            && at_once == [true, true]
            && took < seconds(0.3)
            && asked[3..].iter().all(Result::is_ok)
            && done.iter().all(Result::is_ok),
        &(
            asked.iter().map(said).collect::<Vec<_>>(),
            refused.iter().map(said).collect::<Vec<_>>(),
            done.map(|d| said(&d)),
            took,
        ),
    );
}

#[test]
fn a_hold_let_go_of_within_the_saves_tries_is_not_refused() {
    let mut c = checks();
    // (a program that holds a file or a folder for a moment, as a virus scanner reads it: the save tries again for
    // about a second and then goes through, so the question waits as long)
    let folder = session().folder("let go");
    let (file, sub) = (folder.join("briefly held.csv"), folder.join("briefly held folder"));
    files::write_atomic(&file, b"old").unwrap();
    files::make_folder(&sub).unwrap();
    let held_a_moment = |p: &Path, flags: u32| {
        let held = OpenOptions::new().read(true).share_mode(0x1).custom_flags(flags).open(p).unwrap();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(100));
            drop(held);
        })
    };
    let let_go = held_a_moment(&file, 0);
    let replaced = files::replaceable(&file);
    let_go.join().unwrap();
    let let_go = held_a_moment(&sub, 0x0200_0000);
    let added = files::may_add(&sub, files::Add::File);
    let_go.join().unwrap();
    c.check(
        "files: a file or a folder another program holds for a moment (as a virus scanner reads it) is not refused by \
         the question before a save: it asks again as the save tries again",
        replaced.is_ok() && added.is_ok(),
        &(said(&replaced), said(&added)),
    );
}

#[test]
fn whether_this_user_may_add_to_a_folder_is_asked_before_a_save() {
    let mut c = checks();
    // (a folder of Program Files, as Equalizer APO's when its installer didn't let every user write there: Load a
    // backup's first profile was refused only after everything else was written)
    let top = session().folder("may add");
    let (denied, held, free) = (top.join("denied"), top.join("held"), top.join("free"));
    for f in [&denied, &held, &free] {
        files::make_folder(f).unwrap();
    }
    may_not_add_to(&denied, true);
    // (another program holding the folder open, letting others only read it: a save's rename into it is refused, a
    // folder can still be made in it)
    let hold = OpenOptions::new().read(true).share_mode(0x1).custom_flags(0x0200_0000).open(&held).unwrap();
    let add = |f: &Path| [files::may_add(f, files::Add::File), files::may_add(f, files::Add::Folder)];
    let save = |f: &Path| [files::write_atomic(&f.join("new.txt"), b"new"), files::make_folder(&f.join("new"))];
    // (the save into the held folder, beside the questions: each tries for about a second)
    let (asked, saved) = std::thread::scope(|s| {
        let in_held = s.spawn(|| save(&held));
        let asked = [add(&denied), add(&held), add(&free)];
        let in_held = in_held.join().unwrap();
        (asked, [save(&denied), in_held, save(&free)])
    });
    drop(hold);
    may_not_add_to(&denied, false);
    let codes: Vec<Option<i32>> =
        asked.iter().flatten().map(|a| a.as_ref().err().and_then(|e| e.raw_os_error())).collect();
    c.check(
        "files: whether this user may add a file or a folder to a folder is asked before a save, in the save's own \
         words: both refused where the folder's permissions don't let this user add one; a file refused, a folder not, \
         where another program holds the folder open letting others only read it; neither in a free folder",
        asked.iter().flatten().zip(saved.iter().flatten()).all(|(a, s)| said(a) == said(s))
            && codes == [Some(5), Some(5), Some(32), None, None, None],
        &(asked.iter().flatten().map(said).collect::<Vec<_>>(), saved.iter().flatten().map(said).collect::<Vec<_>>()),
    );
}

#[test]
fn a_move_to_another_drive_of_a_file_in_use_leaves_no_duplicate() {
    let mut c = checks();
    // (copied to the other drive, the source held by another program could not be removed: the file was then there
    // twice. Now the copy is taken back and the move fails as a whole)
    let folder = session().folder("move in use");
    let src = folder.join("a.txt");
    files::write_atomic(&src, b"the file").unwrap();
    let dst = folder.join("other").join("a.txt");
    files::make_folder(dst.parent().unwrap()).unwrap();
    let held = OpenOptions::new().read(true).share_mode(READ_WRITE_SHARING).open(&src).unwrap();
    let said = files::move_file(&src, &dst);
    drop(held);
    let in_use = said.as_ref().err().and_then(std::io::Error::raw_os_error).is_some_and(|code| code == 32 || code == 5);
    c.check(
        "files: a move whose source is in use leaves the file once, where it was",
        in_use && src.is_file() && !dst.exists(),
        &said,
    );
}

#[test]
fn the_app_s_files_that_windows_refuses_are_named() {
    let mut c = checks();
    // (Windows' own words named no file: "Access is denied. (os error 5)")
    let folder = session().folder("words of refusals");
    let q = |p: &Path| base::words::repr(&p.to_string_lossy());
    let settings = folder.join("settings.json");
    files::write_atomic(&settings, b"[1, 2]").unwrap();
    let words = |r: std::io::Result<()>| r.err().map(|e| e.to_string());
    let held = OpenOptions::new().read(true).share_mode(READ_WRITE_SHARING).open(&settings).unwrap();
    let unwritten = words(files::write_json(&settings, &Value::Null, None));
    let not_aside = words(files::set_aside(&settings).map(|_| ()));
    drop(held);
    let below = settings.join("eq").join("settings.json");
    let no_folder = words(files::write_json(&below, &Value::Null, None));
    let held = files::open_exclusive(&settings).unwrap();
    let unread = words(files::read_json_kept(&settings, Kind::Dict).map(|_| ()));
    let no_log = words(Log::open(&settings, Arc::new(SystemClock)).map(|_| ()));
    let no_copy = words(files::copy_atomic(&settings, &folder.join("copy.json"), 0));
    drop(held);
    let in_use = "The process cannot access the file because it is being used by another process";
    let bad = folder.join("settings.json.bad");
    let denied = Some(format!("[Errno 13] Permission denied: {}", q(&settings)));
    c.check(
        "files: a settings file, History or log that Windows refuses is said in Python's words, naming the file",
        unwritten == Some(format!("[WinError 5] Access is denied: {}", q(&settings)))
            && not_aside == Some(format!("[WinError 32] {in_use}: {} -> {}", q(&settings), q(&bad)))
            && no_folder.as_ref().is_some_and(|w| w.starts_with("[WinError ") && w.ends_with(&q(&settings.join("eq"))))
            && unread == denied
            && no_log == denied
            && no_copy == denied,
        &(&unwritten, &not_aside, &no_folder, &unread, &no_log, &no_copy),
    );
}
