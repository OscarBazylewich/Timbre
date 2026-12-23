//! The installer (check\src\installer.rs, installer\Timbre.iss): what goes in it, its names, and that Inno Setup
//! compiles it. Ported from tests\tools\test_installer.py and test_installer_files.py (names kept). Nothing here
//! starts an installer: the slow trial of the test build is a command of its own (installer --try).

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use base::files;
use base::places::{Env, Facts, Places};
use check::cli::{InstallerOptions, parse_installer};
use check::installer::{self, MOST_BELOW, NEVER, Names, OLD_EXE, OLD_ICON, RELEASED, Source, TEST_BUILD, exe};
use net::{Net, StandIn};
use testkit::{checks, clock_at, project, session};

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
        "Timbre.ico",
        "app/start.py",
        "first-start/cache/databases.json",
        "first-start/cache/squigsites.json",
        "first-start/sources.json",
        "runtime/Timbre.exe",
        "runtime/THIRD-PARTY-LICENSES.txt",
        "runtime/installed.txt",
        "samples/AutoEq LICENSE.txt",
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
        "installer's program files: the program, its marks, the icon, the licenses, first-start and samples only, exactly \
         the list, none of the user's files",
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
        "THIRD-PARTY-LICENSES.txt",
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
        if line.contains("Roaming + '") {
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
        names == [Some("Timbre Setup 2.0.0.exe".to_owned()), Some("Timbre (test) Setup 2.0.0.exe".to_owned())],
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
        .map(|l| l.replace(&stage, "").replace(TEST_BUILD.app, "").replace(TEST_BUILD.old, ""))
        .map(|l| [RELEASED.exe, RELEASED.icon, OLD_EXE, OLD_ICON].iter().fold(l, |l, name| l.replace(name, "")))
        .filter(|l| {
            l.contains(RELEASED.app)
                || l.contains(RELEASED.old)
                || l.contains(RELEASED.guid)
                || l.contains(&format!("\"{}\"", RELEASED.taskbar_id))
                || l.contains(&format!("'{}'", RELEASED.mutex))
        })
        .collect();
    c.check(APART, r.len() == 16 && t.len() == 16 && same.is_empty() && shared.is_empty(), &(&r, &t, &same, &shared));
    let kept = |wanted: &str| code(real).iter().any(|l| l.contains(wanted));
    c.check(
        "installer: 1.7.17's app id, folder, shortcuts and uninstall step are kept, so it installs over 1.7.17 and an \
         uninstall takes Timbre out of Equalizer APO once",
        kept("AppId={{0D3FC27C-1B63-4214-80B6-48E182589F07}")
            && kept("DefaultDirName={autopf}\\Timbre")
            && kept("PrivilegesRequired=lowest")
            && kept("Filename: \"{app}\\runtime\\{code:ProgramExe}\"; Parameters: \"\"\"{app}\\app\\start.py\"\"\"")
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

/// The script's text with the released app's names in it, version 2.0.0, and its continued lines joined. (Inno Setup
/// isn't needed: the test above holds what its compiler reads to the same names.)
fn released_script() -> String {
    let start = r#"""{app}\app\start.py"""#;
    let (exe, icon) = (r"{app}\runtime\{code:ProgramExe}", r"{app}\{code:ProgramIcon}");
    let names = [
        ("AppName", RELEASED.app),
        ("AppGuid", RELEASED.guid),
        ("TaskbarId", RELEASED.taskbar_id),
        ("Mutex", RELEASED.mutex),
        ("ExeName", RELEASED.exe),
        ("IconName", RELEASED.icon),
        ("OldName", RELEASED.old),
        ("OldExeName", OLD_EXE),
        ("OldIconName", OLD_ICON),
        ("AppVersion", "2.0.0"),
        ("Exe", exe),
        ("Icon", icon),
        ("Start", start),
        ("Programs", "{autoprograms}"),
        ("Desktop", "{autodesktop}"),
    ];
    let text = read(&installer::script(&project())).replace("\r\n", "\n").replace("\\\n  ", "");
    names.iter().fold(text, |text, (name, value)| text.replace(&format!("{{#{name}}}"), value))
}

/// The entries of a section of the script, a line each, less its comments.
fn section<'a>(script: &'a str, name: &str) -> Vec<&'a str> {
    let from = script.split(&format!("\n[{name}]\n")).nth(1).unwrap_or_default();
    code(from.split("\n[").next().unwrap_or_default())
}

