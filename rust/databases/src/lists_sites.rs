//! The databases the app knows (databases.py's SITES, GROUPS and their helpers): AutoEq and 19 graph sites by name,
//! with what is known about each (DATABASES.txt), then every other database in squig.link's own list, then the ones
//! you add; which of them are on; and what each one measures (IEMs, headphones, earbuds).

use std::collections::HashSet;

use base::pyjson::Value;

use crate::lists_py::{is_word, truthy};

/// A rig: an ear simulator ("711", "5128", "43AG") or none known, and whether the database says so itself.
pub type Rig = (Option<String>, bool);

/// A database: a graph site, AutoEq's repository, or one you added.
#[derive(Clone, Debug, PartialEq)]
pub struct Site {
    pub name: String,
    /// The short name its entries are tagged with ("Super", "Hangout 711", "AutoEq").
    pub short: String,
    pub url: String,
    /// Its group in Sources (GROUPS' keys); "added" for one you added that squig.link's list doesn't group.
    pub group: String,
    /// AutoEq's repository on GitHub (its list is a file tree; it is never list only).
    pub autoeq: bool,
    /// The rig its measurements use, when the app knows it (None: the database says nothing, as AutoEq's).
    pub rig: Option<Rig>,
    /// The database doesn't let other programs download its files: its entries are listed with a link to open them
    /// on the website, and Use traces a picture of the graph (list only by the app's own table).
    pub browse: bool,
    /// From squig.link's list.
    pub dir: bool,
    /// Added by you.
    pub extra: bool,
    /// On unless you turn it off (every database is on by default today).
    pub on: bool,
}

impl Site {
    /// A database with these names and address, in no group ("added"), on.
    pub fn new(name: &str, short: &str, url: &str) -> Site {
        Site {
            name: name.to_owned(),
            short: short.to_owned(),
            url: url.to_owned(),
            group: "added".to_owned(),
            autoeq: false,
            rig: None,
            browse: false,
            dir: false,
            extra: false,
            on: true,
        }
    }
}

