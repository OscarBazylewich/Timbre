//! The rules of Python (3.14, which 1.7.17 ran on) that the backup and the moves depend on: the order os.walk goes
//! through a folder, os.path.splitext, os.path.samefile and filecmp.cmp, an OSError's words and its strerror, and
//! os.rmdir.

use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use base::{files, words};
use switcher::py::{Call, os_words};

/// The folders below `top` with their files, as os.walk goes through them: a folder's files, then each of its folders
/// in turn, in the order Windows lists them (as os.scandir does). A folder link (a junction, a link to a folder) is
/// neither walked into nor listed: 1.7.17 walked into a junction, so a move took the files out of the folder it led
/// to, and one that led back up went round. A folder that can't be listed is passed over, as os.walk does.
pub(crate) fn walk(top: &Path) -> Vec<(PathBuf, Vec<PathBuf>)> {
    let mut out = Vec::new();
    // (the folders still to visit, the next one last, as os.walk keeps them: a walk that called itself for each level
    // ran out of its thread's stack in a deep tree, and the whole app ended)
    let mut todo = vec![top.to_path_buf()];
    while let Some(folder) = todo.pop() {
        let Ok(entries) = fs::read_dir(&folder) else { continue };
        let (mut names, mut folders) = (Vec::new(), Vec::new());
        for entry in entries.flatten() {
            let path = entry.path();
            // (is_dir follows a link, as os.scandir's is_dir does; Windows counts a junction as a link too)
            if path.is_dir() {
                if !entry.file_type().is_ok_and(|t| t.is_symlink()) {
                    folders.push(path);
                }
            } else {
                names.push(path);
            }
        }
        out.push((folder, names));
        todo.extend(folders.into_iter().rev());
    }
    out
}

/// A path below `base` as a backup names it: its parts joined with "/" (os.path.relpath, then "/" for "\").
pub(crate) fn relative(path: &Path, base: &Path) -> String {
    let rel = path.strip_prefix(base).unwrap_or(path);
    rel.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect::<Vec<_>>().join("/")
}

/// os.path.splitext of a path on Windows: (all before the extension, the extension with its "."); the dots a file's
/// name starts with begin no extension (".hidden" has none).
pub(crate) fn splitext(p: &str) -> (&str, &str) {
    let start = p.rfind(['\\', '/']).map_or(0, |i| i + 1);
    match p.rfind('.') {
        Some(dot) if dot >= start && p[start..dot].chars().any(|c| c != '.') => (&p[..dot], &p[dot..]),
        _ => (p, ""),
    }
}

/// Whether two paths that both exist reach one file or folder (os.path.samefile): one reached by two paths (a
/// junction, a subst or mapped drive) has one final path. Two hard links of a file count as two files here, as two
/// files of the same bytes: a move then keeps one, as it keeps one of two equal files.
pub(crate) fn same_file(a: &Path, b: &Path) -> io::Result<bool> {
    let (fa, fb) = (fs::canonicalize(a).map_err(worded(Call::Windows, a))?, fs::canonicalize(b));
    let fb = fb.map_err(worded(Call::Windows, b))?;
    Ok(words::normcase(&fa.to_string_lossy()) == words::normcase(&fb.to_string_lossy()))
}

/// filecmp.cmp(a, b, shallow=False): two files (not folders) of the same size and the same bytes.
pub(crate) fn same_contents(a: &Path, b: &Path) -> io::Result<bool> {
    let ma = fs::metadata(a).map_err(worded(Call::Windows, a))?;
    let mb = fs::metadata(b).map_err(worded(Call::Windows, b))?;
    if !ma.is_file() || !mb.is_file() || ma.len() != mb.len() {
        return Ok(false);
    }
    let mut fa = File::open(a).map_err(worded(Call::Open, a))?;
    let mut fb = File::open(b).map_err(worded(Call::Open, b))?;
    // (filecmp's own block size)
    let (mut ba, mut bb) = (vec![0u8; 8192], vec![0u8; 8192]);
    loop {
        let na = read_full(&mut fa, &mut ba).map_err(worded(Call::Open, a))?;
        let nb = read_full(&mut fb, &mut bb).map_err(worded(Call::Open, b))?;
        if na != nb || ba[..na] != bb[..nb] {
            return Ok(false);
        }
        if na == 0 {
            return Ok(true);
        }
    }
}

