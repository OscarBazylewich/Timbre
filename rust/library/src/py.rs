//! Python's rules that This PC's folders and names follow: os.path.expandvars and expanduser as Windows' Python has
//! them (a folder chosen in Sources may be written "%USERPROFILE%\Music" or "~\Music"), and inputs.py's CHANNEL_RE.

use std::sync::LazyLock;

use base::ntpath;
use base::words::SPACE_CLASS as S;
use regex::{Captures, Regex};

/// ntpath's _varpattern (re.ASCII: \w is [A-Za-z0-9_]): a quoted part, %name% or %%, $name, ${name} or $$.
static VARS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"'[^']*'?|%(%|[^%]*%?)|\$(\$|[-A-Za-z0-9_]+|\{[^}]*\}?)").expect("ntpath's _varpattern")
});

/// os.path.expandvars: $name, ${name} and %name% made the variable's value (`lookup` answers a variable as Windows'
/// os.environ does, its name in any case); a variable that isn't set, a part in single quotes and an unended form
/// stay as written; "$$" and "%%" are "$" and "%".
pub fn expandvars(path: &str, lookup: &dyn Fn(&str) -> Option<String>) -> String {
    if !path.contains('$') && !path.contains('%') {
        return path.to_owned();
    }
    VARS.replace_all(path, |m: &Captures| {
        let whole = m[0].to_owned();
        let (name, percent) = match (m.get(1), m.get(2)) {
            (Some(p), _) => (p.as_str(), true),
            (None, Some(d)) => (d.as_str(), false),
            (None, None) => return whole,
        };
        let name = if percent {
            if name == "%" {
                return "%".to_owned();
            }
            match name.strip_suffix('%') {
                Some(n) => n,
                None => return whole,
            }
        } else {
            if name == "$" {
                return "$".to_owned();
            }
            match name.strip_prefix('{') {
                Some(inner) => match inner.strip_suffix('}') {
                    Some(n) => n,
                    None => return whole,
                },
                None => name,
            }
        };
        lookup(name).unwrap_or(whole)
    })
    .into_owned()
}

/// os.path.expanduser: a leading "~" made the home (USERPROFILE, else HOMEDRIVE and HOMEPATH); "~name" a folder
/// beside the home when the home's folder is named for USERNAME; otherwise the path as it is.
pub fn expanduser(path: &str, lookup: &dyn Fn(&str) -> Option<String>) -> String {
    let Some(rest) = path.strip_prefix('~') else { return path.to_owned() };
    let user_len = rest.find(['\\', '/']).unwrap_or(rest.len());
    let (user, tail) = rest.split_at(user_len);
    let mut home = match lookup("USERPROFILE") {
        Some(h) => h,
        None => match lookup("HOMEPATH") {
            Some(p) => ntpath::join(&lookup("HOMEDRIVE").unwrap_or_default(), &p),
            None => return path.to_owned(),
        },
    };
    if !user.is_empty() {
        let current = lookup("USERNAME");
        if current.as_deref() != Some(user) {
            if current.as_deref() != Some(ntpath::basename(&home)) {
                return path.to_owned();
            }
            home = ntpath::join(&ntpath::dirname(&home), user);
        }
    }
    format!("{home}{tail}")
}

/// inputs.CHANNEL_RE, as store::inputs has it for the regex crate (Python's white space for \s; the two letters
/// Python's ignore-case also matches to "i"): "GATe Wide L1", "HD600_R", "X (Left)" give the device's part first.
static CHANNEL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(r"(?i)^(.*?)[{S}_-]+(?:\(|\[)?(L|R|Left|R[iİı]ght)(?:\)|\])?[{S}_-]*(\d{{0,2}})$"))
        .expect("CHANNEL_RE")
});

/// The device's part of a file's stem when it ends in a channel and seating ("GATe Wide" of "GATe Wide L1"), as it is
/// (not stripped); None when it doesn't.
pub(crate) fn channel_device(stem: &str) -> Option<&str> {
    CHANNEL.captures(stem).and_then(|c| c.get(1)).map(|m| m.as_str())
}

/// re.fullmatch(r"targets?", part, re.IGNORECASE): a folder named "Target" or "Targets" in any case ("ſ" counts as
/// "s", as Python's ignore-case has it).
static TARGETS_FOLDER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^targets?$").expect("the targets folder's name"));

pub(crate) fn is_targets_folder(part: &str) -> bool {
    TARGETS_FOLDER.is_match(part)
}
