//! The measurements, in one run of the test build. Each group returns what was seen, raw; tests\probe.rs works out
//! the answers from it and checks them.
//!
//! Two kinds of input, never mixed in one measurement:
//! - "real": Windows key and mouse messages posted to the web view's own windows, as Windows delivers them: a key
//!   to the window that has the keyboard in the browser's input thread (GetGUIThreadInfo's hwndFocus), a click to
//!   the window under the pointer (Chrome_RenderWidgetHostHWND), a right-click on a drag region to the window that
//!   answers "title bar" there. The browser's own message handling, Windows' default handling (DefWindowProc) and
//!   WebView2's AcceleratorKeyPressed all run. Ctrl or Alt held: Windows' key state of the browser's input thread
//!   says so (win::with_keys_held), as a posted message carries no key state;
//! - "synthetic": the DevTools protocol's Input.dispatchKeyEvent and Input.dispatchMouseEvent, made inside the
//!   browser.

use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use tauri::{AppHandle, Manager};
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::{Config, cdp, hooks, win};

const VK_TAB: u16 = 0x09;
const VK_BACK: u16 = 0x08;
const VK_SHIFT: u16 = 0x10;
const VK_SPACE: u16 = 0x20;
const VK_LEFT: u16 = 0x25;
const VK_CONTROL: u16 = 0x11;
const VK_LCONTROL: u16 = 0xA2;
const VK_MENU: u16 = 0x12;
const VK_LMENU: u16 = 0xA4;
const VK_F1: u16 = 0x70;
const VK_F5: u16 = 0x74;
const VK_Z: u16 = 0x5A;
const VK_OEM_PLUS: u16 = 0xBB;

struct Ctx<'a> {
    app: &'a AppHandle,
    top: HWND,
    /// Where Windows sends a key (the browser's window with the keyboard) and a click (the page's own window).
    keys: HWND,
    mouse: HWND,
    browser_thread: u32,
    private: bool,
    /// The run's folder: pictures of the ring go there.
    work: std::path::PathBuf,
}

impl Ctx<'_> {
    fn page(&self, expr: &str) -> Value {
        cdp::eval(self.app, expr).unwrap_or_else(|e| json!({"error": e}))
    }
    fn wait(&self, expr: &str, ms: u64) -> bool {
        let came = cdp::wait_for(self.app, expr, Duration::from_millis(ms)).is_some();
        if !came {
            TIMED_OUT.lock().unwrap().push(json!({"waited_ms": ms, "for": expr}));
        }
        came
    }
    fn take(&self) -> Value {
        self.page("__s2.take()")
    }
    fn cdp(&self, method: &str, params: Value) -> Value {
        cdp::call(self.app, method, params).unwrap_or_else(|e| json!({"error": e}))
    }
    /// Runs `f` on the window's thread and waits for it.
    fn on_main<T: Send + 'static>(&self, f: impl FnOnce() -> T + Send + 'static) -> Option<T> {
        let (tx, rx) = std::sync::mpsc::channel();
        let _ = self.app.run_on_main_thread(move || {
            let _ = tx.send(f());
        });
        rx.recv_timeout(Duration::from_secs(10)).ok()
    }

    // ---- real Windows key messages
    fn post_key_to(&self, hwnd: HWND, vk: u16, released: bool, repeat: bool) -> bool {
        let msg = if released { WM_KEYUP } else { WM_KEYDOWN };
        win::post(hwnd, msg, vk as usize, win::key_lparam(vk, released, repeat, false))
    }
    fn post_key(&self, vk: u16, released: bool, repeat: bool) -> bool {
        self.post_key_to(self.keys, vk, released, repeat)
    }
    fn post_sys_key(&self, vk: u16, released: bool) -> bool {
        let msg = if released { WM_SYSKEYUP } else { WM_SYSKEYDOWN };
        win::post(self.keys, msg, vk as usize, win::key_lparam(vk, released, false, true))
    }
    fn keyup_seen(&self, code: &str, ms: u64) -> bool {
        self.wait(&format!("__s2.log.some(e => e.type === 'keyup' && e.code === '{code}')"), ms)
    }
    /// A key pressed and let go (real), then the page's keyup of it waited for.
    fn real_press(&self, vk: u16, code: &str) -> bool {
        self.post_key(vk, false, false);
        self.post_key(vk, true, false);
        self.keyup_seen(code, 3000)
    }
    /// The same with Ctrl held (its own messages and Windows' key state).
    fn real_ctrl_press(&self, vk: u16, code: &str) -> bool {
        let (seen, _) = win::with_keys_held(self.browser_thread, &[VK_CONTROL, VK_LCONTROL], || {
            self.post_key(VK_CONTROL, false, false);
            let seen = self.real_press(vk, code);
            self.post_key(VK_CONTROL, true, false);
            self.keyup_seen("ControlLeft", 3000);
            seen
        });
        seen
    }

    // ---- synthetic input: the DevTools protocol
    fn cdp_key(&self, kind: &str, key: &str, code: &str, vk: u32, modifiers: u32, repeat: bool) -> Value {
        let mut p = json!({"type": kind, "key": key, "code": code, "windowsVirtualKeyCode": vk,
                           "nativeVirtualKeyCode": vk, "modifiers": modifiers, "autoRepeat": repeat});
        if kind == "keyDown" && key.chars().count() == 1 {
            p["text"] = json!(key);
        }
        self.cdp("Input.dispatchKeyEvent", p)
    }
    fn cdp_press(&self, key: &str, code: &str, vk: u32, modifiers: u32) {
        let printable = key.chars().count() == 1 && modifiers & 2 == 0;
        self.cdp_key(if printable { "keyDown" } else { "rawKeyDown" }, key, code, vk, modifiers, false);
        self.cdp_key("keyUp", key, code, vk, modifiers, false);
    }
    fn centre(&self, id: &str) -> (f64, f64, f64) {
        let c = self.page(&format!("__s2.centre('{id}')"));
        (c[0].as_f64().unwrap_or(0.0), c[1].as_f64().unwrap_or(0.0), c[2].as_f64().unwrap_or(1.0))
    }
    fn cdp_mouse(&self, kind: &str, id: &str) {
        let (x, y, _) = self.centre(id);
        let button = if kind == "mouseMoved" { "none" } else { "left" };
        self.cdp("Input.dispatchMouseEvent", json!({"type": kind, "x": x, "y": y, "button": button, "clickCount": 1}));
    }
    fn cdp_click(&self, id: &str) {
        for kind in ["mouseMoved", "mousePressed", "mouseReleased"] {
            self.cdp_mouse(kind, id);
        }
    }
    /// A real left click: WM_MOUSEMOVE, WM_LBUTTONDOWN and WM_LBUTTONUP posted at the control's middle.
    fn real_click(&self, id: &str) -> bool {
        let (x, y, k) = self.centre(id);
        let l = (((y * k).round() as isize) << 16) | ((x * k).round() as isize & 0xFFFF);
        win::post(self.mouse, WM_MOUSEMOVE, 0, l);
        win::post(self.mouse, WM_LBUTTONDOWN, 1, l);
        win::post(self.mouse, WM_LBUTTONUP, 0, l);
        self.wait(&format!("__s2.log.some(e => e.type === 'click' && e.target === '{id}')"), 3000)
    }
    fn state(&self) -> Value {
        self.page("__s2.state()")
    }
    /// The program's log until a barrier posted to `hwnd` (a window of this program) comes back: everything the
    /// messages posted to it before set off on this thread is in.
    fn barrier(&self, hwnd: HWND) -> Vec<Value> {
        let n = BARRIERS.fetch_add(1, Ordering::SeqCst);
        win::post(hwnd, hooks::BARRIER, n, 0);
        hooks::take_through_barrier(n)
    }
}

