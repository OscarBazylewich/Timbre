//! Save a backup and Load a backup as Settings runs them (tests\ui\test_settings_screen.py's
//! test_after_a_restore_nothing_is_saved_before_the_restart; the .zip itself is the backup crate's).

use std::sync::atomic::Ordering;

use serde_json::json;
use studio::shell;

use crate::kit::{EQ, KEY, kit, speakers, write};

#[test]
fn a_backup_saved_and_loaded() {
    let mut c = testkit::checks();
    let k = kit("backups");
    k.profiles(&[("Daily", &[(KEY, "on")])], EQ);
    write(&k.studio.places.targets.join("mine.csv"), b"20,0\r\n20000,0\r\n");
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
    let before = std::fs::read(&settings).unwrap();
    // (after the restore: the poll, a setting and an EQ chosen save nothing before the restart)
    k.devices.change(|e| e.push(speakers()));
    shell::poll(&k.studio);
    let _ = k.ask("app_set_notify", json!({ "on": false }));
    let _ = k.ask("sw_set_active", json!({ "key": KEY }));
    shell::quit(&k.studio);
    c.check(
        "window: after a restore nothing is saved over it before the restart (settings read-only, the poll stopped)",
        std::fs::read(&settings).unwrap() == before
            && k.studio.places.targets.join("mine.csv").is_file()
            && k.sw(|sw| sw.read_only())
            && k.sw(|sw| sw.devices().len()) == 1
            && done["words"]
                .as_str()
                .is_some_and(|w| w.starts_with("Restored ") && w.ends_with("AutoEQ Studio will now restart.")),
        &done,
    );
    c.check(
        "settings: Listen's sound stops before a backup is restored",
        k.life.stops.load(Ordering::SeqCst) == 1,
        &k.life.stops.load(Ordering::SeqCst),
    );
    c.done();
}
