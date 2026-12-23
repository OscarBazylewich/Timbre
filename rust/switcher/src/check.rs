//! Does the EQ apply? (app\switcher\check.py, and the words of ui\devices_screen.py's line and Check again.) Equalizer
//! APO's own Benchmark tool (Benchmark.exe, in APO's install folder) is asked, read only, what the real configuration
//! does for one device: which sections match it and which files it loads. Its words, said plainly: Timbre's
//! file read or not (config.txt's line), this device found in it, the EQ chosen for it loaded or not, and what
//! config.txt loads for every device on top. winsys runs Benchmark (no window, in a temporary folder, at most
//! BENCHMARK_SECONDS); what it needs and what its lines mean are here.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::time::SystemTime;

use base::words::SPACE_CLASS as S;
use eqtext::py::splitlines;
use regex::Regex;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::apo::{Apo, SWITCHER, device_id_ok};
use crate::devices::{ACTIVE, Device, Endpoint, HANDS_FREE};
use crate::py::{basename, same_path};
use crate::state::{Switcher, text_of};

/// What Benchmark's lines say.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
pub struct Found {
    /// The configuration files it loaded, in its order.
    pub loaded: Vec<String>,
    /// The device patterns of the sections that matched the device ("all" left out).
    pub matched: Vec<String>,
}

/// The longest wait for Benchmark, in seconds.
pub const BENCHMARK_SECONDS: u64 = 60;
/// The start of the name of the temporary folder Benchmark writes its test sound in.
pub const TEMP_PREFIX: &str = "aeqstudio-check-";

/// The device's line while APO is asked.
pub const CHECKING: &str = "Checking Equalizer APO…";
/// The device's line when Windows doesn't list it now.
pub const NOT_CONNECTED: &str = "Not connected: connect this device to check its EQ";
/// Check again's bubble when Windows doesn't list the device.
pub const NOT_FOUND: &str = "Device not found in Windows. Connect it first.";
/// Benchmark refused for a device id that isn't one Windows gives (Benchmark takes "-…" as an option of its own).
pub const ID_REFUSED: &str = "This device's id isn't one Windows gives. Remove the device and connect it again.";
pub const NO_BENCHMARK: &str = "Benchmark tool not found. Install Equalizer APO 1.3 or newer.";

const NOT_LOADING: &str = "Equalizer APO isn't linked to Timbre. Click Add Timbre to APO at the top of \
                           Devices.";
/// (config.txt has the line: it stands after a "Device:" or "If:" that leaves this device out. At the top nothing does,
/// and switcher.txt ends with "Device: all", so the lines after it apply as before. The line is named as it stands there,
/// under the old name on a PC that had 1.7.17)
fn skipped(apo: &Apo) -> String {
    let line = apo.names().folder;
    format!("Equalizer APO skips {line}'s line in config.txt for this device. Move it to the top of the file.")
}
const NO_SECTION: &str =
    "No APO section for this device: APO reads Timbre's config, but doesn't apply EQ to this device";
const OFF: &str = "EQ is off for this device (APO sees its section with no active profile)";
const NOT_ON_DEVICE: &str = "Equalizer APO isn't installed on this device, so EQ won't apply. Enable it in APO \
                             Configurator, then restart Windows.";

static LOADED: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(&format!("Loading configuration from (.+?)[{S}]*$")).expect("a valid pattern"));
static MATCHED: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"Matching pattern "(.*?)" with device"#).expect("a valid pattern"));
/// A name in “ ” within an answer (a profile's name, kept whole on the line).
static QUOTED: LazyLock<Regex> = LazyLock::new(|| Regex::new("“[^”]*”").expect("a valid pattern"));
/// A closing "(…)" remark, with a period after it.
static REMARK: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(&format!(r"[{S}]*\([^()]*\)\.?$")).expect("a valid pattern"));

/// Benchmark's -v lines read: the files loaded, the sections matched.
pub fn parse(out: &str) -> Found {
    let mut found = Found::default();
    for line in splitlines(out) {
        if let Some(m) = LOADED.captures(line) {
            found.loaded.push(m[1].to_owned());
        }
        if let Some(m) = MATCHED.captures(line)
            && base::words::strip(&m[1]) != "all"
        {
            found.matched.push(m[1].to_owned());
        }
    }
    found
}

/// Benchmark for one device's endpoint, before anything runs: its exe, or why it can't be asked (an id Windows doesn't
/// give, no Benchmark.exe: APO older than 1.3).
pub fn benchmark(apo: &Apo, guid: &str) -> io::Result<PathBuf> {
    if !device_id_ok(guid) {
        return Err(io::Error::other(ID_REFUSED));
    }
    match apo.install.as_ref().map(|install| install.join("Benchmark.exe")) {
        Some(exe) if exe.is_file() => Ok(exe),
        _ => Err(io::Error::other(NO_BENCHMARK)),
    }
}

