//! The wait for a website's picture joined to the tracer (studio's tracer_wait.rs): your work in the tracer stops a new
//! one, and its picture goes into the tracer with its entry and its automatic read. The windows are stood in.

use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex};

use serde_json::{Value as J, json};
use studio::eq::Studio;
use studio::tracer_session::Session;
use studio::tracer_wait::{self, Opens};
use studio::wait::{self, Captured, CapturedNotice, WaitEntry, WaitWindow};
use winsys::clipboard::{Data, StandIn};
use winsys::programs::{Asked, Recorder};

use crate::kit::*;

/// What the app would do: the tracer opened from these windows, and the notice said (when another program is in use).
#[derive(Default)]
struct App {
    opened: Mutex<Vec<String>>,
    open: Condvar,
    away: Mutex<bool>,
    said: Mutex<Vec<(String, String)>>,
}

impl App {
    /// The windows that a picture closed, once it came.
    fn came(&self) -> Vec<String> {
        let opened = self.opened.lock().unwrap();
        let (opened, _) = self.open.wait_timeout_while(opened, LIMIT, |o| o.is_empty()).unwrap();
        opened.clone()
    }
}

struct Windows(Arc<App>);

impl Opens for Windows {
    fn tracer(&self, from: &str, notice: Box<dyn FnOnce() + Send>) {
        self.0.opened.lock().unwrap().push(from.to_owned());
        self.0.open.notify_all();
        if *self.0.away.lock().unwrap() {
            notice();
        }
    }
}

struct Tray(Arc<App>);

impl Captured for Tray {
    fn captured(&self, title: &str, message: &str) {
        self.0.said.lock().unwrap().push((title.to_owned(), message.to_owned()));
    }
}

/// A studio online with its lists, its tracer and the app's windows stood in, the wait joined to the tracer.
struct Flow {
    studio: Arc<Studio>,
    clipboard: Arc<StandIn>,
    shell: Arc<Recorder>,
    stand: Arc<Stand>,
    s: Arc<Session>,
    app: Arc<App>,
    id: String,
    folder: PathBuf,
}

fn flow(name: &str) -> Flow {
    let Kit { t, stand, s } = kit(name);
    let cfg = t.studio.load_settings().unwrap();
    t.studio.lists.refresh_now(&t.studio.lists.sites_for(&cfg), false);
    t.studio.lists.net().set_offline(false);
    let items = t.studio.lists.items();
    let id = items.iter().find(|e| e.name == "Truthear Gate" && e.link.is_some()).unwrap().id.clone();
    let app = Arc::new(App::default());
    t.studio.put(Arc::new(CapturedNotice(Arc::new(Tray(app.clone())))));
    let studio = Arc::new(t.studio);
    // (each start joins them: only the first one does)
    for _ in 0..2 {
        tracer_wait::wire(&studio, Arc::new(Windows(app.clone())));
    }
    Flow { studio, clipboard: t.clipboard, shell: t.shell, stand, s, app, id, folder: t.folder }
}

impl Flow {
    fn start(&self) -> J {
        studio::eq_windows::call(&self.studio, "wait_start", json!({ "id": self.id, "from": "find" })).unwrap()
    }

    fn paste(&self) {
        self.clipboard.copy_picture(Data::Png(graph().0.clone()), 0);
        wait::wait_paste(&self.studio).unwrap();
    }

    fn tracer(&self, command: &str, args: J) -> J {
        studio::tracer::call(&self.studio, command, args).unwrap()["state"].take()
    }

    fn settle(&self) -> J {
        assert!(self.s.settled(LIMIT), "the tracer still loads or reads");
        self.tracer("trace_state", json!({}))
    }

    fn browsers(&self) -> usize {
        self.shell.asked().iter().filter(|a| matches!(a, Asked::Open { .. })).count()
    }
}

