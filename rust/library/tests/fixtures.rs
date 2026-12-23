//! This PC checked against 1.7.17 (rust/tools/record_library_fixtures.py's library.json): the sniff of made-up texts,
//! caches of other forms, the folders and variables of Sources, the groups and ids of made-up paths, and the search of
//! a made folder tree with its cache, byte for byte.

mod common;

use std::path::{Path, PathBuf};
use std::time::{Duration, UNIX_EPOCH};

use base::files;
use base::pyjson::{self, Style, Value};
use base::words;
use common::{Studio, fx, junction, list, part, text, vars_of};
use library::{AppFolders, Folders, Sniff, asked_for, cache_value, expanduser, expandvars, good_cache, group};
use library::{guess_kind, sniff_text, usual_folders};
use testkit::checks;

fn sniff_value(s: Option<Sniff>) -> Value {
    match s {
        None => Value::Null,
        Some(s) => pyjson::loads(&format!(
            "{{\"points\": {}, \"fmin\": {}, \"fmax\": {}}}",
            s.points,
            pyjson::float_repr(s.fmin),
            pyjson::float_repr(s.fmax)
        ))
        .expect("a sniff as JSON"),
    }
}

#[test]
fn sniff_of_made_up_texts() {
    let mut c = checks();
    let wrong: Vec<(String, Value, Value)> = list(part("sniff"))
        .iter()
        .filter_map(|case| {
            let [name, t, want] = list(case) else { panic!("a sniff case") };
            let got = sniff_value(sniff_text(text(t)));
            (got != *want).then(|| (text(name).to_owned(), got, want.clone()))
        })
        .collect();
    c.check(
        "This PC: a file counts when it has at least 32 rising frequency/value rows covering 100 Hz to 8 kHz, as \
         1.7.17 reads them (comments, separators, line breaks, odd numbers)",
        wrong.is_empty() && list(part("sniff")).len() >= 20,
        &wrong,
    );
}

#[test]
fn caches_of_other_forms() {
    let mut c = checks();
    let wrong: Vec<(String, String, String)> = list(part("good_cache"))
        .iter()
        .filter_map(|case| {
            let [given, want] = list(case) else { panic!("a cache case") };
            let got =
                pyjson::dumps(&cache_value(&good_cache(&pyjson::loads(text(given)).expect("JSON"))), &Style::COMPACT);
            (got != text(want)).then(|| (text(given).to_owned(), got, text(want).to_owned()))
        })
        .collect();
    c.check(
        "library: a cache of another form gives only its usable entries, written back as 1.7.17 writes them",
        wrong.is_empty(),
        &wrong,
    );
}

#[test]
fn the_folders_and_variables_of_sources() {
    let mut c = checks();
    let mut wrong: Vec<String> = Vec::new();
    for setup in list(part("vars")) {
        let [name, done] = list(setup) else { panic!("a setup") };
        let pairs: Vec<(String, String)> = done
            .get("env")
            .and_then(Value::as_dict)
            .expect("its variables")
            .iter()
            .map(|(k, v)| (k.clone(), text(v).to_owned()))
            .collect();
        let vars = vars_of(&pairs);
        for p in list(done.get("paths").expect("paths")) {
            let [given, user, both] = list(p) else { panic!("a path") };
            let (u, b) = (expanduser(text(given), &*vars), expandvars(text(given), &*vars));
            if u != text(user) || b != text(both) {
                wrong.push(format!(
                    "{}: {} -> {u} | {b}, not {} | {}",
                    text(name),
                    text(given),
                    text(user),
                    text(both)
                ));
            }
        }
        let usual: Vec<String> = list(done.get("usual").expect("usual")).iter().map(|v| text(v).to_owned()).collect();
        if usual_folders(&*vars) != usual {
            wrong.push(format!("{}: usual folders {:?}, not {usual:?}", text(name), usual_folders(&*vars)));
        }
        for a in list(done.get("asked").expect("asked")) {
            let [cfg, want] = list(a) else { panic!("an asked case") };
            let want: Vec<String> = list(want).iter().map(|v| text(v).to_owned()).collect();
            let got = asked_for(cfg, &*vars);
            if got != want {
                wrong.push(format!("{}: asked for {cfg:?}: {got:?}, not {want:?}", text(name)));
            }
        }
    }
    c.check(
        "This PC: the folders chosen in Sources with \"~\" and variables made whole as Windows' Python does, else your \
         Downloads, Documents, Desktop and Music and OneDrive's Documents and Desktop",
        wrong.is_empty() && list(part("vars")).len() == 5,
        &wrong,
    );
}

