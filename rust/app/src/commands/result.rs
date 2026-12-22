//! The page's commands of Your result (plan section 2): each studio's function of the same name.

use studio::contract::{CmdError, Stub};
use tauri::AppHandle;

use super::studio;

#[tauri::command]
pub async fn eq_copy(app: AppHandle, args: Stub) -> Result<Stub, CmdError> {
    studio(&app, "eq_copy", args).await
}

#[tauri::command]
pub async fn eq_export(app: AppHandle, args: Stub) -> Result<Stub, CmdError> {
    studio(&app, "eq_export", args).await
}

#[tauri::command]
pub async fn eq_open_folder(app: AppHandle, args: Stub) -> Result<Stub, CmdError> {
    studio(&app, "eq_open_folder", args).await
}

#[tauri::command]
pub async fn eq_use_menu(app: AppHandle, args: Stub) -> Result<Stub, CmdError> {
    studio(&app, "eq_use_menu", args).await
}

#[tauri::command]
pub async fn eq_use_on_device(app: AppHandle, args: Stub) -> Result<Stub, CmdError> {
    studio(&app, "eq_use_on_device", args).await
}

#[tauri::command]
pub async fn eq_update_profile(app: AppHandle, args: Stub) -> Result<Stub, CmdError> {
    studio(&app, "eq_update_profile", args).await
}

#[tauri::command]
pub async fn eq_restore_profile(app: AppHandle, args: Stub) -> Result<Stub, CmdError> {
    studio(&app, "eq_restore_profile", args).await
}

#[tauri::command]
pub async fn eq_live_undo(app: AppHandle, args: Stub) -> Result<Stub, CmdError> {
    studio(&app, "eq_live_undo", args).await
}
