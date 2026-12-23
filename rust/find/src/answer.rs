//! A drawing of Find…'s list (picker.py's render, _render_filters, failed_filters and _add_row): the sections with
//! their headings, rows, files shown, notes and limits; the tabs with their counts; each filter's choices with what
//! they would leave; the line under the filters. Only the rows shown go to the page.

use std::borrow::Cow;

use indexmap::IndexMap;
use rigs::UnitConv;
use serde::Serialize;
use store::Kind;
use ts_rs::TS;

use base::words::{self, NaturalKey};

use crate::ask::{FindAsk, Tab};
use crate::rows::{Find, Row, Src, View, app_rows, pc_rows};

/// In All, at most this many rows of This PC and of the online databases (all of In the app's); on a tab of its own,
/// at most LIMIT_ONE.
pub const LIMIT_ALL_PC: usize = 40;
pub const LIMIT_ALL_DB: usize = 120;
pub const LIMIT_ONE: usize = 400;

/// The words of a row's marks and buttons (picker.py's _add_row).
pub const DOWNLOAD_TIP: &str = "Downloads when you click Use or Preview";
pub const TRACE_WORDS: &str = "trace from website ↗";
/// (1.7.17's name Use: the row's button is Trace now, the owner's decision of 2026-12-18)
pub const TRACE_TIP: &str = "This site blocks direct downloads. Click Trace to open it and trace a graph screenshot.";
pub const PREVIEW_TIP: &str = "Show as a dotted line on the graph without selecting it";
pub const FILE_TIP: &str = "Include in average";
pub const LOADING: &str = "Loading online lists…";
pub const OFFLINE: &str = "Offline: downloaded online entries are still available";

/// A tag's words and its tooltip.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
pub struct Tag {
    pub words: String,
    pub tip: String,
}

/// What a row shows between its tag and its buttons: the download mark of an online entry that downloads, or "trace
/// from website ↗" for one the app can't download.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "mark", rename_all = "snake_case")]
pub enum Mark {
    /// Windows' download symbol; its tooltip and screen-reader name are `tip`.
    Download {
        tip: String,
    },
    Trace {
        words: String,
        tip: String,
    },
}

/// A button's words and tooltip ("" for none).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
pub struct Button {
    pub words: String,
    pub tip: String,
}

/// A row as Find… draws it.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct FoundRow {
    pub key: String,
    pub src: Src,
    /// This PC's group or the online entry (Use and Preview send it).
    pub id: Option<String>,
    /// A row in the app: its files (a target's one, every file of a measurement).
    pub names: Vec<String>,
    /// The name: the row's tooltip, as plain characters.
    pub name: String,
    /// The name as it shows: "✓ " before it when in use.
    pub title: String,
    /// The sub-line as it shows ("Downloading…" while its Use downloads); its tooltip is `sub_tip`.
    pub sub: String,
    pub sub_tip: String,
    /// The rig tag.
    pub tag: Tag,
    /// "measurement?" or "target?" on a row of the other kind (Targets and measurements); Use adds it as this
    /// window's kind.
    pub other: Option<Tag>,
    pub mark: Option<Mark>,
    /// Preview or Hide; none on an entry the app can't download (its room kept).
    pub preview: Option<Button>,
    /// Every Use is off while one downloads.
    pub use_on: bool,
    /// A row in the app: its ⋯'s screen-reader name ("More actions for <name>").
    pub more: Option<String>,
    /// A measurement in the app: whether its files are shown under it (its ⋯ says Hide files, else Show files).
    pub files_shown: Option<bool>,
}

/// A file of a measurement shown under its row (Show files): its tick puts it in or out of the average.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
pub struct FileRow {
    pub name: String,
    pub included: bool,
    pub tip: String,
    /// Its ⋯'s screen-reader name.
    pub more: String,
}

/// A line of the list, in its order.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(tag = "line", rename_all = "snake_case")]
pub enum Line {
    /// A source's heading in All ("In the app  ·  3"), semibold.
    Heading {
        words: String,
    },
    Row {
        row: Box<FoundRow>,
    },
    File {
        file: FileRow,
    },
    /// "N more: …", "No results", "N more hidden by filters: …".
    Note {
        words: String,
    },
}

/// A tab with the number of results it shows ("This PC  12…").
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
pub struct TabCount {
    pub tab: Tab,
    /// The count as it shows: "1,234", or with "…" while its source still loads.
    pub count: String,
    pub words: String,
}

