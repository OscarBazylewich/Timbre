//! Where everything is (tests\app\test_paths.py and tests\eq\test_eq_paths.py, ported). The Python tests asked copies
//! of the program in a Python of their own; here the places are worked out from the variables and the program's
//! folder directly (Places::locate), with stand-in Documents and AppData in the session (never the real ones):
//! - run from its own folder: your files in Documents\Timbre, or in the folder chosen in Settings;
//! - installed (installed.txt): settings and log in AppData\Roaming, downloads and caches in AppData\Local, nothing
//!   brought over from the retired apps;
//! - the installer's test build: its own folders, running channel and mutex, and no Equalizer APO.
//!
//! The first start's samples and lists (paths.first_start in the Python app) are the backup crate's: it checks that
//! part of the installed copy's check under the same name.

use std::path::{Path, PathBuf};

use base::files;
use base::places::{Env, Places};
use testkit::{StandIns, checks, session};

/// The same place, both spelled the long way and in any case, never compared as text alone.
fn same(a: &Path, b: &Path) -> bool {
    base::guard::long_form(a) == base::guard::long_form(b)
}

/// A program folder for one test (<top>\prog with its app\ folder, where the marks go), and the environment it runs
/// in: none of Timbre's own variables but these.
fn copy_of_the_program(top: &Path) -> PathBuf {
    let prog = top.join("prog");
    files::make_folder(&prog.join("app")).unwrap();
    prog
}

#[test]
fn your_files_documents_or_chosen_folder() {
    let mut c = checks();
    let top = session().folder("your files");
    let prog = copy_of_the_program(&top);
    let env = Env::from_pairs([("AUTOEQSTUDIO_DOCUMENTS", top.join("docs").to_string_lossy().into_owned())]);
    let first = Places::locate(&env, &prog.join("app"), &prog, &StandIns::default());
    files::make_folder(&prog.join("data")).unwrap();
    let settings = format!(
        "{{\"profiles\": {{}}, \"files_folder\": {}}}",
        base::pyjson::dumps(
            &base::pyjson::Value::from(top.join("mine").to_string_lossy().into_owned()),
            &Default::default()
        )
    );
    files::write_atomic(&prog.join("data").join("settings.json"), settings.as_bytes()).unwrap();
    let chosen = Places::locate(&env, &prog.join("app"), &prog, &StandIns::default());
    let docs = top.join("docs").join("Timbre");
    c.check(
        "your files: Documents\\Timbre by default (Targets, Saved EQs …; the app's data stays its own), the folder \
         chosen in Settings when there is one",
        same(&first.root, &docs)
            && same(&first.targets, &docs.join("Targets"))
            && same(&first.saved_eqs, &docs.join("Saved EQs"))
            && same(&first.data, &prog.join("data"))
            && same(&chosen.root, &top.join("mine"))
            && same(&chosen.targets, &top.join("mine").join("Targets")),
        &(first, chosen),
    );
}

/// An installed copy (app\installed.txt) and the environment it runs in: none of Timbre's own variables,
/// AppData and Documents in the test's folder.
fn installed(top: &Path) -> (PathBuf, Env) {
    let prog = copy_of_the_program(top);
    files::write_atomic(&prog.join("app").join("installed.txt"), b"installed").unwrap();
    let s = |p: PathBuf| p.to_string_lossy().into_owned();
    let env = Env::from_pairs([
        ("APPDATA", s(top.join("roam"))),
        ("LOCALAPPDATA", s(top.join("local"))),
        ("AUTOEQSTUDIO_DOCUMENTS", s(top.join("docs"))),
        ("USERPROFILE", s(top.join("home"))),
        ("USERNAME", "tester".to_owned()),
    ]);
    (prog, env)
}

