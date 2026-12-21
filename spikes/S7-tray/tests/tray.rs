//! Spike S7's checks on the test build, each answer of DECISION.md measured so a later Windows or Tauri that
//! behaves otherwise fails here and says what changed. The test build runs on a Windows desktop of its own (never
//! shown, input from it refused), in a job object, with a stand-in taskbar there (a desktop of its own has no
//! Explorer); nothing reaches the owner's screen, tray, keys or focus. Two runs, each once for the checks that read
//! it: "main" (Tauri with no window, the tray, the menu in light, dark and contrast, a choice by keys, the
//! balloons, the hotkey, Explorer starting again, the main window's web view made, destroyed and made again, Exit)
//! and "bare" (the same tray with no Tauri, started before the taskbar; choices from a menu opened before the
//! playing device or its profiles changed; names with "&"). Times and memory are measured, and printed for
//! DECISION.md.

mod common;

use std::sync::OnceLock;
use std::time::Duration;

use common::{
    Desktop, Run, Shell, VK_DOWN, VK_RETURN, count_near, faded_in, find_menu, limit, lit, menu_gone, menu_items,
    menu_key, near, pictures_folder, pixel, scratch, screen_reader, tray_message, walk_menu,
};
use serde_json::{Value, json};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, RegisterWindowMessageW, WM_CONTEXTMENU, WM_HOTKEY};
use windows::core::w;

const NIN_SELECT: u32 = 0x400;
const VK_ESCAPE: u16 = 0x1B;
// (MSAA's state bits: STATE_SYSTEM_UNAVAILABLE, CHECKED, DEFAULT)
const UNAVAILABLE: i64 = 0x1;
const CHECKED: i64 = 0x10;
const DEFAULT: i64 = 0x100;
/// How long the main window's web view lives after the window closes, in the checks (30 s in the app).
const HIDE_MS: u64 = 1500;

struct Main {
    report: Value,
}

fn names_of(items: &Value) -> Vec<String> {
    items["items"].as_array().into_iter().flatten().map(|i| i["name"].as_str().unwrap_or_default().to_owned()).collect()
}

struct Ctx<'a> {
    desk: &'a Desktop,
    shell: &'a Shell,
    run: &'a Run,
    tray: isize,
    callback: u32,
    uid: u32,
    /// The point where the menu opens: near the right end of the screen's bottom, where a tray would be.
    at: (i32, i32),
    notes: Vec<String>,
}

impl Ctx<'_> {
    /// The menu's colours from its next opening on, once the test build has taken them.
    fn mode(&mut self, mode: &str) {
        let n = self.run.find(|e| e["event"] == json!("mode-set")).len();
        self.run.send(&format!("mode {mode}"));
        if self.run.wait_nth(n + 1, limit(5.0), |e| e["event"] == json!("mode-set")).is_none() {
            self.note(format!("mode {mode} not taken"));
        }
    }

    fn note(&mut self, what: String) {
        eprintln!("S7: {what}");
        self.notes.push(what);
    }

    fn records_now(&self) -> usize {
        self.shell.records().len()
    }

    /// Opens the menu (a right-click as the taskbar sends it); its window, once shown and drawn.
    fn open_menu(&mut self) -> Option<isize> {
        let drawn_before = self.run.find(|e| e["what"] == json!("drawn")).len();
        let said_before = self.run.events().len();
        tray_message(self.tray, self.callback, WM_CONTEXTMENU, self.uid, self.at.0, self.at.1);
        let menu = find_menu(self.desk, self.run.pid, limit(10.0));
        if menu.is_none() {
            self.note("the menu didn't show".into());
            return None;
        }
        if self.run.wait_nth(drawn_before + 1, limit(10.0), |e| e["what"] == json!("drawn")).is_none() {
            let said: Vec<Value> =
                self.run.events()[said_before..].iter().map(|e| e.get("what").unwrap_or(&e["event"]).clone()).collect();
            self.note(format!("the menu's items weren't drawn; the test build said {}", json!(said)));
        }
        menu
    }

    /// Closes the menu with Esc; whether it went and the app heard "nothing chosen".
    fn close_menu(&mut self, menu: isize) -> bool {
        let closed_before = self.run.find(|e| e["what"] == json!("MenuClosed")).len();
        menu_key(menu, VK_ESCAPE);
        let gone = menu_gone(self.desk, self.run.pid, limit(5.0));
        let told = self.run.wait_nth(closed_before + 1, limit(5.0), |e| e["what"] == json!("MenuClosed")).is_some();
        gone && told
    }

    /// Down until the item at `target` is lit, then Enter: the places lit after each Down; the menu gone after.
    fn choose(&mut self, menu: isize, target: usize) -> Vec<i64> {
        let path = walk_menu(menu, target);
        if path.last() != Some(&(target as i64)) {
            self.note(format!("the keys didn't reach item {target}: {path:?}"));
        }
        let _ = menu_gone(self.desk, self.run.pid, limit(5.0));
        path
    }

    /// The menu's picture as it paints itself, taken inside the test build (WM_PRINT can't cross processes: from
    /// here Windows gave a black picture) once the menu has faded in; copied to S7_PICTURES when set.
    fn take_picture(&mut self, menu: isize, name: &str) -> Value {
        if !faded_in(menu, limit(5.0)) {
            self.note(format!("the menu {name} was still fading in"));
        }
        let n = self.run.find(|e| e["event"] == json!("picture")).len();
        self.run.send(&format!("picture {name}"));
        let Some(e) = self.run.wait_nth(n + 1, limit(10.0), |e| e["event"] == json!("picture")) else {
            self.note(format!("no picture {name}"));
            return Value::Null;
        };
        let path = std::path::PathBuf::from(e["path"].as_str().unwrap_or_default());
        let Some((w, h, rgba)) = std::fs::read(&path).ok().and_then(|b| s7_tray::png::decode(&b)) else {
            self.note(format!("the picture {name} couldn't be read: {e}"));
            return Value::Null;
        };
        if let Some(folder) = pictures_folder() {
            let _ = std::fs::write(folder.join(format!("menu-{name}.png")), s7_tray::png::encode(w, h, &rgba));
        }
        json!({"w": w, "h": h, "window": e["window"], "rgba": rgba})
    }
}

fn last_with(records: &[common::Record], pick: impl Fn(&common::Record) -> bool) -> Option<common::Record> {
    records.iter().rev().find(|r| pick(r)).cloned()
}

