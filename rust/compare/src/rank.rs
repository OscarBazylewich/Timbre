//! The comparison (compare.py's compare, _fetch, _load and _grid, and service.py's compare_query and compare_run):
//! every measurement of the model downloaded, 6 at a time, read onto the curves' grid, levelled together over 200 Hz
//! to 2 kHz, the same file in several places counted once, compared with the others on its rig, and ranked for the
//! target (score.rs). Entries the app can't download are listed with their links; one that fails is listed with its
//! error, and the rest go on.

use std::collections::BTreeSet;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Mutex, MutexGuard};

use base::files;
use base::ntpath;
use base::pyjson::{self, Value};
use base::words::{self, Call};
use databases::DownloadError;
use indexmap::IndexMap;
use library::Sniff;
use rigs::{Expected, How, Rigs, rig_name, rig_names};
use serde::Serialize;
use sha1::{Digest, Sha1};
use ts_rs::TS;

use crate::World;
use crate::found::{
    Candidate, IN_THE_APP, LIMIT, Link, Src, candidates, channel_of, clean_query, link_of, without_brackets,
};
use crate::numpy::{mean, median_rows};
use crate::score::{Facts, Reason, name_of, score};

/// Measurements downloaded at the same time.
pub const AT_A_TIME: usize = 6;
/// What a search answers while the online lists load: the window waits and tries again when it gets exactly these
/// words.
pub const LISTS_NOT_READY: &str = "Online database lists are unavailable. Try again in a few seconds.";
/// A search with no model's name, typed or from the measurement in use.
pub const ENTER_A_MODEL: &str = "Enter a model name";
/// The note when none of the model's measurements could be loaded.
pub const NOTHING_LOADED: &str =
    "Couldn't download measurements. Check that the app is online and try again in a few minutes.";
/// How the target's rig was known when you chose it.
pub const SELECTED_BY_YOU: &str = "selected by you";
/// The rig choice that ignores the rig.
pub const NO_RIG: &str = "none";
/// What a measurement's rig is called when it isn't known.
pub const UNKNOWN_RIG: &str = "unknown rig";

/// Where two curves are set level (Hz).
const LEVEL_BAND: (f64, f64) = (200.0, 2000.0);
/// Where a measurement is compared with the others on its rig (Hz).
const BODY_BAND: (f64, f64) = (20.0, 8000.0);
/// Where its bass is compared (Hz).
const BASS_BAND: (f64, f64) = (20.0, 150.0);

/// Why a search gave no answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CompareError {
    /// The app's words (no model's name, the lists still loading): said in the window's line.
    Words(String),
    /// A newer search or the window's closing stopped it: its answer is dropped.
    Stopped,
}

impl std::fmt::Display for CompareError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CompareError::Words(w) => f.write_str(w),
            CompareError::Stopped => f.write_str("stopped"),
        }
    }
}

impl std::error::Error for CompareError {}

/// What a measurement's files gave: the hash of their texts (the same file in several places is one), their curve
/// on the grid (levelled and averaged), how many files, the channels they name, their fewest points, lowest and
/// highest frequency.
#[derive(Clone, Debug, PartialEq)]
pub struct Loaded {
    pub hash: String,
    pub vals: Vec<f64>,
    pub n_files: usize,
    pub channels: String,
    pub points: u64,
    pub fmin: f64,
    pub fmax: f64,
}

/// What a candidate's download and reading came to.
#[derive(Clone, Debug, PartialEq)]
pub enum Outcome {
    Loaded(Loaded),
    /// Its database refused the download (it is list only from now on): the entry's id.
    ListOnly(String),
    /// Why it couldn't be loaded, in the words that follow its name.
    Failed(String),
}

