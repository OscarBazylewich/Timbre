//! The app's names, in one place, so a new name for the app is one change. The shown name and the folders' names are
//! base::places' (NAME, TEST_NAME); Tauri's identifier and product name are in tauri.conf.json, which a test holds to
//! these; the installer's names are rust\check\src\installer.rs's.
//!
//! The app was called AutoEQ Studio up to 1.7.17. The names that Windows and 1.7.17 know the app by stay as they were,
//! for good, so that each takes the other's place: its one-copy channel "AutoEQStudio-<USERNAME>" and mutex
//! "AutoEQStudioRunning" (base::places works them out), its AppUserModelID APP_ID, its Start with Windows value
//! (winsys::autostart). So do 1.7.17's folders where they are there (base::places, switcher::apo). The owner's running 1.7.17 holds them, so nothing started on this PC before the switch takes
//! them: a test build, a test copy and every debug build get test names (S5's rule 4).

use base::places::{self, Places};

/// The app's name as Windows and the owner see it (window titles, the failed-start box, the log's start line).
pub const NAME: &str = places::NAME;
/// The app's version (Settings, the log's start line): the package's (the owner's choice for the release: 2.0.0).
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// Tauri's identifier (tauri.conf.json). The app never lets Tauri pick a folder by it: the web view's data folder is
/// given (webview_folder).
// (Tauri reads its own copy in tauri.conf.json; a test holds the two the same)
#[allow(dead_code)]
pub const IDENTIFIER: &str = "timbre.desktop";
/// Windows' id for the app: the taskbar groups and pins it by this, and 1.7.17's Start menu shortcut and the owner's
/// pin carry it (start.py's APP_ID; inventory 3's traps: the same id must stay).
pub const APP_ID: &str = "AutoEQStudio.AutoEQStudio";
/// The id of the test build, of test copies and of debug builds.
pub const TEST_APP_ID: &str = "AutoEQStudio.AutoEQStudioTest";
/// The web view's data folder's name, in the app's local folder (its data folder when it has none).
pub const WEBVIEW_FOLDER: &str = "WebView2";
/// The installed program's folder name for the exe (plan 5.2: `{app}\runtime\Timbre.exe`; over 1.7.17
/// `{app}\runtime\AutoEQ Studio.exe`, its launcher's name): the program's folder is the one above it.
pub const RUNTIME_FOLDER: &str = "runtime";

/// The names this copy runs under.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Identity {
    /// The one-copy channel (a pipe's name).
    pub channel: String,
    /// The mutex held while the app runs; none for a test copy and a debug build.
    pub mutex: Option<String>,
    pub app_id: &'static str,
}

/// The names of this copy: the places' own (a test build and a test copy already have test names there), and for a
/// debug build that has neither, a test channel of its own ("-test" and the CRC-32 of "debug build") and no mutex,
/// so a `cargo run` on this PC can't reach the owner's 1.7.17 (S5's rule 4, the main session's choice).
pub fn identity(places: &Places, debug_build: bool) -> Identity {
    let real = places.mutex.as_deref() == Some("AutoEQStudioRunning") && !places.test_build;
    if real && debug_build {
        return Identity {
            channel: format!("{}-test{:08x}", places.channel, places::test_channel_crc("debug build")),
            mutex: None,
            app_id: TEST_APP_ID,
        };
    }
    Identity {
        channel: places.channel.clone(),
        mutex: places.mutex.clone(),
        app_id: if real && !places.stand_in_folders() { APP_ID } else { TEST_APP_ID },
    }
}

/// The web view's data folder: in the app's local folder (%LOCALAPPDATA%\Timbre when installed), else in its
/// data folder; never the folder WebView2 would pick by itself (%LOCALAPPDATA%\<identifier>), so a test copy's stays
/// in its session.
pub fn webview_folder(places: &Places) -> std::path::PathBuf {
    places.local.as_ref().unwrap_or(&places.data).join(WEBVIEW_FOLDER)
}

/// (the folder of the marks installed.txt and test-build.txt, the program's folder) for the exe at `exe`: the marks
/// are beside the exe; the program's folder (samples\, first-start\) is the one above `runtime\` when installed, else
/// the exe's own.
pub fn folders_of(exe: &std::path::Path) -> (std::path::PathBuf, std::path::PathBuf) {
    let marks = exe.parent().map(std::path::Path::to_path_buf).unwrap_or_default();
    let in_runtime = marks.file_name().is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case(RUNTIME_FOLDER));
    let program = match marks.parent() {
        Some(up) if in_runtime => up.to_path_buf(),
        _ => marks.clone(),
    };
    (marks, program)
}

#[cfg(test)]
mod tests {
    use super::*;
    use base::places::{Env, Facts};
    use std::path::Path;

