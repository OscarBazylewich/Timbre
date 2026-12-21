//! A profile renamed (its file in APO's profiles folder and the file it was made from named after it) and a profile
//! deleted, on a stand-in APO folder and settings in each test's own folder. Ported from tests\switcher\test_core.py
//! (its checks of a profile removed or renamed) and test_hostile_settings.py (a source that is no EQ file, a user's
//! file that a settings file names). Then both without APO's config folder: nothing of APO's is touched, nor anything
//! in the folder the app was started from.

mod common;

use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use base::files;
use base::pyjson::{Dict, Value};
use common::*;
use switcher::{Apo, COMPARE_FILE, StandIn, Switcher, What};
use testkit::checks;

/// test_core.py's chain up to its removal and renames: EarPods.txt, Samson.txt and EarPods.txt again imported from
/// the stand-in APO folder; EarPods and Samson (not switched on) on the headset, Samson on the earbuds.
struct Chain {
    sw: Switcher,
    ear: String,
    sam: String,
    again: String,
}

fn chain(name: &str) -> Chain {
    let top = folder(name);
    let conf = fake_apo(&top);
    let devices = StandIn::new(vec![headset(), buds()], Some("{5}"));
    let mut sw = switcher(&top.join("data").join("settings.json"), &conf, &devices);
    let ear = sw.import_profile(&conf.join("EarPods.txt"), None).unwrap();
    let sam = sw.import_profile(&conf.join("Samson.txt"), None).unwrap();
    let again = sw.import_profile(&conf.join("EarPods.txt"), None).unwrap();
    sw.add_to_device(EP, &ear, true, None, false).unwrap();
    sw.add_to_device(EP, &sam, false, None, false).unwrap();
    sw.add_to_device(BUDS, &sam, true, None, false).unwrap();
    Chain { sw, ear, sam, again }
}

fn file_of(sw: &Switcher, pid: &str) -> String {
    sw.profile(pid).map(|p| p.file).unwrap_or_default()
}

fn source_of(sw: &Switcher, pid: &str) -> Option<String> {
    sw.profile(pid).and_then(|p| p.source)
}

/// The names in a folder, sorted.
fn names(folder: &Path) -> Vec<String> {
    let mut out: Vec<String> = std::fs::read_dir(folder)
        .map(|d| d.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect())
        .unwrap_or_default();
    out.sort();
    out
}

#[test]
fn profile_removed() {
    let mut c = checks();
    let mut ch = chain("profile removed");
    let file = ch.sw.apo().profiles().join(file_of(&ch.sw, &ch.sam));
    ch.sw.remove_profile(&ch.sam).unwrap();
    let (ep, buds) = (ch.sw.device_record(EP).unwrap(), ch.sw.device_record(BUDS).unwrap());
    c.check(
        "core: removing a profile takes it off every device (those it was on are off) and deletes its copy",
        buds.active.is_none() && !ep.profiles.contains(&ch.sam) && !file.exists(),
        &(ep, buds),
    );
}

#[test]
fn rename_to_a_name_in_use() {
    let mut c = checks();
    let mut ch = chain("name in use");
    ch.sw.rename_profile(&ch.again, "EarPods").unwrap();
    c.check(
        "core: a rename to a name in use gets its own",
        ch.sw.profile_name(&ch.again).as_deref() == Some("EarPods (2)"),
        &ch.sw.profile_name(&ch.again),
    );
}

