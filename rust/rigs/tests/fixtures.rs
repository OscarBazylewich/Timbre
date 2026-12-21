//! rigs against what the Python app does today (tests/fixtures/rigs.json, recorded by
//! rust/tools/record_rigs_fixtures.py from a copy of python-final, with the tests' small database lists): every
//! recorded name's rig as a file, its database, its rig as a target and its tag, with no records and with records of
//! every kind, in no folder and in download folders; records of other forms; the tags of the files in the app and of
//! groups found on this PC; the rig map's unit keys, lookups and tooltip notes; and the conversions: the ones kept,
//! find and find_unit, the kinds of device, error figures, the same-rig spread, expected_rig_error, the search list's
//! marks, the smoothing, curve_of, the conversion by the curve, status, convert_text and on_grid.
//!
//! Words, rigs and texts are compared exactly; numbers within 1e-6 (the recorder keeps 7 places: NumPy's logarithm
//! and its matrix products differ from Rust's in the last bits). Where 1.7.17 stopped with an error the check says
//! what this app does instead.

mod common;

use std::path::{Path, PathBuf};

use base::files;
use base::pyjson::{Dict, Value};
use common::*;
use rigs::{Conversion, Expected, FoundGroup, Item, RigStatus, Rigs, unit_key};
use store::inputs::{InputsState, MeasurementRow};
use testkit::{checks, session};

/// The first few differences of a comparison, for a check's detail.
struct Differences {
    found: Vec<String>,
    count: usize,
}

impl Differences {
    fn new() -> Differences {
        Differences { found: Vec::new(), count: 0 }
    }

    fn note(&mut self, ok: bool, what: impl FnOnce() -> String) {
        if !ok {
            self.count += 1;
            if self.found.len() < 4 {
                self.found.push(what());
            }
        }
    }

    fn none(&self) -> bool {
        self.count == 0
    }
}

impl std::fmt::Debug for Differences {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(out, "{} difference(s): {}", self.count, self.found.join(" | "))
    }
}

fn records_of(key: &str) -> Dict {
    if key == "set" { recorded() } else { Dict::new() }
}

/// A recorded folder with the downloads folder put in: "{DL}" and "{DLUP}" (in capitals).
fn folder_of(template: &str, downloads: &Path) -> String {
    let dl = downloads.to_string_lossy();
    template.replace("{DLUP}", &base::words::upper(&dl)).replace("{DL}", &dl)
}

fn item_of(v: &Value) -> Item<'_> {
    let t = |k: &str| v.get(k).and_then(Value::as_str);
    Item { rig: t("rig"), site_url: t("site_url"), name: t("name"), sub: t("sub") }
}

fn bands_are(got: &rigs::Bands, want: &Value) -> bool {
    let Some(w) = want.as_dict() else { return false };
    got.len() == w.len() && w.iter().all(|(k, b)| got.get(k).is_some_and(|g| all_close(g, &numbers(b))))
}

/// A conversion as the recorder keeps it (its conversion whole, or as a fingerprint when copied unchanged).
fn conversion_is(got: Option<&Conversion>, want: &Value) -> bool {
    let (Some(c), Some(w)) = (got, want.as_dict()) else { return got.is_none() && want.is_null() };
    let words = |k: &str, g: Option<&str>| w.get(k).is_none_or(|v| opt_text(v) == g);
    let conversion = match w.at("conversion") {
        v if list(v).len() == c.conversion.len() => all_close(&c.conversion, &numbers(v)),
        v => fingerprint_is(&c.conversion, v),
    };
    words("device", Some(&c.device))
        && words("from", c.from.as_deref())
        && words("to", c.to.as_deref())
        && words("via", c.via.as_deref())
        && words("name", c.name.as_deref())
        && words("rig", c.rig.as_deref())
        && w.get("by_curve").is_none_or(|v| v.as_bool() == Some(c.by_curve))
        && w.at("models").as_i64() == Some(c.models)
        && bands_are(&c.bands, w.at("bands"))
        && conversion
        && fingerprint_is(&c.uncertainty, w.at("uncertainty"))
        && fingerprint_is(&c.mismatch, w.at("mismatch"))
}

