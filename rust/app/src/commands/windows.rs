//! The windows and the shell's commands (plan 2.7, 2.10): the window plumbing is here (G5: rust\app\src\windows.rs);
//! the shell's state (app_state, the settings of the page, Offline, the session snapshot) is W1's, a stub until then.

use serde_json::json;
use tauri::{AppHandle, Manager, WebviewWindow};

use studio::contract::{CmdError, NoArgs, Stub};
use studio::windows::{Caption, MaxRect, Opened, WinCaption, WinClose, WinOpen, WinTell};

use super::{guarded, internal, stub};
use crate::{titlebar, win, windows};

#[tauri::command]
pub async fn app_state(args: Stub) -> Result<Stub, CmdError> {
    stub("app_state", args)
}

#[tauri::command]
pub async fn app_set_ui(args: Stub) -> Result<Stub, CmdError> {
    stub("app_set_ui", args)
}

#[tauri::command]
pub async fn app_set_offline(args: Stub) -> Result<Stub, CmdError> {
    stub("app_set_offline", args)
}

/// How long since the last key or mouse use in any program, in ms (winsys's idle_ms, R17): where a message goes.
#[tauri::command]
pub async fn app_idle_ms(args: NoArgs) -> Result<u64, CmdError> {
    let _ = args;
    guarded("app_idle_ms", || Err(CmdError::not_built("app_idle_ms")))
}

#[tauri::command]
pub async fn open_url(args: Stub) -> Result<Stub, CmdError> {
    stub("open_url", args)
}

#[tauri::command]
pub async fn notices_take(args: Stub) -> Result<Stub, CmdError> {
    stub("notices_take", args)
}

#[tauri::command]
pub async fn session_save(args: Stub) -> Result<Stub, CmdError> {
    stub("session_save", args)
}

#[tauri::command]
pub async fn session_load(args: Stub) -> Result<Stub, CmdError> {
    stub("session_load", args)
}

#[tauri::command]
pub async fn sw_compare_toggle(args: Stub) -> Result<Stub, CmdError> {
    stub("sw_compare_toggle", args)
}

/// A window opened over the window that asks, or brought to the front (plan 1.4, S6's rules).
/// (async: a window made in a plain command never comes, as the command would hold the thread that makes windows: S1)
#[tauri::command]
pub async fn win_open(app: AppHandle, window: WebviewWindow, args: WinOpen) -> Result<Opened, CmdError> {
    guarded("win_open", || {
        let opened = windows::open(&app, args.label.as_str(), window.label(), args.args.unwrap_or_else(|| json!({})))
            .map_err(internal)?;
        windows::shell(&app).note(json!({"event": "asked", "window": args.label.as_str(), "answer": opened}));
        Ok(opened)
    })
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

/// A message for another window (plan 2.10): it gets the `told` event; dropped when that window isn't open.
#[tauri::command]
pub async fn win_tell(app: AppHandle, window: WebviewWindow, args: WinTell) -> Result<(), CmdError> {
    guarded("win_tell", || windows::tell(&app, window.label(), args.to.as_str(), args.message).map_err(internal))
}
