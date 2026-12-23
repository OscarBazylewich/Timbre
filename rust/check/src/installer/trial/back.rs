//! Going over to the new app and back, with both apps' real test builds (installer --try-back): 1.7.17's, made from the
//! tag python-final by its own make_installer.py, is installed, filled with everything it can leave, started and
//! closed; the new app's is installed over it, shows everything and changes something in each file; 1.7.17's is
//! installed again over the new one while that runs, reads everything back, starts, and is uninstalled. The trial's
//! rules are trial.rs's: test builds only (the app id is read in each script before its Setup is started), stand-in
//! folders, the launcher's own Windows desktop, no hotkeys, nothing online.
//!
//! 1.7.17's script is used with four words changed, in the trial's own copy: where its two shortcuts go (the trial's
//! folder, not your Start menu), their taskbar id (the test build's), and a quicker packing.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use base::files;

use super::{App, LIMIT, NOT_PASSED, OLD_TEST_BUILD, OLD_VERSION, Trial, last_lines, wait_for, windows_entry};
use crate::installer::{Names, OLD_EXE, RELEASED, TEST_BUILD, compile, script, stage};
use crate::procs;

/// Making 1.7.17's installer takes longer than a Setup.
const MAKING: Duration = Duration::from_secs(900);

/// The project's Python (.venv): here, or in the main folder that this git worktree belongs to.
fn python(root: &Path) -> Option<PathBuf> {
    let main = std::fs::read_to_string(root.join(".git")).ok().and_then(|text| {
        let line = text.lines().next()?.strip_prefix("gitdir: ")?.replace('\\', "/");
        Some(PathBuf::from(line.split_once("/.git/worktrees/")?.0))
    });
    let places = [Some(root.to_path_buf()), main];
    places.into_iter().flatten().map(|p| p.join(r".venv\Scripts\python.exe")).find(|p| p.is_file())
}

/// Whether a script, as the compiler read it, installs the test build and never the owner's app.
fn is_the_test_build_s(written: &str) -> bool {
    let ids: Vec<&str> = written.lines().filter_map(|l| l.trim().strip_prefix("AppId=")).collect();
    ids == [format!("{{{{{}}}", TEST_BUILD.guid)] && !written.contains(RELEASED.guid)
}

