//! Load a backup (backup.read and backup.restore): a backup's manifest read and checked, then the backup put in place.
//!
//! A backup may come from anywhere (made by hand or by another program), so nothing is written before every file of it
//! is read and checked, and its place on this PC with it: that some part of its path is there (its drive is connected),
//! that no file, and no folder link (a junction) whose folder is gone, is where one of its folders goes, that this
//! Windows user may add to the folder it goes in, and that what is there can be replaced now (not a folder, a
//! read-only file, or a file another program holds open as Excel holds a .csv). A place that fails is refused in the
//! words its write gives. A restore that stopped halfway had written the copy kept before it, settings.json and the
//! files before the one it stopped at, while the running app kept its old settings. What changes after the checks (a
//! file opened meanwhile, a disk that fills up or is unplugged) or a file name too long for the save's temporary file
//! (about 240 to 255 characters) can still stop it, as in 1.7.17. The checks take memory and time in step with the
//! backup's size, however deep its names go (1.7.17's check for a name that is a file and a folder too grew with the
//! square of a name's depth).
//!
//! A file over 50 MB unpacked, or files over 500 MB together, are refused whatever their headers say (a zip bomb
//! unpacked whole ran out of memory); a name that is a file and a folder too, in any capitals, is damage. Names are
//! read as Python's zipfile reads them ("\" as "/", cut at a NUL), and only names inside a backup's own parts, which
//! Windows takes as they are, are ever written (never "/" at the start, "..", Windows' device names, a part ending in
//! a dot or a space, < > : " \ | ? * or control characters, a part over 255 UTF-16 units: an emoji counts 2, a name or
//! its place on this PC over LONGEST_PATH); and a profile's file must be an EQ file as one imported in Profiles: one
//! with an Include: or a Device: line would make Equalizer APO read any file, or apply it to other devices.
//!
//! Restoring keeps a backup of how things are now first (data\backups\before restore YYYY-MM-DD HHMMSS.zip), then
//! writes the backup's files, each in one step: files of the same names are replaced, nothing else is deleted. The
//! main settings keep this PC's folder for your files (or none), and their profiles lose the file each was made from:
//! renaming a profile renames that file, and a backup's settings could name any file of this PC there (the owner,
//! 2026-12-18).

use std::collections::HashMap;
use std::fs::File;
use std::io::{self, BufReader, Read};
use std::path::{Path, PathBuf};

use base::clock::Clock;
use base::files::{self, Add};
use base::places::{FILES_KEY, read_chosen};
use base::pyjson::{self, Style, Value};
use base::words;
use eqtext::apoline;
use eqtext::py::splitlines;
use serde::Serialize;
use switcher::py::Call;
use ts_rs::TS;
use zip::ZipArchive;

use crate::make::make;
use crate::py::worded;
use crate::{
    DATA_FILES, Error, FOLDERS, FORMAT, LONGEST_PATH, MANIFEST, MAX_FILE, MAX_MANIFEST, MAX_TOTAL, PROFILES, SOURCES,
    Yours,
};

/// Load a backup's refusals, said as they are in the box "Load a backup".
pub const NOT_A_BACKUP: &str = "This file isn't an AutoEQ Studio backup";
pub const NEWER: &str = "This backup was created by a newer version of AutoEQ Studio. Update the app first.";
pub const DAMAGED: &str = "This backup is damaged or incomplete, so nothing was restored";
/// A manifest's date when it has none (a backup made by hand), for the question before a restore.
pub const UNKNOWN_DATE: &str = "an unknown date";

/// Windows' names of its devices (textfile.RESERVED): a file of such a name is the device itself.
const RESERVED: &[&str] = &[
    "CON", "PRN", "AUX", "NUL", "CONIN$", "CONOUT$", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9", "COM¹", "COM²", "COM³", "LPT¹",
    "LPT²", "LPT³",
];

/// A backup's manifest, checked: when it was made, how many files and profiles it says it holds (a backup made by hand
/// can leave them out: "an unknown date", 0), and the names of its files that may be restored, in its order.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct Manifest {
    pub made: String,
    pub files: i64,
    pub profiles: i64,
    #[serde(skip)]
    #[ts(skip)]
    pub names: Vec<String>,
}

/// What a restore did: the files written (and how many of them are profiles' EQ files), where how things were before
/// was kept, the backup's files left out (a profile's file that isn't an EQ file, one of no folder of the app's, the
/// profiles without Equalizer APO), and of those the profiles' files left out because Equalizer APO isn't installed.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct Restored {
    pub files: usize,
    pub profiles: usize,
    pub kept: String,
    pub skipped: Vec<String>,
    pub no_apo: Vec<String>,
}

