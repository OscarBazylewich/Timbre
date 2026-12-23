//! The loads and the waits: test_trace_load.py, test_trace_load_more.py, test_trace_window.py's window tests, and
//! test_picture_wait.py's loads and messages.

use serde_json::{Value as J, json};
use studio::tracer_session::{Entry, HAS_PICTURE, LOADING, NO_CLIPBOARD, REMOVED, SAMPLE, Source, Unread};

use crate::kit::*;

fn busy(s: &J) -> (&str, &str) {
    (s["busy"].as_str().unwrap(), s["status"].as_str().unwrap())
}

fn boxes(a: &J) -> Vec<&str> {
    a["boxes"].as_array().unwrap().iter().map(|b| b["words"].as_str().unwrap()).collect()
}

fn size(s: &J) -> (u64, u64) {
    (s["width"].as_u64().unwrap(), s["height"].as_u64().unwrap())
}

const AUTO_FAILED: &str = "Couldn't auto-trace this image.";

#[test]
fn a_large_picture_loads_in_a_thread() {
    let mut c = testkit::checks();
    let k = kit("a large picture");
    k.open("small.bmp", sample());
    k.settle();
    k.stand.threads.lock().unwrap().clear();
    k.stand.loads.close();
    let during = k.open("Large graph.bmp", &large(900));
    let before = k.state();
    // (what a key would ask meanwhile)
    k.go("trace_auto", json!({ "key": true }));
    k.go("trace_tool", json!({ "tool": "erase", "key": true }));
    k.go("trace_edit", json!({ "action": "clear", "key": true }));
    k.set("d1", json!("77"));
    let after_keys = k.state();
    k.stand.loads.open();
    let s = k.settle();
    c.check(
        "tracer: the slow steps of the load of a large picture (the scale, the mark, the stage's picture, Tracer.load) \
         run in a thread, not on the window's thread",
        k.stand.thread_of("open") == ["tracer load"] && k.stand.thread_of("load") == ["tracer load"],
        &k.stand.threads,
    );
    c.check(
        "tracer: while a large picture loads, the status line says so, and the picture, the side and Guide take no \
         input (a key changes nothing)",
        busy(&during["state"]) == ("load", LOADING) && size(&before) == (1200, 720) && {
            let same = |k: &str| before[k] == after_keys[k];
            ["tool", "tab", "curves", "values", "status", "busy", "undo"].iter().all(|k| same(k))
        },
        &(&during["state"]["status"], &after_keys["values"]),
    );
    c.check(
        "tracer: after the load, the tracer has the picture (its name, 1 Axes) and takes input again",
        s["name"] == "Large graph" && s["tab"] == 0 && busy(&s) == ("", "") && size(&s) == (1200, 900),
        &(&s["name"], &s["tab"], &s["busy"]),
    );
    c.done();
}

#[test]
fn a_small_picture_loads_at_once() {
    let mut c = testkit::checks();
    let k = kit("a small picture");
    k.stand.labels.close();
    let a = k.open("Sample IEM.bmp", sample());
    let s = &a["state"];
    c.check(
        "tracer: a picture of SYNC_PIXELS or less (the sample graph, 1200 x 720) loads at once, with no wait",
        s["name"] == "Sample IEM" && size(s) == (1200, 720) && busy(s) == ("", ""),
        &(&s["name"], &s["busy"]),
    );
    c.check(
        "tracer: a picture with no entry does what it did (tab 1 Axes, the labels read, no automatic read)",
        s["tab"] == 0 && s["reading_labels"] == true && k.stand.calls.lock().unwrap().is_empty(),
        &(&s["tab"], &s["reading_labels"]),
    );
    k.stand.labels.open();
    let s = k.settle();
    c.check(
        "tracer: with no text reader, 1 Axes says to type the values, and Read labels is on again",
        s["reading_labels"] == false && s["axis_note"].as_str().is_some_and(|n| !n.is_empty()),
        &s["axis_note"],
    );
    // (the page's wait for the label read's answer: it comes with the change, not after a poll)
    k.stand.labels.close();
    let rev = k.go("trace_read_labels", json!({}))["state"]["rev"].clone();
    k.stand.labels.arrived(1);
    let answer = std::thread::scope(|scope| {
        let waits = scope.spawn(|| k.go("trace_state", json!({ "wait": rev })));
        k.stand.labels.open();
        waits.join().unwrap()
    });
    c.check(
        "tracer: a page that waits hears when the label read ends",
        answer["state"]["reading_labels"] == false && answer["state"]["rev"].as_u64() > rev.as_u64(),
        &(&rev, &answer["state"]["rev"]),
    );
    c.done();
}

#[test]
fn a_new_picture_during_a_load_wins() {
    let mut c = testkit::checks();
    let k = kit("newer pictures");
    k.stand.loads.close();
    k.open("First.bmp", &large(900));
    k.stand.loads.arrived(1);
    k.open("Second.bmp", &large(910));
    k.stand.loads.arrived(2);
    k.stand.loads.open();
    let s = k.settle();
    c.check(
        "tracer: two large pictures, one after the other: the second one is in the tracer",
        s["name"] == "Second" && size(&s) == (1200, 910) && s["status"] == "",
        &(&s["name"], &s["height"]),
    );
    k.stand.loads.close();
    k.open("Third.bmp", &large(920));
    k.stand.loads.arrived(1);
    // (a small picture's own load isn't held)
    std::thread::scope(|scope| {
        let small = scope.spawn(|| k.open("Small.bmp", sample()));
        k.stand.loads.arrived(2);
        k.stand.loads.open();
        small.join().unwrap();
    });
    let s = k.settle();
    c.check(
        "tracer: a new picture during the load of a large picture wins: the late answer of the first one is not taken",
        s["name"] == "Small" && size(&s) == (1200, 720) && busy(&s) == ("", ""),
        &(&s["name"], &s["busy"]),
    );
    c.done();
}

