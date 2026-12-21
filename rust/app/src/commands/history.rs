//! The page's commands of this part (plan section 2), each a thin wrapper over studio's function of the same name
//! once R25 (W7 for the page) builds it; until then each answers "not built yet".

use studio::contract::{CmdError, Stub};

use super::stub;

#[tauri::command]
pub async fn hist_list(args: Stub) -> Result<Stub, CmdError> {
    stub("hist_list", args)
}

#[tauri::command]
pub async fn hist_add(args: Stub) -> Result<Stub, CmdError> {
    stub("hist_add", args)
}

#[tauri::command]
pub async fn hist_remove(args: Stub) -> Result<Stub, CmdError> {
    stub("hist_remove", args)
}

#[tauri::command]
pub async fn hist_restore(args: Stub) -> Result<Stub, CmdError> {
    stub("hist_restore", args)
}
