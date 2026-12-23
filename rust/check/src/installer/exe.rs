//! What is in a built exe, read from the file (it is never started): its kind of window, its signature, its icon, its
//! manifest and its version resource. Windows shows these: the icon everywhere, "Timbre" in Task Manager
//! (Processes, Startup apps) and in the taskbar's menu (SW-147, SH-AS-02).

use std::collections::BTreeMap;

/// Words that an exe with the test build's commands holds: their refusal (rust\app\src\commands\test.rs).
pub const TEST_COMMANDS: &str = "refused: not the test build";

const GUI: u16 = 2;
const X64: u16 = 0x8664;
const PE32_PLUS: u16 = 0x20b;
const SECURITY_DIRECTORY: usize = 4;
const RESOURCE_DIRECTORY: usize = 2;
const GROUP_ICON: u32 = 14;
const VERSION: u32 = 16;
const MANIFEST: u32 = 24;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Exe {
    pub x64: bool,
    /// Windows gives it no console window.
    pub gui: bool,
    /// It carries a signature (a copied one is broken: Windows then warns).
    pub signed: bool,
    /// The sizes of its icon's pictures (width in pixels), smallest first.
    pub icon: Vec<u32>,
    pub manifest: String,
    /// Its version resource's texts (FileDescription, ProductVersion, …).
    pub version: BTreeMap<String, String>,
    /// The file version's four numbers.
    pub numbers: Option<[u16; 4]>,
    pub test_commands: bool,
}

fn u16_at(b: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(at..at.checked_add(2)?)?.try_into().ok()?))
}

fn u32_at(b: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_le_bytes(b.get(at..at.checked_add(4)?)?.try_into().ok()?) as usize)
}

/// The exe's facts, or None when the file isn't a 64-bit Windows program laid out as one.
pub fn read(b: &[u8]) -> Option<Exe> {
    let pe = u32_at(b, 0x3c)?;
    if b.get(..2)? != b"MZ" || b.get(pe..pe + 4)? != b"PE\0\0" {
        return None;
    }
    let sections = u16_at(b, pe + 6)?;
    let optional = pe + 24;
    if u16_at(b, optional)? != PE32_PLUS {
        return None;
    }
    let directory = |n: usize| Some((u32_at(b, optional + 112 + 8 * n)?, u32_at(b, optional + 116 + 8 * n)?));
    let table = optional + usize::from(u16_at(b, pe + 20)?);
    // (where an address in the loaded program is in the file)
    let in_file = |address: usize| -> Option<usize> {
        (0..usize::from(sections)).find_map(|i| {
            let s = table + 40 * i;
            let (start, size, raw) = (u32_at(b, s + 12)?, u32_at(b, s + 16)?, u32_at(b, s + 20)?);
            (start..start + size).contains(&address).then(|| raw + address - start)
        })
    };
    let mut exe = Exe {
        x64: u16_at(b, pe + 4)? == X64,
        gui: u16_at(b, optional + 68)? == GUI,
        signed: directory(SECURITY_DIRECTORY)?.1 != 0,
        test_commands: b.windows(TEST_COMMANDS.len()).any(|w| w == TEST_COMMANDS.as_bytes()),
        ..Exe::default()
    };
    let (address, _) = directory(RESOURCE_DIRECTORY)?;
    if address == 0 {
        return Some(exe);
    }
    let root = in_file(address)?;
    let of = |kind: u32| -> Option<&[u8]> {
        // (three levels: the kind, the name, the language; the first of each name and language)
        let mut at = child(b, root, 0, Some(kind))?;
        for _ in 0..2 {
            at = child(b, root, at, None)?;
        }
        let start = in_file(u32_at(b, root + at)?)?;
        b.get(start..start.checked_add(u32_at(b, root + at + 4)?)?)
    };
    if let Some(group) = of(GROUP_ICON) {
        exe.icon = (0..usize::from(u16_at(group, 4)?))
            // (0 stands for 256)
            .filter_map(|i| group.get(6 + 14 * i).map(|w| if *w == 0 { 256 } else { u32::from(*w) }))
            .collect();
        exe.icon.sort_unstable();
    }
    exe.manifest = of(MANIFEST).map(|m| String::from_utf8_lossy(m).into_owned()).unwrap_or_default();
    if let Some(version) = of(VERSION) {
        texts(version, 0, version.len(), &mut exe.version);
        exe.numbers = numbers(version);
    }
    Some(exe)
}

