//! The page's commands of this part (plan section 2), each a thin wrapper over studio's function of the same name
//! once R26b (W3 for the page) builds it; until then each answers "not built yet".

use studio::contract::{CmdError, Stub};

use super::stub;

#[tauri::command]
pub async fn backup_save(args: Stub) -> Result<Stub, CmdError> {
    stub("backup_save", args)
}

#[tauri::command]
pub async fn backup_read(args: Stub) -> Result<Stub, CmdError> {
    stub("backup_read", args)
}

#[tauri::command]
pub async fn backup_restore(args: Stub) -> Result<Stub, CmdError> {
    stub("backup_restore", args)
}
