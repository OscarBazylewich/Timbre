//! Your files' folder (app\userfiles.py): your targets, measurements and saved EQs moved into it from where older
//! copies kept them, or to another folder you choose in Settings › Your files; and why a folder can't hold them.
//!
//! Older copies kept them in the program's folder (inputs\target, inputs\measurement, output\), and the first
//! installer in Documents\AutoEQ Studio with those names. A move never replaces a file: a different one with the same
//! name already there is kept beside it as "name (2)" ("(3)" …); the same bytes aren't kept twice; a file reached by
//! two paths (a junction, a subst or mapped drive) is never removed. The old record of where each file came from
//! (inputs\sources.json then; data\eq\sources.json now) is merged, ours first. Emptied old folders are removed.

use std::io;
use std::path::{Path, PathBuf};

use base::files;
use base::places::{MEASUREMENTS_NAME, Places, SAVED_EQS_NAME, TARGETS_NAME};
use base::pyjson::Value;
use base::words;
use serde::Serialize;
use switcher::py::Call;
use ts_rs::TS;

use crate::py::{remove_if_empty, same_contents, same_file, splitext, strerror, walk, worded};

/// (a folder of yours or an older copy's, the folder its files move to).
pub type Pair = (PathBuf, PathBuf);

/// What a move did: the files moved, how many of them were kept beside a different file of the same name, and the
/// highest copy number one of those got (2 for "(2)", 0 when none): the message after it needs both.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, TS)]
pub struct Moved {
    pub moved: usize,
    pub renamed: usize,
    pub highest: usize,
}

impl std::ops::AddAssign for Moved {
    fn add_assign(&mut self, other: Moved) {
        self.moved += other.moved;
        self.renamed += other.renamed;
        self.highest = self.highest.max(other.highest);
    }
}

/// Each kind of your files' folder in `root`: Targets, Measurements, Saved EQs.
pub fn kind_folders(root: &Path) -> [PathBuf; 3] {
    [root.join(TARGETS_NAME), root.join(MEASUREMENTS_NAME), root.join(SAVED_EQS_NAME)]
}

/// Where older copies kept them below `base`, in the same order.
fn old_layout(base: &Path) -> [PathBuf; 3] {
    [base.join("inputs").join("target"), base.join("inputs").join("measurement"), base.join("output")]
}

fn has_files(folder: &Path) -> bool {
    walk(folder).iter().any(|(_, names)| !names.is_empty())
}

/// os.path.normcase(os.path.abspath(a)) == the same of b: one path in any capitals, with or without a "\" at its end
/// (base's `inside` makes each whole as abspath does; std::path::absolute keeps that "\", so "X\" and "X" were two
/// older places, and each file was offered and moved twice).
fn same_path(a: &Path, b: &Path) -> bool {
    files::inside(a, b) && files::inside(b, a)
}

/// One folder, also when reached by two paths (a mapped or subst drive, a junction).
pub fn same_folder(a: &Path, b: &Path) -> bool {
    same_path(a, b) || same_file(a, b).unwrap_or(false)
}

/// [(old folder, its new folder)] that still hold files, and the old records of where they came from, below `bases`
/// (where older copies kept your files: the program's folder, Documents\AutoEQ Studio and your files' folder now).
/// Nothing for a test copy (it has its own folders) unless bases are given.
pub fn old_places(places: &Places, bases: Option<&[PathBuf]>) -> (Vec<Pair>, Vec<PathBuf>) {
    let usual;
    let bases = match bases {
        Some(b) => b,
        None if places.stand_in_folders() => return (Vec::new(), Vec::new()),
        None => {
            usual = [places.program.clone(), places.default_files.clone(), places.root.clone()];
            &usual[..]
        }
    };
    let (mut pairs, mut sources, mut seen) = (Vec::new(), Vec::new(), Vec::<&Path>::new());
    for base in bases {
        if seen.iter().any(|s| same_path(s, base)) {
            continue;
        }
        seen.push(base);
        for (old, new) in old_layout(base).into_iter().zip(kind_folders(&places.root)) {
            if old.is_dir() && has_files(&old) && !same_folder(&old, &new) {
                pairs.push((old, new));
            }
        }
        let record = base.join("inputs").join("sources.json");
        if record.is_file() {
            sources.push(record);
        }
    }
    (pairs, sources)
}

/// [(your folder now, the same kind's folder in new_root)] that hold files: what a change of folder moves.
pub fn change_pairs(root: &Path, new_root: &Path) -> Vec<Pair> {
    kind_folders(root)
        .into_iter()
        .zip(kind_folders(new_root))
        .filter(|(old, new)| old.is_dir() && has_files(old) && !same_folder(old, new))
        .collect()
}

/// How many files the pairs' old folders hold.
pub fn count_files(pairs: &[Pair]) -> usize {
    pairs.iter().map(|(old, _)| walk(old).iter().map(|(_, names)| names.len()).sum::<usize>()).sum()
}

/// The folders the offer at Make an EQ's first opening names: each old folder (its inputs folder for inputs\target
/// and inputs\measurement), A to Z; or the folders of the old records when only those are left.
pub fn offered_places(pairs: &[Pair], sources: &[PathBuf]) -> Vec<String> {
    let shown = |p: &Path| p.to_string_lossy().into_owned();
    let mut out: Vec<String> = pairs
        .iter()
        .map(|(old, _)| match old.parent() {
            Some(parent) if parent.file_name().is_some_and(|n| words::lower(&n.to_string_lossy()) == "inputs") => {
                shown(parent)
            }
            _ => shown(old),
        })
        .collect();
    out.sort();
    out.dedup();
    if out.is_empty() {
        out = sources.iter().map(|s| shown(s.parent().unwrap_or(s))).collect();
    }
    out
}

