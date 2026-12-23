//! Settings' commands (ui\settings_screen.py, ui\app.py's setters, ui\features.py: tests\ui\test_features.py's
//! back-end checks): the shell's state with its banner, notifications, Start with Windows, Offline, both Match
//! loudness ticks, the window's own settings and their rules, your files' folder, Features and the values hidden
//! features put aside.

use base::pyjson::{Dict, Value};
use serde_json::{Value as J, json};
use studio::settings::{features_of, graph_of, listen_of};
use switcher::Endpoint;
use switcher::devices::ACTIVE;

use crate::kit::{EQ, KEY, KEY2, Kit, Setup, headset, kit, kit_with, open, prepare, write};

fn state(k: &Kit) -> J {
    k.must("app_state", json!({ "probe": true }))
}

fn saved(k: &Kit, key: &str) -> J {
    k.sw(|sw| serde_json::to_value(sw.get(key).cloned()).unwrap())
}

#[test]
fn the_state_and_the_banner() {
    let mut c = testkit::checks();
    let k = kit("settings state");
    let s = state(&k);
    c.check(
        "settings: the state has the version, both hotkeys, both Match loudness ticks, your files' folder and \
         Equalizer APO's state",
        s["version"].as_str().is_some_and(|v| v.starts_with("Version 2.0.0 · portable ("))
            && s["hotkey"] == json!("F13")
            && s["onoff_hotkey"] == json!("F14")
            && s["onoff_matched"] == json!(true)
            && s["profiles_matched"] == json!(false)
            && s["autostart"] == json!(false)
            && s["files_custom"] == json!(true)
            && s["apo"]["linked"] == json!(true)
            && s["apo"]["state"] == json!("✓ Linked to Equalizer APO")
            && s["banner"].is_null(),
        &s,
    );
    c.check(
        "settings: the state has Equalizer APO's config folder in a line, and Save a backup's folder (Documents) and \
         name, with today's date",
        s["apo"]["folder_line"] == json!(format!("Config folder: {}", k.conf.display()))
            && s["documents"] == json!(testkit::session().documents.to_string_lossy())
            && s["backup_name"] == json!("AutoEQ Studio backup 2026-12-21.zip"),
        &(&s["apo"]["folder_line"], &s["documents"], &s["backup_name"]),
    );
    let unlinked = state(&kit_with("settings unlinked", Setup { linked: false, ..Setup::default() }));
    let no_apo = state(&kit_with("settings no apo", Setup { apo: false, ..Setup::default() }));
    c.check(
        "settings: without its line in config.txt the banner offers to add AutoEQ Studio (not on Settings), without \
         Equalizer APO it says to install it",
        unlinked["banner"]["action"] == json!("setup")
            && unlinked["banner"]["on_settings"] == json!(false)
            && unlinked["banner"]["words"] == json!("Equalizer APO isn't linked to AutoEQ Studio, so EQ won't apply.")
            && unlinked["apo"]["state"] == json!("Not linked to Equalizer APO")
            && no_apo["banner"]["action"] == json!("download")
            && no_apo["banner"]["on_settings"] == json!(true)
            && no_apo["apo"]["folder_line"].is_null()
            && no_apo["apo"]["state"] == json!("Equalizer APO isn't installed, or its config folder couldn't be found"),
        &(&unlinked["banner"], &no_apo["banner"]),
    );
    // (a folder where the app writes its probe file: Windows refuses the file, as in a folder you may not write in)
    let probe = k.conf.join(format!(".autoeq-studio-probe-{}", std::process::id()));
    base::files::make_folder(&probe).unwrap();
    let refused = state(&k)["banner"].clone();
    base::files::remove_tree(&probe).unwrap();
    let allowed = state(&k)["banner"].clone();
    c.check(
        "settings: with Equalizer APO's config folder not writable the banner says so and offers the folder, until it is \
         writable again",
        refused
            == json!({
                "words": format!(
                    "Cannot write to Equalizer APO's config folder ({}). Check your Windows folder permissions, then \
                     restart AutoEQ Studio.",
                    k.conf.display()
                ),
                "button": "Open APO's config folder",
                "action": "folder",
                "on_settings": true,
            })
            && allowed.is_null(),
        &(&refused, &allowed),
    );
    c.done();
}

