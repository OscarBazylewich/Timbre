//! Windows paths taken apart and joined as Python's ntpath did (Python 3.14.7, which 1.7.17 ran on), for the names
//! and folders the app works out from paths it was given: `splitroot` (the drive or share, and the root), `split`,
//! `basename` and `dirname`, `normpath`, `splitext` and `join`. Paths are text here, never looked at on the disk; "/"
//! counts as "\" and is kept as written (only normpath writes it "\").

fn is_sep(b: u8) -> bool {
    b == b'\\' || b == b'/'
}

/// os.path.splitroot: (drive or share, root, the rest): "C:" "\" "x\y"; "\\server\share" "\" "x"; "" "\" "x";
/// "C:" "" "x". "\\server\share", "\\?\UNC\server\share" and "\\.\device" are drives; "X:" is one when X is one
/// UTF-16 unit (Python's own C code reads UTF-16 units: the ":" after a character past U+FFFF isn't its second) and
/// not NUL.
pub fn splitroot(p: &str) -> (&str, &str, &str) {
    let b = p.as_bytes();
    if b.first().copied().is_some_and(is_sep) {
        if !b.get(1).copied().is_some_and(is_sep) {
            return ("", &p[..1], &p[1..]);
        }
        let unc = b.len() >= 8 && b[2] == b'?' && is_sep(b[3]) && b[4..7].eq_ignore_ascii_case(b"UNC") && is_sep(b[7]);
        let start = if unc { 8 } else { 2 };
        // (a separator is one byte that is never part of another character: its place is a character's edge)
        let next_sep = |from: usize| (from..b.len()).find(|&i| is_sep(b[i]));
        let Some(server_end) = next_sep(start) else { return (p, "", "") };
        let Some(share_end) = next_sep(server_end + 1) else { return (p, "", "") };
        return (&p[..share_end], &p[share_end..share_end + 1], &p[share_end + 1..]);
    }
    let mut chars = p.chars();
    if let (Some(first), Some(':')) = (chars.next(), chars.next())
        && first.len_utf16() == 1
        && first != '\0'
    {
        let drive = first.len_utf8() + 1;
        return if b.get(drive).copied().is_some_and(is_sep) {
            (&p[..drive], &p[drive..drive + 1], &p[drive + 1..])
        } else {
            (&p[..drive], "", &p[drive..])
        };
    }
    ("", "", p)
}

/// os.path.split: (the folder, the last name), the folder without the separators at its end (but its root's).
pub fn split(p: &str) -> (String, &str) {
    let (drive, root, rest) = splitroot(p);
    let cut = rest.bytes().rposition(is_sep).map_or(0, |i| i + 1);
    let head = rest[..cut].trim_end_matches(['\\', '/']);
    (format!("{drive}{root}{head}"), &rest[cut..])
}

/// os.path.basename: what comes after the last "\" or "/" (and after a drive: "C:x.txt" is "x.txt").
pub fn basename(p: &str) -> &str {
    split(p).1
}

/// os.path.dirname: everything before the last "\" or "/" (a path ending in one keeps all but that one).
pub fn dirname(p: &str) -> String {
    split(p).0
}

/// os.path.normpath: "/" made "\", empty and "." parts left out, each ".." taking the part before it away (a ".." at
/// a root goes; one with nothing before it on a path without a root stays), no "\" at the end (but a root's), "." for
/// nothing at all.
pub fn normpath(path: &str) -> String {
    let path = path.replace('/', "\\");
    let (drive, root, rest) = splitroot(&path);
    let mut parts: Vec<&str> = Vec::new();
    for part in rest.split('\\') {
        match part {
            "" | "." => {}
            ".." if parts.last().is_some_and(|last| *last != "..") => {
                parts.pop();
            }
            ".." if parts.is_empty() && !root.is_empty() => {}
            _ => parts.push(part),
        }
    }
    if drive.is_empty() && root.is_empty() && parts.is_empty() {
        return ".".to_owned();
    }
    format!("{drive}{root}{}", parts.join("\\"))
}