/// As many bytes as fit, or all that are left.
fn read_full(f: &mut File, buf: &mut [u8]) -> io::Result<usize> {
    let mut n = 0;
    while n < buf.len() {
        match f.read(&mut buf[n..])? {
            0 => break,
            got => n += got,
        }
    }
    Ok(n)
}

/// A folder removed when it holds nothing (os.rmdir, its error passed over: a folder that still holds something, or
/// that Windows keeps, stays). A link to an empty folder goes, not the folder it leads to.
// (base has no os.rmdir yet: a file put into the folder between the look and the removal would go with it. Asked of
// the main session: base::files::remove_empty_folder, which Windows refuses for a folder that isn't empty)
pub(crate) fn remove_if_empty(folder: &Path) {
    if fs::read_dir(folder).is_ok_and(|mut entries| entries.next().is_none()) {
        let _ = files::remove_tree(folder);
    }
}

/// The error with Python's words (switcher::py::worded): those of open() or of Windows' own file calls, the file
/// named; an error that isn't Windows' (base's read-only refusal, the test guard's) keeps its own words.
pub(crate) fn worded(call: Call, path: &Path) -> impl FnOnce(io::Error) -> io::Error + '_ {
    switcher::py::worded(call, path)
}

/// The error of a rename (os.replace) with Python's words, both files named: "[WinError 5] Access is denied: 'a' ->
/// 'b'".
pub(crate) fn replace_worded<'a>(src: &'a Path, dst: &'a Path) -> impl FnOnce(io::Error) -> io::Error + 'a {
    move |e| match e.raw_os_error() {
        None => e,
        Some(_) => {
            let one = os_words(&e, Call::Windows, src);
            io::Error::new(e.kind(), format!("{one} -> {}", words::repr(&dst.to_string_lossy())))
        }
    }
}

/// An OSError's strerror as Python gave it: the words alone, without the error's number and file ("Permission
/// denied", "Access is denied"); an error that isn't Windows' gives its own words.
pub(crate) fn strerror(e: &io::Error, call: Call) -> String {
    if e.raw_os_error().is_none() {
        return e.to_string();
    }
    let full = os_words(e, call, Path::new(""));
    let words = full.split_once("] ").map_or(full.as_str(), |(_, w)| w);
    words.strip_suffix(": ''").unwrap_or(words).to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn python_s_rules() {
        assert_eq!(splitext("C:\\a.b\\name.txt"), ("C:\\a.b\\name", ".txt"));
        assert_eq!(splitext("C:\\a.b\\name"), ("C:\\a.b\\name", ""));
        assert_eq!(splitext("C:\\x\\.hidden"), ("C:\\x\\.hidden", ""));
        assert_eq!(splitext("C:\\x\\..x.y"), ("C:\\x\\..x", ".y"));
        assert_eq!(splitext("C:\\x\\a.b.c"), ("C:\\x\\a.b", ".c"));
        assert_eq!(relative(Path::new("C:\\t\\Sub\\x.txt"), Path::new("C:\\t")), "Sub/x.txt");
        let denied = io::Error::from_raw_os_error(5);
        assert_eq!(strerror(&denied, Call::Windows), "Access is denied");
        assert_eq!(strerror(&denied, Call::Open), "Permission denied");
        assert_eq!(strerror(&io::Error::other("test guard: x"), Call::Open), "test guard: x");
        let renamed = replace_worded(Path::new("C:\\a.part"), Path::new("C:\\a.zip"))(denied);
        assert_eq!(renamed.to_string(), "[WinError 5] Access is denied: 'C:\\\\a.part' -> 'C:\\\\a.zip'");
    }
}
