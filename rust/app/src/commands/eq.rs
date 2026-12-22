//! Make an EQ's settings, curves and EQ numbers (plan 2.5), each a thin wrapper over studio's function of the same
//! name (rust\studio\src\eq.rs).

use studio::contract::{CmdError, Stub};
use tauri::AppHandle;

use super::studio;

#[tauri::command]
pub async fn eq_open(app: AppHandle, args: Stub) -> Result<Stub, CmdError> {
    studio(&app, "eq_open", args).await
}

#[tauri::command]
pub async fn eq_state(app: AppHandle, args: Stub) -> Result<Stub, CmdError> {
    studio(&app, "eq_state", args).await
}

#[tauri::command]
pub async fn eq_save_settings(app: AppHandle, args: Stub) -> Result<Stub, CmdError> {
    studio(&app, "eq_save_settings", args).await
}

#[tauri::command]
pub async fn eq_curves(app: AppHandle, args: Stub) -> Result<Stub, CmdError> {
    studio(&app, "eq_curves", args).await
}

#[tauri::command]
pub async fn eq_preview(app: AppHandle, args: Stub) -> Result<Stub, CmdError> {
    studio(&app, "eq_preview", args).await
}

#[tauri::command]
pub async fn eq_numbers(app: AppHandle, args: Stub) -> Result<Stub, CmdError> {
    studio(&app, "eq_numbers", args).await
}

#[tauri::command]
pub async fn eq_edit(app: AppHandle, args: Stub) -> Result<Stub, CmdError> {
    studio(&app, "eq_edit", args).await
}

#[tauri::command]
pub async fn eq_example_filters(app: AppHandle, args: Stub) -> Result<Stub, CmdError> {
    studio(&app, "eq_example_filters", args).await
}
