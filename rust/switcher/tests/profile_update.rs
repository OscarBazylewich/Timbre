//! A profile's EQ updated in place (Use on device › Update a profile, an EQ changed live from Make an EQ) and Undo of
//! it, on a stand-in APO folder in each test's own folder: its file holds the new EQ while its name, its file's name,
//! the devices that have it and where it's on stay; a file that isn't an EQ, or a profile that's gone, changes
//! nothing; Undo puts the file back byte for byte with its old record, or says the profile was deleted or its file
//! changed since; a profile whose file is gone gets it again (and Undo removes it); a source sets the profile's From;
//! a save that fails puts the update (or its Undo) back; without APO's config folder an update is refused. Ported from
//! tests\switcher\test_profile_update.py (its checks of on_for and of long names are the files' own: tests\core.rs).

mod common;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use base::files;
use base::pyjson::{Dict, Value};
use common::*;
use switcher::profile_update::Restore;
use switcher::{Error, StandIn, Switcher, What};
use testkit::checks;

const OLD: &[u8] = b"Preamp: -3 dB\r\nFilter 1: ON PK Fc 1000 Hz Gain 3 dB Q 1\r\n# a note\r\n";
const NEW: &str =
    "Preamp: -5 dB\nFilter 1: ON PK Fc 1000 Hz Gain 5 dB Q 1\nFilter 2: ON PK Fc 3000 Hz Gain -2 dB Q 2\n";

/// A Switcher on the headset {5} (playing), its settings in top\data (where a power cut makes only the save fail).
struct Up {
    top: PathBuf,
    sw: Switcher,
}

impl Up {
    fn new(name: &str) -> Up {
        let top = folder(name);
        let conf = fake_apo(&top);
        let devices = StandIn::new(vec![headset()], Some("{5}"));
        let sw = switcher(&top.join("data").join("settings.json"), &conf, &devices);
        Up { top, sw }
    }

    /// A file of this test, written as Python's text mode writes it (Windows' line ends).
    fn write(&self, name: &str, eq: &str) -> PathBuf {
        put(&self.top.join(name), eq.replace('\n', "\r\n").as_bytes())
    }

    /// A profile whose file has CRLF line ends and a comment (bytes that Undo must give back as they were).
    fn old_profile(&mut self, name: &str) -> String {
        let path = put(&self.top.join(format!("{name}.txt")), OLD);
        self.sw.import_profile(&path, Some(name)).unwrap()
    }

    fn file(&self, pid: &str) -> PathBuf {
        self.sw.apo().profiles().join(self.sw.profile(pid).unwrap().file)
    }

    fn record(&self, pid: &str) -> Dict {
        self.sw.profiles().get(pid).and_then(Value::as_dict).cloned().unwrap_or_default()
    }

    /// The profile's record in the settings file on the disk.
    fn disk_record(&self, pid: &str) -> Option<Value> {
        files::read_json(self.sw.path()).and_then(|s| s.get("profiles").and_then(|p| p.get(pid)).cloned())
    }

    fn set_field(&mut self, pid: &str, key: &str, value: Value) {
        if let Some(Value::Dict(profiles)) = self.sw.settings_mut().get_mut("profiles")
            && let Some(Value::Dict(p)) = profiles.get_mut(pid)
        {
            p.insert(key.to_owned(), value);
        }
    }
}

fn told(sw: &mut Switcher) -> Arc<Mutex<Vec<What>>> {
    let told = Arc::new(Mutex::new(Vec::new()));
    let keep = told.clone();
    sw.on_change(move |t| keep.lock().unwrap().push(t.what));
    told
}

fn text_field(rec: &Dict, key: &str) -> Option<String> {
    rec.get(key).and_then(Value::as_str).map(str::to_owned)
}