#[test]
fn installed_copy_places() {
    let mut c = checks();
    let top = session().folder("installed");
    let (prog, env) = installed(&top);
    let p = Places::locate(&env, &prog.join("app"), &prog, &StandIns::default());
    let (roam, local, docs) = (top.join("roam"), top.join("local"), top.join("docs"));
    let wrong: Vec<(&str, PathBuf, PathBuf)> = [
        ("root", p.root.clone(), docs.join("Timbre")),
        ("data", p.data.clone(), roam.join("Timbre")),
        ("log", p.log.clone(), roam.join("Timbre").join("app.log")),
        ("cache", p.cache.clone(), local.join("Timbre").join("cache")),
        ("downloads", p.downloads.clone(), local.join("Timbre").join("downloads")),
        ("targets", p.targets.clone(), docs.join("Timbre").join("Targets")),
        ("eqdata", p.eq_data.clone(), roam.join("Timbre").join("eq")),
        ("old", p.old_app("EQ Switcher"), top.join("EQ Switcher")),
        ("seed", p.seed.clone(), prog.join("first-start")),
    ]
    .into_iter()
    .filter(|(_, got, want)| !same(got, want))
    .collect();
    c.check(
        "installed: your files in Documents, settings and log in AppData\\Roaming, downloads and caches in \
         AppData\\Local, samples in the program; nothing brought over from the retired apps; the first start puts the \
         sample curves and the database lists in place",
        wrong.is_empty() && p.installed && p.autoeq_local().is_none(),
        &wrong,
    );
    let tool = Places::of_installed(&env, &StandIns::default());
    c.check(
        "installed: a tool beside the app finds the same folders without knowing where the program is",
        tool.data == p.data && tool.cache == p.cache && tool.downloads == p.downloads && tool.root == p.root,
        &(&tool, &p),
    );
}

#[test]
fn test_build_own_folders_channel_and_mutex() {
    let mut c = checks();
    // (a test build, make_installer.py --test-build, never reaches the user's app, folders or APO: an installed
    // copy with test-build.txt beside it)
    let top = session().folder("test build");
    let (prog, env) = installed(&top);
    files::write_atomic(&prog.join("app").join("test-build.txt"), b"test").unwrap();
    let apo_in_registry = StandIns { apo: Some((r"Q:\APO".to_owned(), None)), ..Default::default() };
    let p = Places::locate(&env, &prog.join("app"), &prog, &apo_in_registry);
    c.check(
        "installed: a test build has its own folders, running channel and mutex, and no Equalizer APO unless a test \
         folder is given",
        same(&p.data, &top.join("roam").join("Timbre (test)"))
            && same(&p.root, &top.join("docs").join("Timbre (test)"))
            && p.apo_folders(&apo_in_registry).is_none()
            && p.channel.contains("-test")
            && p.mutex.as_deref() == Some("AutoEQStudioRunning-test"),
        &p,
    );
}

/// Which name the folders of an installed copy have, all of them: "old", "new" or, wrongly, "mixed".
fn name_in_use(top: &Path, prog: &Path, env: &Env, test_build: bool) -> &'static str {
    let (old, new) = if test_build { ("AutoEQ Studio (test)", "Timbre (test)") } else { ("AutoEQ Studio", "Timbre") };
    let p = Places::locate(env, &prog.join("app"), prog, &StandIns::default());
    let all_under = |name: &str| {
        same(&p.settings, &top.join("roam").join(name).join("settings.json"))
            && same(&p.downloads, &top.join("local").join(name).join("downloads"))
            && same(&p.saved_eqs, &top.join("docs").join(name).join("Saved EQs"))
    };
    match (all_under(old) && p.old_name, all_under(new) && !p.old_name) {
        (true, false) => "old",
        (false, true) => "new",
        _ => "mixed",
    }
}

#[test]
fn folders_under_the_old_name_stay_in_use() {
    let mut c = checks();
    // (the app was called AutoEQ Studio up to 1.7.17: a PC that had it keeps that name for every folder)
    let mut wrong = Vec::new();
    for (test_build, old, new) in [(false, "AutoEQ Studio", "Timbre"), (true, "AutoEQ Studio (test)", "Timbre (test)")]
    {
        for n in 0..16 {
            let top = session().folder(&format!("old name {test_build} {n}"));
            let (prog, mut env) = installed(&top);
            env.set("AUTOEQSTUDIO_APO_CONFIG", &top.join("apo").to_string_lossy());
            if test_build {
                files::write_atomic(&prog.join("app").join("test-build.txt"), b"test").unwrap();
            }
            for (at, place) in ["roam", "local", "docs", "apo"].into_iter().enumerate() {
                // (a folder with the new name, another app's say, changes nothing)
                files::make_folder(&top.join(place).join(new)).unwrap();
                if n >> at & 1 == 1 {
                    // (in Equalizer APO's the test build has the released name)
                    let old = if place == "apo" { "AutoEQ Studio" } else { old };
                    files::make_folder(&top.join(place).join(old)).unwrap();
                }
            }
            let got = name_in_use(&top, &prog, &env, test_build);
            if got != if n == 0 { "new" } else { "old" } {
                wrong.push((test_build, n, got));
            }
        }
    }
    c.check(
        "places: with any of 1.7.17's folders there (in AppData\\Roaming, AppData\\Local, Documents or Equalizer APO's \
         config folder; the test build's own) all of them have the old name, so going back finds everything; with none, \
         all have the new one",
        wrong.is_empty(),
        &wrong,
    );
}