/// Benchmark's arguments: the endpoint, its trace (-v), no pause at the end, one second of test sound written to
/// `wav` (in a temporary folder).
pub fn benchmark_args(guid: &str, wav: &Path) -> Vec<String> {
    ["--guid", guid, "-v", "--nopause", "-l", "1", "-o"]
        .iter()
        .map(|a| (*a).to_owned())
        .chain(std::iter::once(wav.to_string_lossy().into_owned()))
        .collect()
}

/// What Benchmark found, from what it wrote to its output and to its errors.
pub fn benchmark_found(stdout: &str, stderr: &str) -> Found {
    parse(&format!("{stdout}\n{stderr}"))
}

/// The plain words for what Benchmark found: (ok, the words). On a device without APO (`apo_on_device` false) the
/// words say so too and it is not ok; `said_on_card`: the device's card says that already (its own warning bar), so
/// that sentence is left out, ok is the configuration's own (the owner, 2026-11-25), and an EQ that is loaded "will
/// apply when APO is enabled" there (2026-12-22).
pub fn explain(
    apo: &Apo,
    found: &Found,
    profile_name: Option<&str>,
    profile_file: Option<&Path>,
    apo_on_device: bool,
    said_on_card: bool,
) -> (bool, String) {
    let same = |a: &str, b: &Path| same_path(Path::new(a), b);
    let ours = apo.own().join(SWITCHER);
    let name = profile_name.filter(|n| !n.is_empty());
    let file = profile_file.filter(|f| !f.as_os_str().is_empty());
    let loads = |p: &Path| found.loaded.iter().any(|f| same(f, p));
    let (mut lines, mut ok) = (Vec::new(), false);
    if !loads(&ours) {
        let linked = apo.includes_studio().unwrap_or(false);
        lines.push(if linked { skipped(apo) } else { NOT_LOADING.to_owned() });
    } else if found.matched.is_empty() {
        lines.push(NO_SECTION.to_owned());
    } else if let Some(name) = name {
        if file.is_some_and(loads) {
            // (under the card's "EQ won't apply", "APO is using" it would say the opposite)
            lines.push(if said_on_card && !apo_on_device {
                format!("“{name}” will apply when APO is enabled on this device")
            } else {
                format!("APO is using “{name}”: device section found and EQ file loaded")
            });
            ok = true;
        } else {
            let missing = if file.is_some_and(|f| !f.is_file()) { " (file missing from APO folder)" } else { "" };
            lines.push(format!("“{name}” is selected, but APO isn't loading it{missing}"));
        }
    } else {
        lines.push(OFF.to_owned());
        ok = true;
    }
    let config = apo.config_txt();
    let others: Vec<String> = found
        .loaded
        .iter()
        .filter(|f| !same(f, &ours) && !same(f, &config) && !file.is_some_and(|p| same(f, p)))
        .map(|f| basename(Path::new(f)))
        .collect();
    if !others.is_empty() {
        lines.push(format!("config.txt also loads these files for this device: {}", others.join(", ")));
    }
    if !apo_on_device && !said_on_card {
        // (for all of the answer, Check again's bubble: first when the configuration is right, so that the bubble
        // opens with the reason EQ won't apply; after a problem with the configuration itself, which comes first)
        if ok {
            lines.insert(0, NOT_ON_DEVICE.to_owned());
        } else {
            lines.push(NOT_ON_DEVICE.replacen(
                "Equalizer APO isn't installed",
                "Also, Equalizer APO isn't installed",
                1,
            ));
        }
        ok = false;
    }
    (ok, join(&lines))
}

/// explain's sentences as one text. The owner's words (the text survey of 2026-11-24) end some sentences without a
/// full stop: one goes between two sentences, so that the next doesn't run on, and the last keeps the owner's end.
pub fn join(lines: &[String]) -> String {
    let last = lines.len().saturating_sub(1);
    lines
        .iter()
        .enumerate()
        .map(|(i, s)| if i == last || s.ends_with(['.', '!', '?']) { s.clone() } else { format!("{s}.") })
        .collect::<Vec<_>>()
        .join(" ")
}

/// The words when APO couldn't be asked (Benchmark failed, or took too long).
pub fn couldnt_read(why: &str) -> String {
    format!("Couldn't read Equalizer APO status: {why}")
}

/// The device's one-line answer (all of it goes in its tooltip): the first sentence up to its ": " and without a
/// closing "(…)" remark, a profile's name in “ ” kept whole ("Truthear GATe (Diffuse field)" was cut at its
/// bracket), with no end period (the line is one sentence or fragment: style.md's rule 4). `ok` none: APO couldn't be
/// asked, and the line is what comes before the reason.
pub fn check_line(ok: Option<bool>, text: &str) -> String {
    if ok.is_none() {
        return text.split(": ").next().unwrap_or("").to_owned();
    }
    let names: Vec<&str> = QUOTED.find_iter(text).map(|m| m.as_str()).collect();
    let masked = QUOTED.replace_all(text, "\0");
    let first = masked.split(". ").next().unwrap_or("").split(": ").next().unwrap_or("");
    let mut first = REMARK.replace(first, "").trim_end_matches('.').to_owned();
    for name in names {
        first = first.replacen('\0', name, 1);
    }
    first
}

