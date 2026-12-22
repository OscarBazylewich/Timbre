//! The rules that no code of the app may break, read from its files:
//! - nothing calls Tauri's set_focus (spikes\S6-modal's rule 7; S1, finding 6). When Windows won't bring a window
//!   forward, tao's set_focus presses Alt with SendInput (tao 0.38.0 window.rs, force_window_active), and an Alt
//!   reaching another program can open its menu bar. The app brings its windows forward with SetActiveWindow on the
//!   window thread (windows.rs);
//! - every command works off the windows' thread, so the windows never stand still meanwhile (commands\mod.rs).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use testkit::checks;

/// The files under `dir` with these extensions (build output and packages left out).
fn files_under(dir: &Path, exts: &[&str], out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if path.is_dir() {
            if !matches!(name.as_str(), "target" | "node_modules" | "dist" | "fixtures") {
                files_under(&path, exts, out);
            }
        } else if path.extension().is_some_and(|e| exts.contains(&e.to_string_lossy().as_ref())) {
            out.push(path);
        }
    }
}

/// (line, words) of each call of set_focus in a text: Rust's `.set_focus(`, the page's `setFocus(` (Tauri's window
/// API), not in a comment.
fn set_focus_calls(text: &str) -> Vec<(usize, String)> {
    text.lines()
        .enumerate()
        .filter(|(_, l)| {
            let code = l.split("//").next().unwrap_or("");
            code.contains(".set_focus(") || code.contains("setFocus(")
        })
        .map(|(n, l)| (n + 1, l.trim().to_owned()))
        .collect()
}

/// The commands about the windows themselves: each only asks or tells Windows something, at once, on Tauri's own
/// threads (async), so they have no thread that may wait.
const AT_ONCE: [&str; 9] = [
    "app_idle_ms",
    "help_hover",
    "win_args",
    "win_bars",
    "win_caption",
    "win_close",
    "win_max_rect",
    "win_ready",
    "win_tell",
];

/// Each command of a file of commands: its name and how its work runs ("apart" on a thread that may wait, "at once",
/// or "on the windows' thread": without async, Tauri runs it there).
fn commands_in(text: &str) -> Vec<(String, &'static str)> {
    text.split("#[tauri::command]")
        .skip(1)
        .filter_map(|after| {
            let (head, rest) = after.split_once("fn ")?;
            let name = rest.split(['(', '<']).next()?.to_owned();
            // (a function's end: its brace at the start of a line)
            let body = rest.split("\n}").next()?;
            let quoted = format!("\"{name}\"");
            let apart = ["studio(&app, ", "on_studio(app, ", "on_studio(app.clone(), ", "apart("]
                .iter()
                .any(|way| body.contains(&format!("{way}{quoted}")));
            let how = match (head.contains("async"), apart) {
                (false, _) => "on the windows' thread",
                (true, true) => "apart",
                (true, false) => "at once",
            };
            Some((name, how))
        })
        .collect()
}

#[test]
fn every_command_works_off_the_windows_thread() {
    let mut c = checks();
    let folder = testkit::project().join("rust").join("app").join("src").join("commands");
    let mut files = Vec::new();
    files_under(&folder, &["rs"], &mut files);
    // (test.rs: the test build's own commands, not in a release)
    files.retain(|f| f.file_name().is_some_and(|n| n != "test.rs"));
    let read = |f: &PathBuf| std::fs::read_to_string(f).unwrap_or_default();
    let found: BTreeMap<String, &str> = files.iter().flat_map(|f| commands_in(&read(f))).collect();
    let listed: Vec<String> = read(&folder.join("mod.rs"))
        .split("generate_handler![")
        .nth(1)
        .unwrap_or_default()
        .split("#[cfg(debug_assertions)]")
        .next()
        .unwrap_or_default()
        .split(',')
        .filter_map(|l| l.trim().split_once("::").map(|(_, name)| name.to_owned()))
        .collect();
    let wrong: Vec<(&String, Option<&&str>)> = listed
        .iter()
        .map(|name| (name, found.get(name)))
        .filter(|(name, how)| *how != Some(if AT_ONCE.contains(&name.as_str()) { &"at once" } else { &"apart" }))
        .collect();
    c.check(
        "commands: every command of the page works off the windows' thread, on one that may wait (Make an EQ's start \
         and its curves too); only those that ask or tell Windows something at once have none",
        wrong.is_empty() && listed.len() == found.len() && listed.len() > 100,
        &(wrong, listed.len(), found.len()),
    );
    // (the ways themselves: `studio` goes through `apart`, and the tracer's and the wait's `on_studio` are their own)
    let ways: Vec<(&str, bool)> =
        [("mod.rs", "fn apart<"), ("tracer.rs", "fn on_studio<"), ("wait.rs", "fn on_studio<")]
            .into_iter()
            .map(|(file, way)| {
                let text = read(&folder.join(file));
                let body = text.split(way).nth(1).and_then(|t| t.split("\n}").next()).unwrap_or_default().to_owned();
                (file, body.contains("tauri::async_runtime::spawn_blocking(move || guarded(name, "))
            })
            .collect();
    let mod_rs = read(&folder.join("mod.rs"));
    let studio = mod_rs.split("pub async fn studio(").nth(1).and_then(|t| t.split("\n}").next()).unwrap_or_default();
    c.check(
        "commands: the ways that commands go start their work on Tauri's threads for work that blocks",
        ways.iter().all(|(_, ok)| *ok) && studio.contains("apart(name, move || {"),
        &(ways, studio.len()),
    );
    let planted = "#[tauri::command]\npub fn a(app: AppHandle) {\n    studio(&app, \"a\", args)\n}\n\
                   #[tauri::command]\npub async fn b(app: AppHandle) {\n    s.eq_state()\n}\n\
                   #[tauri::command]\npub async fn c(app: AppHandle) {\n    studio(&app, \"c\", args).await\n}\n";
    c.check(
        "commands: the check of the commands' threads tells the three kinds apart",
        commands_in(planted).iter().map(|(_, how)| *how).eq(["on the windows' thread", "at once", "apart"]),
        &commands_in(planted),
    );
}

#[test]
fn no_code_calls_tauri_s_set_focus() {
    let mut c = checks();
    let project = testkit::project();
    let mut files = Vec::new();
    files_under(&project.join("rust"), &["rs"], &mut files);
    files.retain(|f| f.components().any(|p| p.as_os_str() == "src") || f.starts_with(project.join("rust").join("app")));
    files_under(&project.join("web").join("src"), &["ts", "svelte", "js"], &mut files);
    let me = Path::new(file!()).file_name().map(|n| n.to_owned());
    let found: Vec<String> = files
        .iter()
        .filter(|f| f.file_name().map(|n| n.to_owned()) != me)
        .flat_map(|f| {
            let text = std::fs::read_to_string(f).unwrap_or_default();
            set_focus_calls(&text).into_iter().map(move |(n, l)| format!("{}:{n}: {l}", f.display()))
        })
        .collect();
    c.check(
        "windows: no code calls Tauri's set_focus (it can press Alt in another program)",
        found.is_empty() && files.len() > 50,
        &found,
    );
    let planted = "w.set_focus()?;\n// w.set_focus() in a comment\nawait win.setFocus();\nlet ok = focused;";
    c.check(
        "windows: the set_focus check finds Rust's and the page's calls, not a comment",
        set_focus_calls(planted).iter().map(|(n, _)| *n).collect::<Vec<_>>() == [1, 3],
        &set_focus_calls(planted),
    );
}