/// Whether Listen warns that the EQ on is heard too.
fn listen_warns(k: &Kit) -> bool {
    k.sw(|sw| studio::listen::device_eq_of(sw).is_some())
}

/// Make an EQ's banner: its words and its button's action (none: no banner). While it says that the EQ can't play,
/// Listen never says that it is heard.
fn eq_banner(k: &Kit) -> Option<(String, String)> {
    let b = state(k)["eq_banner"].clone();
    assert!(b.is_null() || !listen_warns(k), "Listen says that an EQ is heard that can't play: {b}");
    Some((b["words"].as_str()?.to_owned(), b["action"].as_str()?.to_owned()))
}

#[test]
fn make_an_eqs_banner_is_for_an_eq_that_cant_play() {
    let mut c = testkit::checks();
    let said = |words: &str, action: &str| Some((words.to_owned(), action.to_owned()));
    let not_linked = "Equalizer APO isn't linked to AutoEQ Studio, so EQ won't apply.";

    let k = kit_with("eq banner unlinked", Setup { linked: false, ..Setup::default() });
    k.endpoints(vec![headset(), Endpoint::new("{6}", "Speakers", "Realtek", ACTIVE, true)]);
    let none_on = eq_banner(&k);
    k.profiles(&[("Night", &[(KEY2, "on")])], EQ);
    let on_another = eq_banner(&k);
    k.profiles(&[("Day", &[(KEY, "on")])], EQ);
    let on_it = eq_banner(&k);
    k.sw(|sw| sw.compare_toggle(Some(KEY)).map(|_| ())).unwrap();
    let off_to_compare = eq_banner(&k);
    k.sw(|sw| sw.compare_toggle(Some(KEY)).map(|_| ())).unwrap();
    let again = eq_banner(&k);
    write(&k.conf.join("config.txt"), b"Include: AutoEQ Studio\\switcher.txt\r\n");
    let linked = eq_banner(&k);
    let heard = listen_warns(&k);
    c.check("listen: once APO is linked, the EQ on is heard, and Listen says so", heard, &heard);
    c.check(
        "settings: Make an EQ's banner shows only while the device that plays has an EQ on that can't play: not with \
         none on, not for another device's, not while it is off to compare, not once APO is linked",
        [&none_on, &on_another, &off_to_compare, &linked].iter().all(|b| b.is_none())
            && on_it == said(not_linked, "setup")
            && again == on_it,
        &(&none_on, &on_another, &on_it, &off_to_compare, &again, &linked),
    );

    let k = kit("eq banner device");
    k.endpoints(vec![Endpoint::new("{5}", "Headset", "EarPods", ACTIVE, false)]);
    k.profiles(&[("Day", &[(KEY, "on")])], EQ);
    let words = "Equalizer APO isn't installed on Headset (EarPods), so EQ won't apply.";
    let no_configurator = eq_banner(&k);
    write(&k.install.join("DeviceSelector.exe"), b"");
    let on_device = eq_banner(&k);
    let others = state(&k)["banner"].clone();
    base::files::remove_tree(&k.conf).unwrap();
    let gone = eq_banner(&k);
    c.check(
        "settings: with Equalizer APO not on the device that plays, Make an EQ's banner names the device and opens APO's \
         Configurator (its download page when that isn't there), and the other screens have none; with APO gone it says \
         that APO is required",
        no_configurator == said(words, "download")
            && on_device == said(words, "configurator")
            && others.is_null()
            && gone.as_ref().is_some_and(|(w, a)| w.starts_with("Equalizer APO is required.") && a == "download"),
        &(&no_configurator, &on_device, &others, &gone),
    );
    c.done();
}

