//! The installer (check\src\installer.rs, installer\AutoEQ Studio.iss): what goes in it, its names, and that Inno Setup
//! compiles it. Ported from tests\tools\test_installer.py and test_installer_files.py (names kept). Nothing here
//! starts an installer: the slow trial of the test build is a command of its own (installer --try).

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use base::files;
use base::places::{Env, Facts, Places};
use check::cli::{InstallerOptions, parse_installer};
use check::installer::{self, MOST_BELOW, NEVER, Names, RELEASED, Source, TEST_BUILD, exe};
use testkit::{checks, project, session};

fn read(path: &Path) -> String {
    String::from_utf8_lossy(&std::fs::read(path).unwrap_or_default()).into_owned()
}

/// A folder with an exe in the app's place (its words only: Inno Setup packs any file) and the online lists.
fn made_up(name: &str) -> (PathBuf, PathBuf) {
    let folder = session().folder(name);
    let (exe, lists) = (folder.join("autoeq-studio.exe"), folder.join("cache"));
    files::write_atomic(&exe, b"the app").unwrap();
    files::make_folder(&lists).unwrap();
    for list in ["databases.json", "squigsites.json", "library.json", "timing.json"] {
        files::write_atomic(&lists.join(list), b"{}").unwrap();
    }
    (exe, lists)
}

fn paths(names: &Names, exe: &Path, lists: &Path) -> BTreeSet<String> {
    installer::staged(&project(), exe, lists, names).unwrap().into_iter().map(|e| e.to).collect()
}

#[test]
fn the_staged_files_are_exactly_the_list() {
    let mut c = checks();
    let (exe, lists) = made_up("staged");
    let gate = |side: &str, n: usize| format!("Truthear GATe (Wide Bore Tips) (L800 IEM) {side}{n}.txt");
    let target = "Diffuse field 5128 -1dB per octave (AutoEq).csv";
    let mut want: BTreeSet<String> = [
        "AutoEQ Studio.ico",
        "app/start.py",
        "first-start/cache/databases.json",
        "first-start/cache/squigsites.json",
        "first-start/sources.json",
        "runtime/AutoEQ Studio.exe",
        "runtime/installed.txt",
        "samples/README.txt",
        "samples/measurements/Apple EarPods - B&K 5128/Apple EarPods (EA IEM) L.txt",
        "samples/measurements/Apple EarPods - B&K 5128/Apple EarPods (EA IEM) R.txt",
        "samples/measurements/Astro A20X headset - Gadgetry/Astro A20X (Gadgetry) L.txt",
        "samples/measurements/Astro A20X headset - Gadgetry/Astro A20X (Gadgetry) R.txt",
        "samples/measurements/Truthear Gate - 711 coupler (oratory1990)/Truthear Gate (oratory1990).csv",
        "samples/targets/HMS II.3 AutoEq in-ear (AutoEq).csv",
    ]
    .map(str::to_owned)
    .into();
    want.insert(format!("samples/targets/{target}"));
    want.insert(format!("first-start/Targets/{target}"));
    for name in ["L", "R"].iter().flat_map(|s| (1..=5).map(|n| gate(s, n))) {
        want.insert(format!("samples/measurements/Truthear GATe - B&K 5128, 10 seatings/{name}"));
        want.insert(format!("first-start/Measurements/{name}"));
    }
    let real = paths(&RELEASED, &exe, &lists);
    let test = paths(&TEST_BUILD, &exe, &lists);
    c.check(
        "installer's program files: the program, its marks, the icon, first-start and samples only, exactly the list, \
         none of the user's files",
        real == want,
        &real.symmetric_difference(&want).collect::<Vec<_>>(),
    );
    let more: Vec<&String> = test.symmetric_difference(&real).collect();
    c.check(
        "installer: its files have runtime/installed.txt (the app then keeps its data in AppData), and \
         runtime/test-build.txt only as a test build",
        more == ["runtime/test-build.txt"],
        &more,
    );
    let entries = installer::staged(&project(), &exe, &lists, &TEST_BUILD).unwrap();
    let start = entries.iter().find(|e| e.to == "app/start.py").map(|e| e.from.clone());
    c.check(
        "installer: app/start.py is there and empty (1.7.17's shortcuts name it, and its installer looks for it when \
         you go back)",
        start == Some(Source::Bytes(Vec::new())),
        &start,
    );
    let deepest = test.iter().map(|p| p.encode_utf16().count()).max().unwrap_or(0);
    c.check(
        "installer: the program's deepest file fits Windows' 260-character limit below the longest folder Setup takes",
        deepest <= MOST_BELOW && MOST_BELOW + 131 == 259,
        &deepest,
    );
    let folder = session().folder("laid out");
    installer::stage(&entries, &folder).unwrap();
    let wrong: Vec<&String> = entries
        .iter()
        .filter(|e| {
            let there = std::fs::read(folder.join(&e.to)).ok();
            there
                != match &e.from {
                    Source::File(from) => std::fs::read(from).ok(),
                    Source::Bytes(b) => Some(b.clone()),
                }
        })
        .map(|e| &e.to)
        .collect();
    c.check("installer: each file is put in the program's folder as it is", wrong.is_empty(), &wrong);
    // (the app's first start reads it: which rig each sample file was measured on)
    let sources = files::read_json(&project().join("installer").join("sample_sources.json"));
    c.check(
        "installer: sources.json, where the sample files came from, can be read",
        sources.as_ref().is_some_and(|s| s.as_dict().is_some_and(|o| !o.is_empty())),
        &sources.is_some(),
    );
}

