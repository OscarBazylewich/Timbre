//! Devices' commands (ui\devices_screen.py's reads and acts): the list's order and words, the chosen device's card,
//! an EQ chosen, Remove and its Undo, a profile taken off and back in its place, "does the EQ apply?" asked of a
//! stand-in Benchmark and kept until something changes.

use std::sync::atomic::Ordering;

use serde_json::json;
use studio::shell;
use switcher::Endpoint;
use switcher::devices::ACTIVE;
use winsys::programs::{Asked, Ran};

use crate::kit::{EQ, KEY, KEY2, Setup, away, headset, kit, kit_with, speakers, until, write};

#[test]
fn the_list_and_the_card() {
    let mut c = testkit::checks();
    let k = kit("devices list");
    k.endpoints(vec![
        headset(),
        away("{6}", "Speakers", "Realtek"),
        Endpoint::new("{7}", "TV", "NVIDIA", ACTIVE, false),
    ]);
    let ids = k.profiles(&[("EQ 10", &[(KEY, "on")]), ("EQ 2", &[(KEY, "list")]), ("Night", &[(KEY2, "on")])], EQ);
    let v = k.must("sw_devices", json!({}));
    let rows: Vec<(String, String, String)> = v["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| {
            let t = |k: &str| r[k].as_str().unwrap().to_owned();
            (t("name"), format!("{} · {}", t("state"), t("eq")), t("dot"))
        })
        .collect();
    let want = |n: &str, line: &str, dot: &str| (n.to_owned(), line.to_owned(), dot.to_owned());
    c.check(
        "devices: the list has the devices Windows lists, connected ones first, then A to Z, each with where it is and \
         its EQ",
        rows == [
            want("Headset (EarPods)", "Active · EQ: EQ 10", "playing"),
            want("TV (NVIDIA)", "Connected · EQ off", "connected"),
            want("Speakers (Realtek)", "Not connected · EQ: Night", "away"),
        ],
        &rows,
    );
    c.check(
        "devices: the playing device is chosen when the window opens; a chosen device gone gives the first row",
        v["chosen"] == json!(KEY)
            && k.must("sw_devices", json!({ "key": KEY2 }))["chosen"] == json!(KEY2)
            && k.must("sw_devices", json!({ "key": "Gone|now" }))["chosen"] == json!(KEY),
        &v["chosen"],
    );
    let card = &v["card"];
    let add: Vec<&str> = card["add"].as_array().unwrap().iter().map(|p| p["name"].as_str().unwrap()).collect();
    let lines: Vec<(&str, bool)> = card["profiles"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| (p["line"].as_str().unwrap(), p["on"].as_bool().unwrap()))
        .collect();
    c.check(
        "devices: the card has the device's profiles in their order with their EQ in words, the ones to add A to Z, and \
         how to switch them",
        card["state"] == json!("Active")
            && lines == [("1 filter, pre-amp -3 dB", true), ("1 filter, pre-amp -3 dB", false)]
            && add == ["Night"]
            && card["off"] == json!(false)
            && card["last_line"] == json!("Switch profiles in the tray menu or with F13 while active. F14: EQ off/on."),
        card,
    );
    let tv = k.must("sw_devices", json!({ "key": "TV|NVIDIA" }))["card"].clone();
    let gone = {
        k.endpoints(vec![headset(), Endpoint::new("{7}", "TV", "NVIDIA", ACTIVE, false)]);
        k.must("sw_devices", json!({ "key": KEY2 }))["card"]["state"].clone()
    };
    c.check(
        "devices: a device Windows lists without Equalizer APO says so on its card, and one Windows no longer lists \
         says that",
        tv["no_apo"]
            == json!(
                "Equalizer APO isn't installed on this device, so EQ won't apply. Enable it in APO Configurator, \
                      then restart Windows."
            )
            && gone == json!("Not connected (not in Windows device list)"),
        &(&tv, &gone),
    );
    k.must("sw_set_active", json!({ "key": KEY, "profile": ids[1] }));
    k.must("sw_set_active", json!({ "key": KEY }));
    let off = k.must("sw_devices", json!({ "key": KEY }))["card"].clone();
    c.check(
        "devices: Off is chosen, and with Match loudness when EQ is off its note says the pre-amp that plays",
        k.active(KEY).is_none()
            && off["off"] == json!(true)
            && off["off_note"]
                .as_str()
                .is_some_and(|n| n.starts_with("Pre-amp -") && n.ends_with("dB, for the same loudness as “EQ 2”")),
        &off,
    );
    c.done();
}

