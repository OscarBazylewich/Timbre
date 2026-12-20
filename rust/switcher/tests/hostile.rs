//! Settings files from outside the app's own use: the app's settings.json as a restored backup or a hand edit brings
//! it, and the profile files an EQ file's name makes. A profile's file can't name a file outside the profiles folder,
//! values of the wrong types are dropped or reset, and a file 1.7.17 couldn't start with starts here. Ported from
//! tests\switcher\test_hostile_settings.py (its checks of the settings and of profiles' file names; renaming, EQ
//! Switcher's bring-over and Benchmark's words are the actions' own), and test_files_survive.py's checks of the
//! settings file and the profiles' EQ files.

mod common;

use base::pyjson::{Dict, Value};
use common::*;
use switcher::{StandIn, Switcher, plain_profile_file};
use testkit::checks;

/// A Switcher on a stand-in APO folder in `top`, with this settings file's text.
fn with_settings(top: &std::path::Path, settings: &[u8]) -> Switcher {
    let conf = fake_apo(top);
    let path = put(&top.join("data").join("settings.json"), settings);
    switcher(&path, &conf, &StandIn::new(vec![headset()], Some("{5}")))
}

/// A file of the user's outside the app's folders, with its words.
fn users_file(top: &std::path::Path) -> std::path::PathBuf {
    put(&top.join("Documents").join("thesis.docx"), b"my thesis")
}

fn num(p: &Dict, key: &str) -> Option<f64> {
    p.get(key).and_then(Value::as_f64)
}

#[test]
fn a_profiles_file_from_settings_stays_in_the_profiles_folder() {
    // (a backup's settings.json named "C:\...\thesis.docx" as a profile's file: Delete removed it for good, Use on
    // device wrote EQ text over it, Rename moved it into the profiles folder)
    let mut c = checks();
    let top = folder("a profile's file");
    let mine = users_file(&top);
    let settings = format!(
        r#"{{"profiles": {{"abs": {{"name": "Abs", "file": {}}}, "up": {{"name": "Up", "file": "..\\..\\Documents\\thesis.docx"}},
        "ads": {{"name": "Ads", "file": "a.txt:hidden"}}, "dir": {{"name": "Dir", "file": "sub\\a.txt"}},
        "con": {{"name": "Con", "file": "CON.txt"}},
        "ok": {{"name": "Ok", "file": "Ok.txt", "preamp": null, "filters": "x", "source": 5}},
        "real": {{"name": "Real", "file": "Real.txt", "preamp": -3.2, "filters": 5, "graphic": false}}}}}}"#,
        base::pyjson::dumps(&Value::from(mine.to_string_lossy().as_ref()), &base::pyjson::Style::COMPACT)
    );
    let sw = with_settings(&top, settings.as_bytes());
    let ids: Vec<&String> = sw.profiles().keys().collect();
    let ok = sw.profiles().get("ok").and_then(Value::as_dict).cloned().unwrap_or_default();
    c.check(
        "settings: profiles whose file is a path, a stream or not a .txt file in the profiles folder are dropped; the \
         good one is kept with its values reset to their types",
        ids == ["ok", "real"]
            && ok.get("preamp") == Some(&Value::Float(0.0))
            && ok.get("filters") == Some(&Value::Int(0))
            && !ok.contains_key("source"),
        &sw.profiles(),
    );
    let real = sw.profiles().get("real").and_then(Value::as_dict).cloned().unwrap_or_default();
    c.check(
        "settings: a real profile keeps its values: its filter count and pre-amp",
        (num(&real, "filters"), num(&real, "preamp")) == (Some(5.0), Some(-3.2)),
        &real,
    );
}

#[test]
fn settings_nested_too_deep() {
    // (200,000 "[": json raised RecursionError, which is no ValueError: the Switcher's start failed)
    let mut c = checks();
    let top = folder("nested too deep");
    let sw = with_settings(&top, "[".repeat(200_000).as_bytes());
    let data = top.join("data");
    c.check(
        "settings: a file nested too deep is kept aside and the app starts with fresh settings",
        sw.profiles().is_empty() && data.join("settings.json.bad").is_file(),
        &std::fs::read_dir(&data).map(|d| d.flatten().map(|e| e.file_name()).collect::<Vec<_>>()).ok(),
    );
}

#[test]
fn a_profiles_file_name_from_an_eq_files_name() {
    // (a profile's name comes from the EQ file's name: its file in APO's profiles folder is made from it)
    let mut c = checks();
    let top = folder("a profile's file name");
    let mut sw = with_settings(&top, b"{}");
    let eq = put(&top.join("src.txt"), b"Preamp: -1 dB\r\n");
    let made: Vec<String> = ["..\\..\\evil", "C:\\x", "a:b", "CON", "x\r\nInclude: y", "<b>x</b>"]
        .iter()
        .map(|name| {
            let pid = sw.import_profile(&eq, Some(name)).unwrap();
            sw.profile(&pid).unwrap().file
        })
        .collect();
    c.check(
        "profiles: each profile's file from an odd name is a plain .txt name in the profiles folder",
        made.iter().all(|f| plain_profile_file(f) && sw.apo().profiles().join(f).is_file()),
        &made,
    );
}