fn record_json(r: &common::Record) -> Value {
    json!({
        "message": r.message, "bytes": r.bytes, "signature": r.signature, "cb_size": r.cb_size, "uid": r.uid,
        "flags": r.flags, "callback": r.callback, "tip": r.tip_text(), "tip_units": r.tip.len(),
        "tip_valid": String::from_utf16(&r.tip).is_ok(), "info": r.info_text(), "title": r.title_text(),
        "timeout_or_version": r.timeout_or_version, "info_flags": r.info_flags, "guid_empty": r.guid == [0; 16],
        "icon_px": r.icon_picture.as_ref().map(|p| p.0), "balloon_px": r.balloon_picture.as_ref().map(|p| p.0),
        "icon_colour": r.icon_picture.as_ref().map(|(s, px)| icon_colour(*s, px)),
        "balloon_colour": r.balloon_picture.as_ref().map(|(s, px)| icon_colour(*s, px)),
        "extra": r.extra,
    })
}

/// The icon's colour where no slider is (10 % in, half way down): "blue", "grey" or the hex.
fn icon_colour(size: u32, rgba: &[u8]) -> String {
    let p = pixel(rgba, size, size / 10, size / 2);
    if near(p, s7_tray::icon::BLUE, 2) {
        "blue".into()
    } else if near(p, s7_tray::icon::GREY, 2) {
        "grey".into()
    } else {
        format!("#{:02x}{:02x}{:02x}", p[0], p[1], p[2])
    }
}

/// The run's processes: (count, names, all private MB together).
fn processes(run: &Run) -> Value {
    let list = run.processes();
    let total: f64 = list.iter().map(|(_, _, m)| m["private_mb"].as_f64().unwrap_or(0.0)).sum();
    let ws: f64 = list.iter().map(|(_, _, m)| m["private_working_set_mb"].as_f64().unwrap_or(0.0)).sum();
    json!({
        "count": list.len(),
        "names": list.iter().map(|(_, n, _)| n.clone()).collect::<Vec<_>>(),
        "private_mb_all": (total * 10.0).round() / 10.0,
        "private_working_set_mb_all": (ws * 10.0).round() / 10.0,
    })
}

/// Memory of the test build, after waiting `settle` for it to stop moving.
fn memory_after(run: &Run, settle: Duration) -> Value {
    std::thread::sleep(settle);
    json!({"own": run.memory(), "all": processes(run)})
}

