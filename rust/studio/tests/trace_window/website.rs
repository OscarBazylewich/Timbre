//! A website's picture: its automatic read, the entry it keeps or loses, the user's work that a new Use would
//! replace, and the adds with the website's name (test_picture_wait.py's tests of the tracer).

use serde_json::{Value as J, json};
use studio::tracer_session::{Held, one_line};

use crate::kit::*;

const NOT_GRAPH: &str = "Copy a new graph image and paste it here (Ctrl+V).";
const REASON: &str = "The reason of this check";
const NB: &str = "\u{a0}";

fn status(s: &J) -> &str {
    s["status"].as_str().unwrap()
}

fn note(s: &J) -> &str {
    s["save"]["note"].as_str().unwrap()
}

/// Whether the picture in the tracer has the website's entry.
fn has_entry(k: &Kit) -> bool {
    k.s.entry_name().is_some()
}

fn one_pixel_changed() -> tracer::Rgb {
    let mut rgb = pixels(&graph().0);
    let at = (5 * rgb.width + 5) * 3;
    rgb.data[at] = 255 - rgb.data[at];
    rgb
}

#[test]
fn the_automatic_read_goes_into_the_window() {
    let mut c = testkit::checks();
    let k = kit("the automatic read");
    k.stand.reads.close();
    k.website(entry());
    k.stand.reads.arrived(1);
    let during = k.state();
    let keys = [
        k.go("trace_auto", json!({ "key": true })),
        k.go("trace_curve", json!({ "action": "remove", "index": 0 })),
        k.go("trace_edit", json!({ "action": "smooth", "key": true })),
    ];
    let unchanged =
        keys.iter().all(|a| ["curves", "tab", "undo", "busy", "picture"].iter().all(|p| a["state"][*p] == during[*p]));
    k.stand.reads.open();
    let s = k.settle();
    c.check(
        "website flow: while the automatic read runs, the status line says so, and the stage and the side panel do not \
         accept input",
        during["busy"] == "read" && status(&during) == READING && unchanged,
        &(&during["busy"], &during["status"]),
    );
    c.check(
        "website flow: after the automatic read, the stage and the side panel accept input again",
        s["busy"] == "",
        &s["busy"],
    );
    c.check(
        "website flow: all checks OK, the tracer shows 3 Save and its note names the entry and the website",
        s["tab"] == 2
            && s["name"] == NAME
            && status(&s).is_empty()
            && note(&s).starts_with(&format!("Traced graph for “Truthear Gate” from “{SITE}”.")),
        &(&s["tab"], note(&s)),
    );
    c.check("website flow: no target line, the button is not shown", s["save"]["target_line"].is_null(), &s["save"]);
    let picture = pixels(&graph().0);
    let read = &graph().1.tracer;
    {
        let calls = k.stand.calls.lock().unwrap();
        c.check(
            "website flow: the automatic read gets the picture's pixels, the entry's name with its tag and Windows' \
             text reader",
            calls.len() == 1 && calls[0].size == (picture.width, picture.height) && calls[0].name == NAME,
            &calls.iter().map(|c| (c.size, c.name.clone(), c.jpeg)).collect::<Vec<_>>(),
        );
    }
    let bytes = k.s.picture(s["picture"].as_u64().unwrap()).unwrap();
    let old = k.s.picture(during["picture"].as_u64().unwrap());
    c.check(
        "website flow: the stage has the size of the tracer's picture (the crop of the automatic read)",
        s["width"] == read.width
            && s["height"] == read.height
            && s["picture"] != during["picture"]
            && bytes.len() == read.width * read.height * 4
            && bytes[..4]
                == [
                    read.px.as_ref().unwrap().data[0],
                    read.px.as_ref().unwrap().data[1],
                    read.px.as_ref().unwrap().data[2],
                    255,
                ]
            && old.is_none(),
        &(&s["width"], &s["height"], bytes.len()),
    );
    c.check(
        "website flow: the axis values show in the boxes after the read",
        s["values"]["d1"] == read.v.d1 && s["values"]["f1"] == read.v.f1 && !read.v.d1.is_empty(),
        &s["values"],
    );
    k.remove();
    let s = k.traced(Reads::Poor("axes_db_labels", REASON));
    c.check(
        "website flow: a check of the axes not OK, the tracer shows 1 Axes with the reason",
        s["tab"] == 0 && status(&s).contains(REASON),
        &(&s["tab"], status(&s)),
    );
    k.remove();
    let s = k.traced(Reads::Poor("trace_curve", REASON));
    c.check(
        "website flow: a check of the curve not OK, the tracer shows 2 Trace with the reason",
        s["tab"] == 1 && status(&s).contains(REASON),
        &(&s["tab"], status(&s)),
    );
    c.done();
}

