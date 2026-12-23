//! Where Timbre's files are (app\paths.py, app\eq\paths.py and start.py's names): your files, the app's own,
//! the program, Equalizer APO's folders, the older apps it takes over from, and the one-copy channel and mutex.
//!
//! - Your files: Documents\Timbre (Windows says where Documents is: it may be in OneDrive), or the folder
//!   chosen in Settings › Your files (settings.json's "files_folder"): Targets, Measurements, Saved EQs.
//! - Installed (installed.txt beside the program): settings, History and the log in %APPDATA%\Timbre; what can
//!   be fetched again (downloads, caches) in %LOCALAPPDATA%\Timbre. Run from its folder: data\ and downloads\
//!   in that folder. The test build (test-build.txt) has "Timbre (test)" folders of its own.
//! - The app was called AutoEQ Studio up to 1.7.17. On a PC that had it, all of these folders, and the one in Equalizer
//!   APO's config folder, are the ones under that name: nothing is moved or copied, so nothing of yours can get lost on
//!   the way, and 1.7.17 still finds its files if you go back to it. One name for all, and the same one at each start
//!   (`on_old_name`). Its channel and mutex keep their names for good: 1.7.17 and this app are one app to Windows, and
//!   only one of them runs at a time.
//! - Windows' Fonts folder (%WINDIR%\Fonts): the tracer's drawn numbers read their fonts there, read only.
//! - The tests' stand-ins: AUTOEQSTUDIO_ROOT (your files' folder, and data\ in it), AUTOEQSTUDIO_DATA (the data
//!   folder, your files in its files\), AUTOEQSTUDIO_DOCUMENTS and AUTOEQSTUDIO_DOWNLOADS (Windows' folders, whose own
//!   answers ignore a stand-in home), AUTOEQSTUDIO_APO_CONFIG and AUTOEQSTUDIO_APO_INSTALL (Equalizer APO's folders)
//!   and AUTOEQSTUDIO_OLD_SETTINGS (EQ Switcher's settings); a test gives its own WINDIR. An empty variable counts as
//!   not set.
//!
//! Worked out once, at start (`Places::locate`): a folder for your files chosen later counts after the restart that
//! Settings makes. Paths are joined as Python's os.path did, character for character (a folder given with a "\" at
//! its end or with "/" keeps it), so every place is the one 1.7.17 used.
//!
//! The copy of the variables the places come from stays with them (`Places::var`): This PC's search reads "~" and the
//! "%NAME%" in the folders chosen in Sources from it (library::Vars), so no part of the app but base and winsys reads
//! the process's own variables, and a test's places answer only its session's stand-ins.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::{files, ntpath, pyjson, words};

pub const NAME: &str = "Timbre";
pub const TEST_NAME: &str = "Timbre (test)";
/// The app's name up to 1.7.17, and its test build's: its folders' name on a PC that had it.
pub const OLD_NAME: &str = "AutoEQ Studio";
pub const OLD_TEST_NAME: &str = "AutoEQ Studio (test)";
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
    "WINDIR",
];

/// The variables the places are worked out from: a copy taken once (from this process at start, or made by a test,
/// which never sets the process's own: tests run side by side in threads). Names in any case, as Python's os.environ
/// has them on Windows (each kept in upper case).
#[derive(Clone, Default, PartialEq)]
pub struct Env(BTreeMap<String, String>);

// (only the places' own variables: the process's others can hold anything, a key or a password, and a Places shown in
// a test's detail or a log line must never show them)
impl std::fmt::Debug for Env {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let own: BTreeMap<&str, &str> =
            self.0.iter().filter(|(k, _)| VARS.contains(&k.as_str())).map(|(k, v)| (k.as_str(), v.as_str())).collect();
        write!(f, "Env({own:?}, {} more)", self.0.len() - own.len())
    }
}

impl Env {
    /// Every variable of this process whose name and value are text (as os.environ holds them).
    pub fn from_process() -> Env {
        Env::from_pairs(std::env::vars_os().filter_map(|(k, v)| Some((k.into_string().ok()?, v.into_string().ok()?))))
    }

    pub fn from_pairs<K: Into<String>, V: Into<String>>(pairs: impl IntoIterator<Item = (K, V)>) -> Env {
        Env(pairs.into_iter().map(|(k, v)| (words::upper(&k.into()), v.into())).collect())
    }

    pub fn set(&mut self, name: &str, value: &str) {
        self.0.insert(words::upper(name), value.to_owned());
    }

    pub fn remove(&mut self, name: &str) {
        self.0.remove(&words::upper(name));
    }