fn group_value(g: &library::Group) -> Value {
    let files: Vec<Value> = g.files.iter().map(|f| Value::from(f.as_str())).collect();
    let mut d = base::pyjson::Dict::new();
    d.insert("name".to_owned(), Value::from(g.name.as_str()));
    d.insert("folder".to_owned(), Value::from(g.folder.as_str()));
    d.insert("kind".to_owned(), Value::from(g.kind.name()));
    d.insert("files".to_owned(), Value::List(files));
    d.insert("points".to_owned(), Value::Int(g.points as i64));
    d.insert("in_app".to_owned(), Value::Bool(g.in_app));
    d.insert("id".to_owned(), Value::from(g.id.as_str()));
    Value::Dict(d)
}

/// A recorded group as group_value writes one (its keys in that order).
fn recorded_group(v: &Value, with_id: bool) -> Value {
    let mut d = base::pyjson::Dict::new();
    for k in ["name", "folder", "kind", "files", "points", "in_app", "id"] {
        if k != "id" || with_id {
            d.insert(k.to_owned(), v.get(k).cloned().unwrap_or(Value::Null));
        }
    }
    Value::Dict(d)
}

#[test]
fn groups_and_ids_of_made_up_paths() {
    let mut c = checks();
    let app = AppFolders {
        targets: PathBuf::from("C:\\Fixed\\Studio\\Targets"),
        measurements: PathBuf::from("C:\\Fixed\\Studio\\Measurements"),
    };
    let (mut wrong_groups, mut wrong_kinds) = (Vec::new(), Vec::new());
    for case in list(part("groups")) {
        let found: Vec<(String, Sniff)> = list(case.get("files").expect("files"))
            .iter()
            .map(|f| {
                let [p, n] = list(f) else { panic!("a file") };
                (text(p).to_owned(), Sniff { points: n.as_i64().expect("points") as u64, fmin: 20.0, fmax: 20000.0 })
            })
            .collect();
        let got: Vec<Value> = group(&found, &app).iter().map(group_value).collect();
        let want: Vec<Value> =
            list(case.get("groups").expect("groups")).iter().map(|g| recorded_group(g, true)).collect();
        if got != want {
            wrong_groups.push((got, want));
        }
        for k in list(case.get("kinds").expect("kinds")) {
            let [p, kind] = list(k) else { panic!("a kind") };
            if guess_kind(text(p), &app).name() != text(kind) {
                wrong_kinds.push(text(p).to_owned());
            }
        }
    }
    c.check(
        "This PC: a device's channel and seating files in one folder are one row, a lone \"Name L\" keeps its whole \
         name, its kind from its folder or name, rows by name, each with 1.7.17's id",
        wrong_groups.is_empty() && list(part("groups")).len() == 9,
        &wrong_groups,
    );
    c.check(
        "This PC: a file's kind by its folder (Targets, Measurements, a \"target(s)\" folder) or its name",
        wrong_kinds.is_empty(),
        &wrong_kinds,
    );
}

/// The recorded tree made in `root`: each file with its text and time, then the junctions.
fn build_tree(root: &Path, tree: &Value) {
    for e in list(tree.get("spec").expect("spec")) {
        let [rel, what, ns] = list(e) else { panic!("a file of the tree") };
        let path = root.join(text(rel));
        files::make_folder(path.parent().expect("its folder")).expect("a folder of the tree");
        let bytes: Vec<u8> = if let Some(s) = what.get("sample") {
            std::fs::read(testkit::samples().join(text(s))).expect("a sample")
        } else if let Some(t) = what.get("utf16") {
            let mut b = vec![0xFF, 0xFE];
            text(t).encode_utf16().for_each(|u| b.extend_from_slice(&u.to_le_bytes()));
            b
        } else if let Some(t) = what.get("text") {
            text(t).as_bytes().to_vec()
        } else {
            let big = what.get("big").expect("a big file");
            let head = text(big.get("head").expect("head"));
            let line = text(big.get("line").expect("line"));
            let times = big.get("times").and_then(Value::as_i64).expect("times") as usize;
            format!("{head}{}", line.repeat(times)).into_bytes()
        };
        files::write_atomic(&path, &bytes).expect("a file of the tree");
        let t = UNIX_EPOCH + Duration::from_nanos(ns.as_i64().expect("its time") as u64);
        files::set_times(&path, t, t).expect("its time");
    }
    for j in list(tree.get("junctions").expect("junctions")) {
        let [link, to] = list(j) else { panic!("a junction") };
        assert!(junction(&root.join(text(to)), &root.join(text(link))), "a junction of the tree");
    }
}

