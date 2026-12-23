//! The installer tried for real, as its test build (installer --try): installed silently in a temporary folder, started,
//! updated over 1.7.17's layout and over itself while it runs, refused where it must be, and uninstalled, with the
//! settings kept and with them deleted.
//!
//! Your own Timbre may be installed and running on the same PC, so:
//! - only the test build is ever installed (its own app id, name, mutex, channel and taskbar id: installer.rs, Names),
//!   without a window, a desktop shortcut or a start at its end, and it is uninstalled at the end also after a failure;
//! - the program, the shortcuts, AppData, Documents, TEMP and Equalizer APO's config folder are stand-ins in the
//!   trial's folder, and the app's write guard is on for that folder;
//! - the installed app is started only by the e2e tests' launcher (--installed: on a Windows desktop of its own), or
//!   with --quit and --uninstall, which show nothing; everything runs in job objects that end with the trial;
//! - your installed program's folder and shortcuts are listed before and after (names, sizes and times), and must be
//!   the same.

use std::ffi::{OsString, c_void};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant, UNIX_EPOCH};

use base::files;
use base::places::{self, Env};
use serde_json::Value;

use super::{EXE, Entry, ICON, Names, OLD_EXE, OLD_ICON, Source, TEST_BUILD, compile, script, stage, temporary};
use crate::procs::{self, Started};

mod back;

/// What the trial is given: the test build's files, and the launcher.
pub struct Given<'a> {
    pub root: &'a Path,
    pub iscc: &'a Path,
    pub version: &'a str,
    pub entries: Vec<Entry>,
    /// The app built for release.
    pub exe: PathBuf,
    pub launcher: PathBuf,
    /// Going over to the new app from 1.7.17's own installation, and back (--try-back), rather than the usual trial.
    pub back: bool,
}

/// The longest a Setup, an uninstall or a start may take (each takes seconds).
const LIMIT: Duration = Duration::from_secs(180);
/// How long the trial waits for another test build on this PC (another copy of the project's e2e tests) to end: it
/// holds the same mutex, and Setup refuses to run beside it.
const OTHERS: Duration = Duration::from_secs(900);
/// How often a Setup refused because of another test build is started again: the other's tests start one after another.
const TRIES: usize = 10;
/// The app's memory with no window (--tray): Task Manager's private bytes, the e2e tests' limit (TS-A163).
const TRAY_BYTES: u64 = 20 << 20;
const OLD_VERSION: &str = "1.7.17";
const SILENT: [&str; 3] = ["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART"];
const APO_LINE: &str = "Include: Timbre\\switcher.txt";
const OLD_APO_LINE: &str = "Include: AutoEQ Studio\\switcher.txt";
/// 1.7.17's own test build: its names, for its script.
const OLD_TEST_BUILD: Names = Names { app: places::OLD_TEST_NAME, exe: OLD_EXE, icon: OLD_ICON, ..TEST_BUILD };
/// Variables of this process that would change the places or the browser of what the trial starts.
const NOT_PASSED: &[&str] = &[
    "AUTOEQSTUDIO_ROOT",
    "AUTOEQSTUDIO_DATA",
    "AUTOEQSTUDIO_FAIL_AT_START",
    "HOMEDRIVE",
    "HOMEPATH",
    "OneDrive",
    "OneDriveConsumer",
    "TMPDIR",
    "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS",
    "WEBVIEW2_BROWSER_EXECUTABLE_FOLDER",
    "WEBVIEW2_USER_DATA_FOLDER",
];

#[link(name = "kernel32")]
unsafe extern "system" {
    fn CreateMutexW(attributes: *const c_void, owned: i32, name: *const u16) -> *mut c_void;
    fn OpenMutexW(access: u32, inherit: i32, name: *const u16) -> *mut c_void;
    fn CloseHandle(handle: *mut c_void) -> i32;
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

/// The test build's mutex, held as a running copy holds it; let go when dropped.
struct Held(*mut c_void);

impl Held {
    fn new() -> Held {
        // SAFETY: no attributes, a name that ends in 0; the handle is closed once, by drop.
        Held(unsafe { CreateMutexW(std::ptr::null(), 0, wide(TEST_BUILD.mutex).as_ptr()) })
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: this value's own handle.
            unsafe { CloseHandle(self.0) };
        }
    }
}

fn test_build_runs() -> bool {
    const SYNCHRONIZE: u32 = 0x0010_0000;
    // SAFETY: a name that ends in 0; the handle is closed at once.
    let handle = unsafe { OpenMutexW(SYNCHRONIZE, 0, wide(TEST_BUILD.mutex).as_ptr()) };
    if !handle.is_null() {
        // SAFETY: the handle opened above.
        unsafe { CloseHandle(handle) };
    }
    !handle.is_null()
}