/// The waits that ran out of time (a condition that never came true), reported with the run.
static TIMED_OUT: std::sync::Mutex<Vec<Value>> = std::sync::Mutex::new(Vec::new());

static BARRIERS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(1);

fn timed(times: &mut Value, name: &str, f: impl FnOnce() -> Value) -> Value {
    let t0 = Instant::now();
    let v = f();
    times[name] = json!(t0.elapsed().as_millis() as u64);
    v
}

pub fn run(app: &AppHandle, cfg: &Config) -> Value {
    let (desktop, input_desktop) = win::desktops();
    let private = !desktop.is_empty() && desktop != input_desktop && !input_desktop.starts_with('(');
    let mut r = json!({
        "case": cfg.case,
        "webview2": tauri::webview_version().unwrap_or_default(),
        "desktop": desktop,
        "input_desktop": input_desktop,
        "private_desktop": private,
        "windows_settings": win::settings(),
        "menu_popup_sound": win::menu_popup_sound(),
    });
    let Some(_) = cdp::wait_for(app, "!!(window.__s2 && window.__s2.ready)", Duration::from_secs(30)) else {
        r["failed"] = json!("the page did not load in 30 s");
        return r;
    };
    r["page_ready_ms"] = json!(cfg.started.elapsed().as_millis() as u64);
    let window = app.get_webview_window("main").expect("main");
    if cfg.case != "main" && cfg.case != "browser_keys_off" {
        // a browser-option case: the media features as the page starts, nothing sent
        r["media"] = cdp::eval(app, "__s2.mediaSettled()").unwrap_or_else(|e| json!(e));
        return r;
    }
    // Input only on a desktop of its own: there the window shows, can be active and gets input as a real window
    // would, and nothing of it reaches the owner's screen, keyboard or mouse.
    if !private {
        r["failed"] = json!("not on a desktop of its own: nothing sent");
        return r;
    }
    let _ = window.show();
    r["shown"] = json!(private);
    let top = HWND(window.hwnd().expect("hwnd").0);
    let tree = win::tree(top);
    r["tree"] = Value::Array(tree.iter().map(|w| w.json()).collect());
    let me = std::process::id();
    let Some(legacy) = tree.iter().find(|w| w.class == "Chrome_RenderWidgetHostHWND").cloned() else {
        r["failed"] = json!("no Chrome_RenderWidgetHostHWND under the window");
        return r;
    };
    // Input only once the page has the focus and the browser thread has a window with the keyboard (where Windows
    // sends a key).
    let t0 = Instant::now();
    cdp::wait_for(app, "document.hasFocus()", Duration::from_secs(5));
    let mut keyboard = win::focus_window(legacy.tid);
    while keyboard.is_none() && t0.elapsed() < Duration::from_secs(5) {
        std::thread::sleep(Duration::from_millis(2));
        keyboard = win::focus_window(legacy.tid);
    }
    r["focus_ready_ms"] = json!(t0.elapsed().as_millis() as u64);
    let Some(keys) = keyboard else {
        r["failed"] = json!("the web view never got the keyboard");
        return r;
    };
    let ctx = Ctx { app, top, keys, mouse: legacy.hwnd, browser_thread: legacy.tid, private, work: cfg.work.clone() };
    let inner: Vec<isize> = tree.iter().filter(|w| w.pid == me).map(|w| w.hwnd.0 as isize).collect();
    let top_raw = top.0 as isize;
    r["hooks"] = ctx
        .on_main(move || hooks::install(HWND(top_raw as _), &inner.iter().map(|&h| HWND(h as _)).collect::<Vec<_>>()))
        .unwrap_or(Value::Null);
    let (tx, rx) = std::sync::mpsc::channel();
    let _ = window.with_webview(move |v| {
        let _ = tx.send(hooks::watch_keys(&v.controller()));
    });
    r["watching_keys"] = json!(rx.recv_timeout(Duration::from_secs(10)).unwrap_or(false));
    r["style"] = win::style(top);
    r["keys_ready"] = keys_ready(&ctx);
    r["at_load"] = ctx.page("__s2.at_load");
    r["input_state"] = json!({"browser_thread": win::focus_of(ctx.browser_thread), "page": ctx.state()});
    let mut times = json!({});
    if cfg.case == "browser_keys_off" {
        r["browser_keys"] = timed(&mut times, "browser_keys", || browser_keys(&ctx));
    } else {
        r["keys_real"] = timed(&mut times, "keys_real", || keys_real(&ctx));
        r["keys_synthetic"] = timed(&mut times, "keys_synthetic", || keys_synthetic(&ctx));
        r["window_menu"] = timed(&mut times, "window_menu", || window_menu(&ctx));
        r["media"] = timed(&mut times, "media", || media(&ctx, &window));
        r["focus"] = timed(&mut times, "focus", || focus(&ctx));
        r["emoji"] = timed(&mut times, "emoji", || emoji(&ctx));
        // last: F5 reloads the page
        r["browser_keys"] = timed(&mut times, "browser_keys", || browser_keys(&ctx));
    }
    r["ms"] = times;
    r["menus_left_showing"] = json!(win::menus_showing().len());
    r["slow_calls"] = json!(std::mem::take(&mut *cdp::SLOW.lock().unwrap()));
    r["waits_timed_out"] = json!(std::mem::take(&mut *TIMED_OUT.lock().unwrap()));
    r
}

