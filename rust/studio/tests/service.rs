//! Make an EQ's commands as the page makes them (tests\eq\test_service.py, ported): the files, the curves, the
//! automatic settings, runs (a second one refused, cancelled), EQ files saved, files added, moved and removed, and
//! wrong requests answered with plain words, never opening anything; and the direct calls of its other checks. The
//! answers are compared with python-final's (tests\fixtures\service.json, rust\tools\record_service_fixtures.py):
//! words exactly, maths within 1e-6.
//!
//! The requests of the chain run in order in one test on one studio, sharing the settings S (eq_state's, with 2
//! worker cores) that they change along the way, as the Python module's chain did. The checks of Which measurement,
//! EQs to compare and /api/db/entry are R26a's (cmp_*, listen_*, db_entry).

mod common;

use common::{curve, differ, dropped, every_format, filters, fx, only, small, studio, without};
use serde_json::{Value as J, json};

#[test]
fn the_requests_in_order() {
    let mut c = testkit::checks();
    let t = studio("the requests in order");
    let fx = fx();

    // ------------------------------------------------------------ starts, state
    let st = t.ask("eq_state", json!({}));
    let ok = st.as_ref().is_ok_and(|s| {
        s["inputs"]["active_target"].as_str().is_some_and(|a| !a.is_empty())
            && s["inputs"]["measurements"].as_array().is_some_and(|m| !m.is_empty())
    });
    c.check("requests: starts, state", ok, &st.as_ref().err());
    let st = t.plain(&st.unwrap_or_default());
    let theirs = &fx["state"];
    let mut limits = st["limits"].clone();
    limits["performance.cores"]["max"] = theirs["limits"]["performance.cores"]["max"].clone();
    let groups = J::Array(st["database_groups"].as_array().cloned().unwrap_or_default());
    let found: Vec<String> = [
        differ("settings", &st["settings"], &theirs["settings"], 0.0),
        differ("defaults", &st["defaults"], &theirs["defaults"], 0.0),
        differ("limits", &limits, &theirs["limits"], 0.0),
        differ("limit_pairs", &st["limit_pairs"], &theirs["limit_pairs"], 0.0),
        differ("auto_paths", &st["auto_paths"], &theirs["auto_paths"], 0.0),
        differ("modes", &st["modes"], &theirs["modes"], 0.0),
        differ("inputs", &st["inputs"], &theirs["inputs"], 0.0),
        differ("layouts", &st["layouts"], &theirs["layouts"], 0.0),
        differ("eq_apps", &st["eq_apps"], &theirs["eq_apps"], 0.0),
        differ("database_sites", &st["database_sites"], &theirs["database_sites"], 0.0),
        differ("database_groups", &groups, &theirs["database_groups"], 0.0),
        differ("rigs", &st["rigs"], &theirs["rigs"], 0.0),
        differ("rig_notes", &st["rig_notes"], &theirs["rig_notes"], 0.0),
        differ("unit_convs", &st["unit_convs"], &theirs["unit_convs"], 1e-6),
        differ("output_dir", &st["output_dir"], &theirs["output_dir"], 0.0),
        differ("downloads_dir", &st["downloads_dir"], &theirs["downloads_dir"], 0.0),
    ]
    .into_iter()
    .filter(|d| !d.is_empty())
    .collect();
    c.check(
        "state: the settings, their limits, pairs and choices, your files with their rigs, the layouts, EQ apps, \
         databases and rigs are python-final's",
        found.is_empty(),
        &found,
    );
    let last = |v: &J| -> Vec<String> {
        v.as_array()
            .into_iter()
            .flatten()
            .filter_map(|p| p.as_str())
            .map(|p| p.rsplit('\\').next().unwrap_or("").to_owned())
            .collect()
    };
    c.check(
        "state: This PC's usual folders are your Downloads, Documents, Desktop and Music, as python-final's",
        last(&st["library_defaults"]) == last(&theirs["library_defaults"])
            && st["home"].as_str().is_some_and(|h| !h.is_empty()),
        &(&st["library_defaults"], &st["home"]),
    );

    let mut s = st["settings"].clone();
    s["performance"]["cores"] = json!(2);
    let saved = t.ask("eq_save_settings", json!({ "settings": s }));
    c.check(
        "state: the settings saved answer the lists of your files",
        saved
            .as_ref()
            .is_ok_and(|a| differ("", &t.plain(&a["inputs"]), &fx["settings_saved"]["inputs"], 0.0).is_empty()),
        &saved,
    );

    // ------------------------------------------------------------ the curves, the analysis, the automatic values
    let cv = t.ask("eq_curves", json!({ "settings": s, "seq": 7 }));
    c.check(
        "requests: curves with the error without EQ",
        cv.as_ref().is_ok_and(|a| a["no_eq_rms"].as_f64().is_some_and(|r| r > 0.0)),
        &cv.as_ref().err(),
    );
    let cv = cv.unwrap_or_default();
    let theirs = &fx["curves"];
    let mut rig = only(
        &cv["rig"],
        &theirs["rig"].as_object().map(|o| o.keys().map(String::as_str).collect::<Vec<_>>()).unwrap_or_default(),
    );
    rig =
        J::Object(theirs["rig"].as_object().into_iter().flatten().map(|(k, _)| (k.clone(), rig[k].clone())).collect());
    let found: Vec<String> = [
        differ("curves", &without(&cv, &["seq", "rig"]), &without(theirs, &["rig"]), 1e-6),
        differ("rig", &rig, &theirs["rig"], 0.0),
    ]
    .into_iter()
    .filter(|d| !d.is_empty())
    .collect();
    c.check(
        "curves: the measurement, the target, each channel and the error without EQ are python-final's (1e-6); the \
         names, the rig note and the request's number",
        found.is_empty() && cv["seq"] == json!(7),
        &found,
    );

    let an = t.ask("eq_analysis", json!({ "settings": s }));
    c.check(
        "requests: the automatic settings' analysis",
        an.as_ref().is_ok_and(|a| a["band_top"].as_i64().is_some_and(|b| b > 0)),
        &an,
    );
    let an = an.unwrap_or_default();
    let d = differ("analysis", &an, &fx["analysis"], 1e-6);
    c.check("analysis: every figure and its key are python-final's", d.is_empty(), &d);

    let auto = t.ask("eq_auto", json!({ "settings": s, "analysis": an }));
    c.check(
        "requests: automatic settings with a time estimate",
        auto.as_ref().is_ok_and(|a| {
            a["values"].as_object().is_some_and(|v| !v.is_empty()) && a["seconds"].as_f64().is_some_and(|x| x > 0.0)
        }),
        &auto,
    );
    let auto = auto.unwrap_or_default();
    let keys = ["enabled", "values", "notes", "manual", "search", "short"];
    // (2.0 counts the shelves in Settings to try: 1.7.17's "1 to 32 filters" left out this run's low shelf)
    let mut theirs = only(&fx["auto"], &keys);
    let words = [("search", "up to 32 filters", "up to 33 filters"), ("short", "1 to 32 filters", "2 to 33 filters")];
    for (key, was, now) in words {
        theirs[key] = json!(theirs[key].as_str().unwrap_or("").replace(was, now));
    }
    let d = differ("auto", &only(&auto, &keys), &theirs, 0.0);
    c.check(
        "automatic settings: the values, their reasons and Settings to try's words are python-final's",
        d.is_empty(),
        &d,
    );

    // ------------------------------------------------------------ a run, a second one refused, Cancel
    let s = every_format(small(s));
    let started = t.ask("run_start", json!({ "mode": "best_fit", "settings": s }));
    let id = started.as_ref().map(|a| a["id"].clone()).unwrap_or_default();
    let end = t.ended(&id, testkit::seconds(120.0));
    let state = t.must("run_state", json!({}));
    let res = &state["result"];
    let picked = res["pick"].as_u64().and_then(|p| res["results"].get(p as usize)).map(|r| r["filters"].clone());
    c.check(
        "requests: best_fit run",
        end.is_some()
            && state["status"] == "done"
            && picked.as_ref().and_then(J::as_array).is_some_and(|f| !f.is_empty()),
        &(&end, &state["status"], &state["message"]),
    );
    c.check(
        "requests: a run's result names the IEM, target and files it was made for (the page may show another by then)",
        res["device"] == cv["name"]
            && res["target_name"] == cv["target_name"]
            && res["meas_files"] == cv["channel_names"]
            && res["target_file"] == fx["state"]["inputs"]["active_target"],
        &only(res, &["device", "target_name", "meas_files", "target_file"]),
    );
    let progress = t.events.of("run-progress");
    c.check(
        "runs: the progress goes to the page as it runs (\"Loading files…\", then the fits' line) and the end once",
        progress.first().is_some_and(|p| p["message"] == "Loading files…" && p["id"] == id)
            && progress.iter().any(|p| p["message"].as_str().is_some_and(|m| m.starts_with("Best fit")))
            && t.events.of("run-ended").iter().filter(|e| e["id"] == id).count() == 1,
        &progress,
    );

    let mut big = s.clone();
    big["best_fit"]["filter_counts"] = json!((8..17).collect::<Vec<_>>());
    big["best_fit"]["q_max"] = json!([2, 3, 5]);
    let first = t.ask("run_start", json!({ "mode": "best_fit", "settings": big }));
    let second = studio::eq::call(&t.studio, "run_start", json!({ "mode": "best_fit", "settings": big }));
    c.check(
        "requests: a second run at once is refused",
        matches!(&second, Err(studio::contract::CmdError::Busy { words }) if words == "Another EQ calculation is already in progress"),
        &second,
    );
    let id = first.as_ref().map(|a| a["id"].clone()).unwrap_or_default();
    let under_way = t.events.wait_for("run-progress", testkit::seconds(60.0), |p| {
        p["id"] == id && p["message"].as_str().is_some_and(|m| m.starts_with("Best fit"))
    });
    let t0 = std::time::Instant::now();
    t.must("run_cancel", json!({}));
    let end = t.ended(&id, testkit::seconds(10.0));
    let took = t0.elapsed();
    c.check(
        "requests: Cancel stops a run at once",
        under_way.is_some()
            && end.as_ref().is_some_and(|e| e["status"] == "cancelled" && e["message"] == "Canceled")
            && took < testkit::seconds(1.0),
        &(&end, took),
    );

    // ------------------------------------------------------------ saving
    let r = t.ask(
        "eq_export",
        json!({ "settings": s, "filters": filters(), "preamp": -3, "name": "Selftest - best fit 2f" }),
    );
    let r = t.plain(&r.unwrap_or_else(|e| json!({ "error": e })));
    let theirs = &fx["export"];
    let written: Vec<&String> = r["written"].as_object().map(|w| w.keys().collect()).unwrap_or_default();
    c.check(
        "requests: filter files saved in every format",
        written.len() == 8 && exports::FORMATS.iter().all(|f| written.iter().any(|w| w == f)),
        &r,
    );
    let mut bytes = Vec::new();
    for (fmt, p) in r["written"].as_object().into_iter().flatten() {
        let real = std::fs::read(p.as_str().unwrap_or("").replace("{studio}", &t.folder.to_string_lossy()))
            .unwrap_or_default();
        let want = &theirs["files"][fmt];
        let same = match want.get("latin1").and_then(J::as_str) {
            Some(text) => real.iter().map(|b| char::from(*b)).collect::<String>() == text,
            None => want["bytes"].as_u64() == Some(real.len() as u64),
        };
        if !same {
            bytes.push(fmt.clone());
        }
    }
    let d = differ("export", &r, &theirs["answer"], 0.0);
    c.check(
        "save: every file's name, its bytes, the pre-amp and the notes are python-final's",
        d.is_empty() && bytes.is_empty(),
        &(d, bytes),
    );

    let own =
        json!({ "settings": s, "filters": filters(), "preamp": -3, "name": "My: EQ?", "formats": ["apo", "poweramp"] });
    let one = filters()[0].clone();
    let answers: Vec<J> = [
        own.clone(),
        json!({ "settings": s, "filters": [one], "preamp": -3, "name": "My: EQ?", "formats": ["apo", "poweramp"] }),
        json!({ "settings": s, "filters": [one], "preamp": -3, "name": "My: EQ?", "formats": ["apo"], "replace": true }),
    ]
    .into_iter()
    .map(|a| t.plain(&t.ask("eq_export", a).unwrap_or_else(|e| json!({ "error": e }))))
    .collect();
    let kept = std::fs::read_to_string(t.folder.join("Saved EQs").join("My_ EQ_ - filters.txt")).unwrap_or_default();
    let d = differ("own name", &J::Array(answers.clone()), &fx["own_name"], 0.0);
    c.check(
        "requests: your own file name names the files (made safe); an existing file is only replaced when you say so",
        d.is_empty() && !kept.contains("3000"),
        &(d, answers),
    );

    let text = t.ask("eq_copy", json!({ "settings": s, "filters": filters(), "preamp": -3 }));
    c.check(
        "requests: filters as text",
        text.as_ref().is_ok_and(|a| a["apo"].as_str().is_some_and(|x| x.starts_with("Preamp: -3.0 dB"))),
        &text,
    );
    let text = text.unwrap_or_default();
    c.check(
        "copy: Equalizer APO's text and its pre-amp are python-final's, and the text is what the clipboard holds",
        text["apo"] == fx["text"]["apo"]
            && text["preamp"] == fx["text"]["preamp"]
            && winsys::clipboard::Clipboard::text(&*t.clipboard)
                .is_some_and(|c| text["apo"].as_str() == Some(c.as_str())),
        &text,
    );

    // ------------------------------------------------------------ files added, moved, removed
    let added = t.ask(
        "files_add",
        json!({ "kind": "auto", "name": "Selftest target.txt", "content": dropped(), "settings": s }),
    );
    let added = t.plain(&added.unwrap_or_else(|e| json!({ "error": e })));
    c.check(
        "requests: a dropped target (decimal commas) is added and used",
        added["kind"] == "target" && added["inputs"]["active_target"] == "Selftest target.txt",
        &added,
    );
    let moved =
        t.ask("files_move", json!({ "kind": "target", "name": "Selftest target.txt", "settings": added["settings"] }));
    let moved = t.plain(&moved.unwrap_or_else(|e| json!({ "error": e })));
    c.check(
        "requests: moved to the measurements",
        moved["inputs"]["measurements"]
            .as_array()
            .is_some_and(|m| m.iter().any(|x| x["name"] == "Selftest target.txt")),
        &moved,
    );
    let removed = t.plain(
        &t.ask("files_remove", json!({ "kind": "measurement", "names": ["Selftest target.txt"], "settings": s }))
            .unwrap_or_default(),
    );
    let theirs = &fx["dropped"];
    // (python-final left the measurement in use ticked beside the file moved in, and averaged the two; the owner,
    // 2026-12-22: the file moved is the one in use)
    let mut want_moved = only(&theirs[1], &["name", "inputs"]);
    let mut left_out = Vec::new();
    for m in want_moved["inputs"]["measurements"].as_array_mut().into_iter().flatten() {
        let in_use = m["name"] == "Selftest target.txt";
        m["included"] = json!(in_use);
        if !in_use {
            left_out.push(m["name"].clone());
        }
    }
    want_moved["inputs"]["device"] = json!("Selftest target");
    let mut want_files = theirs[1]["settings"]["files"].clone();
    want_files["excluded"] = J::Array(left_out);
    let found: Vec<String> = [
        differ(
            "added",
            &only(&added, &["kind", "name", "names", "inputs"]),
            &only(&theirs[0], &["kind", "name", "names", "inputs"]),
            0.0,
        ),
        differ("added settings", &added["settings"]["files"], &theirs[0]["settings"]["files"], 0.0),
        differ("moved", &only(&moved, &["name", "inputs"]), &want_moved, 0.0),
        differ("moved settings", &moved["settings"]["files"], &want_files, 0.0),
        differ("removed", &removed, &theirs[2], 0.0),
    ]
    .into_iter()
    .filter(|d| !d.is_empty())
    .collect();
    c.check(
        "files: an add, a move and a delete answer as python-final's (names, the file choice, the lists), but a file \
         moved to Measurements is the only one in use",
        found.is_empty(),
        &found,
    );

    let lr = |r_db: i32| {
        json!([{ "name": "Selftest set L.txt", "content": dropped() },
               { "name": "Selftest set R.txt", "content": dropped().replace(";8", &format!(";{r_db}")) }])
    };
    let first = t.ask("files_add", json!({ "kind": "measurement", "files": lr(7), "settings": s }));
    let r = t.ask("files_add", json!({ "kind": "measurement", "files": lr(6), "settings": s }));
    let names = |a: &Result<J, String>| a.as_ref().map(|a| a["names"].clone()).unwrap_or_default();
    c.check(
        "requests: several files added as one set get one number when a name is taken (one device)",
        names(&r) == json!(["Selftest set (2) L.txt", "Selftest set (2) R.txt"])
            && json!([names(&first), names(&r)])
                == fx["set"]
                    .as_array()
                    .map(|a| J::Array(a.iter().map(|x| x["names"].clone()).collect()))
                    .unwrap_or_default(),
        &r,
    );

    // ------------------------------------------------------------ wrong requests
    let unknown = t.ask("nope", json!({}));
    c.check("requests: unknown address", unknown.as_ref().is_err_and(|e| e == "Unknown nope"), &unknown);
    for (command, route) in [("files_use", "/api/use"), ("eq_preview", "/api/preview")] {
        let r = t.ask(command, json!({ "src": "pc" }));
        c.check(
            &format!("requests: {route} without its id answers “Missing id”, no quote marks around the field"),
            r.as_ref().is_err_and(|e| e == "Missing id" && fx["missing_id"][route]["error"] == "Missing id"),
            &r,
        );
    }
    let not_dict = t.ask("files_move", json!(["not", "a", "dict"]));
    c.check(
        "requests: a body that isn't a dict is read as empty (a missing field is named)",
        not_dict.as_ref().is_err_and(|e| {
            e == "Internal error: missing file type (target or measurement)" && fx["not_a_dict"]["error"] == *e
        }),
        &not_dict,
    );
    let no_kind = t.ask("files_move", json!({ "settings": s }));
    c.check("requests: missing field named", no_kind.as_ref().is_err_and(|e| fx["no_kind"]["error"] == *e), &no_kind);
    // (the fourth route, /api/listen, is listen_list of Make an EQ's windows: python-final's answer is in their fixture)
    let wrong: Vec<String> = ["files_add", "files_remove", "files_move", "listen_list"]
        .iter()
        .map(|cmd| {
            let bad = json!({ "kind": "measurement", "name": 5, "names": 4, "content": 9 });
            studio::eq_windows::call(&t.studio, cmd, bad).err().map(|e| e.to_string()).unwrap_or_default()
        })
        .collect();
    let windows = testkit::fixture(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures").join("service_windows.json"),
    );
    let listen_said = windows.get("listen").and_then(|l| l.get("wrong_kinds")).and_then(|w| w.get("error"));
    c.check(
        "requests: wrong kinds of values get plain messages",
        wrong == ["Missing name", "Missing names", "Missing name", "Missing device"]
            && json!(wrong[..3]) == fx["wrong_kinds"]
            && listen_said.and_then(|w| w.as_str()) == Some(wrong[3].as_str()),
        &wrong,
    );
    let refused = t.ask("eq_open_folder", json!({ "path": "C:\\Windows" }));
    c.check(
        "requests: opens nothing outside its folder",
        refused.as_ref().is_err_and(|e| e == "Cannot open folder: not an AutoEQ Studio folder"),
        &refused,
    );
    let inside = t.folder.join("app").join("start.py");
    let by_path = t.ask("eq_open_folder", json!({ "path": inside.to_string_lossy() }));
    c.check("requests: opens no file by path (a program could start)", by_path.is_err(), &by_path);
    let none: Vec<bool> = [json!({}), json!({ "what": { "a": 1 } }), json!({ "path": "" })]
        .into_iter()
        .map(|b| t.ask("eq_open_folder", b).is_err_and(|e| fx["open_refused"][1]["error"] == e))
        .collect();
    c.check(
        "requests: opens nothing when no folder is named",
        none == [true, true, true] && t.shell.asked().is_empty(),
        &(none, t.shell.asked()),
    );
    let opened = t.ask("eq_open_folder", json!({ "what": "output" }));
    c.check(
        "the Saved EQs folder: made when missing and opened with Windows (recorded here, never done)",
        opened.is_ok()
            && t.shell.asked()
                == [winsys::programs::Asked::Open {
                    target: t.folder.join("Saved EQs").to_string_lossy().into_owned(),
                }],
        &(opened, t.shell.asked()),
    );
    let downloads = t.studio.places.downloads.clone();
    let none_yet = !downloads.exists();
    let opened = t.ask("eq_open_folder", json!({ "what": "downloads" }));
    c.check(
        "sources: Open the downloads folder makes the app's downloads folder when missing and opens it (EW-S28)",
        opened.is_ok()
            && none_yet
            && downloads.is_dir()
            && t.shell.asked().last()
                == Some(&winsys::programs::Asked::Open { target: downloads.to_string_lossy().into_owned() })
            && t.shell.asked().len() == 2,
        &(opened, none_yet, t.shell.asked()),
    );
    c.done();
}