/// How the device's line looks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum Look {
    /// "✓ " and green: the EQ applies.
    Good,
    /// A warning bar with its own Check again.
    Warn,
    /// A gray note.
    Muted,
}

/// The device's line for an answer: (its words, its tooltip, its look). `line`: the answer without the sentence that
/// the card's own warning bar says (a device without APO): with its configuration right it is a gray note with no ✓,
/// as the bar above says that EQ won't apply; else the warning bar, with the configuration's problem only.
pub fn device_line(ok: Option<bool>, text: &str, line: Option<(bool, &str)>) -> (String, String, Look) {
    if let Some((fine, words)) = line {
        return (check_line(Some(fine), words), words.to_owned(), if fine { Look::Muted } else { Look::Warn });
    }
    let mark = if ok == Some(true) { "✓ " } else { "" };
    let look = match ok {
        Some(true) => Look::Good,
        Some(false) => Look::Warn,
        None => Look::Muted,
    };
    (format!("{mark}{}", check_line(ok, text)), text.to_owned(), look)
}

/// APO's answer for a device.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct Answer {
    /// None: APO couldn't be asked.
    pub ok: Option<bool>,
    /// All of the answer: the tooltip, and Check again's bubble.
    pub text: String,
    /// For a device without APO: the answer without the sentence its card says already, for its line.
    pub line: Option<(bool, String)>,
}

/// What asking APO about a device needs.
#[derive(Clone, Debug, PartialEq)]
pub struct CheckJob {
    apo: Apo,
    /// The endpoint asked: the first connected one that isn't a Bluetooth device's Hands-Free one (else its first).
    pub guid: String,
    /// The profile on, and its file in the profiles folder.
    pub name: Option<String>,
    pub file: Option<PathBuf>,
    pub apo_on_device: bool,
}

impl CheckJob {
    /// The answer for what Benchmark found, or for why it couldn't be asked (`Err`: its words).
    pub fn answer(&self, found: Result<&Found, &str>) -> Answer {
        let found = match found {
            Ok(found) => found,
            Err(why) => return Answer { ok: None, text: couldnt_read(why), line: None },
        };
        let (name, file) = (self.name.as_deref(), self.file.as_deref());
        let (ok, text) = explain(&self.apo, found, name, file, self.apo_on_device, false);
        // (the card's warning bar says that APO isn't installed on this device: the line shows the other findings
        // without that sentence, the owner; it repeated it as a second warning bar)
        let line = (!self.apo_on_device).then(|| explain(&self.apo, found, name, file, false, true));
        Answer { ok: Some(ok), text, line }
    }
}

/// What the answer for a device depends on: when any of it changes, APO is asked again.
#[derive(Clone, Debug, PartialEq)]
pub struct CheckSig {
    active: Option<String>,
    apo: Option<bool>,
    connected: Option<bool>,
    /// When config.txt and switcher.txt were last written (none: not there).
    times: [Option<SystemTime>; 2],
}

impl Switcher {
    /// What asking APO about this device needs, or none when Windows doesn't list it now (NOT_CONNECTED).
    pub fn check_job(&self, key: &str) -> Option<CheckJob> {
        let d: &Device = self.device(key)?;
        let rec = self.record(key)?;
        let main: Vec<&Endpoint> = d.endpoints.iter().filter(|e| !e.conn.ends_with(HANDS_FREE)).collect();
        let main = if main.is_empty() { d.endpoints.iter().collect() } else { main };
        let first = main.first()?;
        let guid = main.iter().find(|e| e.state == ACTIVE).unwrap_or(first).guid.clone();
        let active = text_of(rec, "active").filter(|a| !a.is_empty());
        let profile = active.and_then(|a| self.profiles().get(a)).and_then(|p| p.as_dict()).filter(|p| !p.is_empty());
        Some(CheckJob {
            apo: self.apo.clone(),
            guid,
            name: profile.and_then(|p| text_of(p, "name")).map(str::to_owned),
            file: profile.and_then(|p| text_of(p, "file")).map(|f| self.apo.profiles().join(f)),
            apo_on_device: d.apo(),
        })
    }

    /// What the device's answer depends on (the EQ on, APO on the device, connected, config.txt's and switcher.txt's
    /// times).
    pub fn check_sig(&self, key: &str) -> CheckSig {
        let d = self.device(key);
        let time = |p: &Path| std::fs::metadata(p).and_then(|m| m.modified()).ok();
        CheckSig {
            active: self.record(key).and_then(|r| text_of(r, "active")).map(str::to_owned),
            apo: d.map(Device::apo),
            connected: d.map(Device::connected),
            times: [time(&self.apo.config_txt()), time(&self.apo.own().join(SWITCHER))],
        }
    }
}
