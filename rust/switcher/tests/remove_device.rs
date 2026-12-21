//! A device off the lists (Devices' Remove) and Undo of it, on a stand-in APO folder and settings in each test's own
//! folder: only a device that is not connected can go (one Windows doesn't list: its record goes; one it lists as
//! not connected: also hidden until it connects again, then a new device); its profiles stay; Undo puts the record
//! back as it was, in its place. Ported from tests\switcher\test_remove_device.py, with the words of
//! ui\devices_screen.py's Remove.

mod common;

use std::path::Path;
use std::sync::{Arc, Mutex};

use base::pyjson::{Dict, Value};
use common::*;
use switcher::devices::{ACTIVE, NOT_PRESENT};
use switcher::remove::{DISCONNECT_FIRST, Restored};
use switcher::{COMPARE_FILE, Endpoint, StandIn, Switcher, What};
use testkit::checks;

/// Connected, playing.
const PLAYING: &str = EP;
/// In Windows' list, not connected.
const AWAY: &str = BUDS;
/// No longer in Windows' list.
const GONE: &str = "Headset|USB-C to 3.5mm Headphone Jack Adapter";

/// The headset {5} (connected) and the earbuds {1} (not), the headset playing; settings in top\s.json.
fn two_devices(top: &Path) -> (Switcher, StandIn) {
    let devices = StandIn::new(vec![headset(), buds()], Some("{5}"));
    (switcher(&top.join("s.json"), &fake_apo(top), &devices), devices)
}

fn profile(sw: &mut Switcher, top: &Path, name: &str) -> String {
    let path = put(&top.join(format!("{name}.txt")), b"Preamp: -2 dB\r\n");
    sw.import_profile(&path, Some(name)).unwrap()
}

/// A device record put in the settings by hand, as a device Windows listed before.
fn add_record(sw: &mut Switcher, key: &str, label: &str, guid: &str) {
    let mut rec = Dict::new();
    rec.insert("label".to_owned(), Value::from(label));
    rec.insert("guids".to_owned(), Value::List(vec![Value::from(guid)]));
    rec.insert("profiles".to_owned(), Value::List(Vec::new()));
    rec.insert("active".to_owned(), Value::Null);
    if let Some(Value::Dict(records)) = sw.settings_mut().get_mut("devices") {
        records.insert(key.to_owned(), Value::Dict(rec));
    }
}

/// A device that Windows listed before (a record with its endpoint and a profile on), now not in its list.
fn gone_device(sw: &mut Switcher, top: &Path) -> String {
    let pid = profile(sw, top, "Old");
    add_record(sw, GONE, "Headset (USB-C to 3.5mm Headphone Jack Adapter)", "{9}");
    sw.add_to_device(GONE, &pid, true, None, false).unwrap();
    pid
}

fn hidden(sw: &Switcher) -> Vec<String> {
    sw.get("hidden_devices")
        .and_then(Value::as_list)
        .map(|l| l.iter().filter_map(Value::as_str).map(str::to_owned).collect())
        .unwrap_or_default()
}

fn order(sw: &Switcher) -> Vec<String> {
    sw.settings().get("devices").and_then(Value::as_dict).map(|d| d.keys().cloned().collect()).unwrap_or_default()
}

/// The settings file as saved.
fn saved(sw: &Switcher) -> Value {
    base::files::read_json(sw.path()).unwrap_or(Value::Null)
}

fn saved_hidden(sw: &Switcher) -> Option<Value> {
    saved(sw).get("hidden_devices").cloned()
}

/// What the listeners are told, each change's kind.
fn told(sw: &mut Switcher) -> Arc<Mutex<Vec<What>>> {
    let told = Arc::new(Mutex::new(Vec::new()));
    let keep = told.clone();
    sw.on_change(move |t| keep.lock().unwrap().push(t.what));
    told
}

fn plug_in_buds(devices: &StandIn) {
    devices.change(|eps| eps[1] = Endpoint::new("{1}", "Headphones", "Buds", ACTIVE, true));
}