/// A choice of a filter's list: its value and words.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
pub struct Choice {
    pub value: String,
    pub words: String,
}

/// A filter's list: its choices and which one is shown.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
pub struct Choices {
    pub choices: Vec<Choice>,
    pub chosen: usize,
}

/// One drawing of Find….
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct FindAnswer {
    pub lines: Vec<Line>,
    pub tabs: Vec<TabCount>,
    pub rig: Choices,
    pub form: Choices,
    pub site: Choices,
    pub sure: bool,
    pub dl: bool,
    /// Clear filters is on (a filter is).
    pub clear: bool,
    /// The gray line under the filters ("" hides it).
    pub status: String,
}

/// A number as Python's f"{n:,}" writes it ("12,345").
pub fn commas(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// Python's f"{x:.1f}".
fn one_place(x: f64) -> String {
    if x.is_nan() {
        "nan".to_owned()
    } else if x.is_infinite() {
        if x > 0.0 { "inf".to_owned() } else { "-inf".to_owned() }
    } else {
        format!("{x:.1}")
    }
}

// The filters a row can fail, as bits in failed_filters' order.
const RIG: u8 = 1;
const FORM: u8 = 2;
const SITE: u8 = 4;
const SURE: u8 = 8;
const DL: u8 = 16;

fn own(site: &str) -> bool {
    site == "app" || site == "pc"
}

/// A row's rig as the Rig filter reads it: "mixed", the rig without its "?", or "-" when unknown.
fn rig_of(r: &Row) -> Cow<'_, str> {
    if r.rig == "mixed" || !r.rig.contains('?') {
        return Cow::Borrowed(if r.rig.is_empty() { "-" } else { &r.rig });
    }
    let bare = r.rig.replace('?', "");
    if bare.is_empty() { Cow::Borrowed("-") } else { Cow::Owned(bare) }
}

/// On the target's rig, or its database has a conversion of its own from it.
fn fits(r: &Row, tr: &str) -> bool {
    !tr.is_empty() && (rig_of(r) == tr || r.convs.iter().any(|c| c.from == tr))
}

/// A source's rows for a drawing: its tab, its title, each row with the filters it fails.
type Section<'a> = (Tab, &'static str, Vec<(&'a Row, u8)>);

struct Drawing<'a> {
    find: &'a Find,
    ask: &'a FindAsk,
    /// The target's rig (without a "?").
    tr: String,
}

