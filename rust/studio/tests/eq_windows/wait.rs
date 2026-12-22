//! The wait for a picture from a website: its words (picture_wait.py's, against python-final's), its looks at the
//! Downloads folder (test_picture_wait.py's file rules, each look's answer python-final's), and the wait's back end
//! (test_picture_wait.py's flow checks that the back end decides): the clipboard's stand-in, the test's own Downloads
//! folder, Windows' shell recorded; nothing opens.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, SystemTime};

use base::files;
use serde_json::{Value as J, json};
use studio::wait::{
    self, Captured, CapturedNotice, LOOKS_AT_ONCE, Listed, Look, Looks, READ_TRIES, TracerHolds, TracerWork, WaitEntry,
    WaitLooks, WaitTimes, WaitWindow, folder_pictures, pictures_in,
};
use winsys::clipboard::{Clipboard, Data, Listening, READS_AT_ONCE, StandIn};
use winsys::programs::Asked;

use crate::common::Test;
use crate::{ask, gate_id, load_lists, part, picture, studio};

const LINK: &str = "https://graph.hangout.audio/iem/5128/?share=Gate";

// ---------------------------------------------------------------- the words

#[test]
fn the_wait_s_words() {
    let mut c = testkit::checks();
    let w = &part("words");
    let pairs = |k: &str, f: &dyn Fn(&str) -> String| -> Vec<String> {
        w[k].as_array()
            .into_iter()
            .flatten()
            .filter_map(|p| {
                let (text, want) = (p[0].as_str()?, p[1].as_str()?);
                (f(text) != want).then(|| format!("{k}({text:?}) = {:?}, not {want:?}", f(text)))
            })
            .collect()
    };
    let mut wrong = pairs("one_line", &wait::one_line);
    wrong.extend(pairs("short_words", &wait::short_words));
    wrong.extend(pairs("spoken", &wait::spoken));
    for (key, steps) in w["steps"].as_object().into_iter().flatten() {
        let (page, folder) = key.split_once(' ').unwrap_or_default();
        if json!(wait::steps(page == "True", folder == "True")) != *steps {
            wrong.push(format!("steps {key}"));
        }
    }
    for (folder, words) in w["where"].as_object().into_iter().flatten() {
        if json!(wait::watches(folder == "True")) != *words {
            wrong.push(format!("where {folder}"));
        }
    }
    c.check(
        "wait: an entry's words on one line, cut at 80 characters, read by a screen reader, the steps and the line over \
         the folder are python-final's",
        wrong.is_empty(),
        &wrong,
    );
    let sizes: Vec<(bool, bool)> = w["big_enough"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|b| {
            let size = (b[0].as_u64().unwrap_or(0) as u32, b[1].as_u64().unwrap_or(0) as u32);
            (winsys::clipboard::big_enough(size), b[2].as_bool().unwrap_or(true))
        })
        .collect();
    c.check(
        "website flow: a picture less than 200 px high is not a graph (400 x 199), 400 x 200 is",
        !winsys::clipboard::big_enough((400, 199))
            && winsys::clipboard::big_enough((400, 200))
            && sizes.iter().all(|(ours, theirs)| ours == theirs),
        &sizes,
    );
    c.done();
}

/// The entry of a recorded wait window as the lists give one.
fn entry_of(v: &J) -> databases::EntryInfo {
    let text = |k: &str| v[k].as_str().unwrap_or("").to_owned();
    databases::EntryInfo {
        id: text("id"),
        kind: text("kind"),
        name: text("name"),
        sub: text("sub"),
        tag: text("tag"),
        site: text("site"),
        site_url: text("site_url"),
        link: v["link"].as_str().map(str::to_owned),
        site_page: v["site_page"] == true,
    }
}

#[test]
fn the_wait_window_s_words_whole() {
    let mut c = testkit::checks();
    let recorded = part("windows");
    let made: BTreeMap<&String, (WaitWindow, &J)> = recorded
        .as_object()
        .into_iter()
        .flatten()
        .map(|(k, w)| {
            let folder = w["folder"].as_str().filter(|f| !f.is_empty()).map(Path::new);
            (k, (WaitWindow::of(WaitEntry::of(entry_of(&w["entry"]), None), folder), w))
        })
        .collect();
    let wrong: Vec<String> = made
        .iter()
        .filter(|(_, (ours, w))| {
            w["title"] != ours.title
                || w["name"] != ours.title
                || w["heading"] != ours.heading
                || w["intro"] != ours.intro
                || w["description"] != ours.description
        })
        .map(|(k, (ours, w))| format!("{k}: {ours:?} against {w}"))
        .collect();
    c.check(
        "wait: the window's title, heading, first line and its whole description for a screen reader are python-final's \
         (a measurement, a target, the database's page, long names, with and without a folder)",
        made.len() == 5 && wrong.is_empty(),
        &wrong,
    );
    let desc = |k: &str| made.iter().find(|(name, _)| **name == k).map_or("", |(_, (w, _))| w.description.as_str());
    c.check(
        "website flow: the wait window's description has the folder words and the folder's path, and the window has its \
         name for a screen reader",
        desc("a measurement").contains(
            "Auto-imports the next image from your clipboard or Downloads (watches only this folder): \
             C:\\Users\\me\\Downloads",
        ) && made.values().all(|(w, _)| w.title == "Image from the website"),
        &desc("a measurement"),
    );
    c.check(
        "website flow: in the wait window's description, each line of a step ends with a period, also where the window \
         shows none",
        desc("a measurement").contains(
            "2. Press Win+Shift+S and drag over the graph. Or click Screenshot on the site to save it to Downloads. ",
        ),
        &desc("a measurement"),
    );
    let mut seen = BTreeMap::new();
    for (kind, as_kind) in [("target", "measurement"), ("measurement", "target"), ("target", "target")] {
        let mut e = entry_of(&recorded["a target"]["entry"]);
        e.kind = kind.to_owned();
        let w = WaitWindow::of(WaitEntry::of(e, Some(as_kind)), None);
        seen.insert((kind, as_kind), (w.target_note.is_some(), w.description.contains(wait::TARGET_SETTINGS)));
    }
    c.check(
        "website targets: the words about the settings of the website show for an entry of kind target (also from Find a \
         measurement), not for a measurement (also from Find a target), and a screen reader reads them",
        seen == BTreeMap::from([
            (("target", "measurement"), (true, true)),
            (("measurement", "target"), (false, false)),
            (("target", "target"), (true, true)),
        ]),
        &seen,
    );
    c.done();
}

