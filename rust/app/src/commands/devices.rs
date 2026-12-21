//! The page's commands of this part (plan section 2), each a thin wrapper over studio's function of the same name
//! once R26b (W2 for the page) builds it; until then each answers "not built yet".

use studio::contract::{CmdError, Stub};

use super::stub;

#[tauri::command]
pub async fn sw_devices(args: Stub) -> Result<Stub, CmdError> {
    stub("sw_devices", args)
}

#[tauri::command]
pub async fn sw_set_active(args: Stub) -> Result<Stub, CmdError> {
    stub("sw_set_active", args)
}

#[tauri::command]
pub async fn sw_rename_device(args: Stub) -> Result<Stub, CmdError> {
    stub("sw_rename_device", args)
}

#[tauri::command]
pub async fn sw_remove_device(args: Stub) -> Result<Stub, CmdError> {
    stub("sw_remove_device", args)
}

#[tauri::command]
pub async fn sw_restore_device(args: Stub) -> Result<Stub, CmdError> {
    stub("sw_restore_device", args)
}

#[tauri::command]
pub async fn sw_add_to_device(args: Stub) -> Result<Stub, CmdError> {
    stub("sw_add_to_device", args)
}

#[tauri::command]
pub async fn sw_remove_from_device(args: Stub) -> Result<Stub, CmdError> {
    stub("sw_remove_from_device", args)
}

#[tauri::command]
pub async fn sw_check(args: Stub) -> Result<Stub, CmdError> {
    stub("sw_check", args)
}
