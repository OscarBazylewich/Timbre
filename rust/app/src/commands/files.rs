//! Your files in Make an EQ (plan 2.5), each a thin wrapper over studio's function of the same name
//! (rust\studio\src\files.rs).

use studio::contract::{CmdError, Stub};
use tauri::AppHandle;

use super::studio;

#[tauri::command]
pub async fn files_add(app: AppHandle, args: Stub) -> Result<Stub, CmdError> {
    studio(&app, "files_add", args).await
}

#[tauri::command]
pub async fn files_remove(app: AppHandle, args: Stub) -> Result<Stub, CmdError> {
    studio(&app, "files_remove", args).await
}

#[tauri::command]
pub async fn files_move(app: AppHandle, args: Stub) -> Result<Stub, CmdError> {
    studio(&app, "files_move", args).await
}

#[tauri::command]
pub async fn files_use(app: AppHandle, args: Stub) -> Result<Stub, CmdError> {
    studio(&app, "files_use", args).await
}

#[tauri::command]
pub async fn target_save(app: AppHandle, args: Stub) -> Result<Stub, CmdError> {
    studio(&app, "target_save", args).await
}

#[tauri::command]
pub async fn files_old_places(app: AppHandle, args: Stub) -> Result<Stub, CmdError> {
    studio(&app, "files_old_places", args).await
}

#[tauri::command]
pub async fn files_move_old(app: AppHandle, args: Stub) -> Result<Stub, CmdError> {
    // (the folder that you chose for them is your files' folder already: only a restart uses it)
    let chosen = args["folder"].as_str().is_some_and(|f| !f.is_empty());
    let done = studio(&app, "files_move_old", args).await;
    if chosen {
        super::settings::starts_again(&app);
    }
    done
}
