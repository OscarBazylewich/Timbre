//! Rigs and rig conversions (tests\eq\test_rigs.py's checks, by their names; the 2 checks of
//! tools\build_rig_conversions.py stay with that tool): the rig tags, a file's rig and a target's from their names, a
//! conversion by zero, the shipped conversions complete, a database's own conversion (with a made-up database), the
//! ranking's kinds of conversion, the search list's marks, a headphones folder, a file known by its "(database)" tag,
//! a per-entry rig the app doesn't know, sources.json read once per list, a conversion without its error figures, a
//! traced file's record, the tooltip notes, where a target's rig is from, and the conversion by the measurement's own
//! curve (the shipped ones complete and pointing the averages' way, its sum on a made-up one with a database's own
//! part, a measurement the app converts by it and one whose file is too short for it, the ranking's error from it).
//! Then what this crate adds: a fault never stops the curves loading, and the lists' entries are gone through once
//! per list.

mod common;

use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

use base::files;
use base::pyjson::{Dict, Value};
use common::*;
use rigs::{ADJUSTED, How, Item, Rig, RigData, RigMap, RigState, Rigs, convert_enabled, error_of, is_rig, unit_key};
use store::sources::Sources;
use testkit::{checks, session};

/// Make an EQ's settings as a fresh copy has them (rig change on).
fn eq_cfg_enabled() -> bool {
    convert_enabled(&eqset::settings::with_auto(&Value::Dict(Dict::new())))
}

fn rig(key: &str, sure: bool) -> Rig {
    Rig::new(key, sure)
}

/// numpy.allclose with its own tolerances (1e-5 of the value and 1e-8), or another absolute one.
fn allclose(a: &[f64], b: &[f64], atol: f64) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| (x - y).abs() <= atol + 1e-5 * y.abs())
}

fn allclose_to(a: &[f64], v: f64) -> bool {
    a.iter().all(|x| (x - v).abs() <= 1e-8 + 1e-5 * v.abs())
}

// ---------------------------------------------------------------- tags and names

#[test]
fn rig_tags() {
    let mut c = checks();
    let tags: Vec<String> = [rig("5128", true), rig("711", false), Rig::unknown()].iter().map(Rig::tag).collect();
    c.check("rigs: tags", tags == ["5128", "711?", ""], &tags);
}

#[test]
fn sample_iem_on_a_5128() {
    let mut c = checks();
    let (r, _, _) = rigs_with(Dict::new(), &downloads("sample"));
    let folder = testkit::samples().join("measurements").join(testkit::SAMPLE_DEVICE);
    let mut meas: Vec<PathBuf> = std::fs::read_dir(&folder).unwrap().map(|e| e.unwrap().path()).collect();
    meas.sort();
    let name = meas[0].file_name().unwrap().to_string_lossy().into_owned();
    let got = r.file_rig(&name, None, &r.sources());
    c.check("rigs: the sample IEM is on a 5128", got.key.as_deref() == Some("5128"), &(name, got));
}

#[test]
fn target_rig_from_its_name() {
    let mut c = checks();
    let (r, _, _) = rigs_with(Dict::new(), &downloads("target names"));
    let named: Vec<Option<String>> =
        ["Harman IE 2019.txt", "Harman OE 2018 Linear.txt", "Crinacle OE.txt", "IEF Neutral 2020.txt"]
            .iter()
            .map(|n| r.target_rig(n, &Dict::new()).rig)
            .collect();
    c.check(
        "rigs: target rig from its name (over-ear names before the IEM ones: review 2)",
        named == [Some("711"), Some("43AG"), Some("43AG"), Some("711")].map(|s| s.map(str::to_owned)),
        &named,
    );
}

#[test]
fn converting_by_zero() {
    let mut c = checks();
    let d = RigData::shipped();
    let out = d.convert_text("1000 1\n", &vec![0.0; d.grid().len()]);
    c.check("rigs: converting by zero changes nothing", out.contains("\t1.000"), &out);
}

#[test]
fn shipped_conversions_complete() {
    let mut c = checks();
    // (a database's own conversion: used for files from that database, whatever its rig)
    let d = RigData::shipped();
    let n = d.grid().len();
    let raw = shipped_value().get("units").and_then(Value::as_list).map_or(0, Vec::len);
    let shipped = d.units();
    c.check(
        "rig units: the shipped conversions are complete",
        !shipped.is_empty()
            && shipped.len() == raw
            && shipped.iter().all(|u| {
                is_rig(&u.from)
                    && u.conversion.len() == n
                    && u.uncertainty.len() == n
                    && (u.device == "iem" || u.device == "headphone")
            }),
        &(shipped.len(), raw),
    );
}

