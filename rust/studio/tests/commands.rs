//! Make an EQ's other commands, each on a studio of its test's own: the opening (notices, a damaged History, the lists,
//! AutoEQ Local's files brought over, a new copy's samples), the EQ's numbers on the newest curves and what follows an
//! edit, the Guide's example (and 1.7.17's, from the fixture), an EQ file's and a profile's EQ, the settings boxes, Use
//! (of a found file as either kind, of a database entry), Save as a target, the move from older copies' places, Add… by
//! path, This PC's list after a change, Copy into History, a History that can't be read, curves and a run that can't be
//! made, a run's time learned, the run's state and the main page's snapshot.

mod common;

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use common::{curve, filters, studio};
use serde_json::{Value as J, json};
use studio::eq::{Edit, EditFollower, LiveWrite, ProfileFiles, Studio};
use winsys::clipboard::Clipboard;

#[test]
fn opening_make_an_eq() {
    let mut c = testkit::checks();
    let t = studio("opening");
    let history = t.folder.join("data").join("eq").join("history.json");
    base::files::make_folder(history.parent().unwrap()).unwrap();
    base::files::write_atomic(&history, b"[{not json").unwrap();
    // The lists load on a thread of their own: their news says when the load has ended.
    let (news, heard) = std::sync::mpsc::channel();
    t.studio.lists.on_change(move |n| {
        let _ = news.send(*n);
    });
    let opened = t.must("eq_open", json!({}));
    let said = "Couldn't read history.json. Backed up as history.json.bad and created a new file.";
    c.check(
        "opening: a damaged history.json is set aside, said once in the opening's notices and told to the page",
        opened["notices"]["set_aside"] == json!([said])
            && opened["history"] == json!([])
            && t.events.of("set-aside") == [json!({ "words": said })]
            && t.folder.join("data").join("eq").join("history.json.bad").is_file(),
        &(&opened["notices"], t.events.all()),
    );
    c.check(
        "opening: the words are said once (notices_take has nothing left)",
        t.must("notices_take", json!({})) == json!([]),
        &t.must("notices_take", json!({})),
    );
    c.check(
        "opening: the Targets and Measurements folders are made, the state and the file types of Save filters come \
         with it, and nothing is brought over in a test copy",
        opened["state"]["inputs"]["targets"].as_array().is_some_and(|x| x.len() == 1)
            && opened["state"]["formats"] == json!(exports::FORMATS)
            && opened["notices"]["imported"].is_null(),
        &opened["notices"],
    );
    let end = std::time::Instant::now() + testkit::seconds(5.0);
    while t.studio.lists.status().loading
        && heard.recv_timeout(end.saturating_duration_since(std::time::Instant::now())).is_ok()
    {}
    let lists = t.studio.lists.status();
    c.check(
        "opening: the online lists are asked to load (offline: from this PC's copy)",
        !lists.loading && lists.count > 0,
        &(lists.loading, lists.count),
    );
    c.done();
}

/// A follower that keeps every edit it was handed, and answers as the live edit would.
#[derive(Default)]
struct Kept(Mutex<Vec<Edit>>);

impl EditFollower for Kept {
    fn edited(&self, _studio: &Studio, edit: &Edit) -> Option<LiveWrite> {
        self.0.lock().unwrap().push(edit.clone());
        Some(LiveWrite { say: Some("written".to_owned()), undo: true })
    }
}

#[test]
fn the_eq_s_numbers_and_an_edit() {
    let mut c = testkit::checks();
    let t = studio("numbers");
    let none = t.must("eq_numbers", json!({ "filters": filters() }));
    c.check(
        "numbers: with no curves, the EQ on 480 frequencies from 20 Hz to 20 kHz, and no error",
        none["f"].as_array().map(Vec::len) == Some(480)
            && none["rms"].is_null()
            && none["n"] == 2
            && none["max_q"] == 2.0
            && none["max_boost"] == 3.0,
        &(&none["n"], &none["rms"]),
    );
    let s = t.must("eq_state", json!({}))["settings"].clone();
    let curves = t.must("eq_curves", json!({ "settings": s }));
    let flat = t.must("eq_numbers", json!({ "filters": [], "settings": s }));
    let rms = flat["rms"].as_f64().unwrap_or(f64::NAN);
    c.check(
        "numbers: no filters give the error without EQ, a pre-amp of 0 and the measurement as it is",
        (rms - curves["no_eq_rms"].as_f64().unwrap_or(0.0)).abs() < 1e-9
            && flat["preamp"] == 0.0
            && flat["with_eq"] == curves["meas"],
        &(rms, &curves["no_eq_rms"]),
    );
    let eq = t.must("eq_numbers", json!({ "filters": filters(), "settings": s }));
    let raw = eq["preamp_raw"].as_f64().unwrap_or(0.0);
    let off = json!([{ "type": "PK", "freq": 3000, "gain": 3, "q": 2, "enabled": false }]);
    let off = t.must("eq_numbers", json!({ "filters": off, "settings": s }));
    c.check(
        "numbers: the pre-amp is minus the EQ's highest boost, rounded down to 0.1 dB as saved; a switched-off filter \
         counts for nothing",
        raw < 0.0
            && eq["preamp"].as_f64() == Some((raw * 10.0 + 1e-9).floor() / 10.0)
            && eq["n"] == 2
            && off["n"] == 0
            && off["rms"] == flat["rms"],
        &(&eq["preamp"], raw, &off["n"]),
    );
    let kept = Arc::new(Kept::default());
    t.studio.follow_edits(kept.clone());
    let edited = t.must("eq_edit", json!({ "id": "run 1 #3", "filters": filters(), "preamp": -4, "settings": s }));
    let edits = kept.0.lock().unwrap().clone();
    c.check(
        "edit: the numbers, and the edit handed on (the EQ shown, its filters, its pre-amp) with what the live edit says",
        edited["rms"] == eq["rms"] && edited["live"] == json!({ "say": "written", "undo": true }) && edits.len() == 1
            && edits[0].id.as_deref() == Some("run 1 #3") && edits[0].filters.len() == 2 && edits[0].preamp == Some(-4.0),
        &edits,
    );
    let example = t.must("eq_example_filters", json!({ "settings": s }));
    let freqs: Vec<f64> = example.as_array().into_iter().flatten().filter_map(|f| f["freq"].as_f64()).collect();
    c.check(
        "the Guide's example result: up to 8 peaking filters from your files, by frequency, within the fit range",
        !freqs.is_empty()
            && freqs.len() <= 8
            && freqs.windows(2).all(|w| w[0] <= w[1])
            && freqs.iter().all(|f| *f <= 10000.0)
            && example
                .as_array()
                .into_iter()
                .flatten()
                .all(|f| f["type"] == "PK" && f["gain"].as_f64().is_some_and(|g| (-12.0..=6.0).contains(&g))),
        &example,
    );
    c.done();
}