/// A file's text from its recorded description: a sample by name (read as a curve file is), a made-up text by its
/// label, or the text itself; None for a file that isn't there.
fn file_text(f: &Value) -> Option<String> {
    if let Some(rel) = f.get("sample").and_then(Value::as_str) {
        let path = rel.split('/').fold(testkit::samples(), |p, part| p.join(part));
        return Some(files::read_fr(&path).expect("a sample"));
    }
    if let Some(label) = f.get("made") {
        return opt_text(label).map(|l| text(part(&["rigconv", "texts", l])).to_owned());
    }
    Some(text(f.at("text")).to_owned())
}

// ---------------------------------------------------------------- names, folders and records

#[test]
fn every_name_s_rigs_as_the_python_app_gives_them() {
    let mut c = checks();
    let (r, _, _) = rigs_with(Dict::new(), &downloads("names"));
    let (set, none) = (recorded(), Dict::new());
    let (mut file, mut unit, mut target, mut tag) =
        (Differences::new(), Differences::new(), Differences::new(), Differences::new());
    let cases = list(part(&["names"]));
    for case in cases {
        let case = list(case);
        let (name, key, want) = (text(&case[0]), text(&case[1]), &case[2]);
        let rec = if key == "set" { &set } else { &none };
        let got = r.file_rig(name, None, rec);
        file.note(rig_is(&got, want.at("file")), || {
            format!("{name:?} ({key}): {got:?}, the Python app {:?}", want.at("file"))
        });
        let got = r.file_unit(name, None, rec);
        unit.note(got.as_deref() == opt_text(want.at("unit")), || format!("{name:?} ({key}): {got:?}"));
        let got = r.target_rig(name, rec);
        let w = list(want.at("target"));
        target.note(got.rig.as_deref() == opt_text(&w[0]) && got.how == text(&w[1]), || format!("{name:?}: {got:?}"));
        let got = r.target_tag(name, rec);
        tag.note(got == text(want.at("tag")), || format!("{name:?} ({key}): {got:?}"));
    }
    c.check(
        "names: every recorded name's rig as a file is the Python app's, with no records and with records",
        file.none() && cases.len() > 600,
        &file,
    );
    c.check("names: their databases (the rig map's units) are the Python app's", unit.none(), &unit);
    c.check("names: their rigs as targets, and how each was known, are the Python app's", target.none(), &target);
    c.check("names: their target tags are the Python app's", tag.none(), &tag);
}

#[test]
fn rigs_of_files_in_download_folders_as_the_python_app_gives_them() {
    let mut c = checks();
    let dl = downloads("folders");
    let (r, _, _) = rigs_with(Dict::new(), &dl);
    let (mut file, mut unit) = (Differences::new(), Differences::new());
    for case in list(part(&["folders"])) {
        let case = list(case);
        let (name, template, key, want) = (text(&case[0]), text(&case[1]), text(&case[2]), &case[3]);
        let folder = folder_of(template, &dl);
        let rec = records_of(key);
        let got = r.file_rig(name, Some(Path::new(&folder)), &rec);
        file.note(rig_is(&got, want.at("file")), || format!("{name:?} in {template:?} ({key}): {got:?}"));
        let got = r.file_unit(name, Some(Path::new(&folder)), &rec);
        unit.note(got.as_deref() == opt_text(want.at("unit")), || format!("{name:?} in {template:?}: {got:?}"));
    }
    c.check(
        "folders: a file's rig from its database's download folder (any spelling of the folder), else its tag, is \
         the Python app's",
        file.none(),
        &file,
    );
    c.check("folders: a file's database from its download folder is the Python app's", unit.none(), &unit);
}

