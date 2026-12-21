//! The page's commands of this part (plan section 2), each a thin wrapper over studio's function of the same name
//! once R25 (W4 for the page) builds it; until then each answers "not built yet".

use studio::contract::{CmdError, Stub};

use super::stub;

#[tauri::command]
pub async fn files_add(args: Stub) -> Result<Stub, CmdError> {
    stub("files_add", args)
}

#[tauri::command]
pub async fn files_remove(args: Stub) -> Result<Stub, CmdError> {
    stub("files_remove", args)
}

#[tauri::command]
pub async fn files_move(args: Stub) -> Result<Stub, CmdError> {
    stub("files_move", args)
}

#[tauri::command]
pub async fn files_use(args: Stub) -> Result<Stub, CmdError> {
    stub("files_use", args)
}

#[tauri::command]
pub async fn target_save(args: Stub) -> Result<Stub, CmdError> {
    stub("target_save", args)
}

#[tauri::command]
pub async fn files_old_places(args: Stub) -> Result<Stub, CmdError> {
    stub("files_old_places", args)
}

#[tauri::command]
pub async fn files_move_old(args: Stub) -> Result<Stub, CmdError> {
    stub("files_move_old", args)
}
