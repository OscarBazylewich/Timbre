//! The windows and the shell's commands (plan 2.7, 2.10): the windows' own are rust\app's (windows.rs); the shell's
//! state, the page's settings, Offline and the session snapshot are the Studio's.

use serde_json::json;
use tauri::{AppHandle, Manager, WebviewWindow};

use studio::contract::{CmdError, NoArgs, Stub};
use studio::windows::{Caption, MaxRect, Opened, WinBars, WinCaption, WinClose, WinOpen, WinTell};

use super::{apart, guarded, internal, studio};
use crate::{titlebar, win, windows};

/// The shell's state for the page (settings.rs's AppState). Asked while a window shows: it tries whether Equalizer
/// APO's folder can be written after a change of it.
#[tauri::command]
pub async fn app_state(app: AppHandle, args: Stub) -> Result<Stub, CmdError> {
    studio(&app, "app_state", args).await
}

#[tauri::command]
pub async fn app_set_ui(app: AppHandle, args: Stub) -> Result<Stub, CmdError> {
    studio(&app, "app_set_ui", args).await
}

#[tauri::command]
pub async fn app_set_offline(app: AppHandle, args: Stub) -> Result<Stub, CmdError> {
    studio(&app, "app_set_offline", args).await
}

/// How long since the last key or mouse use in any program, in ms: where a message goes (SH-MS-02).
#[tauri::command]
pub async fn app_idle_ms(app: AppHandle, args: NoArgs) -> Result<u64, CmdError> {
    let _ = args;
    guarded("app_idle_ms", || {
        // (a test's desktop gets no real input: Windows' answer there is the owner's own use of the PC)
        if let Some(ms) = windows::shell(&app).st().stand_in_idle {
            return Ok(ms);
        }
        Ok(u64::from(winsys::system::idle_ms()))
    })
}

#[tauri::command]
pub async fn open_url(app: AppHandle, args: Stub) -> Result<Stub, CmdError> {
    studio(&app, "open_url", args).await
}

#[tauri::command]
pub async fn notices_take(app: AppHandle, args: Stub) -> Result<Stub, CmdError> {
    studio(&app, "notices_take", args).await
}

#[tauri::command]
pub async fn session_save(app: AppHandle, args: Stub) -> Result<Stub, CmdError> {
    studio(&app, "session_save", args).await
}

#[tauri::command]
pub async fn session_load(app: AppHandle, args: Stub) -> Result<Stub, CmdError> {
    studio(&app, "session_load", args).await
}

#[tauri::command]
pub async fn sw_compare_toggle(app: AppHandle, args: Stub) -> Result<Stub, CmdError> {
    studio(&app, "sw_compare_toggle", args).await
}

/// A window opened over the window that asks, or brought to the front (plan 1.4, S6's rules).
/// (off the window's thread, which makes the window: S1; and on a thread that may wait, as making one takes 0.1 to
/// 0.3 s)
#[tauri::command]
pub async fn win_open(app: AppHandle, window: WebviewWindow, args: WinOpen) -> Result<Opened, CmdError> {
    let from = window.label().to_owned();
    super::compare::hears_grid(&app);
    apart("win_open", move || {
        let opened = windows::open(&app, args.label.as_str(), &from, args.args.unwrap_or_else(|| json!({})))
            .map_err(internal)?;
        windows::shell(&app).note(json!({"event": "asked", "window": args.label.as_str(), "answer": opened}));
        Ok(opened)
    })
    .await
}

/// The asking window's page is ready: the window shows once it is placed.
#[tauri::command]
pub async fn win_ready(app: AppHandle, window: WebviewWindow, args: NoArgs) -> Result<(), CmdError> {
    let _ = args;
    guarded("win_ready", || windows::ready(&app, window.label()).map_err(internal))
}

/// What the asking window was opened with.
#[tauri::command]
pub async fn win_args(app: AppHandle, window: WebviewWindow, args: NoArgs) -> Result<Stub, CmdError> {
    let _ = args;
    guarded("win_args", || Ok(windows::args_of(&app, window.label())))
}

/// A window closes as its Esc, Cancel or title bar's ✕ close it (its close request runs: windows::closing).
#[tauri::command]
pub async fn win_close(app: AppHandle, window: WebviewWindow, args: WinClose) -> Result<(), CmdError> {
    guarded("win_close", || {
        let label = args.label.map_or_else(|| window.label().to_owned(), |l| l.as_str().to_owned());
        match app.get_webview_window(&label) {
            Some(w) => w.close().map_err(|e| internal(e.to_string())),
            None => Ok(()),
        }
    })
}

/// The main window's caption buttons: Minimize, Maximize or Restore, Close (to the tray).
#[tauri::command]
pub async fn win_caption(app: AppHandle, window: WebviewWindow, args: WinCaption) -> Result<(), CmdError> {
    guarded("win_caption", || {
        let done = match args.action {
            Caption::Minimize => window.minimize(),
            Caption::Maximize if window.is_maximized().unwrap_or(false) => window.unmaximize(),
            Caption::Maximize => window.maximize(),
            Caption::Close => window.close(),
        };
        // (tao wrote the window's styles anew: the inputs again)
        windows::settle(&app);
        done.map_err(|e| internal(e.to_string()))
    })
}

/// Where the main window's Maximize button is (the page's CSS pixels): the window over it that Windows asks for Snap
/// layouts follows.
#[tauri::command]
pub async fn win_max_rect(app: AppHandle, window: WebviewWindow, args: MaxRect) -> Result<(), CmdError> {
    guarded("win_max_rect", || {
        let scale = window.scale_factor().map_err(|e| internal(e.to_string()))?;
        let h = window.hwnd().map(win::raw).map_err(|e| internal(e.to_string()))?;
        let r = [args.x, args.y, args.w, args.h].map(|v| (v * scale).round() as i32);
        windows::on_main(&app, move || titlebar::place_overlay(win::hwnd(h), r));
        Ok(())
    })
}

/// How high the bars over the main window's screens are: its smallest height grows by it.
#[tauri::command]
pub async fn win_bars(app: AppHandle, args: WinBars) -> Result<(), CmdError> {
    guarded("win_bars", || {
        windows::bars(&app, args.h);
        Ok(())
    })
}

/// A message for another window (plan 2.10): it gets the `told` event; dropped when that window isn't open.
#[tauri::command]
pub async fn win_tell(app: AppHandle, window: WebviewWindow, args: WinTell) -> Result<(), CmdError> {
    guarded("win_tell", || windows::tell(&app, window.label(), args.to.as_str(), args.message).map_err(internal))
}
