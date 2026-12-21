//! The page's commands of this part (plan section 2), each a thin wrapper over studio's function of the same name
//! once R26b (W3 for the page) builds it; until then each answers "not built yet".

use studio::contract::{CmdError, Stub};

use super::stub;

#[tauri::command]
pub async fn apo_setup_info(args: Stub) -> Result<Stub, CmdError> {
    stub("apo_setup_info", args)
}

#[tauri::command]
pub async fn apo_add(args: Stub) -> Result<Stub, CmdError> {
    stub("apo_add", args)
}

#[tauri::command]
pub async fn apo_remove(args: Stub) -> Result<Stub, CmdError> {
    stub("apo_remove", args)
}

#[tauri::command]
pub async fn apo_open(args: Stub) -> Result<Stub, CmdError> {
    stub("apo_open", args)
}