#[test]
fn a_device_that_windows_does_not_list() {
    let mut c = checks();
    let top = folder("does not list");
    let (mut sw, _) = two_devices(&top);
    let pid = gone_device(&mut sw, &top);
    let shown_before = sw.listed().contains(&GONE.to_owned());
    let file_before = switcher_txt(&sw).contains("{9}");
    let said = told(&mut sw);
    let before = sw.remove_device(GONE).unwrap();
    let saved = saved(&sw);
    let got = (
        shown_before,
        file_before,
        before.as_ref().map(|b| b.hidden),
        sw.record(GONE).cloned(),
        sw.listed().contains(&GONE.to_owned()),
        switcher_txt(&sw).contains("{9}"),
        saved.get("devices").and_then(|d| d.get(GONE)).is_some(),
        saved.get("hidden_devices").cloned(),
        sw.profiles().contains_key(&pid),
        said.lock().unwrap().clone(),
    );
    c.check(
        "core: a device that Windows does not list goes from the settings, the lists and APO's file; it is not hidden \
         (nothing to hide); its profile stays in Profiles; the listeners are told",
        got == (
            true,
            true,
            Some(false),
            None,
            false,
            false,
            false,
            Some(Value::List(Vec::new())),
            true,
            vec![What::Devices],
        ),
        &got,
    );
}

#[test]
fn a_device_that_windows_lists_not_connected() {
    let mut c = checks();
    let top = folder("lists not connected");
    let (mut sw, devices) = two_devices(&top);
    let pid = profile(&mut sw, &top, "Buds EQ");
    sw.add_to_device(AWAY, &pid, true, None, false).unwrap();
    let before = sw.remove_device(AWAY).unwrap();
    let now = (
        before.as_ref().map(|b| b.hidden),
        sw.record(AWAY).cloned(),
        sw.device(AWAY).cloned(),
        sw.listed().contains(&AWAY.to_owned()),
        hidden(&sw),
        switcher_txt(&sw).contains("{1}"),
    );
    sw.refresh(false).unwrap();
    let later = (sw.record(AWAY).cloned(), sw.device(AWAY).cloned(), hidden(&sw));
    // (the next start)
    let again = switcher(sw.path(), sw.apo().config.as_ref().unwrap(), &devices);
    let start = (again.record(AWAY).cloned(), again.device(AWAY).cloned(), hidden(&again));
    c.check(
        "core: a device that Windows lists as not connected goes and is hidden: no record and not in the lists, at the \
         next refresh and at the next start too, and no section in APO's file",
        now == (Some(true), None, None, false, vec![AWAY.to_owned()], false)
            && later == (None, None, vec![AWAY.to_owned()])
            && start == (None, None, vec![AWAY.to_owned()]),
        &(now, later, start),
    );
}

#[test]
fn a_connected_device_is_refused() {
    let mut c = checks();
    let top = folder("connected refused");
    let (mut sw, _) = two_devices(&top);
    let pid = profile(&mut sw, &top, "A");
    sw.add_to_device(PLAYING, &pid, true, None, false).unwrap();
    let rec = sw.record(PLAYING).cloned();
    let got = (
        sw.remove_device(PLAYING).unwrap(),
        sw.record(PLAYING).cloned() == rec,
        sw.device(PLAYING).is_some(),
        hidden(&sw),
        sw.remove_device("Nothing|There").unwrap(),
    );
    // (the settings file held by another program)
    sw.stop_writing();
    let locked = sw.remove_device(AWAY).unwrap();
    c.check(
        "core: a connected device is not removed (nothing changes), nor a key with no record, nor any device while the \
         settings are read-only",
        got == (None, true, true, Vec::new(), None) && locked.is_none() && sw.record(AWAY).is_some(),
        &(got, locked),
    );
}