#[test]
fn a_picture_that_is_no_graph_and_a_fault() {
    let mut c = testkit::checks();
    let k = kit("no graph");
    let s = k.traced(Reads::Poor("axes_plot", "No graph grid found"));
    let axis = s["axis_note"].as_str().unwrap();
    c.check(
        "website flow: a picture that is not a graph (axes_plot), the tracer shows 1 Axes with the reason and reads the \
         labels as for any picture",
        s["tab"] == 0 && status(&s).contains("No graph grid found") && k.stand.thread_of("labels") == ["tracer labels"],
        &(status(&s), k.stand.thread_of("labels")),
    );
    c.check(
        "website flow: for a picture that is not a graph, the words tell the user to copy a new picture and paste it \
         (not to correct a step), and 1 Axes has one message (the label read's)",
        status(&s).ends_with(NOT_GRAPH) && !axis.is_empty(),
        &(status(&s), axis),
    );
    c.check(
        "website flow: a white picture that is not a graph: the status line tells the user to copy a new picture, and \
         the note of 1 Axes does not repeat it",
        !axis.contains("Copy a new graph image") && !axis.contains("auto-trace"),
        &axis,
    );
    k.remove();
    let s = k.traced(Reads::Fault("index out of range: the len is 3"));
    c.check(
        "website flow: an error of the automatic read gives 1 Axes and today's label read, the entry's name stays",
        s["tab"] == 0 && s["name"] == NAME && k.stand.thread_of("labels").len() == 2 && s["busy"] == "",
        &(&s["tab"], &s["name"]),
    );
    c.check(
        "website flow: after an error of the read, no Python words on the screen, and the words name 1 Axes and 2 Trace",
        !status(&s).contains("index")
            && status(&s).contains(&format!("1{NB}Axes"))
            && status(&s).contains(&format!("2{NB}Trace")),
        &status(&s),
    );
    c.done();
}

#[test]
fn a_better_picture_keeps_the_entry() {
    let mut c = testkit::checks();
    let k = kit("a better picture");
    let poor = || k.traced(Reads::Poor("trace_curve", REASON));
    // (a picture dropped on the tracer; its file's name isn't the picture's)
    poor();
    let path = k.file("a drop.bmp", &bmp(&one_pixel_changed()));
    k.go("trace_load", json!({ "from": "drop", "path": path }));
    let s = k.settle();
    c.check(
        "website flow: a picture dropped on the tracer after a poor one keeps the entry",
        s["name"] == NAME && k.stand.calls.lock().unwrap().len() == 2,
        &s["name"],
    );
    k.remove();
    poor();
    k.t.clipboard.copy_picture(winsys::clipboard::Data::Bmp(bmp(&one_pixel_changed())), 0);
    let away = k.go("trace_load", json!({ "from": "files", "away": true }));
    let s = k.settle();
    c.check(
        "website flow: a picture pasted on the Make an EQ page after a poor read keeps the entry (as in the tracer)",
        s["name"] == NAME && away["boxes"] == json!([]),
        &s["name"],
    );
    k.remove();
    poor();
    let copied = k.file("from Explorer.bmp", &bmp(&one_pixel_changed()));
    k.t.clipboard.copy_files(&[&copied]);
    let in_tracer = k.go("trace_load", json!({ "from": "clipboard" }))["state"]["status"].clone();
    k.go("trace_load", json!({ "from": "files", "away": true }));
    let s = k.settle();
    c.check(
        "website flow: a picture file copied in File Explorer and pasted on the Make an EQ page after a poor read keeps \
         the entry",
        s["name"] == NAME && s["busy"] == "",
        &s["name"],
    );
    c.check(
        "tracer: Ctrl+V in the tracer takes a picture's data, not a copied file",
        in_tracer.as_str().unwrap().starts_with("No image on clipboard."),
        &in_tracer,
    );
    k.remove();
    k.traced(Reads::Good { target: false });
    k.t.clipboard.copy_files(&[&k.file("other graph.bmp", &bmp(&sized(sample(), 800, 500)))]);
    k.go("trace_load", json!({ "from": "files", "away": true }));
    let s = k.settle();
    c.check(
        "website flow: after a read that was OK, a picture file pasted on the Make an EQ page gets no entry",
        s["name"] == "other graph" && !has_entry(&k),
        &s["name"],
    );
    k.traced(Reads::Good { target: false });
    k.t.clipboard.copy_picture(winsys::clipboard::Data::Bmp(bmp(&sized(sample(), 800, 500))), 0);
    k.go("trace_load", json!({ "from": "files", "away": true }));
    let s = k.settle();
    c.check(
        "website flow: after a read that was OK, a picture pasted on the Make an EQ page gets no entry",
        s["name"] == "Image" && !has_entry(&k),
        &s["name"],
    );
    c.check(
        "website flow: a picture of yours after a traced one: 3 Save's note no longer names the website's graph",
        !note(&s).contains("Truthear"),
        &note(&s),
    );
    // (one, two and a held Ctrl+V after a picture that isn't a graph)
    for (label, times) in [
        ("website flow: one Ctrl+V after a picture that is not a graph keeps the entry", 1),
        ("website flow: two Ctrl+V 150 ms apart after a picture that is not a graph keep the entry", 2),
        ("website flow: a held Ctrl+V after a picture that is not a graph keeps the entry", 6),
    ] {
        k.remove();
        k.traced(Reads::Poor("axes_plot", "No graph grid found"));
        k.answers(Reads::Good { target: false });
        for _ in 0..times {
            k.paste(&one_pixel_changed());
        }
        let s = k.settle();
        c.check(label, s["name"] == NAME && s["tab"] == 2, &(&s["name"], &s["tab"]));
    }
    c.done();
}