/// One measurement of the answer, ranked.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[ts(rename = "CmpItem")]
pub struct Item {
    pub src: Src,
    pub id: String,
    pub name: String,
    pub source: String,
    pub site: String,
    pub rig: Option<String>,
    pub sure: bool,
    pub n_files: usize,
    pub channels: String,
    pub points: u64,
    pub dev: Option<f64>,
    pub bass: Option<f64>,
    pub score: f64,
    pub reasons: Vec<Reason>,
    /// The sources of the same file elsewhere (counted once).
    pub also: Vec<String>,
    /// The other measurements on its rig.
    pub peers: usize,
    pub variant: String,
    /// Its files' hash: what the average names it by.
    pub hash: String,
    /// Its rig's name, or "unknown rig".
    pub rig_name: String,
    /// Its levelled curve for the chart: every 2nd grid point, to 0.01 dB (`CmpAnswer::f` holds their frequencies).
    pub vals: Vec<f64>,
}

/// The answer of a search (cmp_search).
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[ts(rename = "CmpAnswer")]
pub struct Answer {
    /// The model searched for (the fuller name of an entry when the search was done again with it).
    pub query: String,
    pub target: String,
    pub target_rig: Option<String>,
    pub target_rig_name: Option<String>,
    /// How the target's rig was known ("from its name", "selected by you" …).
    pub how: String,
    /// Best first.
    pub items: Vec<Item>,
    /// "<name> (<source>): <why>" for each one that couldn't be loaded.
    pub errors: Vec<String>,
    /// A note over the list, or "".
    pub note: String,
    /// The chart's frequencies: every 2nd grid point, to 0.01 Hz.
    pub f: Vec<f64>,
    /// Entries the app can't download, with their links.
    pub links: Vec<Link>,
}

/// The model and the target's rig Other measurements opens with (cmp_query).
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[ts(rename = "CmpQuery")]
pub struct Query {
    pub query: String,
    pub target: String,
    pub target_rig: Option<String>,
    pub how: String,
    /// {key: name} of the four rigs.
    pub rigs: IndexMap<String, String>,
}

/// A search asked for (cmp_search).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Ask<'a> {
    /// The model typed ("" or white space: the measurement in use's).
    pub query: &'a str,
    /// The device's name of the measurement in use (Make an EQ's inputs).
    pub device: &'a str,
    /// The target in use's file name ("" for none).
    pub target: &'a str,
    /// The target's rig as you chose it: a rig's key, "none" to ignore the rig, or None (or "") for Automatic.
    pub rig: Option<&'a str>,
    /// The search the window starts by itself: done again with an entry's fuller name when the measurement in use is
    /// a copy of it.
    pub auto: bool,
}

/// A measurement of the last comparison, kept for an average of some of them.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Kept {
    pub(crate) name: String,
    pub(crate) source: String,
    pub(crate) rig: Option<String>,
    /// Levelled, on the grid.
    pub(crate) vals: Vec<f64>,
}

/// Other measurements of this model: one for the app, shared by every window. It keeps the last comparison's
/// measurements for an average of some of them.
#[derive(Default)]
pub struct Compare {
    pub(crate) last: Mutex<IndexMap<String, Kept>>,
}

pub(crate) fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// The places on the grid of the points from `lo` to `hi` Hz (both counted).
fn band(lo: f64, hi: f64) -> std::ops::Range<usize> {
    let f = curves::grid::grid();
    let start = f.partition_point(|x| *x < lo);
    let end = f.partition_point(|x| *x <= hi);
    start..end.max(start)
}

/// Make an EQ's curve settings (the settings' "site"), the app's own where they are missing.
pub fn site_of(cfg: &Value) -> curves::Site {
    cfg.get("site").and_then(|s| pyjson::from_value(s.clone()).ok()).unwrap_or_default()
}

/// The words of a fault of the code (a panic) while one measurement loaded.
fn fault_words(fault: &(dyn std::any::Any + Send)) -> String {
    fault
        .downcast_ref::<String>()
        .cloned()
        .or_else(|| fault.downcast_ref::<&str>().map(|s| (*s).to_owned()))
        .unwrap_or_else(|| "a fault of the code".to_owned())
}

/// A download's error as Python's str() of it said it after the measurement's name.
fn download_words(e: &DownloadError) -> String {
    match e {
        // (a KeyError: str() gives the missing key's repr)
        DownloadError::Missing(part) => words::repr(part),
        other => other.to_string(),
    }
}