/// A function or procedure of the script's [Code], less its comments, its spaces and line breaks one space each, and
/// each text in one piece with its line breaks as \n.
fn body(script: &str, name: &str) -> String {
    let from = script.split(&format!(" {name}(")).nth(1).unwrap_or_default().split("\nend;").next().unwrap_or_default();
    // (a comment starts with "{ ": "{app}" is a folder)
    let mut parts = from.split("{ ");
    let mut code = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        code.push_str(part.split_once('}').map_or("", |(_, after)| after));
    }
    let code = code.split_whitespace().collect::<Vec<_>>().join(" ");
    code.replace("' + #13#10#13#10 + '", r"\n\n").replace("' + '", "")
}

/// The first of these parts that isn't in the text after the ones before it.
fn missing<'a>(text: &str, parts: &[&'a str]) -> Option<&'a str> {
    let mut rest = text;
    parts.iter().copied().find(|part| match rest.split_once(*part) {
        Some((_, after)) => {
            rest = after;
            false
        }
        None => true,
    })
}

#[test]
fn the_script_s_shortcuts_entry_in_windows_and_start_after_setup() {
    let mut c = checks();
    let script = released_script();
    let setup = section(&script, "Setup");
    let shortcuts = section(&script, "Icons");
    let of = |name: &str, more: &str| {
        format!(
            "Name: \"{name}\\Timbre\"; Filename: \"{{app}}\\runtime\\{{code:ProgramExe}}\"; \
             Parameters: \"\"\"{{app}}\\app\\start.py\"\"\"; WorkingDir: \"{{app}}\"; \
             IconFilename: \"{{app}}\\{{code:ProgramIcon}}\"; AppUserModelID: \"AutoEQStudio.AutoEQStudio\"; {more}"
        )
    };
    c.check(
        "installer: a shortcut in your Start menu's Programs folder, in no group, with the app's comment, and one on \
         the desktop only when you tick it (off at first); both start the program in its folder, with the app's icon \
         and taskbar id",
        shortcuts
            == [
                of(
                    "{autoprograms}",
                    "Comment: \"Makes EQs for headphones and IEMs, and gives each playback device an EQ\"",
                ),
                of("{autodesktop}", "Tasks: desktopicon"),
            ]
            && section(&script, "Tasks")
                == ["Name: \"desktopicon\"; Description: \"{cm:CreateDesktopIcon}\"; \
                     GroupDescription: \"{cm:AdditionalIcons}\"; Flags: unchecked"]
            && setup.contains(&"DisableProgramGroupPage=yes"),
        &(&shortcuts, section(&script, "Tasks")),
    );
    let wanted = [
        "AppId={{0D3FC27C-1B63-4214-80B6-48E182589F07}",
        "AppName=Timbre",
        "AppVersion=2.0.0",
        "AppPublisher=Timbre",
        "AppComments=Makes EQs for headphones and IEMs, and gives each playback device an EQ with Equalizer APO",
        "UninstallDisplayName=Timbre",
        "UninstallDisplayIcon={app}\\{code:ProgramIcon}",
    ];
    let lost: Vec<&str> = wanted.into_iter().filter(|w| !setup.contains(w)).collect();
    c.check(
        "installer: its entry in Windows' Installed apps has the app's name, version, publisher, icon and comment, an \
         uninstaller, and the app id that never changes",
        // (Inno Setup makes the entry and the uninstaller unless one of these two says not to)
        lost.is_empty()
            && !setup.iter().any(|l| l.starts_with("Uninstallable=") || l.starts_with("CreateUninstallReg")),
        &lost,
    );
    let run = section(&script, "Run");
    c.check(
        "installer: Setup ends with a ticked box that starts Timbre; a silent Setup starts nothing",
        run == ["Filename: \"{app}\\runtime\\{code:ProgramExe}\"; Parameters: \"\"\"{app}\\app\\start.py\"\"\"; \
                 WorkingDir: \"{app}\"; Description: \"{cm:LaunchProgram,Timbre}\"; \
                 Flags: nowait postinstall skipifsilent"],
        &run,
    );
}