#[test]
fn where_import_eq_files_starts() {
    let mut c = testkit::checks();
    // (AutoEQ Local is looked for beside the program's folder: one level down, so that it is this test's own)
    let own = testkit::session().folder("settings import folder");
    let started = |name: &str, setup: Setup| {
        let folder = own.join(name).join("program");
        prepare(&folder, &setup);
        open(&folder, setup)
    };
    let k = started("apo", Setup::default());
    let folder = |k: &Kit| state(k)["import_folder"].clone();
    let places = &k.studio.places;
    let local = places.autoeq_output == own.join("apo").join("AutoEQ Local").join("output");
    let config = folder(&k);
    base::files::make_folder(&places.autoeq_output).unwrap();
    let output = folder(&k);
    base::files::make_folder(&places.saved_eqs).unwrap();
    let saved = folder(&k);
    let none = folder(&started("no apo", Setup { apo: false, ..Setup::default() }));
    c.check(
        "settings: Import EQ files… starts in your Saved EQs folder, else in AutoEQ Local's output, else in Equalizer \
         APO's config folder",
        local
            && config == json!(k.conf.to_string_lossy())
            && output == json!(places.autoeq_output.to_string_lossy())
            && saved == json!(places.saved_eqs.to_string_lossy())
            && none == json!(""),
        &(local, &config, &output, &saved, &none),
    );
    c.done();
}

#[test]
fn whether_apos_configurator_is_there() {
    let mut c = testkit::checks();
    let k = kit("settings configurator");
    let there = |k: &Kit| {
        (state(k)["apo"]["configurator"].clone(), k.must("sw_devices", json!({}))["card"]["configurator"].clone())
    };
    let without = there(&k);
    write(&k.install.join("DeviceSelector.exe"), b"stand-in");
    let with = there(&k);
    c.check(
        "settings: Open APO's Configurator shows, in Settings and on a device's card, only when its program is there",
        without == (json!(false), json!(false)) && with == (json!(true), json!(true)),
        &(&without, &with),
    );
    c.done();
}

#[test]
fn the_tick_boxes() {
    let mut c = testkit::checks();
    let k = kit("settings ticks");
    k.profiles(&[("Daily", &[(KEY, "on")]), ("Loud", &[(KEY, "list")])], EQ);
    k.must("app_set_notify", json!({ "on": false }));
    k.must("sw_set_matched", json!({ "which": "profiles", "on": true }));
    k.must("sw_set_matched", json!({ "which": "onoff", "on": false }));
    let ticks = (saved(&k, "notify"), saved(&k, "profiles_matched"), saved(&k, "onoff_matched"));
    c.check(
        "settings: notifications and both Match loudness ticks are saved as ticked",
        ticks == (json!(false), json!(true), json!(false)),
        &ticks,
    );
    k.registry.make_key(winsys::registry::Hive::CurrentUser, winsys::autostart::RUN_KEY);
    let on = k.must("app_set_autostart", json!({ "on": true }));
    let value = winsys::autostart::value(&*k.registry);
    k.registry.fail_writes(Some(5));
    let refused = k.must("app_set_autostart", json!({ "on": false }));
    k.registry.fail_writes(None);
    let off = k.must("app_set_autostart", json!({ "on": false }));
    c.check(
        "settings: Start with Windows writes this copy's Run value and takes it away, and says when Windows refuses",
        on == json!({ "on": true, "error": null })
            && value.as_deref().is_some_and(|v| v.contains("AutoEQ Studio.exe") && v.ends_with("--tray"))
            && refused["on"] == json!(true)
            && refused["error"].as_str().is_some_and(|e| e.starts_with("Couldn't update setting: "))
            && off == json!({ "on": false, "error": null })
            && winsys::autostart::value(&*k.registry).is_none()
            && saved(&k, "autostart") == json!(false),
        &(&on, value, &refused, &off),
    );
    k.must("app_set_offline", json!({ "on": false }));
    let online = !k.studio.lists.net().offline();
    k.must("app_set_offline", json!({ "on": true }));
    let told = k.events.of("offline");
    let refused = k.ask("open_url", json!({ "url": "https://squig.link/" }));
    c.check(
        "settings: Offline stops every connection, is saved and told to every window, and no website opens",
        online
            && k.studio.lists.net().offline()
            && saved(&k, "offline") == json!(true)
            && told == [json!({ "offline": false }), json!({ "offline": true })]
            && refused == Err("Offline: untick Offline in Settings to open websites".to_owned())
            && k.shell.asked().is_empty(),
        &(&told, &refused),
    );
    c.done();
}

