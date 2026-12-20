//! squig.link's list of databases (https://squig.link/squigsites.json, the list behind its "More squiglinks" menu),
//! kept in cache\squigsites.json for 3 days: Sources' "Add a database" offers it, and every database in it that the
//! app doesn't know by name is in the lists too (`Lists::all_sites`). Only web addresses are kept: the list is
//! another site's, and its addresses become links and downloads.

use base::pyjson::{Dict, Value};
use serde::Serialize;
use ts_rs::TS;

use crate::lists_py::{text, truthy};

/// The list's address.
pub const DIRECTORY_URL: &str = "https://squig.link/squigsites.json";
/// Seconds before squig.link's list is asked for again after a try that failed (offline is no failed try).
pub const RETRY_AFTER: f64 = 600.0;

/// One database of squig.link's list, as Sources' "Add a database" lists it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
pub struct DirectoryItem {
    pub name: String,
    /// squig.link's word for what it measures: "IEMs", "5128", "Headphones", "Earbuds" (or another).
    #[serde(rename = "type")]
    pub kind: String,
    /// Its group in Sources: "iem", "5128", "hp", "earbuds", else "added".
    pub group: String,
    pub url: String,
}

/// Sources' group of squig.link's kinds.
fn type_group(kind: &str) -> &'static str {
    match kind {
        "IEMs" => "iem",
        "5128" => "5128",
        "Headphones" => "hp",
        "Earbuds" => "earbuds",
        _ => "added",
    }
}

/// The entries whose address is a web page (http or https), the others left out.
pub(crate) fn web_only(items: &[Value]) -> Vec<&Dict> {
    items
        .iter()
        .filter_map(Value::as_dict)
        .filter(|d| {
            let url = d.get("url").map(crate::lists_py::py_str).unwrap_or_default();
            let low = base::words::lower(&url);
            low.starts_with("http://") || low.starts_with("https://")
        })
        .collect()
}

/// An entry of the saved list as a DirectoryItem (an entry missing a part is left out; one of another type is read
/// as Python's str() of it).
pub(crate) fn item_of(d: &Dict) -> Option<DirectoryItem> {
    let part = |k: &str| d.get(k).map(crate::lists_py::py_str);
    Some(DirectoryItem { name: part("name")?, kind: part("type")?, group: part("group")?, url: part("url")? })
}

/// squig.link's answer read: each of its databases (a site with several databases gives one entry each, named
/// with its kind), its address made from the site's kind of address ("root", "subdomain", "altDomain", or a lab's
/// folder). An entry with a part missing or of another type is left out, not the whole list.
pub(crate) fn read_answer(sites: &[Value]) -> Vec<DirectoryItem> {
    let mut items = Vec::new();
    for s in sites {
        let Value::Dict(s) = s else { continue };
        let dbs_value = s.get("dbs").filter(|v| truthy(v));
        if dbs_value.is_some_and(|v| !matches!(v, Value::List(_))) {
            continue;
        }
        let kind = s.get("urlType").filter(|v| !v.is_null());
        let user = text(s.get("username")).unwrap_or("");
        let named = |k: &str| kind.is_some_and(|v| v.as_str() == Some(k));
        let subdomain_or_none = kind.is_none() || named("subdomain");
        let known = named("root") || named("altDomain") || named("subdomain");
        if (subdomain_or_none || !known) && user.is_empty() {
            continue;
        }
        let base = if named("root") {
            "https://squig.link".to_owned()
        } else if named("altDomain") {
            text(s.get("altDomain")).unwrap_or("").to_owned()
        } else if named("subdomain") {
            format!("https://{user}.squig.link")
        } else {
            format!("https://squig.link/lab/{user}")
        };
        let dbs: Vec<&Dict> = dbs_value
            .and_then(Value::as_list)
            .map(|l| l.iter().filter_map(Value::as_dict).collect())
            .unwrap_or_default();
        for d in &dbs {
            let kind_db = text(d.get("type")).unwrap_or("").to_owned();
            let site_name = match text(s.get("name")) {
                Some(n) if !n.is_empty() => n,
                _ if !user.is_empty() => user,
                _ => "?",
            };
            let name = if dbs.len() > 1 { format!("{site_name} ({kind_db})") } else { site_name.to_owned() };
            let folder = match text(d.get("folder")) {
                Some(f) if !f.is_empty() => f,
                Some(_) => "/",
                None => "/",
            };
            items.push(DirectoryItem {
                name,
                group: type_group(&kind_db).to_owned(),
                kind: kind_db,
                url: format!("{}{folder}", base.trim_end_matches('/')),
            });
        }
    }
    items
        .into_iter()
        .filter(|d| {
            let low = base::words::lower(&d.url);
            low.starts_with("http://") || low.starts_with("https://")
        })
        .collect()
}

