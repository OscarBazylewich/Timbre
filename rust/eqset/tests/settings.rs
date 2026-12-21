//! Make an EQ's settings (tests\eq\test_settings.py, ported): the defaults, settings of the wrong kind or past their
//! limits put right, settings.json read whatever it was saved as, kept aside when broken, waited for when another
//! program has it open; settings taken out of the app leaving an older copy's settings. Also the settings' parts of
//! tests\eq\test_files_survive.py (a save through a power cut, damaged files) and test_local_files_hostile.py.
//! test_six_removed_settings_fixed's checks of the saved EQ files and of History are the exports' and History's
//! (their units port them).

use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::Duration;

use base::files::{self, Encoding, Errors, Newline, TextOptions};
use base::pyjson::{self, Value};
use eqset::py;
use eqset::settings::{self, LIMIT_PAIRS, Rules};
use testkit::{checks, saved_under_cut, session};

fn v(json: &str) -> Value {
    pyjson::loads(json).expect("JSON")
}

fn get<'a>(cfg: &'a Value, path: &str) -> &'a Value {
    py::get_path(cfg, path).unwrap_or(&Value::Null)
}

fn rules() -> &'static Rules {
    Rules::this_pc()
}

/// Settings of every wrong kind and past every limit, put right (the Python tests' module fixture).
fn wrong_kinds() -> &'static Value {
    static WRONG: OnceLock<Value> = OnceLock::new();
    WRONG.get_or_init(|| {
        let counts: Vec<String> = (-5..500).map(|i: i32| i.to_string()).collect();
        let bad = format!(
            r#"{{"mode": 3, "site": "x", "scoring": {{"band_hz": [15000, 100]}},
                "best_fit": {{"filter_counts": [{}], "gain_max": []}}, "auto": {{"level": "90", "manual": "x"}},
                "files": {{"excluded": "abc"}}, "performance": {{"cores": 1e9}}}}"#,
            counts.join(", ")
        );
        settings::with_auto(&v(&bad))
    })
}

fn write(path: &Path, text: &str) {
    files::write_atomic(path, text.as_bytes()).unwrap();
}

fn folder(name: &str) -> PathBuf {
    session().folder(name)
}

#[test]
fn defaults_valid() {
    let mut c = checks();
    let mut d = settings::defaults().clone();
    rules().clamp(&mut d);
    c.check("settings: the defaults are valid as they are", d == *settings::defaults(), &d);
}

#[test]
fn every_path_has_a_default() {
    let mut c = checks();
    // (each path says ok, under the same name)
    for p in settings::all_auto_paths().iter().chain(rules().limits().iter().map(|(p, _)| p)) {
        c.check(&format!("settings: {p} exists in the defaults"), py::get_path(settings::defaults(), p).is_some(), p);
    }
}

#[test]
fn wrong_kinds_go_back() {
    let mut c = checks();
    let w = wrong_kinds();
    c.check(
        "settings: wrong kinds go back to the defaults",
        get(w, "mode").as_str() == Some("best_fit")
            && matches!(get(w, "site"), Value::Dict(_))
            && get(w, "files.excluded") == &Value::List(Vec::new())
            && get(w, "auto").get("level").is_none(),
        w,
    );
}

#[test]
fn numbers_within_limits() {
    let mut c = checks();
    let w = wrong_kinds();
    let counts = get(w, "best_fit.filter_counts").as_list().cloned().unwrap_or_default();
    let ceil = |p: &str| rules().limit(p).unwrap().max.value();
    c.check(
        "settings: numbers kept within their limits",
        py::eq(get(w, "performance.cores"), &ceil("performance.cores"))
            && py::max_of(&counts).is_some_and(|m| py::eq(&m, &ceil("best_fit.filter_counts")))
            && py::min_of(&counts).is_some_and(|m| py::eq(&m, &Value::Int(1))),
        w,
    );
}

#[test]
fn pairs_in_order() {
    let mut c = checks();
    let w = wrong_kinds();
    c.check(
        "settings: from/to pairs in order",
        LIMIT_PAIRS.iter().all(|p| settings::pair_wrong(w, p.lo, p.hi, p.strict) == Some(false)),
        w,
    );
}