/// A follower that keeps every edit it was handed and has nothing to say, as Listen's Selected EQ follows edits.
#[derive(Default)]
struct Heard(Mutex<Vec<Edit>>);

impl EditFollower for Heard {
    fn edited(&self, _studio: &Studio, edit: &Edit) -> Option<LiveWrite> {
        self.0.lock().unwrap().push(edit.clone());
        None
    }
}

#[test]
fn every_follower_is_handed_each_edit() {
    let mut c = testkit::checks();
    let t = studio("followers");
    let listen = Arc::new(Heard::default());
    let live = Arc::new(Kept::default());
    t.studio.follow_edits(listen.clone());
    t.studio.follow_edits(live.clone());
    let edited = t.must("eq_edit", json!({ "id": "run 1 #2", "filters": filters(), "preamp": -3 }));
    let (heard, kept) = (listen.0.lock().unwrap().clone(), live.0.lock().unwrap().clone());
    c.check(
        "edit: every follower is handed each edit (Listen's Selected EQ and the live write both), and the one with \
         words answers",
        heard.len() == 1
            && kept.len() == 1
            && heard[0] == kept[0]
            && edited["live"] == json!({ "say": "written", "undo": true }),
        &(heard.len(), kept.len(), &edited["live"]),
    );
    c.done();
}

/// Two numbers of the answers, the same within 1e-9.
fn near(a: &J, b: &J) -> bool {
    a.as_f64().zip(b.as_f64()).is_some_and(|(x, y)| (x - y).abs() < 1e-9)
}

#[test]
fn the_curves_shown_are_the_newest_asked_for() {
    let mut c = testkit::checks();
    let t = studio("newest curves");
    let st = t.must("eq_state", json!({}));
    let all = st["settings"].clone();
    let names: Vec<J> =
        st["inputs"]["measurements"].as_array().into_iter().flatten().map(|m| m["name"].clone()).collect();
    let mut one = all.clone();
    one["files"]["excluded"] = J::Array(names[1..].to_vec());
    let newer = t.must("eq_curves", json!({ "settings": one, "seq": 2 }));
    let late = t.must("eq_curves", json!({ "settings": all, "seq": 1 }));
    let numbers = t.must("eq_numbers", json!({ "filters": [], "settings": one }));
    let edited = t.must("eq_edit", json!({ "filters": [], "settings": one }));
    c.check(
        "curves: an older request answered after a newer one is not the curves shown, so the EQ's numbers stay on \
         the newest (EQ-GRAPH-22)",
        late["seq"] == 1
            && newer["no_eq_rms"] != late["no_eq_rms"]
            && near(&numbers["rms"], &newer["no_eq_rms"])
            && near(&edited["rms"], &newer["no_eq_rms"])
            && numbers["with_eq"] == newer["meas"],
        &(&newer["no_eq_rms"], &late["no_eq_rms"], &numbers["rms"]),
    );
    let mut none = all.clone();
    none["files"]["excluded"] = J::Array(names.clone());
    let failed = t.ask("eq_curves", json!({ "settings": none, "seq": 3 }));
    let after = t.must("eq_numbers", json!({ "filters": [], "settings": one }));
    let example = t.must("eq_example_filters", json!({ "settings": one }));
    c.check(
        "curves: when the newest request fails, the graph shows no curves, and the EQ's numbers have no error",
        failed.is_err() && after["rms"].is_null() && after["with_eq"].is_null() && example == json!([]),
        &(&failed, &after["rms"]),
    );
    t.must("eq_open", json!({}));
    let again = t.must("eq_curves", json!({ "settings": one, "seq": 1 }));
    let reopened = t.must("eq_numbers", json!({ "filters": [], "settings": one }));
    c.check(
        "curves: a page made again counts its requests from 1 after it opens Make an EQ",
        near(&reopened["rms"], &again["no_eq_rms"]),
        &(&again["no_eq_rms"], &reopened["rms"]),
    );
    c.done();
}

/// A profile of the switcher's, as eq_read_profile asks for it.
struct OneProfile(PathBuf);

impl ProfileFiles for OneProfile {
    fn profile_file(&self, id: &str) -> Option<(String, PathBuf)> {
        (id == "p1").then(|| ("EarPods".to_owned(), self.0.clone()))
    }
}