#[test]
fn disable_it_switches_the_eq_off_for_now() {
    let mut c = testkit::checks();
    let k = kit("devices off for now");
    let ids = k.profiles(&[("Daily", &[(KEY, "on")]), ("Night", &[(KEY, "list")])], EQ);
    let plays = || k.switcher_txt().contains("Include: profiles\\Daily.txt");
    let bar = || k.must("app_state", json!({}))["compare"]["title"].clone();
    k.must("sw_compare_off", json!({ "key": KEY }));
    let off = (plays(), bar(), k.active(KEY));
    k.must("sw_compare_off", json!({ "key": KEY }));
    let twice = (plays(), bar());
    k.must("sw_compare_toggle", json!({}));
    let again = (plays(), bar());
    c.check(
        "listen: Disable it switches the device's EQ off for now: the window's bar says so, the EQ stays the one saved, \
         a second click changes nothing, and Enable it again puts it back",
        off == (false, json!("EQ off, to compare"), Some(ids[0].clone()))
            && twice == (false, json!("EQ off, to compare"))
            && again == (true, json!(null)),
        &(off, twice, again),
    );
    k.must("sw_set_active", json!({ "key": KEY }));
    k.must("sw_compare_off", json!({ "key": KEY }));
    k.must("sw_compare_off", json!({ "key": "Gone|now" }));
    c.check(
        "listen: Disable it for a device whose EQ is off (Off chosen in the tray just before) or that is gone switches \
         no EQ on",
        k.active(KEY).is_none() && bar().is_null() && !plays(),
        &(k.active(KEY), bar()),
    );
    c.done();
}

#[test]
fn an_eq_that_cant_play_says_so_in_the_list() {
    let mut c = testkit::checks();
    let k = kit("devices blocked");
    let tv = || Endpoint::new("{7}", "TV", "NVIDIA", ACTIVE, false);
    k.endpoints(vec![headset(), tv(), away("{6}", "Speakers", "Realtek")]);
    k.profiles(&[("Night", &[(KEY, "on"), ("TV|NVIDIA", "on"), (KEY2, "on")])], EQ);
    let rows = || -> Vec<(String, String)> {
        let v = k.must("sw_devices", json!({}));
        let t = |r: &serde_json::Value, key: &str| r[key].as_str().unwrap().to_owned();
        v["rows"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| (format!("{} · {}", t(r, "state"), t(r, "eq")), t(r, "dot")))
            .collect()
    };
    let want = |rows: &[(&str, &str)]| rows.iter().map(|(a, b)| ((*a).to_owned(), (*b).to_owned())).collect::<Vec<_>>();
    let linked = rows();
    let told = k.tray.changes.load(Ordering::SeqCst);
    let config = k.conf.join("config.txt");
    let was = std::fs::read(&config).unwrap();
    write(&config, b"# another program took the line out\r\n");
    shell::poll(&k.studio);
    let tray_told = k.tray.changes.load(Ordering::SeqCst) > told;
    let unlinked = rows();
    k.must("sw_set_active", json!({ "key": "TV|NVIDIA" }));
    k.sw(|sw| sw.compare_toggle(Some(KEY)).map(|_| ())).unwrap();
    let off = rows();
    write(&config, &was);
    c.check(
        "devices: a connected device whose EQ can't play (no Equalizer APO on it, or config.txt doesn't include the \
         app) says “EQ not playing” with a dot of its own; one that isn't connected, or has its EQ off, as before; the \
         tray is told when config.txt changes",
        linked
            == want(&[
                ("Active · EQ: Night", "playing"),
                ("Connected · EQ not playing", "blocked"),
                ("Not connected · EQ: Night", "away"),
            ])
            && unlinked
                == want(&[
                    ("Active · EQ not playing", "blocked"),
                    ("Connected · EQ not playing", "blocked"),
                    ("Not connected · EQ: Night", "away"),
                ])
            && off
                == want(&[
                    ("Active · Compare: EQ off", "playing"),
                    ("Connected · EQ off", "connected"),
                    ("Not connected · EQ: Night", "away"),
                ])
            && tray_told,
        &(linked, unlinked, off, tray_told),
    );
    c.done();
}

