//! 3 Save: the four types of graph, the targets, the adds and Save .txt… (test_trace_graph_type.py,
//! test_trace_window.py's and test_trace_target_save.py's checks of what is saved).

use std::collections::BTreeMap;

use serde_json::{Value as J, json};
use studio::tracer_session::Held;

use crate::common;
use crate::kit::*;

const CHOICES: [(&str, &str); 4] = [
    ("measurement", "A measurement"),
    ("difference", "A measurement as the difference from a target"),
    ("target", "A target line"),
    ("target_difference", "A target line as the difference from a target"),
];
const WHAT: [&str; 4] = [
    "Saves the curve as a measurement without altering it",
    "Adds the selected target to the curve and saves it as a measurement",
    "Saves the curve as a target without altering it",
    "Adds the graph's target to the curve and saves the result as a new target",
];
const WHAT_2: [&str; 4] = [
    "Saves all curves as one measurement without altering them",
    "Adds the selected target to each curve and saves them as one measurement",
    "Saves only the curve selected in 2\u{a0}Trace as a target, without altering it",
    "Adds the graph's target to the curve selected in 2\u{a0}Trace and saves it as a new target",
];

/// The sample graph with this many curves traced, the first one selected.
fn traced_sample(k: &Kit, curves: usize) {
    k.sample();
    for _ in 0..curves {
        k.go("trace_auto", json!({}));
    }
    k.go("trace_curve", json!({ "action": "select", "index": 0 }));
}

/// "The graph shows", with the sample target for a difference.
fn shows(k: &Kit, key: &str) -> J {
    let mut s = k.set("shows", json!(key));
    if key.ends_with("difference") {
        s = k.set("comp", json!(TARGET));
    }
    s["state"].take()
}

fn save(s: &J, key: &str) -> String {
    s["save"][key].as_str().unwrap_or_default().to_owned()
}

fn files_in(folder: &std::path::Path) -> BTreeMap<String, String> {
    std::fs::read_dir(folder)
        .unwrap()
        .map(|e| {
            let e = e.unwrap();
            let text = base::files::read(&e.path()).unwrap().replace("\r\n", "\n");
            (e.file_name().to_string_lossy().into_owned(), text)
        })
        .collect()
}

#[test]
fn four_types_and_one_add_button() {
    let mut c = testkit::checks();
    let k = kit("four types");
    traced_sample(&k, 1);
    let first = k.state();
    let mut seen = Vec::new();
    for curves in [1, 2] {
        if curves == 2 {
            k.go("trace_auto", json!({}));
            k.go("trace_curve", json!({ "action": "select", "index": 0 }));
        }
        for (key, _) in CHOICES {
            let s = shows(&k, key);
            seen.push((key, save(&s, "add"), s["save"]["from_target"] == true, save(&s, "what")));
        }
    }
    let choices: Vec<_> = first["save"]["choices"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| (c["key"].as_str().unwrap(), c["words"].as_str().unwrap()))
        .collect();
    c.check(
        "tracer: “The graph shows” has 4 choices, in this order: “A measurement”, “A measurement as the difference from \
         a target”, “A target line”, “A target line as the difference from a target”",
        choices == CHOICES,
        &choices,
    );
    let as_target = |key: &str| key.starts_with("target");
    c.check(
        "tracer: 3 Save has one add button, in the accent, and Save .txt…; the add button is Add as measurement for the \
         2 types of a measurement, and Add as target for the 2 types of a target line",
        seen.iter().all(|s| s.1 == if as_target(s.0) { "Add as target" } else { "Add as measurement" }),
        &seen,
    );
    c.check(
        "tracer: what the graph shows has the target of the graph for each type that is a difference from a target, and \
         none for the other types",
        seen.iter().all(|s| s.2 == s.0.ends_with("difference")),
        &seen,
    );
    let lines: Vec<&str> = seen.iter().map(|s| s.3.as_str()).collect();
    c.check(
        "tracer: a gray line under the buttons tells how the app saves the curve for the selected type (one curve, and \
         more than one curve); it is also the description of the add button for a screen reader",
        lines == [WHAT, WHAT_2].concat(),
        &lines,
    );
    c.done();
}

