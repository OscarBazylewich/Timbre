//! The main window's life (T4, SH-WN-05, SH-WN-06, SH-PL-01, SH-PL-06; spikes\S7-tray's rules for G5): the app runs
//! with no window (the tray's, `--tray`), so while only the tray runs no web view exists and nothing of Make an EQ is
//! loaded (BE-OPEN-08). Closing the main window hides it (its page is told first, `window-hiding`, to keep its
//! snapshot: session_save); a while later (30 s) the window and its web view are destroyed, WebView2's processes end
//! and the app's memory is given back to Windows; showing it again within that time keeps them. Shown again after,
//! it is made again, hidden until its page is ready.

use std::time::Duration;

use serde_json::json;
use tauri::{AppHandle, Emitter, Manager};

use crate::windows::{self, Phase};
use crate::{events, win, winsys};

/// How often the destroy is tried again while the main window owns a window that is still open (Adjust the target):
/// Windows would destroy that window with it.
const AGAIN: Duration = Duration::from_secs(5);

/// The main window, shown and in front: made (hidden until its page is ready) when it isn't there, shown again when
/// hidden (the tray's Open, a second start's "show", `nav`). A hide's later step is cancelled.
pub fn show_main(app: &AppHandle) -> Result<studio::windows::Opened, String> {
    windows::shell(app).st().main_hides += 1;
    windows::open(app, "main", "main", json!({}))
}

/// The main window closes to the tray (its ✕, Alt+F4): it hides; its page is told, then its web view goes after the
/// shell's hidden_life unless it shows again meanwhile.
pub fn hide_main(app: &AppHandle) {
    let shell = windows::shell(app);
    let hide = {
        let mut s = shell.st();
        s.main_hides += 1;
        s.main_hides
    };
    let _ = app.emit_to("main", events::WINDOW_HIDING, ());
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.hide();
    }
    windows::settle(app);
    shell.note(json!({"event": "main hidden"}));
    later(app.clone(), hide, shell.hidden_life);
}

/// The hidden main window's web view goes, if this hide is still the last and the window still hidden.
fn later(app: AppHandle, hide: u64, after: Duration) {
    std::thread::spawn(move || {
        std::thread::sleep(after);
        let shell = windows::shell(&app);
        if shell.st().main_hides != hide {
            return;
        }
        let Some(main) = app.get_webview_window("main") else { return };
        let Ok(h) = main.hwnd().map(win::raw) else { return };
        if win::shown(win::hwnd(h)) {
            return;
        }
        // (a window the main window owns is still open: Windows would take it down with it)
        let owns = windows::ours(&app).into_iter().any(|o| win::owner(win::hwnd(o)).map(win::raw) == Some(h));
        if owns {
            later(app.clone(), hide, AGAIN);
            return;
        }
        if let Some(o) = shell.st().open.get_mut("main") {
            o.phase = Phase::Closing;
        }
        shell.note(json!({"event": "main web view goes"}));
        let _ = main.destroy();
        winsys::trim_memory();
    });
}