#[test]
fn the_same_picture_again() {
    let mut c = testkit::checks();
    let k = kit("the same picture");
    let same = pixels(&graph().0);
    let had = k.traced(Reads::Good { target: false });
    let kept = |s: &J| {
        s["name"] == NAME && status(s) == "Image loaded" && s["picture"] == had["picture"] && traced_curves(s) == 1
    };
    k.paste(&same);
    let s = k.settle();
    c.check(
        "website flow: Ctrl+V with the picture that the tracer has from the website keeps the automatic result, the \
         entry and the name, and the status line says so",
        kept(&s) && has_entry(&k),
        &(&s["name"], status(&s)),
    );
    k.open_window();
    k.close_window();
    k.open_window();
    k.paste(&same);
    let s = k.settle();
    c.check(
        "website flow: after a close of the tracer, the same picture again keeps the automatic result, the entry and the \
         name",
        kept(&s) && has_entry(&k),
        &(&s["name"], status(&s)),
    );
    k.paste(&one_pixel_changed());
    let s = k.settle();
    c.check(
        "website flow: a different picture pasted after a read that was OK (the same size, one pixel different) is a \
         picture of yours, as before",
        s["name"] == "Image" && !has_entry(&k),
        &s["name"],
    );
    k.traced(Reads::Good { target: false });
    let added = k.go("trace_add", json!({}));
    k.paste(&same);
    let s = k.settle();
    c.check(
        "website flow: after Add as measurement, the same picture again is a picture of yours (no entry)",
        added["added"] == true && s["name"] == "Image" && !has_entry(&k),
        &(&added["boxes"], &s["name"]),
    );
    k.remove();
    k.traced(Reads::Poor("axes_db_labels", REASON));
    k.set("d1", json!("95"));
    let reads = k.stand.calls.lock().unwrap().len();
    k.paste(&same);
    let s = k.settle();
    c.check(
        "website flow: after a read that was not OK and a change of the user, the same picture again is not read again \
         and the change stays",
        s["values"]["d1"] == "95" && k.stand.calls.lock().unwrap().len() == reads && status(&s) == "Image loaded",
        &(&s["values"]["d1"], status(&s)),
    );
    c.done();
}

#[test]
fn a_new_picture_or_remove_image_during_the_read() {
    let mut c = testkit::checks();
    let k = kit("during the read");
    let begin = || {
        k.stand.reads.close();
        k.website(entry());
        k.stand.reads.arrived(1);
    };
    begin();
    let s = k.paste(&sized(sample(), 800, 500))["state"].take();
    c.check(
        "website flow: while the automatic read runs, the keys A, Delete and S change nothing, and Ctrl+V loads a new \
         picture",
        s["width"] == 800 && s["busy"] == "",
        &(&s["width"], &s["busy"]),
    );
    k.stand.reads.open();
    // (the dropped read's thread ends; a read after it goes in)
    k.stand.reads.gone();
    let s = k.settle();
    c.check(
        "website flow: a new picture during the automatic read: the old read does not replace it, its name is correct, \
         and the stage and the side panel accept input",
        s["width"] == 800 && s["name"] == "Image" && traced_curves(&s) == 0,
        &(&s["width"], &s["name"]),
    );
    begin();
    let removed = k.go("trace_remove_image", json!({}));
    k.stand.reads.open();
    k.stand.reads.gone();
    let s = k.settle();
    c.check(
        "website flow: Remove image during the automatic read: the picture does not come back, and the stage and the \
         side panel accept input",
        removed["ask"].is_null() && s["picture"] == 0 && s["busy"] == "" && s["curves"] == json!([]),
        &(&s["picture"], &s["curves"]),
    );
    c.done();
}

#[test]
fn the_entry_after_a_close_an_add_or_remove_image() {
    let mut c = testkit::checks();
    let k = kit("the entry after a close");
    k.traced(Reads::Good { target: false });
    let with = has_entry(&k);
    k.remove();
    let removed = has_entry(&k);
    // (the sample opens only with no picture)
    k.traced(Reads::Good { target: false });
    k.remove();
    k.go("trace_keep", json!({}));
    let guides = k.go("trace_sample", json!({}))["state"]["name"].take();
    c.check(
        "website flow: Remove image and the Guide's sample clear the entry",
        with && !removed && guides == "Sample graph" && !has_entry(&k),
        &(with, removed, guides),
    );
    k.go("trace_put_back", json!({}));
    // (closed while the read runs)
    k.stand.reads.close();
    k.open_window();
    k.website(entry());
    k.stand.reads.arrived(1);
    k.close_window();
    k.stand.reads.open();
    k.settle();
    c.check(
        "website flow: the tracer closed while the read runs: the read's own curves do not stop a new Use",
        k.s.held().is_none(),
        &k.s.held(),
    );
    k.open_window();
    k.close_window();
    c.check(
        "website flow: Use, the read OK, the tracer closed with ✕, Use on a different entry: the wait window opens",
        k.s.held().is_none(),
        &k.s.held(),
    );
    k.open_window();
    k.go("trace_add", json!({}));
    let file = format!("{NAME}.txt");
    let recorded = |k: &Kit, f: &str| k.t.studio.rigs.sources().get(f).cloned();
    c.check(
        "website flow: the tracer closed while the read runs, then opened: the add records the source",
        recorded(&k, &file).is_some(),
        &file,
    );
    k.set("name", json!("My own name"));
    k.go("trace_add", json!({}));
    let text = k.text("Measurements", "My own name.txt");
    c.check(
        "website flow: the tracer closed and opened again: Add as measurement still names the website and the link, and \
         records the source (the rig, also with a name that the user typed)",
        text.lines().next().unwrap().ends_with(&format!("(an image from {SITE}: {LINK})"))
            && recorded(&k, "My own name.txt").is_some(),
        &text.lines().next(),
    );
    k.go("trace_auto", json!({}));
    k.set("d1", json!("91"));
    let after_add = k.s.held();
    k.answers(Reads::Poor("trace_curve", REASON));
    k.website(entry());
    k.settle();
    k.open_window();
    k.close_window();
    k.open_window();
    k.paste(&sized(sample(), 800, 500));
    let s = k.settle();
    c.check(
        "website flow: after the close of the tracer, an unrelated picture pasted in it gets no entry (also after a poor \
         read)",
        s["name"] == "Image" && !has_entry(&k),
        &s["name"],
    );
    k.traced(Reads::Good { target: false });
    k.go("trace_add", json!({}));
    k.paste(&sized(sample(), 900, 600));
    let s = k.settle();
    k.go("trace_auto", json!({}));
    c.check(
        "website flow: after an add, a pasted picture gets no entry, and its new curves stop a new Use",
        s["name"] == "Image" && after_add.is_none() && k.s.held() == Some(Held::Curve),
        &(&s["name"], after_add, k.s.held()),
    );
    c.done();
}

