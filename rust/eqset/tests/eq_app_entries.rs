//! Your EQ app as the one control of Best fit's layout (tests\eq\test_eq_app_entries.py, ported; the owner decided:
//! no Layout setting): the entries for an EQ that isn't listed, each layout reachable through the list, no two
//! entries that do the same, and settings saved with a layout of Layout loading as the entry that sets it.
//! test_old_layout_gives_the_same_eq runs Best fit: its unit ports it.

use base::pyjson::{self, Value};
use eqset::eq_apps::{self, AppRow};
use eqset::py::{self, Num};
use eqset::{layouts, settings};
use testkit::checks;

fn v(json: &str) -> Value {
    pyjson::loads(json).expect("JSON")
}

fn get<'a>(cfg: &'a Value, path: &str) -> &'a Value {
    py::get_path(cfg, path).unwrap_or(&Value::Null)
}

const GENERIC_ROWS: &[(&str, (&str, &str, &str))] = &[
    ("other", ("Other parametric EQ, or not sure", "no limits", "any")),
    ("other_graphic_10", ("Other graphic EQ", "10 bands", "graphic_10")),
    ("other_graphic_15", ("Other graphic EQ", "15 bands", "graphic_15")),
    ("other_graphic_31", ("Other graphic EQ", "31 bands", "graphic_31")),
    ("other_bands", ("Other graphic EQ", "your own bands", "bands")),
];

#[test]
fn generic_entries_set_their_layouts() {
    let mut c = checks();
    let listing = eq_apps::listing();
    let rows: Vec<(String, (String, String, String))> = listing
        .iter()
        .filter(|a| a.generic)
        .map(|a| (a.key.clone(), (a.name.clone(), a.spec.clone().unwrap_or_default(), a.layout.clone())))
        .collect();
    let want: Vec<(String, (String, String, String))> = GENERIC_ROWS
        .iter()
        .map(|(k, (n, s, l))| ((*k).to_owned(), ((*n).to_owned(), (*s).to_owned(), (*l).to_owned())))
        .collect();
    let first: Vec<&str> = listing.iter().take(GENERIC_ROWS.len()).map(|a| a.key.as_str()).collect();
    let choices = settings::choices_of("eq_app").unwrap_or_default();
    c.check(
        "EQ app entries: the five entries for an EQ that isn't listed come first, each with its words and the layout it \
         sets; each is a choice of the setting",
        rows == want
            && first == GENERIC_ROWS.iter().map(|(k, _)| *k).collect::<Vec<_>>()
            && GENERIC_ROWS.iter().all(|(k, (_, _, lay))| eq_apps::layout_key(k) == *lay)
            && GENERIC_ROWS.iter().all(|(k, _)| choices.iter().any(|x| x.as_str() == Some(k))),
        &(rows, first),
    );
}

#[test]
fn every_layout_has_an_entry() {
    let mut c = checks();
    // (a layout that only Layout gave must stay reachable: graphic_10, graphic_15, graphic_31 and "bands" through the
    // generic entries; spotify through the app Spotify; each app:<key> through its app)
    let missing: Vec<&String> = layouts::keys().iter().filter(|k| eq_apps::for_layout(k).is_none()).collect();
    let found: Vec<(&str, Option<&str>)> = ["any", "graphic_10", "graphic_31", "bands", "spotify", "app:fxsound"]
        .iter()
        .map(|k| (*k, eq_apps::for_layout(k)))
        .collect();
    c.check(
        "EQ app entries: each layout of Best fit is set by an entry of Your EQ app (a generic one first)",
        missing.is_empty()
            && found
                == [
                    ("any", Some("other")),
                    ("graphic_10", Some("other_graphic_10")),
                    ("graphic_31", Some("other_graphic_31")),
                    ("bands", Some("other_bands")),
                    ("spotify", Some("spotify")),
                    ("app:fxsound", Some("fxsound")),
                ],
        &(missing, found),
    );
}