#[test]
fn each_type_saves_its_files() {
    let mut c = testkit::checks();
    let k = kit("files of each type");
    traced_sample(&k, 2);
    let (mut txt, mut added, mut bubbles) = (BTreeMap::new(), BTreeMap::new(), Vec::new());
    for (key, _) in CHOICES {
        shows(&k, key);
        let folder = k.folder(&format!("txt {key}"));
        let a = k.go("trace_save_txt", json!({ "folder": folder.to_string_lossy() }));
        bubbles.push(a["bubble"].clone());
        txt.insert(key, files_in(&folder));
        let a = k.go("trace_add", json!({}));
        assert_eq!(a["added"], true, "{:?}", a["boxes"]);
        let note = save(&a["state"], "note");
        let kind = if key.starts_with("target") { "Targets" } else { "Measurements" };
        let mut files = files_in(&k.t.folder.join(kind));
        files.retain(|n, _| n.starts_with("Sample IEM"));
        for f in files.keys() {
            base::files::remove_file(&k.t.folder.join(kind).join(f)).unwrap();
        }
        added.insert(key, (kind, files, note));
    }
    let names = |key: &str| added[key].1.keys().cloned().collect::<Vec<_>>();
    c.check(
        "tracer: “A measurement”: Add as measurement sends the measurement curves as the picture shows them (the 2 files \
         of trace_core's outputs, no target added)",
        names("measurement") == ["Sample IEM L.txt", "Sample IEM R.txt"]
            && added["measurement"].1 == txt["measurement"]
            && added["measurement"].1.values().all(|t| !t.contains("the app added this target")),
        &names("measurement"),
    );
    // (the target as the app has it, unsmoothed, on its 48 points an octave)
    let q = studio::eq::SourceArgs {
        src: Some("app".into()),
        kind: Some("target".into()),
        names: Some(base::pyjson::Value::List(vec![TARGET.into()])),
        unsmoothed: Some(base::pyjson::Value::Bool(true)),
        ..Default::default()
    };
    let studio::eq::PreviewAnswer::Curve { vals, .. } = k.t.studio.eq_preview(q).unwrap() else { panic!("no curve") };
    let points: Vec<(f64, f64)> =
        vals.iter().enumerate().map(|(i, v)| (20.0 * 2f64.powf(i as f64 / 48.0), *v)).collect();
    let furthest = |with: &str, without: &str| {
        let (a, b) = (rows(with), rows(without));
        assert!(a.len() == b.len() && a.len() > 100);
        let difference: Vec<_> = a.iter().zip(&b).map(|(x, y)| (x.0, x.1 - y.1)).collect();
        (error(&difference, &points).1, a.iter().zip(&b).all(|(x, y)| x.0 == y.0))
    };
    let first = format!(
        "* Traced from Sample IEM with AutoEQ Studio (the graph showed the difference from {}: the app added this target)",
        TARGET.trim_end_matches(".csv")
    );
    let worst: Vec<_> = added["difference"]
        .1
        .iter()
        .map(|(n, t)| (furthest(t, &added["measurement"].1[n]), t.lines().next().unwrap().to_owned()))
        .collect();
    c.check(
        "tracer: “A measurement as the difference from a target”: Add as measurement sends the same curves with the \
         selected target added (each value within 0.002 dB of the curve plus the target; the first line names the \
         target)",
        worst.len() == 2 && worst.iter().all(|((off, same), head)| *off <= 0.002 && *same && *head == first),
        &worst,
    );
    let body = |t: &str| t.split_once('\n').unwrap().1.to_owned();
    let line = &added["target"].1;
    c.check(
        "tracer: “A target line”: Add as target sends the selected curve as a target, as the picture shows it (one file, \
         trace_core's output of that curve, no target added)",
        added["target"].0 == "Targets"
            && names("target") == ["Sample IEM.txt"]
            && body(&line["Sample IEM.txt"]) == body(&added["measurement"].1["Sample IEM L.txt"]),
        &names("target"),
    );
    c.check(
        "tracer: “A target line as the difference from a target”: Add as target sends only the selected curve with the \
         selected target added, as a target (one file; each value within 0.002 dB of the curve plus the target; the \
         first line names the target; the same text as the file of that curve for “A measurement as the difference from \
         a target”)",
        names("target_difference") == ["Sample IEM.txt"]
            && added["target_difference"].1["Sample IEM.txt"] == added["difference"].1["Sample IEM L.txt"],
        &names("target_difference"),
    );
    c.check(
        "tracer: Save .txt… writes the files of the measurement curves for each type, with the target added only for the \
         2 types with a difference from a target",
        txt["target"] == txt["measurement"]
            && txt["difference"] == added["difference"].1
            && txt["target_difference"] == txt["difference"]
            && txt["difference"] != txt["measurement"],
        &txt.iter().map(|(k, v)| (*k, v.len())).collect::<Vec<_>>(),
    );
    c.check(
        "trace: Add as measurement puts the curves in the app as one device, in use (on the graph)",
        added["measurement"].2.contains("Added 2-curve measurement"),
        &added["measurement"].2,
    );
    c.check(
        "tracer: Save .txt… with a dB value missing says “Enter all 4 axis line values first” in a bubble at it, and the \
         gaps that a save drew straight are in a bubble at it too, with no message box",
        bubbles.iter().all(|b| b.as_str().is_some_and(|b| b.starts_with("Saved a straight line across untraced gap")))
            && {
                k.set("d1", json!(""));
                let a = k.go("trace_save_txt", json!({}));
                a["bubble"].as_str().unwrap().contains("Enter all 4 axis line values first")
                    && a["files"].is_null()
                    && a["boxes"] == json!([])
            },
        &bubbles,
    );
    let s = k.state();
    let a = k.go("trace_add", json!({}));
    c.check(
        "trace: saving without a dB value says to type it",
        a["bubble"].as_str().unwrap().contains("Enter all 4 axis line values first")
            && save(&s, "note").contains("enter the red dB line values"),
        &(&a["bubble"], save(&s, "note")),
    );
    c.done();
}

