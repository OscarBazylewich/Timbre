//! The automatic settings (tests\eq\test_autoset.py's checks, ported; each keeps its Python name): what their notes
//! say (a device's limits, one value and its fact a line), Best fit at every former search level valid and within the
//! limits, the filter counts and the audible pick, FxSound's band counts, the texts of what a run tries, the time and
//! its estimate, the analysis's key; and timing.json through a power cut and damaged (test_files_survive.py's timing
//! half).
//!
//! The sample's analysis is made once for the file, from the app's sample target and device as Calculate loads them;
//! the other checks use made-up analyses. The checks of the build that fitted each count on its own from random
//! starts ("scratch") are not ported: that build isn't (the main session's T6).

use std::sync::OnceLock;

use autoset::{
    Analysis, Costs, Timing, analyse, analysis_key, apply, auto_result_on, describe, describe_short, fmt_time, plan,
};
use base::files;
use base::pyjson::{self, Value};
use eqset::layouts;
use eqset::settings::{self, set_path};
use testkit::{checks, saved_under_cut, session};

fn v(text: &str) -> Value {
    pyjson::loads(text).expect("JSON")
}

/// Settings as a run gets them (settings.with_auto).
fn with_auto(user: &str) -> Value {
    settings::with_auto(&v(user))
}

/// A made-up analysis of a device's curves (test_autoset.py's AN), these values over.
fn an(over: &str) -> Analysis {
    let mut base = v(r#"{"features": 12, "no_eq_rms": 3, "band_top": 10000, "band_why": "default", "n_files": 1,
        "unstable_from": null, "need_boost": 8, "boost_at": 3000, "need_cut": -6, "cut_at": 100, "q_need": 3,
        "q_at": 2000, "bass_step": 0, "treble_step": 0, "data_top": 20000, "agree_to": null}"#);
    if let (Value::Dict(b), Value::Dict(o)) = (&mut base, v(over)) {
        b.extend(o);
    }
    pyjson::from_value(base).expect("an analysis")
}

/// {path: text} of the notes for these settings and the made-up analysis with these values over.
fn notes(user: &str, over: &str) -> Vec<(String, String)> {
    plan(&with_auto(user), &an(over)).notes.into_iter().map(|n| (n.path, n.text)).collect()
}

fn note<'a>(notes: &'a [(String, String)], path: &str) -> Option<&'a str> {
    notes.iter().find(|(p, _)| p == path).map(|(_, t)| t.as_str())
}

/// The app's sample target and device as Calculate loads them: (curves, measurement texts, target text).
fn sample() -> &'static (curves::Curves, Vec<String>, String) {
    static SAMPLE: OnceLock<(curves::Curves, Vec<String>, String)> = OnceLock::new();
    SAMPLE.get_or_init(|| {
        let folder = testkit::samples().join("measurements").join(testkit::SAMPLE_DEVICE);
        let mut names: Vec<_> = std::fs::read_dir(&folder)
            .expect("the sample device's folder")
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x == "txt" || x == "csv"))
            .collect();
        names.sort();
        let texts: Vec<String> = names.iter().map(|p| files::read_fr(p).expect("a sample file")).collect();
        let target = files::read_fr(&testkit::samples().join("targets").join(testkit::SAMPLE_TARGET))
            .expect("the sample target");
        let refs: Vec<&str> = texts.iter().map(String::as_str).collect();
        let curves = curves::load_curves(&curves::Site::default(), &curves::TargetAdjust::default(), &refs, &target)
            .expect("the sample's curves");
        (curves, texts, target)
    })
}

/// The sample curves' analysis, as the automatic settings make it.
fn analysis() -> &'static Analysis {
    static AN: OnceLock<Analysis> = OnceLock::new();
    AN.get_or_init(|| {
        let (curves, texts, _) = sample();
        let refs: Vec<&str> = texts.iter().map(String::as_str).collect();
        analyse(&with_auto("{}"), curves, &refs).expect("the sample's analysis")
    })
}

/// A timing.json of the test's own (none yet), with 1.7.17's costs.
fn timing(name: &str) -> Timing {
    Timing::new(session().folder(name).join(autoset::TIMING_FILE), Costs::PYTHON)
}

// ---------------------------------------------------------------- the notes