#[test]
fn a_picture_of_yours_on_make_an_eq_after_a_close() {
    let mut c = testkit::checks();
    let k = kit("a picture of yours after a close");
    let mine = sized(sample(), 800, 500);
    let mut got = Vec::new();
    for from in ["files", "drop"] {
        k.traced(Reads::Poor("trace_curve", REASON));
        k.open_window();
        let reads = k.stand.calls.lock().unwrap().len();
        k.close_window();
        // (Make an EQ loads the picture first, then opens the tracer)
        if from == "files" {
            k.t.clipboard.copy_picture(winsys::clipboard::Data::Bmp(bmp(&mine)), 0);
            k.go("trace_load", json!({ "from": from, "away": true }));
        } else {
            let path = k.file("My own graph.bmp", &bmp(&mine));
            k.go("trace_load", json!({ "from": from, "path": path, "away": true }));
        }
        k.open_window();
        let s = k.settle();
        got.push((s["name"].clone(), k.s.entry_name(), k.stand.calls.lock().unwrap().len() - reads));
    }
    c.check(
        "website flow: after the close of the tracer, a picture of yours pasted or dropped on the Make an EQ page gets no \
         entry and no automatic read (also after a poor read)",
        got == [(json!("Image"), None, 0), (json!("My own graph"), None, 0)],
        &got,
    );
    c.done();
}

#[test]
fn the_users_work_stops_a_new_use() {
    let mut c = testkit::checks();
    let k = kit("the user's work");
    const ONE: &str = "The tracer has a curve you haven't added. Add it or click Remove image in the tracer, then \
                       select this entry again.";
    const SOME: &str = "The tracer has curves you haven't added. Add them or click Remove image in the tracer, then \
                        select this entry again.";
    const CHANGED: &str =
        "The tracer has an edited image. Click Remove image in the tracer, then select this entry again.";
    let good = || k.traced(Reads::Good { target: false });
    let held = || k.s.held().map(Held::words);
    good();
    let none = held();
    k.go("trace_curve", json!({ "action": "rename", "index": 0, "name": "Avg" }));
    let renamed = held();
    k.remove();
    good();
    c.check(
        "website flow: a read that was OK and no change is not the user's work; a rename is; Remove image clears the \
         rename and the close",
        none.is_none() && renamed == Some(ONE) && held().is_none(),
        &(none, renamed, held()),
    );
    k.go("trace_edit", json!({ "action": "smooth" }));
    let undone = k.go("trace_edit", json!({ "action": "undo" }))["state"].take();
    c.check(
        "website flow: smooth, then undo: the redo step is the user's work (the curve stops a new Use)",
        undone["undo"] == false && undone["redo"] == true && held() == Some(ONE),
        &(&undone["undo"], &undone["redo"], held()),
    );
    k.remove();
    k.traced(Reads::Poor("axes_db_labels", REASON));
    let unchanged = held();
    k.set("d1", json!("95"));
    c.check(
        "website flow: a failed read (axes_db_labels), a typed Top value, then Use: no wait window, the bubble for the \
         curve",
        unchanged.is_none() && held() == Some(ONE),
        &(unchanged, held()),
    );
    k.go("trace_curve", json!({ "action": "add" }));
    k.go("trace_auto", json!({}));
    let two = held();
    k.go("trace_add", json!({}));
    c.check(
        "website flow: with more than one curve, the bubble has the words for more than one curve",
        two == Some(SOME),
        &two,
    );
    c.check("website flow: after the add of the tracer's curves, the flow starts", held().is_none(), &held());
    // (each line, on a read that was OK)
    for (label, line, at) in [
        (
            "website flow: after a read that was OK, a moved line with a curve there: the curve is the user's work",
            "y1",
            3.0,
        ),
        ("website flow: the same for a moved Hz line (a blue line) after a second read that was OK", "x1", 3.0),
    ] {
        k.remove();
        let s = good();
        let to = s["lines"][line]["at"].as_f64().unwrap() + at;
        k.go("trace_line", json!({ "line": line, "at": to, "zoom": 1.0, "end": true }));
        c.check(label, held() == Some(ONE), &held());
    }
    // (no curve: the picture itself)
    k.remove();
    k.no_curve(true);
    good();
    let no_change = held();
    k.set("d1", json!("95"));
    let typed = held();
    k.remove();
    let s = good();
    let to = s["lines"]["y1"]["at"].as_f64().unwrap() + 3.0;
    k.go("trace_line", json!({ "line": "y1", "at": to, "zoom": 1.0, "end": true }));
    c.check(
        "website flow: no curve, but a typed value or a moved line: Use stops with words for a changed picture",
        no_change.is_none() && typed == Some(CHANGED) && held() == Some(CHANGED),
        &(no_change, typed, held()),
    );
    k.no_curve(false);
    k.remove();
    let mine = || {
        k.open("Mine.bmp", &sized(sample(), 900, 600));
        k.settle()
    };
    mine();
    let as_opened = held();
    k.set("d1", json!("90"));
    c.check(
        "website flow: a picture of the user (no entry) with a typed axis value and no curve: a changed picture (a new \
         Use stops for it)",
        as_opened.is_none() && held() == Some(CHANGED),
        &(as_opened, held()),
    );
    k.remove();
    mine();
    k.set("default", json!("all"));
    c.check(
        "website flow: a picture of the user with no change (the automatic settings set its values): not the user's \
         work, and Use replaces it",
        held().is_none(),
        &held(),
    );
    // (3 Save's values: each changed, then back to what it was)
    let changes =
        [("name", json!("My name")), ("shows", json!("target_difference")), ("ppo", json!(12)), ("fmin", json!("30"))];
    let (mut entry_seen, mut mine_seen, mut entry_back, mut mine_back) = (vec![], vec![], vec![], vec![]);
    let first = |s: &J, what: &str| {
        if what == "shows" { s["save"]["shows"].clone() } else { s["values"][what].clone() }
    };
    for (what, value) in &changes {
        k.remove();
        let s = good();
        // (the same row again is no change)
        k.set(what, first(&s, what));
        let again = held();
        k.set(what, value.clone());
        entry_seen.push((what, held()));
        k.set(what, first(&s, what));
        entry_back.push((what, again, held()));
        k.remove();
        let s = mine();
        k.set(what, value.clone());
        mine_seen.push((what, held()));
        k.set(what, first(&s, what));
        mine_back.push((what, held()));
    }
    k.no_curve(true);
    k.remove();
    good();
    k.set("name", json!("My name"));
    let no_curve = held();
    k.no_curve(false);
    c.check(
        "website flow: after a read that was OK, a changed Name box, “The graph shows”, “Points per octave” or range to \
         save is the user's work: with the curve, Use stops with the words for the curve; with no curve, with the words \
         for a changed picture",
        entry_seen.iter().all(|(_, h)| *h == Some(ONE)) && no_curve == Some(CHANGED),
        &(&entry_seen, no_curve),
    );
    c.check(
        "website flow: a picture of the user (no entry, no curve) with each of these changes: Use stops with the words \
         for a changed picture",
        mine_seen.iter().all(|(_, h)| *h == Some(CHANGED)),
        &mine_seen,
    );
    c.check(
        "website flow: after a read that was OK, the same row selected again or a value typed back is no change of the \
         user",
        entry_back.iter().all(|(_, a, b)| a.is_none() && b.is_none()),
        &entry_back,
    );
    c.check(
        "website flow: a picture of the user with the same row selected again or a value typed back: no change, and Use \
         replaces it (the value in between was a change)",
        mine_back.iter().all(|(_, h)| h.is_none()),
        &mine_back,
    );
    // ("The graph shows" at another row for the picture before)
    k.remove();
    mine();
    k.set("shows", json!("difference"));
    k.remove();
    good();
    k.set("shows", json!("measurement"));
    c.check(
        "website flow: after a picture with an other row of The graph shows, the entry's row 0 selected again is no \
         change of the user",
        held().is_none(),
        &held(),
    );
    c.done();
}