// ---------------------------------------------------------------- the looks at the folder

/// A look's answer as the fixture has it: none, or [width, height, jpeg].
fn said(got: Option<(tracer::picture::Picture, bool)>) -> J {
    got.map_or(J::Null, |(p, jpeg)| json!([p.header.width, p.header.height, jpeg]))
}

fn sorted_keys<V>(m: &std::collections::HashMap<String, V>) -> Vec<String> {
    let mut k: Vec<String> = m.keys().cloned().collect();
    k.sort();
    k
}

/// The look's lists as the fixture has them.
fn lists(look: &Look) -> J {
    let tries: BTreeMap<&String, &u32> = look.tries.iter().collect();
    json!({ "old": look.old.as_ref().map(sorted_keys).unwrap_or_default(), "pending": sorted_keys(&look.pending), "tries": tries })
}

fn write(folder: &Path, name: &str, bytes: &[u8]) -> PathBuf {
    let p = folder.join(name);
    files::write_atomic(&p, bytes).unwrap();
    p
}

fn looks(look: &mut Look, folder: &Path, n: usize) -> Vec<J> {
    (0..n).map(|_| said(look.new_picture(folder))).collect()
}

/// A recorded case played again in a new folder: (its looks and lists, python-final's).
fn case(name: &str, play: impl FnOnce(&Path, &mut Look) -> Vec<J>) -> (J, J) {
    let folder = testkit::session().folder(&format!("look {name}"));
    let mut look = Look::at(&folder);
    let got = play(&folder, &mut look);
    let mut ours = lists(&look);
    ours["looks"] = J::Array(got);
    let theirs = part("looks")["cases"][name].clone();
    (ours, theirs)
}

#[test]
fn the_folder_s_rules() {
    let mut c = testkit::checks();
    let graph = picture("graph.png");
    let (ours, theirs) = case("new", |f, l| {
        write(f, "Screenshot of the graph.png", &graph);
        looks(l, f, 2)
    });
    c.check(
        "website flow: a new picture file in Downloads is read after two equal looks (the first look only notes it)",
        ours["looks"] == json!([null, [400, 300, false]]) && ours == theirs,
        &(ours, theirs),
    );
    let (ours, theirs) = case("half then whole", |f, l| {
        write(f, "half.png", &graph[..graph.len() / 2]);
        let mut got = looks(l, f, 3);
        write(f, "half.png", &graph);
        got.extend(looks(l, f, 2));
        got
    });
    c.check(
        "website flow: a file that is not complete (half of a PNG) does not end the wait, the complete file does",
        ours["looks"].as_array().is_some_and(|g| g[..4].iter().all(J::is_null) && !g[4].is_null())
            && ours["tries"] == json!({})
            && ours == theirs,
        &(ours, theirs),
    );
    let (ours, theirs) = case("no picture", |f, l| {
        write(f, "half.png", &graph[..100]);
        looks(l, f, READ_TRIES as usize + 2)
    });
    c.check(
        "website flow: a file that does not read as a picture is tried some looks, then it is old",
        ours["looks"].as_array().is_some_and(|g| g.iter().all(J::is_null))
            && ours["old"] == json!(["half.png"])
            && ours["pending"] == json!([])
            && ours == theirs
            && part("looks")["read_tries"] == READ_TRIES,
        &(ours, theirs),
    );
    let (ours, theirs) = case("download names", |f, l| {
        for name in ["graph.png.crdownload", "graph.png.part"] {
            write(f, name, &graph);
        }
        looks(l, f, 3)
    });
    c.check(
        "website flow: a real PNG under the name .crdownload or .part (a download that is not complete) is not used",
        ours["looks"] == json!([null, null, null]) && ours["pending"] == json!([]) && ours == theirs,
        &(ours, theirs),
    );
    let pdf = testkit::session().folder("look pdf");
    let mut look = Look::at(&pdf);
    for name in ["graph.pdf", "graph.png.crdownload", "graph.png.part"] {
        write(&pdf, name, &[b'0'; 5000]);
    }
    let got = looks(&mut look, &pdf, 3);
    c.check(
        "website flow: a new file that is not a picture (.pdf, .crdownload, .part) does not end the wait",
        got == [J::Null, J::Null, J::Null] && look.pending.is_empty(),
        &got,
    );
    let (ours, theirs) = case("small", |f, l| {
        write(f, "icon.png", &picture("icon.png"));
        looks(l, f, 2)
    });
    c.check(
        "website flow: a small picture file in Downloads does not end the wait, and it is old after its first read",
        ours["looks"] == json!([null, null])
            && ours["old"] == json!(["icon.png"])
            && ours["pending"] == json!([])
            && ours["tries"] == json!({})
            && ours == theirs,
        &(ours, theirs),
    );
    let mut folder = PathBuf::new();
    let (ours, theirs) = case("two new", |f, l| {
        folder = f.to_path_buf();
        let now = SystemTime::now();
        let a = write(f, "first.png", &picture("first.png"));
        let b = write(f, "second.png", &picture("second.png"));
        files::set_times(&a, now - Duration::from_secs(60), now - Duration::from_secs(60)).unwrap();
        files::set_times(&b, now, now).unwrap();
        looks(l, f, 2)
    });
    c.check(
        "website flow: two new pictures in one look: the newest is used",
        ours["looks"] == json!([null, [700, 300, false]]) && ours == theirs,
        &(ours, theirs),
    );
    let mut look = Look::at(&folder);
    write(&folder, "first.png", &picture("first again.png"));
    let mut ours = json!({});
    ours["looks"] = J::Array(looks(&mut look, &folder, 2));
    for (k, v) in lists(&look).as_object().into_iter().flatten() {
        ours[k] = v.clone();
    }
    let theirs = part("looks")["cases"]["old changed"].clone();
    c.check(
        "website flow: an old file that changed (the same name) is a new picture",
        ours["looks"] == json!([null, [640, 360, false]]) && ours == theirs,
        &(ours, theirs),
    );
    c.done();
}