#[test]
fn a_folder_that_cannot_be_made() {
    let mut c = testkit::checks();
    let t = studio("a blocked folder");
    let folder = t.folder.join("Saved EQs");
    base::files::write_atomic(&folder, b"a file in the folder's place").unwrap();
    let refused = t.ask("eq_open_folder", json!({ "what": "output" }));
    c.check(
        "the Saved EQs folder: when it can't be made, Windows' reason and the folder show",
        refused.as_ref().is_err_and(|e| e.starts_with("[WinError ") && e.ends_with("Saved EQs'")),
        &refused,
    );
    c.check("the Saved EQs folder: nothing opens then", t.shell.asked().is_empty(), &t.shell.asked());
    c.done();
}

#[test]
fn a_run_uses_only_its_own_analysis() {
    let mut c = testkit::checks();
    let t = studio("a run's own analysis");
    let mut s = t.must("eq_state", json!({}))["settings"].clone();
    s["performance"]["cores"] = json!(2);
    let an = t.must("eq_analysis", json!({ "settings": s }));
    let mut used = Vec::new();
    for analysis in [json!({ "key": "an old IEM's" }), an.clone()] {
        // (the plan's values in full, but the fit kept to a few counts by Best fit's filter counts as yours: what is
        // checked is which analysis the run takes)
        let mut run = s.clone();
        run["best_fit"]["filter_counts"] = json!([3]);
        run["auto"]["manual"] = json!(["best_fit.filter_counts"]);
        let id =
            t.must("run_start", json!({ "mode": "best_fit", "settings": run, "analysis": analysis }))["id"].clone();
        let end = t.ended(&id, testkit::seconds(120.0));
        used.push((studio::run::run_used_page_analysis(&t.studio), end.map(|e| e["status"].clone())));
    }
    c.check(
        "runs: the page's analysis of other curves isn't used (analysed again); its own is",
        used == [(Some(false), Some(json!("done"))), (Some(true), Some(json!("done")))],
        &used,
    );
    c.done();
}

