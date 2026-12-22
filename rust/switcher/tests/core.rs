//! What AutoEQ Studio knows and does without a window (the Switcher), on stand-in APO folders and settings files in
//! each test's own folder, with stand-in playback devices the tests change. Ported from tests\switcher\test_core.py
//! (its checks of the settings, the profiles, the devices and APO's file: the rename and removal checks are the
//! actions' own), test_device_order.py, test_put_back.py, test_profiles_matched.py (its "off for now" too),
//! test_compare_off.py's checks without the on/off hotkey, and test_profile_update.py's checks of on_for and of long
//! names' files. Plus the start's own rules: switcher.txt written again at each start, the first start's Features, a
//! write that fails.

mod common;

use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use base::files::{self, Kind};
use base::pyjson::{Dict, Value};
use common::*;
use switcher::compare::Toggled;
use switcher::devices::{ACTIVE, NOT_PRESENT};
use switcher::{Apo, COMPARE_FILE, Endpoint, StandIn, Switcher, Told, What, shown};
use testkit::{checks, session};

/// Every change the switcher tells, kept.
fn listen(sw: &mut Switcher) -> Arc<Mutex<Vec<Told>>> {
    let told = Arc::new(Mutex::new(Vec::new()));
    let keep = told.clone();
    sw.on_change(move |t| keep.lock().unwrap().push(t.clone()));
    told
}

fn value_of(v: &Value) -> String {
    base::pyjson::dumps(v, &base::pyjson::Style::COMPACT)
}

