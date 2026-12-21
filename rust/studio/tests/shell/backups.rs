//! Save a backup and Load a backup as Settings runs them (tests\ui\test_settings_screen.py's
//! test_after_a_restore_nothing_is_saved_before_the_restart; the .zip itself is the backup crate's).

use std::sync::atomic::Ordering;

use serde_json::json;
use studio::shell;

use crate::kit::{EQ, KEY, kit, peak, speakers, until, write};

#[test]
fn a_backup_saved_and_loaded() {
    let mut c = testkit::checks();
    let k = kit("backups");
    k.profiles(&[("Daily", &[(KEY, "on")])], EQ);
    write(&k.studio.places.targets.join("mine.csv"), b"20,0\r\n20000,0\r\n");
    let mut eq = serde_json::to_value(k.studio.load_settings().unwrap()).unwrap();
    eq["target_adjust"]["tilt"] = json!(-0.5);
    k.eq("eq_save_settings", json!({ "settings": eq })).unwrap();
    let zip = k.folder.join("backup.zip");
    let made = k.must("backup_save", json!({ "path": zip.to_string_lossy() }));
    let words = made["words"].as_str().unwrap().to_owned();
    c.check(
        "settings: Save a backup writes one .zip of your things and says how many files and profiles are in it",
        zip.is_file()
            && words.starts_with("Saved ")
            && words.contains("(1 profile) to ")
            && words.ends_with("backup.zip"),
        &made,
    );
    let read = k.must("backup_read", json!({ "path": zip.to_string_lossy() }));
    let odd = k.ask("backup_read", json!({ "path": k.conf.join("config.txt").to_string_lossy() }));
    c.check(
        "settings: Load a backup asks with the backup's date and counts, and says when a file isn't a backup",
        read["question"]
            .as_str()
            .is_some_and(|q| q.starts_with("Restore backup from 2026-12-21 12:00 (") && q.contains("1 profile"))
            && odd == Err("This file isn't an AutoEQ Studio backup".to_owned()),
        &(&read, &odd),
    );
    base::files::remove_file(&k.studio.places.targets.join("mine.csv")).unwrap();
    let done = k.must("backup_restore", json!({ "path": zip.to_string_lossy() }));
    let settings = k.folder.join("data").join("settings.json");
    let saved = || (std::fs::read(&settings).unwrap(), std::fs::read(&k.studio.places.eq_settings).unwrap());
    let before = saved();
    // (after the restore: the poll, a setting, an EQ and Simple chosen save nothing before the restart)
    k.devices.change(|e| e.push(speakers()));
    shell::poll(&k.studio);
    let _ = k.ask("app_set_notify", json!({ "on": false }));
    let _ = k.ask("sw_set_active", json!({ "key": KEY }));
    let simple = k.ask("features_set", json!({ "mode": "simple", "settings": eq })).map(|a| a["changed"].clone());
    shell::quit(&k.studio);
    c.check(
        "window: after a restore nothing is saved over it before the restart (settings read-only, the poll stopped)",
        saved() == before
            && simple == Ok(json!(["eq adjust"]))
            && k.studio.places.targets.join("mine.csv").is_file()
            && k.sw(|sw| sw.read_only())
            && k.sw(|sw| sw.devices().len()) == 1
            && done["words"]
                .as_str()
                .is_some_and(|w| w.starts_with("Restored ") && w.ends_with("AutoEQ Studio will now restart.")),
        &(&done, &simple),
    );
    c.check(
        "settings: Listen's sound stops before a backup is restored",
        k.life.stops.load(Ordering::SeqCst) == 1,
        &k.life.stops.load(Ordering::SeqCst),
    );
    c.done();
}

