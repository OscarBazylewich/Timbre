//! Other measurements against the Python app's own answers (rust/tools/record_compare_fixtures.py, recorded from
//! python-final): a text's words and the matches of names, the model's name made from a device's, the scores and
//! reasons of made-up measurements, the model and target's rig the window opens with, and whole searches on the
//! tests' small database lists: each measurement ranked with its reasons and its curve, the note, the errors, the
//! links, the addresses downloaded, and averages of what was found. The downloads go through the stand-in internet,
//! which serves the curves the recorder served, by address.

mod common;

use std::sync::atomic::AtomicBool;

use base::files;
use base::pyjson::{self, Value};
use common::*;
use compare::{Ask, Compare, Facts, score};
use rigs::{Expected, How};
use sha1::{Digest, Sha1};
use testkit::checks;

fn opt_f64(v: Option<&Value>) -> Option<f64> {
    v.and_then(Value::as_f64)
}

/// Two values the same: numbers within 1e-6, the rest exactly; `path` says where a difference is.
fn same(a: &Value, b: &Value, path: &str, out: &mut Vec<String>) {
    match (a, b) {
        (Value::Dict(x), Value::Dict(y)) => {
            for (k, va) in x {
                match y.get(k) {
                    Some(vb) => same(va, vb, &format!("{path}.{k}"), out),
                    None => out.push(format!("{path}.{k}: missing")),
                }
            }
        }
        (Value::List(x), Value::List(y)) => {
            if x.len() != y.len() {
                out.push(format!("{path}: {} items, not {}", y.len(), x.len()));
            }
            for (i, (va, vb)) in x.iter().zip(y).enumerate() {
                same(va, vb, &format!("{path}[{i}]"), out);
            }
        }
        _ => match (a.as_f64(), b.as_f64()) {
            (Some(x), Some(y)) if !matches!(a, Value::Bool(_)) && !matches!(b, Value::Bool(_)) => {
                if (x - y).abs() > 1e-6 {
                    out.push(format!("{path}: {y}, not {x}"));
                }
            }
            _ => {
                if a != b {
                    out.push(format!("{path}: {b:?}, not {a:?}"));
                }
            }
        },
    }
}

/// An answer as the fixture keeps it: the case's folder as "{case}", each reason as [sign, words].
fn as_recorded(t: &TestWorld, answer: &compare::Answer) -> Value {
    let text = pyjson::to_string(answer, &pyjson::Style::COMPACT).expect("the answer as JSON");
    let folder = pyjson::to_string(&Value::from(t.folder.to_string_lossy().as_ref()), &pyjson::Style::COMPACT).unwrap();
    let inner = &folder[1..folder.len() - 1];
    let mut v = pyjson::loads(&text.replace(inner, "{case}")).expect("JSON again");
    fn reasons_as_lists(v: &mut Value) {
        match v {
            Value::Dict(d) => {
                for (k, x) in d.iter_mut() {
                    if k == "reasons"
                        && let Value::List(rs) = x
                    {
                        for r in rs.iter_mut() {
                            let pair = [r.get("sign").cloned(), r.get("words").cloned()];
                            *r = Value::List(pair.into_iter().map(|p| p.unwrap_or(Value::Null)).collect());
                        }
                    } else {
                        reasons_as_lists(x);
                    }
                }
            }
            Value::List(l) => l.iter_mut().for_each(reasons_as_lists),
            _ => {}
        }
    }
    reasons_as_lists(&mut v);
    v
}

#[test]
fn words_matches_and_the_model_s_name() {
    let mut c = checks();
    let wrong: Vec<String> = list(part("tokens"))
        .iter()
        .filter_map(|t| {
            let [s, want] = list(t) else { panic!("a tokens case") };
            let want: Vec<&str> = list(want).iter().map(text).collect();
            let got = compare::tokens(text(s));
            (got != want).then(|| format!("{:?}: {got:?}, not {want:?}", text(s)))
        })
        .collect();
    c.check("compare: a text's words as Python's lower() and [a-z0-9]+ give them", wrong.is_empty(), &wrong);
    let wrong: Vec<String> = list(part("matches"))
        .iter()
        .filter_map(|m| {
            let [q, n, want] = list(m) else { panic!("a matches case") };
            let got = compare::matches(text(q), text(n));
            (Some(got) != want.as_bool()).then(|| format!("{:?} in {:?}: {got}", text(q), text(n)))
        })
        .collect();
    c.check(
        "compare: which names a query matches (every word, or the words run together for two words or four letters) \
         is the Python app's",
        wrong.is_empty() && list(part("matches")).len() >= 200,
        &wrong,
    );
    let wrong: Vec<String> = list(part("clean"))
        .iter()
        .filter_map(|m| {
            let [name, want] = list(m) else { panic!("a clean case") };
            // (the owner, 2026-12-22: a source with brackets of its own is cut too; the Python app left these whole)
            let want = match text(name) {
                "Name ((x))" => "Name",
                "Foo (a(b)c)" => "Foo",
                _ => text(want),
            };
            let got = compare::clean_query(text(name));
            (got != want).then(|| format!("{:?}: {got:?}, not {want:?}", text(name)))
        })
        .collect();
    c.check(
        "compare: the model's name of a device (no channel or seating words, no \"(source)\" at its end) is the Python \
         app's, but a source with brackets of its own goes too",
        wrong.is_empty(),
        &wrong,
    );
}