#[test]
fn an_eq_file_pasted_text_and_a_profile() {
    let mut c = testkit::checks();
    let t = studio("eq text");
    let pasted = t.must(
        "eq_read_filters",
        json!({ "text": "Preamp: -3 dB\nFilter 1: ON PK Fc 100 Hz Gain 3 dB Q 1\nFilter 2: ON HP Fc 30 Hz" }),
    );
    c.check(
        "EQ text: pasted lines read as Equalizer APO plays them, what an EQ here can't hold named",
        pasted["filters"].as_array().map(Vec::len) == Some(1)
            && pasted["preamp"] == -3.0
            && pasted["left_out"] == json!(["a high-pass filter"])
            && pasted["format"] == "Equalizer APO",
        &pasted,
    );
    let file = t.folder.join("eq.txt");
    base::files::write_atomic(&file, b"Filter: ON PK Fc 1000 Hz Gain -2 dB Q 1").unwrap();
    let read = t.must("eq_read_filters", json!({ "path": file.to_string_lossy() }));
    let missing = t.ask("eq_read_filters", json!({ "path": t.folder.join("none.txt").to_string_lossy() }));
    let no_text = t.ask("eq_read_filters", json!({}));
    let huge = t.must(
        "eq_read_filters",
        json!({ "text": "Preamp: 1e308 dB\nPreamp: 1e308 dB\nFilter: ON PK Fc 1000 Hz Gain -2 dB Q 1" }),
    );
    c.check(
        "EQ text: an EQ file read by its path; a file that can't be read and no text are said in plain words; a \
         pre-amp too large to use is named, not sent as nothing",
        read["filters"][0]["freq"] == 1000.0
            && missing
                .as_ref()
                .is_err_and(|e| e.starts_with("Couldn't read the file: [Errno 2] No such file or directory: "))
            && no_text.as_ref().is_err_and(|e| e == "Missing text")
            && huge["preamp"].is_null()
            && huge["left_out"] == json!(["a Preamp line too large to use"]),
        &(missing, no_text, &huge),
    );
    let gone = t.folder.join("none.txt");
    let for_listen = t.ask("eq_read_filters", json!({ "path": gone.to_string_lossy(), "listen": true }));
    c.check(
        "EQ text: an EQ file that can't be read for Listen's EQs to compare is said in Listen's words",
        for_listen
            == Err(format!(
                "Couldn't read file: [Errno 2] No such file or directory: {}",
                base::words::repr(&gone.to_string_lossy())
            )),
        &for_listen,
    );
    let before = t.must("eq_read_profile", json!({ "id": "p1" }));
    let profile = testkit::session().apo_config.join("EarPods.txt");
    t.studio.set_profile_files(Arc::new(OneProfile(profile)));
    let eq = t.must("eq_read_profile", json!({ "id": "p1" }));
    let unknown = t.must("eq_read_profile", json!({ "id": "p2" }));
    t.studio.set_profile_files(Arc::new(OneProfile(t.folder.join("gone.txt"))));
    let gone = t.ask("eq_read_profile", json!({ "id": "p1" }));
    c.check(
        "a profile as an EQ by hand: its name and its EQ (the switched-off filter kept off); an unknown profile is \
         nothing; a file gone says so",
        before.is_null()
            && unknown.is_null()
            && eq["name"] == "EarPods"
            && eq["preamp"] == -26.7
            && eq["filters"].as_array().map(Vec::len) == Some(3)
            && eq["filters"][2]["enabled"] == false
            && gone
                .as_ref()
                .is_err_and(|e| e.starts_with("Couldn't read the profile file: [Errno 2] No such file or directory:")),
        &(&eq, gone),
    );
    c.done();
}

#[test]
fn the_settings_boxes() {
    let mut c = testkit::checks();
    let t = studio("boxes");
    let s = t.must("eq_state", json!({}))["settings"].clone();
    let typed = t.must(
        "form_typed",
        json!({ "form": "settings", "path": "best_fit.q_min", "kind": "num", "text": "40", "settings": s }),
    );
    let fine = t.must("form_typed", json!({ "form": "settings", "path": "best_fit.filter_counts", "kind": "intlist", "text": "4-6", "settings": s }));
    let pair = t.must(
        "form_typed",
        json!({ "form": "settings", "path": "scoring.band_hz.0", "kind": "num", "text": "12000", "settings": s }),
    );
    c.check(
        "boxes: a value past its limit or its pair is red with the reason; a list is read",
        typed == json!({ "do": "bad", "words": "Allowed: 0.03 to 27" })
            && fine == json!({ "do": "use", "value": [4, 5, 6] })
            && pair == json!({ "do": "bad", "words": "Must be less than 10000 Hz" }),
        &(typed, fine, pair),
    );
    let left = t.must(
        "form_left",
        json!({ "form": "settings", "path": "best_fit.gain_min", "kind": "num", "text": "-40", "settings": s }),
    );
    let emptied = t.must(
        "form_left",
        json!({ "form": "settings", "path": "best_fit.q_min", "kind": "num", "text": "", "settings": s }),
    );
    c.check(
        "boxes: leaving a value past a limit moves it to the limit and says so; an emptied box shows the value in use",
        left == json!({ "value": -16, "show": "-16", "say": "Adjusted to -16 (allowed: -16 to 0 dB)" })
            && emptied == json!({ "value": null, "show": "0.5", "say": null }),
        &(left, emptied),
    );
    let up = t.must(
        "form_step",
        json!({ "form": "settings", "path": "best_fit.gain_min", "text": "-12", "n": 1, "settings": s }),
    );
    let adjust = t.must(
        "form_step",
        json!({ "form": "adjust", "path": "target_adjust.bass_gain", "text": "0", "n": -1, "settings": s }),
    );
    let no_step =
        t.must("form_step", json!({ "form": "editor", "path": "edit.q", "text": "1", "n": 1, "settings": {} }));
    let tone = t.must("form_typed", json!({ "form": "tone", "path": "tone.from", "kind": "num", "text": "3000", "settings": { "tone": { "from": 100, "to": 2000 } } }));
    let no_form = t.ask("form_typed", json!({ "path": "edit.q", "kind": "num", "text": "1" }));
    c.check(
        "boxes: ↑ ↓ step a box of Settings and of Adjust the target by their steps; a box with no step does nothing; \
         Listen's tone keeps From at most To; a form not named is said",
        up == json!({ "do": "use", "text": "-11", "value": -11 })
            && adjust == json!({ "do": "use", "text": "-0.5", "value": -0.5 })
            && no_step == json!({ "do": "nothing" })
            && tone == json!({ "do": "bad", "words": "Must be at most 2000 Hz" })
            && no_form.as_ref().is_err_and(|e| e == "Missing form"),
        &(up, adjust, no_step, tone, no_form),
    );
    c.done();
}