impl Drawing<'_> {
    /// The filters a row doesn't pass, as bits.
    fn failed(&self, r: &Row) -> u8 {
        let f = &self.ask.filters;
        let mut out = 0;
        if !f.rig.is_empty() && !(if f.rig == "fits" { fits(r, &self.tr) } else { rig_of(r) == f.rig }) {
            out |= RIG;
        }
        let form = if r.form.is_empty() { "-" } else { r.form.as_str() };
        if !f.form.is_empty() && form != f.form {
            out |= FORM;
        }
        // (the rows of the tabs In the app and This PC never fail Source: on their own tab it lists only databases, and
        // in All the drawing hides them while Source names a database)
        if !f.site.is_empty() && r.site != f.site && !own(&r.site) {
            out |= SITE;
        }
        if f.sure && !(!r.rig.is_empty() && r.rig != "mixed" && !r.rig.ends_with('?')) {
            out |= SURE;
        }
        if f.dl && r.link.is_some() {
            out |= DL;
        }
        out
    }

    fn rig_name(&self, v: &str) -> String {
        match v {
            "-" => "Rig not known".to_owned(),
            "mixed" => "Mixed rigs".to_owned(),
            _ => short_rig(self.find, v),
        }
    }

    fn form_name(&self, v: &str) -> String {
        match v {
            "-" => "Type not known",
            "iem" => "IEM",
            "hp" => "Headphone",
            "earbud" => "Earbud",
            other => other,
        }
        .to_owned()
    }

    /// The three filters' lists: each choice with the rows it would leave with the other filters as set (a row that
    /// fails two filters counts in none); a chosen value with no rows left stays listed with (0). A to Z (numbers as
    /// numbers), "not known" and Mixed rigs on top.
    fn boxes(&self, rows: &[(&Row, u8)]) -> [Choices; 3] {
        let f = &self.ask.filters;
        let measurement = self.ask.kind == Kind::Measurement;
        let want_fits = measurement && !self.tr.is_empty();
        let mut tally: [IndexMap<Cow<'_, str>, usize>; 3] = Default::default();
        let mut fits_n = 0;
        for &(r, fl) in rows {
            if fl.count_ones() > 1 {
                continue;
            }
            let first = fl.isolate_lowest_one();
            let values = [
                Some(rig_of(r)),
                Some(Cow::Borrowed(if r.form.is_empty() { "-" } else { r.form.as_str() })),
                (!own(&r.site)).then_some(Cow::Borrowed(r.site.as_str())),
            ];
            for ((bit, v), t) in [RIG, FORM, SITE].into_iter().zip(values).zip(tally.iter_mut()) {
                if (fl == 0 || first == bit)
                    && let Some(v) = v
                {
                    *t.entry(v).or_default() += 1;
                }
            }
            if want_fits && (fl == 0 || first == RIG) && fits(r, &self.tr) {
                fits_n += 1;
            }
        }
        let chosen = [&f.rig, &f.form, &f.site];
        let any =
            ["All rigs", if self.ask.kind == Kind::Target { "Made for all types" } else { "All types" }, "All sources"];
        let mut out: Vec<Choices> = Vec::with_capacity(3);
        for (k, mut counts) in tally.into_iter().enumerate() {
            let now = chosen[k];
            if !now.is_empty() && !counts.contains_key(now.as_str()) && now != "fits" {
                counts.insert(Cow::Borrowed(now.as_str()), 0);
            }
            let name_of = |v: &str| match k {
                0 => self.rig_name(v),
                1 => self.form_name(v),
                _ => v.to_owned(),
            };
            let mut values: Vec<(String, usize)> = counts.into_iter().map(|(v, n)| (v.into_owned(), n)).collect();
            values.sort_by_cached_key(|(v, _)| (v != "-" && v != "mixed", NaturalKey::new(&name_of(v))));
            let mut choices = vec![Choice { value: String::new(), words: any[k].to_owned() }];
            if k == 0 && measurement && (!self.tr.is_empty() || now == "fits") && (fits_n > 0 || now == "fits") {
                // (chosen before, for a target whose rig is known: still the filter, so still shown, saying why it
                // leaves nothing)
                let words = if self.tr.is_empty() {
                    "Same rig as your target (not known for this target: none)".to_owned()
                } else {
                    format!(
                        "Same rig as your target: {}, or changed for it ({})",
                        self.rig_name(&self.tr),
                        commas(fits_n)
                    )
                };
                choices.push(Choice { value: "fits".to_owned(), words });
            }
            for (v, n) in values {
                let words = format!("{} ({})", name_of(&v), commas(n));
                choices.push(Choice { value: v, words });
            }
            let at = choices.iter().position(|c| c.value == *now).unwrap_or(0);
            out.push(Choices { choices, chosen: at });
        }
        let [rig, form, site]: [Choices; 3] = out.try_into().unwrap_or_else(|_| unreachable!("three lists"));
        [rig, form, site]
    }

    fn tag(&self, r: &Row) -> Tag {
        let made_for = r.is_target || (r.src == Src::App && r.device.is_none());
        self.find.rig_tag(&r.rig, made_for, &r.how, &r.convs)
    }

    fn row(&self, r: &Row) -> FoundRow {
        let ask = self.ask;
        let other = r.other.then(|| {
            let what = if ask.kind == Kind::Target { "measurement" } else { "target" };
            Tag {
                words: format!("{what}?"),
                // (a file of This PC is in no database: its kind is read from its folder or name)
                tip: if r.src == Src::Db {
                    format!("Listed as a {what} in the database")
                } else {
                    format!("Looks like a {what}, by its file name or folder")
                },
            }
        });
        let mark = if r.link.is_some() {
            Some(Mark::Trace { words: TRACE_WORDS.to_owned(), tip: TRACE_TIP.to_owned() })
        } else if r.src == Src::Db {
            Some(Mark::Download { tip: DOWNLOAD_TIP.to_owned() })
        } else {
            None
        };
        let shown = ask.previews.contains(&r.key);
        let preview = r.link.is_none().then(|| Button {
            words: if shown { "Hide" } else { "Preview" }.to_owned(),
            tip: if shown { String::new() } else { PREVIEW_TIP.to_owned() },
        });
        let names = match (&r.device, &r.file) {
            (Some(files), _) => files.iter().map(|(n, _)| n.clone()).collect(),
            (None, Some(f)) => vec![f.clone()],
            (None, None) => Vec::new(),
        };
        FoundRow {
            key: r.key.clone(),
            src: r.src,
            id: r.id.clone(),
            names,
            name: r.name.clone(),
            title: format!("{}{}", if r.current { "✓ " } else { "" }, r.name),
            sub: if ask.busy.as_ref() == Some(&r.key) { "Downloading…".to_owned() } else { r.sub.clone() },
            sub_tip: r.sub.clone(),
            tag: self.tag(r),
            other,
            mark,
            preview,
            use_on: ask.busy.is_none(),
            more: (r.src == Src::App).then(|| format!("More actions for {}", r.name)),
            files_shown: r.device.as_ref().map(|_| ask.expanded.contains(&r.name)),
        }
    }
}