/// A measurement's files read: their curve (curves' preview), hash, channels, points and frequencies.
pub fn load(site: &curves::Site, paths: &[PathBuf]) -> Result<Loaded, String> {
    let mut texts = Vec::with_capacity(paths.len());
    for p in paths {
        texts.push(files::read_fr(p).map_err(|e| words::os_words(&e, Call::Open, p))?);
    }
    let none = Sniff { points: 0, fmin: 0.0, fmax: 0.0 };
    let info: Vec<Sniff> = texts.iter().map(|t| library::sniff_text(t).unwrap_or(none)).collect();
    let channels: BTreeSet<char> =
        paths.iter().filter_map(|p| channel_of(ntpath::splitext(ntpath::basename(&p.to_string_lossy())).0)).collect();
    let refs: Vec<&str> = texts.iter().map(String::as_str).collect();
    let vals = curves::preview_curve(site, &refs).map_err(|e| e.to_string())?;
    let mut sorted = refs.clone();
    sorted.sort_unstable();
    let hash: String = Sha1::digest(sorted.concat().as_bytes()).iter().map(|b| format!("{b:02x}")).collect();
    // (Python's min() and max(): a later value only when it is smaller, or larger)
    let Some(first) = info.first() else { return Err("min() arg is an empty sequence".to_owned()) };
    Ok(Loaded {
        hash,
        vals,
        n_files: paths.len(),
        channels: channels.into_iter().collect(),
        points: info.iter().map(|i| i.points).fold(first.points, u64::min),
        fmin: info.iter().map(|i| i.fmin).fold(first.fmin, |m, x| if x < m { x } else { m }),
        fmax: info.iter().map(|i| i.fmax).fold(first.fmax, |m, x| if x > m { x } else { m }),
    })
}

/// One candidate fetched (a database's entry downloaded, or a copy from before used) and read.
fn fetch_one(w: &World<'_>, site: &curves::Site, c: &Candidate) -> Outcome {
    let paths: Vec<PathBuf> = match c.src {
        Src::Db => match w.downloads.download(&c.id, &library::points) {
            Ok((paths, _)) => paths,
            Err(DownloadError::ListOnly(lo)) => return Outcome::ListOnly(lo.id),
            Err(e) => return Outcome::Failed(download_words(&e)),
        },
        Src::Pc => c.files.iter().map(PathBuf::from).collect(),
    };
    match load(site, &paths) {
        Ok(l) => Outcome::Loaded(l),
        Err(words) => Outcome::Failed(words),
    }
}

/// Every candidate fetched and read, 6 at a time; each one's outcome in the candidates' order. None when `stop` was
/// set: nothing more is downloaded once it is.
pub fn fetch_all(w: &World<'_>, site: &curves::Site, cands: &[Candidate], stop: &AtomicBool) -> Option<Vec<Outcome>> {
    let next = AtomicUsize::new(0);
    let slots: Vec<Mutex<Option<Outcome>>> = cands.iter().map(|_| Mutex::new(None)).collect();
    std::thread::scope(|scope| {
        for _ in 0..AT_A_TIME.min(cands.len()) {
            scope.spawn(|| {
                loop {
                    if stop.load(Ordering::SeqCst) {
                        break;
                    }
                    let i = next.fetch_add(1, Ordering::SeqCst);
                    let Some(c) = cands.get(i) else { break };
                    // (one bad entry shouldn't stop the rest: a fault of the code is that entry's error)
                    let got = catch_unwind(AssertUnwindSafe(|| fetch_one(w, site, c)))
                        .unwrap_or_else(|fault| Outcome::Failed(fault_words(fault.as_ref())));
                    *lock(&slots[i]) = Some(got);
                }
            });
        }
    });
    if stop.load(Ordering::SeqCst) {
        return None;
    }
    Some(
        slots
            .into_iter()
            .map(|s| s.into_inner().unwrap_or_else(|e| e.into_inner()))
            .map(|o| o.unwrap_or_else(|| Outcome::Failed("not loaded".to_owned())))
            .collect(),
    )
}