/// Waits until a posted key reaches the page: F24 (no key of the app), sent again every 50 ms until the page logs it.
/// The first key after the window showed was lost now and then (3 runs in about 100, with the page focused and the
/// program seeing the key in AcceleratorKeyPressed), so every run starts with this.
fn keys_ready(ctx: &Ctx) -> Value {
    const VK_F24: u16 = 0x87;
    let t0 = Instant::now();
    let mut tries = 0;
    let mut came = false;
    while !came && t0.elapsed() < Duration::from_secs(5) {
        tries += 1;
        ctx.post_key(VK_F24, false, false);
        ctx.post_key(VK_F24, true, false);
        came = cdp::wait_for(
            ctx.app,
            "__s2.log.some(e => e.type === 'keyup' && e.code === 'F24')",
            Duration::from_millis(50),
        )
        .is_some();
    }
    // (F24 is a key: it turned the page's keyboard flag on, which the measurements start without)
    ctx.page("delete document.documentElement.dataset.keys, __s2.take(), 0");
    hooks::take();
    json!({"came": came, "tries": tries, "ms": t0.elapsed().as_millis() as u64})
}

/// The page's events and the program's own log since the last look.
fn seen(ctx: &Ctx) -> Value {
    json!({"page": ctx.take(), "program": hooks::take()})
}

fn reset(ctx: &Ctx) {
    ctx.page("__s2.help = 0, __s2.hotkeys = [], __s2.take(), 0");
    hooks::take();
}

fn keys_real(ctx: &Ctx) -> Value {
    let mut out = json!({});
    // Which window takes a posted key: the page's own window (Chrome_RenderWidgetHostHWND), or the window that has
    // the keyboard in the browser's input thread (where Windows sends a typed key).
    for (name, hwnd) in [("to_the_page_window", ctx.mouse), ("to_the_keyboard_window", ctx.keys)] {
        reset(ctx);
        ctx.page("__s2.focus('b1')");
        ctx.take();
        let t0 = Instant::now();
        ctx.post_key_to(hwnd, VK_F1, false, false);
        ctx.post_key_to(hwnd, VK_F1, true, false);
        let arrived = ctx.keyup_seen("F1", 3000);
        out[name] = json!({"class": win::class_name(hwnd), "arrived": arrived, "ms": t0.elapsed().as_millis() as u64,
                           "help": ctx.page("__s2.help"), "seen": seen(ctx)});
    }
    reset(ctx);
    // F1 held: the first press, three repeats (bit 30 set, as Windows sends them), the release
    ctx.post_key(VK_F1, false, false);
    for _ in 0..3 {
        ctx.post_key(VK_F1, false, true);
    }
    ctx.post_key(VK_F1, true, false);
    ctx.keyup_seen("F1", 3000);
    out["held_f1"] = json!({"help": ctx.page("__s2.help"), "seen": seen(ctx)});
    reset(ctx);
    // Ctrl+F1, first with the Ctrl key's messages only, then with Windows' key state saying Ctrl is held
    ctx.post_key(VK_CONTROL, false, false);
    ctx.real_press(VK_F1, "F1");
    ctx.post_key(VK_CONTROL, true, false);
    ctx.keyup_seen("ControlLeft", 3000);
    out["ctrl_f1_messages_only"] = json!({"help": ctx.page("__s2.help"), "seen": seen(ctx)});
    reset(ctx);
    ctx.real_ctrl_press(VK_F1, "F1");
    out["ctrl_f1"] = json!({"help": ctx.page("__s2.help"), "seen": seen(ctx)});
    reset(ctx);
    // F1 in a text box, and in a hotkey box (which takes every key itself)
    ctx.page("__s2.setText('name', 'abc', 3)");
    ctx.take();
    ctx.real_press(VK_F1, "F1");
    out["f1_in_text_box"] =
        json!({"help": ctx.page("__s2.help"), "text": ctx.page("__s2.text('name')"), "seen": seen(ctx)});
    reset(ctx);
    ctx.page("__s2.focus('hotkey')");
    ctx.take();
    ctx.real_press(VK_F1, "F1");
    out["f1_in_hotkey_box"] =
        json!({"help": ctx.page("__s2.help"), "hotkeys": ctx.page("__s2.hotkeys"), "seen": seen(ctx)});
    reset(ctx);
    out
}