#[test]
fn a_preview_unsmoothed() {
    let mut c = testkit::checks();
    let t = studio("preview unsmoothed");
    let st = t.must("eq_state", json!({}));
    let s = st["settings"].clone();
    let body = json!({ "src": "app", "kind": "target", "names": [st["inputs"]["active_target"]], "settings": s });
    let mut edited_s = s.clone();
    edited_s["site"]["smooth_level"] = json!(0);
    let usual = t.must("eq_preview", body.clone());
    let mut edited = body.clone();
    edited["settings"] = edited_s;
    let edited = t.must("eq_preview", edited);
    let mut plain = body.clone();
    plain["unsmoothed"] = json!(true);
    let plain = t.must("eq_preview", plain);
    let vals = |v: &J| v["vals"].as_array().cloned().unwrap_or_default();
    let diff = vals(&plain)
        .iter()
        .zip(vals(&usual))
        .map(|(a, b)| (a.as_f64().unwrap_or(0.0) - b.as_f64().unwrap_or(0.0)).abs())
        .fold(0.0, f64::max);
    c.check(
        "requests: a preview asked for as “unsmoothed” is not smoothed; a smoothing level in the settings changes \
         nothing (the curves' values are the app's own)",
        vals(&usual) == vals(&edited) && diff > 0.0,
        &diff,
    );
    let fx = fx();
    let found: Vec<String> = ["usual", "edited", "plain"]
        .iter()
        .zip([&usual, &edited, &plain])
        .map(|(k, ours)| differ(k, ours, &fx["preview"][*k], 1e-6))
        .filter(|d| !d.is_empty())
        .collect();
    c.check("preview: the curves are python-final's (1e-6)", found.is_empty(), &found);
    c.done();
}