#[test]
fn a_device_removed_and_put_back() {
    let mut c = testkit::checks();
    let k = kit("devices remove");
    k.endpoints(vec![headset(), away("{6}", "Speakers", "Realtek")]);
    let ids = k.profiles(&[("Night", &[(KEY2, "on")])], EQ);
    k.must("sw_rename_device", json!({ "key": KEY2, "name": "Desk speakers" }));
    let refused = k.must("sw_remove_device", json!({ "key": KEY }));
    c.check(
        "devices: Remove on a connected device removes nothing and says to disconnect it first",
        refused["refused"] == json!("Disconnect this device before removing it") && refused["undo"].is_null(),
        &refused,
    );
    let removed = k.must("sw_remove_device", json!({ "key": KEY2 }));
    let rows = k.must("sw_devices", json!({}))["rows"].as_array().unwrap().len();
    c.check(
        "devices: Remove takes a device that isn't connected off the list, its profiles kept, with Undo",
        removed["words"] == json!("Removed “Desk speakers” from Devices. It will reappear when reconnected.")
            && rows == 1
            && k.sw(|sw| sw.profiles().contains_key(&ids[0])),
        &removed,
    );
    let undone = k.must("sw_restore_device", json!({ "undo": removed["undo"] }));
    let back = k.sw(|sw| sw.device_record(KEY2));
    c.check(
        "devices: Undo of Remove puts the device back with its profiles, the one on and your name",
        undone.is_null()
            && back.as_ref().is_some_and(|r| {
                r.nickname.as_deref() == Some("Desk speakers") && r.active.as_deref() == Some(ids[0].as_str())
            }),
        &back,
    );
    let removed = k.must("sw_remove_device", json!({ "key": KEY2 }));
    k.endpoints(vec![headset(), speakers()]);
    let late = k.must("sw_restore_device", json!({ "undo": removed["undo"] }));
    c.check(
        "devices: Undo after the device was connected again changes nothing and says so",
        late == json!("Can't undo: “Desk speakers” was reconnected"),
        &late,
    );
    c.done();
}

#[test]
fn a_profile_taken_off_a_device_and_back() {
    let mut c = testkit::checks();
    let k = kit("devices take off");
    let ids = k.profiles(&[("One", &[(KEY, "list")]), ("Two", &[(KEY, "on")]), ("Three", &[(KEY, "list")])], EQ);
    let order = k.sw(|sw| sw.device_record(KEY)).unwrap().profiles;
    let off = k.must("sw_remove_from_device", json!({ "key": KEY, "id": ids[1] }));
    let after = k.sw(|sw| sw.device_record(KEY)).unwrap();
    c.check(
        "devices: a profile's ✕ takes it off the device (it stays in Profiles), with Undo",
        off["words"] == json!("Removed “Two” from Headset (EarPods)")
            && after.profiles == order.iter().filter(|p| **p != ids[1]).cloned().collect::<Vec<_>>()
            && after.active.is_none(),
        &(&off, &after),
    );
    let again = k.must("sw_remove_from_device", json!({ "key": KEY, "id": ids[1] }));
    let back = k.must("sw_add_to_device", off["undo"].clone());
    let rec = k.sw(|sw| sw.device_record(KEY)).unwrap();
    c.check(
        "devices: Undo puts the profile back in its place, on as it was; a second click does nothing",
        again.is_null() && back.is_null() && rec.profiles == order && rec.active.as_deref() == Some(ids[1].as_str()),
        &rec,
    );
    let off = k.must("sw_remove_from_device", json!({ "key": KEY, "id": ids[1] }));
    k.must("sw_delete_profile", json!({ "id": ids[1] }));
    let late = k.must("sw_add_to_device", off["undo"].clone());
    c.check(
        "devices: Undo of a profile deleted meanwhile says so",
        late == json!("Can't undo: “Two” was deleted from Profiles"),
        &late,
    );
    c.done();
}