/// The target's rig and how it was known: as you chose it ("none": not known), else from the target itself.
fn target_of(rigs: &Rigs, target: &str, chosen: Option<&str>) -> (Option<String>, String) {
    match chosen.filter(|r| !r.is_empty()) {
        Some(NO_RIG) => (None, SELECTED_BY_YOU.to_owned()),
        Some(r) => (Some(r.to_owned()), SELECTED_BY_YOU.to_owned()),
        None => {
            let t = rigs.target_rig(target, &rigs.sources());
            (t.rig, t.how)
        }
    }
}

/// A measurement while it is ranked.
struct Ranked {
    cand: Candidate,
    got: Loaded,
    also: Vec<String>,
    peers: usize,
    dev: Option<f64>,
    bass: Option<f64>,
    score: f64,
    reasons: Vec<Reason>,
}

/// The chart's frequencies: every 2nd grid point, to 0.01 Hz.
fn chart_f() -> Vec<f64> {
    curves::grid::grid().iter().step_by(2).map(|f| eqtext::py::round(*f, 2)).collect()
}

impl Compare {
    pub fn new() -> Compare {
        Compare::default()
    }

    /// The model and the target's rig that Other measurements opens with: the measurement in use's device without
    /// its channel and seating words and a "(source)" at its end; the target's rig and how it was known.
    pub fn query(rigs: &Rigs, device: &str, target: &str) -> Query {
        let t = rigs.target_rig(target, &rigs.sources());
        Query {
            query: clean_query(device),
            target: target.to_owned(),
            target_rig: t.rig,
            how: t.how,
            rigs: rig_names(),
        }
    }

    /// A search of Other measurements (service.compare_run): the model typed, else the measurement in use's; refused
    /// while the online lists load; with `auto`, done again with the fuller name of the database entry that the
    /// measurement in use is a copy of ("GATe Wide" is listener800's "Truthear GATe (Wide Bore Tips)"), and without
    /// the name's brackets when it found nothing but the measurement in use ("Buds Pro 2 (Codec_ AAC, ANC_ On)").
    pub fn search(&self, w: &World<'_>, cfg: &Value, ask: &Ask<'_>, stop: &AtomicBool) -> Result<Answer, CompareError> {
        let typed = words::strip(ask.query);
        let query = if typed.is_empty() { clean_query(ask.device) } else { typed.to_owned() };
        if query.is_empty() {
            return Err(CompareError::Words(ENTER_A_MODEL.to_owned()));
        }
        if w.downloads.lists().status().loading {
            return Err(CompareError::Words(LISTS_NOT_READY.to_owned()));
        }
        let mut found = self.compare(w, cfg, &query, ask.target, ask.rig, stop)?;
        if !ask.auto {
            return Ok(found);
        }
        let own = found.items.iter().find(|c| c.also.iter().any(|a| a == IN_THE_APP) && c.src == Src::Db);
        if let Some(better) = own.map(|c| clean_query(&c.name))
            && !better.is_empty()
            && words::lower(&better) != words::lower(&query)
        {
            found = self.compare(w, cfg, &better, ask.target, ask.rig, stop)?;
        }
        let yours = |c: &Item| c.source == IN_THE_APP || c.also.iter().any(|a| a == IN_THE_APP);
        if found.items.len() <= 1 && found.items.iter().all(yours) && found.errors.is_empty() {
            let bare = without_brackets(&found.query);
            if !bare.is_empty() && bare != found.query {
                let wider = self.compare(w, cfg, &bare, ask.target, ask.rig, stop)?;
                let count = |a: &Answer| a.items.len() + a.links.len() + a.errors.len();
                if count(&wider) > count(&found) {
                    found = wider;
                }
            }
        }
        Ok(found)
    }

