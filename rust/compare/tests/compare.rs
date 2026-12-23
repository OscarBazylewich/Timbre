//! Which measurement to use (tests\eq\test_compare.py, ported, with the checks of Other measurements in
//! test_list_only.py and test_service.py): measurements ranked by their rig (the same rig as the target's first, then
//! one the target is converted for, then one it can't be converted for), your own files kept in the list however many
//! database entries match, short names matched as whole words, a search that loads nothing or finds nothing, the
//! reasons' words, Rig change off, your files' rig as the app gives it, an averaged file named as Windows allows and
//! saved beside an older one, an entry of a list-only database listed with its link, and the lists still loading.
//! And the downloads 6 at a time, a search stopped, and the page's types. Nothing goes online: each test's lists
//! fetch through a stand-in internet.

mod common;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use base::files;
use base::pyjson::Value;
use common::*;
use compare::{
    Answer, Ask, Average, Candidate, Compare, CompareError, Facts, Item, LISTS_NOT_READY, Link, Loaded, Query, Reason,
    Src, candidates, matches, score,
};
use databases::Site;
use rigs::{Expected, How, RigData};
use store::inputs::{InputsState, MeasurementRow};
use store::{Inputs, Sources};
use testkit::checks;
use ts_rs::{Config, TS};

fn no_stop() -> AtomicBool {
    AtomicBool::new(false)
}

/// test_rig_ranking's and the reasons' tests' measurement: 2 files, the whole range, 300 points, both channels.
fn base_facts() -> Facts<'static> {
    Facts {
        rig: Some("5128"),
        sure: true,
        source: "X",
        conv: None,
        dev: None,
        peers: 0,
        bass: None,
        n_files: 2,
        fmin: 20.0,
        fmax: 20000.0,
        points: 300,
        channels: "LR",
    }
}

fn kind(how: How) -> Expected {
    Expected { how, error: None, rig_part: None, models: None, enabled: None }
}

fn lines(reasons: &[Reason]) -> Vec<(&str, &str)> {
    reasons.iter().map(|r| (r.sign.as_str(), r.words.as_str())).collect()
}

#[test]
fn rig_ranking() {
    let mut c = checks();
    // (only the rigs' average conversion from rigdata.json is needed here)
    let data = RigData::shipped();
    let avg = data.expected_rig_error("iem", Some("5128"), Some("711"), None, true);
    let off = data.expected_rig_error("iem", Some("5128"), Some("711"), None, false);
    let of = |rig: &'static str, conv: Expected| {
        score(&Facts { rig: Some(rig), conv: Some(conv), ..base_facts() }, Some("5128")).0
    };
    let scores = [of("5128", kind(How::Same)), of("711", avg), of("711", off), of("711", kind(How::NoData))];
    c.check(
        "rig ranking: same rig > converted > converting off > no data",
        scores[0] > scores[1] && scores[1] > scores[2] && scores[2] > scores[3],
        &scores,
    );
}

#[test]
fn own_files_stay_past_40_matches() {
    let mut c = checks();
    let site = Site::new("S", "S", "https://s.squig.link/");
    let many = (0..50).map(|i| entry(&format!("Brand HD 600 v{i}"), "S", &format!("HD 600 v{i}"))).collect();
    let mut t = made_lists("past 40", &site, many, conf(&site.url, &["L", "R"]));
    let top = t.folder.join("Measurements");
    t.pc = vec![group("mine", "HD 600", &top, &[top.join("HD 600 L.txt")], true)];
    let cands = candidates(&t.world(), "HD 600", compare::LIMIT, &mut Vec::new());
    c.check(
        "compare: your own files stay in the list past 40 database matches",
        cands.len() == 40 && cands.last().is_some_and(|c| c.id == "mine"),
        &(cands.len(), cands.last().map(|c| c.id.clone())),
    );
}