#[test]
fn loaded_settings_have_the_automatic_settings_on() {
    let mut c = checks();
    // (the owner decided: no tick box Automatic settings, so settings saved with them off would have no control to
    // turn them on. A file with "fixed" keeps them as they are: the tests' starting settings)
    let dir = folder("automatic");
    let mut got = Vec::new();
    for (name, auto) in [
        ("off", r#"{"enabled": false, "manual": ["best_fit.q_max"]}"#),
        ("on", r#"{"enabled": true}"#),
        ("fixed", r#"{"enabled": false, "fixed": true}"#),
    ] {
        let sp = dir.join(format!("{name}.json"));
        write(&sp, &format!(r#"{{"auto": {auto}}}"#));
        let a = settings::load(&sp).unwrap();
        got.push((name, get(&a, "auto.enabled").clone(), get(&a, "auto.manual").clone()));
    }
    let want = vec![
        ("off", Value::Bool(true), v(r#"["best_fit.q_max"]"#)),
        ("on", Value::Bool(true), v("[]")),
        ("fixed", Value::Bool(false), v("[]")),
    ];
    c.check(
        "settings: settings saved with the automatic settings off load with them on, their custom values kept; a file \
         whose \"auto\" has \"fixed\" keeps them off",
        got == want,
        &got,
    );
}

#[test]
fn not_settings_at_all() {
    let mut c = checks();
    let got: Vec<Value> =
        ["\"text\"", "5", "[]", "null"].iter().map(|x| get(&settings::with_auto(&v(x)), "mode").clone()).collect();
    c.check(
        "settings: something that isn't settings at all gives the defaults",
        got.iter().all(|m| m.as_str() == Some("best_fit")),
        &got,
    );
}

#[test]
fn read_whatever_it_was_saved_as() {
    let mut c = checks();
    let dir = folder("encodings");
    for (enc, encoding) in [("utf-16", Encoding::Utf16), ("utf-8-sig", Encoding::Utf8Sig), ("cp1252", Encoding::Cp1252)]
    {
        let sp = dir.join(format!("{enc} settings.json"));
        let opts = TextOptions { encoding, newline: Newline::Keep, errors: Errors::Strict };
        files::write_text(&sp, r#"{"scoring": {"ear_db": 0.5}}"#, &opts).unwrap();
        let got = settings::load(&sp).map(|s| get(&s, "scoring.ear_db").clone());
        c.check(
            &format!("settings: settings.json read when saved as {enc}"),
            matches!(got, Ok(Value::Float(x)) if x == 0.5),
            &got,
        );
    }
}

#[test]
fn autoeq_method_becomes_best_fit() {
    let mut c = checks();
    let old = settings::with_auto(&v(r#"{"mode": "autoeq", "autoeq": {"preset": "QUDELIX_5K"}}"#));
    c.check(
        "settings: the AutoEq method's settings (taken out) become Best fit's",
        get(&old, "mode").as_str() == Some("best_fit") && old.get("autoeq").is_none(),
        &old,
    );
}

#[test]
fn broken_file_kept_aside() {
    let mut c = checks();
    let dir = folder("broken");
    let sp = dir.join("test settings.json");
    write(&sp, r#"{"mode": "autoeq","#);
    let got = rules().load_waiting(&sp, Duration::ZERO).unwrap();
    c.check(
        "settings: a broken settings.json gives the defaults and is kept as .bad",
        get(&got, "mode").as_str() == Some("best_fit") && dir.join("test settings.json.bad").is_file(),
        &std::fs::read_dir(&dir).map(|d| d.count()).ok(),
    );
    // (the notice it set aside for the window: no other test should see it)
    files::take_set_aside_files_under(&dir);
}

#[test]
fn a_broken_file_is_read_three_times_before_it_is_set_aside() {
    let mut c = checks();
    // (another request may be replacing the file at that moment: 1.7.17 read it 3 times, 50 ms apart, before it
    // took it for broken)
    let dir = folder("broken three times");
    let sp = dir.join("test settings.json");
    let broken = r#"{"mode": "autoeq","#;
    write(&sp, broken);
    let mut pauses = Vec::new();
    let got = rules().load_pausing(&sp, &mut |attempt| pauses.push(attempt)).unwrap();
    let kept_aside = dir.join("test settings.json.bad").is_file() && !sp.exists();
    // (mended after the second read: the third takes it)
    write(&sp, broken);
    let mended = rules()
        .load_pausing(&sp, &mut |attempt| {
            if attempt == 1 {
                write(&sp, r#"{"scoring": {"ear_db": 0.5}}"#);
            }
        })
        .unwrap();
    let taken = get(&mended, "scoring.ear_db") == &Value::Float(0.5) && sp.is_file();
    // (the real waits: two of 50 ms at least)
    write(&sp, broken);
    let started = std::time::Instant::now();
    let waited = rules().load(&sp).map(|_| started.elapsed());
    let aside = files::take_set_aside_files_under(&dir);
    c.check(
        "settings: a broken settings.json is read 3 times, 50 ms apart, before it is kept as .bad",
        pauses == [0, 1]
            && kept_aside
            && get(&got, "mode").as_str() == Some("best_fit")
            && taken
            && waited.as_ref().is_ok_and(|w| *w >= 2 * settings::LOAD_WAIT)
            && aside.len() == 2,
        &(pauses, kept_aside, taken, waited, aside.len()),
    );
}

#[test]
fn send_to_apo_settings_dropped() {
    let mut c = checks();
    let old = settings::with_auto(&v(
        r#"{"export": {"apo_folder": "C:\\x", "apo_on_save": true, "apo_enable": true, "poweramp": true}}"#,
    ));
    let export = get(&old, "export");
    c.check(
        "settings: Send to Equalizer APO's old settings are dropped (the rest kept)",
        !export.as_dict().unwrap().keys().any(|k| k.starts_with("apo_"))
            && get(&old, "export.poweramp") == &Value::Bool(true),
        export,
    );
}

#[test]
fn locked_file_said_and_kept() {
    let mut c = checks();
    let dir = folder("locked");
    let sp = dir.join("locked settings.json");
    settings::save(&settings::with_auto(&v(r#"{"scoring": {"ear_db": 0.3}}"#)), &sp).unwrap();
    // (the file in use: held with no sharing, as an antivirus or a backup program may; the 50 ms waits made none)
    let held = files::open_exclusive(&sp).unwrap();
    let msg = rules().load_waiting(&sp, Duration::ZERO).err().map(|e| e.to_string()).unwrap_or_default();
    drop(held);
    c.check(
        "settings: a locked settings.json says so and stays (not moved to .bad for the defaults)",
        msg.contains("because another program is using it")
            && sp.is_file()
            && !dir.join("locked settings.json.bad").exists()
            && settings::load(&sp).is_ok_and(|s| get(&s, "scoring.ear_db") == &Value::Float(0.3)),
        &msg,
    );
    c.check(
        "settings: a locked settings.json is tried 40 times, 50 ms apart, before it is said",
        settings::LOAD_TRIES == 40 && settings::LOAD_WAIT == Duration::from_millis(50),
        &(settings::LOAD_TRIES, settings::LOAD_WAIT),
    );
}

#[test]
fn removed_settings_leave_older_copies() {
    let mut c = checks();
    let old = settings::with_auto(&v(r#"{"app": {"browser": "auto", "window": "tab"},
        "best_fit": {"build": "scratch", "random_starts": 5, "seed_with_site": true},
        "scoring": {"pick": "simplest", "tolerance_db": 0.2}}"#));
    let kept = settings::with_auto(&v(r#"{"best_fit": {"gain_penalty": 0.001, "high_shelf": true},
        "scoring": {"priority": ["max_q", "n_filters", "max_boost"]}}"#));
    let gone = [
        old.get("app").is_some(),
        get(&old, "best_fit").get("build").is_some(),
        get(&old, "best_fit").get("random_starts").is_some(),
        get(&old, "best_fit").get("seed_with_site").is_some(),
        get(&old, "scoring").get("tolerance_db").is_some(),
    ];
    c.check(
        "settings: the removed ones leave an older copy's settings (the old pick becomes the audible one); the hidden \
         ones still work",
        !gone.iter().any(|g| *g)
            && get(&old, "scoring.pick").as_str() == Some("audible")
            && get(&kept, "best_fit.gain_penalty") == &Value::Float(0.001)
            && get(&kept, "best_fit.high_shelf") == &Value::Bool(true)
            && get(&kept, "scoring.priority.0").as_str() == Some("max_q"),
        &(gone, get(&old, "scoring")),
    );
}

#[test]
fn website_methods_settings_dropped() {
    let mut c = checks();
    // (the owner decided: no Website methods; the curves' values are the app's own and none shows, except the sample
    // rate, which stays yours)
    let saved = r#"{"mode": "site_sweep", "site_sweep": {"filter_rows": [4]}, "site_single": {"rows": 5},
        "panel": {"gain": [-12, 12]},
        "site": {"profile": "custom", "normalization": "dB", "norm_hz": 1000, "norm_db": 70, "smooth_level": 5,
                 "scale_smoothing": 0.1, "phon_table": "ISO 226:2003", "treble_start_from": 7000, "sample_rate": 44100},
        "auto": {"enabled": true, "manual": ["site.smooth_level", "site_sweep.q_max", "scoring.band_hz.1"]}}"#;
    let sp = folder("website").join("settings.json");
    write(&sp, saved);
    let got = settings::load(&sp).unwrap();
    let keys: Vec<&String> = got.as_dict().unwrap().keys().collect();
    c.check(
        "settings: settings saved with a Website method load as Best fit, without the methods' own settings",
        get(&got, "mode").as_str() == Some("best_fit")
            && !["site_sweep", "site_single", "panel"].iter().any(|k| got.get(k).is_some()),
        &keys,
    );
    let mut want = get(settings::defaults(), "site").clone();
    py::set_path(&mut want, "sample_rate", Value::Int(44100));
    c.check(
        "settings: the saved values of the curves are not used (the app's own), and the saved sample rate is",
        get(&got, "site") == &want,
        get(&got, "site"),
    );
    c.check(
        "settings: of the custom values, only one of a setting that the app still has stays custom",
        get(&got, "auto.manual") == &v(r#"["scoring.band_hz.1"]"#),
        get(&got, "auto"),
    );
    let odd = settings::with_auto(&v(r#"{"site": {"sample_rate": 12345}}"#));
    c.check(
        "settings: a sample rate that is not in the list goes back to 48000",
        get(&odd, "site.sample_rate") == &Value::Int(48000),
        get(&odd, "site.sample_rate"),
    );
    c.check(
        "settings: Best fit is the one method, and no value of the curves is an automatic setting",
        settings::MODES.iter().map(|(k, _)| *k).collect::<Vec<_>>() == ["best_fit"]
            && !settings::all_auto_paths().iter().any(|p| p.starts_with("site")),
        &settings::all_auto_paths(),
    );
}

#[test]
fn added_databases_off_mark() {
    let mut c = checks();
    // (an added database switched off in Sources is listed in "extra_off". Settings saved before have no such list:
    // they load with an empty one; in a list with something that is not text, only the text stays, as in the other
    // lists of databases)
    let mut old = settings::with_auto(&v(r#"{"databases": {"extra": ["https://a.example.org/"], "disabled": []}}"#));
    rules().clamp(&mut old);
    let mut odd = settings::with_auto(&v(r#"{"databases": {"extra_off": ["https://a.example.org/", 5, null]}}"#));
    rules().clamp(&mut odd);
    c.check(
        "settings: settings from before the Off mark of added databases load, with no database off",
        get(&old, "databases.extra") == &v(r#"["https://a.example.org/"]"#)
            && get(&old, "databases.extra_off") == &v("[]")
            && get(&odd, "databases.extra_off") == &v(r#"["https://a.example.org/"]"#),
        &(get(&old, "databases"), get(&odd, "databases")),
    );
}

/// The six settings whose boxes went in 1.7.16, each with a value other than its default.
const OLD_SIX: &str = r#"{"best_fit": {"low_shelf_freq": [100, 300], "fight_penalty": [0.0], "q_max": [2]},
    "export": {"convolution_rate": 96000, "preamp_rounding": "site", "extra_headroom": 6.0, "q_decimals": 1},
    "auto": {"enabled": true, "manual": ["best_fit.fight_penalty", "best_fit.q_max"]}}"#;

#[test]
fn six_removed_settings_fixed() {
    let mut c = checks();
    let dir = folder("six");
    let sp = dir.join("settings.json");
    write(&sp, OLD_SIX);
    let got = settings::load(&sp).unwrap();
    // (no file: the defaults)
    let mut same = settings::load(&dir.join("none.json")).unwrap();
    py::set_path(&mut same, "best_fit.q_max", v("[2]"));
    py::set_path(&mut same, "auto.manual", v(r#"["best_fit.q_max"]"#));
    let fixed: Vec<(&str, Value)> = settings::FIXED.iter().map(|p| (*p, get(&got, p).clone())).collect();
    c.check(
        "settings: a settings file (or a backup's) with other values of the six removed settings loads with their \
         defaults, the penalties not yours: the same settings as without them, so the same EQ",
        py::eq(&got, &same) && settings::FIXED.iter().all(|p| py::eq(get(&got, p), get(settings::defaults(), p))),
        &fixed,
    );
    let named: Vec<&str> = rules()
        .limits()
        .iter()
        .map(|(p, _)| *p)
        .chain(settings::choices().iter().map(|(p, _)| *p))
        .chain(settings::AUTO_NAMES.iter().map(|(p, _)| *p))
        .chain(settings::PAIR_NAMES.iter().map(|(p, _)| *p))
        .filter(|p| {
            settings::FIXED.contains(&p.rsplit_once('.').map_or(*p, |(head, _)| head)) || settings::FIXED.contains(p)
        })
        .collect();
    c.check(
        "settings: the six removed settings have no limits, choices or names for a box any more",
        named.is_empty(),
        &named,
    );
}

// ---------------------------------------------------------------- tests\eq\test_files_survive.py's settings

#[test]
fn eq_settings_survive() {
    let mut c = checks();
    let dir = folder("survive");
    let path = dir.join("settings.json");
    let cfg = settings::with_auto(&v(r#"{"mode": "best_fit"}"#));
    settings::save(&cfg, &path).unwrap();
    c.check("eq settings: the save writes the file", path.is_file(), &path);
    let mut again = cfg.clone();
    py::set_path(&mut again, "eq_app", Value::from("apo"));
    let cut = saved_under_cut(&dir, || settings::save(&again, &path));
    c.check(
        "eq settings: a power cut in the middle of a save leaves the file as it was, and no temporary file",
        cut.changed.is_empty() && cut.left.is_empty(),
        &cut,
    );
    // (empty, cut off, binary, nested too deep)
    let damaged: [Vec<u8>; 4] =
        [Vec::new(), b"{\"cut off".to_vec(), "\u{0}\u{ff}".repeat(50).into_bytes(), b"[".repeat(50_000)];
    let mut said = Vec::new();
    for raw in &damaged {
        files::write_atomic(&path, raw).unwrap();
        said.push(
            rules().load_waiting(&path, Duration::ZERO).map(|_| "ok".to_owned()).unwrap_or_else(|e| e.to_string()),
        );
    }
    files::take_set_aside_files_under(&dir);
    c.check("eq settings: a damaged file loads with no error", said.iter().all(|s| s == "ok"), &said);
}

// ---------------------------------------------------------------- tests\eq\test_local_files_hostile.py's settings

#[test]
fn eq_settings_nested_too_deep() {
    let mut c = checks();
    // (json raised RecursionError, which is no ValueError: the EQ part stopped as it read its settings)
    let dir = folder("deep");
    let path = dir.join("settings.json");
    files::write_atomic(&path, &b"[".repeat(100_000)).unwrap();
    let said = rules().load_waiting(&path, Duration::ZERO).map(|s| get(&s, "mode").clone());
    files::take_set_aside_files_under(&dir);
    c.check(
        "settings: EQ settings nested too deep give the defaults, the file kept aside",
        matches!(&said, Ok(Value::Str(m)) if m == "best_fit") && dir.join("settings.json.bad").is_file(),
        &said,
    );
}

#[test]
fn a_long_list_in_a_settings_file_loads_at_once() {
    let mut c = checks();
    // (a hand-edited or damaged file: 200,000 values in one list; each value once, in order, without a wait)
    let gains: Vec<String> = (0..200_000).map(|i| (i % 50).to_string()).collect();
    let user = v(&format!(r#"{{"best_fit": {{"gain_max": [{}]}}}}"#, gains.join(", ")));
    let started = std::time::Instant::now();
    let got = settings::with_auto(&user);
    let took = started.elapsed();
    let want: Vec<Value> = (0..=35).map(Value::Int).collect();
    c.check(
        "settings: a list of 200,000 values in a settings file is put right at once: each value once, in order, within \
         its limits",
        get(&got, "best_fit.gain_max") == &Value::List(want) && took < testkit::seconds(1.0),
        &took,
    );
}
