//! Set up and Equalizer APO's commands (ui\setup_dialog.py, tests\ui\test_setup_dialog.py's and
//! test_setup_dialog_lines.py's back-end checks), Profiles' table and Import, and APO's folders, Configurator and
//! download page opened (stand-ins: nothing is opened or started).

use std::path::Path;
use std::sync::atomic::Ordering;

use serde_json::{Value as J, json};
use winsys::programs::Asked;

use crate::kit::{EQ, KEY, Kit, Setup, kit, kit_with, open, prepare, write};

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

/// Your profiles A to Z, the headset's in its order, the one it has on, and whether EarPods.txt's line is on in
/// config.txt.
fn now(k: &Kit) -> (Vec<String>, Vec<String>, Option<String>, bool) {
    let config = base::files::read(&k.conf.join("config.txt")).unwrap();
    k.sw(|sw| {
        let name = |id: &String| sw.profile_name(id).unwrap_or_default();
        let mut all: Vec<String> = sw.profiles().keys().map(name).collect();
        all.sort();
        let rec = sw.device_record(KEY).unwrap();
        let here = rec.profiles.iter().map(name).collect();
        (all, here, rec.active.as_ref().map(name), config.lines().any(|l| l == "Include: EarPods.txt"))
    })
}

fn texts(l: &[&str]) -> Vec<String> {
    l.iter().map(|t| (*t).to_owned()).collect()
}

/// Set up done: both files profiles, once each, the one that was on in config.txt on for the headset, its line off.
fn done() -> (Vec<String>, Vec<String>, Option<String>, bool) {
    (texts(&["EarPods", "Samson"]), texts(&["EarPods"]), Some("EarPods".to_owned()), false)
}

/// Whether config.txt includes AutoEQ Studio, and switcher.txt has the headset's EQ.
fn plays(k: &Kit) -> bool {
    k.sw(|sw| sw.apo().includes_studio().unwrap()) && k.switcher_txt().contains("Include: profiles\\EarPods.txt")
}

#[test]
fn set_up_tried_again_after_config_txt_couldnt_be_written() {
    let mut c = testkit::checks();
    let (again, reopened) = ("setup again", "setup reopened");
    for name in [again, reopened] {
        let k = kit_with(name, Setup { linked: false, ..Setup::default() });
        let config = k.conf.join("config.txt");
        let first = json!({ "files": files(&info(&k)), "turn_off": true });
        base::files::set_read_only(&config, true).unwrap();
        let refused = k.ask("apo_add", first.clone());
        base::files::set_read_only(&config, false).unwrap();
        let (all, here, on, line) = now(&k);
        let kept = refused.is_err() && all.len() == 2 && here.is_empty() && on.is_none() && line;
        if name == again {
            let answer = k.must("apo_add", first);
            c.check(
                "set up: tried again after config.txt couldn't be written, the EQ file that was on becomes the playing \
                 device's EQ all the same, with no second copy of any profile",
                kept && answer["problems"] == json!([]) && now(&k) == done() && plays(&k),
                &(&refused, &answer, now(&k)),
            );
        } else {
            let i = info(&k);
            k.must("apo_add", json!({ "files": files(&i), "turn_off": true }));
            c.check(
                "set up: closed after config.txt couldn't be written and opened again, it offers no file twice, still \
                 says that the enabled EQ file becomes the device's EQ, and does it",
                kept && i["files"] == json!([])
                    && i["playing_note"] == json!("The enabled EQ file becomes the active EQ for Headset (EarPods)")
                    && now(&k) == done()
                    && plays(&k),
                &(&i, now(&k)),
            );
        }
    }
    // (a profile whose own file is gone plays nothing: the EQ file is made a profile again)
    let k = kit_with("setup file gone", Setup { linked: false, ..Setup::default() });
    let ids =
        k.must("sw_import_profiles", json!({ "paths": [k.conf.join("EarPods.txt").to_string_lossy()] }))["ids"].clone();
    base::files::remove_file(&k.file(ids[0].as_str().unwrap())).unwrap();
    k.must("apo_add", json!({ "turn_off": true }));
    let on = k.active(KEY).unwrap_or_default();
    c.check(
        "set up: an enabled EQ file whose profile has lost its own file is made a profile again, so the device plays it",
        on != ids[0].as_str().unwrap() && !now(&k).3 && k.raw(&on) == testkit::apo::EARPODS,
        &(&ids, &on, now(&k)),
    );
    c.done();
}

