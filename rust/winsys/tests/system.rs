//! The shell's small calls to Windows (ui\winsys.py, ui\tour.py, start.py and the taskbar flash): idle time, the
//! memory given back, the animation effects, the kind of a failed start's box, and the taskbar flash, live on a
//! Windows desktop of the check's own (tests\desk) where a window listens as Windows' taskbar does.
//!
//! The failed start's box itself is never shown here: an error box plays Windows' "Critical Stop" sound wherever it
//! shows (from memory), and no check plays a sound. Its kind is checked here, and its refusal with a stand-in for
//! Windows' box; its title, words and the variable that holds it back are the program's (rust\app's start.rs and its
//! checks).

mod desk;

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use desk::*;
use testkit::checks;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, FLASHW_TRAY, RegisterClassExW, SW_SHOWNOACTIVATE, ShowWindow,
    WNDCLASSEXW, WS_OVERLAPPEDWINDOW,
};
use windows::core::{PCWSTR, w};
use winsys::system::{self, FAILED_START_STYLE};

#[test]
fn idle_ms_loads_kernel32_once() {
    let mut c = checks();
    let t = Instant::now();
    let got: Vec<u32> = (0..20).map(|_| system::idle_ms()).collect();
    let took = t.elapsed();
    let since_start = unsafe { GetTickCount64() };
    c.check(
        "winsys: idle_ms makes no new kernel32 object on each call (a timer calls it), and says a time in ms",
        got.iter().all(|&ms| u64::from(ms) <= since_start) && took < limit(0.05),
        &(&got[..3], took),
    );
}

#[test]
fn the_memory_given_back_to_windows() {
    let mut c = checks();
    // (20 MB used, so the working set has it; then given back while it is still held)
    let mut held = vec![0u8; 20 << 20];
    for page in held.chunks_mut(4096) {
        page[0] = 1;
    }
    let before = system::working_set().unwrap_or(0);
    let trimmed = system::trim_memory();
    let after = system::working_set().unwrap_or(usize::MAX);
    let kept = held.iter().step_by(4096).all(|&b| b == 1);
    c.check(
        "winsys: the app's memory is given back to Windows (K32EmptyWorkingSet): the working set falls, and what is \
         used again comes back unchanged",
        trimmed && after + (15 << 20) < before && kept,
        &(before >> 20, after >> 20, trimmed),
    );
}

#[test]
fn animation_effects_as_windows_says_unless_the_tests_say() {
    let mut c = checks();
    let windows = system::windows_animations();
    c.check(
        "winsys: Windows' animation effects: AUTOEQSTUDIO_ANIMATIONS \"1\" is on and \"0\" off whatever Windows says; \
         any other value or none takes Windows' own (SPI_GETCLIENTAREAANIMATION), on when Windows can't say",
        system::animations_on_with(Some("1"))
            && !system::animations_on_with(Some("0"))
            && system::animations_on_with(None) == windows.unwrap_or(true)
            && system::animations_on_with(Some("yes")) == windows.unwrap_or(true),
        &windows,
    );
}

#[test]
fn the_box_of_a_failed_start() {
    const REFUSED: &str = "start: while the tests' guard is on, a failed start's box is refused before Windows is \
                           asked on every desktop, a desktop of the check's own too (an error box plays Windows' sound \
                           wherever it shows), and recorded so the test that tried fails";
    let mut c = checks();
    c.check(
        "start: a failed start's box is Windows' message box with its error icon and an OK button (start.py's \
         0x10); its title and words are the program's",
        FAILED_START_STYLE.0 == 0x10,
        &FAILED_START_STYLE.0,
    );
    // (a stand-in for Windows' box: one that got through is counted, never shown or heard)
    let shown = Arc::new(AtomicUsize::new(0));
    let count = |shown: &Arc<AtomicUsize>| {
        let shown = shown.clone();
        move |_: &str, _: &str| {
            shown.fetch_add(1, Ordering::SeqCst);
        }
    };
    let here = system::failed_start_box_with("a test's title", "a test's words", count(&shown)).is_err();
    let here_kept = base::guard::take_blocked(std::thread::current().name().unwrap_or_default()).len();
    let stand_in = count(&shown);
    let there = match Desktop::new("box") {
        Ok(d) => d.on_it(move || {
            let refused = system::failed_start_box_with("a test's title", "a test's words", stand_in).is_err();
            let kept = base::guard::take_blocked_if(|b| {
                b.test == base::guard::NO_TEST && b.what.starts_with("the box of a failed start")
            });
            (refused, kept.len())
        }),
        Err(why) => return c.skipped(&why, &[REFUSED]),
    };
    let shown = shown.load(Ordering::SeqCst);
    c.check(REFUSED, here && here_kept == 1 && there == Ok((true, 1)) && shown == 0, &(here, here_kept, there, shown));
}

