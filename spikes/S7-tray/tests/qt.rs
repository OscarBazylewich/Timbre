//! The Rust tray against 1.7.17's own: python\qt_tray.py makes Qt's tray icon as 1.7.17's App does, from a copy of
//! the tag python-final, on a desktop of its own next to the stand-in taskbar; then the test build's tray goes
//! through the same steps there. What each hands Windows is compared call by call. Needs the project's Python (the
//! .venv of the main folder, found above this folder), git and PowerShell (the copy goes to the Recycle Bin). About
//! 10 s on this PC, most of it the copy and Python's start.

mod common;

use std::path::Path;
use std::sync::OnceLock;

use common::{Desktop, Record, Run, Shell, limit, scratch};
use serde_json::{Value, json};

struct Both {
    qt: Vec<Record>,
    qt_steps: Vec<Value>,
    rust: Vec<Record>,
}

fn python() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .map(|folder| folder.join(".venv").join("Scripts").join("python.exe"))
        .find(|p| p.is_file())
        .expect("the project's Python: .venv\\Scripts\\python.exe in a folder above this one")
}

fn both() -> &'static Both {
    static BOTH: OnceLock<Both> = OnceLock::new();
    BOTH.get_or_init(|| {
        let desk = Desktop::new("qt");
        let shell = Shell::start(&desk);
        let work = scratch("qt");
        let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("python").join("qt_tray.py");
        let py = python();
        let run = Run::start(
            &py.display().to_string(),
            &["-X", "utf8", "-B", &script.display().to_string()],
            &desk,
            &work,
            &[],
        );
        let code = run.wait_exit(limit(120.0));
        let qt_steps = run.find(|e| e.get("step").is_some());
        assert_eq!(code, Some(0), "qt_tray.py ended with {code:?}: {:?}", run.events());
        drop(run);
        let qt = shell.records();
        shell.clear();
        let rust = Run::start(
            common::EXE,
            &["--bare"],
            &desk,
            &work,
            &[
                ("S7_WORK".into(), work.display().to_string()),
                ("S7_AUMID".into(), "AutoEQStudio.S7Test.QtCompare".into()),
            ],
        );
        assert!(shell.wait(limit(20.0), |r| r.iter().any(|x| x.message == 4)), "the Rust tray's icon");
        let step = |line: &str, then: &dyn Fn(&[Record]) -> bool| {
            rust.send(line);
            assert!(shell.wait(limit(5.0), then), "after {line}");
        };
        let n = shell.records().len();
        step("balloon Headphones (FiiO KA17)\tEQ: Truthear GATe (HMS II.3)", &|r| r.len() > n);
        let long_device =
            format!("{}\u{1F3A7} and more words after it", &"Headphones with a long name ".repeat(5)[..112]);
        let n = shell.records().len();
        step(
            &format!(
                "state {}",
                json!({"device": long_device, "profiles": ["Truthear GATe (Diffuse field)"], "active": 0})
            ),
            &|r| r.len() > n,
        );
        let title = format!(
            "{}\u{1F3A7} more",
            &"A device's name that is longer than a balloon title can hold ".repeat(2)[..62]
        );
        let text = format!("{}\u{1F3A7} more", &"EQ: a profile's name that goes on ".repeat(9)[..254]);
        let n = shell.records().len();
        step(&format!("balloon {title}\t{text}"), &|r| r.len() > n);
        rust.send("quit");
        assert_eq!(rust.wait_exit(limit(10.0)), Some(0));
        drop(rust);
        Both { qt, qt_steps, rust: shell.records() }
    })
}

fn of(list: &[Record], pick: impl Fn(&Record) -> bool) -> Option<&Record> {
    list.iter().find(|r| pick(r))
}

fn summary(r: &Record) -> Value {
    json!({
        "message": r.message, "bytes": r.bytes, "cb_size": r.cb_size, "uid": r.uid, "flags": format!("{:#x}", r.flags),
        "callback": format!("{:#x}", r.callback), "tip_units": r.tip.len(), "tip_ok": String::from_utf16(&r.tip).is_ok(),
        "title_units": r.info_title.len(), "title_ok": String::from_utf16(&r.info_title).is_ok(),
        "info_units": r.info.len(), "info_ok": String::from_utf16(&r.info).is_ok(),
        "timeout_or_version": r.timeout_or_version, "info_flags": format!("{:#x}", r.info_flags),
        "guid_empty": r.guid == [0; 16], "icon_px": r.icon_picture.as_ref().map(|p| p.0),
        "balloon_px": r.balloon_picture.as_ref().map(|p| p.0), "extra": r.extra,
    })
}