#[test]
fn jpeg_end_marks() {
    let mut c = testkit::checks();
    let data = picture("graph.jpg");
    let n = READ_TRIES as usize + 1;
    let mut found = BTreeMap::new();
    let mut same = Vec::new();
    for (name, part_) in
        [("half.jpg", &data[..data.len() / 2]), ("whole.jpg", &data[..]), ("most.jpeg", &data[..data.len() - 2])]
    {
        let (ours, theirs) = case(name, |f, l| {
            write(f, name, part_);
            looks(l, f, n)
        });
        let taken: Vec<bool> = ours["looks"].as_array().into_iter().flatten().map(|x| !x.is_null()).collect();
        found.insert(name, taken);
        same.push((name, ours == theirs));
    }
    c.check(
        "website flow: a JPEG file in the Downloads folder without its end mark is not taken at once, a whole one is \
         taken at the second look",
        found["half.jpg"][..3] == [false; 3]
            && found["most.jpeg"][..3] == [false; 3]
            && found["whole.jpg"][..2] == [false, true],
        &found,
    );
    let mut stays = vec![false; n - 1];
    stays.push(true);
    c.check(
        "website flow: a JPEG file that stays without its end mark is taken after READ_TRIES looks",
        found["half.jpg"] == stays,
        &found,
    );
    c.check("wait: each JPEG look's answer is python-final's", same.iter().all(|(_, s)| *s), &same);
    c.done();
}

/// Every file's name, size and time under a folder.
fn stamps(folder: &Path) -> BTreeMap<String, (u64, SystemTime)> {
    let mut out = BTreeMap::new();
    let mut todo = vec![folder.to_path_buf()];
    while let Some(d) = todo.pop() {
        for e in std::fs::read_dir(&d).unwrap() {
            let e = e.unwrap();
            let m = e.metadata().unwrap();
            if m.is_dir() {
                todo.push(e.path());
            } else {
                out.insert(e.path().to_string_lossy().into_owned(), (m.len(), m.modified().unwrap()));
            }
        }
    }
    out
}

#[test]
fn looks_read_only_and_errors() {
    let mut c = testkit::checks();
    let folder = testkit::session().folder("look read only");
    write(&folder, "a.png", &picture("graph.png"));
    write(&folder, "b.png", b"not a picture");
    let before = stamps(&folder);
    let mut look = Look { old: Some(Default::default()), ..Look::default() };
    for _ in 0..READ_TRIES + 3 {
        look.new_picture(&folder);
    }
    c.check(
        "website flow: the look changes nothing in the folder (names, sizes and times are the same after)",
        stamps(&folder) == before,
        &(before, stamps(&folder)),
    );
    let missing = folder.join("not there");
    let mut none = Look::default();
    let changed = none.new_picture(&folder).is_some() || !none.pending.is_empty();
    c.check(
        "website flow: a folder that is not there gives no list (not known), and a look with no list of old files \
         changes nothing",
        folder_pictures(&missing).is_none() && folder_pictures(Path::new("")).is_none() && !changed,
        &changed,
    );
    // (the first look failed, a drive not answering at that moment: the old files stay not known until a look works)
    let holiday = testkit::session().folder("look first error");
    write(&holiday, "holiday 2019.png", &picture("graph.png"));
    let mut first = Look { old: folder_pictures(&holiday.join("not answering")), ..Look::default() };
    let at_error = said(first.new_picture(&holiday));
    first.old = folder_pictures(&holiday);
    let later = looks(&mut first, &holiday, 2);
    c.check(
        "website flow: an error at the first look keeps the old files not known until a look is successful: an old \
         picture does not end the wait",
        at_error.is_null()
            && first.old.as_ref().is_some_and(|o| o.contains_key("holiday 2019.png"))
            && later == [J::Null, J::Null],
        &(at_error, later),
    );
    c.done();
}

#[test]
fn a_file_another_program_holds() {
    use std::os::windows::fs::OpenOptionsExt;
    let mut c = testkit::checks();
    let folder = testkit::session().folder("look held");
    let mut look = Look::at(&folder);
    let path = write(&folder, "held.png", &picture("graph.png"));
    // (opened with no sharing, as a browser or a scanner can hold a file it writes: no other program opens it)
    let held = std::fs::OpenOptions::new().read(true).share_mode(0).open(&path).unwrap();
    let during = looks(&mut look, &folder, 8);
    let counted = look.tries.clone();
    drop(held);
    let after = looks(&mut look, &folder, 2);
    c.check(
        "website flow: a file that a different program holds for 7 looks is not a try, and it is read after",
        during.iter().all(J::is_null)
            && counted.is_empty()
            && !look.old.as_ref().is_some_and(|o| o.contains_key("held.png"))
            && !after[0].is_null(),
        &(during, counted, after),
    );
    c.done();
}

/// Windows' own mklink (no window), inside the test's session folder only: the rules keep Rust's own link calls to
/// base's writer.
fn mklink(kind: &str, link: &Path, target: &Path) -> bool {
    use std::os::windows::process::CommandExt;
    let root = &testkit::session().root;
    assert!(files::inside(link, root) && files::inside(target, root), "a link only inside the session's folder");
    std::process::Command::new("cmd")
        .args(["/d", "/c", "mklink", kind])
        .arg(link)
        .arg(target)
        .creation_flags(0x0800_0000) // (CREATE_NO_WINDOW)
        .output()
        .is_ok_and(|o| o.status.success())
}