#[test]
fn notes_say_which_limit_lowered_the_gain_and_q() {
    // ("Max gain +3 dB: largest needed is +8.0 dB" looked like a mistake; the note now says that the EQ app's own
    // limit set the value. No such words when the curves set it.)
    let mut c = checks();
    let free = notes(r#"{"mode": "best_fit"}"#, "{}");
    let app = notes(r#"{"mode": "best_fit", "best_fit": {"layout": "app:moondrop_free_dsp"}}"#, "{}");
    let app_q = notes(r#"{"mode": "best_fit", "best_fit": {"layout": "app:minidsp_2x4hd"}}"#, r#"{"q_need": 8}"#);
    let found = (
        (note(&free, "best_fit.gain_max"), note(&free, "best_fit.q_max")),
        (note(&app, "best_fit.gain_max"), note(&app, "best_fit.q_max")),
        note(&app_q, "best_fit.q_max"),
    );
    c.check(
        "automatic settings: a gain or Q note says “(app limit)” when that limit, not the curves, set its value, and \
         not otherwise",
        found
            == (
                (
                    Some("Max gain +10 dB: largest needed is +8.0 dB"),
                    Some("Max Q 4 (also tries Q 5): sharpest peak/dip is Q 3.0"),
                ),
                (
                    Some("Max gain +3 dB (app limit): largest needed is +8.0 dB"),
                    Some("Max Q 4 (also tries Q 5): sharpest peak/dip is Q 3.0"),
                ),
                Some("Max Q 6 (app limit): sharpest peak/dip is ~Q 8.0"),
            ),
        &found,
    );
}

#[test]
fn no_note_for_what_the_eq_app_cannot_take() {
    // (the list said "Low shelf on" for an app with no shelves)
    let mut c = checks();
    let low = r#"{"bass_step": -4}"#; // (the bass 4 dB above the target: Low shelf on)
    let free = notes(r#"{"mode": "best_fit"}"#, low);
    let no_shelves = notes(r#"{"mode": "best_fit", "best_fit": {"layout": "app:moondrop_free_dsp"}}"#, low);
    let shelves = notes(r#"{"mode": "best_fit", "best_fit": {"layout": "app:minidsp_2x4hd"}}"#, low);
    let of = |n: &[(String, String)]| {
        (note(n, "best_fit.filter_counts").map(str::to_owned), note(n, "best_fit.low_shelf").map(str::to_owned))
    };
    let found = [of(&free), of(&no_shelves), of(&shelves)];
    let shelf = Some("Low shelf on: bass is 4.0 dB above target".to_owned());
    let counts = |t: &str| Some(t.to_owned());
    c.check(
        "automatic settings: no “Low shelf on” note when the EQ app has no shelves (the note stays in other cases)",
        found
            == [
                (counts("Maximum 32 filters: 12 peaks/dips to correct"), shelf.clone()),
                (counts("Maximum 9 filters: 12 peaks/dips to correct"), None),
                (counts("Maximum 9 filters: 12 peaks/dips to correct"), shelf),
            ],
        &found,
    );
}

#[test]
fn graphic_eq_has_only_the_range_note() {
    // (no line "{layout}: Best fit adjusts only the gains of the bands."; the gray line below Best fit in Settings
    // says it)
    let mut c = checks();
    let found = notes(r#"{"mode": "best_fit", "best_fit": {"layout": "graphic_10"}}"#, "{}");
    c.check(
        "automatic settings: a graphic EQ layout has only the note of the fit range (no line that Best fit adjusts \
         only the gains)",
        found
            == [(
                "scoring.band_hz.1".to_owned(),
                "Fit up to 10 kHz (default): measurements above 10 kHz vary with fit".to_owned(),
            )],
        &found,
    );
}

// ---------------------------------------------------------------- FxSound's band counts (one EQ for each, no setting)

const RANGE_NOTE: &str = "Fit up to 10 kHz (default): measurements above 10 kHz vary with fit";

fn fx(auto: bool) -> Value {
    with_auto(&format!(
        r#"{{"mode": "best_fit", "auto": {{"enabled": {auto}}}, "best_fit": {{"layout": "app:fxsound"}}}}"#
    ))
}

#[test]
fn fxsound_notes_say_bands() {
    let mut c = checks();
    let p = plan(&fx(true), &an("{}"));
    let n: Vec<(&str, &str)> = p.notes.iter().map(|n| (n.path.as_str(), n.text.as_str())).collect();
    c.check(
        "automatic settings: FxSound gets the audible pick with its note in the words for bands, and no value of Best \
         fit (the run fits every band count, with no setting for them)",
        p.values.get("scoring.pick") == Some(&Value::from("audible"))
            && p.values.get("scoring.ear_db") == Some(&Value::Float(0.25))
            && n == [
                ("scoring.band_hz.1", RANGE_NOTE),
                ("scoring.pick", "Fewest bands for the same sound (≤ 0.25 dB)"),
            ]
            && !p.values.keys().any(|k| k.starts_with("best_fit.")),
        &(&p.values, &n),
    );
    let other = plan(&with_auto(r#"{"mode": "best_fit"}"#), &an("{}"));
    let g10 = plan(&with_auto(r#"{"mode": "best_fit", "best_fit": {"layout": "graphic_10"}}"#), &an("{}"));
    let pick = other.notes.iter().find(|n| n.path == "scoring.pick").map(|n| n.text.as_str());
    c.check(
        "automatic settings: the note of Best result in the words for filters for a parametric layout, and none for a \
         graphic layout with one set of bands",
        pick == Some("Fewest filters for the same sound (≤ 0.25 dB)") && !g10.values.contains_key("scoring.pick"),
        &g10.values.keys().collect::<Vec<_>>(),
    );
}

#[test]
fn fxsound_texts_of_what_a_run_tries() {
    let mut c = checks();
    let found: Vec<(String, String)> =
        [true, false].iter().map(|&a| (describe(&fx(a)), describe_short(&fx(a)))).collect();
    let want = (
        "FxSound: 5 EQs (5, 10, 15, 20, and 31 bands), -12 to 12 dB (1 dB steps)".to_owned(),
        "5 EQs, 5 to 31 bands".to_owned(),
    );
    c.check(
        "automatic settings: the texts of what a run tries for FxSound name its 5 EQs and band counts, with Automatic \
         settings on and off",
        found == [want.clone(), want],
        &found,
    );
    let g10 = with_auto(r#"{"mode": "best_fit", "best_fit": {"layout": "graphic_10"}}"#);
    let found = (describe(&g10), describe_short(&g10));
    c.check(
        "automatic settings: the texts for a graphic layout without band counts are as before",
        found == ("10-band graphic EQ: 10 band gains, -12 to 12 dB (0.1 dB steps)".to_owned(), "10 bands".to_owned()),
        &found,
    );
}

#[test]
fn estimate_and_learn_with_band_counts() {
    let mut c = checks();
    let t = timing("band counts");
    let g10 = with_auto(r#"{"mode": "best_fit", "best_fit": {"layout": "graphic_10"}}"#);
    let (e5, eg) = (t.estimate(&fx(true)), t.estimate(&g10));
    c.check(
        "automatic settings: the time estimate of FxSound's 5 band counts is 0.25 s more than one graphic fit (0.6 s) \
         and stays under 2 s",
        eg == 0.6 && ((e5 - eg) - 0.25).abs() < 1e-9 && e5 < 2.0,
        &(eg, e5),
    );
    let parametric = with_auto(r#"{"mode": "best_fit"}"#);
    let before = t.estimate(&parametric);
    let said = t.learn(&fx(true), 0.3);
    c.check(
        "automatic settings: a run of several band counts is learned from without an error and changes no estimate of \
         a parametric run (it has no fitting work to compare)",
        said.is_ok() && t.estimate(&parametric) == before,
        &said,
    );
    // (the app's own costs keep the rule: one more step for each band count, the whole run under 2 s)
    let app = Timing::new(t.path().to_owned(), Costs::APP);
    let (a5, ag) = (app.estimate(&fx(true)), app.estimate(&g10));
    c.check(
        "the time estimate with the app's costs: FxSound's 5 band counts take 5 steps more than one graphic fit, and \
         stay under 2 s",
        ((a5 - ag) - 5.0 * Costs::APP.per_band_count).abs() < 1e-9 && a5 < 2.0,
        &(ag, a5),
    );
}

#[test]
fn range_note_gives_its_cause() {
    let mut c = checks();
    let found: Vec<String> = [
        r#"{"band_why": "agree", "band_top": 16000, "n_files": 4}"#,
        r#"{"band_why": "data", "band_top": 8000, "data_top": 8500}"#,
        r#"{"band_why": "unstable", "band_top": 8000, "unstable_from": 8600, "n_files": 3}"#,
    ]
    .iter()
    .map(|over| note(&notes(r#"{"mode": "best_fit"}"#, over), "scoring.band_hz.1").unwrap_or_default().to_owned())
    .collect();
    c.check(
        "automatic settings: the note of the fit range gives its cause (the files agree, no data, the files diverge)",
        found
            == [
                "Fit up to 16 kHz: your 4 files stay consistent until here",
                "Fit up to 8 kHz: no measurement data above 8.5 kHz",
                "Fit up to 8 kHz: your 3 files diverge above 8.6 kHz",
            ],
        &found,
    );
}

#[test]
fn moved_value_note_names_the_setting_and_the_values() {
    // (the note said only "Set above your “from” value (12000)."; it now names the setting as Settings does
    // (settings.AUTO_NAMES) and gives the new value and yours with their unit)
    let mut c = checks();
    let cfg = with_auto(
        r#"{"mode": "best_fit", "scoring": {"band_hz": [12000, 20000]}, "auto": {"manual": ["scoring.band_hz.0"]}}"#,
    );
    let last = plan(&cfg, &an("{}")).notes.pop().map(|n| (n.path, n.text));
    let name = settings::AUTO_NAMES.iter().find(|(p, _)| *p == "scoring.band_hz.1").map(|(_, n)| *n);
    c.check(
        "automatic settings: the note of a value moved past your own “from” value names the setting and gives the new \
         value and your value with their unit",
        last == Some((
            "scoring.band_hz.1".to_owned(),
            "Auto-adjusted Fit up to: 15 kHz (your minimum is 12 kHz)".to_owned(),
        )) && name == Some("Fit up to"),
        &last,
    );
    // (the other side: "Gain from", automatic, under your lowest "to" value. The limits of today keep "to" at 0 dB or
    // more and "Gain from" at -6 dB or less, so no settings of a person get here: the value is put past the limits)
    let mut cfg = with_auto(r#"{"mode": "best_fit", "auto": {"manual": ["best_fit.gain_max"]}}"#);
    set_path(&mut cfg, "best_fit.gain_max", v("[-10, 6]"));
    let p = plan(&cfg, &an("{}"));
    let last = p.notes.last().map(|n| (n.path.as_str(), n.text.as_str()));
    c.check(
        "automatic settings: a value moved under your own “to” value: its note gives the new value and your maximum \
         with their unit",
        last == Some(("best_fit.gain_min", "Auto-adjusted Gain from: -11 dB (your maximum is -10 dB)"))
            && p.values.get("best_fit.gain_min") == Some(&Value::Int(-11)),
        &(last, p.values.get("best_fit.gain_min")),
    );
}

#[test]
fn each_note_a_line() {
    // each note: the value and the fact about your curves behind it, in a line (why the app works so: Help)
    let mut c = checks();
    let busy =
        an(r#"{"treble_step": 4, "bass_step": -4, "unstable_from": 5600, "band_why": "unstable", "n_files": 10}"#);
    let p = plan(&with_auto(r#"{"mode": "best_fit", "auto": {"level": 100}}"#), &busy);
    let wordy: Vec<&str> =
        p.notes.iter().map(|n| n.text.as_str()).filter(|t| t.chars().count() > 80 || t.contains("test")).collect();
    c.check(
        "automatic settings: each note is a value and its fact in a line (the reasons are on the Help page)",
        wordy.is_empty() && p.notes.len() >= 5,
        &wordy,
    );
}

// ---------------------------------------------------------------- every method and slider end

#[test]
fn every_method_and_level_valid() {
    // automatic settings: every method and slider end within the limits, pairs in order
    let mut c = checks();
    for (mode, _) in settings::MODES {
        for lv in [0, 50, 100] {
            let mut c2 = with_auto(&format!(r#"{{"mode": "{mode}", "auto": {{"level": {lv}}}}}"#));
            let p = plan(&c2, analysis());
            apply(&mut c2, &p.values);
            let mut clamped = c2.clone();
            settings::clamp(&mut clamped);
            c.check(
                &format!("auto settings: {mode} at {lv} valid, with reasons"),
                eqset::py::eq(&clamped, &c2) && !p.notes.is_empty(),
                &p.values,
            );
        }
    }
}

#[test]
fn counts_reach_their_ceiling() {
    // no cap below where fits stop improving: the counts reach their ceiling, the audible pick at 0.25 dB
    let mut c = checks();
    let values = plan(&with_auto(r#"{"mode": "best_fit"}"#), analysis()).values;
    let reach = (
        values.get("best_fit.filter_counts").and_then(Value::as_list).and_then(|l| l.last()).cloned(),
        values.get("scoring.pick").cloned(),
        values.get("scoring.ear_db").cloned(),
    );
    let ceiling = settings::Rules::this_pc().limit("best_fit.filter_counts").map(|l| l.max.value());
    c.check(
        "auto settings: filter counts reach their ceiling, the audible pick (0.25 dB)",
        reach == (ceiling, Some(Value::from("audible")), Some(Value::Float(0.25))),
        &reach,
    );
}

// ---------------------------------------------------------------- yours, and eq_auto's answer

#[test]
fn your_settings_keep_their_values() {
    // (BE-AUTO-05: a setting you changed keeps its value through new measurements and targets until handed back)
    let mut c = checks();
    let mut cfg = with_auto(
        r#"{"mode": "best_fit", "best_fit": {"gain_max": [4], "low_shelf": true},
            "auto": {"manual": ["best_fit.gain_max", "best_fit.low_shelf"]}}"#,
    );
    let p = plan(&cfg, &an("{}"));
    apply(&mut cfg, &p.values);
    let bf = cfg.get("best_fit").expect("best_fit");
    let got = auto_result_on(&cfg, Some(&an("{}")), &timing("yours"), 2);
    c.check(
        "the automatic values never change a setting you set (auto.manual), the others take theirs; eq_auto says which \
         of its values are yours",
        bf.get("gain_max") == Some(&v("[4]"))
            && bf.get("low_shelf") == Some(&Value::Bool(true))
            && bf.get("q_max") == p.values.get("best_fit.q_max")
            && got.manual == ["best_fit.gain_max", "best_fit.low_shelf"],
        &(bf, &got.manual),
    );
}

#[test]
fn eq_auto_with_no_curves_or_automatic_settings_off() {
    // (BE-AUTO-10: with no curves yet, Settings to try still describes a run of the settings as they are)
    let mut c = checks();
    let t = timing("eq_auto");
    let cfg = with_auto(r#"{"mode": "best_fit", "best_fit": {"gain_max": [6], "q_max": [2, 3]}}"#);
    let none = auto_result_on(&cfg, None, &t, 2);
    let off_cfg = with_auto(r#"{"mode": "best_fit", "auto": {"enabled": false}}"#);
    let off = auto_result_on(&off_cfg, Some(&an("{}")), &t, 2);
    let est = t.estimate_on(&cfg, 2);
    c.check(
        "eq_auto with no analysis (no curves yet) and with automatic settings off: no values, notes or settings of \
         yours, and Settings to try describes a run of the settings as they are, with its time",
        none.values.is_empty()
            && none.notes.is_empty()
            && none.manual.is_empty()
            && none.search == describe(&cfg)
            && none.short == describe_short(&cfg)
            && none.short == "4 EQs, 1 to 10 filters"
            && none.seconds == eqset::py::round_places(est, 1)
            && none.time == fmt_time(est)
            && none.analysis.is_none()
            && off.values.is_empty()
            && !off.enabled
            && off.search == describe(&off_cfg)
            && off.analysis.is_some(),
        &(none, off),
    );
}

#[test]
fn analysis_refused_in_pythons_words() {
    // (files no program writes: a frequency past any number, no files at all; Python's errors, shown in Settings to
    // try)
    let mut c = checks();
    let (curves, _, _) = sample();
    let cfg = with_auto("{}");
    let got = (analyse(&cfg, curves, &["1e999 5\n"]).map(|_| ()), analyse(&cfg, curves, &[]).map(|_| ()));
    c.check(
        "the analysis of a file whose data reaches past any number, and of no files, says Python's words",
        got == (
            Err("cannot convert float infinity to integer".to_owned()),
            Err("min() iterable argument is empty".to_owned()),
        ),
        &got,
    );
}

#[test]
fn blank_lines_cant_hold_up_the_analysis() {
    // (the top of a file's data was looked for again from each line of a run of blank lines to the run's end: 80,000
    // blank lines after a sample file took 8.5 s, and 300,000 would take about 2 minutes by that growth, while
    // Calculate waited at "Loading files…". 1.7.17's expression too)
    let mut c = checks();
    let (curves, texts, _) = sample();
    let want = (analyse(&with_auto("{}"), curves, &[texts[0].as_str()]).map(|a| a.data_top), 30000.0);
    let after = format!("{}{}", texts[0], "\n".repeat(300_000));
    let between =
        format!("20 1\n{}notes\n{}30000 2\n{}", "  \r\n".repeat(100_000), "\t\n".repeat(100_000), "\n".repeat(100_000));
    let (tx, rx) = std::sync::mpsc::channel();
    let started = std::time::Instant::now();
    std::thread::spawn(move || {
        let top = analyse(&with_auto("{}"), curves, &[&after]).map(|a| a.data_top);
        let _ = tx.send((top, autoset::file_top(&between)));
    });
    let got = rx.recv_timeout(testkit::seconds(2.0));
    c.check(
        "the analysis: a file with 300,000 blank lines after its data, or between its lines, is read in under 2 s \
         (more on a busy PC), and its top is the same",
        got.as_ref().is_ok_and(|g| *g == want),
        &(got, started.elapsed()),
    );
}

// ---------------------------------------------------------------- the analysis's key

#[test]
fn analysis_key_follows_the_curves() {
    // a run uses the page's analysis only for the curves it was made from
    let mut c = checks();
    let (_, mts, tts) = sample();
    let mts: Vec<&str> = mts.iter().map(String::as_str).collect();
    let cfg = with_auto("{}");
    let key = analysis_key(&cfg, &mts, tts);
    let mut moved = cfg.clone();
    set_path(&mut moved, "scoring.band_hz.1", Value::Int(12000)); // (the automatic "to" changing: same key)
    c.check(
        "runs: the analysis key follows the curves, not the automatic scored range",
        key == analysis_key(&moved, &mts, tts) && key != analysis_key(&cfg, &mts[..1], tts),
        &key,
    );
}

// ---------------------------------------------------------------- Best fit's plans (grown one filter at a time)

#[test]
fn grows_by_default_every_count_at_every_search() {
    let mut c = checks();
    let d = settings::defaults().get("best_fit").expect("best_fit");
    let grow = an(r#"{"features": 10, "need_boost": 6}"#);
    let plans: Vec<_> = [0, 50, 100]
        .iter()
        .map(|lv| plan(&with_auto(&format!(r#"{{"mode": "best_fit", "auto": {{"level": {lv}}}}}"#)), &grow).values)
        .collect();
    let every: Vec<Value> = (1..=32).map(Value::Int).collect();
    c.check(
        "Best fit: grows by default, no website seeding; the automatic settings: every filter count, the audible pick \
         (0.25 dB), no seeding, at every search",
        d.get("build").is_none()
            && d.get("seed_with_site").is_none()
            && settings::default_of("scoring.pick") == Some(&Value::from("audible"))
            && plans.iter().all(|v| {
                !v.contains_key("best_fit.seed_with_site")
                    && v.get("scoring.pick") == Some(&Value::from("audible"))
                    && v.get("scoring.ear_db") == Some(&Value::Float(0.25))
                    && v.get("best_fit.filter_counts") == Some(&Value::List(every.clone()))
            }),
        &plans.iter().map(|v| v.get("scoring.pick").cloned()).collect::<Vec<_>>(),
    );
}

// ---------------------------------------------------------------- the short text of what a run tries

/// Best fit with one boost limit, one Q limit and one penalty (one growing EQ per limit), these settings over.
fn short_cfg(over: &[(&str, Value)]) -> Value {
    let mut cfg = with_auto(r#"{"mode": "best_fit"}"#);
    for (k, x) in [("gain_max", v("[6]")), ("q_max", v("[2]")), ("fight_penalty", v("[0.01]"))]
        .into_iter()
        .chain(over.iter().cloned())
    {
        set_path(&mut cfg, &format!("best_fit.{k}"), x);
    }
    cfg
}

#[test]
fn short_text_says_one_without_s() {
    // (the build that fitted each count on its own, "1 EQ, 4 filters", isn't ported: T6)
    let mut c = checks();
    let found = (
        describe_short(&short_cfg(&[("filter_counts", v("[4]"))])),
        describe_short(&short_cfg(&[("filter_counts", v("[1]"))])),
    );
    c.check(
        "automatic settings: the short text says “1 EQ”, “1 filter” (it said “1 EQs”)",
        found == ("1 EQ, 1 to 4 filters".to_owned(), "1 EQ, 1 filter".to_owned()),
        &found,
    );
}

#[test]
fn both_texts_count_the_shelves() {
    // (1.7.17: "1 to 31 filters" for Poweramp with a low shelf, and then a result of 32)
    let mut c = checks();
    let on = Value::Bool(true);
    let poweramp = short_cfg(&[
        ("filter_counts", Value::List((1..=32).map(Value::Int).collect())),
        ("layout", Value::from("app:poweramp")),
        ("low_shelf", on.clone()),
    ]);
    let one = short_cfg(&[("filter_counts", v("[1]")), ("low_shelf", on.clone())]);
    let two = short_cfg(&[("filter_counts", v("[4]")), ("low_shelf", on.clone()), ("high_shelf", on)]);
    let found = [describe_short(&poweramp), describe(&poweramp), describe_short(&one), describe_short(&two)];
    c.check(
        "automatic settings: the number of filters a run tries counts its shelves, as its results do",
        found[0] == "1 EQ, 2 to 32 filters"
            && found[1].contains("adds up to 32 filters one by one")
            && found[2] == "1 EQ, 2 filters"
            && found[3] == "1 EQ, 3 to 6 filters",
        &found,
    );
}

#[test]
fn short_text_with_no_filter_counts() {
    // (settings.with_auto puts the default counts back for an empty list, so eq_auto never sends one; settings not
    // checked that way made min() and max() stop with a ValueError)
    let mut c = checks();
    let said = describe_short(&short_cfg(&[("filter_counts", v("[]"))]));
    let back = with_auto(r#"{"best_fit": {"filter_counts": []}}"#);
    let counts = back.get("best_fit").and_then(|b| b.get("filter_counts")).cloned();
    c.check(
        "automatic settings: the short text of Best fit with no filter counts gives words, not an error (and checked \
         settings put the default counts back)",
        said == "1 EQ" && counts == Some(Value::List((1..=10).map(Value::Int).collect())),
        &(said, counts),
    );
}

#[test]
fn whole_text_says_one_without_s() {
    // (describe() said "1 filter rows", "1 gain limits × 1 Q limits"; it now counts as describe_short does. "1 filter
    // count" was the build that fitted each count on its own: not ported, T6)
    let mut c = checks();
    let found =
        [describe(&short_cfg(&[("filter_counts", v("[4]"))])), describe(&short_cfg(&[("filter_counts", v("[1]"))]))];
    let wrong: Vec<&str> = ["1 filters", "1 filter rows", "1 filter counts", "1 EQs", "1 random starts"]
        .into_iter()
        .filter(|w| found.iter().any(|t| t.contains(w)))
        .collect();
    c.check(
        "automatic settings: the whole text says “1 filter count”, “1 EQ”, “up to 1 filter”",
        wrong.is_empty()
            && found[0] == "1 EQ (1 gain × 1 Q): adds up to 4 filters one by one, stopping once it matches the target"
            && found[1].starts_with("1 EQ (1 gain × 1 Q): adds up to 1 filter one by one"),
        &(wrong, found),
    );
}

#[test]
fn whole_text_of_each_kind_of_run() {
    // (with each part that shows only in some condition; EQs from random starts, the build not ported (T6), aside)
    let mut c = checks();
    let over = |penalties: &str| {
        vec![
            ("filter_counts", v("[2, 3]")),
            ("layout", Value::from("app:moondrop_free_dsp")),
            ("fight_penalty", v(penalties)),
        ]
    };
    let grown = short_cfg(&over("[0.003, 0.01]"));
    let mut lowest = grown.clone();
    set_path(&mut lowest, "scoring.pick", Value::from("lowest"));
    let fixed = short_cfg(&[("layout", Value::from("graphic_10"))]);
    let (lo, hi, step) = layouts::sliders(fixed.get("best_fit").expect("best_fit")).expect("the sliders");
    let found = [describe(&grown), describe(&lowest), describe(&fixed)];
    let g = eqset::py::fmt_g;
    c.check(
        "automatic settings: the whole text of a run: EQs that add filters one by one (with 2 penalties and the limits \
         of an EQ app; with and without the stop at the target), EQs from random starts, and the band gains of a \
         graphic EQ",
        found
            == [
                "2 EQs (1 gain × 1 Q × 2 opposite-filter penalties): adds up to 3 filters one by one, stopping once it \
                 matches the target, within Moondrop Free DSP limits"
                    .to_owned(),
                "2 EQs (1 gain × 1 Q × 2 opposite-filter penalties): adds up to 3 filters one by one, within Moondrop \
                 Free DSP limits"
                    .to_owned(),
                format!("10-band graphic EQ: 10 band gains, {} to {} dB ({} dB steps)", g(lo), g(hi), g(step)),
            ],
        &found,
    );
}

#[test]
fn time_is_short() {
    let mut c = checks();
    let found: Vec<String> = [0.4, 20.0, 120.0, 7200.0].iter().map(|&s| fmt_time(s)).collect();
    c.check(
        "automatic settings: the time of a run is “~1 s”, “~20 s”, “~2.0 min”, “~2.0 h”",
        found == ["~1 s", "~20 s", "~2.0 min", "~2.0 h"],
        &found,
    );
}

#[test]
fn limits_line_of_an_eq_app() {
    let mut c = checks();
    let found: Vec<Option<String>> = ["app:roon", "app:hiby", "app:moondrop_free_dsp", "app:minidsp_il_dsp"]
        .iter()
        .map(|k| layouts::summary(k))
        .collect();
    let want = [
        "Roon (MUSE parametric EQ) limits: unlimited filters, gain -24 to 24 dB",
        "HiBy Music (and HiBy devices) limits: up to 10 peaking/shelf filters, gain -12 to 12 dB, Q 0.2 to 20, \
         frequency 20 Hz to 20 kHz",
        "Moondrop Free DSP limits: up to 9 peaking filters, gain -12 to 3 dB, Q 0.2 to 10, frequency 40 Hz to 10 kHz",
        "miniDSP IL-DSP limits: up to 8 peaking filters + low/high shelves, gain -16 to 16 dB, Q 0.5 to 6",
    ];
    c.check(
        "layouts: the line of an EQ app's limits in About these settings (no limit, filters of the two kinds, peaking \
         filters, with shelves; gain, Q and frequency)",
        found.iter().zip(want).all(|(f, w)| f.as_deref() == Some(w)),
        &found,
    );
}

// ---------------------------------------------------------------- timing.json (test_files_survive.py's half)

#[test]
fn timing_through_a_power_cut_and_damaged() {
    let mut c = checks();
    let folder = session().folder("timing survives");
    let t = Timing::new(folder.join(autoset::TIMING_FILE), Costs::PYTHON);
    // (a run with 36 tasks on 3 threads: its fitting work is well over the 1 s a run needs to be learned from)
    let cfg = with_auto(r#"{"mode": "best_fit", "best_fit": {"gain_max": [6, 9, 12], "q_max": [2, 3, 4, 5, 6, 7]}}"#);
    let saved = t.learn_on(&cfg, 3, 30.0);
    c.check("timing: the save writes the file", saved.is_ok() && t.path().is_file(), &saved);
    let cut = saved_under_cut(&folder, || t.learn_on(&cfg, 3, 60.0));
    c.check(
        "timing: a power cut in the middle of a save leaves the file as it was, and no temporary file",
        cut.changed.is_empty() && cut.left.is_empty(),
        &cut,
    );
    // (empty, cut off, binary, nested too deep: Python's texts, written as UTF-8)
    let damaged = [String::new(), "{\"cut off".to_owned(), "\u{0}\u{ff}".repeat(50), "[".repeat(50_000)];
    let said: Vec<String> = damaged
        .iter()
        .map(|text| {
            files::write_atomic(t.path(), text.as_bytes()).expect("a damaged file written");
            let k = t.factors();
            if k == Costs::PYTHON.factors { "ok".to_owned() } else { format!("{k:?}") }
        })
        .collect();
    c.check("timing: a damaged file loads with no error", said.iter().all(|s| s == "ok"), &said);
}
