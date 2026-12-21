//! List-only databases, as the lists see them (databases.py's list_only, entry_link, _site_targets, _with_links, the
//! marks and _learn_refusal): a database is list only when the app's own table marks it (the three Hangout.Audio
//! ones: they refuse other programs), or when its server refused every address of an entry with HTTP 401 or 403 less
//! than 7 days ago (cache\list_only.json; a mark dated after now isn't valid: the clock set back). AutoEq never is.
//! Its entries, and its graph tool's targets, are listed with the link that opens each on its website; Use traces a
//! picture of the graph. The marks are read from the file at the first use and kept in memory; each write reads the
//! file again first, so a mark another process (download_all.py) kept meanwhile isn't lost.

use std::collections::HashSet;

use base::files;
use base::pyjson::{Dict, Value};
use net::url;

use crate::lists::{Entry, Lists, assign_ids, lock};
use crate::lists_cache::{entry_base, number};
use crate::lists_py::truthy;
use crate::lists_read::clean_targets;
use crate::lists_sites::{Site, norm_url};

/// Days a refusal keeps a database list only; after that the lists load without it and the next Use tries again.
pub const RETRY_AFTER_DAYS: f64 = 7.0;

/// The marks in memory: read from the file once, then kept with each write.
#[derive(Default)]
pub(crate) struct Marks {
    read: bool,
    /// {database address (norm_url): the time of its refusal}, each time as the file has it.
    sites: Dict,
}

/// The address that opens an entry of a list-only database on its website. The graph tool opens a curve from its
/// share link: its file name with "_" for each space (a target's file is "<name> Target"), as squig.link's database
/// explorer makes it (seen working on graph.hangout.audio by the owner, 2026-11-12; not tried on other websites). For
/// modernGraphTool (its config has a folder of its own for targets) the app knows no such link: the database's page,
/// where you select the entry. A file name with a comma gets the page too (the graph tool divides a share link's names
/// at each comma: from memory, not verified). An address that has a query already gets "&share=", not a second "?".
pub fn entry_link(site_url: &str, file: Option<&str>, conf: Option<&Value>) -> String {
    let modern = conf.and_then(|c| c.get("targets_base")).is_some_and(truthy);
    match file {
        Some(f) if !f.is_empty() && !f.contains(',') && !modern => {
            format!(
                "{site_url}{}share={}",
                if site_url.contains('?') { "&" } else { "?" },
                url::quote(&f.replace(' ', "_"))
            )
        }
        _ => site_url.to_owned(),
    }
}

/// The targets of a list-only database's graph tool (its config) that its list doesn't have as entries yet (an older
/// list can leave them out), as entries with their links.
pub(crate) fn site_targets(site: &Site, entries: &[Entry], conf: Option<&Value>) -> Vec<Entry> {
    let targets = clean_targets(conf.and_then(|c| c.get("targets")).unwrap_or(&Value::Null));
    // (a set, as 1.7.17's: each target looked for among all those listed before it took 7 s for 80,000 targets, while
    // the lists were held)
    let mut have: HashSet<&str> = entries.iter().filter(|e| e.kind == "target").map(|e| e.name.as_str()).collect();
    let mut out = Vec::new();
    for group in targets.as_list().into_iter().flatten() {
        let kind = group.get("type").and_then(Value::as_str).unwrap_or("target");
        for t in group.get("files").and_then(Value::as_list).into_iter().flatten().filter_map(Value::as_str) {
            if !have.insert(t) {
                continue;
            }
            let mut item = Dict::new();
            item.insert("kind".to_owned(), Value::from("target"));
            item.insert("name".to_owned(), Value::from(t));
            item.insert("sub".to_owned(), Value::from(kind));
            item.insert("tag".to_owned(), Value::from(site.short.as_str()));
            let mut reference = Dict::new();
            reference.insert("file".to_owned(), Value::Str(format!("{t} Target")));
            item.insert("ref".to_owned(), Value::Dict(reference));
            item.insert("h".to_owned(), Value::Str(entry_base(&site.url, &Value::Dict(item.clone()))));
            let mut e = Entry::of_item(&item, site);
            e.link = Some(entry_link(&site.url, e.file(), conf));
            out.push(e);
        }
    }
    out
}

