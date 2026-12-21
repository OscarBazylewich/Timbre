//! This PC's rows (library.py's _group, guess_kind and _sort): a device's channel and seating files in one folder as
//! one group, each a target or a measurement, with an id that stays the same through every search.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use base::{files, ntpath, words};
use serde::Serialize;
use sha1::{Digest, Sha1};
use store::Kind;
use store::inputs;

use crate::py::{channel_device, is_targets_folder};
use crate::sniff::Sniff;

/// The app's own two folders: a file there is a target or a measurement by its folder, and its row is "in the app".
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppFolders {
    pub targets: PathBuf,
    pub measurements: PathBuf,
}

impl AppFolders {
    fn holds(&self, folder: &str) -> bool {
        [&self.targets, &self.measurements].iter().any(|d| files::inside(Path::new(folder), d))
    }
}

/// A row of This PC: one file, or a device's channel and seating files of one folder.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Group {
    /// sha1 of the folder, name and kind (the first 12 hex digits): the same through every search.
    pub id: String,
    /// The device's name ("GATe Wide"), or a lone file's whole stem ("GATe Wide L1").
    pub name: String,
    /// The folder as the walk spelled it.
    pub folder: String,
    pub kind: Kind,
    /// Its files' whole paths, sorted.
    pub files: Vec<String>,
    /// The most rows any of its files has.
    pub points: u64,
    /// In the app's Targets or Measurements (or a folder inside them).
    pub in_app: bool,
}

/// Target or measurement (library.guess_kind): by the app's folder it is in; else a target when its name says so
/// (store's TARGET_RE) or one of the three folders above it is named "Target" or "Targets"; else a measurement.
pub fn guess_kind(path: &str, app: &AppFolders) -> Kind {
    let norm = ntpath::normpath(path);
    let parts: Vec<&str> = norm.split('\\').collect();
    let name = ntpath::splitext(parts.last().copied().unwrap_or("")).0;
    let here = words::normcase(&ntpath::dirname(path));
    if here == words::normcase(&app.targets.to_string_lossy()) {
        return Kind::Target;
    }
    if here == words::normcase(&app.measurements.to_string_lossy()) {
        return Kind::Measurement;
    }
    let above = &parts[parts.len().saturating_sub(4)..parts.len().saturating_sub(1)];
    if inputs::guess_kind(name) == Kind::Target || above.iter().any(|p| is_targets_folder(p)) {
        return Kind::Target;
    }
    Kind::Measurement
}

/// The rows for these files (each with what its sniff found), A to Z by name then folder, each with its id.
pub fn group(found: &[(String, Sniff)], app: &AppFolders) -> Vec<Group> {
    let mut at: HashMap<(String, String, Kind), usize> = HashMap::new();
    let mut groups: Vec<Group> = Vec::new();
    for (path, info) in found {
        let (folder, fname) = ntpath::split(path);
        let stem = ntpath::splitext(fname).0;
        let base = match channel_device(stem).map(words::strip) {
            Some(b) if !b.is_empty() => b,
            _ => stem,
        };
        let kind = guess_kind(path, app);
        let key = (words::normcase(&folder), words::lower(base), kind);
        let i = *at.entry(key).or_insert_with(|| {
            groups.push(Group {
                id: String::new(),
                name: base.to_owned(),
                folder: folder.clone(),
                kind,
                files: Vec::new(),
                points: 0,
                in_app: false,
            });
            groups.len() - 1
        });
        let g = &mut groups[i];
        g.files.push(path.clone());
        g.points = g.points.max(info.points);
    }
    for g in &mut groups {
        // (a lone "Name L" stays under its full name)
        if let [one] = g.files.as_slice() {
            g.name = ntpath::splitext(ntpath::basename(one)).0.to_owned();
        }
        g.files.sort();
        g.in_app = app.holds(&g.folder);
    }
    sort(&mut groups);
    for g in &mut groups {
        // (by folder and name: a place in the list changed with every search, and an old id got another group)
        let text = format!("{}|{}|{}", words::normcase(&g.folder), g.name, g.kind.name());
        g.id = Sha1::digest(text.as_bytes()).iter().take(6).map(|b| format!("{b:02x}")).collect();
    }
    groups
}

/// Rows A to Z by name, then by folder, in any case (two alike keep their order).
pub fn sort(items: &mut [Group]) {
    items.sort_by_cached_key(|g| (words::lower(&g.name), words::lower(&g.folder)));
}
