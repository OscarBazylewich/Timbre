//! Devices' commands (ui\devices_screen.py's reads and acts): the list's order and words, the chosen device's card,
//! an EQ chosen, Remove and its Undo, a profile taken off and back in its place, "does the EQ apply?" asked of a
//! stand-in Benchmark and kept until something changes.

use serde_json::json;
use switcher::Endpoint;
use switcher::devices::ACTIVE;
use winsys::programs::{Asked, Ran};

use crate::kit::{EQ, KEY, KEY2, Setup, away, headset, kit, kit_with, speakers, write};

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
        off["words"] == json!("Removed “Two” from this device")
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