#[test]
fn history_s_answer_to_a_save() {
    let mut c = testkit::checks();
    let t = studio("history's answer");
    let entry = json!({ "key": "h-1", "filters": [{ "type": "PK", "freq": 1000, "gain": -2, "q": 1 }], "site": { "smooth_level": 5 },
                        "rig_convert": false, "band": [20, 12000] });
    let h = t.must("hist_add", json!({ "entry": entry }));
    c.check(
        "history: a Save answers with the entry and the keys only; the curves' settings are kept",
        h.as_object().is_some_and(|o| o.len() == 2)
            && h["keys"] == json!(["h-1"])
            && h["entry"]["band"] == json!([20.0, 12000.0])
            && h["entry"]["rig_convert"] == json!(false)
            && h["entry"]["site"] == json!({ "smooth_level": 5 }),
        &h,
    );
    let d = differ("entry", &without(&h["entry"], &["when"]), &without(&fx()["history_add"]["entry"], &["when"]), 0.0);
    c.check("history: the entry as kept is python-final's", d.is_empty(), &d);
    let entries = t.must("hist_list", json!({}));
    let gone = t.must("hist_remove", json!({ "names": ["h-1"] }));
    let back = t.must("hist_restore", json!({ "entries": entries["entries"] }));
    let none = t.ask("hist_restore", json!({ "entries": 5 }));
    c.check(
        "history: listed, removed, put back by Undo; nothing to put back is said",
        entries["entries"].as_array().map(Vec::len) == Some(1)
            && gone["entries"] == json!([])
            && back["entries"].as_array().map(Vec::len) == Some(1)
            && none.as_ref().is_err_and(|e| e == "No history entries to restore"),
        &(gone, back, none),
    );
    let all = t.must("hist_remove", json!({ "all": true }));
    c.check("history: Clear history removes them all", all["entries"] == json!([]), &all);
    c.done();
}