#[test]
fn the_name_of_the_folders_stays() {
    let mut c = checks();
    // (a PC that began with Timbre, then 1.7.17 installed over it, or its folder in Documents come with OneDrive)
    let top = session().folder("began as Timbre");
    let (prog, mut env) = installed(&top);
    env.set("AUTOEQSTUDIO_APO_CONFIG", &top.join("apo").to_string_lossy());
    for f in ["settings.json", "app.log"] {
        files::make_folder(&top.join("roam").join("Timbre")).unwrap();
        files::write_atomic(&top.join("roam").join("Timbre").join(f), b"{}").unwrap();
    }
    for place in ["roam", "local", "docs", "apo"] {
        files::make_folder(&top.join(place).join("AutoEQ Studio")).unwrap();
    }
    let began_new = name_in_use(&top, &prog, &env, false);
    // (uninstalled with Yes: the settings are gone, Documents' folder stays; the next copy makes its settings' folder,
    // which 1.7.17 finds if you go back)
    let top = session().folder("only Documents left");
    let (prog, env) = installed(&top);
    files::make_folder(&top.join("docs").join("AutoEQ Studio")).unwrap();
    let left = name_in_use(&top, &prog, &env, false);
    files::make_folder(&top.join("roam").join("AutoEQ Studio")).unwrap();
    let then = name_in_use(&top, &prog, &env, false);
    // (a test copy that names no stand-in for Documents looks at no real one)
    let docs = session().folder("a real Documents");
    files::make_folder(&docs.join("AutoEQ Studio")).unwrap();
    let mut test_copy = Env::from_pairs([("AUTOEQSTUDIO_DATA", top.join("data").to_string_lossy().into_owned())]);
    let system = StandIns { documents: Some(docs.to_string_lossy().into_owned()), ..Default::default() };
    let unread = Places::locate(&test_copy, &prog.join("app"), &prog, &system).old_name;
    test_copy.set("AUTOEQSTUDIO_DOCUMENTS", &docs.to_string_lossy());
    let given = Places::locate(&test_copy, &prog.join("app"), &prog, &system).old_name;
    c.check(
        "places: the folders' name stays what the first start chose: a Timbre in use keeps its own beside 1.7.17's, \
         and what 1.7.17 left in Documents alone keeps the old name for the settings too",
        (began_new, left, then) == ("new", "old", "old") && !unread && given,
        &(began_new, left, then, unread, given),
    );
}

#[test]
fn a_chosen_folder_of_1_7_17_stays() {
    let mut c = checks();
    // (the folder chosen in 1.7.17's Settings is in its settings.json)
    let top = session().folder("old name chosen");
    let (prog, env) = installed(&top);
    let chosen = base::pyjson::dumps(
        &base::pyjson::Value::from(top.join("mine").to_string_lossy().into_owned()),
        &Default::default(),
    );
    let data = top.join("roam").join("AutoEQ Studio");
    files::make_folder(&data).unwrap();
    files::write_atomic(&data.join("settings.json"), format!("{{\"files_folder\": {chosen}}}").as_bytes()).unwrap();
    let p = Places::locate(&env, &prog.join("app"), &prog, &StandIns::default());
    c.check(
        "places: a folder for your files chosen in 1.7.17 is still the one, read from its settings",
        same(&p.root, &top.join("mine")) && same(&p.default_files, &top.join("docs").join("AutoEQ Studio")),
        &p,
    );
}

