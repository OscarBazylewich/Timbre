//! Settings' commands (W3): AutoEQ Studio's own ticks and hotkeys, Features, your files' folder and the restart, each
//! studio's function of the same name.
//!
//! studio reads a call whose parts are missing or wrong as its type's default ("" as the hotkey takes it off, false
//! deletes Start with Windows' value): such a call is refused here (`whole`), before it changes anything.

use std::sync::atomic::{AtomicBool, Ordering};

use serde::de::DeserializeOwned;
use studio::contract::{CmdError, Stub};
use studio::settings::{FeaturesArgs, FolderArgs, FolderChange, OnOff, SetHotkey, SetMatched};
use tauri::{AppHandle, Listener};

use super::{internal, studio};
use crate::{events, running, win, windows};

/// The restart is under way: OK and the main window's close in the same moment start one new copy.
static AGAIN: AtomicBool = AtomicBool::new(false);

/// What a restore or a move saved counts only once the app has started again (until then a restored app saves nothing,
/// and a moved one uses the emptied folder), and the page asks for that at its last box's OK. A main window that closes
/// takes that box with it: the app then starts again by itself, or now when the window has closed already. Looked at on
/// the windows' thread, where the close runs too, so neither can miss the other.
pub(super) fn starts_again(app: &AppHandle) {
    let app = app.clone();
    let _ = app.clone().run_on_main_thread(move || {
        if windows::hwnd_of(&app, "main").is_some_and(|h| win::shown(win::hwnd(h))) {
            let closed = app.clone();
            app.once_any(events::WINDOW_HIDING, move |_| again(&closed));
        } else {
            again(&app);
        }
    });
}

fn again(app: &AppHandle) {
    if !AGAIN.swap(true, Ordering::SeqCst) {
        running::restart(app);
    }
}

/// The call has each of `parts`, and reads as a `T`.
pub(super) fn whole<T: DeserializeOwned>(args: &Stub, parts: &[&str]) -> Result<(), CmdError> {
    if let Some(part) = parts.iter().find(|p| args.get(p).is_none_or(Stub::is_null)) {
        return Err(CmdError::Missing { field: (*part).to_owned() });
    }
    serde_json::from_value::<T>(args.clone()).map(drop).map_err(|e| internal(e.to_string()))
}

/// features_set changes one thing at least: with nothing given it would only save the selection again.
fn some_feature(args: &Stub) -> Result<(), CmdError> {
    let parts = ["mode", "on", "defaults", "app_chosen", "settings"];
    whole::<FeaturesArgs>(args, if parts.iter().any(|p| args.get(p).is_some()) { &[] } else { &parts[..1] })
}

#[tauri::command]
pub async fn app_set_notify(app: AppHandle, args: Stub) -> Result<Stub, CmdError> {
    whole::<OnOff>(&args, &["on"])?;
    studio(&app, "app_set_notify", args).await
}

#[tauri::command]
pub async fn app_set_autostart(app: AppHandle, args: Stub) -> Result<Stub, CmdError> {
    whole::<OnOff>(&args, &["on"])?;
    studio(&app, "app_set_autostart", args).await
}

#[tauri::command]
pub async fn app_set_hotkey(app: AppHandle, args: Stub) -> Result<Stub, CmdError> {
    whole::<SetHotkey>(&args, &["which", "text"])?;
    studio(&app, "app_set_hotkey", args).await
}

#[tauri::command]
pub async fn sw_set_matched(app: AppHandle, args: Stub) -> Result<Stub, CmdError> {
    whole::<SetMatched>(&args, &["which", "on"])?;
    studio(&app, "sw_set_matched", args).await
}

#[tauri::command]
pub async fn files_folder_check(app: AppHandle, args: Stub) -> Result<Stub, CmdError> {
    whole::<FolderArgs>(&args, &["folder"])?;
    studio(&app, "files_folder_check", args).await
}

#[tauri::command]
pub async fn files_folder_count(app: AppHandle, args: Stub) -> Result<Stub, CmdError> {
    whole::<FolderArgs>(&args, &["folder"])?;
    studio(&app, "files_folder_count", args).await
}

#[tauri::command]
pub async fn files_folder_change(app: AppHandle, args: Stub) -> Result<Stub, CmdError> {
    whole::<FolderChange>(&args, &["folder"])?;
    let moves = args["move"] == true;
    let done = studio(&app, "files_folder_change", args).await?;
    // (with nothing moved, the page asks for the restart by itself: Change at once, and Make an EQ's first opening once
    // it has moved an older copy's files into the folder, which a restart now would cut short)
    if moves && done["restart"] == true {
        starts_again(&app);
    }
    Ok(done)
}

#[tauri::command]
pub async fn files_open_folder(app: AppHandle, args: Stub) -> Result<Stub, CmdError> {
    studio(&app, "files_open_folder", args).await
}

#[tauri::command]
pub async fn features_set(app: AppHandle, args: Stub) -> Result<Stub, CmdError> {
    some_feature(&args)?;
    studio(&app, "features_set", args).await
}

/// The app started again: a new copy, then this one quits (running::restart, through studio's Life).
#[tauri::command]
pub async fn app_restart(app: AppHandle, args: Stub) -> Result<Stub, CmdError> {
    if AGAIN.swap(true, Ordering::SeqCst) {
        return Ok(Stub::Null);
    }
    let asked = studio(&app, "app_restart", args).await;
    if asked.is_err() {
        AGAIN.store(false, Ordering::SeqCst);
    }
    asked
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use studio::apo::{ApoOpen, SetupArgs};

    use super::*;

    fn missing(got: Result<(), CmdError>) -> Option<String> {
        match got {
            Err(CmdError::Missing { field }) => Some(field),
            _ => None,
        }
    }

    #[test]
    fn a_call_with_a_part_missing_is_refused_before_it_changes_anything() {
        let none = json!({});
        let first = [
            whole::<OnOff>(&none, &["on"]),
            whole::<SetHotkey>(&none, &["which", "text"]),
            whole::<SetHotkey>(&json!({ "which": "onoff" }), &["which", "text"]),
            whole::<SetMatched>(&json!({ "which": "profiles", "on": null }), &["which", "on"]),
            whole::<FolderChange>(&none, &["folder"]),
            whole::<SetupArgs>(&none, &["files"]),
            whole::<ApoOpen>(&none, &["what"]),
            some_feature(&none),
        ];
        assert_eq!(
            first.map(missing),
            ["on", "which", "text", "on", "folder", "files", "what", "mode"].map(|f| Some(f.to_owned()))
        );
    }

    #[test]
    fn a_call_with_a_wrong_part_is_refused_and_a_whole_one_goes_on() {
        let wrong = [
            whole::<OnOff>(&json!({ "on": "yes" }), &["on"]),
            whole::<SetHotkey>(&json!({ "which": "both", "text": "Ctrl+Alt+K" }), &["which", "text"]),
            whole::<ApoOpen>(&json!({ "what": "everything" }), &["what"]),
            some_feature(&json!({ "mode": 3 })),
        ];
        assert!(wrong.iter().all(|w| matches!(w, Err(CmdError::Internal { .. }))), "{wrong:?}");
        let right = [
            whole::<OnOff>(&json!({ "on": false }), &["on"]),
            whole::<SetHotkey>(&json!({ "which": "next", "text": "" }), &["which", "text"]),
            whole::<SetupArgs>(&json!({ "files": [] }), &["files"]),
            some_feature(&json!({ "defaults": true })),
        ];
        assert!(right.iter().all(Result::is_ok), "{right:?}");
    }
}
