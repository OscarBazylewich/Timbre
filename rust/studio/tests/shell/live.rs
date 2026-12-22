//! The live edit of an applied EQ (tests\eq_screen\test_live_edit.py's back-end checks): an EQ that a device has on
//! follows its edits into the profile's file, and Undo changes puts the file back byte for byte. The page's part
//! (Undo changes' button, the filters it puts back, the Guide stopped while it types) is W7's and W14's.

use serde_json::{Value as J, json};

use crate::kit::{KEY, Kit, kit, peak, until};

const EQ: &str = "Preamp: -3 dB\nFilter 1: ON PK Fc 1000 Hz Gain 3 dB Q 1\n";

fn profile(k: &Kit, name: &str, on: bool) -> String {
    let where_: &[(&str, &str)] = if on { &[(KEY, "on")] } else { &[] };
    k.profiles(&[(name, where_)], EQ)[0].clone()
}

/// One edit, as a box of the filters makes it: the EQ shown with its one filter's gain.
fn edit(k: &Kit, id: Option<&str>, freq: f64, gain: f64) -> J {
    let mut args = json!({ "filters": peak(freq, gain) });
    if let Some(id) = id {
        args["id"] = json!(id);
    }
    k.eq("eq_edit", args).unwrap()
}

/// A profile opened as an EQ by hand (Profiles' Edit in Make an EQ): the page's name for it.
fn open(k: &Kit, pid: &str, n: u32) -> String {
    k.eq("eq_read_profile", json!({ "id": pid })).unwrap();
    format!("profile:{pid}:{n}")
}

fn has(k: &Kit, pid: &str, words: &str) -> bool {
    String::from_utf8_lossy(&k.raw(pid)).contains(words)
}

fn undo(k: &Kit, id: &str) -> J {
    k.must("eq_live_undo", json!({ "shown": id }))
}

#[test]
fn a_profile_that_a_device_has_on_follows_the_edits() {
    let mut c = testkit::checks();
    let k = kit("live follows");
    let pid = profile(&k, "Live", true);
    let was = k.raw(&pid);
    let id = open(&k, &pid, 1);
    k.eq("eq_numbers", json!({ "filters": peak(1000.0, 3.0) })).unwrap();
    let nothing = undo(&k, &id);
    c.check(
        "live edit: a profile opened in Make an EQ changes nothing until an edit, and shows no Undo changes",
        k.raw(&pid) == was && nothing == json!({ "words": "", "done": false }),
        &nothing,
    );
    let first = edit(&k, Some(&id), 1000.0, 4.5);
    let say = first["live"]["say"].as_str().unwrap_or("").to_owned();
    let help = std::fs::read_to_string(testkit::project().join("web/src/lib/help/help-data.json")).unwrap_or_default();
    let name = k.sw(|sw| sw.profile_name(&pid));
    c.check(
        "live edit: an edit of an EQ by hand begun from a profile that a device has on goes into the profile's \
         file (its name and device kept); Undo changes shows, with its entry in Help, and one message says it",
        has(&k, &pid, "Gain 4.5 dB")
            && first["live"]["undo"] == json!(true)
            && k.active(KEY).as_deref() == Some(pid.as_str())
            && name.as_deref() == Some("Live")
            && say.starts_with("“Live” updates live as you edit.")
            && say.contains("Headset (EarPods) uses the new EQ immediately.")
            && say.ends_with("Click Undo changes to restore the previous EQ.")
            && help.contains("\"#live-apply\""),
        &(&first["live"], name),
    );
    let second = edit(&k, Some(&id), 1000.0, -2.0);
    let landed = until(5.0, || has(&k, &pid, "Gain -2.0 dB"));
    c.check(
        "live edit: the next edit goes into the file too, with no second message",
        landed && second["live"] == json!({ "say": null, "undo": true }),
        &second["live"],
    );
    let undone = undo(&k, &id);
    let again = undo(&k, &id);
    c.check(
        "live edit: Undo changes puts the profile's file back byte for byte and the filters as they were, says so, \
         and goes",
        k.raw(&pid) == was
            && undone == json!({ "words": "Restored previous EQ for “Live”", "done": true })
            && again["done"] == json!(false),
        &(undone, again),
    );
    c.done();
}