#[test]
fn add_as_measurement_with_the_websites_name() {
    let mut c = testkit::checks();
    let k = kit("add as measurement");
    k.traced(Reads::Good { target: false });
    let a = k.go("trace_add", json!({}));
    let file = format!("{NAME}.txt");
    let cfg = k.t.studio.load_settings().unwrap();
    let inputs = k.t.studio.inputs(&cfg).unwrap();
    let used: Vec<_> = inputs.list.measurements.iter().filter(|m| m.included).map(|m| m.name.clone()).collect();
    c.check(
        "website flow: Add as measurement makes one file “Truthear Gate (Hangout 5128).txt”, in use, the others not",
        a["added"] == true && used == [file.as_str()] && inputs.list.measurements.len() > 1,
        &(&used, &a["boxes"]),
    );
    let text = k.text("Measurements", &file);
    c.check(
        "website flow: the file's first line names the website and the link",
        text.lines().next().unwrap()
            == format!("* Traced from {NAME} with AutoEQ Studio (an image from {SITE}: {LINK})"),
        &text.lines().next(),
    );
    let sources = k.t.studio.rigs.sources();
    let part = |f: &str, key: &str| {
        sources.get(f).and_then(|r| r.get(key)).and_then(|v| v.as_str()).unwrap_or_default().to_owned()
    };
    c.check(
        "website flow: the add records the entry's source (its database's website and the entry's name)",
        part(&file, "site_url") == "https://graph.hangout.audio/iem/5128/" && part(&file, "name") == "Truthear Gate",
        &sources.get(&file),
    );
    k.set("ppo", json!(24));
    k.go("trace_add", json!({}));
    k.set("name", json!("My own name"));
    k.go("trace_add", json!({}));
    let rigs = k.t.studio.inputs(&k.t.studio.load_settings().unwrap()).unwrap().rigs;
    let second = format!("{NAME} (2).txt");
    c.check(
        "website flow: the file's rig is 5128 from its source record, also for the name “… (2).txt” and for a name that \
         the user changed",
        rigs.get(&second).is_some_and(|r| r.contains("5128")) && rigs.get("My own name.txt") == rigs.get(&second),
        &rigs,
    );
    c.done();
}

