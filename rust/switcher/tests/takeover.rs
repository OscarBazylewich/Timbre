//! Taking over from EQ Switcher, on stand-ins in each test's own folder: EQ Switcher's folder, its switcher.txt and
//! its settings are made up there, never the real EQ Switcher. Its per-device file isn't offered as an EQ, its
//! profiles (their files copied) and choices come over once, an EQ file with a profile's contents counts as that
//! profile, and setting up turns its line in config.txt off; settings of the wrong shape bring their good profiles,
//! and a profile brought over has no source. Ported from tests\switcher\test_takeover.py and
//! test_hostile_settings.py's checks of the bring-over, with the first start's own rules (ui\app.py).

mod common;

use std::path::{Path, PathBuf};

use base::pyjson::Value;
use common::*;
use switcher::{StandIn, Switcher};
use testkit::checks;

const OLD: &str = r#"{"profiles": {"p1": {"name": "EarPods", "file": "EarPods.txt", "filters": 2, "preamp": -26.7},
"gone": {"name": "Lost", "file": "lost.txt"}}, "devices": {"Headset|EarPods": {"label": "Headset (EarPods)",
"guids": ["{5}"], "profiles": ["p1", "gone"], "active": "p1"}}, "hotkey": "Ctrl+Alt+Q", "notify": false}"#;

/// The takeover's stand-ins: a stand-in APO folder with EQ Switcher's profiles folder (EarPods.txt) and its
/// switcher.txt; config.txt with EQ Switcher's line on and two lines off; EQ Switcher's settings (old.json: the
/// profile "EarPods" and one whose file is gone, the headset's choices, its hotkey, notices off); the headset {5},
/// playing; and AutoEQ Studio's Switcher on new.json. Returns (top, APO's config folder, EQ Switcher's profiles
/// folder, its settings, the switcher).
fn takeover(name: &str) -> (PathBuf, PathBuf, PathBuf, PathBuf, Switcher) {
    let top = folder(name);
    let conf = fake_apo(&top);
    let old_dir = conf.join("EQ Switcher").join("profiles");
    put(&old_dir.join("EarPods.txt"), testkit::apo::EARPODS);
    put(
        &conf.join("EQ Switcher").join("switcher.txt"),
        b"Device: {5}\r\nInclude: profiles\\EarPods.txt\r\nDevice: all\r\n",
    );
    put(
        &conf.join("config.txt"),
        b"# Include: Samson.txt\r\n# (EQ Switcher) Include: EarPods.txt\r\nInclude: EQ Switcher\\switcher.txt\r\n",
    );
    let old = put(&top.join("old.json"), OLD.as_bytes());
    let sw = switcher(&top.join("new.json"), &conf, &StandIn::new(vec![headset()], Some("{5}")));
    (top, conf, old_dir, old, sw)
}

fn names(paths: &[PathBuf]) -> Vec<String> {
    paths.iter().map(|p| switcher::py::basename(p)).collect()
}

#[test]
fn eq_switcher_taken_over_as_one_chain() {
    let mut c = checks();
    let (_top, conf, old_dir, old, mut sw) = takeover("takeover");
    let refs = names(&sw.apo().referenced_files().unwrap());
    c.check(
        "takeover: EQ Switcher's per-device file isn't offered as an EQ; a line another app turned off still is",
        refs == ["Samson.txt", "EarPods.txt"],
        &refs,
    );
    let n = sw.bring_over(&old, &old_dir).unwrap();
    let rec = sw.device_record(EP).unwrap();
    c.check(
        "takeover: EQ Switcher's profiles (their files copied) and choices come over; one whose file is gone doesn't",
        n == 1
            && rec.profiles == ["p1"]
            && rec.active.as_deref() == Some("p1")
            && sw.get("hotkey") == Some(&Value::from("Ctrl+Alt+Q"))
            && sw.get("notify") == Some(&Value::Bool(false))
            && sw.apo().profiles().join("EarPods.txt").is_file(),
        &(n, rec),
    );
    let again = sw.bring_over(&old, &old_dir).unwrap();
    c.check("takeover: brought over once (a second time does nothing)", again == 0, &again);
    c.check(
        "takeover: an EQ file with a profile's contents counts as that profile (not offered again)",
        sw.has_profile_like(&conf.join("EarPods.txt")) && !sw.has_profile_like(&conf.join("Samson.txt")),
        &sw.profiles(),
    );
    let off = sw.add_to_apo(true).unwrap();
    c.check(
        "takeover: setting up turns EQ Switcher's line off, so the two never both apply an EQ",
        off == ["Include: EQ Switcher\\switcher.txt"] && sw.apo().includes_studio().unwrap(),
        &off,
    );
}

/// A Switcher on a stand-in APO folder in `here`, with settings "{}" (not a first start).
fn studio(here: &Path) -> Switcher {
    let path = put(&here.join("data").join("settings.json"), b"{}");
    switcher(&path, &fake_apo(here), &StandIn::new(vec![headset()], Some("{5}")))
}

/// A file of the user's outside the app's folders, with its words.
fn users_file(top: &Path) -> PathBuf {
    put(&top.join("Documents").join("thesis.docx"), b"my thesis")
}

fn json_text(v: &str) -> String {
    base::pyjson::dumps(&Value::from(v), &base::pyjson::Style::COMPACT)
}

