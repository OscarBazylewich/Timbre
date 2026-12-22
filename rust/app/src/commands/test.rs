//! The test build's own commands, for the e2e harness (web\tests\e2e): what Windows says of every window, the shell's
//! record, real Windows input (keys posted as Windows delivers them), stand-ins for the monitor's room and the
//! person's pointer, what Windows is told at points of a window, the tray's Open and Exit, the restart, Listen's Play,
//! the wait for a website's picture on stand-ins, and a hold on a moment of a window's life. Not part of the contract:
//! each refuses unless the program is the test build (test-build.txt beside it) on a Windows desktop of its own, where
//! nothing reaches the owner's screen, keys or pointer (spikes\S6-modal's rule 11).

use std::sync::{Arc, OnceLock};
use std::time::Duration;

use ::windows::Win32::UI::WindowsAndMessaging::{SC_CLOSE, WM_SYSCOMMAND};
use serde_json::{Value, json};
use studio::wait::{self, WaitTimes};
use switcher::devices::{ACTIVE, Endpoint};
use tauri::{AppHandle, LogicalSize, Manager};
use winsys::clipboard::Data;
use winsys::hotkey::Which;
use winsys::tray::{Action, TrayState, menu};

use crate::running::{self, running};
use crate::win::{self, hwnd, raw};
use crate::windows::{self, label_of, ours, shell};
use crate::{life, names, rules};

const VK_F1: u16 = 0x70;

fn refused(app: &AppHandle) -> Result<(), String> {
    if !shell(app).test_build {
        // (words that no other part of the program has: an exe that holds them holds these commands, and rust\check
        // makes no installer of it: installer\exe.rs has them too)
        return Err("refused: not the test build".into());
    }
    if !win::on_own_desktop() {
        return Err("refused: not on a desktop of its own".into());
    }
    Ok(())
}

static BROWSER_THREAD: OnceLock<u32> = OnceLock::new();

/// The browser's input thread, shared by every web view of the program (S2): its window with the keyboard is where
/// Windows sends a key now.
fn browser_thread(app: &AppHandle) -> Option<u32> {
    if let Some(t) = BROWSER_THREAD.get() {
        return Some(*t);
    }
    let t = ours(app).into_iter().find_map(|h| win::find_child(hwnd(h), "Chrome_RenderWidgetHostHWND"))?;
    Some(*BROWSER_THREAD.get_or_init(|| win::thread_of(t)))
}

/// What Windows says of every window of the app, and of its input: the active window and the window with the
/// keyboard, the window under the (stand-in) pointer, the stack of blocking windows.
#[tauri::command]
pub fn wins(app: AppHandle) -> Result<Value, String> {
    refused(&app)?;
    let shell = shell(&app);
    let all = ours(&app);
    let mut out = serde_json::Map::new();
    for s in &rules::SPECS {
        let Some(w) = app.get_webview_window(s.label) else { continue };
        let Ok(h) = w.hwnd() else { continue };
        let scale = w.scale_factor().unwrap_or(1.0);
        let (cw, ch) = win::client_size(h);
        let (mw, mh) = win::smallest_inside(h);
        let (app_style, tool_style) = win::taskbar_styles(h);
        let (min_box, max_box, _) = win::frame_styles(h);
        let f = win::frame(h);
        let shows = win::shows_of(h);
        let area = w.current_monitor().ok().flatten().map(|m| {
            let a = m.work_area();
            [a.position.x, a.position.y, a.size.width as i32, a.size.height as i32]
        });
        let state = shell.st();
        let o = state.open.get(s.label);
        let round = |v: i32| (v as f64 / scale * 100.0).round() / 100.0;
        out.insert(
            s.label.to_owned(),
            json!({
                "title": w.title().unwrap_or_default(),
                "shown": win::shown(h),
                "enabled": win::enabled(h),
                "minimized": win::minimized(h),
                "maximized": win::maximized(h),
                "owner": label_of(&app, win::owner(h).map(raw)),
                "taskbar_button": win::has_taskbar_button(h),
                "appwindow": app_style,
                "toolwindow": tool_style,
                "minimize_box": min_box,
                "maximize_box": max_box,
                "z": win::z_rank(h, &all),
                "inner": [round(cw), round(ch)],
                "smallest_inner": [round(mw), round(mh)],
                "frame": [f.x, f.y, f.w, f.h],
                "area": area,
                "frame_inside_area": area.is_some_and(|[x, y, w, h]| rules::Rect { x, y, w, h }.contains(&f)),
                "scale": scale,
                "shows": shows.shows,
                "hides": shows.hides,
                "activations": shows.activations,
                "keys_dropped": shows.keys_dropped,
                "fit": o.and_then(|o| o.fit).map(|f| json!({"open": [f.open.0, f.open.1], "smallest": [f.smallest.0, f.smallest.1]})),
                "ready_ms": o.and_then(|o| o.ready_ms),
                "shown_ms": o.and_then(|o| o.shown_ms),
                "shown_without_ready": o.map(|o| o.shown_without_ready),
            }),
        );
    }
    let main_thread = all.first().map(|&h| win::thread_of(hwnd(h)));
    let active = main_thread.and_then(win::active_of).map(raw);
    let keyboard = browser_thread(&app).and_then(win::keyboard_of).map(|k| raw(win::root(k)));
    let (desktop, input_desktop) = win::desktops();
    let pointer = windows::pointer_window(&app).unwrap_or_default();
    let s = shell.st();
    Ok(json!({
        "windows": out,
        "pointer": pointer,
        "stack": s.stack.labels(),
        "hover": s.hover,
        "active": label_of(&app, active),
        "keyboard": label_of(&app, keyboard),
        "desktop": desktop,
        "input_desktop": input_desktop,
    }))
}