#[test]
fn a_website_s_picture_goes_into_the_tracer() {
    let mut c = testkit::checks();
    let f = flow("wait into the tracer");
    let a = f.start();
    f.paste();
    let s = f.settle();
    let opened = f.app.opened.lock().unwrap().clone();
    c.check(
        "website flow: the tracer gets the name “Truthear Gate (Hangout 5128)”",
        a["then"] == "started" && s["name"] == NAME,
        &(&a["then"], &s["name"]),
    );
    c.check(
        "website flow: Find… in its modal loop: Use on a website entry, a picture: Find… closes and the tracer has the \
         entry and its read",
        opened == ["find"]
            && f.s.entry_name().as_deref() == Some(NAME)
            && f.stand.calls.lock().unwrap().len() == 1
            && s["tab"] == 2
            && s["save"]["note"].as_str().is_some_and(|n| n.starts_with("Traced graph for “Truthear Gate” from “")),
        &(&opened, &s["save"]["note"]),
    );
    let quiet = f.app.said.lock().unwrap().clone();
    c.check("website flow: when the app is the active program, no flash and no tray message", quiet.is_empty(), &quiet);
    c.check("wait: the tracer took its picture, once", wait::take_picture(&f.studio).is_none(), &());
    // (a website's picture nobody worked on is replaced by the next one)
    *f.app.away.lock().unwrap() = true;
    let again = f.start();
    f.paste();
    f.settle();
    let said = f.app.said.lock().unwrap().clone();
    c.check(
        "website flow: when the app is not the active program, the taskbar button of the tracer flashes and a tray \
         message says where the picture is",
        again["then"] == "started"
            && said == [("Graph screenshot captured".to_owned(), "“Truthear Gate” is ready in the tracer".to_owned())],
        &(again, said),
    );
    c.done();
}

#[test]
fn your_work_in_the_tracer_stops_a_new_wait() {
    let mut c = testkit::checks();
    let f = flow("wait and your work");
    f.start();
    f.paste();
    f.settle();
    let before = f.browsers();
    f.tracer("trace_edit", json!({ "action": "smooth" }));
    let a = f.start();
    c.check(
        "website flow: Use while the tracer has a curve that the user changed: the bubble shows, no browser opens",
        a["then"] == "bubble"
            && a["words"]
                == "The tracer has a curve you haven't added. Add it or click Remove image in the tracer, then select \
                    this entry again."
            && f.browsers() == before
            && !wait::waiting(&f.studio),
        &a,
    );
    f.tracer("trace_edit", json!({ "action": "clear" }));
    let a = f.start();
    c.check(
        "wait: an edited picture with no curve stops a new one too, with its own words",
        a["words"].as_str().is_some_and(|w| w.starts_with("The tracer has an edited image.")),
        &a,
    );
    c.done();
}

#[test]
fn two_target_lines() {
    let mut c = testkit::checks();
    let k = kit("two target lines");
    k.answers(Reads::TwoTargets);
    k.website(with(entry(), "kind", "target"));
    let s = k.settle();
    c.check(
        "tracer: an entry of a target, a picture with two target lines: the read is not OK, 2 Trace is in sight, and \
         the status line tells to show only one target and to copy a new picture",
        s["tab"] == 1
            && s["status"]
                == "Couldn't auto-trace this image. Multiple target curves found. Show only one target on the \
                    graph.\nCopy a new graph image and paste it here (Ctrl+V).",
        &s["status"],
    );
    c.done();
}

#[test]
fn a_name_box_you_go_to_keeps_the_note() {
    let mut c = testkit::checks();
    let k = kit("a name box");
    k.traced(Reads::Good { target: false });
    k.go("trace_curve", json!({ "action": "add" }));
    let folder = k.folder("Saved");
    k.go("trace_save_txt", json!({ "path": folder.join("a.txt").to_string_lossy() }));
    let saved = k.state();
    let typed = k.go("trace_curve", json!({ "action": "select", "index": 0, "typing": true }))["state"].take();
    let chosen = k.go("trace_curve", json!({ "action": "select", "index": 1 }))["state"].take();
    c.check(
        "tracer: going to a curve's name box selects the curve and keeps 3 Save's note; its dot's click doesn't",
        saved["save"]["note"].as_str().is_some_and(|n| n.starts_with("Saved"))
            && saved["cur"] == 1
            && typed["cur"] == 0
            && typed["save"]["note"] == saved["save"]["note"]
            && chosen["cur"] == 1
            && chosen["save"]["note"] != saved["save"]["note"],
        &(&saved["save"]["note"], &typed["save"]["note"], &chosen["save"]["note"]),
    );
    c.done();
}