#[test]
fn links_in_the_folder() {
    let mut c = testkit::checks();
    let top = testkit::session().folder("look links");
    let (folder, outside) = (top.join("Downloads"), top.join("outside"));
    files::make_folder(&folder).unwrap();
    files::make_folder(&outside).unwrap();
    let secret = write(&outside, "secret.png", &picture("first.png"));
    write(&folder, "graph.png", &picture("first.png"));
    let entries = vec![
        Listed { name: "graph.png".into(), file: true, stamp: (1, 10) },
        Listed { name: "link.png".into(), file: false, stamp: (2, 10) },
    ];
    let listed = pictures_in(entries.clone());
    let mut look = Look { old: Some(Default::default()), ..Look::default() };
    let first = said(look.after(&folder, Some(pictures_in(entries.clone()))));
    let second = said(look.after(&folder, Some(pictures_in(entries))));
    c.check(
        "website flow: the look at the folder lists a picture file and not a symbolic link with a picture's name (a \
         stand-in for the directory entries)",
        sorted_keys(&listed) == ["graph.png"],
        &listed,
    );
    c.check(
        "website flow: a new symbolic link never ends the wait (two looks: only the folder's own file is read)",
        first.is_null() && !second.is_null() && !look.pending.contains_key("link.png"),
        &(first, second, &look.pending),
    );
    // (a folder link, which Windows lets any program make, with a picture's name: not a file of the folder)
    let junction = mklink("/J", &folder.join("folder link.png"), &outside);
    c.check(
        "wait: a folder link with a picture's name in the folder is not listed",
        junction && folder_pictures(&folder).is_some_and(|p| sorted_keys(&p) == ["graph.png"]),
        &junction,
    );
    let watched = top.join("watched");
    files::make_folder(&watched).unwrap();
    let mut look = Look::at(&watched);
    let hard = mklink("/H", &watched.join("linked.png"), &secret);
    let before = stamps(&top);
    let got = (0..3).find_map(|_| look.new_picture(&watched));
    c.check(
        "wait: a hard link in the folder is read as a picture of the folder, and nothing is written",
        hard && got.is_some() && stamps(&top) == before,
        &(hard, got.is_some()),
    );
    c.done();
}

// ---------------------------------------------------------------- the wait

/// A studio online (the wait opens a website only then; nothing is fetched), its lists loaded, with short looks.
fn waiting(name: &str, limit: f64) -> (Test, PathBuf, String) {
    let (t, downloads) = studio(name);
    load_lists(&t);
    t.studio.lists.net().set_offline(false);
    t.studio.put(Arc::new(WaitTimes { look: Duration::from_millis(20), limit: testkit::seconds(limit) }));
    let id = gate_id(&t);
    (t, downloads, id)
}

fn start(t: &Test, id: &str) -> J {
    ask(t, "wait_start", json!({ "id": id, "from": "find" })).unwrap_or_else(|e| json!({ "error": e }))
}

fn opened(t: &Test) -> Vec<String> {
    t.shell
        .asked()
        .into_iter()
        .filter_map(|a| if let Asked::Open { target } = a { Some(target) } else { None })
        .collect()
}

/// The picture data of a PNG the recorder made.
fn png(name: &str) -> Data {
    Data::Png(picture(name))
}

/// The wait event's payload, waited for at most `s` seconds (none: the wait didn't end).
fn ended(t: &Test, s: f64) -> Option<J> {
    t.events.wait_for("wait", testkit::seconds(s), |_| true)
}

#[derive(Default)]
struct Notices(Mutex<Vec<(String, String)>>, Condvar);

impl Captured for Notices {
    fn captured(&self, title: &str, message: &str) {
        self.0.lock().unwrap().push((title.to_owned(), message.to_owned()));
        self.1.notify_all();
    }
}

#[test]
fn use_opens_the_link_and_waits() {
    let mut c = testkit::checks();
    let (t, downloads, id) = waiting("wait use", 60.0);
    let notices = Arc::new(Notices::default());
    t.studio.put(Arc::new(CapturedNotice(notices.clone())));
    let a = start(&t, &id);
    let w = &a["window"];
    c.check(
        "website flow: Use on a website entry opens its link in the browser and shows the wait window with the entry's \
         name",
        a["then"] == "started"
            && opened(&t) == [LINK]
            && w["title"] == "Image from the website"
            && w["heading"].as_str().is_some_and(|h| h.contains("“Truthear Gate”")),
        &a,
    );
    c.check(
        "website flow: the wait window shows the Downloads folder that it looks at (the session's stand-in)",
        w["folder"] == json!(downloads.to_string_lossy())
            && w["watches"]
                == "Auto-imports the next image from your clipboard or Downloads (watches only this folder):"
            && w["steps"][1].as_str().is_some_and(|s| s.contains("Screenshot"))
            && w["description"].as_str().is_some_and(|d| d.ends_with(&*downloads.to_string_lossy())),
        &w,
    );
    let again = start(&t, &id);
    c.check(
        "website flow: a second call while the wait window is open shows that window and starts nothing",
        again["then"] == "already" && opened(&t).len() == 1,
        &again,
    );
    let listed = wait::listed_old_files(&t.studio, testkit::seconds(10.0));
    write(&downloads, "graph.jpg", &picture("graph.jpg"));
    let news = ended(&t, 10.0);
    let got = wait::take_picture(&t.studio);
    c.check(
        "wait: a new picture file in Downloads ends the wait: both windows hear of it, the picture is kept once for the \
         tracer with the entry and the window that asked, a JPEG by its name",
        listed
            && news == Some(json!({ "got": "picture", "from": "find", "name": "Truthear Gate" }))
            && got.as_ref().is_some_and(|g| {
                g.jpeg && g.entry.name == "Truthear Gate" && g.entry.as_kind == "measurement" && g.from == "find"
            })
            && wait::take_picture(&t.studio).is_none()
            && !wait::waiting(&t.studio),
        &(listed, &news, got.map(|g| (g.entry, g.jpeg))),
    );
    // (told just after the windows' event: waited for)
    let told = notices.0.lock().unwrap();
    let told = notices.1.wait_timeout_while(told, testkit::seconds(5.0), |t| t.is_empty()).unwrap().0.clone();
    c.check(
        "wait: when the picture comes, the app is told the tray's words: \"Graph screenshot captured\" and \
         \"“<name>” is ready in the tracer\"",
        told == [("Graph screenshot captured".to_owned(), "“Truthear Gate” is ready in the tracer".to_owned())],
        &told,
    );
    c.done();
}