/// Waits until `done` says so, for up to `limit`; whether it did.
fn wait_for(limit: Duration, mut done: impl FnMut() -> bool) -> bool {
    let began = Instant::now();
    loop {
        if done() {
            return true;
        }
        if began.elapsed() >= limit {
            return false;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Your installed Timbre's files and shortcuts: each one's path, size and time, nothing of what is in them.
fn owner_places(env: &Env) -> Vec<String> {
    let mut found = Vec::new();
    let mut note = |path: &Path| {
        if let Ok(m) = std::fs::metadata(path) {
            let time = m.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).unwrap_or_default();
            found.push(format!("{} {} {}", path.display(), m.len(), time.as_nanos()));
        }
    };
    let folder = |name: &str, inside: &[&str]| {
        env.get(name).map(|top| inside.iter().fold(PathBuf::from(top), |p, part| p.join(part)))
    };
    for name in [places::NAME, places::OLD_NAME] {
        if let Some(program) = folder("LOCALAPPDATA", &["Programs", name]) {
            super::files_under(&program).unwrap_or_default().iter().for_each(|(_, path)| note(path));
        }
    }
    for shortcuts in [
        folder("APPDATA", &["Microsoft", "Windows", "Start Menu", "Programs"]),
        folder("USERPROFILE", &["Desktop"]),
        folder("OneDrive", &["Desktop"]),
    ]
    .into_iter()
    .flatten()
    {
        for name in [places::NAME, places::TEST_NAME, places::OLD_NAME, places::OLD_TEST_NAME] {
            note(&shortcuts.join(format!("{name}.lnk")));
        }
    }
    found.sort();
    found
}

/// The entry of the test build in Windows' Installed apps: its values, or none when it isn't there.
fn windows_entry() -> Option<Vec<(String, String)>> {
    let key = format!(r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\{{{}}}_is1", TEST_BUILD.guid);
    let mut c = Command::new("reg.exe");
    c.args(["query", &key]).stdout(Stdio::piped()).stderr(Stdio::null());
    let said = procs::start(&mut c).ok()?.child.wait_with_output().ok()?;
    said.status.success().then(|| {
        let text = String::from_utf8_lossy(&said.stdout).into_owned();
        text.lines()
            .filter_map(|l| {
                let (name, rest) = l.trim().split_once("    ")?;
                Some((name.to_owned(), rest.trim().split_once("    ").map_or("", |(_, v)| v.trim()).to_owned()))
            })
            .collect()
    })
}

/// The installed app on the launcher's desktop.
struct App {
    started: Started,
    lines: Receiver<Value>,
}

impl App {
    fn ask(&mut self, word: &str) -> Option<Value> {
        writeln!(self.started.child.stdin.as_mut()?, "{word}").ok()?;
        self.next()
    }

    fn next(&self) -> Option<Value> {
        self.lines.recv_timeout(LIMIT).ok()
    }

    /// The run's end, asked for with "stop" (the app has ended by itself, or gets a moment for it).
    fn stop(mut self) -> Value {
        let end = self.ask("stop").unwrap_or_default();
        let _ = self.started.child.wait();
        end
    }
}

struct Trial<'a> {
    given: &'a Given<'a>,
    /// The trial's folder, laid out as the launcher lays out a session (home\, tmp\, apo\, old\).
    folder: PathBuf,
    /// Where the test build is installed.
    program: PathBuf,
    vars: Vec<(&'static str, String)>,
    failed: usize,
    checks: usize,
    runs: usize,
}

/// A Setup's or an uninstall's end: its exit code (none: it ran too long and was ended) and its log.
struct Ran {
    code: Option<i32>,
    log: String,
    seconds: f64,
}

impl Trial<'_> {
    fn check(&mut self, name: &str, ok: bool, detail: &dyn std::fmt::Debug) {
        self.checks += 1;
        if ok {
            println!("ok   {name}");
        } else {
            self.failed += 1;
            println!("FAIL {name}\n     {detail:?}");
        }
    }

    fn at(&self, inside: &str) -> PathBuf {
        self.folder.join(inside)
    }

    /// The app's folder in this one: 1.7.17's where it is there, as the app and the installer pick it.
    fn own_folder(&self, top: &str) -> PathBuf {
        let old = self.at(top).join(OLD_TEST_BUILD.app);
        if old.is_dir() { old } else { self.at(top).join(TEST_BUILD.app) }
    }

    fn roaming(&self) -> PathBuf {
        self.own_folder("home/AppData/Roaming")
    }

    fn local(&self) -> PathBuf {
        self.own_folder("home/AppData/Local")
    }

    /// The Start menu shortcut of this app or of 1.7.17.
    fn shortcut(&self, names: &Names) -> PathBuf {
        self.at("start menu").join(format!("{}.lnk", names.app))
    }

    /// The program installed here: over 1.7.17 it has 1.7.17's file name.
    fn exe(&self) -> &'static str {
        if self.program.join("runtime").join(OLD_EXE).is_file() { OLD_EXE } else { EXE }
    }

    fn app_log(&self) -> Vec<String> {
        let text = files::read(&self.roaming().join("app.log")).unwrap_or_default();
        text.lines().map(str::to_owned).collect()
    }

    fn write(&self, to: &Path, text: &str) -> Result<(), String> {
        files::make_folder(to.parent().unwrap_or(to))
            .and_then(|()| files::write_atomic(to, text.as_bytes()))
            .map_err(|e| format!("{}: {e}", to.display()))
    }

    /// `exe` (a Setup, or the uninstaller) run silently to its end, with everything it starts.
    fn run(&mut self, exe: &Path, options: &[String]) -> Ran {
        self.runs += 1;
        let log = self.at(&format!("setup {}.log", self.runs));
        let mut c = Command::new(exe);
        c.args(SILENT).arg(format!("/LOG={}", log.display())).args(options).current_dir(&self.folder);
        for name in NOT_PASSED {
            c.env_remove(name);
        }
        c.envs(self.vars.iter().map(|(k, v)| (*k, v))).stdout(Stdio::null()).stderr(Stdio::null());
        let began = Instant::now();
        let mut code = None;
        if let Ok(mut run) = procs::start(&mut c) {
            // (the uninstaller goes on in a copy of itself in TEMP: its end is the end of all it started)
            let ended = wait_for(LIMIT, || {
                let done = matches!(run.child.try_wait(), Ok(Some(_)));
                done && run.job.as_ref().is_none_or(|j| j.active() == 0)
            });
            if ended {
                code = run.child.wait().ok().and_then(|s| s.code());
            } else if let Some(job) = &run.job {
                job.end();
            }
        }
        Ran { code, log: files::read(&log).unwrap_or_default(), seconds: began.elapsed().as_secs_f64() }
    }

    /// A Setup's options: `folder` given to it, or none (it takes the last install's).
    fn options(&self, folder: Option<&Path>) -> Vec<String> {
        let (menu, desktop) = (self.at("start menu"), self.at("desktop"));
        let mut options = vec![format!("/PROGRAMS={}", menu.display()), format!("/DESKTOP={}", desktop.display())];
        options.extend(folder.map(|f| format!("/DIR={}", f.display())));
        options
    }

    fn install(&mut self, setup: &Path, folder: Option<&Path>) -> Result<Ran, String> {
        let options = self.options(folder);
        self.run_alone(setup, &options)
    }

    fn uninstall(&mut self, options: &[String]) -> Result<Ran, String> {
        self.run_alone(&self.program.join("unins000.exe"), options)
    }

    /// `run`, again when it was refused only because another copy's test build ran at that moment: a test build of
    /// another copy of the project holds the same mutex, and this trial's own app has ended by then (it was asked).
    fn run_alone(&mut self, exe: &Path, options: &[String]) -> Result<Ran, String> {
        let mut ran = self.run(exe, options);
        for _ in 0..TRIES {
            let refused =
                ran.log.contains("is open. Stop it") || (ran.code == Some(1) && exe.ends_with("unins000.exe"));
            if !refused {
                break;
            }
            self.alone()?;
            ran = self.run(exe, options);
        }
        Ok(ran)
    }

    /// Waits until no other test build runs on this PC (this trial's own have ended when it is asked).
    fn alone(&self) -> Result<(), String> {
        if test_build_runs() {
            println!("     (another test build runs on this PC: waiting for its end)");
        }
        if wait_for(OTHERS, || !test_build_runs()) {
            return Ok(());
        }
        Err("another test build of Timbre still runs on this PC: try again when its tests have ended".to_owned())
    }

    /// The installed app started by the launcher; its first line ("port", or "started" with --tray).
    fn start(&self, options: &[&str]) -> Result<(App, Value), String> {
        self.launch(&[], options)
    }

    /// `start` with more of the launcher's own options.
    fn launch(&self, more: &[OsString], options: &[&str]) -> Result<(App, Value), String> {
        let mut c = Command::new(&self.given.launcher);
        c.arg("--app").arg(self.program.join("runtime").join(self.exe()));
        c.arg("--session").arg(&self.folder).arg("--installed").args(more);
        options.iter().for_each(|o| {
            c.args(["--arg", o]);
        });
        c.env_remove("AUTOEQSTUDIO_TEST_ROOTS").stdin(Stdio::piped()).stdout(Stdio::piped());
        let mut started = procs::start_with_input(&mut c).map_err(|e| format!("the launcher: {e}"))?;
        let out = started.child.stdout.take().ok_or("the launcher has no output")?;
        let (send, lines) = channel();
        std::thread::spawn(move || {
            for line in BufReader::new(out).lines().map_while(Result::ok) {
                if let Ok(v) = serde_json::from_str(&line)
                    && send.send(v).is_err()
                {
                    return;
                }
            }
        });
        let app = App { started, lines };
        let first = app.next().ok_or("the launcher said nothing")?;
        if ["port", "started"].contains(&event(&first)) { Ok((app, first)) } else { Err(first.to_string()) }
    }

    /// The files of the program's folder by their paths in it, without the uninstaller's own.
    fn installed(&self) -> Vec<String> {
        let all = super::files_under(&self.program).unwrap_or_default();
        all.into_iter().map(|(to, _)| to).filter(|to| !to.starts_with("unins000.")).collect()
    }

    /// Whether the program's folder holds the test build's files, each as it was staged, and nothing else; `over`
    /// 1.7.17 the program and its icon with 1.7.17's file names.
    fn as_staged(&self, over: bool) -> Vec<String> {
        let named = |to: &str| match to {
            _ if !over => to.to_owned(),
            ICON => OLD_ICON.to_owned(),
            _ => to.replace(&format!("runtime/{EXE}"), &format!("runtime/{OLD_EXE}")),
        };
        let want: Vec<String> = self.given.entries.iter().map(|e| named(&e.to)).collect();
        let have = self.installed();
        let mut wrong: Vec<String> = have.iter().filter(|h| !want.contains(h)).cloned().collect();
        for e in &self.given.entries {
            let there = std::fs::read(self.program.join(named(&e.to))).ok();
            let staged = match &e.from {
                Source::File(from) => std::fs::read(from).ok(),
                Source::Bytes(bytes) => Some(bytes.clone()),
            };
            if there.is_none() || there != staged {
                wrong.push(format!("{} (missing, or not as staged)", e.to));
            }
        }
        wrong
    }

    /// Equalizer APO's stand-in config, as the app leaves it when it is set up.
    fn apo_config(&self) -> PathBuf {
        self.at("apo/config/config.txt")
    }

    fn set_up_apo(&self, line: &str) -> Result<(), String> {
        self.write(&self.apo_config(), &format!("Preamp: 0 dB\r\n{line}\r\n"))
    }

    fn apo_is_clean(&self) -> bool {
        files::read(&self.apo_config()).is_ok_and(|t| t.starts_with("Preamp: 0 dB") && !t.contains("switcher.txt"))
    }

    /// 1.7.17's installer from its own script (the tag python-final), as its test build: a few files where 1.7.17's
    /// are, and the new app in the place of its launcher (which would need Python). Its shortcuts go to the trial's
    /// folder and carry the test build's taskbar id.
    fn old_setup(&self) -> Result<Option<PathBuf>, String> {
        let mut git = Command::new("git");
        git.args(["show", "python-final:app/tools/installer.iss"]).current_dir(self.given.root);
        git.stdout(Stdio::piped()).stderr(Stdio::null());
        let said = procs::start(&mut git).and_then(|s| s.child.wait_with_output()).map_err(|e| format!("git: {e}"))?;
        if !said.status.success() {
            return Ok(None);
        }
        let mut text = String::from_utf8_lossy(&said.stdout).into_owned();
        for (from, to, times) in [
            ("{autoprograms}", "{param:PROGRAMS|{autoprograms}}", 1),
            ("{autodesktop}", "{param:DESKTOP|{autodesktop}}", 1),
            ("\"AutoEQStudio.AutoEQStudio\"", "\"AutoEQStudio.AutoEQStudioTest\"", 2),
        ] {
            if text.matches(from).count() != times {
                return Err(format!("1.7.17's script has {from} another number of times than {times}"));
            }
            text = text.replace(from, to);
        }
        let script = self.at("1.7.17.iss");
        self.write(&script, &text)?;
        let bytes = |to: &str, text: &str| Entry { to: to.to_owned(), from: Source::Bytes(text.into()) };
        let mut entries: Vec<Entry> = self.given.entries.iter().filter(|e| e.to == ICON).cloned().collect();
        entries.iter_mut().for_each(|e| e.to = OLD_ICON.to_owned());
        entries.push(Entry { to: format!("runtime/{OLD_EXE}"), from: Source::File(self.given.exe.clone()) });
        entries.extend([
            bytes("runtime/installed.txt", "stand-in\r\n"),
            bytes("runtime/test-build.txt", "stand-in\r\n"),
            bytes("runtime/python314.dll", "stand-in"),
            bytes("runtime/Lib/site-packages/PySide6/QtCore.pyd", "stand-in"),
            bytes("app/start.py", "# stand-in\r\n"),
            bytes("app/installed.txt", "stand-in\r\n"),
            bytes("app/test-build.txt", "stand-in\r\n"),
            bytes("app/ui/window.py", "# stand-in\r\n"),
            bytes("samples/a sample of 1.7.17.txt", "20 0\r\n"),
            bytes("first-start/sources.json", "{}"),
        ]);
        let folder = self.at("old stage");
        stage(&entries, &folder)?;
        // (made in a folder of its own: only the version tells its name from the new one's)
        let out = self.at("old");
        compile(self.given.iscc, &script, &OLD_TEST_BUILD, OLD_VERSION, &folder, &out, None).map(Some)
    }

    /// Whether the shortcut of this app or of 1.7.17 starts the program with start.py's path, and carries the taskbar id.
    fn shortcut_keeps_its_form(&self, names: &Names) -> bool {
        let link = std::fs::read(self.shortcut(names)).unwrap_or_default();
        let holds = |text: &str| {
            let units: Vec<u8> = text.encode_utf16().flat_map(u16::to_le_bytes).collect();
            link.windows(units.len()).any(|w| w == units)
        };
        holds(&format!("\\runtime\\{}", self.exe())) && holds("\\app\\start.py\"") && holds(TEST_BUILD.taskbar_id)
    }

    fn steps(&mut self) -> Result<(), String> {
        if self.given.back {
            return self.over_and_back();
        }
        let folder = self.at("stage");
        stage(&self.given.entries, &folder)?;
        let setup = compile(
            self.given.iscc,
            &script(self.given.root),
            &TEST_BUILD,
            self.given.version,
            &folder,
            &self.at("new"),
            None,
        )?;
        self.new_installation(&setup)?;
        self.refusals(&setup)?;
        self.over_1_7_17(&setup)
    }

    /// On a PC that never had Timbre, then uninstalled with its settings.
    fn new_installation(&mut self, setup: &Path) -> Result<(), String> {
        self.alone()?;
        // (a folder that was there before, with something of yours under a name of the program's)
        let yours = self.program.join("samples").join("Mine.txt");
        self.write(&yours, "yours")?;
        let ran = self.install(setup, Some(&self.program.clone()))?;
        let there = || files::read(&yours).is_ok_and(|t| t == "yours");
        let (code, stayed) = (ran.code, there());
        let ran = self.uninstall(&[])?;
        self.check(
            "install: into a folder that has files of yours, neither Setup nor the uninstaller deletes them",
            (code, ran.code) == (Some(0), Some(0)) && stayed && there(),
            &(code, stayed, ran.code, there(), last_lines(&ran.log)),
        );
        files::remove_tree(&self.program).map_err(|e| e.to_string())?;
        let ran = self.install(setup, Some(&self.program.clone()))?;
        let (wrong, entry, link) = (self.as_staged(false), windows_entry(), self.shortcut(&TEST_BUILD).is_file());
        let value =
            |name: &str| entry.iter().flatten().find(|(n, _)| n == name).map(|(_, v)| v.clone()).unwrap_or_default();
        self.check(
            &format!(
                "install: a silent install puts the program's files in place, exactly the staged ones, with a Start \
                 menu shortcut, no desktop one and an entry in Windows' Installed apps ({:.1} s)",
                ran.seconds
            ),
            ran.code == Some(0)
                && wrong.is_empty()
                && link
                && !self.at("desktop").join(format!("{}.lnk", TEST_BUILD.app)).exists()
                && value("DisplayName") == TEST_BUILD.app
                && value("DisplayVersion") == self.given.version
                && value("Publisher") == TEST_BUILD.app,
            &(ran.code, wrong, link, &entry, last_lines(&ran.log)),
        );
        self.check(
            "install: the shortcut keeps 1.7.17's form (the program, start.py's path as its argument) and carries the \
             taskbar id",
            self.shortcut_keeps_its_form(&TEST_BUILD) && self.exe() == EXE,
            &self.shortcut(&TEST_BUILD),
        );
        self.set_up_apo(APO_LINE)?;
        let (mut app, _) = self.start(&["--tray"])?;
        let up = wait_for(LIMIT, || self.app_log().iter().any(|l| l.contains("Started with no window (--tray)")));
        // (what the start took is given back a moment later: measured once it stays the same)
        let (mut bytes, mut same) = (u64::MAX, 0);
        wait_for(Duration::from_secs(20), || {
            std::thread::sleep(Duration::from_millis(200));
            let now = app.ask("measure").and_then(|m| m["private"].as_u64()).unwrap_or(u64::MAX);
            same = if now.abs_diff(bytes) < 1 << 18 { same + 1 } else { 0 };
            bytes = now;
            same >= 5
        });
        self.check(
            &format!(
                "install: started with Windows (--tray, no window) the installed app takes at most 20 MB ({:.1} MB)",
                bytes as f64 / f64::from(1 << 20)
            ),
            up && bytes <= TRAY_BYTES,
            &(up, bytes),
        );
        let documents = self.at("home/Documents").join(TEST_BUILD.app);
        // (as an update of the app and its downloads leave them; venv: 1.7.17's, never the installer's to delete)
        for inside in ["cache/databases.json", "downloads/a curve.txt", "WebView2/a file", "venv/a file"] {
            self.write(&self.local().join(inside), "stand-in")?;
        }
        self.write(&documents.join("Targets").join("Mine.csv"), "20,0\r\n")?;
        let ran = self.uninstall(&["/DELETEDATA=yes".to_owned()])?;
        let end = app.stop();
        self.check(
            &format!("uninstall: it closes the running app, which ends by itself ({:.1} s)", ran.seconds),
            ran.code == Some(0) && end["ended_by_itself"] == true && end["exit_code"] == 0,
            &(ran.code, &end, last_lines(&ran.log)),
        );
        self.gone("uninstall");
        let left: Vec<String> =
            super::files_under(&self.local()).unwrap_or_default().into_iter().map(|(to, _)| to).collect();
        self.check(
            "uninstall: with Yes to its question the settings, History and downloaded curves go; your targets, \
             measurements and saved EQs stay, and so does what isn't the installed app's",
            !self.roaming().exists() && left == ["venv/a file"] && documents.join("Targets").join("Mine.csv").is_file(),
            &(self.roaming().exists(), &left),
        );
        Ok(())
    }

    /// The program, its shortcut and its entry are gone, and Timbre is out of Equalizer APO's config.
    fn gone(&mut self, when: &str) {
        let left = self.installed();
        let shortcut = [TEST_BUILD, OLD_TEST_BUILD].iter().any(|n| self.shortcut(n).exists());
        let state = (self.program.exists(), shortcut, windows_entry().is_some(), self.apo_is_clean());
        self.check(
            &format!(
                "{when}: the program's folder, its shortcut and its entry in Installed apps are gone, and \
                 Timbre's line is out of Equalizer APO's config.txt (its other lines stay)"
            ),
            state == (false, false, false, true),
            &(state, left),
        );
    }

    fn refusals(&mut self, setup: &Path) -> Result<(), String> {
        self.alone()?;
        let long = self.at(&"a long folder name ".repeat(8).trim_end().replace(' ', "-"));
        let ran = self.install(setup, Some(&long))?;
        self.check(
            "install: a folder with a path over 130 characters is refused (Windows' limit is 260), nothing is installed",
            long.as_os_str().len() > 130
                && ran.code.is_some_and(|c| c != 0)
                && !long.exists()
                && windows_entry().is_none()
                && ran.log.contains("path is too long"),
            &(ran.code, long.exists(), last_lines(&ran.log)),
        );
        let ran = {
            // (a copy that runs from a folder of its own: the installer has no way to ask it)
            let _held = Held::new();
            let options = self.options(Some(&self.program));
            self.run(setup, &options)
        };
        self.check(
            "install: while another copy runs that it can't close, it changes nothing and says to stop it from the tray",
            ran.code.is_some_and(|c| c != 0)
                && self.installed().is_empty()
                && windows_entry().is_none()
                && ran.log.contains(&format!(
                    "{} is open. Stop it from its icon in the tray. Then start Setup again.",
                    OLD_TEST_BUILD.app
                )),
            &(ran.code, self.installed(), last_lines(&ran.log)),
        );
        Ok(())
    }

    /// Over 1.7.17, then over itself while it runs, then uninstalled with the settings kept.
    fn over_1_7_17(&mut self, setup: &Path) -> Result<(), String> {
        self.alone()?;
        let program = self.program.clone();
        let Some(old) = self.old_setup()? else {
            println!("skip update: over 1.7.17  (git has no tag python-final here)");
            return Ok(());
        };
        let ran = self.install(&old, Some(&program))?;
        if ran.code != Some(0) {
            return Err(format!("the stand-in of 1.7.17 wasn't installed: {:?} {:?}", ran.code, last_lines(&ran.log)));
        }
        let roaming = self.at("home/AppData/Roaming").join(OLD_TEST_BUILD.app);
        let local = self.at("home/AppData/Local").join(OLD_TEST_BUILD.app);
        let settings = [
            (roaming.join("settings.json"), "{\"theme\": \"dark\"}"),
            (roaming.join("eq").join("history.json"), "[]"),
            (local.join("downloads").join("a curve.txt"), "20 0\r\n"),
        ];
        for (to, text) in &settings {
            self.write(to, text)?;
        }
        let kept = || settings.iter().all(|(at, text)| files::read(at).is_ok_and(|t| t == *text));
        self.set_up_apo(OLD_APO_LINE)?;
        let config = files::read(&self.apo_config()).unwrap_or_default();
        let ran = self.install(setup, None)?;
        let (wrong, entry) = (self.as_staged(true), windows_entry().unwrap_or_default());
        let version = entry.iter().find(|(n, _)| n == "DisplayVersion").map(|(_, v)| v.as_str());
        self.check(
            "update: over 1.7.17 it takes the same folder, and no file of the old version is left (its Python, its app \
             folder's files, its samples); one entry in Installed apps, with the new version",
            ran.code == Some(0)
                && wrong.is_empty()
                && version == Some(self.given.version)
                && !program.join("unins001.exe").exists(),
            &(ran.code, wrong, version, last_lines(&ran.log)),
        );
        let named = entry.iter().find(|(n, _)| n == "DisplayName").map(|(_, v)| v.as_str());
        let icon = entry.iter().find(|(n, _)| n == "DisplayIcon").map(|(_, v)| v.as_str());
        self.check(
            "update: over 1.7.17 the shortcut and the entry in Installed apps have the new name and 1.7.17's shortcut is \
             gone, while the program keeps 1.7.17's file name (a pin on the taskbar and Start with Windows name it)",
            self.shortcut_keeps_its_form(&TEST_BUILD)
                && self.exe() == OLD_EXE
                && !self.shortcut(&OLD_TEST_BUILD).exists()
                && named == Some(TEST_BUILD.app)
                && icon.is_some_and(|i| i.ends_with(OLD_ICON) && Path::new(i).is_file()),
            &(self.shortcut(&TEST_BUILD), self.exe(), named, icon),
        );
        self.check(
            "update: your settings, History, downloads and Equalizer APO's config.txt stay as they were",
            kept() && files::read(&self.apo_config()).is_ok_and(|t| t == config),
            &files::read(&self.apo_config()),
        );
        let (mut app, first) = self.start(&[])?;
        let mut shown = Value::Null;
        let there = wait_for(Duration::from_secs(60), || {
            shown = app.ask("measure").unwrap_or_default();
            shown["shown"].as_array().is_some_and(|s| !s.is_empty()) || shown["alive"] == false
        });
        let log = self.app_log();
        self.check(
            &format!(
                "update: the installed app starts and shows its window, its page ready, on 1.7.17's settings (the web \
                 view after {} ms)",
                first["ms_to_port"]
            ),
            there
                && shown["alive"] == true
                && log.iter().any(|l| l.contains(&format!("{} started (installed;", self.given.version)))
                && !log.iter().any(|l| l.contains("didn't say it was ready") || l.contains("A fault")),
            &(&shown, &log),
        );
        // (not run_alone: a first Setup that was refused would be hidden by its second try)
        let options = self.options(None);
        let ran = self.run(setup, &options);
        let end = app.stop();
        let wrong = self.as_staged(true);
        self.check(
            &format!(
                "update: over a running copy it closes it first, and the copy ends by itself, its page's saves done \
                 ({:.1} s)",
                ran.seconds
            ),
            ran.code == Some(0) && wrong.is_empty() && end["ended_by_itself"] == true && end["exit_code"] == 0,
            &(ran.code, wrong, &end, last_lines(&ran.log)),
        );
        self.check(
            "install: the installed app never showed a window on your desktop nor took the focus",
            end["owner_desktop_windows"] == 0 && end["focus_taken"] == 0,
            &end,
        );
        self.alone()?;
        files::remove_tree(&self.program.join("runtime")).map_err(|e| e.to_string())?;
        let ran = self.install(setup, None)?;
        let wrong = self.as_staged(true);
        self.check(
            "update: after a Setup over 1.7.17 that was cut off (the program deleted, not yet copied) the next one still \
             gives it 1.7.17's file name",
            ran.code == Some(0) && wrong.is_empty(),
            &(ran.code, wrong, last_lines(&ran.log)),
        );
        self.set_up_apo(OLD_APO_LINE)?;
        let before = self.app_log().iter().filter(|l| l.contains("Uninstall:")).count();
        let ran = self.uninstall(&[])?;
        self.gone("uninstall over 1.7.17");
        // (Windows' list of what to undo has the step of each of the four Setups above, 1.7.17's first: Inno Setup says
        // each one it runs and each one it passes over)
        let count = |words: &str, of: &str| ran.log.lines().filter(|l| l.contains(words) && l.contains(of)).count();
        let asked = count("Running Exec parameters:", "--uninstall");
        let passed_over = count("Skipping RunOnceId \"TakeOutOfApo\"", OLD_EXE);
        let said = self.app_log().iter().filter(|l| l.contains("Uninstall:")).count() - before;
        self.check(
            "uninstall over 1.7.17: Timbre is taken out of Equalizer APO once, not once for each version that \
             was installed",
            ran.code == Some(0) && (asked, passed_over, said) == (1, 3, 1),
            &(ran.code, asked, passed_over, said, last_lines(&ran.log)),
        );
        self.check(
            "uninstall: with No to its question (a silent one doesn't ask) the settings, History and downloaded curves \
             stay",
            settings.iter().all(|(at, _)| at.is_file()) && !self.local().join("WebView2").exists(),
            &(super::files_under(&self.roaming()), super::files_under(&self.local())),
        );
        let program = self.program.clone();
        let again = self.install(setup, Some(&program))?;
        let mine = self.at("home/Documents").join(OLD_TEST_BUILD.app).join("Targets").join("Mine.csv");
        self.write(&mine, "20,0\r\n")?;
        let ran = self.uninstall(&["/DELETEDATA=yes".to_owned()])?;
        self.check(
            "uninstall: on a PC that had 1.7.17, Yes deletes the settings, History and downloaded curves in the folders \
             with its name; your files in Documents stay",
            (again.code, ran.code) == (Some(0), Some(0))
                && !self.at("home/AppData/Roaming").join(OLD_TEST_BUILD.app).exists()
                && ["cache", "downloads"].iter().all(|d| !self.local().join(d).exists())
                && mine.is_file(),
            &(again.code, ran.code, super::files_under(&self.at("home")), last_lines(&ran.log)),
        );
        Ok(())
    }

    /// The test build off this PC whatever happened: uninstalled when it is still there.
    fn clean_up(&mut self) -> bool {
        // (wherever Windows says that it is: a Setup that chose another folder is a FAIL above, and goes all the same)
        let entry = windows_entry().unwrap_or_default();
        if let Some((_, at)) = entry.iter().find(|(n, _)| n == "InstallLocation") {
            self.program = PathBuf::from(at.trim_end_matches('\\'));
        }
        if self.program.join("unins000.exe").is_file() {
            let ran = self.alone().and_then(|()| self.uninstall(&["/DELETEDATA=yes".to_owned()]));
            println!("     (uninstalled at the end: {:?})", ran.map(|r| r.code));
        }
        windows_entry().is_none() && !self.program.exists()
    }
}

fn event(line: &Value) -> &str {
    line["event"].as_str().unwrap_or("")
}

/// The end of a log, for a FAIL line.
fn last_lines(log: &str) -> Vec<&str> {
    let lines: Vec<&str> = log.lines().collect();
    lines[lines.len().saturating_sub(12)..].to_vec()
}

/// The whole trial: 0 when everything was right, else 1.
pub fn run(given: &Given<'_>) -> i32 {
    let began = Instant::now();
    if windows_entry().is_some() {
        println!("Timbre (test) is installed on this PC. Uninstall it in Windows' Settings › Apps, then try again.");
        return 1;
    }
    if given.back {
        let why = back::missing(given.root);
        if !why.is_empty() {
            println!("{why}: --try-back needs it.");
            return 1;
        }
    }
    let env = Env::from_process();
    let before = owner_places(&env);
    let folder = temporary("aeqs-try");
    let text = |inside: &str| folder.join(inside).display().to_string();
    let mut trial = Trial {
        given,
        program: folder.join("Programs").join(TEST_BUILD.app),
        // (the same as the launcher gives the app: its channel comes from the config folder's path, and Setup's --quit
        // must reach it)
        vars: vec![
            ("USERPROFILE", text("home")),
            ("APPDATA", text("home\\AppData\\Roaming")),
            ("LOCALAPPDATA", text("home\\AppData\\Local")),
            ("TEMP", text("tmp")),
            ("TMP", text("tmp")),
            ("AUTOEQSTUDIO_DOCUMENTS", text("home\\Documents")),
            ("AUTOEQSTUDIO_DOWNLOADS", text("home\\Downloads")),
            ("AUTOEQSTUDIO_APO_CONFIG", text("apo\\config")),
            ("AUTOEQSTUDIO_APO_INSTALL", text("apo")),
            ("AUTOEQSTUDIO_OLD_SETTINGS", text("old\\settings.json")),
            ("AUTOEQSTUDIO_TEST_ROOTS", folder.display().to_string()),
            ("AUTOEQSTUDIO_NO_HOTKEYS", "1".to_owned()),
            ("AUTOEQSTUDIO_NO_MESSAGE_BOX", "1".to_owned()),
        ],
        folder,
        failed: 0,
        checks: 0,
        runs: 0,
    };
    for inside in [
        "home/AppData/Roaming",
        "home/AppData/Local",
        "home/Documents",
        "home/Downloads",
        "tmp",
        "apo/config",
        "start menu",
        "desktop",
        "old",
        "new",
    ] {
        if let Err(e) = files::make_folder(&trial.at(inside)) {
            println!("{}: {e}", trial.at(inside).display());
            return 1;
        }
    }
    // (a fault of the trial itself is a failure too, and the test build still goes)
    let ended = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| trial.steps()))
        .unwrap_or_else(|_| Err("a fault of the trial".to_owned()));
    if let Err(why) = &ended {
        trial.check("install: the trial went through to its end", false, why);
    }
    let clean = trial.clean_up();
    trial.check("install: nothing of the test build is left on this PC", clean, &windows_entry());
    let after = owner_places(&env);
    let changed: Vec<&String> =
        before.iter().filter(|b| !after.contains(b)).chain(after.iter().filter(|a| !before.contains(a))).collect();
    trial.check(
        &format!(
            "install: your own Timbre's program folder and shortcuts are as before ({} files, by name, size and \
             time)",
            before.len()
        ),
        changed.is_empty(),
        &changed,
    );
    if trial.failed == 0 {
        // (the uninstaller holds some files for a moment after it is done)
        let gone = wait_for(Duration::from_secs(20), || files::remove_tree(&trial.folder).is_ok());
        trial.check("install: nothing of the trial is left in the temporary folder", gone, &trial.folder.clone());
    } else {
        println!("The trial's folder, with each Setup's log: {}", trial.folder.display());
    }
    println!(
        "{} checks in {}. {}",
        trial.checks,
        crate::report::duration(began.elapsed().as_secs_f64()),
        match trial.failed {
            0 => "All checks passed.".to_owned(),
            n => format!("{n} check(s) failed."),
        }
    );
    i32::from(trial.failed > 0)
}