fn words_of(w: &str) -> Error {
    Error::Words(w.to_owned())
}

/// The archive of a backup file: a file that can't be opened in Python's open() words, one that isn't a .zip as `bad`.
fn archive(src: &Path, bad: &str) -> Result<ZipArchive<BufReader<File>>, Error> {
    let file = File::open(src).map_err(worded(Call::Open, src))?;
    ZipArchive::new(BufReader::new(file)).map_err(|_| words_of(bad))
}

/// The names of an archive's files, in its order, as Python's zipfile reads them on Windows: cut at a NUL character,
/// and "\" made "/" (another program may write "inputs\target\T.csv"). Two names that become one so are both kept,
/// each read from the later file, as 1.7.17 did; a name given twice exactly counts once (its last file).
fn names_of(z: &ZipArchive<BufReader<File>>) -> Option<Vec<String>> {
    (0..z.len())
        .map(|i| {
            let name = z.name_for_index(i)?.ok()?;
            Some(name.split('\0').next().unwrap_or_default().replace('\\', "/"))
        })
        .collect()
}

/// Why a file of a backup couldn't be unpacked.
enum Unpack {
    TooLarge,
    Bad,
}

/// A file of the archive, unpacked, refused past `most` bytes whatever its header says (its header saying more is
/// refused before anything is unpacked). Its checksum is checked as its end is read.
fn unpacked(z: &mut ZipArchive<BufReader<File>>, at: usize, most: u64) -> Result<Vec<u8>, Unpack> {
    let file = z.by_index(at).map_err(|_| Unpack::Bad)?;
    if file.size() > most {
        return Err(Unpack::TooLarge);
    }
    let mut raw = Vec::new();
    file.take(most + 1).read_to_end(&mut raw).map_err(|_| Unpack::Bad)?;
    if raw.len() as u64 > most {
        return Err(Unpack::TooLarge);
    }
    Ok(raw)
}

/// A manifest's whole number as Python's isinstance(x, int) takes it: a bool counts (True is 1), an integer past 64
/// bits is kept at the nearest end.
fn whole(v: &Value) -> Option<i64> {
    match v {
        Value::Int(i) => Some(*i),
        Value::Bool(b) => Some(i64::from(*b)),
        Value::BigInt(t) => Some(if t.starts_with('-') { i64::MIN } else { i64::MAX }),
        _ => None,
    }
}

/// A backup's manifest, checked (backup.read). Refused with NOT_A_BACKUP (not a .zip, no manifest, a manifest that
/// isn't AutoEQ Studio's or is past 1 MB) or NEWER; a file that can't be opened gives Python's words.
pub fn read(src: &Path) -> Result<Manifest, Error> {
    let not_a_backup = || words_of(NOT_A_BACKUP);
    let mut z = archive(src, NOT_A_BACKUP)?;
    let all = names_of(&z).ok_or_else(not_a_backup)?;
    // (the last of that name, as zipfile's getinfo takes it)
    let at = all.iter().rposition(|n| n == MANIFEST).ok_or_else(not_a_backup)?;
    let raw = unpacked(&mut z, at, MAX_MANIFEST).map_err(|_| not_a_backup())?;
    let text = std::str::from_utf8(&raw).map_err(|_| not_a_backup())?;
    let Ok(Value::Dict(info)) = pyjson::loads(text) else { return Err(not_a_backup()) };
    if info.get("app").and_then(Value::as_str) != Some("AutoEQ Studio") {
        return Err(not_a_backup());
    }
    let format = info.get("format").and_then(whole).ok_or_else(not_a_backup)?;
    if format > FORMAT {
        return Err(words_of(NEWER));
    }
    // (a bool is no count here, as Python's check left it out)
    let count = |k: &str| match info.get(k) {
        Some(Value::Bool(_)) | None => 0,
        Some(v) => whole(v).unwrap_or(0),
    };
    Ok(Manifest {
        made: info.get("made").and_then(Value::as_str).unwrap_or(UNKNOWN_DATE).to_owned(),
        files: count("files"),
        profiles: count("profiles"),
        names: all.into_iter().filter(|n| restorable(n)).collect(),
    })
}

