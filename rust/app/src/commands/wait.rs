//! The page's commands of this part (plan section 2), each a thin wrapper over studio's function of the same name
//! once R26a (W12 for the page) builds it; until then each answers "not built yet".

use studio::contract::{CmdError, Stub};

use super::stub;

#[tauri::command]
pub async fn wait_start(args: Stub) -> Result<Stub, CmdError> {
    stub("wait_start", args)
}

#[tauri::command]
pub async fn wait_paste(args: Stub) -> Result<Stub, CmdError> {
    stub("wait_paste", args)
}

#[tauri::command]
pub async fn wait_cancel(args: Stub) -> Result<Stub, CmdError> {
    stub("wait_cancel", args)
}