#[test]
fn remove_image_during_a_load() {
    let mut c = testkit::checks();
    let k = kit("remove during a load");
    k.open("Before.bmp", sample());
    k.settle();
    k.stand.loads.close();
    k.open("Large.bmp", &large(900));
    k.stand.loads.arrived(1);
    let removed = k.go("trace_remove_image", json!({}));
    k.stand.loads.open();
    let late = k.s.settled(LIMIT) && {
        // (the late answer lands in the session with nothing to show for it: a load after it says that it came)
        k.open("Next.bmp", &sized(sample(), 800, 500));
        k.settle()["name"] == "Next"
    };
    c.check(
        "tracer: Remove image while a large picture loads: the picture before goes, the load's late answer is not \
         taken, and the tracer takes input",
        removed["ask"].is_null()
            && removed["state"]["picture"] == 0
            && removed["state"]["name"] == "No image"
            && busy(&removed["state"]) == ("", REMOVED)
            && late,
        &removed["state"]["status"],
    );
    c.done();
}

#[test]
fn a_close_during_a_load() {
    let mut c = testkit::checks();
    let k = kit("a close during a load");
    k.open_window();
    k.stand.loads.close();
    k.open("Large.bmp", &large(900));
    k.stand.loads.arrived(1);
    k.close_window();
    let again = k.open_window();
    k.stand.loads.open();
    let s = k.settle();
    // (a better picture of a website's graph, closed during its load, which ends before the window opens again: the
    // close counts as one after the picture came, so the entry is there and the next picture doesn't take it)
    let came = || {
        let name = k.settle()["name"].clone();
        (name, k.stand.calls.lock().unwrap().last().unwrap().size, k.s.kept_entry() == Entry::None)
    };
    k.traced(Reads::Poor("trace_curve", "The reason of this check"));
    k.stand.loads.close();
    k.paste(&large(900));
    k.stand.loads.arrived(1);
    k.close_window();
    k.stand.loads.open();
    let better = came();
    k.open_window();
    k.paste(&sized(sample(), 800, 500));
    let next = k.settle();
    c.check(
        "tracer: the close of the window while a large picture loads is safe: the picture is there when the window \
         opens again",
        busy(&again) == ("load", LOADING)
            && s["name"] == "Large"
            && busy(&s) == ("", "")
            && better == (json!(NAME), (1200, 900), true)
            && next["name"] == "Image"
            && k.s.entry_name().is_none(),
        &(&s["name"], &s["status"], &better, &next["name"]),
    );
    // (a small picture is loaded within its own command)
    k.traced(Reads::Poor("trace_curve", "The reason of this check"));
    k.stand.opens.close();
    std::thread::scope(|scope| {
        let paste = scope.spawn(|| k.paste(&sized(sample(), 1100, 700)));
        k.stand.opens.arrived(1);
        k.close_window();
        k.stand.opens.open();
        paste.join().unwrap();
    });
    let small = came();
    c.check(
        "tracer: a close of the window while a small picture opens counts as a close after it came too",
        small == (json!(NAME), (1100, 700), true),
        &small,
    );
    c.done();
}

#[test]
fn a_picture_that_cannot_be_read_during_a_load() {
    let mut c = testkit::checks();
    let k = kit("a broken picture during a load");
    let mut cut = bmp(&large(1000));
    cut.truncate(100);
    let cut = k.file("Cut.bmp", &cut);
    let mut got = Vec::new();
    for (from, fault) in [("file", None), ("drop", None), ("file", Some(("open", "a stand-in fault")))] {
        k.remove();
        k.stand.loads.close();
        k.open("Good.bmp", &large(900));
        k.stand.loads.arrived(1);
        *k.stand.fault.lock().unwrap() = fault;
        let broken = k.go("trace_load", json!({ "from": from, "path": cut }));
        *k.stand.fault.lock().unwrap() = None;
        k.stand.loads.open();
        assert!(k.s.settled(LIMIT));
        let end = k.go("trace_state", json!({}));
        got.push((
            boxes(&broken).join("|"),
            busy(&broken["state"]) == ("load", LOADING),
            boxes(&end).len(),
            end["state"]["name"].clone(),
            size(&end["state"]),
        ));
    }
    let cant = "Can't read this image file. Supported formats: PNG, JPG, WebP, BMP, GIF, TIFF.";
    let good = |words: &str| (words.to_owned(), true, 0, json!("Good"), (1200, 900));
    c.check(
        "tracer: a file that can't be read, opened or dropped while a large picture loads, shows only its message: the \
         load goes on, and its picture is in the tracer",
        got == [good(cant), good(cant), good("Couldn't open image (a stand-in fault)")],
        &got,
    );
    // (the load before ends while the newer picture is read)
    k.remove();
    let had = k.traced(Reads::Good { target: false });
    k.stand.loads.close();
    k.open("Large.bmp", &large(900));
    k.stand.loads.arrived(1);
    k.stand.opens.close();
    let early = std::thread::scope(|scope| {
        let paste = scope.spawn(|| k.paste(&pixels(&graph().0)));
        k.stand.opens.arrived(1);
        let rev = k.state()["rev"].as_u64().unwrap();
        k.stand.loads.open();
        // (nothing may come: the one wait here that ends by its time)
        let early = k.s.wait(rev, std::time::Duration::from_millis(200));
        k.stand.opens.open();
        paste.join().unwrap();
        early
    });
    let s = k.settle();
    c.check(
        "tracer: a load that ends while a newer picture is read waits for it: the website's picture again keeps its \
         result",
        !early && s["name"] == NAME && s["picture"] == had["picture"] && s["status"] == HAS_PICTURE,
        &(early, &s["name"], &s["status"]),
    );
    c.done();
}