/// Whether a name of a backup may be restored (backup._safe): one of its parts, never outside them, and a name Windows
/// takes as it is. A part may not be Windows' device name ("inputs/target/NUL" is the NUL device), end in a dot or a
/// space (Windows changes such a name), hold a character Windows refuses in a name (< > : " \ | ? * and control
/// characters), or be longer than Windows' 255 (UTF-16 units); the whole name may not be longer than LONGEST_PATH.
/// 1.7.17 let < > " | ? *, long parts and long names through, and its restore stopped at such a name after the files
/// before it. A profile's file is a .txt in the profiles folder itself; data/ holds the four data files only.
pub fn restorable(name: &str) -> bool {
    if name.is_empty() || name.ends_with('/') || name.starts_with('/') || name.encode_utf16().count() > LONGEST_PATH {
        return false;
    }
    let parts: Vec<&str> = name.split('/').collect();
    if parts.contains(&"..") {
        return false;
    }
    let odd = |p: &&str| {
        let first = p.split('.').next().unwrap_or("");
        RESERVED.contains(&words::upper(words::strip(first)).as_str())
            || *p != p.trim_end_matches(['.', ' '])
            || p.chars().any(|c| (c as u32) < 32 || "<>:\"\\|?*".contains(c))
            || p.encode_utf16().count() > 255
    };
    if parts.iter().any(odd) {
        return false;
    }
    if parts[0] == PROFILES {
        return parts.len() == 2 && words::lower(parts[1]).ends_with(".txt");
    }
    if let Some(rest) = name.strip_prefix("data/") {
        return DATA_FILES.contains(&rest);
    }
    FOLDERS.contains(&parts[0]) && parts.len() >= 2 && parts.iter().all(|p| !p.is_empty())
}

/// Where a backup's file of yours goes on this PC (backup._dest), None for a name of no folder of the app's (an older
/// app's file, say).
pub fn destination(name: &str, yours: &Yours) -> Option<PathBuf> {
    if name == SOURCES {
        return Some(yours.sources.clone());
    }
    yours.folders().into_iter().find_map(|(arc, folder)| {
        let rest = name.strip_prefix(arc)?.strip_prefix('/')?;
        let mut place = folder.to_path_buf();
        place.extend(rest.split('/'));
        Some(place)
    })
}

/// Whether a profile's file has an Include: or a Device: line, which a profile can't have (eqfile's summary refuses
/// them on import): APO would read another file, or apply it to other devices.
pub fn runs_other_files(text: &str) -> bool {
    splitlines(text)
        .into_iter()
        .any(|line| apoline::command(words::strip(line)).is_some_and(|(cmd, _)| cmd == "include" || cmd == "device"))
}

/// A backup's main settings as they are restored (backup._folder_here): this PC's folder for your files (`here`), not
/// the backup's, and each profile without the file it was made from, written as json.dumps(…, indent=1) writes them.
/// Settings that aren't an object, or can't be read, are restored as they are (the app reads them as damaged). Read
/// in any encoding, as this app reads its settings (1.7.17 read only plain UTF-8 here, so a backup's settings saved
/// with a byte-order mark kept the backup's folder and the profiles' sources).
pub fn settings_here(raw: &[u8], here: Option<&str>) -> Vec<u8> {
    let Ok(Value::Dict(mut s)) = pyjson::loads(&files::decode(raw)) else { return raw.to_vec() };
    if let Some(Value::Dict(profiles)) = s.get_mut("profiles") {
        for p in profiles.values_mut() {
            if let Value::Dict(p) = p {
                p.shift_remove("source");
            }
        }
    }
    s.shift_remove(FILES_KEY);
    if let Some(here) = here.filter(|h| !h.is_empty()) {
        s.insert(FILES_KEY.to_owned(), Value::from(here));
    }
    pyjson::dumps(&Value::Dict(s), &Style::indent(1)).into_bytes()
}

/// {name: its bytes} of every file to restore, all read and checked before anything is written (backup._checked).
/// A profile's file that isn't an EQ file is left out here (the restore skips it).
fn checked(src: &Path, names: &[String]) -> Result<HashMap<String, Vec<u8>>, Error> {
    checked_within(src, names, MAX_FILE, MAX_TOTAL)
}