#[test]
fn use_preview_and_save_as_a_target() {
    let mut c = testkit::checks();
    let t = studio("use and save");
    let st = t.must("eq_state", json!({}));
    let s = st["settings"].clone();
    let target = st["inputs"]["active_target"].clone();
    let measurements: Vec<J> =
        st["inputs"]["measurements"].as_array().unwrap().iter().map(|m| m["name"].clone()).collect();
    let used =
        t.must("files_use", json!({ "src": "app", "kind": "measurement", "names": [measurements[0]], "settings": s }));
    let ticked: Vec<&J> =
        used["inputs"]["measurements"].as_array().unwrap().iter().filter(|m| m["included"] == true).collect();
    c.check(
        "use: a file of the app used again puts only it in use (no new file), the file choice before kept for Undo",
        used["created"] == json!([])
            && used["names"] == json!([measurements[0]])
            && ticked.len() == 1
            && used["before"]["excluded"] == json!([]),
        &used,
    );
    let pc = t.ask("files_use", json!({ "src": "pc", "id": "nope", "settings": s }));
    let db = t.ask("files_use", json!({ "src": "db", "id": "nope", "settings": s }));
    c.check(
        "use: a This PC row or a database entry no longer in the lists says what to do",
        pc.as_ref().is_err_and(|e| e == library::NOT_IN_LIST) && db.as_ref().is_err_and(|e| e == databases::NOT_FOUND),
        &(&pc, &db),
    );
    c.check(
        "texts: they name Find, Sources and This PC as the page's controls are named, with no \"…\"",
        pc == Err("File not in the This PC list. Run Search again in Find › Sources › This PC, then retry.".to_owned())
            && db
                == Err(
                    "Entry not found in the database lists. Click Update the lists in Find › Sources, then try again."
                        .to_owned(),
                )
            && databases::NO_DATA == "Database data is missing. Click Update the lists in Find › Sources.",
        &(pc, db, databases::NO_DATA),
    );
    t.studio.lists.refresh_now(&t.studio.lists.sites_for(&s_value(&s)), false);
    let entry = t.studio.lists.items().iter().find(|e| e.link.as_deref().is_some_and(|l| !l.is_empty())).cloned();
    let list_only = entry.as_ref().map(|e| {
        (
            t.must("files_use", json!({ "src": "db", "id": e.id, "settings": s })),
            t.must("eq_preview", json!({ "src": "db", "id": e.id, "settings": s })),
        )
    });
    c.check(
        "use and preview: an entry of a list-only database answers the entry to trace from its website, with Find's words",
        list_only.as_ref().is_some_and(|(u, p)| {
            let e = entry.as_ref().unwrap();
            u["list_only"]["id"] == e.id.as_str() && p["list_only"]["message"] == databases::browse_note(&e.site).as_str()
        }),
        &list_only,
    );

    let no_name = t.ask("target_save", json!({ "name": "  ", "settings": s }));
    let nothing = t.ask("target_save", json!({ "name": "Mine", "settings": s }));
    let mut adjusted = s.clone();
    adjusted["target_adjust"]["bass_gain"] = json!(4.0);
    let saved = t.must("target_save", json!({ "name": "Mine", "settings": adjusted }));
    let rec = serde_json::to_value(t.studio.store.sources.read().get("Mine.csv")).unwrap_or_default();
    let text = std::fs::read_to_string(t.folder.join("Targets").join("Mine.csv")).unwrap_or_default();
    let stem = target.as_str().unwrap_or("").trim_end_matches(".csv");
    c.check(
        "save as a target: \"Enter a target name\", \"No target adjustments to save\"; saved as \"<name>.csv\", in use, \
         the adjustments back to 0, recorded with the original target's rig as \"your adjusted <target>\"",
        no_name.as_ref().is_err_and(|e| e == "Enter a target name") && nothing.as_ref().is_err_and(|e| e == "No target adjustments to save")
            && saved["name"] == "Mine.csv" && saved["settings"]["files"]["active_target"] == "Mine.csv"
            && saved["settings"]["target_adjust"]["bass_gain"] == 0.0 && saved["before"]["target_adjust"]["bass_gain"] == 4.0
            && text.replace("\r\n", "\n").starts_with("frequency,raw\n20.00,") && text.lines().count() == 481
            && rec == json!({ "site": format!("your adjusted {stem}"), "rig": "5128" }),
        &(no_name, nothing, &saved["name"], rec),
    );
    c.done();
}

#[test]
fn the_move_from_older_copies_places() {
    let mut c = testkit::checks();
    let t = studio("older places");
    let old = t.folder.join("old copy");
    let from = old.join("inputs").join("measurement");
    base::files::make_folder(&from).unwrap();
    base::files::write_atomic(&from.join("Old IEM L.txt"), curve().as_bytes()).unwrap();
    base::files::write_atomic(&t.folder.join("Measurements").join("Clash.txt"), b"mine").unwrap();
    base::files::write_atomic(&from.join("Clash.txt"), curve().as_bytes()).unwrap();
    let bases = [old.clone()];
    let none = studio::files::files_old_places(&t.studio).unwrap();
    let offer = studio::files::files_old_places_in(&t.studio, Some(&bases));
    c.check(
        "your files: a test copy is offered no move; an older copy's folder is offered with how many files it holds",
        !none.offer
            && offer.offer
            && offer.count == 2
            && offer.places == [old.join("inputs").to_string_lossy().into_owned()],
        &(none, &offer),
    );
    let later = studio::files::files_move_old_in(
        &t.studio,
        serde_json::from_value(json!({ "choice": "later" })).unwrap(),
        Some(&bases),
    )
    .unwrap();
    let moved = studio::files::files_move_old_in(
        &t.studio,
        serde_json::from_value(json!({ "choice": "move" })).unwrap(),
        Some(&bases),
    )
    .unwrap();
    let m = t.folder.join("Measurements");
    c.check(
        "your files: \"later\" moves nothing; a move never replaces a file (the other kept as \"(2)\") and answers its counts",
        later.moved.moved == 0 && moved.moved.moved == 2 && moved.moved.renamed == 1 && moved.moved.highest == 2
            && m.join("Old IEM L.txt").is_file() && m.join("Clash (2).txt").is_file()
            && std::fs::read(m.join("Clash.txt")).unwrap_or_default() == b"mine",
        &(later, moved),
    );
    c.done();
}

#[test]
fn copy_kept_in_history_and_the_snapshot() {
    let mut c = testkit::checks();
    let t = studio("copy and snapshot");
    let entry = json!({ "key": "copy-1", "filters": filters(), "device": "IEM", "saved": true });
    let copied = t.must("eq_copy", json!({ "filters": filters(), "preamp": -3, "entry": entry }));
    let own = t.must("eq_copy", json!({ "filters": filters(), "preamp": -3 }));
    let bad = t.ask("eq_copy", json!({ "filters": [{ "type": "XX", "freq": 1000, "gain": 1, "q": 1 }], "preamp": -3 }));
    c.check(
        "copy: kept in History with its entry; History's own Copy adds nothing; a filter that can't be is named",
        copied["history"]["keys"] == json!(["copy-1"])
            && copied["history"]["entry"]["saved"] == true
            && own["history"].is_null()
            && t.must("hist_list", json!({}))["entries"].as_array().map(Vec::len) == Some(1)
            && bad.as_ref().is_err_and(|e| e == "Filter 1: unknown type “XX” (use PK, LSQ, or HSQ)"),
        &(copied, bad),
    );
    let idle = t.must("run_state", json!({}));
    c.check("run: before any run, its state is idle", idle["status"] == "idle" && idle["id"].is_null(), &idle);
    let empty = t.must("session_load", json!({}));
    t.must("session_save", json!({ "runs": [1, 2], "shown": 1 }));
    c.check(
        "the main page's snapshot: none at first, then kept as the page saved it (in memory only)",
        empty.is_null() && t.must("session_load", json!({})) == json!({ "runs": [1, 2], "shown": 1 }),
        &empty,
    );
    let part = t.studio.part(|_| 41usize);
    let again = t.studio.part(|_| 0usize);
    c.check("a part's own state is made once and kept by its type", *part == 41 && *again == 41, &again);
    c.done();
}

