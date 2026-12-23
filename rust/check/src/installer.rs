//! Timbre's installer (Inno Setup 6, installer\Timbre.iss): what goes in it, and how it is made and tried.
//!
//! ```text
//! cargo run -p check --release -- installer [--test-build] [--out DIR] [--no-test] [--try] [--try-back]
//! ```
//!
//! It runs the quick checks (--no-test skips them), builds the page and the app (a release build), reads the built
//! exe without starting it (exe.rs: its name, version and icon; none of the test build's commands in it), puts the
//! program's files in a temporary folder and has Inno Setup pack them: releases\Timbre Setup <version>.exe.
//! What's in it:
//! - runtime\Timbre.exe: the program (over 1.7.17 it keeps the name of 1.7.17's launcher, AutoEQ Studio.exe, so that
//!   a pin on the taskbar, Start with Windows and 1.7.17's own installer keep working); beside it installed.txt (the app then keeps its data in AppData; your files are
//!   in Documents\Timbre for every copy);
//! - app\start.py: empty. 1.7.17's shortcuts name it and its installer looks for it (going back to 1.7.17);
//! - runtime\THIRD-PARTY-LICENSES.txt: the licenses of the outside software in it (licenses.rs), in a folder that
//!   1.7.17's installer empties (going back to 1.7.17);
//! - samples\: the sample curves;
//! - first-start\: what the first start puts in place: a sample IEM and a target for its rig in your Measurements and
//!   Targets folders, where each came from (sources.json), and the lists of the online databases (cache\), so that
//!   searching works at once;
//! - Timbre.ico: for the shortcuts, Setup and Windows' list of apps.
//!
//! Never in it: your settings, History, EQs to compare, measurements, downloads or logs (NEVER).
//!
//! --test-build: the same installer as "Timbre (test)", every name its own (Names): installing and
//! uninstalling it never touches your own installation. --try makes one, installs, starts, updates and uninstalls it
//! in a folder of its own (trial.rs). --try-back goes over to it from 1.7.17's own test build, and back
//! (trial\back.rs).

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::Instant;

use base::clock::{Clock, Moment, SystemClock};
use base::files;
use base::places::{self, Env};
use base::pyjson::{Dict, Value};
use databases::{ListFiles, Lists};
use net::Net;

use crate::cli::{self, InstallerOptions};
use crate::licenses;
use crate::procs;
use crate::run;
use crate::rust;

pub mod exe;
mod trial;

/// The names that tell the released app and its test build apart for Windows. None of the test build's is the
/// released app's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Names {
    /// The name in the Start menu and Windows' list of apps, and of the program's and the settings' folders.
    pub app: &'static str,
    /// The app's name up to 1.7.17: its shortcuts are replaced, its folders with your settings and files stay in use.
    pub old: &'static str,
    /// The file names of the program (in runtime\) and of the icon, a new installation's.
    pub exe: &'static str,
    pub icon: &'static str,
    /// Inno Setup's AppId, 1.7.17's: another one would install a second copy beside it.
    pub guid: &'static str,
    /// The shortcuts' AppUserModelID: the taskbar groups and pins the app by it (rust\app\src\names.rs has the same).
    pub taskbar_id: &'static str,
    /// The mutex that the app holds while it runs (base::places has the same).
    pub mutex: &'static str,
    pub test_build: bool,
}

/// The program's and the icon's file names, the test build's too; and 1.7.17's, which stay in use over 1.7.17.
pub const EXE: &str = "Timbre.exe";
pub const ICON: &str = "Timbre.ico";
pub const OLD_EXE: &str = "AutoEQ Studio.exe";
pub const OLD_ICON: &str = "AutoEQ Studio.ico";

pub const RELEASED: Names = Names {
    app: places::NAME,
    old: places::OLD_NAME,
    exe: EXE,
    icon: ICON,
    guid: "0D3FC27C-1B63-4214-80B6-48E182589F07",
    taskbar_id: "AutoEQStudio.AutoEQStudio",
    mutex: "AutoEQStudioRunning",
    test_build: false,
};

pub const TEST_BUILD: Names = Names {
    app: places::TEST_NAME,
    old: places::OLD_TEST_NAME,
    exe: EXE,
    icon: ICON,
    guid: "7E2B9A41-5C3D-4F80-9B16-2D4E8A6C1F35",
    taskbar_id: "AutoEQStudio.AutoEQStudioTest",
    mutex: "AutoEQStudioRunning-test",
    test_build: true,
};