/// os.path.splitext: (the path without its extension, the extension with its "."): from the last "." of the last
/// name, unless only dots come before it in that name (".txt" and "..txt" have none). The drive is no name's start:
/// "C:x.txt" is "C:x" and ".txt", as Python has it.
pub fn splitext(p: &str) -> (&str, &str) {
    let name_start = p.bytes().rposition(is_sep).map_or(0, |i| i + 1);
    match p.rfind('.') {
        Some(dot) if dot >= name_start && p[name_start..dot].bytes().any(|c| c != b'.') => (&p[..dot], &p[dot..]),
        _ => (p, ""),
    }
}

/// os.path.join(a, b): b alone when it has a root of its own (on a's drive when it has none), b alone on another
/// drive, else b after a with one "\" between (none after a bare drive: "C:" and "x" make "C:x").
pub fn join(a: &str, b: &str) -> String {
    let (a_drive, a_root, a_rest) = splitroot(a);
    let (mut drive, mut root, mut rest) = (a_drive.to_owned(), a_root.to_owned(), a_rest.to_owned());
    let (b_drive, b_root, b_rest) = splitroot(b);
    if !b_root.is_empty() {
        if !b_drive.is_empty() || drive.is_empty() {
            drive = b_drive.to_owned();
        }
        root = b_root.to_owned();
        rest = b_rest.to_owned();
    } else if !b_drive.is_empty() && b_drive != drive && crate::words::lower(b_drive) != crate::words::lower(&drive) {
        drive = b_drive.to_owned();
        root = String::new();
        rest = b_rest.to_owned();
    } else {
        if !b_drive.is_empty() {
            drive = b_drive.to_owned();
        }
        if rest.bytes().next_back().is_some_and(|c| !is_sep(c)) {
            rest.push('\\');
        }
        rest.push_str(b_rest);
    }
    if !rest.is_empty() && root.is_empty() && drive.bytes().next_back().is_some_and(|c| c != b':' && !is_sep(c)) {
        return format!("{drive}\\{rest}");
    }
    format!("{drive}{root}{rest}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_as_ntpath_takes_them_apart() {
        assert_eq!(splitroot("C:/x"), ("C:", "/", "x"));
        assert_eq!(splitroot("//server/share/x"), ("//server/share", "/", "x"));
        assert_eq!(splitroot("\\\\?\\unc\\server\\share\\x"), ("\\\\?\\unc\\server\\share", "\\", "x"));
        assert_eq!(splitroot("\\\\?\\C:\\x"), ("\\\\?\\C:", "\\", "x"));
        assert_eq!(splitroot("\\\\\\x"), ("\\\\\\x", "", ""));
        // (a character past U+FFFF is two UTF-16 units: its ":" is the third)
        assert_eq!(splitroot("\u{1F600}:x"), ("", "", "\u{1F600}:x"));
        assert_eq!(splitroot("\u{e9}:x"), ("\u{e9}:", "", "x"));
        assert_eq!(split("C:\\a\\\\b.txt"), ("C:\\a".to_owned(), "b.txt"));
        assert_eq!(basename("\\\\server\\share"), "");
        assert_eq!(dirname("\\\\server\\share\\x"), "\\\\server\\share\\");
        assert_eq!(normpath("//server/share/../x"), "\\\\server\\share\\x");
        assert_eq!(splitext("C:x.txt"), ("C:x", ".txt"));
        assert_eq!(splitext("a.b/c"), ("a.b/c", ""));
        assert_eq!(join("C:", "x"), "C:x");
        assert_eq!(join("\\\\server\\share", "x"), "\\\\server\\share\\x");
        assert_eq!(join("C:\\conf", "C:x"), "C:\\conf\\x");
        assert_eq!(join("", "x"), "x");
    }
}