/// (path, 0), or ("name (2).ext", 2), ("name (3).ext", 3) … when that's taken.
pub fn unused_path(path: &Path) -> (PathBuf, usize) {
    let text = path.to_string_lossy();
    let (stem, ext) = splitext(&text);
    let (mut path, mut given, mut n) = (path.to_path_buf(), 0, 2);
    while path.exists() {
        path = PathBuf::from(format!("{stem} ({n}){ext}"));
        given = n;
        n += 1;
    }
    (path, given)
}

/// Every file in `old` moved into `new`, its subfolders kept. The old folders go when they're empty.
pub fn move_tree(old: &Path, new: &Path) -> io::Result<Moved> {
    let mut done = Moved::default();
    for (_folder, names) in walk(old) {
        for src in names {
            let mut dest = new.join(src.strip_prefix(old).unwrap_or(&src));
            if dest.exists() {
                // (the same file by another path: nothing to move, never removed)
                if same_file(&src, &dest)? {
                    continue;
                }
                if same_contents(&src, &dest)? {
                    files::remove_file(&src).map_err(worded(Call::Windows, &src))?;
                    continue;
                }
                let (unused, copy) = unused_path(&dest);
                dest = unused;
                done.renamed += 1;
                done.highest = done.highest.max(copy);
            }
            if let Some(folder) = dest.parent() {
                files::make_folder(folder).map_err(worded(Call::Windows, folder))?;
            }
            // (a rename, or a copy whole and then the source removed)
            files::move_file(&src, &dest).map_err(worded(Call::Windows, &src))?;
            done.moved += 1;
        }
    }
    let mut folders: Vec<PathBuf> = walk(old).into_iter().map(|(folder, _)| folder).collect();
    // (deepest first: a folder emptied goes before the folder that holds it)
    folders.sort_by_key(|f| std::cmp::Reverse(f.to_string_lossy().chars().count()));
    for f in folders {
        remove_if_empty(&f);
    }
    Ok(done)
}

/// An old record of where your files came from, added to ours (`ours`: data\eq\sources.json) for the files ours has no
/// record of, then removed with its inputs folder when that is left empty. Ours is written when something is added or
/// when there is none yet (an indent of 1, as 1.7.17); when it can't be written, the old record stays for the next try
/// (1.7.17 removed it anyway).
pub fn merge_sources(old: &Path, ours: &Path) -> io::Result<()> {
    let read = |p: &Path| files::read_json(p).unwrap_or_else(|| Value::Dict(Default::default()));
    if let (Value::Dict(theirs), Value::Dict(mut merged)) = (read(old), read(ours)) {
        let new: Vec<(String, Value)> = theirs.into_iter().filter(|(k, _)| !merged.contains_key(k)).collect();
        if !new.is_empty() || !ours.exists() {
            if let Some(folder) = ours.parent() {
                files::make_folder(folder).map_err(worded(Call::Windows, folder))?;
            }
            merged.extend(new);
            files::write_json(ours, &Value::Dict(merged), Some(1)).map_err(worded(Call::Windows, ours))?;
        }
    }
    files::remove_file(old).map_err(worded(Call::Windows, old))?;
    if let Some(folder) = old.parent() {
        remove_if_empty(folder);
    }
    Ok(())
}

/// The files moved (old_places' or change_pairs'), then the old records merged into `ours`, then an emptied inputs
/// folder of the old layout removed.
pub fn move_all(pairs: &[Pair], sources: &[PathBuf], ours: &Path) -> io::Result<Moved> {
    let mut done = Moved::default();
    for (old, new) in pairs {
        done += move_tree(old, new)?;
    }
    for record in sources {
        merge_sources(record, ours)?;
    }
    for (old, _) in pairs {
        if let Some(parent) = old.parent()
            && parent.file_name().is_some_and(|n| words::lower(&n.to_string_lossy()) == "inputs")
        {
            remove_if_empty(parent);
        }
    }
    Ok(done)
}

/// The refusal of a folder inside the program's folder.
pub const INSIDE_PROGRAM: &str = "That folder is inside the AutoEQ Studio installation directory, where updates or \
                                  reinstalls can delete your files. Choose a different folder.";

/// Why a folder can't hold your files (None: it can): not in the program's folder (an update or a new copy would lose
/// them), not inside one of your files' own folders, and one this Windows user can write in (a probe file made and
/// removed; the folder made when it isn't there).
pub fn problem_with(places: &Places, folder: &Path) -> Option<String> {
    let folder = std::path::absolute(folder).unwrap_or_else(|_| folder.to_path_buf());
    if files::inside(&folder, &places.program) {
        return Some(INSIDE_PROGRAM.to_owned());
    }
    for k in kind_folders(&places.root) {
        if files::inside(&folder, &k) {
            let name = k.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            return Some(format!(
                "That folder is inside your {name} folder. Choose the folder containing {name}, or a different folder."
            ));
        }
    }
    let cant = |why: String| Some(format!("Can't save files to that folder: {why}"));
    if let Err(e) = files::make_folder(&folder) {
        return cant(strerror(&e, Call::Windows));
    }
    let probe = folder.join(format!(".autoeq-studio-probe-{}", std::process::id()));
    match files::open_exclusive(&probe) {
        Ok(handle) => drop(handle),
        Err(e) => return cant(strerror(&e, Call::Open)),
    }
    match files::remove_file(&probe) {
        Ok(()) => None,
        Err(e) => cant(strerror(&e, Call::Windows)),
    }
}