fn expected_of(v: &Value) -> Option<Expected> {
    let d = v.as_dict()?;
    let how = match d.get("how").and_then(Value::as_str)? {
        "same" => How::Same,
        "own" => How::Own,
        "rigs" => How::Rigs,
        "nodata" => How::NoData,
        _ => How::Unknown,
    };
    Some(Expected {
        how,
        error: opt_f64(d.get("error")),
        rig_part: opt_f64(d.get("rig_part")),
        models: d.get("models").and_then(Value::as_i64),
        enabled: d.get("enabled").and_then(Value::as_bool),
    })
}

#[test]
fn scores_and_reasons() {
    let mut c = checks();
    let cases = list(part("score"));
    let mut wrong = Vec::new();
    for (i, case) in cases.iter().enumerate() {
        let f = case.get("facts").expect("facts");
        let get = |k: &str| f.get(k).expect("a fact");
        let facts = Facts {
            rig: get("rig").as_str(),
            sure: get("sure").as_bool().unwrap(),
            source: text(get("source")),
            conv: expected_of(get("conv")),
            dev: get("dev").as_f64(),
            peers: get("peers").as_i64().unwrap() as usize,
            bass: get("bass").as_f64(),
            n_files: get("n_files").as_i64().unwrap() as usize,
            fmin: get("fmin").as_f64().unwrap(),
            fmax: get("fmax").as_f64().unwrap(),
            points: get("points").as_i64().unwrap() as u64,
            channels: text(get("channels")),
        };
        let (points, reasons) = score(&facts, case.get("target").and_then(Value::as_str));
        let got: Vec<Value> = reasons
            .iter()
            .map(|r| Value::List(vec![Value::from(r.sign.as_str()), Value::from(r.words.as_str())]))
            .collect();
        let want_score = case.get("score").and_then(Value::as_f64).unwrap();
        if (points - want_score).abs() > 1e-9 || Some(&got) != case.get("reasons").and_then(Value::as_list) {
            wrong.push(format!("case {i}: {points} {got:?}, not {want_score} {:?}", case.get("reasons")));
        }
    }
    c.check(
        "compare: the score and reasons of 400 made-up measurements (rig and conversion, agreement, bass, files, range, \
         points, channels) are the Python app's",
        wrong.is_empty() && cases.len() == 400,
        &wrong,
    );
}

#[test]
fn the_model_and_the_target_s_rig_to_start_from() {
    let mut c = checks();
    let t = small_lists("queries");
    let mut wrong = Vec::new();
    for q in list(part("queries")) {
        let got = Compare::query(&t.rigs, text(q.get("device").unwrap()), text(q.get("target").unwrap()));
        let mut diffs = Vec::new();
        same(q.get("answer").unwrap(), &pyjson::to_value(&got).unwrap(), "", &mut diffs);
        if !diffs.is_empty() {
            wrong.push(diffs);
        }
    }
    c.check(
        "compare: the model and the target's rig Other measurements opens with are the Python app's",
        wrong.is_empty(),
        &wrong,
    );
}

/// A recorded case's world: the lists, your files placed, This PC's rows, the records, the stand-in's answers.
fn case_world(case: &Value, n: usize) -> TestWorld {
    let mut t = small_lists(&format!("case {n}"));
    let texts = list(part("texts"));
    for f in case.get("files").map(list).unwrap_or_default() {
        let path = std::path::PathBuf::from(t.path(text(f.get("path").unwrap())));
        files::make_folder(path.parent().unwrap()).unwrap();
        match f.get("sample").and_then(Value::as_str) {
            Some(sample) => files::copy_atomic(&testkit::samples().join(sample), &path, files::RETRIES).unwrap(),
            None => {
                let curve = text(&texts[f.get("text").and_then(Value::as_i64).unwrap() as usize]);
                files::write_atomic(&path, curve.replace('\n', "\r\n").as_bytes()).unwrap();
            }
        }
    }
    t.records(case.get("records").and_then(Value::as_dict).unwrap_or(&Default::default()));
    t.pc = case
        .get("groups")
        .map(list)
        .unwrap_or_default()
        .iter()
        .map(|g| {
            let s = |k: &str| text(g.get(k).unwrap()).to_owned();
            library::Group {
                id: s("id"),
                name: s("name"),
                folder: t.path(&s("folder")),
                kind: store::Kind::parse(&s("kind")).unwrap(),
                files: list(g.get("files").unwrap()).iter().map(|f| t.path(text(f))).collect(),
                points: 0,
                in_app: g.get("in_app").and_then(Value::as_bool).unwrap(),
            }
        })
        .collect();
    for (url, a) in part("served").as_dict().unwrap() {
        let reply = match a.get("text").and_then(Value::as_i64) {
            Some(i) => Reply::Text(text(&texts[i as usize]).to_owned()),
            None => Reply::Status(a.get("status").and_then(Value::as_i64).unwrap() as u16),
        };
        t.web.answer(url, reply);
    }
    t.web.otherwise(Reply::Status(part("otherwise").get("status").and_then(Value::as_i64).unwrap() as u16));
    t.set_offline(case.get("offline").and_then(Value::as_bool).unwrap_or(false));
    t
}

