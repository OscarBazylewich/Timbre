//! The app's start (start.py's main, plan 1.4, S5's and S7's rules for G5), in this order:
//! 1. the start options, read by the app itself (nothing of the command line goes to Tauri or WebView2: SH-ST-14);
//!    an argument ending in "start.py" is passed over, so 1.7.17's shortcuts, pin and Run value keep working;
//! 2. the places, and the names this copy runs under (names.rs: test names for a test copy, the test build and a
//!    debug build); the WEBVIEW2_* variables out of the environment (only the test build keeps them, for the e2e
//!    driver's debugging port);
//! 3. `--quit` and `--uninstall`: no window and no Tauri: the running copy is asked to quit and waited for;
//! 4. `--restarted`: a wait until the old copy's channel has gone; then a second start asks the running copy to show
//!    itself and ends, before the log is opened (the running copy holds it);
//! 5. the log and its start line, the channel's server, the mutex, the app id, the DPI awareness (all before any
//!    window), then side by side the Studio with the switcher, the tray and the hotkeys (running.rs), and Tauri: with
//!    `--tray` no window at all (T4), else the main window.
//!
//! The app keeps running with no window (SH-ST-15): Tauri's request to exit when the last window goes is refused;
//! only the app's own quit ends it. A panic during the start is said in the failed-start box (SH-ST-13), after the
//! log has it; later ones only go to the log (a command's panic is its internal error: commands::guarded).

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use base::clock::SystemClock;
use base::log::{self, Log};
use base::places::{Env, Places};
use switcher::Apo;
use tauri::{AppHandle, Manager, RunEvent};
use winsys::instance::client::{QUIT_WAIT, RESTART_WAIT};
use winsys::instance::{Asked, Channel, Heard, MutexName, Word, ask_running, channel_gone, listen, mutex};

use crate::names::{self, Identity};
use crate::parts::{self, Parts};
use crate::windows::Shell;
use crate::{commands, faults, life, process, running, titlebar, try_it, windows};

/// The start options (start.py reads sys.argv itself).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Options {
    /// Windows' sign-in (the Run value): no window, only the tray.
    pub tray: bool,
    /// The installer: ask the running copy to quit, and wait for it.
    pub quit: bool,
    /// The uninstaller: as --quit, then take the app out of Equalizer APO's config.txt and Start with Windows.
    pub uninstall: bool,
    /// The app's own restart: wait until the old copy's channel has gone.
    pub restarted: bool,
}

impl Options {
    /// The options from the command line after the program's name. Any other argument is passed over (start.py
    /// asked only whether each option was there), "…\app\start.py" of 1.7.17's shortcuts among them.
    pub fn read(args: impl IntoIterator<Item = String>) -> Options {
        let mut o = Options::default();
        for a in args {
            match a.as_str() {
                "--tray" => o.tray = true,
                "--quit" => o.quit = true,
                "--uninstall" => o.uninstall = true,
                "--restarted" => o.restarted = true,
                _ => {}
            }
        }
        o
    }
}

/// What the start does first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum First {
    /// The installer's: no window; ask the running copy to quit (and wait), then the uninstall's steps.
    QuitRunning { uninstall: bool },
    /// A start: wait for the old copy first (a restart), then show a running copy or run.
    Start { wait_old: bool, window: bool },
}

pub fn first(o: Options) -> First {
    if o.quit || o.uninstall {
        First::QuitRunning { uninstall: o.uninstall }
    } else {
        First::Start { wait_old: o.restarted, window: !o.tray }
    }
}

/// The log's start line (SH-ST-12, start.py's print, word for word: 1.7.17 prints Python's None when Equalizer APO
/// isn't found).
pub fn start_line(installed: bool, apo_config: Option<&std::path::Path>) -> String {
    let how = if installed { "installed" } else { "from its folder" };
    let apo = apo_config.map_or_else(|| "None".to_owned(), |p| p.display().to_string());
    format!("{} {} started ({how}; APO config folder: {apo})", names::NAME, names::VERSION)
}