#[test]
fn a_picture_that_cannot_be_read() {
    let mut c = testkit::checks();
    let k = kit("a load that fails");
    *k.stand.fault.lock().unwrap() = Some(("load", "a stand-in fault"));
    // (a load that fails at once has its message in the answer to its opening already)
    let opened = k.open("Large.bmp", &large(900));
    assert!(k.s.settled(LIMIT));
    let a = k.go("trace_state", json!({}));
    let said = [boxes(&opened), boxes(&a)].concat().join("|");
    let title = [&opened, &a].iter().find_map(|x| x["boxes"][0]["title"].as_str().map(str::to_owned));
    c.check(
        "tracer: a large picture whose load fails (in its thread): the message says so and names the app's log, the \
         tracer is empty and takes input, and the status line no longer says that it opens the picture",
        said.starts_with("Couldn't detect graph axes (a stand-in fault). Send the image and ")
            && said.ends_with("app.log to report this issue.")
            && title.as_deref() == Some("Trace")
            && a["state"]["picture"] == 0
            && busy(&a["state"]) == ("", ""),
        &said,
    );
    *k.stand.fault.lock().unwrap() = None;
    k.open("Before.bmp", sample());
    k.settle();
    *k.stand.fault.lock().unwrap() = Some(("open", "a fault outside"));
    let opened = k.open("Large.bmp", &large(900));
    assert!(k.s.settled(LIMIT));
    let a = k.go("trace_state", json!({}));
    let said = [boxes(&opened), boxes(&a)].concat();
    c.check(
        "tracer: an error outside Tracer.load in the thread of a load: one message, the picture before stays, the \
         tracer takes input",
        said == ["Couldn't open image (a fault outside)"]
            && a["state"]["name"] == "Before"
            && busy(&a["state"]) == ("", ""),
        &(&said, &a["state"]["name"]),
    );
    c.check(
        "tracer: each message box comes once",
        boxes(&k.go("trace_state", json!({}))).is_empty(),
        &"a box came twice",
    );
    c.done();
}

#[test]
fn the_same_picture_from_a_website_again() {
    let mut c = testkit::checks();
    let k = kit("the same picture again");
    let big = large(900);
    k.stand.reads.close();
    k.s.load(Source::Pixels(big.clone()), "", false, Entry::New(entry()), Unread::Say);
    k.stand.reads.arrived(1);
    let during = k.paste(&big);
    let mut s = k.state();
    // (the load of the same large picture ends while the read goes on)
    while s["busy"] == "load" {
        assert!(k.s.wait(s["rev"].as_u64().unwrap(), LIMIT));
        s = k.state();
    }
    c.check(
        "website flow: the same picture again while its automatic read operates says that the tracer has it and that \
         the read continues, and with no read, only that the tracer has it (\"The tracer has this picture.\" showed \
         until the end of the read)",
        busy(&during["state"]).0 == "load" && busy(&s) == ("read", &format!("{HAS_PICTURE} · {READING}")),
        &(&during["state"]["status"], &s["status"]),
    );
    k.stand.reads.open();
    k.settle();
    // (the tracer's own crop is the read's now; the mark is the whole picture's)
    let had = k.state();
    k.paste(&big);
    let s = k.settle();
    c.check(
        "tracer: the same large picture from a website again: the tracer keeps its result and says so",
        s["name"] == NAME
            && s["status"] == HAS_PICTURE
            && s["picture"] == had["picture"]
            && s["tab"] == 2
            && k.stand.calls.lock().unwrap().len() == 1,
        &(&s["name"], &s["status"]),
    );
    c.done();
}

#[test]
fn a_read_that_ends_during_a_load() {
    let mut c = testkit::checks();
    let k = kit("a read that ends during a load");
    let during = |k: &Kit| {
        k.stand.reads.close();
        k.website(entry());
        k.stand.reads.arrived(1);
        k.stand.loads.close();
        k.open("Large.bmp", &large(900));
        k.stand.loads.arrived(1);
        let before = k.state();
        k.stand.reads.open();
        // (the read's answer is kept, which changes the session)
        assert!(k.s.wait(before["rev"].as_u64().unwrap(), LIMIT));
        k.state()
    };
    let s = during(&k);
    c.check(
        "tracer: an automatic read that ends while a large picture loads: nothing of it goes into the tracer during \
         the load",
        busy(&s) == ("load", LOADING) && traced_curves(&s) == 0 && s["tab"] == 0,
        &(&s["status"], &s["curves"]),
    );
    k.stand.loads.open();
    let s = k.settle();
    c.check(
        "tracer: after the load, the new picture is in the tracer and the read of the picture before is dropped",
        s["name"] == "Large" && traced_curves(&s) == 0 && busy(&s) == ("", ""),
        &(&s["name"], &s["curves"]),
    );
    during(&k);
    // (the fault comes after the gate)
    *k.stand.fault.lock().unwrap() = Some(("load", "a stand-in fault"));
    k.stand.loads.open();
    let s = k.settle();
    *k.stand.fault.lock().unwrap() = None;
    c.check(
        "tracer: a picture whose axes stop the reader leaves the tracer empty, and the read of the picture before is \
         dropped",
        s["picture"] == 0 && traced_curves(&s) == 0,
        &(&s["name"], &s["curves"]),
    );
    // (a picture that can't be opened at all: the one before stays)
    k.go("trace_state", json!({}));
    k.stand.reads.close();
    k.website(entry());
    k.stand.reads.arrived(1);
    let mut cut = bmp(&large(900));
    cut.truncate(100);
    k.stand.loads.close();
    let path = k.file("Cut.bmp", &cut);
    k.go("trace_load", json!({ "from": "file", "path": path }));
    k.stand.loads.open();
    k.stand.reads.open();
    let s = k.settle();
    c.check(
        "tracer: when the load fails, the picture before stays and its read goes in after the load",
        s["name"] == NAME && s["tab"] == 2 && traced_curves(&s) == 1,
        &(&s["name"], &s["tab"]),
    );
    during(&k);
    let no = k.go("trace_remove_image", json!({ "yes": false }));
    k.stand.loads.open();
    c.check(
        "tracer: Remove image with No during a load: the load is dropped, the picture from the website stays, and its \
         read that ended during the load goes in (3 Save)",
        no["state"]["name"] == NAME && no["state"]["tab"] == 2 && traced_curves(&no["state"]) == 1,
        &(&no["state"]["name"], &no["state"]["tab"]),
    );
    c.done();
}

