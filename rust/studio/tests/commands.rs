//! Make an EQ's other commands, each on a studio of its test's own: the opening (notices, a damaged History, the
//! lists), the EQ's numbers and what follows an edit, the Guide's example, an EQ file's and a profile's EQ, the
//! settings boxes, Use, Save as a target, the move from older copies' places, Copy into History, the run's state and
//! the main page's snapshot.

mod common;

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use common::{curve, filters, studio};
use serde_json::{Value as J, json};
use studio::eq::{Edit, EditFollower, LiveWrite, ProfileFiles, Studio};

#[test]
fn opening_make_an_eq() {
    let mut c = testkit::checks();
    let t = studio("opening");
    let history = t.folder.join("data").join("eq").join("history.json");
    base::files::make_folder(history.parent().unwrap()).unwrap();
    base::files::write_atomic(&history, b"[{not json").unwrap();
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
    let loaded = t.events.wait_for("never", std::time::Duration::ZERO, |_| true);
    c.check(
        "opening: the online lists are asked to load (offline: from this PC's copy)",
        loaded.is_none() && t.studio.lists.status().count > 0,
        &t.studio.lists.status().count,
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
        &(pc, db),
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
    let missing = t.ask("files_add", json!({ "paths": [gone.to_string_lossy()], "settings": s }));
    let not_text = t.ask("files_add", json!({ "paths": [5], "settings": s }));
    c.check(
        "add: files of this PC added by their path (a target by its name, put in use); one that can't be read is said \
         with its name in Python's words",
        added["kind"] == "target"
            && added["names"] == json!(["Picked target.txt"])
            && added["inputs"]["active_target"] == "Picked target.txt"
            && missing.as_ref().is_err_and(|e| {
                *e == format!(
                    "Gone.txt: [Errno 2] No such file or directory: '{}'",
                    gone.to_string_lossy().replace('\\', "\\\\")
                )
            })
            && not_text.as_ref().is_err_and(|e| e == "Missing paths"),
        &(&added["names"], missing, not_text),
    );
    c.done();
}