/// The failed-start box's words (SH-ST-13, start.py's): the error, then where the log is.
pub fn failed_start_words(error: &str, log: &std::path::Path) -> String {
    format!("{} couldn't start:\n\n{error}\n\nCheck {} for details.", names::NAME, log.display())
}

/// What the failed-start box says on a PC without WebView2 (Windows 11 has it, and an up-to-date Windows 10: the
/// installer brings none).
pub const NO_WEBVIEW: &str = "Microsoft Edge WebView2 Runtime isn't installed. Download it from Microsoft's website, \
                              then start Timbre again.";

/// Why the main window can't be made here (None: it can): the version of WebView2 that Windows has, or none.
fn no_webview<E>(version: Result<String, E>) -> Option<&'static str> {
    version.map_or(true, |v| v.trim().is_empty()).then_some(NO_WEBVIEW)
}

/// The main window couldn't be made while the app runs on in the tray: said in the log, and on a PC without WebView2 also
/// in a box, one at a time, on a thread of its own (the tray's own thread goes on).
pub fn window_failed(error: &dyn std::fmt::Display) {
    static SHOWS: AtomicBool = AtomicBool::new(false);
    let why = no_webview(tauri::webview_version());
    log::say(&format!("The window didn't open: {}", why.map_or_else(|| error.to_string(), str::to_owned)));
    let Some(why) = why else { return };
    if !box_allowed(std::env::var_os("AUTOEQSTUDIO_NO_MESSAGE_BOX").as_deref()) || SHOWS.swap(true, Ordering::SeqCst) {
        return;
    }
    running::named("the box about WebView2", move || {
        if let Err(e) = winsys::system::failed_start_box(names::NAME, why) {
            log::say(&format!("The box about WebView2 didn't show: {e}"));
        }
        SHOWS.store(false, Ordering::SeqCst);
    });
}

/// Whether the start is under way: a panic then is said in the failed-start box.
static STARTING: AtomicBool = AtomicBool::new(true);

/// The app once it runs, for what the one-copy channel hears; and what it heard before that.
static APP: OnceLock<AppHandle> = OnceLock::new();
static SHOW_WHEN_UP: AtomicBool = AtomicBool::new(false);
static QUIT_WHEN_UP: AtomicBool = AtomicBool::new(false);

/// The app, once it runs (a thread or a Studio's event that has no handle of its own).
pub fn app() -> Option<&'static AppHandle> {
    APP.get()
}

/// What the one-copy channel heard (S5's rule 2 for G5 and W1), on the server's thread: "show" (a second start)
/// brings the main window to the front, made again if its web view went; "quit" (the installer) runs the app's own
/// quit. Anything else does nothing.
fn heard(what: Heard) {
    let Heard::Word(word) = what else { return };
    match (word, APP.get()) {
        (Word::Show, Some(app)) => {
            if let Err(e) = life::show_main(app) {
                window_failed(&e);
            }
        }
        (Word::Quit, Some(app)) => running::quit(app),
        (Word::Show, None) => SHOW_WHEN_UP.store(true, Ordering::SeqCst),
        (Word::Quit, None) => QUIT_WHEN_UP.store(true, Ordering::SeqCst),
    }
}

/// A test copy sets it: a box nobody clicks would hold it up (start.py's AUTOEQSTUDIO_NO_MESSAGE_BOX).
fn box_allowed(no_box: Option<&std::ffi::OsStr>) -> bool {
    no_box.is_none_or(std::ffi::OsStr::is_empty)
}

/// Every panic goes to the log (with where it happened); one during the start is also said in the failed-start box,
/// and the app ends with exit code 1.
fn panic_hook(log_path: PathBuf) {
    std::panic::set_hook(Box::new(move |info| {
        let at = info.location().map(|l| format!(" ({}:{})", l.file(), l.line())).unwrap_or_default();
        let what = info
            .payload()
            .downcast_ref::<&str>()
            .map(|s| (*s).to_owned())
            .or_else(|| info.payload().downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "a fault of the code".to_owned());
        let thread = std::thread::current().name().unwrap_or("a thread").to_owned();
        log::say(&format!("A fault in {thread}: {what}{at}"));
        if STARTING.load(Ordering::SeqCst) {
            failed(&format!("{what}{at}"), &log_path);
        }
    }));
}

