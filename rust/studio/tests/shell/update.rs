//! Use on device and Update a profile (tests\eq_screen\test_use_on_device.py's and test_update_a_profile.py's
//! back-end checks): the menu's rows and their order, the words of the message and the tooltips, the profile's file
//! byte for byte, Undo. Cutting long names to the menu's room, "&" in Windows' menus and the bubble's look are the
//! page's (W7).

use serde_json::{Value as J, json};

use crate::kit::{EQ, KEY, KEY2, Kit, Setup, away, headset, kit, kit_with, peak, speakers};
use switcher::Endpoint;
use switcher::devices::ACTIVE;

const NOT_LINKED: &str = "Equalizer APO isn't linked to AutoEQ Studio. Click Add AutoEQ Studio to APO in Devices.";

fn menu(k: &Kit) -> J {
    k.must("eq_use_menu", json!({ "shown": "run 1:1#1" }))
}

/// The menu's rows as the Python test read them ("<words>\t<where>", the submenus by their titles).
fn rows(m: &J) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(own) = m["own"].as_object() {
        out.push(format!("{}\t{}", own["text"].as_str().unwrap(), own["place"].as_str().unwrap()));
    }
    for d in m["devices"].as_array().unwrap() {
        out.push(format!("{}\t{}", d["name"].as_str().unwrap(), d["place"].as_str().unwrap()));
    }
    if !m["other_devices"].as_array().unwrap().is_empty() {
        out.push("Other devices".to_owned());
    }
    if m["no_devices"] == json!(true) {
        out.push("No playback devices".to_owned());
    }
    if !sub(m).is_empty() {
        out.push("Update a profile".to_owned());
    }
    out
}

fn row_words(r: &J) -> String {
    format!("{}\t{}", r["text"].as_str().unwrap(), r["place"].as_str().unwrap())
}

/// Update a profile's rows.
fn sub(m: &J) -> Vec<String> {
    let on = m["update_on"].as_array().unwrap().iter();
    on.chain(m["update_others"].as_array().unwrap().iter()).map(row_words).collect()
}

fn others(m: &J) -> Vec<String> {
    m["other_devices"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| format!("{}\t{}", d["name"].as_str().unwrap(), d["place"].as_str().unwrap()))
        .collect()
}

/// The Update row of this profile.
fn update_row<'a>(m: &'a J, name: &str) -> &'a J {
    m["update_on"]
        .as_array()
        .unwrap()
        .iter()
        .chain(m["update_others"].as_array().unwrap())
        .find(|r| r["name"] == json!(name))
        .unwrap_or_else(|| panic!("no Update row of {name}: {m}"))
}

/// Update a profile with the result shown (the File name "Best fit 4"), and its answer.
fn update(k: &Kit, pid: &str) -> Result<J, String> {
    k.ask(
        "eq_update_profile",
        json!({ "id": pid, "filters": peak(1000.0, 4.5), "name": "Best fit 4", "shown": "run 1:1#1" }),
    )
}

fn words_of(a: &J) -> String {
    a["words"].as_str().unwrap_or("").to_owned()
}

fn profile_record(k: &Kit, pid: &str) -> J {
    k.sw(|sw| serde_json::to_value(sw.profiles().get(pid).cloned()).unwrap())
}

// ---------------------------------------------------------------- Use on device

#[test]
fn use_on_device() {
    let mut c = testkit::checks();
    let k = kit("use on device");
    let used = k.must("eq_use_on_device", json!({ "device": KEY, "filters": peak(1000.0, 4.5), "preamp": -4.5, "name": "UI check", "shown": "history 1" }));
    let pid = used["id"].as_str().unwrap();
    let name = k.sw(|sw| sw.profile_name(pid));
    c.check(
        "ui: Use on device makes the result the device's profile, switched on, in APO's file",
        k.active(KEY).as_deref() == Some(pid)
            && name.as_deref() == Some("UI check")
            && k.switcher_txt().contains("Include: profiles\\UI check.txt")
            && words_of(&used) == "“UI check” is now the EQ for Headset (EarPods).",
        &used,
    );
    let text = k.eq("eq_copy", json!({ "filters": peak(1000.0, 4.5), "preamp": -4.5 })).unwrap()["apo"].clone();
    let raw = k.raw(pid);
    c.check(
        "ui: Use on device writes the profile's file byte for byte as Equalizer APO text (CRLF, not CR CR LF)",
        text.as_str().is_some_and(|t| raw == t.as_bytes()) && !raw.windows(3).any(|w| w == b"\r\r\n"),
        &(String::from_utf8_lossy(&raw), &text),
    );
    let long = format!("Sennheiser HD 600 {} Mk.II", "x".repeat(60));
    let used = k.must("eq_use_on_device", json!({ "device": KEY, "filters": peak(1000.0, 2.0), "name": long }));
    let file = k.sw(|sw| sw.profile(used["id"].as_str().unwrap()).map(|p| p.file));
    let first80: String = long.chars().take(80).collect();
    c.check(
        "ui: a profile's file from a long name with a period is the name's first 80 characters and .txt",
        file.as_deref() == Some(format!("{first80}.txt").as_str()),
        &file,
    );
    c.done();
}

#[test]
fn use_on_device_says_when_apo_is_not_linked() {
    let mut c = testkit::checks();
    let k = kit_with("use not linked", Setup { linked: false, ..Setup::default() });
    let used = k.must(
        "eq_use_on_device",
        json!({ "device": KEY, "filters": peak(1000.0, 4.5), "name": "UI check, not linked" }),
    );
    c.check(
        "ui: Use on device with Equalizer APO not linked to the app says so, and where to click, and doesn't \
         call the EQ active",
        words_of(&used)
            == "Added to Headset (EarPods), but Equalizer APO isn't linked. Click Add AutoEQ Studio to APO in Devices.",
        &used,
    );
    c.done();
}

