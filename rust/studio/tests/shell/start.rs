//! The shell's start, poll, quit, tray and hotkeys (ui\app.py's App without its windows): the first start (Features on
//! Simple, EQ Switcher brought over), Offline from the start, switcher.txt written again at each start, the
//! settings' problem said once, the 1.5 s poll (devices, a refused hotkey, config.txt changed by anyone), the EQ off
//! for now ended at the quit, what the tray's choices and the hotkeys do and say.

use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::Ordering;

use serde_json::json;
use studio::shell::{self, Keys};
use switcher::Endpoint;
use switcher::devices::ACTIVE;
use winsys::hotkey::{Hotkeys, Registrar, Which};

use crate::kit::{EQ, KEY, KEY2, Setup, headset, kit, kit_with, open, prepare, speakers};

#[test]
fn the_first_start_brings_eq_switcher_over_and_offline_is_kept() {
    let mut c = testkit::checks();
    let old = json!({ "profiles": { "p1": { "name": "EarPods", "file": "EarPods.txt" } }, "devices": {}, "hotkey": "", "onoff_hotkey": "" });
    let first = kit_with("first start", Setup { settings: None, linked: false, old: Some(old), ..Setup::default() });
    let names = |k: &crate::kit::Kit| -> Vec<String> {
        k.sw(|sw| sw.profiles().keys().filter_map(|id| sw.profile_name(id)).collect())
    };
    let brought = names(&first);
    let features = first.must("app_state", json!({}))["features"].clone();
    first.must("app_set_offline", json!({ "on": true }));
    let second = open(&first.folder, Setup { settings: None, linked: false, ..Setup::default() });
    let offline = second.studio.lists.net().offline();
    let kept = second.sw(|sw| sw.get("offline").cloned());
    c.check(
        "app: the first start brings EQ Switcher's profiles over; Offline is kept for the next start",
        brought == ["EarPods"]
            && offline
            && kept == Some(base::pyjson::Value::Bool(true))
            && names(&second) == ["EarPods"],
        &(&brought, offline, &kept),
    );
    // (the internet part of the app starts offline by itself: only the saved setting lets it go online)
    second.must("app_set_offline", json!({ "on": false }));
    let third = open(&first.folder, Setup { settings: None, linked: false, ..Setup::default() });
    let never_set = kit("start online").studio.lists.net().offline();
    c.check(
        "start: with Offline saved off, or never set, the app starts online",
        !third.studio.lists.net().offline()
            && third.must("app_state", json!({}))["offline"] == json!(false)
            && !never_set,
        &(third.studio.lists.net().offline(), never_set),
    );
    c.check(
        "features: a new install starts on Simple with the defaults for hidden features, and a selection there stays",
        features == json!({ "mode": "simple", "on": [], "defaults": true, "shown": [] })
            && second.must("app_state", json!({}))["features"]["mode"] == json!("simple"),
        &features,
    );
    c.done();
}

#[test]
fn each_start_writes_switcher_txt_again() {
    let mut c = testkit::checks();
    let k = kit("start switcher txt");
    let ids = k.profiles(&[("Daily", &[(KEY, "on")])], EQ);
    let file = k.conf.join("AutoEQ Studio").join("switcher.txt");
    base::files::write_atomic(&file, b"# changed by hand\r\n").unwrap();
    let again = open(&k.folder, Setup { settings: None, ..Setup::default() });
    let written = again.switcher_txt();
    c.check(
        "start: Equalizer APO's per-device file is written again as the settings say (it was changed)",
        written.contains("Include: profiles\\Daily.txt") && again.active(KEY).as_deref() == Some(ids[0].as_str()),
        &written,
    );
    // (settings that can't be read: every EQ would go off, so APO's file stays as it was)
    base::files::write_atomic(&file, b"# changed by hand\r\n").unwrap();
    base::files::write_atomic(&k.folder.join("data").join("settings.json"), b"{not json").unwrap();
    let broken = open(&k.folder, Setup { settings: None, ..Setup::default() });
    let said = broken.must("notices_take", json!({}));
    let twice = broken.must("notices_take", json!({}));
    let words = "Couldn't read settings.json. Backed it up as settings.json.bad in the data folder and created a new \
                 settings file. Your device EQs are unchanged, but profiles were reset: re-import them in Profiles from \
                 Equalizer APO's “AutoEQ Studio\\profiles” folder.";
    c.check(
        "start: settings that couldn't be read leave Equalizer APO's file as it was, and are said once",
        broken.switcher_txt() == "# changed by hand\r\n" && said == json!([words]) && twice == json!([]),
        &(broken.switcher_txt(), said, twice),
    );
    c.done();
}

