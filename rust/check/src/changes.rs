//! What changed, from git: everything since this branch left a reference (its merge base with HEAD), committed or not,
//! and the new files git doesn't ignore.

use std::collections::BTreeSet;
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};

use crate::procs::CREATE_NO_WINDOW;

/// The changed files (from the project's folder, with "/"), and those of them that are gone.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Changes {
    pub files: Vec<String>,
    pub deleted: BTreeSet<String>,
}

impl Changes {
    /// Changes named by hand (the chooser's tests); a file that isn't under `root` counts as deleted.
    pub fn of(root: &Path, files: &[&str]) -> Changes {
        let files: Vec<String> = files.iter().map(|f| f.replace('\\', "/")).collect();
        let deleted = files.iter().filter(|f| !root.join(f).exists()).cloned().collect();
        Changes { files, deleted }
    }
}

fn git(root: &Path, args: &[&str]) -> Result<String, String> {
    let out = Command::new("git")
        .args(args)
        .current_dir(root)
        .stdin(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("git couldn't be run ({e})"))?;
    if !out.status.success() {
        let said = String::from_utf8_lossy(&out.stderr);
        let last = said.lines().map(str::trim).rfind(|l| !l.is_empty()).unwrap_or("").to_owned();
        return Err(format!("git {} failed: {last}", args.join(" ")));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Everything changed since this branch left `reference` (e.g. "main"): committed, staged or not, and new files git
/// doesn't ignore.
pub fn since(root: &Path, reference: &str) -> Result<Changes, String> {
    let base = git(root, &["merge-base", reference, "HEAD"])?.trim().to_owned();
    let mut names: Vec<String> = Vec::new();
    for listed in [
        git(root, &["diff", "--name-only", "--no-renames", "--relative", "-z", &base])?,
        git(root, &["ls-files", "--others", "--exclude-standard", "-z"])?,
    ] {
        for name in listed.split('\0').filter(|n| !n.is_empty()) {
            let name = name.replace('\\', "/");
            if !names.contains(&name) {
                names.push(name);
            }
        }
    }
    let deleted = names.iter().filter(|n| !root.join(n.as_str()).exists()).cloned().collect();
    Ok(Changes { files: names, deleted })
}
