//! Other measurements of this model (plan 2.6), each a thin wrapper over studio's function of the same name
//! (rust\studio\src\compare.rs), and what its close ends.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use serde_json::json;
use studio::contract::{CmdError, Stub};
use studio::windows::Message;
use tauri::{AppHandle, Manager, WebviewWindow, WindowEvent};

use super::{apart, studio};
use crate::{running, windows};

/// `then` as the window goes, or now when it has gone.
fn as_it_goes(app: &AppHandle, window: &WebviewWindow, then: impl Fn() + Send + Sync + 'static) {
    let then = Arc::new(then);
    let goes = then.clone();
    window.on_window_event(move |event| {
        if matches!(event, WindowEvent::Destroyed) {
            goes();
        }
    });
    if app.get_webview_window(window.label()).is_none() {
        then();
    }
}

/// Asked once, as the window opens: from then on its close stops the search that runs, and nothing more is downloaded.
#[tauri::command]
pub async fn cmp_query(app: AppHandle, window: WebviewWindow, args: Stub) -> Result<Stub, CmdError> {
    if window.label() == "others" {
        let of = app.clone();
        as_it_goes(&app, &window, move || {
            let app = of.clone();
            tauri::async_runtime::spawn(apart("cmp_stop", move || {
                studio::compare::cmp_stop(&running::running(&app).studio);
                Ok(())
            }));
        });
    }
    studio(&app, "cmp_query", args).await
}

#[tauri::command]
pub async fn cmp_search(app: AppHandle, args: Stub) -> Result<Stub, CmdError> {
    studio(&app, "cmp_search", args).await
}

/// The page that asks tells the main window once it has the answer. When its window closed while the average was made,
/// it is told here: the average is in use, and only that message shows it and has its Undo (as files_use). The answer
/// goes without its file's name: the message counts the files of a Use, and an average is one of the app's own.
#[tauri::command]
pub async fn cmp_average(app: AppHandle, window: WebviewWindow, args: Stub) -> Result<Stub, CmdError> {
    let gone = Arc::new(AtomicBool::new(false));
    let closed = gone.clone();
    as_it_goes(&app, &window, move || closed.store(true, Ordering::SeqCst));
    let mut answer = studio(&app, "cmp_average", args).await?;
    answer["names"] = json!([]);
    if gone.load(Ordering::SeqCst) {
        let used = Message::FileUsed { answer: answer.clone(), say: String::new() };
        windows::tell(&app, window.label(), "main", used).map_err(super::internal)?;
    }
    Ok(answer)
}