#[test]
fn the_windows_own_settings() {
    let mut c = testkit::checks();
    let k = kit("settings ui");
    k.events.clear();
    k.must("app_set_ui", json!({ "key": "page", "value": "profiles" }));
    k.must("app_set_ui", json!({ "key": "graph", "value": { "view": "rel", "hidden": ["meas"] } }));
    k.must("app_set_ui", json!({ "key": "graph", "value": { "y": "40" } }));
    k.must("app_set_ui", json!({ "key": "listen", "value": { "vol": -10 } }));
    k.must("app_set_ui", json!({ "key": "picker", "value": { "target": { "rig": "5128", "site": "app" } } }));
    k.must("app_set_ui", json!({ "key": "live_graph_place", "value": [10, 20, 300, 200] }));
    let wrong = [
        k.ask("app_set_ui", json!({ "key": "page", "value": "elsewhere" })),
        k.ask("app_set_ui", json!({ "key": "live_graph_place", "value": [1, 2] })),
        k.ask("app_set_ui", json!({ "key": "profiles", "value": {} })),
    ];
    let ui = state(&k)["ui"].clone();
    c.check(
        "settings: the window's own settings are saved without telling the other windows, and wrong values refused",
        k.events.of("switcher").is_empty()
            && state(&k)["page"] == json!("profiles")
            && ui["graph"] == json!({ "view": "rel", "y": "40", "channels": false, "hidden": ["meas"] })
            && ui["listen"]["vol"] == json!(-10)
            && ui["picker"]["target"]["rig"] == json!("5128")
            && ui["picker"]["target"]["site"] == json!("")
            && ui["live_graph_place"] == json!([10.0, 20.0, 300.0, 200.0])
            && wrong.iter().all(Result::is_err),
        &(&ui, &wrong),
    );
    let odd: Value = base::pyjson::loads(
        r#"{"view": "sideways", "y": 40, "channels": 1, "hidden": ["target", 5], "vol": "loud", "tone": 2, "src": "file", "tone_to": 30000}"#,
    )
    .unwrap();
    let (graph, listen) = (graph_of(Some(&odd)), listen_of(Some(&odd)));
    c.check(
        "settings: a saved value of the wrong kind reads as its default, one out of range as the nearest end, and a \
         saved “Your audio file…” as music",
        (graph.view.as_str(), graph.y.as_str(), graph.channels, graph.hidden.len()) == ("abs", "auto", true, 1)
            && (listen.vol, listen.src.as_str(), listen.tone, listen.tone_to) == (-24, "music", 1.0, 20000),
        &(&graph, &listen),
    );
    c.done();
}

#[test]
fn your_files_folder() {
    let mut c = testkit::checks();
    let k = kit("settings files");
    let root = k.studio.places.root.clone();
    write(&root.join("Targets").join("mine.csv"), b"20,0\r\n20000,0\r\n");
    let inside = k.must("files_folder_check", json!({ "folder": k.studio.places.program.join("x").to_string_lossy() }));
    let new = k.folder.parent().unwrap().join("moved files");
    let count = k.must("files_folder_count", json!({ "folder": new.to_string_lossy() }));
    let same = k.must("files_folder_count", json!({ "folder": root.to_string_lossy() }));
    let moved = k.must("files_folder_change", json!({ "folder": new.to_string_lossy(), "move": true }));
    c.check(
        "settings: Change… of your files' folder says why a folder can't be used, counts what would move, moves it, \
         saves the folder and asks for the restart",
        inside
            .as_str()
            .is_some_and(|w| w.starts_with("That folder is inside the AutoEQ Studio installation directory"))
            && count == json!({ "same": false, "count": 1 })
            && same == json!({ "same": true, "count": 0 })
            && moved["moved"] == json!({ "moved": 1, "renamed": 0, "highest": 0 })
            && moved["restart"] == json!(true)
            && new.join("Targets").join("mine.csv").is_file()
            && saved(&k, "files_folder") == json!(new.to_string_lossy()),
        &(&inside, &count, &moved),
    );
    k.must("files_open_folder", json!({}));
    let asked = k.shell.asked();
    c.check(
        "settings: Your files' Open the folder makes it when missing and opens it",
        root.is_dir() && asked == [winsys::programs::Asked::Open { target: root.to_string_lossy().into_owned() }],
        &asked,
    );
    c.done();
}