/// (group, name, short, url, AutoEq?, rig and whether the database states it, list only?)
type Known = (&'static str, &'static str, &'static str, &'static str, bool, Option<(Option<&'static str>, bool)>, bool);

/// The largest databases, with what's known about them (app\eq\DATABASES.txt): rig (ear simulator, stated by the
/// source?) for "Which measurement to use"; browse: the site doesn't let other programs download its files (the
/// three Hangout.Audio ones), so its entries are listed and open on the site. Every other database in squig.link's
/// own list is added after these, and is on too.
const KNOWN: &[Known] = &[
    ("all", "AutoEq (GitHub)", "AutoEq", "https://github.com/jaakkopasanen/AutoEq", true, None, false),
    (
        "iem",
        "Hangout.Audio IEMs (Crinacle, 711)",
        "Hangout 711",
        "https://graph.hangout.audio/iem/711/",
        false,
        Some((Some("711"), true)),
        true,
    ),
    (
        "5128",
        "Hangout.Audio IEMs (Crinacle, 5128)",
        "Hangout 5128",
        "https://graph.hangout.audio/iem/5128/",
        false,
        Some((Some("5128"), true)),
        true,
    ),
    (
        "hp",
        "Hangout.Audio headphones (Crinacle)",
        "Hangout HP",
        "https://graph.hangout.audio/headphones/",
        false,
        Some((Some("43AG"), false)),
        true,
    ),
    (
        "iem",
        "Aftersound IEMs",
        "Aftersound",
        "https://aftersound.squig.link/",
        false,
        Some((Some("711"), false)),
        false,
    ),
    ("iem", "HBB", "HBB", "https://hbb.squig.link/", false, Some((Some("711"), false)), false),
    ("iem", "Paul Wasabi IEMs", "PW", "https://pw.squig.link/", false, Some((Some("711"), false)), false),
    ("iem", "Super* Review IEMs", "Super", "https://squig.link/", false, Some((Some("711"), false)), false),
    ("iem", "Jaytiss IEMs", "Jaytiss", "https://jaytiss.squig.link/", false, Some((Some("711"), false)), false),
    ("iem", "Audio Amigo IEMs", "Amigo", "https://audioamigo.squig.link/", false, Some((Some("711"), false)), false),
    (
        "5128",
        "Earphones Archive IEMs (5128)",
        "EA IEM",
        "https://earphonesarchive.squig.link/",
        false,
        Some((Some("5128"), true)),
        false,
    ),
    (
        "5128",
        "Earphones Archive headphones (5128)",
        "EA HP",
        "https://earphonesarchive.squig.link/headphones/",
        false,
        Some((Some("5128"), true)),
        false,
    ),
    ("hp", "Unheard Lab headphones", "Unheard", "https://sai.squig.link/", false, Some((None, false)), false),
    (
        "hp",
        "Gadgetry Tech headphones",
        "Gadgetry",
        "https://gadgetrytech.squig.link/headsets/",
        false,
        Some((None, false)),
        false,
    ),
    (
        "5128",
        "listener800 5128 IEMs",
        "L800 IEM",
        "https://listener800.github.io/5128iem.html",
        false,
        Some((Some("5128"), true)),
        false,
    ),
    (
        "5128",
        "listener800 5128 headphones",
        "L800 HP",
        "https://listener800.github.io/",
        false,
        Some((Some("5128"), true)),
        false,
    ),
    // (smaller ones)
    ("iem", "Precogvision", "Precog", "https://precog.squig.link/", false, Some((Some("711"), false)), false),
    (
        "iem",
        "Audio Discourse IEMs",
        "AD IEM",
        "https://iems.audiodiscourse.com/",
        false,
        Some((Some("711"), false)),
        false,
    ),
    ("hp", "Audio Discourse headphones", "AD HP", "https://headphones.audiodiscourse.com/", false, None, false),
    ("hp", "Super* Review headphones", "Super HP", "https://squig.link/hp.html", false, None, false),
];

/// The databases the app knows by name (databases.py's SITES), in their order.
pub fn known_sites() -> Vec<Site> {
    KNOWN
        .iter()
        .map(|&(group, name, short, url, autoeq, rig, browse)| Site {
            group: group.to_owned(),
            autoeq,
            rig: rig.map(|(r, sure)| (r.map(str::to_owned), sure)),
            browse,
            ..Site::new(name, short, url)
        })
        .collect()
}

/// Sources' groups, in their order: (key, words).
pub const GROUPS: &[(&str, &str)] = &[
    ("all", "Groups (many measurement sources)"),
    ("iem", "IEMs · 711-type coupler"),
    ("5128", "IEMs and headphones · B&K 5128"),
    ("hp", "Headphones"),
    ("earbuds", "Earbuds"),
    ("added", "Added by you"),
];

/// An address as the app compares two of them: white space off both ends, no "/" at the end, in lower case.
pub fn norm_url(u: &str) -> String {
    base::words::lower(base::words::strip(u).trim_end_matches('/'))
}

/// The downloads folder's name for a database (or a file name's part): a name Windows accepts, `max_len` characters
/// at most (110 as a rule).
pub fn folder_name(name: &str, max_len: usize) -> String {
    base::files::safe_name(name, "file", max_len, true)
}

/// Whether a database is on in these settings (Make an EQ's): one on by default unless "databases.disabled" names
/// it, one off by default (none today) when "databases.enabled" names it.
pub fn site_on(site: &Site, cfg: &Value) -> bool {
    let named = |key: &str| {
        cfg.get("databases")
            .and_then(|d| d.get(key))
            .and_then(Value::as_list)
            .is_some_and(|names| names.iter().any(|n| n.as_str() == Some(site.name.as_str())))
    };
    if site.on { !named("disabled") } else { named("enabled") }
}

/// The addresses of the databases you added (settings' "databases.extra" or "extra_off"), the texts only.
pub(crate) fn setting_urls(cfg: &Value, key: &str) -> Vec<String> {
    cfg.get("databases")
        .and_then(|d| d.get(key))
        .filter(|v| truthy(v))
        .and_then(Value::as_list)
        .map(|l| l.iter().filter_map(Value::as_str).map(str::to_owned).collect())
        .unwrap_or_default()
}

// ---------------------------------------------------------------- what a database measures (IEMs, headphones, earbuds)

/// A letter of an ASCII word matched as Python's re.IGNORECASE matches it.
fn same_letter(c: char, want: char) -> bool {
    if c.is_ascii() {
        return c.to_ascii_lowercase() == want;
    }
    matches!((want, c), ('i', '\u{130}' | '\u{131}') | ('s', '\u{17F}') | ('k', '\u{212A}'))
}

/// Where `word` (ASCII, lower case) is in `text`, in any case: each (start, end) in bytes.
fn find_ci(text: &str, word: &str) -> Vec<(usize, usize)> {
    let want: Vec<char> = word.chars().collect();
    let mut out = Vec::new();
    for (start, _) in text.char_indices() {
        let mut end = start;
        let mut chars = text[start..].chars();
        if want.iter().all(|&w| {
            chars.next().is_some_and(|c| {
                end += c.len_utf8();
                same_letter(c, w)
            })
        }) {
            out.push((start, end));
        }
    }
    out
}

fn word_before(text: &str, at: usize) -> bool {
    text[..at].chars().next_back().is_some_and(is_word)
}

fn word_after(text: &str, at: usize) -> bool {
    text[at..].chars().next().is_some_and(is_word)
}

/// `word` in the text as a whole word (\bword\b), in any case.
fn whole_word(text: &str, word: &str) -> bool {
    find_ci(text, word).iter().any(|&(s, e)| !word_before(text, s) && !word_after(text, e))
}

/// "iem", "hp" or "earbud" when a name says so ("Harman IE 2019", "… (headphones)"), else "" (databases.py's
/// _FORM_WORDS, in their order).
pub fn name_form(text: &str) -> &'static str {
    let any = |w: &str| !find_ci(text, w).is_empty();
    if any("earbud") {
        return "earbud";
    }
    // (\biems?\b: "iem" or "iems" as a whole word)
    let iems = find_ci(text, "iem").iter().any(|&(s, e)| {
        !word_before(text, s)
            && (!word_after(text, e)
                || text[e..].chars().next().is_some_and(|c| same_letter(c, 's') && !word_after(text, e + c.len_utf8())))
    });
    if iems || any("in-ear") || whole_word(text, "ie") {
        return "iem";
    }
    if any("headphone") || any("over-ear") || any("on-ear") || whole_word(text, "hp") || whole_word(text, "oe") {
        return "hp";
    }
    ""
}

/// What a database measures: from its group, else its name or address (the 5128 ones hold either).
pub fn site_form(site: &Site) -> &'static str {
    match site.group.as_str() {
        "iem" => "iem",
        "hp" => "hp",
        "earbuds" => "earbud",
        _ => name_form(&format!("{} {}", site.name, site.url.replace('/', " "))),
    }
}