/// The offset (from the resources' start) that a resource folder's entry names: the entry with this id, or the first.
fn child(b: &[u8], root: usize, folder: usize, id: Option<u32>) -> Option<usize> {
    let at = root + folder;
    let entries = usize::from(u16_at(b, at + 12)?) + usize::from(u16_at(b, at + 14)?);
    (0..entries).find_map(|i| {
        let entry = at + 16 + 8 * i;
        (id.is_none_or(|id| u32_at(b, entry) == Some(id as usize)))
            // (the top bit says that it is a folder)
            .then(|| u32_at(b, entry + 4).map(|o| o & 0x7fff_ffff))?
    })
}

/// A block of the version resource: (its name, its value's start, its value's length as written, its kind, its end).
fn block(b: &[u8], at: usize) -> Option<(String, usize, usize, u16, usize)> {
    let (length, value, kind) = (u16_at(b, at)?, u16_at(b, at + 2)?, u16_at(b, at + 4)?);
    let mut end = at + 6;
    let mut name = Vec::new();
    loop {
        let c = u16_at(b, end)?;
        end += 2;
        if c == 0 {
            break;
        }
        name.push(c);
    }
    (length > 0).then(|| {
        (String::from_utf16_lossy(&name), end.next_multiple_of(4), usize::from(value), kind, at + usize::from(length))
    })
}

/// The texts of the version resource's blocks between `at` and `end`, and of the blocks in them.
fn texts(b: &[u8], mut at: usize, end: usize, found: &mut BTreeMap<String, String>) {
    while at + 6 < end {
        let Some((name, value, length, kind, next)) = block(b, at) else { return };
        if kind == 1 && length > 0 {
            // (a text's length is in characters)
            let units: Vec<u16> = (0..length).map_while(|i| u16_at(b, value + 2 * i)).take_while(|c| *c != 0).collect();
            found.insert(name, String::from_utf16_lossy(&units));
        } else if name != "VarFileInfo" {
            texts(b, (value + length).next_multiple_of(4), next.min(end), found);
        }
        at = next.next_multiple_of(4);
    }
}

/// The file version's numbers, from the resource's fixed part.
fn numbers(b: &[u8]) -> Option<[u16; 4]> {
    let (_, value, length, _, _) = block(b, 0)?;
    (length >= 52 && u32_at(b, value)? == 0xfeef_04bd).then_some(())?;
    Some([u16_at(b, value + 10)?, u16_at(b, value + 8)?, u16_at(b, value + 14)?, u16_at(b, value + 12)?])
}

/// Whether the exe names this folder (yours: a library's source paths would show your Windows name to everyone).
pub fn names_folder(b: &[u8], folder: &str) -> bool {
    !folder.is_empty() && b.windows(folder.len()).any(|w| w.eq_ignore_ascii_case(folder.as_bytes()))
}

/// What keeps this exe from being shipped as `name` (the app's), `file_name` and `version` (none: it is as it should
/// be), each in words.
pub fn problems(b: &[u8], name: &str, file_name: &str, version: &str) -> Vec<String> {
    let Some(exe) = read(b) else { return vec!["it isn't a 64-bit Windows program".to_owned()] };
    let mut out = Vec::new();
    let mut need = |ok: bool, why: &str| {
        if !ok {
            out.push(why.to_owned());
        }
    };
    need(exe.x64, "it isn't built for 64-bit PCs (x64)");
    need(exe.gui, "Windows would open a console window with it");
    need(!exe.signed, "it has a signature that isn't its own");
    need(exe.icon.contains(&16) && exe.icon.contains(&256), "it has no icon of the app");
    need(exe.manifest.contains("supportedOS"), "its manifest doesn't name the Windows versions it supports");
    need(!exe.test_commands, "it holds the test build's own commands: build it with --release");
    for (key, want) in [
        ("CompanyName", name),
        ("FileDescription", name),
        ("FileVersion", version),
        ("InternalName", name),
        ("OriginalFilename", file_name),
        ("ProductName", name),
        ("ProductVersion", version),
    ] {
        let has = exe.version.get(key).map_or("", String::as_str);
        need(has == want, &format!("its {key} is \"{has}\", not \"{want}\""));
    }
    let shown = exe.numbers.map(|n| format!("{}.{}.{}", n[0], n[1], n[2])).unwrap_or_default();
    need(shown == version, &format!("its version number is \"{shown}\", not \"{version}\""));
    out
}