#[test]
fn old_pictures_and_text_do_not_end_it() {
    let mut c = testkit::checks();
    let (t, downloads, id) = waiting("wait old", 60.0);
    t.clipboard.copy_picture(png("graph.png"), 0);
    write(&downloads, "old graph.png", &picture("graph.png"));
    start(&t, &id);
    let listed = wait::listed_old_files(&t.studio, testkit::seconds(10.0));
    t.clipboard.copy_text("Some words");
    // (about 25 looks at the folder, and the clipboard read 150 ms after the copy)
    let still = ended(&t, 0.5).is_none() && wait::waiting(&t.studio);
    c.check("website flow: a picture that was on the clipboard before does not end the wait", still, &still);
    c.check(
        "website flow: a picture file that was in Downloads before does not end the wait",
        listed && still,
        &(listed, still),
    );
    c.check("website flow: new text on the clipboard does not end the wait", still, &still);
    wait::wait_cancel(&t.studio);
    c.done();
}

#[test]
fn paste() {
    let mut c = testkit::checks();
    let (t, _, id) = waiting("wait paste", 60.0);
    start(&t, &id);
    let nothing = ask(&t, "wait_paste", json!({}));
    c.check(
        "website flow: Paste the image with no picture says so, and the wait continues",
        nothing.as_ref().err().map(String::as_str) == Some("No image on clipboard. Copy a graph image first.")
            && wait::waiting(&t.studio),
        &nothing,
    );
    // (a small one too: Paste the image takes any picture)
    t.clipboard.copy_picture(png("icon.png"), 0);
    let old = ask(&t, "wait_paste", json!({}));
    let news = ended(&t, 5.0);
    c.check(
        "website flow: Paste the image takes the picture that was there before",
        old.is_ok()
            && news.as_ref().is_some_and(|n| n["got"] == "picture")
            && wait::take_picture(&t.studio).is_some_and(|g| g.entry.name == "Truthear Gate")
            && !wait::waiting(&t.studio),
        &(old, news),
    );
    c.done();
}

#[test]
fn cancel() {
    let mut c = testkit::checks();
    let (t, _, id) = waiting("wait cancel", 60.0);
    start(&t, &id);
    ask(&t, "wait_cancel", json!({})).unwrap();
    let listening = t.clipboard.listeners();
    t.clipboard.copy_picture(png("graph.png"), 0);
    c.check(
        "website flow: after Cancel, a new picture on the clipboard does nothing",
        ended(&t, 0.5).is_none() && wait::take_picture(&t.studio).is_none(),
        &t.events.of("wait"),
    );
    c.check(
        "website flow: a closed wait window stops all (the clipboard's signal disconnected, the timers stopped): a new \
         picture does nothing",
        listening == 0 && !wait::waiting(&t.studio) && t.events.of("wait").is_empty(),
        &listening,
    );
    c.done();
}

#[test]
fn a_copied_picture_file_ends_it() {
    let mut c = testkit::checks();
    let (t, _, id) = waiting("wait copied file", 60.0);
    let file = write(&t.folder, "copied graph.png", &picture("graph.png"));
    start(&t, &id);
    t.clipboard.copy_files(&[&file.to_string_lossy()]);
    let news = ended(&t, 10.0);
    c.check(
        "website flow: a picture file copied in File Explorer (its name on the clipboard) ends the wait",
        news.as_ref().is_some_and(|n| n["got"] == "picture")
            && wait::take_picture(&t.studio).is_some_and(|g| g.picture.header.width == 400),
        &news,
    );
    let (t, _, id) = waiting("wait copied picture", 60.0);
    start(&t, &id);
    t.clipboard.copy_picture(png("graph.png"), 0);
    let news = ended(&t, 10.0);
    c.check(
        "wait: a new picture on the clipboard ends the wait, kept for the tracer with the entry",
        news.as_ref().is_some_and(|n| n["got"] == "picture")
            && wait::take_picture(&t.studio).is_some_and(|g| !g.jpeg && g.entry.tag == "Hangout 5128"),
        &news,
    );
    c.done();
}

#[test]
fn the_time_limit() {
    let mut c = testkit::checks();
    let (t, _, id) = waiting("wait time limit", 0.3);
    start(&t, &id);
    let news = ended(&t, 10.0);
    c.check(
        "website flow: after the time limit the wait window closes and Find…'s line says so",
        news == Some(json!({ "got": "timeout", "from": "find",
                             "words": "Timed out after 10 minutes without a screenshot. Select the entry again." }))
            && !wait::waiting(&t.studio)
            && t.clipboard.listeners() == 0,
        &news,
    );
    c.done();
}

/// A Downloads folder that doesn't answer: each look at it stays until the test lets the looks go (a network drive that
/// is away), or only a look that has a picture in hand (a file in the cloud, still on its way).
struct Slow {
    with_a_picture: bool,
    looks: Mutex<Held>,
    moved: Condvar,
}

#[derive(Clone, Copy, Debug, Default)]
struct Held {
    let_go: bool,
    came: usize,
    left: usize,
}

impl Slow {
    fn put(t: &Test, with_a_picture: bool) -> Arc<Slow> {
        let slow = Slow::new(with_a_picture);
        t.studio.put(Arc::new(WaitLooks(slow.clone())));
        slow
    }

    fn new(with_a_picture: bool) -> Arc<Slow> {
        Arc::new(Slow { with_a_picture, looks: Mutex::default(), moved: Condvar::new() })
    }

    /// Waits until `now` holds: whether it does, at most 5 s.
    fn until(&self, now: impl Fn(&Held) -> bool) -> bool {
        let held = self.looks.lock().unwrap();
        !self.moved.wait_timeout_while(held, testkit::seconds(5.0), |h| !now(h)).unwrap().1.timed_out()
    }

    fn change(&self, f: impl FnOnce(&mut Held)) {
        f(&mut self.looks.lock().unwrap());
        self.moved.notify_all();
    }

    /// (a look is let go by itself after 5 s: a wait that waits for its look then fails its check, and never hangs)
    fn hold(&self) {
        self.change(|h| h.came += 1);
        self.until(|h| h.let_go);
        self.change(|h| h.left += 1);
    }