fn main_run() -> &'static Main {
    static MAIN: OnceLock<Main> = OnceLock::new();
    MAIN.get_or_init(|| {
        // (this thread reads the menu's place and size in pixels, as the test build draws them)
        unsafe {
            windows::Win32::UI::HiDpi::SetThreadDpiAwarenessContext(
                windows::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
            )
        };
        let desk = Desktop::new("main");
        let shell = Shell::start(&desk);
        let work = scratch("main");
        let run_started_ms = shell.ms();
        let id = format!("AutoEQStudio.S7Test.Main{}", std::process::id());
        let run = Run::start(
            common::EXE,
            &["--tray"],
            &desk,
            &work,
            &[
                ("S7_WORK".into(), work.display().to_string()),
                ("S7_AUMID".into(), id.clone()),
                ("S7_HOTKEY".into(), "Ctrl+Alt+Shift+F23".into()),
                ("S7_HIDE_MS".into(), HIDE_MS.to_string()),
                ("S7_MODE".into(), "light".into()),
            ],
        );
        let job = run_job(&run);
        let watch = common::Watch::start(move || common_pids(job));
        let mut report = json!({"app_id_asked": id});
        let added = shell.wait(limit(20.0), |r| r.iter().any(|x| x.message == 4));
        let records = shell.records();
        let add = last_with(&records, |r| r.message == 0);
        report["start"] = run.wait_event("start", limit(5.0)).unwrap_or(Value::Null);
        report["added_in_time"] = json!(added);
        report["add"] = add.as_ref().map(record_json).unwrap_or(Value::Null);
        report["setversion"] = last_with(&records, |r| r.message == 4).as_ref().map(record_json).unwrap_or(Value::Null);
        report["ms_start_to_icon"] = json!(add.as_ref().map(|r| ((r.ms - run_started_ms) * 10.0).round() / 10.0));
        report["tauri_ready"] = run.wait_event("tauri-ready", limit(20.0)).unwrap_or(Value::Null);
        report["tray_event_added"] =
            run.wait_nth(1, limit(5.0), |e| e["what"] == json!("added")).unwrap_or(Value::Null);
        report["hotkey_registered"] =
            run.wait_nth(1, limit(5.0), |e| e["what"] == json!("hotkey-registered")).unwrap_or(Value::Null);
        let (Some(add), true) = (add, report["tauri_ready"].is_object()) else {
            report["failed"] = json!("no icon, or Tauri didn't start");
            report["events"] = json!(run.events());
            return Main { report };
        };
        // (the screen's bottom right, as a tray's icon would be: the menu flips up from there)
        let screen = (
            unsafe {
                windows::Win32::UI::WindowsAndMessaging::GetSystemMetrics(
                    windows::Win32::UI::WindowsAndMessaging::SM_CXSCREEN,
                )
            },
            unsafe {
                windows::Win32::UI::WindowsAndMessaging::GetSystemMetrics(
                    windows::Win32::UI::WindowsAndMessaging::SM_CYSCREEN,
                )
            },
        );
        let mut c = Ctx {
            desk: &desk,
            shell: &shell,
            run: &run,
            tray: add.hwnd as isize,
            callback: add.callback,
            uid: add.uid,
            at: (screen.0 - 120, screen.1 - 30),
            notes: Vec::new(),
        };
        report["memory_tray_only"] = memory_after(&run, Duration::from_millis(500));

        // the tooltip: a device name too long for Windows' 127 units, an emoji where it would be cut
        // ("AutoEQ Studio\n" is 14 units: 112 more put the emoji's two units at 127 and 128, where Windows cuts)
        let long =
            format!("{}\u{1F3A7} and more words after it", "Headphones with a long name ".repeat(5)[..112].to_owned());
        let before = c.records_now();
        run.send(&format!(
            "state {}",
            json!({"device": long, "profiles": ["A"], "active": 0, "hotkey": "Ctrl+Alt+Space"})
        ));
        shell.wait(limit(5.0), |r| r.len() > before && r[before..].iter().any(|x| x.message == 1 && x.flags & 4 != 0));
        report["long_tip"] = last_with(&shell.records(), |r| r.message == 1 && r.flags & 4 != 0)
            .as_ref()
            .map(record_json)
            .unwrap_or(Value::Null);
        report["long_tip_asked"] = json!(s7_tray::words::tooltip("AutoEQ Studio", Some((&long, "EQ: A"))));
        let demo = json!({"device": "Headphones (FiiO KA17)", "profiles": ["Truthear GATe (Diffuse field)",
            "Truthear GATe (HMS II.3)"], "active": 0, "hotkey": "Ctrl+Alt+Space", "notify": true});
        let before = c.records_now();
        run.send(&format!("state {demo}"));
        shell.wait(limit(5.0), |r| r.len() > before);
        report["demo_tip"] =
            last_with(&shell.records(), |r| r.message == 1).as_ref().map(record_json).unwrap_or(Value::Null);

        // the menu in light, dark and contrast: its items, what a screen reader reads, pictures
        for mode in ["light", "dark", "contrast"] {
            c.mode(mode);
            let Some(menu) = c.open_menu() else { continue };
            let mut m = json!({});
            m["items"] = json!(menu_items(menu));
            m["reader"] = screen_reader(menu);
            m["window"] = json!(
                desk.windows_of(&[run.pid])
                    .into_iter()
                    .find(|(h, ..)| *h == menu)
                    .map(|(_, _, r, _)| [r.left, r.top, r.right, r.bottom])
            );
            m["drawn"] = run.find(|e| e["what"] == json!("drawn")).last().cloned().unwrap_or(Value::Null);
            m["opening"] = run.find(|e| e["what"] == json!("menu-opening")).last().cloned().unwrap_or(Value::Null);
            m["picture"] = c.take_picture(menu, mode);
            if mode == "light" {
                // (one Down: the first item has the keys and its row is filled)
                menu_key(menu, VK_DOWN);
                let mut f = -1;
                for _ in 0..200 {
                    f = lit(menu);
                    if f >= 0 {
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(5));
                }
                m["first_down_focus"] = json!(f);
                m["picture_hot"] = c.take_picture(menu, "light-first-item-hot");
            }
            m["closed"] = json!(c.close_menu(menu));
            m["frame"] = run.find(|e| e["what"] == json!("frame")).last().cloned().unwrap_or(Value::Null);
            report[format!("menu_{mode}")] = m;
        }
        c.mode("light");
        report["memory_after_menus"] = memory_after(&run, Duration::from_millis(300));

        // a choice by keys: the second EQ; the app answers with its tooltip and a balloon
        let before = c.records_now();
        if let Some(menu) = c.open_menu() {
            let path = c.choose(menu, 5);
            report["choose_path"] = json!(path);
        }
        // (the choice names the device the menu showed (its key: the name, in the test build) and the profile)
        let second_eq =
            r#"Chosen(Choose { device: "Headphones (FiiO KA17)", profile: Some("Truthear GATe (HMS II.3)") })"#;
        report["chosen"] = run.wait_nth(1, limit(5.0), |e| e["what"] == json!(second_eq)).unwrap_or(Value::Null);
        shell.wait(limit(5.0), |r| r.len() > before && r[before..].iter().any(|x| x.flags & 0x10 != 0));
        let after: Vec<_> = shell.records()[before..].to_vec();
        report["after_choice_state"] =
            last_with(&after, |r| r.message == 1 && r.flags & 4 != 0).as_ref().map(record_json).unwrap_or(Value::Null);
        report["after_choice_balloon"] = last_with(&after, |r| r.message == 1 && r.flags & 0x10 != 0)
            .as_ref()
            .map(record_json)
            .unwrap_or(Value::Null);

        // "EQ off, to compare" from the menu: grey icon, its tooltip and balloon; its look while ticked
        let before = c.records_now();
        if let Some(menu) = c.open_menu() {
            let items = menu_items(menu);
            let at =
                items.iter().position(|i| i["text"].as_str().unwrap_or_default().starts_with("EQ off, to compare"));
            report["compare_path"] = json!(at.map(|a| c.choose(menu, a)));
        }
        shell.wait(limit(5.0), |r| r.len() > before && r[before..].iter().any(|x| x.flags & 0x10 != 0));
        let after: Vec<_> = shell.records()[before..].to_vec();
        report["compare_state"] =
            last_with(&after, |r| r.message == 1 && r.flags & 4 != 0).as_ref().map(record_json).unwrap_or(Value::Null);
        report["compare_balloon"] = last_with(&after, |r| r.message == 1 && r.flags & 0x10 != 0)
            .as_ref()
            .map(record_json)
            .unwrap_or(Value::Null);
        if let Some(menu) = c.open_menu() {
            report["menu_comparing"] =
                json!({"items": menu_items(menu), "picture": c.take_picture(menu, "light-comparing")});
            c.close_menu(menu);
        }

        // the hotkey: registered on the tray's window; WM_HOTKEY (as Windows posts it) gives the next EQ
        let before = c.records_now();
        let _ = unsafe { PostMessageW(Some(HWND(c.tray as *mut _)), WM_HOTKEY, WPARAM(1), LPARAM(0)) };
        report["hotkey_heard"] = run.wait_nth(1, limit(5.0), |e| e["what"] == json!("Hotkey(1)")).is_some().into();
        shell.wait(limit(5.0), |r| r.len() > before && r[before..].iter().any(|x| x.flags & 0x10 != 0));
        let after: Vec<_> = shell.records()[before..].to_vec();
        report["after_hotkey_balloon"] =
            last_with(&after, |r| r.flags & 0x10 != 0).as_ref().map(record_json).unwrap_or(Value::Null);

        // Explorer started again: "TaskbarCreated" to the tray's window puts the icon back
        let before = c.records_now();
        let taskbar_created = unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) };
        let _ = unsafe { PostMessageW(Some(HWND(c.tray as *mut _)), taskbar_created, WPARAM(0), LPARAM(0)) };
        shell.wait(limit(5.0), |r| r.len() > before && r[before..].iter().any(|x| x.message == 4));
        let after: Vec<_> = shell.records()[before..].to_vec();
        report["readd"] = json!(after.iter().map(record_json).collect::<Vec<_>>());

        // a click on the icon: the main window's web view made; closed: hidden, destroyed after HIDE_MS; again
        for round in 1..=2 {
            let made_before = run.find(|e| e["event"] == json!("page-ready")).len();
            // (a click the first time; Enter or Space on the icon, NIN_KEYSELECT, the second)
            let how = if round == 1 { NIN_SELECT } else { NIN_SELECT | 1 };
            tray_message(c.tray, c.callback, how, c.uid, c.at.0, c.at.1);
            let ready = run.wait_nth(made_before + 1, limit(30.0), |e| e["event"] == json!("page-ready"));
            let mut r = json!({"page_ready": ready});
            let window = common::window_by_class(&desk, run.pid, "Tauri Window");
            r["window_shown"] = json!(window.map(|w| w.1));
            r["memory_open"] = memory_after(&run, Duration::from_millis(500));
            if let Some((w, _)) = window {
                let destroyed_before = run.find(|e| e["event"] == json!("web-view-destroyed")).len();
                common::post_close(w);
                r["hidden"] = run.wait_event("window-hidden", limit(5.0)).is_some().into();
                r["memory_hidden"] = memory_after(&run, Duration::from_millis(200));
                let destroyed =
                    run.wait_nth(destroyed_before + 1, limit(10.0), |e| e["event"] == json!("web-view-destroyed"));
                r["destroyed"] = json!(destroyed);
                r["ms_destroyed_to_one_process"] = json!(run.wait_processes(limit(15.0), |n| n == 1));
                r["memory_destroyed"] = memory_after(&run, Duration::from_millis(500));
                run.send("trim");
                r["trimmed"] =
                    run.wait_nth(round, limit(5.0), |e| e["event"] == json!("trimmed")).unwrap_or(Value::Null);
                r["memory_trimmed"] = memory_after(&run, Duration::from_millis(100));
            }
            report[format!("window_round_{round}")] = r;
        }

        // Exit from the menu: the icon taken out, the program ends by itself, nothing of the run left
        let before = c.records_now();
        if let Some(menu) = c.open_menu() {
            let items = menu_items(menu);
            let at = items.iter().position(|i| i["text"] == json!("Exit AutoEQ Studio"));
            report["exit_path"] = json!(at.map(|a| c.choose(menu, a)));
        }
        report["exit_code"] = json!(run.wait_exit(limit(10.0)));
        report["deleted"] = json!(shell.records()[before..].iter().any(|r| r.message == 2));
        report["ms_exit_to_no_process"] = json!(run.wait_processes(limit(10.0), |n| n == 0));
        report["watch"] = json!(watch.end());
        report["notes"] = json!(c.notes);
        report["events"] = json!(run.events());
        report["records"] = json!(shell.records().iter().map(record_json).collect::<Vec<_>>());
        drop(run);
        Main { report }
    })
}