/// The JPEG and the PNG that python-final wrote for the wait's looks.
fn recorded(name: &str) -> Vec<u8> {
    let path = testkit::project().join("rust/studio/tests/fixtures/service_windows.json");
    let all = testkit::fixture(&path);
    let hex = all.get("looks").and_then(|l| l.get("pictures")).and_then(|p| p.get(name)).and_then(|h| h.as_str());
    let hex = hex.unwrap_or_else(|| panic!("the fixture has no picture {name}"));
    (0..hex.len()).step_by(2).map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap()).collect()
}

#[test]
fn jpeg_marks_of_files_and_copies() {
    let mut c = testkit::checks();
    let f = flow("wait jpeg marks");
    let (jpg, png) = (recorded("graph.jpg"), recorded("graph.png"));
    let folder = f.folder.join("Pictures");
    base::files::make_folder(&folder).unwrap();
    let mut wrong = Vec::new();
    for (name, bytes, jpeg) in
        [("a.jpeg", &jpg, true), ("b.jfif", &jpg, true), ("c.JPG", &jpg, true), ("d.PNG", &png, false)]
    {
        let mut look = wait::Look::at(&folder);
        base::files::write_atomic(&folder.join(name), bytes).unwrap();
        let looks = [look.new_picture(&folder), look.new_picture(&folder)].map(|p| p.map(|(_, jpeg)| jpeg));
        if looks != [None, Some(jpeg)] {
            wrong.push((name, looks));
        }
    }
    c.check(
        "website flow: new .jpeg, .jfif and .JPG files in the Downloads folder are read as JPEG, a .PNG file as not \
         JPEG",
        wrong.is_empty(),
        &wrong,
    );
    f.start();
    f.clipboard.copy_files(&[&folder.join("c.JPG").to_string_lossy()]);
    let came = f.app.came();
    f.settle();
    let read: Vec<bool> = f.stand.calls.lock().unwrap().iter().map(|c| c.jpeg).collect();
    c.check(
        "website flow: a .jpg file copied in File Explorer is read as JPEG",
        came == ["find"] && read == [true],
        &(&came, &read),
    );
    c.done();
}

#[test]
fn a_new_picture_on_the_clipboard_ends_the_wait() {
    let mut c = testkit::checks();
    let f = flow("wait new picture");
    f.start();
    f.clipboard.copy_picture(Data::Png(graph().0.clone()), 0);
    let came = f.app.came();
    let s = f.settle();
    c.check(
        "website flow: a new picture on the clipboard closes the wait window and Find…, and the tracer opens with it",
        came == ["find"] && s["name"] == NAME && !wait::waiting(&f.studio),
        &(&came, &s["name"]),
    );
    c.done();
}

fn window(name: &str, site: &str) -> WaitWindow {
    let text = |t: &str| t.to_owned();
    let entry = databases::EntryInfo {
        id: text("s1"),
        kind: text("measurement"),
        name: text(name),
        sub: String::new(),
        tag: text("Hangout 5128"),
        site: text(site),
        site_url: text("https://graph.hangout.audio/iem/5128/"),
        link: Some(LINK.to_owned()),
        site_page: false,
    };
    WaitWindow::of(WaitEntry::of(entry, None), None)
}

