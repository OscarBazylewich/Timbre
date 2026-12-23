//! Find…'s rows and counts (tests\eq_screen\test_picker.py's row and count checks, ported; the window's own checks,
//! its look, keys and batches, are the page's): one search over the app's files, this PC and the online lists, the
//! rig filter, the tabs' counts, a website entry's row, the lists loading, the rig tags' words, the "N more" note,
//! Source and the tabs, the download mark's words, the filters kept for the next Find…; and from test_library.py,
//! Find… not searching This PC or loading the lists again right after it did, its rows made once per list.

mod common;

use std::collections::HashSet;
use std::sync::Arc;

use base::clock::SystemClock;
use base::files;
use base::places::{Env, Facts, Places};
use base::pyjson::{self, Value};
use common::{ask, data, find, view, with_filters};
use databases::{ListFiles, Lists};
use find::{DOWNLOAD_TIP, Filters, FindAnswer, LOADING, Line, Mark, Src, TRACE_TIP, TRACE_WORDS, Tab, View};
use library::{Folders, Library};
use rigs::UnitConv;
use store::Kind;
use testkit::checks;

fn rows(a: &FindAnswer) -> Vec<&find::FoundRow> {
    a.lines.iter().filter_map(|l| if let Line::Row { row } = l { Some(&**row) } else { None }).collect()
}

fn notes(a: &FindAnswer) -> Vec<String> {
    a.lines
        .iter()
        .filter_map(|l| match l {
            Line::Note { words } | Line::Heading { words } => Some(words.clone()),
            _ => None,
        })
        .collect()
}

/// A tab's count as a number ("1,234…" is 1234).
fn count(a: &FindAnswer, tab: Tab) -> usize {
    let t = a.tabs.iter().find(|t| t.tab == tab).expect("the tab");
    t.count.chars().filter(char::is_ascii_digit).collect::<String>().parse().unwrap_or(0)
}

fn drawn(a: &find::FindAsk) -> FindAnswer {
    let d = data();
    find().rows(a, &view(d, &d.inputs, false, false, false, true))
}

#[test]
fn searches_three_sources() {
    let mut c = checks();
    let a = drawn(&ask(Kind::Measurement, Tab::All, "gate"));
    let srcs: HashSet<Src> = rows(&a).iter().map(|r| r.src).collect();
    c.check(
        "ui: Find… searches the app's files, this PC and the online lists (offline: the saved ones)",
        srcs == HashSet::from([Src::App, Src::Pc, Src::Db]) && a.status.contains("Offline"),
        &(srcs, &a.status),
    );
}

/// An online measurement.
fn online(name: &str) -> databases::Row {
    databases::Row {
        id: name.to_owned(),
        kind: "m".to_owned(),
        name: name.to_owned(),
        sub: "Somebody".to_owned(),
        site: "Site".to_owned(),
        link: None,
        rig: String::new(),
        form: String::new(),
    }
}

#[test]
fn the_model_typed_comes_first() {
    let mut c = checks();
    let d = data();
    let names = [
        "Capra Audio Satyr 2 (S1 | Satyr 2 HD600 Pads w/ Front Foam)",
        "Etymotic ER4S (Kameleon Filter) HD600 Filter",
        "HD600 Clone",
        "HiFiMAN HE600",
        "Sennheiser HD424 (600 Ohm)",
        "Sennheiser HD600",
        "Sennheiser HD600 (worn (2019))",
        "Sennheiser HD600 S",
        "Sennheiser HD6000",
    ];
    let rows = Arc::new(names.map(online).to_vec());
    let v = View { online: &rows, ..view(d, &d.empty_inputs, true, false, false, false) };
    let own = find::Find::new(d.words.clone());
    let found = |words: &str| -> Vec<String> {
        let a = own.rows(&ask(Kind::Measurement, Tab::Db, words), &v);
        self::rows(&a).iter().map(|r| r.name.clone()).collect()
    };
    let [spaced, joined, brand, part] = ["hd 600", "HD600", "sennheiser hd 600", "600"].map(found);
    let models = ["Sennheiser HD600", "Sennheiser HD600 (worn (2019))"];
    c.check(
        "find: the model typed comes first, with its brand typed or not, before a pad, a filter or an impedance with the \
         same words; then the names that start with the first word, then the rest, each A to Z",
        spaced[..2] == models
            && spaced[2..]
                == [
                    "HD600 Clone",
                    "Capra Audio Satyr 2 (S1 | Satyr 2 HD600 Pads w/ Front Foam)",
                    "Etymotic ER4S (Kameleon Filter) HD600 Filter",
                    "Sennheiser HD424 (600 Ohm)",
                    "Sennheiser HD600 S",
                    "Sennheiser HD6000",
                ]
            && joined[..2] == models
            && brand[..3] == [models[0], models[1], "Sennheiser HD424 (600 Ohm)"]
            && part[0] == names[0],
        &(spaced, joined, brand, part),
    );
}