#[test]
fn the_question_of_remove_image() {
    let mut c = testkit::checks();
    let k = kit("the question of Remove image");
    k.sample();
    k.go("trace_auto", json!({}));
    let asked = k.go("trace_remove_image", json!({}));
    c.check(
        "tracer: Remove image with a traced curve asks “Remove this image and its traced curves?”",
        asked["ask"]["words"] == "Remove this image and its traced curves?"
            && asked["ask"]["title"] == "Remove image"
            && asked["state"]["picture"] != 0
            && asked["state"]["status"] == "",
        &asked["ask"],
    );
    k.go("trace_line", json!({ "line": "x1", "at": 130.0, "zoom": 1.0, "end": true }));
    let worked = k.s.held();
    let removed = k.remove();
    let fresh = kit("a new tracer").state();
    // (a picture with no curve is changed only by a value or a line)
    k.open("Again.bmp", &sized(sample(), 1000, 700));
    k.settle();
    let axis_values = ["d1", "d2", "f1", "f2", "name"].iter().all(|v| removed["values"][*v] == "");
    c.check(
        "tracer: Remove image sets the typed values and the moved lines back",
        worked.is_some() && axis_values && removed["lines"] == fresh["lines"] && k.s.held().is_none(),
        &(&removed["values"], &removed["lines"], &fresh["lines"], k.s.held()),
    );
    c.done();
}

const REPLACE: &str = "Replace this image and its traced curves?";

/// The words of the question of an answer ("": none).
fn asked(a: &J) -> &str {
    a["ask"]["words"].as_str().unwrap_or_default()
}

/// A piece drawn on the selected curve.
fn draw(k: &Kit) {
    k.go("trace_tool", json!({ "tool": "draw", "points": [[300, 300], [340, 310]], "start": true }));
}

#[test]
fn a_new_picture_asks_before_it_replaces_traced_curves() {
    let mut c = testkit::checks();
    let k = kit("a picture over traced curves");
    let other = sized(sample(), 900, 600);
    k.sample();
    let nothing = k.paste(&sized(sample(), 1000, 700));
    k.remove();
    k.sample();
    k.go("trace_auto", json!({}));
    let before = k.state();
    let path = k.file("Other.bmp", &bmp(&other));
    let file = json!({ "from": "file", "path": path });
    let mut asks = vec![k.paste(&other), k.go("trace_load", file.clone())];
    asks.push(k.go("trace_load", json!({ "from": "drop", "path": path })));
    let away = k.go("trace_load", json!({ "from": "files", "away": true }));
    let same = asks.iter().chain([&away]).all(|a| {
        let s = &a["state"];
        s["picture"] == before["picture"] && traced_curves(s) == 1 && s["status"] == ""
    });
    c.check(
        "tracer: a picture opened, dropped or pasted over a traced curve that you neither added nor saved asks first, \
         and nothing changes until the answer (one paste took it, with no Undo)",
        nothing["ask"].is_null()
            && asks.iter().all(|a| asked(a) == REPLACE && a["ask"]["title"] == "Replace image")
            && same,
        &(&nothing["ask"], asks.iter().map(asked).collect::<Vec<_>>(), same),
    );
    c.check(
        "tracer: from Make an EQ, the question names the tracer",
        asked(&away) == "Replace the image and traced curves in the tracer?",
        &away["ask"],
    );
    let junk = k.file("Not a picture.png", b"junk");
    let unread = k.go("trace_load", json!({ "from": "drop", "path": junk }));
    c.check(
        "tracer: a file that is no picture replaces nothing, so it says only that it can't be read",
        unread["ask"].is_null() && boxes(&unread).concat().starts_with("Can't read this image file"),
        &(&unread["ask"], boxes(&unread)),
    );
    let mut yes = file;
    yes["yes"] = json!(true);
    let replaced = k.go("trace_load", yes)["state"].take();
    c.check(
        "tracer: after Yes the new picture is in the tracer, with no curve",
        replaced["name"] == "Other" && traced_curves(&replaced) == 0,
        &(&replaced["name"], &replaced["curves"]),
    );
    c.done();
}