#[test]
fn set_up_leaves_config_txt_while_nothing_takes_its_eqs_place() {
    let mut c = testkit::checks();
    let k = kit_with("setup stopped", Setup { linked: false, ..Setup::default() });
    let config = k.conf.join("config.txt");
    let was = std::fs::read(&config).unwrap();
    let args = json!({ "files": files(&info(&k)), "turn_off": true });
    // (what each try leaves: config.txt as it was, no EQ on for the headset)
    let as_it_was = || {
        let (_, here, on, _) = now(&k);
        std::fs::read(&config).unwrap() == was && here.is_empty() && on.is_none()
    };
    let held = base::files::open_exclusive(&k.conf.join("EarPods.txt")).unwrap();
    let file = (k.ask("apo_add", args.clone()), as_it_was());
    drop(held);
    c.check(
        "set up: when the EQ file that is on can't be made a profile, it says why and stops, with config.txt as it was",
        file.0.as_ref().is_err_and(|w| w.starts_with("EarPods.txt: [Errno 13] Permission denied")) && file.1,
        &file,
    );
    let read_only = |path: &Path| {
        base::files::set_read_only(path, true).unwrap();
        let said = (k.ask("apo_add", args.clone()), as_it_was());
        base::files::set_read_only(path, false).unwrap();
        said
    };
    let settings = k.folder.join("data").join("settings.json");
    let new = read_only(&settings);
    // (now that both files are profiles: the device's own step)
    let own = read_only(&k.conf.join("AutoEQ Studio").join("switcher.txt"));
    let known = read_only(&settings);
    let says = |t: &(Result<J, String>, bool), file: &str| {
        t.1 && t.0.as_ref().is_err_and(|w| w.contains("[WinError 5] Access is denied") && w.contains(file))
    };
    c.check(
        "set up: when settings.json or AutoEQ Studio's switcher.txt can't be written, it says why and stops, with \
         config.txt as it was and the device too",
        says(&new, "settings.json") && says(&own, "switcher.txt") && says(&known, "settings.json"),
        &(&new, &own, &known),
    );
    let answer = k.must("apo_add", args);
    let saved = base::files::read(&settings).unwrap();
    c.check(
        "set up: once they can be written again, the next try does it all, with no second copy of any profile, and \
         saves it",
        answer["problems"] == json!([])
            && now(&k) == done()
            && plays(&k)
            && ["EarPods", "Samson"].iter().all(|n| saved.contains(&format!("\"name\": \"{n}\""))),
        &(&answer, now(&k), &saved),
    );
    c.done();
}