// ---------------------------------------------------------------- the databases of the lists

/// What Sources calls a database you added: its name and group, from squig.link's saved list when it's there, else
/// its address (without "https://") in "Added by you".
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, ts_rs::TS)]
pub struct AddedName {
    pub name: String,
    pub group: String,
}

/// An address's host and path as urllib.parse.urlparse gives them; for one it refuses (an odd bracket), the text
/// after "//" up to the first "/" and the rest, so the address is still named (its list then fails with the words).
fn host_and_path(u: &str) -> (String, String) {
    match net::url::parse(u) {
        Ok(p) => (p.netloc, p.path),
        Err(_) => {
            let rest = u.split_once("//").map_or(u, |(_, r)| r);
            let (host, path) = rest.split_at(rest.find('/').unwrap_or(rest.len()));
            (host.to_owned(), path.to_owned())
        }
    }
}

impl crate::lists::Lists {
    /// Every database in squig.link's list that the app doesn't know by name, as a database (named and grouped as
    /// squig.link lists it; its rig: 5128 when the list says so, a 711-type coupler for its other IEM databases,
    /// unknown for the rest). Read from the saved list, again only when it changed (checked at most every 5 s).
    pub fn directory_sites(&self) -> Vec<Site> {
        self.index_now().sites.clone()
    }

