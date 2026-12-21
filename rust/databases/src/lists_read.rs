//! A graph site's list (databases.py's _index_squig and its helpers): its page (a meta refresh followed, 3 at most),
//! its config*.js (comments taken out first: a commented-out PHONE_BOOK was read as set; DIR, PHONE_BOOK,
//! num_samples up to 20, default_channels up to 8, the targets), its phone book (brand + model names, variants by
//! "suffix", "prefix" or lists of files, numbered samples), and modernGraphTool sites (CONFIG with PATH and
//! TARGET_MANIFEST, seating sets "hptfs", "variants"). A site's text is read in one scan wherever a pattern read on
//! to the end again from each repeated opening (2.8 s for 72 KB of "targets=[", the window waiting), so no site's
//! text can freeze the app; fields of the wrong type are left out and counts capped.

use std::sync::LazyLock;

use base::pyjson::{Dict, Style, Value};
use base::words::SPACE_CLASS as S;
use net::{Limits, Net, url};
use regex::Regex;

use crate::lists_only::entry_link;
use crate::lists_py::{
    ListError, after_prefix, captures_at_word, ci, digits_value, is_alnum, is_alpha, is_space, is_word, json_loads,
    py_str, text, truthy, type_name,
};
use crate::lists_sites::Site;

/// Numbered samples of a measurement, at most (a site's number made that many downloads; 10^8 ran out of memory).
pub const MAX_SAMPLES: i64 = 20;
/// Channels of a measurement, at most.
pub const MAX_CHANNELS: usize = 8;

fn re(pattern: &str) -> Regex {
    Regex::new(pattern).expect("a valid pattern")
}

fn dict(pairs: Vec<(&str, Value)>) -> Value {
    Value::Dict(pairs.into_iter().map(|(k, v)| (k.to_owned(), v)).collect::<Dict>())
}

// ---------------------------------------------------------------- JavaScript, read as the app reads it

/// The index after a JavaScript string that starts at `i` (its quote), a backslash taking the character after it.
fn skip_string(src: &str, i: usize) -> usize {
    let b = src.as_bytes();
    let q = b[i];
    let mut j = i + 1;
    while j < b.len() && b[j] != q {
        j += if b[j] == b'\\' { 1 + src[j + 1..].chars().next().map_or(1, char::len_utf8) } else { 1 };
    }
    j + 1
}

/// JavaScript source without its comments, its strings kept whole (a URL's "//" isn't one).
pub fn strip_comments(src: &str) -> String {
    let b = src.as_bytes();
    let n = b.len();
    let mut out = String::with_capacity(n);
    let mut i = 0;
    while i < n {
        match b[i] {
            b'"' | b'\'' | b'`' => {
                let j = skip_string(src, i);
                out.push_str(&src[i..j.min(n)]);
                i = j;
            }
            b'/' if b.get(i + 1) == Some(&b'/') => i = src[i..].find('\n').map_or(n, |k| i + k),
            b'/' if b.get(i + 1) == Some(&b'*') => i = src[i..].find("*/").map_or(n, |k| i + k + 2),
            _ => {
                let c = src[i..].chars().next().unwrap_or(' ');
                out.push(c);
                i += c.len_utf8();
            }
        }
    }
    out
}

/// The [...] or {...} that starts at `i`, to its matching bracket (strings passed over); Err "missing bracket".
pub fn bracketed(src: &str, i: usize) -> Result<&str, ListError> {
    let b = src.as_bytes();
    let mut depth: i64 = 0;
    let mut j = i;
    while j < b.len() {
        match b[j] {
            b'"' | b'\'' | b'`' => {
                j = skip_string(src, j);
                continue;
            }
            b'[' | b'{' => depth += 1,
            b']' | b'}' => {
                depth -= 1;
                if depth == 0 {
                    return Ok(&src[i..=j]);
                }
            }
            _ => {}
        }
        j += 1;
    }
    Err(ListError::sentence("missing bracket"))
}