/// The shell's own record: each request, window made, shown, closed, the keyboard taken and given back.
#[tauri::command]
pub fn log(app: AppHandle) -> Result<Value, String> {
    refused(&app)?;
    Ok(Value::Array(shell(&app).st().log.clone()))
}

/// Where this copy keeps everything (the harness checks that each is inside its session: TS-B19, TS-B20), and the
/// names it runs under.
#[tauri::command]
pub fn places(app: AppHandle) -> Result<Value, String> {
    refused(&app)?;
    let shell = shell(&app);
    let p = &shell.places;
    let text = |path: &std::path::Path| path.display().to_string();
    Ok(json!({
        "program": text(&p.program),
        "data": text(&p.data),
        "log": text(&p.log),
        "settings": text(&p.settings),
        "root": text(&p.root),
        "default_files": text(&p.default_files),
        "cache": text(&p.cache),
        "downloads": text(&p.downloads),
        "eq_switcher_settings": text(&p.eq_switcher_settings),
        "temp": text(&p.temp),
        "webview": text(&shell.webview),
        "apo": p.apo_folders(&*running(&app).parts.system).map(|(i, c)| [text(&i), text(&c)]),
        "test_build": p.test_build,
        "installed": p.installed,
        "channel": shell.identity.channel,
        "mutex": shell.identity.mutex,
        "app_id": shell.identity.app_id,
        "app_id_set": winsys::app_id::get(),
        "name": names::NAME,
    }))
}

/// A key pressed (F1 by default) where Windows sends keys now, held for `repeats` repeats, and `then` a second key
/// right after it in the same step: answers the window that got it. When no window has the keyboard, Windows sends a
/// key to the active window itself: the answer is then its label with " (no keyboard)", and `alt` holds Alt.
#[tauri::command]
pub fn post_key(
    app: AppHandle,
    vk: Option<u16>,
    repeats: Option<u32>,
    then: Option<u16>,
    alt: Option<bool>,
) -> Result<String, String> {
    refused(&app)?;
    let vk = vk.unwrap_or(VK_F1);
    let (to, posted) = if let Some(k) = browser_thread(&app).and_then(win::keyboard_of) {
        if alt == Some(true) {
            return Err("Alt needs the browser thread's key state (S2's way) while a web view has the keyboard".into());
        }
        let posted = win::press(k, vk, repeats.unwrap_or(0)) && then.is_none_or(|t| win::press(k, t, 0));
        (label_of(&app, Some(raw(win::root(k)))), posted)
    } else {
        let main_thread = ours(&app).first().map(|&h| win::thread_of(hwnd(h)));
        let a = main_thread.and_then(win::active_of).ok_or("no window has the keyboard, and none is active")?;
        let alt = alt == Some(true);
        let posted =
            win::press_with_no_keyboard(a, vk, alt) && then.is_none_or(|t| win::press_with_no_keyboard(a, t, alt));
        (format!("{} (no keyboard)", label_of(&app, Some(raw(a)))), posted)
    };
    if !posted {
        return Err("the key wasn't posted".into());
    }
    Ok(if then.is_some() { format!("{to}, then {to}") } else { to })
}

