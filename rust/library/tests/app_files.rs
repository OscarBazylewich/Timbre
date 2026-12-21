//! This PC's list after a change to the app's own folders (tests\eq\test_library_app_files.py, ported to the list's
//! side): a file added, moved, used from this PC or removed is in the list at once, also when This PC was searched
//! less than a minute before; a search that runs while a file is added keeps it; the app's folders searched again
//! read only new files; a problem never fails the add; two refreshes at once keep the newer list. (Which
//! measurement's answer, which those checks also name, is the compare crate's: it reads this list.)

mod common;

use std::sync::{Arc, Condvar, Mutex};

use common::{Studio, curve, write};
use library::Step;
use store::inputs::{Inputs, Kind};
use testkit::checks;

/// A made-up model: no database entry has its name.
const MODEL: &str = "Zorbex Qa7";

/// A studio whose This PC is searched (a folder of its own, empty) a moment ago, and its Targets and Measurements.
fn searched(name: &str) -> (Studio, Inputs, std::path::PathBuf) {
    let s = Studio::new(name);
    let mine = s.root.join("mine-app-files");
    base::files::make_folder(&mine).unwrap();
    assert!(s.lib.start_scan(&Studio::cfg(&[&mine]), true) && s.scan_ended(), "the first search");
    let inputs = Inputs::new(s.places.targets.clone(), s.places.measurements.clone());
    (s, inputs, mine)
}

fn add(inputs: &Inputs, kind: Kind, names: &[&str]) -> Vec<String> {
    let files: Vec<(String, String)> = names.iter().map(|n| ((*n).to_owned(), curve())).collect();
    inputs.add_files(kind, &files).expect("an add")
}

fn listed(s: &Studio) -> Vec<String> {
    s.names().into_iter().filter(|n| n.starts_with(MODEL)).collect()
}

#[test]
fn added_and_removed_files_in_the_list_at_once() {
    let mut c = checks();
    let (s, inputs, mine) = searched("added and removed");
    let names = add(&inputs, Kind::Measurement, &[&format!("{MODEL} L.txt"), &format!("{MODEL} R.txt")]);
    s.lib.refresh_app();
    // (a search asked for again within a minute starts none: the list has the file all the same)
    let again = s.lib.start_scan(&Studio::cfg(&[&mine]), false);
    let added = listed(&s);
    for n in &names {
        inputs.remove_file(Kind::Measurement, n).unwrap();
    }
    s.lib.refresh_app();
    let removed = listed(&s);
    c.check(
        "This PC: a measurement added (the tracer, Add…, a drop, a paste) is in Which measurement's answer and in the \
         list at once, also after a search less than a minute before; removed, it is in neither",
        !again && added == [MODEL] && removed.is_empty(),
        &(again, added, removed),
    );
}

#[test]
fn moved_and_used_files_in_the_list_at_once() {
    let mut c = checks();
    let (s, inputs, mine) = searched("moved and used");
    let kind_of = |s: &Studio, name: &str| s.lib.items().iter().find(|g| g.name == name).map(|g| (g.kind, g.in_app));
    add(&inputs, Kind::Target, &[&format!("{MODEL} target.txt")]);
    s.lib.refresh_app();
    let as_target = kind_of(&s, &format!("{MODEL} target"));
    let moved = inputs.move_file(Kind::Target, &format!("{MODEL} target.txt")).unwrap();
    s.lib.refresh_app();
    let as_measurement = kind_of(&s, &format!("{MODEL} target"));
    inputs.remove_file(Kind::Measurement, &moved).unwrap();
    s.lib.refresh_app();
    // (a curve of a folder of yours, found by the search, then used: its copy in the app is in the list at once)
    write(&mine.join(format!("{MODEL} pc.txt")), &curve());
    assert!(s.lib.start_scan(&Studio::cfg(&[&mine]), true) && s.scan_ended());
    let g = s.lib.items().iter().find(|g| g.name == format!("{MODEL} pc")).cloned().expect("the curve found");
    let files: Vec<(String, String)> = g
        .files
        .iter()
        .map(|f| (base::ntpath::basename(f).to_owned(), base::files::read(std::path::Path::new(f)).unwrap()))
        .collect();
    inputs.add_files(Kind::Measurement, &files).unwrap();
    s.lib.refresh_app();
    let mut used: Vec<(String, bool)> =
        s.lib.items().iter().filter(|x| x.name == format!("{MODEL} pc")).map(|x| (x.name.clone(), x.in_app)).collect();
    used.sort();
    c.check(
        "This PC: a target moved to Measurement is in Which measurement's answer at once; the copy in the app of a \
         curve used from this PC is in the list at once",
        as_target == Some((Kind::Target, true))
            && as_measurement == Some((Kind::Measurement, true))
            && used == [(format!("{MODEL} pc"), false), (format!("{MODEL} pc"), true)],
        &(as_target, as_measurement, used),
    );
}

#[test]
fn search_running_keeps_a_file_added() {
    let mut c = checks();
    let (s, inputs, mine) = searched("search running");
    let inputs = Arc::new(inputs);
    let added: Arc<Mutex<Vec<String>>> = Arc::default();
    let (adder, said) = (inputs.clone(), added.clone());
    let lib = Arc::downgrade(&s.lib);
    // (a file added while the search runs, after it read the app's folders: their rows of it are older)
    s.lib.at_each_step(move |step| {
        let first = said.lock().unwrap().is_empty();
        if step == Step::SearchRead
            && first
            && let Some(lib) = lib.upgrade()
        {
            let names = add(&adder, Kind::Measurement, &[&format!("{MODEL} late.txt")]);
            said.lock().unwrap().extend(names);
            lib.refresh_app();
        }
    });
    let started = s.lib.start_scan(&Studio::cfg(&[&mine]), true);
    let ended = s.scan_ended();
    let added = added.lock().unwrap().clone();
    c.check(
        "This PC: a search that runs while a file is added keeps the new file in the list (its own result of the \
         app's folders is older)",
        started && ended && added == [format!("{MODEL} late.txt")] && listed(&s) == [format!("{MODEL} late")],
        &(started, ended, added, listed(&s)),
    );
}

