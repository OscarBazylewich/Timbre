//! What the backup crate's test files share: a test's own place (the app's folders pointed at a folder of the test,
//! as the Python tests pointed them with AUTOEQSTUDIO_ROOT and AUTOEQSTUDIO_DATA), files put and read back, .zip files
//! made by hand, the recorded fixtures, a folder link made the way Windows makes one, a folder this user may not add
//! to, and a drive letter that has no drive.
// (each test file uses its own part of these)
#![allow(dead_code)]

use std::io::{Cursor, Write};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::{Duration, UNIX_EPOCH};

use backup::Yours;
use base::clock::{FixedClock, Moment};
use base::files;
use base::places::{Env, Places};
use base::pyjson::Value;
use testkit::StandIns;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

/// Equalizer APO's profiles folder below a place's top, as the Python tests had it.
pub const PROFILES: &str = "apo\\AutoEQ Studio\\profiles";

/// A test's place: the app's folders in a new folder of the test's own (your files in it, the data in data\, the
/// program in prog\, Documents in docs\), and Equalizer APO's profiles folder there too.
pub struct Place {
    pub top: PathBuf,
    pub places: Places,
    pub prof: PathBuf,
}

impl Place {
    pub fn new(name: &str) -> Place {
        Place::with_data(name, "data", "")
    }

    /// Your files in top\<files> (top itself for ""), the data in top\<data>.
    pub fn with_data(name: &str, data: &str, files_in: &str) -> Place {
        let top = testkit::session().folder(name);
        Place { prof: top.join(PROFILES), places: places_at(&top, data, files_in), top }
    }

    /// What a backup holds and where it restores to; Equalizer APO's profiles folder when `apo`.
    pub fn yours(&self, apo: bool) -> Yours {
        Yours::of(&self.places, apo.then(|| self.prof.clone()))
    }

    pub fn path(&self, rel: &str) -> PathBuf {
        at(&self.top, rel)
    }
}

/// The places with your files in top\<files> (top itself for ""), the data in top\<data>, the program in top\prog
/// and Documents in top\docs.
pub fn places_at(top: &Path, data: &str, files_in: &str) -> Places {
    let root = if files_in.is_empty() { top.to_path_buf() } else { top.join(files_in) };
    let text = |p: PathBuf| p.to_string_lossy().into_owned();
    let env = Env::from_pairs([
        ("AUTOEQSTUDIO_ROOT", text(root)),
        ("AUTOEQSTUDIO_DATA", text(top.join(data))),
        ("AUTOEQSTUDIO_DOCUMENTS", text(top.join("docs"))),
    ]);
    let prog = top.join("prog");
    files::make_folder(&prog.join("app")).expect("the program's folder");
    Places::locate(&env, &prog.join("app"), &prog, &StandIns::default())
}

/// A path below top, its parts given with "/".
pub fn at(top: &Path, rel: &str) -> PathBuf {
    rel.split('/').fold(top.to_path_buf(), |p, part| p.join(part))
}

/// A file below top (rel with "/"), its folders made; dated `unix` (seconds since 1970) when given.
pub fn put(top: &Path, rel: &str, raw: &[u8], unix: Option<f64>) -> PathBuf {
    let p = at(top, rel);
    files::make_folder(p.parent().expect("a folder")).expect("a test's folder");
    files::write_atomic(&p, raw).expect("a test's file");
    if let Some(unix) = unix {
        let when = UNIX_EPOCH + Duration::from_secs_f64(unix);
        files::set_times(&p, when, when).expect("a test file's time");
    }
    p
}

/// Every file below top as (rel with "/", bytes) and every folder (rel), each A to Z; paths starting with one of `skip`
/// left out.
pub fn tree(top: &Path, skip: &[&str]) -> (Vec<(String, Vec<u8>)>, Vec<String>) {
    let (mut files, mut folders) = (Vec::new(), Vec::new());
    let mut todo = vec![top.to_path_buf()];
    while let Some(dir) = todo.pop() {
        for entry in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            let path = entry.path();
            let rel = path
                .strip_prefix(top)
                .expect("below top")
                .components()
                .map(|c| c.as_os_str().to_string_lossy().into_owned())
                .collect::<Vec<_>>()
                .join("/");
            if skip.iter().any(|s| rel.starts_with(s)) {
                continue;
            }
            if path.is_dir() {
                folders.push(rel);
                todo.push(path);
            } else {
                files.push((rel, std::fs::read(&path).expect("a file")));
            }
        }
    }
    files.sort();
    folders.sort();
    (files, folders)
}

/// The names of tree()'s files.
pub fn names(files: &[(String, Vec<u8>)]) -> Vec<String> {
    files.iter().map(|(n, _)| n.clone()).collect()
}

/// A .zip of these files, made as the Python tests made theirs (zipfile.writestr: deflated, or stored); written
/// through base.
pub fn zip_of(path: &Path, members: &[(&str, &[u8])], stored: bool) -> PathBuf {
    let method = if stored { CompressionMethod::Stored } else { CompressionMethod::Deflated };
    let mut z = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, data) in members {
        z.start_file(*name, SimpleFileOptions::default().compression_method(method)).expect("a member");
        z.write_all(data).expect("a member's bytes");
    }
    let raw = z.finish().expect("the zip").into_inner();
    files::write_atomic(path, &raw).expect("a test's zip");
    path.to_path_buf()
}