/// The lines (from 1) that write the app's shown name as code, not in a comment.
fn name_in_code(text: &str) -> Vec<usize> {
    text.lines()
        .enumerate()
        .filter(|(_, line)| line.split("//").next().unwrap_or_default().contains("AutoEQ Studio"))
        .map(|(n, _)| n + 1)
        .collect()
}

#[test]
fn the_app_s_name_comes_from_the_program() {
    let mut c = checks();
    // (a comment, a menu item, a comment after code, a title: the 2nd and the 4th write it)
    let planted = "/// \"Open AutoEQ Studio\": the window.\nlet a = Item::command(\"Open AutoEQ Studio\", Open);\n\
                   let b = format!(\"{name} couldn't start\"); // \"AutoEQ Studio couldn't start\"\n\
                   pub const TITLE: &str = \"AutoEQ Studio\";";
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files: Vec<_> = ["clipboard.rs", "ocr.rs", "system.rs"].map(|f| src.join(f)).to_vec();
    files.extend(std::fs::read_dir(src.join("tray")).into_iter().flatten().flatten().map(|e| e.path()));
    let read: Vec<_> = files.iter().map(|f| (f, std::fs::read_to_string(f).ok())).collect();
    let found: Vec<String> = read
        .iter()
        .flat_map(|(f, t)| {
            name_in_code(t.as_deref().unwrap_or_default()).into_iter().map(move |n| format!("{}:{n}", f.display()))
        })
        .collect();
    c.check(
        "winsys: the app's shown name is the program's (names.rs, one place for a new name): the tray, its menu, the \
         clipboard, the text reader and the failed start's box never write it themselves",
        name_in_code(planted) == [2, 4]
            && found.is_empty()
            && read.len() == 11
            && read.iter().all(|(_, t)| t.is_some()),
        &(name_in_code(planted), found, read.len()),
    );
}

const FLASH: &str = "winsys: a window's taskbar button flashes as Qt's QApplication.alert made it (the button only, 10 \
                     times at the caret's blink time, 250 ms when Windows gives none), asked of Windows for a window on \
                     a desktop of the check's own; on your desktop it is refused while the tests' guard is on";

extern "system" fn plain(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

/// On the check's desktop: a window shown there (never on yours) and its button flashed; whether winsys asked Windows.
fn flash_there() -> Result<bool, String> {
    unsafe {
        let instance = GetModuleHandleW(PCWSTR::null()).map(|m| m.into()).unwrap_or_default();
        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(plain),
            hInstance: instance,
            lpszClassName: w!("AutoEQStudioCheckWindow"),
            ..Default::default()
        };
        RegisterClassExW(&wc);
        let window = CreateWindowExW(
            Default::default(),
            w!("AutoEQStudioCheckWindow"),
            w!("the tracer's stand-in"),
            WS_OVERLAPPEDWINDOW,
            0,
            0,
            200,
            100,
            None,
            None,
            Some(instance),
            None,
        )
        .map_err(|e| e.message())?;
        let _ = ShowWindow(window, SW_SHOWNOACTIVATE);
        let flashed = system::flash(window.0 as isize);
        let _ = DestroyWindow(window);
        flashed.map(|()| true).map_err(|e| e.to_string())
    }
}

#[test]
fn the_taskbar_flash() {
    let mut c = checks();
    let info = system::flash_info(0x1234, 530);
    let quick = system::flash_info(0x1234, 0);
    let qt_like = info.dwFlags == FLASHW_TRAY
        && info.uCount == 10
        && info.dwTimeout == 530
        && quick.dwTimeout == 250
        && info.hwnd.0 as isize == 0x1234;
    // (an invalid window counts as one on your desktop: refused before Windows is asked)
    let refused = system::flash(0).is_err();
    let blocked = base::guard::take_blocked(std::thread::current().name().unwrap_or_default());
    let there = match Desktop::new("flash") {
        Ok(d) => d.on_it(flash_there),
        Err(why) => return c.skipped(&why, &[FLASH]),
    };
    c.check(FLASH, qt_like && refused && blocked.len() == 1 && there == Ok(Ok(true)), &(there, blocked.len()));
}