/// An entry's words in the wait window (`WaitWindow`) and in the tracer.
#[test]
fn an_entry_s_words() {
    let mut c = testkit::checks();
    let heading = |name: &str| window(name, SITE).heading;
    let gate = heading("Truthear Gate");
    let lined = heading("Truthear\nGate\r\n");
    c.check(
        "website flow: the wait window puts the entry's words on one line (also when its caller did not)",
        lined == gate && window("Truthear Gate", "Some\nsite").intro.contains("“Some site”"),
        &lined,
    );
    // (each format character, and the soft hyphen)
    let none =
        ['\u{ad}', '\u{200b}', '\u{200c}', '\u{200d}', '\u{200e}', '\u{202e}', '\u{2060}', '\u{2066}', '\u{feff}'];
    let wide: Vec<char> = none.into_iter().filter(|ch| heading(&format!("Truth{ch}ear Gate")) != gate).collect();
    c.check(
        "website flow: a character with no width in a word goes with no space (each format character, the soft hyphen)",
        wide.is_empty(),
        &wide,
    );
    let ends = ['\n', '\r', '\t', '\u{85}', '\u{2028}', '\u{1}'];
    let wrong: Vec<char> = ends.into_iter().filter(|ch| heading(&format!("Truthear{ch}Gate")) != gate).collect();
    c.check(
        "website flow: a line end, a tab, U+0085, U+2028 and a control character in a word become one space",
        wrong.is_empty(),
        &wrong,
    );
    let odd = "Tru\u{200b}thear Ga\u{200d}te";
    let k = kit("an entry's words");
    k.website(with(entry(), "name", odd));
    let s = k.settle();
    let file = k.go("trace_save_txt", json!({}))["files"]["names"][0].take();
    c.check(
        "website flow: a name with a zero-width space and a joiner: the wait window, the tracer's top row, the Name box \
         and the file name show “Truthear Gate”",
        heading(odd) == gate
            && s["name"] == NAME
            && s["values"]["name"] == NAME
            && file.as_str().is_some_and(|f| f.starts_with("Truthear Gate")),
        &(&s["name"], &s["values"]["name"], &file),
    );
    let step = &window("Truthear Gate", SITE).steps[0];
    c.check(
        "website flow: step 1 of the wait window tells the user to close a window of the website in front of the graph",
        step.starts_with("Maximize your browser for better accuracy, and close any popups over the graph."),
        step,
    );
    c.done();
}

#[test]
fn a_long_name_and_a_long_site() {
    let mut c = testkit::checks();
    let quoted = |text: &str| text.split(['“', '”']).nth(1).unwrap_or_default().to_owned();
    let long = "x".repeat(500);
    let w = window(&long, SITE);
    c.check(
        "website flow: a name of 500 characters: the heading has 80 characters of the name at most and “…”, its tooltip \
         has the whole name",
        quoted(&w.heading) == format!("{}…", &long[..80]) && w.name_tip.as_deref() == Some(&long),
        &w.heading,
    );
    let words = "Some name of a pair ".repeat(30); // (its 80th character is a space)
    let w = window(&words, SITE);
    c.check(
        "website flow: a name of words has 79 characters (the 80th is a space) and “…” in the heading",
        quoted(&w.heading) == format!("{}…", &words[..79]),
        &w.heading,
    );
    let site = "site ".repeat(600);
    let w = window("Truthear Gate", &site);
    let cut = format!("{}…", &site[..79]);
    c.check(
        "website flow: a site of 600 words or 500 characters: the wait window's intro has NAME_MAX characters of it and \
         “…”, its tooltip the whole site",
        quoted(&w.intro) == cut && w.site_tip.as_deref() == Some(site.trim_end()),
        &w.intro,
    );
    let k = kit("a long site");
    k.website(with(entry(), "site", &site));
    let note = k.settle()["save"]["note"].take();
    let note = note.as_str().unwrap_or_default();
    c.check(
        "website flow: the same site on 3 Save's note: NAME_MAX characters and “…”",
        note.contains(&format!("“{cut}”")),
        &note,
    );
    c.check(
        "website flow: the cut site is in quotation marks in the intro and in 3 Save's note: no “…” and then the period \
         of the sentence",
        w.intro.contains("…”") && note.contains("…”") && !w.intro.contains("….") && !note.contains("…."),
        &(&w.intro, &note),
    );
    c.done();
}
