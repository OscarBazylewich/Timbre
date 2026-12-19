//! The project being checked: its crates (from cargo metadata: each crate's folder, the crates it uses, the files
//! outside it that its tests read) and its page (web\package.json's scripts).

use std::collections::{BTreeMap, BTreeSet};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde_json::Value;

use crate::procs::CREATE_NO_WINDOW;

/// A crate of the workspace.
#[derive(Clone, Debug, PartialEq)]
pub struct Crate {
    pub name: String,
    pub dir: PathBuf,
    /// Its folder from the project's folder, with "/" ("rust/base").
    pub rel: String,
    /// The workspace's crates it uses (as a dependency of any kind: normal, for its tests, for its build).
    pub uses: BTreeSet<String>,
    /// Files outside its folder that its tests read, as globs from the project's folder ([package.metadata.check]
    /// covers = […] in its Cargo.toml): a change to one of them chooses its tests.
    pub covers: Vec<String>,
    /// It has a library (only a library's doc examples are tested).
    pub lib: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Workspace {
    pub crates: Vec<Crate>,
}

/// `path` from `root`, with "/" (None when it isn't inside root). Windows' paths: case doesn't matter.
pub fn relative(path: &Path, root: &Path) -> Option<String> {
    let clean = |p: &Path| {
        let t = p.to_string_lossy().replace('\\', "/");
        t.strip_prefix("//?/").map(str::to_owned).unwrap_or(t).trim_end_matches('/').to_owned()
    };
    let (p, r) = (clean(path), clean(root));
    let head = p.get(..r.len())?;
    let rest = p.get(r.len()..)?;
    if !head.eq_ignore_ascii_case(&r) {
        return None;
    }
    if rest.is_empty() {
        return Some(String::new());
    }
    rest.strip_prefix('/').map(str::to_owned)
}

impl Workspace {
    /// The workspace of the project at `root` (its rust folder), from cargo metadata.
    pub fn read(root: &Path) -> Result<Workspace, String> {
        let out = Command::new("cargo")
            .args(["metadata", "--format-version", "1", "--no-deps"])
            .current_dir(root.join("rust"))
            .env_remove("RUSTC_BOOTSTRAP")
            .stdin(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|e| format!("cargo couldn't be run ({e}): install Rust from https://rustup.rs"))?;
        if !out.status.success() {
            let said = String::from_utf8_lossy(&out.stderr);
            let error: Vec<&str> = said.lines().map(str::trim).filter(|l| !l.is_empty()).take(3).collect();
            return Err(format!("cargo metadata failed: {}", error.join(" ")));
        }
        let json: Value = serde_json::from_slice(&out.stdout).map_err(|e| format!("cargo metadata's answer: {e}"))?;
        Ok(Workspace::from_metadata(&json, root))
    }

    /// The workspace from cargo metadata's answer.
    pub fn from_metadata(json: &Value, root: &Path) -> Workspace {
        let empty = Vec::new();
        let packages = json.get("packages").and_then(Value::as_array).unwrap_or(&empty);
        let dir_of = |p: &Value| {
            p.get("manifest_path").and_then(Value::as_str).and_then(|m| Path::new(m).parent()).map(Path::to_path_buf)
        };
        let names_by_dir: BTreeMap<String, String> = packages
            .iter()
            .filter_map(|p| {
                let dir = dir_of(p)?;
                Some((dir.to_string_lossy().to_lowercase(), p.get("name")?.as_str()?.to_owned()))
            })
            .collect();
        let mut crates = Vec::new();
        for p in packages {
            let (Some(name), Some(dir)) = (p.get("name").and_then(Value::as_str), dir_of(p)) else { continue };
            let uses = p
                .get("dependencies")
                .and_then(Value::as_array)
                .unwrap_or(&empty)
                .iter()
                .filter_map(|d| d.get("path").and_then(Value::as_str))
                .filter_map(|path| names_by_dir.get(&path.to_lowercase()).cloned())
                .collect();
            let covers = p
                .pointer("/metadata/check/covers")
                .and_then(Value::as_array)
                .unwrap_or(&empty)
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect();
            let lib = p.get("targets").and_then(Value::as_array).is_some_and(|targets| {
                targets.iter().any(|t| {
                    t.get("kind").and_then(Value::as_array).is_some_and(|k| k.iter().any(|k| k.as_str() == Some("lib")))
                })
            });
            let rel = relative(&dir, root).unwrap_or_else(|| dir.to_string_lossy().replace('\\', "/"));
            crates.push(Crate { name: name.to_owned(), dir, rel, uses, covers, lib });
        }
        crates.sort_by(|a, b| a.name.cmp(&b.name));
        Workspace { crates }
    }

    pub fn names(&self) -> Vec<String> {
        self.crates.iter().map(|c| c.name.clone()).collect()
    }

    pub fn get(&self, name: &str) -> Option<&Crate> {
        self.crates.iter().find(|c| c.name == name)
    }

    /// The crate whose folder holds this file (from the project's folder, "/"), if any.
    pub fn crate_of(&self, file: &str) -> Option<&Crate> {
        let low = file.to_lowercase();
        self.crates.iter().find(|c| low.starts_with(&format!("{}/", c.rel.to_lowercase())))
    }

    /// Every crate that uses this one, directly or through others.
    pub fn users(&self, name: &str) -> BTreeSet<String> {
        let mut found = BTreeSet::new();
        let mut todo = vec![name.to_owned()];
        while let Some(n) = todo.pop() {
            for c in &self.crates {
                if c.uses.contains(&n) && c.name != name && found.insert(c.name.clone()) {
                    todo.push(c.name.clone());
                }
            }
        }
        found
    }
}

/// The page (web\): whether it is made, its scripts, whether its packages are installed.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Page {
    pub dir: PathBuf,
    /// web\package.json is there.
    pub made: bool,
    pub scripts: BTreeSet<String>,
    /// web\node_modules is there (npm ci ran).
    pub installed: bool,
    /// What was wrong with web\package.json, if it couldn't be read.
    pub problem: Option<String>,
}

impl Page {
    pub fn read(root: &Path) -> Page {
        let dir = root.join("web");
        let manifest = dir.join("package.json");
        let mut page = Page { installed: dir.join("node_modules").is_dir(), dir, ..Page::default() };
        let Ok(raw) = std::fs::read(&manifest) else { return page };
        page.made = true;
        match serde_json::from_slice::<Value>(&raw) {
            Ok(json) => {
                if let Some(scripts) = json.get("scripts").and_then(Value::as_object) {
                    page.scripts = scripts.keys().cloned().collect();
                }
            }
            Err(e) => page.problem = Some(format!("web\\package.json couldn't be read: {e}")),
        }
        page
    }
}
