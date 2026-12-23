//! The on/off hotkey's "EQ off for now, to compare", on a stand-in APO folder in each test's own folder: level-matched,
//! a pre-amp alone turned down to the EQ's loudness (in APO's file for that device); back on; truly off when "Match
//! loudness when EQ is off" is off; never saved; ended by choosing an EQ for the device, by switching a profile on
//! from Devices > Add a profile (the owner's decision of 2026-12-21) and by quitting; with no EQ on, the one the device
//! had last switched on (kept through a start); refused without APO's config folder. Then the words it is said in: the
//! notices (none while no device plays) and the window's bar. Ported from
//! tests\switcher\test_compare_off.py (its on/off hotkey's checks; the loudness measure's are eqtext's) and the word
//! checks of tests\ui\test_onoff_hotkey.py.

mod common;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use base::pyjson::Value;
use common::*;
use switcher::compare::{BAR_TITLE, ENABLE_AGAIN, NO_PROFILES, Notice, Toggled, compare_text};
use switcher::{Apo, Compare, OffLevel, StandIn, Switcher, Told, What};
use testkit::checks;

const MINE: &str =
    "Preamp: -4 dB\nFilter 1: ON PK Fc 100 Hz Gain 6 dB Q 0.7\nFilter 2: ON PK Fc 3000 Hz Gain -4 dB Q 2\n";
const HEADING: &str = "Headset (EarPods)";

/// test_compare_off.py's stand-in: "Mine" imported and on the headset {5}, which plays.
struct Mine {
    top: PathBuf,
    conf: PathBuf,
    devices: StandIn,
    sw: Switcher,
    pid: String,
}

impl Mine {
    fn new(name: &str) -> Mine {
        let top = folder(name);
        let conf = fake_apo(&top);
        let devices = StandIn::new(vec![headset()], Some("{5}"));
        let mut sw = switcher(&top.join("s.json"), &conf, &devices);
        // (written as Python's text mode writes it: Windows' line ends)
        let path = put(&top.join("Mine.txt"), MINE.replace('\n', "\r\n").as_bytes());
        let pid = sw.import_profile(&path, Some("Mine")).unwrap();
        sw.add_to_device(EP, &pid, true, None, false).unwrap();
        Mine { top, conf, devices, sw, pid }
    }

    /// Another Switcher on these devices and APO folder, as at the next start.
    fn make(&self, path: &Path) -> Switcher {
        switcher(path, &self.conf, &self.devices)
    }

    /// The loudness that "off" plays at for Mine: its level, never above 0.
    fn want(&self) -> f64 {
        let db = eqtext::level(&text(&self.sw.apo().profiles().join("Mine.txt")), 48000.0).db;
        eqtext::py::round(db.min(0.0), 1)
    }
}

/// Every change the switcher tells, kept.
fn listen(sw: &mut Switcher) -> Arc<Mutex<Vec<Told>>> {
    let told = Arc::new(Mutex::new(Vec::new()));
    let keep = told.clone();
    sw.on_change(move |t| keep.lock().unwrap().push(t.clone()));
    told
}

fn off_of(got: &Option<Toggled>) -> Option<&Compare> {
    match got {
        Some(Toggled::Off { compare }) => Some(compare),
        _ => None,
    }
}

fn on(name: &str) -> Option<Toggled> {
    Some(Toggled::On { name: Some(name.to_owned()) })
}

/// The headset's notice with these words.
fn notice(text: &str) -> Option<Notice> {
    Some(Notice { title: HEADING.to_owned(), text: text.to_owned() })
}

#[test]
fn off_for_now_level_matched_then_back() {
    let mut c = checks();
    let mut m = Mine::new("level-matched then back");
    let told = listen(&mut m.sw);
    let off = m.sw.compare_toggle(Some(EP)).unwrap();
    let want = m.want();
    let during = section(&m.sw, HEADING, true);
    let compare_file = bytes(&m.sw.compare_path());
    let saved = base::files::read_json(m.sw.path()).and_then(|s| s.get("compare").cloned());
    let back = m.sw.compare_toggle(Some(EP)).unwrap();
    let after = section(&m.sw, HEADING, true);
    let actives = told.lock().unwrap().iter().filter(|t| t.what == What::Active).count();
    let c_off = off_of(&off);
    c.check(
        "compare: off for now, level-matched, the device plays a pre-amp alone turned down to the EQ's loudness (APO's \
         file for it includes it instead of the EQ); never saved; pressed again, its EQ is back; the screens are told",
        c_off.is_some_and(|o| o.matched && o.db == Some(want))
            && want < 0.0
            && during.iter().any(|l| l == "Include: profiles\\_compare.txt")
            && compare_file == format!("Preamp: {want:.1} dB\r\n").into_bytes()
            && saved.is_none()
            && back == on("Mine")
            && after.iter().any(|l| l == "Include: profiles\\Mine.txt")
            && m.sw.compare().is_none()
            && actives == 2,
        &(off, during, String::from_utf8_lossy(&compare_file), back, after),
    );
}