/// Text typed where Windows sends keys now: answers the window that got it.
#[tauri::command]
pub fn post_text(app: AppHandle, text: String) -> Result<String, String> {
    refused(&app)?;
    let k = browser_thread(&app).and_then(win::keyboard_of).ok_or("no window has the keyboard")?;
    if !win::type_text(k, &text) {
        return Err("the text wasn't posted".into());
    }
    Ok(label_of(&app, Some(raw(win::root(k)))))
}

/// A window's ✕ (or Alt+F4), as Windows carries it out: WM_SYSCOMMAND SC_CLOSE, then WM_CLOSE.
#[tauri::command]
pub fn post_close(app: AppHandle, label: String) -> Result<bool, String> {
    refused(&app)?;
    let h = windows::hwnd_of(&app, &label).ok_or_else(|| format!("no window {label}"))?;
    Ok(win::post(hwnd(h), WM_SYSCOMMAND, SC_CLOSE as usize, 0))
}

/// A message posted to a window as Windows would send it (the window menu's right-click: WM_NCRBUTTONUP with
/// HTCAPTION and a point of the screen).
#[tauri::command]
pub fn post_message(app: AppHandle, label: String, msg: u32, wparam: usize, lparam: isize) -> Result<bool, String> {
    refused(&app)?;
    let h = windows::hwnd_of(&app, &label).ok_or_else(|| format!("no window {label}"))?;
    Ok(win::post(hwnd(h), msg, wparam, lparam))
}

/// The windows of the process's menus open now (class "#32768"), each as its handle.
#[tauri::command]
pub fn menus(app: AppHandle) -> Result<Vec<isize>, String> {
    refused(&app)?;
    Ok(win::menus_of_this_process().into_iter().map(raw).collect())
}

/// A key posted to a menu's window (its own loop reads it: Esc closes it).
#[tauri::command]
pub fn post_key_to_menu(app: AppHandle, menu: isize, vk: u16) -> Result<bool, String> {
    refused(&app)?;
    if !win::menus_of_this_process().into_iter().any(|m| raw(m) == menu) {
        return Err("no such menu".into());
    }
    Ok(win::press(hwnd(menu), vk, 0))
}

/// Minimizes, maximizes or restores a window, as its title bar's buttons do.
#[tauri::command]
pub async fn set_state(app: AppHandle, label: String, state: String) -> Result<(), String> {
    refused(&app)?;
    let w = app.get_webview_window(&label).ok_or_else(|| format!("no window {label}"))?;
    match state.as_str() {
        "minimized" => w.minimize(),
        "maximized" => w.maximize(),
        "normal" => w.unmaximize(),
        "restored" => w.unminimize(),
        other => return Err(format!("no state {other}")),
    }
    .map_err(|e| e.to_string())?;
    windows::settle(&app);
    Ok(())
}

/// The person makes a window of the app the one in use: it gets the activation.
#[tauri::command]
pub async fn activate(app: AppHandle, label: String) -> Result<(), String> {
    refused(&app)?;
    let h = windows::hwnd_of(&app, &label).ok_or_else(|| format!("no window {label}"))?;
    windows::on_main(&app, move || win::activate(hwnd(h))).ok_or_else(|| "the window thread didn't answer".to_owned())
}

/// Asks for a size (logical pixels) and answers the size Windows gave.
#[tauri::command]
pub async fn win_resize(app: AppHandle, label: String, w: f64, h: f64) -> Result<[f64; 2], String> {
    refused(&app)?;
    let win = app.get_webview_window(&label).ok_or_else(|| format!("no window {label}"))?;
    win.set_size(LogicalSize::new(w, h)).map_err(|e| e.to_string())?;
    let scale = win.scale_factor().map_err(|e| e.to_string())?;
    let size = win.inner_size().map_err(|e| e.to_string())?.to_logical::<f64>(scale);
    Ok([size.width, size.height])
}