#[test]
fn a_dropped_file_loses_an_old_database_record() {
    let mut c = testkit::checks();
    let t = studio("dropped file record");
    let s = t.must("eq_state", json!({}))["settings"].clone();
    let mut rec = base::pyjson::Dict::new();
    rec.insert("site".to_owned(), base::pyjson::Value::from("Fake DB"));
    rec.insert("rig".to_owned(), base::pyjson::Value::from("711"));
    t.studio.store.sources.record(&["Forget L.txt".to_owned()], &rec);
    t.must("files_add", json!({ "kind": "measurement", "name": "Forget L.txt", "content": curve(), "settings": s }));
    c.check(
        "files: a dropped file loses an old database record of its name (its rig)",
        !t.studio.store.sources.read().contains_key("Forget L.txt") && fx()["forgotten"] == json!(true),
        &t.studio.store.sources.read(),
    );
    c.done();
}

#[test]
fn use_refuses_an_unknown_as() {
    let mut c = testkit::checks();
    let t = studio("use unknown as");
    let r = t.ask("files_use", json!({ "src": "app", "kind": "measurement", "names": ["x"], "as": "Target" }));
    c.check(
        "use: an unknown \"as\" is refused (was taken for a measurement)",
        r.as_ref().is_err_and(|e| {
            e == "Internal error: missing file type (target or measurement)" && fx()["use_unknown_as"] == *e
        }),
        &r,
    );
    c.done();
}

