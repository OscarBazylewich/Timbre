//! A new copy, or a new folder for your files (paths.first_start, at Make an EQ's first opening): the sample IEM and
//! target in Measurements and Targets when you have neither, so a first Run works at once, the samples' record of
//! where they came from, and the database lists when there are none, so searching works at once. Only what isn't
//! there: nothing of yours is replaced.
//!
//! Whole or not at all: each folder is copied beside its place as "<folder>.part", both before either is renamed. A
//! first start cut off mid-copy left half the samples, and the folder was never filled again; a ".part" folder left
//! while one of the two is in place already is a whole copy whose rename the cut stopped: it is renamed now.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use base::files::{self, RETRIES};
use base::places::{MEASUREMENTS_NAME, Places, TARGETS_NAME};

/// What the first start copies from, and where to.
#[derive(Clone, Debug, PartialEq)]
pub struct Seed {
    /// The program's first-start folder (the installer's): Targets\, Measurements\, sources.json, cache\.
    pub seed: PathBuf,
    pub targets: PathBuf,
    pub measurements: PathBuf,
    pub sources: PathBuf,
    pub cache: PathBuf,
}

impl Seed {
    pub fn of(places: &Places) -> Seed {
        Seed {
            seed: places.seed.clone(),
            targets: places.targets.clone(),
            measurements: places.measurements.clone(),
            sources: places.sources.clone(),
            cache: places.cache.clone(),
        }
    }
}

/// "<folder>.part".
fn part_of(folder: &Path) -> PathBuf {
    let mut part = folder.as_os_str().to_owned();
    part.push(".part");
    PathBuf::from(part)
}

/// A folder copied with everything in it, each file whole.
fn copy_tree(src: &Path, dst: &Path) -> io::Result<()> {
    files::make_folder(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let (from, to) = (entry.path(), dst.join(entry.file_name()));
        if from.is_dir() {
            copy_tree(&from, &to)?;
        } else {
            files::copy_atomic(&from, &to, RETRIES)?;
        }
    }
    Ok(())
}

/// The first start's copies, from the places worked out at start.
pub fn first_start(places: &Places) -> io::Result<()> {
    first_start_from(&Seed::of(places))
}

/// The first start's copies from `s.seed` (nothing when there is no seed: a copy run from its own folder).
pub fn first_start_from(s: &Seed) -> io::Result<()> {
    if !s.seed.is_dir() {
        return Ok(());
    }
    let fresh = !s.targets.exists() && !s.measurements.exists();
    let todo: Vec<(PathBuf, &Path, PathBuf)> =
        [(TARGETS_NAME, s.targets.as_path()), (MEASUREMENTS_NAME, &s.measurements)]
            .into_iter()
            .map(|(name, dest)| (s.seed.join(name), dest, part_of(dest)))
            .filter(|(src, dest, part)| src.is_dir() && !dest.exists() && (fresh || part.is_dir()))
            .collect();
    for (src, _dest, part) in &todo {
        if part.is_dir() && !fresh {
            continue; // (whole already: copied before the cut, only its rename was left)
        }
        if part.exists() {
            // (an earlier start's own copy, cut off)
            let _ = files::remove_tree(part);
        }
        copy_tree(src, part)?;
    }
    for (_src, dest, part) in &todo {
        files::replace(part, dest)?;
    }
    let seed_sources = s.seed.join("sources.json");
    if seed_sources.is_file() && !s.sources.exists() {
        if let Some(folder) = s.sources.parent() {
            files::make_folder(folder)?;
        }
        files::copy_atomic(&seed_sources, &s.sources, RETRIES)?;
    }
    let lists = s.seed.join("cache");
    for entry in fs::read_dir(&lists).into_iter().flatten().flatten() {
        let (from, to) = (entry.path(), s.cache.join(entry.file_name()));
        if from.is_file() && !to.exists() {
            files::make_folder(&s.cache)?;
            files::copy_atomic(&from, &to, RETRIES)?;
        }
    }
    Ok(())
}