#[test]
fn an_add_the_app_refuses() {
    let mut c = testkit::checks();
    let k = kit("refused add");
    // (a file in the folder's place: Windows refuses to make the folder)
    let block = |folder: &str| {
        let path = k.t.folder.join(folder);
        base::files::remove_tree(&path).unwrap();
        base::files::write_atomic(&path, b"a file in the folder's place").unwrap();
    };
    block("Measurements");
    let mut seen = Vec::new();
    let mut refused = |button: &'static str, args: J| {
        let (before, held) = (k.state(), k.s.held());
        let a = k.go("trace_add", args);
        let kept = before["curves"] == a["state"]["curves"] && traced_curves(&a["state"]) > 0 && k.s.held() == held;
        seen.push((button, a["boxes"].clone(), a["added"] == false && a["bubble"].is_null(), kept));
    };
    traced_sample(&k, 1);
    refused("Add as measurement", json!({}));
    shows(&k, "target");
    block("Targets");
    refused("Add as target", json!({}));
    k.remove();
    k.traced(Reads::Good { target: true });
    refused("Add the target line as target", json!({ "line": "My target" }));
    c.check(
        "tracer: an add that the app refuses shows its error in a box titled with the button, adds nothing and keeps the \
         traced curves (TR-748)",
        seen.len() == 3
            && seen.iter().all(|(button, boxes, nothing, kept)| {
                boxes.as_array().map(Vec::len) == Some(1)
                    && boxes[0]["title"] == *button
                    && boxes[0]["words"].as_str().is_some_and(|w| w.starts_with("[WinError "))
                    && *nothing
                    && *kept
            }),
        &seen,
    );
    c.done();
}