#[test]
fn files_added_with_a_source() {
    let mut c = testkit::checks();
    let t = studio("files with a source");
    let s = t.must("eq_state", json!({}))["settings"].clone();
    let hangout = "https://graph.hangout.audio/iem/5128/";
    let src = json!({ "site_url": hangout, "site": "Hangout.Audio IEMs (Crinacle, 5128)", "name": "Truthear Gate",
                      "link": format!("{hangout}?share=Gate"), "tag": "Hangout 5128", "id": "x" });
    let fx = fx();
    let records = &fx["sources"]["records"];
    let r = t.must("files_add", json!({ "kind": "measurement", "files": [{ "name": "Traced one.txt", "content": curve() }], "settings": s, "source": src }));
    let rec = serde_json::to_value(t.studio.store.sources.read().get("Traced one.txt")).unwrap_or_default();
    c.check(
        "service: /api/files/add with a source records it (its six keys only)",
        r["names"] == json!(["Traced one.txt"])
            && rec == json!({ "site_url": hangout, "site": src["site"], "name": "Truthear Gate" })
            && rec == records["one"],
        &rec,
    );
    let mut old = base::pyjson::Dict::new();
    for (k, v) in src.as_object().unwrap() {
        old.insert(k.clone(), base::pyjson::Value::from(v.as_str().unwrap_or("")));
    }
    t.studio.store.sources.record(&["Traced one (2).txt".to_owned()], &old);
    let r2 = t.must("files_add", json!({ "kind": "measurement", "settings": s, "files": [{ "name": "Traced one.txt", "content": curve().replace("\t8", "\t7") }] }));
    let kept: Vec<String> = t.studio.store.sources.read().keys().cloned().collect();
    c.check(
        "service: /api/files/add with no source forgets the record of a new file (as before)",
        r2["names"] == json!(["Traced one (2).txt"])
            && kept == ["Traced one.txt"]
            && json!({ "names": r2["names"], "kept": kept }) == records["two"],
        &(r2["names"].clone(), kept),
    );
    let mut unknown = src.clone();
    unknown["site_url"] = json!("https://unknown.example/");
    t.must("files_add", json!({ "kind": "measurement", "files": [{ "name": "Traced two.txt", "content": curve() }], "settings": s, "source": unknown }));
    c.check(
        "service: /api/files/add with a source of a database that the app does not know ignores it",
        !t.studio.store.sources.read().contains_key("Traced two.txt") && records["unknown_site"].is_null(),
        &t.studio.store.sources.read(),
    );
    let mut seen = Vec::new();
    for (i, bad) in [json!({ "site_url": ["x"] }), json!({ "site_url": { "x": 1 } }), json!(5)].into_iter().enumerate()
    {
        let name = format!("Odd source {i}.txt");
        let r = t.ask("files_add", json!({ "kind": "measurement", "files": [{ "name": name, "content": curve() }], "settings": s, "source": bad }));
        seen.push(json!([
            r.map(|a| a["names"].clone()).unwrap_or_else(|e| json!(e)),
            t.studio.store.sources.read().contains_key(&name)
        ]));
    }
    c.check(
        "service: /api/files/add with a source of a wrong type (a list, a dict, a number) adds the file with no source \
         record, and gives no error",
        seen.iter().enumerate().all(|(i, v)| {
            *v == json!([[format!("Odd source {i}.txt")], false]) && *v == records["wrong_types"][i.to_string()]
        }),
        &seen,
    );
    let src9 = json!({ "site_url": hangout, "site": src["site"], "name": ["not", "text"], "rig": 5 });
    t.must("files_add", json!({ "kind": "measurement", "files": [{ "name": "Odd source 9.txt", "content": curve() }], "settings": s, "source": src9 }));
    let rec = serde_json::to_value(t.studio.store.sources.read().get("Odd source 9.txt")).unwrap_or_default();
    c.check(
        "service: /api/files/add records only the text values of a source",
        rec == json!({ "site_url": hangout, "site": src["site"] }) && rec == records["text_only"],
        &rec,
    );
    c.done();
}