#[test]
fn truly_off_when_not_level_matched() {
    let mut c = checks();
    let mut m = Mine::new("truly off");
    m.sw.set("onoff_matched", Value::Bool(false), true).unwrap();
    let off = m.sw.compare_toggle(Some(EP)).unwrap();
    let lines = section(&m.sw, HEADING, true);
    m.sw.compare_toggle(Some(EP)).unwrap();
    c.check(
        "compare: with Level-matched off, “off” is no EQ at all (the device's part of APO's file includes nothing)",
        off_of(&off).is_some_and(|o| !o.matched) && !lines.iter().any(|l| l.contains("Include:")),
        &lines,
    );
}

#[test]
fn every_off_is_the_off_to_compare() {
    // (the owner decided: Off in Devices was a plain off while the hotkey's off was at the EQ's loudness. With Match
    // loudness when EQ is off, each "off" is the same one; without it, each is no EQ and nothing else)
    let mut c = checks();
    let mut m = Mine::new("every off");
    let want = m.want();
    m.sw.compare_toggle(Some(EP)).unwrap();
    let hotkey = (eq_lines(&m.sw, HEADING), text(&m.sw.compare_path()).trim().to_owned());
    m.sw.compare_toggle(Some(EP)).unwrap();
    // (Off in Devices and in the tray; the Next EQ hotkey ends on it too)
    m.sw.set_active(EP, None).unwrap();
    let off = (m.sw.off_level(EP), eq_lines(&m.sw, HEADING));
    // (a start: Off stays as it was)
    let kept = m.make(m.sw.path()).off_level(EP);
    m.sw.set_onoff_matched(false).unwrap();
    let plain = (m.sw.off_level(EP), eq_lines(&m.sw, HEADING));
    m.sw.set_onoff_matched(true).unwrap();
    let ticked = eq_lines(&m.sw, HEADING);
    m.sw.set_active(EP, Some(&m.pid)).unwrap();
    let on = (m.sw.off_level(EP), eq_lines(&m.sw, HEADING));
    m.sw.set_active(EP, None).unwrap();
    // (no EQ that it had on: nothing to match)
    let pid = m.pid.clone();
    m.sw.remove_from_device(EP, &pid).unwrap();
    let none = (m.sw.off_level(EP), eq_lines(&m.sw, HEADING));
    let level = OffLevel { db: want, louder: false, complete: true, name: "Mine".to_owned() };
    let preamp = vec![format!("Preamp: {want:.1} dB")];
    c.check(
        "off: with Match loudness when EQ is off, a device switched off plays a pre-amp alone at the loudness of the \
         EQ it had on last, the same as the hotkey's off, also after a start; with the setting off, nothing at all; \
         ticked again, the pre-amp again; an EQ on has none of it; with no EQ left for the device, nothing",
        want < 0.0
            && hotkey == (vec!["Include: profiles\\_compare.txt".to_owned()], preamp[0].clone())
            && off == (Some(level.clone()), preamp.clone())
            && kept == Some(level)
            && plain == (None, Vec::new())
            && ticked == preamp
            && on == (None, vec!["Include: profiles\\Mine.txt".to_owned()])
            && none == (None, Vec::new()),
        &(want, hotkey, off, kept, plain, ticked, on, none),
    );
}

#[test]
fn another_choice_ends_it() {
    let mut c = checks();
    let mut m = Mine::new("another choice");
    m.sw.compare_toggle(Some(EP)).unwrap();
    // (the same EQ chosen again, e.g. in the tray: it's back)
    let pid = m.pid.clone();
    m.sw.set_active(EP, Some(&pid)).unwrap();
    let first = (m.sw.compare().cloned(), section(&m.sw, HEADING, true).iter().any(|l| l.contains("Mine.txt")));
    c.check("compare: choosing an EQ for the device ends it (the same one too)", first == (None, true), &first);
}