fn keys_synthetic(ctx: &Ctx) -> Value {
    let mut out = json!({});
    reset(ctx);
    ctx.page("__s2.focus('b1')");
    ctx.take();
    ctx.cdp_press("F1", "F1", 112, 0);
    ctx.keyup_seen("F1", 3000);
    out["f1"] = json!({"help": ctx.page("__s2.help"), "seen": seen(ctx)});
    reset(ctx);
    ctx.cdp_key("rawKeyDown", "F1", "F1", 112, 0, false);
    for _ in 0..3 {
        ctx.cdp_key("rawKeyDown", "F1", "F1", 112, 0, true);
    }
    ctx.cdp_key("keyUp", "F1", "F1", 112, 0, false);
    ctx.keyup_seen("F1", 3000);
    out["held_f1"] = json!({"help": ctx.page("__s2.help"), "seen": seen(ctx)});
    reset(ctx);
    ctx.cdp_key("rawKeyDown", "Control", "ControlLeft", 17, 2, false);
    ctx.cdp_press("F1", "F1", 112, 2);
    ctx.cdp_key("keyUp", "Control", "ControlLeft", 17, 0, false);
    ctx.keyup_seen("ControlLeft", 3000);
    out["ctrl_f1"] = json!({"help": ctx.page("__s2.help"), "seen": seen(ctx)});
    reset(ctx);
    ctx.page("__s2.setText('name', 'abc', 3)");
    ctx.take();
    ctx.cdp_press("F1", "F1", 112, 0);
    ctx.keyup_seen("F1", 3000);
    out["f1_in_text_box"] =
        json!({"help": ctx.page("__s2.help"), "text": ctx.page("__s2.text('name')"), "seen": seen(ctx)});
    reset(ctx);
    ctx.page("__s2.focus('hotkey')");
    ctx.take();
    ctx.cdp_press("F1", "F1", 112, 0);
    ctx.keyup_seen("F1", 3000);
    out["f1_in_hotkey_box"] =
        json!({"help": ctx.page("__s2.help"), "hotkeys": ctx.page("__s2.hotkeys"), "seen": seen(ctx)});
    reset(ctx);
    out
}

fn alt_space_real(ctx: &Ctx) -> Value {
    reset(ctx);
    ctx.page("__s2.focus('b1')");
    ctx.take();
    let ((), state) = win::with_keys_held(ctx.browser_thread, &[VK_MENU, VK_LMENU], || {
        ctx.post_sys_key(VK_MENU, false);
        ctx.post_sys_key(VK_SPACE, false);
        ctx.post_sys_key(VK_SPACE, true);
        ctx.keyup_seen("Space", 3000);
    });
    ctx.post_key(VK_MENU, true, false);
    ctx.keyup_seen("AltLeft", 3000);
    let program = ctx.barrier(ctx.top);
    json!({"key_state_set": state, "page": ctx.take(), "program": program,
           "menus_showing": win::menus_showing().len()})
}

/// A point of a page element on the screen, and the windows there with their answers to "what is here?".
fn hit_test(ctx: &Ctx, id: &str) -> (isize, Option<HWND>, Value) {
    let mut wr = RECT::default();
    let _ = unsafe { GetWindowRect(ctx.mouse, &mut wr) };
    let (x, y, k) = ctx.centre(id);
    let (sx, sy) = (wr.left + (x * k).round() as i32, wr.top + (y * k).round() as i32);
    let l = ((sy as isize & 0xFFFF) << 16) | (sx as isize & 0xFFFF);
    // the window Windows finds at the point (the topmost, as a real pointer would), then its parents
    let mut answers = Vec::new();
    let mut caption = None;
    let point = windows::Win32::Foundation::POINT { x: sx, y: sy };
    let mut h = unsafe { WindowFromPoint(point) };
    while !h.is_invalid() {
        let a = win::send(h, WM_NCHITTEST, 0, l);
        answers
            .push(json!({"class": if h == ctx.top { "the program's window".to_string() } else { win::class_name(h) },
                            "answer": a}));
        if a == HTCAPTION as isize && caption.is_none() {
            caption = Some(h);
        }
        if h == ctx.top {
            break;
        }
        h = unsafe { GetParent(h) }.unwrap_or_default();
    }
    (l, caption, Value::Array(answers))
}

fn right_click_drag_region(ctx: &Ctx) -> Value {
    reset(ctx);
    let mut out = json!({});
    for id in ["grow", "brand", "tb-help", "plain"] {
        out[id] = hit_test(ctx, id).2;
    }
    let (l, caption, _) = hit_test(ctx, "grow");
    if let Some(h) = caption {
        // a right-click there, as Windows delivers it to the window that said "title bar"
        win::post(h, WM_NCRBUTTONDOWN, HTCAPTION as usize, l);
        win::post(h, WM_NCRBUTTONUP, HTCAPTION as usize, l);
        let mut program = ctx.barrier(h);
        program.extend(ctx.barrier(ctx.top));
        out["right_click"] = json!({"to": win::class_name(h), "program": program, "page": ctx.take(),
                                     "menus_showing": win::menus_showing().len()});
    } else {
        out["right_click"] = json!("no window answers \"title bar\" over the drag region");
    }
    out
}