/// checked, with the largest file and the largest total given (in bytes).
fn checked_within(
    src: &Path,
    names: &[String],
    max_file: u64,
    max_total: u64,
) -> Result<HashMap<String, Vec<u8>>, Error> {
    let damaged = || words_of(DAMAGED);
    // (a name that is a file and a folder too, in any capitals, as Windows compares names: the second could not be
    // written. 1.7.17 told capitals apart, so "x" and "X/y.txt" stopped its restore halfway. Sorted, the first name from
    // "x\" on is inside "x" if any name is: one look a name. 1.7.17 kept every folder of every name as a text of its
    // own, 258 MB for one name 16,000 folders deep, so a small backup made by hand could take all the PC's memory)
    let mut all: Vec<String> = names.iter().map(|n| words::normcase(n)).collect();
    all.sort_unstable();
    let folder_too = all.iter().any(|n| {
        let inside = format!("{n}\\");
        all.get(all.partition_point(|m| *m < inside)).is_some_and(|m| m.starts_with(&inside))
    });
    if folder_too {
        return Err(damaged());
    }
    let mut z = archive(src, DAMAGED)?;
    let index: HashMap<String, usize> =
        names_of(&z).ok_or_else(damaged)?.into_iter().enumerate().map(|(i, n)| (n, i)).collect();
    let (mut out, mut total) = (HashMap::new(), 0u64);
    for name in names {
        let at = *index.get(name).ok_or_else(damaged)?;
        let raw = match unpacked(&mut z, at, max_file) {
            Ok(raw) => raw,
            Err(Unpack::TooLarge) => {
                return Err(Error::Words(format!("{DAMAGED}: {name} is larger than {} MB", max_file / 1_000_000)));
            }
            Err(Unpack::Bad) => return Err(damaged()),
        };
        total += raw.len() as u64;
        if total > max_total {
            return Err(Error::Words(format!(
                "{DAMAGED}: its files are larger than {} MB together",
                max_total / 1_000_000
            )));
        }
        if name.starts_with(&format!("{PROFILES}/")) && runs_other_files(&files::decode(&raw)) {
            continue;
        }
        out.insert(name.clone(), raw);
    }
    Ok(out)
}

/// Where a backup's file goes on this PC, or why it is left out: Err(true) for a profile's file while Equalizer APO
/// isn't installed, Err(false) for a name of no folder of the app's, or one whose place here is longer than
/// LONGEST_PATH (this PC's folder stands for the backup's "inputs/target" and the like, so a name within it can go past
/// it).
fn place_of(name: &str, yours: &Yours) -> Result<PathBuf, bool> {
    let parts: Vec<&str> = name.split('/').collect();
    let join = |top: &Path| {
        let mut place = top.to_path_buf();
        place.extend(&parts[1..]);
        place
    };
    let place = if parts[0] == "data" {
        join(&yours.data)
    } else if parts[0] == PROFILES {
        yours.apo_profiles.as_deref().map(join).ok_or(true)?
    } else {
        destination(name, yours).ok_or(false)?
    };
    if place.to_string_lossy().encode_utf16().count() > LONGEST_PATH {
        return Err(false);
    }
    Ok(place)
}

/// Why a file can't be written at its place on this PC, found before the first write, in the words its write gives
/// there (1.7.17 found out only as it wrote, after the files before it): no part of its path is there (its drive isn't
/// connected), a file or a folder link whose folder is gone is where one of its folders goes, this Windows user may not
/// add to the folder it goes in (Equalizer APO's, when its installer didn't let every user write there), or what is at
/// its place can't be replaced now: a folder, a read-only file, a file another program holds open as Excel holds a
/// .csv (asked again for about a second, as the write tries again).
fn blocked(dest: &Path) -> Option<Error> {
    let refused = |e: io::Error, path: &Path| Some(Error::Io(worded(Call::Windows, path)(e)));
    let folder = dest.parent()?;
    // (the deepest folder of the path that is there, looked for from the top: none below the first one missing is
    // there, and a deep name has thousands, each look longer than the last)
    let mut there = None;
    for part in folder.ancestors().filter(|a| !a.as_os_str().is_empty()).collect::<Vec<_>>().into_iter().rev() {
        if !part.exists() {
            // (something is there all the same: a folder link (a junction) whose folder is gone. No folder can be made
            // in its place: making the folders gives ERROR_ALREADY_EXISTS, as for a file where a folder goes)
            if std::fs::symlink_metadata(part).is_ok() {
                return refused(io::Error::from_raw_os_error(183), folder);
            }
            break;
        }
        there = Some(part);
    }
    let Some(there) = there else {
        // (no part of the path is there, as on a drive that isn't connected: its folders can't be made, and making them
        // gives Windows' answer for the folder, "[WinError 3] The system cannot find the path specified" for a drive)
        return std::fs::metadata(folder).err().and_then(|e| refused(e, folder));
    };
    if !there.is_dir() {
        // (ERROR_ALREADY_EXISTS: the file's folders made)
        return refused(io::Error::from_raw_os_error(183), folder);
    }
    if there != folder {
        // (its folders are made in `there` first; the file then goes in a folder of the restore's own)
        return files::may_add(there, Add::Folder).err().and_then(|e| refused(e, folder));
    }
    let asked = files::may_add(folder, Add::File).and_then(|()| files::replaceable(dest));
    asked.err().and_then(|e| refused(e, dest))
}