fn run_job(run: &Run) -> isize {
    run.job_raw()
}

fn common_pids(job: isize) -> Vec<u32> {
    common::pids_of(job)
}

fn bare_run() -> &'static Value {
    static BARE: OnceLock<Value> = OnceLock::new();
    BARE.get_or_init(|| {
        let desk = Desktop::new("bare");
        let work = scratch("bare");
        // (the tray starts before the taskbar, as at Windows' sign-in: the stand-in taskbar comes after)
        let run = Run::start(
            common::EXE,
            &["--bare"],
            &desk,
            &work,
            &[
                ("S7_WORK".into(), work.display().to_string()),
                ("S7_AUMID".into(), format!("AutoEQStudio.S7Test.Bare{}", std::process::id())),
                ("S7_MODE".into(), "light".into()),
            ],
        );
        let first = run.wait_nth(1, limit(20.0), |e| e["what"] == json!("added")).unwrap_or(Value::Null);
        let shell = Shell::start(&desk);
        let taskbar_created = unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) };
        let tray = desk
            .windows_of(&[run.pid])
            .into_iter()
            .find(|(_, class, ..)| class == s7_tray::guard::TRAY_CLASS)
            .map(|(h, ..)| h);
        if let Some(t) = tray {
            let _ = unsafe { PostMessageW(Some(HWND(t as *mut _)), taskbar_created, WPARAM(0), LPARAM(0)) };
        }
        let added = shell.wait(limit(20.0), |r| r.iter().any(|x| x.message == 4));
        let mut report = json!({"added": added, "first_add": first, "tray_window_found": tray.is_some()});
        report["memory_tray_only"] = memory_after(&run, Duration::from_millis(500));
        if let Some(add) = last_with(&shell.records(), |r| r.message == 0) {
            tray_message(add.hwnd as isize, add.callback, WM_CONTEXTMENU, add.uid, 400, 400);
            if let Some(menu) = find_menu(&desk, run.pid, limit(10.0)) {
                let _ = run.wait_nth(1, limit(10.0), |e| e["what"] == json!("drawn"));
                menu_key(menu, VK_ESCAPE);
                report["menu_closed"] = json!(menu_gone(&desk, run.pid, limit(5.0)));
            }
        }
        report["memory_after_menu"] = memory_after(&run, Duration::from_millis(300));
        if let Some(add) = last_with(&shell.records(), |r| r.message == 0) {
            let mut c = Ctx {
                desk: &desk,
                shell: &shell,
                run: &run,
                tray: add.hwnd as isize,
                callback: add.callback,
                uid: add.uid,
                at: (400, 400),
                notes: Vec::new(),
            };
            report["device_changed_while_open"] = choice_after_the_device_changed(&mut c);
            report["profile_gone_while_open"] = choice_of_a_profile_gone(&mut c);
            report["ampersands"] = names_with_ampersands(&mut c);
            report["menu_notes"] = json!(c.notes);
        }
        run.send("quit");
        report["exit_code"] = json!(run.wait_exit(limit(10.0)));
        report["deleted"] = json!(shell.records().iter().any(|r| r.message == 2));
        report
    })
}

fn is_chosen(e: &Value) -> bool {
    e["what"].as_str().is_some_and(|w| w.starts_with("Chosen("))
}

/// The tooltip and icon the taskbar shows after `records` (the last call with NIF_TIP).
fn last_tip(records: &[common::Record]) -> Value {
    last_with(records, |r| r.message <= 1 && r.flags & 4 != 0).as_ref().map(record_json).unwrap_or(Value::Null)
}

/// The menu opened for demo J's device; while it is open another device starts playing (as the poll finds a headset
/// plugged in); then the menu's second EQ is chosen with the keys.
fn choice_after_the_device_changed(c: &mut Ctx) -> Value {
    let speakers = json!({"key": "speakers", "device": "Speakers (Realtek)", "profiles": ["Speaker EQ A",
        "Speaker EQ B"], "active": 0, "hotkey": "Ctrl+Alt+Space", "notify": true});
    let mut r = json!({});
    let Some(menu) = c.open_menu() else { return r };
    let before = c.records_now();
    c.run.send(&format!("state {speakers}"));
    r["state_reached_the_tray"] =
        json!(c.shell.wait(limit(5.0), |x| x[before..].iter().any(|x| x.tip_text().contains("Speakers (Realtek)"))));
    r["menu_heading"] = menu_items(menu).get(2).map(|i| i["text"].clone()).unwrap_or(Value::Null);
    let at_choice = c.records_now();
    let chosen_before = c.run.find(is_chosen).len();
    r["path"] = json!(c.choose(menu, 5));
    r["chosen"] = c.run.wait_nth(chosen_before + 1, limit(5.0), is_chosen).unwrap_or(Value::Null);
    c.shell.wait(limit(5.0), |x| x[at_choice..].iter().any(|x| x.flags & 0x10 != 0));
    let records = c.shell.records();
    let balloon = records[at_choice..].iter().position(|x| x.flags & 0x10 != 0).map(|p| at_choice + p);
    r["balloon"] = balloon.map(|i| record_json(&records[i])).unwrap_or(Value::Null);
    r["tip_then"] = last_tip(&records[..balloon.unwrap_or(records.len())]);
    r
}

