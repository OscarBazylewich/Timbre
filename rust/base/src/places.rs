//! Where AutoEQ Studio's files are (app\paths.py, app\eq\paths.py and start.py's names): your files, the app's own,
//! the program, Equalizer APO's folders, the older apps it takes over from, and the one-copy channel and mutex.
//!
//! - Your files: Documents\AutoEQ Studio (Windows says where Documents is: it may be in OneDrive), or the folder
//!   chosen in Settings › Your files (settings.json's "files_folder"): Targets, Measurements, Saved EQs.
//! - Installed (installed.txt beside the program): settings, History and the log in %APPDATA%\AutoEQ Studio; what can
//!   be fetched again (downloads, caches) in %LOCALAPPDATA%\AutoEQ Studio. Run from its folder: data\ and downloads\
//!   in that folder. The test build (test-build.txt) has "AutoEQ Studio (test)" folders of its own.
//! - The tests' stand-ins: AUTOEQSTUDIO_ROOT (your files' folder, and data\ in it), AUTOEQSTUDIO_DATA (the data
//!   folder, your files in its files\), AUTOEQSTUDIO_DOCUMENTS and AUTOEQSTUDIO_DOWNLOADS (Windows' folders, whose own
//!   answers ignore a stand-in home), AUTOEQSTUDIO_APO_CONFIG and AUTOEQSTUDIO_APO_INSTALL (Equalizer APO's folders)
//!   and AUTOEQSTUDIO_OLD_SETTINGS (EQ Switcher's settings). An empty variable counts as not set.
//!
//! Worked out once, at start (`Places::locate`): a folder for your files chosen later counts after the restart that
//! Settings makes. Paths are joined as Python's os.path did, character for character (a folder given with a "\" at
//! its end or with "/" keeps it), so every place is the one 1.7.17 used.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::{files, pyjson, words};

pub const NAME: &str = "AutoEQ Studio";
pub const TEST_NAME: &str = "AutoEQ Studio (test)";
/// settings.json's key for the folder chosen in Settings › Your files.
pub const FILES_KEY: &str = "files_folder";
pub const TARGETS_NAME: &str = "Targets";
pub const MEASUREMENTS_NAME: &str = "Measurements";
pub const SAVED_EQS_NAME: &str = "Saved EQs";
/// EQ Switcher's folder in Equalizer APO's config folder.
pub const EQ_SWITCHER_FOLDER: &str = "EQ Switcher";
/// The marks beside the program: the installer's and the test build's.
pub const INSTALLED_MARK: &str = "installed.txt";
pub const TEST_BUILD_MARK: &str = "test-build.txt";

/// The variables the places read.
pub const VARS: &[&str] = &[
    "AUTOEQSTUDIO_ROOT",
    "AUTOEQSTUDIO_DATA",
    "AUTOEQSTUDIO_DOCUMENTS",
    "AUTOEQSTUDIO_DOWNLOADS",
    "AUTOEQSTUDIO_APO_CONFIG",
    "AUTOEQSTUDIO_APO_INSTALL",
    "AUTOEQSTUDIO_OLD_SETTINGS",
    "APPDATA",
    "LOCALAPPDATA",
    "USERPROFILE",
    "HOMEDRIVE",
    "HOMEPATH",
    "USERNAME",
    "TMPDIR",
    "TEMP",
    "TMP",
];

/// The variables the places are worked out from: a copy taken once (from this process at start, or made by a test,
/// which never sets the process's own: tests run side by side in threads).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Env(BTreeMap<String, String>);

impl Env {
    /// VARS as this process has them.
    pub fn from_process() -> Env {
        Env(VARS
            .iter()
            .filter_map(|&k| std::env::var(k).ok().map(|v| (k.to_owned(), v)))
            .collect())
    }

