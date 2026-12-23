//! Every measurement of a model (compare.py's candidates, matches, _tokens, clean_query and files_rig): the online
//! databases' entries whose names have all the query's words, then your files on this PC and in the app, each with
//! its rig as the rest of the app gives it. An entry of a database that doesn't let other programs download its
//! files is listed with its link instead.

use std::path::Path;
use std::sync::LazyLock;

use base::files;
use base::ntpath;
use base::pyjson::Dict;
use base::words::{self, SPACE_CLASS as S};
use databases::Entry;
use library::Group;
use regex::Regex;
use rigs::{EntryRef, Item, Rig, Rigs, rig_name, unit_key};
use serde::Serialize;
use store::Kind;
use store::inputs::channel;
use ts_rs::TS;

use crate::World;

/// The most measurements a search lists: your own files all, the databases' up to the rest.
pub const LIMIT: usize = 40;
/// A candidate's source when its files are in the app's Measurements folder.
pub const IN_THE_APP: &str = "in the app";
/// A candidate's source when its files are in a folder of yours.
pub const THIS_PC: &str = "this PC";

/// Where a measurement's files come from: an online database's entry, or a group of files on this PC (the app's
/// folders too).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(rename = "CmpSrc")]
pub enum Src {
    Db,
    Pc,
}

/// A measurement of the model, found but not yet loaded.
#[derive(Clone, Debug, PartialEq)]
pub struct Candidate {
    pub src: Src,
    /// The database entry's id, or This PC's group's.
    pub id: String,
    pub name: String,
    /// The entry's tag (its database's short name; AutoEq's: the measurement's source), else the database's name;
    /// or "in the app" / "this PC".
    pub source: String,
    /// The database's name, or the folder of your files.
    pub site: String,
    /// Its rig and how sure the app is of it (Rig::unknown when not known).
    pub rig: Rig,
    /// The entry's own file name when it holds words the name doesn't ("Truthear Gate wide"): one of several
    /// measurements of that name on its database; "" otherwise.
    pub variant: String,
    /// The rig map's unit key of its database (the database's own conversion), when known.
    pub unit: Option<String>,
    /// Your files' whole paths (none for a database's entry).
    pub files: Vec<String>,
}

/// An entry the app can't download, listed with the link that opens it on the website (to trace a picture of it).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[ts(rename = "CmpLink")]
pub struct Link {
    pub id: String,
    pub name: String,
    pub site: String,
    /// Its rig's name ("B&K 5128"), when known.
    pub rig: Option<String>,
    pub link: Option<String>,
}

/// re.findall(r"[a-z0-9]+", s.lower()): the text's runs of ASCII letters and digits, in lower case.
pub fn tokens(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut run = String::new();
    for c in words::lower(s).chars() {
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            run.push(c);
        } else if !run.is_empty() {
            out.push(std::mem::take(&mut run));
        }
    }
    if !run.is_empty() {
        out.push(run);
    }
    out
}

/// A query's words, made once for a search over every entry.
struct QueryWords {
    words: Vec<String>,
    joined: String,
    /// Two words or more, or one of four letters or more: its words run together may be inside a name's.
    may_run_together: bool,
}

impl QueryWords {
    fn new(query: &str) -> QueryWords {
        let words = tokens(query);
        let may_run_together = words.len() > 1 || words.first().is_some_and(|w| w.len() >= 4);
        QueryWords { joined: words.concat(), words, may_run_together }
    }

    fn all_in(&self, name_words: &[String]) -> bool {
        self.words.iter().all(|t| name_words.contains(t))
    }

    fn matches(&self, name: &str) -> bool {
        if self.words.is_empty() {
            return false;
        }
        let n = tokens(name);
        self.all_in(&n) || (self.may_run_together && n.concat().contains(&self.joined))
    }
}

/// Whether every word of the query is a word of the name; or, for a query of two words or one of four letters or
/// more, whether its words run together are inside the name's ("Blessing 2" finds "Blessing2"; "S12" alone would be
/// inside "KZ ZS12" and many more).
pub fn matches(query: &str, name: &str) -> bool {
    QueryWords::new(query).matches(name)
}

/// A "(source)" at a name's end, with brackets of its own or without ("(DHRME (IEMs))"; 1.7.17 left such a one in the
/// name, and the search found nothing but the measurement in use).
static SOURCE_END: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(&format!(r"[{S}]*\((?:[^()]|\([^()]*\))*\)[{S}]*\z")).expect("a source at the end"));
/// The number of a copy after a source ("Foo (Bar) (2)": store's `numbered`). At most two digits: "(711)" is a rig.
static COPY_END: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(&format!(r"\)[{S}]*\([0-9]{{1,2}}\)[{S}]*\z")).expect("a copy's number"));
/// A pair of brackets with none inside it.
static BRACKETS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\([^()]*\)").expect("brackets"));

/// The channel ("L" or "R") a file's name without its extension ends in, if any.
pub(crate) fn channel_of(stem: &str) -> Option<char> {
    channel(stem)?.side.chars().next().map(|first| first.to_ascii_uppercase())
}

