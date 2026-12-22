//! Find's list, This PC's search and the online lists, and Sources (plan 2.6): each a thin wrapper over studio's
//! function of the same name (rust\studio\src\find.rs), off the window's thread, as `studio` runs every command.

use studio::contract::{CmdError, Stub};
use tauri::AppHandle;

use super::studio;

#[tauri::command]
pub async fn find_rows(app: AppHandle, args: Stub) -> Result<Stub, CmdError> {
    studio(&app, "find_rows", args).await
}

#[tauri::command]
pub async fn lib_scan(app: AppHandle, args: Stub) -> Result<Stub, CmdError> {
    studio(&app, "lib_scan", args).await
}

#[tauri::command]
pub async fn lib_status(app: AppHandle, args: Stub) -> Result<Stub, CmdError> {
    studio(&app, "lib_status", args).await
}

#[tauri::command]
pub async fn db_refresh(app: AppHandle, args: Stub) -> Result<Stub, CmdError> {
    studio(&app, "db_refresh", args).await
}

#[tauri::command]
pub async fn db_status(app: AppHandle, args: Stub) -> Result<Stub, CmdError> {
    studio(&app, "db_status", args).await
}

#[tauri::command]
pub async fn db_directory(app: AppHandle, args: Stub) -> Result<Stub, CmdError> {
    studio(&app, "db_directory", args).await
}

#[tauri::command]
pub async fn db_added(app: AppHandle, args: Stub) -> Result<Stub, CmdError> {
    studio(&app, "db_added", args).await
}

#[tauri::command]
pub async fn db_entry(app: AppHandle, args: Stub) -> Result<Stub, CmdError> {
    studio(&app, "db_entry", args).await
}

#[tauri::command]
pub async fn sources_view(app: AppHandle, args: Stub) -> Result<Stub, CmdError> {
    studio(&app, "sources_view", args).await
}
