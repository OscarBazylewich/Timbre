//! The page's commands of History (plan section 2): each studio's function of the same name.

use studio::contract::{CmdError, Stub};
use tauri::AppHandle;

use super::studio;

#[tauri::command]
pub async fn hist_list(app: AppHandle, args: Stub) -> Result<Stub, CmdError> {
    studio(&app, "hist_list", args).await
}

#[tauri::command]
pub async fn hist_add(app: AppHandle, args: Stub) -> Result<Stub, CmdError> {
    studio(&app, "hist_add", args).await
}

#[tauri::command]
pub async fn hist_remove(app: AppHandle, args: Stub) -> Result<Stub, CmdError> {
    studio(&app, "hist_remove", args).await
}

#[tauri::command]
pub async fn hist_restore(app: AppHandle, args: Stub) -> Result<Stub, CmdError> {
    studio(&app, "hist_restore", args).await
}