#[test]
fn a_rename_names_the_file_too() {
    // (a renamed profile kept its file's first name in APO's profiles folder)
    let mut c = checks();
    let mut ch = chain("rename names the file");
    let (sw, pid) = (&mut ch.sw, ch.again.clone());
    // (switched on for the earbuds, so that switcher.txt names its file)
    sw.add_to_device(BUDS, &pid, true, None, false).unwrap();
    let folder = sw.apo().profiles();
    let (was_name, was_file) = (sw.profile_name(&pid).unwrap(), file_of(sw, &pid));
    let eq = bytes(&folder.join(&was_file));
    // (a file put there by hand: never written over)
    put(&folder.join("Taken.txt"), b"Preamp: 0 dB\n");
    sw.rename_profile(&pid, "Evening / walk").unwrap();
    let file = file_of(sw, &pid);
    let renamed = (
        file.clone(),
        bytes(&folder.join(&file)) == eq,
        folder.join(&was_file).exists(),
        sw.profile_missing(&pid),
        switcher_txt(sw).contains(&was_file),
    );
    let named_now = switcher_txt(sw).contains(&format!("profiles\\{file}"));
    // (only a capital differs: the same file to Windows)
    sw.rename_profile(&pid, "evening / walk").unwrap();
    let evening: Vec<String> = names(&folder).into_iter().filter(|f| f.to_lowercase().starts_with("evening")).collect();
    let capital = (file_of(sw, &pid), evening);
    sw.rename_profile(&pid, "Taken").unwrap();
    let taken = file_of(sw, &pid);
    let kept = bytes(&folder.join("Taken.txt")) == b"Preamp: 0 dB\n";
    sw.rename_profile(&pid, &was_name).unwrap();
    c.check(
        "core: a renamed profile's file in APO's profiles folder gets the name too (made safe for a file), with the \
         same EQ in it; the old file is gone, and APO's lines do not name it",
        renamed == ("Evening _ walk.txt".to_owned(), true, false, false, false) && named_now,
        &renamed,
    );
    c.check(
        "core: a rename that changes only a capital renames the one file",
        capital == ("evening _ walk.txt".to_owned(), vec!["evening _ walk.txt".to_owned()]),
        &capital,
    );
    c.check(
        "core: a rename to the name of a file that is already in the folder takes a numbered file name and leaves that \
         file as it is",
        taken == "Taken 2.txt" && kept,
        &(taken, kept),
    );
    c.check(
        "core: renamed back, the profile has its first file name again",
        file_of(sw, &pid) == was_file && !sw.profile_missing(&pid),
        &file_of(sw, &pid),
    );
}

#[test]
fn a_rename_names_the_file_it_was_made_from() {
    // (the owner's ask: "the eq file itself, not just the profile": the file in the From column)
    let mut c = checks();
    let mut ch = chain("rename names the source");
    let sw = &mut ch.sw;
    let top = folder("the user's own folder");
    let eq = "Preamp: -2 dB\nFilter 1: ON PK Fc 900 Hz Gain 2 dB Q 1\n";
    let mine = top.join("mine");
    put(&mine.join("First name.txt"), eq.replace('\n', "\r\n").as_bytes());
    put(&mine.join("Second.txt"), b"another file");
    let in_apo = put(
        &sw.apo().config.clone().unwrap().join("In config.txt"),
        eq.replace("900", "950").replace('\n', "\r\n").as_bytes(),
    );
    let a = sw.import_profile(&mine.join("First name.txt"), None).unwrap();
    let b = sw.import_profile(&in_apo, None).unwrap();
    sw.rename_profile(&a, "Evening").unwrap();
    let renamed = (
        names(&mine),
        source_of(sw, &a) == Some(mine.join("Evening.txt").to_string_lossy().into_owned()),
        text(&mine.join("Evening.txt")) == eq,
    );
    sw.rename_profile(&a, "Second").unwrap();
    let taken = (
        names(&mine),
        text(&mine.join("Second.txt")),
        source_of(sw, &a).map(|s| switcher::py::basename(Path::new(&s))).unwrap_or_default(),
    );
    sw.rename_profile(&b, "Elsewhere").unwrap();
    let apo_file =
        (in_apo.is_file(), source_of(sw, &b).is_some_and(|s| switcher::py::same_path(Path::new(&s), &in_apo)));
    files::remove_file(Path::new(&source_of(sw, &a).unwrap())).unwrap();
    let gone = (sw.rename_profile(&a, "No file now").unwrap(), sw.profile_name(&a), names(&mine));
    c.check(
        "core: a renamed profile's From file gets the name too, in its own folder with its own ending, and the profile \
         knows it by that name",
        renamed == (vec!["Evening.txt".to_owned(), "Second.txt".to_owned()], true, true),
        &renamed,
    );
    c.check(
        "core: a rename to the name of another file of that folder leaves that file as it is: the From file gets a \
         number",
        taken
            == (
                vec!["Second (2).txt".to_owned(), "Second.txt".to_owned()],
                "another file".to_owned(),
                "Second (2).txt".to_owned(),
            ),
        &taken,
    );
    c.check(
        "core: a From file in Equalizer APO's config folder (config.txt can name it) keeps its name",
        apo_file == (true, true),
        &apo_file,
    );
    c.check(
        "core: a profile whose From file is gone is renamed all the same, and no file is made",
        gone == (true, Some("No file now".to_owned()), vec!["Second.txt".to_owned()]),
        &gone,
    );
}