#[test]
fn short_name_matches_whole_words() {
    let mut c = checks();
    c.check(
        "compare: a short name matches whole words only (\"S12\" isn't inside \"KZ ZS12\")",
        matches("S12", "Letshuoer S12") && !matches("S12", "KZ ZS12") && matches("Blessing 2", "Moondrop Blessing2"),
        &(),
    );
}

#[test]
fn whole_word_matches_first() {
    let mut c = checks();
    // (BE-CMP-02: no Python test had the order)
    let site = Site::new("S", "S", "https://s.squig.link/");
    let made = vec![
        entry("Moondrop Blessing2", "S", "B2"),
        entry("Moondrop Blessing 2", "S", "B 2"),
        entry("Moondrop Blessing 2 Dusk", "S", "B 2 Dusk"),
    ];
    let t = made_lists("whole words first", &site, made, conf(&site.url, &["L", "R"]));
    let names: Vec<String> =
        candidates(&t.world(), "Blessing 2", compare::LIMIT, &mut Vec::new()).into_iter().map(|c| c.name).collect();
    c.check(
        "compare: whole-word matches come first (\"Blessing 2\" before \"Blessing2\"), each in the lists' order",
        names == ["Moondrop Blessing 2", "Moondrop Blessing 2 Dusk", "Moondrop Blessing2"],
        &names,
    );
}

#[test]
fn a_source_with_brackets_of_its_own() {
    let mut c = checks();
    let names = [
        "Logitech G522 (Filk (Headphones))",
        "Google Pixel Buds Pro 2 (Codec_ AAC, EQ_ Default, ANC_ On) (DHRME (IEMs))",
        "Apple EarPods (USB C) (EA IEM) (2)",
        "Sennheiser HD560S (center) (EA HP)",
        "Some IEM (Bar) (711)",
    ];
    let cut: Vec<String> = names.iter().map(|n| compare::clean_query(n)).collect();
    c.check(
        "compare: the model to search for has no source at its end, also one with brackets of its own or with a copy's \
         number after it",
        cut == [
            "Logitech G522",
            "Google Pixel Buds Pro 2 (Codec_ AAC, EQ_ Default, ANC_ On)",
            "Apple EarPods (USB C)",
            "Sennheiser HD560S (center)",
            "Some IEM (Bar)",
        ],
        &cut,
    );
}

#[test]
fn searched_again_without_brackets() {
    let mut c = checks();
    // (the measurement in use has its settings in its name; the databases' other ones of the model don't)
    let site = Site::new("S", "S", "https://s.squig.link/");
    let made = ["A", "B"].map(|f| entry("Google Pixel Buds Pro 2", f, f)).to_vec();
    let mut t = made_lists("without brackets", &site, made, conf(&site.url, &["L"]));
    for (file, level) in [("A", 81), ("B", 84)] {
        t.web.answer(
            &format!("{}data/{file}%20L.txt", site.url),
            Reply::Text(curve(level).replace("20.00\t", "20.0\t")),
        );
    }
    let device = "Google Pixel Buds Pro 2 (Codec_ AAC, EQ_ Default, ANC_ On) (DHRME (IEMs))";
    let top = t.folder.join("Measurements");
    let own = top.join(format!("{device} L.txt"));
    files::make_folder(&top).unwrap();
    files::write_atomic(&own, curve(80).as_bytes()).unwrap();
    t.pc = vec![group("mine", device, &top, &[own], true)];
    let ask = |query, auto| {
        let ask = Ask { query, device, auto, ..Ask::default() };
        let a = Compare::new().search(&t.world(), &Value::Null, &ask, &no_stop()).unwrap();
        (a.query, a.items.len(), a.errors)
    };
    let model = "Google Pixel Buds Pro 2 (Codec_ AAC, EQ_ Default, ANC_ On)";
    let (first, typed) = (ask("", true), ask(model, false));
    c.check(
        "compare: the window's own first search that finds nothing but the measurement in use is done again without the \
         name's brackets; a model that you typed is searched as it is",
        (first.0.as_str(), first.1) == ("Google Pixel Buds Pro 2", 3) && (typed.0.as_str(), typed.1) == (model, 1),
        &(first, typed),
    );
    // (nothing more without them: the first answer stays, with its words)
    t.pc[0].name = "Zorbex Qa7 (wide tips) (Bar)".to_owned();
    let ask = Ask { device: "Zorbex Qa7 (wide tips) (Bar)", auto: true, ..Ask::default() };
    let alone = Compare::new().search(&t.world(), &Value::Null, &ask, &no_stop()).unwrap();
    c.check(
        "compare: when the search without the brackets finds no more, the first one's answer stays",
        alone.query == "Zorbex Qa7 (wide tips)" && alone.items.len() == 1,
        &(alone.query, alone.items.len()),
    );
}