/// Files of yours that no installer may hold, by name.
pub const NEVER: &[&str] = &[
    "settings.json",
    "history.json",
    "listen.json",
    "library.json",
    "timing.json",
    "switcher.json",
    "app.log",
    "app.log.old",
    "setup.log",
    "requirements.installed",
];

/// Ready at the first start: an IEM measured on a B&K 5128 and a target for that rig (below samples\).
const PRELOAD: &[(&str, &str)] = &[
    (places::TARGETS_NAME, "targets/Diffuse field 5128 -1dB per octave (AutoEq).csv"),
    (places::MEASUREMENTS_NAME, "measurements/Truthear GATe - B&K 5128, 10 seatings"),
];

/// The lists of the online databases (not library.json, a list of your own files, nor timing.json).
pub const LISTS: &[&str] = &["databases.json", "squigsites.json"];

/// The longest path below the program's folder: Setup takes a folder of up to 130 characters, and Windows' paths have
/// at most 259.
pub const MOST_BELOW: usize = 259 - 130 - 1;

/// A file of the program: its path in the program's folder (with "/"), and what it holds.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub to: String,
    pub from: Source,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Source {
    File(PathBuf),
    Bytes(Vec<u8>),
}

/// The app's version: its crate's.
pub fn version(root: &Path) -> Result<String, String> {
    let manifest = root.join("rust").join("app").join("Cargo.toml");
    let text = files::read(&manifest).map_err(|e| format!("{}: {e}", manifest.display()))?;
    text.lines()
        .find_map(|l| l.strip_prefix("version = \"")?.strip_suffix('"'))
        .map(str::to_owned)
        .ok_or_else(|| format!("{} gives no version", manifest.display()))
}

/// Inno Setup's compiler, where its own installer puts it: for the current user, or for every user.
pub fn find_iscc(env: &Env) -> Option<PathBuf> {
    [("LOCALAPPDATA", "Programs"), ("ProgramFiles(x86)", ""), ("ProgramFiles", "")]
        .into_iter()
        .filter_map(|(name, inside)| Some(Path::new(env.get(name)?).join(inside).join("Inno Setup 6").join("ISCC.exe")))
        .find(|p| p.is_file())
}

/// Why no installer can be made here without Inno Setup.
pub const NO_INNO: &str =
    "Inno Setup 6 is not installed. To install it, type: winget install JRSoftware.InnoSetup --scope user";

/// Whether an installer can be made: Inno Setup's compiler, said first when it isn't there (before the checks'
/// minutes, not after); then the quick checks (`passed`), which must pass.
pub fn can_make(iscc: Option<PathBuf>, passed: impl FnOnce() -> bool) -> Result<PathBuf, String> {
    let iscc = iscc.ok_or(NO_INNO)?;
    if !passed() {
        return Err("The tool made no installer, because the self-test found errors.".to_owned());
    }
    Ok(iscc)
}

/// The last words of a build: the installer made (its size in bytes, Inno Setup's seconds), and how to start it.
pub fn made_words(made: &Path, size: u64, version: &str, seconds: f64) -> String {
    format!(
        "Result: {} ({:.0} MB, version {version}; Inno Setup took {seconds:.0} s).\n\
         Send the installer to a person, or start it. It installs Timbre for the person who starts it. An \
         administrator is not necessary. If Windows shows \"Windows protected your PC\" (the installer has no \
         signature), click \"More info\". Then click \"Run anyway\".",
        made.display(),
        size as f64 / f64::from(1 << 20)
    )
}

/// Every file under a folder, by its path in it (with "/"), sorted.
fn files_under(folder: &Path) -> Result<Vec<(String, PathBuf)>, String> {
    let mut found = Vec::new();
    let mut todo = vec![(String::new(), folder.to_path_buf())];
    while let Some((inside, dir)) = todo.pop() {
        let wrong = |e: std::io::Error| format!("{}: {e}", dir.display());
        for entry in std::fs::read_dir(&dir).map_err(wrong)? {
            let entry = entry.map_err(wrong)?;
            let to = format!("{inside}{}", entry.file_name().to_string_lossy());
            if entry.path().is_dir() {
                todo.push((format!("{to}/"), entry.path()));
            } else {
                found.push((to, entry.path()));
            }
        }
    }
    found.sort();
    Ok(found)
}

