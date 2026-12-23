//! Equalizer APO's side (app\switcher\apo.py): its config folder, Timbre's file there, and the one line in
//! config.txt that brings it in.
//!
//! Timbre keeps what it writes in one folder inside APO's config folder ("Timbre\"): the profiles
//! (copies of your EQ files, in "profiles\") and switcher.txt, with a "Device:" section per device and the profile
//! chosen for it:
//!
//! ```text
//! Device: {d3bfcd09-14ce-41c7-b4f5-e83278716021}
//! Include: profiles\EarPods.txt
//! ```
//!
//! APO applies the lines after "Device:" only while sound plays through a device it names, so plugging a device in
//! switches its EQ with nothing else running. The file ends with "Device: all", so whatever comes after it in
//! config.txt applies to every device again, as before. config.txt gets one line, "Include:
//! Timbre\switcher.txt" (APO reads an Include relative to the file it's in), and APO applies a change to a file in its
//! config folder at once: switching is writing switcher.txt again.
//!
//! Lines already on in config.txt (an Include of an EQ file, filters, a pre-amp) apply to every device on top of
//! Timbre's. Setting up turns them off with "# (Timbre) " in front, after keeping a copy of config.txt;
//! removing Timbre from APO turns them on again and takes its line out. config.txt keeps its own encoding and
//! line ends; the copy is its bytes, made once and never replaced.
//!
//! The app was called AutoEQ Studio up to 1.7.17, and so were its folder, its line and its mark there. On a PC that had
//! it they stay in use as they are (`OLD`, chosen for all of the app's folders at once by base::places): what plays is
//! never moved, and 1.7.17 finds its own names if you go back to it. A line of the other name is never left on.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::time::SystemTime;

use base::files::{self, Encoding, Errors, Newline, TextOptions};
use base::words::{self, SPACE_CLASS as S};
use eqtext::py::{ci, splitlines};
use regex::Regex;

use crate::py::{self, Call, worded};

/// What the app calls its own things in APO's config folder.
#[derive(Debug, PartialEq, Eq)]
pub struct Names {
    /// Its folder.
    pub folder: &'static str,
    /// Its line in config.txt.
    pub line: &'static str,
    /// What a line of config.txt that Set up turned off starts with.
    pub off_mark: &'static str,
    /// The file with config.txt's bytes before the first Set up.
    pub backup: &'static str,
}
pub const NEW: Names = Names {
    folder: "Timbre",
    line: "Include: Timbre\\switcher.txt",
    off_mark: "# (Timbre) ",
    backup: "config.txt.timbre-backup",
};
/// Up to 1.7.17.
pub const OLD: Names = Names {
    folder: "AutoEQ Studio",
    line: "Include: AutoEQ Studio\\switcher.txt",
    off_mark: "# (AutoEQ Studio) ",
    backup: "config.txt.autoeq-studio-backup",
};
pub const SWITCHER: &str = "switcher.txt";
pub const PROFILES: &str = "profiles";
/// A profile file of versions before 1.7.16, an EQ tried on a device for a few minutes: a start removes it, a backup
/// leaves it out.
pub const OLD_TRIAL_FILE: &str = "_trying.txt";
/// The largest EQ file that Set up offers as a profile.
const REFERENCED_LIMIT: usize = 2_000_000;

/// Windows' words of the files names that its kernel keeps for devices (textfile.RESERVED).
pub(crate) const RESERVED: &[&str] = &[
    "CON", "PRN", "AUX", "NUL", "CONIN$", "CONOUT$", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9", "COM¹", "COM²", "COM³", "LPT¹",
    "LPT²", "LPT³",
];

/// The app's line in config.txt under `names`, in any case, with \ or /, with spaces around the colon and at the ends.
fn line_of(names: &Names) -> Regex {
    let (include, folder, file) = (ci("Include"), ci(names.folder), ci(SWITCHER));
    Regex::new(&format!(r"^[{S}]*{include}[{S}]*:[{S}]*{folder}[\\/]{file}[{S}]*$")).expect("a valid pattern")
}
static NEW_LINE: LazyLock<Regex> = LazyLock::new(|| line_of(&NEW));
static OLD_LINE: LazyLock<Regex> = LazyLock::new(|| line_of(&OLD));
/// An Include, on or off: "# Include: x.txt", and "# (EQ Switcher) Include: x.txt" (a line another app turned off).
static INCLUDE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(r"^[{S}]*#*[{S}]*(?:\([^)]*\)[{S}]*)?{}[{S}]*:[{S}]*(.+?)[{S}]*$", ci("Include")))
        .expect("a valid pattern")
});
static DEVICE_ID: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\{?[0-9A-Za-z][0-9A-Za-z.\-]{0,100}\}?$").expect("a valid pattern"));

