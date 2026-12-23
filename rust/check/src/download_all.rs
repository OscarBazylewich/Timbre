//! Every curve of every online database that is on in the app's Sources, downloaded into the app's downloads folder, so that Find…
//! and Use have them all offline (1.7.17's app\tools\download_all.py; the owner's ask, 2026-10-09):
//!
//! ```text
//! cargo run -p check --release -- download-all [--only WORDS] [--dry-run]
//! ```
//!
//! It works on the installed app's own folders: the lists that the app has (a refresh is the app's: Find… › Sources),
//! and the app's own download, so the same files and names as Use. A whole copy from before is not fetched again: run
//! it again for what is new or failed. Kind to the websites: one entry at a time from each (each reviewer's
//! *.squig.link is one), a short wait between two, three websites at once. A database that lets no other program
//! download (marked so, or it refused a download in the last 7 days) is left out. What failed is in
//! data\download_all.log.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use base::clock::{Clock, SystemClock};
use base::files;
use base::places::{Env, Places};
use base::pyjson::{Dict, Value};
use databases::{DownloadError, Downloads, Entry, ListFiles, Lists, Site};
use net::Net;

use crate::cli::{self, DownloadOptions};
use crate::{installer, run};

/// The wait between two entries of one website, and how many websites are asked at the same time.
const PAUSE: Duration = Duration::from_millis(300);
const AT_ONCE: usize = 3;
/// A progress line each time this many entries are done.
const LINE_EACH: usize = 250;

pub fn main_with(args: &[String]) -> i32 {
    match cli::parse_download_all(args) {
        Ok(o) if o.help => {
            println!("{}", cli::DOWNLOAD_ALL_USAGE);
            0
        }
        Ok(o) => match of_the_installed_app(&o) {
            Ok(code) => code,
            Err(e) => {
                println!("{e}");
                1
            }
        },
        Err(e) => {
            eprintln!("check download-all: {e} (check download-all --help lists the options)");
            2
        }
    }
}

fn of_the_installed_app(o: &DownloadOptions) -> Result<i32, String> {
    let env = Env::from_process();
    let registry = Arc::new(winsys::registry::Windows);
    let places = Places::of_installed(&env, &winsys::folders::WindowsSystem::new(&env, registry.clone()));
    let version = installer::version(&run::own_project())?;
    let net = Net::with_windows_proxy(&version, winsys::proxy::windows_proxy(&*registry));
    println!("The downloads folder: {}", places.downloads.display());
    all(&places, &installer::temporary("aeqs-lists"), net, Arc::new(SystemClock), o, PAUSE, &|line| println!("{line}"))
}

/// The entries to download, by website, the longest first.
fn by_website(entries: &[Entry], only: &str) -> Vec<(String, Vec<Entry>)> {
    let only = only.to_lowercase();
    let mut at: HashMap<String, usize> = HashMap::new();
    let mut out: Vec<(String, Vec<Entry>)> = Vec::new();
    for e in entries {
        if e.link.is_some() || !format!("{} {}", e.site, e.site_url).to_lowercase().contains(&only) {
            continue;
        }
        let website = website(&e.site_url);
        let i = *at.entry(website.clone()).or_insert_with(|| {
            out.push((website, Vec::new()));
            out.len() - 1
        });
        out[i].1.push(e.clone());
    }
    out.sort_by_key(|(_, its)| std::cmp::Reverse(its.len()));
    out
}

/// An address's website: its host.
fn website(url: &str) -> String {
    let after = url.split_once("://").map_or(url, |(_, rest)| rest);
    after.split(['/', '?', '#']).next().unwrap_or(after).to_lowercase()
}

/// The app's lists file copied into a new temporary folder, which goes with this.
struct Copy(PathBuf);

impl Copy {
    fn of(lists: &Path, folder: &Path) -> Result<Copy, String> {
        let copy = Copy(folder.to_path_buf());
        files::make_folder(&copy.0).map_err(|e| format!("{}: {e}", copy.0.display()))?;
        if lists.is_file() {
            files::copy_atomic(lists, &copy.file(), 3).map_err(|e| format!("{}: {e}", lists.display()))?;
        }
        Ok(copy)
    }

    fn file(&self) -> PathBuf {
        self.0.join("databases.json")
    }
}

impl Drop for Copy {
    fn drop(&mut self) {
        let _ = files::remove_tree(&self.0);
    }
}

/// How far the downloads are, for every website's thread.
#[derive(Default)]
struct Count {
    got: AtomicUsize,
    failed: AtomicUsize,
    /// Entries of a website that refused a download on the way.
    refused: AtomicUsize,
}

impl Count {
    fn done(&self) -> usize {
        [&self.got, &self.failed, &self.refused].iter().map(|n| n.load(Ordering::SeqCst)).sum()
    }
}