/// The marks of the file: {address: time}, the times numbers (anything else in the file left out).
fn read_marks(path: &std::path::Path) -> Dict {
    let Some(Value::Dict(top)) = files::read_json(path) else { return Dict::new() };
    let Some(Value::Dict(sites)) = top.get("sites") else { return Dict::new() };
    sites.iter().filter(|(_, v)| number(v).is_some()).map(|(k, v)| (k.clone(), v.clone())).collect()
}

impl Lists {
    /// {database address (norm_url): the time of its refusal} of the databases that refused a download.
    pub fn refusals(&self) -> Dict {
        let mut marks = lock(&self.marks);
        if !marks.read {
            marks.sites = read_marks(&self.files.marks);
            marks.read = true;
        }
        marks.sites.clone()
    }

    /// The refusals read again from the file into memory, and returned.
    pub fn load_refusals(&self) -> Dict {
        let mut marks = lock(&self.marks);
        marks.sites = read_marks(&self.files.marks);
        marks.read = true;
        marks.sites.clone()
    }

    /// Whether the app can't download this database's entries: the app's table marks it, or it refused a download
    /// less than 7 days ago. Never AutoEq.
    pub fn list_only(&self, site: &Site) -> bool {
        self.list_only_by(site, &self.refusals(), self.now())
    }

    pub(crate) fn list_only_by(&self, site: &Site, refusals: &Dict, now: f64) -> bool {
        if site.autoeq {
            return false;
        }
        if site.browse {
            return true;
        }
        refusals
            .get(&norm_url(&site.url))
            .and_then(number)
            .is_some_and(|at| 0.0 <= now - at && now - at < RETRY_AFTER_DAYS * 24.0 * 3600.0)
    }

    /// A database's refusal kept (with this time) or taken away, in the file and in memory. The file is read again
    /// first: a mark kept meanwhile by another process stays (a mark in both: the later time). A file that can't be
    /// written isn't kept: the app knows the mark until it closes, and the next start tries the download again.
    pub fn keep_refusal(&self, site_url: &str, on: bool) {
        let _one_at_a_time = lock(&self.lists_lock);
        self.keep_refusal_locked(site_url, on);
    }

    fn keep_refusal_locked(&self, site_url: &str, on: bool) {
        let mut marks = lock(&self.marks);
        let mut d = if marks.read { marks.sites.clone() } else { Dict::new() };
        let in_file = read_marks(&self.files.marks);
        for (k, v) in &in_file {
            let kept = match d.get(k) {
                Some(mine) if number(mine).zip(number(v)).is_some_and(|(m, f)| m > f) => mine.clone(),
                _ => v.clone(),
            };
            d.insert(k.clone(), kept);
        }
        marks.read = true;
        let key = norm_url(site_url);
        if on {
            d.insert(key, Value::Float(self.now()));
        } else if d.shift_remove(&key).is_none() {
            marks.sites = d;
            return;
        }
        marks.sites = d.clone();
        let mut file = Dict::new();
        file.insert("sites".to_owned(), Value::Dict(d));
        let _ = files::write_json(&self.files.marks, &Value::Dict(file), None);
    }