    pub fn from_pairs<K: Into<String>, V: Into<String>>(
        pairs: impl IntoIterator<Item = (K, V)>,
    ) -> Env {
        Env(pairs
            .into_iter()
            .map(|(k, v)| (k.into(), v.into()))
            .collect())
    }

    pub fn set(&mut self, name: &str, value: &str) {
        self.0.insert(name.to_owned(), value.to_owned());
    }

    pub fn remove(&mut self, name: &str) {
        self.0.remove(name);
    }

    /// A variable's value; an empty one counts as not set (as the app's Python tested them).
    pub fn get(&self, name: &str) -> Option<&str> {
        self.0
            .get(name)
            .map(String::as_str)
            .filter(|v| !v.is_empty())
    }

    /// A variable's value when it is there at all, empty or not.
    pub fn raw(&self, name: &str) -> Option<&str> {
        self.0.get(name).map(String::as_str)
    }

    /// The home folder as os.path.expanduser("~") gives it on Windows: USERPROFILE (even empty), else HOMEDRIVE and
    /// HOMEPATH, else "~" as it is.
    pub fn home(&self) -> String {
        if let Some(p) = self.raw("USERPROFILE") {
            return p.to_owned();
        }
        match self.raw("HOMEPATH") {
            Some(path) => nt_join_parts(self.raw("HOMEDRIVE").unwrap_or(""), path),
            None => "~".to_owned(),
        }
    }
}

/// What Windows says, for the places: winsys answers it in the app, a stand-in in tests.
pub trait System {
    /// Windows' Documents folder (it may have been moved, e.g. into OneDrive), or None when Windows doesn't say.
    fn documents(&self) -> Option<String>;
    /// Windows' Downloads folder, or None when Windows doesn't say.
    fn downloads(&self) -> Option<String>;
    /// Equalizer APO's values under HKLM\SOFTWARE\EqualizerAPO: InstallPath, and ConfigPath when there. None when
    /// the key or InstallPath isn't there (APO isn't installed).
    fn apo_keys(&self) -> Option<(String, Option<String>)>;
}

/// A System that says nothing: Documents falls back to the home's, no Downloads, no Equalizer APO.
pub struct Silent;

impl System for Silent {
    fn documents(&self) -> Option<String> {
        None
    }
    fn downloads(&self) -> Option<String> {
        None
    }
    fn apo_keys(&self) -> Option<(String, Option<String>)> {
        None
    }
}

/// What the places are worked out from (Places::work_out): the variables, the program's folder, its marks, the
/// folder chosen in Settings, Windows' answer for Documents, and which older apps' folders are beside the program.
pub struct Facts<'a> {
    pub env: &'a Env,
    pub program: &'a str,
    pub installed: bool,
    pub test_build: bool,
    /// settings.json's files_folder (read_chosen), None when none is chosen.
    pub chosen: Option<String>,
    /// Windows' answer for Documents (asked only when AUTOEQSTUDIO_DOCUMENTS isn't set).
    pub documents: Option<String>,
    /// Whether a folder of this name is beside the program's folder ("EQ Switcher", "AutoEQ Local").
    pub beside: &'a dyn Fn(&str) -> bool,
}

