//! The page's commands of this part (plan section 2), each a thin wrapper over studio's function of the same name
//! once R26a (W8 for the page) builds it; until then each answers "not built yet".

use studio::contract::{CmdError, Stub};

use super::stub;

#[tauri::command]
pub async fn listen_list(args: Stub) -> Result<Stub, CmdError> {
    stub("listen_list", args)
}

#[tauri::command]
pub async fn listen_save(args: Stub) -> Result<Stub, CmdError> {
    stub("listen_save", args)
}

#[tauri::command]
pub async fn audio_play(args: Stub) -> Result<Stub, CmdError> {
    stub("audio_play", args)
}

#[tauri::command]
pub async fn audio_set(args: Stub) -> Result<Stub, CmdError> {
    stub("audio_set", args)
}

#[tauri::command]
pub async fn audio_stop(args: Stub) -> Result<Stub, CmdError> {
    stub("audio_stop", args)
}

#[tauri::command]
pub async fn audio_open_file(args: Stub) -> Result<Stub, CmdError> {
    stub("audio_open_file", args)
}

#[tauri::command]
pub async fn audio_device_eq(args: Stub) -> Result<Stub, CmdError> {
    stub("audio_device_eq", args)
}
