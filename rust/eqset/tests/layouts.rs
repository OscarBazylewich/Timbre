//! The EQ apps and their layouts (tests\eq\test_layouts.py, ported): a device's limits leave ranges to fit in, the
//! shelves in use take a device's bands, a graphic EQ app's sliders, a shared layout's band count, each EQ app
//! described with a known layout and file, a choice kept (an old device key becoming the app's), FxSound's band
//! counts from its source. test_a_run_outside_the_device_makes_filters is Best fit's (its unit ports it), and so is
//! the half of test_graphic_eq_apps_keep_their_sliders that reads the words of Settings to try (autoset's).

use base::pyjson::{self, Value};
use eqset::py::{self, Num};
use eqset::{eq_apps, layouts, settings};
use testkit::checks;

fn v(json: &str) -> Value {
    pyjson::loads(json).expect("JSON")
}

fn get<'a>(cfg: &'a Value, path: &str) -> &'a Value {
    py::get_path(cfg, path).unwrap_or(&Value::Null)
}

/// Best fit's settings for a layout, kept within the device's.
fn dv(layout: &str, bf: &str) -> Value {
    let user = v(&format!(r#"{{"best_fit": {{"layout": "{layout}"{}{bf}}}}}"#, if bf.is_empty() { "" } else { ", " }));
    layouts::device_settings(get(&settings::with_auto(&user), "best_fit"))
}

fn nums(xs: &[Num]) -> Vec<f64> {
    xs.iter().map(|x| x.f64()).collect()
}

#[test]
fn ranges_outside_a_device_become_its_own() {
    let mut c = checks();
    // a device's limits leave ranges to fit in (an inverted frequency range or Q from = Q max: every fit failed, an EQ
    // with no filters)
    let md = dv("app:moondrop_free_dsp", r#""freq_range": [12000, 20000]"#);
    let qx = dv("app:qudelix_5k", r#""q_min": 8, "q_max": [10, 12]"#);
    let mi = dv("app:minidsp_2x4hd", r#""q_min": 0.1, "q_max": [0.3]"#);
    let got = [get(&md, "freq_range"), get(&qx, "q_min"), get(&qx, "q_max"), get(&mi, "q_min"), get(&mi, "q_max")];
    c.check(
        "devices: ranges outside a device's become the device's (never empty)",
        py::eq(got[0], &v("[40, 10000]"))
            && py::eq(got[1], &v("0.1"))
            && py::eq(got[2], &v("[7]"))
            && py::eq(got[3], &v("0.5"))
            && py::eq(got[4], &v("[6]")),
        &got,
    );
}

#[test]
fn shelves_in_use_take_bands() {
    let mut c = checks();
    // the shelves never overfill a device whose bands hold them too (Voicemeeter: 6 cells, 2 shelves + 4 peaking)
    let vm = |low: bool, high: bool| {
        dv("app:voicemeeter", &format!(r#""filter_counts": [1, 5, 9], "low_shelf": {low}, "high_shelf": {high}"#))
    };
    let all = [vm(true, true), vm(true, false), vm(false, false)];
    let got: Vec<(Value, Value, Value)> = all
        .iter()
        .map(|x| (get(x, "low_shelf").clone(), get(x, "high_shelf").clone(), get(x, "filter_counts").clone()))
        .collect();
    let want = vec![
        (Value::Bool(true), Value::Bool(true), v("[1, 4]")),
        (Value::Bool(true), Value::Bool(false), v("[1, 5]")),
        (Value::Bool(false), Value::Bool(false), v("[1, 5, 6]")),
    ];
    c.check(
        "devices: the shelves in use take bands from the peaking filters, and stay on (Voicemeeter's 6 bands: 4 \
         peaking filters with both shelves, 5 with one, 6 with none)",
        got == want && all[0].get("start_add").is_none(),
        &got,
    );
}

#[test]
fn graphic_eq_apps_keep_their_sliders() {
    let mut c = checks();
    // a graphic EQ app's sliders: its stated range and steps, whatever best_fit.bands was left at
    let fx = settings::with_auto(&v(
        r#"{"best_fit": {"layout": "app:fxsound", "bands": {"gain_min": -16, "gain_max": 16, "step": 0.1}}}"#,
    ));
    let got = layouts::sliders(get(&fx, "best_fit"));
    c.check(
        "graphic EQ apps: their sliders' range and steps are kept (FxSound ±12 dB in 1 dB)",
        got == Some((-12.0, 12.0, 1.0)),
        &got,
    );
}

#[test]
fn shared_layout_band_count() {
    let mut c = checks();
    let groups: std::collections::BTreeSet<String> = layouts::listing().into_iter().map(|r| r.group).collect();
    let want: std::collections::BTreeSet<String> =
        ["Any", "Graphic EQ", "EQ apps (Your EQ app)"].iter().map(|s| (*s).to_owned()).collect();
    c.check(
        "EQ apps: a shared layout's band count from the layout itself; no empty 'Devices' group",
        eq_apps::summary("boom3d").starts_with("31 graphic EQ bands")
            && eq_apps::summary("spotify").starts_with("6 graphic EQ bands")
            && groups == want,
        &(eq_apps::summary("boom3d"), groups),
    );
}

/// The file types Save filters writes (exports.FORMATS): the switches of settings' "export".
fn formats() -> Vec<String> {
    let export = get(settings::defaults(), "export").as_dict().unwrap();
    export.iter().filter(|(_, x)| matches!(x, Value::Bool(_))).map(|(k, _)| k.clone()).collect()
}

#[test]
fn each_eq_app_described() {
    let mut c = checks();
    // the EQ apps: each described, sourced, with a layout Best fit knows and a file the app can write. (no steps to
    // load the EQ, "how"; "note" is the one line of limits that the ⓘ of Your EQ app shows, with no end period and
    // no "how" beside it)
    let raw = pyjson::loads(include_str!("../data/eq_apps.json")).unwrap();
    let t = eq_apps::table();
    let bad: Vec<&str> = t
        .apps
        .iter()
        .filter(|a| {
            !(!a.name.is_empty()
                && !a.note.is_empty()
                && !a.note.ends_with('.')
                && get(&raw, &format!("apps.{}", a.key)).get("how").is_none()
                && a.source.starts_with("http")
                && !a.platforms.is_empty()
                && a.platforms.iter().all(|p| t.platforms.contains(p))
                && layouts::keys().contains(&eq_apps::layout_key(&a.key))
                && a.file.as_ref().is_none_or(|f| formats().contains(f)))
        })
        .map(|a| a.key.as_str())
        .collect();
    c.check(
        "EQ apps: each has platforms, a source, its one line of limits, a known layout and file",
        bad.is_empty() && formats().len() == 8,
        &bad,
    );
}

#[test]
fn eq_app_choice_kept() {
    let mut c = checks();
    // (an old device key with no app chosen: the app's layout, and the app; a listed app keeps its own layout,
    // settings' app_sets_layout)
    let c_app = settings::with_auto(&v(r#"{"eq_app": "", "best_fit": {"layout": "moondrop_free_dsp"}}"#));
    let mut bf_vm = get(settings::defaults(), "best_fit").clone();
    for (k, x) in [
        ("layout", v(r#""app:voicemeeter""#)),
        ("filter_counts", v("[3, 6, 20]")),
        ("low_shelf", v("true")),
        ("high_shelf", v("true")),
    ] {
        py::set_path(&mut bf_vm, k, x);
    }
    let counts = get(&layouts::device_settings(&bf_vm), "filter_counts").clone();
    c.check(
        "EQ apps: a choice is kept, an old device key becomes the app's; an app's shelves take its bands (Voicemeeter 6)",
        get(&c_app, "eq_app").as_str() == Some("moondrop_free_dsp")
            && get(&c_app, "best_fit.layout").as_str() == Some("app:moondrop_free_dsp")
            && get(&settings::with_auto(&v(r#"{"eq_app": "poweramp"}"#)), "eq_app").as_str() == Some("poweramp")
            && get(&settings::with_auto(&v(r#"{"eq_app": "nope"}"#)), "eq_app").as_str() == Some("")
            && counts == v("[3, 4]"),
        &(get(&c_app, "eq_app"), counts),
    );
}

#[test]
fn notes_of_peace_and_neutron() {
    let mut c = checks();
    // (no "(±60 dB max)" in the note of Peace, as no source of Peace states it; Neutron's store pages state 4 to 130
    // bands)
    let notes = [eq_apps::app("peace").unwrap().note.as_str(), eq_apps::app("neutron").unwrap().note.as_str()];
    let peace = layouts::device("app:peace").unwrap();
    c.check(
        "EQ apps: the note of Peace is \u{201c}Up to 31 bands · ±30 dB\u{201d} and that of Neutron \u{201c}4–130 \
         bands\u{201d}, and Peace stays a device of 31 bands and ±30 dB",
        notes == ["Up to 31 bands · ±30 dB", "4–130 bands"]
            && peace.bands == Some(31)
            && peace.gain == Some((Num::Int(-30), Num::Int(30))),
        &notes,
    );
}

// ---------------------------------------------------------------- FxSound's band counts

#[test]
fn fxsound_offers_its_five_counts() {
    let mut c = checks();
    let sets = eq_apps::band_sets("fxsound");
    let counts: Vec<usize> = sets.iter().map(|s| s.count).collect();
    let rising = |f: &[f64]| f.windows(2).all(|w| w[0] < w[1]);
    c.check(
        "FxSound: offers 5, 10, 15, 20 and 31 bands, each set with that many rising frequencies",
        layouts::counts("app:fxsound") == [5, 10, 15, 20, 31]
            && counts == [5, 10, 15, 20, 31]
            && sets.iter().all(|s| s.freqs.len() == s.count && rising(&nums(&s.freqs))),
        &counts,
    );
    // the Q of FxSound for a count: max(1, sqrt(r) / (r - 1)), r the ratio of two bands next to each other
    // (GraphicEqSet.cpp lines 106-116 and 512-524, the source in eq_apps.json)
    let fx_q = |f: &[f64]| {
        let r = (f[f.len() - 1] / f[0]).powf(1.0 / (f.len() - 1) as f64);
        (r.sqrt() / (r - 1.0)).max(1.0)
    };
    let qs: Vec<f64> = sets.iter().map(|s| s.q.f64()).collect();
    c.check(
        "FxSound: the Q of each count is 1.0, 1.598, 2.148, 2.828 and 4.333, as its formula gives",
        qs == [1.0, 1.598, 2.148, 2.828, 4.333]
            && sets.iter().all(|s| (fx_q(&nums(&s.freqs)) - s.q.f64()).abs() < 0.0006),
        &sets.iter().map(|s| (s.q.f64(), fx_q(&nums(&s.freqs)))).collect::<Vec<_>>(),
    );
    let fx = v(r#"{"layout": "app:fxsound"}"#);
    let set_of = |n: usize| sets.iter().find(|s| s.count == n).map(|s| (nums(&s.freqs), s.q.f64()));
    c.check(
        "FxSound: bands() gives the set of a count, and the default set with no count",
        sets.iter().all(|s| layouts::bands(&fx, Some(s.count)) == set_of(s.count))
            && layouts::bands(&fx, None) == set_of(10),
        &layouts::bands(&fx, None),
    );
    c.check(
        "layouts: the summary of FxSound names its band counts",
        layouts::summary("app:fxsound").as_deref()
            == Some("5, 10, 15, 20, or 31 bands: Best fit adjusts only their gains."),
        &layouts::summary("app:fxsound"),
    );
    let none: Vec<(&str, Vec<usize>)> = ["app:foobar2000", "graphic_10", "bands", "any", "app:peace"]
        .iter()
        .map(|k| (*k, layouts::counts(k)))
        .collect();
    c.check(
        "layouts: foobar2000, the 10-band graphic EQ, Your bands and the parametric layouts have no band counts",
        none.iter().all(|(_, n)| n.is_empty()),
        &none,
    );
}

#[test]
fn fxsound_bands_are_the_tables_of_its_source() {
    let mut c = checks();
    // The tables of FxSound, from the source: GraphicEqSet.cpp lines 118-250 and 430-492 of fxsound-app (main, file
    // commit 5246dbd9 of 2026-08-22, fetched 2026-11-24): a changed inner frequency (115.734 -> 120 Hz) passed the
    // checks of that time, which looked only at the number of bands, the two ends and the Q. These tables also fix
    // the two ends of each set.
    let iso_31 = [
        20.0, 25.0, 31.5, 40.0, 50.0, 63.0, 80.0, 100.0, 125.0, 160.0, 200.0, 250.0, 315.0, 400.0, 500.0, 630.0, 800.0,
        1000.0, 1250.0, 1600.0, 2000.0, 2500.0, 3150.0, 4000.0, 5000.0, 6300.0, 8000.0, 10000.0, 12500.0, 16000.0,
        20000.0,
    ];
    let source: [(usize, Vec<f64>); 5] = [
        (5, vec![62.5, 250.0, 1000.0, 4000.0, 16000.0]),
        (10, vec![62.5, 115.734, 214.311, 396.85, 734.867, 1360.79, 2519.84, 4666.12, 8640.48, 16000.0]),
        (
            15,
            vec![
                25.0, 40.0, 63.0, 100.0, 160.0, 250.0, 400.0, 630.0, 1000.0, 1600.0, 2500.0, 4000.0, 6300.0, 10000.0,
                16000.0,
            ],
        ),
        (
            20,
            vec![
                20.0, 31.5, 40.0, 63.0, 80.0, 125.0, 160.0, 250.0, 315.0, 500.0, 630.0, 1000.0, 1250.0, 2000.0, 2500.0,
                4000.0, 5000.0, 8000.0, 10000.0, 16000.0,
            ],
        ),
        (31, iso_31.to_vec()),
    ];
    let sets = eq_apps::band_sets("fxsound");
    let wrong: Vec<usize> = source
        .iter()
        .filter(|(n, f)| sets.iter().find(|s| s.count == *n).is_none_or(|s| nums(&s.freqs) != *f))
        .map(|(n, _)| *n)
        .collect();
    c.check(
        "FxSound: every frequency of its 5, 10, 15, 20 and 31 bands is the one of the tables of FxSound",
        sets.len() == source.len() && wrong.is_empty(),
        &wrong,
    );
    // (FxSound makes its 10 bands by a formula: evenly on a log scale from 62.5 Hz to 16 kHz)
    let ten = sets.iter().find(|s| s.count == 10).map(|s| nums(&s.freqs)).unwrap_or_default();
    let by_formula: Vec<f64> = (0..10).map(|i| 62.5 * 256f64.powf(f64::from(i) / 9.0)).collect();
    c.check(
        "FxSound: its 10 bands are 62.5 Hz × 256^(i/9), within 0.01 Hz",
        ten.len() == 10 && ten.iter().zip(&by_formula).all(|(a, b)| (a - b).abs() < 0.01),
        &(ten, by_formula),
    );
}