#[test]
fn the_script_closes_a_running_app_and_asks_before_it_deletes_your_data() {
    let mut c = checks();
    let script = released_script();
    let setup = section(&script, "Setup");
    let close = body(&script, "CloseRunning");
    let lost = missing(
        &close,
        &[
            "App := RunningName(Dir); Result := True; while CheckForMutexes(Mutex) do begin",
            "if Silent then QuitInstalled(Dir) else if MsgBox(App + ' is open. Close it and continue?\\n\\n(If it \
             does not close, right-click its icon in the tray. Then click \"Exit ' + App + '\".)', mbConfirmation, \
             MB_OKCANCEL) = IDOK then QuitInstalled(Dir) else begin Result := False; Exit; end;",
            "if Silent and CheckForMutexes(Mutex) then begin Result := False; Exit; end; end;",
        ],
    );
    c.check(
        "installer: while Timbre runs, Setup asks to close it, and again until it is closed or you cancel; a \
         silent one asks the app to quit once, then stops",
        lost.is_none() && script.contains("\n  Mutex = 'AutoEQStudioRunning';"),
        &(lost, &close),
    );
    let name = body(&script, "RunningName");
    let lost = missing(
        &name,
        &["if DirExists(Dir + '\\app\\ui') or not (FileExists(Dir + '\\runtime\\AutoEQ Studio.exe') or \
               FileExists(Dir + '\\runtime\\Timbre.exe')) then Result := 'AutoEQ Studio' else Result := 'Timbre';"],
    );
    c.check(
        "installer: Setup names a running 1.7.17 as its tray menu does (its app\\ui folder tells the two apart), also one \
         that runs from its own folder while none is installed",
        lost.is_none(),
        &(lost, &name),
    );
    let quit = body(&script, "QuitInstalled");
    let prepare = body(&script, "PrepareToInstall");
    let lost = [
        missing(
            &quit,
            &[
                "Exe := Dir + '\\runtime\\AutoEQ Studio.exe'; if not FileExists(Exe) then Exe := Dir + \
               '\\runtime\\Timbre.exe';",
                "Exec(Exe, AddQuotes(Dir + '\\app\\start.py') + ' --quit', Dir, SW_HIDE, \
               ewWaitUntilTerminated, Code);",
            ],
        ),
        missing(
            &prepare,
            &[
                "if not CloseRunning(ExpandConstant('{app}'), WizardSilent) then Result := RunningName(ExpandConstant('{app}')) + \
               ' is open. Stop it from its icon in the tray. Then start Setup again.';",
            ],
        ),
    ];
    c.check(
        "installer: the installed copy is closed with its --quit, not by Windows' Restart Manager; a Setup that can't \
         close it stops and says how",
        lost == [None, None] && setup.contains(&"CloseApplications=no") && setup.contains(&"RestartApplications=no"),
        &(lost, &quit, &prepare),
    );
    let uninstall = section(&script, "UninstallRun");
    let removed = section(&script, "UninstallDelete");
    c.check(
        "installer: Uninstall closes Timbre as Setup does, runs its --uninstall and waits for it, then removes \
         app, runtime, and the folder when it is empty",
        body(&script, "InitializeUninstall")
            .ends_with("Result := CloseRunning(ExpandConstant('{app}'), UninstallSilent);")
            && uninstall
                == ["Filename: \"{app}\\runtime\\{code:ProgramExe}\"; \
                     Parameters: \"\"\"{app}\\app\\start.py\"\" --uninstall\"; WorkingDir: \"{app}\"; \
                     Flags: waituntilterminated runhidden; RunOnceId: \"TakeOutOfApo\""]
            && removed
                == [
                    "Type: filesandordirs; Name: \"{app}\\app\"",
                    "Type: filesandordirs; Name: \"{app}\\runtime\"",
                    "Type: dirifempty; Name: \"{app}\"",
                ],
        &(body(&script, "InitializeUninstall"), &uninstall, &removed),
    );
    let asks = body(&script, "DeleteData");
    // (MB_DEFBUTTON2: the second button, No, is the one that Enter presses)
    let lost = missing(
        &asks,
        &[
            "if UninstallSilent then begin Result := False;",
            "end else Result := MsgBox('Also delete your Timbre settings, History and downloaded curves?\\n\\nYour \
             targets, measurements and saved EQs stay in Documents\\' + \
             OwnName() + '.', mbConfirmation, MB_YESNO or \
             MB_DEFBUTTON2) = IDYES;",
        ],
    );
    c.check(
        "installer: Uninstall asks whether your settings, History and downloaded curves go too, with No the default; a \
         silent one keeps them",
        lost.is_none(),
        &(lost, &asks),
    );
    let step = body(&script, "CurUninstallStepChanged");
    let lost = missing(
        &step,
        &[
            "Name := OwnName(); Local := EnvTop('LOCALAPPDATA', '{localappdata}') + Name;",
            "if DeleteData() then begin DelTree(EnvTop('APPDATA', '{userappdata}') + Name, True, True, True); \
             DelTree(Local + '\\cache', True, True, True); DelTree(Local + '\\downloads', True, True, True); end;",
            "RemoveDir(Local);",
        ],
    );
    // (the only other folder deleted: the browser part's working files)
    let deletes: Vec<&str> = step.split("DelTree(").skip(1).filter_map(|d| d.split(", True").next()).collect();
    c.check(
        "installer: Yes deletes Timbre's folder in AppData, and of its local one only the cache and the \
         downloads, then that folder only when it is empty",
        lost.is_none()
            && deletes
                == [
                    "Local + '\\WebView2'",
                    "EnvTop('APPDATA', '{userappdata}') + Name",
                    "Local + '\\cache'",
                    "Local + '\\downloads'",
                ],
        &(lost, &step),
    );
}

