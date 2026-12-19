//! The session: one temporary folder per test binary (tests\helpers\session.py's, rebuilt for Rust).
//!
//! %TEMP%\aeq-rust-tests-<process>-<n> holds owner.lock (held open with no sharing while the binary runs), owner.txt
//! (the process and its start, and "kept" for a folder kept on purpose), tmp\, home\ (Documents, Downloads,
//! Desktop, Music, AppData\Roaming, AppData\Local), apo\config\ (the stand-in Equalizer APO folder), old\ (where EQ
//! Switcher's stand-in settings would be: never there), t\ (each test's own folder) and, on first ask, AutoEQ Studio\
//! (the studio). Every path is spelled the long way.
//!
//! A test binary has no end to clean up at: its folder is deleted by the next binary's sweep once its owner.lock is
//! free (the binary ended, however it ended). AUTOEQSTUDIO_KEEP_TEST_FOLDER=1 keeps it: its owner.txt then says
//! "kept", and no sweep deletes it (delete it yourself when done). What's left of a folder a sweep couldn't delete
//! completely (no owner.txt any more) is deleted once nobody has touched it for a day.

use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use base::files::{self, RETRIES};
use base::guard;
use base::places::{Env, Places, System};
use base::pyjson::{self, Value};

use crate::{SAMPLE_DEVICE, SAMPLE_TARGET, apo, samples};

/// The start of every session folder's name (only folders named so are ever swept).
pub const PREFIX: &str = "aeq-rust-tests-";
/// The word owner.txt holds for a folder kept on purpose.
pub const KEPT: &str = "kept";
/// A session folder without owner.txt, untouched this long, is left over.
pub const NO_OWNER_AFTER: Duration = Duration::from_secs(24 * 3600);
/// The variable that keeps the session folder after the run ("1").
pub const KEEP_VAR: &str = "AUTOEQSTUDIO_KEEP_TEST_FOLDER";

pub struct Session {
    /// The session folder.
    pub root: PathBuf,
    /// root\tmp: the TEMP of the stand-in variables.
    pub tmp: PathBuf,
    /// root\home: the stand-in home.
    pub home: PathBuf,
    pub documents: PathBuf,
    pub downloads: PathBuf,
    pub appdata: PathBuf,
    pub localappdata: PathBuf,
    /// root\apo\config: the stand-in Equalizer APO config folder (config.txt, EarPods.txt, Samson.txt).
    pub apo_config: PathBuf,
    /// root\old\settings.json: EQ Switcher's settings, never there.
    pub old_settings: PathBuf,
    /// root\AutoEQ Studio: the studio (made by `studio()`).
    pub studio: PathBuf,
    /// studio\data.
    pub data: PathBuf,
    /// The TEMP folder the binary started with (the guard never lets a test write there).
    pub real_temp: PathBuf,
    studio_made: OnceLock<Result<(), String>>,
    folders: AtomicUsize,
    _lock: File,
}

static SESSION: OnceLock<Session> = OnceLock::new();

/// The session of this test binary, made on first ask (with the write guard turned on). The test that asks has set the
/// guard up: a write of it that the guard refuses fails it (at its end when its checks are open, else there and
/// then: see checks::stops).
pub fn session() -> &'static Session {
    let session = SESSION.get_or_init(|| {
        Session::prepare().unwrap_or_else(|e| panic!("the test session couldn't be made: {e}"))
    });
    crate::checks::note_guarded();
    session
}

/// What owner.txt holds: this process's id and when it started (seconds since 1970), and "kept" for a folder kept
/// on purpose.
pub fn owner_line(kept: bool) -> String {
    static STARTED: OnceLock<u64> = OnceLock::new();
    let started = STARTED.get_or_init(|| {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs())
    });
    format!(
        "{} {started}{}\n",
        std::process::id(),
        if kept {
            format!(" {KEPT}")
        } else {
            String::new()
        }
    )
}

fn keep_asked() -> bool {
    std::env::var(KEEP_VAR).is_ok_and(|v| v == "1")
}

