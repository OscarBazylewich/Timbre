//! The page's commands of this part (plan section 2), each a thin wrapper over studio's function of the same name
//! once R26a (W10 for the page) builds it; until then each answers "not built yet".

use studio::contract::{CmdError, Stub};

use super::stub;

#[tauri::command]
pub async fn cmp_query(args: Stub) -> Result<Stub, CmdError> {
    stub("cmp_query", args)
}

#[tauri::command]
pub async fn cmp_search(args: Stub) -> Result<Stub, CmdError> {
    stub("cmp_search", args)
}

#[tauri::command]
pub async fn cmp_average(args: Stub) -> Result<Stub, CmdError> {
    stub("cmp_average", args)
}
