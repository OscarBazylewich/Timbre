//! Parts of the switcher's files that no ported check proved (each found by the files' review), each with a check
//! that fails when the part is broken: APO's folder not writable when the probe file can't be made, switcher.txt
//! touched after its write, an older version's trial file kept while switcher.txt isn't written, APO judged on every
//! endpoint in use, a profile whose file is gone, the 0.05 dB limit of a level-matched "off", imports and updates
//! refused while read-only, and a setting saved without telling the listeners. Stand-in APO folders and settings in
//! each test's own folder.

mod common;

use std::fs::{File, OpenOptions};
use std::os::windows::fs::OpenOptionsExt;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Instant, SystemTime};

use base::files;
use base::pyjson::Value;
use common::*;
use switcher::devices::{ACTIVE, NOT_PRESENT, UNPLUGGED};
use switcher::{Apo, Endpoint, Error, StandIn, What, group};
use testkit::checks;

#[test]
fn apo_is_not_writable_when_its_probe_file_cannot_be_made() {
    let mut c = checks();
    let top = folder("not writable");
    let conf = fake_apo(&top);
    let apo = Apo::new(Some(conf.clone()), None);
    let writable = apo.writable();
    let left_after = std::fs::read_dir(&conf)
        .unwrap()
        .flatten()
        .any(|e| e.file_name().to_string_lossy().starts_with(".autoeq-studio-probe-"));
    // (a folder where the probe file would go: Windows refuses to make the file)
    let probe = conf.join(format!(".autoeq-studio-probe-{}", std::process::id()));
    files::make_folder(&probe).unwrap();
    let blocked = apo.writable();
    files::remove_tree(&probe).unwrap();
    let again = apo.writable();
    let missing = Apo::new(Some(top.join("nowhere")), None).writable();
    let none = Apo::new(None, None).writable();
    c.check(
        "apo: the config folder counts as not writable when the probe file can't be made there (or the folder isn't \
         there, or APO isn't installed), and as writable when it can; no probe file is left",
        writable && !left_after && !blocked && again && !missing && !none,
        &(writable, left_after, blocked, again, missing, none),
    );
}

/// switcher.txt held open as a reader would (others may read and write it, not rename over it): a write's rename onto
/// it waits, tried again every 25 ms (base::files), until it is let go.
fn held_against_rename(path: &Path) -> File {
    OpenOptions::new().read(true).share_mode(0x1 | 0x2).open(path).unwrap()
}

/// The moment a write's temporary file of switcher.txt in `folder` is written and closed while its rename waits on
/// `held`, taken before `held` is let go; none when no such file came within 10 s.
fn moment_the_temporary_file_is_closed(folder: &Path, held: File) -> Option<SystemTime> {
    let until = Instant::now() + testkit::seconds(10.0);
    let moment = loop {
        let tmp = std::fs::read_dir(folder).into_iter().flatten().flatten().map(|e| e.path()).find(|p| {
            let name = p.file_name().unwrap_or_default().to_string_lossy();
            name.starts_with("switcher.txt.") && name.ends_with(".tmp")
        });
        // (opened with no sharing at all: Windows allows it only once the writer has closed the file)
        if let Some(alone) = tmp.and_then(|t| OpenOptions::new().read(true).share_mode(0).open(t).ok()) {
            let now = SystemTime::now();
            drop(alone);
            break Some(now);
        }
        if Instant::now() > until {
            break None;
        }
        std::thread::yield_now();
    };
    drop(held);
    moment
}

#[test]
fn switcher_txt_is_touched_after_each_write() {
    // (APO reloads when it sees a file in its folder written; the one-step write's temporary file can tell it before
    // the rename puts the text in place, so switcher.txt's time is set again afterwards. A renamed file keeps the time
    // its temporary file was written at. So the rename is made to wait here, and a moment taken once the temporary
    // file is written and closed: written alone, switcher.txt is dated before that moment; touched after the rename,
    // it is dated after it. Neither depends on how finely Windows' clock counts: a moment taken just before the write
    // told the two apart only now and then.)
    let mut c = checks();
    let top = folder("touched");
    let conf = fake_apo(&top);
    let mut sw = switcher(&top.join("s.json"), &conf, &StandIn::new(vec![headset()], Some("{5}")));
    let pid = sw.import_profile(&conf.join("EarPods.txt"), None).unwrap();
    sw.add_to_device(EP, &pid, true, None, false).unwrap();
    let own = sw.apo().own();
    let path = own.join("switcher.txt");
    let mut dated = Vec::new();
    for on in [None, Some(pid.as_str())] {
        let held = held_against_rename(&path);
        let (switched, moment) = std::thread::scope(|s| {
            let watch = s.spawn(|| moment_the_temporary_file_is_closed(&own, held));
            let switched = sw.set_active(EP, on);
            (switched.ok(), watch.join().unwrap())
        });
        let modified = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
        let plays = eq_lines(&sw, "Headset (EarPods)").contains(&"Include: profiles\\EarPods.txt".to_owned());
        dated.push((switched, moment.is_some(), moment.zip(modified).is_some_and(|(m, t)| t >= m), plays));
    }
    c.check(
        "switcher.txt: its time is set again after each write, so APO reloads it with the new text in place",
        dated == [(Some(true), true, true, false), (Some(true), true, true, true)],
        &dated,
    );
}