#[test]
fn nothing_on_this_pc() {
    let mut c = checks();
    let d = data();
    let of = |kind, tab, words: &str, groups: &[library::Group], scanning| {
        let v = View { pc: groups, ..view(d, &d.empty_inputs, true, true, scanning, false) };
        notes(&find().rows(&ask(kind, tab, words), &v)).join(" | ")
    };
    let measurements: Vec<_> = d.pc.iter().filter(|g| !g.in_app && g.kind == Kind::Measurement).cloned().collect();
    let in_app: Vec<_> = measurements.iter().cloned().map(|g| library::Group { in_app: true, ..g }).collect();
    let said = [
        of(Kind::Measurement, Tab::Pc, "", &in_app, false),
        of(Kind::Measurement, Tab::Pc, "", &in_app, true),
        of(Kind::Target, Tab::Pc, "", &measurements, false),
        of(Kind::Measurement, Tab::Pc, "zzzz", &in_app, true),
        of(Kind::Measurement, Tab::App, "", &in_app, true),
    ];
    c.check(
        "find: This PC with nothing in it says that there are no new files (those in the app aren't listed), of this \
         window's kind when there are others, or that it is still searched; with words typed and on the other tabs as \
         before",
        !measurements.is_empty()
            && said
                == [
                    "No new files on this PC",
                    "Searching this PC…",
                    "No new targets on this PC",
                    "No results · Still loading online lists…",
                    "No items · Still loading online lists…",
                ],
        &said,
    );
}

#[test]
fn rig_filter() {
    let mut c = checks();
    let a = drawn(&with_filters(
        ask(Kind::Measurement, Tab::All, ""),
        Filters { rig: "5128".to_owned(), ..Filters::default() },
    ));
    let kept: Vec<&str> = rows(&a).iter().map(|r| r.tag.words.as_str()).collect();
    let chosen = &a.rig.choices[a.rig.chosen].words;
    c.check(
        "ui: Find…'s rig filter leaves only that rig, and its list counts them",
        !kept.is_empty()
            && kept.iter().all(|t| t.trim_end_matches(" ⇄").trim_end_matches('?') == "5128")
            && chosen.contains("5128"),
        &(kept, chosen),
    );
}

#[test]
fn tab_counts_follow_the_search() {
    // (each source's tab said how many items it had, whatever was typed; "This PC" counted targets too)
    let mut c = checks();
    let mut seen = Vec::new();
    for words in ["", "truthear", "zzzz"] {
        let said: Vec<usize> = [Tab::All, Tab::App, Tab::Pc, Tab::Db]
            .iter()
            .map(|&t| count(&drawn(&ask(Kind::Measurement, t, words)), t))
            .collect();
        let shown: Vec<usize> = [Tab::App, Tab::Pc, Tab::Db]
            .iter()
            .map(|&t| rows(&drawn(&ask(Kind::Measurement, t, words))).len())
            .collect();
        let shown = [vec![shown.iter().sum()], shown].concat();
        seen.push((words, said, shown));
    }
    c.check(
        "ui: Find…'s source tabs each say how many results the tab shows for the words in the search box (nothing \
         found: 0 on every tab)",
        seen.iter().all(|(_, said, shown)| said == shown) && seen[2].1 == [0, 0, 0, 0] && seen[1].1[0] > 0,
        &seen,
    );
}