/// A backup put in place (backup.restore), after keeping how things are now: in `keep_dir` (data\backups unless
/// another is given). Nothing is written before every file is read and checked, and its place on this PC with it (see
/// the top of this file).
pub fn restore(src: &Path, yours: &Yours, keep_dir: Option<&Path>, clock: &dyn Clock) -> Result<Restored, Error> {
    let info = read(src)?;
    let contents = checked(src, &info.names)?;
    // (None: a profile's file that isn't an EQ file)
    let places: Vec<Option<Result<PathBuf, bool>>> =
        info.names.iter().map(|n| contents.contains_key(n).then(|| place_of(n, yours))).collect();
    if let Some(e) = places.iter().flatten().flatten().find_map(|dest| blocked(dest)) {
        return Err(e);
    }
    let keep_dir = keep_dir.map_or_else(|| yours.data.join("backups"), Path::to_path_buf);
    let kept = keep_dir.join(format!("before restore {}.zip", clock.now().file_stamp()));
    make(&kept, yours, clock)?;
    // (your files go into this PC's folders: its settings keep pointing there)
    let here = read_chosen(&yours.settings());
    let mut done =
        Restored { files: 0, profiles: 0, kept: kept.display().to_string(), skipped: Vec::new(), no_apo: Vec::new() };
    for (name, place) in info.names.iter().zip(places) {
        let dest = match place {
            Some(Ok(dest)) => dest,
            Some(Err(no_apo)) => {
                done.skipped.push(name.clone());
                if no_apo {
                    done.no_apo.push(name.clone());
                }
                continue;
            }
            None => {
                done.skipped.push(name.clone());
                continue;
            }
        };
        if let Some(folder) = dest.parent() {
            files::make_folder(folder).map_err(worded(Call::Windows, folder))?;
        }
        let raw = &contents[name];
        let raw = if name == "data/settings.json" { settings_here(raw, here.as_deref()) } else { raw.clone() };
        // (whole or not at all, on the disk before the rename)
        files::write_atomic(&dest, &raw).map_err(worded(Call::Windows, &dest))?;
        done.files += 1;
        if name.starts_with(&format!("{PROFILES}/")) {
            done.profiles += 1;
        }
    }
    Ok(done)
}

#[cfg(test)]
mod tests {
    use std::io::{Cursor, Write};

    use testkit::checks;
    use zip::ZipWriter;
    use zip::write::SimpleFileOptions;

    use super::*;

    #[test]
    fn files_larger_than_the_limit_together_are_refused() {
        let mut c = checks();
        // (the limits made small: 500 MB together is too slow to build in a test; the rule is the same)
        let folder = testkit::session().folder("together too large");
        let mut z = ZipWriter::new(Cursor::new(Vec::new()));
        let names: Vec<String> = (1..=3).map(|i| format!("inputs/target/{i}.txt")).collect();
        for n in &names {
            z.start_file(n.as_str(), SimpleFileOptions::default()).unwrap();
            z.write_all(&[b'1'; 40]).unwrap();
        }
        let src = folder.join("b.zip");
        files::write_atomic(&src, &z.finish().unwrap().into_inner()).unwrap();
        let two = checked_within(&src, &names[..2], 50, 80).map(|f| f.len()).map_err(|e| e.to_string());
        let three = checked_within(&src, &names, 50, 100).map(|f| f.len()).map_err(|e| e.to_string());
        let one_too_large = checked_within(&src, &names[..1], 39, 100).map(|f| f.len()).map_err(|e| e.to_string());
        let at_the_limit = checked_within(&src, &names[..1], 40, 40).map(|f| f.len()).map_err(|e| e.to_string());
        c.check(
            "backup: files larger than the limit together are refused whole as damaged; up to the limit they are \
             read (a file past its own limit is refused too, one at it is read)",
            two == Ok(2)
                && at_the_limit == Ok(1)
                && three.as_ref().is_err_and(|w| w.starts_with(&format!("{DAMAGED}: its files are larger than")))
                && one_too_large
                    .as_ref()
                    .is_err_and(|w| w.starts_with(&format!("{DAMAGED}: inputs/target/1.txt is larger than"))),
            &(&two, &three, &one_too_large, &at_the_limit),
        );
    }
}