#[test]
fn use_on_a_device_without_equalizer_apo() {
    let mut c = testkit::checks();
    let k = kit("use no apo");
    k.endpoints(vec![headset(), Endpoint::new("{7}", "TV", "NVIDIA", ACTIVE, false)]);
    let used = k
        .must("eq_use_on_device", json!({ "device": "TV|NVIDIA", "filters": peak(1000.0, 4.5), "name": "For the TV" }));
    c.check(
        "use on device: a device without Equalizer APO gets the EQ, and the message says that APO isn't installed \
         on it, and doesn't call the EQ active",
        words_of(&used) == "Added to TV (NVIDIA), but Equalizer APO isn't installed on it (see Devices)."
            && k.active("TV|NVIDIA").as_deref() == used["id"].as_str(),
        &used,
    );
    c.done();
}

// ---------------------------------------------------------------- the menu

#[test]
fn the_menu_with_and_without_profiles() {
    let mut c = testkit::checks();
    let k = kit("update menu");
    let none = menu(&k);
    let rs = rows(&none);
    c.check(
        "update a profile: with no profiles the menu has no Update rows and no empty submenu",
        rs.first().is_some_and(|r| r.starts_with("Headset (EarPods)")) && !rs.iter().any(|r| r.starts_with("Update")),
        &rs,
    );
    let ids = k.profiles(&[("Daily", &[(KEY, "on")]), ("Beta", &[(KEY, "list")]), ("alpha & co", &[])], EQ);
    let m = menu(&k);
    c.check(
        "update a profile: the menu keeps the device rows first (one click), then Update a profile; it has no row \
         Update “…” for the profile that is on",
        rows(&m) == ["Headset (EarPods)\tactive", "Update a profile"],
        &rows(&m),
    );
    c.check(
        "update a profile: the submenu lists the profile that is on first, then a separator, then the others A to \
         Z, each with the devices where it is on, or “off”; a name with & shows as it is",
        sub(&m) == ["Daily\ton Headset (EarPods)", "alpha & co\toff", "Beta\toff"]
            && m["update_on"].as_array().unwrap().len() == 1
            && m["update_on"]
                .as_array()
                .unwrap()
                .iter()
                .chain(m["update_others"].as_array().unwrap())
                .all(|r| r["enabled"] == json!(true)),
        &sub(&m),
    );
    let line = k.sw(|sw| studio::devices::profile_line(&sw.profile(&ids[0]).unwrap(), true));
    let (daily, beta) = (update_row(&m, "Daily"), update_row(&m, "Beta"));
    c.check(
        "update a profile: each update row's tooltip says which devices use the EQ immediately and the profile's EQ \
         at this time (no “it” or “its” that can be the EQ or the device)",
        daily["tip"]
            == json!(format!(
                "Updates this profile with this EQ. Headset (EarPods) uses the new EQ immediately. Current: {line}."
            ))
            && beta["tip"].as_str().unwrap().contains("Not on any device"),
        &(&daily["tip"], &beta["tip"]),
    );
    let calc_first = k.must("eq_use_menu", json!({}));
    c.check(
        "use on device: with no EQ shown the menu says “Calculate first” (off)",
        calc_first["note"] == json!("Calculate first") && calc_first["devices"] == json!([]),
        &calc_first,
    );
    c.done();
}

#[test]
fn without_equalizer_apo_the_menu_says_so() {
    let mut c = testkit::checks();
    let k = kit_with("update no apo", Setup { apo: false, ..Setup::default() });
    let m = menu(&k);
    c.check(
        "use on device: without Equalizer APO the menu says “Equalizer APO not installed (see Devices)” (off)",
        m["note"] == json!("Equalizer APO not installed (see Devices)") && m["devices"] == json!([]),
        &m,
    );
    c.done();
}

#[test]
fn one_row_for_a_profile_on_for_two_devices() {
    let mut c = testkit::checks();
    let k = kit("update two devices");
    k.endpoints(vec![headset(), speakers()]);
    let ids = k.profiles(&[("Daily", &[(KEY, "on"), (KEY2, "on")])], EQ);
    let m = menu(&k);
    let flats: Vec<String> = rows(&m).into_iter().filter(|r| r.starts_with("Update “")).collect();
    let tip = update_row(&m, "Daily")["tip"].as_str().unwrap().to_owned();
    let message = words_of(&update(&k, &ids[0]).unwrap());
    let both = "Headset (EarPods) and Speakers (Realtek) use the new EQ immediately";
    c.check(
        "update a profile: a profile that is on for two devices has one row in Update a profile, “on … and 1 \
         more device”, and none in the menu itself; its tooltip and the message name the two devices",
        flats.is_empty()
            && sub(&m) == ["Daily\ton Headset (EarPods) and 1 more device"]
            && tip.contains(both)
            && message.contains(both)
            && k.active(KEY).as_deref() == Some(ids[0].as_str()),
        &(sub(&m), tip, message),
    );
    c.done();
}