/// The menu opened while the playing device has two EQs; while it is open the second one goes (deleted in
/// Profiles); then it is chosen from the menu.
fn choice_of_a_profile_gone(c: &mut Ctx) -> Value {
    let one_left = json!({"key": "speakers", "device": "Speakers (Realtek)", "profiles": ["Speaker EQ A"],
        "active": 0, "hotkey": "Ctrl+Alt+Space", "notify": true});
    let mut r = json!({});
    let Some(menu) = c.open_menu() else { return r };
    r["menu"] = json!(menu_items(menu).iter().map(|i| i["text"].clone()).collect::<Vec<_>>());
    let before = c.records_now();
    c.run.send(&format!("state {one_left}"));
    r["state_reached_the_tray"] =
        json!(c.shell.wait(limit(5.0), |x| x[before..].iter().any(|x| x.message == 1 && x.flags & 4 != 0)));
    let at_choice = c.records_now();
    let chosen_before = c.run.find(is_chosen).len();
    r["path"] = json!(c.choose(menu, 5));
    r["chosen"] = c.run.wait_nth(chosen_before + 1, limit(5.0), is_chosen).unwrap_or(Value::Null);
    // (the app handles its inputs in order, and the tray its calls: what the choice asked of the taskbar comes
    // before this balloon)
    c.run.send("balloon marker\tafter the choice");
    r["marker_seen"] = json!(c.shell.wait(limit(5.0), |x| x[at_choice..].iter().any(|x| x.title_text() == "marker")));
    let records = c.shell.records();
    let marker =
        records[at_choice..].iter().position(|x| x.title_text() == "marker").map_or(records.len(), |p| at_choice + p);
    r["between"] = json!(records[at_choice..marker].iter().map(record_json).collect::<Vec<_>>());
    r["tip_then"] = last_tip(&records[..marker]);
    r
}

/// A device and EQs whose names have "&": what a screen reader reads of the menu, and each item's key.
fn names_with_ampersands(c: &mut Ctx) -> Value {
    let state = json!({"key": "rb", "device": "R&B Headphones", "profiles": ["Bass & Treble", "R&B"], "active": 0,
        "hotkey": "Ctrl+Alt+Space", "notify": true});
    let before = c.records_now();
    c.run.send(&format!("state {state}"));
    c.shell.wait(limit(5.0), |x| x[before..].iter().any(|x| x.tip_text().contains("R&B Headphones")));
    let Some(menu) = c.open_menu() else { return Value::Null };
    let mut r = json!({"reader": screen_reader(menu), "items": menu_items(menu)});
    r["closed"] = json!(c.close_menu(menu));
    r
}

/// The tray made before anything sets the program's DPI awareness (S7_DPI=late), then Tauri and its window.
fn late_run() -> &'static Value {
    static LATE: OnceLock<Value> = OnceLock::new();
    LATE.get_or_init(|| {
        let desk = Desktop::new("late");
        let shell = Shell::start(&desk);
        let work = scratch("late");
        let run = Run::start(
            common::EXE,
            &["--tray"],
            &desk,
            &work,
            &[
                ("S7_WORK".into(), work.display().to_string()),
                ("S7_AUMID".into(), format!("AutoEQStudio.S7Test.Late{}", std::process::id())),
                ("S7_DPI".into(), "late".into()),
            ],
        );
        let mut report = json!({});
        report["added"] = run.wait_nth(1, limit(20.0), |e| e["what"] == json!("added")).unwrap_or(Value::Null);
        let _ = run.wait_event("tauri-ready", limit(20.0));
        run.send("open");
        report["page"] = run.wait_event("page-ready", limit(30.0)).unwrap_or(Value::Null);
        run.send("quit");
        report["exit_code"] = json!(run.wait_exit(limit(10.0)));
        drop(shell);
        report
    })
}

fn r() -> &'static Value {
    let m = &main_run().report;
    assert!(m.get("failed").is_none(), "the main run failed: {} {}", m["failed"], m["events"]);
    m
}

#[test]
fn the_test_build_runs_on_a_desktop_of_its_own_and_never_touches_the_owners() {
    let m = r();
    let start = &m["start"];
    assert!(start["desktop"].as_str().is_some_and(|d| d.starts_with("aeq-s7-main")), "its own desktop: {start}");
    let watch = &m["watch"];
    assert!(watch["looks"].as_u64().unwrap_or(0) > 10, "the watch looked: {watch}");
    assert_eq!(watch["focus_taken"], json!(0), "the owner's foreground window was never one of the run's: {watch}");
    assert_eq!(watch["owner_desktop_windows"], json!(0), "no window of the run on the owner's desktop: {watch}");
    assert_eq!(m["exit_code"], json!(0), "the test build ended by itself after Exit: {}", m["exit_code"]);
    assert!(m["ms_exit_to_no_process"].is_number(), "nothing of the run left");
    assert_eq!(m["notes"], json!([]), "no step went wrong");
}

#[test]
fn print_the_numbers() {
    let m = r();
    let b = bare_run();
    let pick = |v: &Value| {
        json!({"own_private": v["own"]["private_mb"], "own_ws": v["own"]["working_set_mb"],
        "own_private_ws": v["own"]["private_working_set_mb"], "all": v["all"]})
    };
    let numbers = json!({
        "ms_start_to_icon": m["ms_start_to_icon"],
        "tray_event_added": m["tray_event_added"],
        "tray_only": pick(&m["memory_tray_only"]),
        "after_menus": pick(&m["memory_after_menus"]),
        "bare_tray_only": pick(&b["memory_tray_only"]),
        "bare_after_menu": pick(&b["memory_after_menu"]),
        "round_1": {
            "page_ready": m["window_round_1"]["page_ready"],
            "open": pick(&m["window_round_1"]["memory_open"]),
            "hidden": pick(&m["window_round_1"]["memory_hidden"]),
            "destroyed": pick(&m["window_round_1"]["memory_destroyed"]),
            "trimmed": pick(&m["window_round_1"]["memory_trimmed"]),
            "ms_to_one_process": m["window_round_1"]["ms_destroyed_to_one_process"],
        },
        "round_2": {
            "page_ready": m["window_round_2"]["page_ready"],
            "open": pick(&m["window_round_2"]["memory_open"]),
            "destroyed": pick(&m["window_round_2"]["memory_destroyed"]),
            "trimmed": pick(&m["window_round_2"]["memory_trimmed"]),
            "ms_to_one_process": m["window_round_2"]["ms_destroyed_to_one_process"],
        },
        "menu_light": {"window": m["menu_light"]["window"], "drawn": m["menu_light"]["drawn"], "opening": m["menu_light"]["opening"],
            "frame": m["menu_light"]["frame"]},
        "menu_dark_frame": m["menu_dark"]["frame"],
        "first_down_focus": m["menu_light"]["first_down_focus"],
        "choose_path": m["choose_path"],
        "compare_path": m["compare_path"],
        "exit_path": m["exit_path"],
        "bare_paths": [b["device_changed_while_open"]["path"], b["profile_gone_while_open"]["path"]],
    });
    println!("S7 numbers: {}", serde_json::to_string_pretty(&numbers).unwrap_or_default());
}