#[test]
fn refresh_reads_only_new_files() {
    // (a file read once and unchanged since, by its time and size, isn't read again: here its text is changed behind
    // the list, its time and size kept, and it is still what it was; a new file is read)
    let mut c = checks();
    let (s, inputs, _mine) = searched("reads only new");
    add(&inputs, Kind::Measurement, &[&format!("{MODEL} one.txt")]);
    s.lib.refresh_app();
    let one = s.places.measurements.join(format!("{MODEL} one.txt"));
    let meta = std::fs::metadata(&one).unwrap();
    let kept = meta.modified().unwrap();
    base::files::write_atomic(&one, "x".repeat(meta.len() as usize).as_bytes()).unwrap();
    base::files::set_times(&one, kept, kept).unwrap();
    s.lib.refresh_app();
    let again = listed(&s);
    write(&s.places.measurements.join(format!("{MODEL} two.txt")), &curve());
    s.lib.refresh_app();
    let read = listed(&s);
    c.check(
        "This PC: the app's folders searched again read only the files that are new or changed (a file read once is \
         not read again)",
        again == [format!("{MODEL} one")] && read == [format!("{MODEL} one"), format!("{MODEL} two")],
        &(again, read),
    );
}

#[test]
fn a_problem_never_fails_the_add() {
    let mut c = checks();
    let (s, inputs, _mine) = searched("a problem");
    s.lib.at_each_step(|step| {
        if step == Step::RefreshRead {
            panic!("a disk problem in the test");
        }
    });
    let names = add(&inputs, Kind::Measurement, &[&format!("{MODEL} kept.txt")]);
    s.lib.refresh_app();
    c.check(
        "This PC: a problem while the app's folders are searched again never fails the add (the list waits for the \
         next search)",
        names == [format!("{MODEL} kept.txt")] && listed(&s).is_empty(),
        &(names, listed(&s)),
    );
}

#[test]
fn refreshed_list_in_name_order() {
    // (Find… shows the list in its sequence: a file of the app between two of a folder of yours goes between them)
    let mut c = checks();
    let (s, inputs, mine) = searched("name order");
    for n in ["alpha", "gamma"] {
        write(&mine.join(format!("{MODEL} {n}.txt")), &curve());
    }
    assert!(s.lib.start_scan(&Studio::cfg(&[&mine]), true) && s.scan_ended());
    add(&inputs, Kind::Measurement, &[&format!("{MODEL} beta.txt")]);
    s.lib.refresh_app();
    let items = s.lib.items();
    let keys: Vec<(String, String)> =
        items.iter().map(|g| (base::words::lower(&g.name), base::words::lower(&g.folder))).collect();
    let mut sorted = keys.clone();
    sorted.sort();
    c.check(
        "This PC: after an add, the list is in the sequence of the names (a file of the app between two of a folder \
         of yours goes between them)",
        listed(&s) == [format!("{MODEL} alpha"), format!("{MODEL} beta"), format!("{MODEL} gamma")] && keys == sorted,
        &(listed(&s), keys == sorted),
    );
}

#[test]
fn two_refreshes_at_once_keep_the_newer_list() {
    // (Use in a background thread and an add on the window's thread at the same time: the call that started first
    // read the folders before the add, and ends last; its older rows must not replace the newer ones)
    let mut c = checks();
    let (s, inputs, _mine) = searched("two at once");
    #[derive(Default)]
    struct Gate {
        read: bool,
        go_on: bool,
    }
    let gate: Arc<(Mutex<Gate>, Condvar)> = Arc::default();
    let held = gate.clone();
    s.lib.at_each_step(move |step| {
        if step == Step::RefreshRead && std::thread::current().name() == Some("the first refresh") {
            let (lock, moved) = &*held;
            let mut g = lock.lock().unwrap();
            g.read = true;
            moved.notify_all();
            let limit = testkit::seconds(20.0);
            g = moved.wait_timeout_while(g, limit, |g| !g.go_on).unwrap().0;
            drop(g);
        }
    });
    let lib = s.lib.clone();
    let first =
        std::thread::Builder::new().name("the first refresh".to_owned()).spawn(move || lib.refresh_app()).unwrap();
    let (lock, moved) = &*gate;
    let read =
        !moved.wait_timeout_while(lock.lock().unwrap(), testkit::seconds(20.0), |g| !g.read).unwrap().1.timed_out();
    add(&inputs, Kind::Measurement, &[&format!("{MODEL} new.txt")]);
    s.lib.refresh_app();
    let not_waited = !first.is_finished();
    let after_add = listed(&s);
    lock.lock().unwrap().go_on = true;
    moved.notify_all();
    first.join().unwrap();
    let after_first = listed(&s);
    c.check(
        "This PC: two searches of the app's folders at the same time: the one that started first and ends last does \
         not take out a file that the other one found; the add does not wait for the first one",
        read && not_waited && after_add == [format!("{MODEL} new")] && after_first == [format!("{MODEL} new")],
        &(read, not_waited, after_add, after_first),
    );
}