    fn let_go(&self) {
        self.change(|h| h.let_go = true);
    }

    fn now(&self) -> Held {
        *self.looks.lock().unwrap()
    }
}

impl Looks for Slow {
    fn look(&self, look: &mut Look, folder: &Path) -> Option<(tracer::picture::Picture, bool)> {
        if !self.with_a_picture {
            self.hold();
        }
        let got = look.look(folder);
        if self.with_a_picture && got.is_some() {
            self.hold();
        }
        got
    }
}

#[test]
fn a_folder_that_does_not_answer() {
    let mut c = testkit::checks();
    // (each: the look is held, the wait is ended another way, and the look is still held when it has ended)
    let ended_while_held = |name: &str, limit: f64, end: &dyn Fn(&Test)| -> (bool, Option<J>, bool, usize, Held) {
        let (t, _, id) = waiting(name, limit);
        let slow = Slow::put(&t, false);
        start(&t, &id);
        let came = slow.until(|h| h.came == 1);
        end(&t);
        let news = t.events.of("wait").last().cloned();
        let now = (came, news, wait::waiting(&t.studio), t.clipboard.listeners(), slow.now());
        slow.let_go();
        now
    };
    let over = |r: &(bool, Option<J>, bool, usize, Held), got: Option<&str>| {
        r.0 && r.1.as_ref().and_then(|n| n["got"].as_str()) == got && !r.2 && r.4.came == 1 && r.4.left == 0
    };
    let cancelled = ended_while_held("slow cancel", 60.0, &|t| drop(ask(t, "wait_cancel", json!({}))));
    c.check(
        "wait: Cancel answers at once while a look at the Downloads folder doesn't return",
        over(&cancelled, None) && cancelled.3 == 0,
        &cancelled,
    );
    let pasted = ended_while_held("slow paste", 60.0, &|t| {
        t.clipboard.copy_picture(png("icon.png"), 0);
        ask(t, "wait_paste", json!({})).unwrap();
    });
    c.check(
        "wait: Paste the image answers at once while a look at the Downloads folder doesn't return",
        over(&pasted, Some("picture")),
        &pasted,
    );
    let copied = ended_while_held("slow copy", 60.0, &|t| {
        t.clipboard.copy_picture(png("graph.png"), 0);
        ended(t, 10.0);
    });
    c.check(
        "wait: a new picture on the clipboard ends the wait at once while a look at the Downloads folder doesn't return",
        over(&copied, Some("picture")),
        &copied,
    );
    let late = ended_while_held("slow time limit", 0.2, &|t| drop(ended(t, 10.0)));
    c.check(
        "wait: the time limit ends the wait on time while a look at the Downloads folder doesn't return",
        over(&late, Some("timeout")),
        &late,
    );
    c.done();
}

#[test]
fn a_look_s_late_answer() {
    let mut c = testkit::checks();
    let (t, downloads, id) = waiting("late look", 60.0);
    let slow = Slow::put(&t, true);
    start(&t, &id);
    let listed = wait::listed_old_files(&t.studio, testkit::seconds(10.0));
    write(&downloads, "second.png", &picture("second.png"));
    let came = slow.until(|h| h.came == 1);
    wait::wait_cancel(&t.studio);
    let held = slow.now();
    // (the next wait runs when the late picture comes, and ends with its own)
    start(&t, &id);
    slow.let_go();
    let left = slow.until(|h| h.left == 1);
    t.clipboard.copy_picture(png("graph.png"), 0);
    ended(&t, 10.0);
    let width = wait::take_picture(&t.studio).map(|g| g.picture.header.width);
    c.check(
        "wait: the picture of a look that returns after the wait ended is dropped: no window hears of it, and the next \
         wait gets its own picture",
        listed && came && held.left == 0 && left && t.events.of("wait").len() == 1 && width == Some(400),
        &(listed, came, held, left, t.events.of("wait"), width),
    );
    c.done();
}

#[test]
fn waits_on_a_folder_that_never_answers() {
    let mut c = testkit::checks();
    let (t, downloads, id) = waiting("never answers", 60.0);
    let slow = Slow::put(&t, false);
    for n in 1..=LOOKS_AT_ONCE {
        start(&t, &id);
        slow.until(|h| h.came == n);
        wait::wait_cancel(&t.studio);
    }
    // (a wait of 0.2 s, about 10 turns to look)
    let times = |limit| Arc::new(WaitTimes { look: Duration::from_millis(20), limit: testkit::seconds(limit) });
    t.studio.put(times(0.2));
    start(&t, &id);
    let news = ended(&t, 10.0);
    let gathered = slow.now();
    c.check(
        "wait: looks that never return don't gather up over many waits (4 at most), and a wait past them still ends on \
         time",
        LOOKS_AT_ONCE == 4
            && gathered.came == LOOKS_AT_ONCE
            && gathered.left == 0
            && news.as_ref().is_some_and(|n| n["got"] == "timeout"),
        &(gathered, news),
    );
    t.studio.put(times(60.0));
    start(&t, &id);
    slow.let_go();
    let listed = wait::listed_old_files(&t.studio, testkit::seconds(10.0));
    write(&downloads, "graph.png", &picture("graph.png"));
    let news = t.events.wait_for("wait", testkit::seconds(10.0), |n| n["got"] == "picture");
    c.check(
        "wait: once the folder answers again, the wait looks at it again and takes a new picture there",
        listed && news.is_some(),
        &(listed, slow.now(), news),
    );
    c.done();
}

/// The stand-in clipboard with a copied file on a drive that doesn't answer: each read stays until the test lets the
/// reads go.
struct SlowClipboard {
    clipboard: Arc<StandIn>,
    reads: Arc<Slow>,
}

impl SlowClipboard {
    fn put(t: &mut Test) -> Arc<Slow> {
        let reads = Slow::new(false);
        t.studio.clipboard = Arc::new(SlowClipboard { clipboard: t.clipboard.clone(), reads: reads.clone() });
        reads
    }
}