#[test]
fn records_of_other_forms() {
    let mut c = checks();
    let (r, _, _) = rigs_with(Dict::new(), &downloads("hostile"));
    let (mut kept, mut same) = (Differences::new(), Differences::new());
    for case in list(part(&["hostile"])) {
        let case = list(case);
        let (rec, name, python, cleaned) = (&case[0], text(&case[1]), &case[2], &case[3]);
        let mut given = Dict::new();
        given.insert(name.to_owned(), rec.clone());
        let got_file = r.file_rig(name, None, &given);
        let got_unit = r.file_unit(name, None, &given);
        let got_target = r.target_rig(name, &given);
        let ours = |part: &str, want: &Value| match part {
            "file" => rig_is(&got_file, want),
            "unit" => got_unit.as_deref() == opt_text(want),
            _ => {
                let w = list(want);
                got_target.rig.as_deref() == opt_text(&w[0]) && got_target.how == text(&w[1])
            }
        };
        for part in ["file", "unit", "target"] {
            kept.note(ours(part, cleaned.at(part)), || {
                format!("{rec:?} {part}: {got_file:?} {got_unit:?} {got_target:?}")
            });
            if python.at(part).get("error").is_none() {
                same.note(ours(part, python.at(part)), || format!("{rec:?} {part}"));
            }
        }
    }
    c.check(
        "records: a record of another form gives what its parts that are texts give (none when it isn't an object, \
         and none for a target's rig without its database's words), where 1.7.17 stopped with an error",
        kept.none(),
        &kept,
    );
    c.check("records: a record of another form gives the Python app's rig wherever it gave one", same.none(), &same);
}

#[test]
fn tags_of_the_files_in_the_app_and_of_groups_on_this_pc() {
    let mut c = checks();
    let dl = downloads("tags");
    let (r, _, given) = rigs_with(recorded(), &dl);
    let inputs = list(part(&["tags", "inputs"]));
    let state = &inputs[0];
    let names = |k: &str| list(state.at(k)).iter().map(|v| text(v).to_owned()).collect::<Vec<_>>();
    let measurements = list(state.at("measurements"))
        .iter()
        .map(|m| MeasurementRow { name: text(m.at("name")).to_owned(), included: true })
        .collect();
    let st =
        InputsState { targets: names("targets"), active_target: String::new(), measurements, device: String::new() };
    let got = r.inputs_rigs(&st);
    let want: Vec<(String, String)> =
        inputs[1].as_dict().expect("tags").iter().map(|(k, v)| (k.clone(), text(v).to_owned())).collect();
    let got: Vec<(String, String)> = got.into_iter().collect();
    c.check("tags: the files in the app have the Python app's rig tags, in its order", got == want, &(got, &want));
    let library = list(part(&["tags", "library"]));
    let groups: Vec<(String, String, Vec<String>, String)> = list(&library[0])
        .iter()
        .map(|g| {
            let files = list(g.at("files")).iter().map(|f| folder_of(text(f), &dl)).collect();
            (text(g.at("kind")).to_owned(), text(g.at("name")).to_owned(), files, folder_of(text(g.at("folder")), &dl))
        })
        .collect();
    let found: Vec<FoundGroup<'_>> = groups
        .iter()
        .map(|(kind, name, files, folder)| FoundGroup { kind, name, files, folder: Some(Path::new(folder)) })
        .collect();
    let reads = given.reads.load(std::sync::atomic::Ordering::SeqCst);
    let got = r.library_rigs(&found);
    let want: Vec<&str> = list(&library[1]).iter().map(text).collect();
    c.check(
        "tags: groups found on this PC have the Python app's rig tags, sources.json read once for them",
        got == want && given.reads.load(std::sync::atomic::Ordering::SeqCst) == reads + 1,
        &(got, want),
    );
}

// ---------------------------------------------------------------- the rig map