// ---------------------------------------------------------------- Features

fn dict(v: J) -> Dict {
    match Value::from(v) {
        Value::Dict(d) => d,
        _ => Dict::new(),
    }
}

#[test]
fn the_settings_selection() {
    let mut c = testkit::checks();
    let read = |v: J| {
        let f = features_of(&dict(v));
        (f.mode, f.on)
    };
    c.check(
        "features: no setting, or one that isn't a selection, reads as Advanced",
        read(json!({})) == ("advanced".to_owned(), vec![])
            && read(json!({ "features": "x" })).0 == "advanced"
            && read(json!({ "features": { "mode": "expert" } })).0 == "advanced",
        &read(json!({})),
    );
    c.check(
        "features: Custom's keys that aren't features are left out",
        read(json!({ "features": { "mode": "custom", "on": ["history", "nothing"] } }))
            == ("custom".to_owned(), vec!["history".to_owned()]),
        &"",
    );
    c.check(
        "features: a selection kept with Sliders still loads, without it",
        read(json!({ "features": { "mode": "custom", "on": ["sliders", "trace"] } }))
            == ("custom".to_owned(), vec!["trace".to_owned()]),
        &"",
    );
    let defaults = |v: J| features_of(&dict(v)).defaults;
    c.check(
        "features: the tick for the values of hidden features is read as kept, and is ticked with none kept",
        defaults(json!({}))
            && !defaults(json!({ "features": { "defaults": false } }))
            && defaults(json!({ "features": { "defaults": "yes" } })),
        &"",
    );
    let pair = json!({ "simple": false, "custom": false });
    c.check(
        "features: the pair of ticks that 1.7.11 to 1.7.13 kept reads as Custom's when Custom is the selection, else as \
         ticked",
        !defaults(json!({ "features": { "mode": "custom", "defaults": pair } }))
            && defaults(json!({ "features": { "mode": "custom", "defaults": { "custom": true } } }))
            && defaults(json!({ "features": { "mode": "simple", "defaults": pair } }))
            && defaults(json!({ "features": { "mode": "custom", "defaults": { "custom": "yes" } } })),
        &"",
    );
    let keys: std::collections::HashSet<&str> = studio::settings::FEATURES.iter().map(|(k, _, _)| *k).collect();
    let names: std::collections::HashSet<&str> = studio::settings::FEATURES.iter().map(|(_, n, _)| *n).collect();
    c.check(
        "features: each feature has a key and a name of its own",
        keys.len() == studio::settings::FEATURES.len() && names.len() == keys.len(),
        &keys.len(),
    );
    let parts: Vec<(&str, Vec<&str>)> = studio::settings::FEATURES
        .chunk_by(|a, b| a.2 == b.2)
        .map(|p| (p[0].2, p.iter().map(|f| f.1).collect()))
        .collect();
    c.check(
        "features: the 14 features by their names, each under its part of the app (SH-FE-02)",
        parts
            == [
                (
                    "Target and Measurement",
                    vec!["Adjust", "Other measurements of this model", "Sources (in Find)", "Trace a graph image"],
                ),
                ("Graph", vec!["View, Y range, Channels and Files", "History"]),
                ("EQ method", vec!["Manual", "Settings"]),
                (
                    "Your result",
                    vec!["The handles on the EQ graph", "All results", "Keep to compare", "Update a profile"],
                ),
                ("Listen", vec!["Blind test"]),
                ("Profiles", vec!["Edit in Make an EQ"]),
            ],
        &parts,
    );
    c.done();
}

/// The graph's views as saved (a hidden feature's value of the app's settings), and what is put aside.
fn views(k: &Kit) -> (J, J) {
    let g = saved(k, "graph");
    (g["view"].clone(), saved(k, "features_kept"))
}