#[test]
fn a_profile_switched_on_from_add_a_profile_ends_it() {
    let mut c = checks();
    let mut m = Mine::new("add a profile");
    let mut import = |name: &str| {
        let path =
            put(&m.top.join(format!("{name}.txt")), b"Preamp: -2 dB\r\nFilter 1: ON PK Fc 200 Hz Gain 3 dB Q 1\r\n");
        m.sw.import_profile(&path, Some(name)).unwrap()
    };
    let (other, third) = (import("Other"), import("Third"));
    m.sw.compare_toggle(Some(EP)).unwrap();
    m.sw.add_to_device(EP, &third, false, None, false).unwrap();
    let added = m.sw.compare().is_some();
    m.sw.add_to_device(EP, &other, true, None, false).unwrap();
    let on = (m.sw.compare().cloned(), section(&m.sw, HEADING, true).iter().any(|l| l.contains("Other.txt")));
    c.check(
        "compare: a profile switched on from Devices > Add a profile ends it, as choosing an EQ does (the owner, \
         2026-12-21; 1.7.17 kept the EQ off until the hotkey); one added without switching it on leaves it",
        added && on == (None, true),
        &(added, on),
    );
}

#[test]
fn with_no_eq_on_its_last_one_comes_on() {
    let mut c = checks();
    let mut m = Mine::new("last one comes on");
    m.sw.set_active(EP, None).unwrap();
    // (as at the next start)
    let mut again = m.make(m.sw.path());
    let back = again.compare_toggle(Some(EP)).unwrap();
    let mut bare = m.make(&m.top.join("bare.json"));
    let nothing = bare.compare_toggle(Some(EP)).unwrap();
    c.check(
        "compare: with no EQ on, the on/off hotkey switches on the one the device had last (kept through a start); a \
         device with no profiles has nothing to switch",
        back == on("Mine")
            && again.device_record(EP).and_then(|r| r.active) == Some(m.pid.clone())
            && nothing.is_none(),
        &(back, nothing),
    );
}

#[test]
fn quitting_puts_the_eq_back() {
    let mut c = checks();
    let mut m = Mine::new("quitting");
    m.sw.compare_toggle(Some(EP)).unwrap();
    m.sw.compare_end();
    let lines = section(&m.sw, HEADING, true);
    c.check(
        "compare: quitting (compare_end) puts the device's EQ back in APO's file",
        m.sw.compare().is_none() && lines.iter().any(|l| l == "Include: profiles\\Mine.txt"),
        &lines,
    );
}

// ---------------------------------------------------------------- the words (tests\ui\test_onoff_hotkey.py)

fn off(matched: bool, db: Option<f64>, louder: bool, complete: bool) -> Toggled {
    Toggled::Off { compare: Compare { key: EP.to_owned(), matched, db, louder, complete } }
}

#[test]
fn the_apps_notices() {
    let mut c = checks();
    let hk = "Ctrl+Alt+Space";
    let matched = compare_text(&off(true, Some(-4.2), false, true), hk);
    let plain = compare_text(&off(false, None, false, true), hk);
    let louder = compare_text(&off(true, Some(0.0), true, false), hk);
    let back = compare_text(&Toggled::On { name: Some("Daily".to_owned()) }, hk);
    let back_none = compare_text(&Toggled::On { name: None }, hk);
    let no_key = compare_text(&off(false, None, false, true), "");
    // (a device with nothing to switch: the on/off hotkey says so, notices on or off, with the Next EQ hotkey's text)
    let top = folder("the app's notices");
    let mut bare = switcher(&top.join("s.json"), &fake_apo(&top), &StandIn::new(vec![headset()], Some("{5}")));
    let mut said = vec![bare.on_onoff()];
    bare.set("notify", Value::Bool(false), false).unwrap();
    said.push(bare.on_onoff());
    c.check(
        "onoff: the notices say what happened: off for now level-matched (by how much), truly off, an EQ louder than \
         none (it can't be matched) and one that can't be fully measured, back on (its name); a device with nothing \
         to switch says how to give it one",
        matched == "EQ off to compare (4.2 dB lower). Press Ctrl+Alt+Space to turn back on."
            && plain == "EQ off to compare. Press Ctrl+Alt+Space to turn back on."
            && louder
                == "EQ off to compare. Press Ctrl+Alt+Space to turn back on. Level match skipped to avoid clipping. \
                    (Approximate level match: some filters couldn't be measured.)"
            && no_key == "EQ off to compare. Press the on/off hotkey to turn back on."
            && back == "EQ on: Daily"
            && back_none == "EQ on"
            && said.iter().all(|s| *s == notice("No profiles for this device. Open Devices to add one."))
            && NO_PROFILES == "No profiles for this device. Open Devices to add one.",
        &(matched, plain, louder, no_key, back, back_none, said),
    );
}