#[test]
fn settings_another_program_holds() {
    let mut c = testkit::checks();
    let k = kit("start held");
    k.profiles(&[("Daily", &[(KEY, "on")])], EQ);
    let (settings, own) =
        (k.folder.join("data").join("settings.json"), k.conf.join("AutoEQ Studio").join("switcher.txt"));
    base::files::write_atomic(&own, b"# changed by hand\r\n").unwrap();
    let was = std::fs::read(&settings).unwrap();
    let held = base::files::open_exclusive(&settings).unwrap();
    let again = open(&k.folder, Setup { settings: None, ..Setup::default() });
    drop(held);
    let said = again.must("notices_take", json!({}));
    again.must("app_set_notify", json!({ "on": false }));
    let words = format!(
        "Couldn't read the settings file ([Errno 13] Permission denied: {}). Your device EQs are unchanged. Close any \
         app using this file and restart AutoEQ Studio.",
        switcher::py::repr(&settings.to_string_lossy())
    );
    c.check(
        "start: settings that another program holds are said once, and neither they nor Equalizer APO's file change",
        said == json!([words])
            && std::fs::read(&settings).unwrap() == was
            && again.switcher_txt() == "# changed by hand\r\n",
        &(&said, again.switcher_txt()),
    );
    c.done();
}

#[test]
fn start_with_windows_brought_up_to_date() {
    use winsys::autostart::{RUN_KEY, RUN_NAME, value};
    use winsys::registry::Hive::CurrentUser;
    let mut c = testkit::checks();
    let folder = testkit::session().folder("start autostart");
    prepare(&folder, &Setup::default());
    let program = folder.join("app").join("start.py").to_string_lossy().into_owned();
    // (this copy's value as an older version wrote it, then another copy's)
    let started = |was: &str| {
        let registry = Arc::new(winsys::registry::StandIn::new());
        registry.put_text(CurrentUser, RUN_KEY, RUN_NAME, was);
        open(&folder, Setup { registry: Some(registry.clone()), ..Setup::default() });
        value(&*registry)
    };
    let older = started(&format!("\"C:\\Python\\pythonw.exe\" \"{program}\" --tray"));
    let others = "\"D:\\Other\\runtime\\AutoEQ Studio.exe\" \"D:\\Other\\app\\start.py\" --tray";
    let kept = started(others);
    let exe = folder.join("runtime").join("AutoEQ Studio.exe");
    c.check(
        "start: this copy's Start with Windows entry is brought up to date, and another copy's is left alone",
        older == Some(winsys::autostart::command(&exe)) && kept.as_deref() == Some(others),
        &(&older, &kept),
    );
    c.done();
}