/// A name without anything in brackets ("Buds Pro 2 (EQ_ Default)" is "Buds Pro 2").
pub(crate) fn without_brackets(name: &str) -> String {
    let mut name = name.to_owned();
    while BRACKETS.is_match(&name) {
        name = BRACKETS.replace_all(&name, " ").into_owned();
    }
    words::split_spaces(&name).collect::<Vec<_>>().join(" ")
}

/// A device's name without its channel and seating words, a copy's number or a "(source)" at its end: the model to
/// search for.
pub fn clean_query(name: &str) -> String {
    let name = COPY_END.replace(name, ")");
    let cut = SOURCE_END.replace(&name, "");
    let name = words::strip(&cut);
    match channel(name).map(|c| words::strip(c.device)) {
        Some(device) if !device.is_empty() => device.to_owned(),
        _ => name.to_owned(),
    }
}

/// The rig of your own files of a measurement (in the app or on this PC), as Make an EQ's Measurement card and
/// Find…'s rig tags give it: the one rig its files have (any not known left out), sure when each file of that rig
/// is; unknown when they have more than one. `recorded`: the record of where your files came from.
pub fn files_rig(rigs: &Rigs, g: &Group, recorded: &Dict) -> Rig {
    let folder = Path::new(&g.folder);
    let found: Vec<Rig> = g.files.iter().map(|f| rigs.file_rig(ntpath::basename(f), Some(folder), recorded)).collect();
    let mut known: Vec<&str> = Vec::new();
    for key in found.iter().filter(|r| r.found()).filter_map(|r| r.key.as_deref()) {
        if !known.contains(&key) {
            known.push(key);
        }
    }
    let [rig] = known[..] else { return Rig::unknown() };
    Rig::new(rig, found.iter().filter(|r| r.key.as_deref() == Some(rig)).all(|r| r.sure))
}

fn entry_ref(e: &Entry) -> EntryRef<'_> {
    EntryRef { kind: &e.kind, name: &e.name, sub: &e.sub, site: &e.site, site_url: &e.site_url }
}

/// An entry listed with its link (its rig's name when known).
pub(crate) fn link_of(rigs: &Rigs, e: &Entry) -> Link {
    let rig = rigs.source_rig(&Item::of_entry(&entry_ref(e)));
    Link {
        id: e.id.clone(),
        name: e.name.clone(),
        site: e.site.clone(),
        rig: rig.key.as_deref().and_then(rig_name).map(str::to_owned),
        link: e.link.clone(),
    }
}

/// Whether a token is a word of letters, 3 or more, that starts none of the name's words and that none of them starts.
fn word_of_its_own(w: &str, name_words: &[String]) -> bool {
    w.chars().all(|c| c.is_ascii_alphabetic())
        && w.len() >= 3
        && !name_words.iter().any(|n| n.starts_with(w) || w.starts_with(n.as_str()))
}

/// Every measurement whose name matches the query: the online databases' entries (whole-word matches first), then
/// your files on this PC and in the app (not the copies of database entries in the downloads folder). An entry the
/// app can't download goes into `links` instead. At most `limit`: yours all (the one in use too), the databases' up
/// to the rest.
pub fn candidates(w: &World<'_>, query: &str, limit: usize, links: &mut Vec<Link>) -> Vec<Candidate> {
    let entries = w.downloads.lists().items();
    let asked = QueryWords::new(query);
    let mut found = Vec::new();
    for e in entries.iter() {
        if e.kind != "measurement" || !asked.matches(&e.name) {
            continue;
        }
        if e.link.as_deref().is_some_and(|l| !l.is_empty()) {
            links.push(link_of(w.rigs, e));
            continue;
        }
        let item = Item::of_entry(&entry_ref(e));
        let name_words = tokens(&e.name);
        let file = e.file().unwrap_or("");
        let own = tokens(file).iter().any(|t| word_of_its_own(t, &name_words));
        found.push(Candidate {
            src: Src::Db,
            id: e.id.clone(),
            name: e.name.clone(),
            source: if e.tag.is_empty() { e.site.clone() } else { e.tag.clone() },
            site: e.site.clone(),
            rig: w.rigs.source_rig(&item),
            variant: if own { file.to_owned() } else { String::new() },
            unit: Some(unit_key(&item)),
            files: Vec::new(),
        });
    }
    // (stable: whole-word matches first, then "Blessing2" for "Blessing 2", each in the lists' order)
    found.sort_by_key(|c| !asked.all_in(&tokens(&c.name)));
    let recorded = w.rigs.sources();
    let mut yours = Vec::new();
    for g in w.pc {
        if g.kind != Kind::Measurement || !asked.matches(&g.name) {
            continue;
        }
        if files::inside(Path::new(&g.folder), w.downloads.folder()) {
            continue;
        }
        let folder = Path::new(&g.folder);
        let unit = g.files.first().and_then(|f| w.rigs.file_unit(ntpath::basename(f), Some(folder), &recorded));
        yours.push(Candidate {
            src: Src::Pc,
            id: g.id.clone(),
            name: g.name.clone(),
            source: if g.in_app { IN_THE_APP } else { THIS_PC }.to_owned(),
            site: g.folder.clone(),
            rig: files_rig(w.rigs, g, &recorded),
            variant: String::new(),
            unit,
            files: g.files.clone(),
        });
    }
    found.truncate(limit.saturating_sub(yours.len()));
    found.extend(yours);
    found
}