/// The downloads of this copy's lists into its downloads folder, with a new folder `temporary` that is gone afterwards:
/// the exit code (0 also when some entries failed: they
/// are in the log, and the next run tries them again).
pub fn all(
    places: &Places,
    temporary: &Path,
    net: Net,
    clock: Arc<dyn Clock>,
    o: &DownloadOptions,
    pause: Duration,
    say: &(dyn Fn(&str) + Sync),
) -> Result<i32, String> {
    let own = ListFiles::in_folder(&places.cache);
    let kept = databases::load_cache(&own.lists);
    // (the lists are read from a copy: reading them can write them, and the app may be running. A refusal is still kept
    // where the app keeps it)
    let copy = Copy::of(&own.lists, temporary)?;
    let lists = Lists::new(ListFiles { lists: copy.file(), ..own }, net.clone(), clock);
    // (the app's own choice and names of the databases: the files are then where Use looks for them)
    let settings = files::read_json(&places.eq_settings).unwrap_or_else(|| Value::Dict(Dict::new()));
    let sites: Vec<Site> = lists.sites_for(&settings).into_iter().filter(|s| kept.contains_key(&s.url)).collect();
    if sites.is_empty() {
        return Err(format!(
            "No lists of the online databases in {}. Open Find… in Timbre while online, then try again.",
            places.cache.display()
        ));
    }
    // (offline: the lists as the app has them, of any age)
    net.set_offline(true);
    lists.refresh_now(&sites, false);
    let entries = lists.items();
    let work = by_website(&entries, &o.only);
    let todo: usize = work.iter().map(|(_, its)| its.len()).sum();
    say(&format!(
        "{} entries in {} databases; {} left out (their website lets no other program download{}); {todo} to get, \
         from {} websites.",
        entries.len(),
        sites.len(),
        entries.len() - todo,
        if o.only.is_empty() { "" } else { ", or not of --only" },
        work.len()
    ));
    if o.dry_run {
        for (website, its) in work.iter().take(20) {
            say(&format!("  {:6}  {website}", its.len()));
        }
        return Ok(0);
    }
    net.set_offline(false);
    let downloads = Downloads::new(lists, places.downloads.clone());
    let (count, log_lock, start) = (Count::default(), Mutex::new(()), Instant::now());
    files::make_folder(&places.data).map_err(|e| format!("{}: {e}", places.data.display()))?;
    let log = places.data.join("download_all.log");
    // (emptied first: a log of an earlier run would tell of entries that come now)
    files::write_atomic(&log, b"").map_err(|e| format!("{}: {e}", log.display()))?;
    let failed = |it: &Entry, why: &str| {
        let line = format!("{} · {}: {why}", it.site, it.name);
        say(&format!("Failed: {line}"));
        let _one_at_a_time = log_lock.lock().unwrap_or_else(|e| e.into_inner());
        if let Err(e) = files::append(&log, format!("{line}\n").as_bytes()) {
            say(&format!("{}: {e}", log.display()));
        }
    };
    let next = AtomicUsize::new(0);
    let one_website = |its: &[Entry]| {
        let mut refused = HashSet::new();
        for it in its {
            if refused.contains(&it.site_url) {
                count.refused.fetch_add(1, Ordering::SeqCst);
                continue;
            }
            match downloads.download(&it.id, &library::points) {
                Ok(_) => count.got.fetch_add(1, Ordering::SeqCst),
                Err(DownloadError::ListOnly(_)) => {
                    failed(it, "its website refused the download, so the rest of this database is left out");
                    refused.insert(it.site_url.clone());
                    count.refused.fetch_add(1, Ordering::SeqCst)
                }
                Err(e) => {
                    failed(it, &e.to_string());
                    count.failed.fetch_add(1, Ordering::SeqCst)
                }
            };
            let done = count.done();
            if done.is_multiple_of(LINE_EACH) {
                say(&progress(done, todo, start.elapsed()));
            }
            std::thread::sleep(pause);
        }
    };
    std::thread::scope(|s| {
        for _ in 0..AT_ONCE.min(work.len()) {
            s.spawn(|| {
                while let Some((_, its)) = work.get(next.fetch_add(1, Ordering::SeqCst)) {
                    one_website(its);
                }
            });
        }
    });
    let [got, failed, refused] = [&count.got, &count.failed, &count.refused].map(|n| n.load(Ordering::SeqCst));
    say(&format!(
        "Done: {got} entries downloaded or already there, {failed} failed, {refused} refused by their website."
    ));
    if failed + refused > 0 {
        say(&format!("What failed is in {}. Run it again to try those again.", log.display()));
    }
    Ok(0)
}

fn progress(done: usize, todo: usize, so_far: Duration) -> String {
    let left = so_far.as_secs_f64() / done.max(1) as f64 * (todo - done) as f64;
    format!("{done} of {todo}, about {} to go", minutes(left))
}

fn minutes(seconds: f64) -> String {
    let m = (seconds / 60.0).ceil() as u64;
    if m < 60 { format!("{m} min") } else { format!("{} h {} min", m / 60, m % 60) }
}