/// A rig's name without its brackets ("711-type coupler" of "711-type coupler (IEC 60318-4)"), or the key itself.
fn short_rig(find: &Find, v: &str) -> String {
    let name = find.words.names.get(v).map_or(v, String::as_str);
    name.split(" (").next().unwrap_or(name).to_owned()
}

/// This PC's tab with no words typed and nothing in it: its files that are in the app already aren't listed, though
/// Sources counts them. The page adds the next step to "No new …" where Sources shows (List.svelte).
fn nothing_on_pc(ask: &FindAsk, view: &View<'_>) -> String {
    if view.scanning {
        return "Searching this PC…".to_owned();
    }
    // (files of the other kind are listed only with the tick "Targets and measurements")
    let what = match ask.kind {
        _ if view.pc.iter().all(|g| g.in_app) => "files",
        Kind::Target => "targets",
        Kind::Measurement => "measurements",
    };
    format!("No new {what} on this PC")
}

impl Find {
    /// A rig tag's words and tooltip: the rig ("711?" a guess, "" unknown, "mixed"), whether it is the rig a target is
    /// made for (else the one a measurement was measured on), how the app knows it (on a line of its own), and each
    /// conversion of its database.
    pub fn rig_tag(&self, rig: &str, made: bool, how: &str, convs: &[UnitConv]) -> Tag {
        let names = &self.words.names;
        let key = rig.replace('?', "");
        if rig == "mixed" {
            return Tag { words: "mixed".to_owned(), tip: "Contains files from different rigs".to_owned() };
        }
        // (rigmap's site_notes give the words in lower case, "from source (…)": a sentence here)
        let how = match how.chars().next() {
            Some(c) => format!("\n{}{}", words::upper(&c.to_string()), &how[c.len_utf8()..]),
            None => String::new(),
        };
        let Some(name) = names.get(&key) else {
            let what = if made { "Target rig unknown" } else { "Measurement rig unknown" };
            return Tag { words: "rig ?".to_owned(), tip: format!("{what}{how}") };
        };
        let guess = rig.ends_with('?');
        let what = if made { "Made for" } else { "Measured on" };
        // (", likely" also after a name that ends in brackets, "… (IEC 60318-4), likely": the owner)
        let mut tip = format!("{what}: {name}{}{how}", if guess { ", likely" } else { "" });
        let mut label = format!("{key}{}", if guess { "?" } else { "" });
        if !convs.is_empty() {
            label.push_str(" ⇄");
            let each: Vec<String> = convs
                .iter()
                .map(|c| {
                    format!(
                        "Database rig compensation for {} targets: ~{} dB error vs. {} dB without (1–10 kHz, {} models)",
                        short_rig(self, &c.from),
                        one_place(c.error),
                        one_place(c.before),
                        c.models
                    )
                })
                .collect();
            tip.push('\n');
            tip.push_str(&each.join(" · "));
        }
        Tag { words: label, tip }
    }