    fn places(env: &[(&str, &str)], installed: bool, test_build: bool) -> Places {
        let mut pairs = vec![("USERNAME", "Owner"), ("APPDATA", r"C:\Users\Owner\AppData\Roaming")];
        pairs.extend_from_slice(env);
        let env = Env::from_pairs(pairs);
        let beside = |_: &str| false;
        Places::work_out(&Facts {
            env: &env,
            program: r"C:\Users\Owner\AppData\Local\Programs\Timbre",
            installed,
            test_build,
            chosen: None,
            documents: None,
            beside: &beside,
            old_name: false,
        })
    }

    #[test]
    fn nothing_but_the_released_installed_app_takes_1_7_17_s_names() {
        let mut c = testkit::checks();
        let released = identity(&places(&[], true, false), false);
        c.check(
            "names: the released app takes 1.7.17's channel, mutex and app id (the take-over)",
            released
                == Identity {
                    channel: "AutoEQStudio-Owner".into(),
                    mutex: Some("AutoEQStudioRunning".into()),
                    app_id: "AutoEQStudio.AutoEQStudio",
                },
            &released,
        );
        let debug = identity(&places(&[], true, false), true);
        c.check(
            "names: a debug build with no stand-in folders takes a test channel, no mutex and the test app id (it \
             can't reach the owner's running 1.7.17)",
            debug.channel.starts_with("AutoEQStudio-Owner-test")
                && debug.channel.len() == "AutoEQStudio-Owner-test".len() + 8
                && debug.mutex.is_none()
                && debug.app_id == TEST_APP_ID,
            &debug,
        );
        let test_build = identity(&places(&[], false, true), false);
        c.check(
            "names: the test build has its own channel, mutex and app id (1.7.17's test build's channel and mutex)",
            test_build.channel == format!("AutoEQStudio-Owner-test{:08x}", places::test_channel_crc("test build"))
                && test_build.mutex.as_deref() == Some("AutoEQStudioRunning-test")
                && test_build.app_id == TEST_APP_ID,
            &test_build,
        );
        for (what, data) in [("released", false), ("debug", true)] {
            let copy = identity(&places(&[("AUTOEQSTUDIO_DATA", r"C:\t\s\data")], false, false), data);
            c.check(
                &format!("names: a test copy ({what} build) has a test channel, no mutex and the test app id"),
                copy.channel.starts_with("AutoEQStudio-Owner-test")
                    && copy.mutex.is_none()
                    && copy.app_id == TEST_APP_ID,
                &copy,
            );
        }
    }

    #[test]
    fn the_web_view_s_data_stays_in_the_app_s_own_folders() {
        let mut c = testkit::checks();
        let installed = places(&[("LOCALAPPDATA", r"C:\Users\Owner\AppData\Local")], true, false);
        let test_copy = places(&[("AUTOEQSTUDIO_DATA", r"C:\t\s\data")], false, true);
        c.check(
            "names: the web view's data folder is in the app's local folder when installed, else in its data folder",
            webview_folder(&installed) == Path::new(r"C:\Users\Owner\AppData\Local\Timbre\WebView2")
                && webview_folder(&test_copy) == Path::new(r"C:\t\s\data\WebView2"),
            &(webview_folder(&installed), webview_folder(&test_copy)),
        );
    }

    #[test]
    fn the_program_s_folder_is_above_runtime_when_installed() {
        let mut c = testkit::checks();
        let installed = folders_of(Path::new(r"C:\Programs\Timbre\runtime\Timbre.exe"));
        let built = folders_of(Path::new(r"C:\p\rust\target\debug\autoeq-studio.exe"));
        let copied = folders_of(Path::new(r"C:\t\s\program\autoeq-studio.exe"));
        c.check(
            "names: the marks are beside the exe; the program's folder is the one above runtime\\ (installed), else \
             the exe's own",
            installed == (r"C:\Programs\Timbre\runtime".into(), r"C:\Programs\Timbre".into())
                && built == (r"C:\p\rust\target\debug".into(), r"C:\p\rust\target\debug".into())
                && copied == (r"C:\t\s\program".into(), r"C:\t\s\program".into()),
            &(installed, built, copied),
        );
    }

    #[test]
    fn tauri_s_config_has_the_app_s_names() {
        let mut c = testkit::checks();
        let conf = base::files::read_json(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tauri.conf.json"));
        let field = |k: &str| conf.as_ref().and_then(|v| v.get(k)).and_then(|v| v.as_str().map(str::to_owned));
        c.check(
            "names: tauri.conf.json's product name and identifier are the app's names (names.rs), so a rename is one \
             change and a test",
            field("productName").as_deref() == Some(NAME) && field("identifier").as_deref() == Some(IDENTIFIER),
            &(field("productName"), field("identifier")),
        );
    }
}
