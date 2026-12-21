//! Save a backup (backup.make): everything of yours in one .zip.
//!
//! In the backup, by the names backups have always had:
//!
//! ```text
//! data/settings.json             the devices, profiles, choices, hotkeys, Online / Offline
//! data/eq/settings.json, history.json, listen.json
//!                                Make an EQ's settings, History, EQs to compare
//! inputs/target/, inputs/measurement/, inputs/sources.json, output/
//!                                your targets and measurements (and where each came from), saved EQs
//! apo-profiles/                  the profiles' EQ files (Equalizer APO's "AutoEQ Studio\profiles" folder)
//! backup.json                    what it is: when it was made, how many files
//! ```
//!
//! Not in it: the downloads (fetched again when used), the database lists, the logs, an old version's trial file
//! (_trying.txt). The .zip is made whole in memory (deflated: base's one-step save takes a file's whole bytes), written as
//! "<file>.part", put on the disk, then renamed over the file: a power cut leaves the old backup or the new one.

use std::fs::{self, File};
use std::io::{self, Cursor, Write};
use std::path::{Path, PathBuf};

use base::clock::{Clock, Moment};
use base::files;
use base::pyjson::{self, Dict, Style, Value};
use base::words::replace_worded;
use serde::Serialize;
use switcher::apo::OLD_TRIAL_FILE;
use switcher::py::Call;
use ts_rs::TS;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, DateTime, ZipWriter};

use crate::py::{relative, walk, worded};
use crate::{DATA_FILES, Error, FORMAT, MANIFEST, PROFILES, SOURCES, Yours};

/// What a backup holds, as its manifest says it: when it was made ("YYYY-MM-DD HH:MM", local time), how many files,
/// how many of them are profiles' EQ files.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct Made {
    pub made: String,
    pub files: usize,
    pub profiles: usize,
}

/// A backup's default file name: "AutoEQ Studio backup YYYY-MM-DD.zip" (today, local time).
pub fn default_name(clock: &dyn Clock) -> String {
    format!("AutoEQ Studio backup {}.zip", clock.now().date())
}

/// (name in the backup, the file on this PC) for everything of yours that's there now, in the order a backup holds
/// them: the data files, your folders' files as os.walk lists them, the record of where they came from, the profiles'
/// EQ files A to Z.
pub(crate) fn files_of(yours: &Yours) -> io::Result<Vec<(String, PathBuf)>> {
    let mut out: Vec<(String, PathBuf)> = DATA_FILES
        .iter()
        .map(|f| (format!("data/{f}"), f.split('/').fold(yours.data.clone(), |p, part| p.join(part))))
        .collect();
    for (arc, base) in yours.folders() {
        for (_folder, names) in walk(base) {
            out.extend(names.into_iter().map(|p| (format!("{arc}/{}", relative(&p, base)), p)));
        }
    }
    out.push((SOURCES.to_owned(), yours.sources.clone()));
    if let Some(profiles) = yours.apo_profiles.as_deref().filter(|p| p.is_dir()) {
        let mut names: Vec<String> = fs::read_dir(profiles)
            .map_err(worded(Call::Windows, profiles))?
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        // ("_Aux.txt" is a profile, not a file to leave out: safe names put "_" before Windows' reserved names)
        out.extend(
            names
                .into_iter()
                .filter(|n| {
                    let low = base::words::lower(n);
                    low.ends_with(".txt") && low != OLD_TRIAL_FILE
                })
                .map(|n| (format!("{PROFILES}/{n}"), profiles.join(&n))),
        );
    }
    Ok(out.into_iter().filter(|(_, p)| p.is_file()).collect())
}

/// The manifest's text, as json.dumps(info, indent=1) writes it.
pub(crate) fn manifest_text(made: &Made) -> String {
    let info: Dict = [
        ("app", Value::from("AutoEQ Studio")),
        ("format", Value::Int(FORMAT)),
        ("made", Value::from(made.made.as_str())),
        ("files", Value::Int(made.files as i64)),
        ("profiles", Value::Int(made.profiles as i64)),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_owned(), v))
    .collect();
    pyjson::dumps(&Value::Dict(info), &Style::indent(1))
}