#[test]
fn no_two_entries_do_the_same() {
    let mut c = checks();
    // (the layout and the limits an entry gives the fit: the layout, a graphic EQ's sliders and the file it saves.
    // Boom 3D's layout is the shared 31-band one: a named app, kept beside "Other graphic EQ · 31 bands" for any other
    // 31-band EQ, the one pair allowed. The layout "any", no limits, is every unlimited app's and the curve apps':
    // named apps, left out here)
    let effect = |a: &AppRow| {
        let gain: Vec<f64> = a.bands_gain.map(|g| g.iter().map(|x| x.f64()).collect()).unwrap_or_default();
        format!(
            "{} {gain:?} {:?} {}",
            a.layout,
            a.bands_step.map(Num::f64),
            a.file.clone().unwrap_or_else(|| "apo".to_owned())
        )
    };
    let mut seen: Vec<(String, String)> = Vec::new();
    let mut same: Vec<(String, String)> = Vec::new();
    for a in eq_apps::listing() {
        if a.layout == "any" && !a.generic {
            continue;
        }
        let e = effect(&a);
        if let Some((_, first)) = seen.iter().find(|(x, _)| *x == e) {
            same.push((first.clone(), a.key.clone()));
        } else {
            seen.push((e, a.key.clone()));
        }
    }
    let generic: Vec<String> = eq_apps::table().generic.iter().map(|g| eq_apps::layout_key(&g.key)).collect();
    let mut once = generic.clone();
    once.sort();
    once.dedup();
    c.check(
        "EQ app entries: no two entries set the same layout and limits (but Boom 3D and Other graphic EQ · 31 bands; \
         the unlimited apps share \u{201c}no limits\u{201d}), and no two generic entries share a layout",
        same == [("other_graphic_31".to_owned(), "boom3d".to_owned())] && once.len() == generic.len(),
        &same,
    );
}

#[test]
fn generic_entries_notes() {
    let mut c = checks();
    let notes: Vec<(&str, &str)> = eq_apps::table().generic.iter().map(|g| (g.key.as_str(), g.note.as_str())).collect();
    let q_of = |note: &str| note.rsplit_once("Q ").and_then(|(_, q)| q.parse::<f64>().ok());
    let qs_match = eq_apps::table()
        .generic
        .iter()
        .filter_map(|g| layouts::fixed(&g.layout).map(|f| (f, g)))
        .all(|(f, g)| q_of(&g.note) == Some(f.q.f64()));
    c.check(
        "EQ app entries: the ⓘ line of each generic entry, in the apps' form (parts with \u{201c} · \u{201d}, no end \
         period)",
        notes
            == [
                ("other", "No limits · Equalizer APO file (most EQ apps read it)"),
                ("other_graphic_10", "10 fixed bands (1-octave) · 31.25 Hz–16 kHz · Q 1.41"),
                ("other_graphic_15", "15 fixed bands (2/3-octave) · 25 Hz–16 kHz · Q 2.15"),
                ("other_graphic_31", "31 fixed bands (1/3-octave) · 20 Hz–20 kHz · Q 4.32"),
                ("other_bands", "Your band frequencies and Q (Settings › Limits)"),
            ]
            && qs_match,
        &notes,
    );
}

const BANDS: &str = r#"{"freqs": [100, 1000, 5000], "q": 1, "step": 0.5, "gain_min": -6, "gain_max": 6}"#;