#[test]
fn the_target_line_beside_the_curve() {
    let mut c = testkit::checks();
    let k = kit("the target line");
    let s = k.traced(Reads::Good { target: true });
    c.check(
        "website flow: a target line shows Add the target line as target…, and the note says so",
        s["save"]["target_line"].is_string() && note(&s).contains("A target line was also detected"),
        &(&s["save"]["target_line"], note(&s)),
    );
    let files = k.go("trace_save_txt", json!({}))["files"].take();
    c.check(
        "website flow: Add as measurement leaves the target line out (one file)",
        files["names"] == json!([format!("{NAME}.txt")]),
        &files,
    );
    c.check(
        "website flow: 2 Trace has no note about one file for each curve with one measurement curve and a marked target \
         line",
        s["curves_note"] == "",
        &s["curves_note"],
    );
    let empty = k.go("trace_add", json!({ "line": "" }));
    c.check(
        "website flow: an empty name for Add the target line as target… adds no target",
        empty["added"] == false && empty["bubble"].is_null() && empty["boxes"] == json!([]),
        &empty["bubble"],
    );
    let a = k.go("trace_add", json!({ "line": "My target" }));
    let cfg = k.t.studio.load_settings().unwrap();
    let inputs = k.t.studio.inputs(&cfg).unwrap();
    let sources = k.t.studio.rigs.sources();
    let record = sources.get("My target.txt");
    c.check(
        "website flow: Add the target line as target… asks for the name (the entry's in the default) and adds the line as \
         the target in use, with the source record under the target's name",
        s["save"]["target_line"] == format!("Target from {NAME}")
            && inputs.list.active_target == "My target.txt"
            && record.and_then(|r| r.get("name")).and_then(|v| v.as_str()) == Some("My target"),
        &(&s["save"]["target_line"], &inputs.list.active_target, record, &a["boxes"]),
    );
    let saved = rows(&k.text("Targets", "My target.txt"));
    let (target, curve) = (error(&saved, &truth("tgt")), error(&saved, &truth("avg")));
    c.check(
        "website flow: the saved target file has the values of the picture's target line (not of the measurement curve), \
         and the selected curve is the same after the add",
        saved.len() > 50 && target.0 <= 0.3 && curve.0 > 1.0 && a["state"]["cur"] == s["cur"],
        &(saved.len(), target, curve),
    );
    // (the user changes the line: it's a measurement curve)
    k.go("trace_curve", json!({ "action": "select", "index": 1 }));
    let s = k.go("trace_edit", json!({ "action": "smooth" }))["state"].take();
    let both = k.go("trace_save_txt", json!({}))["files"]["names"].as_array().unwrap().len();
    c.check(
        "website flow: a target line that the user changed loses its button, and 3 Save says that it is a measurement \
         curve and how to keep it out of the measurement",
        s["save"]["target_line"].is_null()
            && both == 2
            && note(&s)
                == format!(
                    "Edited curve “Target” will be included in Add as measurement. To save it as a target instead, \
                     select it, choose “A target line” under “The graph shows”, and click Add as target. To exclude it, \
                     click ✕ on 2{NB}Trace."
                ),
        &note(&s),
    );
    c.check(
        "website flow: with two measurement curves the note of 2 Trace shows",
        s["curves_note"].as_str().unwrap().starts_with("Saved as one measurement"),
        &s["curves_note"],
    );
    k.remove();
    k.traced(Reads::Good { target: true });
    let s = k.go("trace_curve", json!({ "action": "rename", "index": 1, "name": "R" }))["state"].take();
    c.check(
        "website flow: a rename of the target line removes its target mark (a measurement curve)",
        s["curves"][1]["target"] == false && s["save"]["target_line"].is_null(),
        &s["curves"],
    );
    c.check(
        "website flow: a renamed target line is a measurement curve: the note about one file for each curve shows at \
         once",
        s["curves_note"].as_str().unwrap().starts_with("Saved as one measurement"),
        &s["curves_note"],
    );
    c.done();
}