#[test]
fn a_file_of_yours_stops_the_build() {
    let mut c = checks();
    let made = session().folder("made-up project of the installer");
    let write = |to: &str, text: &str| {
        let to = made.join(to);
        files::make_folder(to.parent().unwrap()).unwrap();
        files::write_atomic(&to, text.as_bytes()).unwrap();
    };
    let (exe, lists) = made_up("a file of yours");
    for file in [
        "rust/app/icons/icon.ico",
        "installer/sample_sources.json",
        "samples/targets/Diffuse field 5128 -1dB per octave (AutoEq).csv",
        "samples/measurements/Truthear GATe - B&K 5128, 10 seatings/L1.txt",
    ] {
        write(file, "x");
    }
    let good = installer::staged(&made, &exe, &lists, &RELEASED).map(|e| e.len());
    let mut let_through = Vec::new();
    for name in NEVER {
        let at = format!("samples/deep/{}", name.to_uppercase());
        write(&at, "{}");
        let said = installer::staged(&made, &exe, &lists, &RELEASED).err().unwrap_or_default();
        if said != format!("The installer must not contain {at}. The tool made no installer.") {
            let_through.push((name, said));
        }
        files::remove_file(&made.join(&at)).unwrap();
    }
    c.check(
        "installer: a settings file among the program's files stops the build with a message",
        good.is_ok() && NEVER.len() == 10 && let_through.is_empty(),
        &(&good, &let_through),
    );
    let long = format!("samples/{}.txt", "a".repeat(MOST_BELOW));
    write(&long, "20 0");
    let said = installer::staged(&made, &exe, &lists, &RELEASED);
    c.check(
        "installer: a file whose path is too long for the longest folder that Setup takes stops the build with a message",
        said.as_ref().is_err_and(|e| e.contains("is too long") && e.ends_with("The tool made no installer.")),
        &said.map(|e| e.len()),
    );
    files::remove_file(&made.join(&long)).unwrap();
    files::remove_file(&made.join("installer").join("sample_sources.json")).unwrap();
    let said = installer::staged(&made, &exe, &lists, &RELEASED);
    c.check(
        "installer: a file of the program that is missing stops the build with a message",
        said.as_ref().is_err_and(|e| e.contains("sample_sources.json is missing")),
        &said.map(|e| e.len()),
    );
}

/// The lines of a script as the compiler read it, less its comments.
fn code(written: &str) -> Vec<&str> {
    written.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with(';')).collect()
}

/// What tells an installed program apart for Windows: its id, names, folders, shortcuts, taskbar id and mutex.
fn identity(written: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for line in code(written) {
        for key in [
            "AppId",
            "AppName",
            "AppVerName",
            "DefaultDirName",
            "DefaultGroupName",
            "OutputBaseFilename",
            "UninstallDisplayName",
        ] {
            if let Some(value) = line.strip_prefix(key).and_then(|r| r.strip_prefix('=')) {
                out.push((key.to_owned(), value.to_owned()));
            }
        }
        for key in
            ["AppUserModelID: ", "Name: \"{autoprograms}", "Name: \"{autodesktop}", "Name: \"{param:", "Mutex = "]
        {
            if let Some(at) = line.find(key) {
                let value = &line[at + key.len()..];
                let kind = if key.starts_with("Name") { "shortcut" } else { key };
                out.push((kind.to_owned(), value.split(';').next().unwrap_or("").to_owned()));
            }
        }
        if line.contains("AddBackslash(Result) + ") {
            out.push(("settings".to_owned(), line.to_owned()));
        }
    }
    out
}