#[test]
fn eq_files_in_the_studio_folders() {
    let mut c = checks();
    // (the program's own data next to the EQ part in the Python app, rigdata.json, is embedded in the rigs crate and
    // checked there; squig.link's code is not part of the new app at all)
    let s = session();
    let p = s.places();
    let top = &s.studio;
    c.check(
        "studio: the EQ part's files are in Timbre's folders (data\\eq\\; your Targets, Measurements, Saved EQs), \
         its data next to it",
        same(&p.eq_data, &top.join("data").join("eq"))
            && same(&p.targets, &top.join("Targets"))
            && same(&p.measurements, &top.join("Measurements"))
            && same(&p.saved_eqs, &top.join("Saved EQs"))
            && same(&p.sources, &top.join("data").join("eq").join("sources.json")),
        &p,
    );
}

#[test]
fn folders_fixed_at_start() {
    let mut c = checks();
    // (a folder for your files chosen while the app runs counts after the restart that Settings makes)
    let top = session().folder("fixed at start");
    let prog = copy_of_the_program(&top);
    let env = Env::from_pairs([("AUTOEQSTUDIO_DOCUMENTS", top.join("docs").to_string_lossy().into_owned())]);
    let at_start = Places::locate(&env, &prog.join("app"), &prog, &StandIns::default());
    let kept = at_start.clone();
    let chosen = base::pyjson::dumps(
        &base::pyjson::Value::from(top.join("new").to_string_lossy().into_owned()),
        &Default::default(),
    );
    files::write_json(
        &at_start.settings,
        &base::pyjson::loads(&format!("{{\"files_folder\": {chosen}}}")).unwrap(),
        Some(1),
    )
    .unwrap();
    let restarted = Places::locate(&env, &prog.join("app"), &prog, &StandIns::default());
    c.check(
        "places: the folders are fixed when the app starts; a folder chosen later counts after the restart",
        at_start == kept
            && same(&at_start.root, &top.join("docs").join("Timbre"))
            && same(&restarted.root, &top.join("new")),
        &(at_start.root, restarted.root),
    );
}

#[test]
fn version_line_and_older_apps() {
    let mut c = checks();
    let top = session().folder("version");
    let prog = copy_of_the_program(&top);
    let env = Env::from_pairs([("USERPROFILE", top.join("home").to_string_lossy().into_owned())]);
    let portable = Places::locate(&env, &prog.join("app"), &prog, &StandIns::default());
    files::write_atomic(&prog.join("app").join("installed.txt"), b"installed").unwrap();
    let inst = Places::locate(&env, &prog.join("app"), &prog, &StandIns::default());
    c.check(
        "settings: the version line says installed, or portable with the program's folder",
        inst.version_line("2.0.0") == "Version 2.0.0 · installed"
            && portable.version_line("2.0.0") == format!("Version 2.0.0 · portable ({})", prog.display()),
        &(inst.version_line("2.0.0"), portable.version_line("2.0.0")),
    );
    // (paths.old_app looks now: an older app's folder beside the program counts once it is there)
    let before = portable.old_app("AutoEQ Local");
    files::make_folder(&top.join("AutoEQ Local").join("data")).unwrap();
    files::write_atomic(&top.join("AutoEQ Local").join("data").join("settings.json"), b"{}").unwrap();
    let after = portable.old_app("AutoEQ Local");
    c.check(
        "places: an older app is looked for beside the program when its folder is there, else in your Downloads; AutoEQ \
         Local is brought over only to a copy that isn't installed",
        same(&before, &top.join("home").join("Downloads").join("AutoEQ Local"))
            && same(&after, &top.join("AutoEQ Local"))
            && portable.autoeq_local().is_some_and(|p| same(&p, &top.join("AutoEQ Local")))
            && inst.autoeq_local().is_none(),
        &(before, after),
    );
}