#[test]
fn a_calculated_result_updates_a_profile() {
    let mut c = testkit::checks();
    let k = kit("update calculated");
    k.endpoints(vec![headset(), speakers()]);
    let ids = k.profiles(&[("Daily", &[(KEY, "on"), (KEY2, "list")]), ("Night", &[(KEY2, "on")])], EQ);
    let pid = &ids[0];
    let before = profile_record(&k, pid);
    let old = k.raw(pid);
    let lists = |k: &Kit| [KEY, KEY2].map(|key| k.sw(|sw| sw.device_record(key).map(|r| (r.profiles, r.active))));
    let was = lists(&k);
    let up = update(&k, pid).unwrap();
    let preamp = k.eq("eq_numbers", json!({ "filters": peak(1000.0, 4.5) })).unwrap()["preamp_raw"].clone();
    let text = k.eq("eq_copy", json!({ "filters": peak(1000.0, 4.5), "preamp": preamp })).unwrap()["apo"]
        .as_str()
        .unwrap()
        .to_owned();
    let now = k.raw(pid);
    let after = profile_record(&k, pid);
    c.check(
        "update a profile: a calculated result goes into the profile's own file with no question, byte for byte (its \
         CRLF line ends, not CR CR LF); its name, its file's name, its id, its devices' lists and what is on stay; \
         APO's file still includes it",
        now == text.as_bytes()
            && !now.windows(3).any(|w| w == b"\r\r\n")
            && after["name"] == before["name"]
            && after["file"] == before["file"]
            && lists(&k) == was
            && k.switcher_txt().contains("profiles\\Daily.txt"),
        &(String::from_utf8_lossy(&now), &after),
    );
    let message = words_of(&up);
    c.check(
        "update a profile: the message names only the devices where the profile is on (not one that has it only in \
         its list) and offers Undo",
        message.contains("Headset (EarPods) uses the new EQ immediately")
            && !message.contains("Speakers")
            && up["undo"].is_u64(),
        &up,
    );
    let source = after["source"].as_str().unwrap_or("");
    c.check(
        "update a profile: the profile's From becomes the result's name",
        base::ntpath::basename(source) == "Best fit 4.txt",
        &source,
    );
    let undone = k.must("eq_restore_profile", json!({ "undo": up["undo"] }));
    c.check(
        "update a profile: Undo puts the profile's file back byte for byte, with its old counts and From, and says so",
        k.raw(pid) == old && profile_record(&k, pid) == before && undone == json!("Restored previous EQ for “Daily”"),
        &(profile_record(&k, pid), before, undone),
    );
    c.done();
}

#[test]
fn update_from_the_submenu_of_a_profile_that_is_not_on() {
    let mut c = testkit::checks();
    let k = kit("update not on");
    let ids = k.profiles(&[("Daily", &[(KEY, "on")]), ("Beta", &[(KEY, "list")])], EQ);
    let old = k.raw(&ids[1]);
    let active = k.active(KEY);
    let up = update(&k, &ids[1]).unwrap();
    c.check(
        "update a profile: Update a profile › a profile that is on for no device updates it; the message says no \
         device has it on; no device changes",
        k.raw(&ids[1]) != old && words_of(&up).contains("Not on any device.") && k.active(KEY) == active,
        &up,
    );
    c.done();
}

#[test]
fn undo_after_delete_or_change() {
    let mut c = testkit::checks();
    let k = kit("update undo gone");
    let ids = k.profiles(&[("Daily", &[(KEY, "on")])], EQ);
    let up = update(&k, &ids[0]).unwrap();
    k.must("sw_delete_profile", json!({ "id": ids[0] }));
    let deleted = k.must("eq_restore_profile", json!({ "undo": up["undo"] }));
    let still_gone = k.sw(|sw| !sw.profiles().contains_key(&ids[0])) && k.active(KEY).is_none();
    let ids = k.profiles(&[("Daily", &[])], EQ);
    let up = update(&k, &ids[0]).unwrap();
    k.must("sw_rename_profile", json!({ "id": ids[0], "name": "Evening" }));
    k.must("sw_delete_profile", json!({ "id": ids[0] }));
    let renamed = k.must("eq_restore_profile", json!({ "undo": up["undo"] }));
    c.check(
        "update a profile: Undo after the profile was renamed and deleted says the name it had last",
        renamed == json!("Can't undo: “Evening” was deleted from Profiles"),
        &renamed,
    );
    let ids = k.profiles(&[("Daily", &[(KEY, "on")])], EQ);
    let up = update(&k, &ids[0]).unwrap();
    let mut changed_bytes = k.raw(&ids[0]);
    // (another program changes the file after the update)
    changed_bytes.extend_from_slice(b"Filter 9: ON PK Fc 200 Hz Gain 1 dB Q 1\r\n");
    base::files::write_atomic(&k.file(&ids[0]), &changed_bytes).unwrap();
    let changed = k.must("eq_restore_profile", json!({ "undo": up["undo"] }));
    c.check(
        "update a profile: Undo after the profile was deleted, or after its file changed, says it is not possible and \
         changes nothing",
        deleted == json!("Can't undo: “Daily” was deleted from Profiles")
            && still_gone
            && changed == json!("Can't undo: “Daily” was modified externally after the update")
            && k.raw(&ids[0]) == changed_bytes,
        &(deleted, changed),
    );
    c.done();
}