fn window_menu(ctx: &Ctx) -> Value {
    let mut out = json!({});
    out["alt_space_real"] = alt_space_real(ctx);
    reset(ctx);
    ctx.page("__s2.focus('b1')");
    ctx.take();
    ctx.cdp_key("rawKeyDown", "Alt", "AltLeft", 18, 1, false);
    ctx.cdp_key("keyDown", " ", "Space", 32, 1, false);
    ctx.cdp_key("keyUp", " ", "Space", 32, 1, false);
    ctx.cdp_key("keyUp", "Alt", "AltLeft", 18, 0, false);
    ctx.keyup_seen("AltLeft", 3000);
    out["alt_space_synthetic"] =
        json!({"page": ctx.take(), "program": ctx.barrier(ctx.top), "menus_showing": win::menus_showing().len()});
    out["right_click_drag_region"] = right_click_drag_region(ctx);
    // With Windows' own handling let through (only on a desktop of its own, and only when no "menu pop-up" sound is
    // set): what Windows does with each message, the menu's window refused before it is made.
    let quiet = win::menu_popup_sound().is_none_or(|s| s.is_empty());
    if ctx.private && quiet {
        hooks::LET_MENUS.store(true, Ordering::SeqCst);
        let mut lt = json!({});
        lt["alt_space_real"] = alt_space_real(ctx);
        lt["right_click_drag_region"] = right_click_drag_region(ctx)["right_click"].clone();
        // the two messages that Windows' own title bar handling uses, sent straight to the program's window
        let (l, _, _) = hit_test(ctx, "grow");
        win::post(ctx.top, WM_SYSCOMMAND, SC_KEYMENU as usize, ' ' as isize);
        lt["sc_keymenu_to_the_window"] = json!(ctx.barrier(ctx.top));
        win::post(ctx.top, WM_CONTEXTMENU, ctx.top.0 as usize, l);
        lt["wm_contextmenu_to_the_window"] = json!(ctx.barrier(ctx.top));
        // the control: the program opens the window menu itself (as 1.7.17): does a menu open on this desktop?
        let top = ctx.top.0 as isize;
        let tracked = ctx.on_main(move || win::track_system_menu(HWND(top as _)));
        lt["track_popup_menu_by_the_program"] = json!({"returned": tracked, "program": ctx.barrier(ctx.top)});
        lt["menus_showing"] = json!(win::menus_showing().len());
        hooks::LET_MENUS.store(false, Ordering::SeqCst);
        out["let_through"] = lt;
    } else {
        out["let_through"] = json!("not tried: not on a desktop of its own, or a menu pop-up sound is set");
    }
    out
}

fn media(ctx: &Ctx, window: &tauri::WebviewWindow) -> Value {
    let mut out = json!({"at_start": ctx.page("__s2.mediaSettled()"), "windows": win::settings()});
    let (tx, rx) = std::sync::mpsc::channel();
    let _ = window.with_webview(move |v| {
        use webview2_com::Microsoft::Web::WebView2::Win32::*;
        use windows::core::Interface;
        let scheme = (|| unsafe {
            let core = v.controller().CoreWebView2()?;
            let profile = core.cast::<ICoreWebView2_13>()?.Profile()?;
            let mut s = COREWEBVIEW2_PREFERRED_COLOR_SCHEME::default();
            profile.PreferredColorScheme(&mut s)?;
            Ok::<_, windows::core::Error>(match s {
                COREWEBVIEW2_PREFERRED_COLOR_SCHEME_AUTO => "auto",
                COREWEBVIEW2_PREFERRED_COLOR_SCHEME_LIGHT => "light",
                COREWEBVIEW2_PREFERRED_COLOR_SCHEME_DARK => "dark",
                _ => "other",
            })
        })();
        let _ = tx.send(scheme.map_err(|e| e.message()));
    });
    out["webview_preferred_color_scheme"] = match rx.recv_timeout(Duration::from_secs(10)) {
        Ok(Ok(s)) => json!(s),
        Ok(Err(e)) => json!({"error": e}),
        Err(_) => json!({"error": "no answer"}),
    };
    // Tauri's own path when Windows' app mode changes (tao reads it at WM_SETTINGCHANGE, then Tauri sets the web
    // view's PreferredColorScheme), driven here through Tauri's set_theme: light, dark, then following Windows again.
    // (tao counts a contrast theme as light: dark_mode.rs should_use_dark_mode)
    let windows_dark =
        out["windows"]["apps_use_light_theme"] == json!(false) && out["windows"]["contrast_theme"] == json!(false);
    let mut theme = Vec::new();
    for (want, name) in [(Some(tauri::Theme::Light), "light"), (Some(tauri::Theme::Dark), "dark"), (None, "follow")] {
        let t0 = Instant::now();
        let _ = window.set_theme(want);
        let expect_dark = match want {
            Some(tauri::Theme::Dark) => true,
            Some(_) => false,
            None => windows_dark,
        };
        let came = ctx.wait(&format!("matchMedia('(prefers-color-scheme: dark)').matches === {expect_dark}"), 3000);
        let ms = t0.elapsed().as_millis() as u64;
        theme.push(json!({"set": name, "as_expected": came, "ms": ms, "media": ctx.page("__s2.mediaSettled()")}));
    }
    out["tauri_set_theme"] = Value::Array(theme);
    // The DevTools protocol's emulation: each feature changed live, and back
    let mut emulated = Vec::new();
    for (feature, value) in [
        ("prefers-reduced-motion", "reduce"),
        ("forced-colors", "active"),
        ("prefers-color-scheme", "light"),
        ("prefers-color-scheme", "dark"),
    ] {
        ctx.cdp("Emulation.setEmulatedMedia", json!({"features": [{"name": feature, "value": value}]}));
        let on = ctx.page("__s2.mediaSettled()");
        ctx.cdp("Emulation.setEmulatedMedia", json!({"features": []}));
        emulated
            .push(json!({"feature": feature, "value": value, "media": on, "back": ctx.page("__s2.mediaSettled()")}));
    }
    out["emulated"] = Value::Array(emulated);
    out
}

