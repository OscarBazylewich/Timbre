//! Listen's commands (plan 2.6): the EQs to compare of an IEM, the sound (Play, its changes, Stop, your audio file) and
//! the playing device's own EQ, each a thin wrapper over studio's function of the same name (rust\studio\src\listen.rs).
//! audio_play can wait for the sound card and audio_stop for its fade: never on the windows' thread.

use studio::contract::{CmdError, Stub};
use tauri::AppHandle;

use super::studio;

#[tauri::command]
pub async fn listen_list(app: AppHandle, args: Stub) -> Result<Stub, CmdError> {
    studio(&app, "listen_list", args).await
}

#[tauri::command]
pub async fn listen_save(app: AppHandle, args: Stub) -> Result<Stub, CmdError> {
    studio(&app, "listen_save", args).await
}

#[tauri::command]
pub async fn audio_play(app: AppHandle, args: Stub) -> Result<Stub, CmdError> {
    studio(&app, "audio_play", args).await
}

#[tauri::command]
pub async fn audio_set(app: AppHandle, args: Stub) -> Result<Stub, CmdError> {
    studio(&app, "audio_set", args).await
}

#[tauri::command]
pub async fn audio_stop(app: AppHandle, args: Stub) -> Result<Stub, CmdError> {
    studio(&app, "audio_stop", args).await
}

#[tauri::command]
pub async fn audio_open_file(app: AppHandle, args: Stub) -> Result<Stub, CmdError> {
    studio(&app, "audio_open_file", args).await
}

#[tauri::command]
pub async fn audio_device_eq(app: AppHandle, args: Stub) -> Result<Stub, CmdError> {
    studio(&app, "audio_device_eq", args).await
}