#[test]
fn curves_that_are_safe_in_a_file_ask_nothing() {
    let mut c = testkit::checks();
    let k = kit("curves added or saved");
    // (a picture that asks nothing would be loaded: only the question is wanted, so a cut one, with a good header)
    let mut cut = bmp(&sized(sample(), 900, 600));
    cut.truncate(100);
    let cut = k.file("Cut.bmp", &cut);
    let asks = || asked(&k.go("trace_load", json!({ "from": "drop", "path": cut }))) == REPLACE;
    let edit = |action: &str| k.go("trace_edit", json!({ "action": action }));
    k.sample();
    k.go("trace_auto", json!({}));
    k.go("trace_auto", json!({}));
    let traced = asks();
    let added = k.go("trace_add", json!({}))["added"].clone();
    let mut after_add = vec![asks()];
    k.go("trace_curve", json!({ "action": "select", "index": 0 }));
    after_add.push(asks());
    draw(&k);
    let drawn = asks();
    edit("undo");
    after_add.push(asks());
    c.check(
        "tracer: curves added are safe: a new picture asks nothing, also after another curve is selected; changed after \
         the add it asks, and not once Undo has the added curve back",
        traced && added == true && drawn && after_add == [false; 3],
        &(traced, &added, drawn, &after_add),
    );
    let (d1, f2) = (k.state()["values"]["d1"].clone(), k.state()["values"]["f2"].clone());
    let arrow = |to: &str| k.go("trace_line", json!({ "line": "y2", "arrow": to, "zoom": 1.0 }));
    let mut corrected = Vec::new();
    let mut back = Vec::new();
    for (what, wrong, right) in [("d1", "77", &d1), ("f2", "15000", &f2)] {
        k.set(what, json!(wrong));
        corrected.push(asks());
        k.set(what, right.clone());
        back.push(asks());
    }
    arrow("down");
    corrected.push(asks());
    arrow("up");
    back.push(asks());
    c.check(
        "tracer: an axis value or line corrected after the add makes a new picture ask, as the file has the old scale; put \
         back, it asks nothing",
        corrected == [true; 3] && back == [false; 3],
        &(&corrected, &back),
    );
    // (the selected curve alone goes into a target)
    edit("smooth");
    k.set("shows", json!("target"));
    let one = k.go("trace_add", json!({}))["added"].clone();
    k.go("trace_curve", json!({ "action": "select", "index": 1 }));
    edit("smooth");
    let other_left = asks();
    k.go("trace_add", json!({}));
    let both = asks();
    c.check(
        "tracer: Add as target saves the selected curve only, so a new picture still asks about the other one",
        one == true && other_left && !both,
        &(&one, other_left, both),
    );
    draw(&k);
    let folder = k.folder("txt");
    let before = asks();
    k.go("trace_save_txt", json!({ "folder": folder.to_string_lossy() }));
    let saved = asks();
    c.check("tracer: curves saved with Save .txt are safe too", before && !saved, &(before, saved));
    k.remove();
    k.traced(Reads::Good { target: true });
    let untouched = asks();
    draw(&k);
    let touched = asks();
    k.set("shows", json!("measurement"));
    k.go("trace_add", json!({}));
    let line_left = asks();
    c.check(
        "tracer: the automatic read's own curves ask nothing until you change one; its target line alone never does",
        !untouched && touched && !line_left,
        &(untouched, touched, line_left),
    );
    c.done();
}

#[test]
fn the_line_of_words_after_another_step() {
    let mut c = testkit::checks();
    let k = kit("the words of the step before");
    let status = |a: J| a["state"]["status"].as_str().unwrap().to_owned();
    k.sample();
    let traced = status(k.go("trace_auto", json!({})));
    let same_tab = status(k.set("tab", json!(0)));
    let other_tab = status(k.set("tab", json!(2)));
    k.set("tab", json!(1));
    let mut after = Vec::new();
    for action in ["undo", "redo", "smooth"] {
        k.go("trace_auto", json!({}));
        after.push(status(k.go("trace_edit", json!({ "action": action }))));
    }
    let cleared = status(k.go("trace_edit", json!({ "action": "clear" })));
    after.push(status(k.go("trace_edit", json!({ "action": "undo" }))));
    k.go("trace_auto", json!({}));
    draw(&k);
    after.push(status(k.go("trace_state", json!({}))));
    k.go("trace_auto", json!({}));
    after.push(status(k.go("trace_tool", json!({ "tool": "erase", "points": [[300, 200], [320, 400]] }))));
    c.check(
        "tracer: the words of a step go with the next one: Undo, Redo, Smooth, Draw, Erase and another tab empty the \
         line (“Curve cleared” stayed after Undo had the curve back)",
        traced.starts_with("Traced ")
            && same_tab == traced
            && other_tab.is_empty()
            && cleared == "Curve cleared"
            && after.iter().all(String::is_empty),
        &(&traced, &same_tab, &other_tab, &cleared, &after),
    );
    // (the click on the tab takes the focus from the box first)
    let left = status(k.go("trace_set", json!({ "what": "d1", "value": "500", "left": true })));
    let clicked = status(k.set("tab", json!(0)));
    let later = status(k.set("tab", json!(1)));
    c.check(
        "tracer: “Adjusted to …” stays when the click that left the box is on another tab",
        left.starts_with("Adjusted to 194") && clicked == left && later.is_empty(),
        &(&left, &clicked, &later),
    );
    let removed = k.remove()["status"].clone();
    let after_remove = status(k.set("tab", json!(2)));
    c.check(
        "tracer: “Image removed” goes with another tab too",
        removed == "Image removed" && after_remove.is_empty(),
        &(&removed, &after_remove),
    );
    let poor = k.traced(Reads::Poor("trace_curve", "The reason of this check"));
    let tabs = [0, 2].map(|t| status(k.set("tab", json!(t))));
    c.check(
        "tracer: the words of a failed read, which say what to do, stay on each tab",
        poor["status"].as_str().unwrap().starts_with(AUTO_FAILED) && tabs.iter().all(|t| *t == poor["status"]),
        &(&poor["status"], &tabs),
    );
    c.done();
}

