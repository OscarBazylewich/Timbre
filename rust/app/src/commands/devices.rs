//! Devices' commands (plan 2.7): the list and the chosen device's card, its EQ chosen, renamed, removed and put back,
//! its profiles added and taken off, Equalizer APO's check of whether its EQ applies, and its EQ off for now
//! (rust\studio's devices.rs).

use studio::contract::{CmdError, Stub};
use tauri::AppHandle;

use super::studio;

#[tauri::command]
pub async fn sw_devices(app: AppHandle, args: Stub) -> Result<Stub, CmdError> {
    studio(&app, "sw_devices", args).await
}

#[tauri::command]
pub async fn sw_set_active(app: AppHandle, args: Stub) -> Result<Stub, CmdError> {
    studio(&app, "sw_set_active", args).await
}

#[tauri::command]
pub async fn sw_rename_device(app: AppHandle, args: Stub) -> Result<Stub, CmdError> {
    studio(&app, "sw_rename_device", args).await
}

#[tauri::command]
pub async fn sw_remove_device(app: AppHandle, args: Stub) -> Result<Stub, CmdError> {
    studio(&app, "sw_remove_device", args).await
}

#[tauri::command]
pub async fn sw_restore_device(app: AppHandle, args: Stub) -> Result<Stub, CmdError> {
    studio(&app, "sw_restore_device", args).await
}

#[tauri::command]
pub async fn sw_add_to_device(app: AppHandle, args: Stub) -> Result<Stub, CmdError> {
    studio(&app, "sw_add_to_device", args).await
}

#[tauri::command]
pub async fn sw_remove_from_device(app: AppHandle, args: Stub) -> Result<Stub, CmdError> {
    studio(&app, "sw_remove_from_device", args).await
}

#[tauri::command]
pub async fn sw_check(app: AppHandle, args: Stub) -> Result<Stub, CmdError> {
    studio(&app, "sw_check", args).await
}

#[tauri::command]
pub async fn sw_compare_off(app: AppHandle, args: Stub) -> Result<Stub, CmdError> {
    studio(&app, "sw_compare_off", args).await
}