/// The page's settings as the app holds them.
fn s_value(s: &J) -> base::pyjson::Value {
    base::pyjson::loads(&s.to_string()).unwrap_or_default()
}

#[test]
fn files_added_by_their_path() {
    let mut c = testkit::checks();
    let t = studio("files by path");
    let s = t.must("eq_state", json!({}))["settings"].clone();
    let file = t.folder.join("Picked target.txt");
    base::files::write_atomic(&file, curve().as_bytes()).unwrap();
    let added = t.must("files_add", json!({ "paths": [file.to_string_lossy()], "settings": s }));
    let gone = t.folder.join("Gone.txt");
    let missing = t.must("files_add", json!({ "paths": [gone.to_string_lossy()], "settings": s }));
    let not_text = t.ask("files_add", json!({ "paths": [5], "settings": s }));
    let not_read = |p: &std::path::Path, name: &str| {
        format!("Couldn't add {name}: [Errno 2] No such file or directory: {}", base::words::repr(&p.to_string_lossy()))
    };
    c.check(
        "add: files of this PC added by their path (a target by its name, put in use); one that can't be read is said \
         with its name in Python's words",
        added["kind"] == "target"
            && added["names"] == json!(["Picked target.txt"])
            && added["inputs"]["active_target"] == "Picked target.txt"
            && added["said"] == json!([])
            && missing["names"] == json!([])
            && missing["said"] == json!([not_read(&gone, "Gone.txt")])
            && missing["name"] == ""
            && not_text.as_ref().is_err_and(|e| e == "Missing paths"),
        &(&added["names"], &missing["said"], not_text),
    );
    let picked = t.folder.join("Picked IEM L.txt");
    base::files::write_atomic(&picked, curve().as_bytes()).unwrap();
    let gone_r = t.folder.join("Gone R.txt");
    let set = t.must(
        "files_add",
        json!({ "kind": "measurement", "paths": [picked.to_string_lossy(), gone_r.to_string_lossy()], "settings": s }),
    );
    let m = t.folder.join("Measurements");
    c.check(
        "add: of measurement files picked together, those that can be read are added as one set and ticked; each \
         other one is said (EQ-FILES-08, 09)",
        set["names"] == json!(["Picked IEM L.txt"])
            && set["said"] == json!([not_read(&gone_r, "Gone R.txt")])
            && m.join("Picked IEM L.txt").is_file()
            && set["inputs"]["measurements"]
                .as_array()
                .into_iter()
                .flatten()
                .any(|r| r["name"] == "Picked IEM L.txt" && r["included"] == true),
        &(&set["names"], &set["said"]),
    );
    let ticked = |a: &J| -> Vec<J> {
        let rows = a["inputs"]["measurements"].as_array().cloned().unwrap_or_default();
        rows.into_iter().filter(|m| m["included"] == true).map(|m| m["name"].clone()).collect()
    };
    let right = t.folder.join("Picked IEM R.txt");
    base::files::write_atomic(&right, curve().as_bytes()).unwrap();
    let both = t.must(
        "files_add",
        json!({ "kind": "measurement", "paths": [right.to_string_lossy()], "settings": set["settings"] }),
    );
    c.check(
        "add: a measurement added is the one in use, not averaged with the headphone in use before it; its other \
         channel added after it joins it",
        ticked(&set) == ["Picked IEM L.txt"] && ticked(&both) == ["Picked IEM L.txt", "Picked IEM R.txt"],
        &(ticked(&set), ticked(&both)),
    );
    let few = t.folder.join("Few target.txt");
    base::files::write_atomic(&few, b"20 80\n1000 80\n").unwrap();
    let other = t.folder.join("Other target.txt");
    base::files::write_atomic(&other, curve().as_bytes()).unwrap();
    let targets = t.must(
        "files_add",
        json!({ "kind": "target", "paths": [few.to_string_lossy(), other.to_string_lossy()], "settings": s }),
    );
    let (a, b) = (t.folder.join("A IEM L.txt"), t.folder.join("A IEM R.txt"));
    base::files::write_atomic(&a, b"20 80\n1000 80\n").unwrap();
    base::files::write_atomic(&b, curve().as_bytes()).unwrap();
    let bad_set = t.must(
        "files_add",
        json!({ "kind": "measurement", "paths": [a.to_string_lossy(), b.to_string_lossy()], "settings": s }),
    );
    c.check(
        "add: targets picked together are added each on its own, the last one in use; one that can't be added is said \
         once with its name, a set with all its names",
        targets["names"] == json!(["Other target.txt"])
            && targets["inputs"]["active_target"] == "Other target.txt"
            && targets["said"]
                == json!(["Couldn't add Few target.txt: only 2 frequency/dB points found (at least 32 required)"])
            && bad_set["names"] == json!([])
            && bad_set["said"]
                == json!([
                    "Couldn't add A IEM L.txt, A IEM R.txt: A IEM L.txt: only 2 frequency/dB points found (at least \
                     32 required)"
                ])
            && !m.join("A IEM R.txt").exists(),
        &(&targets["said"], &bad_set["said"]),
    );
    c.done();
}