/// The program's files, as the installer lays them out: the app's `exe`, the project's own files, and those of LISTS
/// that `lists` holds. A file of yours (NEVER), or a path too long for Setup's folder limit, stops it, in words.
pub fn staged(root: &Path, exe: &Path, lists: &Path, names: &Names) -> Result<Vec<Entry>, String> {
    let samples = root.join("samples");
    let file = |to: String, from: PathBuf| Entry { to, from: Source::File(from) };
    let bytes = |to: &str, text: &str| Entry { to: to.to_owned(), from: Source::Bytes(text.into()) };
    let mut out = vec![
        file(format!("runtime/{}", names.exe), exe.to_path_buf()),
        bytes(
            &format!("runtime/{}", places::INSTALLED_MARK),
            "Timbre's installer installed this program. Your files are not in this folder (they are in \
             your Documents folder).\r\n",
        ),
        bytes("app/start.py", ""),
        file(names.icon.to_owned(), root.join("rust").join("app").join("icons").join("icon.ico")),
        file(format!("runtime/{}", licenses::FILE), root.join(licenses::FILE)),
        file("first-start/sources.json".to_owned(), root.join("installer").join("sample_sources.json")),
    ];
    if names.test_build {
        out.push(bytes(
            &format!("runtime/{}", places::TEST_BUILD_MARK),
            "A test version of the installer (cargo run -p check --release -- installer --test-build).\r\n",
        ));
    }
    out.extend(files_under(&samples)?.into_iter().map(|(to, from)| file(format!("samples/{to}"), from)));
    for (folder, sample) in PRELOAD {
        let from = samples.join(sample);
        if from.is_dir() {
            let inside = files_under(&from)?;
            out.extend(inside.into_iter().map(|(to, from)| file(format!("first-start/{folder}/{to}"), from)));
        } else {
            let name = sample.rsplit('/').next().unwrap_or(sample);
            out.push(file(format!("first-start/{folder}/{name}"), from));
        }
    }
    for name in LISTS {
        let from = lists.join(name);
        if from.is_file() {
            out.push(file(format!("first-start/cache/{name}"), from));
        }
    }
    for e in &out {
        let name = e.to.rsplit('/').next().unwrap_or(&e.to);
        if NEVER.iter().any(|n| n.eq_ignore_ascii_case(name)) {
            return Err(format!("The installer must not contain {}. The tool made no installer.", e.to));
        }
        let length = e.to.encode_utf16().count();
        if length > MOST_BELOW {
            return Err(format!(
                "The path {} is too long ({length} characters, at most {MOST_BELOW}): Setup takes a folder of up to 130 \
                 characters. The tool made no installer.",
                e.to
            ));
        }
        if let Source::File(from) = &e.from
            && !from.is_file()
        {
            return Err(format!("{} is missing. The tool made no installer.", from.display()));
        }
    }
    Ok(out)
}

/// The files put in the folder `stage`, as they will be in the program's folder.
pub fn stage(entries: &[Entry], stage: &Path) -> Result<(), String> {
    for e in entries {
        let to = stage.join(&e.to);
        let folder = to.parent().unwrap_or(stage);
        files::make_folder(folder).map_err(|why| format!("{}: {why}", folder.display()))?;
        match &e.from {
            Source::File(from) => files::copy_atomic(from, &to, files::RETRIES),
            Source::Bytes(bytes) => files::write_atomic(&to, bytes),
        }
        .map_err(|why| format!("{}: {why}", to.display()))?;
    }
    Ok(())
}

/// Inno Setup on `script` (the project's own one, or 1.7.17's in the trial) with these names, the files in `stage`:
/// the installer's path in `out`. `written`: a file for the script as the compiler read it, with every name put in.
pub fn compile(
    iscc: &Path,
    script: &Path,
    names: &Names,
    version: &str,
    stage: &Path,
    out: &Path,
    written: Option<&Path>,
) -> Result<PathBuf, String> {
    let mut c = Command::new(iscc);
    c.arg("/Qp");
    if names.test_build {
        c.arg("/DTestBuild");
    }
    let mut define = |name: &str, value: &str| {
        c.arg(format!("/D{name}={value}"));
    };
    define("AppName", names.app);
    define("AppGuid", names.guid);
    define("TaskbarId", names.taskbar_id);
    define("Mutex", names.mutex);
    define("ExeName", names.exe);
    define("IconName", names.icon);
    define("OldName", names.old);
    define("OldExeName", OLD_EXE);
    define("OldIconName", OLD_ICON);
    define("AppVersion", version);
    define("Stage", &stage.display().to_string());
    define("OutDir", &out.display().to_string());
    if let Some(written) = written {
        define("Written", &written.display().to_string());
    }
    c.arg(script).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped());
    let run = procs::start(&mut c).and_then(|s| s.child.wait_with_output());
    let made = out.join(format!("{} Setup {version}.exe", names.app));
    match run {
        Ok(run) if run.status.success() && made.is_file() => Ok(made),
        Ok(run) => {
            let said = [run.stdout, run.stderr].map(|b| String::from_utf8_lossy(&b).into_owned()).concat();
            Err(format!("Inno Setup did not make the installer:\n{}", said.trim()))
        }
        Err(e) => Err(format!("Inno Setup did not start: {e}")),
    }
}