/// Whether a line of config.txt is the app's, under its new name or its old one.
pub fn is_ours(line: &str) -> bool {
    NEW_LINE.is_match(line) || OLD_LINE.is_match(line)
}

/// A line of config.txt without the mark that Set up turned it off with (the new name's or the old one's).
fn unmarked(line: &str) -> &str {
    [NEW.off_mark, OLD.off_mark].iter().find_map(|mark| line.strip_prefix(mark)).unwrap_or(line)
}

/// A device's id as Windows gives it ("{d3bfcd09-...}"): letters, digits, dots and dashes in its braces, beginning
/// with a letter or digit (Benchmark takes "-..." as an option of its own).
pub fn device_id_ok(guid: &str) -> bool {
    DEVICE_ID.is_match(guid)
}

/// A profile's file as the app names it: a file name ending in .txt, in the profiles folder itself (no folder, no
/// drive, no stream, no control character, no device name of Windows'): a name from settings that a backup or EQ
/// Switcher brought.
pub fn plain_profile_file(name: &str) -> bool {
    let bad = |c: char| "\\/:*?\"<>|".contains(c) || c < ' ' || matches!(c, '\x7f' | '\u{2028}' | '\u{2029}');
    if !words::lower(name).ends_with(".txt") || name.trim_matches(['.', ' ']).is_empty() || name.chars().any(bad) {
        return false;
    }
    let stem = &name[..name.len() - 4];
    let first = stem.split('.').next().unwrap_or("");
    !RESERVED.contains(&words::upper(words::strip(first)).as_str())
}

/// One device's part of switcher.txt.
#[derive(Clone, Debug, PartialEq)]
pub struct Section {
    /// Windows' name of the device ("Headset (EarPods)").
    pub label: String,
    /// Every endpoint id seen for it.
    pub guids: Vec<String>,
    /// The profile's file in profiles\ that plays, or none (off).
    pub file: Option<String>,
    /// A pre-amp in dB before the profile (its profiles at the same loudness), or alone with no profile ("off" at the
    /// loudness of the EQ): under 0.05 dB, no line.
    pub preamp: f64,
}

const HEAD: &str =
    "# (this file is written again each time). APO applies the lines after \"Device:\" only on that device.";
const TAIL: &str = "# everything after this in config.txt applies to every device again";

/// switcher.txt for these sections, with Windows' line ends. Each part is checked where it is written: a line break in
/// a device's name, an id or a file name from the settings, a backup or EQ Switcher's, began a line of APO's own (one
/// that loads a plug-in, say).
///
/// Its first line names the app as `names` do: over 1.7.17 the file stays byte for byte what 1.7.17 wrote, so the first
/// start writes nothing and APO loads nothing again.
pub fn switcher_text(sections: &[Section], names: &Names) -> String {
    let app = names.folder;
    let first = format!("# Written by {app}: one section per device, with the EQ chosen for it. Change it in {app}");
    let mut out: Vec<String> = vec![first, HEAD.to_owned(), String::new()];
    for s in sections {
        let guids: Vec<&String> = s.guids.iter().filter(|g| device_id_ok(g)).collect();
        let file = s.file.as_deref().filter(|f| plain_profile_file(f));
        if guids.is_empty() {
            continue;
        }
        let label: String = s
            .label
            .chars()
            .map(|c| if c < ' ' || matches!(c, '\x7f' | '\u{2028}' | '\u{2029}') { ' ' } else { c })
            .collect();
        let shown = file.map_or_else(|| "off".to_owned(), |f| f[..f.len() - 4].to_owned());
        out.push(format!("# {label}: {shown}"));
        // (each id as Windows names it, "{…}": APO compares whole words with "<device> <connection> <id>", so an id
        // without its { } never matches: seen in APO's Benchmark.exe trace, 2026-10-05)
        let ids: Vec<String> = guids.iter().map(|g| format!("{{{}}}", g.trim_matches(['{', '}']))).collect();
        out.push(format!("Device: {}", ids.join("; ")));
        if s.preamp.abs() >= 0.05 {
            out.push(format!("Preamp: {:.1} dB", s.preamp));
        }
        if let Some(f) = file {
            out.push(format!("Include: {PROFILES}\\{f}"));
        }
        out.push(String::new());
    }
    out.extend([TAIL.to_owned(), "Device: all".to_owned(), String::new()]);
    out.join("\r\n")
}

/// The words of a call that needs APO's folder when there is none (Settings' own words for it).
fn no_apo() -> io::Error {
    io::Error::new(io::ErrorKind::NotFound, "Equalizer APO isn't installed, or its config folder couldn't be found")
}

