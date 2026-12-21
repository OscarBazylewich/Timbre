//! Equalizer APO's side (app\switcher\apo.py): its config folder, AutoEQ Studio's file there, and the one line in
//! config.txt that brings it in.
//!
//! AutoEQ Studio keeps what it writes in one folder inside APO's config folder ("AutoEQ Studio\"): the profiles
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
//! config.txt applies to every device again, as before. config.txt gets one line, "Include: AutoEQ
//! Studio\switcher.txt" (APO reads an Include relative to the file it's in), and APO applies a change to a file in its
//! config folder at once: switching is writing switcher.txt again.
//!
//! Lines already on in config.txt (an Include of an EQ file, filters, a pre-amp) apply to every device on top of
//! AutoEQ Studio's. Setting up turns them off with "# (AutoEQ Studio) " in front, after keeping a copy of config.txt;
//! removing AutoEQ Studio from APO turns them on again and takes its line out. config.txt keeps its own encoding and
//! line ends; the copy is its bytes, made once and never replaced.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::time::SystemTime;

use base::files::{self, Encoding, Errors, Newline, TextOptions};
use base::words::{self, SPACE_CLASS as S};
use eqtext::py::{ci, splitlines};
use regex::Regex;

use crate::py::{self, Call, worded};

/// AutoEQ Studio's own folder in APO's config folder.
pub const OWN: &str = "AutoEQ Studio";
pub const SWITCHER: &str = "switcher.txt";
pub const PROFILES: &str = "profiles";
pub const INCLUDE_LINE: &str = "Include: AutoEQ Studio\\switcher.txt";
/// What a line of config.txt that Set up turned off starts with.
pub const OFF_MARK: &str = "# (AutoEQ Studio) ";
/// config.txt's bytes before the first Set up.
pub const BACKUP: &str = "config.txt.autoeq-studio-backup";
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

/// AutoEQ Studio's line in config.txt, in any case, with \ or /, with spaces around the colon and at the ends.
static OURS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(
        r"^[{S}]*{}[{S}]*:[{S}]*{}[\\/]{}[{S}]*$",
        ci("Include"),
        ci("AutoEQ Studio"),
        ci("switcher.txt")
    ))
    .expect("a valid pattern")
});
/// An Include, on or off: "# Include: x.txt", and "# (EQ Switcher) Include: x.txt" (a line another app turned off).
static INCLUDE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(r"^[{S}]*#*[{S}]*(?:\([^)]*\)[{S}]*)?{}[{S}]*:[{S}]*(.+?)[{S}]*$", ci("Include")))
        .expect("a valid pattern")
});
static DEVICE_ID: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\{?[0-9A-Za-z][0-9A-Za-z.\-]{0,100}\}?$").expect("a valid pattern"));

/// Whether a line of config.txt is AutoEQ Studio's.
pub fn is_ours(line: &str) -> bool {
    OURS.is_match(line)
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

const HEAD: [&str; 2] = [
    "# Written by AutoEQ Studio: one section per device, with the EQ chosen for it. Change it in AutoEQ Studio",
    "# (this file is written again each time). APO applies the lines after \"Device:\" only on that device.",
];
const TAIL: &str = "# everything after this in config.txt applies to every device again";

/// switcher.txt for these sections, with Windows' line ends. Each part is checked where it is written: a line break in
/// a device's name, an id or a file name from the settings, a backup or EQ Switcher's, began a line of APO's own (one
/// that loads a plug-in, say).
pub fn switcher_text(sections: &[Section]) -> String {
    let mut out: Vec<String> = vec![HEAD[0].to_owned(), HEAD[1].to_owned(), String::new()];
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
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Apo {
    pub config: Option<PathBuf>,
    pub install: Option<PathBuf>,
}

impl Apo {
    /// An empty path counts as none.
    pub fn new(config: Option<PathBuf>, install: Option<PathBuf>) -> Apo {
        let given = |p: Option<PathBuf>| p.filter(|p| !p.as_os_str().is_empty());
        Apo { config: given(config), install: given(install) }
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

    /// AutoEQ Studio's own folder in APO's config folder.
    pub fn own(&self) -> PathBuf {
        self.folder().join(OWN)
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
        let probe = config.join(format!(".autoeq-studio-probe-{}", std::process::id()));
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

    pub fn includes_studio(&self) -> io::Result<bool> {
        Ok(splitlines(&self.read_config()?).into_iter().any(is_ours))
    }

    /// config.txt's lines that are on and aren't AutoEQ Studio's: they'd apply to every device on top of it.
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
            let line = line.strip_prefix(OFF_MARK).unwrap_or(line);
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
    /// add AutoEQ Studio's line at the end. Returns the lines turned off.
    pub fn install_line(&self, turn_off: bool) -> io::Result<Vec<String>> {
        let config = self.config.as_ref().ok_or_else(no_apo)?;
        let text = self.read_config()?;
        let backup = config.join(BACKUP);
        if !backup.exists() {
            let path = self.config_txt();
            let raw = std::fs::read(&path).map_err(worded(Call::Open, &path))?;
            files::write_atomic(&backup, &raw).map_err(worded(Call::Windows, &backup))?;
        }
        let nl = if text.contains("\r\n") { "\r\n" } else { "\n" };
        let (mut lines, mut off) = (Vec::new(), Vec::new());
        for line in splitlines(&text) {
            if is_ours(line) {
                continue;
            }
            let s = words::strip(line);
            if turn_off && !s.is_empty() && !s.starts_with('#') {
                off.push(s.to_owned());
                lines.push(format!("{OFF_MARK}{line}"));
            } else {
                lines.push(line.to_owned());
            }
        }
        while lines.last().is_some_and(|l| words::strip(l).is_empty()) {
            lines.pop();
        }
        lines.push(INCLUDE_LINE.to_owned());
        self.write_config(&format!("{}{nl}", lines.join(nl)))?;
        Ok(off)
    }

    /// Remove AutoEQ Studio from APO: its line out, and the lines it turned off on again (only those that begin
    /// exactly with its mark: a line you indented or edited stays off).
    pub fn remove_line(&self) -> io::Result<()> {
        if self.config.is_none() {
            return Err(no_apo());
        }
        let text = self.read_config()?;
        let nl = if text.contains("\r\n") { "\r\n" } else { "\n" };
        let lines: Vec<&str> = splitlines(&text)
            .into_iter()
            .filter(|line| !is_ours(line))
            .map(|line| line.strip_prefix(OFF_MARK).unwrap_or(line))
            .collect();
        self.write_config(&format!("{}{}", lines.join(nl), if lines.is_empty() { "" } else { nl }))
    }

    // ---------------------------------------------------------------- AutoEQ Studio's file

    /// Write switcher.txt when its text changed (APO reloads it at each write). Returns whether it was written.
    pub fn write_switcher(&self, sections: &[Section]) -> io::Result<bool> {
        let text = switcher_text(sections);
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
