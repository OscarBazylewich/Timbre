//! Web addresses against what Python does today (tests/fixtures/net.json, recorded by
//! rust/tools/record_databases_fixtures.py from a copy of python-final): urljoin, urlsplit, urlparse, urlunparse and
//! quote over the recorded table of addresses, repr() of texts, and the offline words. Each answer exactly, and each
//! refusal with Python's words.

use std::path::Path;
use std::sync::Arc;

use base::pyjson::Value;
use net::{Net, StandIn, url};
use testkit::checks;

fn fx() -> &'static Value {
    testkit::fixture(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures").join("net.json"))
}

fn rows(name: &str) -> &'static [Value] {
    fx().get(name).and_then(Value::as_list).unwrap_or_else(|| panic!("the fixture has no {name}"))
}

fn s(v: &Value) -> &str {
    v.as_str().expect("a text in the fixture")
}

/// The recorded answer: Ok(text) or Err(Python's words).
fn answer(v: &Value) -> Result<&Value, String> {
    match v.get("raises") {
        Some(_) => Err(v.get("words").and_then(Value::as_str).unwrap_or("").to_owned()),
        None => Ok(v),
    }
}

fn opt(v: Option<&str>) -> Value {
    v.map_or(Value::Null, Value::from)
}

#[test]
fn addresses_as_urllib_parse_has_them() {
    let mut c = checks();
    let mut wrong = Vec::new();
    for row in rows("join") {
        let r = row.as_list().unwrap();
        let got = url::join(s(&r[0]), s(&r[1]));
        let want = answer(&r[2]).map(|v| s(v).to_owned());
        if got != want {
            wrong.push(format!("join({:?}, {:?}) = {got:?}, not {want:?}", s(&r[0]), s(&r[1])));
        }
    }
    c.check(
        "addresses: each recorded pair joined as urllib.parse.urljoin joins it (and refused with its words)",
        wrong.is_empty() && rows("join").len() > 600,
        &wrong,
    );
    let mut wrong = Vec::new();
    for row in rows("split") {
        let r = row.as_list().unwrap();
        let got = url::split(s(&r[0])).map(|p| {
            Value::List(vec![
                opt(p.scheme.as_deref()),
                opt(p.netloc.as_deref()),
                Value::from(p.path.as_str()),
                opt(p.query.as_deref()),
                opt(p.fragment.as_deref()),
            ])
        });
        let want = answer(&r[1]).cloned();
        if got != want {
            wrong.push(format!("split({:?}) = {got:?}, not {want:?}", s(&r[0])));
        }
    }
    c.check(
        "addresses: each recorded address split into its five parts as urllib.parse.urlsplit splits it (a part that \
         isn't there told from an empty one), and refused with its words",
        wrong.is_empty(),
        &wrong,
    );
    let mut wrong = Vec::new();
    for row in rows("parse") {
        let r = row.as_list().unwrap();
        let got = url::parse(s(&r[0])).map(|p| {
            Value::List(
                [p.scheme, p.netloc, p.path, p.params, p.query, p.fragment].into_iter().map(Value::from).collect(),
            )
        });
        let want = answer(&r[1]).cloned();
        if got != want {
            wrong.push(format!("parse({:?}) = {got:?}, not {want:?}", s(&r[0])));
        }
    }
    for row in rows("unparse") {
        let r = row.as_list().unwrap();
        let p: Vec<String> = r[0].as_list().unwrap().iter().map(|v| s(v).to_owned()).collect();
        let parts = url::Parsed {
            scheme: p[0].clone(),
            netloc: p[1].clone(),
            path: p[2].clone(),
            params: p[3].clone(),
            query: p[4].clone(),
            fragment: p[5].clone(),
        };
        if url::unparse(&parts) != s(&r[1]) {
            wrong.push(format!("unparse({p:?}) = {:?}, not {:?}", url::unparse(&parts), s(&r[1])));
        }
    }
    c.check(
        "addresses: urllib.parse.urlparse's six parts and urlunparse's address, for each recorded address",
        wrong.is_empty(),
        &wrong,
    );
    let quoted: Vec<String> = rows("quote")
        .iter()
        .filter_map(|row| {
            let r = row.as_list().unwrap();
            (url::quote(s(&r[0])) != s(&r[1])).then(|| format!("{:?} -> {:?}", s(&r[0]), url::quote(s(&r[0]))))
        })
        .collect();
    let reprs: Vec<String> = rows("repr")
        .iter()
        .filter_map(|row| {
            let r = row.as_list().unwrap();
            (url::py_repr(s(&r[0])) != s(&r[1])).then(|| format!("{:?} -> {}", s(&r[0]), url::py_repr(s(&r[0]))))
        })
        .collect();
    c.check(
        "addresses: names in an address quoted as urllib.parse.quote quotes them, and texts in error words as repr() \
         writes them",
        quoted.is_empty() && reprs.is_empty(),
        &(quoted, reprs),
    );
}

#[test]
fn the_offline_words_and_the_app_s_name() {
    let mut c = checks();
    let net = Net::with_fetcher("1.7.17", Arc::new(StandIn::new()));
    net.set_offline(true);
    let mut wrong = Vec::new();
    for row in rows("check") {
        let r = row.as_list().unwrap();
        let got = net.check(r[0].as_str()).err().map(|e| e.words);
        let want = r[1].get("words").and_then(Value::as_str).map(str::to_owned);
        if got != want {
            wrong.push((got, want));
        }
    }
    c.check(
        "net: offline, every refusal says what wanted the internet and how to go online, in 1.7.17's words",
        wrong.is_empty(),
        &wrong,
    );
    c.check(
        "net: the User-Agent and the words for a website opened offline are 1.7.17's (with the app's version)",
        net.user_agent() == s(fx().get("user agent").unwrap()).replace("AutoEQ-Studio", "Timbre")
            && fx().get("version").and_then(Value::as_str) == Some("1.7.17")
            && net::OFFLINE_WEBSITES == s(fx().get("offline websites").unwrap()),
        &net.user_agent(),
    );
}