    /// Find…'s list for this ask: every source searched for the words, the tab's sections, the filters' lists and
    /// counts, the tabs' counts and the line under the filters.
    pub fn rows(&self, ask: &FindAsk, view: &View<'_>) -> FindAnswer {
        let ws: Vec<String> = words::split_spaces(&words::lower(&ask.words)).map(str::to_owned).collect();
        let app_inputs = view.inputs;
        let target = view.app_rigs.get(&app_inputs.active_target).map_or(String::new(), |t| t.replace('?', ""));
        let d = Drawing { find: self, ask, tr: target };
        let f = &ask.filters;
        let app = app_rows(ask, view, &ws);
        let pc = pc_rows(ask, view, &ws);
        let (made, db_at) = self.db_rows(ask, view, &ws);
        // (each row's failed filters worked out once: each choice's count needs every row again, and with 55,000
        // online entries that was half a million tests a key)
        let every: [Section<'_>; 3] = [
            (Tab::App, "In the app", app.iter().map(|r| (r, d.failed(r))).collect()),
            (Tab::Pc, "This PC", pc.iter().map(|r| (r, d.failed(r))).collect()),
            (Tab::Db, "Online databases", db_at.iter().map(|&i| (&made[i].1, d.failed(&made[i].1))).collect()),
        ];
        let shown_tab = |t: Tab| ask.tab == Tab::All || ask.tab == t;
        // (in All, a Source chosen hides the rows of In the app and This PC, as it hides the other databases' rows; on
        // their own tabs it hides none of them: with a database chosen there, those tabs were empty)
        let own_hidden = !f.site.is_empty() && ask.tab == Tab::All;
        let hides = |t: Tab| own_hidden && (t == Tab::App || t == Tab::Pc);
        let counted: Vec<(&Row, u8)> = every
            .iter()
            .filter(|(t, _, _)| shown_tab(*t) && !hides(*t))
            .flat_map(|(_, _, rows)| rows.iter().copied())
            .collect();
        let [rig, form, site] = d.boxes(&counted);
        let mut lines: Vec<Line> = Vec::new();
        let (mut shown, mut hidden) = (0usize, 0usize);
        for (t, title, found) in every.iter().filter(|(t, _, _)| shown_tab(*t)) {
            let rows: Vec<&Row> =
                if hides(*t) { Vec::new() } else { found.iter().filter(|(_, fl)| *fl == 0).map(|(r, _)| *r).collect() };
            let lim = match (ask.tab, t) {
                (Tab::All, Tab::Pc) => LIMIT_ALL_PC,
                (Tab::All, Tab::Db) => LIMIT_ALL_DB,
                (Tab::All, _) => usize::MAX,
                _ => LIMIT_ONE,
            };
            hidden += found.len() - rows.len();
            if rows.is_empty() && ask.tab == Tab::All {
                continue;
            }
            if ask.tab == Tab::All {
                lines.push(Line::Heading { words: format!("{title}  ·  {}", commas(rows.len())) });
            }
            for r in rows.iter().take(lim) {
                lines.push(Line::Row { row: Box::new(d.row(r)) });
                if let Some(files) = &r.device
                    && ask.expanded.contains(&r.name)
                {
                    for (n, ticked) in files {
                        lines.push(Line::File {
                            file: FileRow {
                                name: n.clone(),
                                included: *ticked,
                                tip: FILE_TIP.to_owned(),
                                more: format!("More actions for {n}"),
                            },
                        });
                    }
                }
            }
            shown += rows.len().min(lim);
            if rows.len() > lim {
                // (the tab's name as it shows: "This PC")
                let or = if ask.tab == Tab::All { format!(", or switch to {title} above") } else { String::new() };
                lines.push(Line::Note { words: format!("{} more: refine your search{or}", commas(rows.len() - lim)) });
            }
        }
        if shown == 0 {
            let loading = if view.loading { " · Still loading online lists…" } else { "" };
            lines.push(Line::Note {
                words: match ask.tab {
                    _ if !ws.is_empty() || hidden > 0 => format!("No results{loading}"),
                    Tab::Pc => nothing_on_pc(ask, view),
                    _ => format!("No items{loading}"),
                },
            });
        }
        if hidden > 0 {
            lines.push(Line::Note {
                words: format!("{} more hidden by filters: click Clear filters above", commas(hidden)),
            });
        }
        // (each tab says how many results it shows for the words and the filters, as its heading in All)
        let n: Vec<usize> = every.iter().map(|(_, _, rows)| rows.iter().filter(|(_, fl)| *fl == 0).count()).collect();
        let all = if f.site.is_empty() { n.iter().sum() } else { n[2] };
        let loading = |c: usize| if view.loading { "…".to_owned() } else { commas(c) };
        let counts = [
            (Tab::All, loading(all)),
            (Tab::App, commas(n[0])),
            (Tab::Pc, format!("{}{}", commas(n[1]), if view.scanning { "…" } else { "" })),
            (Tab::Db, loading(n[2])),
        ];
        let tabs = counts
            .into_iter()
            .map(|(tab, count)| TabCount { tab, words: format!("{}  {count}", tab.name()), count })
            .collect();
        let mut said: Vec<&str> = Vec::new();
        if view.loading {
            said.push(LOADING);
        }
        if view.offline {
            said.push(OFFLINE);
        }
        FindAnswer { lines, tabs, rig, form, site, sure: f.sure, dl: f.dl, clear: f.any(), status: said.join(" ") }
    }
}