#[test]
fn the_script_compiles_and_the_test_build_shares_no_name() {
    const COMPILES: &str = "installer: installer.iss compiles (the real build and the test build)";
    const APART: &str = "installer: no name of the test build is the real one's: its app id, folders, shortcuts, \
                         settings, taskbar id and mutex are its own";
    let mut c = checks();
    let Some(iscc) = installer::find_iscc(&Env::from_process()) else {
        c.skipped("Inno Setup 6 isn't installed here", &[COMPILES, APART]);
        return;
    };
    let (exe, lists) = made_up("compiled");
    let folder = session().folder("installers");
    let script = installer::script(&project());
    // (the two at the same time; neither is ever started)
    let made = std::thread::scope(|s| {
        [RELEASED, TEST_BUILD]
            .map(|names| {
                let (exe, lists, folder, iscc, script) = (&exe, &lists, &folder, &iscc, &script);
                s.spawn(move || {
                    let kind = if names.test_build { "t" } else { "r" };
                    let (stage, written) = (folder.join(kind), folder.join(format!("{kind}.iss")));
                    let entries = installer::staged(&project(), exe, lists, &names)?;
                    installer::stage(&entries, &stage)?;
                    installer::compile(iscc, script, &names, "2.0.0", &stage, folder, Some(&written))
                        .map(|made| (made, read(&written)))
                })
            })
            .map(|t| t.join().unwrap())
    });
    let names: Vec<Option<String>> = made
        .iter()
        .map(|m| m.as_ref().ok().and_then(|(p, _)| Some(p.file_name()?.to_string_lossy().into_owned())))
        .collect();
    c.check(
        COMPILES,
        names
            == [
                Some("AutoEQ Studio Setup 2.0.0.exe".to_owned()),
                Some("AutoEQ Studio (test) Setup 2.0.0.exe".to_owned()),
            ],
        &made.iter().map(|m| m.as_ref().map(|(p, _)| p)).collect::<Vec<_>>(),
    );
    let [Ok((_, real)), Ok((_, test))] = &made else { return };
    let (r, t) = (identity(real), identity(test));
    let same: Vec<_> = r.iter().zip(&t).filter(|(a, b)| a == b).collect();
    // (what is left of the real name in the test build's script once its own names are taken out: the exe's and the
    // icon's file names are the same in both)
    let stage = folder.display().to_string();
    let shared: Vec<String> = code(test)
        .into_iter()
        .map(|l| l.replace(&stage, "").replace(TEST_BUILD.app, ""))
        .map(|l| l.replace("AutoEQ Studio.exe", "").replace("AutoEQ Studio.ico", ""))
        .filter(|l| {
            l.contains(RELEASED.app)
                || l.contains(RELEASED.guid)
                || l.contains(&format!("\"{}\"", RELEASED.taskbar_id))
                || l.contains(&format!("'{}'", RELEASED.mutex))
        })
        .collect();
    c.check(APART, r.len() == 13 && t.len() == 13 && same.is_empty() && shared.is_empty(), &(&r, &t, &same, &shared));
    let kept = |wanted: &str| code(real).iter().any(|l| l.contains(wanted));
    c.check(
        "installer: 1.7.17's app id, folder, shortcuts and uninstall step are kept, so it installs over 1.7.17 and an \
         uninstall takes AutoEQ Studio out of Equalizer APO once",
        kept("AppId={{0D3FC27C-1B63-4214-80B6-48E182589F07}")
            && kept("DefaultDirName={autopf}\\AutoEQ Studio")
            && kept("PrivilegesRequired=lowest")
            && kept("Filename: \"{app}\\runtime\\AutoEQ Studio.exe\"; Parameters: \"\"\"{app}\\app\\start.py\"\"\"")
            && kept("Parameters: \"\"\"{app}\\app\\start.py\"\" --uninstall\"")
            && kept("RunOnceId: \"TakeOutOfApo\"")
            && !kept("{param:"),
        &code(real).iter().filter(|l| l.contains("{app}")).collect::<Vec<_>>(),
    );
    let broken = folder.join("broken.iss");
    files::write_atomic(&broken, b"[Setup]\r\nAppName=\r\n").unwrap();
    let said = installer::compile(&iscc, &broken, &TEST_BUILD, "2.0.0", &folder.join("t"), &folder.join("x"), None);
    c.check(
        "installer: a script that doesn't compile stops the build with Inno Setup's own words",
        said.as_ref().is_err_and(|e| e.starts_with("Inno Setup did not make the installer:\n") && e.contains("Error")),
        &said,
    );
}