#[test]
fn a_hidden_features_value_is_its_default() {
    let mut c = testkit::checks();
    let k = kit("features kept");
    let set = |a: J| k.must("features_set", a);
    set(json!({ "mode": "advanced" }));
    k.must("app_set_ui", json!({ "key": "graph", "value": { "view": "rel", "channels": false } }));
    set(json!({ "mode": "advanced" }));
    c.check(
        "kept values: a value of a feature in sight stays as it is",
        views(&k).0 == json!("rel") && !views(&k).1.as_object().is_some_and(|o| o.contains_key("eq graph")),
        &views(&k),
    );
    set(json!({ "mode": "simple" }));
    let f = saved(&k, "features");
    c.check(
        "kept values: Simple, ticked at the start, puts the default in use and your value aside, in the settings; a \
         default one is not put aside",
        views(&k) == (json!("abs"), json!({ "eq graph": { "view": "rel" } }))
            && f == json!({ "mode": "simple", "on": [], "defaults": true }),
        &(views(&k), &f),
    );
    k.must("app_set_ui", json!({ "key": "graph", "value": { "view": "rel" } }));
    set(json!({ "mode": "simple" }));
    c.check(
        "kept values: a hidden value changed again is the default again, and the first one put aside stays",
        views(&k) == (json!("abs"), json!({ "eq graph": { "view": "rel" } })),
        &views(&k),
    );
    let custom = set(json!({ "mode": "custom", "on": ["trace"] }));
    c.check(
        "kept values: Custom, ticked as Simple was, keeps the value of a feature that it hides aside",
        views(&k) == (json!("abs"), json!({ "eq graph": { "view": "rel" } }))
            && custom["features"]["defaults"] == json!(true),
        &views(&k),
    );
    let cleared = set(json!({ "defaults": false }));
    c.check(
        "kept values: the box cleared brings your value back, with the feature still hidden",
        views(&k) == (json!("rel"), json!({}))
            && cleared["features"]["mode"] == json!("custom")
            && saved(&k, "features")["defaults"] == json!(false),
        &(views(&k), &cleared),
    );
    set(json!({ "mode": "simple" }));
    c.check(
        "kept values: Simple, the box still cleared, keeps your value in use",
        views(&k) == (json!("rel"), json!({})),
        &views(&k),
    );
    set(json!({ "defaults": true }));
    c.check(
        "kept values: the box ticked while Simple is in use puts your value aside at once",
        views(&k) == (json!("abs"), json!({ "eq graph": { "view": "rel" } })),
        &views(&k),
    );
    let again = crate::kit::open(&k.folder, Setup { settings: None, ..Setup::default() });
    again.must("features_set", json!({ "mode": "advanced" }));
    c.check(
        "kept values: a value put aside comes back at a later start too",
        views(&again) == (json!("rel"), json!({})),
        &views(&again),
    );
    c.done();
}

/// The first number of a value (a setting that is a number or a list of them).
fn num(v: &J) -> Option<f64> {
    v.as_f64().or_else(|| v.get(0).and_then(J::as_f64))
}

#[test]
fn make_an_eqs_values_put_aside() {
    let mut c = testkit::checks();
    let k = kit("features eq values");
    let mut s = serde_json::to_value(k.studio.load_settings().unwrap()).unwrap();
    let default = (num(&s["target_adjust"]["tilt"]), num(&s["best_fit"]["q_max"]));
    s["target_adjust"]["tilt"] = json!(-0.5);
    s["best_fit"]["q_max"] = json!([3.0]);
    s["auto"]["manual"] = json!(["best_fit.q_max"]);
    let simple = k.must("features_set", json!({ "mode": "simple", "settings": s }));
    let got = &simple["settings"];
    let kept = saved(&k, "features_kept");
    c.check(
        "kept values: hidden, the target adjustments and Settings' own values are Make an EQ's defaults, and yours are \
         put aside",
        (num(&got["target_adjust"]["tilt"]), num(&got["best_fit"]["q_max"])) == default
            && got["auto"]["manual"] == json!([])
            && simple["changed"] == json!(["eq adjust", "eq settings"])
            && num(&kept["eq adjust"]["tilt"]) == Some(-0.5)
            && num(&kept["eq settings"]["values"]["best_fit.q_max"]) == Some(3.0),
        &(&got["target_adjust"], &got["best_fit"]["q_max"], &kept),
    );
    // (another EQ app chosen meanwhile: its layout, sliders and file types stay when Settings shows)
    let mut s2 = got.clone();
    s2["export"]["graphic"] = json!(!s["export"]["graphic"].as_bool().unwrap_or(false));
    let hidden = k.must("features_set", json!({ "mode": "simple", "settings": s2 }));
    let forgotten = {
        k.must("features_set", json!({ "app_chosen": true, "settings": hidden["settings"] }));
        saved(&k, "features_kept")["eq settings"]["values"].clone()
    };
    c.check(
        "kept values: a forgotten value does not come back",
        !forgotten.as_object().is_some_and(|v| v.contains_key("export.graphic"))
            && forgotten["best_fit.q_max"] == json!([3.0]),
        &forgotten,
    );
    let back = k.must("features_set", json!({ "mode": "advanced", "settings": hidden["settings"] }));
    let got = &back["settings"];
    c.check(
        "kept values: shown again, the target adjustments and Settings' own values are yours again",
        num(&got["target_adjust"]["tilt"]) == Some(-0.5)
            && num(&got["best_fit"]["q_max"]) == Some(3.0)
            && got["auto"]["manual"] == json!(["best_fit.q_max"])
            && saved(&k, "features_kept") == json!({}),
        &(&got["target_adjust"], &got["auto"], &saved(&k, "features_kept")),
    );
    c.done();
}