#[test]
fn set_up_opened_while_another_program_holds_the_enabled_eq_file() {
    let mut c = testkit::checks();
    let setup = || Setup { linked: false, ..Setup::default() };
    let hold = |k: &Kit| base::files::open_exclusive(&k.conf.join("EarPods.txt")).unwrap();
    let config = |k: &Kit| std::fs::read(k.conf.join("config.txt")).unwrap();
    let why = |w: &str| w.starts_with("EarPods.txt: [Errno 13] Permission denied: ");

    let k = kit_with("setup opened held", setup());
    let was = config(&k);
    let held = hold(&k);
    let i = info(&k);
    let args = json!({ "files": files(&i), "turn_off": true });
    let refused = k.ask("apo_add", args.clone());
    let (_, here, on, line) = now(&k);
    c.check(
        "set up: opened while another program holds the EQ file that is on, it doesn't say that the file becomes the \
         device's EQ, and Add to APO says why the file can't be read and stops, with config.txt and the device's EQ as \
         they were",
        i["files"].as_array().is_some_and(|f| f.len() == 1 && f[0]["name"] == "Samson.txt")
            && i["others"] == json!(["Include: EarPods.txt"])
            && i["playing_note"].is_null()
            && refused.as_ref().is_err_and(|w| why(w))
            && config(&k) == was
            && here.is_empty()
            && on.is_none()
            && line
            && !k.switcher_txt().contains("Include: profiles"),
        &(now(&k), &refused, k.switcher_txt(), &i),
    );
    // (the dialog still open: the same request again)
    drop(held);
    let answer = k.must("apo_add", args);
    c.check(
        "set up: once the program lets go of the file, the next try puts it on the device, though the dialog couldn't \
         offer it",
        answer["problems"] == json!([]) && now(&k) == done() && plays(&k),
        &(&answer, now(&k)),
    );

    // (its line stays on: nothing is lost)
    let k = kit_with("setup held line stays", setup());
    let held = hold(&k);
    let answer = k.must("apo_add", json!({ "files": files(&info(&k)), "turn_off": false }));
    drop(held);
    c.check(
        "set up: with “Disable them” unticked, a file that another program holds stays on in config.txt, and nothing is \
         said",
        answer["problems"] == json!([]) && now(&k) == (texts(&["Samson"]), Vec::new(), None, true),
        &(&answer, now(&k)),
    );

    // (its line stays on and plays it for every device: on the device too it would be applied twice, as in 1.7.17)
    let k = kit_with("setup line stays", setup());
    let i = info(&k);
    let answer = k.must("apo_add", json!({ "files": files(&i), "turn_off": false }));
    let (names, here, on, line) = now(&k);
    c.check(
        "set up: with “Disable them” unticked, an enabled EQ file becomes a profile but not the device's EQ, as its own \
         line stays on: it is never applied twice",
        i["playing_note"].is_string()
            && answer["problems"] == json!([])
            && names.contains(&"EarPods".to_owned())
            && here.is_empty()
            && on.is_none()
            && line
            && !k.switcher_txt().contains("Include: profiles")
            && k.sw(|sw| sw.apo().includes_studio().unwrap()),
        &(&answer, now(&k), k.switcher_txt()),
    );

    // (a profile already, made from it: Add to APO needs no read of it)
    let k = kit_with("setup held profile", setup());
    k.must("sw_import_profiles", json!({ "paths": [k.conf.join("EarPods.txt").to_string_lossy()] }));
    let held = hold(&k);
    let i = info(&k);
    let answer = k.must("apo_add", json!({ "files": files(&i), "turn_off": true }));
    drop(held);
    c.check(
        "set up: an enabled file that another program holds, but is a profile already, becomes the device's EQ, as it \
         says",
        i["playing_note"] == json!("The enabled EQ file becomes the active EQ for Headset (EarPods)")
            && answer["problems"] == json!([])
            && now(&k) == done()
            && plays(&k),
        &(&i, &answer, now(&k)),
    );

    // (no device to put it on: as a ticked file that can't be read)
    let k = kit_with("setup held nothing playing", Setup { playing: None, ..setup() });
    let held = hold(&k);
    let answer = k.must("apo_add", json!({ "files": files(&info(&k)), "turn_off": true }));
    drop(held);
    c.check(
        "set up: with no device playing, the enabled file that couldn't be read is said at the end, the rest done",
        answer["problems"].as_array().is_some_and(|p| p.len() == 1 && p[0].as_str().is_some_and(why))
            && now(&k) == (texts(&["Samson"]), Vec::new(), None, false),
        &(&answer, now(&k)),
    );

    // (offered, then unticked: yours to turn off, held or not)
    let k = kit_with("setup held unticked", setup());
    let samson: Vec<String> = files(&info(&k)).into_iter().filter(|f| f.ends_with("Samson.txt")).collect();
    let held = hold(&k);
    let answer = k.must("apo_add", json!({ "files": samson, "turn_off": true }));
    drop(held);
    c.check(
        "set up: a file left unticked goes off without a word, also while another program holds it",
        answer["problems"] == json!([]) && now(&k) == (texts(&["Samson"]), Vec::new(), None, false),
        &(&answer, now(&k)),
    );
    c.done();
}