#[test]
fn the_words_of_a_load_that_is_dropped() {
    let mut c = testkit::checks();
    let k = kit("words of a dropped load");
    let drop_with_no = |k: &Kit| {
        k.stand.loads.close();
        // (yes to the question about the traced curves)
        let path = k.file("Large.bmp", &bmp(&large(900)));
        k.go("trace_load", json!({ "from": "file", "path": path, "yes": true }));
        k.stand.loads.arrived(1);
        k.go("trace_remove_image", json!({}));
        let s = k.go("trace_remove_image", json!({ "yes": false }))["state"].take();
        k.stand.loads.open();
        s
    };
    // (a poor read's words are no step's message: they tell what to do)
    let poor = k.traced(Reads::Poor("trace_curve", "The reason of this check"));
    let s = drop_with_no(&k);
    c.check(
        "tracer: Remove image and No during the load of a large picture writes the words of before the load again \
         (\"Click a curve to follow it.\" replaced the instruction of the read)",
        s["status"] == poor["status"] && poor["status"].as_str().unwrap().starts_with(AUTO_FAILED),
        &(&poor["status"], &s["status"]),
    );
    k.remove();
    k.sample();
    let step = k.go("trace_auto", json!({}))["state"]["status"].clone();
    let s = drop_with_no(&k);
    c.check(
        "tracer: Remove image and No during the load of a large picture leaves the status line empty, not a message \
         about a step before the load (\"New curve …\" came back)",
        step != "" && s["status"] == "",
        &(&step, &s["status"]),
    );
    c.done();
}

#[test]
fn messages_during_a_wait() {
    let mut c = testkit::checks();
    let k = kit("messages during a wait");
    k.sample();
    let mut tools = Vec::new();
    for tool in ["draw", "erase", "pan", "trace"] {
        k.go("trace_auto", json!({}));
        tools.push(k.go("trace_tool", json!({ "tool": tool }))["state"]["status"].clone());
    }
    k.remove();
    k.t.clipboard.copy_text("no picture");
    k.stand.reads.close();
    k.website(entry());
    k.stand.reads.arrived(1);
    let nothing = k.go("trace_load", json!({ "from": "clipboard" }))["state"].take();
    let same = k.paste(&pixels(&graph().0))["state"].take();
    c.check(
        "trace: a tool selected leaves the message line empty; a message during the automatic read ends with \
         “Analyzing graph…”, after “ · ” or after the message's period",
        tools.iter().all(|t| t == "")
            && nothing["status"] == format!("{NO_CLIPBOARD} {READING}")
            && same["status"] == format!("Image loaded · {READING}"),
        &(&tools, &nothing["status"], &same["status"]),
    );
    let junk = k.file("Not a picture.png", b"junk");
    let a = k.go("trace_load", json!({ "from": "drop", "path": junk }));
    let read_words = a["state"]["status"].clone();
    k.stand.loads.close();
    k.open("Large.bmp", &large(900));
    k.t.clipboard.copy_text("no picture");
    let load_message = k.go("trace_load", json!({ "from": "clipboard" }))["state"]["status"].clone();
    let b = k.go("trace_load", json!({ "from": "drop", "path": junk }));
    c.check(
        "tracer: a message during the load of a large picture or during the automatic read says that the load or the \
         read continues (\"There is no picture on the clipboard. …\" showed alone until the end)",
        load_message == format!("{NO_CLIPBOARD} {LOADING}"),
        &load_message,
    );
    c.check(
        "tracer: behind the message box of a file that is not a picture, during a load or a read, the status line \
         shows the words of the load or of the read, not a message about a step (\"There is no picture on the \
         clipboard. …\" showed next to the box)",
        read_words == READING
            && boxes(&a).concat().starts_with("Can't read this image file")
            && b["state"]["status"] == LOADING
            && boxes(&b).len() == 1,
        &(&read_words, &b["state"]["status"], boxes(&b)),
    );
    k.stand.loads.open();
    k.stand.reads.open();
    k.settle();
    k.t.clipboard.copy_text("no picture");
    let message = k.go("trace_load", json!({ "from": "clipboard" }))["state"]["status"].clone();
    let a = k.go("trace_load", json!({ "from": "drop", "path": junk }));
    c.check(
        "tracer: behind each message box, the status line is empty, not a message about a step that ended; other words \
         stay (\"There is no picture on the clipboard. …\" showed behind \"The app cannot read this file as a picture \
         (…).\")",
        message == NO_CLIPBOARD && a["state"]["status"] == "",
        &(&message, &a["state"]["status"]),
    );
    k.t.clipboard.copy_text("no picture");
    k.go("trace_load", json!({ "from": "clipboard" }));
    let add = k.go("trace_add", json!({}));
    c.check(
        "tracer: an error of the curves and the gaps after an add or a save open no message box (a bubble at the \
         button), and the status line keeps its message",
        add["state"]["status"] == NO_CLIPBOARD && boxes(&add).is_empty() && add["bubble"].is_string(),
        &(&add["bubble"], &add["state"]["status"]),
    );
    c.done();
}