#[test]
fn the_icon_goes_in_with_version_4_its_tooltip_and_no_guid() {
    let m = r();
    let add = &m["add"];
    assert_eq!(add["signature"], json!(common::TRAY_SIGNATURE), "Windows' message to the taskbar: {add}");
    // (NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP)
    assert_eq!(add["flags"], json!(0x87), "message, icon, tip and the plain tooltip asked for: {add}");
    assert_eq!(
        add["guid_empty"],
        json!(true),
        "no GUID: the icon is known by its window and id, not tied to the exe's path"
    );
    assert_eq!(add["icon_colour"], json!("blue"), "an EQ on: the blue icon");
    assert_eq!(add["tip"], json!("AutoEQ Studio\nHeadphones (FiiO KA17)\nEQ: Truthear GATe (Diffuse field)"));
    assert_eq!(m["setversion"]["timeout_or_version"], json!(4), "NOTIFYICON_VERSION_4: {}", m["setversion"]);
    let px = add["icon_px"].as_u64().unwrap_or(0);
    let tray = &m["tray_event_added"];
    assert_eq!(Some(px), tray["icon_px"].as_u64(), "the icon is the small icon size of the tray's DPI: {tray}");
    assert_eq!(tray["per_monitor_v2"], json!(true), "the tray thread draws per monitor");
}

#[test]
fn the_tooltip_is_cut_at_127_units_never_inside_a_utf16_pair() {
    let m = r();
    let t = &m["long_tip"];
    let asked = m["long_tip_asked"].as_str().unwrap_or_default();
    assert!(asked.encode_utf16().count() > 127, "the test's tooltip is longer than Windows' room");
    assert!(t["tip_units"].as_u64().unwrap_or(999) <= 127, "{t}");
    assert_eq!(t["tip_valid"], json!(true), "no half of the emoji's UTF-16 pair: {t}");
    assert!(asked.starts_with(t["tip"].as_str().unwrap_or("?")), "the start of the words, as asked: {t}");
}

#[test]
fn the_menu_is_windows_own_with_owner_drawn_items_and_the_demos_words() {
    let m = r();
    let items: Vec<Value> = m["menu_light"]["items"].as_array().cloned().unwrap_or_default();
    let texts: Vec<&str> = items.iter().map(|i| i["text"].as_str().unwrap_or_default()).collect();
    assert_eq!(
        texts,
        [
            "Open AutoEQ Studio",
            "",
            "Headphones (FiiO KA17)",
            "Off",
            "Truthear GATe (Diffuse field)",
            "Truthear GATe (HMS II.3)",
            "",
            "EQ off, to compare\tCtrl+Alt+Space",
            "",
            "Exit AutoEQ Studio"
        ],
        "Windows keeps each item's words (with the hotkey after a tab)"
    );
    // (MFT_OWNERDRAW 0x100; MFT_SEPARATOR 0x800; MFS_DEFAULT 0x1000, MFS_CHECKED 0x8, MFS_DISABLED 0x3)
    assert!(items.iter().all(|i| i["type"].as_u64().unwrap_or(0) & 0x100 != 0), "every item owner-drawn");
    assert!(items[0]["state"].as_u64().unwrap_or(0) & 0x1000 != 0, "Open is the default");
    assert!(items[4]["state"].as_u64().unwrap_or(0) & 0x8 != 0, "the EQ in use is checked");
    assert!(items[2]["state"].as_u64().unwrap_or(0) & 0x3 != 0, "the heading can't be chosen");
}

#[test]
fn a_screen_reader_reads_each_item_with_its_state_and_the_hotkey() {
    let m = r();
    let reader = &m["menu_light"]["reader"];
    let names = names_of(reader);
    assert_eq!(
        names,
        [
            "Open AutoEQ Studio",
            "",
            "Headphones (FiiO KA17)",
            "Off",
            "Truthear GATe (Diffuse field)",
            "Truthear GATe (HMS II.3)",
            "",
            "EQ off, to compare\tCtrl+Alt+Space",
            "",
            "Exit AutoEQ Studio"
        ],
        "MSAA's names (Windows' words of each owner-drawn item, the hotkey after a tab): {reader}"
    );
    let items = reader["items"].as_array().cloned().unwrap_or_default();
    let state = |i: usize| items[i]["state"].as_i64().unwrap_or(0);
    assert!(state(0) & DEFAULT != 0, "Open is read as the default: {}", items[0]);
    assert!(state(4) & CHECKED != 0, "the EQ in use is read as checked: {}", items[4]);
    assert!(state(2) & UNAVAILABLE != 0, "the heading is read as unavailable: {}", items[2]);
    // (an item with no "&" in its words gets its first letter as its key: Windows' own rule for menus)
    assert_eq!(items[7]["shortcut"], json!("e"), "the first letter is the item's key: {}", items[7]);
    assert!(items.iter().all(|i| [12, 21].contains(&i["role"].as_i64().unwrap_or(0))), "menu items and separators");
}

#[test]
fn the_keys_move_through_the_menu_and_enter_chooses() {
    let m = r();
    assert!(m["chosen"].is_object(), "Down and Enter chose the second EQ: {} {}", m["choose_path"], m["chosen"]);
    let state = &m["after_choice_state"];
    assert_eq!(state["tip"], json!("AutoEQ Studio\nHeadphones (FiiO KA17)\nEQ: Truthear GATe (HMS II.3)"), "{state}");
}

#[test]
fn a_balloon_has_the_device_its_eq_line_and_the_large_blue_icon() {
    let m = r();
    let b = &m["after_choice_balloon"];
    assert_eq!(b["title"], json!("Headphones (FiiO KA17)"), "{b}");
    assert_eq!(b["info"], json!("EQ: Truthear GATe (HMS II.3)"), "{b}");
    // (NIIF_USER | NIIF_LARGE_ICON)
    assert_eq!(b["info_flags"], json!(0x24), "the app's own icon, large: {b}");
    assert_eq!(b["timeout_or_version"], json!(4000), "1.7.17's 4 s asked for (Windows decides): {b}");
    assert_eq!(b["balloon_colour"], json!("blue"), "{b}");
    assert_eq!(b["balloon_px"], json!(256), "the icon's largest picture, as 1.7.17's: {b}");
}