#[test]
fn a_graphic_profile_can_be_the_target() {
    let mut c = testkit::checks();
    let k = kit("update graphic");
    let ids = k.profiles(&[("Wavelet", &[(KEY, "on")])], "GraphicEQ: 20 0; 1000 2; 20000 0\r\n");
    let old = k.raw(&ids[0]);
    let m = menu(&k);
    let row = update_row(&m, "Wavelet").clone();
    let up = update(&k, &ids[0]).unwrap();
    let updated = k.raw(&ids[0]) != old;
    k.must("eq_restore_profile", json!({ "undo": up["undo"] }));
    let graphic = k.sw(|sw| sw.profile(&ids[0]).is_some_and(|p| p.graphic));
    c.check(
        "update a profile: a different profile that is a graphic EQ can be updated (its row is on, its tooltip shows \
         “GraphicEQ”); Undo puts the graphic EQ back",
        row["enabled"] == json!(true)
            && row["tip"].as_str().unwrap().contains("GraphicEQ")
            && updated
            && k.raw(&ids[0]) == old
            && graphic,
        &row,
    );
    c.done();
}

#[test]
fn update_and_undo_refused_when_settings_are_read_only() {
    let mut c = testkit::checks();
    let k = kit("update read only");
    let ids = k.profiles(&[("Daily", &[(KEY, "on")]), ("Beta", &[(KEY, "list")])], EQ);
    let up = update(&k, &ids[1]).unwrap();
    let updated = k.raw(&ids[1]);
    let old = k.raw(&ids[0]);
    k.sw(switcher::Switcher::stop_writing);
    let refused = update(&k, &ids[0]);
    c.check(
        "update a profile: with the settings read-only the update is refused in a box titled Update the profile and \
         the file stays",
        refused.as_ref().is_err_and(|e| e.contains("settings")) && k.raw(&ids[0]) == old,
        &refused,
    );
    let undo = k.ask("eq_restore_profile", json!({ "undo": up["undo"] }));
    c.check(
        "update a profile: with the settings read-only, Undo is refused in a box titled Update the profile, with no \
         message, and the file keeps the update",
        undo.is_err() && k.raw(&ids[1]) == updated,
        &undo,
    );
    c.done();
}

#[test]
fn a_device_with_its_eq_off_to_compare_keeps_it() {
    let mut c = testkit::checks();
    let k = kit("update compare");
    let ids = k.profiles(&[("Daily", &[(KEY, "on")])], EQ);
    let off = k.sw(|sw| sw.compare_toggle(Some(KEY)).unwrap());
    let message = words_of(&update(&k, &ids[0]).unwrap());
    let compare = k.sw(|sw| sw.compare().map(|c| c.key.clone()));
    let during = k.switcher_txt();
    let on = k.sw(|sw| sw.compare_toggle(Some(KEY)).unwrap());
    let now = k.switcher_txt();
    let held = "Headset (EarPods) has its EQ bypassed for comparison. Headset (EarPods) uses the new EQ afterward.";
    c.check(
        "update a profile: updating the profile of a device with its EQ off to compare leaves it off; the message says \
         that device uses the new EQ after that, not immediately",
        matches!(off, Some(switcher::compare::Toggled::Off { .. }))
            && compare.as_deref() == Some(KEY)
            && message.contains(held)
            && !message.contains("immediately"),
        &(message.clone(), compare),
    );
    c.check(
        "update a profile: EQ off to compare, then on again: the device uses the new EQ of the profile, as the message \
         says",
        matches!(on, Some(switcher::compare::Toggled::On { .. }))
            && !during.contains("Include: profiles\\Daily.txt")
            && now.contains("Include: profiles\\Daily.txt")
            && message.contains(held),
        &(during, now),
    );
    c.done();
}

/// The message and the tooltip of Daily's row after Update a profile, with Equalizer APO not including the app.
fn without_the_app(name: &str, on: &[(&str, &str)], eps: Vec<Endpoint>, compare: Option<&str>) -> (String, String) {
    let k = kit_with(name, Setup { linked: false, ..Setup::default() });
    k.endpoints(eps);
    let ids = k.profiles(&[("Daily", on)], EQ);
    if let Some(key) = compare {
        k.sw(|sw| sw.compare_toggle(Some(key)).unwrap());
    }
    let tip = update_row(&menu(&k), "Daily")["tip"].as_str().unwrap().to_owned();
    (words_of(&update(&k, &ids[0]).unwrap()), tip)
}

#[test]
fn apo_without_the_app_and_devices_not_used_now() {
    let mut c = testkit::checks();
    let line = "Current: 1 filter, -3 dB pre-amp.";
    let held = without_the_app("update unlinked held", &[(KEY, "on")], vec![headset()], Some(KEY));
    let words = format!(
        "{NOT_LINKED} Headset (EarPods) has its EQ bypassed for comparison. Headset (EarPods) uses the new EQ afterward."
    );
    c.check(
        "update a profile: Equalizer APO without the app and a device with its EQ off to compare only: the APO \
         sentence first, then the held sentence, in the message and the tooltip",
        held == (format!("Updated “Daily”. {words}"), format!("Updates this profile with this EQ. {words} {line}")),
        &held,
    );
    let speakers_away = away("{6}", "Speakers", "Realtek");
    let one = without_the_app("update unlinked away", &[(KEY2, "on")], vec![headset(), speakers_away.clone()], None);
    let words = format!("{NOT_LINKED} Speakers (Realtek) uses the new EQ after that, when you connect it");
    c.check(
        "update a profile: Equalizer APO without the app and a device that is not connected only: the APO sentence, \
         then the device uses the new EQ “after that, when you connect it”, in the message and the tooltip",
        one == (format!("Updated “Daily”. {words}"), format!("Updates this profile with this EQ. {words}. {line}")),
        &one,
    );
    let two = without_the_app(
        "update unlinked two away",
        &[(KEY2, "on"), ("TV|NVIDIA", "on")],
        vec![headset(), speakers_away, away("{7}", "TV", "NVIDIA")],
        None,
    );
    let words =
        format!("{NOT_LINKED} Speakers (Realtek) and TV (NVIDIA) use the new EQ after that, when you connect them");
    c.check(
        "update a profile: the same with two devices that are not connected (“use … them”, plural; the message names \
         the two)",
        two == (format!("Updated “Daily”. {words}"), format!("Updates this profile with this EQ. {words}. {line}")),
        &two,
    );
    let none = without_the_app("update unlinked none", &[], vec![headset()], None);
    c.check(
        "update a profile: Equalizer APO without the app and a profile that no device has on: no APO sentence, only \
         “Not on any device.”, in the message and in the tooltip",
        none == (
            "Updated “Daily”. Not on any device.".to_owned(),
            format!("Updates this profile with this EQ. Not on any device. {line}"),
        ),
        &none,
    );
    c.done();
}