// ---------------------------------------------------------------- a database's own conversion (a made-up database)

const FAKE_URL: &str = "https://fakedb.squig.link/";

/// A made-up database, "Fake DB", with its own conversion: two of its files recorded in sources.json as downloaded
/// from it (one of them measured on a 711) and its conversion added to the shipped ones. Made once for the tests of
/// it: its sources.json (in a folder of its own) and the conversions with it.
fn fake_db() -> &'static (PathBuf, Arc<RigData>, String) {
    static FAKE: OnceLock<(PathBuf, Arc<RigData>, String)> = OnceLock::new();
    FAKE.get_or_init(|| {
        let folder = session().folder("fake db");
        let sources = Sources::new(folder.join("sources.json"));
        let rec = dict(json(&format!(r#"{{"site_url": "{FAKE_URL}", "site": "Fake DB", "name": "Test IEM"}}"#)));
        sources.record(&["Test IEM (Fake DB) L1.txt".to_owned()], &rec);
        let mut with_rig = rec.clone();
        with_rig.insert("rig".to_owned(), Value::from("711"));
        sources.record(&["Test IEM 711 (Fake DB) L1.txt".to_owned()], &with_rig);
        let key = unit_key(&Item::of_record(&rec));
        let n = RigData::shipped().grid().len();
        let fill = |x: f64| Value::List(vec![Value::Float(x); n]);
        let mut fake = dict(json(
            r#"{"name": "Fake DB", "device": "iem", "from": "5128", "rig": null, "models": 30,
                "bands": {"3000-6000": [3.0, 1.5], "10000-16000": [5.0, 3.0]}}"#,
        ));
        fake.insert("unit".to_owned(), Value::from(key.as_str()));
        fake.insert("conversion".to_owned(), fill(2.0));
        fake.insert("uncertainty".to_owned(), fill(1.0));
        fake.insert("mismatch".to_owned(), fill(3.0));
        let mut data = shipped_value().clone();
        if let Value::Dict(d) = &mut data
            && let Some(Value::List(units)) = d.get_mut("units")
        {
            units.push(Value::Dict(fake));
        }
        (folder, Arc::new(RigData::from_value(&data)), key)
    })
}

/// Rigs that read the made-up database's sources.json, with its conversion.
fn fake_rigs() -> Rigs {
    let (folder, data, _) = fake_db();
    let sources = Arc::new(Sources::new(folder.join("sources.json")));
    let dbs = Arc::new(StandIn::new(&folder.join("downloads")));
    Rigs::with_data(sources, dbs, RigMap::shipped(), data.clone())
}

fn fake_measurement(name: &str) -> PathBuf {
    fake_db().0.join("Measurements").join(name)
}

#[test]
fn database_from_where_downloaded() {
    let mut c = checks();
    let r = fake_rigs();
    let key = &fake_db().2;
    let rec = r.sources();
    let found = r.file_unit("Test IEM (Fake DB) L1.txt", None, &rec);
    c.check(
        "rig units: a file's database from where it was downloaded",
        found.as_ref() == Some(key) && r.file_unit("unknown.txt", None, &rec).is_none(),
        &found,
    );
}

#[test]
fn unknown_rig_gets_its_own_conversion() {
    let mut c = checks();
    let r = fake_rigs();
    let st = r.status(eq_cfg_enabled(), Path::new("IEM 5128 DF.txt"), &[fake_measurement("Test IEM (Fake DB) L1.txt")]);
    c.check(
        "rig units: a database of unknown rig gets its own conversion",
        st.state == RigState::Available
            && st.unit.as_deref() == Some("Fake DB")
            && st.meas_rig.is_none()
            && st.conversion.as_ref().and_then(|v| v.first()) == Some(&2.0),
        &(st.state, &st.unit, &st.meas_rig),
    );
}

#[test]
fn own_conversion_before_the_rigs_average() {
    let mut c = checks();
    let r = fake_rigs();
    let meas = [fake_measurement("Test IEM 711 (Fake DB) L1.txt")];
    let st = r.status(eq_cfg_enabled(), Path::new("IEM 5128 DF.txt"), &meas);
    c.check(
        "rig units: its own conversion before the rigs' average",
        st.unit.as_deref() == Some("Fake DB") && st.meas_rig.as_deref() == Some("711"),
        &st.unit,
    );
}

#[test]
fn none_from_that_rig_same_rig() {
    let mut c = checks();
    let r = fake_rigs();
    let meas = [fake_measurement("Test IEM 711 (Fake DB) L1.txt")];
    let st = r.status(eq_cfg_enabled(), Path::new("Harman IE 2019.txt"), &meas);
    c.check(
        "rig units: none from that rig: as before (same rig)",
        st.state == RigState::Same && st.unit.is_none(),
        &st.state,
    );
}

#[test]
fn ranking_kinds_of_conversion() {
    let mut c = checks();
    // (ranking measurements, "Other measurements of this model": the rig counts by the error left after converting)
    let (_, data, key) = fake_db();
    let own = data.expected_rig_error("iem", Some("5128"), None, Some(key), true);
    let avg = data.expected_rig_error("iem", Some("5128"), Some("711"), None, true);
    let (error, part) = (avg.error.unwrap_or(f64::NAN), avg.rig_part.unwrap_or(f64::NAN));
    c.check(
        "rig ranking: own conversion, the rigs' average, same rig, unknown",
        own.how == How::Own
            && avg.how == How::Rigs
            && 0.0 <= part
            && part < error
            && data.expected_rig_error("iem", Some("5128"), Some("5128"), None, true).how == How::Same
            && data.expected_rig_error("iem", Some("5128"), None, None, true).how == How::Unknown,
        &(own.how, avg),
    );
}

#[test]
fn search_list_marks() {
    let mut c = checks();
    let pu = fake_db().1.page_units();
    c.check(
        "rig units: the search list's marks",
        pu.get("Fake DB").and_then(|marks| marks.first()).is_some_and(|m| m.from == "5128"),
        &pu.keys().take(3).collect::<Vec<_>>(),
    );
}

// ---------------------------------------------------------------- odd cases

#[test]
fn headphones_folder_without_a_record() {
    let mut c = checks();
    // (IEM or headphone: the folder when a file has no record, the hint was " ". An HMS target: its name says no
    // kind, so the measurement's folder decides; a 711 target means an IEM anyway)
    let dl = downloads("headphones folder");
    let (r, _, _) = rigs_with(Dict::new(), &dl);
    let hp_dir = dl.join(files::safe_name("Earphones Archive headphones (5128)", "file", 110, true));
    let st = r.status(
        eq_cfg_enabled(),
        &dl.join("..").join("Targets").join("Neutral HMS target.txt"),
        &[hp_dir.join("Some Model L.txt")],
    );
    c.check(
        "rigs: a file's folder says headphones when there's no record",
        st.device.as_deref() == Some("headphone"),
        &(st.state, &st.meas_rig, &st.target_rig, &st.device),
    );
}

/// Rigs with this made-up rig map (and the shipped conversions) and no records.
fn with_map(units: &str) -> Rigs {
    let map = RigMap::from_value(&json(&format!(r#"{{"units": {units}}}"#)));
    let dbs = Arc::new(StandIn::new(&downloads("made-up map")));
    rigs_with_data(Arc::new(Given::new(Dict::new())), dbs, map, RigData::from_value(shipped_value()))
}

#[test]
fn a_file_known_by_its_tag_has_its_databases_rig() {
    let mut c = checks();
    // (a file with a "(database)" tag and no record had the rig of the app's list of databases, not the rig worked
    // out from the database's measurements, which a recorded file of the same database had)
    let r = with_map(
        r#"{"https://sai.squig.link": {"rig": "43AG", "confidence": "high", "models": 59, "wins": 0.8},
            "https://squig.link": {"rig": "711", "confidence": "high", "models": 60, "wins": 0.9,
                                   "entries": {"Odd One": "5128"}}}"#,
    );
    let names = ["Sony WH-1000XM5 (Unheard).txt", "Some IEM (Super) L.txt", "Odd One (Super) R.txt"];
    let by_tag: Vec<Rig> = names.iter().map(|n| r.file_rig(n, None, &Dict::new())).collect();
    let recorded: Vec<Rig> = [
        ("https://sai.squig.link/", "Sony WH-1000XM5"),
        ("https://squig.link/", "Some IEM"),
        ("https://squig.link/", "Odd One"),
    ]
    .iter()
    .map(|(u, n)| {
        let rec = json(&format!(r#"{{"a.txt": {{"site_url": "{u}", "name": "{n}"}}}}"#));
        r.file_rig("a.txt", None, &dict(rec))
    })
    .collect();
    let empty = with_map("{}");
    let listed: Vec<Rig> = names[..2].iter().map(|n| empty.file_rig(n, None, &Dict::new())).collect();
    let want = [rig("43AG", true), rig("711", true), rig("5128", true)];
    c.check(
        "rigs: a file known by its “(database)” tag has the rig worked out from that database's measurements, as a \
         file with a record has (an entry's own rig too)",
        by_tag == want && recorded == want,
        &(by_tag, recorded),
    );
    c.check(
        "rigs: without an answer from the measurements, it has the rig of the list of databases (none for Unheard \
         Lab's headphones; a guess for Super* Review's IEMs)",
        listed == [Rig::unknown(), rig("711", false)],
        &listed,
    );
    let (shipped, _, _) = rigs_with(Dict::new(), &downloads("guesses"));
    let guesses: Vec<Rig> = ["KZ ZS10 Pro_BK5128_raw.txt", "Part 15128-2.txt", "Model 7110.txt", "IEM on a 711.txt"]
        .iter()
        .map(|n| shipped.file_rig(n, None, &Dict::new()))
        .collect();
    c.check(
        "rigs: a rig in a file's name is a guess, and a longer number that has 5128 or 711 in it is none",
        guesses == [rig("5128", false), Rig::unknown(), Rig::unknown(), rig("711", false)],
        &guesses,
    );
}

#[test]
fn unknown_per_entry_rig_not_used() {
    let mut c = checks();
    // (the answer has no third value, words on how the rig was found, that no screen showed)
    let r = with_map(
        r#"{"https://m.squig.link": {"rig": "711", "confidence": "high", "models": 5, "wins": 4,
                                     "entries": {"Odd": "unknown", "Fine": "5128"}}}"#,
    );
    let entry = |name| Item { site_url: Some("https://m.squig.link/"), name: Some(name), ..Item::default() };
    let (odd, fine) = (r.map().lookup(&entry("Odd")), r.map().lookup(&entry("Fine")));
    c.check(
        "rigs: a per-entry rig the app doesn't know isn't used (it broke the comparison)",
        odd == Some(Rig::unknown()) && fine == Some(rig("5128", true)),
        &(odd, fine),
    );
}

#[test]
fn targets_rigs_read_sources_once() {
    let mut c = checks();
    let (r, _, given) = rigs_with(Dict::new(), &downloads("read once"));
    let top = session().folder("read once top");
    let names: Vec<(String, Vec<String>)> = (0..5).map(|i| (format!("T{i}"), vec![format!("T{i}.txt")])).collect();
    let groups: Vec<rigs::FoundGroup<'_>> = names
        .iter()
        .map(|(name, files)| rigs::FoundGroup { kind: "target", name, files, folder: Some(top.as_path()) })
        .collect();
    r.library_rigs(&groups);
    let reads = given.reads.load(std::sync::atomic::Ordering::SeqCst);
    c.check("rigs: the targets' rigs read sources.json once per list", reads == 1, &reads);
}

#[test]
fn conversion_without_error_figures_not_used() {
    let mut c = checks();
    // (a rig conversion without its error figures isn't used: working out its error stopped the app's start)
    let d = RigData::from_text(
        r#"{"grid": [20, 20000],
            "pairs": [{"device": "iem", "from": "5128", "to": "711", "models": 3, "bands": {"1000-3000": [2, 1]},
                       "conversion": [0, 0], "uncertainty": [1, 1], "mismatch": [0, 0]},
                      {"device": "iem", "from": "5128", "to": "43AG", "models": 3, "bands": {},
                       "conversion": [0, 0], "uncertainty": [1, 1], "mismatch": [0, 0]}],
            "units": [{"unit": "u", "from": "711", "name": "U", "bands": null}]}"#,
    );
    let kept: Vec<&str> = d.pairs().iter().map(|p| p.to.as_str()).collect();
    let units = d.page_units();
    c.check(
        "rigs: a conversion without its error figures isn't used (no crash)",
        kept == ["711"] && units.is_empty(),
        &(kept, units.len()),
    );
}

#[test]
fn traced_file_rig_from_its_record() {
    let mut c = checks();
    // (the picture from a website: the tracer's file of a database entry has the name that the user gave, or "…
    // (2)"; its source record gives the database's rig)
    let folder = session().folder("traced");
    let sources = Arc::new(Sources::new(folder.join("sources.json")));
    let r = Rigs::new(sources.clone(), Arc::new(StandIn::new(&folder.join("downloads"))));
    let names = ["My own name.txt".to_owned(), "Truthear Gate (Hangout 5128) (2).txt".to_owned()];
    let before: Vec<Rig> = names.iter().map(|n| r.file_rig(n, None, &r.sources())).collect();
    sources.record(
        &names,
        &dict(json(
            r#"{"site_url": "https://graph.hangout.audio/iem/5128/", "site": "Hangout.Audio IEMs (Crinacle, 5128)",
                "name": "Truthear Gate"}"#,
        )),
    );
    let after: Vec<Rig> = names.iter().map(|n| r.file_rig(n, None, &r.sources())).collect();
    sources.forget(&names);
    c.check(
        "rigs: a traced file's rig comes from its record when the name has no tag (or a number after it)",
        after == [rig("5128", true), rig("5128", true)]
            && before[0] == Rig::unknown()
            && before[1] != rig("5128", true),
        &(before, after),
    );
}

#[test]
fn rig_notes_of_the_tags() {
    let mut c = checks();
    // (how the app found a rig, in the tooltip of a rig tag. Each part ends without a period, so the joined text has
    // no doubled punctuation)
    let r = with_map(
        r#"{"https://a.squig.link": {"name": "A", "rig": "5128", "confidence": "stated", "source": "its About page"},
            "https://b.squig.link": {"name": "B", "rig": "711", "confidence": "high", "models": 41, "wins": 0.93},
            "https://c.squig.link": {"name": "C", "rig": "711", "confidence": "medium", "models": 12, "wins": 0.67,
                                     "loose": true, "mixed": true},
            "https://d.squig.link": {"name": "D", "rig": "unknown", "confidence": "high", "models": 9, "wins": 0.4},
            "https://e.squig.link": {"name": "E", "rig": "711", "confidence": "low", "models": 3, "wins": 0.5}}"#,
    );
    let notes = r.map().site_notes();
    let unknown = r.map().lookup(&Item { site_url: Some("https://d.squig.link/"), name: Some("X"), ..Item::default() });
    let note = |k: &str| notes.get(k).map(String::as_str);
    c.check(
        "rig notes: a rig that the source gives, with the place",
        note("A") == Some("from source (its About page)"),
        &note("A"),
    );
    c.check(
        "rig notes: a rig from the measurements, sure",
        note("B") == Some("estimated from 41 shared models (93% match this rig)"),
        &note("B"),
    );
    c.check(
        "rig notes: a weaker match, entries with a rig of their own, and not sure: one sentence each",
        note("C")
            == Some(
                "estimated from 12 shared models (67% match this rig). Weaker match than same-rig measurements \
                 (likely a clone or different rig). Some measurements match another rig and are labeled \
                 individually. Low confidence",
            ),
        &note("C"),
    );
    c.check(
        "rig notes: a database on none of the rigs that the app knows",
        note("D") == Some("matches none of the 4 known rigs: estimated from 9 shared models (40% match this rig)")
            && unknown == Some(Rig::unknown()),
        &(note("D"), unknown),
    );
    c.check(
        "rig notes: a weak result gives no note, and no note has doubled punctuation",
        !notes.contains_key("E")
            && !notes.values().any(|t| ["..", ". .", " ,", "  "].iter().any(|bad| t.contains(bad))),
        &notes,
    );
}