#[test]
fn the_poll_follows_the_devices_and_the_hotkeys() {
    let mut c = testkit::checks();
    let k = kit_with("poll", Setup { held: vec!["F13".to_owned()], ..Setup::default() });
    k.endpoints(vec![headset(), speakers()]);
    k.profiles(&[("Daily", &[(KEY, "on")]), ("Night", &[(KEY2, "on")])], EQ);
    k.endpoints(vec![headset()]);
    k.events.clear();
    k.devices.change(|e| e.push(speakers()));
    shell::poll(&k.studio);
    let plugged = k.events.of("switcher");
    c.check(
        "poll: a device plugged in is told to the page (devices) and to the tray",
        plugged.iter().any(|t| t["what"] == json!("devices") && t["playing_changed"] == json!(false)),
        &plugged,
    );
    k.devices.set_playing(Some("{6}"));
    shell::poll(&k.studio);
    let said = k.tray.said();
    c.check(
        "poll: another device that starts playing is said in the tray: its name and its EQ line",
        said == [("Speakers (Realtek)".to_owned(), "EQ: Night".to_owned())],
        &said,
    );
    // (each device starts playing, and a poll finds it: what the tray says then)
    // (an EQ on is always one of the device's profiles, switcher's settings.rs: no device has an EQ on and no profiles)
    let starts = |guid: &'static str| {
        let n = k.tray.said().len();
        k.devices.set_playing(Some(guid));
        shell::poll(&k.studio);
        k.tray.said()[n..].to_vec()
    };
    k.devices.change(|e| e.push(Endpoint::new("{7}", "TV", "NVIDIA", ACTIVE, true)));
    let no_profiles = starts("{7}");
    k.must("sw_set_active", json!({ "key": KEY }));
    let eq_off = starts("{5}");
    k.must("app_set_notify", json!({ "on": false }));
    let silent = starts("{6}");
    let playing = k.sw(|sw| sw.playing().0.map(str::to_owned));
    c.check(
        "poll: a device with no profiles that starts playing is not said, one with its EQ off is, and with notifications \
         off none is (SH-TR-14)",
        no_profiles.is_empty()
            && matches!(&eq_off[..], [(title, text)] if title == "Headset (EarPods)" && text.starts_with("EQ off"))
            && silent.is_empty()
            && playing.as_deref() == Some(KEY2),
        &(&no_profiles, &eq_off, &silent, &playing),
    );
    let note = k.must("app_state", json!({}))["hotkey_note"].clone();
    k.keys.held.lock().unwrap().clear();
    shell::poll(&k.studio);
    let freed = k.events.of("hotkey-note");
    c.check(
        "poll: a saved hotkey that another program held is taken once it is free, and its note goes",
        note.as_str().is_some_and(|n| n.starts_with("Windows rejected F13."))
            && k.keys.current(Which::Next) == "F13"
            && freed == [json!({ "which": "next", "note": "" })]
            && k.must("app_state", json!({}))["hotkey_note"] == json!(""),
        &(&note, &freed),
    );
    k.events.clear();
    base::files::append(&k.conf.join("config.txt"), b"# a line added by hand\r\n").unwrap();
    shell::poll(&k.studio);
    let apo = k.events.of("switcher");
    c.check(
        "poll: config.txt changed by another program is told to the page (apo)",
        apo.iter().any(|t| t["what"] == json!("apo")),
        &apo,
    );
    c.done();
}

/// A registrar that takes every key but those another program holds (by their Windows code).
struct Taken(Vec<u32>);

impl Registrar for Taken {
    fn register(&mut self, _id: i32, _mods: u32, vk: u32) -> Result<(), u32> {
        if self.0.contains(&vk) { Err(1409) } else { Ok(()) }
    }

    fn unregister(&mut self, _id: i32) {}
}