/// The project's own script.
pub fn script(root: &Path) -> PathBuf {
    root.join("installer").join("Timbre.iss")
}

/// Runs a step of the build, its output on this console; `what` it is, for the words when it fails.
fn build_step(what: &str, command: &mut Command) -> Result<(), String> {
    let status = procs::start(command).and_then(|mut s| s.child.wait()).map_err(|e| format!("{what}: {e}"))?;
    if status.success() {
        return Ok(());
    }
    Err(format!("{what} failed (exit code {}). The tool made no installer.", status.code().unwrap_or(-1)))
}

/// The page and the app built for release: the exe, and with `launcher` also the e2e tests' launcher.
fn build(root: &Path, launcher: bool) -> Result<(PathBuf, PathBuf), String> {
    let web = root.join("web");
    let mut npm = Command::new("npm.cmd");
    npm.args(["run", "build"]).current_dir(&web).env_remove("RUSTC_BOOTSTRAP");
    build_step("The page's build", &mut npm)?;
    let mut args =
        vec!["build", "--release", "-p", "autoeq-studio", "--features", "custom-protocol", "--bin", "autoeq-studio"];
    if launcher {
        args.extend(["--example", "e2e_launch"]);
    }
    args.push("--message-format=json-render-diagnostics");
    let mut cargo = rust::cargo(root, &args);
    // (the libraries' source paths, which a fault says, without your folder's name. In a folder of its own under
    // target: with other options cargo would build the libraries again for each kind of build)
    if let Some(home) = home() {
        cargo.env("CARGO_ENCODED_RUSTFLAGS", format!("--remap-path-prefix={home}=~"));
        // (libopus's, in C: the compiler reads CL's options before its own)
        cargo.env("CL", format!("/d1trimfile:\"{home}\""));
    }
    if std::env::var_os("CARGO_TARGET_DIR").is_none() {
        cargo.arg("--target-dir").arg(root.join("rust").join("target").join("installer"));
    }
    cargo.stdout(std::process::Stdio::piped());
    let run = procs::start(&mut cargo)
        .and_then(|s| s.child.wait_with_output())
        .map_err(|e| format!("The app's build: {e}"))?;
    if !run.status.success() {
        return Err("The app's build failed. The tool made no installer.".to_owned());
    }
    let said = String::from_utf8_lossy(&run.stdout).into_owned();
    let made = |name: &str| built(&said, name).ok_or_else(|| format!("cargo named no {name}.exe"));
    Ok((made("autoeq-studio")?, if launcher { made("e2e_launch")? } else { PathBuf::new() }))
}

/// The exe that cargo's messages name for this target (cargo's own folder may be anywhere: CARGO_TARGET_DIR).
pub fn built(messages: &str, target: &str) -> Option<PathBuf> {
    messages.lines().filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok()).find_map(|m| {
        let named = m.pointer("/target/name").and_then(|n| n.as_str()) == Some(target);
        named.then(|| m.get("executable")?.as_str().map(PathBuf::from)).flatten()
    })
}

/// Your folder in Windows (C:\Users\<name>).
fn home() -> Option<String> {
    Env::from_process().get("USERPROFILE").map(str::to_owned).filter(|h| !h.trim().is_empty())
}

/// The built exe read, never started: what keeps it from being shipped, in words.
fn exe_checked(exe: &Path, version: &str) -> Result<(), String> {
    let bytes = std::fs::read(exe).map_err(|e| format!("{}: {e}", exe.display()))?;
    let mut problems = exe::problems(&bytes, places::NAME, EXE, version);
    if home().is_some_and(|h| exe::names_folder(&bytes, &h)) {
        problems.push("it holds the path of your folder in Windows, with your Windows name".to_owned());
    }
    if problems.is_empty() {
        return Ok(());
    }
    Err(format!("{} can't be shipped: {}. The tool made no installer.", exe.display(), problems.join("; ")))
}

/// A new folder in TEMP (short names: a program's deepest file is over 100 characters below it).
pub(crate) fn temporary(name: &str) -> PathBuf {
    let temp = base::guard::long_path(&run::temp_folder());
    let pid = std::process::id();
    (0..).map(|n| temp.join(format!("{name}-{pid}-{n}"))).find(|p| !p.exists()).unwrap_or(temp)
}