#[test]
fn target_rig_says_where_it_is_from() {
    let mut c = checks();
    // (the list "Rig of your target" shows it in ( ) after the rig: "Automatic: … (from its name)")
    let (r, _, _) = rigs_with(Dict::new(), &downloads("where from"));
    let rec = dict(json(
        r#"{"My target.txt": {"site_url": "https://graph.hangout.audio/iem/5128/",
                              "site": "Hangout.Audio IEMs (Crinacle, 5128)", "name": "My target"}}"#,
    ));
    let recorded = r.target_rig("My target.txt", &rec);
    let named = r.target_rig("Harman IE 2019.txt", &Dict::new());
    c.check(
        "rigs: a target from a database says “from {its database}”, one by its name “from its name”",
        recorded.rig.as_deref() == Some("5128")
            && recorded.how == "from Hangout.Audio IEMs (Crinacle, 5128)"
            && named.rig.as_deref() == Some("711")
            && named.how == "from its name",
        &(recorded, named),
    );
}

#[test]
fn target_saved_from_adjust_says_your_adjusted() {
    let mut c = checks();
    // (Save as a target… of Adjust records ADJUSTED and the name of the target it was made from. A record made by an
    // older version has the words of that time in the file: it shows with the words of today.)
    let (r, _, _) = rigs_with(Dict::new(), &downloads("adjusted"));
    let record = |site: &str| {
        let mut rec = Dict::new();
        rec.insert("site".to_owned(), Value::from(site));
        rec.insert("rig".to_owned(), Value::from("711"));
        let mut d = Dict::new();
        d.insert("Mine.csv".to_owned(), Value::Dict(rec));
        d
    };
    let new = r.target_rig("Mine.csv", &record(&format!("{ADJUSTED}Harman IE 2019")));
    let old = r.target_rig("Mine.csv", &record("your adjustments of Harman IE 2019"));
    c.check(
        "rigs: a target saved from Adjust says “from your adjusted {target}”, an older record too",
        new == old && new.rig.as_deref() == Some("711") && new.how == "from your adjusted Harman IE 2019",
        &(new, old),
    );
}