#[test]
fn devices_not_connected_or_without_apo_are_said_apart() {
    let mut c = testkit::checks();
    let k = kit("update apart");
    k.endpoints(vec![
        headset(),
        away("{6}", "Speakers", "Realtek"),
        Endpoint::new("{7}", "TV", "NVIDIA", ACTIVE, false),
    ]);
    let ids = k.profiles(&[("Daily", &[(KEY, "on"), (KEY2, "on"), ("TV|NVIDIA", "on")])], EQ);
    let tip = update_row(&menu(&k), "Daily")["tip"].as_str().unwrap().to_owned();
    let message = words_of(&update(&k, &ids[0]).unwrap());
    c.check(
        "update a profile: the message says that only a connected device with Equalizer APO uses the new EQ \
         immediately, a device not connected uses it when you connect it, and Equalizer APO is not installed on the \
         other; the tooltip says the same",
        message
            == "Updated “Daily”. Headset (EarPods) uses the new EQ immediately. Speakers (Realtek) uses the new EQ \
                when you connect it. Equalizer APO isn't installed on TV (NVIDIA) (see Devices)"
            && tip.contains(
                "Headset (EarPods) uses the new EQ immediately. Speakers (Realtek) uses the new EQ when you connect it. \
                 Equalizer APO isn't installed on TV (NVIDIA) (see Devices). Current:"
            ),
        &(message, tip),
    );
    c.done();
}

#[test]
fn a_device_name_with_and_sign_shows_as_it_is() {
    let mut c = testkit::checks();
    let k = kit("update and sign");
    k.endpoints(vec![headset(), Endpoint::new("{7}", "TV", "R&D Audio", ACTIVE, true)]);
    k.profiles(&[("Daily", &[("TV|R&D Audio", "on")])], EQ);
    let m = menu(&k);
    c.check(
        "update a profile: a device name with & shows as it is in the device rows and the rows of Update a profile \
         (Qt reads one & as a key's mark)",
        rows(&m).contains(&"TV (R&D Audio)\tconnected".to_owned())
            && sub(&m).contains(&"Daily\ton TV (R&D Audio)".to_owned()),
        &(rows(&m), sub(&m)),
    );
    c.done();
}

/// An EQ by hand begun from a profile (Manual's Start from › Profile: …), with what its file has that it can't show.
fn own_menu(k: &Kit, pid: &str) -> J {
    let read = k.eq("eq_read_profile", json!({ "id": pid })).unwrap();
    k.must("eq_use_menu", json!({ "shown": format!("profile:{pid}:1"), "left_out": read["left_out"] }))
}

#[test]
fn own_profile_with_items_left_out_stays_protected() {
    let mut c = testkit::checks();
    let k = kit("update protected");
    let long = "Graphic one, a profile with a very long name that the menu cuts in the middle of it, end";
    let long: String = long.chars().take(80).collect();
    let text = "Filter 1: ON PK Fc 500 Hz Gain 1 dB Q 1\r\nGraphicEQ: 20 0; 1000 2; 20000 0\r\n";
    let ids = k.profiles(&[("Graphic one", &[(KEY, "on")]), ("Daily", &[(KEY, "list")]), (&long, &[])], text);
    let m = own_menu(&k, &ids[0]);
    let read = k.eq("eq_read_profile", json!({ "id": ids[0] })).unwrap();
    let left: Vec<String> =
        read["left_out"].as_array().unwrap().iter().map(|w| w.as_str().unwrap().to_owned()).collect();
    let (own, mine, other) = (&m["own"], update_row(&m, "Graphic one"), update_row(&m, "Daily"));
    c.check(
        "update a profile: the profile an EQ by hand came from, when the EQ can't show all of it, is off in the first \
         row and in Update a profile, with the reason; other profiles' rows stay on",
        !left.is_empty()
            && own["text"] == json!("Update “Graphic one”")
            && own["enabled"] == json!(false)
            && mine["enabled"] == json!(false)
            && own["tip"].as_str().unwrap().contains("graphic EQ")
            && mine["tip"].as_str().unwrap().contains("graphic EQ")
            && other["enabled"] == json!(true),
        &(own, &left),
    );
    let why = format!(
        "Can't update; its file has unsupported items ({}). Click a device in this menu to save as a new profile.",
        left.join(" · ")
    );
    c.check(
        "update a profile: the off row of a whole (short) name has the reason with no name (“Can't update; …”), in the \
         menu and in Update a profile",
        own["tip"] == json!(why) && mine["tip"] == json!(why),
        &(&own["tip"], &mine["tip"]),
    );
    c.check(
        "by hand: a profile with parts an EQ here can't show (a graphic EQ) can't be updated from it (said why); \
         using it as a new profile stays open",
        own["enabled"] == json!(false)
            && k.sw(|sw| sw.profiles().contains_key(&ids[0]))
            && rows(&m).iter().any(|r| r.starts_with("Headset")),
        &rows(&m),
    );
    let m = own_menu(&k, &ids[2]);
    c.check(
        "update a profile: the off row of the profile an EQ by hand came from, its name cut, has a tooltip that starts \
         with the whole name, then the reason",
        m["own"]["enabled"] == json!(false)
            && m["own"]["tip_cut"]
                .as_str()
                .unwrap()
                .starts_with(&format!("Can't update “{long}”: its file has unsupported items ("))
            && m["own"]["tip_cut"].as_str().unwrap().contains("graphic EQ"),
        &m["own"],
    );
    c.done();
}