impl Clipboard for SlowClipboard {
    fn has_picture(&self) -> bool {
        self.clipboard.has_picture()
    }
    fn picture(&self) -> Option<Data> {
        self.clipboard.picture()
    }
    fn files(&self) -> Vec<String> {
        self.reads.hold();
        self.clipboard.files()
    }
    fn text(&self) -> Option<String> {
        self.clipboard.text()
    }
    fn set_text(&self, text: &str) -> std::io::Result<()> {
        self.clipboard.set_text(text)
    }
    fn listen(&self, changed: Box<dyn Fn() + Send + Sync>) -> std::io::Result<Listening> {
        self.clipboard.listen(changed)
    }
}

#[test]
fn a_clipboard_read_that_does_not_return() {
    let mut c = testkit::checks();
    // (each: a copied picture file's read is held, the wait is ended another way, and the read is still held when it
    // has ended; then the read is let go, and its picture comes too late)
    let ended_while_held = |name: &str, limit: f64, end: &dyn Fn(&Test, &Path)| {
        let (mut t, downloads, id) = waiting(name, limit);
        let file = write(&t.folder, "copied graph.png", &picture("second.png"));
        let slow = SlowClipboard::put(&mut t);
        start(&t, &id);
        wait::listed_old_files(&t.studio, testkit::seconds(10.0));
        t.clipboard.copy_files(&[&file.to_string_lossy()]);
        let came = slow.until(|h| h.came == 1);
        end(&t, &downloads);
        let still = came && slow.now().left == 0 && !wait::waiting(&t.studio);
        let listening = t.clipboard.listeners();
        slow.let_go();
        slow.until(|h| h.left == 1);
        let got: Vec<J> = t.events.of("wait").iter().map(|n| n["got"].clone()).collect();
        (still, listening, got, wait::take_picture(&t.studio).map(|g| g.picture.header.width))
    };
    let cancelled = ended_while_held("held read cancel", 60.0, &|t, _| drop(ask(t, "wait_cancel", json!({}))));
    c.check(
        "wait: Cancel answers at once while a copied picture file's drive doesn't answer, and the file's late picture is \
         dropped",
        cancelled == (true, 0, vec![], None),
        &cancelled,
    );
    let late = ended_while_held("held read time limit", 1.0, &|t, _| drop(ended(t, 10.0)));
    c.check(
        "wait: the time limit ends the wait on time while a copied picture file's drive doesn't answer",
        late == (true, 0, vec![json!("timeout")], None),
        &late,
    );
    let saved = ended_while_held("held read download", 60.0, &|t, downloads| {
        write(downloads, "graph.png", &picture("graph.png"));
        ended(t, 10.0);
    });
    c.check(
        "wait: a new picture in Downloads ends the wait at once while a copied picture file's drive doesn't answer",
        saved == (true, 0, vec![json!("picture")], Some(400)),
        &saved,
    );
    c.done();
}

#[test]
fn waits_on_a_clipboard_that_never_answers() {
    let mut c = testkit::checks();
    let (mut t, _, id) = waiting("clipboard never answers", 60.0);
    let file = write(&t.folder, "copied graph.png", &picture("graph.png"));
    let slow = SlowClipboard::put(&mut t);
    let copy = || t.clipboard.copy_files(&[&file.to_string_lossy()]);
    for n in 1..=READS_AT_ONCE {
        start(&t, &id);
        copy();
        slow.until(|h| h.came == n);
        wait::wait_cancel(&t.studio);
    }
    // (a wait of 0.6 s: a read is due 150 ms after the copy, and tried again each 150 ms)
    let times = |limit| Arc::new(WaitTimes { look: Duration::from_millis(20), limit: testkit::seconds(limit) });
    t.studio.put(times(0.6));
    start(&t, &id);
    copy();
    let news = ended(&t, 10.0);
    let gathered = slow.now();
    c.check(
        "wait: reads of the clipboard that never return don't gather up over many waits (4 at most), and a wait past \
         them still ends on time",
        READS_AT_ONCE == 4
            && gathered.came == READS_AT_ONCE
            && gathered.left == 0
            && news.as_ref().is_some_and(|n| n["got"] == "timeout"),
        &(gathered, news),
    );
    t.studio.put(times(60.0));
    start(&t, &id);
    copy();
    slow.let_go();
    let news = t.events.wait_for("wait", testkit::seconds(10.0), |n| n["got"] == "picture");
    c.check(
        "wait: once the reads return, the wait reads the copied picture file and takes it",
        news.is_some() && t.events.of("wait").len() == 2,
        &(slow.now(), t.events.of("wait")),
    );
    c.done();
}

/// A first look that fails in a fault, then the folder itself.
#[derive(Default)]
struct Faulty(std::sync::Once);

impl Looks for Faulty {
    fn look(&self, look: &mut Look, folder: &Path) -> Option<(tracer::picture::Picture, bool)> {
        let mut first = false;
        self.0.call_once(|| first = true);
        assert!(!first, "a fault of the test's first look");
        look.look(folder)
    }
}

#[test]
fn a_look_that_fails() {
    let mut c = testkit::checks();
    let (t, downloads, id) = waiting("look fault", 60.0);
    t.studio.put(Arc::new(WaitLooks(Arc::new(Faulty::default()))));
    start(&t, &id);
    let listed = wait::listed_old_files(&t.studio, testkit::seconds(10.0));
    write(&downloads, "graph.png", &picture("graph.png"));
    let news = ended(&t, 10.0);
    c.check(
        "wait: a fault in one look doesn't stop the looks after it",
        listed && news.as_ref().is_some_and(|n| n["got"] == "picture"),
        &(listed, news),
    );
    c.done();
}

struct Work(usize, bool);

impl TracerWork for Work {
    fn unadded_curves(&self) -> usize {
        self.0
    }
    fn changed_picture(&self) -> bool {
        self.1
    }
}

