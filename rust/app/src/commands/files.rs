//! Your files in Make an EQ (plan 2.5), each a thin wrapper over studio's function of the same name
//! (rust\studio\src\files.rs).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use studio::contract::{CmdError, Stub};
use studio::windows::Message;
use tauri::{AppHandle, Manager, WebviewWindow, WindowEvent};

use super::studio;
use crate::windows;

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

/// The page that asks tells the main window once it has the answer. When its window closed while the file came (Find…),
/// it is told here: the file is in use, and only that message shows it and has its Undo.
#[tauri::command]
pub async fn files_use(app: AppHandle, window: WebviewWindow, args: Stub) -> Result<Stub, CmdError> {
    // (this very window: Find… can be open again by then, and knows nothing of this Use)
    let gone = Arc::new(AtomicBool::new(false));
    let closed = gone.clone();
    window.on_window_event(move |event| {
        if matches!(event, WindowEvent::Destroyed) {
            closed.store(true, Ordering::SeqCst);
        }
    });
    if app.get_webview_window(window.label()).is_none() {
        gone.store(true, Ordering::SeqCst);
    }
    let answer = studio(&app, "files_use", args).await?;
    if gone.load(Ordering::SeqCst) && answer.get("list_only").is_none() {
        let used = Message::FileUsed { answer: answer.clone(), say: String::new() };
        windows::tell(&app, window.label(), "main", used).map_err(super::internal)?;
    }
    Ok(answer)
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