/// Every place, worked out once at start. The names are app\paths.py's (in lower case).
#[derive(Clone, Debug, PartialEq)]
pub struct Places {
    /// "AutoEQ Studio", or "AutoEQ Studio (test)" for the test build: the folders' names.
    pub name: &'static str,
    pub installed: bool,
    pub test_build: bool,
    /// The program's folder (samples\, first-start\ in it).
    pub program: PathBuf,
    /// settings.json, History, sources.json and the log are here.
    pub data: PathBuf,
    /// %LOCALAPPDATA%\AutoEQ Studio of an installed copy: downloads and caches.
    pub local: Option<PathBuf>,
    pub settings: PathBuf,
    pub log: PathBuf,
    /// Documents\AutoEQ Studio: your files' folder when none is chosen.
    pub default_files: PathBuf,
    /// Your files' folder.
    pub root: PathBuf,
    pub targets: PathBuf,
    pub measurements: PathBuf,
    pub saved_eqs: PathBuf,
    /// Which database each of your files came from (its rig).
    pub sources: PathBuf,
    pub cache: PathBuf,
    pub downloads: PathBuf,
    /// What a new copy puts in place at its first start (the installer's first-start\).
    pub seed: PathBuf,
    /// The EQ part's own folder (data\eq): settings.json, history.json, listen.json.
    pub eq_data: PathBuf,
    pub eq_settings: PathBuf,
    /// AutoEQ Local's saved EQs: where "Import" starts looking.
    pub autoeq_output: PathBuf,
    /// EQ Switcher's settings, brought over at the very first start.
    pub eq_switcher_settings: PathBuf,
    /// The folder for the app's temporary files (TMPDIR, TEMP, TMP, as Python's tempfile looks).
    pub temp: PathBuf,
    /// The one-copy channel: "AutoEQStudio-<user>", and "-test<crc32>" for a test copy or the test build, so
    /// nothing a test starts can reach the copy you run.
    pub channel: String,
    /// The mutex held while the app runs (the installer asks for it by name); a test copy holds none.
    pub mutex: Option<String>,
    env: Env,
}

impl Places {
    /// Every place, from this process's variables, the folder holding the marks (installed.txt, test-build.txt),
    /// the program's folder and what Windows says.
    pub fn locate(env: &Env, marks: &Path, program: &Path, system: &dyn System) -> Places {
        let installed = marks.join(INSTALLED_MARK).is_file();
        let test_build = marks.join(TEST_BUILD_MARK).is_file();
        let program = program.to_string_lossy();
        // (the folder chosen in Settings counts only when no stand-in names your files' folder)
        let chosen =
            if env.get("AUTOEQSTUDIO_ROOT").is_none() && env.get("AUTOEQSTUDIO_DATA").is_none() {
                read_chosen(Path::new(&nt_join(
                    &data_folder(env, &program, installed, test_build),
                    "settings.json",
                )))
            } else {
                None
            };
        let documents = if env.get("AUTOEQSTUDIO_DOCUMENTS").is_none() {
            system.documents()
        } else {
            None
        };
        let parent = nt_dirname(&program);
        let beside = |name: &str| Path::new(&nt_join(&parent, name)).is_dir();
        Places::work_out(&Facts {
            env,
            program: &program,
            installed,
            test_build,
            chosen,
            documents,
            beside: &beside,
        })
    }