#[test]
fn an_enabled_eq_file_that_a_profile_cant_hold() {
    let mut c = testkit::checks();
    let setup = || Setup { linked: false, ..Setup::default() };
    let with = |first: &str| [first.as_bytes(), testkit::apo::EARPODS].concat();
    // (EarPods.txt with these bytes, on in config.txt; Samson.txt is offered beside it)
    let fresh = |name: &str, eq: &[u8], setup: Setup| {
        let k = kit_with(name, setup);
        write(&k.conf.join("EarPods.txt"), eq);
        k
    };
    let config = |k: &Kit| std::fs::read(k.conf.join("config.txt")).unwrap();
    let all = |i: &J| json!({ "files": files(i), "turn_off": true });

    let mut seen = Vec::new();
    for (name, eq, why) in [
        ("setup include", with("Include: more.txt\r\n"), "Line 1 uses \"Include:\", which isn't supported. "),
        ("setup device", with("Device: Speakers\r\n"), "Line 1 uses \"Device:\". Remove it; "),
        ("setup convolution", with("Convolution: a.wav\r\n"), "Line 1 uses a relative convolution path. "),
        ("setup over 2 mb", with(&"# a note\r\n".repeat(200_001)), "File exceeds the 2 MB limit"),
    ] {
        let k = fresh(name, &eq, setup());
        let was = config(&k);
        let i = info(&k);
        let refused = k.ask("apo_add", all(&i));
        let (_, here, on, line) = now(&k);
        let kept = config(&k) == was && here.is_empty() && on.is_none() && line;
        // (its lines stay on: Set up goes on)
        let stays = k.ask("apo_add", json!({ "files": files(&i), "turn_off": false }));
        let ok = i["files"].as_array().is_some_and(|f| f.len() == 1 && f[0]["name"] == "Samson.txt")
            && i["playing_note"].is_null()
            && refused.as_ref().is_err_and(|w| w.starts_with(&format!("EarPods.txt: {why}")))
            && kept
            && stays == Ok(json!({ "problems": [], "words": null }))
            && now(&k) == (texts(&["Samson"]), Vec::new(), None, true);
        seen.push((name, ok, i["playing_note"].clone(), refused, kept, stays));
    }
    c.check(
        "set up: an enabled EQ file that a profile can't hold isn't said to become the device's EQ, and Add to APO says \
         why and stops, with config.txt and the device's EQ as they were; with “Disable them” unticked it goes on",
        seen.iter().all(|s| s.1),
        &seen,
    );

    // (made a profile once, whose own file is gone since: it plays nothing)
    let k = kit_with("setup include file gone", setup());
    let ids =
        k.must("sw_import_profiles", json!({ "paths": [k.conf.join("EarPods.txt").to_string_lossy()] }))["ids"].clone();
    base::files::remove_file(&k.file(ids[0].as_str().unwrap())).unwrap();
    write(&k.conf.join("EarPods.txt"), &with("Include: more.txt\r\n"));
    let i = info(&k);
    let refused = k.ask("apo_add", all(&i));
    c.check(
        "set up: the same for such a file whose profile has lost its own file",
        i["playing_note"].is_null() && refused.is_err() && k.active(KEY).is_none() && now(&k).3,
        &(&i, &refused, now(&k)),
    );

    let k = fresh("setup include nothing playing", &with("Include: more.txt\r\n"), Setup { playing: None, ..setup() });
    let answer = k.must("apo_add", all(&info(&k)));
    c.check(
        "set up: with no device playing, why the enabled file can't be a profile is said at the end, the rest done",
        answer["problems"].as_array().is_some_and(|p| {
            p.len() == 1 && p[0].as_str().is_some_and(|w| w.starts_with("EarPods.txt: Line 1 uses \"Include:\""))
        }) && now(&k) == (texts(&["Samson"]), Vec::new(), None, false),
        &(&answer, now(&k)),
    );

    // (no EQ is lost with these: a file without one, and EQ Switcher's own, which AutoEQ Studio replaces)
    let k = fresh("setup enabled notes", b"# only a note\r\n", setup());
    write(&k.conf.join("EQ Switcher").join("switcher.txt"), b"Device: Headset\r\nInclude: profiles\\a.txt\r\n");
    write(
        &k.conf.join("config.txt"),
        b"Include: EarPods.txt\r\nInclude: EQ Switcher\\switcher.txt\r\n# Include: Samson.txt\r\n",
    );
    let i = info(&k);
    let answer = k.must("apo_add", all(&i));
    c.check(
        "set up: an enabled file without an EQ, and EQ Switcher's own, go off without a word, and no EQ is promised when \
         none of the files offered is enabled",
        i["playing_note"].is_null()
            && files(&i).len() == 1
            && answer["problems"] == json!([])
            && now(&k) == (texts(&["Samson"]), Vec::new(), None, false),
        &(&i, &answer, now(&k)),
    );

    let k = fresh("setup switcher held", b"# only a note\r\n", setup());
    let switchers = k.conf.join("EQ Switcher").join("switcher.txt");
    write(&switchers, b"Device: Headset\r\nInclude: profiles\\a.txt\r\n");
    write(&k.conf.join("config.txt"), b"Include: EQ Switcher\\switcher.txt\r\n# Include: Samson.txt\r\n");
    let held = base::files::open_exclusive(&switchers).unwrap();
    let answer = k.ask("apo_add", all(&info(&k)));
    drop(held);
    c.check(
        "set up: EQ Switcher's own goes off without a word also while another program holds it",
        answer == Ok(json!({ "problems": [], "words": null }))
            && now(&k) == (texts(&["Samson"]), Vec::new(), None, false),
        &(&answer, now(&k)),
    );
    c.done();
}

