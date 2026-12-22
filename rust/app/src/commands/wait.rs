//! The page's commands of this part (plan 2.8): thin wrappers over studio's functions of the same name on the app's
//! one Studio, and the wait's windows. wait_start opens the wait window over the one that asks; however either goes
//! (Cancel, Esc, the title bar's X, the asking window closed), the wait stops. A picture closes both, and the tracer
//! opens with it (studio's tracer_wait.rs says when).

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, Once};
use std::time::{Duration, Instant};

use ::windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};
use base::pyjson::Value;
use studio::contract::{CmdError, NoArgs};
use studio::eq::Studio;
use studio::tracer_wait::{self, Opens};
use studio::wait::{self, WaitArgs, WaitStart};
use tauri::{AppHandle, Listener, Manager, PhysicalSize, WebviewWindow, WindowEvent};

use super::{guarded, internal};
use crate::rules::{self, Rect};
use crate::win::{self, hwnd, raw};
use crate::windows::{self, Phase, on_main, shell};

/// The wait window's page tells the height its words need, in its own pixels (screens\wait\Window.svelte).
const HEIGHT_EVENT: &str = "wait-height";
/// How long a window's close may take before the tracer opens anyway.
const CLOSE_LIMIT: Duration = Duration::from_secs(2);
/// A picture came: one of its windows was found open and is asked to close next. Its page may close it now by itself.
const CLOSES: &str = "a window closes for the picture";
/// The moments of this part that the test build can hold (`Shell::moment`).
pub const MOMENTS: [&str; 1] = [CLOSES];

/// One start at a time, so the count below is of the wait that runs.
static STARTS: Mutex<()> = Mutex::new(());
/// The number of the last wait started: a window of an earlier one that goes late stops nothing.
static WAIT: AtomicU64 = AtomicU64::new(0);

fn studio_of(app: &AppHandle, name: &str) -> Result<Arc<Studio>, CmdError> {
    app.try_state::<Arc<Studio>>().map(|s| s.inner().clone()).ok_or_else(|| CmdError::not_built(name))
}

/// `body` on the app's Studio, off the window's thread.
async fn on_studio<T: Send + 'static>(
    app: AppHandle,
    name: &'static str,
    body: impl FnOnce(&Arc<Studio>) -> Result<T, CmdError> + Send + 'static,
) -> Result<T, CmdError> {
    let studio = studio_of(&app, name)?;
    tauri::async_runtime::spawn_blocking(move || guarded(name, || body(&studio)))
        .await
        .map_err(|e| internal(format!("{name}: {e}")))?
}

#[tauri::command]
pub async fn wait_start(app: AppHandle, window: WebviewWindow, mut args: WaitArgs) -> Result<WaitStart, CmdError> {
    let from = args.from.as_ref().and_then(Value::as_str).unwrap_or(window.label()).to_owned();
    args.from = Some(Value::from(from.clone()));
    // (before any wait window's page can tell its height)
    listen_for_height(&app);
    on_studio(app.clone(), "wait_start", move |s| {
        let _one = STARTS.lock().unwrap_or_else(|e| e.into_inner());
        tracer_wait::wire(s, Arc::new(ToTracer(app.clone())));
        if !wait::waiting(s) {
            WAIT.fetch_add(1, Ordering::SeqCst);
        }
        let answer = wait::wait_start(s, args)?;
        match &answer {
            WaitStart::Already => windows::front(&app, "wait"),
            WaitStart::Started { window } => {
                let words = serde_json::to_value(window).map_err(|e| internal(e.to_string()))?;
                if let Err(e) = windows::open(&app, "wait", &from, words) {
                    wait::wait_cancel(s);
                    return Err(internal(e));
                }
                stops_with(&app, "wait");
                if from != "main" {
                    stops_with(&app, &from);
                }
                // (a picture that came while the window was made: nothing would close it)
                if !wait::waiting(s) {
                    close(&app, "wait");
                }
            }
            WaitStart::Line { .. } | WaitStart::Bubble { .. } => {}
        }
        Ok(answer)
    })
    .await
}

#[tauri::command]
pub async fn wait_paste(app: AppHandle, args: NoArgs) -> Result<(), CmdError> {
    let NoArgs {} = args;
    on_studio(app, "wait_paste", |s| wait::wait_paste(s)).await
}