/// Moves a window's frame to a point of its monitor's work area (logical pixels from the area's top-left), as the
/// person drags it there; answers the frame Windows then gives it (physical pixels).
#[tauri::command]
pub async fn place(app: AppHandle, label: String, x: f64, y: f64) -> Result<[i32; 4], String> {
    refused(&app)?;
    let w = app.get_webview_window(&label).ok_or_else(|| format!("no window {label}"))?;
    let scale = w.scale_factor().map_err(|e| e.to_string())?;
    let h = raw(w.hwnd().map_err(|e| e.to_string())?);
    let a = w.current_monitor().ok().flatten().map(|m| *m.work_area()).ok_or("no monitor")?;
    let to = (a.position.x + (x * scale).round() as i32, a.position.y + (y * scale).round() as i32);
    windows::on_main(&app, move || {
        let (frame, whole) = (win::frame(hwnd(h)), win::window_rect(hwnd(h)));
        win::move_to(hwnd(h), to.0 - (frame.x - whole.x), to.1 - (frame.y - whole.y));
        let f = win::frame(hwnd(h));
        [f.x, f.y, f.w, f.h]
    })
    .ok_or_else(|| "the window thread didn't answer".to_owned())
}

/// A stand-in for the monitor's free room (logical pixels), as the Python tests stand in QScreen.availableGeometry;
/// none: the real one.
#[tauri::command]
pub fn stand_in(app: AppHandle, size: Option<[f64; 2]>) -> Result<(), String> {
    refused(&app)?;
    shell(&app).st().stand_in = size.map(|[w, h]| (w, h));
    Ok(())
}

/// A stand-in for the person's pointer at a point of a window's page (CSS pixels from its top-left), or nowhere.
#[tauri::command]
pub fn stand_in_pointer(app: AppHandle, at: Option<(String, f64, f64)>) -> Result<(), String> {
    refused(&app)?;
    let point = match at {
        None => None,
        Some((label, x, y)) => {
            let w = app.get_webview_window(&label).ok_or_else(|| format!("no window {label}"))?;
            let scale = w.scale_factor().map_err(|e| e.to_string())?;
            let h = w.hwnd().map_err(|e| e.to_string())?;
            Some(win::on_screen(h, ((x * scale).round() as i32, (y * scale).round() as i32)))
        }
    };
    shell(&app).st().stand_in_pointer = point;
    Ok(())
}

/// What Windows is told at points of a window (the Tauri trial's check.py, SH-TB-06 to 09): at each named point of its
/// page (CSS pixels from the inside's top-left) and at its edges and corners, every window under the point from the
/// top with its answer to WM_NCHITTEST, and the answer the mouse gets (the first that isn't "see-through", -1).
#[tauri::command]
pub async fn hit_test(app: AppHandle, label: String, points: Vec<(String, f64, f64)>) -> Result<Value, String> {
    refused(&app)?;
    let w = app.get_webview_window(&label).ok_or_else(|| format!("no window {label}"))?;
    let scale = w.scale_factor().map_err(|e| e.to_string())?;
    let h = raw(w.hwnd().map_err(|e| e.to_string())?);
    windows::on_main(&app, move || {
        let top = hwnd(h);
        let mut places: Vec<(String, (i32, i32))> = points
            .into_iter()
            .map(|(name, x, y)| (name, win::on_screen(top, ((x * scale) as i32, (y * scale) as i32))))
            .collect();
        let r = win::window_rect(top);
        let (right, bottom, mx, my) = (r.x + r.w, r.y + r.h, r.x + r.w / 2, r.y + r.h / 2);
        for (name, p) in [
            ("left edge", (r.x + 1, my)),
            ("right edge", (right - 2, my)),
            ("top edge", (mx, r.y + 1)),
            ("bottom edge", (mx, bottom - 2)),
            ("bottom-right corner", (right - 2, bottom - 2)),
            ("top-left corner", (r.x + 1, r.y + 1)),
        ] {
            places.push((name.to_owned(), p));
        }
        let mut out = serde_json::Map::new();
        for (name, p) in places {
            let stack = win::hit_stack(top, p);
            let got = stack.iter().find(|(_, a)| *a != -1).or(stack.last()).cloned();
            out.insert(name, json!({"answer": got.as_ref().map(|g| g.1), "by": got.map(|g| g.0), "stack": stack}));
        }
        Value::Object(out)
    })
    .ok_or_else(|| "the window thread didn't answer".to_owned())
}