#[test]
fn website_entry_row() {
    // (a row of a database that does not let other programs download its files says what Use does, and has no
    // Preview)
    let mut c = checks();
    let a = drawn(&ask(Kind::Measurement, Tab::All, "truthear gate"));
    let row = rows(&a)
        .into_iter()
        .find(|r| r.mark.as_ref().is_some_and(|m| matches!(m, Mark::Trace { .. })) && r.name == "Truthear Gate");
    let ok = row.is_some_and(|r| {
        r.preview.is_none()
            && matches!(&r.mark, Some(Mark::Trace { words, tip }) if words == TRACE_WORDS && tip == TRACE_TIP && tip.contains("trace a graph screenshot"))
    });
    c.check("Find…: the row of a website entry says trace from website ↗ and has no Preview", ok, &row);
}

#[test]
fn survey_texts() {
    let mut c = checks();
    let d = data();
    // (while the lists load, an empty list says so and has no row of its own for them; the line above says it)
    let loading = find().rows(&ask(Kind::Measurement, Tab::All, "zzzz"), &view(d, &d.inputs, false, true, false, true));
    c.check(
        "ui: Find… while the online lists load: “No results · Still loading online lists…”, no row of its own for \
         the lists, “Loading online lists…” above the list",
        notes(&loading) == ["No results · Still loading online lists…"] && loading.status.starts_with(LOADING),
        &(notes(&loading), &loading.status),
    );
    let names = &d.words.names;
    let key = names.keys().next().cloned().unwrap_or_default();
    let made = find().rig_tag(&format!("{key}?"), false, "From its name", &[]);
    let unknown = find().rig_tag("zz-none", true, "From its name", &[]);
    let plain = find().rig_tag(&key, false, "", &[]);
    c.check(
        "ui: a rig tag of Find… says “, likely” for a “?” rig and how the app knows the rig on a line of its own",
        !key.is_empty()
            && made.tip == format!("Measured on: {}, likely\nFrom its name", names[&key])
            && (unknown.words.as_str(), unknown.tip.as_str()) == ("rig ?", "Target rig unknown\nFrom its name")
            && plain.tip == format!("Measured on: {}", names[&key]),
        &(made, unknown, plain),
    );
    // (", likely" after the rig's name, with or without brackets at its end)
    let mut words = d.words.clone();
    words.names = [("zz-brackets", "711-type coupler (IEC 60318-4)"), ("zz-plain", "GRAS 43AG")]
        .iter()
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .collect();
    let other = find::Find::new(words);
    let likely: Vec<(String, String)> = ["zz-brackets", "zz-plain"]
        .iter()
        .map(|k| {
            let t = other.rig_tag(&format!("{k}?"), false, "", &[]);
            (t.words, t.tip)
        })
        .collect();
    c.check(
        "ui: a “?” rig tag of Find… says “, likely” after a name that ends in brackets and after a plain name",
        likely
            == [
                ("zz-brackets?".to_owned(), "Measured on: 711-type coupler (IEC 60318-4), likely".to_owned()),
                ("zz-plain?".to_owned(), "Measured on: GRAS 43AG, likely".to_owned()),
            ],
        &likely,
    );
}

#[test]
fn how_the_rig_is_known_starts_upper_case() {
    // (the second line of a rig tag's tooltip is how the app knows the rig, and the rig map gives it in lower case:
    // "from source (…)")
    let mut c = checks();
    let names = &data().words.names;
    let key = names.keys().next().cloned().unwrap_or_default();
    let tag = find().rig_tag(&key, false, "from source (its website)", &[]);
    c.check(
        "ui: a rig tag's tooltip starts its line about how the app knows the rig with an upper-case letter",
        !key.is_empty() && tag.tip == format!("Measured on: {}\nFrom source (its website)", names[&key]),
        &tag,
    );
    let conv = UnitConv { from: "711".to_owned(), device: "iem".to_owned(), models: 12, error: 1.25, before: 3.0 };
    let tag = find().rig_tag("5128", false, "", &[conv]);
    c.check(
        "find: a rig tag of a database with a conversion of its own ends in “ ⇄” and names each conversion",
        tag.words == "5128 ⇄"
            && tag.tip.ends_with("\nDatabase rig compensation for 711-type coupler targets: ~1.2 dB error vs. 3.0 dB without (1–10 kHz, 12 models)"),
        &tag,
    );
}