#[test]
fn no_number_when_the_level_match_is_skipped() {
    // (the owner decided: an EQ louder than none isn't level-matched, so the notice has no "(… dB lower)"; one quieter
    // than none keeps its number, also 0.0 dB)
    let mut c = checks();
    let hk = "Ctrl+Alt+Space";
    let skipped = compare_text(&off(true, Some(0.0), true, true), hk);
    let matched = compare_text(&off(true, Some(-2.0), false, true), hk);
    let same = compare_text(&off(true, Some(0.0), false, true), hk);
    c.check(
        "onoff: the notice of an EQ louder than none has no “dB lower” (its level match skipped); a matched one says \
         by how much",
        skipped == "EQ off to compare. Press Ctrl+Alt+Space to turn back on. Level match skipped to avoid clipping."
            && matched == "EQ off to compare (2.0 dB lower). Press Ctrl+Alt+Space to turn back on."
            && same == "EQ off to compare (0.0 dB lower). Press Ctrl+Alt+Space to turn back on.",
        &(skipped, matched, same),
    );
}

#[test]
fn the_bar_says_whose_eq_is_off_and_how() {
    let mut c = checks();
    let mut m = Mine::new("the bar");
    let none = m.sw.compare_bar();
    m.sw.compare_toggle(Some(EP)).unwrap();
    let want = m.want();
    let matched = m.sw.compare_bar();
    m.sw.set_nickname(EP, "My headset").unwrap();
    m.sw.set("onoff_hotkey", Value::from(""), false).unwrap();
    let no_key = m.sw.compare_bar();
    m.sw.compare_toggle(Some(EP)).unwrap();
    m.sw.set("onoff_hotkey", Value::from("Ctrl+Alt+Space"), false).unwrap();
    m.sw.set_onoff_matched(false).unwrap();
    m.sw.compare_toggle(Some(EP)).unwrap();
    let fully = m.sw.compare_bar();
    m.sw.compare_toggle(Some(EP)).unwrap();
    m.sw.set_onoff_matched(true).unwrap();
    // (an EQ louder than none, then one exactly as loud as none)
    let loud = put(&m.top.join("Loud.txt"), b"Filter 1: ON PK Fc 1000 Hz Gain 6 dB Q 0.7\r\n");
    let flat = put(&m.top.join("Flat.txt"), b"Preamp: 0 dB\r\n");
    let louder_bar = [&loud, &flat].map(|p| {
        let pid = m.sw.import_profile(p, None).unwrap();
        m.sw.add_to_device(EP, &pid, true, None, false).unwrap();
        m.sw.compare_toggle(Some(EP)).unwrap();
        let bar = m.sw.compare_bar();
        m.sw.compare_toggle(Some(EP)).unwrap();
        bar
    });
    c.check(
        "compare: the window's bar says whose EQ is off for now, how “off” plays (fully off, level match skipped, \
         the same level and how much lower) and the on/off hotkey that turns it back on (none without a hotkey); no \
         bar while no EQ is off for now",
        none.is_none()
            && matched
                == Some(format!(
                    "Headset (EarPods): same level: {:.1} dB lower, for the same loudness as the EQ. Press \
                     Ctrl+Alt+Space to turn EQ back on.",
                    -want
                ))
            && no_key
                == Some(format!("My headset: same level: {:.1} dB lower, for the same loudness as the EQ.", -want))
            && fully == Some("My headset: fully off. Press Ctrl+Alt+Space to turn EQ back on.".to_owned())
            && louder_bar[0]
                == Some(
                    "My headset: level match skipped to avoid clipping. Press Ctrl+Alt+Space to turn EQ back on."
                        .into(),
                )
            && louder_bar[1] == Some("My headset: same level. Press Ctrl+Alt+Space to turn EQ back on.".to_owned())
            && (BAR_TITLE, ENABLE_AGAIN) == ("EQ off, to compare", "Enable it again"),
        &(none, matched, no_key, fully, louder_bar),
    );
}

#[test]
fn an_eq_more_than_0_05_db_louder_than_none_is_not_matched() {
    let mut c = checks();
    let mut m = Mine::new("louder than none");
    let mut got = Vec::new();
    for (name, preamp) in [("At the limit", "0.05"), ("Over the limit", "0.06")] {
        let path = put(&m.top.join(format!("{name}.txt")), format!("Preamp: {preamp} dB\r\n").as_bytes());
        let pid = m.sw.import_profile(&path, Some(name)).unwrap();
        m.sw.add_to_device(EP, &pid, true, None, false).unwrap();
        let off = m.sw.compare_toggle(Some(EP)).unwrap();
        got.push((off_of(&off).map(|o| (o.db, o.louder)), text(&m.sw.compare_path())));
        m.sw.compare_toggle(Some(EP)).unwrap();
    }
    c.check(
        "compare: “off” is never turned up: an EQ 0.05 dB louder than none plays “Preamp: 0.0 dB” at the same level; \
         one louder than that too, and its level match is skipped",
        got == [
            (Some((Some(0.0), false)), "Preamp: 0.0 dB\n".to_owned()),
            (Some((Some(0.0), true)), "Preamp: 0.0 dB\n".to_owned()),
        ],
        &got,
    );
}