#[test]
fn a_history_that_cant_be_read() {
    let mut c = testkit::checks();
    let t = studio("history unreadable");
    let history = t.folder.join("data").join("eq").join("history.json");
    base::files::make_folder(&history).unwrap();
    let opened = t.ask("eq_open", json!({}));
    c.check(
        "opening: a History that can't be read opens Make an EQ all the same, with History empty (as 1.7.17)",
        opened.as_ref().is_ok_and(|o| o["history"] == json!([]) && o["state"]["inputs"]["targets"].is_array()),
        &opened,
    );
    let said = format!("[Errno 13] Permission denied: {}", base::words::repr(&history.to_string_lossy()));
    let listed = t.ask("hist_list", json!({}));
    let added = t.ask("hist_add", json!({ "entry": { "key": "k-1", "filters": filters() } }));
    c.check(
        "History: one that can't be read is said in Python's words, naming the file",
        listed.as_ref().err() == Some(&said) && added.as_ref().err() == Some(&said),
        &(listed, added),
    );
    let entry = json!({ "key": "copy-1", "filters": filters(), "device": "IEM", "saved": true });
    let copied = t.ask("eq_copy", json!({ "filters": filters(), "preamp": -3, "entry": entry }));
    let apo = "Preamp: -3.0 dB\r\nFilter 1: ON PK Fc 1000 Hz Gain -2.0 dB Q 1.000\r\n";
    let refused =
        t.ask("eq_copy", json!({ "filters": [filters()[0].clone()], "preamp": -3, "entry": { "filters": "x" } }));
    c.check(
        "copy: the text is copied when History can't keep it, and History's words come with the answer",
        copied.as_ref().is_ok_and(|a| a["history"].is_null() && a["history_error"] == json!(said))
            && refused.as_ref().is_ok_and(|a| a["history"].is_null() && a["history_error"] == "EQ has no name")
            && t.clipboard.text().as_deref() == Some(apo),
        &(copied, refused, t.clipboard.text()),
    );
    c.done();
}

#[test]
fn the_curves_and_a_run_that_cant_be_made() {
    let mut c = testkit::checks();
    let t = studio("curves refused");
    let s = t.must("eq_state", json!({}))["settings"].clone();
    let mut high = common::small(s.clone());
    high["scoring"]["band_hz"] = json!([19900, 19950]);
    let curves = t.must("eq_curves", json!({ "settings": high }));
    let no_mode = t.ask("run_start", json!({ "settings": high }));
    let started = t.must("run_start", json!({ "mode": "best_fit", "settings": high }));
    let ended = t.ended(&started["id"], testkit::seconds(30.0));
    let state = t.must("run_state", json!({}));
    c.check(
        "curves: a fit range between two points of the curves is said on the graph and by Calculate in the same \
         words, which a run ends with (BE-CURV-04, BE-RUN-06); a run without its method is refused (BE-RUN-01)",
        curves["band_problem"]
            == "Frequency range (19900–19950 Hz) is too narrow and needs at least 2 curve points. Widen the range."
            && curves["no_eq_rms"].is_null()
            && no_mode.as_ref().err().map(String::as_str) == Some("Missing EQ method")
            && ended.as_ref().is_some_and(|e| e["status"] == "error" && e["message"] == curves["band_problem"])
            && state["status"] == "error"
            && state["message"] == curves["band_problem"],
        &(&curves["band_problem"], &no_mode, &ended),
    );
    let m = t.folder.join("Measurements");
    let mut absurd = String::new();
    for k in 0..40 {
        absurd.push_str(&format!("{} 1e308\n", 20 * (k + 1)));
    }
    base::files::write_atomic(&m.join("Absurd.txt"), absurd.as_bytes()).unwrap();
    base::files::write_atomic(&m.join("Huge.txt"), &vec![b'1'; 20_000_001]).unwrap();
    let only = |name: &str| {
        let mut one = s.clone();
        let names = t.must("eq_state", json!({}))["inputs"]["measurements"].clone();
        one["files"]["excluded"] =
            J::Array(names.as_array().into_iter().flatten().map(|r| r["name"].clone()).filter(|n| n != name).collect());
        t.ask("eq_curves", json!({ "settings": one }))
    };
    let (absurd, huge) = (only("Absurd.txt"), only("Huge.txt"));
    c.check(
        "curves: a file whose values overflow is invalid measurement data (BE-CURV-05); one over 20 MB is refused by \
         its size (BE-CURV-06)",
        absurd.as_ref().err().map(String::as_str)
            == Some("Invalid measurement data. Check that the file contains valid frequency/dB pairs.")
            && huge
                .as_ref()
                .is_err_and(|e| e.contains("the file is larger than 20 MB, so it isn't a curve or an EQ file")),
        &(&absurd, &huge),
    );
    let bad_target = t.folder.join("Targets").join("Absurd target.txt");
    base::files::copy_atomic(&m.join("Absurd.txt"), &bad_target, base::files::RETRIES).unwrap();
    let mut with_target = s.clone();
    with_target["files"]["active_target"] = json!("Absurd target.txt");
    with_target["files"]["excluded"] = json!(["Absurd.txt", "Huge.txt"]);
    let on_graph = t.ask("eq_curves", json!({ "settings": with_target }));
    let started = t.must("run_start", json!({ "mode": "best_fit", "settings": with_target }));
    let ended = t.ended(&started["id"], testkit::seconds(30.0));
    let words = "Invalid target data. Check that the file contains valid frequency/dB pairs.";
    c.check(
        "curves: a target whose values overflow is invalid target data, on the graph and as Calculate's error \
         (BE-CURV-05)",
        on_graph.as_ref().err().map(String::as_str) == Some(words)
            && ended.as_ref().is_some_and(|e| e["status"] == "error" && e["message"] == words),
        &(&on_graph, &ended),
    );
    c.done();
}