#[test]
fn the_lists_of_the_recording() {
    let mut c = checks();
    let t = small_lists("the recording's lists");
    let urls: Vec<String> = sites_of(&t.folder).into_iter().map(|s| s.url).collect();
    let want: Vec<&str> = list(part("sites")).iter().map(text).collect();
    let measurements = t.lists.items().iter().filter(|e| e.kind == "measurement").count();
    c.check(
        "compare: the tests' small lists load the databases the recorder loaded, in its order",
        urls == want && measurements == 43,
        &(measurements, urls, want),
    );
}

#[test]
fn whole_searches_and_averages() {
    let mut c = checks();
    let mut wholes = 0;
    for (n, case) in list(part("cases")).iter().enumerate() {
        let name = text(case.get("name").unwrap());
        let t = case_world(case, n);
        let compare = Compare::new();
        let loading = case.get("loading").and_then(Value::as_bool).unwrap_or(false);
        let news = loading.then(|| t.loading());
        let ask = Ask {
            query: text(case.get("query").unwrap()),
            device: text(case.get("device").unwrap()),
            target: text(case.get("target").unwrap()),
            rig: case.get("rig").and_then(Value::as_str),
            auto: case.get("auto").and_then(Value::as_bool).unwrap_or(false),
        };
        let got = compare.search(&t.world(), case.get("settings").unwrap(), &ask, &AtomicBool::new(false));
        if let Some(news) = &news {
            assert!(t.release(news, testkit::seconds(20.0)), "the refresh of the lists ended");
        }
        let want = case.get("answer").unwrap();
        let mut diffs = Vec::new();
        match (&got, want.get("error").and_then(Value::as_str)) {
            (Err(e), Some(words)) => {
                if e.to_string() != words {
                    diffs.push(format!("error {e}, not {words}"));
                }
            }
            (Ok(a), None) => {
                same(want, &as_recorded(&t, a), "answer", &mut diffs);
                let mut asked = t.web.asked();
                asked.sort();
                asked.dedup();
                let want_asked: Vec<&str> = list(case.get("asked").unwrap()).iter().map(text).collect();
                if asked != want_asked {
                    diffs.push(format!("asked {asked:?}, not {want_asked:?}"));
                }
            }
            (got, _) => diffs.push(format!("{got:?}, not {want:?}")),
        }
        c.check(&format!("compare: a search as the Python app answers it: {name}"), diffs.is_empty(), &diffs);
        let mut diffs = Vec::new();
        for a in list(case.get("averages").unwrap()) {
            let keys: Option<Vec<String>> =
                a.get("keys").and_then(Value::as_list).map(|l| l.iter().map(|k| text(k).to_owned()).collect());
            let got = compare.average(keys.as_deref(), a.get("name").and_then(Value::as_str));
            match (got, a.get("got"), a.get("error").and_then(Value::as_str)) {
                (Ok(avg), Some(w), None) => {
                    let of: Vec<&str> = list(w.get("of").unwrap()).iter().map(text).collect();
                    let head: Vec<&str> = list(w.get("head").unwrap()).iter().map(text).collect();
                    // (recorded under the app's old name)
                    let as_recorded = avg.text.replace("made with Timbre", "made with AutoEQ Studio");
                    let sha1: String =
                        Sha1::digest(as_recorded.as_bytes()).iter().map(|b| format!("{b:02x}")).collect();
                    // (the first average's whole text; each other's by its "*" lines and the sha1 of its text)
                    let whole = w.get("text").and_then(Value::as_str).is_none_or(|t| t == avg.text);
                    if avg.file_name != text(w.get("file_name").unwrap())
                        || sha1 != text(w.get("sha1").unwrap())
                        || !whole
                        || avg.text.lines().filter(|l| l.starts_with('*')).collect::<Vec<_>>() != head
                        || avg.rig != text(w.get("rig").unwrap())
                        || avg.of != of
                    {
                        diffs.push(format!("{avg:?}, not {w:?}"));
                    }
                    wholes += usize::from(w.get("text").is_some());
                }
                (Err(e), None, Some(words)) if e == words => {}
                (got, w, e) => diffs.push(format!("{got:?}, not {w:?} {e:?}")),
            }
        }
        c.check(
            &format!("compare: the averages of what a search found as the Python app makes them: {name}"),
            diffs.is_empty(),
            &diffs,
        );
    }
    c.check("compare: one average's whole text was compared with the Python app's", wholes == 1, &wholes);
}
