//! This PC's search (tests\eq\test_library.py, ported): a found device keeps its id when others are found before it,
//! OneDrive's online-only files left out, the downloads folders of this app and of another copy not searched while
//! your own folders are, which folders exist looked at on the search's own thread, and the least number of rows taken
//! from Add files'. Also test_local_files_hostile.py's search parts (no folder link followed, a cache of another
//! form) and test_files_survive.py's search's cache (a power cut while it is saved, a damaged one), and what the
//! search says while it runs (BE-PC-08, 09).

mod common;

use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::Command;
use std::sync::{Arc, Mutex};

use base::files;
use base::pyjson::{self, Style};
use common::{Studio, curve, junction, write};
use library::{
    AppFolders, NOT_IN_LIST, Sniff, Step, Walked, cache_value, good_cache, group, sniff_text, walk, walk_as_if,
};
use store::inputs::MIN_POINTS;
use testkit::{checks, saved_under_cut, session};

fn found_one(path: &str) -> (String, Sniff) {
    (path.to_owned(), Sniff { points: 99, fmin: 20.0, fmax: 20000.0 })
}

#[test]
fn group_keeps_its_id() {
    let mut c = checks();
    let top = session().root.to_string_lossy().into_owned();
    let app = AppFolders { targets: session().root.join("Targets"), measurements: session().root.join("Measurements") };
    let g1 = group(&[found_one(&format!("{top}\\b\\Bee L.txt"))], &app);
    let g2 = group(&[found_one(&format!("{top}\\a\\Ant L.txt")), found_one(&format!("{top}\\b\\Bee L.txt"))], &app);
    c.check(
        "This PC: a group keeps its id when others are found before it",
        g1[0].id == g2[1].id,
        &(&g1[0].id, &g2[1].id),
    );
}

#[test]
fn cloud_only_files_left_out() {
    // (a check of only the constant CLOUD_ONLY would pass with the skip in the walk turned off. Here the walk reads a
    // folder whose files have the attributes of an online-only file: "recall on data access" (0x400000), "recall on
    // open" (0x40000), "offline" (0x1000), and one a usual file has, "archive" (0x20))
    let mut c = checks();
    let folder = session().folder("cloud only");
    let attributes =
        [("Data access.txt", 0x400000), ("On open.txt", 0x40000), ("Offline.txt", 0x1000), ("On this PC.txt", 0x20)];
    for (name, _) in attributes {
        write(&folder.join(name), "20 80\n20000 80\n");
    }
    let (mut found, mut cloud) = (Vec::new(), 0);
    let given = |name: &str, real: u32| attributes.iter().find(|(n, _)| *n == name).map_or(real, |(_, a)| *a);
    walk_as_if(&folder.to_string_lossy(), &Default::default(), &given, &mut |w| match w {
        Walked::Cloud => cloud += 1,
        Walked::File(f) => found.push(Path::new(&f.path).file_name().unwrap().to_string_lossy().into_owned()),
        Walked::Unnamed => {}
    });
    c.check(
        "This PC: OneDrive's online-only files are left out (reading one downloads it)",
        found == ["On this PC.txt"] && cloud == 3,
        &(found, cloud),
    );
    // (and a file Windows itself marks offline, as attrib +O does)
    let marked = session().folder("marked offline");
    write(&marked.join("Marked.txt"), &curve());
    write(&marked.join("Plain.txt"), &curve());
    let done = Command::new("cmd")
        .args(["/d", "/c", "attrib", "+O"])
        .arg(marked.join("Marked.txt"))
        .creation_flags(0x0800_0000) // (CREATE_NO_WINDOW)
        .output()
        .is_ok_and(|o| o.status.success());
    let (mut seen, mut cloud) = (Vec::new(), 0);
    walk(&marked.to_string_lossy(), &Default::default(), &mut |w| match w {
        Walked::Cloud => cloud += 1,
        Walked::File(f) => seen.push(Path::new(&f.path).file_name().unwrap().to_string_lossy().into_owned()),
        Walked::Unnamed => {}
    });
    c.check(
        "This PC: a file Windows marks as not on this PC is counted, never read",
        done && seen == ["Plain.txt"] && cloud == 1,
        &(done, seen, cloud),
    );
}

