//! Equalizer APO's commands (W3): Set up's parts, Add and Remove, and what opens its folders and its Configurator, each
//! studio's function of the same name.

use studio::apo::{ApoOpen, SetupArgs};
use studio::contract::{CmdError, Stub};
use tauri::AppHandle;

use super::settings::whole;
use super::studio;

#[tauri::command]
pub async fn apo_setup_info(app: AppHandle, args: Stub) -> Result<Stub, CmdError> {
    studio(&app, "apo_setup_info", args).await
}

/// Add to APO. With no list of files it is refused: an empty call would write config.txt.
#[tauri::command]
pub async fn apo_add(app: AppHandle, args: Stub) -> Result<Stub, CmdError> {
    whole::<SetupArgs>(&args, &["files"])?;
    studio(&app, "apo_add", args).await
}

#[tauri::command]
pub async fn apo_remove(app: AppHandle, args: Stub) -> Result<Stub, CmdError> {
    studio(&app, "apo_remove", args).await
}

#[tauri::command]
pub async fn apo_open(app: AppHandle, args: Stub) -> Result<Stub, CmdError> {
    whole::<ApoOpen>(&args, &["what"])?;
    studio(&app, "apo_open", args).await
}