/// A file of the user's outside the app's folders, with its words.
fn users_file(top: &Path) -> PathBuf {
    put(&top.join("Documents").join("thesis.docx"), b"my thesis")
}

#[test]
fn a_profiles_source_is_renamed_only_when_it_is_an_eq_file() {
    // (a profile renamed renames the EQ file it was made from: a source naming any file renamed that file)
    let mut c = checks();
    let top = folder("source no EQ file");
    let mine = users_file(&top);
    let devices = StandIn::new(vec![headset()], Some("{5}"));
    let mut sw = switcher(&top.join("data").join("settings.json"), &fake_apo(&top), &devices);
    let eq = put(&top.join("Mine.txt"), b"Preamp: -2 dB\r\nFilter 1: ON PK Fc 100 Hz Gain 3 dB Q 1\r\n");
    let pid = sw.import_profile(&eq, Some("Mine")).unwrap();
    // (as a restored settings file could have it)
    if let Some(Value::Dict(profiles)) = sw.settings_mut().get_mut("profiles")
        && let Some(Value::Dict(p)) = profiles.get_mut(&pid)
    {
        p.insert("source".to_owned(), Value::from(mine.to_string_lossy().as_ref()));
    }
    sw.rename_profile(&pid, "Renamed").unwrap();
    c.check(
        "settings: renaming a profile whose source is no EQ file leaves that file as it is",
        mine.is_file() && bytes(&mine) == b"my thesis" && names(mine.parent().unwrap()) == ["thesis.docx"],
        &names(mine.parent().unwrap()),
    );
}

#[test]
fn a_profiles_file_from_settings_stays_in_the_profiles_folder() {
    // (a backup's settings.json named "C:\...\thesis.docx" as a profile's file: Delete removed it for good; its
    // checks of the profiles kept are the files' own: tests\hostile.rs)
    let mut c = checks();
    let top = folder("a profile's file from settings");
    let mine = users_file(&top);
    let settings = format!(
        r#"{{"profiles": {{"abs": {{"name": "Abs", "file": {}}}, "up": {{"name": "Up", "file": "..\\..\\Documents\\thesis.docx"}},
        "ads": {{"name": "Ads", "file": "a.txt:hidden"}}, "dir": {{"name": "Dir", "file": "sub\\a.txt"}},
        "con": {{"name": "Con", "file": "CON.txt"}},
        "ok": {{"name": "Ok", "file": "Ok.txt", "preamp": null, "filters": "x", "source": 5}},
        "real": {{"name": "Real", "file": "Real.txt", "preamp": -3.2, "filters": 5, "graphic": false}}}}}}"#,
        base::pyjson::dumps(&Value::from(mine.to_string_lossy().as_ref()), &base::pyjson::Style::COMPACT)
    );
    let path = put(&top.join("data").join("settings.json"), settings.as_bytes());
    let mut sw = switcher(&path, &fake_apo(&top), &StandIn::new(vec![headset()], Some("{5}")));
    let ids: Vec<String> = sw.profiles().keys().cloned().collect();
    for pid in &ids {
        sw.remove_profile(pid).unwrap();
    }
    c.check("settings: the user's file is untouched", bytes(&mine) == b"my thesis", &ids);
}

// ---------------------------------------------------------------- the rest of a rename and a delete

#[test]
fn a_rename_without_a_name_or_a_profile_changes_nothing() {
    let mut c = checks();
    let mut ch = chain("rename refused");
    let settings = bytes(ch.sw.path());
    let got = [ch.sw.rename_profile(&ch.ear, "   "), ch.sw.rename_profile("gone", "Name")].map(|r| r.unwrap());
    let unchanged = bytes(ch.sw.path()) == settings && ch.sw.profile_name(&ch.ear).as_deref() == Some("EarPods");
    let long = format!("  {}  ", "x".repeat(90));
    ch.sw.rename_profile(&ch.ear, &long).unwrap();
    let cut = ch.sw.profile_name(&ch.ear);
    c.check(
        "rename: an empty name, or a profile that is gone, changes nothing; a name is trimmed and cut to 80 characters",
        got == [false, false] && unchanged && cut == Some("x".repeat(80)),
        &(got, unchanged, cut),
    );
}