#[test]
fn set_up_tried_again_with_two_files_the_same_and_nothing_playing() {
    let mut c = testkit::checks();
    let folder = testkit::session().folder("setup twins");
    let setup = || Setup { linked: false, ..Setup::default() };
    prepare(&folder, &setup());
    let conf = folder.join("apo").join("config");
    // (Copy.txt, off, has EarPods.txt's bytes and comes first)
    write(&conf.join("Copy.txt"), testkit::apo::EARPODS);
    write(&conf.join("config.txt"), b"# Include: Copy.txt\r\nInclude: EarPods.txt\r\n");
    let k = open(&folder, setup());
    let args = json!({ "files": files(&info(&k)), "turn_off": true });
    base::files::set_read_only(&conf.join("config.txt"), true).unwrap();
    let refused = k.ask("apo_add", args.clone());
    base::files::set_read_only(&conf.join("config.txt"), false).unwrap();
    k.must("apo_add", args);
    c.check(
        "set up: two files with the same EQ each become a profile, and the next try uses the profile made from each",
        refused.is_err()
            && now(&k) == (texts(&["Copy", "EarPods"]), texts(&["EarPods"]), Some("EarPods".to_owned()), false),
        &(&refused, now(&k)),
    );
    let k = kit_with("setup nothing playing", Setup { playing: None, ..setup() });
    let args = json!({ "files": files(&info(&k)), "turn_off": true });
    let held = [k.folder.join("data").join("settings.json"), k.conf.join("config.txt")];
    held.iter().for_each(|f| base::files::set_read_only(f, true).unwrap());
    let refused = k.ask("apo_add", args.clone());
    held.iter().for_each(|f| base::files::set_read_only(f, false).unwrap());
    k.must("apo_add", args);
    let saved = base::files::read(&held[0]).unwrap();
    c.check(
        "set up: profiles that a try couldn't save are saved by the next one, also with no device playing",
        refused.is_err()
            && now(&k) == (texts(&["EarPods", "Samson"]), Vec::new(), None, false)
            && ["EarPods", "Samson"].iter().all(|n| saved.contains(&format!("\"name\": \"{n}\""))),
        &(&refused, now(&k), &saved),
    );
    c.done();
}