/// The saved list's form: {"time", "items": [{name, type, group, url}]}.
pub(crate) fn saved_form(time: f64, items: &[DirectoryItem]) -> Value {
    let rows: Vec<Value> = items
        .iter()
        .map(|d| {
            let mut row = Dict::new();
            row.insert("name".to_owned(), Value::from(d.name.as_str()));
            row.insert("type".to_owned(), Value::from(d.kind.as_str()));
            row.insert("group".to_owned(), Value::from(d.group.as_str()));
            row.insert("url".to_owned(), Value::from(d.url.as_str()));
            Value::Dict(row)
        })
        .collect();
    let mut out = Dict::new();
    out.insert("time".to_owned(), Value::Float(time));
    out.insert("items".to_owned(), Value::List(rows));
    Value::Dict(out)
}

impl crate::lists::Lists {
    /// squig.link's list as last saved, never fetched: for lookups the window may wait on (fetching, up to 20 s, is
    /// left to the lists' refresh).
    pub fn saved_directory(&self) -> Vec<DirectoryItem> {
        match base::files::read_json(&self.files.directory) {
            Some(Value::Dict(c)) => match c.get("items") {
                Some(Value::List(items)) => web_only(items).into_iter().filter_map(item_of).collect(),
                _ => Vec::new(),
            },
            _ => Vec::new(),
        }
    }

    /// squig.link's list of databases, kept 3 days (`refresh`: fetched now). After a try that failed it isn't asked
    /// for again for 10 minutes (each try waits up to 20 s); offline the saved one is used, and going online asks
    /// again at once.
    pub fn directory(&self, refresh: bool) -> Vec<DirectoryItem> {
        let saved = match base::files::read_json(&self.files.directory) {
            Some(Value::Dict(c)) if c.contains_key("items") && c.contains_key("time") => Some(c),
            _ => None,
        };
        let saved_items = |c: &Option<Dict>| -> Vec<DirectoryItem> {
            match c.as_ref().and_then(|c| c.get("items")) {
                Some(Value::List(items)) => web_only(items).into_iter().filter_map(item_of).collect(),
                _ => Vec::new(),
            }
        };
        let now = self.now();
        // (a saved time that is no number: the saved list counts as old)
        let age = saved.as_ref().and_then(|c| c.get("time")).and_then(crate::lists_cache::number).map(|t| now - t);
        if !refresh && age.is_some_and(|a| a < crate::lists::MAX_AGE) {
            return saved_items(&saved);
        }
        let failed_at = *crate::lists::lock(&self.directory_failed);
        if !refresh && now - failed_at < RETRY_AFTER {
            return saved_items(&saved);
        }
        let answer = match self.net.get(DIRECTORY_URL, &net::Limits::default()) {
            Err(e) if e.kind == net::Kind::Offline => return saved_items(&saved),
            Err(_) => None,
            Ok(page) => crate::lists_py::json_loads(&page.text).ok(),
        };
        let Some(Value::List(sites)) = answer else {
            *crate::lists::lock(&self.directory_failed) = now;
            return saved_items(&saved);
        };
        let items = read_answer(&sites);
        // (a list that can't be saved is simply not kept)
        let _ = base::files::write_json(&self.files.directory, &saved_form(now, &items), None);
        items
    }
}