#[test]
fn the_hidden_device_connects_again() {
    let mut c = checks();
    let top = folder("connects again");
    let (mut sw, devices) = two_devices(&top);
    let pid = profile(&mut sw, &top, "Buds EQ");
    sw.add_to_device(AWAY, &pid, true, None, false).unwrap();
    sw.set_nickname(AWAY, "My buds").unwrap();
    sw.remove_device(AWAY).unwrap();
    plug_in_buds(&devices);
    let said = told(&mut sw);
    sw.refresh(false).unwrap();
    let mut new = Dict::new();
    new.insert("label".to_owned(), Value::from("Headphones (Buds)"));
    new.insert("guids".to_owned(), Value::List(vec![Value::from("{1}")]));
    new.insert("profiles".to_owned(), Value::List(Vec::new()));
    new.insert("active".to_owned(), Value::Null);
    let got = (
        sw.record(AWAY).cloned(),
        sw.device(AWAY).is_some(),
        sw.listed().contains(&AWAY.to_owned()),
        hidden(&sw),
        switcher_txt(&sw).contains("{1}"),
        said.lock().unwrap().clone(),
    );
    c.check(
        "core: a hidden device that is connected again is a new device (no profiles, EQ off, Windows' name, its section \
         in APO's file again) and goes out of the hidden list",
        got == (Some(new), true, true, Vec::new(), true, vec![What::Devices]),
        &got,
    );
}

#[test]
fn a_hidden_key_that_windows_no_longer_lists() {
    let mut c = checks();
    let top = folder("no longer lists");
    let (mut sw, devices) = two_devices(&top);
    sw.remove_device(AWAY).unwrap();
    let was = hidden(&sw);
    // (Windows no longer lists it)
    devices.change(|eps| {
        eps.remove(1);
    });
    sw.refresh(false).unwrap();
    let on_disk = saved_hidden(&sw);
    c.check(
        "core: a key in the hidden list that Windows no longer lists goes out of the list (and the settings file)",
        was == [AWAY]
            && hidden(&sw).is_empty()
            && on_disk == Some(Value::List(Vec::new()))
            && sw.record(AWAY).is_none(),
        &(was, hidden(&sw), on_disk),
    );
}

#[test]
fn undo_puts_each_field_back() {
    let mut c = checks();
    let top = folder("undo each field");
    let (mut sw, _) = two_devices(&top);
    let [a, b, p3] = ["A", "B", "C"].map(|n| profile(&mut sw, &top, n));
    // (a record after AWAY: the order is kept)
    add_record(&mut sw, "Speakers|Realtek", "Speakers (Realtek)", "{7}");
    for pid in [&p3, &a, &b] {
        sw.add_to_device(AWAY, pid, *pid == a, None, false).unwrap();
    }
    // (A is the EQ it had last)
    sw.set_active(AWAY, None).unwrap();
    sw.set_active(AWAY, Some(&b)).unwrap();
    sw.set_nickname(AWAY, "My buds").unwrap();
    let records = order(&sw);
    let rec = sw.record(AWAY).cloned().unwrap();
    let text = switcher_txt(&sw);
    let before = sw.remove_device(AWAY).unwrap().unwrap();
    let gone = (sw.record(AWAY).cloned(), switcher_txt(&sw).contains("{1}"));
    let said = told(&mut sw);
    let got = sw.restore_device(&before).unwrap();
    let back = (
        got,
        order(&sw) == records,
        sw.record(AWAY) == Some(&rec),
        hidden(&sw),
        sw.device(AWAY).is_some(),
        sw.listed().contains(&AWAY.to_owned()),
        switcher_txt(&sw) == text,
        said.lock().unwrap().clone(),
    );
    let saved = saved(&sw);
    let ids = |key: &str| rec.get(key).cloned();
    c.check(
        "core: Undo (restore_device) puts the record back as it was (its profiles in their order, the EQ on, the EQ it \
         had last, your name), in its place among the records, out of the hidden list, in the lists again, and APO's \
         file as before; saved",
        gone == (None, false)
            && back == (Restored::Done, true, true, Vec::new(), true, true, true, vec![What::Devices])
            && saved.get("devices").and_then(|d| d.get(AWAY)) == Some(&Value::Dict(rec.clone()))
            && saved.get("hidden_devices") == Some(&Value::List(Vec::new()))
            && ids("last") == Some(Value::from(a.as_str()))
            && ids("profiles") == Some(Value::List([&p3, &a, &b].iter().map(|p| Value::from(p.as_str())).collect()))
            && ids("active") == Some(Value::from(b.as_str())),
        &(gone, back, rec),
    );
}