    /// Every place from the facts (app\paths.py's locate, eq\paths.py and start.py's names, step for step).
    pub fn work_out(f: &Facts) -> Places {
        let env = f.env;
        let name = if f.test_build { TEST_NAME } else { NAME };
        let (env_root, env_data) = (env.get("AUTOEQSTUDIO_ROOT"), env.get("AUTOEQSTUDIO_DATA"));
        let data = data_folder(env, f.program, f.installed, f.test_build);
        let local = if f.installed && env_root.is_none() && env_data.is_none() {
            Some(nt_join(
                &env.get("LOCALAPPDATA")
                    .map(str::to_owned)
                    .unwrap_or_else(|| env.home()),
                name,
            ))
        } else {
            None
        };
        let documents = match env.get("AUTOEQSTUDIO_DOCUMENTS") {
            Some(d) => d.to_owned(),
            None => f
                .documents
                .clone()
                .unwrap_or_else(|| nt_join(&env.home(), "Documents")),
        };
        let default_files = nt_join(&documents, name);
        let root = match (env_root, env_data) {
            (Some(r), _) => r.to_owned(),
            (None, Some(d)) => nt_join(d, "files"),
            (None, None) => f.chosen.clone().unwrap_or_else(|| default_files.clone()),
        };
        let cache = match &local {
            Some(l) => nt_join(l, "cache"),
            None => nt_join(&nt_join(&data, "eq"), "cache"),
        };
        let downloads = nt_join(
            local.as_deref().or(env_root).unwrap_or(f.program),
            "downloads",
        );
        let old_app = |app: &str| old_app_place(env, f.program, f.installed, app, (f.beside)(app));
        let eq_switcher_settings = match env.get("AUTOEQSTUDIO_OLD_SETTINGS") {
            Some(s) => s.to_owned(),
            None => nt_join(&nt_join(&old_app("EQ Switcher"), "data"), "settings.json"),
        };
        let test_key = env
            .get("AUTOEQSTUDIO_DATA")
            .or(env.get("AUTOEQSTUDIO_APO_CONFIG"))
            .or(if f.test_build {
                Some("test build")
            } else {
                None
            });
        let user = env.raw("USERNAME").unwrap_or("user");
        let channel = match test_key {
            Some(key) => format!("AutoEQStudio-{user}-test{:08x}", test_channel_crc(key)),
            None => format!("AutoEQStudio-{user}"),
        };
        let mutex = (test_key.is_none() || f.test_build).then(|| {
            format!(
                "AutoEQStudioRunning{}",
                if f.test_build { "-test" } else { "" }
            )
        });
        let temp = ["TMPDIR", "TEMP", "TMP"]
            .iter()
            .find_map(|k| env.get(k))
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir);
        let eq_data = nt_join(&data, "eq");
        Places {
            name,
            installed: f.installed,
            test_build: f.test_build,
            program: PathBuf::from(f.program),
            settings: PathBuf::from(nt_join(&data, "settings.json")),
            log: PathBuf::from(nt_join(&data, "app.log")),
            default_files: PathBuf::from(&default_files),
            targets: PathBuf::from(nt_join(&root, TARGETS_NAME)),
            measurements: PathBuf::from(nt_join(&root, MEASUREMENTS_NAME)),
            saved_eqs: PathBuf::from(nt_join(&root, SAVED_EQS_NAME)),
            root: PathBuf::from(root),
            sources: PathBuf::from(nt_join(&eq_data, "sources.json")),
            cache: PathBuf::from(cache),
            downloads: PathBuf::from(downloads),
            seed: PathBuf::from(nt_join(f.program, "first-start")),
            eq_settings: PathBuf::from(nt_join(&eq_data, "settings.json")),
            eq_data: PathBuf::from(eq_data),
            autoeq_output: PathBuf::from(nt_join(&old_app("AutoEQ Local"), "output")),
            eq_switcher_settings: PathBuf::from(eq_switcher_settings),
            data: PathBuf::from(data),
            local: local.map(PathBuf::from),
            temp,
            channel,
            mutex,
            env: env.clone(),
        }
    }

    /// Where an app AutoEQ Studio took over from is (paths.old_app): beside the program's folder when a folder of
    /// that name is there, or for a test copy or an installed copy; else the user's Downloads. Looked at now.
    pub fn old_app(&self, app: &str) -> PathBuf {
        let program = self.program.to_string_lossy();
        let beside = Path::new(&nt_join(&nt_dirname(&program), app)).is_dir();
        PathBuf::from(old_app_place(
            &self.env,
            &program,
            self.installed,
            app,
            beside,
        ))
    }

    /// AutoEQ Local's folder to bring over from (bring_over.default_source): where old_app finds it, when its
    /// data\settings.json is there; never for an installed copy (it starts fresh: the owner's choice, 2026-10-11).
    pub fn autoeq_local(&self) -> Option<PathBuf> {
        if self.installed {
            return None;
        }
        let p = self.old_app("AutoEQ Local");
        p.join("data").join("settings.json").is_file().then_some(p)
    }

    /// (install folder, config folder) of Equalizer APO, or None when it isn't installed (paths.apo_folders): the
    /// stand-in folder first; the test build has none unless one is given; else what APO's installer wrote in the
    /// registry (the config folder can be moved, so it is read, not assumed).
    pub fn apo_folders(&self, system: &dyn System) -> Option<(PathBuf, PathBuf)> {
        if let Some(config) = self.env.get("AUTOEQSTUDIO_APO_CONFIG") {
            let install = self
                .env
                .get("AUTOEQSTUDIO_APO_INSTALL")
                .map(str::to_owned)
                .unwrap_or_else(|| nt_dirname(config));
            return Some((PathBuf::from(install), PathBuf::from(config)));
        }
        if self.test_build {
            return None;
        }
        let (install, config) = system.apo_keys()?;
        let config = config.unwrap_or_else(|| nt_join(&install, "config"));
        Some((PathBuf::from(install), PathBuf::from(config)))
    }

    /// Whether this copy has stand-in folders (AUTOEQSTUDIO_ROOT or AUTOEQSTUDIO_DATA): a test copy, which never
    /// looks at older places of your files nor the real Downloads (userfiles.old_places, the picture wait).
    pub fn stand_in_folders(&self) -> bool {
        self.env.get("AUTOEQSTUDIO_ROOT").is_some() || self.env.get("AUTOEQSTUDIO_DATA").is_some()
    }

    /// Whether AutoEQ Local may be brought over at all (bring_over.needed's first rule): never when only the data
    /// folder is moved (AUTOEQSTUDIO_DATA without AUTOEQSTUDIO_ROOT): its files would land in the real main folder.
    pub fn bring_over_allowed(&self) -> bool {
        !(self.env.get("AUTOEQSTUDIO_DATA").is_some()
            && self.env.get("AUTOEQSTUDIO_ROOT").is_none())
    }

    /// The folder the picture wait looks at (picture_wait.downloads_folder): AUTOEQSTUDIO_DOWNLOADS first; none for
    /// a test copy without it, so it never reads the user's real folder; else the Downloads folder Windows gives.
    pub fn wait_downloads(&self, system: &dyn System) -> Option<PathBuf> {
        if let Some(d) = self.env.get("AUTOEQSTUDIO_DOWNLOADS") {
            return Some(PathBuf::from(d));
        }
        if self.stand_in_folders() {
            return None;
        }
        system
            .downloads()
            .filter(|d| !d.is_empty())
            .map(PathBuf::from)
    }

    /// Settings' version line: "Version <v> · installed" or "Version <v> · portable (<program folder>)".
    pub fn version_line(&self, version: &str) -> String {
        if self.installed {
            format!("Version {version} · installed")
        } else {
            format!("Version {version} · portable ({})", self.program.display())
        }
    }
}

