//! Set up and Equalizer APO's commands (ui\setup_dialog.py, tests\ui\test_setup_dialog.py's and
//! test_setup_dialog_lines.py's back-end checks), Profiles' table and Import, and APO's folders, Configurator and
//! download page opened (stand-ins: nothing is opened or started).

use std::path::Path;
use std::sync::atomic::Ordering;

use serde_json::{Value as J, json};
use winsys::programs::Asked;

use crate::kit::{EQ, KEY, Kit, Setup, kit, kit_with, write};

fn info(k: &Kit) -> J {
    k.must("apo_setup_info", json!({}))
}

fn files(i: &J) -> Vec<String> {
    i["files"].as_array().unwrap().iter().map(|f| f["path"].as_str().unwrap().to_owned()).collect()
}

#[test]
fn setting_up_adds_the_eq_files() {
    let mut c = testkit::checks();
    let k = kit_with("setup files", Setup { linked: false, ..Setup::default() });
    let i = info(&k);
    c.check(
        "set up: config.txt's lines that are on and the EQ files it names, on or off, are offered",
        i["others"] == json!(["Include: EarPods.txt"])
            && i["files"].as_array().unwrap().iter().map(|f| f["name"].clone()).collect::<Vec<_>>()
                == [json!("Samson.txt"), json!("EarPods.txt")],
        &i,
    );
    let done = k.must("apo_add", json!({ "files": files(&i), "turn_off": true }));
    let rec = k.sw(|sw| sw.device_record(KEY)).unwrap();
    let names: Vec<Option<String>> = rec.profiles.iter().map(|p| k.sw(|sw| sw.profile_name(p))).collect();
    let config = base::files::read(&k.conf.join("config.txt")).unwrap();
    c.check(
        "window: setting up adds config.txt's EQ files, the one on now becoming the playing device's",
        done == json!({ "problems": [], "words": null })
            && k.sw(|sw| sw.profiles().len()) == 2
            && names == [Some("EarPods".to_owned())]
            && rec.active.as_deref() == rec.profiles.first().map(String::as_str)
            && k.sw(|sw| sw.apo().includes_studio().unwrap()),
        &(&done, &names),
    );
    c.check(
        "set up: the other lines are turned off in config.txt, and its first copy is kept",
        config.contains("# (AutoEQ Studio) Include: EarPods.txt")
            && config.contains("Include: AutoEQ Studio\\switcher.txt")
            && k.conf.join("config.txt.autoeq-studio-backup").is_file(),
        &config,
    );
    k.must("apo_remove", json!({}));
    let back = base::files::read(&k.conf.join("config.txt")).unwrap();
    c.check(
        "set up: Remove AutoEQ Studio from APO takes its line out and turns the others on again",
        back.contains("\r\nInclude: EarPods.txt") && !back.contains("AutoEQ Studio\\switcher.txt"),
        &back,
    );
    c.done();
}

#[test]
fn a_config_txt_that_cant_be_written() {
    let mut c = testkit::checks();
    let k = kit_with("setup read only", Setup { linked: false, ..Setup::default() });
    let config = k.conf.join("config.txt");
    let was = std::fs::read(&config).unwrap();
    base::files::set_read_only(&config, true).unwrap();
    let refused = k.ask("apo_add", json!({ "turn_off": true }));
    base::files::set_read_only(&config, false).unwrap();
    c.check(
        "set up: a config.txt that can't be written says why, and its lines stay as they were",
        refused.as_ref().is_err_and(|w| w.starts_with("Couldn't update config.txt: [WinError 5] Access is denied"))
            && std::fs::read(&config).unwrap() == was,
        &refused,
    );
    c.done();
}

