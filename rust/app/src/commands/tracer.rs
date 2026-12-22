//! The page's commands of this part (plan 2.8), each a thin wrapper over studio's function of the same name on the
//! app's one Studio. They run on Tauri's blocking threads: a picture is decoded and a curve is followed inside them,
//! and trace_state waits for the tracer's slow reads.

use std::sync::Arc;

use studio::contract::CmdError;
use studio::eq::Studio;
use studio::tracer::{
    self, TraceAddArgs, TraceAnswer, TraceArgs, TraceCurveArgs, TraceEditArgs, TraceLineArgs, TraceLoadArgs,
    TracePictureArgs, TraceRemoveArgs, TraceSaveTxtArgs, TraceSetArgs, TraceStateArgs, TraceToolArgs,
};
use studio::windows::Message;
use tauri::ipc::Response;
use tauri::{Manager, WebviewWindow, WindowEvent};

use super::files::tell_main;
use super::{guarded, internal};
use crate::windows::shell;

/// `body` on the app's Studio (W1 makes it and gives it to Tauri: `manage(Arc<Studio>)`), off the window's thread.
async fn on_studio<T: Send + 'static>(
    app: tauri::AppHandle,
    name: &'static str,
    body: impl FnOnce(&Studio) -> Result<T, CmdError> + Send + 'static,
) -> Result<T, CmdError> {
    let Some(studio) = app.try_state::<Arc<Studio>>().map(|s| s.inner().clone()) else {
        return Err(CmdError::not_built(name));
    };
    tauri::async_runtime::spawn_blocking(move || guarded(name, || body(&studio)))
        .await
        .map_err(|e| internal(format!("{name}: {e}")))?
}

#[tauri::command]
pub async fn trace_load(app: tauri::AppHandle, args: TraceLoadArgs) -> Result<TraceAnswer, CmdError> {
    on_studio(app, "trace_load", move |s| tracer::trace_load(s, args)).await
}

/// The picture's pixels as bytes (an ArrayBuffer for the page), not as JSON.
#[tauri::command]
pub async fn trace_picture(app: tauri::AppHandle, args: TracePictureArgs) -> Result<Response, CmdError> {
    on_studio(app, "trace_picture", move |s| tracer::trace_picture(s, args).map(|p| Response::new(p.0))).await
}

/// Tells the tracer's session when this window goes: a picture pasted on Make an EQ after that is the user's own
/// (TR-108), and that paste comes before the window opens again.
fn tell_its_close(window: &WebviewWindow) {
    let app = window.app_handle().clone();
    window.on_window_event(move |event| {
        if matches!(event, WindowEvent::Destroyed) {
            shell(&app).note(serde_json::json!({"event": "tracer told of its close"}));
            if let Some(studio) = app.try_state::<Arc<Studio>>() {
                tracer::window_closed(&studio);
            }
        }
    });
}

#[tauri::command]
pub async fn trace_state(
    app: tauri::AppHandle,
    window: WebviewWindow,
    args: TraceStateArgs,
) -> Result<TraceAnswer, CmdError> {
    if window.label() == "tracer" && studio::eq::args::on(args.opened.as_ref()) {
        tell_its_close(&window);
    }
    on_studio(app, "trace_state", move |s| tracer::trace_state(s, args)).await
}

#[tauri::command]
pub async fn trace_set(app: tauri::AppHandle, args: TraceSetArgs) -> Result<TraceAnswer, CmdError> {
    on_studio(app, "trace_set", move |s| tracer::trace_set(s, args)).await
}

#[tauri::command]
pub async fn trace_line(app: tauri::AppHandle, args: TraceLineArgs) -> Result<TraceAnswer, CmdError> {
    on_studio(app, "trace_line", move |s| tracer::trace_line(s, args)).await
}

#[tauri::command]
pub async fn trace_tool(app: tauri::AppHandle, args: TraceToolArgs) -> Result<TraceAnswer, CmdError> {
    on_studio(app, "trace_tool", move |s| tracer::trace_tool(s, args)).await
}

#[tauri::command]
pub async fn trace_auto(app: tauri::AppHandle, args: TraceArgs) -> Result<TraceAnswer, CmdError> {
    on_studio(app, "trace_auto", move |s| tracer::trace_auto(s, args)).await
}

#[tauri::command]
pub async fn trace_curve(app: tauri::AppHandle, args: TraceCurveArgs) -> Result<TraceAnswer, CmdError> {
    on_studio(app, "trace_curve", move |s| tracer::trace_curve(s, args)).await
}

#[tauri::command]
pub async fn trace_edit(app: tauri::AppHandle, args: TraceEditArgs) -> Result<TraceAnswer, CmdError> {
    on_studio(app, "trace_edit", move |s| tracer::trace_edit(s, args)).await
}

#[tauri::command]
pub async fn trace_detect(app: tauri::AppHandle, args: TraceArgs) -> Result<TraceAnswer, CmdError> {
    on_studio(app, "trace_detect", move |s| tracer::trace_detect(s, args)).await
}

#[tauri::command]
pub async fn trace_read_labels(app: tauri::AppHandle, args: TraceArgs) -> Result<TraceAnswer, CmdError> {
    on_studio(app, "trace_read_labels", move |s| tracer::trace_read_labels(s, args)).await
}

#[tauri::command]
pub async fn trace_auto_read(app: tauri::AppHandle, args: TraceArgs) -> Result<TraceAnswer, CmdError> {
    on_studio(app, "trace_auto_read", move |s| tracer::trace_auto_read(s, args)).await
}

#[tauri::command]
pub async fn trace_add(
    app: tauri::AppHandle,
    window: WebviewWindow,
    args: TraceAddArgs,
) -> Result<TraceAnswer, CmdError> {
    let answer = on_studio(app.clone(), "trace_add", move |s| tracer::trace_add(s, args)).await?;
    // (told here: the tracer's window may have closed meanwhile)
    if answer.added {
        tell_main(&app, &window, Message::InputsChanged);
    }
    Ok(answer)
}

#[tauri::command]
pub async fn trace_save_txt(app: tauri::AppHandle, args: TraceSaveTxtArgs) -> Result<TraceAnswer, CmdError> {
    on_studio(app, "trace_save_txt", move |s| tracer::trace_save_txt(s, args)).await
}

#[tauri::command]
pub async fn trace_remove_image(app: tauri::AppHandle, args: TraceRemoveArgs) -> Result<TraceAnswer, CmdError> {
    on_studio(app, "trace_remove_image", move |s| tracer::trace_remove_image(s, args)).await
}

#[tauri::command]
pub async fn trace_sample(app: tauri::AppHandle, args: TraceArgs) -> Result<TraceAnswer, CmdError> {
    on_studio(app, "trace_sample", move |s| tracer::trace_sample(s, args)).await
}

#[tauri::command]
pub async fn trace_keep(app: tauri::AppHandle, args: TraceArgs) -> Result<TraceAnswer, CmdError> {
    on_studio(app, "trace_keep", move |s| tracer::trace_keep(s, args)).await
}

#[tauri::command]
pub async fn trace_put_back(app: tauri::AppHandle, args: TraceArgs) -> Result<TraceAnswer, CmdError> {
    on_studio(app, "trace_put_back", move |s| tracer::trace_put_back(s, args)).await
}