#[test]
fn stand_in_folders_keep_tests_off_the_real_ones() {
    let mut c = checks();
    let s = session();
    let p = s.places();
    let sys = s.system();
    c.check(
        "places: a test copy (its own data or your files' folder) looks at no older places, no real Downloads, and \
         brings nothing over from AutoEQ Local when only its data folder is moved",
        p.stand_in_folders()
            && p.wait_downloads(&sys).is_some_and(|d| same(&d, &s.downloads))
            && p.bring_over_allowed()
            && !Places::locate(
                &Env::from_pairs([("AUTOEQSTUDIO_DATA", s.data.to_string_lossy().into_owned())]),
                &s.studio.join("app"),
                &s.studio,
                &sys,
            )
            .bring_over_allowed(),
        &p,
    );
    let no_downloads_var = Env::from_pairs([("AUTOEQSTUDIO_ROOT", s.studio.to_string_lossy().into_owned())]);
    let plain = Env::from_pairs([("USERPROFILE", s.home.to_string_lossy().into_owned())]);
    let as_test_copy = Places::locate(&no_downloads_var, &s.studio.join("app"), &s.studio, &sys);
    let as_installed_app = Places::locate(&plain, &s.studio.join("app"), &s.studio, &sys);
    c.check(
        "places: the picture wait looks at AUTOEQSTUDIO_DOWNLOADS, at nothing for a test copy without it, else at the \
         Downloads folder Windows gives",
        as_test_copy.wait_downloads(&sys).is_none()
            && as_installed_app.wait_downloads(&sys).is_some_and(|d| same(&d, &s.downloads)),
        &(as_test_copy.wait_downloads(&sys), as_installed_app.wait_downloads(&sys)),
    );
}

#[test]
fn windows_fonts_folder() {
    let mut c = checks();
    let s = session();
    let fonts = |pairs: &[(&str, &str)]| {
        let env = Env::from_pairs(pairs.iter().copied());
        Places::locate(&env, &s.studio.join("app"), &s.studio, &s.system()).fonts
    };
    let got =
        [fonts(&[("WINDIR", "C:\\Windows")]), fonts(&[("WINDIR", "D:\\Win\\")]), fonts(&[]), fonts(&[("WINDIR", "")])];
    let want = [Some(PathBuf::from("C:\\Windows\\Fonts")), Some(PathBuf::from("D:\\Win\\Fonts")), None, None];
    // (the process's own WINDIR is read only through the places' variables; here only compared, never used)
    let from_process = Env::from_process().raw("WINDIR").map(str::to_owned) == std::env::var("WINDIR").ok();
    c.check(
        "places: Windows' Fonts folder is %WINDIR%\\Fonts from the variables the places are worked out from (WINDIR \
         among them; a test gives its own); none without WINDIR or with an empty one",
        got == want && from_process,
        &(got, from_process),
    );
}

#[test]
fn the_variables_the_places_were_worked_out_from() {
    let mut c = checks();
    let s = session();
    let text = |p: &Path| Some(p.to_string_lossy().into_owned());
    // (the session's places: its stand-ins only, never the process's own OneDrive or PATH)
    let places = s.places();
    let got = ["USERPROFILE", "userprofile", "AutoEQStudio_Root", "Temp", "OneDrive", "Path"]
        .map(|name| places.var(name).map(str::to_owned));
    let want = [text(&s.home), text(&s.home), text(&s.studio), text(&s.tmp), None, None];
    // (a copy of others: any name, in any case, an empty value kept as os.environ keeps it)
    let env = Env::from_pairs([("OneDrive", r"Q:\OneDrive"), ("MyMusic", "")]);
    let other = Places::locate(&env, &s.studio.join("app"), &s.studio, &s.system());
    let looked_up = ["ONEDRIVE", "mymusic", "Other"].map(|name| other.var(name));
    // (the app's copy is every variable of its process: here only compared, never used)
    let process = Env::from_process();
    let whole = std::env::var("PATH").is_ok_and(|p| process.raw("path") == Some(p.as_str()));
    let shown = format!("{:?}", Env::from_pairs([("APPDATA", r"C:\a"), ("A_TOKEN", "secret")]));
    c.check(
        "places: the variables the places were worked out from are looked up by name in any case, an empty one too \
         (This PC's search reads them); a test's places hold only its session's stand-ins, the app's every variable \
         of its process, and none but the places' own is ever shown",
        got == want && looked_up == [Some(r"Q:\OneDrive"), Some(""), None] && whole && !shown.contains("secret"),
        &(got, want, looked_up, whole, shown),
    );
}
