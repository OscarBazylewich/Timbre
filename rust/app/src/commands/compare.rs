//! Other measurements of this model (plan 2.6), each a thin wrapper over studio's function of the same name
//! (rust\studio\src\compare.rs), and what its close ends. And how wide All results opens: as its grid needs.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Once};

use serde_json::json;
use studio::contract::{CmdError, Stub};
use studio::windows::Message;
use tauri::{AppHandle, Listener, Manager, PhysicalSize, WebviewWindow, WindowEvent};

use super::{apart, studio};
use crate::rules::{self, Rect};
use crate::win::{self, hwnd, raw};
use crate::{running, windows};

/// All results' page tells the width its whole grid needs, in its own pixels, once as it opens and only when it is
/// wider than the window (screens\results\Window.svelte).
const GRID_EVENT: &str = "results-width";
/// The most of its screen's width that All results opens over (all_results.py, _widen_for_grid).
const MOST_OF_SCREEN: f64 = 0.9;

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

// ---------------------------------------------------------------- how wide All results opens

/// Before All results' page can tell its grid's width.
pub fn hears_grid(app: &AppHandle) {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let at = app.clone();
        app.listen_any(GRID_EVENT, move |event| {
            if let Ok(need) = event.payload().parse::<f64>() {
                widen(&at, need);
            }
        });
    });
}

/// All results as wide as its grid needs when its screen has room, in the middle of its owner again. Its height and
/// its smallest size stay. One step on the window thread, so it is in before the page's "ready" shows the window.
fn widen(app: &AppHandle, need: f64) {
    let handle = app.clone();
    windows::on_main(app, move || {
        let Some(w) = handle.get_webview_window("results") else { return };
        let (Ok(scale), Ok(Some(monitor)), Ok(h)) = (w.scale_factor(), w.current_monitor(), w.hwnd().map(raw)) else {
            return;
        };
        let room = monitor.work_area();
        let mut area =
            Rect { x: room.position.x, y: room.position.y, w: room.size.width as i32, h: room.size.height as i32 };
        if let Some((w, h)) = windows::shell(&handle).st().stand_in {
            (area.w, area.h) = ((w * scale).round() as i32, (h * scale).round() as i32);
        }
        let (frame, whole, (wide, high)) = (win::frame(hwnd(h)), win::window_rect(hwnd(h)), win::client_size(hwnd(h)));
        let want = wider(wide, need * scale, area.w);
        if want == wide {
            return;
        }
        let _ = w.set_size(PhysicalSize::new(want.max(0) as u32, high.max(0) as u32));
        let over = win::owner(hwnd(h)).map_or(frame, win::frame);
        let (x, y) = rules::place(over, (frame.w - wide + want, frame.h), area);
        win::move_to(hwnd(h), x - (frame.x - whole.x), y - (frame.y - whole.y));
    });
}

/// The width inside a window that is `now` wide, for a grid that needs `need`, on a screen `room` wide (physical
/// pixels): never narrower than it is.
fn wider(now: i32, need: f64, room: i32) -> i32 {
    now.max(need.ceil().min(f64::from(room) * MOST_OF_SCREEN) as i32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_results_opens_as_wide_as_its_grid_needs() {
        let mut c = testkit::checks();
        // (1097 px: a laptop's screen at 175 %)
        let got = [
            wider(940, 1137.2, 1920),
            wider(940, 800.0, 1920),
            wider(940, 3000.0, 1920),
            wider(940, 1137.2, 1097),
            wider(940, 1137.2, 1000),
        ];
        c.check(
            "all results: opens as wide as its whole grid needs, at most 90 % of the screen's width, never narrower \
             than before",
            got == [1138, 940, 1728, 987, 940],
            &got,
        );
        c.done();
    }
}