/// The start failed: said in the box (not for a test copy), then the app ends with exit code 1.
fn failed(error: &str, log_path: &std::path::Path) -> ! {
    log::say(&format!("The start failed: {error}"));
    if box_allowed(std::env::var_os("AUTOEQSTUDIO_NO_MESSAGE_BOX").as_deref())
        && let Err(e) = winsys::system::failed_start_box(names::NAME, &failed_start_words(error, log_path))
    {
        log::say(&format!("The failed-start box didn't show: {e}"));
    }
    std::process::exit(1);
}

/// A number of milliseconds from a variable the test build reads (its e2e tests make the app's waits shorter).
fn test_ms(test_build: bool, name: &str, default: Duration) -> Duration {
    let set = std::env::var(name).ok().and_then(|v| v.trim().parse::<u64>().ok());
    match set {
        Some(ms) if test_build => Duration::from_millis(ms),
        _ => default,
    }
}

/// The app, from its start to its end: the exit code.
pub fn run(args: impl IntoIterator<Item = String>) -> i32 {
    let options = Options::read(args.into_iter().skip(1));
    let exe = std::env::current_exe().unwrap_or_default();
    let (marks, program) = names::folders_of(&exe);
    let env = if try_it::ON { try_it::env(Env::from_process(), &exe) } else { Env::from_process() };
    let system = parts::system(&env);
    let places = Places::locate(&env, &marks, &program, &*system);
    panic_hook(places.log.clone());
    let identity = names::identity(&places, cfg!(debug_assertions));
    let dropped = if places.test_build { Vec::new() } else { process::drop_webview2_variables() };
    match first(options) {
        First::QuitRunning { uninstall } => {
            let asked = ask(&identity.channel, Word::Quit, Some(QUIT_WAIT));
            if uninstall {
                if let Ok(l) = Log::open(&places.log, Arc::new(SystemClock)) {
                    log::install(l);
                }
                uninstall_steps(&places, &env, &exe);
            }
            asked.quit_code()
        }
        First::Start { wait_old, window } => {
            if wait_old && let Ok(channel) = Channel::new(&identity.channel) {
                channel_gone(&channel, RESTART_WAIT);
            }
            if ask(&identity.channel, Word::Show, None).answered() {
                return 0;
            }
            match Log::open(&places.log, Arc::new(SystemClock)) {
                Ok(l) => {
                    log::install(l);
                }
                Err(e) => failed(&format!("the log: {e}"), &places.log),
            }
            let apo = places.apo_folders(&*system).map(|(_, config)| config);
            run_app(places, &env, &exe, apo.as_deref(), identity, window, &dropped)
        }
    }
}

/// The word said to the running copy on its channel (a name winsys refuses, as a test's wrong one, finds none).
fn ask(channel: &str, word: Word, wait_gone: Option<Duration>) -> Asked {
    Channel::new(channel).map_or(Asked::NoCopy, |c| ask_running(&c, word, wait_gone))
}

/// `--uninstall`'s steps, once the running copy was asked to quit: Timbre's line out of Equalizer APO's
/// config.txt and this copy's Start with Windows off, each said in the log, a failure too (start.py's uninstall).
fn uninstall_steps(places: &Places, env: &Env, exe: &std::path::Path) {
    let (registry, system) = Parts::for_uninstall(places, env);
    let (install, config) = places.apo_folders(&*system).map_or((None, None), |(i, c)| (Some(i), Some(c)));
    match winsys::autostart::uninstall(&Apo::new(config, install).named(places.old_name), &*registry, exe) {
        Ok(said) => said.iter().for_each(|line| log::say(line)),
        Err(e) => log::say(&format!("Uninstall: {e}")),
    }
}