#[test]
fn a_toggle_that_cannot_write_says_why_and_changes_nothing() {
    let mut c = checks();
    let mut m = Mine::new("cannot write");
    let before = (bytes(&m.sw.apo().own().join("switcher.txt")), bytes(&m.sw.compare_path()));
    let profiles = m.sw.apo().profiles();
    let said = testkit::power_cut(&profiles, || m.sw.on_onoff());
    m.sw.set("notify", Value::Bool(false), false).unwrap();
    let said_quiet = testkit::power_cut(&profiles, || m.sw.on_onoff());
    let after = (bytes(&m.sw.apo().own().join("switcher.txt")), bytes(&m.sw.compare_path()));
    let comparing = m.sw.compare().cloned();
    // (with notices off, a toggle that works says nothing, off and back on)
    let quiet = [m.sw.on_onoff(), m.sw.on_onoff()];
    // (read-only settings: refused with the settings' problem, nothing changed either)
    m.sw.stop_writing();
    let refused = m.sw.compare_toggle(Some(EP)).map_err(|e| e.to_string());
    let cut = notice("Couldn't change EQ: power cut (test)");
    c.check(
        "compare: when APO's files can't be written, the on/off hotkey changes nothing and its notice says why \
         (“Couldn't change EQ: …”), notices on or off; read-only, it is refused; other notices only while notices \
         are on",
        said == cut
            && said_quiet == cut
            && after == before
            && comparing.is_none()
            && quiet == [None, None]
            && m.sw.compare().is_none()
            && refused.is_err(),
        &(said, said_quiet, quiet, refused),
    );
}

#[test]
fn the_on_off_hotkey_does_nothing_while_no_device_plays() {
    // (ui\app.py's on_onoff asks the playing device first and says nothing without one: compare_toggle's empty answer
    // is "no profiles" only for a device that plays)
    let mut c = checks();
    let mut m = Mine::new("no device plays");
    m.sw.add_to_apo(false).unwrap();
    m.devices.set_playing(None);
    m.sw.refresh(false).unwrap();
    let txt = switcher_txt(&m.sw);
    let silent = m.sw.on_onoff();
    let unchanged = (m.sw.compare().is_none(), switcher_txt(&m.sw) == txt);
    m.devices.set_playing(Some("{5}"));
    m.sw.refresh(false).unwrap();
    let off = m.sw.on_onoff();
    let back = m.sw.on_onoff();
    let lower = format!("EQ off to compare ({:.1} dB lower). Press Ctrl+Alt+Space to turn back on.", -m.want());
    c.check(
        "onoff: with no device playing, the on/off hotkey changes nothing and says nothing; on the device that plays, \
         its notice is titled with the device's name",
        silent.is_none() && unchanged == (true, true) && off == notice(&lower) && back == notice("EQ on: Mine"),
        &(silent, unchanged, off, back),
    );
}

#[test]
fn off_for_now_is_refused_without_apo_s_folder() {
    // (APO not installed, a profile still on from older settings: 1.7.17 made "AutoEQ Studio\profiles" in the folder
    // the app was started from, for its compare file; here, the test guard refuses that write)
    let mut c = checks();
    let Mine { sw, devices, .. } = Mine::new("no APO folder");
    let path = sw.path().to_path_buf();
    drop(sw);
    let mut sw = Switcher::new(&path, Apo::new(None, None), Box::new(devices)).unwrap();
    let settings = bytes(&path);
    let started_in = std::env::current_dir().unwrap().join("AutoEQ Studio");
    let was_there = started_in.exists();
    let got = sw.compare_toggle(Some(EP)).map(|t| t.is_some()).map_err(|e| e.to_string());
    let said = sw.on_onoff();
    let why = "Equalizer APO isn't installed, or its config folder couldn't be found";
    c.check(
        "compare: without Equalizer APO's config folder (APO not installed), off for now is refused with why, and \
         nothing is written (no folder made in the folder the app was started from)",
        got == Err(why.to_owned())
            && said == notice(&format!("Couldn't change EQ: {why}"))
            && sw.compare().is_none()
            && started_in.exists() == was_there
            && bytes(&path) == settings,
        &(got, said),
    );
}