/// A moment as a .zip's date: its local date and time, kept within the years a .zip can hold (1980 to 2107: 1.7.17
/// stopped with an error for a file dated outside them).
fn zip_date(m: &Moment) -> DateTime {
    let (year, month, day, hour, minute, second) = if m.year < 1980 {
        (1980, 1, 1, 0, 0, 0)
    } else if m.year > 2107 {
        (2107, 12, 31, 23, 59, 58)
    } else {
        (m.year as u16, m.month as u8, m.day as u8, m.hour as u8, m.minute as u8, m.second as u8)
    };
    DateTime::from_date_and_time(year, month, day, hour, minute, second).unwrap_or_default()
}

/// A file's last change as a .zip's date (its local time).
fn file_date(meta: &fs::Metadata) -> DateTime {
    let unix = match meta.modified().map(|t| t.duration_since(std::time::UNIX_EPOCH)) {
        Ok(Ok(d)) => d.as_secs_f64(),
        // (a time before 1970)
        Ok(Err(e)) => -e.duration().as_secs_f64(),
        Err(_) => 0.0,
    };
    zip_date(&Moment::local(unix))
}

fn zip_error(e: zip::result::ZipError) -> io::Error {
    match e {
        zip::result::ZipError::Io(e) => e,
        other => io::Error::other(other.to_string()),
    }
}

/// The .zip's bytes: the manifest first, then each file, deflated.
fn zipped(manifest: &str, made: &Moment, files: &[(String, PathBuf)]) -> io::Result<Vec<u8>> {
    let deflated = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    let mut z = ZipWriter::new(Cursor::new(Vec::new()));
    z.start_file(MANIFEST, deflated.last_modified_time(zip_date(made))).map_err(zip_error)?;
    z.write_all(manifest.as_bytes())?;
    for (arc, p) in files {
        let meta = fs::metadata(p).map_err(worded(Call::Windows, p))?;
        let mut from = File::open(p).map_err(worded(Call::Open, p))?;
        z.start_file(arc, deflated.last_modified_time(file_date(&meta))).map_err(zip_error)?;
        io::copy(&mut from, &mut z).map_err(worded(Call::Open, p))?;
    }
    Ok(z.finish().map_err(zip_error)?.into_inner())
}

/// "<file>.part": where a backup is written before it is renamed to its own name.
pub fn part_of(dest: &Path) -> PathBuf {
    let mut part = dest.as_os_str().to_owned();
    part.push(".part");
    PathBuf::from(part)
}

/// A backup written to `dest` (.zip): everything of yours that's there now. Returns what its manifest says.
pub fn make(dest: &Path, yours: &Yours, clock: &dyn Clock) -> Result<Made, Error> {
    let files = files_of(yours)?;
    let now = clock.now();
    let made = Made {
        made: now.minute_stamp(),
        files: files.len(),
        profiles: files.iter().filter(|(a, _)| a.starts_with(&format!("{PROFILES}/"))).count(),
    };
    let full = std::path::absolute(dest).unwrap_or_else(|_| dest.to_path_buf());
    if let Some(folder) = full.parent() {
        files::make_folder(folder).map_err(worded(Call::Windows, folder))?;
    }
    let part = part_of(dest);
    let done = (|| -> io::Result<()> {
        let bytes = zipped(&manifest_text(&made), &now, &files)?;
        // (on the disk before the rename: after a power cut, the old backup or the new)
        files::write_atomic(&part, &bytes).map_err(worded(Call::Windows, &part))?;
        files::replace(&part, dest).map_err(replace_worded(&part, dest))
    })();
    if done.is_err() && part.exists() {
        let _ = files::remove_file(&part);
    }
    done?;
    Ok(made)
}
