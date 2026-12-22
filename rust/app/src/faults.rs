//! The pages' faults in the app's log (web\src\lib\api\faults.ts): a page tells each as the event page-fault, since
//! nobody sees a page's console in the installed app. 1.7.17's page and app were one program, whose errors all went to
//! the log.

use base::log;
use serde::Deserialize;
use tauri::{AppHandle, Listener};

/// From a page to here, with a PageFault.
const PAGE_FAULT: &str = "page-fault";
/// The most of one fault the log takes (characters): a stack is a few thousand at most.
const LONGEST: usize = 10_000;

#[derive(Deserialize)]
struct PageFault {
    window: String,
    what: String,
    error: String,
}

/// Each fault a page tells goes to the log, from now on.
pub fn to_the_log(app: &AppHandle) {
    app.listen_any(PAGE_FAULT, |e| log::say(&words(e.payload())));
}

/// The log's lines of one fault: the window, what went wrong, then the error with its stack. A payload that isn't one
/// is logged as it came.
fn words(payload: &str) -> String {
    let text = match serde_json::from_str::<PageFault>(payload) {
        Ok(f) => format!("A fault in the page of the window {}: {}\n{}", f.window, f.what, f.error),
        Err(_) => format!("A fault in a page: {payload}"),
    };
    match text.char_indices().nth(LONGEST) {
        Some((end, _)) => format!("{}...", &text[..end]),
        None => text,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_s_fault_is_in_the_log_with_its_window_and_its_stack() {
        let mut c = testkit::checks();
        let told = serde_json::json!({
            "window": "main",
            "what": "Couldn't open Make an EQ",
            "error": "Error: a part is missing\n    at load (http://tauri.localhost/assets/eq.js:1:20)",
        });
        let said = words(&told.to_string());
        c.check(
            "faults: a page's fault is in the log with its window, what went wrong, and the error with its stack",
            said == "A fault in the page of the window main: Couldn't open Make an EQ\nError: a part is missing\n    \
                     at load (http://tauri.localhost/assets/eq.js:1:20)",
            &said,
        );
        let long =
            words(&serde_json::json!({"window": "main", "what": "x", "error": "\u{e9}".repeat(50_000)}).to_string());
        let odd = words("[1]");
        c.check(
            "faults: a very long one is cut, and one that isn't as the page writes it is logged as it came",
            long.chars().count() == LONGEST + 3 && odd == "A fault in a page: [1]",
            &(long.chars().count(), odd),
        );
    }
}