#[test]
fn nothing_could_be_loaded() {
    let mut c = checks();
    // (a fault this caught: with the target's rig known and none of the model's measurements loaded, e.g. offline with
    // nothing downloaded before, the note read the first of no measurements, and Which measurement answered "list
    // index out of range". Two measurements of the model, offline, none downloaded before)
    let site = Site::new("S", "S", "https://s.squig.link/");
    let found = vec![entry("Truthear GATe", "Site 0", "GATe 0"), entry("Truthear GATe", "Site 1", "GATe 1")];
    let t = made_lists("nothing loads", &site, found, conf(&site.url, &["L", "R"]));
    t.set_offline(true);
    let res = Compare::new().compare(&t.world(), &Value::Null, "Truthear GATe", SAMPLE_TARGET, None, &no_stop());
    let note = "Couldn't download measurements. Check that the app is online and try again in a few minutes.";
    c.check(
        "compare: when none of the model's measurements can be loaded (offline, nothing downloaded before), it says \
         so, with each one's reason, instead of failing with \"list index out of range\"",
        res.as_ref().is_ok_and(|r| {
            r.target_rig.is_some()
                && r.items.is_empty()
                && r.errors.len() == 2
                && r.note == note
                && t.web.asked().is_empty()
        }),
        &res.map(|r| (r.target_rig, r.note, r.errors)),
    );
}

#[test]
fn nothing_found_has_no_note() {
    let mut c = checks();
    // (no "The app found no measurements with that name" in the warning box; the list says "No downloadable results
    // …" instead)
    let t = no_entries("nothing found");
    let res = Compare::new().compare(&t.world(), &Value::Null, "No such model", "", None, &no_stop());
    c.check(
        "compare: a search that finds nothing gives no note (the list says it)",
        res.as_ref().is_ok_and(|r| r.items.is_empty() && r.note.is_empty()),
        &res,
    );
}

#[test]
fn reasons_without_full_bass_and_seatings() {
    let mut c = checks();
    // (no "+" lines "Full bass (good seal)" and "The average of {n} seatings/channels"; their points stay in the
    // score)
    let facts = Facts { conv: Some(kind(How::Same)), dev: Some(0.5), peers: 2, ..base_facts() };
    let full = score(&Facts { bass: Some(0.0), n_files: 6, ..facts.clone() }, Some("5128"));
    let low = score(&Facts { bass: Some(-2.0), n_files: 1, ..facts }, Some("5128"));
    c.check(
        "compare: a measurement's reasons have no line for full bass or for an average of many files, and their \
         points still count; low bass and one file keep their lines",
        lines(&full.1)
            == [("+", "Matches target rig (B&K 5128)"), ("+", "Matches the other 2 on this rig (0.5 dB difference)")]
            && full.0 > low.0
            && lines(&low.1)[2..]
                == [
                    ("\u{2212}", "Bass 2.0 dB lower than others"),
                    ("\u{b7}", "Single file (one seating or pre-averaged)"),
                ],
        &(full, low),
    );
}