// ---------------------------------------------------------------- the conversion by the measurement's own curve

#[test]
fn shipped_conversions_by_curve_complete() {
    let mut c = checks();
    // (a pair with under 30 models on the two rigs has none: IEMs between a 711 and an HMS)
    let d = RigData::shipped();
    let map = RigMap::shipped();
    let n = d.grid().len();
    let (mut bad, mut have) = (Vec::new(), Vec::new());
    let raw = shipped_value().get("pairs").and_then(Value::as_list).cloned().unwrap_or_default();
    for (p, raw) in d.pairs().iter().zip(&raw) {
        let shape = raw.get("shape").and_then(Value::as_dict).cloned().unwrap_or_default();
        for side in shape.keys() {
            let got = match side.as_str() {
                "to" => p.shape_to.as_ref(),
                "from" => p.shape_from.as_ref(),
                _ => None,
            };
            let ok = got.is_some_and(|m| {
                let k = m.p.first().map_or(0, Vec::len);
                m.p.len() == n
                    && m.p.iter().all(|row| row.len() == k)
                    && m.q.len() == k
                    && m.q.iter().all(|row| row.len() == n)
                    && m.mx.len() == n
                    && m.md.len() == n
                    && m.uncertainty.len() == n
                    && m.models >= 30
                    && matches!(
                        (error_of(Some(&m.bands), true), error_of(Some(&m.bands), false)),
                        (Some(after), Some(before)) if after < before
                    )
                    && m.own.iter().all(|(u, v)| map.has_unit(u) && v.len() == n)
            });
            have.push((p.device.clone(), p.from.clone(), p.to.clone(), side.clone()));
            if !ok {
                bad.push(have[have.len() - 1].clone());
            }
        }
    }
    let wanted = [("iem", "711", "5128", "to"), ("iem", "711", "5128", "from"), ("headphone", "43AG", "5128", "to")]
        .into_iter()
        .chain([("headphone", "43AG", "5128", "from")])
        .all(|(dev, f, t, s)| {
            have.iter().any(|h| (h.0.as_str(), h.1.as_str(), h.2.as_str(), h.3.as_str()) == (dev, f, t, s))
        });
    c.check(
        "rigs: the shipped conversions by the curve are complete, gain, and name databases the app knows",
        bad.is_empty() && wanted && d.pairs().len() == raw.len(),
        &(bad, have),
    );
}