/// A session folder's owner.txt made to say "kept" (other runs' sweeps leave the folder alone then).
pub fn mark_kept(root: &Path) -> std::io::Result<()> {
    let owner = root.join("owner.txt");
    let mut words: Vec<String> = files::read(&owner)
        .map(|t| t.split_whitespace().map(str::to_owned).collect())
        .unwrap_or_default();
    if words.iter().skip(2).any(|w| w == KEPT) {
        return Ok(());
    }
    if words.len() < 2 {
        words = owner_line(false)
            .split_whitespace()
            .map(str::to_owned)
            .collect();
    }
    words.truncate(2);
    words.push(KEPT.to_owned());
    files::write_atomic(&owner, format!("{}\n", words.join(" ")).as_bytes())
}

fn untouched_for(path: &Path) -> Duration {
    std::fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| SystemTime::now().duration_since(t).ok())
        .unwrap_or(Duration::ZERO)
}

/// Whether another session's owner still runs: its owner.lock is held open (Windows refuses to open it: a sharing
/// violation). A folder whose lock can be opened, or has none, is its owner's no more.
fn owner_runs(folder: &Path) -> bool {
    match File::open(folder.join("owner.lock")) {
        Ok(_) => false,
        Err(e) => e.raw_os_error() == Some(32),
    }
}

/// The session folders in `folder` that nobody needs any more, deleted. Only folders named aeq-rust-tests-* (only
/// ones the tests made), and of those: one whose owner has ended (its owner.lock free); one with no owner.txt that
/// nobody has touched for a day. Never one kept on purpose ("kept" in its owner.txt), a newer one without owner.txt
/// (a session being made), nor one whose owner.txt can't be read now. Read-only files inside go too. Returns the
/// folders deleted. (The write guard applies: a test sweeps only folders inside its session.)
pub fn sweep_stale(folder: &Path) -> Vec<PathBuf> {
    sweep(folder, false)
}

/// sweep_stale; with `in_temp` (a new session's sweep of TEMP, the one place outside its session a test binary
/// deletes in), the guard allows each folder only while it is deleted.
fn sweep(folder: &Path, in_temp: bool) -> Vec<PathBuf> {
    let mut gone = Vec::new();
    let Ok(entries) = std::fs::read_dir(folder) else {
        return gone;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if !name.starts_with(PREFIX) || !path.is_dir() {
            continue;
        }
        let owner = path.join("owner.txt");
        if !owner.exists() {
            if untouched_for(&path) < NO_OWNER_AFTER {
                continue;
            }
        } else {
            let Ok(text) = files::read(&owner) else {
                continue;
            };
            if text.split_whitespace().skip(2).any(|w| w == KEPT) || owner_runs(&path) {
                continue;
            }
        }
        let removed = if in_temp {
            guard::allowed_while(&path, || files::remove_tree(&path))
        } else {
            files::remove_tree(&path)
        };
        if removed.is_ok() && !path.exists() {
            gone.push(path);
        }
    }
    gone
}

/// Windows' answers for the session: Documents and Downloads in the stand-in home, no Equalizer APO in the registry
/// (tests give APO's folder by AUTOEQSTUDIO_APO_CONFIG).
#[derive(Clone, Debug, Default)]
pub struct StandIns {
    pub documents: Option<String>,
    pub downloads: Option<String>,
    pub apo: Option<(String, Option<String>)>,
}

impl System for StandIns {
    fn documents(&self) -> Option<String> {
        self.documents.clone()
    }
    fn downloads(&self) -> Option<String> {
        self.downloads.clone()
    }
    fn apo_keys(&self) -> Option<(String, Option<String>)> {
        self.apo.clone()
    }
}

/// An error of the session's making, with what it was making.
fn say(what: &'static str) -> impl Fn(std::io::Error) -> String {
    move |e| format!("{what}: {e}")
}

fn text(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}