#[test]
fn downloads_folders_not_searched() {
    let mut c = checks();
    let s = Studio::new("downloads");
    let top = &s.root;
    let other = top.join("mine").join("Another AutoEQ Studio");
    for (folder, name, text) in [
        (s.places.downloads.join("Some site"), "Downloaded One.txt", curve()),
        (top.join("mine"), "My Own.txt", curve()),
        (other.join("downloads").join("Site"), "Other Copy.txt", curve()),
        (other.join("app").join("eq"), "databases.py", "# the app's databases\n".to_owned()),
    ] {
        write(&folder.join(name), &text);
    }
    // (the new app run from its folder: its exe beside its downloads)
    let copy = top.join("mine").join("A copy of the new app");
    write(&copy.join("AutoEQ Studio.exe"), "");
    write(&copy.join("downloads").join("Site").join("New Copy.txt"), &curve());
    s.lib.scan(&[top.to_string_lossy().into_owned()]);
    let found = s.names();
    c.check(
        "This PC: the downloads folder beside another copy of the new app isn't searched",
        !found.iter().any(|n| n == "New Copy"),
        &found,
    );
    c.check(
        "This PC: the downloads folders of this app (and another copy) aren't searched (they're the online entries), \
         your folders are",
        found.contains(&"My Own".to_owned()) && !found.iter().any(|n| n == "Downloaded One" || n == "Other Copy"),
        &found,
    );
}

#[test]
fn folders_looked_at_in_the_search_thread() {
    // (1.7.17 looked at each folder on the thread that asked, before starting its own: on a network folder that
    // doesn't answer (or a disk asleep) that took seconds, and Make an EQ, Find… and Sources ask from the window's
    // thread)
    let mut c = checks();
    let s = Studio::new("looked at");
    let (mine, missing) = (s.root.join("mine-slow"), s.root.join("missing-slow"));
    files::make_folder(&mine).unwrap();
    // (each look: the thread it ran on, the folders it found)
    type Looked = Vec<(Option<String>, Vec<String>)>;
    let looked: Arc<Mutex<Looked>> = Arc::default();
    let seen = looked.clone();
    let lib = Arc::downgrade(&s.lib);
    s.lib.at_each_step(move |step| {
        if step == Step::Looked
            && let Some(lib) = lib.upgrade()
        {
            seen.lock().unwrap().push((std::thread::current().name().map(str::to_owned), lib.status().folders));
        }
    });
    let started = s.lib.start_scan(&Studio::cfg(&[&mine, &missing]), true);
    let ended = s.scan_ended();
    let looked = looked.lock().unwrap().clone();
    let me = std::thread::current().name().map(str::to_owned);
    c.check(
        "This PC: which folders exist is seen in the search's own thread, never on the one that asked (a network \
         folder that doesn't answer held the window for seconds); the search then has those that exist",
        started
            && ended
            && looked.len() == 1
            && looked[0].0.as_deref() == Some("This PC's search")
            && looked[0].0 != me
            && looked[0].1 == [mine.to_string_lossy().into_owned()]
            && s.lib.status().folders == looked[0].1,
        &(started, ended, looked),
    );
}

#[test]
fn least_number_of_points_is_one_number() {
    // (1.7.17's search had a 32 of its own beside inputs.MIN_POINTS, the number that Add files gives in its message:
    // here the search takes store's MIN_POINTS, so a file of exactly that many rows is found and one fewer is not)
    let mut c = checks();
    let rows =
        |n: usize| (0..n).map(|i| format!("{:.2} {}\n", 20.0 * 1.25f64.powi(i as i32), i % 5)).collect::<String>();
    let (at, under) = (sniff_text(&rows(MIN_POINTS)), sniff_text(&rows(MIN_POINTS - 1)));
    c.check(
        "This PC: the search takes the least number of points of a file from inputs.MIN_POINTS, the number of Add \
         files (36 points: found at 32, not found at 40)",
        at.is_some_and(|s| s.points == MIN_POINTS as u64) && under.is_none(),
        &(at, under),
    );
}