/// The data folder (paths.locate's DATA).
fn data_folder(env: &Env, program: &str, installed: bool, test_build: bool) -> String {
    let name = if test_build { TEST_NAME } else { NAME };
    if let Some(d) = env.get("AUTOEQSTUDIO_DATA") {
        return d.to_owned();
    }
    if let Some(r) = env.get("AUTOEQSTUDIO_ROOT") {
        return nt_join(r, "data");
    }
    if installed {
        nt_join(
            &env.get("APPDATA")
                .map(str::to_owned)
                .unwrap_or_else(|| env.home()),
            name,
        )
    } else {
        nt_join(program, "data")
    }
}

fn old_app_place(
    env: &Env,
    program: &str,
    installed: bool,
    app: &str,
    beside_there: bool,
) -> String {
    let beside = nt_join(&nt_dirname(program), app);
    if beside_there || env.get("AUTOEQSTUDIO_ROOT").is_some() || installed {
        beside
    } else {
        nt_join(&nt_join(&env.home(), "Downloads"), app)
    }
}

/// The CRC-32 in a test copy's channel name: of its stand-in folder (or "test build") as Windows compares names
/// (os.path.normcase: lower case, "/" as "\"), in UTF-8.
pub fn test_channel_crc(key: &str) -> u32 {
    crc32fast::hash(words::lower(&key.replace('/', "\\")).as_bytes())
}

