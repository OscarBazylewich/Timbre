//! The page's commands of this part (plan section 2), each a thin wrapper over studio's function of the same name
//! once R25 (W6 for the page) builds it; until then each answers "not built yet".

use studio::contract::{CmdError, Stub};

use super::stub;

#[tauri::command]
pub async fn eq_analysis(args: Stub) -> Result<Stub, CmdError> {
    stub("eq_analysis", args)
}

#[tauri::command]
pub async fn eq_auto(args: Stub) -> Result<Stub, CmdError> {
    stub("eq_auto", args)
}

#[tauri::command]
pub async fn run_start(args: Stub) -> Result<Stub, CmdError> {
    stub("run_start", args)
}

#[tauri::command]
pub async fn run_state(args: Stub) -> Result<Stub, CmdError> {
    stub("run_state", args)
}

#[tauri::command]
pub async fn run_cancel(args: Stub) -> Result<Stub, CmdError> {
    stub("run_cancel", args)
}

#[tauri::command]
pub async fn eq_read_filters(args: Stub) -> Result<Stub, CmdError> {
    stub("eq_read_filters", args)
}

#[tauri::command]
pub async fn eq_read_profile(args: Stub) -> Result<Stub, CmdError> {
    stub("eq_read_profile", args)
}

#[tauri::command]
pub async fn form_typed(args: Stub) -> Result<Stub, CmdError> {
    stub("form_typed", args)
}

#[tauri::command]
pub async fn form_left(args: Stub) -> Result<Stub, CmdError> {
    stub("form_left", args)
}

#[tauri::command]
pub async fn form_step(args: Stub) -> Result<Stub, CmdError> {
    stub("form_step", args)
}