#[test]
fn a_file_over_3_mb_is_no_curve() {
    let mut c = checks();
    let folder = session().folder("3 MB");
    // (the same curve in both, a comment line after its rows up to the size)
    let points = [3_000_000, 3_000_001].map(|size| {
        let path = folder.join(format!("{size}.txt"));
        let rows = curve();
        write(&path, &(rows.clone() + &"#".repeat(size - rows.len())));
        assert_eq!(std::fs::metadata(&path).map(|m| m.len()).ok(), Some(size as u64));
        library::sniff(&path).map(|s| s.points)
    });
    c.check("This PC: a file of 3 MB is read, one a byte larger is not", points == [Some(80), None], &points);
}

#[test]
fn the_search_of_this_pc_follows_no_link() {
    // (junctions back to the folder above made the search go round, 3^16 folders; a link was read where it pointed)
    let mut c = checks();
    let base = session().folder("no link");
    let root = base.join("Documents");
    let inner = root.join("a");
    write(
        &inner.join("curve.txt"),
        &(0..60).map(|i| format!("{:.1}\t{}\n", 20.0 * 1.1f64.powi(i), 80 + i % 3)).collect::<String>(),
    );
    let outside = base.join("elsewhere");
    write(&outside.join("other.txt"), "20\t80\n");
    let made = [(inner.join("loop1"), &root), (inner.join("loop2"), &root), (root.join("out"), &outside)]
        .iter()
        .all(|(link, to)| junction(to, link));
    let mut found = Vec::new();
    walk(&root.to_string_lossy(), &Default::default(), &mut |w| {
        if let Walked::File(f) = w {
            found.push(Path::new(&f.path).strip_prefix(&root).unwrap().to_string_lossy().into_owned());
        }
    });
    c.check(
        "library: the search finds the file once and goes into no folder link",
        made && found == ["a\\curve.txt"],
        &(made, found),
    );
}

#[test]
fn a_file_time_before_1970_as_python_gives_it() {
    let mut c = checks();
    let root = session().folder("times before 1970");
    // (os.scandir's st_mtime on Windows, CPython's FILE_TIME_to_time_t_nsec and fill_time: the whole seconds rounded
    // down, plus the fraction (never negative) times 1e-9, added as floats; so -0.3 s is -1 + 0.7)
    let cases: [(&str, i64, f64); 5] = [
        ("a.txt", -300_000_000, -0.29999999999999993),
        ("b.txt", -1_250_000_000, -1.25),
        ("c.txt", -2_000_000_000, -2.0),
        ("d.txt", -100, -9.999999994736442e-8),
        ("e.txt", 300_000_000, 0.30000000000000004),
    ];
    for (name, ns, _) in cases {
        let path = root.join(name);
        write(&path, &curve());
        let when = if ns < 0 {
            std::time::UNIX_EPOCH - std::time::Duration::from_nanos(ns.unsigned_abs())
        } else {
            std::time::UNIX_EPOCH + std::time::Duration::from_nanos(ns as u64)
        };
        files::set_times(&path, when, when).expect("its time");
    }
    let mut got = Vec::new();
    walk(&root.to_string_lossy(), &Default::default(), &mut |w| {
        if let Walked::File(f) = w {
            got.push((Path::new(&f.path).file_name().unwrap().to_string_lossy().into_owned(), f.mtime));
        }
    });
    got.sort_by(|a, b| a.0.cmp(&b.0));
    let want: Vec<(String, f64)> = cases.iter().map(|(n, _, t)| ((*n).to_owned(), *t)).collect();
    c.check(
        "library: a file's time before 1970 is the one Python's os.scandir gives (the whole seconds rounded down plus \
         the fraction), bit for bit",
        got.len() == want.len() && got.iter().zip(&want).all(|(g, w)| g.0 == w.0 && g.1.to_bits() == w.1.to_bits()),
        &(got, want),
    );
}

#[test]
fn the_searchs_cache_of_another_form() {
    // (AutoEQ Local's cache, or one written by another program: every search ended in an error, never rewritten)
    let mut c = checks();
    let good =
        r#"{"c:\\a.txt": [1.0, 10, {"points": 60, "fmin": 20.0, "fmax": 20000.0}], "c:\\b.txt": [1.0, 10, null]}"#;
    let junk = r#"{"c:\\a.txt": [1.0, 10, {"points": 60, "fmin": 20.0, "fmax": 20000.0}], "c:\\b.txt": [1.0, 10, null],
        "c:\\x": [1, 2], "c:\\y": "z", "c:\\w": [1, "2", null], "c:\\v": [1, 2, {"points": "x"}]}"#;
    let of = |t: &str| pyjson::dumps(&cache_value(&good_cache(&pyjson::loads(t).unwrap())), &Style::COMPACT);
    c.check(
        "library: a cache of another form gives only its usable entries",
        of(junk) == pyjson::dumps(&pyjson::loads(good).unwrap(), &Style::COMPACT)
            && of("[1]") == "{}"
            && of("null") == "{}",
        &of(junk),
    );
}