#[test]
fn find_a_target_and_the_entrys_words() {
    let mut c = testkit::checks();
    let k = kit("find a target");
    k.answers(Reads::Good { target: true });
    k.website(with(entry(), "as", "target"));
    let s = k.settle();
    c.check(
        "website flow: Find a target, a website entry of the other group: the note of 3 Save tells the user to click Add \
         as target, and says that the target line is a second target",
        note(&s).contains("click Add as target") && note(&s).contains("A target line was also detected"),
        &note(&s),
    );
    let measured = |k: &Kit| {
        let i = k.t.studio.inputs(&k.t.studio.load_settings().unwrap()).unwrap().list;
        (i.active_target, i.measurements.iter().filter(|m| m.included).map(|m| m.name.clone()).collect::<Vec<_>>())
    };
    let before = measured(&k).1;
    k.go("trace_add", json!({}));
    let after = measured(&k);
    let file = format!("{NAME}.txt");
    let sources = k.t.studio.rigs.sources();
    c.check(
        "website flow: Find a target, Add as target makes the traced curve the target in use and does not change the \
         measurements in use; the source record has no mark of the wanted add",
        after == (file.clone(), before)
            && sources.get(&file).is_some_and(|r| r.get("as").is_none() && r.get("site_url").is_some()),
        &(&after, sources.get(&file)),
    );
    // (a target chosen for a picture before isn't added to a website's curve)
    k.remove();
    k.sample();
    k.set("shows", json!("difference"));
    k.set("comp", json!(TARGET));
    k.remove();
    let before = k.state()["save"].clone();
    let s = k.traced(Reads::Good { target: false });
    let folder = k.folder("out");
    let path = folder.join("website.txt");
    k.go("trace_save_txt", json!({ "path": path.to_string_lossy() }));
    let first = std::fs::read_to_string(&path).unwrap();
    c.check(
        "website flow: a compensation selected for a picture before, then a picture from a website: “The graph shows” is \
         the response, and the file has no target added (its first line, its values)",
        before["shows"] == "difference"
            && before["comp"] == TARGET
            && s["save"]["shows"] == "measurement"
            && s["save"]["comp"].is_null()
            && !first.contains("the app added this target"),
        &(&before["shows"], &s["save"]["shows"]),
    );
    // (an entry's words come from a website's list)
    k.website(with(with(entry(), "name", "Evil\n20 99\n30 99"), "site", "Site\r\nX"));
    let s = k.settle();
    k.go("trace_save_txt", json!({ "path": path.to_string_lossy() }));
    let text = std::fs::read_to_string(&path).unwrap();
    c.check(
        "website flow: a line end in the entry's name: the file has one comment line and no data line from the name, and \
         the name box has one line",
        text.lines().filter(|l| l.starts_with('*')).count() == 1
            && text.starts_with("* Traced from Evil 20 99 30 99 (Hangout 5128)")
            && text.lines().next().unwrap().contains("Site X")
            && !text.lines().any(|l| l.starts_with("20 99") || l.starts_with("30 99"))
            && !s["values"]["name"].as_str().unwrap().contains('\n')
            && !note(&s).split("Verify").next().unwrap().trim_end().contains('\n'),
        &(text.lines().next(), &s["values"]["name"]),
    );
    k.website(with(with(entry(), "name", "Gate\u{202e}gnp.exe"), "site", "Site\u{200b}\u{200e}"));
    let s = k.settle();
    let files = k.go("trace_save_txt", json!({}))["files"]["names"][0].clone();
    k.go("trace_save_txt", json!({ "path": path.to_string_lossy() }));
    let text = std::fs::read_to_string(&path).unwrap();
    let shown = [&s["name"], &s["values"]["name"], &files].map(|v| v.as_str().unwrap().to_owned());
    let format = |t: &str| t.chars().any(base::words::is_format);
    c.check(
        "website flow: a right-to-left override (U+202E) and the other format characters in the entry's words: no such \
         character in the heading of the wait window, the top row, the name box, the file name and its first line",
        shown.iter().all(|t| t.starts_with("Gategnp.exe") && !format(t)) && !format(text.lines().next().unwrap()),
        &shown,
    );
    let all_format: Vec<String> = ('\u{200b}'..='\u{200f}')
        .chain('\u{202a}'..='\u{202e}')
        .chain('\u{2060}'..='\u{2069}')
        .chain(['\u{feff}'])
        .map(|f| one_line(&format!("A{f}B")))
        .collect();
    c.check(
        "website flow: one_line makes a tab, U+0085, a C1 and a C0 control character one space, removes each format \
         character with no space, and removes the spaces at the ends",
        one_line(" Gate\tX\u{85}Y\u{9b}Z\u{7} ") == "Gate X Y Z"
            && one_line("\0Gate\u{7f}") == "Gate"
            && all_format.iter().all(|t| t == "AB"),
        &all_format,
    );
    // (the note's room for long names, and an entry with no site)
    let long = "m".repeat(500);
    k.website(with(with(entry(), "name", &long), "site", &"site ".repeat(600)));
    let s = k.settle();
    let cut = note(&s).split('”').next().unwrap().trim_start_matches("Traced graph for “").to_owned();
    c.check(
        "website flow: 3 Save's note has 80 characters of a long name at most and “…”, the whole note in its room; the \
         Name box has the whole name; a usual name is whole in the note",
        cut.chars().count() <= 81 && cut.ends_with('…') && s["values"]["name"].as_str().unwrap().starts_with(&long),
        &cut,
    );
    let mut e = entry();
    e.shift_remove("site");
    k.website(e);
    let s = k.settle();
    c.check(
        "website flow: 3 Save's note for an entry with no site names the entry only, with no “from”",
        note(&s).starts_with("Traced graph for “Truthear Gate”. "),
        &note(&s),
    );
    c.done();
}

/// The status line of a failed read whose curve ends before both ends of the grid (the words themselves are the tracer
/// crate's: steep_end.rs).
#[test]
fn the_status_line_of_a_failed_read() {
    let mut c = testkit::checks();
    let k = kit("a failed read's status line");
    let why = "Curve covers only 85% of the grid width. From 20 Hz to 41 Hz, a channel curve is below the grid. At 14.2 \
               kHz, a channel curve goes below the grid. Traced to 13.9 kHz.";
    let s = k.traced(Reads::Poor("trace_curve", why));
    let paras: Vec<&str> = status(&s).split('\n').collect();
    c.check(
        "tracer: a failed read whose curve check has the words of two ends: the status line is the first sentence and \
         the reason, then the instruction on a new line",
        paras == [format!("Couldn't auto-trace this image. {why}"), tracer::auto::read::correct_step()],
        &paras,
    );
    c.check("tracer: no line of that status line ends with a space", !paras.iter().any(|p| p.ends_with(' ')), &paras);
    c.done();
}