#[test]
fn the_rig_map_as_the_python_app_reads_it() {
    let mut c = checks();
    let (r, _, _) = rigs_with(Dict::new(), &downloads("rigmap"));
    let items = list(part(&["rigmap", "items"]));
    let keys = list(part(&["rigmap", "unit_key"]));
    let lookups = list(part(&["rigmap", "lookup"]));
    let (mut key, mut lookup) = (Differences::new(), Differences::new());
    for ((it, k), l) in items.iter().zip(keys).zip(lookups) {
        let item = item_of(it);
        let got = unit_key(&item);
        key.note(got == text(k), || format!("{it:?}: {got:?}, the Python app {k:?}"));
        let got = r.map().lookup(&item);
        let ok = match got.as_ref() {
            None => l.is_null(),
            Some(rig) => !l.is_null() && rig_is(rig, l),
        };
        lookup.note(ok, || format!("{it:?}: {got:?}, the Python app {l:?}"));
    }
    c.check(
        "rig map: the unit keys of the lists' entries, of an entry of every database in the map and of odd entries \
         are the Python app's",
        key.none() && items.len() > 200,
        &key,
    );
    c.check("rig map: each entry's rig from its database's measurements is the Python app's", lookup.none(), &lookup);
    let got: Vec<(String, String)> = r.map().site_notes().into_iter().collect();
    let want: Vec<(String, String)> = part(&["rigmap", "site_notes"])
        .as_dict()
        .expect("notes")
        .iter()
        .map(|(k, v)| (k.clone(), text(v).to_owned()))
        .collect();
    c.check(
        "rig map: the rig tags' tooltip notes are the Python app's, word for word and in its order",
        got == want && want.len() > 100,
        &(got.len(), want.len(), got.iter().zip(&want).find(|(a, b)| a != b)),
    );
}

// ---------------------------------------------------------------- the conversions

#[test]
fn the_shipped_conversions_kept_found_and_judged() {
    let mut c = checks();
    let d = rigs::RigData::shipped();
    let kept = part(&["rigconv", "kept"]);
    c.check(
        "conversions: the shipped pairs, databases' own conversions and grid kept are the Python app's",
        kept.at("pairs").as_i64() == Some(d.pairs().len() as i64)
            && kept.at("units").as_i64() == Some(d.units().len() as i64)
            && kept.at("grid").as_i64() == Some(d.grid().len() as i64),
        &(d.pairs().len(), d.units().len(), d.grid().len()),
    );
    let mut find = Differences::new();
    for case in list(part(&["rigconv", "find"])) {
        let case = list(case);
        let got = d.find(text(&case[0]), text(&case[1]), text(&case[2]));
        find.note(conversion_is(got.as_ref(), &case[3]), || format!("{case:?}: {got:?}"));
    }
    c.check("conversions: find gives the Python app's conversion for every pair of rigs and kind", find.none(), &find);
    let mut units = Differences::new();
    for case in list(part(&["rigconv", "find_unit"])) {
        let case = list(case);
        let got = d.find_unit(text(&case[0]), text(&case[1]));
        units.note(conversion_is(got.as_ref(), &case[2]), || format!("{:?} from {:?}", case[0], case[1]));
    }
    c.check("conversions: find_unit gives the Python app's database conversions", units.none(), &units);
    let maybe = |v: &Value| opt_text(v).map(str::to_owned);
    let mut devices = Differences::new();
    for case in list(part(&["rigconv", "devices_for"])) {
        let case = list(case);
        let got = d.devices_for(maybe(&case[0]).as_deref(), maybe(&case[1]).as_deref());
        let want: Vec<&str> = list(&case[2]).iter().map(text).collect();
        devices.note(got == want, || format!("{case:?}: {got:?}"));
    }
    c.check("conversions: the kinds of device each pair of rigs has are the Python app's", devices.none(), &devices);
    let dk = part(&["rigconv", "device_kind"]);
    let (rigs_, names, hints) = (list(dk.at("rigs")), list(dk.at("names")), list(dk.at("hints")));
    let mut want = list(dk.at("kinds")).iter();
    let mut kinds = Differences::new();
    for m in rigs_ {
        for t in rigs_ {
            for n in names {
                for h in hints {
                    let got = d.device_kind(maybe(m).as_deref(), maybe(t).as_deref(), text(n), text(h));
                    let w = text(want.next().expect("a kind"));
                    kinds.note(got == w, || format!("{m:?} {t:?} {n:?} {h:?}: {got:?}, the Python app {w:?}"));
                }
            }
        }
    }
    c.check(
        "conversions: the kind of device for every pair of rigs, target name and measurement words is the Python \
         app's",
        kinds.none() && want.next().is_none(),
        &kinds,
    );
    let mut errors = Differences::new();
    for case in list(part(&["rigconv", "error_of"])) {
        let case = list(case);
        let bands: Option<rigs::Bands> = case[0].as_dict().map(|b| {
            b.iter()
                .filter_map(|(k, v)| {
                    let figures: Option<Vec<f64>> = v.as_list()?.iter().map(Value::as_f64).collect();
                    Some((k.clone(), figures?))
                })
                .collect()
        });
        for (after, want) in [(true, &case[1]), (false, &case[2])] {
            let got = rigs::error_of(bands.as_ref(), after);
            let ok = match got {
                None => want.is_null(),
                Some(e) => !want.is_null() && close(e, number(want)),
            };
            errors.note(ok, || format!("{:?} after {after}: {got:?}, the Python app {want:?}", case[0]));
        }
    }
    c.check("conversions: the error figures of every band set are the Python app's", errors.none(), &errors);
    let spread = part(&["rigconv", "spread"]);
    let got: Vec<f64> = ["iem", "headphone", "other"].iter().map(|k| d.same_rig_spread(k)).collect();
    c.check(
        "conversions: the same-rig spread of IEMs, headphones and others is the Python app's",
        ["iem", "headphone", "other"].iter().zip(&got).all(|(k, g)| close(*g, number(spread.at(k)))),
        &got,
    );
}