#[test]
fn the_searchs_cache() {
    let mut c = checks();
    let s = Studio::new("cache survives");
    let found = s.root.join("Documents");
    write(&found.join("c.txt"), &curve());
    let path = s.places.cache.join("library.json");
    let docs = found.to_string_lossy().into_owned();
    s.lib.scan(std::slice::from_ref(&docs));
    c.check("search's cache: the save writes the file", path.is_file(), &path);
    let cut = saved_under_cut(&s.places.cache, || {
        s.lib.scan(&[docs.clone(), s.root.to_string_lossy().into_owned()]);
        Ok(())
    });
    c.check(
        "search's cache: a power cut in the middle of a save leaves the file as it was, and no temporary file",
        cut.changed.is_empty() && cut.left.is_empty(),
        &cut,
    );
    let mut said = Vec::new();
    for text in ["".to_owned(), "{\"cut off".to_owned(), "\u{0}\u{ff}".repeat(50), "[".repeat(50_000)] {
        files::write_atomic(&path, text.as_bytes()).unwrap();
        s.lib.scan(std::slice::from_ref(&docs));
        said.push((text.chars().take(10).collect::<String>(), s.lib.status().error, s.names()));
    }
    c.check(
        "search's cache: a damaged file loads with no error",
        said.iter().all(|(_, error, names)| error.is_empty() && names == &["c"]),
        &said,
    );
    c.check(
        "search's cache: the search after a damaged cache ends with no error",
        s.lib.status().error.is_empty(),
        &s.lib.status(),
    );
}

#[test]
fn the_search_says_where_it_is() {
    let mut c = checks();
    let s = Studio::new("status");
    let mine = s.root.join("mine");
    write(&mine.join("One L.txt"), &curve());
    write(&mine.join("One R.txt"), &curve());
    write(&mine.join("Not a curve.txt"), "hello\n");
    let news: Arc<Mutex<Vec<library::LibraryNews>>> = Arc::default();
    let heard = news.clone();
    s.lib.on_change(move |n| heard.lock().unwrap().push(n.clone()));
    let started = s.lib.start_scan(&Studio::cfg(&[&mine]), false);
    let ended = s.scan_ended();
    let st = s.lib.status();
    // (the search is over a moment before it tells so)
    let limit = std::time::Instant::now() + testkit::seconds(10.0);
    while news.lock().unwrap().last().is_none_or(|n| n.scanning) && std::time::Instant::now() < limit {
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let news = news.lock().unwrap().clone();
    c.check(
        "This PC: while searching it says the files seen, the curves found, the online-only files, the folders \
         searched, when it finished and an error; it tells when it starts and ends",
        started
            && ended
            && (st.seen, st.found, st.cloud, st.count) == (3, 2, 0, 1)
            && st.folders == [mine.to_string_lossy().into_owned()]
            && st.finished.is_some()
            && st.error.is_empty()
            && news.first().is_some_and(|n| n.scanning)
            && news.last().is_some_and(|n| !n.scanning && n.count == 1 && n.changes == 1),
        &(st, news),
    );
    let id = s.lib.items()[0].id.clone();
    c.check(
        "This PC: a row no longer in the list says to search again",
        s.lib.item(&id).is_ok_and(|g| g.name == "One") && s.lib.item("not-there") == Err(NOT_IN_LIST.to_owned()),
        &s.lib.item("not-there"),
    );
}

#[test]
fn points_of_a_download() {
    let mut c = checks();
    let whole = curve();
    let short: String = whole.lines().take(60).map(|l| format!("{l}\n")).collect();
    c.check(
        "This PC: a download counts as whole by the search's own test (32 rising rows covering 100 Hz to 8 kHz): one \
         that ends at 6 kHz doesn't",
        library::points(&whole) == 80 && library::points(&short) == 0 && library::points("x") == 0,
        &(library::points(&whole), library::points(&short)),
    );
}
