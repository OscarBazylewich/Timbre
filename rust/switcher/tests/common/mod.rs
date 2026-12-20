//! What the switcher's tests share (tests\helpers\apo.py and the Python tests' own helpers): a stand-in Equalizer APO
//! folder with the self-test's three files byte for byte, a Switcher on it with stand-in devices and counted profile
//! ids, and small readers of what it wrote.
// (each test file takes the helpers it needs)
#![allow(dead_code)]

use std::path::{Path, PathBuf};

use base::files;
use switcher::devices::{ACTIVE, NOT_PRESENT};
use switcher::{Apo, Endpoint, StandIn, Switcher};

pub const EP: &str = "Headset|EarPods";
pub const BUDS: &str = "Headphones|Buds";

/// A test's own new folder in the session.
pub fn folder(name: &str) -> PathBuf {
    testkit::session().folder(name)
}

/// <top>\apo\config with config.txt, EarPods.txt and Samson.txt (fake_apo).
pub fn fake_apo(top: &Path) -> PathBuf {
    let conf = top.join("apo").join("config");
    files::make_folder(&conf).expect("the stand-in APO folder");
    for (name, bytes) in [
        ("config.txt", testkit::apo::CONFIG.to_vec()),
        ("EarPods.txt", testkit::apo::EARPODS.to_vec()),
        ("Samson.txt", testkit::apo::samson()),
    ] {
        files::write_atomic(&conf.join(name), &bytes).expect("a stand-in APO file");
    }
    conf
}

/// The headset {5}, connected, APO on it.
pub fn headset() -> Endpoint {
    Endpoint::new("{5}", "Headset", "EarPods", ACTIVE, true)
}

/// The earbuds {1}, not connected, APO on them.
pub fn buds() -> Endpoint {
    Endpoint::new("{1}", "Headphones", "Buds", NOT_PRESENT, true)
}

/// Profile ids counted from 1 ("0000000001"…), as the fixtures recorded them.
pub fn counted() -> Box<dyn FnMut() -> String + Send> {
    let mut n = 0u64;
    Box::new(move || {
        n += 1;
        format!("{n:010x}")
    })
}

/// A Switcher on these settings and APO folder, Windows' devices from `devices`, ids counted.
pub fn switcher(path: &Path, conf: &Path, devices: &StandIn) -> Switcher {
    let apo = Apo::new(Some(conf.to_path_buf()), None);
    let mut sw = Switcher::new(path, apo, Box::new(devices.clone())).expect("the switcher starts");
    sw.set_ids(counted());
    sw
}

/// A file written with these bytes (its folder made).
pub fn put(path: &Path, bytes: &[u8]) -> PathBuf {
    if let Some(parent) = path.parent() {
        files::make_folder(parent).expect("a test's folder");
    }
    files::write_atomic(path, bytes).expect("a test's file");
    path.to_path_buf()
}

/// A file's bytes (empty when it isn't there).
pub fn bytes(path: &Path) -> Vec<u8> {
    std::fs::read(path).unwrap_or_default()
}

/// A file's text as the app reads it, Windows' line ends as "\n" (Python's text mode); "" when it isn't there.
pub fn text(path: &Path) -> String {
    files::read(path).unwrap_or_default().replace("\r\n", "\n")
}

/// switcher.txt's text ("\n" line ends).
pub fn switcher_txt(sw: &Switcher) -> String {
    text(&sw.apo().own().join("switcher.txt"))
}

/// The lines of a device's part of switcher.txt after its heading, up to the end of the devices' parts (with or
/// without its "Device:" line).
pub fn section(sw: &Switcher, heading: &str, with_device_line: bool) -> Vec<String> {
    let all = switcher_txt(sw);
    let Some(start) = all.find(&format!("# {heading}")) else { return Vec::new() };
    let end = all[start..].find("# everything after").map_or(all.len(), |e| start + e);
    let lines: Vec<String> = all[start..end].split('\n').filter(|l| !l.trim().is_empty()).map(str::to_owned).collect();
    lines.into_iter().skip(if with_device_line { 1 } else { 2 }).collect()
}

/// Files that can't be read as they should (tests\switcher\test_files_survive.py's DAMAGED).
pub fn damaged() -> Vec<Vec<u8>> {
    vec![
        b"".to_vec(),
        b"Preamp: -3 d".to_vec(),
        [0x00, 0xff].repeat(50),
        b"\xef\xbb\xbf\xff\xfe junk \r\r\n\x00".to_vec(),
    ]
}

/// The lines of a device's part that start with "Preamp" or "Include".
pub fn eq_lines(sw: &Switcher, heading: &str) -> Vec<String> {
    section(sw, heading, true).into_iter().filter(|l| l.starts_with("Preamp") || l.starts_with("Include")).collect()
}