impl Session {
    fn prepare() -> Result<Session, String> {
        let real_temp = guard::long_path(&std::env::temp_dir());
        let mut n = 0;
        let root = loop {
            let candidate = real_temp.join(format!("{PREFIX}{}-{n}", std::process::id()));
            if !candidate.exists() {
                break candidate;
            }
            n += 1;
        };
        // (the guard on before anything is written, the session's own files too)
        install_guard(&root, &real_temp);
        sweep(&real_temp, true);
        files::make_folder(&root).map_err(say("the session folder"))?;
        // (the lock first, then owner.txt: a sweep that finds owner.txt finds its lock held)
        let lock = files::open_exclusive(&root.join("owner.lock")).map_err(say("owner.lock"))?;
        files::write_atomic(&root.join("owner.txt"), owner_line(keep_asked()).as_bytes())
            .map_err(say("owner.txt"))?;
        if keep_asked() {
            eprintln!(
                "The test folder is kept ({KEEP_VAR}=1; delete it yourself when done): {}",
                root.display()
            );
        }
        let home = root.join("home");
        for sub in [
            "Downloads",
            "Documents",
            "Desktop",
            "Music",
            "AppData\\Roaming",
            "AppData\\Local",
        ] {
            files::make_folder(&home.join(sub)).map_err(say("the stand-in home"))?;
        }
        let tmp = root.join("tmp");
        files::make_folder(&tmp).map_err(say("tmp"))?;
        let apo_config = root.join("apo").join("config");
        files::make_folder(&apo_config).map_err(say("the stand-in APO folder"))?;
        for (name, bytes) in [
            ("config.txt", apo::CONFIG.to_vec()),
            ("EarPods.txt", apo::EARPODS.to_vec()),
            ("Samson.txt", apo::samson()),
        ] {
            files::write_atomic(&apo_config.join(name), &bytes)
                .map_err(say("the stand-in APO files"))?;
        }
        files::make_folder(&root.join("old")).map_err(say("old"))?;
        let studio = root.join("AutoEQ Studio");
        let session = Session {
            tmp,
            documents: home.join("Documents"),
            downloads: home.join("Downloads"),
            appdata: home.join("AppData").join("Roaming"),
            localappdata: home.join("AppData").join("Local"),
            home,
            apo_config,
            old_settings: root.join("old").join("settings.json"),
            data: studio.join("data"),
            studio,
            real_temp,
            root,
            studio_made: OnceLock::new(),
            folders: AtomicUsize::new(0),
            _lock: lock,
        };
        crate::checks::log_line(&Value::Dict(
            [
                ("event".to_owned(), Value::from("session")),
                ("pid".to_owned(), Value::Int(i64::from(std::process::id()))),
                ("root".to_owned(), Value::from(text(&session.root))),
            ]
            .into_iter()
            .collect(),
        ));
        Ok(session)
    }

    /// The stand-in variables (as tests\helpers\session.py set them), for `Places::locate` and anything that reads
    /// variables: every folder inside the session.
    pub fn env(&self) -> Env {
        let mut pairs = vec![
            ("USERPROFILE", text(&self.home)),
            ("APPDATA", text(&self.appdata)),
            ("LOCALAPPDATA", text(&self.localappdata)),
            ("TEMP", text(&self.tmp)),
            ("TMP", text(&self.tmp)),
            ("AUTOEQSTUDIO_ROOT", text(&self.studio)),
            ("AUTOEQSTUDIO_DATA", text(&self.data)),
            ("AUTOEQSTUDIO_DOCUMENTS", text(&self.documents)),
            ("AUTOEQSTUDIO_DOWNLOADS", text(&self.downloads)),
            ("AUTOEQSTUDIO_APO_CONFIG", text(&self.apo_config)),
            ("AUTOEQSTUDIO_OLD_SETTINGS", text(&self.old_settings)),
        ];
        if let Ok(user) = std::env::var("USERNAME") {
            pairs.push(("USERNAME", user));
        }
        Env::from_pairs(pairs)
    }

    /// Windows' answers for the session (StandIns): Documents and Downloads in the stand-in home.
    pub fn system(&self) -> StandIns {
        StandIns {
            documents: Some(text(&self.documents)),
            downloads: Some(text(&self.downloads)),
            apo: None,
        }
    }

    /// Every place of the studio under the stand-in variables.
    pub fn places(&self) -> Places {
        Places::locate(
            &self.env(),
            &self.studio.join("app"),
            &self.studio,
            &self.system(),
        )
    }

    /// A new empty folder for one test (as pytest's tmp_path): root\t\<n>-<name>.
    pub fn folder(&self, name: &str) -> PathBuf {
        let n = self.folders.fetch_add(1, Ordering::SeqCst);
        let path = self.root.join("t").join(format!(
            "{n:03}-{}",
            files::safe_name(name, "test", 60, false)
        ));
        files::make_folder(&path)
            .unwrap_or_else(|e| panic!("a test's folder {}: {e}", path.display()));
        path
    }