#[test]
fn print_what_each_tray_hands_windows() {
    let b = both();
    println!("S7 qt steps: {}", json!(b.qt_steps));
    for (who, list) in [("1.7.17 (Qt)", &b.qt), ("Rust", &b.rust)] {
        println!("S7 {who}:");
        for r in list {
            println!("  {}", summary(r));
        }
    }
}

#[test]
fn both_add_the_icon_with_version_4_and_windows_plain_tooltip() {
    let b = both();
    let qt_add = of(&b.qt, |r| r.message == 0).expect("Qt's NIM_ADD");
    let rust_add = of(&b.rust, |r| r.message == 0).expect("the Rust NIM_ADD");
    let qt_version = of(&b.qt, |r| r.message == 4).map(|r| r.timeout_or_version);
    assert_eq!(qt_version, Some(4), "1.7.17 asks for NOTIFYICON_VERSION_4");
    assert_eq!(of(&b.rust, |r| r.message == 4).map(|r| r.timeout_or_version), qt_version);
    // (NIF_SHOWTIP 0x80: with version 4, the plain tooltip only when asked)
    assert_eq!(qt_add.flags & 0x80, rust_add.flags & 0x80, "NIF_SHOWTIP as 1.7.17: {qt_add:?}");
    assert_eq!(qt_add.guid == [0; 16], rust_add.guid == [0; 16], "a GUID only if 1.7.17 has one");
    // (Windows sends the program's path with every call (after NOTIFYICONDATAW32): an icon is known by its program
    // and its id, so the same id keeps what the owner chose for 1.7.17's icon)
    assert_eq!(qt_add.uid, rust_add.uid, "the icon's id is 1.7.17's");
    assert!(qt_add.extra.ends_with("python.exe") && rust_add.extra.ends_with("s7-tray.exe"), "{qt_add:?}");
}

#[test]
fn a_balloon_asks_windows_what_1717s_did() {
    let b = both();
    let qt = of(&b.qt, |r| r.flags & 0x10 != 0 && r.title_text() == "Headphones (FiiO KA17)").expect("Qt's balloon");
    let rust =
        of(&b.rust, |r| r.flags & 0x10 != 0 && r.title_text() == "Headphones (FiiO KA17)").expect("the Rust one");
    assert_eq!(qt.info_text(), rust.info_text());
    assert_eq!(qt.info_flags, rust.info_flags, "the same icon kind (NIIF_ flags)");
    assert_eq!(qt.timeout_or_version, rust.timeout_or_version, "the same time asked for");
    assert_eq!(qt.flags, rust.flags, "the same NIF_ flags");
    assert_eq!(
        qt.balloon_picture.as_ref().map(|p| p.0),
        rust.balloon_picture.as_ref().map(|p| p.0),
        "the balloon's icon in 1.7.17's size"
    );
}

#[test]
fn long_words_are_cut_where_1717_cut_them_but_never_inside_a_utf16_pair() {
    let b = both();
    let qt_tip = of(&b.qt, |r| r.tip_text().contains("Headphones with a long name")).expect("Qt's long tooltip");
    let rust_tip = of(&b.rust, |r| r.tip_text().contains("Headphones with a long name")).expect("the Rust one");
    assert!(qt_tip.tip.len() <= 127 && rust_tip.tip.len() <= 127);
    assert!(String::from_utf16(&rust_tip.tip).is_ok(), "the Rust cut keeps whole code points");
    assert_eq!(&qt_tip.tip[..rust_tip.tip.len()], &rust_tip.tip[..], "the same words up to the cut");
    let qt_b =
        of(&b.qt, |r| r.flags & 0x10 != 0 && r.title_text().starts_with("A device's")).expect("Qt's long balloon");
    let rust_b =
        of(&b.rust, |r| r.flags & 0x10 != 0 && r.title_text().starts_with("A device's")).expect("the Rust one");
    assert!(String::from_utf16(&rust_b.info_title).is_ok() && String::from_utf16(&rust_b.info).is_ok());
    assert!(rust_b.info_title.len() <= 63 && rust_b.info.len() <= 255);
    assert_eq!(&qt_b.info_title[..rust_b.info_title.len()], &rust_b.info_title[..]);
    assert_eq!(&qt_b.info[..rust_b.info.len()], &rust_b.info[..]);
}

#[test]
fn both_take_the_icon_out_at_the_end() {
    let b = both();
    assert!(of(&b.qt, |r| r.message == 2).is_some(), "Qt's NIM_DELETE");
    assert!(of(&b.rust, |r| r.message == 2).is_some(), "the Rust NIM_DELETE");
}
