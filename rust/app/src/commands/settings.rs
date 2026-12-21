//! The page's commands of this part (plan section 2), each a thin wrapper over studio's function of the same name
//! once R26b (W3 for the page) builds it; until then each answers "not built yet".

use studio::contract::{CmdError, Stub};

use super::stub;

#[tauri::command]
pub async fn app_set_notify(args: Stub) -> Result<Stub, CmdError> {
    stub("app_set_notify", args)
}

#[tauri::command]
pub async fn app_set_autostart(args: Stub) -> Result<Stub, CmdError> {
    stub("app_set_autostart", args)
}

#[tauri::command]
pub async fn app_set_hotkey(args: Stub) -> Result<Stub, CmdError> {
    stub("app_set_hotkey", args)
}

#[tauri::command]
pub async fn sw_set_matched(args: Stub) -> Result<Stub, CmdError> {
    stub("sw_set_matched", args)
}

#[tauri::command]
pub async fn files_folder_check(args: Stub) -> Result<Stub, CmdError> {
    stub("files_folder_check", args)
}

#[tauri::command]
pub async fn files_folder_count(args: Stub) -> Result<Stub, CmdError> {
    stub("files_folder_count", args)
}

#[tauri::command]
pub async fn files_folder_change(args: Stub) -> Result<Stub, CmdError> {
    stub("files_folder_change", args)
}

#[tauri::command]
pub async fn files_open_folder(args: Stub) -> Result<Stub, CmdError> {
    stub("files_open_folder", args)
}

#[tauri::command]
pub async fn features_set(args: Stub) -> Result<Stub, CmdError> {
    stub("features_set", args)
}

#[tauri::command]
pub async fn app_restart(args: Stub) -> Result<Stub, CmdError> {
    stub("app_restart", args)
}