#[test]
fn a_gain_typed_in_its_box_follows() {
    let mut c = testkit::checks();
    let k = kit("live typed");
    let pid = profile(&k, "Typed", true);
    let was = k.raw(&pid);
    let id = open(&k, &pid, 1);
    let typed = edit(&k, Some(&id), 1000.0, -4.5);
    let written = has(&k, &pid, "Gain -4.5 dB") && typed["live"]["undo"] == json!(true);
    undo(&k, &id);
    c.check(
        "live edit: a gain typed in a filter's gain box goes into the file of the profile that a device has on, and \
         Undo changes puts the file back",
        written && k.raw(&pid) == was,
        &typed["live"],
    );
    c.done();
}

#[test]
fn a_profile_that_no_device_has_on_stays() {
    let mut c = testkit::checks();
    let k = kit("live spare");
    let pid = profile(&k, "Spare", false);
    let was = k.raw(&pid);
    let id = open(&k, &pid, 1);
    let edited = edit(&k, Some(&id), 1000.0, 6.0);
    c.check(
        "live edit: an edit of a profile that no device has on writes nothing (Use on device › Update saves it), \
         and no Undo changes shows",
        k.raw(&pid) == was && edited["live"]["undo"] == json!(false),
        &edited["live"],
    );
    c.done();
}

#[test]
fn the_guides_demo_writes_nothing() {
    let mut c = testkit::checks();
    let k = kit("live demo");
    let pid = profile(&k, "Demo", true);
    let was = k.raw(&pid);
    open(&k, &pid, 1);
    // (the Guide's demo edits the EQ shown without naming it: no profile is in question)
    let edited = edit(&k, None, 1000.0, 6.0);
    c.check(
        "live edit: the Guide's demo (no_trial) edits a profile that a device has on and its file stays",
        k.raw(&pid) == was && edited["live"].is_null(),
        &edited["live"],
    );
    c.done();
}

#[test]
fn after_use_on_device_and_after_update() {
    let mut c = testkit::checks();
    let k = kit("live applied");
    let id = "manual:1";
    let used = k.must(
        "eq_use_on_device",
        json!({ "device": KEY, "filters": peak(500.0, 2.0), "name": "Applied", "shown": id }),
    );
    let pid = used["id"].as_str().unwrap().to_owned();
    let applied = k.raw(&pid);
    let first = edit(&k, Some(id), 500.0, 5.5);
    c.check(
        "live edit: after Use on device, an edit of the EQ shown goes into the device's new profile",
        has(&k, &pid, "Gain 5.5 dB") && first["live"]["undo"] == json!(true),
        &first["live"],
    );
    // (Use on device › Update “Applied”: the file as the edit left it, written again)
    k.must("eq_update_profile", json!({ "id": pid, "filters": peak(500.0, 5.5), "name": "Applied", "shown": id }));
    edit(&k, Some(id), 500.0, 7.0);
    let after_update = until(5.0, || has(&k, &pid, "Gain 7.0 dB"));
    let undone = undo(&k, id);
    c.check(
        "live edit: an Update row between two edits keeps one Undo changes for all of them: the file as Use on \
         device wrote it, the filters as they were then, the profile still on",
        after_update
            && k.raw(&pid) == applied
            && undone["done"] == json!(true)
            && k.active(KEY).as_deref() == Some(pid.as_str()),
        &(after_update, undone),
    );
    c.done();
}