#[test]
fn nothing_is_saved_while_a_backup_is_put_back() {
    let mut c = testkit::checks();
    let k = kit("backup while");
    k.profiles(&[("Daily", &[(KEY, "on")])], EQ);
    // (settings.json is the first file put back: enough files after it that the restore goes on for a while)
    for i in 0..40 {
        write(&k.studio.places.targets.join(format!("t{i}.csv")), b"20,0\r\n20000,0\r\n");
    }
    let settings = k.folder.join("data").join("settings.json");
    let named = |name: &str| std::fs::read_to_string(&settings).is_ok_and(|t| t.contains(name));
    let zip = k.folder.join("backup.zip");
    let path = json!({ "path": zip.to_string_lossy() });
    k.must("sw_rename_device", json!({ "key": KEY, "name": "From the backup" }));
    k.must("backup_save", path.clone());
    k.must("sw_rename_device", json!({ "key": KEY, "name": "Now" }));
    k.devices.change(|e| e.push(speakers()));
    let (done, seen) = std::thread::scope(|t| {
        let restore = t.spawn(|| k.ask("backup_restore", path.clone()));
        let seen = until(20.0, || named("From the backup"));
        // (a hotkey, and the poll that finds a device just plugged in: each saves the settings)
        t.spawn(|| shell::hotkey_next(&k.studio));
        t.spawn(|| shell::poll(&k.studio));
        (restore.join().unwrap(), seen)
    });
    c.check(
        "window: while a backup is put back nothing saves the settings from before over it (a hotkey, a device \
         plugged in)",
        done.is_ok() && seen && named("From the backup") && k.sw(|sw| sw.devices().len()) == 1,
        &(&done, seen, std::fs::read_to_string(&settings).unwrap_or_default()),
    );
    c.done();
}

#[test]
fn a_restore_that_fails_leaves_the_app_as_it_was() {
    let mut c = testkit::checks();
    let k = kit("backup refused");
    let refused = k.ask("backup_restore", json!({ "path": k.conf.join("config.txt").to_string_lossy() }));
    k.must("sw_rename_device", json!({ "key": KEY, "name": "Still saved" }));
    k.devices.change(|e| e.push(speakers()));
    shell::poll(&k.studio);
    let saved = std::fs::read_to_string(k.folder.join("data").join("settings.json")).unwrap();
    c.check(
        "settings: a backup that can't be put back is said, and the settings and the poll go on",
        refused == Err("Couldn't restore backup: This file isn't an AutoEQ Studio backup".to_owned())
            && saved.contains("Still saved")
            && k.sw(|sw| sw.devices().len()) == 2,
        &(&refused, &saved),
    );
    c.done();
}

#[test]
fn an_edit_still_waiting_when_a_backup_is_loaded() {
    let mut c = testkit::checks();
    let k = kit("backup edit waits");
    let pid = k.profiles(&[("Mine", &[(KEY, "on")])], EQ)[0].clone();
    let was = k.raw(&pid);
    let path = json!({ "path": k.folder.join("backup.zip").to_string_lossy() });
    k.must("backup_save", path.clone());
    k.eq("eq_read_profile", json!({ "id": pid })).unwrap();
    let edit = |gain: f64| {
        let args = json!({ "id": format!("profile:{pid}:1"), "filters": peak(1000.0, gain) });
        k.eq("eq_edit", args).unwrap()["live"]["undo"].clone()
    };
    let edits = [edit(4.0), edit(7.0)];
    let kept = k.must("backup_restore", path)["kept"].as_str().unwrap().to_owned();
    // (the wait of the second edit over: it was written before, so nothing is left to write or to say)
    std::thread::sleep(studio::live::PACE + std::time::Duration::from_millis(50));
    let said = k.events.of("live-edit");
    let restored = k.raw(&pid) == was;
    // (the copy of how things were, put back in its turn, has the last edit)
    let before = kit("backup edit kept");
    before.must("backup_restore", json!({ "path": kept }));
    let profiles = before.conf.join("AutoEQ Studio").join("profiles");
    let copy = std::fs::read_to_string(profiles.join("Mine.txt")).unwrap_or_default();
    c.check(
        "settings: an edit of an applied EQ still waiting to be written goes into the copy kept before a backup is put \
         back, and nothing is written or said after it",
        edits == [json!(true), json!(true)] && said.is_empty() && restored && copy.contains("Gain 7.0 dB"),
        &(&edits, &said, restored, &copy),
    );
    c.done();
}