/// The correlation of two series (numpy.corrcoef's off-diagonal value).
fn correlation(a: &[f64], b: &[f64]) -> f64 {
    let n = a.len() as f64;
    let (ma, mb) = (a.iter().sum::<f64>() / n, b.iter().sum::<f64>() / n);
    let cov: f64 = a.iter().zip(b).map(|(x, y)| (x - ma) * (y - mb)).sum();
    let (va, vb): (f64, f64) =
        (a.iter().map(|x| (x - ma) * (x - ma)).sum(), b.iter().map(|y| (y - mb) * (y - mb)).sum());
    cov / (va * vb).sqrt()
}

#[test]
fn shipped_conversions_by_curve_point_the_average_s_way() {
    let mut c = checks();
    // (the builder's two sides and the app's sign: for the average curve of a side's models, the conversion by the
    // curve is close to the pair's average, the same way round, both ways)
    let d = RigData::shipped();
    let band: Vec<bool> = d.grid().iter().map(|g| (1000.0..=10000.0).contains(g)).collect();
    let in_band = |v: &[f64]| v.iter().zip(&band).filter(|(_, b)| **b).map(|(x, _)| *x).collect::<Vec<f64>>();
    let mut far = Vec::new();
    for p in d.pairs() {
        for (side, frm, to) in [(&p.shape_to, &p.from, &p.to), (&p.shape_from, &p.to, &p.from)] {
            if let Some(m) = side {
                // (mx is smoothed already; smoothed once more it is nearly the same)
                let got = d.find_by_curve(&p.device, frm, to, Some(&m.mx), None).map(|c| in_band(&c.conversion));
                let average = d.find(&p.device, frm, to).map(|c| in_band(&c.conversion));
                let r = match (got, average) {
                    (Some(g), Some(a)) => correlation(&g, &a),
                    _ => f64::NAN,
                };
                if r.is_nan() || r < 0.5 {
                    far.push((p.device.clone(), frm.clone(), to.clone(), (r * 100.0).round() / 100.0));
                }
            }
        }
    }
    c.check(
        "rigs: the shipped conversions by the curve point the same way as the pairs' averages",
        far.is_empty(),
        &far,
    );
}