#[test]
fn a_result_shown_again_writes_nothing() {
    let mut c = testkit::checks();
    let k = kit("live shown again");
    // (a calculated result, edited, then put on the device; another filter count shown, then the first one again)
    edit(&k, Some("run 1:3#1"), 1000.0, 4.5);
    let pid = k.must(
        "eq_use_on_device",
        json!({ "device": KEY, "filters": peak(1000.0, 4.5), "name": "Browsed", "shown": "run 1:3#1" }),
    )["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let applied = k.raw(&pid);
    k.eq("eq_numbers", json!({ "filters": peak(800.0, 2.0) })).unwrap();
    k.eq("eq_numbers", json!({ "filters": peak(1000.0, 3.0) })).unwrap();
    let browsed = (k.raw(&pid) == applied, undo(&k, "run 1:3#2")["done"].clone());
    c.check(
        "live edit: another filter count shown and the first one again (its edit gone from the filters) writes \
         nothing into the profile that Use on device made, and shows no Undo changes",
        browsed == (true, json!(false)),
        &browsed,
    );
    let edited = edit(&k, Some("run 1:3#2"), 1000.0, 2.3);
    let changed = k.raw(&pid) != applied && edited["live"]["undo"] == json!(true);
    undo(&k, "run 1:3#2");
    c.check(
        "live edit: the next edit of that result goes into the profile, and Undo changes puts back the file as Use on \
         device wrote it",
        changed && k.raw(&pid) == applied,
        &edited["live"],
    );
    c.done();
}

#[test]
fn the_update_message_undo_after_an_edit() {
    let mut c = testkit::checks();
    let k = kit("live update undo");
    let pid = profile(&k, "Told", true);
    let was = k.raw(&pid);
    let id = "manual:2";
    // (Use on device › Update a profile › Told)
    let up = k.must(
        "eq_update_profile",
        json!({ "id": pid, "filters": peak(500.0, 2.0), "name": "From scratch", "shown": id }),
    );
    edit(&k, Some(id), 500.0, 5.5);
    let written = has(&k, &pid, "Gain 5.5 dB");
    let restored = k.must("eq_restore_profile", json!({ "undo": up["undo"] }));
    c.check(
        "live edit: the Undo of an Update row's message, after an edit went into the profile, still puts back the EQ \
         from before the update (not “modified externally”)",
        written && k.raw(&pid) == was && restored == json!("Restored previous EQ for “Told”"),
        &(written, restored),
    );
    c.done();
}

#[test]
fn a_profile_that_gets_another_eq() {
    let mut c = testkit::checks();
    let k = kit("live another eq");
    let pid = profile(&k, "Shared", true);
    let mine = open(&k, &pid, 1);
    edit(&k, Some(&mine), 1000.0, 4.5);
    let first = has(&k, &pid, "Gain 4.5 dB");
    // (another EQ put into the same profile with an Update row)
    k.must(
        "eq_update_profile",
        json!({ "id": pid, "filters": peak(500.0, 2.0), "name": "Other", "shown": "manual:3" }),
    );
    let other = k.raw(&pid);
    k.eq("eq_numbers", json!({ "filters": peak(1000.0, 4.5) })).unwrap();
    let shown = undo(&k, &mine);
    c.check(
        "live edit: after another EQ went into the profile with an Update row, the first EQ shows no Undo changes \
         (none that would say “modified externally”), and showing it writes nothing",
        first && shown == json!({ "words": "", "done": false }) && k.raw(&pid) == other,
        &shown,
    );
    c.done();
}

#[test]
fn the_same_profile_opened_twice() {
    let mut c = testkit::checks();
    let k = kit("live twice");
    let pid = profile(&k, "Twice", true);
    let was = k.raw(&pid);
    let one = open(&k, &pid, 1);
    let two = open(&k, &pid, 2);
    edit(&k, Some(&one), 1000.0, 4.5);
    let first = has(&k, &pid, "Gain 4.5 dB");
    edit(&k, Some(&two), 1000.0, 1.5);
    let second = has(&k, &pid, "Gain 1.5 dB");
    let undone = undo(&k, &two);
    c.check(
        "live edit: a profile opened twice and edited in each: Undo changes in the second puts back the file that \
         both began from, as its filters say",
        first && second && k.raw(&pid) == was && undone["done"] == json!(true),
        &(first, second, undone),
    );
    c.done();
}

#[test]
fn a_new_eq_after_the_applied_one_was_removed() {
    let mut c = testkit::checks();
    let k = kit("live removed");
    let pid = k.must(
        "eq_use_on_device",
        json!({ "device": KEY, "filters": peak(500.0, 2.0), "name": "Removed", "shown": "manual:4" }),
    )["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let applied = k.raw(&pid);
    // (the EQ that the device got removed from the runs; a new EQ by hand, edited)
    let edited = edit(&k, Some("manual:5"), 800.0, 6.0);
    c.check(
        "live edit: after the EQ that a device got was removed from the runs, an edit of a new EQ writes nothing into \
         that device's profile",
        k.raw(&pid) == applied && edited["live"].is_null(),
        &edited["live"],
    );
    c.done();
}

#[test]
fn a_write_that_fails_is_said() {
    let mut c = testkit::checks();
    let k = kit("live fails");
    let pid = profile(&k, "Locked", true);
    let id = open(&k, &pid, 1);
    let file = k.file(&pid);
    base::files::set_read_only(&file, true).unwrap();
    let edited = edit(&k, Some(&id), 1000.0, 4.5);
    let stayed = !has(&k, &pid, "Gain 4.5 dB");
    base::files::set_read_only(&file, false).unwrap();
    let say = edited["live"]["say"].as_str().unwrap_or("");
    c.check(
        "live edit: a write that fails says “Couldn't update “<name>”: <error>” and the file stays as it was",
        stayed && say.starts_with("Couldn't update “Locked”: ") && edited["live"]["undo"] == json!(false),
        &edited["live"],
    );
    c.done();
}

#[test]
fn edits_in_quick_succession_are_paced() {
    let mut c = testkit::checks();
    let k = kit("live paced");
    let pid = profile(&k, "Dragged", true);
    let was = k.raw(&pid);
    let id = open(&k, &pid, 1);
    k.events.clear();
    // (a handle dragged: an edit every 30 ms)
    for step in 1..=5 {
        edit(&k, Some(&id), 1000.0, 3.0 + f64::from(step));
    }
    let first = has(&k, &pid, "Gain 4.0 dB");
    let last = until(5.0, || has(&k, &pid, "Gain 8.0 dB"));
    let writes = k.events.of("switcher").iter().filter(|t| t["what"] == json!("profiles")).count();
    c.check(
        "live edit: edits in quick succession are written at most every 200 ms, the first at once and the last one \
         always",
        first && last && writes == 2,
        &(first, last, writes),
    );
    edit(&k, Some(&id), 1000.0, 9.0);
    let undone = undo(&k, &id);
    std::thread::sleep(studio::live::PACE + std::time::Duration::from_millis(50));
    c.check(
        "live edit: Undo changes drops an edit still waiting to be written",
        undone["done"] == json!(true) && k.raw(&pid) == was,
        &undone,
    );
    c.done();
}

/// Two filters, and the same two in the order Sort gives them; a profile's text with them, a pre-amp of its own and
/// a note, as another program writes one.
const NOTED: &str = "Preamp: -4 dB\nFilter 1: ON PK Fc 3000 Hz Gain 3 dB Q 1\nFilter 2: ON PK Fc 100 Hz Gain 2 dB Q 1\n\
                     # a note\n";

fn two(high: f64, sorted: bool) -> J {
    let (a, b) = (peak(3000.0, high)[0].clone(), peak(100.0, 2.0)[0].clone());
    if sorted { json!([b, a]) } else { json!([a, b]) }
}

fn sent(k: &Kit, id: &str, filters: J) -> J {
    k.eq("eq_edit", json!({ "id": id, "filters": filters })).unwrap()["live"].clone()
}

#[test]
fn an_edit_that_changes_no_filter_writes_nothing() {
    let mut c = testkit::checks();
    let k = kit("live nothing changed");
    let nothing = json!({ "say": null, "undo": false });
    let pid = k.profiles(&[("Mine", &[(KEY, "on")])], NOTED)[0].clone();
    let was = k.raw(&pid);
    let read = k.eq("eq_read_profile", json!({ "id": pid })).unwrap();
    let id = format!("profile:{pid}:1");
    let sorted = sent(&k, &id, two(3.0, true));
    let same = sent(&k, &id, read["filters"].clone());
    c.check(
        "live edit: Sort, or a value put back, writes nothing into a profile that a device has on (its notes and its \
         own pre-amp stay) and shows no Undo changes",
        sorted == nothing && same == nothing && k.raw(&pid) == was,
        &(&sorted, &same, String::from_utf8_lossy(&k.raw(&pid))),
    );
    let edited = sent(&k, &id, two(5.0, true));
    let written = has(&k, &pid, "Gain 5.0 dB");
    undo(&k, &id);
    let after = sent(&k, &id, two(3.0, true));
    c.check(
        "live edit: a change after Sort is written, and Sort after Undo changes writes nothing again",
        written && edited["undo"] == json!(true) && after == nothing && k.raw(&pid) == was,
        &(&edited, &after),
    );
    // (the same after Use on device and after Update a profile: the filters put there are the ones to compare)
    let used = k.must(
        "eq_use_on_device",
        json!({ "device": KEY, "filters": two(3.0, false), "name": "Applied", "shown": "manual:1" }),
    );
    let applied = used["id"].as_str().unwrap().to_owned();
    let first = k.raw(&applied);
    let one = sent(&k, "manual:1", two(3.0, true));
    let stayed = k.raw(&applied) == first;
    k.must(
        "eq_update_profile",
        json!({ "id": applied, "filters": two(6.0, false), "name": "Applied", "shown": "manual:2" }),
    );
    let second = k.raw(&applied);
    let other = sent(&k, "manual:2", two(6.0, true));
    c.check(
        "live edit: after Use on device, and after an Update row, Sort writes nothing",
        one == nothing && stayed && other == nothing && k.raw(&applied) == second,
        &(&one, &other),
    );
    c.done();
}

#[test]
fn an_eq_shown_again_after_another_was_edited() {
    let mut c = testkit::checks();
    let k = kit("live shown again by hand");
    k.endpoints(vec![crate::kit::headset(), crate::kit::speakers()]);
    let ids = k.profiles(&[("One", &[(KEY, "on")]), ("Two", &[(crate::kit::KEY2, "on")])], NOTED);
    let (one, two_) = (open(&k, &ids[0], 1), open(&k, &ids[1], 2));
    sent(&k, &one, two(5.0, false));
    sent(&k, &two_, two(7.0, false));
    // (the first EQ shown again, with its edit: Sort is no change of it, the value it began with is one)
    let raw = k.raw(&ids[0]);
    let sorted = sent(&k, &one, two(5.0, true));
    let stayed = k.raw(&ids[0]) == raw;
    let back = sent(&k, &one, two(3.0, true));
    c.check(
        "live edit: an EQ by hand shown again after another one was edited: Sort writes nothing, and the value it began \
         with goes into the file, which held the edited one",
        sorted == json!({ "say": null, "undo": false })
            && stayed
            && back["undo"] == json!(true)
            && has(&k, &ids[0], "Gain 3.0 dB"),
        &(&sorted, &back, String::from_utf8_lossy(&k.raw(&ids[0]))),
    );
    c.done();
}

#[test]
fn sort_of_a_result_shown_again() {
    let mut c = testkit::checks();
    let k = kit("live result sorted");
    // (a run of its own: two short curves, Best fit with 3 filters)
    let curve = |wave: bool| -> String {
        let db = |i: i32| if wave { 80.0 + 4.0 * (f64::from(i) / 6.0).sin() } else { 80.0 };
        (0..70).map(|i| format!("{:.2} {:.3}\n", 20.0 * 1.1f64.powi(i), db(i))).collect()
    };
    crate::kit::write(&k.studio.places.targets.join("Flat.txt"), curve(false).as_bytes());
    crate::kit::write(&k.studio.places.measurements.join("Wave.txt"), curve(true).as_bytes());
    let mut s = k.eq("eq_state", json!({})).unwrap()["settings"].clone();
    s["auto"]["enabled"] = json!(false);
    s["best_fit"]["filter_counts"] = json!([3]);
    k.eq("run_start", json!({ "mode": "best_fit", "settings": s })).unwrap();
    until(30.0, || !k.events.of("run-ended").is_empty());
    let run = k.eq("run_state", json!({})).unwrap();
    let mut own = run["result"]["results"][0]["filters"].as_array().cloned().unwrap_or_default();
    // (the result edited and put on the device; another count shown, then this one again, from its own filters)
    let mut edited = own.clone();
    edited[0]["gain"] = json!(edited[0]["gain"].as_f64().unwrap() + 1.5);
    let args = json!({ "device": KEY, "filters": edited, "name": "Edited", "shown": "run 1:1#1" });
    let pid = k.must("eq_use_on_device", args)["id"].as_str().unwrap().to_owned();
    let applied = k.raw(&pid);
    own.reverse();
    let sorted = sent(&k, "run 1:1#2", json!(own));
    let stayed = k.raw(&pid) == applied;
    own[0]["gain"] = json!(own[0]["gain"].as_f64().unwrap() - 0.5);
    let change = sent(&k, "run 1:1#2", json!(own));
    c.check(
        "live edit: a calculated result shown again from its own filters: Sort writes nothing into the profile that \
         Use on device made of its edits, and a change of it does",
        run["status"] == json!("done")
            && own.len() == 3
            && sorted == json!({ "say": null, "undo": false })
            && stayed
            && change["undo"] == json!(true)
            && k.raw(&pid) != applied,
        &(&run["status"], &run["message"], own.len(), &sorted, stayed, &change),
    );
    c.done();
}

#[test]
fn the_pre_amp_follows_the_sample_rate() {
    let mut c = testkit::checks();
    let k = kit("live sample rate");
    let pid = profile(&k, "Rate", true);
    let filters = json!([
        { "type": "HSQ", "freq": 14000, "gain": 9.0, "q": 0.7 },
        { "type": "PK", "freq": 17000, "gain": 4.0, "q": 2.0 },
    ]);
    let mut seen = Vec::new();
    for (n, rate) in [44100, 48000, 96000].into_iter().enumerate() {
        let mut s = serde_json::to_value(k.studio.load_settings().unwrap()).unwrap();
        s["site"]["sample_rate"] = json!(rate);
        k.eq("eq_save_settings", json!({ "settings": s })).unwrap();
        let id = open(&k, &pid, n as u32);
        let got = k.eq("eq_edit", json!({ "id": id, "filters": filters, "settings": s })).unwrap();
        let line = format!("Preamp: {:.1} dB", got["preamp"].as_f64().unwrap());
        seen.push((rate, has(&k, &pid, &line), line, String::from_utf8_lossy(&k.raw(&pid)).into_owned()));
        undo(&k, &id);
    }
    let lines: std::collections::HashSet<&String> = seen.iter().map(|(_, _, l, _)| l).collect();
    c.check(
        "live edit: the pre-amp written is the one Make an EQ shows at the Sample rate in Settings, with no curves shown",
        seen.iter().all(|(_, same, _, _)| *same) && lines.len() == 3,
        &seen,
    );
    c.done();
}

#[test]
fn a_waiting_edit_that_fails_is_said() {
    let mut c = testkit::checks();
    let k = kit("live fails late");
    let pid = profile(&k, "Mine", true);
    let id = open(&k, &pid, 1);
    // (an edit within 200 ms of the last write waits for its turn, and its write then fails with no edit after it. On a
    // busy PC this test can come later than that: the edit is then tried at once and its own answer says that it
    // failed, so nothing waited yet, and it goes again)
    let mut waits = J::Null;
    for n in 1..=20 {
        let gain = format!("{:.1}", 4.0 + f64::from(n) / 10.0);
        edit(&k, Some(&id), 1000.0, gain.parse().unwrap());
        until(5.0, || has(&k, &pid, &format!("Gain {gain} dB")));
        base::files::set_read_only(&k.file(&pid), true).unwrap();
        waits = edit(&k, Some(&id), 1000.0, 7.0)["live"].clone();
        if waits["say"].is_null() {
            break;
        }
        base::files::set_read_only(&k.file(&pid), false).unwrap();
    }
    until(5.0, || !k.events.of("live-edit").is_empty());
    let said = k.events.of("live-edit");
    base::files::set_read_only(&k.file(&pid), false).unwrap();
    let next = edit(&k, Some(&id), 1000.0, 7.5)["live"].clone();
    c.check(
        "live edit: an edit that waited for its turn and couldn't be written is said at once, with no edit after it, \
         and once",
        waits == json!({ "say": null, "undo": true })
            && said.len() == 1
            && said[0]["id"] == json!(id)
            && said[0]["undo"] == json!(true)
            && said[0]["words"].as_str().is_some_and(|w| w.starts_with("Couldn't update “Mine”: "))
            && next == json!({ "say": null, "undo": true })
            && has(&k, &pid, "Gain 7.5 dB"),
        &(&waits, &said, &next),
    );
    c.done();
}

#[test]
fn undo_changes_that_cant_be_done() {
    let mut c = testkit::checks();
    let k = kit("live cant undo");
    let pid = profile(&k, "Mine", true);
    let id = open(&k, &pid, 1);
    edit(&k, Some(&id), 1000.0, 4.0);
    base::files::write_atomic(&k.file(&pid), b"Preamp: -1 dB\r\n").unwrap();
    let changed = undo(&k, &id);
    let left = k.raw(&pid) == b"Preamp: -1 dB\r\n";
    edit(&k, Some(&id), 1000.0, 5.0);
    // (renamed after the changes: its name as it was deleted. 1.7.17 said "EQ" here)
    k.must("sw_rename_profile", json!({ "id": pid, "name": "Evening" }));
    k.must("sw_delete_profile", json!({ "id": pid }));
    let deleted = undo(&k, &id);
    c.check(
        "live edit: Undo changes after another program changed the file leaves it and says so, and after the profile was \
         deleted it says that, with the profile's name",
        changed == json!({ "words": "Can't undo: “Mine” was modified externally", "done": false })
            && left
            && deleted == json!({ "words": "Can't undo: “Evening” was deleted from Profiles", "done": false }),
        &(&changed, left, &deleted),
    );
    c.done();
}