#[tauri::command]
pub async fn wait_cancel(app: AppHandle, args: NoArgs) -> Result<(), CmdError> {
    let NoArgs {} = args;
    on_studio(app, "wait_cancel", |s| {
        wait::wait_cancel(s);
        Ok(())
    })
    .await
}

/// The wait that runs now stops when this window goes, and its own window closes: with the asking window gone, it would
/// stay over the main window and wait for nothing.
fn stops_with(app: &AppHandle, label: &str) {
    let Some(w) = app.get_webview_window(label) else { return };
    let (app, mine) = (app.clone(), WAIT.load(Ordering::SeqCst));
    w.on_window_event(move |event| {
        if !matches!(event, WindowEvent::Destroyed) {
            return;
        }
        let app = app.clone();
        // (off the windows' thread: the stop waits for a read of the clipboard under way)
        std::thread::spawn(move || {
            let _one = STARTS.lock().unwrap_or_else(|e| e.into_inner());
            if WAIT.load(Ordering::SeqCst) == mine
                && let Ok(studio) = studio_of(&app, "wait_cancel")
            {
                wait::wait_cancel(&studio);
                close(&app, "wait");
            }
        });
    });
}

fn close(app: &AppHandle, label: &str) {
    if let Some(w) = app.get_webview_window(label) {
        let _ = w.close();
    }
}

/// Closes a window and waits until the shell has forgotten it, so the next window isn't one that waits under it. Its
/// page closes it too (the `wait` event), so it can go at any moment here, also before this thread could listen for its
/// Destroyed event: the shell's record says whether it is gone.
fn close_whole(app: &AppHandle, label: &str) {
    // (when it was made: a window of that name made later is another one)
    let there = || shell(app).st().open.get(label).map(|o| (o.created_ms, o.phase));
    if let Some((made, _)) = there() {
        let window = app.get_webview_window(label);
        shell(app).moment(CLOSES);
        if there().is_some_and(|(at, phase)| at == made && phase != Phase::Closing)
            && let Some(w) = window
        {
            let _ = w.close();
        }
        let end = Instant::now() + CLOSE_LIMIT;
        while there().is_some_and(|(at, _)| at == made) {
            if Instant::now() >= end {
                shell(app).note(serde_json::json!({"event": "not gone for the picture", "window": label}));
                return;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }
    // (the shell's own step of the same event ends before the next one on that thread)
    on_main(app, || ());
}

/// The program (its process id) whose window is the one in use, 0 for none. (GetActiveWindow wouldn't say: a window
/// this app opened behind the browser is active for its own thread.)
fn in_use() -> u32 {
    let mut of = 0;
    // SAFETY: plain calls; Windows checks the handle itself.
    unsafe { GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut of)) };
    of
}

/// What a picture does before the tracer opens, for a wait asked from the window `from` while the program `used` is
/// in use and this app is the program `me`: the windows that close, in order, and whether a message says where the
/// picture is (the person is in another program).
fn arrives(from: &str, used: u32, me: u32) -> (Vec<&str>, bool) {
    (if from == "main" { vec!["wait"] } else { vec!["wait", from] }, used != me)
}

struct ToTracer(AppHandle);

impl Opens for ToTracer {
    fn tracer(&self, from: &str, notice: Box<dyn FnOnce() + Send>) {
        let (app, from) = (self.0.clone(), from.to_owned());
        // (off the clipboard's thread, which told the wait of the picture)
        std::thread::spawn(move || {
            let (closing, says) = arrives(&from, in_use(), std::process::id());
            for label in closing {
                close_whole(&app, label);
            }
            if let Err(e) = windows::open(&app, "tracer", "main", serde_json::json!({})) {
                base::log::say(&format!("The tracer didn't open for the website's picture: {e}"));
                return;
            }
            if says {
                // (the taskbar has its button once it shows)
                until_shown(&app, "tracer");
                notice();
            }
        });
    }
}

fn until_shown(app: &AppHandle, label: &str) {
    let end = Instant::now() + shell(app).ready_limit + Duration::from_secs(1);
    while Instant::now() < end && !shell(app).st().open.get(label).is_some_and(|o| o.shown_ms.is_some()) {
        std::thread::sleep(Duration::from_millis(20));
    }
}

// ---------------------------------------------------------------- the wait window's height

fn listen_for_height(app: &AppHandle) {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let at = app.clone();
        app.listen_any(HEIGHT_EVENT, move |event| {
            if let Ok(height) = event.payload().parse::<f64>() {
                fit_height(&at, height);
            }
        });
    });
}