    /// The index of the databases by address, up to date (looked up for every entry: kept, not copied).
    fn index_now(&self) -> std::sync::MutexGuard<'_, crate::lists::DirIndex> {
        let now = self.now();
        let mut idx = crate::lists::lock(&self.index);
        if now - idx.checked < 5.0 {
            return idx;
        }
        idx.checked = now;
        let mtime = std::fs::metadata(&self.files.directory).and_then(|m| m.modified()).ok();
        // (built the first time too: without squig.link's saved list, a first start offline, the index of the
        // databases the app knows must still be there, or AutoEq's entries have no device type or rig)
        if mtime != idx.mtime || idx.by_url.is_empty() {
            let items = if mtime.is_some() { self.saved_directory() } else { Vec::new() };
            let known = known_sites();
            // (sets, as 1.7.17's: a list searched for each database took a time that grew with the square of
            // squig.link's list, the index's lock held)
            let mut have: HashSet<String> = known.iter().map(|s| norm_url(&s.url)).collect();
            let mut shorts: HashSet<String> = known.iter().map(|s| s.short.clone()).collect();
            let mut out = Vec::new();
            for d in items {
                if !have.insert(norm_url(&d.url)) {
                    continue;
                }
                let mut short = base::words::cut(&d.name, 24).to_owned();
                while shorts.contains(&short) {
                    short.push('+');
                }
                shorts.insert(short.clone());
                let rig = match d.kind.as_str() {
                    "5128" => (Some("5128".to_owned()), true),
                    "IEMs" => (Some("711".to_owned()), false),
                    _ => (None, false),
                };
                out.push(Site {
                    group: d.group.clone(),
                    rig: Some(rig),
                    dir: true,
                    ..Site::new(&d.name, &short, &d.url)
                });
            }
            idx.by_url = known.iter().chain(&out).map(|s| (norm_url(&s.url), s.clone())).collect();
            idx.mtime = mtime;
            idx.sites = out;
        }
        idx
    }

    /// The databases the app knows: its own, then the rest of squig.link's list.
    pub fn all_sites(&self) -> Vec<Site> {
        let mut all = known_sites();
        all.extend(self.directory_sites());
        all
    }

    /// The database of an address (one the app knows, one of squig.link's list, or one you added that is in use).
    pub fn find_site(&self, url: &str) -> Option<Site> {
        let n = norm_url(url);
        let found = self.index_now().by_url.get(&n).cloned();
        found.or_else(|| crate::lists::lock(&self.added).iter().find(|(k, _)| *k == n).map(|(_, s)| s.clone()))
    }

    /// A database you added, as a database: named and grouped from squig.link's list when it's there (its rig too),
    /// else by its address, "Added by you". Kept, so its name and rig are known elsewhere.
    pub fn added_site(&self, u: &str) -> Site {
        // (of two entries of one address, the last: as a lookup made from the list keeps it)
        let known: Option<crate::DirectoryItem> =
            self.saved_directory().into_iter().rfind(|d| norm_url(&d.url) == norm_url(u));
        let (host, path) = host_and_path(u);
        let site = match &known {
            Some(d) => Site {
                group: d.group.clone(),
                rig: Some(match d.kind.as_str() {
                    "5128" => (Some("5128".to_owned()), true),
                    "IEMs" => (Some("711".to_owned()), false),
                    _ => (None, false),
                }),
                extra: true,
                ..Site::new(&d.name, base::words::cut(&d.name, 12), base::words::strip(u))
            },
            None => Site {
                rig: Some((None, false)),
                extra: true,
                ..Site::new(
                    &format!("{host}{}", path.trim_end_matches('/')),
                    base::words::cut(host.split('.').next().unwrap_or(""), 12),
                    base::words::strip(u),
                )
            },
        };
        let key = norm_url(u);
        let mut added = crate::lists::lock(&self.added);
        match added.iter_mut().find(|(k, _)| *k == key) {
            Some(slot) => slot.1 = site.clone(),
            None => added.push((key, site.clone())),
        }
        site
    }

    /// The databases you added that are in use.
    pub fn added_sites(&self) -> Vec<Site> {
        crate::lists::lock(&self.added).iter().map(|(_, s)| s.clone()).collect()
    }

    /// {address: name and group} of addresses you added, named and grouped as `added_site` names them, nothing kept:
    /// for Sources' rows of added databases that are switched off, whose lists aren't loaded. No internet.
    pub fn added_names(&self, urls: &[String]) -> Vec<(String, AddedName)> {
        let saved = self.saved_directory();
        let mut out: Vec<(String, AddedName)> = Vec::new();
        for u in urls {
            let found = saved.iter().rfind(|d| norm_url(&d.url) == norm_url(u));
            let name = match found {
                Some(d) => AddedName { name: d.name.clone(), group: d.group.clone() },
                None => {
                    let (host, path) = host_and_path(base::words::strip(u));
                    AddedName { name: format!("{host}{}", path.trim_end_matches('/')), group: "added".to_owned() }
                }
            };
            // (an address given twice is one answer)
            match out.iter_mut().find(|(k, _)| k == u) {
                Some(slot) => slot.1 = name,
                None => out.push((u.clone(), name)),
            }
        }
        out
    }

    /// The databases these settings (Make an EQ's) use: the app's and squig.link's that are on, then the web
    /// addresses you added (one you switched off stays in "extra" and is in "extra_off": only ✕ removes it). An address
    /// the settings hold twice is one database, by its first writing (1.7.17 loaded and listed it twice).
    pub fn sites_for(&self, cfg: &Value) -> Vec<Site> {
        let known = self.all_sites();
        let mut have: Vec<String> = known.iter().map(|s| norm_url(&s.url)).collect();
        have.extend(setting_urls(cfg, "extra_off").iter().map(|u| norm_url(u)));
        let extra: Vec<Site> = setting_urls(cfg, "extra")
            .iter()
            .filter(|u| {
                let u = base::words::strip(u);
                let known = have.contains(&norm_url(u));
                let new = (u.starts_with("http://") || u.starts_with("https://")) && !known;
                if new {
                    have.push(norm_url(u));
                }
                new
            })
            .map(|u| self.added_site(u))
            .collect();
        let mut out: Vec<Site> = known.into_iter().filter(|s| site_on(s, cfg)).collect();
        out.extend(extra);
        out
    }

    /// An entry's device type (a target: the kind it's made for): AutoEq says it by folder, a target's name usually
    /// does, else its database's kind; "" when nothing says.
    pub fn item_form(&self, e: &crate::Entry) -> &'static str {
        let site = self.find_site(&e.site_url);
        let autoeq = site.as_ref().is_some_and(|s| s.short == "AutoEq");
        if autoeq && e.kind == "measurement" {
            let form = e.sub.split_once(" · ").map_or("", |(_, f)| f);
            return match form {
                "in-ear" => "iem",
                "over-ear" => "hp",
                "earbud" => "earbud",
                _ => "",
            };
        }
        let of_site = || site.as_ref().map_or_else(|| name_form(" "), site_form);
        if e.kind == "target" {
            let by_name = name_form(&e.name);
            return if !by_name.is_empty() || autoeq { by_name } else { of_site() };
        }
        let by_site = of_site();
        if by_site.is_empty() { name_form(&e.name) } else { by_site }
    }
}
