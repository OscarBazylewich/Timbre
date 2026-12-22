//! Make an EQ's automatic settings, its runs, an EQ read from a file, a text or a profile, and the settings boxes'
//! rules (plan 2.5 and 2.6), each a thin wrapper over studio's function of the same name (rust\studio\src\run.rs).

use studio::contract::{CmdError, Stub};
use tauri::AppHandle;

use super::studio;

#[tauri::command]
pub async fn eq_analysis(app: AppHandle, args: Stub) -> Result<Stub, CmdError> {
    studio(&app, "eq_analysis", args).await
}

#[tauri::command]
pub async fn eq_auto(app: AppHandle, args: Stub) -> Result<Stub, CmdError> {
    studio(&app, "eq_auto", args).await
}

#[tauri::command]
pub async fn run_start(app: AppHandle, args: Stub) -> Result<Stub, CmdError> {
    studio(&app, "run_start", args).await
}

#[tauri::command]
pub async fn run_state(app: AppHandle, args: Stub) -> Result<Stub, CmdError> {
    studio(&app, "run_state", args).await
}

#[tauri::command]
pub async fn run_cancel(app: AppHandle, args: Stub) -> Result<Stub, CmdError> {
    studio(&app, "run_cancel", args).await
}

#[tauri::command]
pub async fn eq_read_filters(app: AppHandle, args: Stub) -> Result<Stub, CmdError> {
    studio(&app, "eq_read_filters", args).await
}

#[tauri::command]
pub async fn eq_read_profile(app: AppHandle, args: Stub) -> Result<Stub, CmdError> {
    studio(&app, "eq_read_profile", args).await
}

#[tauri::command]
pub async fn form_typed(app: AppHandle, args: Stub) -> Result<Stub, CmdError> {
    studio(&app, "form_typed", args).await
}

#[tauri::command]
pub async fn form_left(app: AppHandle, args: Stub) -> Result<Stub, CmdError> {
    studio(&app, "form_left", args).await
}

#[tauri::command]
pub async fn form_step(app: AppHandle, args: Stub) -> Result<Stub, CmdError> {
    studio(&app, "form_step", args).await
}