#[test]
fn profile_updated_in_place() {
    let mut c = checks();
    let mut u = Up::new("updated in place");
    let mine = u.write("Mine.txt", "Preamp: -3 dB\nFilter 1: ON PK Fc 1000 Hz Gain 3 dB Q 1\n");
    let pid = u.sw.import_profile(&mine, Some("Mine")).unwrap();
    u.sw.add_to_device(EP, &pid, true, None, false).unwrap();
    let said = told(&mut u.sw);
    let edited = u.write("Edited.txt", NEW);
    u.sw.update_profile(&pid, &edited, None).unwrap();
    let p = u.sw.profile(&pid).unwrap();
    let eq = text(&u.file(&pid));
    let rec = u.sw.device_record(EP).unwrap();
    let own = switcher_txt(&u.sw);
    c.check(
        "core: a profile updated in place holds the new EQ in its own file; its name, its file's name and its device \
         stay, still switched on (APO's file still includes it), its counts are the new EQ's, and the screens are told",
        eq.contains("Gain 5 dB")
            && eq.contains("3000 Hz")
            && p.name == "Mine"
            && p.file == "Mine.txt"
            && rec.active.as_ref() == Some(&pid)
            && rec.profiles == [pid.clone()]
            && own.contains("profiles\\Mine.txt")
            && p.filters == 2
            && p.preamp == -5.0
            && said.lock().unwrap().contains(&What::Profiles)
            && u.sw.profiles().len() == 1,
        &(p, rec, said.lock().unwrap().clone()),
    );
}

#[test]
fn update_refused_changes_nothing() {
    let mut c = checks();
    let mut u = Up::new("update refused");
    let mine = u.write("Mine.txt", "Filter 1: ON PK Fc 1000 Hz Gain 3 dB Q 1\n");
    let pid = u.sw.import_profile(&mine, Some("Mine")).unwrap();
    let before = bytes(&u.file(&pid));
    let bad = u.write("Bad.txt", "Device: Speakers\nFilter 1: ON PK Fc 100 Hz Gain 1 dB Q 1\n");
    let refused = match u.sw.update_profile(&pid, &bad, None) {
        Err(Error::NotAnEqFile(e)) => Some(e.to_string()),
        _ => None,
    };
    let gone = match u.sw.update_profile("gone", &mine, None) {
        Err(Error::Io(e)) => Some(e.to_string()),
        _ => None,
    };
    c.check(
        "core: updating a profile with a file a profile can't hold (Device:) is refused with the reason and leaves the \
         profile as it was; a profile that's gone says so",
        refused.as_deref().is_some_and(|r| r.contains("Device:"))
            && bytes(&u.file(&pid)) == before
            && gone.as_deref() == Some("This profile no longer exists"),
        &(refused, gone),
    );
}

#[test]
fn update_then_undo_puts_the_old_file_back() {
    let mut c = checks();
    let mut u = Up::new("update then undo");
    let pid = u.old_profile("Mine");
    u.sw.add_to_device(EP, &pid, true, None, false).unwrap();
    // (an update before this one: its date must come back)
    u.set_field(&pid, "changed", Value::from("2026-01-02 03:04"));
    let rec_before = u.record(&pid);
    let result = u.write("Result.txt", NEW);
    let source = switcher::py::abspath(&result).to_string_lossy().into_owned();
    let before = u.sw.update_profile(&pid, &result, Some(&source)).unwrap();
    let p = u.record(&pid);
    let updated = (
        bytes(&u.file(&pid)) != OLD,
        p.get("filters").cloned(),
        text_field(&p, "source").map(|s| switcher::py::basename(Path::new(&s))),
        text_field(&p, "changed").as_deref() != Some("2026-01-02 03:04"),
    );
    let said = told(&mut u.sw);
    // (so that Undo is seen to write APO's file again)
    let own = u.sw.apo().own().join("switcher.txt");
    files::remove_file(&own).unwrap();
    let why = u.sw.restore_profile(&pid, &before).unwrap();
    c.check(
        "core: an update gives back what Undo needs; Undo puts the profile's file back byte for byte (CRLF and a \
         comment kept), with its old counts, date and From, writes APO's file and tells the screens",
        before.raw.as_deref() == Some(OLD)
            && updated == (true, Some(Value::Int(2)), Some("Result.txt".to_owned()), true)
            && why == Restore::Done
            && bytes(&u.file(&pid)) == OLD
            && u.record(&pid) == rec_before
            && said.lock().unwrap().contains(&What::Profiles)
            && own.is_file()
            && text(&own).contains("profiles\\Mine.txt"),
        &(updated, why, u.record(&pid), rec_before, said.lock().unwrap().clone()),
    );
}