/// The tray's "Open AutoEQ Studio" (a second start's "show" too): the main window shown, made again if it went.
#[tauri::command]
pub async fn show_main(app: AppHandle) -> Result<String, String> {
    refused(&app)?;
    life::show_main(&app)
        .map(|o| serde_json::to_value(o).ok().and_then(|v| v.as_str().map(str::to_owned)).unwrap_or_default())
}

/// The tray's "Exit AutoEQ Studio": the app's own quit.
#[tauri::command]
pub fn quit(app: AppHandle) -> Result<(), String> {
    refused(&app)?;
    running::quit(&app);
    Ok(())
}

/// The restart that Load a backup and a new folder for your files ask for (the new copy is only asked for: programs
/// are stand-ins here).
#[tauri::command]
pub fn restart(app: AppHandle) -> Result<(), String> {
    refused(&app)?;
    running::restart(&app);
    Ok(())
}

/// Listen's Play, on the silent stand-in for the sound card.
#[tauri::command]
pub async fn play(app: AppHandle) -> Result<Value, String> {
    refused(&app)?;
    super::studio(&app, "audio_play", json!({"source": "pink"})).await.map_err(|e| format!("{e:?}"))
}

/// The stand-ins of this copy's parts (parts.rs): whether every part is one, the tray's icon, tooltip and menu as the
/// real one would draw them, each notification so far, and each program and web page asked for.
#[tauri::command]
pub fn stand_ins(app: AppHandle) -> Result<Value, String> {
    refused(&app)?;
    let r = running(&app);
    let s = r.parts.stand_ins.as_ref().ok_or("this copy has the real parts")?;
    let state = s.tray.state();
    Ok(json!({
        "real": r.parts.real,
        "icon_on": state.as_ref().map(TrayState::icon_on),
        "tooltip": state.as_ref().map(|t| t.tooltip(names::NAME)),
        "menu": state.as_ref().map(|t| {
            menu::items(t, names::NAME).into_iter().map(|i| json!({"text": i.text, "ticked": i.ticked})).collect::<Vec<_>>()
        }),
        "balloons": s.tray.balloons(),
        "asked": s.programs.asked().iter().map(|a| format!("{a:?}")).collect::<Vec<_>>(),
    }))
}

/// Playback devices plugged in and the one playing (their ids), read at the next poll; `apo`: Equalizer APO works on
/// each.
#[tauri::command]
pub fn stand_in_devices(
    app: AppHandle,
    devices: Vec<(String, String, String)>,
    playing: Option<String>,
) -> Result<(), String> {
    refused(&app)?;
    let r = running(&app);
    let s = r.parts.stand_ins.as_ref().ok_or("this copy has the real parts")?;
    let list = devices.iter().map(|(id, name, conn)| Endpoint::new(id, name, conn, ACTIVE, true)).collect();
    s.devices.change(|all| *all = list);
    s.devices.set_playing(playing.as_deref());
    Ok(())
}

/// A stand-in for how long the person has used no key or mouse (ms); none: Windows' own answer.
#[tauri::command]
pub fn stand_in_idle(app: AppHandle, ms: Option<u64>) -> Result<(), String> {
    refused(&app)?;
    shell(&app).st().stand_in_idle = ms;
    Ok(())
}

/// The 1.5 s poll, now.
#[tauri::command]
pub async fn poll_now(app: AppHandle) -> Result<(), String> {
    refused(&app)?;
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || studio::shell::poll(&running(&app).studio))
        .await
        .map_err(|e| e.to_string())
}

/// An item of the tray's menu chosen, as the tray's thread hands it on: "open", "exit", "compare", "add" (Add a
/// profile, for `device`), "choose" (Off, or `profile`, for `device`).
#[tauri::command]
pub async fn tray(app: AppHandle, item: String, device: Option<String>, profile: Option<String>) -> Result<(), String> {
    refused(&app)?;
    let device = device.unwrap_or_default();
    let action = match item.as_str() {
        "open" => Action::Open,
        "exit" => Action::Exit,
        "compare" => Action::Compare,
        "add" => Action::AddProfile { device },
        "choose" => Action::Choose { device, profile },
        other => return Err(format!("no item {other}")),
    };
    tauri::async_runtime::spawn_blocking(move || running::act(&app, action)).await.map_err(|e| e.to_string())
}

