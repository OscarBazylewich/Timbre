//! The page's commands of this part (plan section 2), each a thin wrapper over studio's function of the same name
//! once W11 builds it; until then each answers "not built yet".

use studio::contract::{CmdError, Stub};

use super::stub;

#[tauri::command]
pub async fn trace_load(args: Stub) -> Result<Stub, CmdError> {
    stub("trace_load", args)
}

#[tauri::command]
pub async fn trace_picture(args: Stub) -> Result<Stub, CmdError> {
    stub("trace_picture", args)
}

#[tauri::command]
pub async fn trace_state(args: Stub) -> Result<Stub, CmdError> {
    stub("trace_state", args)
}

#[tauri::command]
pub async fn trace_set(args: Stub) -> Result<Stub, CmdError> {
    stub("trace_set", args)
}

#[tauri::command]
pub async fn trace_line(args: Stub) -> Result<Stub, CmdError> {
    stub("trace_line", args)
}

#[tauri::command]
pub async fn trace_tool(args: Stub) -> Result<Stub, CmdError> {
    stub("trace_tool", args)
}

#[tauri::command]
pub async fn trace_auto(args: Stub) -> Result<Stub, CmdError> {
    stub("trace_auto", args)
}

#[tauri::command]
pub async fn trace_curve(args: Stub) -> Result<Stub, CmdError> {
    stub("trace_curve", args)
}

#[tauri::command]
pub async fn trace_edit(args: Stub) -> Result<Stub, CmdError> {
    stub("trace_edit", args)
}

#[tauri::command]
pub async fn trace_detect(args: Stub) -> Result<Stub, CmdError> {
    stub("trace_detect", args)
}

#[tauri::command]
pub async fn trace_read_labels(args: Stub) -> Result<Stub, CmdError> {
    stub("trace_read_labels", args)
}

#[tauri::command]
pub async fn trace_auto_read(args: Stub) -> Result<Stub, CmdError> {
    stub("trace_auto_read", args)
}

#[tauri::command]
pub async fn trace_add(args: Stub) -> Result<Stub, CmdError> {
    stub("trace_add", args)
}

#[tauri::command]
pub async fn trace_save_txt(args: Stub) -> Result<Stub, CmdError> {
    stub("trace_save_txt", args)
}

#[tauri::command]
pub async fn trace_remove_image(args: Stub) -> Result<Stub, CmdError> {
    stub("trace_remove_image", args)
}

#[tauri::command]
pub async fn trace_sample(args: Stub) -> Result<Stub, CmdError> {
    stub("trace_sample", args)
}

#[tauri::command]
pub async fn trace_keep(args: Stub) -> Result<Stub, CmdError> {
    stub("trace_keep", args)
}

#[tauri::command]
pub async fn trace_put_back(args: Stub) -> Result<Stub, CmdError> {
    stub("trace_put_back", args)
}