    /// The studio, made on first ask: the samples, the sample target in Targets, the sample device's measurements
    /// in Measurements, the small database lists in data\eq\cache stamped now (so nothing refreshes), and the EQ
    /// part's settings pointing This PC's search at the studio's samples.
    pub fn studio(&self) -> &Path {
        let made = self
            .studio_made
            .get_or_init(|| self.make_studio().map_err(|e| e.to_string()));
        if let Err(e) = made {
            panic!("the studio couldn't be made: {e}");
        }
        &self.studio
    }

    fn make_studio(&self) -> std::io::Result<()> {
        let samples_copy = self.studio.join("samples");
        copy_tree(&samples(), &samples_copy)?;
        let targets = self.studio.join("Targets");
        files::make_folder(&targets)?;
        files::copy_atomic(
            &samples().join("targets").join(SAMPLE_TARGET),
            &targets.join(SAMPLE_TARGET),
            RETRIES,
        )?;
        copy_tree(
            &samples().join("measurements").join(SAMPLE_DEVICE),
            &self.studio.join("Measurements"),
        )?;
        let cache = self.data.join("eq").join("cache");
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0.0, |d| d.as_secs_f64());
        let lists = Path::new(env!("CARGO_MANIFEST_DIR")).join("lists");
        for name in ["databases.json", "squigsites.json"] {
            let mut value =
                pyjson::loads(&files::read(&lists.join(name))?).map_err(std::io::Error::other)?;
            if let Value::Dict(d) = &mut value {
                if name == "databases.json" {
                    for entry in d.values_mut() {
                        if let Value::Dict(site) = entry {
                            site.insert("time".to_owned(), Value::Float(now));
                        }
                    }
                } else {
                    d.insert("time".to_owned(), Value::Float(now));
                }
            }
            files::write_json(&cache.join(name), &value, Some(1))?;
        }
        let mut library = pyjson::Dict::new();
        library.insert(
            "folders".to_owned(),
            Value::List(vec![Value::from(text(&samples_copy))]),
        );
        let mut settings = pyjson::Dict::new();
        settings.insert("library".to_owned(), Value::Dict(library));
        files::write_json(
            &self.data.join("eq").join("settings.json"),
            &Value::Dict(settings),
            Some(2),
        )
    }
}

/// A folder copied with everything in it, each file whole (copy_atomic).
fn copy_tree(src: &Path, dst: &Path) -> std::io::Result<()> {
    files::make_folder(dst)?;
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        let to = dst.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_tree(&entry.path(), &to)?;
        } else {
            files::copy_atomic(&entry.path(), &to, RETRIES)?;
        }
    }
    Ok(())
}

/// Whether a folder is a test session's folder or inside one (by the name only test sessions have).
fn in_a_session(path: &Path) -> bool {
    guard::long_path(path).ancestors().any(|a| {
        a.file_name()
            .is_some_and(|n| n.to_string_lossy().starts_with(PREFIX))
    })
}

/// The guard on: the session folder allowed, and the run's check log and output folder (a log put straight in a
/// folder that holds much else, TEMP, the home or the project, allows only its own file; such an output folder
/// allows nothing). A test process that another test started also gets the folders its parent gave it in
/// AUTOEQSTUDIO_TEST_ROOTS, each only when it is inside a test session's folder. A refusal no test said fails the
/// binary at its end.
fn install_guard(root: &Path, real_temp: &Path) {
    let broad: Vec<String> = [
        Some(real_temp.to_path_buf()),
        std::env::var_os("USERPROFILE").map(PathBuf::from),
        Some(crate::project()),
    ]
    .into_iter()
    .flatten()
    .map(|p| guard::long_form(&p))
    .collect();
    guard::install(&[root], Some(crate::checks::stops));
    crate::checks::say_what_is_left_at_the_end();
    if let Some(log) = crate::checks::log_path() {
        let folder = log.parent().map(Path::to_path_buf).unwrap_or_default();
        guard::allow(if broad.contains(&guard::long_form(&folder)) {
            log
        } else {
            &folder
        });
    }
    if let Some(out) = std::env::var_os("AUTOEQSTUDIO_TEST_OUT").map(PathBuf::from)
        && !broad.contains(&guard::long_form(&out))
    {
        guard::allow(&out);
    }
    if let Some(given) = std::env::var_os(guard::TEST_ROOTS_VAR) {
        for r in given.to_string_lossy().split(';') {
            let r = Path::new(r.trim());
            if !r.as_os_str().is_empty() && in_a_session(r) {
                guard::allow(r);
            }
        }
    }
}