impl Trial<'_> {
    /// A program of the trial run to its end with the trial's places, and nothing of it on your desktop: its exit code
    /// (none: it ran too long, and was ended) and what it said.
    fn tool(&self, c: &mut Command, limit: Duration) -> Result<(Option<i32>, String), String> {
        let named = c.get_program().to_string_lossy().into_owned();
        let said = self.at("tool.log");
        let new = files::write_atomic(&said, b"").and_then(|()| files::open_append(&said));
        let log = new.map_err(|e| format!("{}: {e}", said.display()))?;
        for name in NOT_PASSED {
            c.env_remove(name);
        }
        // (a place that the caller gave it stays)
        let given: Vec<String> = c.get_envs().map(|(k, _)| k.to_string_lossy().into_owned()).collect();
        c.envs(self.vars.iter().filter(|(k, _)| !given.iter().any(|g| g == k)).map(|(k, v)| (*k, v)))
            .env("QT_QPA_PLATFORM", "offscreen")
            .env("PYTHONDONTWRITEBYTECODE", "1")
            .stdout(log.try_clone().map_err(|e| e.to_string())?)
            .stderr(log);
        let mut run = procs::start(c).map_err(|e| format!("{named}: {e}"))?;
        let ended = wait_for(limit, || matches!(run.child.try_wait(), Ok(Some(_))));
        let code = if ended { run.child.wait().ok().and_then(|s| s.code()) } else { None };
        if let (false, Some(job)) = (ended, &run.job) {
            job.end();
        }
        Ok((code, files::read(&said).unwrap_or_default()))
    }

    /// 1.7.17's own test build of its installer, made by its own tool from the tag; its script as the compiler read it.
    fn real_old_setup(&self) -> Result<PathBuf, String> {
        let python = python(self.given.root).ok_or("1.7.17's Python (.venv) isn't on this PC")?;
        let source = self.at("1.7.17");
        files::make_folder(&source).map_err(|e| format!("{}: {e}", source.display()))?;
        let tar = self.at("1.7.17.tar");
        let mut git = Command::new("git");
        git.args(["archive", "--format=tar", "-o"]).arg(&tar).args(["python-final", "app", "samples"]);
        let mut unpack = Command::new(&python);
        let unpacking = "import sys, tarfile; tarfile.open(sys.argv[1]).extractall(sys.argv[2], filter='data')";
        unpack.args(["-I", "-c", unpacking]).arg(&tar).arg(&source);
        // (check_back_compat.py and its kit, which are only in this tag)
        let scripts_tar = self.at("scripts.tar");
        let mut git_scripts = Command::new("git");
        git_scripts.args(["archive", "--format=tar", "-o"]).arg(&scripts_tar).args(["python-tools", "rust/tools"]);
        let mut unpack_scripts = Command::new(&python);
        unpack_scripts.args(["-I", "-c", unpacking]).arg(&scripts_tar).arg(self.at("scripts"));
        for c in [&mut git, &mut unpack, &mut git_scripts, &mut unpack_scripts] {
            let (code, said) = self.tool(c.current_dir(self.given.root), LIMIT)?;
            if code != Some(0) {
                return Err(format!("1.7.17's code (the git tags python-final and python-tools): {code:?} {said}"));
            }
        }
        let script = source.join("app").join("tools").join("installer.iss");
        let mut text = files::read(&script).map_err(|e| format!("{}: {e}", script.display()))?;
        for (from, to, times) in [
            ("{autoprograms}", "{param:PROGRAMS|{autoprograms}}", 1),
            ("{autodesktop}", "{param:DESKTOP|{autodesktop}}", 1),
            ("\"AutoEQStudio.AutoEQStudio\"", "\"AutoEQStudio.AutoEQStudioTest\"", 2),
            ("Compression=lzma2/max", "Compression=lzma2/fast", 1),
        ] {
            if text.matches(from).count() != times {
                return Err(format!("1.7.17's script has {from} another number of times than {times}"));
            }
            text = text.replace(from, to);
        }
        let written = self.at("1.7.17 as compiled.iss");
        text.push_str(&format!("\r\n#expr SaveToFile(\"{}\")\r\n", written.display()));
        self.write(&script, &text)?;
        let mut make = Command::new(&python);
        make.args(["-X", "utf8", "-B"]).arg(source.join("app").join("tools").join("make_installer.py"));
        make.args(["--test-build", "--no-test", "--out"]).arg(self.at("old")).current_dir(&source);
        // (LOCALAPPDATA: Inno Setup is looked for there)
        let compiler = self.given.iscc.ancestors().nth(3).unwrap_or(Path::new(""));
        let (code, said) = self.tool(make.env("LOCALAPPDATA", compiler), MAKING)?;
        let made = self.at("old").join(format!("{} Setup {OLD_VERSION}.exe", OLD_TEST_BUILD.app));
        if code != Some(0) || !made.is_file() {
            return Err(format!("1.7.17's installer wasn't made: {code:?} {said}"));
        }
        let _ = files::remove_tree(&source);
        self.for_the_test_build_only(&written).map(|()| made)
    }

    /// No Setup is started before its script is seen to have the test build's app id, and only that one.
    fn for_the_test_build_only(&self, written: &Path) -> Result<(), String> {
        let text = files::read(written).map_err(|e| format!("{}: {e}", written.display()))?;
        if is_the_test_build_s(&text) {
            return Ok(());
        }
        Err(format!("{} isn't the test build's (its AppId): its Setup was not started", written.display()))
    }

    /// check_back_compat.py by the installed 1.7.17's own Python, in its folder.
    fn python_check(&self, options: &[&str]) -> Result<(Option<i32>, String), String> {
        let mut c = Command::new(self.program.join("runtime").join("python.exe"));
        c.args(["-X", "utf8", "-B"]).arg(self.at("scripts").join("rust").join("tools").join("check_back_compat.py"));
        // (it asks git for 1.7.17's files: this project's, as the script isn't in it)
        c.env("GIT_DIR", self.given.root.join(".git"));
        c.arg(&self.folder).arg("--installed").arg(&self.program).args(options);
        self.tool(&mut c, LIMIT)
    }

    /// 1.7.17 as it is installed, started with its window: the running app, whether it is up, and what it showed.
    fn old_app(&self) -> Result<(App, bool, serde_json::Value), String> {
        let starts =
            || self.app_log().iter().filter(|l| l.contains("AutoEQ Studio 1.7.17 started (installed;")).count();
        let before = starts();
        let old = [self.program.join("runtime").join(OLD_EXE), self.program.join("app").join("start.py")];
        let mut extra = vec!["--old".into()];
        extra.extend(old.map(PathBuf::into_os_string));
        extra.push("--old-first".into());
        let (mut app, _) = self.launch(&extra, &[])?;
        let mut shown = serde_json::Value::Null;
        let up = wait_for(LIMIT, || {
            shown = app.ask("measure").unwrap_or_default();
            (starts() > before && shown["shown"].as_array().is_some_and(|s| !s.is_empty())) || shown["alive"] == false
        });
        let up = up && shown["alive"] == true;
        Ok((app, up, shown))
    }

    /// 1.7.17 as it is installed, started with its window and closed by its own --quit: what was wrong ("" nothing).
    fn old_app_starts(&self) -> Result<String, String> {
        let faults = self.app_log().len();
        let (mut app, up, shown) = self.old_app()?;
        let quit = app.ask("run-old --quit").unwrap_or_default();
        let end = app.stop();
        let log = self.app_log().split_off(faults);
        let right = up
            && quit["exit_code"] == 0
            && end["ended_by_itself"] == true
            && end["exit_code"] == 0
            && end["owner_desktop_windows"] == 0
            && end["focus_taken"] == 0
            && !log.iter().any(|l| l.contains("Traceback"));
        Ok(if right { String::new() } else { format!("{shown} {quit} {end} {log:?}") })
    }

    /// Every file of yours and of the app's data in the trial, with its bytes (not the web view's, nor the log).
    fn data(&self) -> Vec<(String, Vec<u8>)> {
        ["home", "apo"]
            .iter()
            .flat_map(|top| {
                let all = crate::installer::files_under(&self.at(top)).unwrap_or_default();
                all.into_iter().map(move |(to, from)| (format!("{top}/{to}"), from))
            })
            .filter(|(to, _)| !to.contains("/WebView2/") && !to.ends_with("app.log"))
            .filter_map(|(to, from)| Some((to, std::fs::read(from).ok()?)))
            .collect()
    }

    /// The program's files by path and size, and what the shortcut and Windows' entry say.
    fn installation(&self, names: &Names) -> (Vec<(String, u64)>, bool, String) {
        let size = |to: &String| std::fs::metadata(self.program.join(to)).map_or(0, |m| m.len());
        let files = self.installed().into_iter().map(|to| (to.clone(), size(&to))).collect();
        let version = windows_entry().unwrap_or_default().into_iter().find(|(n, _)| n == "DisplayVersion");
        (files, self.shortcut_keeps_its_form(names), version.map(|(_, v)| v).unwrap_or_default())
    }

    pub(super) fn over_and_back(&mut self) -> Result<(), String> {
        let old = self.real_old_setup()?;
        let folder = self.at("stage");
        stage(&self.given.entries, &folder)?;
        let written = self.at("new as compiled.iss");
        let new = compile(
            self.given.iscc,
            &script(self.given.root),
            &TEST_BUILD,
            self.given.version,
            &folder,
            &self.at("new"),
            Some(&written),
        )?;
        self.for_the_test_build_only(&written)?;
        self.check(
            "over and back: both installers are the test builds, with the one app id of theirs (read in each script \
             before its Setup starts), so each takes the other's place",
            true,
            &(),
        );

        self.alone()?;
        let program = self.program.clone();
        let ran = self.install(&old, Some(&program))?;
        let first = self.installation(&OLD_TEST_BUILD);
        self.check(
            &format!(
                "over and back: 1.7.17's own installer installs it ({} files, {:.1} s)",
                first.0.len(),
                ran.seconds
            ),
            ran.code == Some(0) && first.0.len() > 1000 && first.1 && first.2 == OLD_VERSION,
            &(ran.code, first.1, &first.2, last_lines(&ran.log)),
        );
        let (code, said) = self.python_check(&["--fill"])?;
        if code != Some(0) {
            return Err(format!("1.7.17 wasn't filled: {code:?} {said}"));
        }
        let wrong = self.old_app_starts()?;
        self.check(
            "over and back: 1.7.17, installed and with everything in it that it can hold, starts, shows its window and \
             closes by its --quit",
            wrong.is_empty(),
            &wrong,
        );
        let (code, said) = self.python_check(&["--left"])?;
        if code != Some(0) {
            return Err(format!("1.7.17 didn't say what it shows: {code:?} {said}"));
        }

        // (while 1.7.17 runs, as on a PC that updates: Setup closes it. Not run_alone: a first Setup that was refused
        // would be hidden by its second try)
        let (app, up, shown) = self.old_app()?;
        let before = self.data();
        let options = self.options(None);
        let ran = self.run(&new, &options);
        let end = app.stop();
        self.check(
            "over and back: the new installer closes the running 1.7.17, which ends by itself",
            up && ran.code == Some(0) && end["ended_by_itself"] == true && end["exit_code"] == 0,
            &(up, shown, ran.code, &end, last_lines(&ran.log)),
        );
        let wrong = self.as_staged(true);
        let (_, link, version) = self.installation(&TEST_BUILD);
        self.check(
            &format!(
                "over and back: the new app installs over it, in the same folder, with no file of 1.7.17's left there \
                 ({:.1} s)",
                ran.seconds
            ),
            ran.code == Some(0) && wrong.is_empty() && link && version == self.given.version,
            &(ran.code, wrong, link, version, last_lines(&ran.log)),
        );
        let after = self.data();
        self.check(
            &format!("over and back: the update leaves each of your {} files byte for byte as it was", before.len()),
            before.len() > 40 && before == after,
            &names_that_differ(&before, &after),
        );

        let (app, first_line) = self.start(&[])?;
        let mut driver = Command::new("node");
        driver.arg(self.given.root.join(r"web\tests\e2e\takeover\installed.mts"));
        driver.arg(first_line["ws"].as_str().unwrap_or_default()).arg(&self.folder);
        let (code, said) = self.tool(&mut driver, LIMIT)?;
        self.lines("over and back: ", &said);
        self.check("over and back: the new app was used to its end", code == Some(0), &(code, &said));

        // (while the new app runs: 1.7.17's Setup closes it)
        // (not run_alone: a first Setup that was refused would be hidden by its second try)
        let options = self.options(None);
        let ran = self.run(&old, &options);
        let end = app.stop();
        let again = self.installation(&OLD_TEST_BUILD);
        self.check(
            &format!(
                "over and back: 1.7.17's installer closes the running new app, which ends by itself, and puts 1.7.17 back \
                 as it was, with no file of the new app left in the program's folder ({:.1} s)",
                ran.seconds
            ),
            ran.code == Some(0) && end["ended_by_itself"] == true && end["exit_code"] == 0 && again == first,
            &(ran.code, &end, again.1, &again.2, differ(&first.0, &again.0), last_lines(&ran.log)),
        );
        // (1.7.17's installer doesn't know the new shortcut: it names the same program, so it starts 1.7.17)
        self.check(
            "over and back: the Start menu shortcut with the new name, which 1.7.17's installer leaves there, starts 1.7.17",
            self.shortcut_keeps_its_form(&TEST_BUILD),
            &self.shortcut(&TEST_BUILD),
        );
        let (code, said) = self.python_check(&[])?;
        self.lines("over and back: ", &said);
        self.check("over and back: 1.7.17 read everything that the new app wrote", code == Some(0), &(code, &said));
        let kept = self.data();
        let wrong = self.old_app_starts()?;
        self.check("over and back: 1.7.17 starts on it, shows its window and closes", wrong.is_empty(), &wrong);
        let now = self.data();
        let bad: Vec<&String> = now.iter().map(|(to, _)| to).filter(|to| !kept.iter().any(|(k, _)| k == *to)).collect();
        self.check("over and back: that start sets none of the files aside as damaged", bad.is_empty(), &bad);

        self.alone()?;
        let ran = self.uninstall(&[])?;
        let config = std::fs::read(self.apo_config()).unwrap_or_default();
        let config = String::from_utf8_lossy(&config).into_owned();
        let shortcut = [TEST_BUILD, OLD_TEST_BUILD].iter().any(|n| self.shortcut(n).exists());
        let state = (self.program.exists(), shortcut, windows_entry().is_some());
        self.check(
            "over and back: uninstalled, nothing is left behind: not the program's folder, its shortcut or its entry in \
             Installed apps, and Equalizer APO's config.txt has your own lines on again",
            ran.code == Some(0)
                && state == (false, false, false)
                && config.contains("\r\nPreamp: -6 dB\r\n")
                && !config.contains("Timbre")
                && !config.contains("AutoEQ Studio"),
            &(ran.code, state, &config, last_lines(&ran.log)),
        );
        let web = crate::installer::files_under(&self.local().join("WebView2")).unwrap_or_default();
        let bytes: u64 = web.iter().filter_map(|(_, p)| Some(std::fs::metadata(p).ok()?.len())).sum();
        println!(
            "     (1.7.17's uninstaller doesn't know the new app's web view: its folder in AppData stays, {:.0} MB)",
            bytes as f64 / f64::from(1 << 20)
        );
        Ok(())
    }

    /// Another program's "ok" and "FAIL" lines, counted with the trial's own.
    fn lines(&mut self, what: &str, said: &str) {
        for line in said.lines() {
            if let Some(name) = line.strip_prefix("ok   ") {
                self.check(&format!("{what}{name}"), true, &());
            } else if let Some(name) = line.strip_prefix("FAIL ") {
                self.check(&format!("{what}{name}"), false, &());
            }
        }
    }
}