#[test]
fn reasons_name_one_other_measurement_and_rig_change_off() {
    let mut c = checks();
    // ("the other 1 on this rig" read wrongly; and with Rig change off the line said "Target adjusted via rig average
    // …" although the target was not changed)
    let facts = Facts { conv: Some(kind(How::Same)), ..base_facts() };
    let second = |dev: f64, peers: usize| {
        score(&Facts { dev: Some(dev), peers, ..facts.clone() }, Some("5128")).1[1].words.clone()
    };
    let got = [second(0.5, 1), second(0.5, 2), second(2.5, 1)];
    c.check(
        "compare: a reason names one other measurement on the rig \u{201c}the other measurement\u{201d}, and more \
         \u{201c}the other {n}\u{201d}",
        got == [
            "Matches the other measurement on this rig (0.5 dB difference)",
            "Matches the other 2 on this rig (0.5 dB difference)",
            "Differs from the other measurement on this rig (2.5 dB difference)",
        ],
        &got,
    );
    let data = RigData::shipped();
    let first = |on: bool| {
        let conv = data.expected_rig_error("iem", Some("5128"), Some("711"), None, on);
        score(&Facts { rig: Some("711"), conv: Some(conv), ..facts.clone() }, Some("5128")).1[0].words.clone()
    };
    let (on, off) = (first(true), first(false));
    c.check(
        "compare: with Rig change off, the rig line says \u{201c}Target not adjusted (rig change off).\u{201d}, with \
         no error of the change; with it on, the line still says how the target is adjusted",
        off.ends_with(". Target not adjusted (rig change off).")
            && !off.contains("adjusted via")
            && !off.contains("dB error")
            && on.contains(" Target adjusted via rig average, ")
            && on.ends_with(" dB error, 1\u{2013}10 kHz)."),
        &(on, off),
    );
}

/// test_note_with_rig_change_off's measurements: two made-up ones of the model on a 711, loaded as flat curves.
fn two_on_a_711() -> Vec<(Candidate, Loaded)> {
    (0..2)
        .map(|i| {
            let cand = Candidate {
                src: Src::Db,
                id: format!("x{i}"),
                name: "Truthear GATe".to_owned(),
                source: format!("Site {i}"),
                site: format!("Site {i}"),
                rig: rigs::Rig::new("711", true),
                variant: String::new(),
                unit: None,
                files: Vec::new(),
            };
            let got = Loaded {
                hash: format!("x{i}"),
                vals: vec![f64::from(i); curves::grid::grid().len()],
                n_files: 2,
                channels: "LR".to_owned(),
                points: 300,
                fmin: 20.0,
                fmax: 20000.0,
            };
            (cand, got)
        })
        .collect()
}