#[test]
fn undo_after_the_device_connected_again() {
    let mut c = checks();
    let top = folder("undo after connected");
    let (mut sw, devices) = two_devices(&top);
    let pid = profile(&mut sw, &top, "Buds EQ");
    sw.add_to_device(AWAY, &pid, true, None, false).unwrap();
    let before = sw.remove_device(AWAY).unwrap().unwrap();
    plug_in_buds(&devices);
    sw.refresh(false).unwrap();
    let new = sw.record(AWAY).cloned();
    let got = sw.restore_device(&before).unwrap();
    c.check(
        "core: Undo after the device was connected again (a new record there) changes nothing and says so (\"back\")",
        got == Restored::Reconnected
            && sw.record(AWAY).cloned() == new
            && sw.device_record(AWAY).is_some_and(|r| r.profiles.is_empty()),
        &(got, sw.record(AWAY)),
    );
}

#[test]
fn undo_leaves_out_a_profile_deleted_meanwhile() {
    let mut c = checks();
    let top = folder("profile deleted meanwhile");
    let (mut sw, _) = two_devices(&top);
    let (a, b) = (profile(&mut sw, &top, "A"), profile(&mut sw, &top, "B"));
    sw.add_to_device(AWAY, &a, false, None, false).unwrap();
    sw.add_to_device(AWAY, &b, true, None, false).unwrap();
    let before = sw.remove_device(AWAY).unwrap().unwrap();
    sw.remove_profile(&b).unwrap();
    sw.restore_device(&before).unwrap();
    let rec = sw.device_record(AWAY);
    c.check(
        "core: a profile deleted between the removal and Undo is not put back (the device's EQ then off)",
        rec.as_ref().is_some_and(|r| r.profiles == [a.clone()] && r.active.is_none()),
        &rec,
    );
}

#[test]
fn the_profiles_stay() {
    let mut c = checks();
    let top = folder("profiles stay");
    let (mut sw, _) = two_devices(&top);
    let pid = profile(&mut sw, &top, "Shared");
    sw.add_to_device(AWAY, &pid, true, None, false).unwrap();
    sw.add_to_device(PLAYING, &pid, true, None, false).unwrap();
    sw.remove_device(AWAY).unwrap();
    let rec = sw.device_record(PLAYING).unwrap();
    let got = (
        sw.profiles().contains_key(&pid),
        sw.profile_missing(&pid),
        rec.profiles,
        rec.active,
        sw.used_by(&pid),
        sw.on_for(&pid),
    );
    c.check(
        "core: the profiles of a removed device stay in Profiles (with their files) and on the other devices; \"used \
         by\" no longer names it",
        got == (
            true,
            false,
            vec![pid.clone()],
            Some(pid.clone()),
            vec!["Headset (EarPods)".to_owned()],
            vec![PLAYING.to_owned()],
        ),
        &got,
    );
}

#[test]
fn a_compare_on_the_device_stops() {
    let mut c = checks();
    let top = folder("compare stops");
    let (mut sw, _) = two_devices(&top);
    let pid = profile(&mut sw, &top, "A");
    sw.add_to_device(AWAY, &pid, true, None, false).unwrap();
    sw.compare_toggle(Some(AWAY)).unwrap();
    let comparing = sw.compare().is_some();
    sw.remove_device(AWAY).unwrap();
    c.check(
        "core: an EQ off to compare on the removed device stops",
        comparing && sw.compare().is_none(),
        &(comparing, sw.compare()),
    );
}