fn names_that_differ(a: &[(String, Vec<u8>)], b: &[(String, Vec<u8>)]) -> Vec<String> {
    differ(a, b).into_iter().map(|(to, _)| to.clone()).collect()
}

fn differ<'a, T: PartialEq>(a: &'a [(String, T)], b: &'a [(String, T)]) -> Vec<&'a (String, T)> {
    a.iter().filter(|x| !b.contains(x)).chain(b.iter().filter(|x| !a.contains(x))).collect()
}

/// 1.7.17's code, for a trial that needs it: why it can't be made here ("" when it can).
pub(super) fn missing(root: &Path) -> String {
    if python(root).is_none() {
        return "1.7.17's Python (.venv) isn't on this PC".to_owned();
    }
    missing_tag(root, "git")
}

/// The first of the two git tags that isn't here, in words ("" when both are).
fn missing_tag(root: &Path, git: &str) -> String {
    for tag in ["python-final", "python-tools"] {
        let mut run = Command::new(git);
        run.args(["rev-parse", "--verify", "--quiet", &format!("{tag}^{{commit}}")]).current_dir(root);
        run.stdout(Stdio::null()).stderr(Stdio::null());
        match procs::start(&mut run).and_then(|mut s| s.child.wait()) {
            Ok(s) if s.success() => {}
            Ok(_) => return format!("1.7.17's code (the git tag {tag}) isn't here"),
            Err(e) => return format!("git couldn't be started ({e})"),
        }
    }
    String::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_tag_and_a_missing_git_are_told_apart() {
        let mut c = testkit::checks();
        let folder = testkit::session().folder("no tags");
        let init = Command::new("git").args(["init", "--quiet"]).current_dir(&folder).status();
        let (tag, git) = (missing_tag(&folder, "git"), missing_tag(&folder, "no-such-git"));
        c.check(
            "installer: --try-back says which git tag is missing, or that git itself couldn't be started",
            init.is_ok_and(|s| s.success())
                && tag == "1.7.17's code (the git tag python-final) isn't here"
                && git.starts_with("git couldn't be started"),
            &(&tag, &git),
        );
    }

    #[test]
    fn a_setup_is_started_only_with_the_test_build_s_id() {
        let mut c = testkit::checks();
        let line = |guid: &str| format!("[Setup]\r\nAppId={{{{{guid}}}\r\nAppName=x\r\n");
        let test = line(TEST_BUILD.guid);
        let both = format!("{test}; {}\r\n", RELEASED.guid);
        let said =
            [&test, &line(RELEASED.guid), &both, &String::new(), &test.repeat(2)].map(|t| is_the_test_build_s(t));
        c.check(
            "installer: --try-back starts a Setup only when its script has the test build's app id, and never the real one",
            said == [true, false, false, false, false],
            &said,
        );
    }
}