fn expected_is(got: &Expected, want: &Value) -> bool {
    let how = serde_plain(got.how);
    let num = |k: &str, g: Option<f64>| match (want.get(k), g) {
        (None, None) => true,
        (Some(w), Some(g)) => close(g, number(w)),
        _ => false,
    };
    want.at("how").as_str() == Some(how.as_str())
        && num("error", got.error)
        && num("rig_part", got.rig_part)
        && want.get("models").and_then(Value::as_i64) == got.models
        && want.get("enabled").and_then(Value::as_bool) == got.enabled
}

/// The word an enum crosses to the page as.
fn serde_plain<T: serde::Serialize>(v: T) -> String {
    let text = base::pyjson::to_string(&v, &base::pyjson::Style::COMPACT).expect("its word");
    text.trim_matches('"').to_owned()
}

#[test]
fn how_close_measurements_get_to_a_target_s_rig_and_the_search_list_s_marks() {
    let mut c = checks();
    let d = rigs::RigData::shipped();
    let maybe = |v: &Value| opt_text(v).map(str::to_owned);
    let mut expected = Differences::new();
    let cases = list(part(&["rigconv", "expected"]));
    for case in cases {
        let case = list(case);
        let got = d.expected_rig_error(
            text(&case[0]),
            maybe(&case[1]).as_deref(),
            maybe(&case[2]).as_deref(),
            maybe(&case[3]).as_deref(),
            case[4].as_bool().expect("enabled"),
        );
        expected
            .note(expected_is(&got, &case[5]), || format!("{:?}: {got:?}, the Python app {:?}", &case[..5], case[5]));
    }
    c.check(
        "ranking: expected_rig_error of every case (kinds of device, rigs, databases, Rig change) is the Python app's",
        expected.none() && cases.len() == 500,
        &expected,
    );
    let got = d.page_units();
    let want = part(&["rigconv", "page_units"]).as_dict().expect("marks");
    let same = got.len() == want.len()
        && got.iter().zip(want).all(|((gk, gv), (wk, wv))| {
            gk == wk
                && gv.len() == list(wv).len()
                && gv.iter().zip(list(wv)).all(|(g, w)| {
                    w.at("from").as_str() == Some(g.from.as_str())
                        && w.at("device").as_str() == Some(g.device.as_str())
                        && w.at("models").as_i64() == Some(g.models)
                        && w.at("error").as_f64() == Some(g.error)
                        && w.at("before").as_f64() == Some(g.before)
                })
        });
    c.check(
        "ranking: the search list's marks of the databases' own conversions are the Python app's",
        same,
        &got.len(),
    );
}