/// A device whose id Windows would give, and Benchmark's stand-in in APO's install folder.
fn checkable() -> crate::kit::Kit {
    let guid = "{d3bfcd09-14ce-41c7-b4f5-e83278716021}";
    let k = kit_with(
        "devices check",
        Setup {
            endpoints: vec![Endpoint::new(guid, "Headset", "EarPods", ACTIVE, true)],
            playing: Some(guid),
            ..Setup::default()
        },
    );
    write(&k.install.join("Benchmark.exe"), b"stand-in");
    k
}

#[test]
fn whether_the_eq_applies_is_asked_once_until_something_changes() {
    let mut c = testkit::checks();
    let k = checkable();
    let ids = k.profiles(&[("Daily", &[(KEY, "on")])], EQ);
    let own = k.conf.join("AutoEQ Studio");
    let out = format!(
        "Loading configuration from {}\r\nLoading configuration from {}\r\nMatching pattern \"Headset\" with device\r\nLoading configuration from {}\r\n",
        k.conf.join("config.txt").display(),
        own.join("switcher.txt").display(),
        own.join("profiles").join("Daily.txt").display(),
    );
    k.shell.answer(move |asked| match asked {
        Asked::RunHidden { .. } => Ok(Ran::Done { code: Some(0), out: out.clone().into_bytes(), err: Vec::new() }),
        _ => Ok(Ran::Done { code: Some(0), out: Vec::new(), err: Vec::new() }),
    });
    let asked = |k: &crate::kit::Kit| k.shell.asked().iter().filter(|a| matches!(a, Asked::RunHidden { .. })).count();
    let line = k.must("sw_check", json!({ "key": KEY }));
    c.check(
        "devices: the line says Equalizer APO uses the EQ, its whole answer in the tooltip",
        line["words"] == json!("✓ APO is using “Daily”")
            && line["look"] == json!("good")
            && line["answer"].as_str().is_some_and(|a| a.contains("“Daily”")),
        &line,
    );
    k.must("sw_check", json!({ "key": KEY }));
    let kept = asked(&k);
    k.must("sw_check", json!({ "key": KEY, "force": true }));
    let forced = asked(&k);
    k.must("sw_set_active", json!({ "key": KEY }));
    let off = k.must("sw_check", json!({ "key": KEY }));
    c.check(
        "devices: the answer is kept while nothing it depends on changed; Check again asks now, and a change of the EQ \
         asks again by itself",
        kept == 1 && forced == 2 && asked(&k) == 3 && off["words"] == json!("✓ EQ is off for this device"),
        &(kept, forced, asked(&k), &off),
    );
    k.must("sw_set_active", json!({ "key": KEY, "profile": ids[0] }));
    k.shell.answer(|_| Err(std::io::Error::from_raw_os_error(5)));
    let failed = k.must("sw_check", json!({ "key": KEY }));
    c.check(
        "devices: Equalizer APO that can't be asked says so in gray",
        failed["look"] == json!("muted")
            && failed["words"].as_str().is_some_and(|w| w.starts_with("Couldn't read Equalizer APO status")),
        &failed,
    );
    k.endpoints(Vec::new());
    let gone = k.must("sw_check", json!({ "key": KEY }));
    let forced = k.ask("sw_check", json!({ "key": KEY, "force": true }));
    c.check(
        "devices: a device Windows doesn't list isn't asked: its line says to connect it, and Check again says why",
        gone["words"] == json!("Not connected: connect this device to check its EQ")
            && forced == Err("Device not found in Windows. Connect it first.".to_owned()),
        &(&gone, &forced),
    );
    c.done();
}