#[test]
fn why_no_wait_starts() {
    let mut c = testkit::checks();
    let (t, _, id) = waiting("wait refused", 60.0);
    t.studio.lists.net().set_offline(true);
    let off = start(&t, &id);
    c.check(
        "website flow: offline, nothing opens, no wait window, and the line says how to go online",
        off["then"] == "line"
            && off["words"]
                .as_str()
                .is_some_and(|w| w.starts_with("Offline:") && w.contains("untick Offline in Settings"))
            && opened(&t).is_empty()
            && !wait::waiting(&t.studio),
        &off,
    );
    t.studio.lists.net().set_offline(false);
    let missing = start(&t, "no-such-entry");
    c.check(
        "website flow: an entry that is not in the lists says so in a bubble (its words whole), nothing opens",
        missing["then"] == "bubble"
            && missing["words"].as_str().is_some_and(|w| w.contains("Entry not found in the database lists"))
            && opened(&t).is_empty(),
        &missing,
    );
    let no_link =
        t.studio.lists.items().iter().find(|e| e.link.as_deref().is_none_or(str::is_empty)).map(|e| e.id.clone());
    let unlinked = start(&t, no_link.as_deref().unwrap_or("the lists have no entry without a link"));
    c.check(
        "website flow: an entry with no website link says so in the asking window's line, nothing opens, no wait starts \
         (TR-1004)",
        unlinked == json!({ "then": "line", "words": "No website link found for this entry" })
            && opened(&t).is_empty()
            && !wait::waiting(&t.studio),
        &unlinked,
    );
    let one = "The tracer has a curve you haven't added. Add it or click Remove image in the tracer, then select this \
               entry again.";
    let many = "The tracer has curves you haven't added. Add them or click Remove image in the tracer, then select this \
                entry again.";
    let mut said = Vec::new();
    for (n, edited) in [(1, false), (2, false), (0, true)] {
        t.studio.put(Arc::new(TracerHolds(Arc::new(Work(n, edited)))));
        said.push(start(&t, &id));
    }
    c.check(
        "website flow: the tracer with a curve that was not added stops the flow with a bubble (UI-RULES 25) that names \
         Remove image, in the words for one curve",
        said[0] == json!({ "then": "bubble", "words": one }) && opened(&t).is_empty(),
        &said[0],
    );
    c.check(
        "website flow: with more than one curve, the bubble has the words for more than one curve",
        said[1] == json!({ "then": "bubble", "words": many }),
        &said[1],
    );
    c.check(
        "wait: the tracer with an edited image stops the flow with a bubble in its words",
        said[2]
            == json!({ "then": "bubble",
                       "words": "The tracer has an edited image. Click Remove image in the tracer, then select this entry again." }),
        &said[2],
    );
    t.studio.put(Arc::new(TracerHolds(Arc::new(Work(0, false)))));
    let added = start(&t, &id);
    c.check(
        "website flow: after the add of the tracer's curves, the flow starts",
        added["then"] == "started" && opened(&t) == [LINK],
        &added,
    );
    wait::wait_cancel(&t.studio);
    let as_target = ask(&t, "wait_start", json!({ "id": id, "as": "target", "from": "find" })).unwrap_or_default();
    c.check(
        "wait: Find a target's Use on a measurement's entry waits for a target (the tracer's add), the entry's own kind \
         kept",
        added["window"]["entry"]["as"] == "measurement"
            && as_target["window"]["entry"]["as"] == "target"
            && as_target["window"]["entry"]["kind"] == "measurement",
        &as_target["window"]["entry"],
    );
    wait::wait_cancel(&t.studio);
    t.shell.answer(|_| Err(std::io::Error::other("no browser")));
    let no_browser = start(&t, &id);
    c.check(
        "website flow: when Windows cannot open the link, Find…'s line says so and no wait starts",
        no_browser == json!({ "then": "line", "words": "Couldn't open the website for this entry" })
            && !wait::waiting(&t.studio),
        &no_browser,
    );
    c.done();
}

#[test]
fn the_folder_a_copy_looks_at() {
    let mut c = testkit::checks();
    let session = testkit::session();
    let system = session.system();
    let downloads = session.downloads.to_string_lossy().into_owned();
    let root = session.studio.to_string_lossy().into_owned();
    let places = |keep: &[(&str, &str)]| {
        let mut env = session.env();
        for k in ["AUTOEQSTUDIO_ROOT", "AUTOEQSTUDIO_DATA", "AUTOEQSTUDIO_DOWNLOADS"] {
            env.remove(k);
        }
        for (k, v) in keep {
            env.set(k, v);
        }
        base::places::Places::locate(&env, &session.studio.join("app"), &session.studio, &system)
    };
    let copy = places(&[("AUTOEQSTUDIO_ROOT", &root)]).wait_downloads(&system);
    c.check(
        "website flow: a test copy of the app (AUTOEQSTUDIO_ROOT) with no Downloads stand-in looks at no folder",
        copy.is_none(),
        &copy,
    );
    let only_data = places(&[("AUTOEQSTUDIO_DATA", &root)]).wait_downloads(&system);
    let named = places(&[("AUTOEQSTUDIO_DATA", &root), ("AUTOEQSTUDIO_DOWNLOADS", &downloads)]).wait_downloads(&system);
    c.check(
        "website flow: a process with only AUTOEQSTUDIO_DATA set (a test copy, as userfiles.py's rule) looks at no \
         folder unless AUTOEQSTUDIO_DOWNLOADS is set",
        only_data.is_none() && named.as_deref() == Some(Path::new(&downloads)),
        &(only_data, named),
    );
    let w = wait::WaitWindow::of(
        wait::WaitEntry {
            id: "x".into(),
            kind: "target".into(),
            name: "n".repeat(90),
            sub: String::new(),
            tag: String::new(),
            site: String::new(),
            site_url: String::new(),
            link: None,
            site_page: true,
            as_kind: "target".into(),
        },
        None,
    );
    c.check(
        "wait: the window's words with no folder, a target entry, no site and a long name (cut, whole in its tooltip)",
        w.watches == "Auto-imports the next image copied to your clipboard"
            && w.intro == "Opened the website. Capture this entry's graph:"
            && w.target_note.as_deref() == Some(wait::TARGET_SETTINGS)
            && w.heading == format!("Waiting for a graph screenshot of “{}…”…", "n".repeat(80))
            && w.name_tip.as_deref() == Some(&*"n".repeat(90))
            && w.steps[1] == "Press Win+Shift+S and drag over the graph"
            && w.folder.is_none(),
        &w,
    );
    c.done();
}
