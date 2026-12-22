//! Help's commands (plan 2.7's help_open, S6's help_hover): the window plumbing is here (G5); Help's page is W13's.

use tauri::{AppHandle, WebviewWindow};

use studio::contract::CmdError;
use studio::help::{HelpHover, HelpOpen};
use studio::windows::Opened;

use super::{apart, guarded, internal};
use crate::windows;

/// Help at an entry, asked from the window that asks (F1 there, or a Help button): over the top blocking window, else
/// a window of its own (S6's rules). The setting under the pointer in another window that takes input comes first.
#[tauri::command]
pub async fn help_open(app: AppHandle, window: WebviewWindow, args: HelpOpen) -> Result<Opened, CmdError> {
    // (on a thread that may wait, as making the window takes 0.1 to 0.3 s)
    let from = window.label().to_owned();
    apart("help_open", move || windows::open_help(&app, args.entry, &from).map_err(internal)).await
}

/// The setting under the pointer in the asking window's page changed: kept for F1 in another window (GH-F01).
#[tauri::command]
pub async fn help_hover(app: AppHandle, window: WebviewWindow, args: HelpHover) -> Result<(), CmdError> {
    guarded("help_hover", || {
        windows::hover(&app, window.label(), args.entry);
        Ok(())
    })
}