#[test]
fn eq_switcher_turned_off_and_quit() {
    let mut c = testkit::checks();
    let k = kit_with("setup eq switcher", Setup { linked: false, ..Setup::default() });
    let run = winsys::autostart::RUN_KEY;
    k.registry.put_text(winsys::registry::Hive::CurrentUser, run, winsys::autostart::EQ_SWITCHER_RUN, "x");
    k.old.runs.store(true, Ordering::SeqCst);
    k.old.quits.store(true, Ordering::SeqCst);
    let offered = info(&k);
    let done = k.must("apo_add", json!({ "eq_switcher_autostart_off": true, "eq_switcher_quit": true }));
    let gone = info(&k);
    c.check(
        "window: Set up offers to turn off EQ Switcher's Start with Windows and to quit it (both ticked), and does \
         both",
        offered["eq_switcher_autostart"] == json!(true)
            && offered["eq_switcher_running"] == json!(true)
            && done["problems"] == json!([])
            && gone["eq_switcher_autostart"] == json!(false)
            && k.old.asked.load(Ordering::SeqCst) == 1,
        &(&offered, &done, &gone),
    );
    // (an EQ Switcher that doesn't quit, and a registry that can't be written)
    k.old.quits.store(false, Ordering::SeqCst);
    k.registry.put_text(winsys::registry::Hive::CurrentUser, run, winsys::autostart::EQ_SWITCHER_RUN, "x");
    k.registry.fail_writes(Some(5));
    let done = k.must("apo_add", json!({ "eq_switcher_autostart_off": true, "eq_switcher_quit": true }));
    k.registry.fail_writes(None);
    let problems = done["problems"].as_array().unwrap();
    c.check(
        "set up: what couldn't be done with EQ Switcher is said together at the end",
        problems.len() == 2
            && problems[0].as_str().unwrap().starts_with("Couldn't disable “Start with Windows” in EQ Switcher: ")
            && problems[1]
                == json!("EQ Switcher is running and couldn't be closed automatically. Close it from its tray icon."),
        &done,
    );
    c.done();
}

#[test]
fn the_active_eq_line_only_for_a_device_with_no_profile() {
    let mut c = testkit::checks();
    let k = kit_with("setup active line", Setup { linked: false, ..Setup::default() });
    let none = info(&k)["playing_note"].clone();
    k.profiles(&[("Mine", &[(KEY, "on")])], EQ);
    let some = info(&k)["playing_note"].clone();
    c.check(
        "set up: the line that the enabled EQ file becomes the playing device's EQ shows for a device with no profile, \
         and not for one that has profiles (Set up leaves its EQ as it is)",
        none == json!("The enabled EQ file becomes the active EQ for Headset (EarPods)") && some.is_null(),
        &(&none, &some),
    );
    c.done();
}

#[test]
fn the_eq_switcher_line_only_when_its_profiles_came_over() {
    let mut c = testkit::checks();
    let k = kit_with("setup switcher line", Setup { linked: false, ..Setup::default() });
    let ids = k.profiles(&[("Imported", &[])], EQ);
    base::files::write_atomic(&k.conf.join("config.txt"), b"Include: EQ Switcher\\switcher.txt\r\n").unwrap();
    let (has, has_not) = ("AutoEQ Studio has your EQ Switcher profiles", "does not have the EQ Switcher profiles");
    let mut seen = Vec::new();
    for old in [
        None,
        Some(json!({ "another-id": { "name": "Old", "file": "Old.txt" } })),
        Some(json!({ (ids[0].as_str()): { "name": "Imported", "file": "i.txt" } })),
    ] {
        if let Some(old) = old {
            write(&k.old_settings, json!({ "profiles": old }).to_string().as_bytes());
        }
        let note = info(&k)["eq_switcher_note"].as_str().unwrap_or("").to_owned();
        seen.push((note.contains(has), note.contains(has_not)));
    }
    c.check(
        "set up: with a profile that did not come from EQ Switcher (no settings of EQ Switcher found, or none of its \
         profiles here), the line says that AutoEQ Studio does not have the EQ Switcher profiles; with one of them \
         here, that it has them",
        seen == [(false, true), (false, true), (true, false)],
        &seen,
    );
    c.done();
}