#[test]
fn a_new_hotkey_from_settings() {
    let mut c = testkit::checks();
    // (winsys's Hotkeys on a stand-in registrar; F15 held by another program)
    let keys: Arc<dyn Keys> = Arc::new(Mutex::new(Hotkeys::new(Taken(vec![0x7E]))));
    let k = kit_with("hotkey set", Setup { keys: Some(keys), ..Setup::default() });
    let new = k.must("app_set_hotkey", json!({ "which": "next", "text": "F16" }));
    let saved = k.sw(|sw| sw.get("hotkey").cloned());
    c.check(
        "settings: a new hotkey is registered and saved, with no note",
        new == json!({ "key": "F16", "note": "" }) && saved == Some(base::pyjson::Value::from("F16")),
        &(&new, saved),
    );
    let refused = k.must("app_set_hotkey", json!({ "which": "next", "text": "F15" }));
    let saved = k.sw(|sw| sw.get("hotkey").cloned());
    let note = "Windows rejected F15. Another app or hotkey may already use it. Try a different combination.";
    c.check(
        "settings: a hotkey Windows refuses keeps the one before, and its note says why",
        refused == json!({ "key": "F16", "note": note })
            && saved == Some(base::pyjson::Value::from("F16"))
            && k.must("app_state", json!({}))["hotkey_note"] == json!(note)
            && k.events.of("hotkey-note").last() == Some(&json!({ "which": "next", "note": note })),
        &(&refused, saved),
    );
    let none = k.must("app_set_hotkey", json!({ "which": "onoff", "text": "" }));
    c.check("settings: a hotkey cleared is none, saved so", none == json!({ "key": "", "note": "" }), &none);
    c.done();
}

#[test]
fn the_quit_ends_an_eq_off_for_now_and_lets_the_hotkeys_go() {
    let mut c = testkit::checks();
    let k = kit("quit");
    k.profiles(&[("Daily", &[(KEY, "on")])], EQ);
    k.sw(|sw| sw.compare_toggle(Some(KEY)).unwrap());
    let off = !k.switcher_txt().contains("Include: profiles\\Daily.txt");
    shell::quit(&k.studio);
    c.check(
        "quit: a device's EQ that is off to compare comes back on in APO's file, and both hotkeys are let go",
        off && k.switcher_txt().contains("Include: profiles\\Daily.txt") && k.keys.released.load(Ordering::SeqCst),
        &(off, k.switcher_txt()),
    );
    let answer = k.ask("app_restart", json!({}));
    c.check(
        "quit: the restart asks the app to start again",
        answer == Ok(json!(null)) && k.life.restarts.load(Ordering::SeqCst) == 1,
        &(&answer, k.life.restarts.load(Ordering::SeqCst)),
    );
    c.done();
}

