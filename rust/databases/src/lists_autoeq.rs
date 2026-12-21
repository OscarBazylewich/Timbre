//! AutoEq's list (databases.py's _index_autoeq): GitHub's file tree of the repository's measurements/ and targets/
//! folders (a folder at a time when GitHub cuts its answer); each CSV file an entry named by its file, with its source
//! and form ("oratory1990 · in-ear"). A path that leaves its folder ("..", "//") is no file of the list. An answer of
//! another form fails this list with Python's words for it (that list's error, not the app's), and the other
//! databases go on.

use base::pyjson::{Dict, Value};
use net::{Limits, Net, url};

use crate::lists_py::{ListError, json_loads, type_name};

const TREES: &str = "https://api.github.com/repos/jaakkopasanen/AutoEq/git/trees/";
const FILES: &str = "https://raw.githubusercontent.com/jaakkopasanen/AutoEq/master/";

/// value[key] for a text key, with Python's error for a value that has no such key or isn't an object.
fn subscript<'v>(v: &'v Value, key: &str) -> Result<&'v Value, ListError> {
    match v {
        Value::Dict(d) => d.get(key).ok_or_else(|| ListError::code("KeyError", &url::py_repr(key))),
        Value::List(_) => Err(ListError::code("TypeError", "list indices must be integers or slices, not str")),
        Value::Str(_) => Err(ListError::code("TypeError", "string indices must be integers, not 'str'")),
        other => Err(ListError::code("TypeError", &format!("'{}' object is not subscriptable", type_name(other)))),
    }
}

/// What Python's `for x in value` goes through: a list's items, an object's keys, a text's characters.
fn items_of(v: &Value) -> Result<Vec<Value>, ListError> {
    match v {
        Value::List(l) => Ok(l.clone()),
        Value::Dict(d) => Ok(d.keys().map(|k| Value::Str(k.clone())).collect()),
        Value::Str(s) => Ok(s.chars().map(|c| Value::Str(c.to_string())).collect()),
        other => Err(ListError::code("TypeError", &format!("'{}' object is not iterable", type_name(other)))),
    }
}

/// `text + value` for a value that must be a text.
fn joined(text: &str, v: &Value) -> Result<String, ListError> {
    match v {
        Value::Str(s) => Ok(format!("{text}{s}")),
        other => Err(ListError::code(
            "TypeError",
            &format!("can only concatenate str (not \"{}\") to str", type_name(other)),
        )),
    }
}

/// A copy of a tree entry with its path set (dict(e, path=…)).
fn with_path(e: &Value, path: String) -> Value {
    let mut d: Dict = e.as_dict().cloned().unwrap_or_default();
    d.insert("path".to_owned(), Value::Str(path));
    Value::Dict(d)
}

fn json_of(net: &Net, address: &str, wait: u64) -> Result<Value, ListError> {
    json_loads(&net.get(address, &Limits::waiting(wait))?.text)
}

/// Every file under a folder of the repository. GitHub cuts a recursive answer past 100,000 entries or 7 MB (and
/// says so): then the folder is walked one folder at a time.
fn tree(net: &Net, sha: &Value, prefix: &str) -> Result<Vec<Value>, ListError> {
    let t = json_of(net, &format!("{}?recursive=1", joined(TREES, sha)?), 60)?;
    let Value::Dict(td) = &t else {
        return Err(ListError::code("AttributeError", &format!("'{}' object has no attribute 'get'", type_name(&t))));
    };
    let truncated = td.get("truncated").is_some_and(crate::lists_py::truthy);
    if !truncated {
        let mut out = Vec::new();
        for e in items_of(subscript(&t, "tree")?)? {
            let path = joined(prefix, subscript(&e, "path")?)?;
            out.push(with_path(&e, path));
        }
        return Ok(out);
    }
    let mut out = Vec::new();
    let folder = json_of(net, &joined(TREES, sha)?, 60)?;
    for e in items_of(subscript(&folder, "tree")?)? {
        if subscript(&e, "type")?.as_str() == Some("tree") {
            let sha = subscript(&e, "sha")?;
            let deeper = format!("{}/", joined(prefix, subscript(&e, "path")?)?);
            out.extend(tree(net, sha, &deeper)?);
        } else {
            let path = joined(prefix, subscript(&e, "path")?)?;
            out.push(with_path(&e, path));
        }
    }
    Ok(out)
}

/// A file name without its extension, as Windows' os.path.splitext cuts it (the last "." after the last "\" or "/",
/// not the dots a name starts with).
fn without_extension(name: &str) -> &str {
    let sep = name.rfind(['\\', '/']);
    if let Some(dot) = name.rfind('.')
        && sep.is_none_or(|s| dot > s)
    {
        let start = sep.map_or(0, |s| s + 1);
        if name[start..dot].chars().any(|c| c != '.') {
            return &name[..dot];
        }
    }
    name
}

/// AutoEq's entries (and an empty config: AutoEq has none).
pub fn read_autoeq(net: &Net) -> Result<(Vec<Value>, Value), ListError> {
    let root = json_of(net, &format!("{TREES}master"), 20)?;
    let mut folders: Vec<(Value, Value)> = Vec::new();
    for e in items_of(subscript(&root, "tree")?)? {
        let path = subscript(&e, "path")?.clone();
        let sha = subscript(&e, "sha")?.clone();
        if let Value::List(_) | Value::Dict(_) = path {
            let t = type_name(&path);
            return Err(ListError::code(
                "TypeError",
                &format!("cannot use '{t}' as a dict key (unhashable type: '{t}')"),
            ));
        }
        match folders.iter_mut().find(|(k, _)| *k == path) {
            Some(slot) => slot.1 = sha,
            None => folders.push((path, sha)),
        }
    }
    let mut items = Vec::new();
    for (folder, kind) in [("measurements", "measurement"), ("targets", "target")] {
        let Some((_, sha)) = folders.iter().find(|(k, _)| k.as_str() == Some(folder)) else {
            return Err(ListError::code("KeyError", &url::py_repr(folder)));
        };
        for e in tree(net, sha, "")? {
            let p = e.get("path").and_then(Value::as_str).unwrap_or("").to_owned();
            if subscript(&e, "type")?.as_str() != Some("blob") || !base::words::lower(&p).ends_with(".csv") {
                continue;
            }
            let parts: Vec<&str> = p.split('/').collect();
            if parts.iter().any(|part| matches!(*part, "" | "." | "..")) {
                continue;
            }
            let name = without_extension(parts[parts.len() - 1]);
            let (sub, tag) = if kind == "measurement" {
                let source = parts[0];
                let form = if parts.len() > 3 { parts[2] } else { "" };
                (if form.is_empty() { source.to_owned() } else { format!("{source} · {form}") }, source.to_owned())
            } else {
                ("target".to_owned(), "AutoEq".to_owned())
            };
            let mut reference = Dict::new();
            reference.insert("url".to_owned(), Value::Str(format!("{FILES}{}", url::quote(&format!("{folder}/{p}")))));
            let mut item = Dict::new();
            item.insert("kind".to_owned(), Value::from(kind));
            item.insert("name".to_owned(), Value::from(name));
            item.insert("sub".to_owned(), Value::Str(sub));
            item.insert("tag".to_owned(), Value::Str(tag));
            item.insert("ref".to_owned(), Value::Dict(reference));
            items.push(Value::Dict(item));
        }
    }
    Ok((items, Value::Dict(Dict::new())))
}