#[test]
fn do_this_first() {
    let mut c = testkit::checks();
    let k = kit("do this first");
    k.sample();
    let ask = |command: &str| {
        let a = k.go(command, json!({}));
        (
            a["bubble"].as_str().unwrap_or_default().to_owned(),
            a["boxes"].clone(),
            a["added"].clone(),
            a["files"].clone(),
        )
    };
    let none =
        |t: &(String, J, J, J), words: &str| t.0 == words && t.1 == json!([]) && t.2 == json!(false) && t.3.is_null();
    let (add, txt) = (ask("trace_add"), ask("trace_save_txt"));
    c.check(
        "tracer: Add as measurement and Save .txt… with no curve say “Trace a curve first” in a bubble at the button \
         that was clicked, with no message box",
        add.0.starts_with("Trace a curve first") && none(&add, &add.0.clone()) && none(&txt, &add.0),
        &(&add, &txt),
    );
    k.go("trace_auto", json!({}));
    let s = k.set("shows", json!("difference"))["state"].take();
    let (add, txt) = (ask("trace_add"), ask("trace_save_txt"));
    c.check(
        "tracer: a difference from a target with no target selected: “Target of the graph” shows its gray placeholder \
         “Select target…”, the gray line tells to select the target, and the add and Save .txt… tell the same in a \
         bubble at the button (the app adds no file)",
        save(&s, "no_target") == "Select target…"
            && s["save"]["comp"].is_null()
            && save(&s, "what") == SELECT
            && none(&add, SELECT)
            && none(&txt, SELECT),
        &(&s["save"], &add, &txt),
    );
    let line = k.set("shows", json!("target_difference"))["state"].take();
    let line_says = (ask("trace_add"), ask("trace_save_txt"));
    k.set("shows", json!("difference"));
    let rows: Vec<&str> =
        s["save"]["targets"].as_array().unwrap().iter().map(|t| t["words"].as_str().unwrap()).collect();
    let chosen = k.set("comp", json!(TARGET))["state"].take();
    c.check(
        "tracer: “Target of the graph” has only the targets of the app, from A to Z (“Select target…” is its \
         placeholder, not a row); with a target selected, the gray line tells that the app adds it (the user's work)",
        rows == [TARGET.trim_end_matches(".csv")]
            && save(&chosen, "what") == WHAT[1]
            && save(&chosen, "comp") == TARGET
            && k.s.held() == Some(Held::Curve),
        &(&rows, save(&chosen, "what")),
    );
    // (the app has no target any more, as after Find…'s Delete…)
    common::Test::must(&k.t, "files_remove", json!({ "kind": "target", "names": [TARGET] }));
    let s = k.state();
    let add = ask("trace_add");
    k.set("shows", json!("target_difference"));
    let empty_line = k.state();
    let line_add = ask("trace_add");
    c.check(
        "tracer: a target line as the difference from a target with no target selected, and when the app has no target: \
         “Target of the graph” shows, the gray line tells the step to do first, and Add as target and Save .txt… tell \
         the same in a bubble at the button (the app adds no file)",
        line["save"]["from_target"] == true
            && save(&line, "what") == SELECT
            && none(&line_says.0, SELECT)
            && none(&line_says.1, SELECT)
            && save(&empty_line, "what") == NO_TARGETS
            && none(&line_add, NO_TARGETS),
        &(&line_says, save(&empty_line, "what"), &line_add),
    );
    // (Add as target in the open tracer: the traced curve is the app's one target)
    k.set("shows", json!("target"));
    k.go("trace_add", json!({}));
    let own = k.set("shows", json!("difference"))["state"].take();
    let own_add = ask("trace_add");
    c.check(
        "tracer: a difference from a target when the app has no target: the list is off with “No targets available” as \
         its placeholder, the gray line tells to add the target first, and the add tells the same in a bubble at it; \
         with a target in the app again, the list is on",
        s["save"]["targets"] == json!([])
            && s["save"]["comp"].is_null()
            && save(&s, "no_target") == "No targets available"
            && save(&s, "what") == NO_TARGETS
            && none(&add, NO_TARGETS),
        &(&s["save"], &add),
    );
    c.check(
        "tracer: with no target in the app, “Target of the graph” is off with “No targets available”; after Add as \
         target in the open tracer, the list is on with the new target, and the gray line and the bubble at the add \
         button tell to select the target",
        own["save"]["targets"] == json!([{ "key": "Sample IEM.txt", "words": "Sample IEM" }])
            && save(&own, "no_target") == "Select target…"
            && save(&own, "what") == SELECT
            && none(&own_add, SELECT),
        &(&own["save"]["targets"], &own_add),
    );
    // (Add… on Make an EQ meanwhile; the window asks for its state when it's in front again)
    common::Test::must(
        &k.t,
        "files_add",
        json!({ "kind": "target", "name": "a target 10.txt", "content": common::curve() }),
    );
    common::Test::must(
        &k.t,
        "files_add",
        json!({ "kind": "target", "name": "A target 9.txt", "content": common::curve().replace("80\n", "81\n") }),
    );
    let s = k.state();
    let names: Vec<_> = s["save"]["targets"].as_array().unwrap().iter().map(|t| t["words"].clone()).collect();
    c.check(
        "tracer: a target that Add… on Make an EQ adds while the tracer is open is in “Target of the graph” at once (the \
         targets from A to Z)",
        names == ["A target 9", "a target 10", "Sample IEM"],
        &names,
    );
    let rev = s["rev"].clone();
    c.check("tracer: the same targets again change nothing in the window", k.state()["rev"] == rev, &rev);
    k.set("comp", json!("Sample IEM.txt"));
    common::Test::must(&k.t, "files_remove", json!({ "kind": "target", "names": ["Sample IEM.txt"] }));
    let s = k.state();
    c.check(
        "tracer: a selected target that is deleted goes from “Target of the graph”, and the gray line tells to select \
         the target (the app has its targets of before again)",
        s["save"]["comp"].is_null() && save(&s, "what") == SELECT,
        &s["save"],
    );
    c.done();
}