    /// A variable's value; an empty one counts as not set (as the app's Python tested them).
    pub fn get(&self, name: &str) -> Option<&str> {
        self.raw(name).filter(|v| !v.is_empty())
    }

    /// A variable's value when it is there at all, empty or not.
    pub fn raw(&self, name: &str) -> Option<&str> {
        self.0.get(&words::upper(name)).map(String::as_str)
    }

    /// The home folder as os.path.expanduser("~") gives it on Windows: USERPROFILE (even empty), else HOMEDRIVE and
    /// HOMEPATH joined as os.path.join joins them (HOMEPATH usually starts with "\": the drive's root; one with a drive
    /// of its own stands alone), else "~" as it is.
    pub fn home(&self) -> String {
        if let Some(p) = self.raw("USERPROFILE") {
            return p.to_owned();
        }
        match self.raw("HOMEPATH") {
            Some(path) => ntpath::join(self.raw("HOMEDRIVE").unwrap_or(""), path),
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
    /// Whether the app's folders have its old name (on_old_name).
    pub old_name: bool,
}

/// Every place, worked out once at start. The names are app\paths.py's (in lower case).
#[derive(Clone, Debug, PartialEq)]
pub struct Places {
    /// "Timbre", or "Timbre (test)" for the test build: the shown name, whatever its folders are called.
    pub name: &'static str,
    /// Whether its folders have the old name, the one in Equalizer APO's config folder among them.
    pub old_name: bool,
    pub installed: bool,
    pub test_build: bool,
    /// The program's folder (samples\, first-start\ in it).
    pub program: PathBuf,
    /// settings.json, History, sources.json and the log are here.
    pub data: PathBuf,
    /// %LOCALAPPDATA%\Timbre of an installed copy (or under the old name): downloads and caches.
    pub local: Option<PathBuf>,
    pub settings: PathBuf,
    pub log: PathBuf,
    /// Documents\Timbre (or under the old name): your files' folder when none is chosen.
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
    /// Windows' Fonts folder (%WINDIR%\Fonts), read only; none without WINDIR.
    pub fonts: Option<PathBuf>,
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
        Places::of_copy(env, &program.to_string_lossy(), installed, test_build, system)
    }

    /// The installed app's places, for a tool that isn't the app (check's download-all). No program folder: a tool
    /// doesn't know where Setup put it.
    pub fn of_installed(env: &Env, system: &dyn System) -> Places {
        Places::of_copy(env, "", true, false, system)
    }

    fn of_copy(env: &Env, program: &str, installed: bool, test_build: bool, system: &dyn System) -> Places {
        let documents = if env.get("AUTOEQSTUDIO_DOCUMENTS").is_none() { system.documents() } else { None };
        let old_name = on_old_name(env, installed, test_build, documents.as_deref(), system);
        // (the folder chosen in Settings counts only when no stand-in names your files' folder)
        let chosen = if env.get("AUTOEQSTUDIO_ROOT").is_none() && env.get("AUTOEQSTUDIO_DATA").is_none() {
            let data = data_folder(env, program, installed, folder_name(test_build, old_name));
            read_chosen(Path::new(&ntpath::join(&data, "settings.json")))
        } else {
            None
        };
        let parent = ntpath::dirname(program);
        let beside = |name: &str| Path::new(&ntpath::join(&parent, name)).is_dir();
        Places::work_out(&Facts { env, program, installed, test_build, chosen, documents, beside: &beside, old_name })
    }

    /// Every place from the facts (app\paths.py's locate, eq\paths.py and start.py's names, step for step).
    pub fn work_out(f: &Facts) -> Places {
        let env = f.env;
        let name = if f.test_build { TEST_NAME } else { NAME };
        let (env_root, env_data) = (env.get("AUTOEQSTUDIO_ROOT"), env.get("AUTOEQSTUDIO_DATA"));
        let folder = folder_name(f.test_build, f.old_name);
        let data = data_folder(env, f.program, f.installed, folder);
        let local = if f.installed && env_root.is_none() && env_data.is_none() {
            Some(ntpath::join(&app_data(env, "LOCALAPPDATA"), folder))
        } else {
            None
        };
        let default_files = ntpath::join(&documents_folder(env, f.documents.as_deref()), folder);
        let root = match (env_root, env_data) {
            (Some(r), _) => r.to_owned(),
            (None, Some(d)) => ntpath::join(d, "files"),
            (None, None) => f.chosen.clone().unwrap_or_else(|| default_files.clone()),
        };
        let cache = match &local {
            Some(l) => ntpath::join(l, "cache"),
            None => ntpath::join(&ntpath::join(&data, "eq"), "cache"),
        };
        let downloads = ntpath::join(local.as_deref().or(env_root).unwrap_or(f.program), "downloads");
        let old_app = |app: &str| old_app_place(env, f.program, f.installed, app, (f.beside)(app));
        let eq_switcher_settings = match env.get("AUTOEQSTUDIO_OLD_SETTINGS") {
            Some(s) => s.to_owned(),
            None => ntpath::join(&ntpath::join(&old_app("EQ Switcher"), "data"), "settings.json"),
        };
        let test_key = env.get("AUTOEQSTUDIO_DATA").or(env.get("AUTOEQSTUDIO_APO_CONFIG")).or(if f.test_build {
            Some("test build")
        } else {
            None
        });
        let user = env.raw("USERNAME").unwrap_or("user");
        let channel = match test_key {
            Some(key) => format!("AutoEQStudio-{user}-test{:08x}", test_channel_crc(key)),
            None => format!("AutoEQStudio-{user}"),
        };
        let mutex = (test_key.is_none() || f.test_build)
            .then(|| format!("AutoEQStudioRunning{}", if f.test_build { "-test" } else { "" }));
        let temp = ["TMPDIR", "TEMP", "TMP"]
            .iter()
            .find_map(|k| env.get(k))
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir);
        let eq_data = ntpath::join(&data, "eq");
        Places {
            name,
            old_name: f.old_name,
            installed: f.installed,
            test_build: f.test_build,
            program: PathBuf::from(f.program),
            settings: PathBuf::from(ntpath::join(&data, "settings.json")),
            log: PathBuf::from(ntpath::join(&data, "app.log")),
            default_files: PathBuf::from(&default_files),
            targets: PathBuf::from(ntpath::join(&root, TARGETS_NAME)),
            measurements: PathBuf::from(ntpath::join(&root, MEASUREMENTS_NAME)),
            saved_eqs: PathBuf::from(ntpath::join(&root, SAVED_EQS_NAME)),
            root: PathBuf::from(root),
            sources: PathBuf::from(ntpath::join(&eq_data, "sources.json")),
            cache: PathBuf::from(cache),
            downloads: PathBuf::from(downloads),
            seed: PathBuf::from(ntpath::join(f.program, "first-start")),
            eq_settings: PathBuf::from(ntpath::join(&eq_data, "settings.json")),
            eq_data: PathBuf::from(eq_data),
            autoeq_output: PathBuf::from(ntpath::join(&old_app("AutoEQ Local"), "output")),
            eq_switcher_settings: PathBuf::from(eq_switcher_settings),
            data: PathBuf::from(data),
            local: local.map(PathBuf::from),
            temp,
            fonts: env.get("WINDIR").map(|w| PathBuf::from(ntpath::join(w, "Fonts"))),
            channel,
            mutex,
            env: env.clone(),
        }
    }