fn focus(ctx: &Ctx) -> Value {
    let mut out = json!({"before_emulation": ctx.state()});
    out["emulation"] = ctx.cdp("Emulation.setFocusEmulationEnabled", json!({"enabled": true}));
    // a fresh page: a window that focuses its first control as it opens
    ctx.cdp("Page.reload", json!({}));
    ctx.wait("!!(window.__s2 && window.__s2.ready && __s2.loads >= 2)", 10000);
    out["at_load"] = ctx.page("__s2.at_load");
    out["after_load"] = ctx.state();
    let mut steps = Vec::new();
    let mut step = |name: &str, s: Value| steps.push(json!({"step": name, "state": s}));
    // (each step starts from a mouse focus on First where it says "click First": Second first, then First)
    let click_first = || {
        ctx.cdp_click("b2");
        ctx.cdp_click("b1");
    };
    ctx.cdp_click("b2");
    step("click Second", ctx.state());
    ctx.cdp_press("Tab", "Tab", 9, 0);
    step("then Tab", ctx.state());
    ctx.cdp_press("Tab", "Tab", 9, 8);
    step("then Shift+Tab", ctx.state());
    click_first();
    step("click First", ctx.state());
    ctx.cdp_key("rawKeyDown", "Shift", "ShiftLeft", 16, 8, false);
    ctx.cdp_key("keyUp", "Shift", "ShiftLeft", 16, 0, false);
    step("click First, then Shift alone", ctx.state());
    click_first();
    ctx.cdp_key("rawKeyDown", "Control", "ControlLeft", 17, 2, false);
    ctx.cdp_key("rawKeyDown", "m", "KeyM", 77, 2, false);
    ctx.cdp_key("keyUp", "m", "KeyM", 77, 2, false);
    ctx.cdp_key("keyUp", "Control", "ControlLeft", 17, 0, false);
    step("click First, then Ctrl+M", ctx.state());
    click_first();
    ctx.cdp_press(" ", "Space", 32, 0);
    step("click First, then Space", ctx.state());
    click_first();
    ctx.cdp_press("a", "KeyA", 65, 0);
    step("click First, then the letter a", ctx.state());
    click_first();
    ctx.cdp_press("ArrowRight", "ArrowRight", 39, 0);
    step("click First, then the right arrow", ctx.state());
    click_first();
    ctx.cdp_press("Tab", "Tab", 9, 0);
    ctx.cdp_click("plain");
    step("Tab (ring on), then a click on words that are not a control", ctx.state());
    click_first();
    ctx.cdp_press("Tab", "Tab", 9, 0);
    let ringed = ctx.state()["active"].as_str().unwrap_or("x").to_string();
    ctx.cdp_mouse("mousePressed", &ringed);
    step("Tab (ring on), then a mouse press on that control", ctx.state());
    ctx.cdp_mouse("mouseReleased", &ringed);
    step("and its release", ctx.state());
    click_first();
    let (x, y, _) = ctx.centre("sel");
    ctx.cdp("Input.dispatchMouseEvent", json!({"type": "mouseWheel", "x": x, "y": y, "deltaX": 0, "deltaY": 120}));
    ctx.wait("__s2.log.some(e => e.type === 'wheel')", 2000);
    step("click First, then the wheel over the drop-down", ctx.state());
    ctx.cdp_click("r1");
    ctx.cdp_press("ArrowDown", "ArrowDown", 40, 0);
    step("click the first round button, then the down arrow", ctx.state());
    ctx.cdp_click("name");
    step("click a text box", ctx.state());
    ctx.cdp_press("Escape", "Escape", 27, 0);
    step("Esc, then the page moves the focus", ctx.page("__s2.focus('b2')"));
    ctx.cdp_click("plain");
    step("a click, then the page moves the focus", ctx.page("__s2.focus('b1')"));
    ctx.cdp_click("plain");
    step(
        "a click, then the page moves the focus with focusVisible: true",
        ctx.page("__s2.focus('b2', {focusVisible: true})"),
    );
    ctx.cdp_press("Escape", "Escape", 27, 0);
    step(
        "a key, then the page moves the focus with focusVisible: false",
        ctx.page("__s2.focus('b1', {focusVisible: false})"),
    );
    // another window of the program takes the activation, then gives it back (real activation, own desktop only)
    if ctx.private {
        ctx.cdp_press("Tab", "Tab", 9, 0);
        step("Tab (ring on)", ctx.state());
        ctx.cdp("Emulation.setFocusEmulationEnabled", json!({"enabled": false}));
        let other = ctx.on_main(|| win::other_window().map(|h| h.0 as isize)).flatten();
        if let Some(o) = other {
            ctx.on_main(move || win::activate(HWND(o as _)));
            ctx.wait("!document.hasFocus()", 2000);
            step("another window of the program active", ctx.state());
            let top = ctx.top.0 as isize;
            ctx.on_main(move || win::activate(HWND(top as _)));
            ctx.wait("document.hasFocus()", 2000);
            step("the window active again", ctx.state());
            ctx.on_main(move || win::destroy(HWND(o as _)));
        }
        ctx.cdp("Emulation.setFocusEmulationEnabled", json!({"enabled": true}));
    }
    // the ring's look on each kind (a key first, then the control gets the focus)
    let mut looks = json!({});
    for id in ["b1", "pill", "tab1", "cb", "sel", "slider", "name"] {
        ctx.page("__s2.blur()");
        ctx.cdp_press("Escape", "Escape", 27, 0);
        looks[id] = ctx.page(&format!("__s2.focus('{id}')"));
    }
    // the theme changes while the ring shows (GH-R10)
    ctx.page("__s2.blur()");
    ctx.cdp_press("Escape", "Escape", 27, 0);
    ctx.page("__s2.focus('b1')");
    let mut themes = json!({});
    for (name, feature, value) in [
        ("light", "prefers-color-scheme", "light"),
        ("dark", "prefers-color-scheme", "dark"),
        ("contrast theme", "forced-colors", "active"),
    ] {
        ctx.cdp("Emulation.setEmulatedMedia", json!({"features": [{"name": feature, "value": value}]}));
        themes[name] = ctx.state();
    }
    ctx.cdp("Emulation.setEmulatedMedia", json!({"features": []}));
    out["synthetic"] = Value::Array(steps);
    out["looks"] = looks;
    out["theme_changes"] = themes;
    out["cost"] = ctx.page("__s2.focusCost()");
    // (on request only: a screenshot waits for the page's next frame, 0.1 to 1 s each on a desktop of its own)
    if std::env::var_os("S2_PICTURES").is_some() {
        out["pictures"] = pictures(ctx);
    }
    // real messages: clicks and keys as Windows delivers them
    let mut real = Vec::new();
    ctx.take();
    let arrived = ctx.real_click("b2");
    real.push(json!({"step": "click Second", "arrived": arrived, "state": ctx.state()}));
    ctx.take();
    let arrived = ctx.real_press(VK_TAB, "Tab");
    real.push(json!({"step": "then Tab", "arrived": arrived, "state": ctx.state()}));
    ctx.take();
    let arrived = ctx.real_click("b2") && ctx.real_click("b1");
    real.push(json!({"step": "click First", "arrived": arrived, "state": ctx.state()}));
    ctx.take();
    let arrived = ctx.real_press(VK_SHIFT, "ShiftLeft");
    real.push(json!({"step": "then Shift alone", "arrived": arrived, "state": ctx.state()}));
    ctx.take();
    let arrived = ctx.real_click("b2") && ctx.real_click("b1");
    ctx.take();
    let pressed = ctx.real_press(VK_SPACE, "Space");
    real.push(json!({"step": "click First, then Space", "arrived": arrived && pressed, "state": ctx.state()}));
    out["real"] = Value::Array(real);
    out
}