#[test]
fn over_1_7_17_the_script_keeps_what_finds_the_app_and_its_data() {
    let mut c = checks();
    let script = released_script();
    let (exe, icon) = (body(&script, "ProgramExe"), body(&script, "ProgramIcon"));
    let (prepare, own) = (body(&script, "PrepareToInstall"), body(&script, "OwnName"));
    let lost = [
        missing(
            &prepare,
            &[
                "OldNamed := FileExists(ExpandConstant('{app}\\runtime\\AutoEQ Studio.exe')) or \
                 FileExists(ExpandConstant('{app}\\AutoEQ Studio.ico'));",
                "CloseRunning(",
            ],
        ),
        missing(&exe, &["if OldNamed then Result := 'AutoEQ Studio.exe' else Result := 'Timbre.exe';"]),
        missing(&icon, &["if OldNamed then Result := 'AutoEQ Studio.ico' else Result := 'Timbre.ico';"]),
    ];
    let program: Vec<&str> = section(&script, "Files").into_iter().filter(|l| l.contains("DestName")).collect();
    c.check(
        "installer: over 1.7.17 the program and its icon keep 1.7.17's file names (looked at before anything is \
         deleted), after a Setup that was cut off too, so a pin on the taskbar, Start with Windows and 1.7.17's installer still find it; a new \
         installation has Timbre.exe",
        lost == [None, None, None]
            && program.len() == 2
            && program[0]
                .contains("\\runtime\\Timbre.exe\"; DestDir: \"{app}\\runtime\"; DestName: \"{code:ProgramExe}\"")
            && program[1].contains("\\Timbre.ico\"; DestDir: \"{app}\"; DestName: \"{code:ProgramIcon}\""),
        &(&lost, &program, &prepare),
    );
    let lost = missing(
        &own,
        &[
            "Result := 'Timbre'; if FileExists(Roaming + 'Timbre\\settings.json') and FileExists(Roaming + \
             'Timbre\\app.log') then Exit;",
            "if DirExists(Roaming + 'AutoEQ Studio') or DirExists(EnvTop('LOCALAPPDATA', '{localappdata}') + \
             'AutoEQ Studio') or DirExists(ExpandConstant('{userdocs}\\AutoEQ Studio')) then Result := 'AutoEQ Studio';",
        ],
    );
    let deleted = section(&script, "InstallDelete");
    let folders: Vec<_> = deleted.iter().filter(|l| l.contains("filesandordirs")).collect();
    c.check(
        "installer: a folder of the program is deleted before the copy only where the app is installed already (a folder \
         that you chose may have a samples folder of yours), and Cancel is off from then on",
        folders.len() == 4
            && folders.iter().all(|l| l.ends_with("; Check: AppIsHere"))
            && body(&script, "AppIsHere").contains("Result := Installed;")
            && section(&script, "Setup").contains(&"AllowCancelDuringInstall=no"),
        &deleted,
    );
    c.check(
        "installer: your settings' folders are found under the old name where they are there, as the app finds them, and \
         1.7.17's shortcuts are replaced (the desktop's only with the box ticked)",
        lost.is_none()
            && deleted.contains(&"Type: files; Name: \"{autoprograms}\\AutoEQ Studio.lnk\"")
            && deleted.contains(&"Type: files; Name: \"{autodesktop}\\AutoEQ Studio.lnk\"; Tasks: desktopicon"),
        &(lost, &own, &deleted),
    );
    c.check(
        "installer: the program's file names are the app's name and 1.7.17's",
        [RELEASED.exe, RELEASED.icon, OLD_EXE, OLD_ICON]
            == [
                format!("{}.exe", RELEASED.app),
                format!("{}.ico", RELEASED.app),
                format!("{}.exe", RELEASED.old),
                format!("{}.ico", RELEASED.old),
            ],
        &(RELEASED.exe, RELEASED.icon, OLD_EXE, OLD_ICON),
    );
}