#[test]
fn keys_show_their_tab() {
    let mut c = testkit::checks();
    let k = kit("keys show their tab");
    let empty = k.go("trace_edit", json!({ "action": "undo", "key": true }))["state"]["tab"].clone();
    let empty_tool = k.go("trace_tool", json!({ "tool": "draw", "key": true }))["state"]["tab"].clone();
    k.sample();
    let tab = |a: J| a["state"]["tab"].clone();
    k.set("tab", json!(2));
    let undo = tab(k.go("trace_edit", json!({ "action": "undo", "key": true })));
    k.set("tab", json!(2));
    let redo = tab(k.go("trace_edit", json!({ "action": "redo", "key": true })));
    let before = k.state()["lines"]["y1"]["at"].as_f64().unwrap();
    let arrow = k.go("trace_line", json!({ "line": "y1", "arrow": "down", "zoom": 1.0 }));
    k.set("tab", json!(2));
    let other_way = k.go("trace_line", json!({ "line": "y1", "arrow": "left", "zoom": 1.0 }));
    c.check(
        "trace: a key shows the tab of what it changes (Ctrl+Z, Ctrl+Y: 2 Trace; an arrow on a selected line: 1 Axes); \
         F, the picture's own key, keeps the tab",
        (undo, redo, tab(arrow.clone()), tab(other_way)) == (json!(1), json!(1), json!(0), json!(2))
            && arrow["state"]["lines"]["y1"]["at"].as_f64().unwrap() > before
            && (empty, empty_tool) == (json!(0), json!(0)),
        &(before, &arrow["state"]["lines"]),
    );
    c.done();
}

#[test]
fn find_axes_again() {
    let mut c = testkit::checks();
    let k = kit("find axes again");
    let empty = k.go("trace_detect", json!({}));
    let read_none = k.stand.thread_of("labels").is_empty();
    k.sample();
    let first = k.state();
    let typed = |s: &J| s["values"].clone();
    let places = |s: &J| ["y1", "y2", "x1", "x2"].map(|l| s["lines"][l]["at"].clone());
    k.set("f1", json!("50"));
    k.set("d1", json!("93"));
    for (line, at) in [("y1", 300.0), ("x1", 400.0)] {
        k.go("trace_line", json!({ "line": line, "at": at, "zoom": 1.0, "end": true }));
    }
    let changed = k.state();
    let reads = k.stand.thread_of("labels").len();
    k.stand.labels.close();
    let again = k.go("trace_detect", json!({}));
    k.stand.labels.arrived(1);
    k.stand.labels.open();
    let after = k.settle();
    c.check(
        "tracer: Find axes again puts the red and blue lines on the grid again, the typed values go (the frequencies are \
         the grid's), then the labels are read (TR-513)",
        places(&changed) != places(&first)
            && typed(&changed)["f1"] == "50"
            && typed(&changed)["d1"] == "93"
            && places(&again["state"]) == places(&first)
            && ["d1", "d2"].iter().all(|v| typed(&after)[*v] == "")
            && (&typed(&after)["f1"], &typed(&after)["f2"]) == (&json!("20"), &json!("20000"))
            && again["state"]["reading_labels"] == true
            && after["reading_labels"] == false
            && k.stand.thread_of("labels").len() == reads + 1,
        &(places(&first), places(&changed), places(&again["state"]), typed(&after)),
    );
    c.check(
        "tracer: Find axes again with no picture does nothing and says nothing (TR-513)",
        read_none && boxes(&empty).is_empty() && empty["state"]["picture"] == 0 && empty["state"]["busy"] == "",
        &(boxes(&empty), &empty["state"]["picture"]),
    );
    c.done();
}

#[test]
fn the_values_of_before() {
    let mut c = testkit::checks();
    let k = kit("default values");
    k.sample();
    k.set("fmax", json!("15000"));
    let changed = k.state();
    let auto = k.set("default", json!("all"))["state"].take();
    let yours = |s: &J, t: &str| s["tags"][t]["yours"] == true;
    c.check(
        "tracer: with only the “to” box of the range set by hand, its tag says “custom ↺” and the “from” box shows its \
         “default”; with both default, one “default” whose tooltip says how the range was set (no list About these \
         settings); Revert to defaults is then off",
        {
            let t = &changed["tags"];
            yours(&changed, "fmax")
                && !yours(&changed, "fmin")
                && t["fmin"]["shown"] == true
                && t["fmax"]["tip"] == "Click to revert to default"
                && changed["revert"] == true
        } && auto["tags"]["fmin"]["shown"] == false
            && auto["revert"] == false
            && auto["tags"]["fmax"]["tip"].as_str().unwrap().starts_with("Save "),
        &(&changed["tags"], &auto["tags"]),
    );
    let auto = auto["values"].clone();
    let mut seen = Vec::new();
    for (what, other) in [("tol", json!(100)), ("dashed", json!(auto["dashed"] == false)), ("fmax", json!("9000"))] {
        let custom = yours(&k.set(what, other)["state"], what);
        let back = k.set(what, auto[what].clone())["state"].take();
        seen.push((what, custom, yours(&back, what), back["tags"][what]["yours"].clone()));
    }
    c.check(
        "tracer: color tolerance, dashed or dotted line and the range's “to” say “custom ↺” when changed, and “default” \
         again when set back to the default value",
        seen.iter().all(|(_, custom, back, _)| *custom && !*back),
        &seen,
    );
    k.remove();
    let s = k.set("tol", auto["tol"].clone())["state"].take();
    c.check(
        "tracer: Remove image takes the picture's default values with it: its colour tolerance set with no picture is \
         your value",
        yours(&s, "tol"),
        &(&s["values"], &s["tags"]),
    );
    let bad = k.set("d1", json!("abc"));
    let good = k.set("d1", json!("90"));
    c.check(
        "tracer: a value box says its problem in its tooltip while its value is bad, and has its own tooltip again once \
         the value is good: typed, or put in by the app",
        bad["bad"] == "Enter a number" && good["bad"].is_null(),
        &(&bad["bad"], &good["bad"]),
    );
    c.done();
}

#[test]
fn a_new_picture_clears_the_changes_of_3_save() {
    let mut c = testkit::checks();
    let k = kit("changes of 3 Save");
    k.open("Mine.bmp", sample());
    k.settle();
    k.set("name", json!("My name"));
    let changed = k.s.held();
    k.open("Next.bmp", &sized(sample(), 900, 600));
    k.settle();
    c.check(
        "tracer: a changed Name box is the user's work, and a new picture (no Remove image) clears it",
        changed.is_some() && k.s.held().is_none() && k.state()["values"]["name"] == "Next",
        &(changed, k.s.held()),
    );
    c.done();
}

