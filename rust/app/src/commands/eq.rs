//! The page's commands of this part (plan section 2), each a thin wrapper over studio's function of the same name
//! once R25 (W4 for the page) builds it; until then each answers "not built yet".

use studio::contract::{CmdError, Stub};

use super::stub;

#[tauri::command]
pub async fn eq_open(args: Stub) -> Result<Stub, CmdError> {
    stub("eq_open", args)
}

#[tauri::command]
pub async fn eq_state(args: Stub) -> Result<Stub, CmdError> {
    stub("eq_state", args)
}

#[tauri::command]
pub async fn eq_save_settings(args: Stub) -> Result<Stub, CmdError> {
    stub("eq_save_settings", args)
}

#[tauri::command]
pub async fn eq_curves(args: Stub) -> Result<Stub, CmdError> {
    stub("eq_curves", args)
}

#[tauri::command]
pub async fn eq_preview(args: Stub) -> Result<Stub, CmdError> {
    stub("eq_preview", args)
}

#[tauri::command]
pub async fn eq_numbers(args: Stub) -> Result<Stub, CmdError> {
    stub("eq_numbers", args)
}

#[tauri::command]
pub async fn eq_edit(args: Stub) -> Result<Stub, CmdError> {
    stub("eq_edit", args)
}

#[tauri::command]
pub async fn eq_example_filters(args: Stub) -> Result<Stub, CmdError> {
    stub("eq_example_filters", args)
}