/// Equalizer APO's folders: its config folder (none when APO isn't installed) and its install folder.
#[derive(Clone, Debug, PartialEq)]
pub struct Apo {
    pub config: Option<PathBuf>,
    pub install: Option<PathBuf>,
    /// What the app calls its own things there (`named`).
    names: &'static Names,
}

impl Default for Apo {
    fn default() -> Apo {
        Apo::new(None, None)
    }
}

impl Apo {
    /// An empty path counts as none. The app's names in it are Timbre's.
    pub fn new(config: Option<PathBuf>, install: Option<PathBuf>) -> Apo {
        let given = |p: Option<PathBuf>| p.filter(|p| !p.as_os_str().is_empty());
        Apo { config: given(config), install: given(install), names: &NEW }
    }

    /// The same folders, with 1.7.17's names where the app's folders have them (Places::old_name).
    pub fn named(self, old: bool) -> Apo {
        Apo { names: if old { &OLD } else { &NEW }, ..self }
    }

    /// What the app calls its own things in this config folder.
    pub fn names(&self) -> &'static Names {
        self.names
    }

    /// The config folder, or nothing (paths under it are then relative, as Python's os.path.join("", …) made them).
    fn folder(&self) -> PathBuf {
        self.config.clone().unwrap_or_default()
    }

    /// APO counts as found only when its config folder holds config.txt.
    pub fn found(&self) -> bool {
        self.config.is_some() && self.config_txt().is_file()
    }

    pub fn config_txt(&self) -> PathBuf {
        self.folder().join("config.txt")
    }

    /// Timbre's own folder in APO's config folder.
    pub fn own(&self) -> PathBuf {
        self.folder().join(self.names.folder)
    }

    pub fn profiles(&self) -> PathBuf {
        self.own().join(PROFILES)
    }

    /// APO's Configurator (where you tick the devices APO is installed on), or none. Its file is DeviceSelector.exe in
    /// APO 1.3 and later (the Start menu still calls it Configurator), Configurator.exe before.
    pub fn configurator(&self) -> Option<PathBuf> {
        let install = self.install.as_ref()?;
        ["DeviceSelector.exe", "Configurator.exe"].iter().map(|name| install.join(name)).find(|exe| exe.is_file())
    }

    /// Can this Windows user write in APO's config folder? A probe file made and removed (APO's installer lets every
    /// user, usually). APO watches its folder, so the screens ask only when a window shows and after an APO change.
    pub fn writable(&self) -> bool {
        let Some(config) = &self.config else { return false };
        let probe = config.join(format!(".timbre-probe-{}", std::process::id()));
        match files::open_exclusive(&probe) {
            Ok(held) => {
                drop(held);
                files::remove_file(&probe).is_ok()
            }
            Err(_) => false,
        }
    }

    // ---------------------------------------------------------------- config.txt

    /// config.txt's text in any encoding ("" when APO isn't found).
    pub fn read_config(&self) -> io::Result<String> {
        if !self.found() {
            return Ok(String::new());
        }
        let path = self.config_txt();
        files::read(&path).map_err(worded(Call::Open, &path))
    }

    /// Whether config.txt has a line of the app's under either name, on or turned off by the version with the other one.
    pub fn any_line_of_ours(&self) -> io::Result<bool> {
        Ok(splitlines(&self.read_config()?).into_iter().any(|l| is_ours(unmarked(l))))
    }

    /// Whether config.txt has the line that brings in the file this app writes (a line under the other name wouldn't).
    pub fn includes_studio(&self) -> io::Result<bool> {
        let line = if *self.names == OLD { &OLD_LINE } else { &NEW_LINE };
        Ok(splitlines(&self.read_config()?).into_iter().any(|l| line.is_match(l)))
    }

    /// config.txt's lines that are on and aren't Timbre's: they'd apply to every device on top of it.
    pub fn others_on(text: &str) -> Vec<String> {
        splitlines(text)
            .into_iter()
            .filter(|line| {
                let s = words::strip(line);
                !s.is_empty() && !s.starts_with('#') && !is_ours(line)
            })
            .map(|line| words::strip(line).to_owned())
            .collect()
    }

    /// The EQ files config.txt includes, on or off ("# Include: x.txt"), that are in APO's config folder: the ones you
    /// switched by hand, offered as profiles when setting up. Never one outside that folder (an Include of
    /// \\server\share\x.txt made Setting up connect to that server), nor a file that isn't an EQ (EQ Switcher's
    /// per-device file, say) or is over 2 MB.
    pub fn referenced_files(&self) -> io::Result<Vec<PathBuf>> {
        let text = self.read_config()?;
        let folder = self.folder();
        let config = folder.to_string_lossy();
        let mut out: Vec<String> = Vec::new();
        for line in splitlines(&text) {
            let line = unmarked(line);
            let Some(m) = INCLUDE.captures(line) else { continue };
            if is_ours(&format!("Include: {}", &m[1])) {
                continue;
            }
            let path = py::nt_join(&config, words::strip(&m[1]).trim_matches('"'));
            if !files::inside(Path::new(&path), &folder) || path.starts_with("\\\\") || path.starts_with("//") {
                continue;
            }
            let normcase = words::normcase(&path);
            if !Path::new(&path).is_file() || out.iter().any(|o| words::normcase(o) == normcase) {
                continue;
            }
            let eq = files::read_limited(Path::new(&path), REFERENCED_LIMIT).ok().map(|t| eqtext::summary(&t).is_ok());
            if eq == Some(true) {
                out.push(path);
            }
        }
        Ok(out.into_iter().map(PathBuf::from).collect())
    }

    /// config.txt written back in the encoding it has (UTF-16 with its mark, UTF-8 with or without its mark, or
    /// Notepad's ANSI), its line ends as they are in the text.
    fn write_config(&self, text: &str) -> io::Result<()> {
        let path = self.config_txt();
        let encoding = files::encoding_of(&path, Encoding::Utf8);
        let opts = TextOptions { encoding, newline: Newline::Keep, errors: Errors::Strict };
        files::write_text(&path, text, &opts).map_err(worded(Call::Windows, &path))
    }

    /// Set up: keep a copy of config.txt (the first one is never replaced), turn its other lines off (turn_off), and
    /// add Timbre's line at the end. Returns the lines turned off.
    pub fn install_line(&self, turn_off: bool) -> io::Result<Vec<String>> {
        let config = self.config.as_ref().ok_or_else(no_apo)?;
        let text = self.read_config()?;
        let backup = config.join(self.names.backup);
        if !backup.exists() {
            let path = self.config_txt();
            let raw = std::fs::read(&path).map_err(worded(Call::Open, &path))?;
            files::write_atomic(&backup, &raw).map_err(worded(Call::Windows, &backup))?;
        }
        let nl = if text.contains("\r\n") { "\r\n" } else { "\n" };
        let (mut lines, mut off) = (Vec::new(), Vec::new());
        for line in splitlines(&text) {
            // (its own line under the other name too, on or turned off by the version with that name)
            if is_ours(unmarked(line)) {
                continue;
            }
            let s = words::strip(line);
            if turn_off && !s.is_empty() && !s.starts_with('#') {
                off.push(s.to_owned());
                lines.push(format!("{}{line}", self.names.off_mark));
            } else {
                lines.push(line.to_owned());
            }
        }
        while lines.last().is_some_and(|l| words::strip(l).is_empty()) {
            lines.pop();
        }
        lines.push(self.names.line.to_owned());
        self.write_config(&format!("{}{nl}", lines.join(nl)))?;
        Ok(off)
    }

    /// Remove Timbre from APO: its line out, and the lines it turned off on again (only those that begin
    /// exactly with its mark: a line you indented or edited stays off).
    pub fn remove_line(&self) -> io::Result<()> {
        if self.config.is_none() {
            return Err(no_apo());
        }
        let text = self.read_config()?;
        let nl = if text.contains("\r\n") { "\r\n" } else { "\n" };
        let lines: Vec<&str> = splitlines(&text).into_iter().map(unmarked).filter(|line| !is_ours(line)).collect();
        self.write_config(&format!("{}{}", lines.join(nl), if lines.is_empty() { "" } else { nl }))
    }

    // ---------------------------------------------------------------- Timbre's file

    /// Write switcher.txt when its text changed (APO reloads it at each write). Returns whether it was written.
    pub fn write_switcher(&self, sections: &[Section]) -> io::Result<bool> {
        let text = switcher_text(sections, self.names);
        let path = self.own().join(SWITCHER);
        if files::read(&path).is_ok_and(|now| now == text) {
            return Ok(false);
        }
        let profiles = self.profiles();
        files::make_folder(&profiles).map_err(worded(Call::Windows, &profiles))?;
        let opts = TextOptions { encoding: Encoding::Utf8, newline: Newline::Keep, errors: Errors::Strict };
        files::write_text(&path, &text, &opts).map_err(worded(Call::Windows, &path))?;
        // APO reloads when it sees a file in its folder written; writing the temporary file can tell it before the
        // rename puts the new text in place. Touching the file afterwards tells it again, with the text there.
        let now = SystemTime::now();
        files::set_times(&path, now, now).map_err(worded(Call::Windows, &path))?;
        Ok(true)
    }
}
