// Run by WebView2 in every window's page before the page's own scripts (rust\app\src\windows.rs gives it to each
// window): the page says it is ready once its first screen is drawn, and Rust then shows the window (each window is
// made hidden: plan 1.4). The screen is in when <body> holds an element that isn't one of the page's layers (the
// bubbles' layer: data-layer); drawn two frames later. The page is marked for the e2e harness: html[data-window] its
// window's label, html[data-ready] once Rust has answered.
(() => {
  const internals = window.__TAURI_INTERNALS__;
  const label = internals?.metadata?.currentWindow?.label ?? "";
  let asked = false;
  const ready = () => {
    if (asked) return;
    asked = true;
    internals
      .invoke("win_ready", { args: {} })
      .then(() => {
        document.documentElement.dataset.ready = "1";
      })
      .catch((e) => {
        document.documentElement.dataset.failed = String(e?.words ?? e);
      });
  };
  const drawn = () => requestAnimationFrame(() => requestAnimationFrame(ready));
  const screenIn = () => [...document.body.children].some((e) => e.tagName !== "SCRIPT" && !e.hasAttribute("data-layer"));
  const start = () => {
    document.documentElement.dataset.window = label;
    if (screenIn()) {
      drawn();
      return;
    }
    const watch = new MutationObserver(() => {
      if (!screenIn()) return;
      watch.disconnect();
      drawn();
    });
    watch.observe(document.body, { childList: true });
  };
  if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", start, { once: true });
  else start();
})();
