//! Features and the values hidden features put aside, against 1.7.17's own answers (tests/fixtures/shell.json, by
//! rust/tools/record_shell_fixtures.py): the selection as read and as kept after each choice, and, for every EQ app,
//! Make an EQ's settings with and without changes of yours, put aside on Simple and given back on Advanced.

use serde_json::{Map, Value as J, json};
use studio::settings::{features_of, settings_paths};

use crate::kit::kit;

fn fixture() -> &'static base::pyjson::Value {
    testkit::fixture(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures").join("shell.json"),
    )
}

fn json_of(v: &base::pyjson::Value) -> J {
    serde_json::to_value(v).unwrap()
}

/// The settings a case has: the defaults with its changes set over them.
fn settings_with(changes: &J) -> J {
    let mut s = eqset::settings::defaults().clone();
    for (path, v) in changes.as_object().unwrap() {
        assert!(eqset::py::set_path(&mut s, path, base::pyjson::Value::from(v.clone())), "{path}");
    }
    json_of(&s)
}

/// Every value of a settings object by its path (a list counts as one value).
fn leaves(v: &J, at: &str, out: &mut Map<String, J>) {
    match v {
        J::Object(d) if !d.is_empty() => {
            for (k, x) in d {
                leaves(x, &if at.is_empty() { k.clone() } else { format!("{at}.{k}") }, out);
            }
        }
        _ => {
            out.insert(at.to_owned(), v.clone());
        }
    }
}

/// Two values alike, a whole number the same as its decimal (6 and 6.0).
fn same(a: &J, b: &J) -> bool {
    match (a, b) {
        (J::Number(x), J::Number(y)) => x.as_f64() == y.as_f64(),
        (J::Array(x), J::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(x, y)| same(x, y)),
        (J::Object(x), J::Object(y)) => {
            x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).is_some_and(|w| same(v, w)))
        }
        _ => a == b,
    }
}

/// The first value by which `got` differs from the settings a case expects, as (path, got, wanted).
fn differs(got: &J, want: &J) -> Option<(String, J, J)> {
    let (mut a, mut b) = (Map::new(), Map::new());
    leaves(got, "", &mut a);
    leaves(want, "", &mut b);
    let paths: std::collections::BTreeSet<&String> = a.keys().chain(b.keys()).collect();
    paths.into_iter().find_map(|p| {
        let (x, y) = (a.get(p).cloned().unwrap_or_default(), b.get(p).cloned().unwrap_or_default());
        (!same(&x, &y)).then_some((p.clone(), x, y))
    })
}

#[test]
fn the_selection_as_1_7_17_read_and_kept_it() {
    let mut c = testkit::checks();
    let fx = fixture();
    let mut wrong = Vec::new();
    for r in fx.get("features").and_then(|f| f.get("reads")).and_then(|r| r.as_list()).unwrap() {
        let s = r.get("settings").and_then(|s| s.as_dict()).unwrap();
        let f = features_of(s);
        let got = json!({ "read": [f.mode, f.on], "defaults": f.defaults });
        let want = json!({ "read": json_of(r.get("read").unwrap()), "defaults": json_of(r.get("defaults").unwrap()) });
        if got != want {
            wrong.push((json_of(r.get("settings").unwrap()), got, want));
        }
    }
    c.check("features: every odd and older selection reads as 1.7.17 read it", wrong.is_empty(), &wrong);
    let k = kit("features steps");
    let mut wrong = Vec::new();
    for (i, s) in fx.get("features").and_then(|f| f.get("steps")).and_then(|r| r.as_list()).unwrap().iter().enumerate()
    {
        let s = json_of(s);
        let args = if s["call"] == json!("choose") {
            json!({ "mode": s["a"], "on": s["on"], "defaults": s["defaults"] })
        } else {
            json!({ "defaults": s["a"] })
        };
        let args: J = args
            .as_object()
            .unwrap()
            .iter()
            .filter(|(_, v)| !v.is_null())
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect::<Map<_, _>>()
            .into();
        let got = k.must("features_set", args);
        let kept = k.sw(|sw| json_of(sw.get("features").unwrap()));
        let mut shown: Vec<String> = serde_json::from_value(got["features"]["shown"].clone()).unwrap();
        shown.sort();
        if !same(&kept, &s["kept"]) || json!(shown) != s["shown"] {
            wrong.push((i, kept, got["features"].clone(), s));
        }
    }
    c.check(
        "features: each choice, one after the other, is kept and shows what 1.7.17 kept and showed",
        wrong.is_empty(),
        &wrong,
    );
    c.done();
}

#[test]
fn each_eq_apps_settings_put_aside_and_given_back() {
    let mut c = testkit::checks();
    let fx = fixture();
    let paths: Vec<String> = fx
        .get("paths")
        .and_then(|p| p.as_list())
        .unwrap()
        .iter()
        .filter_map(|p| p.as_str().map(str::to_owned))
        .collect();
    c.check(
        "kept values: the Settings fold's boxes are 1.7.17's, in their order",
        settings_paths() == paths,
        &settings_paths(),
    );
    let k = kit("features apps");
    let (mut aside, mut back) = (Vec::new(), Vec::new());
    for case in fx.get("cases").and_then(|c| c.as_list()).unwrap() {
        let case = json_of(case);
        let name = format!("{} ({})", case["app"], case["case"]);
        k.must("features_set", json!({ "mode": "advanced" }));
        let simple = k.must("features_set", json!({ "mode": "simple", "settings": settings_with(&case["before"]) }));
        let kept = k.sw(|sw| json_of(&sw.get("features_kept").cloned().unwrap_or_default()));
        let mut want = Map::new();
        for (key, v) in [("eq adjust", &case["adjust"]), ("eq settings", &case["settings"])] {
            if !v.is_null() {
                want.insert(key.to_owned(), v.clone());
            }
        }
        let got = &simple["settings"];
        if let Some(d) = differs(got, &settings_with(&case["after"])) {
            aside.push((name.clone(), d));
        } else if !same(&kept, &J::Object(want.clone())) {
            aside.push((name.clone(), ("features_kept".to_owned(), kept, J::Object(want))));
        }
        if !case["back"].is_null() {
            let again = k.must("features_set", json!({ "mode": "advanced", "settings": got }));
            if let Some(d) = differs(&again["settings"], &settings_with(&case["back"])) {
                back.push((name, d));
            }
        }
    }
    let cases = fx.get("cases").and_then(|c| c.as_list()).unwrap().len();
    c.check("kept values: the fixture has every EQ app, with and without changes of yours", cases >= 70, &cases);
    c.check(
        "kept values: for every EQ app, Settings' and Adjust's values are put aside and Make an EQ's defaults (or the \
         app's own values) used, as 1.7.17 did",
        aside.is_empty(),
        &aside,
    );
    c.check(
        "kept values: for every EQ app, shown again, yours are back as 1.7.17 gave them back",
        back.is_empty(),
        &back,
    );
    c.done();
}