/// The real automatic read, on the recorded look-alikes with their true words.
#[test]
fn the_real_read_of_a_websites_graph() {
    let mut c = testkit::checks();
    let k = kit("the real read");
    let read = |name: &str, e| {
        let (bytes, words) = look_alike(name);
        k.answers(Reads::Real(words));
        k.s.load_website(pixels(&bytes), false, e);
        k.settle()
    };
    let named = |kind: &str| with(with(entry(), "kind", kind), "name", "Sample IEM");
    let s = read("target-solid-1000", named("measurement"));
    c.check(
        "website flow: a drawn graph of the website from the clipboard goes to 3 Save (the real automatic read)",
        s["tab"] == 2 && traced_curves(&s) == 2,
        &(&s["tab"], &s["status"]),
    );
    k.go("trace_add", json!({}));
    let file = "Sample IEM (Hangout 5128).txt";
    let text = k.text("Measurements", file);
    let off = error(&rows(&text), &truth("avg"));
    let inputs = k.t.studio.inputs(&k.t.studio.load_settings().unwrap()).unwrap();
    c.check(
        "website flow: the real read, then Add as measurement: the file in the inputs folder with the entry's name, in \
         use, its first line names the website and the link, the source record and the rig, and its values agree with \
         the graph (mean error 0.1 dB or less, largest 0.5 dB or less)",
        off.0 <= 0.1
            && off.1 <= 0.5
            && text.lines().next().unwrap().ends_with(&format!("(an image from {SITE}: {LINK})"))
            && inputs.list.measurements.iter().filter(|m| m.included).all(|m| m.name == file)
            && inputs.rigs.get(file).is_some_and(|r| r.contains("5128")),
        &(off, text.lines().next(), inputs.rigs.get(file)),
    );
    let head = "Couldn't auto-trace this image. ";
    k.remove();
    let s = read("alone-solid-1000-measurement", named("measurement"));
    let correct = tracer::auto::read::correct_step();
    c.check(
        "tracer: an entry of a measurement, a picture with only a target line: the read is not OK, 2 Trace is in sight, \
         the status line has the reason of a measurement, the sentence about the gray line and the step to correct, and \
         the tracer has no curve",
        s["tab"] == 1
            && status(&s)
                == format!(
                    "{head}No colored measurement curve found. If only a target is shown, enable the measurement on the \
                     graph\n{correct}"
                )
            && traced_curves(&s) == 0
            && s["save"]["add"] == "Add as measurement",
        &status(&s),
    );
    k.remove();
    let s = read("graph-1200-measurement", named("measurement"));
    c.check(
        "tracer: an entry of a measurement, the website's graph of a target (-20 dB to 20 dB): 1 Axes is in sight, and \
         the status line has the reason of the dB axis, the sentence about the gray line and the step to correct",
        s["tab"] == 0
            && status(&s)
                == format!(
                    "{head}Detected dB range is -20 to 20 dB. Unusual range for an IEM or headphone graph. If only a \
                     target is shown, enable the measurement on the graph\n{correct}"
                ),
        &status(&s),
    );
    k.remove();
    let s = read("target-solid-1000-target", named("target"));
    c.check(
        "tracer: an entry of a target, a picture with a measurement across the target line: the read is not OK, and the \
         status line tells to remove the measurement and to copy a new picture",
        s["tab"] == 1 && status(&s).starts_with(head) && status(&s).ends_with(NOT_GRAPH),
        &status(&s),
    );
    k.remove();
    let s = read("graph-1200-target", named("target"));
    let said = note(&s);
    c.check(
        "tracer: an entry of a target, a picture with only the target line: the read is OK, 3 Save is in sight, the one \
         curve is the target line (\"Target\", marked)",
        s["tab"] == 2
            && s["curves"].as_array().unwrap().len() == 1
            && s["curves"][0]["name"] == "Target"
            && s["curves"][0]["target"] == true,
        &(&s["tab"], &s["curves"]),
    );
    c.check(
        "tracer: 3 Save's note says that the app traced the target, from which frequency to which, and Add as target",
        said.contains(" Target traced from ")
            && said.contains(" kHz\n")
            && said.ends_with("Verify it against the image, then click Add as target."),
        &said,
    );
    c.check(
        "tracer: “The graph shows” has “A target line”, and the add button of 3 Save is Add as target, in the accent; \
         Add the target line as target… does not show",
        s["save"]["shows"] == "target" && s["save"]["add"] == "Add as target" && s["save"]["target_line"].is_null(),
        &s["save"],
    );
    k.go("trace_add", json!({}));
    let as_target = k.text("Targets", "Sample IEM (Hangout 5128).txt");
    let s = k.set("shows", json!("measurement"))["state"].take();
    k.set("name", json!("The line"));
    k.go("trace_add", json!({}));
    let as_measurement = k.text("Measurements", "The line.txt");
    c.check(
        "tracer: Add as target, and Add as measurement after the user selects “A measurement” (the note then says Add as \
         measurement), each send the target line as one file of 400 points or more (no message that there is no curve)",
        !note(&s).is_empty()
            && s["save"]["add"] == "Add as measurement"
            && rows(&as_target).len() > 400
            && rows(&as_measurement).len() > 400,
        &(note(&s), as_target.len(), as_measurement.len()),
    );
    k.remove();
    let mut no_kind = named("target");
    no_kind.shift_remove("kind");
    let s = read("alone-solid-1000", no_kind);
    c.check(
        "tracer: an entry with no kind, a picture with only a target line: a target, Add as target first",
        s["tab"] == 2 && s["save"]["shows"] == "target" && note(&s).ends_with("click Add as target."),
        &(note(&s), &s["save"]["shows"]),
    );
    k.remove();
    let s = read("alone-solid-1000-target", with(named("target"), "as", "measurement"));
    c.check(
        "tracer: Find… for a measurement on an entry of a target (\"as\": \"measurement\"): the note says Add as \
         measurement, and it is first",
        s["tab"] == 2 && s["save"]["shows"] == "measurement" && note(&s).ends_with("click Add as measurement."),
        &(note(&s), &s["save"]["shows"]),
    );
    // (a curve out of the grid)
    k.remove();
    let s = read("bass-1000", named("measurement"));
    let paras: Vec<&str> = note(&s).split('\n').collect();
    c.check(
        "tracer: after a read of a curve that goes out of the grid, 3 Save's note says where and to where the app traced \
         it, before 'Verify it against the image'",
        paras.len() == 2
            && paras[0].len() > format!("Traced graph for “Sample IEM” from “{SITE}”.").len()
            && paras[1] == "Verify it against the image, then click Add as measurement.",
        &(note(&s), status(&s)),
    );
    c.done();
}