#[test]
fn the_tray_and_the_hotkeys_switch_the_playing_device() {
    let mut c = testkit::checks();
    let k = kit("tray acts");
    let ids = k.profiles(&[("Daily", &[(KEY, "on")]), ("Night", &[(KEY, "list")])], EQ);
    shell::tray_choose(&k.studio, KEY, Some(&ids[1]));
    let night = (k.active(KEY), k.tray.said().pop());
    c.check(
        "tray: a profile chosen in the menu is set, and a notification says the new EQ",
        night == (Some(ids[1].clone()), Some(("Headset (EarPods)".to_owned(), "EQ: Night".to_owned()))),
        &night,
    );
    shell::tray_choose(&k.studio, KEY, Some("no such profile"));
    shell::tray_choose(&k.studio, "No device|here", None);
    c.check(
        "tray: a profile or device gone meanwhile is left alone",
        k.active(KEY).as_deref() == Some(ids[1].as_str()),
        &k.active(KEY),
    );
    shell::hotkey_next(&k.studio);
    let off = (k.active(KEY), k.tray.said().pop().map(|(_, t)| t));
    shell::hotkey_next(&k.studio);
    c.check(
        "hotkey: Next EQ goes through the device's profiles, then Off, then the first again, and says each",
        off.0.is_none()
            && off.1.as_deref().is_some_and(|t| t.starts_with("EQ off"))
            && k.active(KEY).as_deref() == Some(ids[0].as_str())
            && k.tray.said().pop().map(|(_, t)| t).as_deref() == Some("EQ: Daily"),
        &(off, k.tray.said()),
    );
    shell::hotkey_onoff(&k.studio);
    let said = k.tray.said().pop().map(|(_, t)| t).unwrap_or_default();
    let bar = k.must("app_state", json!({}))["compare"].clone();
    c.check(
        "hotkey: EQ off and on, to compare says what it did, and the window's compare bar shows it",
        said.starts_with("EQ off to compare")
            && said.contains("Press F14 to turn back on.")
            && bar["title"] == json!("EQ off, to compare")
            && bar["words"]
                .as_str()
                .is_some_and(|w| w.starts_with("Headset (EarPods): ") && w.ends_with("Press F14 to turn EQ back on.")),
        &(&said, &bar),
    );
    k.must("sw_compare_toggle", json!({}));
    c.check(
        "compare bar: Enable it again turns the EQ back on",
        k.must("app_state", json!({}))["compare"].is_null()
            && k.switcher_txt().contains("Include: profiles\\Daily.txt"),
        &k.switcher_txt(),
    );
    k.must("app_set_notify", json!({ "on": false }));
    let n = k.tray.said().len();
    shell::hotkey_next(&k.studio);
    let silent = k.tray.said().len() == n;
    // (a device with no profiles: always said, also with notifications off)
    k.endpoints(vec![headset(), speakers()]);
    k.devices.set_playing(Some("{6}"));
    k.sw(|sw| sw.refresh(true).unwrap());
    shell::hotkey_next(&k.studio);
    shell::hotkey_onoff(&k.studio);
    let told: Vec<String> = k.tray.said()[n..].iter().map(|(_, t)| t.clone()).collect();
    c.check(
        "hotkey: with notifications off nothing is said, but a device with no profiles always says how to add one",
        silent && told == ["No profiles for this device. Open Devices to add one."; 2],
        &(silent, &told),
    );
    k.must("app_set_notify", json!({ "on": true }));
    k.devices.set_playing(None);
    k.sw(|sw| sw.refresh(true).unwrap());
    let state = || (k.sw(|sw| sw.playing().0.map(str::to_owned)), k.active(KEY), k.switcher_txt(), k.tray.said().len());
    let before = state();
    shell::hotkey_next(&k.studio);
    shell::hotkey_onoff(&k.studio);
    c.check(
        "hotkey: with no device playing, neither hotkey changes or says anything (SH-HK-02)",
        before.0.is_none() && state() == before,
        &(&before, state()),
    );
    c.done();
}

#[test]
fn what_a_real_pc_gives_the_shell() {
    let mut c = testkit::checks();
    let session = testkit::session();
    let places = session.places();
    let k = kit("real pc");
    let world = shell::ShellWorld::on_this_pc(
        &places,
        &session.system(),
        "2.0.0",
        std::path::Path::new("AutoEQ Studio.exe"),
        k.keys.clone(),
        k.tray.clone(),
        k.life.clone(),
    );
    c.check(
        "start: on a PC the shell gets Equalizer APO's folders the places name (here the stand-in folder)",
        world.apo.config.as_deref() == Some(session.apo_config.as_path()),
        &world.apo,
    );
    c.done();
}

#[test]
fn odd_arguments_are_answered_in_plain_words() {
    let mut c = testkit::checks();
    let k = kit("odd arguments");
    let odd =
        [json!(null), json!([1, 2]), json!("x"), json!({ "key": 5, "id": [], "path": {}, "on": "yes", "filters": 3 })];
    let mut wrong = Vec::new();
    for command in shell::CALLED {
        for args in &odd {
            match shell::call(&k.studio, command, args.clone()) {
                Err(studio::contract::CmdError::Internal { words }) => wrong.push((*command, args.clone(), words)),
                Err(e) if e.to_string().is_empty() => wrong.push((*command, args.clone(), String::new())),
                _ => {}
            }
        }
    }
    c.check(
        "requests: every command of the shell answers odd arguments with its answer or plain words, never a fault",
        wrong.is_empty(),
        &wrong,
    );
    c.done();
}