/// A hotkey pressed: "next" or "onoff".
#[tauri::command]
pub async fn hotkey(app: AppHandle, which: String) -> Result<(), String> {
    refused(&app)?;
    let which = match which.as_str() {
        "next" => Which::Next,
        "onoff" => Which::OnOff,
        other => return Err(format!("no hotkey {other}")),
    };
    tauri::async_runtime::spawn_blocking(move || running::hotkey(&app, which)).await.map_err(|e| e.to_string())
}

/// The list of one database read from this copy's cache, where the test put it (nothing is downloaded: the tests' guard
/// lets the app reach this PC only): each entry's id and name.
#[tauri::command]
pub async fn lists_kept(app: AppHandle, url: String) -> Result<Vec<(String, String)>, String> {
    refused(&app)?;
    tauri::async_runtime::spawn_blocking(move || {
        let lists = &running(&app).studio.lists;
        let site = lists.find_site(&url).ok_or_else(|| format!("no database {url}"))?;
        lists.refresh_now(&[site], false);
        Ok(lists.items().iter().map(|e| (e.id.clone(), e.name.clone())).collect())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// What Start with Windows wrote in the stand-in registry: the command that Windows would run (none: it is off).
#[tauri::command]
pub async fn run_value(app: AppHandle) -> Result<Option<String>, String> {
    refused(&app)?;
    Ok(winsys::autostart::value(&*running(&app).parts.registry))
}

/// A program copies something on the stand-in clipboard: a picture (a PNG file's), a file, or some text.
#[tauri::command]
pub async fn copy(app: AppHandle, png: Option<String>, file: Option<String>) -> Result<(), String> {
    refused(&app)?;
    let picture = png.map(|p| std::fs::read(&p).map_err(|e| format!("{p}: {e}"))).transpose()?;
    tauri::async_runtime::spawn_blocking(move || {
        let s = running(&app).parts.stand_ins.clone().ok_or("this copy has the real parts")?;
        match (picture, file) {
            (Some(bytes), _) => s.clipboard.copy_picture(Data::Png(bytes), 0),
            (None, Some(path)) => s.clipboard.copy_files(&[&path]),
            (None, None) => s.clipboard.copy_text("some text"),
        }
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// The wait for a website's picture now: whether one runs, and how many listen to the (stand-in) clipboard. `look`:
/// how often the next wait looks at Downloads (ms); `limit`: how long it may last (ms); with either, the other is the
/// app's own. `listed`: answered once the wait has listed the old files there.
#[tauri::command]
pub async fn wait_now(
    app: AppHandle,
    look: Option<u64>,
    limit: Option<u64>,
    listed: Option<bool>,
) -> Result<Value, String> {
    refused(&app)?;
    tauri::async_runtime::spawn_blocking(move || {
        let r = running(&app);
        let s = r.parts.stand_ins.as_ref().ok_or("this copy has the real parts")?;
        if look.is_some() || limit.is_some() {
            let own = WaitTimes::default();
            let ms = |given: Option<u64>, own| given.map_or(own, Duration::from_millis);
            r.studio.put(Arc::new(WaitTimes { look: ms(look, own.look), limit: ms(limit, own.limit) }));
        }
        let listed = listed == Some(true) && wait::listed_old_files(&r.studio, Duration::from_secs(30));
        Ok(json!({"waiting": wait::waiting(&r.studio), "listens": s.clipboard.listeners(), "listed": listed}))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Holds one of the moments given to `Shell::moment` until the next call (none: lets go).
#[tauri::command]
pub fn hold(app: AppHandle, at: Option<String>) -> Result<(), String> {
    refused(&app)?;
    let at = match at {
        None => None,
        Some(a) => {
            let mut moments = life::MOMENTS.iter().chain(&super::wait::MOMENTS);
            Some(*moments.find(|m| **m == a).ok_or_else(|| format!("no moment {a}"))?)
        }
    };
    if at.is_none() {
        // (before it: what was held can go on at once)
        shell(&app).note(json!({"event": "let go"}));
    }
    shell(&app).hold(at);
    Ok(())
}