#[test]
fn off_to_compare_turns_the_icon_grey_and_says_so() {
    let m = r();
    let s = &m["compare_state"];
    assert_eq!(s["icon_colour"], json!("grey"), "{s}");
    assert_eq!(s["tip"], json!("AutoEQ Studio\nHeadphones (FiiO KA17)\nCompare: EQ off (same level)"), "{s}");
    assert_eq!(
        m["compare_balloon"]["info"],
        json!("EQ off to compare (2.1 dB lower). Press Ctrl+Alt+Space to turn back on."),
        "{}",
        m["compare_balloon"]
    );
    let items = m["menu_comparing"]["items"].as_array().cloned().unwrap_or_default();
    let compare = items.iter().find(|i| i["text"].as_str().unwrap_or_default().starts_with("EQ off, to compare"));
    assert!(compare.is_some_and(|i| i["state"].as_u64().unwrap_or(0) & 0x8 != 0), "checked while off: {compare:?}");
}

#[test]
fn the_hotkey_lives_on_the_trays_hidden_window() {
    let m = r();
    assert_eq!(m["hotkey_registered"]["ok"], json!(true), "the test key registered: {}", m["hotkey_registered"]);
    assert_eq!(m["hotkey_heard"], json!(true), "WM_HOTKEY reached the app");
    assert_eq!(
        m["after_hotkey_balloon"]["info"],
        json!("EQ off"),
        "the next EQ after the last is Off: {}",
        m["after_hotkey_balloon"]
    );
}

#[test]
fn explorer_starting_again_puts_the_icon_back() {
    let m = r();
    let readd = m["readd"].as_array().cloned().unwrap_or_default();
    let messages: Vec<u64> = readd.iter().map(|x| x["message"].as_u64().unwrap_or(9)).collect();
    assert_eq!(messages, [0, 4], "NIM_ADD then NIM_SETVERSION: {readd:?}");
    assert!(readd[0]["tip"].as_str().is_some_and(|t| t.starts_with("AutoEQ Studio\n")), "with its tooltip");
}

#[test]
fn the_app_runs_with_no_window_and_no_web_view_until_open() {
    let m = r();
    let all = &m["memory_tray_only"]["all"];
    assert_eq!(all["count"], json!(1), "only the program itself, no WebView2 process: {all}");
}

#[test]
fn the_web_view_is_made_on_open_destroyed_after_closing_and_made_again() {
    let m = r();
    for round in ["window_round_1", "window_round_2"] {
        let w = &m[round];
        assert!(w["page_ready"].is_object(), "{round}: the page said ready: {w}");
        assert_eq!(w["window_shown"], json!(true), "{round}: shown");
        assert!(w["memory_open"]["all"]["count"].as_u64().unwrap_or(0) > 1, "{round}: WebView2's processes run");
        assert_eq!(w["hidden"], json!(true), "{round}: closing hides it");
        assert!(w["destroyed"].is_object(), "{round}: the web view was destroyed after the window closed");
        assert!(w["ms_destroyed_to_one_process"].is_number(), "{round}: no WebView2 process left: {w}");
        assert_eq!(w["memory_destroyed"]["all"]["count"], json!(1), "{round}");
    }
}

#[test]
fn the_menu_is_drawn_in_the_demos_colours() {
    let m = r();
    for (mode, menu) in [("light", [0xe0, 0xe0, 0xe0]), ("dark", [0x19, 0x19, 0x1a])] {
        let p = &m[format!("menu_{mode}")]["picture"];
        let (w, h) = (p["w"].as_u64().unwrap_or(0) as u32, p["h"].as_u64().unwrap_or(0) as u32);
        let rgba: Vec<u8> = p["rgba"].as_array().into_iter().flatten().map(|v| v.as_u64().unwrap_or(0) as u8).collect();
        assert!(w > 0 && rgba.len() == (w * h * 4) as usize, "{mode}: a picture of the menu");
        let bg = count_near(&rgba, w, (0, 0, w, h), menu, 2);
        assert!(bg * 2 > (w * h) as usize, "{mode}: most of the menu is --menu: {bg} of {}", w * h);
    }
}

#[test]
fn the_app_has_its_test_appusermodelid_and_windows_knows_its_program() {
    let m = r();
    assert_eq!(m["start"]["app_id"]["read_back"], m["app_id_asked"], "the AppUserModelID set before any window");
    assert!(
        m["add"]["extra"].as_str().is_some_and(|p| p.ends_with("s7-tray.exe")),
        "Windows hands the taskbar the program's path with the icon: {}",
        m["add"]
    );
}

#[test]
fn the_menus_frame_is_drawn_in_the_pages_line_colour_with_the_pages_room() {
    let m = r();
    for (mode, menu, line) in
        [("light", [0xe0, 0xe0, 0xe0], [0xcc, 0xcc, 0xcc]), ("dark", [0x19, 0x19, 0x1a], [0x29, 0x29, 0x2a])]
    {
        let menu_mode = &m[format!("menu_{mode}")];
        let f = &menu_mode["frame"];
        assert_eq!(f["subclassed"], json!(true), "{mode}: the menu's window was found and its frame taken over: {f}");
        assert!(f["frames_painted"].as_u64().unwrap_or(0) > 0, "{mode}: the frame was painted: {f}");
        let p = &menu_mode["picture"];
        let (w, h) = (p["w"].as_u64().unwrap_or(0) as u32, p["h"].as_u64().unwrap_or(0) as u32);
        let rgba: Vec<u8> = p["rgba"].as_array().into_iter().flatten().map(|v| v.as_u64().unwrap_or(0) as u8).collect();
        assert!(w > 20 && h > 20, "{mode}: a picture");
        // (the outer line all round, then the menu's colour)
        for (x, y) in [(w / 2, 0), (w / 2, h - 1), (0, h / 2), (w - 1, h / 2)] {
            let got = pixel(&rgba, w, x, y);
            assert!(near(got, line, 1), "{mode}: the border at {x},{y} is --line, not {got:?} ({w} x {h})");
        }
        assert!(near(pixel(&rgba, w, w / 2, 3), menu, 1), "{mode}: inside it, --menu");
    }
    // (the rows sit the page's 1 + 5 px from the menu's edge: 7.5 px at 125 %, so 8 px; read where the first row's
    // fill begins, with the keys on it)
    let scale = m["menu_light"]["opening"]["scale"].as_f64().unwrap_or(1.0);
    let p = &m["menu_light"]["picture_hot"];
    let (w, h) = (p["w"].as_u64().unwrap_or(0) as u32, p["h"].as_u64().unwrap_or(0) as u32);
    let rgba: Vec<u8> = p["rgba"].as_array().into_iter().flatten().map(|v| v.as_u64().unwrap_or(0) as u8).collect();
    let hover = [0xce, 0xce, 0xce];
    let want = (6.0 * scale).round() as u32;
    let row_middle = want + (16.0 * scale) as u32;
    let left = (0..w / 2).find(|&x| near(pixel(&rgba, w, x, row_middle), hover, 1));
    let top = (0..h / 2).find(|&y| near(pixel(&rgba, w, w / 2, y), hover, 1));
    assert!(
        left.is_some_and(|l| l.abs_diff(want) <= 1) && top.is_some_and(|t| t.abs_diff(want) <= 1),
        "the first row's fill begins {left:?} and {top:?} px from the menu's edges, the page's {want}"
    );
}