#[test]
fn update_changes_from_only_when_asked() {
    let mut c = checks();
    let mut u = Up::new("from only when asked");
    let pid = u.old_profile("Mine");
    let old_source = text_field(&u.record(&pid), "source");
    let edited = u.write("Edited.txt", NEW);
    u.sw.update_profile(&pid, &edited, None).unwrap();
    let kept = text_field(&u.record(&pid), "source");
    let result = u.write("Result name.txt", NEW);
    let source = switcher::py::abspath(&result).to_string_lossy().into_owned();
    u.sw.update_profile(&pid, &result, Some(&source)).unwrap();
    let now = text_field(&u.record(&pid), "source");
    c.check(
        "core: an update with a source sets the profile's From to it; with none, From stays",
        kept == old_source && now.as_deref().is_some_and(|s| switcher::py::same_path(Path::new(s), &result)),
        &(old_source, kept, now),
    );
}

#[test]
fn undo_after_the_profile_was_deleted_or_its_file_changed() {
    let mut c = checks();
    let mut u = Up::new("undo refused");
    let pid = u.old_profile("Mine");
    let result = u.write("Result.txt", NEW);
    let before = u.sw.update_profile(&pid, &result, None).unwrap();
    // (another program changes the file after the update)
    files::append(&u.file(&pid), b"Filter 9: ON PK Fc 200 Hz Gain 1 dB Q 1\r\n").unwrap();
    let changed_bytes = bytes(&u.file(&pid));
    let rec = u.record(&pid);
    let changed = u.sw.restore_profile(&pid, &before).unwrap();
    let kept = bytes(&u.file(&pid)) == changed_bytes && u.record(&pid) == rec;
    let other = u.old_profile("Other");
    let result2 = u.write("Result2.txt", NEW);
    let before2 = u.sw.update_profile(&other, &result2, None).unwrap();
    u.sw.remove_profile(&other).unwrap();
    let deleted = u.sw.restore_profile(&other, &before2).unwrap();
    c.check(
        "core: Undo of an update says the profile was deleted, or that its file changed after the update, and changes \
         nothing then (the other change is kept)",
        changed == Restore::Changed
            && kept
            && deleted == Restore::Deleted
            && !u.sw.profiles().contains_key(&other)
            && !u.sw.apo().profiles().join("Other.txt").exists(),
        &(changed, kept, deleted),
    );
}

#[test]
fn update_of_a_profile_whose_file_is_gone() {
    let mut c = checks();
    let mut u = Up::new("file gone");
    let pid = u.old_profile("Mine");
    let file = u.file(&pid);
    files::remove_file(&file).unwrap();
    let missing = u.sw.profile_missing(&pid);
    let result = u.write("Result.txt", NEW);
    let before = u.sw.update_profile(&pid, &result, None).unwrap();
    let made = file.is_file() && !u.sw.profile_missing(&pid);
    let why = u.sw.restore_profile(&pid, &before).unwrap();
    c.check(
        "core: updating a profile whose file is gone makes the file again; Undo removes it again",
        missing && before.raw.is_none() && made && why == Restore::Done && !file.exists() && u.sw.profile_missing(&pid),
        &(missing, made, why),
    );
}