fn emoji(ctx: &Ctx) -> Value {
    let mut out = json!({});
    let smile = "A\u{1F600}B";
    out["value"] = ctx.page(&format!("__s2.setText('name', {})", json!(smile)));
    out["through_tauri"] = ctx.page(&format!("__s2.echo({})", json!(smile)));
    out["lone_surrogate_through_tauri"] = ctx.page("__s2.echo('A\\uD83D')");
    let lone = json!({"expression": "'A\\uD83D'", "returnByValue": true});
    out["lone_surrogate_in_a_devtools_answer"] =
        match cdp::call_within(ctx.app, "Runtime.evaluate", lone, Duration::from_secs(1)) {
            Ok(v) => json!({"answered": v}),
            Err(e) => json!({"no_answer": e, "next_call_answers": ctx.page("1 + 1") == json!(2)}),
        };
    out["caret_between_halves"] = ctx.page(&format!("__s2.setText('name', {}, 2)", json!(smile)));
    ctx.cdp("Input.insertText", json!({"text": "x"}));
    out["typed_between_halves"] = ctx.page("__s2.text('name')");
    // an emoji as two WM_CHAR, one per UTF-16 half: how Windows delivers a character that SendInput types with
    // KEYEVENTF_UNICODE (Microsoft's SendInput documentation); the emoji panel (Win+.) goes through the text services
    // instead, not tried here
    ctx.page("__s2.setText('name', '')");
    ctx.take();
    win::post(ctx.keys, WM_CHAR, 0xD83D, 1);
    win::post(ctx.keys, WM_CHAR, 0xDE00, 1);
    ctx.wait("__s2.text('name').utf16 >= 2", 2000);
    out["wm_char_pair"] = ctx.page("__s2.text('name')");
    // Backspace and the left arrow (real keys) at the end of each kind of character made of several code points
    let mut each = Vec::new();
    for (what, text) in [
        ("family (joined with ZWJ)", "A\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}"),
        ("thumbs up with a skin tone", "A\u{1F44D}\u{1F3FD}"),
        ("flag", "A\u{1F1F3}\u{1F1F1}"),
        ("keycap", "A1\u{FE0F}\u{20E3}"),
        ("e with a combining accent", "Ae\u{0301}"),
        ("one emoji", "A\u{1F600}"),
    ] {
        let end = text.encode_utf16().count();
        let set = ctx.page(&format!("__s2.setText('name', {}, {end})", json!(text)));
        ctx.take();
        ctx.real_press(VK_LEFT, "ArrowLeft");
        let left = ctx.page("__s2.text('name')");
        ctx.page(&format!("__s2.setText('name', {}, {end})", json!(text)));
        ctx.take();
        ctx.real_press(VK_BACK, "Backspace");
        let back = ctx.page("__s2.text('name')");
        each.push(json!({"what": what, "set": set, "left_arrow": left, "backspace": back}));
    }
    out["keys"] = Value::Array(each);
    // maxlength counts UTF-16 code units
    ctx.page("__s2.setText('short', '')");
    ctx.cdp("Input.insertText", json!({"text": "\u{1F600}\u{1F600}"}));
    out["maxlength_3"] = ctx.page("__s2.text('short')");
    // Ctrl+Z after the name box's text is replaced: as the box's value, or as an edit (select all, insert)
    let mut undo = json!({});
    for how in ["replaceValue", "replaceAsEdit"] {
        ctx.page("__s2.setText('name', '')");
        ctx.cdp("Input.insertText", json!({"text": "typed name "}));
        let replaced = ctx.page(&format!("__s2.{how}('name', 'typed name')"));
        ctx.take();
        ctx.real_ctrl_press(VK_Z, "KeyZ");
        undo[how] = json!({"replaced": replaced, "after_ctrl_z": ctx.page("__s2.text('name')"), "page": ctx.take()});
    }
    out["undo"] = undo;
    // the same text set again keeps the caret and the selection
    ctx.page(&format!("__s2.setText('name', {}, 3)", json!(smile)));
    out["same_text_again"] = ctx.page(&format!("__s2.replaceValue('name', {})", json!(smile)));
    out
}