#[test]
fn the_app_selects_the_type() {
    let mut c = testkit::checks();
    let k = kit("the type of the graph");
    let read = |reads: Reads, e| {
        k.answers(reads);
        k.stand.reads.close();
        k.website(e);
        let at_once = save(&k.state(), "shows");
        k.stand.reads.open();
        (at_once, k.settle())
    };
    let good = || Reads::Good { target: false };
    // (yes: a type that you chose makes the website's curves your work, so a new picture asks)
    let mine = |w: usize| {
        let path = k.file("A picture of yours.bmp", &bmp(&sized(sample(), w, 500)));
        k.go("trace_load", json!({ "from": "file", "path": path, "yes": true }));
        k.settle()
    };
    let state = |s: &J| (save(s, "shows"), save(s, "add"), s["save"]["from_target"] == true, k.s.held().is_some());
    let is = |v: &(String, String, bool, bool), shows: &str, add: &str, list: bool, work: bool| {
        *v == (shows.to_owned(), add.to_owned(), list, work)
    };
    let measurement = |v: &(String, String, bool, bool)| is(v, "measurement", "Add as measurement", false, false);
    let as_target = || with(entry(), "as", "target");

    let (at_once, s) = read(good(), as_target());
    let v = state(&s);
    c.check(
        "tracer: for an entry from Find a target, the app selects “A target line” when the picture comes: the add button \
         is Add as target, and the note tells to click it (not the user's work)",
        at_once == "target"
            && is(&v, "target", "Add as target", false, false)
            && save(&s, "note").ends_with("then click Add as target."),
        &(&at_once, &v, save(&s, "note")),
    );
    let s = k.set("shows", json!("measurement"))["state"].take();
    let v = state(&s);
    c.check(
        "tracer: the user can change the app's selection: it stays (the user's work), the add button is Add as \
         measurement, and the note tells to click that button",
        is(&v, "measurement", "Add as measurement", false, true)
            && save(&s, "note").ends_with("click Add as measurement."),
        &(&v, save(&s, "note")),
    );
    let after_mine = state(&mine(800));
    read(good(), as_target());
    let after_remove = state(&k.remove());
    read(good(), as_target());
    let mine_after_target = state(&mine(808));
    mine(803);
    k.set("shows", json!("target"));
    let users_line = state(&mine(804));
    c.check(
        "tracer: after “A target line” (the app's selection or the user's), a new picture of the user and Remove image \
         have “A measurement” again",
        [&after_mine, &after_remove, &users_line].into_iter().all(measurement),
        &(&after_mine, &after_remove, &users_line),
    );
    k.remove();
    let (_, s) = read(good(), entry());
    c.check(
        "tracer: a new picture or Remove image makes the add button Add as measurement again, in the accent; an entry \
         from Find a measurement has it too",
        measurement(&mine_after_target)
            && save(&s, "add") == "Add as measurement"
            && save(&s, "note").contains("Add as measurement."),
        &(&mine_after_target, save(&s, "note")),
    );
    let only = with(entry(), "kind", "target");
    let (at_once, s) = read(Reads::TargetOnly, only.clone());
    let alone = state(&s);
    let (_, s) = read(Reads::TargetOnly, with(only, "as", "measurement"));
    let wanted = state(&s);
    c.check(
        "tracer: a picture with only a target line: the app selects “A target line”, but “A measurement” for an entry \
         from Find… for a measurement",
        at_once == "measurement" && is(&alone, "target", "Add as target", false, false) && measurement(&wanted),
        &(&at_once, &alone, &wanted),
    );
    k.remove();
    read(Reads::TargetOnly, with(entry(), "kind", "target"));
    let removed = state(&k.remove());
    read(Reads::TargetOnly, with(entry(), "kind", "target"));
    let next = state(&mine(812));
    c.check(
        "tracer: after Remove image, and after a new picture of the user, Add as measurement is the main action again",
        measurement(&removed) && measurement(&next),
        &(&removed, &next),
    );
    // (a difference from a target)
    mine(801);
    let chosen = shows(&k, "difference");
    let next = mine(802);
    let (v, comp) = (state(&next), save(&next, "comp"));
    let removed = k.remove();
    c.check(
        "tracer: a difference from a target and its target stay for the next picture of the user and after Remove image \
         (not the user's work on the new picture)",
        save(&chosen, "comp") == TARGET
            && is(&v, "difference", "Add as measurement", true, false)
            && comp == TARGET
            && save(&removed, "shows") == "difference"
            && save(&removed, "comp") == TARGET,
        &(&v, &comp, &removed["save"]["shows"]),
    );
    let (at_once, s) = read(Reads::Good { target: true }, with(entry(), "as", "measurement"));
    let head = format!("Traced graph for “Truthear Gate” from “{SITE}”.");
    let v = state(&s);
    c.check(
        "tracer: a measurement from a website after a difference from a target: the app selects “A measurement”, and \
         “Target of the graph” has no target (the target of the picture before does not go into the curve)",
        at_once == "measurement"
            && measurement(&v)
            && s["save"]["comp"].is_null()
            && s["save"]["target_line"].is_string()
            && save(&s, "note").starts_with(&head)
            && save(&s, "note").ends_with(
                "click Add as measurement. A target line was also detected; use “Add the target line as target” to save \
                 it.",
            ),
        &(&v, save(&s, "note")),
    );
    let s = k.set("shows", json!("target"))["state"].take();
    c.check(
        "tracer: the user selects “A target line” on a picture with a measurement and a target line: the gray line tells \
         that the app saves only the selected curve, and the note names Add as target and the button of the target line",
        is(&state(&s), "target", "Add as target", false, true)
            && save(&s, "what") == WHAT_2[2]
            && save(&s, "note").contains("click Add as target. A target line was also detected: use “Add the target line")
            && save(&s, "note").ends_with(" curve."),
        &(save(&s, "what"), save(&s, "note")),
    );
    k.remove();
    mine(805);
    let s = shows(&k, "target_difference");
    let users = (state(&s), save(&s, "comp"), save(&s, "what"));
    let s = mine(806);
    let next = (state(&s), save(&s, "comp"));
    k.set("shows", json!("target_difference"));
    let removed = k.remove();
    mine(807);
    k.set("shows", json!("target_difference"));
    let (_, s) = read(good(), with(entry(), "as", "measurement"));
    let site = (state(&s), s["save"]["comp"].is_null());
    c.check(
        "tracer: “A target line as the difference from a target” is a selection of the user only (the user's work, Add \
         as target, with “Target of the graph”); the next picture of the user and Remove image have “A measurement as \
         the difference from a target” with the same target, and a measurement from a website has “A measurement” with \
         no target",
        is(&users.0, "target_difference", "Add as target", true, true)
            && (users.1.as_str(), users.2.as_str()) == (TARGET, WHAT[3])
            && is(&next.0, "difference", "Add as measurement", true, false)
            && next.1 == TARGET
            && save(&removed, "shows") == "difference"
            && save(&removed, "comp") == TARGET
            && measurement(&site.0)
            && site.1,
        &(&users, &next, &site),
    );
    c.done();
}

