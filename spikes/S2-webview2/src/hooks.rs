//! What the program's own windows are told: a log of the messages that matter here (keys, the window menu,
//! right-clicks), what the web view says about each key before the page gets it (WebView2's AcceleratorKeyPressed),
//! and a guard that no menu window is ever made on the window's thread. Everything is installed on the window's
//! thread (where Windows runs these procedures) and only logs, except the guards:
//! - WM_SYSCOMMAND's SC_KEYMENU and SC_MOUSEMENU, and WM_CONTEXTMENU, are kept from Windows' default handling (no
//!   window menu opens; no beep for a key that no menu takes) unless `LET_MENUS` is on;
//! - with `LET_MENUS` on (only on a desktop of its own, and only when no "menu pop-up" sound is set), Windows'
//!   default handling runs; a menu that starts on the window's thread has its items read (WM_INITMENUPOPUP) and its
//!   window refused before it is made (a CBT hook refuses class "#32768"), so no menu shows and no sound plays.
//!
//! The CBT hook also logs each system command that Windows' default handling is about to carry out (a move started
//! by a press on the title bar, a maximize by a double-click). With `TELL_PRESSES` on, a press on the title bar's
//! drag region is told to every page, as the app's G5 window code would (S2's rule for GH-R03 and R05).

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use serde_json::{Value, json};
use tauri::Emitter;
use webview2_com::AcceleratorKeyPressedEventHandler;
use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_KEY_EVENT_KIND, COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN, COREWEBVIEW2_KEY_EVENT_KIND_KEY_UP,
    COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN, COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_UP,
    COREWEBVIEW2_PHYSICAL_KEY_STATUS, ICoreWebView2Controller,
};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::BOOL;

use crate::win::class_name;

static LOG: Mutex<Vec<Value>> = Mutex::new(Vec::new());
pub static LET_MENUS: AtomicBool = AtomicBool::new(false);
pub static TELL_PRESSES: AtomicBool = AtomicBool::new(false);
const TOP: usize = 0x5332;
const INNER: usize = 0x5333;
/// A message of the spike's own, posted after the messages of a measurement: a window handles posted messages in
/// order, so when this one comes, everything the earlier ones set off on this thread is done (and logged).
pub const BARRIER: u32 = WM_APP + 0x53;

fn log(v: Value) {
    LOG.lock().unwrap().push(v);
}

/// Everything logged since the last call.
pub fn take() -> Vec<Value> {
    std::mem::take(&mut *LOG.lock().unwrap())
}