/// WebView2's own keys (AreBrowserAcceleratorKeysEnabled): F5 reloads the page unless Tauri's
/// browser_accelerator_keys(false); Ctrl+= would zoom, but Tauri leaves the zoom keys off (zoom_hotkeys_enabled);
/// F1 reaches the page either way.
fn browser_keys(ctx: &Ctx) -> Value {
    reset(ctx);
    let before = ctx.page("__s2.focus('b1')");
    ctx.take();
    let f1 = ctx.real_press(VK_F1, "F1");
    let f1_page = ctx.take();
    let dpr = ctx.page("devicePixelRatio");
    ctx.real_ctrl_press(VK_OEM_PLUS, "Equal");
    let zoomed = ctx.page("devicePixelRatio") != dpr;
    let loads = ctx.page("__s2.loads").as_u64().unwrap_or(0);
    let program_before = hooks::take();
    ctx.take();
    ctx.post_key(VK_F5, false, false);
    ctx.post_key(VK_F5, true, false);
    // F5 either comes to the page (its keydown is logged) or the browser takes it and loads the page again (the old
    // page may still log F5's keyup before it goes): first whichever shows, then, if the page had no keydown, the
    // new page
    let either = format!(
        "!!(window.__s2 && __s2.ready && (__s2.loads > {loads} || \
         __s2.log.some(e => e.code === 'F5' && e.type === 'keyup')))"
    );
    ctx.wait(&either, 5000);
    let page_got_f5 = ctx.page(&format!(
        "!!(window.__s2 && __s2.loads === {loads} && __s2.log.some(e => e.code === 'F5' && e.type === 'keydown'))"
    )) == json!(true);
    let reloaded = !page_got_f5 && ctx.wait(&format!("!!(window.__s2 && __s2.ready && __s2.loads > {loads})"), 5000);
    json!({"focus_before": before, "f1_arrived": f1, "f1_page": f1_page, "ctrl_equal_zoomed": zoomed,
           "page_got_f5": page_got_f5,
           "f5_reloaded": reloaded, "program": program_before, "program_after_f5": hooks::take()})
}

/// Pictures of the ring (the DevTools protocol's screenshot of a part of the page), for a person to look at: a
/// button at the edge of a scrolling area (the area cuts the ring), a tab with no padding at its sides, a pill, in
/// dark and in light.
fn pictures(ctx: &Ctx) -> Value {
    use std::io::Write;
    let mut out = json!({});
    for (scheme, ids) in [("dark", ["edge", "tab1", "pill"]), ("light", ["edge", "tab1", "pill"])] {
        ctx.cdp("Emulation.setEmulatedMedia", json!({"features": [{"name": "prefers-color-scheme", "value": scheme}]}));
        for id in ids {
            ctx.page("__s2.blur()");
            ctx.cdp_press("Escape", "Escape", 27, 0);
            ctx.page(&format!("__s2.focus('{id}')"));
            let r = ctx.page(&format!("__s2.around('{id}')"));
            let clip = json!({"x": r[0], "y": r[1], "width": r[2], "height": r[3], "scale": 4});
            let shot = cdp::call_within(
                ctx.app,
                "Page.captureScreenshot",
                json!({"format": "png", "clip": clip}),
                Duration::from_secs(5),
            );
            let name = format!("ring-{id}-{scheme}.png");
            out[&name] = match shot.ok().and_then(|v| v["data"].as_str().map(decode_base64)) {
                Some(bytes) => {
                    let saved = std::fs::File::create(ctx.work.join(&name)).and_then(|mut f| f.write_all(&bytes));
                    json!({"bytes": bytes.len(), "saved": saved.is_ok()})
                }
                None => json!("no picture"),
            };
        }
    }
    ctx.cdp("Emulation.setEmulatedMedia", json!({"features": []}));
    out
}

fn decode_base64(text: &str) -> Vec<u8> {
    let value = |c: u8| match c {
        b'A'..=b'Z' => c - b'A',
        b'a'..=b'z' => c - b'a' + 26,
        b'0'..=b'9' => c - b'0' + 52,
        b'+' => 62,
        _ => 63,
    };
    let clean: Vec<u8> = text.bytes().filter(|&c| c != b'=').collect();
    let mut out = Vec::with_capacity(clean.len() * 3 / 4);
    for chunk in clean.chunks(4) {
        let n = chunk.iter().enumerate().fold(0u32, |acc, (i, &c)| acc | (value(c) as u32) << (18 - 6 * i));
        out.extend_from_slice(&n.to_be_bytes()[1..chunk.len()]);
    }
    out
}