#[test]
fn the_smoothing_the_curves_and_the_conversion_by_the_curve() {
    let mut c = checks();
    let d = rigs::RigData::shipped();
    let sm = part(&["rigconv", "smooth"]);
    let got = d.smooth(&numbers(sm.at("curve"))).unwrap_or_default();
    c.check(
        "curves: a curve smoothed over a third of an octave on the data's grid is the Python app's",
        all_close(&got, &numbers(sm.at("smoothed"))),
        &got.len(),
    );
    let mut curves = Differences::new();
    for case in list(part(&["rigconv", "curve_of"])) {
        let case = list(case);
        let texts: Vec<String> = list(&case[1]).iter().filter_map(file_text).collect();
        let texts: Vec<&str> = texts.iter().map(String::as_str).collect();
        let got = d.curve_of(&texts);
        // (where Python raised an error, a number it couldn't read, its caller took it as no curve: so does this)
        let ok = match (&got, &case[2]) {
            (None, w) => w.is_null() || w.get("error").is_some(),
            (Some(g), w) => !w.is_null() && w.get("error").is_none() && all_close(g, &numbers(w)),
        };
        curves.note(ok, || format!("{:?}: {:?}", case[0], got.as_ref().map(|g| g[..3].to_vec())));
    }
    c.check(
        "curves: the files' curves on the data's grid (curve_of) are the Python app's, for the samples and odd texts",
        curves.none(),
        &curves,
    );
    let mut by_curve = Differences::new();
    let mut seen: Option<(String, Option<Vec<f64>>)> = None;
    for case in list(part(&["rigconv", "by_curve"])) {
        let case = list(case);
        let device = text(&case[0]);
        if seen.as_ref().is_none_or(|(d, _)| d != device) {
            let folder = testkit::samples().join("measurements").join(device);
            let mut names: Vec<PathBuf> = std::fs::read_dir(&folder).unwrap().map(|e| e.unwrap().path()).collect();
            names.sort();
            let texts: Vec<String> = names.iter().map(|p| files::read_fr(p).unwrap()).collect();
            let texts: Vec<&str> = texts.iter().map(String::as_str).collect();
            seen = Some((device.to_owned(), d.curve_of(&texts)));
        }
        let cut = case[6].as_i64().expect("the points cut") as usize;
        let curve = seen.as_ref().and_then(|(_, c)| c.as_deref()).map(|c| &c[..c.len() - cut]);
        let (dev, frm, to, unit) = (text(&case[1]), text(&case[2]), text(&case[3]), opt_text(&case[4]));
        let got = d.find_by_curve(dev, frm, to, curve, unit);
        by_curve.note(conversion_is(got.as_ref(), &case[5]), || format!("{:?}", &case[..5]));
    }
    c.check(
        "curves: the conversion by the measurement's own curve (with a database's own part) is the Python app's",
        by_curve.none(),
        &by_curve,
    );
}

