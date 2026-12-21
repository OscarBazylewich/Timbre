//! The windows' rule that no code may break: nothing calls Tauri's set_focus (spikes\S6-modal's rule 7; S1, finding
//! 6). When Windows won't bring a window forward, tao's set_focus presses Alt with SendInput (tao 0.38.0 window.rs,
//! force_window_active), and an Alt reaching another program can open its menu bar. The app brings its windows
//! forward with SetActiveWindow on the window thread (windows.rs).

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
