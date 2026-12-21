//! The page's commands of this part (plan section 2), each a thin wrapper over studio's function of the same name
//! once R25 and R26b (W7 for the page) builds it; until then each answers "not built yet".

use studio::contract::{CmdError, Stub};

use super::stub;

#[tauri::command]
pub async fn eq_copy(args: Stub) -> Result<Stub, CmdError> {
    stub("eq_copy", args)
}

#[tauri::command]
pub async fn eq_export(args: Stub) -> Result<Stub, CmdError> {
    stub("eq_export", args)
}

#[tauri::command]
pub async fn eq_open_folder(args: Stub) -> Result<Stub, CmdError> {
    stub("eq_open_folder", args)
}

#[tauri::command]
pub async fn eq_use_menu(args: Stub) -> Result<Stub, CmdError> {
    stub("eq_use_menu", args)
}

#[tauri::command]
pub async fn eq_use_on_device(args: Stub) -> Result<Stub, CmdError> {
    stub("eq_use_on_device", args)
}

#[tauri::command]
pub async fn eq_update_profile(args: Stub) -> Result<Stub, CmdError> {
    stub("eq_update_profile", args)
}

#[tauri::command]
pub async fn eq_restore_profile(args: Stub) -> Result<Stub, CmdError> {
    stub("eq_restore_profile", args)
}

#[tauri::command]
pub async fn eq_live_undo(args: Stub) -> Result<Stub, CmdError> {
    stub("eq_live_undo", args)
}