#[test]
fn an_eq_by_hand_updates_its_own_profile() {
    let mut c = testkit::checks();
    let k = kit("update own");
    let ids = k.profiles(&[("A & B", &[(KEY, "on")])], EQ);
    let source = profile_record(&k, &ids[0])["source"].clone();
    let m = own_menu(&k, &ids[0]);
    let up = k
        .must("eq_update_profile", json!({ "id": ids[0], "filters": peak(800.0, 2.0), "name": "ignored", "shown": format!("profile:{}:1", ids[0]) }));
    let rs = rows(&m);
    c.check(
        "update a profile: an EQ by hand begun from a profile that is on has its Update “…” row first (a name with & \
         as it is), with no second Update row in the menu, and is the one row of Update a profile; the update keeps \
         the profile's From",
        rs[0] == "Update “A & B”\ton Headset (EarPods)"
            && !rs[1..].iter().any(|r| r.starts_with("Update “"))
            && sub(&m) == ["A & B\ton Headset (EarPods)"]
            && profile_record(&k, &ids[0])["source"] == source
            && words_of(&up).contains("Updated “A & B”"),
        &(rs, sub(&m), up),
    );
    c.done();
}

#[test]
fn the_groups_are_said_in_their_sequence() {
    let mut c = testkit::checks();
    let k = kit("update groups");
    k.endpoints(vec![
        headset(),
        away("{6}", "Speakers", "Realtek"),
        Endpoint::new("{7}", "TV", "NVIDIA", ACTIVE, false),
        Endpoint::new("{9}", "Monitor", "Dell", ACTIVE, true),
    ]);
    let ids = k.profiles(&[("Daily", &[(KEY, "on"), (KEY2, "on"), ("TV|NVIDIA", "on"), ("Monitor|Dell", "on")])], EQ);
    let off = k.sw(|sw| sw.compare_toggle(Some(KEY)).unwrap());
    let tip = update_row(&menu(&k), "Daily")["tip"].as_str().unwrap().to_owned();
    let message = words_of(&update(&k, &ids[0]).unwrap());
    let words = "Monitor (Dell) uses the new EQ immediately. Headset (EarPods) has its EQ bypassed for comparison. \
                 Headset (EarPods) uses the new EQ afterward. Speakers (Realtek) uses the new EQ when you connect it. \
                 Equalizer APO isn't installed on TV (NVIDIA) (see Devices)";
    c.check(
        "update a profile: the message and the tooltip give the groups in this sequence: immediately, off to compare, \
         not connected, no Equalizer APO (the held sentence in the tooltip too)",
        matches!(off, Some(switcher::compare::Toggled::Off { .. }))
            && message == format!("Updated “Daily”. {words}")
            && tip == format!("Updates this profile with this EQ. {words}. Current: 1 filter, -3 dB pre-amp."),
        &(message, tip),
    );
    c.done();
}

#[test]
fn a_profile_on_only_for_a_device_that_windows_does_not_list() {
    let mut c = testkit::checks();
    let k = kit("update gone device");
    k.endpoints(vec![headset(), speakers()]);
    let ids = k.profiles(&[("Daily", &[(KEY2, "on")])], EQ);
    // (Speakers gone from Windows' list, its record kept)
    k.endpoints(vec![headset()]);
    let gone = k.sw(|sw| sw.device(KEY2).is_none()) && k.active(KEY2).as_deref() == Some(ids[0].as_str());
    let m = menu(&k);
    let tip = update_row(&m, "Daily")["tip"].as_str().unwrap().to_owned();
    let message = words_of(&update(&k, &ids[0]).unwrap());
    let words = "Speakers (Realtek) uses the new EQ when you connect it";
    c.check(
        "update a profile: a profile that is on only for a device that Windows does not list has its row in Update a \
         profile (“on” that device; the device in Other devices); its tooltip and the message say the device \
         uses the new EQ when you connect it",
        gone && others(&m) == ["Speakers (Realtek)\tnot connected"]
            && sub(&m) == ["Daily\ton Speakers (Realtek)"]
            && tip.contains(&format!("Updates this profile with this EQ. {words}. Current:"))
            && message == format!("Updated “Daily”. {words}"),
        &(others(&m), sub(&m), tip, message),
    );
    c.done();
}

#[test]
fn submenu_sorts_numbers_as_numbers() {
    let mut c = testkit::checks();
    let k = kit("update sorted");
    k.profiles(&[("EQ 10", &[]), ("EQ 2", &[]), ("EQ 1", &[]), ("alpha", &[]), ("Beta", &[])], EQ);
    let names: Vec<String> = sub(&menu(&k)).iter().map(|r| r.split('\t').next().unwrap().to_owned()).collect();
    c.check(
        "update a profile: the submenu Update a profile sorts the profiles that no device has on A to Z with numbers \
         as numbers (EQ 2 before EQ 10)",
        names == ["alpha", "Beta", "EQ 1", "EQ 2", "EQ 10"],
        &names,
    );
    c.done();
}