#[test]
fn set_up_that_may_change_nothing() {
    let mut c = testkit::checks();
    let folder = testkit::session().folder("setup held");
    prepare(&folder, &Setup { linked: false, ..Setup::default() });
    let conf = folder.join("apo").join("config");
    let (settings, config, own) = (
        folder.join("data").join("settings.json"),
        conf.join("config.txt"),
        conf.join("AutoEQ Studio").join("switcher.txt"),
    );
    write(&own, b"# changed by hand\r\n");
    let was = std::fs::read(&config).unwrap();
    let setup = || Setup { settings: None, linked: false, ..Setup::default() };
    let as_it_was = |k: &Kit| {
        std::fs::read(&config).unwrap() == was && k.switcher_txt() == "# changed by hand\r\n" && now(k).1.is_empty()
    };
    let held = base::files::open_exclusive(&settings).unwrap();
    let k = open(&folder, setup());
    drop(held);
    let refused = k.ask("apo_add", json!({ "files": files(&info(&k)), "turn_off": true }));
    c.check(
        "set up: with settings that another program held at the start it says so, and changes nothing",
        refused.as_ref().is_err_and(|w| w.starts_with("Couldn't update config.txt: Couldn't read the settings file ("))
            && as_it_was(&k),
        &(&refused, now(&k)),
    );
    // (damaged settings set aside: the devices keep their EQs in switcher.txt until something changes)
    write(&settings, b"{not json");
    let k = open(&folder, setup());
    base::files::set_read_only(&config, true).unwrap();
    let refused = k.ask("apo_add", json!({ "turn_off": true }));
    base::files::set_read_only(&config, false).unwrap();
    c.check(
        "set up: after damaged settings, a config.txt that can't be written leaves AutoEQ Studio's switcher.txt too",
        refused.is_err() && as_it_was(&k),
        &(&refused, k.switcher_txt()),
    );
    let none = kit_with("setup no apo", Setup { apo: false, ..Setup::default() }).ask("apo_add", json!({}));
    c.check(
        "set up: without Equalizer APO it says so",
        none == Err(
            "Couldn't update config.txt: Equalizer APO isn't installed, or its config folder couldn't be found"
                .to_owned(),
        ),
        &none,
    );
    c.done();
}

#[test]
fn a_file_unticked_and_a_file_refused() {
    let mut c = testkit::checks();
    let k = kit_with("setup unticked", Setup { linked: false, ..Setup::default() });
    let samson: Vec<String> = files(&info(&k)).into_iter().filter(|f| f.ends_with("Samson.txt")).collect();
    k.must("apo_add", json!({ "files": samson, "turn_off": true }));
    c.check(
        "set up: a file left unticked doesn't become a profile, and is no device's EQ",
        now(&k) == (texts(&["Samson"]), Vec::new(), None, false),
        &now(&k),
    );
    let k = kit_with("setup refused", Setup { linked: false, ..Setup::default() });
    let args = json!({ "files": files(&info(&k)), "turn_off": true });
    let held = base::files::open_exclusive(&k.conf.join("Samson.txt")).unwrap();
    let answer = k.must("apo_add", args);
    drop(held);
    c.check(
        "set up: a ticked file that is off in config.txt and can't be made a profile is said at the end, the rest done",
        answer["problems"].as_array().is_some_and(|p| {
            p.len() == 1 && p[0].as_str().is_some_and(|w| w.starts_with("Samson.txt: [Errno 13] Permission denied"))
        }) && now(&k) == (texts(&["EarPods"]), texts(&["EarPods"]), Some("EarPods".to_owned()), false),
        &(&answer, now(&k)),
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
