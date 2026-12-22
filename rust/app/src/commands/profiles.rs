//! Profiles' commands (plan 2.7): the table, Import EQ files, Rename and Delete (rust\studio's profiles.rs).

use studio::contract::{CmdError, Stub};
use tauri::AppHandle;

use super::studio;

#[tauri::command]
pub async fn sw_profiles(app: AppHandle, args: Stub) -> Result<Stub, CmdError> {
    studio(&app, "sw_profiles", args).await
}

#[tauri::command]
pub async fn sw_import_profiles(app: AppHandle, args: Stub) -> Result<Stub, CmdError> {
    studio(&app, "sw_import_profiles", args).await
}

#[tauri::command]
pub async fn sw_rename_profile(app: AppHandle, args: Stub) -> Result<Stub, CmdError> {
    studio(&app, "sw_rename_profile", args).await
}

#[tauri::command]
pub async fn sw_delete_profile(app: AppHandle, args: Stub) -> Result<Stub, CmdError> {
    studio(&app, "sw_delete_profile", args).await
}
