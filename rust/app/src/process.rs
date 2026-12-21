//! What the start sets for this process itself, before any window: how its windows are scaled, and the variables
//! WebView2 would read over the app's own options.

use windows::Win32::System::Environment::{FreeEnvironmentStringsW, GetEnvironmentStringsW};
use windows::Win32::UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext};

/// Every window of the process drawn at its monitor's own scale, set before any window is made: a window made
/// before it draws at 96 DPI and Windows stretches it (S7, finding 13).
pub fn dpi_aware() {
    let _ = unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
}

/// The names of the process's environment variables (Windows' own block: only their names are kept).
fn variable_names() -> Vec<String> {
    let block = unsafe { GetEnvironmentStringsW() };
    if block.is_null() {
        return Vec::new();
    }
    let mut names = Vec::new();
    let mut at = block.0;
    loop {
        let mut len = 0;
        while unsafe { *at.add(len) } != 0 {
            len += 1;
        }
        if len == 0 {
            break;
        }
        let entry = String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(at, len) });
        // (Windows keeps a few entries whose name starts with "=", one per drive: "=C:=C:\…")
        if let Some(name) = entry.get(1..).and_then(|rest| rest.find('=')).map(|i| &entry[..i + 1]) {
            names.push(name.to_owned());
        }
        at = unsafe { at.add(len + 1) };
    }
    let _ = unsafe { FreeEnvironmentStringsW(block) };
    names
}

/// The variables WebView2 reads over the app's own options (WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS, the browser's
/// folder, the data folder…: S1 measured that they add to the app's own options), out of the app's environment
/// before any web view is made, so an inherited one can't open a debugging port or swap the browser in the owner's
/// app (plan 1.4, SH-ST-14's successor). Returns their names.
pub fn drop_webview2_variables() -> Vec<String> {
    let taken = webview2_names(&variable_names());
    for name in &taken {
        // SAFETY: called at the start, before any other thread of the program reads the environment.
        unsafe { std::env::remove_var(name) };
    }
    taken
}

/// Which of these variable names WebView2 reads: WEBVIEW2_ in any case (Windows' variables ignore case).
pub fn webview2_names(names: &[String]) -> Vec<String> {
    names.iter().filter(|n| n.to_ascii_uppercase().starts_with("WEBVIEW2_")).cloned().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_webview2_variable_and_no_other_is_taken_out() {
        let mut c = testkit::checks();
        let names: Vec<String> = [
            "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS",
            "webview2_user_data_folder",
            "WebView2_Browser_Executable_Folder",
            "WEBVIEW2_RELEASE_CHANNEL_PREFERENCE",
            "PATH",
            "MY_WEBVIEW2_NOTE",
            "WEBVIEW2",
        ]
        .map(String::from)
        .to_vec();
        let taken = webview2_names(&names);
        c.check(
            "start: every WEBVIEW2_* variable, in any case, is taken out of the released app's environment, and no \
             other",
            taken == names[..4],
            &taken,
        );
        let here = variable_names();
        c.check(
            "start: the process's variable names are read from Windows' own block (the drives' \"=C:\" entries kept \
             whole)",
            here.iter().any(|n| n.eq_ignore_ascii_case("PATH"))
                && here.iter().all(|n| !n.is_empty() && !n.contains('=') || n.starts_with('=')),
            &here.len(),
        );
    }
}