    /// A database refused a download (a download saw HTTP 401 or 403 for each address of an entry): kept, and its
    /// entries in the lists of this moment get their links, its graph tool's targets added (Find… and Other
    /// measurements show them at once; the next lists make them from the mark).
    pub fn learn_refusal(&self, site_url: &str) {
        let one_at_a_time = lock(&self.lists_lock);
        self.keep_refusal_locked(site_url, true);
        let (now_items, sites) = {
            let st = lock(&self.state);
            let sites: Vec<_> = st
                .sites
                .iter()
                .map(|s| {
                    let mut s = s.clone();
                    if s.url == site_url {
                        s.list_only = true;
                    }
                    s
                })
                .collect();
            (st.items.clone(), sites)
        };
        let mine: Vec<Entry> = now_items.iter().filter(|e| e.site_url == site_url).cloned().collect();
        let known = self.find_site(site_url);
        // (its name and tag as its entries have them: a database the app doesn't know by its address has none)
        let mut site = known.clone().unwrap_or_else(|| Site::new(site_url, "", site_url));
        site.url = site_url.to_owned();
        site.name = match (mine.first(), &known) {
            (Some(e), _) => e.site.clone(),
            (None, Some(k)) => k.name.clone(),
            (None, None) => site_url.to_owned(),
        };
        site.short = match (&known, mine.first()) {
            (Some(k), _) if !k.short.is_empty() => k.short.clone(),
            (_, Some(e)) => e.tag.clone(),
            _ => site_url.to_owned(),
        };
        let conf = self.conf(site_url);
        let made = self.with_links(&site, &mine, conf.as_ref());
        let mut in_turn = made.iter().take(mine.len()).cloned();
        let mut entries: Vec<Entry> = now_items
            .iter()
            .map(|e| if e.site_url == site_url { in_turn.next().unwrap_or_else(|| e.clone()) } else { e.clone() })
            .collect();
        entries.extend(made.into_iter().skip(mine.len()));
        assign_ids(&mut entries);
        self.set_items(entries);
        lock(&self.state).sites = sites;
        drop(one_at_a_time);
        self.tell();
    }

    /// A database's entries for the lists: each with its link when the database is list only (and its targets from
    /// the config), else with none.
    pub(crate) fn with_links(&self, site: &Site, entries: &[Entry], conf: Option<&Value>) -> Vec<Entry> {
        let lo = self.list_only(site);
        let mut out: Vec<Entry> = entries
            .iter()
            .map(|e| {
                let mut e = e.clone();
                e.link = lo.then(|| entry_link(&site.url, e.file(), conf));
                e
            })
            .collect();
        if lo {
            let more = site_targets(site, &out, conf);
            out.extend(more);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn many_targets_are_matched_in_one_pass() {
        let mut c = testkit::checks();
        // (a list-only database's graph tool names 100,000 targets, and its list has all but 10 of them: each looked
        // for among all those listed before it took seconds, while the lists were held)
        let n = 100_000;
        let site = Site { browse: true, ..Site::new("List only", "LO", "https://lo.test/") };
        let mut group = Dict::new();
        group.insert("type".to_owned(), Value::from("T"));
        group.insert("files".to_owned(), Value::List((0..n).map(|i| Value::Str(format!("t{i}"))).collect()));
        let mut conf = Dict::new();
        conf.insert("targets".to_owned(), Value::List(vec![Value::Dict(group)]));
        let listed: Vec<Entry> = (0..n)
            .filter(|i| i % 10_000 != 0)
            .map(|i| Entry {
                id: String::new(),
                h: String::new(),
                kind: "target".to_owned(),
                name: format!("t{i}"),
                sub: "T".to_owned(),
                tag: "LO".to_owned(),
                reference: None,
                link: None,
                site: site.name.clone(),
                site_url: site.url.clone(),
                dup: false,
                form: None,
            })
            .collect();
        let started = std::time::Instant::now();
        let more = site_targets(&site, &listed, Some(&Value::Dict(conf)));
        let took = started.elapsed();
        let names: Vec<&str> = more.iter().map(|e| e.name.as_str()).collect();
        let want: Vec<String> = (0..10).map(|k| format!("t{}", k * 10_000)).collect();
        c.check(
            "lists: the targets a list-only database's list lacks are found among 100,000 in under 1 s (more on a busy \
             PC), each with its link",
            names == want
                && more
                    .iter()
                    .all(|e| e.link.as_deref() == Some(&*format!("https://lo.test/?share={}_Target", e.name)))
                && took < testkit::seconds(1.0),
            &(names, took),
        );
    }
}