#[test]
fn settings_1_7_17_could_not_start_with() {
    // (two settings files stopped 1.7.17's start altogether: a profile's pre-amp written as an integer too large for a
    // float (OverflowError), and a list among a device's profiles (TypeError). Each starts here, the value dropped)
    let mut c = checks();
    let top = folder("1.7.17 couldn't start");
    let huge = format!(r#"{{"profiles": {{"a": {{"name": "A", "file": "a.txt", "preamp": 1{}}}}}}}"#, "0".repeat(400));
    let sw = with_settings(&top.join("huge"), huge.as_bytes());
    let preamp = sw.profile("a").map(|p| p.preamp);
    let listed = br#"{"profiles": {"a": {"name": "A", "file": "a.txt"}}, "devices": {"k": {"label": "K", "guids": ["{5}"], "profiles": [["a"], "a"]}}}"#;
    let sw2 = with_settings(&top.join("list"), listed);
    let profiles = sw2.device_record("k").map(|r| r.profiles);
    c.check(
        "settings: a pre-amp too large for a float, or a list among a device's profiles, no longer stops the start: \
         the pre-amp is 0, the list is left out",
        preamp == Some(0.0) && profiles == Some(vec!["a".to_owned()]),
        &(preamp, profiles),
    );
}

#[test]
fn the_switchers_settings() {
    let mut c = checks();
    let top = folder("settings survive");
    let conf = fake_apo(&top);
    let path = top.join("data").join("settings.json");
    let devices = StandIn::new(vec![headset()], Some("{5}"));
    let mut sw = switcher(&path, &conf, &devices);
    sw.save().unwrap();
    c.check("settings: the save writes the file", path.is_file(), &path);
    let notify = sw.get("notify").is_some_and(|n| n == &Value::Bool(true));
    sw.settings_mut().insert("notify".to_owned(), Value::Bool(!notify));
    let cut = testkit::saved_under_cut(&top.join("data"), || sw.save());
    c.check(
        "settings: a power cut in the middle of a save leaves the file as it was, and no temporary file",
        cut.changed.is_empty() && cut.left.is_empty(),
        &cut,
    );
    let mut said = Vec::new();
    for raw in damaged() {
        put(&path, &raw);
        let again = switcher(&path, &conf, &devices);
        said.push((
            again.profiles().is_empty(),
            top.join("data").join("settings.json.bad").is_file() || raw.is_empty(),
        ));
    }
    c.check(
        "settings: a damaged file is kept aside and the Switcher starts with fresh settings",
        said.iter().all(|s| *s == (true, true)),
        &said,
    );
}

#[test]
fn switcher_txt_through_a_power_cut() {
    // (test_files_survive.py's test_switcher_txt_and_the_compare_file, up to the compare file, which is the on/off
    // hotkey's)
    let mut c = checks();
    let top = folder("switcher.txt survives");
    let conf = fake_apo(&top);
    let mut sw = switcher(&top.join("data").join("settings.json"), &conf, &StandIn::new(vec![headset()], Some("{5}")));
    let eq = put(&top.join("Mine.txt"), b"Preamp: -2 dB\r\nFilter 1: ON PK Fc 100 Hz Gain 3 dB Q 1\r\n");
    let pid = sw.import_profile(&eq, Some("Mine")).unwrap();
    sw.add_to_device(EP, &pid, true, None, false).unwrap();
    let own = sw.apo().own();
    c.check("switcher.txt: written for the device's EQ", own.join("switcher.txt").is_file(), &own);
    let cut = testkit::saved_under_cut(&own, || sw.set_active(EP, None).map(|_| ()));
    c.check(
        "switcher.txt: a power cut in the middle of a switch leaves it as it was",
        cut.changed.is_empty() && cut.left.is_empty(),
        &cut,
    );
}

#[test]
fn the_profiles_eq_files() {
    // (test_files_survive.py's test_the_profiles_eq_files, but for the update's power cut, which is the update's own)
    let mut c = checks();
    let top = folder("profiles survive");
    let conf = fake_apo(&top);
    let mut sw = switcher(&top.join("data").join("settings.json"), &conf, &StandIn::new(vec![headset()], Some("{5}")));
    let eq = put(&top.join("Mine.txt"), b"Preamp: -2 dB\r\nFilter 1: ON PK Fc 100 Hz Gain 3 dB Q 1\r\n");
    let profiles = sw.apo().profiles();
    let watched = if profiles.is_dir() { profiles.clone() } else { top.clone() };
    let cut = testkit::saved_under_cut(&watched, || {
        sw.import_profile(&eq, Some("Mine")).map(|_| ()).map_err(std::io::Error::other)
    });
    c.check(
        "profiles: a power cut in the middle of an import leaves no profile file and no temporary file",
        !cut.changed.iter().any(|p| p.starts_with(&profiles)) && cut.left.is_empty(),
        &cut,
    );
    let pid = sw.import_profile(&eq, Some("Mine")).unwrap();
    let path = profiles.join(sw.profile(&pid).unwrap().file);
    sw.add_to_device(EP, &pid, true, None, false).unwrap();
    let mut said = Vec::new();
    for raw in damaged() {
        put(&path, &raw);
        let level = eqtext::level(&base::files::read(&path).unwrap(), 48000.0);
        let switched = sw.set_active(EP, None).is_ok() && sw.set_active(EP, Some(&pid)).is_ok();
        said.push(level.db.is_finite() && switched);
    }
    c.check(
        "profiles: a damaged profile file is read with no error, and the device switches to it and away",
        said.iter().all(|ok| *ok),
        &said,
    );
}
