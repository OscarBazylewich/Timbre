//! The page's commands of this part (plan section 2), each a thin wrapper over studio's function of the same name
//! once R26b (W2 for the page) builds it; until then each answers "not built yet".

use studio::contract::{CmdError, Stub};

use super::stub;

#[tauri::command]
pub async fn sw_profiles(args: Stub) -> Result<Stub, CmdError> {
    stub("sw_profiles", args)
}

#[tauri::command]
pub async fn sw_import_profiles(args: Stub) -> Result<Stub, CmdError> {
    stub("sw_import_profiles", args)
}

#[tauri::command]
pub async fn sw_rename_profile(args: Stub) -> Result<Stub, CmdError> {
    stub("sw_rename_profile", args)
}

#[tauri::command]
pub async fn sw_delete_profile(args: Stub) -> Result<Stub, CmdError> {
    stub("sw_delete_profile", args)
}
