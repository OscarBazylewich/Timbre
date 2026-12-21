//! The page's commands of this part (plan section 2), each a thin wrapper over studio's function of the same name
//! once R26a (W9 for the page) builds it; until then each answers "not built yet".

use studio::contract::{CmdError, Stub};

use super::stub;

#[tauri::command]
pub async fn find_rows(args: Stub) -> Result<Stub, CmdError> {
    stub("find_rows", args)
}

#[tauri::command]
pub async fn lib_scan(args: Stub) -> Result<Stub, CmdError> {
    stub("lib_scan", args)
}

#[tauri::command]
pub async fn lib_status(args: Stub) -> Result<Stub, CmdError> {
    stub("lib_status", args)
}

#[tauri::command]
pub async fn db_refresh(args: Stub) -> Result<Stub, CmdError> {
    stub("db_refresh", args)
}

#[tauri::command]
pub async fn db_status(args: Stub) -> Result<Stub, CmdError> {
    stub("db_status", args)
}

#[tauri::command]
pub async fn db_directory(args: Stub) -> Result<Stub, CmdError> {
    stub("db_directory", args)
}

#[tauri::command]
pub async fn db_added(args: Stub) -> Result<Stub, CmdError> {
    stub("db_added", args)
}

#[tauri::command]
pub async fn db_entry(args: Stub) -> Result<Stub, CmdError> {
    stub("db_entry", args)
}

#[tauri::command]
pub async fn sources_view(args: Stub) -> Result<Stub, CmdError> {
    stub("sources_view", args)
}