#[test]
fn a_damaged_hidden_list_loads_as_empty() {
    let mut c = checks();
    let top = folder("damaged hidden list");
    let mut got = Vec::new();
    for (name, value) in [
        ("not a list", r#""Headphones|Buds""#),
        ("not strings", r#"["Headphones|Buds", 3]"#),
        ("a dict", r#"{"Headphones|Buds": true}"#),
        ("none", "null"),
    ] {
        let here = top.join(name.replace(' ', "_"));
        put(&here.join("s.json"), format!(r#"{{"hidden_devices": {value}}}"#).as_bytes());
        let (sw, _) = two_devices(&here);
        got.push((name, hidden(&sw), sw.device(AWAY).is_some(), sw.record(AWAY).is_some()));
    }
    let older = top.join("older");
    // (older settings: no such key)
    put(&older.join("s.json"), br#"{"notify": true}"#);
    let (sw, _) = two_devices(&older);
    got.push(("older", hidden(&sw), sw.device(AWAY).is_some(), sw.record(AWAY).is_some()));
    c.check(
        "core: a hidden list that is not a list of strings (or not there: older settings) loads as an empty list, and \
         the device shows",
        got.iter().all(|(_, h, d, r)| h.is_empty() && *d && *r),
        &got,
    );
}

#[test]
fn the_hidden_list_is_not_shared() {
    // (an empty list from a default, shared by every Switcher, would carry a removal into the next one)
    let mut c = checks();
    let top = folder("hidden list not shared");
    let (mut sw, _) = two_devices(&top.join("one"));
    sw.remove_device(AWAY).unwrap();
    let (other, _) = two_devices(&top.join("two"));
    c.check(
        "core: each Switcher has its own hidden list",
        hidden(&other).is_empty() && other.device(AWAY).is_some(),
        &hidden(&other),
    );
}

#[test]
fn a_removal_while_the_settings_are_set_aside_keeps_apo_file() {
    // (a damaged settings file is set aside at the start (hold): APO's file keeps the EQs until you change an EQ; a
    // removal or its Undo changes no EQ, so they must not write APO's file from the empty settings)
    let mut c = checks();
    let top = folder("removal while set aside");
    let (mut sw, devices) = two_devices(&top);
    let pid = profile(&mut sw, &top, "P");
    sw.add_to_device(PLAYING, &pid, true, None, false).unwrap();
    let before = switcher_txt(&sw);
    // (the next start sets it aside)
    put(sw.path(), b"{ damaged");
    let mut again = switcher(sw.path(), sw.apo().config.as_ref().unwrap(), &devices);
    let held = again.hold();
    let removed = again.remove_device(AWAY).unwrap();
    let after_removal = switcher_txt(&again);
    if let Some(r) = &removed {
        again.restore_device(r).unwrap();
    }
    let got = (held, removed.is_some(), after_removal == before, switcher_txt(&again) == before, again.hold());
    c.check(
        "core: a removal and its Undo while the settings are set aside (hold) do not write APO's file from the empty \
         settings (the EQs of the devices stay)",
        got == (true, true, true, true, true),
        &(got, before, after_removal),
    );
}

#[test]
fn two_removals_then_the_two_undos_in_each_sequence() {
    // (the place of a record was its index at its removal: after two removals, the Undos in the sequence of the
    // removals gave EarPods, Buds, A, C, B for EarPods, Buds, A, B, C)
    let mut c = checks();
    let top = folder("two removals");
    let mut got = Vec::new();
    for (name, undo_first) in [("same", 0), ("other", 1)] {
        let here = top.join(name);
        let (mut sw, _) = two_devices(&here);
        for n in ["A", "B", "C"] {
            let key = format!("Speakers|{n}");
            add_record(&mut sw, &key, &format!("Speakers ({n})"), &format!("{{{n}}}"));
            let pid = profile(&mut sw, &here, n);
            sw.add_to_device(&key, &pid, true, None, false).unwrap();
        }
        let (records, text) = (order(&sw), switcher_txt(&sw));
        let undos =
            [sw.remove_device("Speakers|B").unwrap().unwrap(), sw.remove_device("Speakers|C").unwrap().unwrap()];
        sw.restore_device(&undos[undo_first]).unwrap();
        sw.restore_device(&undos[1 - undo_first]).unwrap();
        got.push((order(&sw) == records, switcher_txt(&sw) == text, order(&sw)));
    }
    c.check(
        "core: two removals, then their two Undos in either sequence, give the first order of the records and the same \
         APO file",
        got.iter().all(|(o, t, _)| *o && *t),
        &got,
    );
}

#[test]
fn a_device_connected_since_the_last_poll_is_refused() {
    let mut c = checks();
    let top = folder("connected since the poll");
    let (mut sw, devices) = two_devices(&top);
    let pid = profile(&mut sw, &top, "Buds EQ");
    sw.add_to_device(AWAY, &pid, true, None, false).unwrap();
    let rec = sw.record(AWAY).cloned();
    // (plugged in after the last poll)
    plug_in_buds(&devices);
    let said = told(&mut sw);
    let got = (
        sw.remove_device(AWAY).unwrap(),
        sw.record(AWAY).cloned() == rec,
        hidden(&sw),
        sw.device(AWAY).is_some_and(|d| d.connected()),
        switcher_txt(&sw).contains("{1}"),
        said.lock().unwrap().clone(),
    );
    c.check(
        "core: a device that was connected after the last poll is not removed (Windows' list is read again first), and \
         the listeners are told that it is connected",
        got == (None, true, Vec::new(), true, true, vec![What::Devices]),
        &got,
    );
}

#[test]
fn the_playing_device_removed() {
    // (Windows names only a connected device as the default; a stand-in that names one that is not connected)
    let mut c = checks();
    let top = folder("playing removed");
    let devices =
        StandIn::new(vec![headset(), Endpoint::new("{1}", "Headphones", "Buds", NOT_PRESENT, true)], Some("{1}"));
    let mut sw = switcher(&top.join("s.json"), &fake_apo(&top), &devices);
    let was = sw.playing_key().map(str::to_owned);
    sw.remove_device(AWAY).unwrap();
    let (key, rec) = sw.playing();
    let now = (key.map(str::to_owned), rec.cloned());
    // (as Set up reads it: a playing device with no profiles)
    let setup_way =
        now.1.as_ref().is_some_and(|r| r.get("profiles").and_then(Value::as_list).is_none_or(Vec::is_empty));
    sw.refresh(false).unwrap();
    let got = (was, now, setup_way, sw.playing_key().map(str::to_owned));
    c.check(
        "core: when the playing device is removed, no device is playing (not a key with no record)",
        got == (Some(AWAY.to_owned()), (None, None), false, None),
        &got,
    );
}

#[test]
fn a_compare_on_a_different_device_stays() {
    let mut c = checks();
    let top = folder("compare elsewhere stays");
    let (mut sw, _) = two_devices(&top);
    let pid = profile(&mut sw, &top, "A");
    sw.add_to_device(PLAYING, &pid, true, None, false).unwrap();
    sw.add_to_device(AWAY, &pid, true, None, false).unwrap();
    sw.compare_toggle(Some(PLAYING)).unwrap();
    sw.remove_device(AWAY).unwrap();
    let compare = (sw.compare().is_some_and(|c| c.key == PLAYING), switcher_txt(&sw).contains(COMPARE_FILE));
    c.check(
        "core: an EQ off to compare on a different device stays after a removal",
        compare == (true, true),
        &compare,
    );
}

#[test]
fn a_hidden_key_with_a_record_again_leaves_the_list() {
    let mut c = checks();
    let top = folder("record again");
    let (mut sw, _) = two_devices(&top);
    sw.remove_device(AWAY).unwrap();
    // (a record from a different source: an older version of the app, or the bring-over)
    add_record(&mut sw, AWAY, "Headphones (Buds)", "{1}");
    sw.refresh(false).unwrap();
    c.check(
        "core: a key in the hidden list that has a record again leaves the list, and the device shows",
        hidden(&sw).is_empty() && sw.device(AWAY).is_some(),
        &(hidden(&sw), sw.device(AWAY)),
    );
}

#[test]
fn undo_leaves_out_a_last_eq_deleted_meanwhile() {
    let mut c = checks();
    let top = folder("last deleted meanwhile");
    let (mut sw, _) = two_devices(&top);
    let (a, b) = (profile(&mut sw, &top, "A"), profile(&mut sw, &top, "B"));
    sw.add_to_device(AWAY, &a, true, None, false).unwrap();
    sw.add_to_device(AWAY, &b, false, None, false).unwrap();
    // (A is the EQ it had last)
    sw.set_active(AWAY, None).unwrap();
    sw.set_active(AWAY, Some(&b)).unwrap();
    let last = sw.device_record(AWAY).and_then(|r| r.last);
    let before = sw.remove_device(AWAY).unwrap().unwrap();
    sw.remove_profile(&a).unwrap();
    sw.restore_device(&before).unwrap();
    let rec = sw.record(AWAY).cloned().unwrap_or_default();
    c.check(
        "core: a profile deleted between the removal and Undo is not the EQ that the device had last after Undo",
        last == Some(a.clone())
            && rec.get("profiles") == Some(&Value::List(vec![Value::from(b.as_str())]))
            && rec.get("active") == Some(&Value::from(b.as_str()))
            && !rec.contains_key("last"),
        &(last, rec),
    );
}

#[test]
fn the_listeners_are_told_after_the_save() {
    let mut c = checks();
    let top = folder("told after the save");
    let (mut sw, _) = two_devices(&top);
    let pid = profile(&mut sw, &top, "A");
    sw.add_to_device(AWAY, &pid, true, None, false).unwrap();
    let seen = Arc::new(Mutex::new(Vec::new()));
    let (keep, settings, own) = (seen.clone(), sw.path().to_path_buf(), sw.apo().own().join("switcher.txt"));
    sw.on_change(move |t| {
        let saved = base::files::read_json(&settings).and_then(|s| s.get("devices").and_then(|d| d.get(AWAY)).cloned());
        keep.lock().unwrap().push((t.what, saved.is_some(), text(&own).contains("{1}")));
    });
    let before = sw.remove_device(AWAY).unwrap().unwrap();
    let removal = std::mem::take(&mut *seen.lock().unwrap());
    sw.restore_device(&before).unwrap();
    let undo = seen.lock().unwrap().clone();
    c.check(
        "core: after a removal and after its Undo, the listeners are told when the settings file and APO's file have \
         the change",
        removal == [(What::Devices, false, false)] && undo == [(What::Devices, true, true)],
        &(removal, undo),
    );
}

// ---------------------------------------------------------------- the words (ui\devices_screen.py's remove_device)

#[test]
fn removes_words_name_the_device_as_shown() {
    let mut c = checks();
    let top = folder("remove's words");
    let (mut sw, devices) = two_devices(&top);
    let pid = gone_device(&mut sw, &top);
    sw.set_nickname(GONE, "Old adapter").unwrap();
    let gone = sw.remove_device(GONE).unwrap().unwrap();
    sw.add_to_device(AWAY, &pid, true, None, false).unwrap();
    let away = sw.remove_device(AWAY).unwrap().unwrap();
    plug_in_buds(&devices);
    sw.refresh(false).unwrap();
    let back = sw.restore_device(&away).unwrap();
    let got = (gone.words(), away.words(), back.words(&away.name()), Restored::Done.words("x"), DISCONNECT_FIRST);
    c.check(
        "remove: its message names the device as the lists showed it (your name too) and says that a device Windows \
         still lists will reappear when reconnected; Undo of a device connected meanwhile says it can't be undone; a \
         connected device's Remove says to disconnect it first",
        got == (
            "Removed “Old adapter” from Devices.".to_owned(),
            "Removed “Headphones (Buds)” from Devices. It will reappear when reconnected.".to_owned(),
            Some("Can't undo: “Headphones (Buds)” was reconnected".to_owned()),
            None,
            "Disconnect this device before removing it",
        ),
        &got,
    );
}