    /// A variable of the copy these places were worked out from, by its name in any case, empty or not (os.environ's
    /// answer): This PC's search makes library::Vars of it. Never the process's own in a test: its places hold only
    /// the session's stand-ins.
    pub fn var(&self, name: &str) -> Option<&str> {
        self.env.raw(name)
    }

    /// Where an app Timbre took over from is (paths.old_app): beside the program's folder when a folder of
    /// that name is there, or for a test copy or an installed copy; else the user's Downloads. Looked at now.
    pub fn old_app(&self, app: &str) -> PathBuf {
        let program = self.program.to_string_lossy();
        let beside = Path::new(&ntpath::join(&ntpath::dirname(&program), app)).is_dir();
        PathBuf::from(old_app_place(&self.env, &program, self.installed, app, beside))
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
        apo_folders(&self.env, self.test_build, system).map(|(i, c)| (PathBuf::from(i), PathBuf::from(c)))
    }

    /// Whether this copy has stand-in folders (AUTOEQSTUDIO_ROOT or AUTOEQSTUDIO_DATA): a test copy, which never
    /// looks at older places of your files nor the real Downloads (userfiles.old_places, the picture wait).
    pub fn stand_in_folders(&self) -> bool {
        stand_in_folders(&self.env)
    }

    /// Whether AutoEQ Local may be brought over at all (bring_over.needed's first rule): never when only the data
    /// folder is moved (AUTOEQSTUDIO_DATA without AUTOEQSTUDIO_ROOT): its files would land in the real main folder.
    pub fn bring_over_allowed(&self) -> bool {
        !(self.env.get("AUTOEQSTUDIO_DATA").is_some() && self.env.get("AUTOEQSTUDIO_ROOT").is_none())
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
        system.downloads().filter(|d| !d.is_empty()).map(PathBuf::from)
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

fn folder_name(test_build: bool, old: bool) -> &'static str {
    match (test_build, old) {
        (false, false) => NAME,
        (false, true) => OLD_NAME,
        (true, false) => TEST_NAME,
        (true, true) => OLD_TEST_NAME,
    }
}

/// Whether the app's folders have its old name: one answer for all of them, so none is left behind when only some of
/// 1.7.17's are there (Documents' after an uninstall, or none in Equalizer APO's, installed later), and 1.7.17 finds
/// them all when you go back to it.
///
/// An installed copy's answer stays the same for good: the settings' folder it makes at its first start says it. So
/// 1.7.17 installed later, or its folder in Documents come from another PC, takes nothing away from a Timbre in use.
/// The installer's OwnName is the same rule for the uninstaller.
fn on_old_name(env: &Env, installed: bool, test_build: bool, documents: Option<&str>, system: &dyn System) -> bool {
    let (new, old) = (folder_name(test_build, false), folder_name(test_build, true));
    let there = |top: &str, name: &str| Path::new(&ntpath::join(top, name)).is_dir();
    let stand_ins = stand_in_folders(env);
    let mut left = false;
    if installed && !stand_ins {
        let settings = app_data(env, "APPDATA");
        // (both files: another app's folder may have this name)
        let own = ntpath::join(&settings, new);
        if ["settings.json", "app.log"].iter().all(|f| Path::new(&ntpath::join(&own, f)).is_file()) {
            return false;
        }
        left = there(&settings, old) || there(&app_data(env, "LOCALAPPDATA"), old);
    }
    // (a test copy without a stand-in for Documents never looks into yours)
    let look = !stand_ins || env.get("AUTOEQSTUDIO_DOCUMENTS").is_some();
    left || look && there(&documents_folder(env, documents), old)
        // (the test build's folder there has the released name too: it has a config folder of its own)
        || apo_folders(env, test_build, system).is_some_and(|(_, config)| there(&config, OLD_NAME))
}

fn app_data(env: &Env, variable: &str) -> String {
    env.get(variable).map(str::to_owned).unwrap_or_else(|| env.home())
}

fn documents_folder(env: &Env, answer: Option<&str>) -> String {
    match env.get("AUTOEQSTUDIO_DOCUMENTS").or(answer) {
        Some(d) => d.to_owned(),
        None => ntpath::join(&env.home(), "Documents"),
    }
}

fn stand_in_folders(env: &Env) -> bool {
    env.get("AUTOEQSTUDIO_ROOT").is_some() || env.get("AUTOEQSTUDIO_DATA").is_some()
}

/// Places::apo_folders: the install folder, then the config folder.
fn apo_folders(env: &Env, test_build: bool, system: &dyn System) -> Option<(String, String)> {
    if let Some(config) = env.get("AUTOEQSTUDIO_APO_CONFIG") {
        let install = env.get("AUTOEQSTUDIO_APO_INSTALL").map(str::to_owned).unwrap_or_else(|| ntpath::dirname(config));
        return Some((install, config.to_owned()));
    }
    if test_build {
        return None;
    }
    let (install, config) = system.apo_keys()?;
    let config = config.unwrap_or_else(|| ntpath::join(&install, "config"));
    Some((install, config))
}

/// The data folder (paths.locate's DATA).
fn data_folder(env: &Env, program: &str, installed: bool, folder: &str) -> String {
    if let Some(d) = env.get("AUTOEQSTUDIO_DATA") {
        return d.to_owned();
    }
    if let Some(r) = env.get("AUTOEQSTUDIO_ROOT") {
        return ntpath::join(r, "data");
    }
    if installed { ntpath::join(&app_data(env, "APPDATA"), folder) } else { ntpath::join(program, "data") }
}

fn old_app_place(env: &Env, program: &str, installed: bool, app: &str, beside_there: bool) -> String {
    let beside = ntpath::join(&ntpath::dirname(program), app);
    if beside_there || env.get("AUTOEQSTUDIO_ROOT").is_some() || installed {
        beside
    } else {
        ntpath::join(&ntpath::join(&env.home(), "Downloads"), app)
    }
}

/// The CRC-32 in a test copy's channel name: of its stand-in folder (or "test build") as os.path.normcase writes it
/// (Windows' lower case, "/" as "\"), in UTF-8.
pub fn test_channel_crc(key: &str) -> u32 {
    crc32fast::hash(words::normcase(key).as_bytes())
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