#[test]
fn undo_after_a_rename_says_the_new_name() {
    let mut c = testkit::checks();
    let k = kit("update renamed");
    let ids = k.profiles(&[("Daily", &[(KEY, "on")])], EQ);
    let up = update(&k, &ids[0]).unwrap();
    k.must("sw_rename_profile", json!({ "id": ids[0], "name": "Evening" }));
    let undone = k.must("eq_restore_profile", json!({ "undo": up["undo"] }));
    c.check(
        "update a profile: Undo of an update after a rename of the profile says its name at that time",
        undone == json!("Restored previous EQ for “Evening”"),
        &undone,
    );
    c.done();
}

#[test]
fn each_device_row_uses_its_device() {
    let mut c = testkit::checks();
    let k = kit("use second device");
    k.endpoints(vec![headset(), speakers()]);
    k.must("eq_use_on_device", json!({ "device": KEY2, "filters": peak(1000.0, 2.0), "name": "Second" }));
    let on = (k.active(KEY).is_some(), k.active(KEY2).is_some());
    c.check(
        "use on device: the row of the second device makes the EQ the profile of that device, not of the first",
        on == (false, true),
        &on,
    );
    c.done();
}

#[test]
fn a_device_not_connected_is_in_other_devices() {
    let mut c = testkit::checks();
    let k = kit("use other devices");
    k.endpoints(vec![headset(), away("{6}", "Speakers", "Realtek")]);
    let m = menu(&k);
    c.check(
        "use on device: a device that is not connected is in the submenu Other devices (“not connected” in the keys' \
         column), not in the menu itself, which keeps the connected device first",
        rows(&m) == ["Headset (EarPods)\tactive", "Other devices"]
            && others(&m) == ["Speakers (Realtek)\tnot connected"],
        &(rows(&m), others(&m)),
    );
    let used = k.must("eq_use_on_device", json!({ "device": KEY2, "filters": peak(1000.0, 2.0), "name": "Away" }));
    let name = k.active(KEY2).and_then(|p| k.sw(|sw| sw.profile_name(&p)));
    c.check(
        "use on device: a device's row in Other devices makes the EQ that device's profile, switched on, and not the \
         profile of the connected device; the message doesn't call it active, as nothing plays there",
        name.as_deref() == Some("Away")
            && k.active(KEY).is_none()
            && words_of(&used) == "“Away” is now the EQ for Speakers (Realtek).",
        &used,
    );
    c.done();
}

#[test]
fn with_every_device_disconnected_all_are_in_the_menu() {
    let mut c = testkit::checks();
    let k = kit("use all away");
    k.endpoints(vec![away("{5}", "Headset", "EarPods"), away("{6}", "Speakers", "Realtek")]);
    let live = k.sw(|sw| sw.devices().iter().filter(|d| d.connected()).count());
    let m = menu(&k);
    let names: Vec<String> = rows(&m).iter().map(|r| r.split('\t').next().unwrap().to_owned()).collect();
    c.check(
        "use on device: with every device disconnected, all the devices stay in the menu itself, A to Z, and there is \
         no Other devices",
        live == 0
            && names == ["Headset (EarPods)", "Speakers (Realtek)"]
            && rows(&m)[1] == "Speakers (Realtek)\tnot connected"
            && others(&m).is_empty(),
        &rows(&m),
    );
    c.done();
}

#[test]
fn update_a_profile_lists_the_profiles_that_are_on_first() {
    let mut c = testkit::checks();
    let k = kit("update on first");
    k.endpoints(vec![headset(), speakers()]);
    // (Night on the first device, Morning on the second: the device rows' sequence, not A to Z)
    k.profiles(
        &[("Beta", &[]), ("Night", &[(KEY, "on")]), ("alpha", &[(KEY, "list")]), ("Morning", &[(KEY2, "on")])],
        EQ,
    );
    let m = menu(&k);
    c.check(
        "update a profile: the menu has no row Update “…” for a profile that a device has on: the device rows, then \
         Update a profile",
        rows(&m) == ["Headset (EarPods)\tactive", "Speakers (Realtek)\tconnected", "Update a profile"],
        &rows(&m),
    );
    let on: Vec<String> = m["update_on"].as_array().unwrap().iter().map(row_words).collect();
    let rest: Vec<String> = m["update_others"].as_array().unwrap().iter().map(row_words).collect();
    c.check(
        "update a profile: Update a profile lists the profiles that are on first, in the device rows' sequence, then \
         a separator, then the other profiles A to Z",
        on == ["Night\ton Headset (EarPods)", "Morning\ton Speakers (Realtek)"] && rest == ["alpha\toff", "Beta\toff"],
        &(on, rest),
    );
    c.done();
}

/// n stand-in endpoints "Dev NN (Maker)", from 20.
fn devs(n: usize, state: u32, apo: bool) -> Vec<Endpoint> {
    (20..20 + n).map(|k| Endpoint::new(&format!("{{{k}}}"), &format!("Dev {k:02}"), "Maker", state, apo)).collect()
}