#[test]
fn each_device_is_asked_on_its_own() {
    let mut c = testkit::checks();
    let id = |n: u8| format!("{{d3bfcd09-14ce-41c7-b4f5-e8327871602{n}}}");
    let names = [("Headset", "EarPods"), ("Speakers", "Realtek"), ("TV", "NVIDIA")];
    let endpoints = names.iter().zip(1..).map(|((n, conn), i)| Endpoint::new(&id(i), n, conn, ACTIVE, true)).collect();
    let k = kit_with("devices check apart", Setup { endpoints, playing: None, ..Setup::default() });
    write(&k.install.join("Benchmark.exe"), b"stand-in");
    k.must("sw_check", json!({ "key": KEY }));
    // (Benchmark for Speakers answers when `go` is sent)
    let (go, wait) = std::sync::mpsc::channel::<()>();
    let (wait, slow) = (std::sync::Mutex::new(wait), id(2));
    k.shell.answer(move |asked| {
        if matches!(asked, Asked::RunHidden { args, .. } if args.contains(&slow)) {
            let _ = wait.lock().unwrap().recv_timeout(testkit::seconds(20.0));
        }
        Ok(Ran::Done { code: Some(0), out: Vec::new(), err: Vec::new() })
    });
    let asked = |k: &crate::kit::Kit| k.shell.asked().iter().filter(|a| matches!(a, Asked::RunHidden { .. })).count();
    let (kept, apart, unplugged, speakers) = std::thread::scope(|t| {
        let speakers = t.spawn(|| k.ask("sw_check", json!({ "key": KEY2 })));
        until(5.0, || asked(&k) == 2);
        // (an answer that comes while Speakers is still asked about, or none)
        let at_once = |key: &'static str| {
            let (told, answer) = std::sync::mpsc::channel();
            let k = &k;
            t.spawn(move || told.send(k.ask("sw_check", json!({ "key": key }))));
            answer.recv_timeout(testkit::seconds(3.0))
        };
        let kept = at_once(KEY);
        t.spawn(|| k.ask("sw_check", json!({ "key": "TV|NVIDIA" })));
        let apart = until(3.0, || asked(&k) == 3);
        k.endpoints(vec![Endpoint::new(&id(1), "Headset", "EarPods", ACTIVE, true)]);
        let unplugged = at_once(KEY2);
        go.send(()).unwrap();
        (kept, apart, unplugged, speakers.join().unwrap())
    });
    let not_connected = json!("Not connected: connect this device to check its EQ");
    c.check(
        "devices: while Equalizer APO is asked about one device, another's kept answer shows at once, and a third is \
         asked on its own",
        kept.as_ref().is_ok_and(Result::is_ok) && apart && asked(&k) == 3,
        &(&kept, apart, asked(&k)),
    );
    c.check(
        "devices: a device unplugged while Equalizer APO is asked about it says so at once, and its late answer isn't \
         shown",
        unplugged.as_ref().is_ok_and(|a| a.as_ref().is_ok_and(|l| l["words"] == not_connected))
            && speakers.as_ref().is_ok_and(|l| l["words"] == not_connected),
        &(&unplugged, &speakers),
    );
    c.done();
}