#[test]
fn the_search_of_a_made_folder_tree() {
    let mut c = checks();
    let tree = part("tree");
    let studio = Studio::new("tree");
    let root = studio.root.to_string_lossy().into_owned();
    build_tree(&studio.root, tree);
    let low = words::normcase(&root);
    let skip: Vec<String> = {
        let mut s: Vec<String> =
            Folders::of(&studio.places).skip.iter().map(|p| p.replacen(&low, "{top}", 1)).collect();
        s.sort();
        s
    };
    let want_skip: Vec<String> = list(tree.get("skip").expect("skip")).iter().map(|v| text(v).to_owned()).collect();
    c.check(
        "This PC: not searched: the program's and the app's own folders (Saved EQs, downloads, data, caches), as 1.7.17 \
         names them",
        skip == want_skip,
        &(skip, want_skip),
    );
    studio.lib.scan(std::slice::from_ref(&root));
    let st = studio.lib.status();
    let counts = (st.seen, st.found, st.cloud, st.error.clone());
    let want_counts = (
        tree.get("seen").and_then(Value::as_i64).unwrap_or(-1) as u64,
        tree.get("found").and_then(Value::as_i64).unwrap_or(-1) as u64,
        tree.get("cloud").and_then(Value::as_i64).unwrap_or(-1) as u64,
        text(tree.get("error").expect("error")).to_owned(),
    );
    let placed = |s: &str| s.replacen(&root, "{TOP}", 1);
    let got: Vec<Value> = studio
        .lib
        .items()
        .iter()
        .map(|g| {
            let mut g = g.clone();
            g.folder = placed(&g.folder);
            g.files = g.files.iter().map(|f| placed(f)).collect();
            recorded_group(&group_value(&g), false)
        })
        .collect();
    let want: Vec<Value> = list(tree.get("items").expect("items")).iter().map(|g| recorded_group(g, false)).collect();
    c.check(
        "This PC: the search of a made folder tree finds what 1.7.17 finds (groups, kinds, the app's rows, 16 folders \
         deep and not 17, no link, no folder never searched), with its counts",
        got == want && counts == want_counts,
        &(
            counts,
            want_counts,
            got.iter().zip(&want).filter(|(a, b)| a != b).take(3).collect::<Vec<_>>(),
            got.len(),
            want.len(),
        ),
    );
    let ids: std::collections::HashSet<String> = studio.lib.items().iter().map(|g| g.id.clone()).collect();
    c.check(
        "This PC: each row's id is 12 hex digits, none the same",
        ids.len() == studio.lib.items().len()
            && ids.iter().all(|i| i.len() == 12 && i.chars().all(|c| c.is_ascii_hexdigit())),
        &ids,
    );
    let escaped = pyjson::dumps(&Value::from(low.as_str()), &Style::COMPACT);
    let cache = files::read(&studio.places.cache.join("library.json")).unwrap_or_default();
    let cache = cache.replace(&escaped[1..escaped.len() - 1], "{top}");
    let want_cache = recorded_cache(tree);
    c.check(
        "search's cache: written as 1.7.17 writes it, byte for byte (each file's time, size and what it holds)",
        cache == want_cache,
        &(cache.chars().take(400).collect::<String>(), want_cache.chars().take(400).collect::<String>()),
    );
    let _ = fx();
}

/// 1.7.17's cache of the tree. The samples' README.txt, which has the app's name, has another size now.
fn recorded_cache(tree: &Value) -> String {
    let size = std::fs::metadata(testkit::samples().join("README.txt")).expect("the samples' README.txt").len();
    text(tree.get("cache").expect("cache"))
        .replace("1797681671.1234639, 1288,", &format!("1797681671.1234639, {size},"))
}

#[test]
fn a_cache_written_by_1_7_17_is_read() {
    // (1.7.17's cache, as recorded, in place of this search's: a file of the same time and size isn't read again, so a
    // file changed behind it, its time and size kept, still counts as what the cache says)
    let mut c = checks();
    let tree = part("tree");
    let studio = Studio::new("old cache");
    let root = studio.root.to_string_lossy().into_owned();
    build_tree(&studio.root, tree);
    let low = words::normcase(&root);
    let escaped = pyjson::dumps(&Value::from(low.as_str()), &Style::COMPACT);
    let old = recorded_cache(tree).replace("{top}", &escaped[1..escaped.len() - 1]);
    let cache_file = studio.places.cache.join("library.json");
    files::make_folder(&studio.places.cache).expect("the cache's folder");
    files::write_atomic(&cache_file, old.as_bytes()).expect("1.7.17's cache");
    let own = studio.root.join("mine").join("My Own.txt");
    let kept = std::fs::metadata(&own).and_then(|m| m.modified()).expect("its time");
    let size = std::fs::metadata(&own).map(|m| m.len()).expect("its size") as usize;
    files::write_atomic(&own, "x".repeat(size).as_bytes()).expect("the file changed");
    files::set_times(&own, kept, kept).expect("its time kept");
    studio.lib.scan(std::slice::from_ref(&root));
    let names = studio.names();
    let again = files::read(&cache_file).unwrap_or_default();
    c.check(
        "search's cache: 1.7.17's cache is read (a file of the same time and size isn't read again) and written back \
         as it was",
        names.contains(&"My Own".to_owned()) && again == old,
        &(names.len(), again == old),
    );
}