#[test]
fn an_older_versions_trial_file_stays_while_switcher_txt_is_not_written() {
    let mut c = checks();
    let mut got = Vec::new();
    for case in ["set aside", "write failed", "written"] {
        let top = folder(&format!("trial file {case}"));
        let conf = fake_apo(&top);
        let data = top.join("settings.json");
        let devices = StandIn::new(vec![headset()], Some("{5}"));
        let mut sw = switcher(&data, &conf, &devices);
        let pid = sw.import_profile(&conf.join("EarPods.txt"), None).unwrap();
        sw.add_to_device(EP, &pid, true, None, false).unwrap();
        let own = sw.apo().own();
        let mine = sw.profile(&pid).unwrap().file;
        let old = sw.apo().profiles().join(switcher::apo::OLD_TRIAL_FILE);
        put(&old, b"Preamp: -1 dB\r\n");
        let was = text(&own.join("switcher.txt"));
        put(
            &own.join("switcher.txt"),
            was.replace(&mine, switcher::apo::OLD_TRIAL_FILE).replace('\n', "\r\n").as_bytes(),
        );
        let hold = match case {
            "set aside" => {
                put(&data, b"{ damaged");
                switcher(&data, &conf, &devices).hold()
            }
            "write failed" => testkit::power_cut(&own, || switcher(&data, &conf, &devices)).hold(),
            _ => switcher(&data, &conf, &devices).hold(),
        };
        got.push((case, hold, old.exists(), text(&own.join("switcher.txt")).contains(switcher::apo::OLD_TRIAL_FILE)));
    }
    c.check(
        "start: an older version's _trying.txt stays while switcher.txt isn't written without it: when the settings \
         were set aside (APO's file held as it was), or when the write failed; a start that writes it removes the file",
        got == [("set aside", true, true, true), ("write failed", false, true, true), ("written", false, false, false)],
        &got,
    );
}

#[test]
fn apo_counts_on_a_device_only_when_every_endpoint_in_use_has_it() {
    let mut c = checks();
    let eps = [
        // (two in use, one without APO)
        Endpoint::new("{1}", "Speakers", "Realtek", ACTIVE, true),
        Endpoint::new("{2}", "Speakers", "Realtek", ACTIVE, false),
        // (none in use: every one of them counts)
        Endpoint::new("{3}", "Headphones", "Buds", NOT_PRESENT, true),
        Endpoint::new("{4}", "Headphones", "Buds", UNPLUGGED, false),
        Endpoint::new("{5}", "Line", "USB", NOT_PRESENT, true),
        Endpoint::new("{6}", "Line", "USB", UNPLUGGED, true),
        // (one in use with APO and an old copy without: only the one in use counts)
        Endpoint::new("{7}", "Headset", "Dongle", ACTIVE, true),
        Endpoint::new("{8}", "Headset", "Dongle", NOT_PRESENT, false),
        // (a Bluetooth headset's Hands-Free endpoint, in use, without APO: calls, it doesn't count)
        Endpoint::new("{9}", "Headphones", "Earbuds", ACTIVE, true),
        Endpoint::new("{10}", "Headset", "Earbuds Hands-Free", ACTIVE, false),
    ];
    let got: Vec<(String, bool)> = group(&eps).iter().map(|d| (d.key.clone(), d.apo())).collect();
    let apo_of = |key: &str| got.iter().find(|(k, _)| k == key).map(|(_, a)| *a);
    c.check(
        "devices: APO counts as on a device only when every one of its endpoints in use has it (not just one), or \
         every endpoint when none is in use; a Bluetooth device's Hands-Free endpoint doesn't count",
        apo_of("Speakers|Realtek") == Some(false)
            && apo_of("Headphones|Buds") == Some(false)
            && apo_of("Line|USB") == Some(true)
            && apo_of("Headset|Dongle") == Some(true)
            && apo_of("Headphones|Earbuds") == Some(true)
            && got.len() == 5,
        &got,
    );
}