    /// Every measurement of the model (candidates), downloaded and read 6 at a time, levelled together and ranked
    /// for the target. `rig`: the target's rig as you chose it (None: worked out from the target).
    pub fn compare(
        &self,
        w: &World<'_>,
        cfg: &Value,
        query: &str,
        target: &str,
        rig: Option<&str>,
        stop: &AtomicBool,
    ) -> Result<Answer, CompareError> {
        let mut links = Vec::new();
        let cands = candidates(w, query, LIMIT, &mut links);
        if cands.is_empty() {
            // (no note: the list says "No downloadable results …", and the links line names what it can't download)
            let (target_rig, how) = target_of(w.rigs, target, rig);
            return Ok(Answer {
                query: query.to_owned(),
                target: target.to_owned(),
                target_rig_name: target_rig.as_deref().and_then(rig_name).map(str::to_owned),
                target_rig,
                how,
                items: Vec::new(),
                errors: Vec::new(),
                note: String::new(),
                f: chart_f(),
                links,
            });
        }
        let outcomes = fetch_all(w, &site_of(cfg), &cands, stop).ok_or(CompareError::Stopped)?;
        let mut found = Vec::new();
        let mut errors = Vec::new();
        for (c, o) in cands.into_iter().zip(outcomes) {
            match o {
                Outcome::Loaded(l) => found.push((c, l)),
                // (its database refused the download: listed with its link, as the others)
                Outcome::ListOnly(id) => match w.downloads.lists().item(&id) {
                    Ok(e) => links.push(link_of(w.rigs, &e)),
                    Err(why) => errors.push(format!("{} ({}): {why}", c.name, c.source)),
                },
                Outcome::Failed(why) => errors.push(format!("{} ({}): {why}", c.name, c.source)),
            }
        }
        Ok(self.ranked(w.rigs, cfg, query, target, rig, found, errors, links))
    }