#[test]
fn the_guides_sample_graph() {
    let mut c = testkit::checks();
    let k = kit("the Guide");
    let shipped = testkit::project().join("rust/tracer/tests/fixtures/sample-sample.png");
    c.check(
        "tracer: the Guide's sample graph is the picture that the Python app drew",
        std::fs::read(shipped).unwrap() == SAMPLE,
        &SAMPLE.len(),
    );
    // (with no picture: the sample opens, and all is as before after it)
    k.set("tol", json!(60));
    k.set("shows", json!("target"));
    k.set("tab", json!(2));
    let before = k.state();
    let sample = guides_sample(&k);
    let traced = k.go("trace_sample", json!({}))["state"].take();
    let again = k.go("trace_sample", json!({}))["state"].take();
    let held = k.s.held();
    let after = k.go("trace_put_back", json!({}))["state"].take();
    c.check(
        "trace: the tracer's Guide shows a step's tab, and the tab that you had comes back when it closes (with your \
         picture, and on the sample graph)",
        sample["name"] == "Sample graph" && sample["tab"] == 0 && after["tab"] == 2,
        &(&sample["name"], &after["name"], &after["values"]),
    );
    c.check(
        "tracer: the Guide's sample graph has its two curves traced, once, with no message, and they are no work of \
         yours that a picture from a website would replace",
        traced_curves(&traced) == 2
            && traced["status"] == ""
            && as_shown(&again) == as_shown(&traced)
            && held.is_none(),
        &(traced_curves(&traced), &traced["status"], held),
    );
    c.check(
        "tracer: the Guide's end leaves all that the window shows as it was before its sample graph: values, tags, \
         “The graph shows”, tab, no picture and no curve",
        as_shown(&after) == as_shown(&before) && k.s.held().is_none(),
        &(as_shown(&before), as_shown(&after)),
    );
    // (your picture opened while the Guide shows stays)
    guides_sample(&k);
    k.open("Mine.bmp", &sized(&crate::kit::sample().clone(), 900, 600));
    let mine = k.settle();
    let not = k.go("trace_sample", json!({}))["state"].take();
    let after = k.go("trace_put_back", json!({}))["state"].take();
    c.check(
        "tracer: a picture opened on the sample graph stays when the Guide closes",
        after["name"] == "Mine" && after["tab"] == 2,
        &after["name"],
    );
    // (and none of yours is replaced by the sample, nor traced for the Guide)
    k.go("trace_keep", json!({}));
    let kept = k.go("trace_sample", json!({}))["state"].take();
    c.check(
        "tracer: the Guide's sample graph never replaces a picture of yours, and the Guide traces nothing on yours",
        as_shown(&not) == as_shown(&mine) && as_shown(&kept) == as_shown(&after) && traced_curves(&kept) == 0,
        &(&kept["name"], traced_curves(&kept)),
    );
    c.done();
}

/// The Guide starts with no picture: what the page asks for, and the sample graph with its labels read.
fn guides_sample(k: &Kit) -> J {
    k.go("trace_keep", json!({}));
    k.go("trace_sample", json!({}));
    k.settle()
}

/// The window without the numbers that only rise.
fn as_shown(state: &J) -> J {
    let mut s = state.clone();
    for k in ["rev", "traces_rev"] {
        s[k].take();
    }
    s
}

#[test]
fn the_guide_went_with_its_window() {
    let mut c = testkit::checks();
    let k = kit("the Guide's window closed");
    k.open_window();
    k.set("tol", json!(60));
    k.set("tab", json!(1));
    let before = k.state();
    guides_sample(&k);
    k.go("trace_sample", json!({}));
    k.close_window();
    let held = k.s.held();
    let closed = k.state();
    // (a last call of the page that comes late)
    k.go("trace_sample", json!({}));
    let opened = k.open_window();
    c.check(
        "tracer: the window closed in the middle of the Guide: the sample graph is gone at once, and the window opens \
         again as it was before the Guide",
        held.is_none() && as_shown(&closed) == as_shown(&before) && as_shown(&opened) == as_shown(&before),
        &(&closed["name"], &opened["name"], &opened["values"]),
    );
    guides_sample(&k);
    let again = k.open_window();
    c.check(
        "tracer: a page made again in the middle of the Guide shows the tracer as it was before the Guide",
        as_shown(&again) == as_shown(&before),
        &(&again["name"], &again["tab"]),
    );
    c.done();
}

#[test]
fn your_picture_comes_as_the_guides_sample_opens() {
    let mut c = testkit::checks();
    let k = kit("the Guide's sample and yours");
    let mine = k.file("Mine.bmp", &crate::kit::bmp(&sized(crate::kit::sample(), 900, 600)));
    k.go("trace_keep", json!({}));
    k.stand.loads.close();
    std::thread::scope(|s| {
        s.spawn(|| k.go("trace_sample", json!({})));
        k.stand.loads.arrived(1);
        s.spawn(|| k.go("trace_load", json!({ "from": "file", "path": mine })));
        k.stand.loads.arrived(2);
        k.stand.loads.open();
    });
    let now = k.settle();
    let after = k.go("trace_put_back", json!({}))["state"].take();
    c.check(
        "tracer: a picture of yours that comes while the Guide's sample graph opens is the one that stays",
        now["name"] == "Mine" && after["name"] == "Mine",
        &(&now["name"], &after["name"]),
    );
    c.done();
}