#[test]
fn the_switcher_as_one_chain() {
    let mut c = checks();
    let top = folder("core");
    let conf = fake_apo(&top);
    let data = top.join("data").join("settings.json");
    // (a hand-edited file with junk: what can't be used is dropped)
    put(&data, br#"{"profiles": {"x": 5}, "devices": {"k": {"profiles": "no", "active": "x"}}, "notify": "yes"}"#);
    let devices = StandIn::new(vec![headset(), buds()], Some("{5}"));
    let mut sw = switcher(&data, &conf, &devices);

    let s = sw.settings();
    let junk = s.get("profiles").and_then(Value::as_dict).is_some_and(Dict::is_empty)
        && s.get("notify") == Some(&Value::Bool(true))
        && sw.record("k").and_then(|k| k.get("profiles")) == Some(&Value::List(Vec::new()));
    c.check(
        "core: settings with junk in them load (what can't be used dropped)",
        junk,
        &value_of(&Value::Dict(s.clone())),
    );

    // (other parts' choices, e.g. Listen's, kept from one start to the next)
    let mut listen_value = Dict::new();
    listen_value.insert("vol".to_owned(), Value::Int(-40));
    sw.settings_mut().insert("listen".to_owned(), Value::Dict(listen_value.clone()));
    sw.save().unwrap();
    let again = switcher(&data, &conf, &devices);
    c.check(
        "core: other parts' settings (Listen's, the tracer's) are kept from one start to the next",
        again.get("listen") == Some(&Value::Dict(listen_value)),
        &again.get("listen"),
    );

    // (a settings file that can't be read is never written over)
    let bad = top.join("bad").join("settings.json");
    put(&bad, br#"{"profiles": {"a": {"name": "Mine", "file": "x.txt"}}, "dev"#);
    let own = conf.join("AutoEQ Studio").join("switcher.txt");
    put(&own, b"Device: x\r\nInclude: profiles\\x.txt\r\n");
    let apo_before = bytes(&own);
    let broken = switcher(&bad, &conf, &devices);
    let apo_after = bytes(&own);
    let said = "Couldn't read settings.json. Backed it up as settings.json.bad in the data folder and created a new \
                settings file. Your device EQs are unchanged, but profiles were reset: re-import them in Profiles from \
                Equalizer APO's “AutoEQ Studio\\profiles” folder.";
    c.check(
        "core: a damaged settings file is kept as .bad and said; the app starts fresh; APO's file isn't written \
         (every EQ would go off: review 2)",
        top.join("bad").join("settings.json.bad").exists()
            && broken.problem() == said
            && !broken.read_only()
            && broken.profiles().is_empty()
            && apo_after == apo_before,
        &(broken.problem(), String::from_utf8_lossy(&apo_after)),
    );

    // (another program holds the settings file while a Switcher starts)
    put(&own, b"kept");
    let before = bytes(&data);
    let held = files::open_exclusive(&data).unwrap();
    let mut locked = switcher(&data, &conf, &devices);
    drop(held);
    locked.set("notify", Value::Bool(false), true).unwrap();
    locked.apply(false);
    let held_words = format!(
        "Couldn't read the settings file ([Errno 13] Permission denied: {}). Your device EQs are unchanged. Close any \
         app using this file and restart AutoEQ Studio.",
        switcher::py::repr(&data.to_string_lossy())
    );
    c.check(
        "core: a settings file another program holds makes nothing change: neither it nor APO's file is written",
        locked.read_only() && locked.problem() == held_words && bytes(&data) == before && bytes(&own) == b"kept",
        &(locked.read_only(), locked.problem()),
    );
    let refused = [locked.add_to_apo(true).is_err(), locked.remove_from_apo().is_err()];
    c.check(
        "core: read-only, setting APO up or taking it out is refused too (review 2)",
        refused == [true, true],
        &refused,
    );

    // (a listener noting what is told, then EarPods.txt, Samson.txt and EarPods.txt again imported as profiles)
    let told = listen(&mut sw);
    let ear = sw.import_profile(&conf.join("EarPods.txt"), None).unwrap();
    let sam = sw.import_profile(&conf.join("Samson.txt"), None).unwrap();
    let again_ear = sw.import_profile(&conf.join("EarPods.txt"), None).unwrap();
    let names: Vec<Option<String>> = [&ear, &sam, &again_ear].iter().map(|p| sw.profile_name(p)).collect();
    let files: Vec<String> = sw.profiles().keys().filter_map(|p| sw.profile(p)).map(|p| p.file).collect();
    let distinct = files.iter().collect::<std::collections::BTreeSet<_>>().len();
    c.check(
        "core: profiles imported (the same file twice: its own name and file)",
        names == [Some("EarPods".to_owned()), Some("Samson".to_owned()), Some("EarPods (2)".to_owned())]
            && distinct == 3,
        &names,
    );
    let sam_file = sw.apo().profiles().join(sw.profile(&sam).unwrap().file);
    c.check(
        "core: a profile is the file's bytes as they were (UTF-16 kept)",
        bytes(&sam_file) == testkit::apo::samson(),
        &sam_file,
    );

    // (EarPods and Samson (not switched on) put on the headset, Samson on the earbuds)
    sw.add_to_device(EP, &ear, true, None, false).unwrap();
    sw.add_to_device(EP, &sam, false, None, false).unwrap();
    sw.add_to_device(BUDS, &sam, true, None, false).unwrap();
    let file = switcher_txt(&sw);
    c.check(
        "core: APO's file has each device's profile",
        file.contains("Device: {5}\nInclude: profiles\\EarPods.txt")
            && file.contains("Device: {1}\nInclude: profiles\\Samson.txt"),
        &file,
    );

    let order: Vec<Option<String>> = (0..3).map(|_| sw.cycle(None).unwrap().unwrap().1).collect();
    c.check(
        "core: the hotkey goes through the playing device's profiles, then Off",
        order == [Some(sam.clone()), None, Some(ear.clone())],
        &order,
    );
    c.check(
        "core: switching to a profile the device doesn't have is refused",
        !sw.set_active(EP, Some(&again_ear)).unwrap(),
        &sw.record(EP),
    );

    // (the earbuds start to play: their Hands-Free endpoint {2} appears, {1} plays and is connected)
    told.lock().unwrap().clear();
    devices.change(|eps| {
        eps.push(Endpoint::new("{2}", "Headset", "Buds Hands-Free", NOT_PRESENT, true));
        eps[1].state = ACTIVE;
    });
    devices.set_playing(Some("{1}"));
    let changed = sw.refresh(false).unwrap();
    let said: Vec<Told> = told.lock().unwrap().clone();
    let guids = sw.device_record(BUDS).map(|r| r.guids).unwrap_or_default();
    c.check(
        "core: a device starting to play is told (with playing_changed), its new endpoint remembered",
        changed && said.contains(&Told::devices(true)) && guids == ["{1}", "{2}"] && sw.playing_key() == Some(BUDS),
        &(said, guids),
    );
    c.check("core: nothing changed, nothing told", !sw.refresh(false).unwrap(), &sw.devices());

    devices.set_playing(Some("{1}"));
    let read_back = switcher(&data, &conf, &devices);
    c.check(
        "core: settings saved and read back",
        read_back.device_record(EP).and_then(|r| r.active) == Some(ear.clone())
            && read_back.device_record(BUDS).map(|r| r.guids) == Some(vec!["{1}".to_owned(), "{2}".to_owned()]),
        &(read_back.device_record(EP), read_back.device_record(BUDS)),
    );

    let off = sw.add_to_apo(true).unwrap();
    c.check("core: setting up APO", off == ["Include: EarPods.txt"] && sw.apo().includes_studio().unwrap(), &off);

    let nowhere = Apo::new(Some(top.join("nowhere")), None);
    let mut gone = Switcher::new(&top.join("d2.json"), nowhere, Box::new(StandIn::new(Vec::new(), None))).unwrap();
    let said =
        gone.import_profile(&conf.join("EarPods.txt"), None).map_err(|e| e.to_string()).err().unwrap_or_default();
    c.check(
        "core: without APO, importing says so and nothing is written",
        said.contains("Equalizer APO isn't installed") && !gone.apply(false),
        &said,
    );
}

#[test]
fn another_parts_set_aside_file_does_not_hold_apo_file() {
    // (older faults: any file set aside before the start, also one of another part such as history.json, set hold, so
    // APO's file was not written although the switcher's own settings loaded; and a set-aside file's words replaced
    // the words of a locked settings file)
    let mut c = checks();
    let top = folder("set aside");
    let conf = fake_apo(&top);
    let data = top.join("settings.json");
    let other = top.join("history.json");
    let devices = StandIn::new(vec![headset()], Some("{5}"));
    let mut got = Vec::new();
    for locked in [false, true] {
        put(&other, b"{ damaged");
        files::read_json_kept(&other, Kind::List).unwrap();
        let held = locked.then(|| files::open_exclusive(&data).unwrap());
        let sw = switcher(&data, &conf, &devices);
        drop(held);
        got.push((sw.hold(), sw.problem().to_owned()));
    }
    let words = |bad: &str| files::set_aside_words(&other, &top.join(format!("history.json{bad}")));
    c.check(
        "core: a file of another part set aside before the start does not hold APO's file (only the switcher's own \
         settings do); its words join the words of a locked settings file instead of replacing them",
        got[0] == (false, words(".bad"))
            && !got[1].0
            && got[1].1.starts_with("Couldn't read the settings file (")
            && got[1].1.ends_with(&format!(" {}", words(".2.bad"))),
        &got,
    );
}

#[test]
fn a_trial_file_of_an_older_version_goes_at_start() {
    // (versions before 1.7.16 had "Use for 5 minutes on": an EQ tried on a device from _trying.txt in APO's profiles
    // folder. One left there by such a version, and named in APO's file, goes at the next start)
    let mut c = checks();
    let top = folder("trial file");
    let conf = fake_apo(&top);
    let data = top.join("settings.json");
    let devices = StandIn::new(vec![headset()], Some("{5}"));
    let mut sw = switcher(&data, &conf, &devices);
    let pid = sw.import_profile(&conf.join("EarPods.txt"), None).unwrap();
    sw.add_to_device(EP, &pid, true, None, false).unwrap();
    let own = sw.apo().own().join("switcher.txt");
    let mine = sw.profile(&pid).unwrap().file;
    let old = sw.apo().profiles().join(switcher::apo::OLD_TRIAL_FILE);
    put(&old, b"Preamp: -1 dB\r\n");
    let was = text(&own);
    put(&own, was.replace(&mine, switcher::apo::OLD_TRIAL_FILE).replace('\n', "\r\n").as_bytes());
    let before = text(&own).contains(switcher::apo::OLD_TRIAL_FILE);
    switcher(&data, &conf, &devices);
    let after = text(&own);
    let got = (before, old.exists(), after.contains(switcher::apo::OLD_TRIAL_FILE), after.contains(&mine));
    c.check(
        "core: a _trying.txt left by a version before 1.7.16 is removed at start, and APO's file is written again \
         without it (the device's own profile in its place)",
        got == (true, false, false, true),
        &got,
    );
}

#[test]
fn a_profile_named_as_the_old_trial_file_stays() {
    // (a profile named "_trying" had the file _trying.txt, which the next start removed; one named "_compare" had the
    // file that the on/off hotkey writes)
    let mut c = checks();
    let top = folder("named as the trial file");
    let conf = fake_apo(&top);
    let data = top.join("settings.json");
    let devices = StandIn::new(vec![headset()], Some("{5}"));
    let mut sw = switcher(&data, &conf, &devices);
    let pid = sw.import_profile(&conf.join("EarPods.txt"), Some("_trying")).unwrap();
    let cmp_pid = sw.import_profile(&conf.join("EarPods.txt"), Some("_Compare")).unwrap();
    let made = [sw.profile(&pid).unwrap().file, sw.profile(&cmp_pid).unwrap().file];
    let own_files = [switcher::apo::OLD_TRIAL_FILE.to_owned(), COMPARE_FILE.to_lowercase()];
    c.check(
        "core: a new profile named “_trying” or “_Compare” gets a file of another name than the switcher's own two",
        made.iter().all(|f| !own_files.contains(&f.to_lowercase()))
            && made.iter().all(|f| sw.apo().profiles().join(f).is_file()),
        &made,
    );
    // (a profile that an older version gave that file: its record names _trying.txt)
    let old = sw.apo().profiles().join(switcher::apo::OLD_TRIAL_FILE);
    files::replace(&sw.apo().profiles().join(&made[0]), &old).unwrap();
    let record = sw.settings_mut().get_mut("profiles").and_then(|p| match p {
        Value::Dict(p) => p.get_mut(&pid),
        _ => None,
    });
    if let Some(Value::Dict(record)) = record {
        record.insert("file".to_owned(), Value::from(switcher::apo::OLD_TRIAL_FILE));
    }
    sw.save().unwrap();
    let again = switcher(&data, &conf, &devices);
    c.check(
        "core: a profile whose file is _trying.txt keeps its file at the next start",
        old.is_file() && again.profile(&pid).map(|p| p.file) == Some(switcher::apo::OLD_TRIAL_FILE.to_owned()),
        &std::fs::read_dir(sw.apo().profiles()).map(|d| d.count()).ok(),
    );
}

#[test]
fn connected_first_then_by_the_name_shown() {
    // (tests\switcher\test_device_order.py: it was by Windows' name, so a device you'd renamed sat out of order)
    let mut c = checks();
    let top = folder("device order");
    let devices = StandIn::new(
        vec![
            Endpoint::new("{1}", "Speakers", "Realtek", ACTIVE, true),
            Endpoint::new("{2}", "Headphones", "Buds", NOT_PRESENT, true),
            Endpoint::new("{3}", "Headphones", "KA17", ACTIVE, true),
            Endpoint::new("{4}", "Headphones", "Dongle 10", ACTIVE, true),
            Endpoint::new("{5}", "Headphones", "Dongle 9", ACTIVE, true),
        ],
        Some("{1}"),
    );
    let mut sw = switcher(&top.join("s.json"), &fake_apo(&top), &devices);
    sw.set_nickname("Headphones|KA17", "Zz amp").unwrap();
    let mut keys: Vec<String> = sw.devices().iter().map(|d| d.key.clone()).collect();
    keys.sort_by_key(|k| sw.device_sort_key(k));
    let names: Vec<String> = keys.iter().map(|k| shown(sw.record(k))).collect();
    c.check(
        "core: devices are listed connected ones first, then A to Z by the name shown (your name for one too), \
         numbers as numbers",
        names
            == ["Headphones (Dongle 9)", "Headphones (Dongle 10)", "Speakers (Realtek)", "Zz amp", "Headphones (Buds)"],
        &names,
    );
}

/// A Switcher on one stand-in device, the headset {5}, playing, in a new folder.
fn one_device(name: &str) -> (std::path::PathBuf, Switcher) {
    let top = folder(name);
    let conf = fake_apo(&top);
    let sw = switcher(&top.join("s.json"), &conf, &StandIn::new(vec![headset()], Some("{5}")));
    (top, sw)
}

fn profile(sw: &mut Switcher, top: &std::path::Path, name: &str, eq: &str) -> String {
    let path = put(&top.join(format!("{name}.txt")), eq.replace('\n', "\r\n").as_bytes());
    sw.import_profile(&path, Some(name)).unwrap()
}

#[test]
fn put_back_in_its_place() {
    let mut c = checks();
    let (top, mut sw) = one_device("put back");
    let ids: Vec<String> = ["A", "B", "C"].iter().map(|n| profile(&mut sw, &top, n, "Preamp: -2 dB\n")).collect();
    for pid in &ids {
        sw.add_to_device(EP, pid, *pid == ids[1], None, false).unwrap();
    }
    sw.remove_from_device(EP, &ids[1]).unwrap();
    sw.add_to_device(EP, &ids[1], true, Some(1), false).unwrap();
    let rec = sw.device_record(EP).unwrap();
    c.check(
        "core: a profile taken off a device and put back (Undo: at=) is in its old place in the device's list, on \
         again as it was",
        rec.profiles == ids && rec.active.as_ref() == Some(&ids[1]),
        &rec,
    );
}

#[test]
fn an_only_profile_put_back_stays_off() {
    let mut c = checks();
    let (top, mut sw) = one_device("only profile");
    let pid = profile(&mut sw, &top, "Only", "Preamp: -2 dB\n");
    sw.add_to_device(EP, &pid, true, None, false).unwrap();
    sw.set_active(EP, None).unwrap();
    sw.remove_from_device(EP, &pid).unwrap();
    sw.add_to_device(EP, &pid, false, Some(0), false).unwrap();
    let rec = sw.device_record(EP).unwrap();
    let undone = (rec.profiles == [pid.clone()], rec.active);
    sw.remove_from_device(EP, &pid).unwrap();
    sw.add_to_device(EP, &pid, false, None, false).unwrap();
    let added = sw.device_record(EP).unwrap().active;
    c.check(
        "core: a device's only profile, taken off while its EQ was off and put back (Undo), leaves it off; added \
         anew, a device's only profile is switched on when none is, as before",
        undone == (true, None) && added == Some(pid.clone()),
        &(undone, added),
    );
}

#[test]
fn the_eq_it_had_last_comes_back() {
    // (taking a profile off a device forgets it as the EQ the device had last, and Undo didn't bring that back: the
    // on/off hotkey then switched another profile on)
    let mut c = checks();
    let (top, mut sw) = one_device("last comes back");
    let a = profile(&mut sw, &top, "A", "Preamp: -2 dB\n");
    let b = profile(&mut sw, &top, "B", "Preamp: -2 dB\n");
    sw.add_to_device(EP, &b, false, None, false).unwrap();
    sw.add_to_device(EP, &a, true, None, false).unwrap();
    sw.set_active(EP, None).unwrap();
    let before = sw.device_record(EP).unwrap().last;
    sw.remove_from_device(EP, &a).unwrap();
    sw.add_to_device(EP, &a, false, Some(1), true).unwrap();
    let rec = sw.device_record(EP).unwrap();
    c.check(
        "core: put back (Undo), a profile is again the EQ the device had last (the on/off hotkey's way back), the \
         device still off",
        before.as_ref() == Some(&a) && rec.last.as_ref() == Some(&a) && rec.active.is_none() && rec.profiles == [b, a],
        &(before, rec),
    );
}

const QUIET: &str = "Preamp: -6 dB\nFilter 1: ON PK Fc 100 Hz Gain 6 dB Q 0.7\n";
const LOUD: &str = "Preamp: -1 dB\nFilter 1: ON PK Fc 3000 Hz Gain -2 dB Q 2\n";

fn level(text: &str) -> f64 {
    eqtext::level(text, 48000.0).db
}

fn round1(x: f64) -> f64 {
    eqtext::py::round(x, 1)
}

/// The matched-profiles stand-in: Quiet and Loud imported, Loud on the headset.
fn matched() -> (std::path::PathBuf, Switcher, String, String) {
    let (top, mut sw) = one_device("matched profiles");
    let quiet = profile(&mut sw, &top, "Quiet", QUIET);
    let loud = profile(&mut sw, &top, "Loud", LOUD);
    sw.add_to_device(EP, &loud, true, None, false).unwrap();
    (top, sw, quiet, loud)
}

#[test]
fn a_louder_profile_is_turned_down_to_the_quietest() {
    let mut c = checks();
    let (_top, mut sw, quiet, loud) = matched();
    let heading = "Headset (EarPods)";
    let one = (sw.get("profiles_matched").cloned(), section(&sw, heading, false));
    sw.set_profiles_matched(true).unwrap();
    let alone = section(&sw, heading, false);
    sw.add_to_device(EP, &quiet, false, None, false).unwrap();
    let want = round1(level(QUIET) - level(LOUD));
    let loud_now = (sw.profile_cut(EP, None), section(&sw, heading, false));
    sw.set_active(EP, Some(&quiet)).unwrap();
    let quiet_now = (sw.profile_cut(EP, None), section(&sw, heading, false));
    sw.set_active(EP, Some(&loud)).unwrap();
    sw.set_profiles_matched(false).unwrap();
    let off = section(&sw, heading, false);
    c.check(
        "matched profiles: off to start with, and with one profile on the device, no pre-amp is added",
        one == (Some(Value::Bool(false)), vec!["Include: profiles\\Loud.txt".to_owned()]) && alone == one.1,
        &(one, alone),
    );
    let loud_file = text(&sw.apo().profiles().join("Loud.txt"));
    c.check(
        "matched profiles: with the setting on, the louder profile plays after a pre-amp that turns it down to the \
         quietest profile's loudness (in the device's part of APO's file; its own file as it was)",
        want < -1.0
            && loud_now == (want, vec![format!("Preamp: {want:.1} dB"), "Include: profiles\\Loud.txt".to_owned()])
            && loud_file == LOUD,
        &(want, loud_now),
    );
    c.check(
        "matched profiles: the quietest profile gets no pre-amp; the setting off again, none does",
        quiet_now == (0.0, vec!["Include: profiles\\Quiet.txt".to_owned()]) && off == ["Include: profiles\\Loud.txt"],
        &(quiet_now, off),
    );
}

/// test_profiles_matched.py's test_a_changed_profile_and_off_for_now up to its "off for now": the device's profiles
/// matched, Quiet added to it (Loud stays on), then Quiet's file 3 dB quieter. The cut before and after the change.
fn quiet_changed(sw: &mut Switcher, quiet: &str) -> (f64, f64) {
    sw.set_profiles_matched(true).unwrap();
    sw.add_to_device(EP, quiet, false, None, false).unwrap();
    let before = sw.profile_cut(EP, None);
    let path = sw.apo().profiles().join(sw.profile(quiet).unwrap().file);
    put(&path, QUIET.replace("-6 dB", "-9 dB").replace('\n', "\r\n").as_bytes());
    // (a change in the same moment and of the same size is still another file: its time)
    let long_ago = std::time::UNIX_EPOCH + Duration::from_nanos(1);
    files::set_times(&path, long_ago, long_ago).unwrap();
    sw.apply(false);
    (before, sw.profile_cut(EP, None))
}

#[test]
fn a_changed_profile_is_measured_again() {
    let mut c = checks();
    let (_top, mut sw, quiet, _loud) = matched();
    let (before, cut) = quiet_changed(&mut sw, &quiet);
    let after = (cut, section(&sw, "Headset (EarPods)", false)[0].clone());
    c.check(
        "matched profiles: a profile whose file changed is measured again (3 dB quieter: the other 3 dB lower)",
        round1(after.0 - before) == -3.0 && after.1 == format!("Preamp: {:.1} dB", after.0),
        &(before, after),
    );
}

#[test]
fn off_for_now_of_matched_profiles() {
    // (the same test's last check: EQ off for now on the device of the changed profile)
    let mut c = checks();
    let (_top, mut sw, quiet, _loud) = matched();
    let (_, cut) = quiet_changed(&mut sw, &quiet);
    let off = sw.compare_toggle(Some(EP)).unwrap();
    let want = round1((level(LOUD) + cut).min(0.0));
    let during = section(&sw, "Headset (EarPods)", false);
    sw.compare_toggle(Some(EP)).unwrap();
    c.check(
        "matched profiles: “off for now” is as loud as the EQ plays, turned down too; no pre-amp of the profiles \
         before it",
        matches!(&off, Some(Toggled::Off { compare }) if compare.db == Some(want))
            && during == ["Include: profiles\\_compare.txt"],
        &(off, want, during),
    );
}

const MINE: &str =
    "Preamp: -4 dB\nFilter 1: ON PK Fc 100 Hz Gain 6 dB Q 0.7\nFilter 2: ON PK Fc 3000 Hz Gain -4 dB Q 2\n";

/// test_compare_off.py's stand-in: "Mine" imported and on the headset.
fn with_mine(name: &str) -> (std::path::PathBuf, Switcher, String) {
    let (top, mut sw) = one_device(name);
    let pid = profile(&mut sw, &top, "Mine", MINE);
    sw.add_to_device(EP, &pid, true, None, false).unwrap();
    (top, sw, pid)
}

#[test]
fn off_follows_the_eq_as_it_played() {
    // (off is matched to the EQ as it played: turned down with the device's other profiles; an EQ louder than none
    // gets no pre-amp, as "off" is never turned up; an EQ taken off the device while on leaves nothing to match)
    let mut c = checks();
    let (top, mut sw, mine) = with_mine("off follows");
    let quiet = profile(&mut sw, &top, "Quiet", "Preamp: -12 dB\n");
    let loud = profile(&mut sw, &top, "Loud", "Filter 1: ON PK Fc 1000 Hz Gain 6 dB Q 0.7\n");
    let heading = "Headset (EarPods)";
    sw.add_to_device(EP, &loud, true, None, false).unwrap();
    sw.set_active(EP, None).unwrap();
    let louder = (sw.off_level(EP), eq_lines(&sw, heading));
    sw.add_to_device(EP, &quiet, false, None, false).unwrap();
    sw.set_profiles_matched(true).unwrap();
    sw.set_active(EP, Some(&mine)).unwrap();
    let cut = sw.profile_cut(EP, None);
    sw.set_active(EP, None).unwrap();
    let mine_file = text(&sw.apo().profiles().join("Mine.txt"));
    let want = round1((level(&mine_file) + cut).min(0.0));
    let matched = (sw.off_level(EP).map(|o| o.db), eq_lines(&sw, heading));
    // (Mine was on before it: the device's "last" is an older EQ than the one removed)
    sw.set_active(EP, Some(&loud)).unwrap();
    sw.remove_from_device(EP, &loud).unwrap();
    let removed = (sw.device_record(EP).unwrap().active, sw.off_level(EP), eq_lines(&sw, heading));
    let louder_ok = louder.0.as_ref().is_some_and(|o| o.louder && o.db == 0.0) && louder.1.is_empty();
    c.check(
        "off: an EQ louder than none gets no pre-amp, and it is said; with the device's profiles at the same \
         loudness, off is as loud as the EQ played, turned down too; an EQ removed from the device while it was on \
         leaves a plain off, not matched to an older EQ",
        louder_ok
            && cut < 0.0
            && matched == (Some(want), vec![format!("Preamp: {want:.1} dB")])
            && removed == (None, None, Vec::new()),
        &(louder, cut, want, matched, removed),
    );
}

#[test]
fn settings_put_aside_by_features_come_back() {
    // (Match loudness's two tick boxes were a feature of Features until 1.7.16: hidden, your two settings were put
    // aside in "features_kept" and the defaults used. The boxes always show now, so a start gives yours back)
    let mut c = checks();
    let (top, mut sw, _mine) = with_mine("features kept");
    let mut aside = Dict::new();
    aside.insert("onoff_matched".to_owned(), Value::Bool(false));
    aside.insert("profiles_matched".to_owned(), Value::Bool(true));
    let mut kept = Dict::new();
    kept.insert("match loudness".to_owned(), Value::Dict(aside));
    kept.insert("other".to_owned(), Value::Int(5));
    sw.settings_mut().insert("features_kept".to_owned(), Value::Dict(kept));
    sw.save().unwrap();
    let again =
        switcher(&top.join("s.json"), &top.join("apo").join("config"), &StandIn::new(vec![headset()], Some("{5}")));
    let mut other = Dict::new();
    other.insert("other".to_owned(), Value::Int(5));
    let got = (
        again.get("onoff_matched").cloned(),
        again.get("profiles_matched").cloned(),
        again.get("features_kept").cloned(),
    );
    c.check(
        "settings: Match loudness's two settings that Features had put aside are in use again after a start, and no \
         longer aside; another feature's value stays aside",
        got == (Some(Value::Bool(false)), Some(Value::Bool(true)), Some(Value::Dict(other))),
        &got,
    );
}

const OLD: &[u8] = b"Preamp: -3 dB\r\nFilter 1: ON PK Fc 1000 Hz Gain 3 dB Q 1\r\n# a note\r\n";
const NEW: &str =
    "Preamp: -5 dB\nFilter 1: ON PK Fc 1000 Hz Gain 5 dB Q 1\nFilter 2: ON PK Fc 3000 Hz Gain -2 dB Q 2\n";

#[test]
fn on_for_names_only_the_devices_where_it_is_on() {
    let mut c = checks();
    let top = folder("on for");
    let devices = StandIn::new(vec![headset(), Endpoint::new("{6}", "Speakers", "Realtek", ACTIVE, true)], Some("{5}"));
    let mut sw = switcher(&top.join("s.json"), &fake_apo(&top), &devices);
    let speakers = "Speakers|Realtek";
    let pid = sw.import_profile(&put(&top.join("Mine.txt"), OLD), Some("Mine")).unwrap();
    sw.add_to_device(EP, &pid, true, None, false).unwrap();
    sw.add_to_device(speakers, &pid, false, None, false).unwrap();
    let other = sw.import_profile(&put(&top.join("Other.txt"), OLD), Some("Other")).unwrap();
    sw.add_to_device(speakers, &other, true, None, false).unwrap();
    let one = sw.on_for(&pid);
    let mut used = sw.used_by(&pid);
    used.sort();
    // (now on for both: in Devices' order, A to Z by the name shown)
    sw.add_to_device(speakers, &pid, true, None, false).unwrap();
    sw.set_nickname(EP, "Zed").unwrap();
    let both = sw.on_for(&pid);
    c.check(
        "core: on_for gives the devices that have a profile switched on, in Devices' order, not the ones that only \
         have it in their list (used_by gives both)",
        one == [EP]
            && used == ["Headset (EarPods)", "Speakers (Realtek)"]
            && both == [speakers, EP]
            && sw.on_for(&other).is_empty()
            && sw.on_for("gone").is_empty(),
        &(one, used, both),
    );
}

/// Make an EQ's own long name (79 characters).
const LONG: &str = "Truthear GATe (Wide Bore Tips) (L800 IEM) to Diffuse field 5128 -1dB per octave";

#[test]
fn a_long_name_two_times_gives_two_files() {
    // (with a name of 77 characters or more and its file there, safe_name("<name> 2", 80) cut the number off, so each
    // try gave the same file name and import_profile never ended: a second Use on device stopped the window)
    let mut c = checks();
    let (top, sw) = one_device("long names twice");
    let eq = put(&top.join("In.txt"), NEW.as_bytes());
    // (the imports in a thread of their own, so an import that never ended stops the check, not the run)
    let (tx, rx) = mpsc::channel();
    let worker = std::thread::spawn(move || {
        let mut sw = sw;
        for size in [77, 78, 79, 80] {
            let name: String = format!("{LONG}{}", "x".repeat(20)).chars().take(size).collect();
            let files: Vec<String> = (0..2)
                .map(|_| {
                    let pid = sw.import_profile(&eq, Some(&name)).unwrap();
                    sw.profile(&pid).unwrap().file
                })
                .collect();
            let made = files.iter().all(|f| sw.apo().profiles().join(f).is_file());
            tx.send((size, files, made)).unwrap();
        }
    });
    let seen: Vec<(usize, Vec<String>, bool)> =
        (0..4).filter_map(|_| rx.recv_timeout(testkit::seconds(20.0)).ok()).collect();
    if seen.len() == 4 {
        worker.join().unwrap();
    }
    let numbered = regex::Regex::new(r" \(2\)( \d)?\.txt$").unwrap();
    let ok = seen.len() == 4
        && seen.iter().all(|(_, f, made)| {
            f[0] != f[1]
                && *made
                && f.iter().all(|x| x.ends_with(".txt") && x.chars().count() <= 84)
                && numbered.is_match(&f[1])
        });
    c.check(
        "core: a profile name of 77, 78, 79 or 80 characters imported two times gives two different files of 80 \
         characters or fewer (the number is after the cut), and the import ends",
        ok,
        &seen,
    );
}

#[test]
fn long_names_with_a_period_give_short_files_that_keep_their_start() {
    // (textfile.safe_name kept the text after the last period as an extension, so these files had 179 to 208
    // characters or lost the middle of the name)
    let mut c = checks();
    let (top, mut sw) = one_device("long names with a period");
    let eq = put(&top.join("In.txt"), NEW.as_bytes());
    let names = [
        "Sennheiser HD 600 Harman in-ear v2.1 - best fit 10 filters and more words for the length".to_owned(),
        "abcdefghij.klmnopqrst ".repeat(5),
        format!("{}A (2)", "W".repeat(77)),
        LONG.chars().take(77).collect(),
    ];
    let mut made = Vec::new();
    for name in &names {
        for _ in 0..2 {
            let pid = sw.import_profile(&eq, Some(name)).unwrap();
            made.push((name.clone(), sw.profile(&pid).unwrap().file));
        }
    }
    let files: Vec<&String> = made.iter().map(|(_, f)| f).collect();
    let start = |s: &str| s.chars().take(40).collect::<String>();
    c.check(
        "core: long names with a period give files of 84 characters or fewer that start as the name",
        made.iter().all(|(n, f)| f.chars().count() <= 84 && f.ends_with(".txt") && start(f) == start(n)),
        &files,
    );
    let distinct = files.iter().collect::<std::collections::BTreeSet<_>>().len();
    c.check("core: the two imports of each name give two different files", distinct == files.len(), &files);
    let open = regex::Regex::new(r"\(\d*\.txt$").unwrap();
    c.check(
        "core: no file name ends in an open bracket (\" (.txt\", \" (2.txt\")",
        !files.iter().any(|f| open.is_match(f)),
        &files,
    );
}

#[test]
fn a_profile_file_is_cut_as_one_name_and_keeps_a_number_of_two_digits() {
    // (a period near the end of a long name, and a number of two digits after the cut)
    let mut c = checks();
    let (top, mut sw) = one_device("cut as one name");
    let eq = put(&top.join("In.txt"), NEW.as_bytes());
    let pid = sw.import_profile(&eq, Some(&format!("{} HD 600 Mk.II", "y".repeat(100)))).unwrap();
    let first = sw.profile(&pid).unwrap().file;
    c.check(
        "core: a long name with \"Mk.II\" at its end gives a file cut as one name (no \".II\" kept)",
        first == format!("{}.txt", "y".repeat(80)),
        &first,
    );
    let long = "z".repeat(90);
    let files: Vec<String> = (0..12)
        .map(|_| {
            let pid = sw.import_profile(&eq, Some(&long)).unwrap();
            sw.profile(&pid).unwrap().file
        })
        .collect();
    let distinct = files.iter().collect::<std::collections::BTreeSet<_>>().len();
    c.check(
        "core: the twelfth import of a long name keeps \" (12)\" after the cut, and each file is different",
        files[11] == format!("{} (12).txt", "z".repeat(75)) && distinct == 12,
        &files,
    );
}

// ---------------------------------------------------------------- the start's own rules (no Python test of their own)

#[test]
fn each_start_writes_switcher_txt_again_unless_the_settings_could_not_be_read() {
    let mut c = checks();
    let (top, mut sw, _mine) = with_mine("start writes switcher.txt");
    let own = sw.apo().own().join("switcher.txt");
    let right = bytes(&own);
    put(&own, b"Device: all\r\n");
    let conf = top.join("apo").join("config");
    let devices = StandIn::new(vec![headset()], Some("{5}"));
    let mut again = switcher(&top.join("s.json"), &conf, &devices);
    let written = again.apply_at_start();
    let back = bytes(&own) == right;
    // (a damaged settings file: from its empty settings every EQ would go off)
    put(&own, b"Device: all\r\n");
    put(&top.join("s.json"), b"{ damaged");
    let mut damaged = switcher(&top.join("s.json"), &conf, &devices);
    let held = (damaged.apply_at_start(), bytes(&own));
    c.check(
        "start: switcher.txt is written again as the settings say (it was changed or removed), but not when the \
         settings couldn't be read",
        written && back && !held.0 && held.1 == b"Device: all\r\n",
        &(written, back, held.0),
    );
    sw.apply(false);
}

#[test]
fn the_first_start_shows_the_simple_app() {
    let mut c = checks();
    let top = folder("first start");
    let conf = fake_apo(&top);
    let data = top.join("data").join("settings.json");
    let devices = StandIn::new(vec![headset()], Some("{5}"));
    let mut sw = switcher(&data, &conf, &devices);
    let first = sw.is_first_start();
    sw.first_start().unwrap();
    let saved = base::files::read_json(&data);
    let features = saved.as_ref().and_then(|s| s.get("features")).cloned();
    let again = switcher(&data, &conf, &devices);
    let mut simple = Dict::new();
    simple.insert("mode".to_owned(), Value::from("simple"));
    simple.insert("on".to_owned(), Value::List(Vec::new()));
    simple.insert("defaults".to_owned(), Value::Bool(true));
    c.check(
        "start: a first start (no settings.json) shows the simple app (Features: Simple), saved at once; the next \
         start is no first start",
        first && features == Some(Value::Dict(simple)) && !again.is_first_start(),
        &(first, features),
    );
}

#[test]
fn a_switcher_txt_that_cannot_be_written_is_logged_and_told() {
    let mut c = checks();
    let (_top, mut sw, pid) = with_mine("switcher.txt not written");
    let told = listen(&mut sw);
    let own = sw.apo().own();
    let before = bytes(&own.join("switcher.txt"));
    // (one log for the whole test program: the other tests' lines go there too, so its line is found by its folder)
    let log = session().folder("the log of core").join("app.log");
    base::log::install(base::log::Log::open(&log, testkit::clock_at(2026, 12, 22, 10, 20, 30)).unwrap());
    let switched = testkit::power_cut(&own, || sw.set_active(EP, None));
    let logged: Vec<String> = String::from_utf8_lossy(&bytes(&log))
        .lines()
        .filter(|l| l.contains(&own.display().to_string()))
        .map(str::to_owned)
        .collect();
    c.check(
        "switcher.txt: one that can't be written is a line in the log: the file and the error",
        logged == [format!("2026-12-22 10:20:30  Couldn't write {}\\switcher.txt: power cut (test)", own.display())],
        &logged,
    );
    let said = told.lock().unwrap().clone();
    let error = said.iter().find(|t| t.what == What::Apo).and_then(|t| t.error.clone());
    c.check(
        "switcher.txt: one that can't be written is left as it was; the switch is kept in the settings and told \
         (\"apo\" with its words, for the log), not shown as an error",
        switched.is_ok_and(|changed| changed)
            && bytes(&own.join("switcher.txt")) == before
            && sw.device_record(EP).is_some_and(|r| r.active.is_none() && r.last == Some(pid.clone()))
            && error.as_deref() == Some("power cut (test)"),
        &said,
    );
}

#[test]
fn after_a_restore_nothing_is_written() {
    let mut c = checks();
    let (top, mut sw, pid) = with_mine("after a restore");
    let settings = bytes(&top.join("s.json"));
    let own = sw.apo().own().join("switcher.txt");
    let apo_file = bytes(&own);
    sw.stop_writing();
    sw.set("notify", Value::Bool(false), true).unwrap();
    sw.set_active(EP, None).unwrap();
    let refused = sw.add_to_apo(true).is_err();
    c.check(
        "start: after Load a backup nothing more is written before the restart: neither the settings nor APO's files",
        bytes(&top.join("s.json")) == settings && bytes(&own) == apo_file && refused && sw.read_only(),
        &(pid, refused),
    );
}