#[test]
fn a_save_that_fails_puts_the_update_and_its_undo_back() {
    // (a power cut in the settings' folder makes the save fail, as another program holding the settings file did)
    let mut c = checks();
    let mut u = Up::new("save fails");
    let pid = u.old_profile("Mine");
    u.sw.add_to_device(EP, &pid, true, None, false).unwrap();
    let (rec, disk) = (u.record(&pid), u.disk_record(&pid));
    let data = u.top.join("data");
    let result = u.write("Result.txt", NEW);
    let update = testkit::power_cut(&data, || u.sw.update_profile(&pid, &result, Some("Result.txt")))
        .map_err(|e| e.to_string())
        .err();
    let after_update = (bytes(&u.file(&pid)) == OLD, u.record(&pid) == rec, u.disk_record(&pid) == disk);
    let before = u.sw.update_profile(&pid, &result, Some("Result.txt")).unwrap();
    let (new_bytes, new_rec) = (bytes(&u.file(&pid)), u.record(&pid));
    let undo = testkit::power_cut(&data, || u.sw.restore_profile(&pid, &before)).map_err(|e| e.to_string()).err();
    let after_undo = (bytes(&u.file(&pid)) == new_bytes, u.record(&pid) == new_rec);
    let done = u.sw.restore_profile(&pid, &before).ok();
    c.check(
        "core: when the settings can't be saved, an update and its Undo raise the error and put the profile's file and \
         its record back as they were (no device plays an EQ that the settings don't name)",
        update.as_deref() == Some("power cut (test)")
            && after_update == (true, true, true)
            && undo.as_deref() == Some("power cut (test)")
            && after_undo == (true, true)
            && done == Some(Restore::Done)
            && bytes(&u.file(&pid)) == OLD,
        &(update, after_update, undo, after_undo, done),
    );
}

#[test]
fn a_save_that_fails_removes_a_file_the_update_made() {
    let mut c = checks();
    let mut u = Up::new("save fails, file made");
    let pid = u.old_profile("Mine");
    let file = u.file(&pid);
    files::remove_file(&file).unwrap();
    let result = u.write("Result.txt", NEW);
    let data = u.top.join("data");
    let raised = testkit::power_cut(&data, || u.sw.update_profile(&pid, &result, None)).is_err();
    c.check(
        "core: when the save fails after an update made a profile's missing file, the file is removed again",
        raised && !file.exists(),
        &raised,
    );
}

#[test]
fn undos_refusals_say_why() {
    let mut c = checks();
    let got = [Restore::Deleted, Restore::Changed, Restore::Done].map(|r| r.words("Daily"));
    c.check(
        "update: Undo of Update a profile says when it can't be done: the profile was deleted from Profiles, or its \
         file was changed by another program after the update",
        got == [
            Some("Can't undo: “Daily” was deleted from Profiles".to_owned()),
            Some("Can't undo: “Daily” was modified externally after the update".to_owned()),
            None,
        ],
        &got,
    );
}

#[test]
fn an_update_without_apo_s_folder_is_refused_as_an_import_is() {
    // (APO not installed, a profile still there from older settings: 1.7.17 wrote the profile's file in an "AutoEQ
    // Studio\profiles" folder it made in the folder the app was started from; here, the test guard refuses that write)
    let mut c = checks();
    let mut up = Up::new("update without APO");
    let pid = up.old_profile("Daily");
    let path = up.sw.path().to_path_buf();
    let devices = StandIn::new(vec![headset()], Some("{5}"));
    let mut sw = Switcher::new(&path, switcher::Apo::new(None, None), Box::new(devices)).unwrap();
    let record = |sw: &Switcher| sw.profiles().get(&pid).and_then(Value::as_dict).cloned();
    let (settings, before) = (bytes(&path), record(&sw));
    let started_in = std::env::current_dir().unwrap().join("AutoEQ Studio");
    let was_there = started_in.exists();
    let new = up.write("New.txt", NEW);
    let got = match sw.update_profile(&pid, &new, None) {
        Err(Error::Io(e)) => Some(e.to_string()),
        _ => None,
    };
    let rec = record(&sw);
    c.check(
        "update: without Equalizer APO's config folder (APO not installed), an update is refused with an import's \
         words, and nothing is written (no folder made in the folder the app was started from)",
        got.as_deref() == Some("Equalizer APO isn't installed. Install it to import and save profiles.")
            && rec.is_some()
            && rec == before
            && bytes(&path) == settings
            && started_in.exists() == was_there,
        &got,
    );
}