#[test]
fn the_online_lists_that_it_packs() {
    let mut c = checks();
    let folder = session().folder("lists for the installer");
    let none = installer::lists_words(&folder);
    c.check(
        "installer: without the online lists it stops, and says how to get them",
        none.as_ref().is_err_and(|e| e.contains("databases.json is not in") && e.contains("Add --lists")),
        &none,
    );

    // (two databases with a list from before; squig.link and one of the two answer now)
    let site = "https://fake.squig.link/";
    let old = |url: &str, name: &str| {
        let item = format!(r#"{{"kind":"measurement","name":"{name}","sub":"","tag":"T","ref":{{"file":"{name}"}}}}"#);
        format!(r#""{url}":{{"time":1000.0,"v":{},"conf":null,"items":[{item}]}}"#, databases::LIST_VERSION)
    };
    let autoeq = databases::known_sites().into_iter().find(|s| s.autoeq).unwrap().url;
    let text = format!("{{{},{}}}", old(site, "Before"), old(&autoeq, "Kept"));
    files::write_atomic(&folder.join("databases.json"), text.as_bytes()).unwrap();
    let web = Arc::new(StandIn::new());
    let answer = r#"[{"name":"Fake","username":"fake","urlType":"subdomain","dbs":[{"type":"IEMs","folder":"/"}]}]"#;
    web.page(databases::DIRECTORY_URL, answer);
    web.page(site, r#"<script src="config.js"></script>"#);
    web.page(&format!("{site}config.js"), r#"DIR = "data/";"#);
    web.page(&format!("{site}data/phone_book.json"), r#"[{"name":"Brand","phones":[{"name":"Now","file":"Now"}]}]"#);
    let said = Mutex::new(Vec::new());
    let say = |line: &str| said.lock().unwrap().push(line.to_owned());
    let clock = clock_at(2026, 12, 23, 12, 0, 0);
    let got = installer::new_lists(&folder, Net::with_fetcher("2.0.0", web.clone()), clock, &say);
    let lists = files::read(&folder.join("databases.json")).unwrap();
    let words = installer::lists_words(&folder);
    let said = said.into_inner().unwrap();
    c.check(
        "installer: --lists downloads new lists of the online databases; one that doesn't answer is said and keeps its \
         list; the installer says from when the lists are",
        got.is_ok()
            && lists.contains("Now")
            && !lists.contains("Before")
            && lists.contains("Kept")
            && folder.join("squigsites.json").is_file()
            && said.iter().any(|l| l.trim_start().starts_with("AutoEq"))
            && said.last().is_some_and(|l| l.starts_with("1 new lists"))
            && words == Ok("The installer's lists of the online databases are from 2026-12-23.".to_owned()),
        &(&got, &said, &words),
    );
    let gone = Net::with_fetcher("2.0.0", Arc::new(StandIn::new()));
    let none = installer::new_lists(&folder, gone, clock_at(2026, 12, 24, 12, 0, 0), &|_| {});
    c.check(
        "installer: --lists with no internet says so and leaves the lists as they were",
        none == Err("No online database answered. The lists stay as they were.".to_owned())
            && files::read(&folder.join("databases.json")).unwrap() == lists,
        &none,
    );
}

#[test]
fn what_making_the_installer_says() {
    let mut c = checks();
    let iscc = || Some(PathBuf::from(r"C:\Inno Setup 6\ISCC.exe"));
    let mut tested = false;
    let no_inno = installer::can_make(None, || {
        tested = true;
        true
    });
    let failed = installer::can_make(iscc(), || false);
    let good = installer::can_make(iscc(), || true);
    c.check(
        "installer: without Inno Setup 6 it says how to install it, before the self-test runs",
        no_inno
            == Err(
                "Inno Setup 6 is not installed. To install it, type: winget install JRSoftware.InnoSetup --scope user"
                    .to_owned(),
            )
            && !tested,
        &(&no_inno, tested),
    );
    c.check(
        "installer: a self-test that found errors stops it, in words",
        failed == Err("The tool made no installer, because the self-test found errors.".to_owned())
            && good.ok() == iscc(),
        &failed,
    );
    let said = installer::made_words(Path::new(r"C:\x\Timbre Setup 2.0.0.exe"), 15_400_000, "2.0.0", 4.2);
    c.check(
        "installer: its last words name the file, its size and version, and what to click when Windows warns of it",
        said.starts_with("Result: C:\\x\\Timbre Setup 2.0.0.exe (15 MB, version 2.0.0; Inno Setup took 4 s).\n")
            && said.contains("If Windows shows \"Windows protected your PC\"")
            && said.ends_with("click \"More info\". Then click \"Run anyway\"."),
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
            old_name: false,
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
    let problems = |bytes: &[u8]| exe::problems(bytes, "Timbre", "Timbre.exe", "2.0.0");
    let runner = std::fs::read(env!("CARGO_BIN_EXE_check")).unwrap_or_default();
    let said = problems(&runner);
    c.check(
        "installer: a built program with a console window, no icon and no name or version of the app is refused, each \
         reason in words",
        said.iter().any(|p| p.contains("console window"))
            && said.iter().any(|p| p.contains("no icon"))
            && said.contains(&"its FileDescription is \"\", not \"Timbre\"".to_owned())
            && said.contains(&"its version number is \"\", not \"2.0.0\"".to_owned()),
        &said,
    );
    let named = |text: &str| exe::names_folder(text.as_bytes(), r"C:\Users\Ann B");
    c.check(
        "installer: a program that holds the path of your folder in Windows is refused, in any case; a path of another \
         folder is not",
        named(r"xx c:\users\ann b\.cargo\registry\src")
            && !named(r"~\.cargo\registry\src C:\Users\Ann")
            && !exe::names_folder(b"abc", ""),
        &(),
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
            lists: false,
            try_it: false,
            try_back: false,
            help: false,
        }) && back
            && parsed(&["--lists"]).is_ok_and(|o| o.lists)
            && bad.iter().all(Result::is_err),
        &(good, bad, back),
    );
}