#[test]
fn a_profile_whose_file_is_gone_is_missing() {
    let mut c = checks();
    let top = folder("file missing");
    let conf = fake_apo(&top);
    let mut sw = switcher(&top.join("s.json"), &conf, &StandIn::new(vec![headset()], Some("{5}")));
    let pid = sw.import_profile(&conf.join("EarPods.txt"), None).unwrap();
    let file = sw.apo().profiles().join(sw.profile(&pid).unwrap().file);
    let there = sw.profile_missing(&pid);
    files::remove_file(&file).unwrap();
    let gone = sw.profile_missing(&pid);
    put(&file, testkit::apo::EARPODS);
    let back = sw.profile_missing(&pid);
    c.check(
        "profiles: a profile whose file is gone from the profiles folder is missing (“(file missing)”), and not once \
         its file is there again; a profile that doesn't exist isn't",
        !there && gone && !back && !sw.profile_missing("nope"),
        &(there, gone, back),
    );
}

#[test]
fn off_is_matched_up_to_0_05_db_louder_than_none() {
    let mut c = checks();
    let top = folder("0.05 dB");
    let conf = fake_apo(&top);
    let mut sw = switcher(&top.join("s.json"), &conf, &StandIn::new(vec![headset()], Some("{5}")));
    let mut got = Vec::new();
    for (name, preamp) in [("Quieter", "-0.04"), ("At the limit", "0.05"), ("Over the limit", "0.06")] {
        let path = put(&top.join(format!("{name}.txt")), format!("Preamp: {preamp} dB\r\n").as_bytes());
        let pid = sw.import_profile(&path, Some(name)).unwrap();
        sw.add_to_device(EP, &pid, true, None, false).unwrap();
        sw.set_active(EP, None).unwrap();
        let off = sw.off_level(EP).map(|o| (o.db, o.louder));
        got.push((name, off, eq_lines(&sw, "Headset (EarPods)")));
    }
    c.check(
        "off: a device switched off is level-matched to the EQ it had on last up to 0.05 dB louder than none (at 0.0 \
         dB); an EQ louder than that is said to be louder (its level match skipped), and “off” is never turned up",
        got == [
            ("Quieter", Some((0.0, false)), Vec::new()),
            ("At the limit", Some((0.0, false)), Vec::new()),
            ("Over the limit", Some((0.0, true)), Vec::new()),
        ],
        &got,
    );
}

#[test]
fn imports_and_updates_are_refused_while_read_only() {
    let mut c = checks();
    let top = folder("refused while read-only");
    let conf = fake_apo(&top);
    let data = top.join("data").join("settings.json");
    let devices = StandIn::new(vec![headset()], Some("{5}"));
    let mut sw = switcher(&data, &conf, &devices);
    let pid = sw.import_profile(&conf.join("EarPods.txt"), None).unwrap();
    let profiles = sw.apo().profiles();
    let before = (bytes(&data), std::fs::read_dir(&profiles).unwrap().count());
    // (another program holds the settings file while a Switcher starts)
    let held = files::open_exclusive(&data).unwrap();
    let mut locked = switcher(&data, &conf, &devices);
    drop(held);
    let import = locked.import_profile(&conf.join("Samson.txt"), None).map_err(|e| e.to_string()).err();
    // (read-only after Load a backup: a profile there, and its update refused too)
    sw.stop_writing();
    let file = profiles.join(sw.profile(&pid).unwrap().file);
    let eq = bytes(&file);
    let new = put(&top.join("New.txt"), b"Preamp: -6 dB\r\n");
    let update = match sw.update_profile(&pid, &new, None) {
        Err(Error::Io(e)) => Some(e.to_string()),
        _ => None,
    };
    let after = (bytes(&data), std::fs::read_dir(&profiles).unwrap().count());
    c.check(
        "profiles: while the settings are read-only, an import and an update are refused with the settings' problem, \
         and nothing is written (no profile file, no settings)",
        import.as_deref() == Some(locked.problem())
            && locked.problem().starts_with("Couldn't read the settings file (")
            && update.as_deref() == Some("Couldn't read settings")
            && bytes(&file) == eq
            && after == before,
        &(import, update),
    );
}

#[test]
fn a_setting_nothing_shows_is_saved_without_telling() {
    let mut c = checks();
    let top = folder("saved without telling");
    let mut sw = switcher(&top.join("s.json"), &fake_apo(&top), &StandIn::new(vec![headset()], Some("{5}")));
    let told = Arc::new(Mutex::new(Vec::new()));
    let keep = told.clone();
    sw.on_change(move |t| keep.lock().unwrap().push(t.what));
    sw.set("page", Value::from("devices"), false).unwrap();
    let quiet = (told.lock().unwrap().clone(), files::read_json(sw.path()).and_then(|s| s.get("page").cloned()));
    sw.set("notify", Value::Bool(false), true).unwrap();
    let said = (told.lock().unwrap().clone(), files::read_json(sw.path()).and_then(|s| s.get("notify").cloned()));
    c.check(
        "settings: a setting nothing shows (the page, make_way, live_graph…) is saved without telling the listeners; \
         another is saved and told",
        quiet == (Vec::new(), Some(Value::from("devices"))) && said == (vec![What::Settings], Some(Value::Bool(false))),
        &(quiet, said),
    );
}