/// A plain JavaScript array or object (keys quoted or bare, strings in ' " or `, comments, commas before a closing
/// bracket) as JSON text.
pub fn js_literal_to_json(src: &str) -> String {
    static TRAILING_COMMA: LazyLock<Regex> = LazyLock::new(|| re(&format!(r",([{S}]*[\]}}])")));
    let b = src.as_bytes();
    let n = b.len();
    let mut out = String::with_capacity(n + 16);
    let mut i = 0;
    while i < n {
        let c = src[i..].chars().next().unwrap_or(' ');
        if matches!(c, '"' | '\'' | '`') {
            let mut j = i + 1;
            let mut words = String::new();
            // (a \uD83D\uDE00 pair is one character, as JSON's escapes read back)
            let mut high: Option<u32> = None;
            let flush = |high: &mut Option<u32>, words: &mut String| {
                if high.take().is_some() {
                    words.push('\u{FFFD}');
                }
            };
            while j < n && b[j] != as_byte(c) {
                if b[j] == b'\\' && j + 1 < n {
                    let e = src[j + 1..].chars().next().unwrap_or(' ');
                    let hex =
                        src.get(j + 2..j + 6).filter(|h| h.len() == 4 && h.bytes().all(|x| x.is_ascii_hexdigit()));
                    if let (Some(h), 'u') = (hex, e) {
                        let code = u32::from_str_radix(h, 16).unwrap_or(0xFFFD);
                        match (high, code) {
                            (Some(hi), 0xDC00..=0xDFFF) => {
                                high = None;
                                words.push(
                                    char::from_u32(0x10000 + ((hi - 0xD800) << 10) + (code - 0xDC00))
                                        .unwrap_or('\u{FFFD}'),
                                );
                            }
                            (_, 0xD800..=0xDBFF) => {
                                flush(&mut high, &mut words);
                                high = Some(code);
                            }
                            _ => {
                                flush(&mut high, &mut words);
                                words.push(char::from_u32(code).unwrap_or('\u{FFFD}'));
                            }
                        }
                        j += 6;
                    } else {
                        flush(&mut high, &mut words);
                        words.push(match e {
                            'n' => '\n',
                            't' => '\t',
                            'r' => '\r',
                            'b' => '\u{8}',
                            'f' => '\u{c}',
                            'v' => '\u{b}',
                            '0' => '\0',
                            other => other,
                        });
                        j += 1 + e.len_utf8();
                    }
                } else {
                    flush(&mut high, &mut words);
                    let ch = src[j..].chars().next().unwrap_or(' ');
                    words.push(ch);
                    j += ch.len_utf8();
                }
            }
            flush(&mut high, &mut words);
            out.push_str(&base::pyjson::dumps(&Value::Str(words), &Style { ensure_ascii: false, ..Style::COMPACT }));
            i = j + 1;
        } else if src[i..].starts_with("//") {
            i = src[i..].find('\n').map_or(n, |k| i + k);
        } else if src[i..].starts_with("/*") {
            i = src[i..].find("*/").map_or(n, |k| i + k + 2);
        } else if is_alpha(c) || c == '_' || c == '$' {
            let mut j = i;
            for ch in src[i..].chars() {
                if is_alnum(ch) || ch == '_' || ch == '$' {
                    j += ch.len_utf8();
                } else {
                    break;
                }
            }
            let word = &src[i..j];
            let after = src[j..].trim_start_matches(is_space);
            if after.starts_with(':') {
                out.push('"');
                out.push_str(word);
                out.push('"');
            } else {
                out.push_str(word);
            }
            i = j;
        } else {
            out.push(c);
            i += c.len_utf8();
        }
    }
    TRAILING_COMMA.replace_all(&out, "$1").into_owned()
}

/// A string's quote as a byte (the three quotes are ASCII).
fn as_byte(c: char) -> u8 {
    c as u8
}

/// The text after the first match of `start` (a pattern that starts with a word, \b before it) up to `end`, or None.
fn after<'t>(text: &'t str, start: &Regex, end: char) -> Option<&'t str> {
    let m = captures_at_word(start, text, 0)?.get(0)?;
    text[m.end()..].find(end).map(|k| &text[m.end()..m.end() + k])
}

// ---------------------------------------------------------------- the page and its config