#[test]
fn more_rows_note_names_the_tab() {
    // (in All, the row after This PC's first rows said "…, or switch to this pc above": the tab's name in lower case)
    let mut c = checks();
    let a = drawn(&ask(Kind::Measurement, Tab::All, "zz stand-in"));
    let more: Vec<String> = notes(&a).into_iter().filter(|n| n.contains("more: refine your search")).collect();
    c.check(
        "ui: Find… in All, with more rows from This PC than it shows, names the tab as it shows: “…, or switch to \
         This PC above”",
        more == ["5 more: refine your search, or switch to This PC above"],
        &more,
    );
}

#[test]
fn source_lists_the_databases_only() {
    // (Source had "In the app" and "Your files on this PC", which the tabs do, and a tab and a Source that disagreed
    // gave an empty list. A Source saved as one of them is dropped on load; a database saved as the Source stays)
    let mut c = checks();
    let a = drawn(&ask(Kind::Measurement, Tab::All, ""));
    let sites: Vec<&str> = a.site.choices.iter().map(|ch| ch.value.as_str()).collect();
    let db = sites.get(1).map(|s| (*s).to_owned()).unwrap_or_default();
    let dropped: Vec<(String, String)> = ["app", "pc"]
        .iter()
        .map(|saved| {
            let v =
                pyjson::loads(&format!(r#"{{"measurement": {{"site": "{saved}"}}, "target": {{"site": "{saved}"}}}}"#))
                    .unwrap();
            (Filters::saved(Some(&v), Kind::Measurement).site, Filters::saved(Some(&v), Kind::Target).site)
        })
        .collect();
    let kept = pyjson::loads(&format!(r#"{{"measurement": {{"site": "{db}"}}}}"#)).unwrap();
    c.check(
        "ui: Find…'s Source list has the databases only (no “In the app” or “Your files on this PC”: the tabs do \
         that); a Source saved as one of those is dropped on load; a database stays",
        sites.first() == Some(&"")
            && sites.len() > 1
            && !sites.iter().any(|s| *s == "app" || *s == "pc")
            && dropped.iter().all(|(m, t)| m.is_empty() && t.is_empty())
            && Filters::saved(Some(&kept), Kind::Measurement).site == db,
        &(sites, dropped),
    );
}

#[test]
fn source_keeps_the_own_tabs_rows() {
    // (with Source set to a database, the tabs In the app and This PC were empty, as their rows' source is the app or
    // this PC. In All, Source still hides them, counted in the "hidden by filters" line. The words leave out the
    // recorded row of This PC in a database's downloads folder: Source names a database, that row its short name)
    let mut c = checks();
    let words = "truthear";
    let before: Vec<usize> =
        [Tab::App, Tab::Pc].iter().map(|&t| rows(&drawn(&ask(Kind::Measurement, t, words))).len()).collect();
    let site = drawn(&ask(Kind::Measurement, Tab::All, words)).site.choices[1].value.clone();
    let f = Filters { site, ..Filters::default() };
    let mut seen = Vec::new();
    for t in [Tab::App, Tab::Pc, Tab::Db, Tab::All] {
        let a = drawn(&with_filters(ask(Kind::Measurement, t, words), f.clone()));
        let srcs: HashSet<Src> = rows(&a).iter().map(|r| r.src).collect();
        let hidden = notes(&a).iter().any(|n| n.contains("hidden by filters"));
        seen.push((rows(&a).len(), count(&a, t), srcs, hidden));
    }
    c.check(
        "ui: Find… with Source set to a database: the tabs In the app and This PC still show their rows (and say how \
         many); All shows that database's rows only, the others counted as hidden by filters",
        before.iter().all(|n| *n > 0)
            && (seen[0].0, seen[0].1) == (before[0], before[0])
            && (seen[1].0, seen[1].1) == (before[1], before[1])
            && seen[3].1 == seen[2].1
            && seen[2].1 > 0
            && seen[3].2 == HashSet::from([Src::Db])
            && seen[3].3,
        &(before, seen),
    );
}

#[test]
fn download_mark_named() {
    // (the mark beside an online entry is Windows' download symbol: its words are its tooltip and its screen-reader
    // name)
    let mut c = checks();
    let a = drawn(&ask(Kind::Measurement, Tab::Db, "fakeone"));
    let marks: HashSet<String> = rows(&a)
        .iter()
        .filter_map(|r| if let Some(Mark::Download { tip }) = &r.mark { Some(tip.clone()) } else { None })
        .collect();
    c.check(
        "access: Find…'s download mark (beside an online entry) is read as “Downloads when you click Use or \
         Preview” by a screen reader",
        rows(&a).len() == 200 && marks == HashSet::from([DOWNLOAD_TIP.to_owned()]),
        &(rows(&a).len(), marks),
    );
}

#[test]
fn filters_kept_apart_for_targets_and_measurements() {
    let mut c = checks();
    let saved = pyjson::loads(
        r#"{"target": {"rig": "711", "dl": true, "zz": 1}, "measurement": {"site": "pc", "form": "iem"}, "other": 2}"#,
    )
    .unwrap();
    let m = Filters::saved(Some(&saved), Kind::Measurement);
    let t = Filters::saved(Some(&saved), Kind::Target);
    let kept = Filters { rig: "5128".to_owned(), ..m.clone() }.keep(Some(&saved), Kind::Measurement);
    let want = pyjson::loads(
        r#"{"target": {"rig": "711", "form": "", "site": "", "sure": false, "dl": true, "zz": 1},
            "measurement": {"rig": "5128", "form": "iem", "site": "", "sure": false, "dl": false}}"#,
    )
    .unwrap();
    c.check(
        "find: the filters are kept for the next Find…, apart for targets and for measurements; a Source saved as \
         In the app or This PC is dropped",
        (m.form.as_str(), m.site.as_str(), t.rig.as_str(), t.dl) == ("iem", "", "711", true)
            && pyjson::dumps(&kept, &Default::default()) == pyjson::dumps(&want, &Default::default())
            && Filters::saved(None, Kind::Target) == Filters::default()
            && Filters::saved(Some(&Value::from("odd")), Kind::Target) == Filters::default(),
        &(m, t, pyjson::dumps(&kept, &Default::default())),
    );
}

/// This PC of a folder of its own, its search's end waited for by its news.
fn library_at(root: &std::path::Path) -> (Arc<Library>, std::sync::mpsc::Receiver<bool>) {
    let text = root.to_string_lossy().into_owned();
    let env = Env::from_pairs([("AUTOEQSTUDIO_ROOT", text.clone()), ("AUTOEQSTUDIO_DATA", format!("{text}\\data"))]);
    let places = Places::work_out(&Facts {
        env: &env,
        program: &text,
        installed: false,
        test_build: false,
        chosen: None,
        documents: None,
        beside: &|_| false,
        old_name: false,
    });
    let home = testkit::session().home.to_string_lossy().into_owned();
    let vars: library::Vars =
        Arc::new(move |name: &str| (base::words::upper(name) == "USERPROFILE").then(|| home.clone()));
    let lib = Library::new(Folders::of(&places), vars, Arc::new(SystemClock));
    let (tx, rx) = std::sync::mpsc::channel();
    let tx = std::sync::Mutex::new(tx);
    lib.on_change(move |n| {
        let _ = tx.lock().unwrap().send(n.scanning);
    });
    (lib, rx)
}

fn ended(rx: &std::sync::mpsc::Receiver<bool>) -> bool {
    let limit = std::time::Instant::now() + testkit::seconds(30.0);
    while let Ok(scanning) = rx.recv_timeout(limit.saturating_duration_since(std::time::Instant::now())) {
        if !scanning {
            return true;
        }
    }
    false
}

#[test]
fn find_doesnt_search_or_load_again() {
    let mut c = checks();
    let root = testkit::session().folder("not again");
    let mine = root.join("mine");
    files::make_folder(&mine).unwrap();
    let (lib, rx) = library_at(&root);
    let mut cfg = base::pyjson::Dict::new();
    let mut folders = base::pyjson::Dict::new();
    folders.insert("folders".to_owned(), Value::List(vec![Value::from(mine.to_string_lossy().as_ref())]));
    cfg.insert("library".to_owned(), Value::Dict(folders));
    let cfg = Value::Dict(cfg);
    let forced = lib.start_scan(&cfg, true) && ended(&rx);
    let again = lib.start_scan(&cfg, false);
    // (the lists as just loaded from the session's saved ones, offline, for the databases in use)
    let cache = testkit::session().studio().join("data").join("eq").join("cache");
    let folder = testkit::session().folder("not again lists");
    for name in ["databases.json", "squigsites.json"] {
        files::copy_atomic(&cache.join(name), &folder.join(name), files::RETRIES).unwrap();
    }
    let lists = Lists::new(ListFiles::in_folder(&folder), net::Net::new("2.0.0"), Arc::new(SystemClock));
    let no_settings = Value::Dict(Default::default());
    lists.refresh_now(&lists.sites_for(&no_settings), false);
    let skipped = !lists.start_refresh(&no_settings, false) && !lists.status().loading;
    let rig = |_: &databases::Entry| String::new();
    let (rows1, rows2) = (find().online(&lists, &rig), find().online(&lists, &rig));
    c.check(
        "Find…: the same folders aren't searched again within a minute (unless asked), nor the lists loaded again \
         within half an hour; their rows are made once per list",
        !again && forced && skipped && Arc::ptr_eq(&rows1, &rows2) && !rows1.is_empty(),
        &(again, forced, skipped, Arc::ptr_eq(&rows1, &rows2), rows1.len()),
    );
}

#[test]
fn this_pc_rig_tags_once_per_list() {
    let mut c = checks();
    let items = Arc::new(data().pc.clone());
    let mut asked = 0;
    let first = find().pc_tags(&items, |g| {
        asked += 1;
        g.iter().map(|g| format!("{}:{}", g.kind, g.name)).collect()
    });
    let again = find().pc_tags(&items, |_| {
        asked += 1;
        Vec::new()
    });
    let other = find().pc_tags(&Arc::new(Vec::new()), |g| {
        asked += 1;
        g.iter().map(|_| String::new()).collect()
    });
    c.check(
        "find: This PC's rig tags are worked out once per list of This PC, one for each row",
        asked == 2
            && Arc::ptr_eq(&first, &again)
            && first.len() == items.len()
            && first[0].starts_with("measurement:")
            && other.is_empty(),
        &(asked, first.len()),
    );
}

#[test]
fn online_rows_a_to_z() {
    // (the online rows A to Z, numbers as numbers, nameless ones last; with words typed, the names that start with the
    // first word first, each part still A to Z)
    let mut c = checks();
    let all = drawn(&ask(Kind::Measurement, Tab::Db, ""));
    let names: Vec<String> = rows(&all).iter().map(|r| r.name.clone()).collect();
    let keys: Vec<(bool, base::words::NaturalKey)> =
        names.iter().map(|n| (base::words::strip(n).is_empty(), base::words::NaturalKey::new(n))).collect();
    let in_order = keys.windows(2).all(|w| w[0] <= w[1]);
    let typed = drawn(&ask(Kind::Measurement, Tab::Db, "a"));
    let starts: Vec<bool> = rows(&typed).iter().map(|r| base::words::lower(&r.name).starts_with('a')).collect();
    let first_part = starts.iter().take_while(|s| **s).count();
    c.check(
        "find: the online rows A to Z (numbers as numbers, nameless ones last); with words typed, the names that start \
         with the first word first",
        in_order
            && names.last().is_some_and(|n| n.trim().is_empty())
            && first_part > 0
            && starts[first_part..].iter().all(|s| !s),
        &(in_order, names.iter().rev().take(2).collect::<Vec<_>>(), first_part, starts.len()),
    );
}