/// Everything logged until the barrier numbered `n` came (at most 3 s), without the barrier itself.
pub fn take_through_barrier(n: usize) -> Vec<Value> {
    let start = std::time::Instant::now();
    let mut got = Vec::new();
    loop {
        got.extend(take());
        let pos = got.iter().position(|v| v["barrier"] == json!(n));
        if let Some(p) = pos {
            got.remove(p);
            return got;
        }
        if start.elapsed() > std::time::Duration::from_secs(3) {
            got.push(json!({"barrier": "did not come in 3 s"}));
            return got;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}

fn name(msg: u32) -> Option<&'static str> {
    Some(match msg {
        WM_SYSCOMMAND => "WM_SYSCOMMAND",
        WM_CONTEXTMENU => "WM_CONTEXTMENU",
        WM_INITMENU => "WM_INITMENU",
        WM_INITMENUPOPUP => "WM_INITMENUPOPUP",
        WM_ENTERMENULOOP => "WM_ENTERMENULOOP",
        WM_EXITMENULOOP => "WM_EXITMENULOOP",
        WM_NCRBUTTONDOWN => "WM_NCRBUTTONDOWN",
        WM_NCRBUTTONUP => "WM_NCRBUTTONUP",
        WM_RBUTTONDOWN => "WM_RBUTTONDOWN",
        WM_RBUTTONUP => "WM_RBUTTONUP",
        WM_NCLBUTTONDOWN => "WM_NCLBUTTONDOWN",
        WM_NCLBUTTONUP => "WM_NCLBUTTONUP",
        WM_NCLBUTTONDBLCLK => "WM_NCLBUTTONDBLCLK",
        WM_SYSKEYDOWN => "WM_SYSKEYDOWN",
        WM_SYSKEYUP => "WM_SYSKEYUP",
        WM_SYSCHAR => "WM_SYSCHAR",
        WM_KEYDOWN => "WM_KEYDOWN",
        WM_KEYUP => "WM_KEYUP",
        WM_CHAR => "WM_CHAR",
        WM_HELP => "WM_HELP",
        WM_MENUCHAR => "WM_MENUCHAR",
        WM_ACTIVATE => "WM_ACTIVATE",
        WM_SETTINGCHANGE => "WM_SETTINGCHANGE",
        _ => return None,
    })
}

fn sc_name(sc: u32) -> String {
    match sc {
        SC_KEYMENU => "SC_KEYMENU".into(),
        SC_MOUSEMENU => "SC_MOUSEMENU".into(),
        SC_MOVE => "SC_MOVE".into(),
        SC_SIZE => "SC_SIZE".into(),
        SC_MINIMIZE => "SC_MINIMIZE".into(),
        SC_MAXIMIZE => "SC_MAXIMIZE".into(),
        SC_RESTORE => "SC_RESTORE".into(),
        SC_CLOSE => "SC_CLOSE".into(),
        other => format!("0x{other:04X}"),
    }
}

/// The system menu's items as Windows set them up just before showing it: (name, enabled).
fn menu_items(menu: HMENU) -> Vec<Value> {
    let n = unsafe { GetMenuItemCount(Some(menu)) };
    (0..n.max(0))
        .filter_map(|i| {
            let id = unsafe { GetMenuItemID(menu, i) };
            let state = unsafe { GetMenuState(menu, i as u32, MF_BYPOSITION) };
            if state & MF_SEPARATOR.0 != 0 {
                return None;
            }
            let mut buf = [0u16; 64];
            let len = unsafe { GetMenuStringW(menu, i as u32, Some(&mut buf), MF_BYPOSITION) } as usize;
            let text = String::from_utf16_lossy(&buf[..len]).replace('&', "");
            let text = text.split('\t').next().unwrap_or_default().to_string();
            Some(json!({"item": text, "command": sc_name(id), "enabled": state & (MF_GRAYED.0 | MF_DISABLED.0) == 0}))
        })
        .collect()
}

unsafe extern "system" fn top_proc(h: HWND, msg: u32, w: WPARAM, l: LPARAM, id: usize, _: usize) -> LRESULT {
    if msg == BARRIER {
        log(json!({"barrier": w.0}));
        return LRESULT(0);
    }
    if let Some(n) = name(msg) {
        let window = if id == TOP { "the program's window".to_string() } else { class_name(h) };
        let mut e = json!({"window": window, "message": n, "wparam": w.0, "lparam": l.0});
        if msg == WM_SYSCOMMAND {
            e["command"] = json!(sc_name(w.0 as u32 & 0xFFF0));
        }
        if msg == WM_INITMENUPOPUP && (l.0 >> 16) & 0xFFFF != 0 {
            e["system_menu"] = Value::Array(menu_items(HMENU(w.0 as _)));
            // (the CBT hook refuses the menu's window; this ends the menu's loop as well)
            let _ = unsafe { EndMenu() };
        }
        if msg == WM_CONTEXTMENU {
            e["from"] = json!(class_name(HWND(w.0 as _)));
            e["point"] = json!([(l.0 & 0xFFFF) as i16, ((l.0 >> 16) & 0xFFFF) as i16]);
        }
        log(e);
        // A press on the drag region, as it reaches the program's window (measured, DECISION.md): the left button as
        // the move that WebView2's drag region window asks for (SC_MOVE with HTCAPTION: a press on the title bar;
        // a move chosen with the keys has no HTCAPTION), the right button as its release.
        let title_bar_press = match msg {
            WM_SYSCOMMAND => w.0 & 0xFFFF == (SC_MOVE | HTCAPTION) as usize,
            WM_NCRBUTTONUP => w.0 == HTCAPTION as usize,
            _ => false,
        };
        if id == TOP && title_bar_press && TELL_PRESSES.load(Ordering::SeqCst) {
            tell_pressed(n);
        }
        let lets = LET_MENUS.load(Ordering::SeqCst);
        let menu_command = msg == WM_SYSCOMMAND && matches!(w.0 as u32 & 0xFFF0, SC_KEYMENU | SC_MOUSEMENU);
        if !lets && (menu_command || msg == WM_CONTEXTMENU) && id == TOP {
            log(json!({"window": "the program's window", "kept_from_windows": n}));
            return LRESULT(0);
        }
    }
    unsafe { DefSubclassProc(h, msg, w, l) }
}

/// Every page is told of a press on the title bar (the event the pages send each other on a press): the page never
/// gets the right button there, and the left one only after Windows' move. From a thread of its own: Tauri would
/// otherwise run the pages' scripts inside this window procedure.
fn tell_pressed(message: &str) {
    log(json!({"told_the_pages": message}));
    if let Some(app) = crate::APP.get().cloned() {
        std::thread::spawn(move || {
            let _ = app.emit("s2-pointer-pressed", json!({"from": "rust"}));
        });
    }
}

unsafe extern "system" fn cbt(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    // (Windows' default handling is about to carry out a system command: SC_KEYMENU, SC_MOUSEMENU…)
    if code == HCBT_SYSCOMMAND as i32 {
        log(json!({"windows_carries_out": sc_name(w.0 as u32 & 0xFFF0), "lparam": l.0}));
    }
    if code == HCBT_CREATEWND as i32 {
        let class = class_name(HWND(w.0 as _));
        if class == "#32768" {
            log(json!({"menu_window": "refused before it was made", "class": class}));
            return LRESULT(1);
        }
    }
    unsafe { CallNextHookEx(None, code, w, l) }
}

/// Installs the logs and guards: call on the window's thread. `inner`: the program's own windows inside the
/// window (WebView2's host windows, among them the drag regions' windows), logged only.
pub fn install(top: HWND, inner: &[HWND]) -> Value {
    let top_ok = unsafe { SetWindowSubclass(top, Some(top_proc), TOP, 0) }.as_bool();
    let inner_ok = log_inner(inner);
    let hook = unsafe { SetWindowsHookExW(WH_CBT, Some(cbt), None, GetCurrentThreadId()) };
    json!({"subclassed_top": top_ok, "subclassed_inner": inner_ok, "menu_guard": hook.is_ok()})
}

/// Logs the messages of these inner windows too (again for one already logged): WebView2 makes its drag regions'
/// windows anew when the page's layout changes (seen: a barrier posted to the window found over the drag region
/// never came back). Call on the window's thread.
pub fn log_inner(inner: &[HWND]) -> usize {
    inner.iter().filter(|&&d| unsafe { SetWindowSubclass(d, Some(top_proc), INNER, 0) }.as_bool()).count()
}

fn kind_name(k: COREWEBVIEW2_KEY_EVENT_KIND) -> &'static str {
    match k {
        COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN => "key down",
        COREWEBVIEW2_KEY_EVENT_KIND_KEY_UP => "key up",
        COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN => "system key down",
        COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_UP => "system key up",
        _ => "other",
    }
}

/// WebView2's AcceleratorKeyPressed: the program sees each key that is not text (F1, a key with Ctrl or Alt…)
/// before the page does, and could keep it from the page (SetHandled). Here it only logs.
pub fn watch_keys(controller: &ICoreWebView2Controller) -> bool {
    let handler = AcceleratorKeyPressedEventHandler::create(Box::new(|_, args| {
        if let Some(args) = args {
            let mut kind = COREWEBVIEW2_KEY_EVENT_KIND::default();
            let mut vk = 0u32;
            let mut status = COREWEBVIEW2_PHYSICAL_KEY_STATUS::default();
            let mut handled = BOOL(0);
            unsafe {
                args.KeyEventKind(&mut kind)?;
                args.VirtualKey(&mut vk)?;
                args.PhysicalKeyStatus(&mut status)?;
                args.Handled(&mut handled)?;
            }
            log(json!({"accelerator_key": kind_name(kind), "vk": vk, "was_down": status.WasKeyDown.as_bool(),
                       "alt": status.IsMenuKeyDown.as_bool(), "handled_before": handled.as_bool()}));
        }
        Ok(())
    }));
    let mut token = 0i64;
    unsafe { controller.add_AcceleratorKeyPressed(&handler, &mut token) }.is_ok()
}