#[test]
fn a_run_s_time_is_learned() {
    let mut c = testkit::checks();
    let t = studio("time learned");
    // (one thread and fits to 16 filters: over the 1 s of counted work that a run needs to be learned from. The
    // measurement waves about its target, so the fits have work to do: a run of under 0.3 times the work counted is
    // learned from as if it took that long, and its own time would show nowhere)
    let mut s = common::small(t.must("eq_state", json!({}))["settings"].clone());
    let wave = |high: f64| -> String {
        let hz = |i: i32| 20.0 * 1000f64.powf(f64::from(i) / 400.0);
        (0..=400).map(|i| format!("{:.2} {:.3}\n", hz(i), 75.0 + high * (f64::from(i) * 0.31).sin())).collect()
    };
    for (folder, name, high) in [("Targets", "Level target.txt", 0.0), ("Measurements", "Level.txt", 5.0)] {
        base::files::write_atomic(&t.folder.join(folder).join(name), wave(high).as_bytes()).unwrap();
    }
    let names = t.must("eq_state", json!({}))["inputs"]["measurements"].clone();
    let others = names.as_array().into_iter().flatten().map(|m| m["name"].clone()).filter(|n| n != "Level.txt");
    s["files"] = json!({ "active_target": "Level target.txt", "excluded": others.collect::<Vec<_>>() });
    s["performance"]["cores"] = json!(1);
    s["best_fit"]["filter_counts"] = json!([16]);
    s["best_fit"]["q_max"] = json!([4]);
    let estimate = || t.studio.timing.estimate(&s_value(&s));
    let file = t.studio.places.cache.join("timing.json");
    let (before, none_yet) = (estimate(), !file.exists());
    let clock = std::time::Instant::now();
    let started = t.must("run_start", json!({ "mode": "best_fit", "settings": s }));
    let ended = t.ended(&started["id"], testkit::seconds(120.0));
    let took = clock.elapsed().as_secs_f64();
    let after = estimate();
    // (the estimate moves 40 % of the way to the run's own seconds, which are nearly all of this test's wait)
    let learned = before + (after - before) / 0.4;
    // (Settings to try's own, to one decimal)
    let shown = t.must("eq_auto", json!({ "settings": s }))["seconds"].as_f64().unwrap_or(f64::NAN);
    c.check(
        "run: a run's own time is kept in timing.json, and the next time estimate follows it (EQ-RUN-11)",
        none_yet
            && ended.as_ref().is_some_and(|e| e["status"] == "done")
            && file.is_file()
            && learned > took * 0.5
            && learned < took * 1.05
            && (shown - after).abs() < 0.051,
        &(before, after, learned, took, shown, none_yet, file.is_file(), &ended),
    );
    c.done();
}

/// This PC's rows of the app's own files (their paths).
fn in_app(t: &common::Test) -> Vec<String> {
    t.studio.library.items().iter().filter(|g| g.in_app).flat_map(|g| g.files.clone()).collect()
}

#[test]
fn this_pc_s_list_follows_your_files() {
    let mut c = testkit::checks();
    let t = studio("this pc follows");
    let s = t.must("eq_state", json!({}))["settings"].clone();
    let picked = t.folder.join("Followed IEM.txt");
    base::files::write_atomic(&picked, curve().as_bytes()).unwrap();
    let added =
        t.must("files_add", json!({ "kind": "measurement", "paths": [picked.to_string_lossy()], "settings": s }));
    let as_measurement = t.folder.join("Measurements").join("Followed IEM.txt").to_string_lossy().into_owned();
    let after_add = in_app(&t);
    let moved = t.must(
        "files_move",
        json!({ "kind": "measurement", "name": "Followed IEM.txt", "settings": added["settings"] }),
    );
    let as_target = t.folder.join("Targets").join("Followed IEM.txt").to_string_lossy().into_owned();
    let after_move = in_app(&t);
    let used = t.must(
        "files_use",
        json!({ "src": "app", "kind": "target", "names": ["Followed IEM.txt"], "as": "measurement",
                "settings": moved["settings"] }),
    );
    let after_use = in_app(&t);
    t.must("files_remove", json!({ "kind": "measurement", "names": used["created"], "settings": moved["settings"] }));
    let after_undo = in_app(&t);
    t.must("files_remove", json!({ "kind": "target", "name": "Followed IEM.txt", "settings": moved["settings"] }));
    let after_remove = in_app(&t);
    c.check(
        "This PC: its list has an add, a move, a Use, its Undo and a delete of your files at once (BE-FILE-15)",
        after_add.contains(&as_measurement)
            && !after_move.contains(&as_measurement)
            && after_move.contains(&as_target)
            && after_use.contains(&as_measurement)
            && !after_undo.contains(&as_measurement)
            && after_undo.contains(&as_target)
            && !after_remove.contains(&as_target)
            && !after_remove.is_empty(),
        &(after_add, after_move, after_use, after_undo, after_remove),
    );
    c.done();
}

#[test]
fn a_found_file_used_as_either_kind() {
    let mut c = testkit::checks();
    let t = studio("use as either kind");
    let st = t.must("eq_state", json!({}));
    let s = st["settings"].clone();
    let own = t.folder.join("Found");
    base::files::make_folder(&own).unwrap();
    for name in ["Found IEM L.txt", "Found IEM R.txt", "Found target.txt"] {
        base::files::write_atomic(&own.join(name), curve().as_bytes()).unwrap();
    }
    t.studio.library.scan(&[own.to_string_lossy().into_owned()]);
    let id = |name: &str| {
        t.studio.library.items().iter().find(|g| !g.in_app && g.name == name).map(|g| g.id.clone()).unwrap_or_default()
    };
    let ticked = |a: &J| -> Vec<J> {
        let rows = a["inputs"]["measurements"].as_array().cloned().unwrap_or_default();
        rows.into_iter().filter(|m| m["included"] == true).map(|m| m["name"].clone()).collect()
    };
    let target = t.must("files_use", json!({ "src": "pc", "id": id("Found target"), "settings": s }));
    c.check(
        "use: a target found on this PC is copied into the app and is the target in use, the ticked measurements as they \
         were (BE-FILE-12)",
        target["kind"] == "target"
            && target["created"] == json!(["Found target.txt"])
            && target["inputs"]["active_target"] == "Found target.txt"
            && t.folder.join("Targets").join("Found target.txt").is_file()
            && ticked(&target) == ticked(&st),
        &target,
    );
    let as_target = t.must("files_use", json!({ "src": "pc", "id": id("Found IEM"), "as": "target", "settings": s }));
    c.check(
        "use: a measurement of two files used as a target is one target, its first file only (BE-FILE-12)",
        as_target["kind"] == "target"
            && as_target["created"] == json!(["Found IEM L.txt"])
            && as_target["inputs"]["active_target"] == "Found IEM L.txt"
            && !t.folder.join("Targets").join("Found IEM R.txt").exists()
            && !t.folder.join("Measurements").join("Found IEM L.txt").exists(),
        &as_target,
    );
    let as_measurement = t.must(
        "files_use",
        json!({ "src": "pc", "id": id("Found target"), "as": "measurement", "settings": target["settings"] }),
    );
    let used =
        t.must("files_use", json!({ "src": "pc", "id": id("Found IEM"), "settings": as_measurement["settings"] }));
    c.check(
        "use: a target used as a measurement is the only one ticked, the target in use as it was; a measurement used after \
         it replaces it with its files (BE-FILE-12)",
        as_measurement["kind"] == "measurement"
            && ticked(&as_measurement) == [json!("Found target.txt")]
            && as_measurement["inputs"]["active_target"] == "Found target.txt"
            && ticked(&used) == [json!("Found IEM L.txt"), json!("Found IEM R.txt")]
            && t.folder.join("Measurements").join("Found target.txt").is_file(),
        &(&as_measurement, ticked(&used)),
    );
    // (what the page's Undo asks: the files made removed, the file choice before them)
    let mut before = used["settings"].clone();
    before["files"] = used["before"].clone();
    let undone = t.must("files_remove", json!({ "kind": "measurement", "names": used["created"], "settings": before }));
    c.check(
        "use: Undo removes only the files the Use made and puts the file choice before it back (BE-FILE-12)",
        ticked(&undone) == [json!("Found target.txt")]
            && !t.folder.join("Measurements").join("Found IEM L.txt").exists()
            && !t.folder.join("Measurements").join("Found IEM R.txt").exists()
            && own.join("Found IEM L.txt").is_file(),
        &undone,
    );
    c.done();
}