#[test]
fn a_rename_while_read_only_keeps_the_files() {
    let mut c = checks();
    let mut ch = chain("rename read-only");
    let folder = ch.sw.apo().profiles();
    let (was_file, settings) = (file_of(&ch.sw, &ch.ear), bytes(ch.sw.path()));
    ch.sw.stop_writing();
    let renamed = ch.sw.rename_profile(&ch.ear, "Evening").unwrap();
    c.check(
        "rename: while the settings are read-only, a profile is renamed for now only: its file keeps its name and the \
         settings file is not written",
        renamed
            && ch.sw.profile_name(&ch.ear).as_deref() == Some("Evening")
            && file_of(&ch.sw, &ch.ear) == was_file
            && folder.join(&was_file).is_file()
            && !folder.join("Evening.txt").exists()
            && bytes(ch.sw.path()) == settings,
        &names(&folder),
    );
}

#[test]
fn a_profile_deleted_while_it_is_on() {
    let mut c = checks();
    let mut ch = chain("delete while on");
    let ear_file = ch.sw.apo().profiles().join(file_of(&ch.sw, &ch.ear));
    // (the headset: EarPods on, then off with EarPods as its last EQ, then on again and off for now)
    ch.sw.set_active(EP, None).unwrap();
    let last_before = ch.sw.device_record(EP).and_then(|r| r.last);
    ch.sw.set_active(EP, Some(&ch.ear)).unwrap();
    ch.sw.compare_toggle(Some(EP)).unwrap();
    let comparing = ch.sw.compare().is_some();
    ch.sw.remove_profile(&ch.ear).unwrap();
    let rec = ch.sw.device_record(EP).unwrap();
    let saved = base::files::read_json(ch.sw.path());
    let in_settings = saved.as_ref().and_then(|s| s.get("profiles")).and_then(|p| p.get(&ch.ear)).is_some();
    let own = switcher_txt(&ch.sw);
    c.check(
        "delete: a profile on a device goes off it (the device's EQ off, the EQ it had last forgotten, its EQ off for \
         now ended), the settings are saved, switcher.txt no longer names it, and its file is deleted",
        last_before.as_ref() == Some(&ch.ear)
            && comparing
            && ch.sw.compare().is_none()
            && rec.active.is_none()
            && rec.last.is_none()
            && rec.profiles == [ch.sam.clone()]
            && !in_settings
            && !own.contains("EarPods.txt")
            && !own.contains(COMPARE_FILE)
            && !ear_file.exists()
            && ch.sw.profile(&ch.again).is_some(),
        &(rec, own),
    );
}

#[test]
fn a_deleted_profile_that_was_on_takes_an_older_last_eq_with_it() {
    // (the EQ the device had on last is then the deleted one: "off" isn't matched to an EQ older than that)
    let mut c = checks();
    let mut ch = chain("delete takes the last EQ");
    // (the headset: Samson on, then off, Samson its last EQ; then EarPods on, Samson still its last EQ)
    ch.sw.set_active(EP, Some(&ch.sam)).unwrap();
    ch.sw.set_active(EP, None).unwrap();
    ch.sw.set_active(EP, Some(&ch.ear)).unwrap();
    let before = ch.sw.device_record(EP).map(|r| (r.active, r.last));
    ch.sw.remove_profile(&ch.ear).unwrap();
    let rec = ch.sw.device_record(EP).unwrap();
    // (the headset's own lines in switcher.txt, up to the earbuds' part)
    let lines: Vec<String> = section(&ch.sw, "Headset (EarPods)", true)
        .into_iter()
        .take_while(|l| !l.starts_with("# "))
        .filter(|l| !l.starts_with("Device:"))
        .collect();
    let off = (ch.sw.off_level(EP), lines);
    c.check(
        "delete: a profile on a device takes the device's last EQ with it, also when that is another profile, so \
         “off” is not matched to an older EQ",
        before == Some((Some(ch.ear.clone()), Some(ch.sam.clone())))
            && rec.active.is_none()
            && rec.last.is_none()
            && rec.profiles == [ch.sam.clone()]
            && off == (None, Vec::new()),
        &(before, rec, off),
    );
}