    /// The loaded measurements ranked for the target (the comparison after its downloads); they become the last
    /// comparison's, for an average.
    #[allow(clippy::too_many_arguments)]
    pub fn ranked(
        &self,
        rigs: &Rigs,
        cfg: &Value,
        query: &str,
        target: &str,
        rig: Option<&str>,
        found: Vec<(Candidate, Loaded)>,
        errors: Vec<String>,
        links: Vec<Link>,
    ) -> Answer {
        let (target_rig, how) = target_of(rigs, target, rig);
        let tgt = target_rig.as_deref();
        // (the same file in several places, a database's copy in the app or on this PC, counts once)
        let mut items: Vec<Ranked> = Vec::new();
        for (cand, got) in found {
            if let Some(first) = items.iter_mut().find(|c| c.got.hash == got.hash) {
                first.also.push(cand.source);
                continue;
            }
            items.push(Ranked {
                cand,
                got,
                also: Vec::new(),
                peers: 0,
                dev: None,
                bass: None,
                score: 0.0,
                reasons: Vec::new(),
            });
        }
        let mid = band(LEVEL_BAND.0, LEVEL_BAND.1);
        for c in &mut items {
            let level = mean(c.got.vals.get(mid.clone()).unwrap_or_default());
            for v in &mut c.got.vals {
                *v -= level;
            }
        }
        // (each rig's measurements, in the order their rigs are first met; those of no known rig together)
        let mut groups: IndexMap<Option<String>, Vec<usize>> = IndexMap::new();
        for (i, c) in items.iter().enumerate() {
            groups.entry(c.cand.rig.key.clone()).or_default().push(i);
        }
        let (body, bass) = (band(BODY_BAND.0, BODY_BAND.1), band(BASS_BAND.0, BASS_BAND.1));
        for (key, members) in &groups {
            for &i in members {
                items[i].peers = members.len() - 1;
                if members.len() < 2 || key.is_none() {
                    continue;
                }
                // (a pair: the other one)
                let others: Vec<&[f64]> =
                    members.iter().filter(|&&o| o != i).map(|&o| items[o].got.vals.as_slice()).collect();
                let med = median_rows(&others);
                let vals = &items[i].got.vals;
                let part = |r: &std::ops::Range<usize>| -> Vec<f64> {
                    r.clone().filter_map(|j| Some(vals.get(j)? - med.get(j)?)).collect()
                };
                let squares: Vec<f64> = part(&body).iter().map(|d| d * d).collect();
                let (dev, low) = (mean(&squares).sqrt(), mean(&part(&bass)));
                items[i].dev = Some(dev);
                items[i].bass = Some(low);
            }
        }
        let enabled = rigs::convert_enabled(cfg);
        let target_name = ntpath::basename(target);
        let mut convs: Vec<Option<Expected>> = Vec::with_capacity(items.len());
        for c in &mut items {
            let meas = c.cand.rig.key.as_deref();
            let conv = tgt.map(|t| {
                let device = rigs.data().device_kind(meas, Some(t), target_name, &c.cand.site);
                rigs.data().expected_rig_error(&device, Some(t), meas, c.cand.unit.as_deref(), enabled)
            });
            let facts = Facts {
                rig: meas,
                sure: c.cand.rig.sure,
                source: &c.cand.source,
                conv,
                dev: c.dev,
                peers: c.peers,
                bass: c.bass,
                n_files: c.got.n_files,
                fmin: c.got.fmin,
                fmax: c.got.fmax,
                points: c.got.points,
                channels: &c.got.channels,
            };
            (c.score, c.reasons) = score(&facts, tgt);
            convs.push(conv);
        }
        let mut order: Vec<usize> = (0..items.len()).collect();
        // (stable: of equal scores, the first found first)
        order.sort_by(|&a, &b| items[b].score.total_cmp(&items[a].score));
        let same = items.iter().filter(|c| tgt.is_some() && c.cand.rig.key.as_deref() == tgt).count();
        // (only a change that is on adjusts the target: with Rig change off, the note says that nothing matches)
        let adjusted =
            convs.iter().flatten().filter(|x| matches!(x.how, How::Own | How::Rigs) && x.enabled == Some(true)).count();
        let ranked: Vec<Ranked> = {
            let mut slots: Vec<Option<Ranked>> = items.into_iter().map(Some).collect();
            order.iter().filter_map(|&i| slots[i].take()).collect()
        };
        let note = match tgt {
            // (each one of a database that refused the download: no note, as with nothing found)
            _ if ranked.is_empty() && !errors.is_empty() => NOTHING_LOADED.to_owned(),
            Some(t) if !ranked.is_empty() && same == 0 && adjusted > 0 => format!(
                "No measurements match your target rig ({}). Target adjusted for {adjusted} of them; see each card for \
                 remaining error.",
                name_of(t)
            ),
            Some(t) if !ranked.is_empty() && same == 0 => {
                let theirs = ranked[0].cand.rig.key.as_deref().filter(|k| !k.is_empty()).and_then(rig_name);
                format!(
                    "No measurements match your target rig ({}), causing errors above ~2 kHz. A target for {} will be \
                     more accurate.",
                    name_of(t),
                    theirs.unwrap_or("their rig")
                )
            }
            _ => String::new(),
        };
        {
            let mut last = lock(&self.last);
            last.clear();
            for c in &ranked {
                last.insert(
                    c.got.hash.clone(),
                    Kept {
                        name: c.cand.name.clone(),
                        source: c.cand.source.clone(),
                        rig: c.cand.rig.key.clone(),
                        vals: c.got.vals.clone(),
                    },
                );
            }
        }
        let items = ranked
            .into_iter()
            .map(|c| Item {
                src: c.cand.src,
                id: c.cand.id,
                name: c.cand.name,
                source: c.cand.source,
                site: c.cand.site,
                rig_name: c.cand.rig.key.as_deref().and_then(rig_name).unwrap_or(UNKNOWN_RIG).to_owned(),
                rig: c.cand.rig.key,
                sure: c.cand.rig.sure,
                n_files: c.got.n_files,
                channels: c.got.channels,
                points: c.got.points,
                dev: c.dev,
                bass: c.bass,
                score: c.score,
                reasons: c.reasons,
                also: c.also,
                peers: c.peers,
                variant: c.cand.variant,
                hash: c.got.hash,
                vals: c.got.vals.iter().step_by(2).map(|v| eqtext::py::round(*v, 2)).collect(),
            })
            .collect();
        Answer {
            query: query.to_owned(),
            target: target.to_owned(),
            target_rig_name: tgt.and_then(rig_name).map(str::to_owned),
            target_rig,
            how,
            items,
            errors,
            note,
            f: chart_f(),
            links,
        }
    }
}