/// The message, the row's tooltip and the row's words after Update a profile › Daily, on for these endpoints only.
fn message_for(name: &str, eps: Vec<Endpoint>, linked: bool) -> (String, String, String) {
    let k = kit_with(name, Setup { linked, ..Setup::default() });
    let keys: Vec<String> = eps.iter().map(|e| format!("{}|{}", e.name, e.conn)).collect();
    let mut all = vec![headset()];
    all.extend(eps);
    k.endpoints(all);
    let on: Vec<(&str, &str)> = keys.iter().map(|key| (key.as_str(), "on")).collect();
    let ids = k.profiles(&[("Daily", &on)], EQ);
    let row = update_row(&menu(&k), "Daily").clone();
    let now = words_of(&update(&k, &ids[0]).unwrap());
    (now, row["tip"].as_str().unwrap().to_owned(), row_words(&row))
}

#[test]
fn the_message_gives_three_names_and_the_count() {
    let mut c = testkit::checks();
    let group_words = [
        (1, "Dev 20 (Maker)"),
        (2, "Dev 20 (Maker) and Dev 21 (Maker)"),
        (3, "Dev 20 (Maker), Dev 21 (Maker), and Dev 22 (Maker)"),
        (4, "Dev 20 (Maker), Dev 21 (Maker), Dev 22 (Maker), and 1 more device"),
        (12, "Dev 20 (Maker), Dev 21 (Maker), Dev 22 (Maker), and 9 more devices"),
    ];
    for (n, names) in group_words {
        let verb = if n == 1 { "uses" } else { "use" };
        let all: Vec<String> = (20..20 + n).map(|k| format!("Dev {k:02} (Maker)")).collect();
        let (now, tip, text) = message_for(&format!("update {n} on"), devs(n, ACTIVE, true), true);
        c.check(
            &format!("update a profile: {n} connected devices: the message gives up to 3 names and the count; the tooltip all"),
            now == format!("Updated “Daily”. {names} {verb} the new EQ immediately.") && all.iter().all(|x| tip.contains(x)),
            &(&now, &tip),
        );
        if n == 3 {
            c.check(
                "update a profile: a profile on for three devices: its row names the first and “2 more devices”; its \
                 tooltip and the message name the three, “A, B, and C”",
                text == "Daily\ton Dev 20 (Maker) and 2 more devices"
                    && tip.contains(&format!("{names} use the new EQ immediately."))
                    && now.contains(&format!("{names} use the new EQ immediately.")),
                &(&text, &tip, &now),
            );
        }
        let (gone, gone_tip, _) =
            message_for(&format!("update {n} away"), devs(n, switcher::devices::UNPLUGGED, true), true);
        let it = if n == 1 { "it" } else { "them" };
        c.check(
            &format!(
                "update a profile: {n} devices that are not connected: up to 3 names and the count; the tooltip all"
            ),
            gone == format!("Updated “Daily”. {names} {verb} the new EQ when you connect {it}")
                && all.iter().all(|x| gone_tip.contains(x)),
            &(&gone, &gone_tip),
        );
        let (no_apo, no_apo_tip, _) = message_for(&format!("update {n} no apo"), devs(n, ACTIVE, false), true);
        c.check(
            &format!(
                "update a profile: {n} devices with no Equalizer APO: up to 3 names and the count; the tooltip all"
            ),
            no_apo == format!("Updated “Daily”. Equalizer APO isn't installed on {names} (see Devices)")
                && all.iter().all(|x| no_apo_tip.contains(x)),
            &(&no_apo, &no_apo_tip),
        );
        let (later, later_tip, _) = message_for(&format!("update {n} unlinked"), devs(n, ACTIVE, true), false);
        c.check(
            &format!("update a profile: {n} devices, Equalizer APO without the app: up to 3 names and the count"),
            later == format!("Updated “Daily”. {NOT_LINKED} {names} {verb} the new EQ after that."),
            &later,
        );
        let label = match n {
            1 => Some(
                "update a profile: when Equalizer APO does not include AutoEQ Studio, no device uses the new EQ \
                 immediately: the message says so first, how to add it, then that the device uses the new EQ after \
                 that; the tooltip says the same",
            ),
            2 => Some("update a profile: the same with two devices (“use”, plural; the message names the two)"),
            _ => None,
        };
        if let Some(label) = label {
            c.check(
                label,
                later == format!("Updated “Daily”. {NOT_LINKED} {names} {verb} the new EQ after that.")
                    && later_tip.contains(&format!("{NOT_LINKED} {names} {verb} the new EQ after that. Current:"))
                    && !format!("{later}{later_tip}").contains("immediately"),
                &(&later, &later_tip),
            );
        }
    }
    c.done();
}

#[test]
fn the_menu_and_the_message_have_their_own_limit() {
    let mut c = testkit::checks();
    use studio::live::{MESSAGE_NAMES, NAMES_SHOWN, first_names, on_words};
    let names: Vec<String> = (1..=12).map(|k| format!("Dev {k}")).collect();
    c.check(
        "update a profile: the menu's on words give one name and the count; the message's limit is 3 names",
        (NAMES_SHOWN, MESSAGE_NAMES) == (1, 3)
            && on_words(&names[..2]) == "on Dev 1 and 1 more device"
            && on_words(&names) == "on Dev 1 and 11 more devices"
            && on_words(&[]) == "off"
            && first_names(&names, MESSAGE_NAMES) == "Dev 1, Dev 2, Dev 3, and 9 more devices"
            && first_names(&names[..3], MESSAGE_NAMES) == "Dev 1, Dev 2, and Dev 3",
        &(on_words(&names[..2]), on_words(&names), first_names(&names, MESSAGE_NAMES)),
    );
    c.done();
}