/// The page's <name …> tags (re.IGNORECASE; each read up to the next "<" or ">", in one scan).
fn tags<'h>(html: &'h str, opener: &Regex) -> Vec<&'h str> {
    let mut out = Vec::new();
    let mut at = 0;
    while let Some(m) = opener.find_at(html, at) {
        let end = m.end();
        if html[end..].chars().next().is_some_and(is_word) {
            at = m.start() + 1;
            continue;
        }
        match html[end..].find(['<', '>']) {
            Some(k) if html.as_bytes()[end + k] == b'>' => {
                out.push(&html[m.start()..=end + k]);
                at = end + k + 1;
            }
            _ => at = m.start() + 1,
        }
    }
    out
}

fn script_tags(html: &str) -> Vec<&str> {
    static OPENER: LazyLock<Regex> = LazyLock::new(|| re(&format!("<{}", ci("script"))));
    tags(html, &OPENER)
}

fn meta_tags(html: &str) -> Vec<&str> {
    static OPENER: LazyLock<Regex> = LazyLock::new(|| re(&format!("<{}", ci("meta"))));
    tags(html, &OPENER)
}

/// A page's HTML and its address in the end, also after a <meta http-equiv="refresh"> (3 at most: DHRME's
/// headphones page moved to its own domain that way). A page that names a config*.js script is the graph's.
fn fetch_page(net: &Net, page_url: &str) -> Result<(String, String), ListError> {
    static CONFIG_SCRIPT: LazyLock<Regex> = LazyLock::new(|| re(r#"src=["'][^"']*config[^/"']*\.js"#));
    static REFRESH: LazyLock<Regex> = LazyLock::new(|| re(&format!(r#"{}["']?{}"#, ci("http-equiv="), ci("refresh"))));
    static TO: LazyLock<Regex> =
        LazyLock::new(|| re(&format!(r#"{}["']?[{S}]*\d*[{S}]*;?[{S}]*{}([^"'>{S}]+)"#, ci("content="), ci("url="))));
    let page = net.get(page_url, &Limits::default())?;
    let (mut html, mut fin) = (page.text, page.url);
    for _ in 0..3 {
        if script_tags(&html).iter().any(|t| CONFIG_SCRIPT.is_match(t)) {
            break;
        }
        let metas: Vec<&str> = meta_tags(&html).into_iter().filter(|m| REFRESH.is_match(m)).collect();
        let to = metas.first().and_then(|m| TO.captures(m)).and_then(|c| c.get(1)).map(|g| g.as_str().to_owned());
        let Some(to) = to else { break };
        let next = url::join(&fin, &to).map_err(ListError::sentence)?;
        let page = net.get(&next, &Limits::default())?;
        (html, fin) = (page.text, page.url);
    }
    Ok((html, fin))
}

/// The first quoted value of `name = "…"` (\b before the name) in a config.
fn quoted_after(cfg: &str, pattern: &Regex) -> Option<String> {
    captures_at_word(pattern, cfg, 0).and_then(|c| c.get(1)).map(|g| g.as_str().to_owned())
}

/// A graph site's settings (databases.py's _squig_config): its data folder ("base"), its phone book's address, its
/// numbered samples, its channels and its target groups; a modernGraphTool site's also its targets' folder
/// ("targets_base"). Err "no squig.link graph found on that page" when the page names no config*.js script.
pub fn graph_config(net: &Net, page_url: &str) -> Result<Value, ListError> {
    static SRC: LazyLock<Regex> = LazyLock::new(|| re(r#"src=["']([^"']+)["']"#));
    static CONFIG_JS: LazyLock<Regex> = LazyLock::new(|| re(r"config[^/]*\.js"));
    static CONFIG_OBJECT: LazyLock<Regex> = LazyLock::new(|| re(&format!(r"CONFIG[{S}]*=[{S}]*\{{")));
    static DIR_SET: LazyLock<Regex> = LazyLock::new(|| re(&format!(r"DIR[{S}]*=")));
    static DIR: LazyLock<Regex> = LazyLock::new(|| re(&format!(r#"DIR[{S}]*=[{S}]*["']([^"']*)["']"#)));
    static BOOK: LazyLock<Regex> = LazyLock::new(|| re(&format!(r#"PHONE_BOOK[{S}]*=[{S}]*["']([^"']*)["']"#)));
    static SAMPLES: LazyLock<Regex> = LazyLock::new(|| re(&format!(r"num_samples[{S}]*=[{S}]*(\d{{1,30}})")));
    static CHANNELS: LazyLock<Regex> = LazyLock::new(|| re(&format!(r"default_channels[{S}]*=[{S}]*\[")));
    static TARGETS: LazyLock<Regex> = LazyLock::new(|| re(&format!(r"targets[{S}]*=[{S}]*\[")));
    static QUOTED: LazyLock<Regex> = LazyLock::new(|| re(r#"["']([^"']+)["']"#));
    let (html, fin) = fetch_page(net, page_url)?;
    let scripts: Vec<String> = script_tags(&html)
        .iter()
        .filter_map(|t| SRC.captures(t).and_then(|c| c.get(1)).map(|g| g.as_str().to_owned()))
        .collect();
    let Some(cfg_script) = scripts.iter().find(|s| CONFIG_JS.is_match(s)) else {
        return Err(ListError::sentence("no squig.link graph found on that page"));
    };
    let cfg_url = url::join(&fin, cfg_script).map_err(ListError::sentence)?;
    let cfg = strip_comments(&net.get(&cfg_url, &Limits::default())?.text);
    if captures_at_word(&CONFIG_OBJECT, &cfg, 0).is_some() && captures_at_word(&DIR_SET, &cfg, 0).is_none() {
        return modern_config(&cfg, &fin);
    }
    let dir = quoted_after(&cfg, &DIR).filter(|d| !d.is_empty()).unwrap_or_else(|| "data/".to_owned());
    let book = quoted_after(&cfg, &BOOK);
    let samples = quoted_after(&cfg, &SAMPLES);
    let channels_text = after(&cfg, &CHANNELS, ']');
    let base = url::join(&fin, &dir).map_err(ListError::sentence)?;
    let mut targets = Value::List(Vec::new());
    if let Some(m) = captures_at_word(&TARGETS, &cfg, 0).and_then(|c| c.get(0)) {
        // (the first "targets = [" read to its matching bracket in one scan)
        if let Ok(block) = bracketed(&cfg, m.end() - 1) {
            targets = json_loads(&js_literal_to_json(block)).unwrap_or(Value::List(Vec::new()));
        }
    }
    let mut channels: Vec<Value> = match channels_text {
        Some(ch) if !ch.is_empty() => QUOTED
            .captures_iter(ch)
            .filter_map(|c| c.get(1))
            .take(MAX_CHANNELS)
            .map(|g| Value::from(g.as_str()))
            .collect(),
        _ => vec![Value::from("L"), Value::from("R")],
    };
    if channels.is_empty() {
        channels = vec![Value::from("L"), Value::from("R")];
    }
    let phone_book = match book.filter(|b| !b.is_empty()) {
        Some(b) => url::join(&fin, &b).map_err(ListError::sentence)?,
        None => format!("{base}phone_book.json"),
    };
    let samples = samples.map_or(0, |s| digits_value(&s).min(MAX_SAMPLES as u128) as i64);
    Ok(dict(vec![
        ("base", Value::Str(base)),
        ("phone_book", Value::Str(phone_book)),
        ("samples", Value::Int(samples)),
        ("channels", Value::List(channels)),
        ("targets", clean_targets(&targets)),
    ]))
}

/// modernGraphTool's settings (a newer graph tool): `const CONFIG = {PATH: {PHONE_MEASUREMENT, TARGET_MEASUREMENT,
/// PHONE_BOOK}, TARGET_MANIFEST: [...] or {default: [...]}}`; measurements "<file> L.txt" in their own folder,
/// targets "<name> Target.txt" in theirs.
fn modern_config(cfg: &str, fin: &str) -> Result<Value, ListError> {
    static MANIFEST: LazyLock<Regex> = LazyLock::new(|| re(&format!(r"TARGET_MANIFEST[{S}]*:[{S}]*([\[{{])")));
    static DEFAULT: LazyLock<Regex> = LazyLock::new(|| re(&format!(r"default[{S}]*:[{S}]*\[")));
    let val = |key: &str, default: &str| {
        let pattern = re(&format!(r#"{key}[{S}]*:[{S}]*["']([^"']*)["']"#));
        quoted_after(cfg, &pattern).unwrap_or_else(|| default.to_owned())
    };
    let folder = |key: &str, default: &str| url::join(fin, &format!("{}/", val(key, default).trim_end_matches('/')));
    let mut targets = Value::List(Vec::new());
    if let Some(open) = captures_at_word(&MANIFEST, cfg, 0).and_then(|c| c.get(1)) {
        let read = || -> Result<Value, ListError> {
            let mut block = bracketed(cfg, open.start())?;
            if block.starts_with('{') {
                block = match captures_at_word(&DEFAULT, block, 0).and_then(|c| c.get(0)) {
                    Some(d) => bracketed(block, d.end() - 1)?,
                    None => "[]",
                };
            }
            json_loads(&js_literal_to_json(block))
        };
        targets = read().unwrap_or(Value::List(Vec::new()));
    }
    let base = folder("PHONE_MEASUREMENT", "./data/phones").map_err(ListError::sentence)?;
    let targets_base = folder("TARGET_MEASUREMENT", "./data/target").map_err(ListError::sentence)?;
    let phone_book = url::join(fin, &val("PHONE_BOOK", "./data/phone_book.json")).map_err(ListError::sentence)?;
    Ok(dict(vec![
        ("base", Value::Str(base)),
        ("targets_base", Value::Str(targets_base)),
        ("phone_book", Value::Str(phone_book)),
        ("samples", Value::Int(0)),
        ("channels", Value::List(vec![Value::from("L"), Value::from("R")])),
        ("targets", clean_targets(&targets)),
    ]))
}

/// A config's target groups as [{"type": words, "files": [names]}]: the rest of a site's text, nested or of other
/// types, left out (16,000 levels of nesting there made every saving of the lists fail).
pub fn clean_targets(raw: &Value) -> Value {
    let mut out = Vec::new();
    for g in raw.as_list().into_iter().flatten() {
        let Value::Dict(g) = g else { continue };
        let files: Vec<Value> = match g.get("files") {
            Some(Value::List(f)) => f.iter().filter(|x| matches!(x, Value::Str(_))).cloned().collect(),
            _ => Vec::new(),
        };
        let kind = text(g.get("type")).filter(|t| !t.is_empty()).unwrap_or("target");
        out.push(dict(vec![("type", Value::from(kind)), ("files", Value::List(files))]));
    }
    Value::List(out)
}

// ---------------------------------------------------------------- the phone book

/// `(a or []) + (b or [])` and the items of it, as Python adds two values (lists join; texts join into characters,
/// none an object; anything else is Python's TypeError).
fn added_items(a: Option<&Value>, b: Option<&Value>) -> Result<Vec<Value>, ListError> {
    let empty = Value::List(Vec::new());
    let a = a.filter(|v| truthy(v)).unwrap_or(&empty);
    let b = b.filter(|v| truthy(v)).unwrap_or(&empty);
    let number = |v: &Value| matches!(v, Value::Int(_) | Value::BigInt(_) | Value::Bool(_) | Value::Float(_));
    match (a, b) {
        (Value::List(x), Value::List(y)) => Ok(x.iter().chain(y).cloned().collect()),
        (Value::Str(_), Value::Str(_)) => Ok(Vec::new()),
        (Value::List(_), other) => Err(ListError::code(
            "TypeError",
            &format!("can only concatenate list (not \"{}\") to list", type_name(other)),
        )),
        (Value::Str(_), other) => Err(ListError::code(
            "TypeError",
            &format!("can only concatenate str (not \"{}\") to str", type_name(other)),
        )),
        (x, y) if number(x) && number(y) => {
            let sum = if matches!(x, Value::Float(_)) || matches!(y, Value::Float(_)) { "float" } else { "int" };
            Err(ListError::code("TypeError", &format!("'{sum}' object is not iterable")))
        }
        (x, y) => Err(ListError::code(
            "TypeError",
            &format!("unsupported operand type(s) for +: '{}' and '{}'", type_name(x), type_name(y)),
        )),
    }
}

/// [(name shown, ref)] for one phone-book entry. ref: {"file"} ("<file> L.txt"…), with "samples": n when the entry
/// has its own numbered samples ("<file> L1.txt"…), or {"file", "files"} for a set of files averaged together
/// (modernGraphTool's seating positions, "hptfs"). Read as squig.link's own page reads them: a name given as a
/// list, "sufix" or "Sufix" for "suffix".
pub fn phone_variants(p: &Value) -> Result<Vec<(String, Value)>, ListError> {
    let p = match p {
        Value::Str(s) => return Ok(vec![(s.clone(), dict(vec![("file", Value::Str(s.clone()))]))]),
        Value::Dict(d) => d.clone(),
        _ => return Ok(Vec::new()),
    };
    let mut p = p;
    if let Some(Value::List(names)) = p.get("name") {
        let first = names.first().map(py_str).unwrap_or_default();
        p.insert("name".to_owned(), Value::Str(first));
    }
    let name = p.get("name").filter(|v| truthy(v)).map(py_str).unwrap_or_default();
    p.insert("name".to_owned(), Value::Str(name.clone()));
    for k in ["sufix", "Sufix", "Suffix"] {
        if let Some(v) = p.get(k).cloned()
            && !p.contains_key("suffix")
        {
            p.insert("suffix".to_owned(), v);
        }
    }
    if let Some(Value::Str(s)) = p.get("suffix") {
        let one = Value::List(vec![Value::Str(s.clone())]);
        p.insert("suffix".to_owned(), one);
    }
    // (Python's True counts as the number 1, and a whole number of any size is capped)
    let n = match p.get("samples") {
        Some(Value::Int(i)) if *i > 0 => Value::Int((*i).min(MAX_SAMPLES)),
        Some(Value::BigInt(t)) if !t.starts_with('-') => Value::Int(MAX_SAMPLES),
        Some(Value::Bool(true)) => Value::Bool(true),
        _ => Value::Int(0),
    };
    let ref_of = |f: Value| {
        let mut r = vec![("file", f)];
        if truthy(&n) {
            r.push(("samples", n.clone()));
        }
        dict(r)
    };
    let extra: Vec<Dict> = added_items(p.get("hptfs"), p.get("variants"))?
        .into_iter()
        .filter_map(|e| if let Value::Dict(d) = e { Some(d) } else { None })
        .collect();
    let file = match p.get("file") {
        Some(f) if truthy(f) => Some(f.clone()),
        _ if !extra.is_empty() => None,
        _ => Some(Value::Str(name.clone())),
    };
    let mut out: Vec<(String, Value)> = match file {
        Some(Value::Str(f)) => vec![(if name.is_empty() { f.clone() } else { name.clone() }, ref_of(Value::Str(f)))],
        Some(Value::List(files)) => {
            let files: Vec<String> = files.iter().map(py_str).collect();
            let names: Vec<String> = if let Some(suffix) = p.get("suffix").filter(|v| truthy(v)) {
                let parts: Vec<Value> = match suffix {
                    Value::List(l) => l.clone(),
                    Value::Dict(d) => d.keys().map(|k| Value::Str(k.clone())).collect(),
                    other => {
                        return Err(ListError::code(
                            "TypeError",
                            &format!("'{}' object is not iterable", type_name(other)),
                        ));
                    }
                };
                parts
                    .iter()
                    .map(|s| match s {
                        s if !truthy(s) => Ok(name.clone()),
                        Value::Str(s) => Ok(format!("{name} {s}")),
                        other => Err(ListError::code(
                            "TypeError",
                            &format!("can only concatenate str (not \"{}\") to str", type_name(other)),
                        )),
                    })
                    .collect::<Result<_, _>>()?
            } else if let Some(prefix) = p.get("prefix").filter(|v| truthy(v)) {
                let Value::Str(prefix) = prefix else {
                    return Err(ListError::code(
                        "TypeError",
                        &format!("decoding to str: need a bytes-like object, {} found", type_name(prefix)),
                    ));
                };
                files
                    .iter()
                    .map(|x| {
                        let rest = after_prefix(x, prefix).unwrap_or(x);
                        if rest.is_empty() { name.clone() } else { format!("{name} {rest}") }
                    })
                    .collect()
            } else {
                files.clone()
            };
            names.into_iter().zip(files).map(|(nm, x)| (nm, ref_of(Value::Str(x)))).collect()
        }
        _ => Vec::new(),
    };
    for e in &extra {
        let samples = match e.get("samples") {
            Some(Value::Dict(d)) => d.clone(),
            other => [("count".to_owned(), other.cloned().unwrap_or(Value::Null))].into_iter().collect(),
        };
        let files = e.get("files").filter(|v| truthy(v)).or_else(|| samples.get("files"));
        let suffix = e.get("suffix").filter(|v| truthy(v)).map(py_str).unwrap_or_default();
        let shown = base::words::strip(&format!("{name} {suffix}")).to_owned();
        let r = match files {
            Some(Value::List(fs)) if !fs.is_empty() && !e.get("file").is_some_and(truthy) => dict(vec![
                ("file", Value::Str(py_str(&fs[0]))),
                ("files", Value::List(fs.iter().take(MAX_SAMPLES as usize).map(|x| Value::Str(py_str(x))).collect())),
            ]),
            _ => {
                let f = e.get("file").filter(|v| truthy(v)).map_or_else(|| name.clone(), py_str);
                let mut r = vec![("file", Value::Str(f))];
                match samples.get("count") {
                    Some(Value::Int(c)) if *c > 1 => r.push(("samples", Value::Int((*c).min(MAX_SAMPLES)))),
                    Some(Value::BigInt(t)) if !t.starts_with('-') => r.push(("samples", Value::Int(MAX_SAMPLES))),
                    _ => {}
                }
                dict(r)
            }
        };
        // (a variant naming a file the entry already has replaces it, as modernGraphTool does)
        match out.iter().position(|(_, o)| o.get("file") == r.get("file")) {
            Some(i) => out[i] = (shown, r),
            None => out.push((shown, r)),
        }
    }
    Ok(out)
}

/// A graph site's list (databases.py's _index_squig): its measurements from the phone book and its graph tool's
/// targets, each tagged with the database's short name; for a database marked list only, each with its link. Also
/// returns the site's settings (its config), kept with the list.
pub fn read_graph_site(net: &Net, site: &Site) -> Result<(Vec<Value>, Value), ListError> {
    let conf = graph_config(net, &site.url)?;
    let book_url = text(conf.get("phone_book")).unwrap_or("").to_owned();
    let book = json_loads(&net.get(&book_url, &Limits::default())?.text)?;
    let mut items = Vec::new();
    for b in book.as_list().into_iter().flatten() {
        let Value::Dict(b) = b else { continue };
        let brand = text(b.get("name")).unwrap_or("");
        let phones: &[Value] = match b.get("phones") {
            Some(Value::List(l)) => l,
            _ => &[],
        };
        let brand_low = base::words::lower(brand);
        for p in phones {
            for (shown, r) in phone_variants(p)? {
                let full = if base::words::lower(&shown).starts_with(&brand_low) {
                    shown
                } else {
                    base::words::strip(&format!("{brand} {shown}")).to_owned()
                };
                items.push(dict(vec![
                    ("kind", Value::from("measurement")),
                    ("name", Value::Str(full)),
                    ("sub", Value::from(brand)),
                    ("tag", Value::Str(site.short.clone())),
                    ("ref", r),
                ]));
            }
        }
    }
    // (a list-only database's too: the lists give the links when they load, from the mark)
    for group in clean_targets(conf.get("targets").unwrap_or(&Value::Null)).as_list().into_iter().flatten() {
        let kind = text(group.get("type")).unwrap_or("target");
        for t in group.get("files").and_then(Value::as_list).into_iter().flatten().filter_map(Value::as_str) {
            items.push(dict(vec![
                ("kind", Value::from("target")),
                ("name", Value::from(t)),
                ("sub", Value::from(kind)),
                ("tag", Value::Str(site.short.clone())),
                ("ref", dict(vec![("file", Value::Str(format!("{t} Target")))])),
            ]));
        }
    }
    if site.browse {
        // (kept in the saved lists too: version 1.6.1 and before read the links only from there, and without them
        // they tried the download, HTTP 403)
        for it in &mut items {
            let file = it.get("ref").and_then(|r| r.get("file")).and_then(Value::as_str).map(str::to_owned);
            let link = entry_link(&site.url, file.as_deref(), Some(&conf));
            if let Value::Dict(d) = it {
                d.insert("link".to_owned(), Value::Str(link));
            }
        }
    }
    Ok((items, conf))
}