fn status_is(got: &RigStatus, want: &Value, arrays: &[Value]) -> bool {
    let words = |k: &str, g: Option<&str>| want.get(k).map_or(g.is_none(), |v| opt_text(v) == g);
    let conversion = match (want.get("conversion"), &got.conversion) {
        (None, None) => true,
        (Some(i), Some(g)) => {
            all_close(g, &numbers(&arrays[i.as_i64().expect("an index") as usize]))
                && got.uncertainty.as_deref().is_some_and(|u| fingerprint_is(u, want.at("uncertainty")))
                && got.mismatch.as_deref().is_some_and(|m| fingerprint_is(m, want.at("mismatch")))
        }
        _ => false,
    };
    want.at("state").as_str() == Some(serde_plain(got.state).as_str())
        && want.at("applied").as_bool() == Some(got.applied)
        && want.at("enabled").as_bool() == Some(got.enabled)
        && want.at("meas_sure").as_bool() == Some(got.meas_sure)
        && words("meas_rig", got.meas_rig.as_deref())
        && words("target_rig", got.target_rig.as_deref())
        && want.at("target_how").as_str() == Some(got.target_how.as_str())
        && words("device", got.device.as_deref())
        && words("unit", got.unit.as_deref())
        && words("via", got.via.as_deref())
        && want.get("by_curve").and_then(Value::as_bool) == got.by_curve
        && want.get("models").and_then(Value::as_i64) == got.models
        && match (want.get("bands"), &got.bands) {
            (None, None) => true,
            (Some(w), Some(g)) => bands_are(g, w),
            _ => false,
        }
        && conversion
}

#[test]
fn status_for_targets_and_measurements_of_every_case() {
    let mut c = checks();
    let folder = session().folder("status");
    let dl = folder.join("downloads");
    let dbs = std::sync::Arc::new(StandIn::new(&dl));
    let (none, set) = (std::sync::Arc::new(Given::new(Dict::new())), std::sync::Arc::new(Given::new(recorded())));
    let with_none = Rigs::new(none, dbs.clone());
    let with_set = Rigs::new(set, dbs.clone());
    let arrays = list(part(&["rigconv", "arrays"]));
    let mut status = Differences::new();
    let cases = list(part(&["rigconv", "status"]));
    for (n, case) in cases.iter().enumerate() {
        let case = list(case);
        let (target, set_name, key) = (text(&case[0]), text(&case[1]), text(&case[3]));
        let enabled = case[4].as_bool().expect("enabled");
        let mut paths = Vec::new();
        for f in list(&case[2]) {
            let f = list(f);
            let (name, where_) = (text(&f[0]), &f[1]);
            let at = match where_.get("dl").and_then(Value::as_str) {
                Some(sub) => dl.join(sub),
                None => folder.join("cases").join(n.to_string()),
            };
            files::make_folder(&at).expect("a case's folder");
            if let Some(t) = file_text(where_) {
                files::write_atomic(&at.join(name), t.as_bytes()).expect("a case's file");
            }
            paths.push(at.join(name));
        }
        let r = if key == "set" { &with_set } else { &with_none };
        let got = r.status(enabled, &Path::new("C:\\Targets").join(target), &paths);
        status.note(status_is(&got, &case[5], arrays), || format!("{target:?} with {set_name:?} ({key}): {got:?}"));
    }
    c.check(
        "status: the rig state of every recorded target and measurement (same, available by the curve or the \
         average or a database's own conversion, unknown, mixed, nodata; Rig change on and off) is the Python app's",
        status.none() && cases.len() > 60,
        &status,
    );
}

#[test]
fn converted_target_texts_and_values_on_another_grid() {
    let mut c = checks();
    let d = rigs::RigData::shipped();
    let mut texts = Differences::new();
    for case in list(part(&["rigconv", "convert_text"])) {
        let case = list(case);
        let target = file_text(&case[0]).unwrap_or_default();
        let got = d.convert_text(&target, &numbers(&case[1]));
        let want = text(&case[2]);
        texts.note(got == want, || {
            let first = got.lines().zip(want.lines()).find(|(a, b)| a != b);
            format!("{:?}: first line that differs {first:?}", case[0])
        });
    }
    c.check(
        "convert: a target's text with a conversion added (convert_text) is the Python app's, byte for byte",
        texts.none(),
        &texts,
    );
    let on = part(&["rigconv", "on_grid"]);
    let got = d.on_grid(&numbers(on.at("values")), &numbers(on.at("f")));
    c.check(
        "convert: values on the data's grid put on another grid (on_grid) are the Python app's, past both ends too",
        all_close(&got, &numbers(on.at("out"))),
        &got.len(),
    );
}
