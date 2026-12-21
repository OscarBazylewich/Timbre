//! The files the switcher's actions write, through a power cut in the middle of their save (testkit's: a save made to
//! fail just before its rename) and damaged on load: the compare file of the on/off hotkey with switcher.txt, a
//! profile's EQ file through an update, its Undo and a rename, and EQ Switcher's profiles copied in. After a cut the
//! files are as they were (no half file, no temporary file); damaged ones are written again whole. A stand-in APO
//! folder and settings in each test's own folder. Ported from tests\switcher\test_files_survive.py (its checks of the
//! actions; those of the settings, config.txt, a switch and an import are the files' own: tests\hostile.rs and
//! tests\apo.rs).

mod common;

use std::io;
use std::path::{Path, PathBuf};

use common::*;
use switcher::{StandIn, Switcher};
use testkit::{checks, saved_under_cut};

/// A Switcher on the headset {5}, its settings in top\data.
fn sw_in(top: &Path) -> Switcher {
    let conf = fake_apo(top);
    switcher(&top.join("data").join("settings.json"), &conf, &StandIn::new(vec![headset()], Some("{5}")))
}

/// An EQ file of this test (Windows' line ends, as Python's text mode wrote it).
fn eq(top: &Path, name: &str, text: &str) -> PathBuf {
    put(&top.join(name), text.replace('\n', "\r\n").as_bytes())
}

const MINE: &str = "Preamp: -2 dB\nFilter 1: ON PK Fc 100 Hz Gain 3 dB Q 1\n";

#[test]
fn switcher_txt_and_the_compare_file() {
    let mut c = checks();
    let top = folder("compare file survives");
    let mut sw = sw_in(&top);
    let pid = sw.import_profile(&eq(&top, "Mine.txt", MINE), Some("Mine")).unwrap();
    sw.add_to_device(EP, &pid, true, None, false).unwrap();
    let own = sw.apo().own();
    let cut = saved_under_cut(&own, || sw.compare_toggle(Some(EP)).map(|_| ()));
    c.check(
        "compare file: a power cut in the middle of the on/off hotkey leaves APO's files as they were",
        cut.changed.is_empty() && cut.left.is_empty() && cut.error.is_some() && sw.compare().is_none(),
        &cut,
    );
    let mut said = Vec::new();
    for raw in damaged() {
        // (the compare file where the hotkey writes it, in the profiles folder)
        put(&own.join("switcher.txt"), &raw);
        put(&sw.compare_path(), &raw);
        let mut run = || -> io::Result<(bool, String)> {
            sw.set_active(EP, None)?;
            sw.set_active(EP, Some(&pid))?;
            sw.compare_toggle(Some(EP))?;
            let compare = text(&sw.compare_path());
            sw.compare_toggle(Some(EP))?;
            Ok((text(&own.join("switcher.txt")).contains("Mine"), compare))
        };
        said.push(run().map_err(|e| e.to_string()));
    }
    c.check(
        "switcher.txt and the compare file: damaged ones are written again whole at the next switch",
        said.iter().all(|s| {
            s.as_ref()
                .is_ok_and(|(mine, compare)| *mine && compare.starts_with("Preamp: ") && compare.ends_with(" dB\n"))
        }),
        &said,
    );
}

#[test]
fn the_profiles_eq_files_through_an_update_and_its_undo() {
    let mut c = checks();
    let top = folder("profiles survive an update");
    let mut sw = sw_in(&top);
    let pid = sw.import_profile(&eq(&top, "Mine.txt", MINE), Some("Mine")).unwrap();
    let profiles = sw.apo().profiles();
    let new = eq(&top, "New.txt", "Preamp: -6 dB\n");
    let cut = saved_under_cut(&profiles, || sw.update_profile(&pid, &new, None).map(|_| ()).map_err(io::Error::other));
    c.check(
        "profiles: a power cut in the middle of an update leaves the profile's file as it was",
        cut.changed.is_empty() && cut.left.is_empty() && cut.error.is_some(),
        &cut,
    );
    let before = sw.update_profile(&pid, &new, None).unwrap();
    let cut = saved_under_cut(&profiles, || sw.restore_profile(&pid, &before).map(|_| ()));
    c.check(
        "profiles: a power cut in the middle of an Undo leaves the profile's file as it was",
        cut.changed.is_empty() && cut.left.is_empty() && cut.error.is_some(),
        &cut,
    );
}

#[test]
fn a_profiles_rename_and_eq_switchers_copies() {
    // (a profile renamed writes its file under the new name; EQ Switcher's profiles are copied in at the first start)
    let mut c = checks();
    let top = folder("rename and bring-over survive");
    let mut sw = sw_in(&top);
    let pid = sw.import_profile(&eq(&top, "Mine.txt", MINE), Some("Mine")).unwrap();
    let profiles = sw.apo().profiles();
    let cut = saved_under_cut(&profiles, || sw.rename_profile(&pid, "Renamed").map(|_| ()));
    c.check(
        "profiles: a power cut in the middle of a rename leaves the profile's file as it was",
        cut.changed.is_empty() && cut.left.is_empty() && sw.profile(&pid).is_some_and(|p| p.file == "Mine.txt"),
        &cut,
    );
    let old_profiles = top.join("old profiles");
    eq(&old_profiles, "Good.txt", MINE);
    let here = top.join("fresh");
    let mut fresh = sw_in(&here);
    let old = put(&here.join("eq switcher.json"), br#"{"profiles": {"g": {"name": "Good", "file": "Good.txt"}}}"#);
    let folder_of = fresh.apo().profiles();
    base::files::make_folder(&folder_of).unwrap();
    let cut = saved_under_cut(&folder_of, || fresh.bring_over(&old, &old_profiles).map(|_| ()));
    c.check(
        "bring over: a power cut while EQ Switcher's profiles are copied leaves no half profile",
        cut.changed.is_empty() && cut.left.is_empty() && cut.error.is_some(),
        &cut,
    );
}