/// A clock fixed at this local date and time.
pub fn clock_at(local: [u32; 6]) -> Arc<FixedClock> {
    testkit::clock_at(local[0] as i32, local[1], local[2], local[3], local[4], local[5])
}

/// A clock with these local fields at this moment (seconds since 1970).
pub fn clock_of(unix: f64, local: [u32; 6]) -> FixedClock {
    FixedClock(Moment {
        unix,
        year: local[0] as i32,
        month: local[1],
        day: local[2],
        hour: local[3],
        minute: local[4],
        second: local[5],
    })
}

/// A folder link (a junction, as Python's _winapi.CreateJunction made one) at `link`, pointing at `to`: made by
/// Windows' own mklink, inside the test's session folder only.
pub fn junction(to: &Path, link: &Path) -> bool {
    let root = &testkit::session().root;
    if !files::inside(link, root) || !files::inside(to, root) {
        panic!("a folder link only inside the test session's folder: {}", link.display());
    }
    Command::new("cmd")
        .args(["/d", "/c", "mklink", "/J"])
        .arg(link)
        .arg(to)
        .creation_flags(0x0800_0000) // (CREATE_NO_WINDOW)
        .output()
        .is_ok_and(|o| o.status.success())
}

/// This user's right to add files and folders to `folder` taken away (as Equalizer APO's folder in Program Files has
/// it, when its installer didn't let every user write there), or given back, by Windows' own icacls, inside the test
/// session's folder only.
pub fn may_not_add_to(folder: &Path, taken: bool) {
    let root = &testkit::session().root;
    if !files::inside(folder, root) {
        panic!("permissions changed only inside the test session's folder: {}", folder.display());
    }
    let mut icacls = Command::new("icacls");
    icacls.arg(folder);
    // (*S-1-1-0: everyone, this user too; WD and AD: adding a file, adding a folder)
    if taken {
        icacls.args(["/deny", "*S-1-1-0:(WD,AD)"]);
    } else {
        icacls.args(["/remove:d", "*S-1-1-0"]);
    }
    let done = icacls.creation_flags(0x0800_0000).output().is_ok_and(|o| o.status.success()); // (CREATE_NO_WINDOW)
    assert!(done, "icacls on {}", folder.display());
}

/// A drive letter Windows has no drive for now (as an unplugged USB disk's), from the letters it says are in use, so
/// no path on it is looked for on a network.
pub fn a_drive_that_isnt_there() -> char {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetLogicalDrives() -> u32;
    }
    // SAFETY: it takes nothing and answers a bit for each letter that has a drive (A in bit 0).
    let used = unsafe { GetLogicalDrives() };
    ('D'..='Z').rev().find(|l| used & (1 << (*l as u32 - 'A' as u32)) == 0).expect("a drive letter not in use")
}

// ---------------------------------------------------------------- the recorded fixtures

pub fn fx() -> &'static Value {
    testkit::fixture(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures").join("backup.json"))
}

/// The backup .zip python-final made (TS-D13).
pub fn python_zip() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures").join("python-backup.zip")
}

pub fn get<'a>(v: &'a Value, key: &str) -> &'a Value {
    v.get(key).unwrap_or_else(|| panic!("the fixture has no {key}"))
}

pub fn list(v: &Value) -> &[Value] {
    v.as_list().expect("a list in the fixture")
}

pub fn text(v: &Value) -> &str {
    v.as_str().expect("a text in the fixture")
}

pub fn int(v: &Value) -> i64 {
    v.as_i64().expect("a whole number in the fixture")
}

/// A file's bytes as the recorder kept them: {"text"}, {"hex"} or {"repeat": [a character, how many]}.
pub fn bytes_of(blob: &Value) -> Vec<u8> {
    if let Some(t) = blob.get("text") {
        return text(t).as_bytes().to_vec();
    }
    if let Some(h) = blob.get("hex") {
        return hex(text(h));
    }
    let repeat = list(get(blob, "repeat"));
    let ch = text(&repeat[0]).chars().next().expect("a character") as u32 as u8;
    vec![ch; int(&repeat[1]) as usize]
}

pub fn hex(h: &str) -> Vec<u8> {
    (0..h.len()).step_by(2).map(|i| u8::from_str_radix(&h[i..i + 2], 16).expect("hex")).collect()
}

/// [[rel, blob]] of the fixture as (rel, bytes).
pub fn files_of(v: &Value) -> Vec<(String, Vec<u8>)> {
    list(v)
        .iter()
        .map(|pair| {
            let pair = list(pair);
            (text(&pair[0]).to_owned(), bytes_of(&pair[1]))
        })
        .collect()
}

/// A recorded tree ({"files", "folders"}).
pub fn tree_of(v: &Value) -> (Vec<(String, Vec<u8>)>, Vec<String>) {
    let folders = list(get(v, "folders")).iter().map(|f| text(f).to_owned()).collect();
    (files_of(get(v, "files")), folders)
}

/// Six local fields ([year, month, day, hour, minute, second]).
pub fn local(v: &Value) -> [u32; 6] {
    let l: Vec<u32> = list(v).iter().map(|x| int(x) as u32).collect();
    [l[0], l[1], l[2], l[3], l[4], l[5]]
}

/// The fixed clock of the recording.
pub fn recorded_clock() -> FixedClock {
    clock_of(get(fx(), "when").as_f64().expect("when"), local(get(fx(), "local")))
}