#[test]
fn the_words_of_a_device_and_its_profiles() {
    let mut c = testkit::checks();
    let k = kit_with(
        "devices words",
        Setup { settings: Some(json!({ "hotkey": "", "onoff_hotkey": "" })), ..Setup::default() },
    );
    let ids = k.profiles(&[("Daily", &[(KEY, "on")]), ("Spare", &[])], EQ);
    k.must("sw_rename_device", json!({ "key": KEY, "name": "My headset" }));
    let v = k.must("sw_devices", json!({}));
    c.check(
        "devices: a device you renamed says Windows' name on its card and in its row's tooltip",
        v["rows"][0]["name"] == json!("My headset")
            && v["rows"][0]["tip"] == json!("My headset\nActive · EQ: Daily\nWindows name: Headset (EarPods)")
            && v["card"]["state"] == json!("Active · Windows name: Headset (EarPods)"),
        &(&v["rows"][0], &v["card"]["state"]),
    );
    c.check(
        "devices: with no hotkeys the card's last line names the tray menu only",
        v["card"]["last_line"] == json!("Switch profiles in the tray menu."),
        &v["card"]["last_line"],
    );
    for id in &ids {
        base::files::remove_file(&k.file(id)).unwrap();
    }
    let line = k.must("sw_devices", json!({}))["card"]["profiles"][0]["line"].clone();
    let rows = k.must("sw_profiles", json!({}));
    c.check(
        "devices: a profile whose file is gone from Equalizer APO's folder says so, on the card and in Profiles, where \
         one that no device has shows a dash",
        line == json!("1 filter, pre-amp -3 dB  (missing from APO folder)")
            && rows[0]["eq"] == json!("1 filter, pre-amp -3 dB  (file missing)")
            && rows[0]["used_by"] == json!("My headset")
            && rows[1]["used_by"] == json!("–"),
        &(&line, &rows),
    );
    // (the EQ of each profile in words: on the card, and in Profiles)
    let words = |text: &str| {
        k.profiles(&[("Curve", &[(KEY, "on")])], text);
        let line = k.must("sw_devices", json!({}))["card"]["profiles"][0]["line"].clone();
        (line, k.must("sw_profiles", json!({}))[0]["eq"].clone())
    };
    let graphic = words("Preamp: -2.5 dB\nGraphicEQ: 20 0; 1000 -3; 20000 0\n");
    let two =
        words("Preamp: -4 dB\nFilter 1: ON PK Fc 100 Hz Gain 3 dB Q 1\nFilter 2: ON PK Fc 1000 Hz Gain 4 dB Q 1\n");
    let both = |w: &str| (json!(w), json!(w));
    c.check(
        "devices: a graphic profile's EQ in words is “GraphicEQ” and its pre-amp, and one of more filters has their number, \
         on the card and in Profiles (SH-DV-15, SH-WP-12)",
        graphic == both("GraphicEQ, pre-amp -2.5 dB") && two == both("2 filters, pre-amp -4 dB"),
        &(&graphic, &two),
    );
    c.done();
}

#[test]
fn how_off_plays() {
    let mut c = testkit::checks();
    let k = kit("devices off note");
    let note = |text: &str| {
        k.profiles(&[("Mine", &[(KEY, "on")])], text);
        k.must("sw_set_active", json!({ "key": KEY }));
        k.must("sw_devices", json!({ "key": KEY }))["card"]["off_note"].clone()
    };
    // (Copy: a line whose sound can't be measured; the second EQ plays louder than none)
    let approximate = note("Preamp: -6 dB\nFilter 1: ON PK Fc 1000 Hz Gain 3 dB Q 1\nCopy: L=R\n");
    let louder = note("Preamp: 0 dB\nFilter 1: ON PK Fc 1000 Hz Gain 9 dB Q 0.5\n");
    c.check(
        "devices: under Off, the pre-amp for the same loudness says when it is approximate, and an EQ louder than none \
         that its level isn't matched",
        approximate
            .as_str()
            .is_some_and(|n| n.starts_with("Pre-amp -") && n.ends_with("same loudness as “Mine” (approximate)"))
            && louder == json!("Level match skipped to avoid clipping"),
        &(&approximate, &louder),
    );
    c.done();
}