#[test]
fn a_database_entry_used_is_recorded_with_its_database() {
    let mut c = testkit::checks();
    let t = studio("database use");
    let s = t.must("eq_state", json!({}))["settings"].clone();
    let lists = &t.studio.lists;
    lists.refresh_now(&lists.sites_for(&s_value(&s)), false);
    let entry = lists
        .items()
        .iter()
        .find(|e| {
            e.kind == "measurement"
                && e.link.as_deref().is_none_or(str::is_empty)
                && lists.find_site(&e.site_url).is_some()
        })
        .cloned();
    let Some(e) = entry else {
        c.check("use: the small lists have an entry to download", false, &lists.items().len());
        return c.done();
    };
    lists.net().set_offline(false);
    // (the stand-in internet first answers nothing, which names the files' addresses; then each is a curve)
    let unserved = t.ask("files_use", json!({ "src": "db", "id": e.id, "settings": s }));
    for url in t.web.asked() {
        t.web.page(&url, &curve());
    }
    let used = t.must("files_use", json!({ "src": "db", "id": e.id, "settings": s }));
    let record = t.studio.store.sources.read();
    let names: Vec<String> =
        used["names"].as_array().into_iter().flatten().filter_map(|n| n.as_str()).map(str::to_owned).collect();
    let expected = base::pyjson::Value::Dict(
        [("site_url", &e.site_url), ("site", &e.site), ("sub", &e.sub), ("name", &e.name)]
            .into_iter()
            .map(|(k, v)| (k.to_owned(), base::pyjson::Value::from(v.as_str())))
            .collect(),
    );
    c.check(
        "use: a database entry used is downloaded, put in use and recorded with the database it came from (its site, \
         its address, its group and its name: BE-FILE-13)",
        unserved.is_err()
            && !names.is_empty()
            && names.iter().all(|n| record.get(n) == Some(&expected))
            && used["created"] == used["names"],
        &(&unserved, &used["names"], &record),
    );
    c.done();
}

#[test]
fn the_guide_s_example_as_1_7_17_worked_it_out() {
    let mut c = testkit::checks();
    let t = studio("guide example");
    let fx = common::fx();
    let mut s = fx["state"]["settings"].clone();
    s["performance"]["cores"] = json!(2);
    t.must("eq_curves", json!({ "settings": s }));
    let example = t.must("eq_example_filters", json!({ "settings": s }));
    let d = common::differ("example_filters", &example, &fx["example_filters"], 1e-6);
    c.check(
        "the Guide's example result: the filters 1.7.17 worked out from the same curves (guide_demos.demo_filters, \
         GH-D21)",
        d.is_empty(),
        &(d, &example),
    );
    c.done();
}

#[test]
fn autoeq_local_s_files_brought_over_once() {
    let mut c = testkit::checks();
    let t = common::studio_from("bring over", Some("AutoEQ Studio"), true);
    let local = t.folder.join("AutoEQ Local");
    for (file, text) in [
        (local.join("data").join("settings.json"), "{}".to_owned()),
        (local.join("inputs").join("measurement").join("Brought IEM L.txt"), curve()),
        (local.join("inputs").join("target").join("Brought target.txt"), curve()),
    ] {
        base::files::make_folder(file.parent().unwrap()).unwrap();
        base::files::write_atomic(&file, text.as_bytes()).unwrap();
    }
    let opened = t.must("eq_open", json!({}));
    let again = t.must("eq_open", json!({}));
    c.check(
        "opening: AutoEQ Local's files are brought over once and said on the status line (BE-OPEN-02)",
        opened["notices"]["imported"] == store::bring_over::imported_words(3)
            && t.folder.join("Measurements").join("Brought IEM L.txt").is_file()
            && t.folder.join("Targets").join("Brought target.txt").is_file()
            && again["notices"]["imported"].is_null(),
        &(&opened["notices"], &again["notices"]),
    );
    c.done();
}

#[test]
fn a_new_copy_gets_the_first_start_s_samples() {
    let mut c = testkit::checks();
    let t = common::studio_from("first start", Some("AutoEQ Studio"), false);
    let seed = t.folder.join("AutoEQ Studio").join("first-start");
    for file in [seed.join("Targets").join("Sample target.txt"), seed.join("Measurements").join("Sample IEM L.txt")] {
        base::files::make_folder(file.parent().unwrap()).unwrap();
        base::files::write_atomic(&file, curve().as_bytes()).unwrap();
    }
    let opened = t.must("eq_open", json!({}));
    c.check(
        "opening: a new copy gets the sample IEM and target from the program's first-start folder (BE-OPEN-03)",
        opened["state"]["inputs"]["targets"] == json!(["Sample target.txt"])
            && opened["state"]["inputs"]["measurements"][0]["name"] == "Sample IEM L.txt"
            && seed.join("Targets").join("Sample target.txt").is_file(),
        &opened["state"]["inputs"],
    );
    c.done();
}