fn run_app(
    places: Places,
    env: &Env,
    exe: &std::path::Path,
    apo: Option<&std::path::Path>,
    identity: Identity,
    window: bool,
    dropped: &[String],
) -> i32 {
    let log_path = places.log.clone();
    log::say(&start_line(places.installed, apo));
    if !dropped.is_empty() {
        log::say(&format!(
            "Taken out of the environment (WebView2 reads them over the app's own options): {}",
            dropped.join(", ")
        ));
    }
    let server = Channel::new(&identity.channel)
        .and_then(|c| listen(&c, heard))
        .map_err(|e| log::say(&format!("No one-copy channel: {e}")));
    let mutex = identity.mutex.as_deref().map(|m| {
        MutexName::new(m).and_then(|m| mutex::hold(&m)).map_err(|e| log::say(&format!("No running mutex: {e}")))
    });
    if let Err(e) = winsys::app_id::set(identity.app_id) {
        log::say(&format!("The app id wasn't set: {e}"));
    }
    process::dpi_aware();
    if places.test_build && std::env::var_os("AUTOEQSTUDIO_FAIL_AT_START").is_some_and(|v| v == "1") {
        panic!("a fault at the start, asked for by the test build's AUTOEQSTUDIO_FAIL_AT_START");
    }
    // (a start with no window goes on: the tray, the hotkeys and Equalizer APO need no WebView2)
    if window && let Some(why) = no_webview(tauri::webview_version()) {
        failed(why, &log_path);
    }
    let test_build = places.test_build;
    let webview = names::webview_folder(&places);
    let ready_limit = test_ms(test_build, "AUTOEQSTUDIO_READY_LIMIT_MS", Duration::from_secs(5));
    let hidden_life = test_ms(test_build, "AUTOEQSTUDIO_WEBVIEW_LIFE_MS", Duration::from_secs(30));
    let (making, tray_events) = running::make_apart(&places, env, exe);
    let shell = Shell::new(places, identity, webview, ready_limit, hidden_life);
    if let Err(e) = process::few_workers() {
        // (Tauri then makes its own, one per processor: more memory, nothing else)
        log::say(&format!("The threads for the page's calls weren't set: {e}"));
    }
    let built = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(shell)
        .invoke_handler(commands::handler())
        .on_window_event(|window, event| match event {
            tauri::WindowEvent::CloseRequested { api, .. } => windows::closing(window, api),
            tauri::WindowEvent::Destroyed => windows::gone(window),
            _ => {}
        })
        .setup(move |app| {
            let handle = app.handle().clone();
            titlebar::set_app(&handle);
            faults::to_the_log(&handle);
            let running = making.wait()?;
            let tray = running.parts.tray.there();
            let problem = studio::shell::shell(&running.studio).is_ok_and(|p| p.has_problem());
            // (the tracer's commands and the watch of its window's close take the Studio itself)
            app.manage(running.studio.clone());
            app.manage(running);
            // (the app first, then what was heard before: a word heard in between is acted on by the server's thread)
            let _ = APP.set(handle.clone());
            running::at_work(&handle, tray_events);
            // (with no tray icon the window shows whatever the start: nothing else would open it)
            if window || !tray {
                life::show_main(&handle)?;
            } else if problem || SHOW_WHEN_UP.load(Ordering::SeqCst) {
                // (a problem with the settings is said on the main window's page, also at Windows' sign-in)
                if let Err(e) = life::show_main(&handle) {
                    window_failed(&e);
                }
            } else {
                log::say("Started with no window (--tray)");
            }
            STARTING.store(false, Ordering::SeqCst);
            if QUIT_WHEN_UP.load(Ordering::SeqCst) {
                running::quit(&handle);
            }
            Ok(())
        })
        .build(tauri::generate_context!());
    let app = match built {
        Ok(app) => app,
        Err(e) => failed(&e.to_string(), &log_path),
    };
    let code = app.run_return(|_, event| {
        // (the last window went: the app keeps running with none, in the tray; only its own quit ends it)
        if let RunEvent::ExitRequested { code: None, api, .. } = event {
            api.prevent_exit();
        }
    });
    drop(server);
    drop(mutex);
    log::say(&format!("{} ended", names::NAME));
    code
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn read(args: &[&str]) -> Options {
        Options::read(args.iter().map(|a| (*a).to_owned()))
    }

    #[test]
    fn the_start_options_are_read_by_the_app_itself() {
        let mut c = testkit::checks();
        let shortcut = read(&[r"C:\Programs\Timbre\app\start.py"]);
        let run_value = read(&[r"C:\Programs\Timbre\app\start.py", "--tray"]);
        let installer = read(&[r"C:\Programs\Timbre\app\start.py", "--quit"]);
        let odd = read(&["-stylesheet", "x.qss", "--platform", "--TRAY", "tray"]);
        c.check(
            "start: 1.7.17's shortcut and pin (start.py's path) start the app with its window; the Run value's --tray \
             with none; the installer's --quit asks the running copy to quit",
            first(shortcut) == First::Start { wait_old: false, window: true }
                && first(run_value) == First::Start { wait_old: false, window: false }
                && first(installer) == First::QuitRunning { uninstall: false },
            &(shortcut, run_value, installer),
        );
        c.check(
            "start: the app's own switches are read itself, whole and in lower case; anything else (Qt's options \
             among them) is passed over and reaches no toolkit",
            odd == Options::default(),
            &odd,
        );
        c.check(
            "start: --uninstall quits the running copy first; --restarted waits for the old copy, then starts as usual",
            first(read(&["--uninstall"])) == First::QuitRunning { uninstall: true }
                && first(read(&["--restarted", "--tray"])) == First::Start { wait_old: true, window: false },
            &(read(&["--uninstall"]), read(&["--restarted", "--tray"])),
        );
    }

    #[test]
    fn a_pc_without_webview2_is_told_what_to_install() {
        let mut c = testkit::checks();
        let none = no_webview(Err::<String, _>("not found"));
        let empty = no_webview(Ok::<_, ()>(String::new()));
        let there = no_webview(Ok::<_, ()>("148.0.3650.1".to_owned()));
        c.check(
            "start: on a PC without WebView2 the failed-start box says what to install, not Windows' error code",
            none == Some(NO_WEBVIEW) && empty == Some(NO_WEBVIEW) && there.is_none(),
            &(none, empty, there),
        );
    }

    #[test]
    fn a_test_copy_shows_no_message_box() {
        let mut c = testkit::checks();
        let on = |v: Option<&str>| box_allowed(v.map(std::ffi::OsStr::new));
        c.check(
            "start: a test copy shows no message box (AUTOEQSTUDIO_NO_MESSAGE_BOX); without the variable, or with it \
             empty, the failed-start box shows",
            on(None) && on(Some("")) && !on(Some("1")),
            &(on(None), on(Some("")), on(Some("1"))),
        );
    }

    #[test]
    fn the_log_s_start_line_and_the_failed_start_box_say_1_7_17_s_words() {
        let mut c = testkit::checks();
        let installed = start_line(true, Some(Path::new(r"C:\Program Files\EqualizerAPO\config")));
        let portable = start_line(false, None);
        c.check(
            "start: the log's start line says the version, installed or from its folder, and APO's config folder",
            installed
                == format!(
                    "Timbre {} started (installed; APO config folder: C:\\Program Files\\EqualizerAPO\\config)",
                    names::VERSION
                )
                && portable == format!("Timbre {} started (from its folder; APO config folder: None)", names::VERSION),
            &(installed, portable),
        );
        let words = failed_start_words("the log: Access is denied.", Path::new(r"C:\x\data\app.log"));
        c.check(
            "start: the failed-start box says the error and where the log is",
            words == "Timbre couldn't start:\n\nthe log: Access is denied.\n\nCheck C:\\x\\data\\app.log for details.",
            &words,
        );
    }
}