#[test]
fn the_target_of_the_graph_is_the_users_work() {
    let mut c = testkit::checks();
    let k = kit("the target of the graph");
    let other = "Stand-in.txt";
    common::Test::must(&k.t, "files_add", json!({ "kind": "target", "name": other, "content": common::curve() }));
    k.sample();
    shows(&k, "difference");
    k.open("Mine.bmp", &sized(sample(), 900, 600));
    k.settle();
    let new = k.s.held();
    k.set("comp", json!(other));
    let changed = k.s.held();
    k.set("comp", json!(TARGET));
    let back = k.s.held();
    c.check(
        "tracer: with a difference from a target, a different target in “Target of the graph” is the user's work (a \
         changed picture), and the first target again is no change",
        (new, changed, back) == (None, Some(Held::Image), None),
        &(new, changed, back),
    );
    k.set("shows", json!("measurement"));
    let plain = k.s.held();
    k.set("comp", json!(other));
    k.go("trace_auto", json!({}));
    for (v, t) in [("d1", "90"), ("d2", "40"), ("f1", "20"), ("f2", "20000")] {
        k.set(v, json!(t));
    }
    let folder = k.folder("plain");
    let path = folder.join("one.txt");
    k.go("trace_save_txt", json!({ "path": path.to_string_lossy() }));
    let text = std::fs::read_to_string(&path).unwrap();
    c.check(
        "tracer: “A measurement” in place of the difference is the user's work, and a target in the list that does not \
         show adds nothing to the curve",
        plain == Some(Held::Image) && !text.contains("the app added this target"),
        &(plain, text.lines().next()),
    );
    c.done();
}