#[test]
fn eq_switchers_settings_of_the_wrong_shape() {
    // (EQ Switcher's settings whose devices were a list, or a device's profiles a number: the first start failed,
    // and the bring-over never ran again; a profile's file as a path copied the user's file in)
    let mut c = checks();
    let top = folder("wrong shape");
    let mine = users_file(&top);
    let old_profiles = top.join("old profiles");
    put(&old_profiles.join("Good.txt"), b"Preamp: -1 dB\r\n");
    let good = r#""g": {"name": "Good", "file": "Good.txt"}"#;
    let cases = [
        ("devices a list", format!(r#"{{"profiles": {{{good}}}, "devices": ["x"]}}"#)),
        (
            "profiles a number",
            format!(r#"{{"profiles": {{{good}}}, "devices": {{"{EP}": {{"profiles": 5, "guids": "{{5}}"}}}}}}"#),
        ),
        (
            "a path",
            format!(
                r#"{{"profiles": {{"p": {{"name": "P", "file": {}}}, {good}}}, "devices": {{"{EP}": {{"profiles": ["p", "g"], "guids": ["{{5}}", "-x"], "active": "p"}}}}}}"#,
                json_text(&mine.to_string_lossy())
            ),
        ),
    ];
    let mut seen = Vec::new();
    for (name, old) in &cases {
        let here = top.join(name);
        let mut sw = studio(&here);
        let old_settings = put(&here.join("eq switcher.json"), old.as_bytes());
        let n = sw.bring_over(&old_settings, &old_profiles).map_err(|e| e.to_string());
        let mut ids: Vec<String> = sw.profiles().keys().cloned().collect();
        ids.sort();
        seen.push((*name, n, ids, sw.device_record(EP).map(|r| r.guids)));
    }
    c.check(
        "bring over: EQ Switcher's settings of the wrong shape bring their good profiles, no error",
        seen.iter().all(|(_, n, ids, _)| *n == Ok(1) && *ids == ["g"])
            && !seen[2].3.as_ref().is_some_and(|g| g.contains(&"-x".to_owned())),
        &seen,
    );
    c.check(
        "bring over: the user's file named as a profile's file is untouched and not copied in",
        bytes(&mine) == b"my thesis",
        &mine,
    );
}

#[test]
fn eq_switchers_profiles_come_without_a_source() {
    // (the same for EQ Switcher's profiles brought over: the owner, 2026-12-18)
    let mut c = checks();
    let top = folder("without a source");
    let old_profiles = top.join("old profiles");
    put(&old_profiles.join("Good.txt"), b"Preamp: -1 dB\r\n");
    let preset = put(&top.join("Elsewhere").join("Preset.txt"), b"Preamp: -1 dB\r\n");
    let here = top.join("studio");
    let mut sw = studio(&here);
    let old = format!(
        r#"{{"profiles": {{"g": {{"name": "Good", "file": "Good.txt", "source": {}}}}}}}"#,
        json_text(&preset.to_string_lossy())
    );
    let old_settings = put(&here.join("eq switcher.json"), old.as_bytes());
    sw.bring_over(&old_settings, &old_profiles).unwrap();
    sw.rename_profile("g", "Renamed").unwrap();
    let left: Vec<String> = std::fs::read_dir(preset.parent().unwrap())
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    c.check(
        "bring over: a profile from EQ Switcher has no source, and renaming it leaves the file named there alone",
        sw.profile("g").is_some_and(|p| p.source.is_none()) && left == ["Preset.txt"],
        &(sw.profile("g"), left),
    );
}

// ---------------------------------------------------------------- the first start (ui\app.py)

#[test]
fn eq_switcher_comes_over_at_the_first_start_only() {
    let mut c = checks();
    let (top, conf, _old_dir, old, _sw) = takeover("first start");
    let devices = StandIn::new(vec![headset()], Some("{5}"));
    // (no settings.json: the very first start)
    let mut first = switcher(&top.join("first").join("settings.json"), &conf, &devices);
    let was_first = first.is_first_start();
    let from_before = first.has_profiles_from(&old);
    let brought = first.bring_over_at_start(&old);
    let from = first.has_profiles_from(&old);
    let saved = base::files::read_json(first.path()).and_then(|s| s.get("profiles").and_then(|p| p.get("p1")).cloned());
    // (a later start: its settings are there)
    let later = switcher(&top.join("later").join("settings.json"), &conf, &devices);
    later.save().unwrap();
    let mut next = switcher(later.path(), &conf, &devices);
    let not_again = next.bring_over_at_start(&old);
    // (a first start without Equalizer APO: nothing to bring the profiles into)
    let nowhere = switcher::Apo::new(Some(top.join("nowhere")), None);
    let mut no_apo =
        Switcher::new(&top.join("no apo").join("settings.json"), nowhere, Box::new(devices.clone())).unwrap();
    let without = no_apo.bring_over_at_start(&old);
    // (another EQ file imported is no profile of EQ Switcher's)
    let imported = next.import_profile(&conf.join("Samson.txt"), None).is_ok() && !next.has_profiles_from(&old);
    c.check(
        "bring over: EQ Switcher's profiles and choices come over at the very first start (no settings file yet) with \
         Equalizer APO found, and are saved; not at a later start, nor without APO; only a profile brought over counts \
         as EQ Switcher's",
        was_first
            && !from_before
            && brought == 1
            && from
            && saved.is_some()
            && first.device_record(EP).is_some_and(|r| r.active.as_deref() == Some("p1"))
            && not_again == 0
            && next.profiles().len() == 1
            && without == 0
            && no_apo.profiles().is_empty()
            && imported,
        &(was_first, from_before, brought, from, not_again, without, imported),
    );
}