#[test]
fn the_installer_s_names_are_the_app_s() {
    let mut c = checks();
    let app = read(&project().join("rust").join("app").join("src").join("names.rs"));
    let has = |name: &str, value: &str| app.contains(&format!("pub const {name}: &str = \"{value}\";"));
    let env = Env::from_pairs([("USERNAME", "Owner"), ("APPDATA", r"C:\R"), ("LOCALAPPDATA", r"C:\L")]);
    let of = |test_build: bool| {
        Places::work_out(&Facts {
            env: &env,
            program: r"C:\P",
            installed: true,
            test_build,
            chosen: None,
            documents: None,
            beside: &|_| false,
        })
    };
    let (real, test) = (of(false), of(true));
    c.check(
        "installer: the names in the script are the ones the app runs under (its settings' folders, mutex and taskbar \
         id), the released app's and the test build's",
        has("APP_ID", RELEASED.taskbar_id)
            && has("TEST_APP_ID", TEST_BUILD.taskbar_id)
            && [(&real, RELEASED), (&test, TEST_BUILD)].iter().all(|(p, n)| {
                p.mutex.as_deref() == Some(n.mutex)
                    && p.data == Path::new(r"C:\R").join(n.app)
                    && p.local == Some(Path::new(r"C:\L").join(n.app))
            }),
        &(&real.mutex, &real.data, &test.mutex, &test.data),
    );
    let version = installer::version(&project());
    c.check(
        "installer: its version is the app's",
        version.as_ref().is_ok_and(|v| v.split('.').filter(|n| n.parse::<u16>().is_ok()).count() == 3),
        &version,
    );
}

#[test]
fn an_exe_that_isn_t_the_app_s_can_t_be_shipped() {
    let mut c = checks();
    let problems = |bytes: &[u8]| exe::problems(bytes, "AutoEQ Studio", "AutoEQ Studio.exe", "2.0.0");
    let runner = std::fs::read(env!("CARGO_BIN_EXE_check")).unwrap_or_default();
    let said = problems(&runner);
    c.check(
        "installer: a built program with a console window, no icon and no name or version of the app is refused, each \
         reason in words",
        said.iter().any(|p| p.contains("console window"))
            && said.iter().any(|p| p.contains("no icon"))
            && said.contains(&"its FileDescription is \"\", not \"AutoEQ Studio\"".to_owned())
            && said.contains(&"its version number is \"\", not \"2.0.0\"".to_owned()),
        &said,
    );
    // (a file cut off anywhere is told apart, never a fault)
    let cut: Vec<usize> = [0, 2, 0x40, 200, 400, 1000, runner.len() / 2]
        .into_iter()
        .filter(|n| problems(&runner[..*n]).is_empty())
        .collect();
    c.check(
        "installer: a file that isn't a Windows program, or only a part of one, is refused",
        cut.is_empty() && problems(b"MZ") == ["it isn't a 64-bit Windows program"],
        &cut,
    );
    let messages = "{\"reason\":\"compiler-artifact\",\"target\":{\"name\":\"base\"},\"executable\":null}\nnot json\n\
                    {\"reason\":\"compiler-artifact\",\"target\":{\"name\":\"autoeq-studio\"},\"executable\":\"C:\\\\t\\\\a.exe\"}";
    c.check(
        "installer: the app's exe is the one that cargo says it built",
        installer::built(messages, "autoeq-studio") == Some(PathBuf::from(r"C:\t\a.exe"))
            && installer::built(messages, "base").is_none(),
        &installer::built(messages, "autoeq-studio"),
    );
}

#[test]
fn the_command_s_options() {
    let mut c = checks();
    let parsed = |args: &[&str]| parse_installer(&args.iter().map(|a| (*a).to_owned()).collect::<Vec<_>>());
    let good = parsed(&["--test-build", "--out", "C:/x", "--no-test"]);
    let bad = [
        parsed(&["--out"]),
        parsed(&["--quick"]),
        parsed(&["x"]),
        parsed(&["--try", "--out=C:/x"]),
        parsed(&["--try-back", "--out=C:/x"]),
        parsed(&["--try", "--try-back"]),
    ];
    let back = parsed(&["--try-back", "--no-test"]).is_ok_and(|o| o.try_back && !o.try_it && o.no_test);
    c.check(
        "installer command: its options are read; an unknown one, --out without a folder, or --try or --try-back with \
         --out or with each other is refused",
        good == Ok(InstallerOptions {
            test_build: true,
            out: Some(PathBuf::from("C:/x")),
            no_test: true,
            try_it: false,
            try_back: false,
            help: false,
        }) && back
            && bad.iter().all(Result::is_err),
        &(good, bad, back),
    );
}