#[test]
fn a_rename_puts_the_new_file_in_place_first_and_removes_the_old_one_last() {
    // (APO never reads a line that names a missing file: the new file is there before switcher.txt names it, and the
    // old one stays until switcher.txt no longer names it. switcher.txt's write is made to fail here, so a listener
    // sees both files at that moment)
    let mut c = checks();
    let mut ch = chain("rename order");
    let pid = ch.again.clone();
    // (on for the earbuds, so that switcher.txt names its file)
    ch.sw.add_to_device(BUDS, &pid, true, None, false).unwrap();
    let profiles = ch.sw.apo().profiles();
    let (old, new) = (profiles.join(file_of(&ch.sw, &pid)), profiles.join("Evening.txt"));
    let eq = bytes(&old);
    let seen = Arc::new(Mutex::new(Vec::new()));
    let (keep, at_old, at_new, want) = (seen.clone(), old.clone(), new.clone(), eq.clone());
    ch.sw.on_change(move |t| {
        if t.what == What::Apo {
            keep.lock().unwrap().push((t.error.is_some(), at_old.is_file(), bytes(&at_new) == want));
        }
    });
    let own = ch.sw.apo().own().join("switcher.txt");
    let renamed = testkit::power_cut(&own, || ch.sw.rename_profile(&pid, "Evening")).unwrap();
    let at_the_write = seen.lock().unwrap().clone();
    let after = (old.exists(), bytes(&new) == eq, file_of(&ch.sw, &pid));
    c.check(
        "rename: the profile's file is copied under its new name before switcher.txt is written, and the old file is \
         removed only after that",
        renamed && at_the_write == [(true, true, true)] && after == (false, true, "Evening.txt".to_owned()),
        &(at_the_write, after),
    );
}

#[test]
fn other_profiles_made_from_the_same_file_follow_its_new_name() {
    let mut c = checks();
    let top = folder("the same From file");
    let mut sw = switcher(&top.join("data").join("settings.json"), &fake_apo(&top), &StandIn::new(vec![], None));
    let mine = top.join("mine");
    let eq = put(&mine.join("Mine.txt"), b"Preamp: -2 dB\r\nFilter 1: ON PK Fc 900 Hz Gain 2 dB Q 1\r\n");
    let other = put(&mine.join("Other.txt"), b"Preamp: -1 dB\r\n");
    let a = sw.import_profile(&eq, Some("Mine")).unwrap();
    let again = sw.import_profile(&eq, Some("Mine again")).unwrap();
    let capitals = sw.import_profile(&eq, Some("Mine in capitals")).unwrap();
    let apart = sw.import_profile(&other, None).unwrap();
    // (the same file named in other capitals: Windows takes it as the same)
    let upper = source_of(&sw, &capitals).unwrap().to_uppercase();
    if let Some(Value::Dict(profiles)) = sw.settings_mut().get_mut("profiles")
        && let Some(Value::Dict(p)) = profiles.get_mut(&capitals)
    {
        p.insert("source".to_owned(), Value::from(upper.as_str()));
    }
    sw.rename_profile(&a, "Evening").unwrap();
    let new = Some(mine.join("Evening.txt").to_string_lossy().into_owned());
    let sources: Vec<Option<String>> = [&a, &again, &capitals, &apart].iter().map(|p| source_of(&sw, p)).collect();
    c.check(
        "rename: the other profiles made from the same From file (named in any case) follow its new name; one made \
         from another file keeps its own",
        sources == [new.clone(), new.clone(), new, Some(other.to_string_lossy().into_owned())]
            && names(&mine) == ["Evening.txt", "Other.txt"],
        &(sources, names(&mine)),
    );
}

#[test]
fn a_rename_and_a_delete_without_apo_s_folder_touch_none_of_apo_s_files() {
    // (APO not installed, a profile still there from older settings: 1.7.17 deleted any "AutoEQ Studio\profiles\{file}"
    // in the folder the app was started from, and its rename stopped with an error; here, the test guard refuses any
    // write or removal there)
    let mut c = checks();
    let top = folder("rename and delete without APO");
    let conf = fake_apo(&top);
    let devices = StandIn::new(vec![headset()], Some("{5}"));
    let path = top.join("data").join("settings.json");
    let mine = top.join("mine");
    let eq = put(&mine.join("Mine.txt"), b"Preamp: -2 dB\r\n");
    let (pid, file) = {
        let mut sw = switcher(&path, &conf, &devices);
        let pid = sw.import_profile(&eq, None).unwrap();
        sw.add_to_device(EP, &pid, true, None, false).unwrap();
        let file = sw.apo().profiles().join(file_of(&sw, &pid));
        (pid, file)
    };
    let mut sw = Switcher::new(&path, Apo::new(None, None), Box::new(devices)).unwrap();
    let started_in = std::env::current_dir().unwrap().join("AutoEQ Studio");
    let was_there = started_in.exists();
    let renamed = sw.rename_profile(&pid, "Evening").unwrap();
    let after_rename = (sw.profile_name(&pid), file_of(&sw, &pid), names(&mine));
    sw.remove_profile(&pid).unwrap();
    let saved = files::read_json(&path).and_then(|s| s.get("profiles").cloned());
    c.check(
        "rename and delete: without Equalizer APO's config folder (APO not installed), a profile is renamed (its From \
         file too) and deleted, and none of APO's files is touched (nothing in the folder the app was started from)",
        renamed
            && after_rename == (Some("Evening".to_owned()), "Mine.txt".to_owned(), vec!["Evening.txt".to_owned()])
            && sw.profile(&pid).is_none()
            && saved == Some(Value::Dict(Dict::new()))
            && file.is_file()
            && started_in.exists() == was_there,
        &(after_rename, saved),
    );
}