#[test]
fn save_txt_into_files() {
    let mut c = testkit::checks();
    let k = kit("Save .txt");
    k.traced(Reads::TargetOnly);
    let folder = k.folder("Downloads here");
    let path = folder.join("Target alone.txt");
    let a = k.go("trace_save_txt", json!({ "path": path.to_string_lossy() }));
    let text = std::fs::read_to_string(&path).unwrap();
    c.check(
        "tracer: Save .txt… for a picture with only a target line writes the file of that line (no box “Trace a curve \
         first.”), and the note names the file",
        // (the bubble: the line's gaps where the recorded graph's curve crosses it)
        !a["bubble"].to_string().contains("Trace a curve first")
            && a["boxes"] == json!([])
            && text.starts_with("* Traced from Truthear Gate (Hangout 5128) with AutoEQ Studio")
            && rows(&text).len() > 10
            && save(&a["state"], "note") == "Saved Target alone.txt",
        &(&a["bubble"], save(&a["state"], "note")),
    );
    k.remove();
    traced_sample(&k, 2);
    let start = k.go("trace_save_txt", json!({}))["files"].take();
    c.check(
        "tracer: Save .txt… asks for a folder for more than one curve, first in the PC's Downloads",
        start["names"] == json!(["Sample IEM L.txt", "Sample IEM R.txt"])
            && start["start"].as_str().unwrap().ends_with("\\Downloads"),
        &start,
    );
    let there = folder.to_string_lossy().into_owned();
    k.go("trace_save_txt", json!({ "folder": there }));
    let asked = k.go("trace_save_txt", json!({ "folder": there }));
    base::files::write_atomic(&folder.join("Sample IEM L.txt"), b"old").unwrap();
    let kept = std::fs::read(folder.join("Sample IEM L.txt")).unwrap();
    let yes = k.go("trace_save_txt", json!({ "folder": there, "replace": true }));
    c.check(
        "tracer: Save .txt… asks before it replaces files in the folder, and replaces them after Yes",
        asked["ask"]["title"] == "Save .txt"
            && asked["ask"]["words"].as_str().unwrap().contains("Sample IEM L.txt")
            && kept == b"old"
            && yes["ask"].is_null()
            && files_in(&folder)["Sample IEM L.txt"].len() > 100,
        &asked["ask"],
    );
    // (a power cut in the middle of the save: no half file)
    let cut = k.folder("power cut");
    let path = cut.join("curve.txt");
    let args = json!({ "path": path.to_string_lossy() });
    k.go("trace_curve", json!({ "action": "remove", "index": 1 }));
    let a = testkit::power_cut(&cut, || k.go("trace_save_txt", args.clone()));
    let left = files_in(&cut);
    k.go("trace_save_txt", args);
    let whole = files_in(&cut);
    c.check(
        "tracer: a power cut while a traced curve is saved leaves no half file; the next save is whole",
        left.is_empty() && a["boxes"].as_array().unwrap().len() == 1 && whole.len() == 1 && {
            rows(&whole["curve.txt"]).len() > 100
        },
        &(left.keys().collect::<Vec<_>>(), &a["boxes"]),
    );
    let gone = k.t.folder.join("no such folder").join("curve.txt");
    let a = k.go("trace_save_txt", json!({ "path": gone.to_string_lossy() }));
    c.check(
        "tracer: a file that can't be saved is said with its path, in words",
        a["boxes"][0]["words"].as_str().is_some_and(|w| w.contains("no such folder") && !w.contains("os error")),
        &a["boxes"],
    );
    c.done();
}
