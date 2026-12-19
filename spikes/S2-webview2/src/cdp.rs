//! Calls of the web view's DevTools protocol from inside the program (WebView2's CallDevToolsProtocolMethod): no
//! debugging port, nothing over the network. The input these send is "synthetic": made inside the browser, never a
//! Windows message.

use std::sync::mpsc;
use std::time::Duration;

use serde_json::{Value, json};
use tauri::{AppHandle, Manager};
use webview2_com::CallDevToolsProtocolMethodCompletedHandler;
use windows::core::HSTRING;

/// One method of the protocol in the main window, answered as JSON.
pub fn call(app: &AppHandle, method: &str, params: Value) -> Result<Value, String> {
    call_within(app, method, params, Duration::from_secs(20))
}

/// The same, giving up after `limit`.
pub fn call_within(app: &AppHandle, method: &str, params: Value, limit: Duration) -> Result<Value, String> {
    call_in(app, "main", method, params, limit)
}

/// One method of the protocol in the window `label`. The web view's objects live on the window's thread, so the
/// call goes there and the answer comes back over a channel.
pub fn call_in(app: &AppHandle, label: &str, method: &str, params: Value, limit: Duration) -> Result<Value, String> {
    let window = app.get_webview_window(label).ok_or(format!("no window {label}"))?;
    let (tx, rx) = mpsc::channel::<Result<String, String>>();
    let (name, args) = (method.to_string(), params.to_string());
    window
        .with_webview(move |view| {
            let sent = tx.clone();
            let started = (|| unsafe {
                let core = view.controller().CoreWebView2()?;
                let done = CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |result, answer| {
                    let _ = sent.send(result.map(|_| answer).map_err(|e| e.message()));
                    Ok(())
                }));
                core.CallDevToolsProtocolMethod(&HSTRING::from(name.as_str()), &HSTRING::from(args.as_str()), &done)
            })();
            if let Err(e) = started {
                let _ = tx.send(Err(e.message()));
            }
        })
        .map_err(|e| e.to_string())?;
    let t0 = std::time::Instant::now();
    let answer = rx.recv_timeout(limit).map_err(|_| format!("{method}: no answer in {} ms", limit.as_millis()));
    if t0.elapsed() > Duration::from_millis(500) && limit > Duration::from_secs(5) {
        SLOW.lock().unwrap().push(json!({"method": method, "params": params, "ms": t0.elapsed().as_millis() as u64}));
    }
    serde_json::from_str(&answer??).map_err(|e| format!("{method}: {e}"))
}

/// The calls that took longer than half a second (a stall shows here, with what was asked).
pub static SLOW: std::sync::Mutex<Vec<Value>> = std::sync::Mutex::new(Vec::new());

/// A JavaScript expression's value in the main window's page (a promise is waited for).
pub fn eval(app: &AppHandle, expression: &str) -> Result<Value, String> {
    eval_in(app, "main", expression)
}

/// The same in the window `label`.
pub fn eval_in(app: &AppHandle, label: &str, expression: &str) -> Result<Value, String> {
    let answer = call_in(
        app,
        label,
        "Runtime.evaluate",
        json!({"expression": expression, "returnByValue": true, "awaitPromise": true}),
        Duration::from_secs(20),
    )?;
    if let Some(e) = answer.get("exceptionDetails") {
        return Err(format!("the page: {}", e["exception"]["description"].as_str().unwrap_or(&e.to_string())));
    }
    Ok(answer["result"]["value"].clone())
}

/// Waits until the expression is true in the main window's page, asking every 10 ms: the time it took, or None
/// after `limit`.
pub fn wait_for(app: &AppHandle, expression: &str, limit: Duration) -> Option<Duration> {
    wait_for_in(app, "main", expression, limit)
}

/// The same in the window `label`.
pub fn wait_for_in(app: &AppHandle, label: &str, expression: &str, limit: Duration) -> Option<Duration> {
    let start = std::time::Instant::now();
    while start.elapsed() < limit {
        if eval_in(app, label, expression).ok().and_then(|v| v.as_bool()) == Some(true) {
            return Some(start.elapsed());
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    None
}