#[test]
fn a_tray_started_before_the_taskbar_comes_in_when_the_taskbar_says_so() {
    let b = bare_run();
    assert_eq!(b["first_add"]["ok"], json!(false), "no taskbar yet: Windows refuses the icon: {}", b["first_add"]);
    assert_eq!(b["tray_window_found"], json!(true), "the tray's window waits for the taskbar");
    assert_eq!(b["added"], json!(true), "\"TaskbarCreated\" puts it in, with version 4");
    assert_eq!(b["exit_code"], json!(0), "{b}");
    assert_eq!(b["deleted"], json!(true));
}

#[test]
fn a_choice_sets_the_eq_of_the_device_its_menu_showed() {
    let b = bare_run();
    assert_eq!(b["menu_notes"], json!([]), "no step went wrong");
    let r = &b["device_changed_while_open"];
    assert_eq!(
        r["state_reached_the_tray"],
        json!(true),
        "the other device reached the tray while the menu was open: {r}"
    );
    assert_eq!(r["menu_heading"], json!("Headphones (FiiO KA17)"), "the open menu keeps the device it showed: {r}");
    let balloon = &r["balloon"];
    assert_eq!(balloon["title"], json!("Headphones (FiiO KA17)"), "the balloon is the device the menu showed: {r}");
    assert_eq!(balloon["info"], json!("EQ: Truthear GATe (HMS II.3)"), "with the EQ chosen in it: {r}");
    let tip = &r["tip_then"];
    assert_eq!(
        tip["tip"],
        json!("AutoEQ Studio\nSpeakers (Realtek)\nEQ: Speaker EQ A"),
        "the device playing now keeps its EQ: {r}"
    );
    assert_eq!(tip["icon_colour"], json!("blue"), "{r}");
}

#[test]
fn a_choice_of_a_profile_gone_since_the_menu_opened_changes_nothing() {
    let b = bare_run();
    let r = &b["profile_gone_while_open"];
    assert_eq!(r["state_reached_the_tray"], json!(true), "the profile went while the menu was open: {r}");
    assert!(r["chosen"].is_object() && r["marker_seen"] == json!(true), "the item was chosen: {r}");
    assert_eq!(r["between"], json!([]), "no tooltip, icon or balloon from the choice: {r}");
    let tip = &r["tip_then"];
    assert_eq!(tip["tip"], json!("AutoEQ Studio\nSpeakers (Realtek)\nEQ: Speaker EQ A"), "{r}");
    assert_eq!(tip["icon_colour"], json!("blue"), "{r}");
}

#[test]
fn names_with_an_ampersand_are_read_as_drawn_and_keep_their_first_letter_as_key() {
    let b = bare_run();
    let r = &b["ampersands"];
    let reader = &r["reader"];
    let names = names_of(reader);
    assert_eq!(names.get(2..6), Some(&["R&B Headphones", "Off", "Bass & Treble", "R&B"].map(String::from)[..]), "{r}");
    let items = reader["items"].as_array().cloned().unwrap_or_default();
    let keys: Vec<&str> = (2..6).map(|i| items.get(i).and_then(|x| x["shortcut"].as_str()).unwrap_or("?")).collect();
    assert_eq!(keys, ["r", "o", "b", "r"], "each item's key is its first letter, not the one after an \"&\": {r}");
    assert_eq!(r["closed"], json!(true));
}

#[test]
fn the_tray_thread_and_the_window_draw_per_monitor_whatever_starts_first() {
    let m = r();
    let page = &m["window_round_1"]["page_ready"];
    assert_eq!(page["awareness"], json!(2), "the main window draws per monitor: {page}");
    // (without the program's own call and the tray thread's: the trap that rule 2 of DECISION.md closes)
    let late = late_run();
    println!("S7 late: {late}");
    assert_eq!(late["exit_code"], json!(0), "{late}");
    assert_eq!(late["added"]["per_monitor_v2"], json!(false), "the tray made first doesn't draw per monitor: {late}");
}

/// A menu as the checks read it from outside: after each Down, a reading of the item lit before, then one of none
/// lit (the moment between one item's light going and the next one's coming: the runs' paths had -1 in them), then
/// the new item. Enter chooses the item the menu has lit, whatever was read.
struct ReadMenu {
    stops: Vec<i64>,
    at: Option<usize>,
    readings: std::collections::VecDeque<i64>,
    downs: usize,
    chosen: Option<i64>,
}

impl ReadMenu {
    fn lit_now(&self) -> i64 {
        self.at.map_or(-1, |i| self.stops[i])
    }

    fn press(&mut self, vk: u16) {
        if vk == VK_DOWN {
            self.downs += 1;
            let before = self.lit_now();
            self.at = Some(self.at.map_or(0, |i| (i + 1) % self.stops.len()));
            self.readings.extend([before, -1]);
        } else if vk == VK_RETURN {
            self.chosen = Some(self.lit_now());
        }
    }

    fn read(&mut self) -> i64 {
        self.readings.pop_front().unwrap_or_else(|| self.lit_now())
    }
}

#[test]
fn the_keys_walk_waits_for_the_next_item_to_light() {
    // (where Down stops in the demo's menu: Open, the heading, Off, the two EQs, EQ off to compare, Exit)
    let stops = [0, 2, 3, 4, 5, 7, 9];
    for target in [5, 9] {
        let menu = std::cell::RefCell::new(ReadMenu {
            stops: stops.to_vec(),
            at: None,
            readings: Default::default(),
            downs: 0,
            chosen: None,
        });
        let path =
            common::walk(target, Duration::from_secs(1), |vk| menu.borrow_mut().press(vk), || menu.borrow_mut().read());
        let menu = menu.borrow();
        let want: Vec<i64> = stops.iter().copied().take_while(|&s| s != target).chain([target]).collect();
        assert_eq!(path, want, "one Down for each item, none skipped or counted twice");
        assert_eq!(menu.chosen, Some(target), "Enter chose item {target}: {path:?}");
        assert_eq!(menu.downs, want.len(), "no Down more than needed: {path:?}");
    }
}