#[test]
fn note_with_rig_change_off() {
    let mut c = checks();
    // (with Rig change off, the note said "Target adjusted for {n} of them" although no target was changed)
    let t = no_entries("note with rig change off");
    let cmp = Compare::new();
    let note = |on: bool| {
        let cfg = v(&format!(r#"{{"rig_convert": {{"enabled": {}}}}}"#, if on { "true" } else { "false" }));
        cmp.ranked(&t.rigs, &cfg, "Truthear GATe", "", Some("5128"), two_on_a_711(), Vec::new(), Vec::new()).note
    };
    let (on, off) = (note(true), note(false));
    c.check(
        "compare: with Rig change off, the note doesn't say that the target was adjusted",
        on.starts_with("No measurements match your target rig")
            && on.contains("Target adjusted for 2 of them")
            && !off.contains("Target adjusted"),
        &(on, off),
    );
}

#[test]
fn your_files_rig_as_the_app_gives_it() {
    let mut c = checks();
    // (a fault this caught: for the app's sample measurement, from listener800's 5128 IEMs (its files named "…
    // (L800 IEM) L1.txt"), Which measurement said "in the app · rig not known" and warned "None of these was measured
    // on the B&K 5128", while Make an EQ's Measurement card said "measured on 5128": compare.py read a file's rig only
    // from the record of where the app downloaded it, which the sample hasn't, and never for a file on this PC)
    let studio = testkit::session().studio();
    let in_app_dir = studio.join("Measurements");
    let in_app: Vec<PathBuf> = sorted_files(&in_app_dir);
    let on_pc_dir = studio.join("samples").join("measurements").join("Apple EarPods - B&K 5128");
    let on_pc: Vec<PathBuf> =
        ["Apple EarPods (EA IEM) L.txt", "Apple EarPods (EA IEM) R.txt"].iter().map(|n| on_pc_dir.join(n)).collect();
    // (nothing online: only your own files; no record of where they came from, as the sample's)
    let mut t = no_entries("your files' rig");
    t.pc = vec![
        group("app", "Truthear GATe (Wide Bore Tips) (L800 IEM)", &in_app_dir, &in_app, true),
        group("pc", "Apple EarPods (EA IEM)", &on_pc_dir, &on_pc, false),
    ];
    let mut found: Vec<(String, String)> = Vec::new();
    for q in ["Truthear GATe", "Apple EarPods"] {
        for cand in candidates(&t.world(), q, compare::LIMIT, &mut Vec::new()) {
            found.push((cand.id.clone(), cand.rig.tag()));
        }
    }
    let state = InputsState {
        targets: Vec::new(),
        active_target: String::new(),
        measurements: in_app
            .iter()
            .map(|p| MeasurementRow { name: base::ntpath::basename(&p.to_string_lossy()).to_owned(), included: true })
            .collect(),
        device: String::new(),
    };
    let card: Vec<String> = t.rigs.inputs_rigs(&state).into_values().collect();
    let groups: Vec<rigs::FoundGroup<'_>> =
        t.pc.iter()
            .map(|g| rigs::FoundGroup {
                kind: "measurement",
                name: &g.name,
                files: &g.files,
                folder: Some(Path::new(&g.folder)),
            })
            .collect();
    let tags = t.rigs.library_rigs(&groups);
    let res = Compare::new().compare(
        &t.world(),
        &Value::Null,
        "Truthear GATe (Wide Bore Tips)",
        SAMPLE_TARGET,
        None,
        &no_stop(),
    );
    let first = res.as_ref().ok().and_then(|r| r.items.first());
    let want = [("app".to_owned(), "5128".to_owned()), ("pc".to_owned(), "5128".to_owned())];
    c.check(
        "compare: your own measurements (in the app or on this PC) have the rig Make an EQ's Measurement card and \
         Find… give them (their database's tag in their names, with no record of the download), so Which measurement \
         warns that none was measured on the target's rig only when that's so",
        found == want
            && !card.is_empty()
            && card.iter().all(|r| r == "5128")
            && tags == ["5128", "5128"]
            && res.as_ref().is_ok_and(|r| r.target_rig.as_deref() == Some("5128") && r.note.is_empty())
            && first.is_some_and(|i| i.rig.as_deref() == Some("5128") && i.source == "in the app"),
        &(
            found,
            card,
            tags,
            res.map(|r| (r.target_rig, r.note, r.items.first().map(|i| (i.rig.clone(), i.source.clone())))),
        ),
    );
}

fn sorted_files(dir: &Path) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = std::fs::read_dir(dir).unwrap().flatten().map(|e| e.path()).collect();
    out.sort();
    out
}

#[test]
fn averaged_name_is_windows_safe() {
    let mut c = checks();
    // (the last comparison: two made-up measurements, on a 711)
    let t = no_entries("averaged name");
    let cmp = Compare::new();
    let two = two_on_a_711();
    let keys: Vec<String> = two.iter().map(|(_, l)| l.hash.clone()).collect();
    cmp.ranked(&t.rigs, &Value::Null, "Truthear GATe", "", None, two, Vec::new(), Vec::new());
    let avg = cmp.average(Some(&keys), Some("Bad: name?\t."));
    c.check(
        "compare: an averaged file's name is Windows-safe as add_file keeps it",
        avg.as_ref().is_ok_and(|a| {
            a.file_name == files::safe_name(&a.file_name, "file", 150, true) && a.file_name.starts_with("Bad_ name__")
        }),
        &avg.map(|a| a.file_name),
    );
}

#[test]
fn link_entry_has_its_id() {
    let mut c = checks();
    // (the picture from a website: Which measurement's link starts the wait for a picture of that entry, by its id)
    let hangout =
        databases::known_sites().into_iter().find(|s| s.url == "https://graph.hangout.audio/iem/5128/").unwrap();
    let small =
        files::read_json(&testkit::session().studio().join("data").join("eq").join("cache").join("databases.json"));
    let its_conf = small.as_ref().and_then(|l| l.get(&hangout.url)).and_then(|r| r.get("conf")).cloned().unwrap();
    let t = made_lists("link entry", &hangout, vec![entry("Truthear Gate", "Hangout 5128", "Gate")], its_conf);
    let mut links = Vec::new();
    let cands = candidates(&t.world(), "Truthear Gate", compare::LIMIT, &mut links);
    let its = t.lists.items().iter().find(|e| e.name == "Truthear Gate").map(|e| e.id.clone()).unwrap();
    let got: Vec<(&str, Option<&str>, &str)> =
        links.iter().map(|l| (l.id.as_str(), l.link.as_deref(), l.name.as_str())).collect();
    c.check(
        "compare: a link entry has its id (and is no candidate to download)",
        cands.is_empty()
            && got == [(its.as_str(), Some("https://graph.hangout.audio/iem/5128/?share=Gate"), "Truthear Gate")],
        &(cands, &links),
    );
}

#[test]
fn which_measurement_lists_refused_entries_with_links() {
    let mut c = checks();
    // (test_list_only.py: the made database's measurements, every address answering HTTP 403)
    const URL: &str = "https://fake.squig.link/";
    let site = Site { group: "iem".to_owned(), ..Site::new("Fake site", "Fake", URL) };
    let made = vec![entry("Truthear Gate", "Fake", "Gate"), entry("Moondrop Aria (2023)", "Fake", "Aria 2023")];
    let t = made_lists("refused with links", &site, made, conf(URL, &["L", "R"]));
    t.web.otherwise(Reply::Status(403));
    let cmp = Compare::new();
    let cfg = Value::Null;
    let r = cmp.compare(&t.world(), &cfg, "truthear gate", "", None, &no_stop()).unwrap();
    let links = |r: &Answer| r.links.iter().map(|l| l.link.clone().unwrap_or_default()).collect::<Vec<_>>();
    let share = format!("{URL}?share=Gate");
    c.check(
        "list only: Which measurement lists an entry whose download was refused with its link, not as an error",
        links(&r) == [share.as_str()] && r.errors.is_empty() && r.items.is_empty() && r.note.is_empty(),
        &r,
    );
    let asked = t.web.asked().len();
    let r2 = cmp.compare(&t.world(), &cfg, "truthear gate", "", None, &no_stop()).unwrap();
    c.check(
        "list only: the next search lists it with its link at once (no download)",
        links(&r2) == [share.as_str()] && r2.errors.is_empty() && t.web.asked().len() == asked,
        &(r2, asked, t.web.asked().len()),
    );
}

#[test]
fn which_measurement_says_when_the_lists_load() {
    let mut c = checks();
    // (Which measurement waits and tries again when the answer is exactly LISTS_NOT_READY)
    let t = small_lists("lists load");
    let news = t.loading();
    let ask = Ask { query: "Some IEM", ..Ask::default() };
    let loading = Compare::new().search(&t.world(), &Value::Null, &ask, &no_stop());
    let ended = t.release(&news, testkit::seconds(20.0));
    c.check(
        "Which measurement: while the database lists load, the answer is the message that the window waits on",
        loading == Err(CompareError::Words(LISTS_NOT_READY.to_owned()))
            && LISTS_NOT_READY == "Online database lists are unavailable. Try again in a few seconds."
            && ended,
        &(loading, ended),
    );
}

#[test]
fn undo_after_averaging_removes_the_new_file() {
    let mut c = checks();
    // (two different averages of one name: the second is kept as "Avg test (2).txt")
    let folder = testkit::session().folder("undo after averaging");
    let inputs = Inputs::new(folder.join("Targets"), folder.join("Measurements"));
    let sources = Sources::new(folder.join("sources.json"));
    let mut saved = Vec::new();
    for level in [80, 83] {
        let avg = Average {
            file_name: "Avg test.txt".to_owned(),
            text: curve(level),
            rig: "711".to_owned(),
            of: vec!["a".to_owned(), "b".to_owned()],
        };
        saved.push(avg.save(&inputs, &sources).unwrap());
    }
    let second = &saved[1];
    c.check(
        "files: Undo after averaging removes the new file, also when it was saved as \"… (2)\"",
        second.names == ["Avg test (2).txt"] && second.created == ["Avg test (2).txt"],
        &saved,
    );
    let records = sources.read();
    let rec = records.get("Avg test (2).txt").and_then(Value::as_dict);
    c.check(
        "compare: an average saved is recorded as made of its measurements, on its rig, under the name it was saved as",
        rec.is_some_and(|r| {
            r.get("name").and_then(Value::as_str) == Some("Avg test (2).txt")
                && r.get("site").and_then(Value::as_str) == Some("average")
                && r.get("rig").and_then(Value::as_str) == Some("711")
                && r.get("of").and_then(Value::as_list).is_some_and(|l| l.len() == 2)
        }) && records.contains_key("Avg test.txt"),
        &records,
    );
}

/// A made database of `n` measurements of a model, each with one channel (one address per download).
fn many_to_download(name: &str, n: usize) -> TestWorld {
    let site = Site::new("Many", "Many", "https://many.test/");
    let items = (0..n).map(|i| entry(&format!("Zorbex Qa7 v{i}"), "Many", &format!("Qa7 {i}"))).collect();
    let t = made_lists(name, &site, items, conf(&site.url, &["L"]));
    t.web.otherwise(Reply::Text(curve(80)));
    t
}

#[test]
fn downloads_six_at_a_time() {
    let mut c = checks();
    // (BE-CMP-03: 6 at a time, as 1.7.17's pool of 6. Ten measurements of one address each: the stand-in holds every
    // fetch, 6 wait, and no 7th starts until one of them ends)
    let t = many_to_download("six at a time", 10);
    t.web.hold();
    let (six, seven, got) = std::thread::scope(|scope| {
        let search =
            scope.spawn(|| Compare::new().compare(&t.world(), &Value::Null, "Zorbex Qa7", "", None, &no_stop()));
        let six = t.web.wait_for_waiting(6, testkit::seconds(5.0));
        // (a wait for what must not happen: a 7th fetch would join the 6 at once)
        let seven = t.web.wait_for_waiting(7, testkit::seconds(0.2));
        t.web.release();
        (six, seven, search.join().unwrap())
    });
    c.check(
        "compare: the measurements of the model download 6 at a time",
        six.is_ok() && seven == Err(6) && got.as_ref().is_ok_and(|r| r.errors.is_empty() && t.web.asked().len() == 10),
        &(six, seven, got.map(|r| (r.items.len(), r.errors))),
    );
}

#[test]
fn a_stopped_search_downloads_nothing_more() {
    let mut c = checks();
    // (EW-O24: the window closed, or a newer search: the one running ends with the downloads already under way, its
    // answer dropped, and the last comparison's measurements, for an average, stay as they were)
    let t = many_to_download("stopped", 10);
    let cmp = Compare::new();
    let stop = AtomicBool::new(false);
    cmp.ranked(&t.rigs, &Value::Null, "Truthear GATe", "", None, two_on_a_711(), Vec::new(), Vec::new());
    t.web.hold();
    let got = std::thread::scope(|scope| {
        let search = scope.spawn(|| cmp.compare(&t.world(), &Value::Null, "Zorbex Qa7", "", None, &stop));
        let six = t.web.wait_for_waiting(6, testkit::seconds(5.0));
        stop.store(true, Ordering::SeqCst);
        t.web.release();
        (six, search.join().unwrap())
    });
    let kept = cmp.average(Some(&["x0".to_owned(), "x1".to_owned()]), None);
    c.check(
        "compare: a search stopped downloads nothing more, and its answer is dropped",
        got.0.is_ok() && got.1 == Err(CompareError::Stopped) && t.web.asked().len() == 6 && kept.is_ok(),
        &(got, t.web.asked().len(), kept.map(|a| a.file_name)),
    );
}

#[test]
fn a_fault_in_one_measurement_stops_none_of_the_others() {
    let mut c = checks();
    // (as 1.7.17's "one bad entry shouldn't stop the rest": a file of yours that is gone is that one's error)
    let mut t = many_to_download("a gone file", 2);
    let gone = t.folder.join("mine").join("Zorbex Qa7 mine L.txt");
    t.pc = vec![group("gone", "Zorbex Qa7 mine", gone.parent().unwrap(), std::slice::from_ref(&gone), false)];
    let r = Compare::new().compare(&t.world(), &Value::Null, "Zorbex Qa7", "", None, &no_stop()).unwrap();
    let words = format!(
        "Zorbex Qa7 mine (this PC): [Errno 2] No such file or directory: {}",
        base::words::repr(&gone.to_string_lossy())
    );
    c.check(
        "compare: a measurement that can't be read is listed with its error as Python said it, and the others are ranked",
        r.items.len() == 1 && r.errors == [words.clone()],
        &(r.items.len(), r.errors, words),
    );
}

/// A declaration on one line, its doc comments left out.
fn one_line(decl: &str) -> String {
    let lines: Vec<&str> =
        decl.lines().map(str::trim).filter(|l| !l.starts_with("/**") && !l.starts_with('*')).collect();
    lines.join(" ")
}

#[test]
fn the_page_s_types() {
    let mut c = checks();
    let cfg = Config::new().with_large_int("number");
    let wanted = [
        (one_line(&Answer::decl(&cfg)), "items: Array<CmpItem>, errors: Array<string>, note: string,"),
        (one_line(&Answer::decl(&cfg)), "target_rig: string | null, target_rig_name: string | null, how: string,"),
        (one_line(&Answer::decl(&cfg)), "f: Array<number>, links: Array<CmpLink>,"),
        (one_line(&Item::decl(&cfg)), "src: CmpSrc,"),
        (
            one_line(&Item::decl(&cfg)),
            "dev: number | null, bass: number | null, score: number, reasons: Array<CmpReason>,",
        ),
        (one_line(&Item::decl(&cfg)), "hash: string, rig_name: string, vals: Array<number>,"),
        (one_line(&Reason::decl(&cfg)), "{ sign: string, words: string, }"),
        (one_line(&Link::decl(&cfg)), "rig: string | null, link: string | null,"),
        (one_line(&Src::decl(&cfg)), "\"db\" | \"pc\""),
        (one_line(&Query::decl(&cfg)), "rigs: { [key in string]: string },"),
    ];
    let missing: Vec<String> =
        wanted.iter().filter(|(d, w)| !d.contains(w)).map(|(d, w)| format!("{w} in {d}")).collect();
    c.check(
        "page types: Other measurements' answer (each measurement with its reasons and curve, the note, the errors, \
         the links) and the model it opens with have the fields the page reads",
        missing.is_empty(),
        &missing,
    );
}
