//! A power cut in the middle of a save, for the tests of the files the app writes (tests\helpers\files.py's). Every
//! save of the app reaches base::files' one-step write, whose fault hook makes it fail just before its rename, as a
//! power cut before the data is on the disk. What is checked: the file is as it was before the save (or still not
//! there), and no temporary file is left beside it.

use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};

use base::files::fault;

/// `save` run while every save into `folder` fails just before its rename.
pub fn power_cut<T>(folder: &Path, save: impl FnOnce() -> T) -> T {
    let _cut = fault::cut(folder);
    save()
}

/// `run` while a move of a file out of `folder` finds its rename refused, as one across drives.
pub fn other_drive<T>(folder: &Path, run: impl FnOnce() -> T) -> T {
    let _across = fault::other_drive(folder);
    run()
}

/// {path: bytes} of every file under `folder`.
pub fn snapshot(folder: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut out = BTreeMap::new();
    let mut todo = vec![folder.to_path_buf()];
    while let Some(dir) = todo.pop() {
        for entry in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.is_dir() {
                todo.push(path);
            } else if let Ok(bytes) = std::fs::read(&path) {
                out.insert(path, bytes);
            }
        }
    }
    out
}

/// What a save during a power cut did: the error it gave, the files that differ from before, the temporary files
/// left (.tmp, .part, .restoring), and how many bytes each cut save's temporary file held when the cut came.
#[derive(Debug)]
pub struct Cut {
    pub error: Option<String>,
    pub changed: Vec<PathBuf>,
    pub left: Vec<PathBuf>,
    pub sizes: Vec<u64>,
}

/// `save` run during a power cut over `folder`, and what it left there.
pub fn saved_under_cut(folder: &Path, save: impl FnOnce() -> io::Result<()>) -> Cut {
    let before = snapshot(folder);
    let cut = fault::cut(folder);
    let error = save().err().map(|e| e.to_string());
    let sizes = cut.sizes();
    drop(cut);
    let after = snapshot(folder);
    let mut changed: Vec<PathBuf> = before
        .keys()
        .chain(after.keys())
        .filter(|p| before.get(*p) != after.get(*p))
        .cloned()
        .collect();
    changed.sort();
    changed.dedup();
    let left = after
        .keys()
        .filter(|p| {
            let name = p.to_string_lossy();
            name.ends_with(".tmp") || name.ends_with(".part") || name.ends_with(".restoring")
        })
        .cloned()
        .collect();
    Cut {
        error,
        changed,
        left,
        sizes,
    }
}