/// The command's whole run from its arguments (after "installer"): the exit code.
pub fn main_with(args: &[String]) -> i32 {
    match cli::parse_installer(args) {
        Ok(o) if o.help => {
            println!("{}", cli::INSTALLER_USAGE);
            0
        }
        Ok(o) => match make(&o) {
            Ok(code) => code,
            Err(e) => {
                println!("{e}");
                1
            }
        },
        Err(e) => {
            eprintln!("check installer: {e} (check installer --help lists the options)");
            2
        }
    }
}

/// New lists of the online databases that are on in a new installation, downloaded into `folder` as the app downloads
/// them. A database that doesn't answer keeps the list it has there, and is said.
pub fn new_lists(folder: &Path, net: Net, clock: Arc<dyn Clock>, say: &dyn Fn(&str)) -> Result<(), String> {
    files::make_folder(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    say("New lists of the online databases are on their way …");
    net.set_offline(false);
    let lists = Lists::new(ListFiles::in_folder(folder), net, clock);
    lists.directory(true);
    lists.refresh_now(&lists.sites_for(&Value::Dict(Dict::new())), true);
    let sites = lists.status().sites;
    let failed: Vec<_> = sites.iter().filter_map(|s| s.error.as_ref().map(|e| (s, e))).collect();
    for (site, why) in &failed {
        say(&format!("  {}: {why}", site.name));
    }
    if failed.len() == sites.len() {
        return Err("No online database answered. The lists stay as they were.".to_owned());
    }
    say(&format!("{} new lists, {} databases didn't answer.", sites.len() - failed.len(), failed.len()));
    Ok(())
}

/// From when the lists in `folder` are, in words; a missing one stops the installer.
pub fn lists_words(folder: &Path) -> Result<String, String> {
    if let Some(name) = LISTS.iter().find(|n| !folder.join(n).is_file()) {
        return Err(format!(
            "{name} is not in {}. Add --lists to download it. The tool made no installer.",
            folder.display()
        ));
    }
    let times = databases::load_cache(&folder.join(LISTS[0]));
    let newest = times.values().filter_map(|r| r.get("time")?.as_f64()).fold(0.0, f64::max);
    Ok(format!("The installer's lists of the online databases are from {}.", Moment::local(newest).date()))
}

fn make(o: &InstallerOptions) -> Result<i32, String> {
    let root = run::own_project();
    let version = version(&root)?;
    let quick = cli::Options { quick: true, ..cli::Options::default() };
    let iscc = can_make(find_iscc(&Env::from_process()), || o.no_test || run::run(&quick) == 0)?;
    let tried = o.try_it || o.try_back;
    let lists = root.join("data").join("eq").join("cache");
    if o.lists {
        let net = Net::with_windows_proxy(&version, winsys::proxy::windows_proxy(&winsys::registry::Windows));
        new_lists(&lists, net, Arc::new(SystemClock), &|line| println!("{line}"))?;
    }
    // (a trial and a test build do without them: a fresh clone has none)
    if !tried && !o.test_build {
        println!("{}", lists_words(&lists)?);
    }
    licenses::up_to_date(&root).map_err(|e| format!("{e}\nThe tool made no installer."))?;
    let (exe, launcher) = build(&root, tried)?;
    exe_checked(&exe, &version)?;
    let names = if o.test_build || tried { TEST_BUILD } else { RELEASED };
    let entries = staged(&root, &exe, &lists, &names)?;
    if tried {
        let back = o.try_back;
        return Ok(trial::run(&trial::Given {
            root: &root,
            iscc: &iscc,
            version: &version,
            entries,
            exe,
            launcher,
            back,
        }));
    }
    let out = match &o.out {
        Some(dir) => std::path::absolute(dir).unwrap_or_else(|_| dir.clone()),
        None => root.join("releases"),
    };
    files::make_folder(&out).map_err(|e| format!("{}: {e}", out.display()))?;
    let folder = temporary("aeqs-setup");
    println!("{} files are in the installer. Inno Setup makes it …", entries.len());
    let began = Instant::now();
    let made =
        stage(&entries, &folder).and_then(|()| compile(&iscc, &script(&root), &names, &version, &folder, &out, None));
    let _ = files::remove_tree(&folder);
    let made = made?;
    let size = std::fs::metadata(&made).map_or(0, |m| m.len());
    println!("{}", made_words(&made, size, &version, began.elapsed().as_secs_f64()));
    Ok(0)
}