/// When the wait window whose height was set last was made (the shell's clock): its next height isn't its first.
static FITTED: Mutex<Option<f64>> = Mutex::new(None);

/// The wait window as high as its words need at its width, never higher than its screen (picture_wait.fit_height):
/// centred over its owner at its first height; later it grows downward, and moves up when its bottom would be off the
/// screen. One step on the window thread, so the first height is in before the page's "ready" shows the window; on a
/// busy PC it can come after that, and the window is centred all the same.
fn fit_height(app: &AppHandle, height: f64) {
    let handle = app.clone();
    on_main(app, move || {
        let Some(w) = handle.get_webview_window("wait") else { return };
        let (Ok(scale), Ok(Some(monitor))) = (w.scale_factor(), w.current_monitor()) else { return };
        let room = monitor.work_area();
        let mut area =
            Rect { x: room.position.x, y: room.position.y, w: room.size.width as i32, h: room.size.height as i32 };
        let (stand_in, made) = {
            let s = shell(&handle);
            let s = s.st();
            (s.stand_in, s.open.get("wait").and_then(|o| o.created_ms))
        };
        if let Some((w, h)) = stand_in {
            (area.w, area.h) = ((w * scale).round() as i32, (h * scale).round() as i32);
        }
        let first = {
            let mut fitted = FITTED.lock().unwrap_or_else(|e| e.into_inner());
            std::mem::replace(&mut *fitted, made) != made
        };
        let Ok(h) = w.hwnd().map(raw) else { return };
        let (frame, whole, (wide, high)) = (win::frame(hwnd(h)), win::window_rect(hwnd(h)), win::client_size(hwnd(h)));
        let want = inner_height(height * scale, frame.h - high, area.h);
        let _ = w.set_size(PhysicalSize::new(wide.max(0) as u32, want.max(0) as u32));
        let size = (frame.w, frame.h - high + want);
        let (x, y) = match win::owner(hwnd(h)).filter(|_| first || !win::shown(hwnd(h))) {
            Some(o) => rules::place(win::frame(o), size, area),
            None => (frame.x, lifted(frame.y, size.1, area)),
        };
        win::move_to(hwnd(h), x - (frame.x - whole.x), y - (frame.y - whole.y));
    });
}

/// The height inside a window for words of `need` physical pixels, with a title bar of `bar`, on a screen with `room`.
fn inner_height(need: f64, bar: i32, room: i32) -> i32 {
    (need.ceil() as i32).min(room - bar)
}

/// A window's top so that its bottom is on the screen, its title bar first.
fn lifted(top: i32, high: i32, area: Rect) -> i32 {
    top.min(area.y + area.h - high).max(area.y.min(top))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_closes_the_wait_and_says_where_it_is_only_to_a_person_in_another_program() {
        let mut c = testkit::checks();
        let (me, browser) = (7, 8);
        // (0: no window is in use)
        let got = [arrives("main", browser, me), arrives("find", browser, me), arrives("find", me, me)];
        let nothing_in_use = arrives("main", 0, me);
        c.check(
            "website flow: a picture closes the wait and then the window that asked for it, never the main window",
            got.iter().map(|g| &g.0).eq([&vec!["wait"], &vec!["wait", "find"], &vec!["wait", "find"]]),
            &got,
        );
        c.check(
            "website flow: the message that the picture is in the tracer comes while another program (or none) is in \
             use, not while AutoEQ Studio is",
            got.iter().map(|g| g.1).eq([true, true, false]) && nothing_in_use.1,
            &(got, nothing_in_use),
        );
        c.done();
    }

    #[test]
    fn the_wait_window_stays_on_its_screen() {
        let mut c = testkit::checks();
        let area = Rect { x: 0, y: 0, w: 1920, h: 1140 };
        let got = [inner_height(610.4, 45, 1140), inner_height(3000.0, 45, 1140)];
        c.check(
            "website flow: on a screen with too little room, the wait window is not higher than the room (with its title \
             bar), else as high as its words need",
            got == [611, 1095],
            &got,
        );
        let tops = [lifted(300, 600, area), lifted(700, 600, area), lifted(10, 1140, area), lifted(-1080, 400, area)];
        c.check(
            "website flow: the wait window low on its screen moves up when it grows: all of it is in the room; else it \
             stays where it is",
            tops == [300, 540, 0, -1080],
            &tops,
        );
        c.done();
    }
}