/// The settings file the helper below starts from (its one profile, "Mine", made with APO's stand-in folder).
const SETTINGS_VAR: &str = "AEQ_RENAME_SETTINGS";
const NO_APO_CHILD: &str = "a_rename_without_apo_s_folder_child";

#[test]
#[ignore = "a helper that a_rename_without_apo_s_folder_leaves_the_folder_the_app_started_from starts in a process of \
            its own, in the folder it gives it"]
fn a_rename_without_apo_s_folder_child() {
    let Some(path) = std::env::var_os(SETTINGS_VAR) else { return };
    let c = checks();
    let devices = StandIn::new(vec![headset()], Some("{5}"));
    let mut sw = Switcher::new(Path::new(&path), Apo::new(None, None), Box::new(devices)).unwrap();
    let pid = sw.profiles().keys().next().cloned().unwrap_or_default();
    let renamed = sw.rename_profile(&pid, "Evening").map_err(|e| e.to_string());
    // (on a line of its own: the test runner's "test … " line is still open)
    println!();
    println!("renamed {renamed:?} {:?} {:?}", sw.profile_name(&pid), file_of(&sw, &pid));
    c.done();
}

#[test]
fn a_rename_without_apo_s_folder_leaves_the_folder_the_app_started_from() {
    // (1.7.17 joined the profiles folder to no folder at all without APO: an "AutoEQ Studio\profiles" in the folder the
    // app was started from got the profile's file copied under its new name, and the file of its old name deleted. The
    // helper runs in a process of its own, started in such a folder, and may write in this test's folder only)
    let mut c = checks();
    let top = folder("rename started from");
    let path = top.join("data").join("settings.json");
    {
        let mut sw = switcher(&path, &fake_apo(&top), &StandIn::new(vec![headset()], Some("{5}")));
        sw.import_profile(&put(&top.join("mine").join("Mine.txt"), b"Preamp: -2 dB\r\n"), None).unwrap();
    }
    let started_from = top.join("started from");
    let theirs = started_from.join("AutoEQ Studio").join("profiles");
    put(&theirs.join("Mine.txt"), b"Preamp: -1 dB\r\n");
    let tmp = top.join("tmp");
    files::make_folder(&tmp).unwrap();
    let out = std::process::Command::new(std::env::current_exe().unwrap())
        .args([NO_APO_CHILD, "--exact", "--ignored", "--nocapture", "--test-threads=1"])
        .current_dir(&started_from)
        .env(SETTINGS_VAR, &path)
        .env(base::guard::TEST_ROOTS_VAR, &top)
        .env("TEMP", &tmp)
        .env("TMP", &tmp)
        .env_remove("AUTOEQSTUDIO_CHECK_LOG")
        .env_remove("AUTOEQSTUDIO_KEEP_TEST_FOLDER")
        .creation_flags(0x0800_0000) // (CREATE_NO_WINDOW)
        .output()
        .unwrap();
    let said: Vec<String> =
        String::from_utf8_lossy(&out.stdout).lines().filter(|l| l.starts_with("renamed ")).map(str::to_owned).collect();
    c.check(
        "rename: without Equalizer APO's config folder (APO not installed), a rename writes and deletes nothing in the \
         folder the app was started from, though an \"AutoEQ Studio\\profiles\" folder there holds the profile's file \
         name",
        out.status.success()
            && said == ["renamed Ok(true) Some(\"Evening\") \"Mine.txt\""]
            && names(&theirs) == ["Mine.txt"]
            && bytes(&theirs.join("Mine.txt")) == b"Preamp: -1 dB\r\n",
        &(said, names(&theirs), testkit::short(&String::from_utf8_lossy(&out.stdout))),
    );
}