#[test]
fn what_apo_open_opens() {
    let mut c = testkit::checks();
    let k = kit("apo open");
    k.must("apo_open", json!({ "what": "config" }));
    let own = k.conf.join("AutoEQ Studio").join("profiles");
    base::files::remove_tree(&own).unwrap();
    let missing = k.ask("apo_open", json!({ "what": "profiles" }));
    base::files::make_folder(&own).unwrap();
    k.must("apo_open", json!({ "what": "profiles" }));
    write(&k.install.join("DeviceSelector.exe"), b"stand-in");
    k.must("apo_open", json!({ "what": "configurator" }));
    k.must("app_set_offline", json!({ "on": true }));
    let offline = k.ask("apo_open", json!({ "what": "download" }));
    k.must("app_set_offline", json!({ "on": false }));
    k.must("apo_open", json!({ "what": "download" }));
    let asked = k.shell.asked();
    let opened: Vec<String> = asked
        .iter()
        .map(|a| match a {
            Asked::Open { target } => target.clone(),
            Asked::Start { exe, .. } => exe.display().to_string(),
            other => format!("{other:?}"),
        })
        .collect();
    c.check(
        "apo: its config folder, AutoEQ Studio's profiles folder, its Configurator and (online) its download page are \
         opened; a missing folder is said, and offline a website isn't opened",
        opened
            == [
                k.conf.display().to_string(),
                own.display().to_string(),
                k.install.join("DeviceSelector.exe").display().to_string(),
                "https://sourceforge.net/projects/equalizerapo/".to_owned(),
            ]
            && missing == Err(format!("Folder not found: {}", own.display()))
            && offline == Err("Offline: untick Offline in Settings to open websites".to_owned()),
        &(&opened, &missing, &offline),
    );
    // (Windows' "allow changes?" answered No says nothing; another error is said)
    k.shell.answer(|_| Err(std::io::Error::from_raw_os_error(winsys::programs::DECLINED)));
    let declined = k.ask("apo_open", json!({ "what": "configurator" }));
    k.shell.answer(|_| Err(std::io::Error::from_raw_os_error(5)));
    let failed = k.ask("apo_open", json!({ "what": "configurator" }));
    c.check(
        "apo: a Configurator that Windows didn't start says why, but a No to Windows' question says nothing",
        declined.is_ok() && failed.as_ref().is_err_and(|e| e.starts_with("Couldn't open APO Configurator: ")),
        &(&declined, &failed),
    );
    c.done();
}

#[test]
fn the_profiles_table_and_import() {
    let mut c = testkit::checks();
    let k = kit("profiles table");
    let good = k.folder.join("in").join("Morning.txt");
    write(&good, EQ.as_bytes());
    let bad = k.folder.join("in").join("notes.txt");
    write(&bad, b"just some notes\r\n");
    let paths = json!([good.to_string_lossy(), bad.to_string_lossy()]);
    let got = k.must("sw_import_profiles", json!({ "paths": paths, "device": KEY }));
    let ids = got["ids"].as_array().unwrap();
    c.check(
        "profiles: Import EQ files makes each EQ file a profile, on the device (the first switched on), and says each \
         refused file with its reason",
        ids.len() == 1
            && k.active(KEY).as_deref() == ids[0].as_str()
            && got["words"].as_str().is_some_and(|w| w.starts_with("notes.txt: ")),
        &got,
    );
    let rows = k.must("sw_profiles", json!({}));
    c.check(
        "profiles: the table has each profile's name, EQ, devices and the file it came from",
        rows[0]["name"] == json!("Morning")
            && rows[0]["eq"] == json!("1 filter, pre-amp -3 dB")
            && rows[0]["used_by"] == json!("Headset (EarPods)")
            && rows[0]["from"] == json!("Morning.txt")
            && Path::new(rows[0]["from_path"].as_str().unwrap()) == good
            && rows[0]["delete_question"]
                == json!("Delete “Morning” and its file?\n\nThis also removes it from Headset (EarPods)."),
        &rows,
    );
    let id = ids[0].as_str().unwrap();
    let renamed = k.must("sw_rename_profile", json!({ "id": id, "name": "Evening" }));
    let refused = k.must("sw_rename_profile", json!({ "id": id, "name": "  " }));
    k.must("sw_delete_profile", json!({ "id": id }));
    c.check(
        "profiles: Rename gives the profile its new name (an empty one is refused), and Delete takes it off its device \
         with its file",
        renamed == json!(true)
            && refused == json!(false)
            && k.must("sw_profiles", json!({})) == json!([])
            && k.active(KEY).is_none()
            && !k.conf.join("AutoEQ Studio").join("profiles").join("Evening.txt").exists(),
        &(&renamed, &refused),
    );
    c.done();
}
