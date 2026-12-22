//! Backups' commands (W3): one made, read for its question, and restored, each studio's function of the same name (it
//! refuses a call without a path). After a restore the app starts again, also when its window closes first.

use studio::contract::{CmdError, Stub};
use tauri::AppHandle;

use super::settings::starts_again;
use super::studio;

#[tauri::command]
pub async fn backup_save(app: AppHandle, args: Stub) -> Result<Stub, CmdError> {
    studio(&app, "backup_save", args).await
}

#[tauri::command]
pub async fn backup_read(app: AppHandle, args: Stub) -> Result<Stub, CmdError> {
    studio(&app, "backup_read", args).await
}

#[tauri::command]
pub async fn backup_restore(app: AppHandle, args: Stub) -> Result<Stub, CmdError> {
    let done = studio(&app, "backup_restore", args).await?;
    starts_again(&app);
    Ok(done)
}