#[test]
fn old_layouts_load_as_their_entry() {
    let mut c = checks();
    // (settings saved by an older version: Your EQ app "other" or none, and a layout chosen in Layout)
    let mut wrong = Vec::new();
    let mut all_same = true;
    for app in ["other", ""] {
        for lay in ["graphic_10", "graphic_15", "graphic_31", "bands", "spotify"] {
            let old = settings::with_auto(&v(&format!(
                r#"{{"mode": "best_fit", "eq_app": "{app}", "best_fit": {{"layout": "{lay}", "bands": {BANDS}}}}}"#
            )));
            let entry = eq_apps::for_layout(lay).unwrap_or_default();
            let got = (
                get(&old, "eq_app").as_str().unwrap_or_default(),
                get(&old, "best_fit.layout").as_str().unwrap_or_default(),
            );
            if got != (entry, lay) {
                wrong.push(format!("{app}/{lay}: {got:?}"));
            }
            let new = settings::with_auto(&v(&format!(
                r#"{{"mode": "best_fit", "eq_app": "{entry}", "best_fit": {{"layout": "any", "bands": {BANDS}}}}}"#
            )));
            all_same &= py::eq(&old, &new);
        }
    }
    c.check(
        "EQ app entries: \u{201c}other\u{201d} or no app with a layout of Layout loads as the entry that sets it, and the \
         settings that a run gets are the same as with that entry chosen",
        wrong.is_empty()
            && all_same
            && eq_apps::for_layout("graphic_10") == Some("other_graphic_10")
            && eq_apps::for_layout("spotify") == Some("spotify"),
        &wrong,
    );
    let plain: Vec<(Value, Value)> = ["", "other"]
        .iter()
        .map(|app| {
            let cfg = settings::with_auto(&v(&format!(r#"{{"eq_app": "{app}", "best_fit": {{"layout": "any"}}}}"#)));
            (get(&cfg, "eq_app").clone(), get(&cfg, "best_fit.layout").clone())
        })
        .collect();
    c.check(
        "EQ app entries: no app or \u{201c}other\u{201d} with the parametric layout stay as they are",
        plain == [(v(r#""""#), v(r#""any""#)), (v(r#""other""#), v(r#""any""#))],
        &plain,
    );
}

#[test]
fn listed_app_ignores_a_stale_layout() {
    let mut c = checks();
    let found: Vec<(&str, String)> =
        [("peace", "graphic_31"), ("fxsound", "any"), ("apo", "bands"), ("other_graphic_15", "graphic_10")]
            .iter()
            .map(|(app, lay)| {
                let cfg =
                    settings::with_auto(&v(&format!(r#"{{"eq_app": "{app}", "best_fit": {{"layout": "{lay}"}}}}"#)));
                (*app, get(&cfg, "best_fit.layout").as_str().unwrap_or_default().to_owned())
            })
            .collect();
    c.check(
        "EQ app entries: a listed app (or a generic entry) with another layout saved loads with its own layout",
        found
            == [
                ("peace", "app:peace".to_owned()),
                ("fxsound", "app:fxsound".to_owned()),
                ("apo", "any".to_owned()),
                ("other_graphic_15", "graphic_15".to_owned()),
            ],
        &found,
    );
}

/// A gain written with a plus sign: "+", a digit, digits and points, a space or none, "dB" (the Python test's
/// regular expression \+\d[\d.]* ?dB).
fn signed_gain(text: &str) -> bool {
    let b = text.as_bytes();
    (0..b.len()).any(|i| {
        if b[i] != b'+' || !b.get(i + 1).is_some_and(u8::is_ascii_digit) {
            return false;
        }
        let mut j = i + 2;
        while b.get(j).is_some_and(|c| c.is_ascii_digit() || *c == b'.') {
            j += 1;
        }
        let rest = &text[j..];
        rest.starts_with("dB") || rest.starts_with(" dB")
    })
}

#[test]
fn gain_limits_have_no_plus_sign() {
    let mut c = checks();
    // (the app's texts write a positive dB value with no sign: the limits said "-36 to +18 dB")
    let apps = &eq_apps::table().apps;
    let summaries: Vec<(&str, String)> =
        apps.iter().filter(|a| a.gain.is_some()).map(|a| (a.key.as_str(), eq_apps::summary(&a.key))).collect();
    let notes: Vec<(&str, String)> =
        apps.iter().filter(|a| !a.note.is_empty()).map(|a| (a.key.as_str(), a.note.clone())).collect();
    let mut bad: Vec<&str> =
        summaries.iter().chain(notes.iter()).filter(|(_, t)| signed_gain(t)).map(|(k, _)| *k).collect();
    bad.sort();
    let one = eq_apps::summary("moondrop_free_dsp");
    c.check(
        "EQ app entries: the gain limits in an app's summary and note have no plus sign (-12 to 3 dB)",
        summaries.len() > 5 && bad.is_empty() && one.contains("-12 to 3 dB") && signed_gain("±12 to +3 dB"),
        &(bad, one),
    );
}