/// A pair's "shape" for a made-up pair of rigs: the difference is 1 dB everywhere, plus 0.5 dB for each dB the curve
/// is above 0 dB at the grid's point 100, spread over the whole curve.
fn made_up_shape(n: usize) -> Value {
    let mut p = vec![Value::List(vec![Value::Float(0.0)]); n];
    p[100] = Value::List(vec![Value::Float(1.0)]);
    let fill = |x: f64| Value::List(vec![Value::Float(x); n]);
    let side = |md: f64| {
        let mut s = dict(json(r#"{"models": 40, "bands": {"1000-3000": [3.0, 1.0]}}"#));
        s.insert("mx".to_owned(), fill(0.0));
        s.insert("md".to_owned(), fill(md));
        s.insert("p".to_owned(), Value::List(p.clone()));
        s.insert("q".to_owned(), Value::List(vec![fill(0.5)]));
        s.insert("uncertainty".to_owned(), fill(0.7));
        let mut own = Dict::new();
        own.insert("a database".to_owned(), fill(0.25));
        s.insert("own".to_owned(), Value::Dict(own));
        Value::Dict(s)
    };
    let mut shape = Dict::new();
    shape.insert("to".to_owned(), side(1.0));
    shape.insert("from".to_owned(), side(2.0));
    Value::Dict(shape)
}

#[test]
fn conversion_by_curve_is_the_data_s_sum() {
    let mut c = checks();
    let mut data = shipped_value().clone();
    let n = RigData::shipped().grid().len();
    if let Value::Dict(d) = &mut data
        && let Some(Value::List(pairs)) = d.get_mut("pairs")
    {
        let mut pair = pairs[0].as_dict().cloned().unwrap_or_default();
        pair.insert("device".to_owned(), Value::from("iem"));
        pair.insert("from".to_owned(), Value::from("rigA"));
        pair.insert("to".to_owned(), Value::from("rigB"));
        pair.insert("shape".to_owned(), made_up_shape(n));
        pairs.push(Value::Dict(pair));
    }
    let d = RigData::from_value(&data);
    let mut curve = vec![0.0; n];
    curve[60..140].fill(4.0); // (smoothed, it is still 4 dB at point 100)
    let on_b = d.find_by_curve("iem", "rigA", "rigB", Some(&curve), None); // (a rigA target for a measurement on rigB)
    let on_a = d.find_by_curve("iem", "rigB", "rigA", Some(&curve), None); // (the other way round: the "from" side)
    let own = d.find_by_curve("iem", "rigB", "rigA", Some(&curve), Some("a database"));
    let other = d.find_by_curve("iem", "rigB", "rigA", Some(&curve), Some("another database"));
    let conv = |x: &Option<rigs::Conversion>| x.as_ref().map(|c| c.conversion.clone()).unwrap_or_default();
    c.check(
        "rigs: the conversion by the curve is the mean plus the curve's part (and the database's own part, for a \
         database that has one), taken away for the other way round",
        allclose_to(&conv(&on_b), 3.0)
            && allclose_to(&conv(&on_a), -4.0)
            && on_b.as_ref().is_some_and(|c| c.by_curve && c.uncertainty[0] == 0.7 && c.models == 40)
            && allclose_to(&conv(&own), -4.25)
            && conv(&other) == conv(&on_a)
            && !conv(&on_b).is_empty()
            && d.find_by_curve("iem", "rigA", "rigB", None, None).is_none()
            && d.find_by_curve("iem", "rigA", "43AG", Some(&curve), None).is_none(),
        &(conv(&on_b).first().copied(), conv(&on_a).first().copied()),
    );
}

fn curve_text(grid: &[f64], values: &[f64]) -> String {
    grid.iter().zip(values).map(|(f, v)| format!("{f:.3}\t{v:.3}\n")).collect()
}

#[test]
fn measurement_converted_by_its_own_curve() {
    let mut c = checks();
    // (two measurements with a 5128 tag and a 711 target: each gets its own conversion; a file that ends at 8 kHz
    // can't be read for it and gets the rigs' average)
    let folder = session().folder("by its own curve");
    let (r, _, _) = rigs_with(Dict::new(), &folder.join("downloads"));
    let grid = r.data().grid().to_vec();
    let enabled = eq_cfg_enabled();
    let bright: Vec<f64> = grid.iter().map(|g| if *g > 3000.0 { 6.0 } else { 0.0 }).collect();
    let mut st = Vec::new();
    for (name, values) in [("flat", vec![0.0; grid.len()]), ("bright", bright)] {
        let path = folder.join(format!("Model {name} (Crinacle 5128) L.txt"));
        files::write_atomic(&path, curve_text(&grid, &values).as_bytes()).unwrap();
        st.push(r.status(enabled, Path::new("Harman IE 2019.txt"), &[path]));
    }
    let low: Vec<f64> = grid.iter().copied().filter(|g| *g < 8000.0).collect();
    let short = folder.join("Model short (Crinacle 5128) L.txt");
    files::write_atomic(&short, curve_text(&low, &vec![0.0; low.len()]).as_bytes()).unwrap();
    st.push(r.status(enabled, Path::new("Harman IE 2019.txt"), &[short]));
    let average = r.data().find("iem", "711", "5128").map(|c| c.conversion);
    let conv = |i: usize| st[i].conversion.clone().unwrap_or_default();
    c.check(
        "rigs: a measurement on another rig than the target's is converted by its own curve; a file too short for \
         that by the rigs' average",
        st.iter().all(|s| s.state == RigState::Available && s.meas_rig.as_deref() == Some("5128"))
            && st[0].by_curve == Some(true)
            && st[1].by_curve == Some(true)
            && st[2].by_curve == Some(false)
            && !allclose(&conv(0), &conv(1), 0.2)
            && Some(conv(2)) == average
            && conv(0).len() == grid.len(),
        &st.iter().map(|s| (s.state, s.meas_rig.clone(), s.by_curve)).collect::<Vec<_>>(),
    );
}

#[test]
fn ranking_uses_the_conversion_by_curve_s_error() {
    let mut c = checks();
    let d = RigData::shipped();
    let got = d.expected_rig_error("iem", Some("711"), Some("5128"), None, true);
    let side = d
        .pairs()
        .iter()
        .find(|p| (p.device.as_str(), p.from.as_str(), p.to.as_str()) == ("iem", "711", "5128"))
        .and_then(|p| p.shape_to.as_ref());
    c.check(
        "rig ranking: a measurement on another rig counts by the error the conversion by its curve leaves",
        side.is_some_and(|s| {
            got.how == How::Rigs && got.error == error_of(Some(&s.bands), true) && got.models == Some(s.models)
        }),
        &got,
    );
}

// ---------------------------------------------------------------- what this crate adds

#[test]
fn a_fault_never_stops_the_curves_loading() {
    let mut c = checks();
    let folder = session().folder("a fault");
    let mut dbs = StandIn::new(&folder.join("downloads"));
    dbs.faulty = true;
    // (a file from a database the rig map doesn't know: its rig is asked of the databases)
    let rec = dict(json(r#"{"Some Model.txt": {"site_url": "https://nowhere.example/", "site": "Nowhere"}}"#));
    let r = Rigs::new(Arc::new(Given::new(rec)), Arc::new(dbs));
    let st = r.rig_status(true, Path::new("Plain.txt"), &[folder.join("Some Model.txt")]);
    c.check(
        "rigs: a fault while the rigs are worked out never stops the curves loading: the state is unknown, not \
         converted, with the fault's words",
        st.state == RigState::Unknown && !st.applied && st.error.as_deref() == Some("a made-up fault of the databases"),
        &st,
    );
}

#[test]
fn the_lists_are_gone_through_once_per_list() {
    let mut c = checks();
    let (r, dbs, _) = rigs_with(Dict::new(), &downloads("once per list"));
    let before = dbs.scans.load(std::sync::atomic::Ordering::SeqCst);
    let first: Vec<_> = (0..20).map(|i| r.target_rig(&format!("Some target {i}.txt"), &Dict::new())).collect();
    let jm = r.target_rig("JM-1.txt", &Dict::new());
    let once = dbs.scans.load(std::sync::atomic::Ordering::SeqCst) - before;
    let mut entries = dbs.entries();
    entries.retain(|e| e.name != "JM-1");
    dbs.set_entries(entries);
    let gone = r.target_rig("JM-1.txt", &Dict::new());
    c.check(
        "rigs: the lists' targets are gone through once for many targets, and again when the lists change",
        once == 1
            && first.iter().all(|t| t.how == "unknown")
            && jm.how == "from Hangout.Audio IEMs (Crinacle, 5128)"
            && gone.how == "unknown",
        &(once, jm, gone),
    );
}
