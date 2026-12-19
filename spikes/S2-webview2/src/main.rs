//! Spike S2's test build: one Tauri 2 window with a WebView2 (and a second one in the main run), never shown on the
//! owner's screen. A thread of its own sends keys and clicks to the web views (Windows messages posted to the web
//! view's own windows, and the DevTools protocol's input events), reads what the pages and the program's windows
//! got, writes a report and quits.
//!
//! Started by tests\probe.rs on a desktop of its own (Windows' CreateDesktop: nothing there reaches the owner's
//! screen, keyboard or mouse). Settings by environment variables:
//! - S2_REPORT: the report's file (JSON); S2_WORK: a folder for the web view's data (never the owner's AppData);
//! - S2_CASE: which measurements: "main" (all), "browser_keys_off" (F1 and F5 with Tauri's
//!   browser_accelerator_keys(false)), any other name: the media features as the page starts (tests\probe.rs);
//! - S2_BROWSER_ARGS: more options for the web view's browser (Chromium switches), for the media cases;
//! - S2_PICTURES (any value): pictures of the focus ring in S2_WORK, for a person to look at.
// (no console window either: a console program would open one, maybe on the owner's desktop)
#![windows_subsystem = "windows"]

mod cdp;
mod hooks;
mod probes;
mod win;

use std::path::PathBuf;
use std::time::Instant;

use serde_json::{Value, json};
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};

/// The web view's browser options: Tauri's own (wry 0.58.2 webview2\mod.rs: kept when a program gives its own), and
/// no graphics card (software drawing): with it, the graphics driver kept shaders of the test build in
/// %LOCALAPPDATA%\AMD\DxCache (seen 2026-12-19), outside the run's folder.
const BROWSER_ARGS: &str = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --disable-gpu";

pub struct Config {
    pub report: PathBuf,
    pub work: PathBuf,
    pub case: String,
    pub browser_args: Option<String>,
    pub started: Instant,
}

/// The program, for the window procedure that tells the pages of a press on the title bar (hooks.rs).
pub static APP: std::sync::OnceLock<AppHandle> = std::sync::OnceLock::new();

/// What the page sends back through Tauri's own channel: the name as Rust received it.
#[tauri::command]
fn echo(text: String) -> Value {
    json!({"text": text, "chars": text.chars().count(), "utf16": text.encode_utf16().count()})
}

fn main() {
    let started = Instant::now();
    let var = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
    let (Some(report), Some(work)) = (var("S2_REPORT"), var("S2_WORK")) else {
        // (run by hand: nothing to do, and no window to show)
        return;
    };
    let cfg = Config {
        report: report.into(),
        work: work.into(),
        case: var("S2_CASE").unwrap_or_else(|| "main".into()),
        browser_args: var("S2_BROWSER_ARGS"),
        started,
    };
    let webview_data = cfg.work.join("webview");
    let browser_args = cfg.browser_args.clone();
    let case = cfg.case.clone();
    let cfg = std::sync::Mutex::new(Some(cfg));
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![echo])
        .setup(move |app| {
            let mut builder = WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
                .title("S2 spike")
                .inner_size(900.0, 640.0)
                .decorations(false)
                .visible(false)
                .focused(false)
                .skip_taskbar(true)
                // (set here, Tauri would make %LOCALAPPDATA%\<identifier> for it otherwise: tauri 2.13.1
                // manager\webview.rs)
                .data_directory(webview_data.clone());
            let args = match &browser_args {
                Some(more) => format!("{BROWSER_ARGS} {more}"),
                None => BROWSER_ARGS.to_string(),
            };
            builder = builder.additional_browser_args(&args);
            if case == "browser_keys_off" {
                builder = builder.browser_accelerator_keys(false);
            }
            builder.build()?;
            if case == "main" {
                // a second window of the program (as Find over the main window), for what one window does to the
                // other; the same data folder and browser options, so the two share one WebView2 environment
                WebviewWindowBuilder::new(app, "other", WebviewUrl::App("index.html".into()))
                    .title("S2 other")
                    .inner_size(420.0, 300.0)
                    .decorations(false)
                    .visible(false)
                    .focused(false)
                    .skip_taskbar(true)
                    .data_directory(webview_data.clone())
                    .additional_browser_args(&args)
                    .build()?;
            }
            let handle = app.handle().clone();
            let _ = APP.set(handle.clone());
            let cfg = cfg.lock().unwrap().take().expect("one setup");
            std::thread::spawn(move || drive(handle, cfg));
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("the test build");
}

fn drive(app: AppHandle, cfg: Config) {
    let report =
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| probes::run(&app, &cfg))).unwrap_or_else(|e| {
            let what = e.downcast_ref::<String>().cloned().or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string()));
            json!({"failed": what.unwrap_or_else(|| "a panic".into())})
        });
    let mut report = report;
    report["total_ms"] = json!(cfg.started.elapsed().as_millis() as u64);
    report["run_id"] = json!(std::env::var("S2_RUN_ID").unwrap_or_default());
    let tmp = cfg.report.with_extension("tmp");
    if std::fs::write(&tmp, serde_json::to_string_pretty(&report).unwrap_or_default()).is_ok() {
        let _ = std::fs::rename(&tmp, &cfg.report);
    }
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.close();
    }
    app.exit(0);
}