/// The folder chosen in Settings › Your files, from settings.json, or None (no file, no folder, a folder that is
/// no text or only spaces). Read in any encoding, as every settings reader of this app (1.7.17's paths.py read only
/// plain UTF-8, so a settings file Notepad saved with a byte-order mark lost the chosen folder there).
pub fn read_chosen(settings: &Path) -> Option<String> {
    let text = files::read(settings).ok()?;
    let value = pyjson::loads(&text).ok()?;
    let folder = value.get(FILES_KEY)?.as_str()?;
    (!words::strip(folder).is_empty()).then(|| folder.to_owned())
}

/// Python's ntpath.splitroot: (drive, root, rest), "\\server\share" and "C:" drives.
fn nt_split_root(p: &str) -> (&str, &str, &str) {
    let chars: Vec<(usize, char)> = p.char_indices().collect();
    let is_sep = |i: usize| chars.get(i).is_some_and(|&(_, c)| c == '\\' || c == '/');
    let at = |i: usize| chars.get(i).map_or(p.len(), |&(b, _)| b);
    if is_sep(0) {
        if is_sep(1) {
            let normp: String = p.replace('/', "\\");
            let start =
                if normp.chars().take(8).collect::<String>().to_uppercase() == "\\\\?\\UNC\\" {
                    8
                } else {
                    2
                };
            let norm: Vec<char> = normp.chars().collect();
            let find = |from: usize| (from..norm.len()).find(|&i| norm[i] == '\\');
            let Some(index) = find(start) else {
                return (p, "", "");
            };
            let Some(index2) = find(index + 1) else {
                return (p, "", "");
            };
            return (
                &p[..at(index2)],
                &p[at(index2)..at(index2 + 1)],
                &p[at(index2 + 1)..],
            );
        }
        return ("", &p[..at(1)], &p[at(1)..]);
    }
    if chars.get(1).is_some_and(|&(_, c)| c == ':') {
        if is_sep(2) {
            return (&p[..at(2)], &p[at(2)..at(3)], &p[at(3)..]);
        }
        return (&p[..at(2)], "", &p[at(2)..]);
    }
    ("", "", p)
}

/// Python's os.path.join(a, b) on Windows, for a plain name b (no drive, no root): a "\" between them unless a ends
/// in one or is a bare drive ("C:" + "x" is "C:x").
pub fn nt_join(a: &str, b: &str) -> String {
    let (drive, root, rest) = nt_split_root(a);
    let mut path = rest.to_owned();
    if !path.is_empty() && !path.ends_with(['\\', '/']) {
        path.push('\\');
    }
    path.push_str(b);
    if !path.is_empty()
        && root.is_empty()
        && !drive.is_empty()
        && !drive.ends_with([':', '\\', '/'])
    {
        return format!("{drive}\\{path}");
    }
    format!("{drive}{root}{path}")
}

/// HOMEDRIVE and HOMEPATH joined as os.path.join joins them (HOMEPATH usually starts with "\": the drive's root;
/// one with a drive of its own stands alone).
fn nt_join_parts(drive: &str, path: &str) -> String {
    let (d, r, _) = nt_split_root(path);
    if !d.is_empty() {
        path.to_owned()
    } else if !r.is_empty() {
        format!("{drive}{path}")
    } else {
        nt_join(drive, path)
    }
}

/// Python's os.path.dirname on Windows: everything before the last "\" or "/" (a path ending in one keeps all but
/// that one).
pub fn nt_dirname(p: &str) -> String {
    let (drive, root, rest) = nt_split_root(p);
    let cut = rest.rfind(['\\', '/']).map_or(0, |i| i + 1);
    let head = rest[..cut].trim_end_matches(['\\', '/']);
    format!("{drive}{root}{head}")
}