#[test]
fn a_layout_an_older_version_put_aside() {
    let mut c = testkit::checks();
    // (Settings hidden on Simple; its values as an older version put them aside: it had a control for the layout)
    let aside = |name: &str| {
        let values = json!({ "best_fit.layout": "graphic_10", "best_fit.q_max": [3.0], "export.graphic": true });
        let settings = json!({
            "hotkey": "F13", "onoff_hotkey": "F14",
            "features": { "mode": "simple", "on": [], "defaults": true },
            "features_kept": { "eq settings": { "enabled": true, "manual": ["best_fit.q_max"], "values": values } },
        });
        kit_with(name, Setup { settings: Some(settings), ..Setup::default() })
    };
    let eq = |v: &J| {
        let s = &v["settings"];
        (
            s["eq_app"].clone(),
            s["best_fit"]["layout"].clone(),
            num(&s["best_fit"]["q_max"]),
            s["export"]["graphic"].clone(),
        )
    };
    let k = aside("features old layout");
    let s = serde_json::to_value(k.studio.load_settings().unwrap()).unwrap();
    let shown = k.must("features_set", json!({ "mode": "advanced", "settings": s }));
    let hidden = k.must("features_set", json!({ "mode": "simple", "settings": shown["settings"] }));
    let again = k.must("features_set", json!({ "mode": "advanced", "settings": hidden["settings"] }));
    let ten = json!("other_graphic_10");
    c.check(
        "kept values: a layout put aside by an older version comes back as its entry of Your EQ app when no app is chosen, \
         and stays that with Settings hidden and shown again (EQ-FEAT-04)",
        s["eq_app"] == json!("")
            && eq(&shown) == (ten.clone(), json!("graphic_10"), Some(3.0), json!(true))
            && eq(&hidden).0 == ten
            && eq(&hidden).1 == json!("graphic_10")
            && eq(&hidden).2 != Some(3.0)
            && eq(&again) == eq(&shown),
        &(eq(&shown), eq(&hidden), eq(&again)),
    );
    // (Your EQ app chosen while Settings is hidden, as the page asks for it: a listed app's own values stay)
    let k = aside("features app chosen");
    let mut chosen = s.clone();
    chosen["eq_app"] = json!("fxsound");
    chosen["best_fit"]["layout"] = json!("app:fxsound");
    chosen["export"]["graphic"] = json!(false);
    k.must("features_set", json!({ "app_chosen": true, "settings": chosen }));
    let shown = k.must("features_set", json!({ "mode": "advanced", "settings": chosen }));
    c.check(
        "kept values: Your EQ app chosen while Settings is hidden keeps its layout and file types when Settings shows, \
         and your other values are back (EQ-FEAT-04)",
        eq(&shown) == (json!("fxsound"), json!("app:fxsound"), Some(3.0), json!(false)),
        &eq(&shown),
    );
    c.done();
}
