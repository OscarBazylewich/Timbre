// The page says it is ready once drawn; the program then shows its window (as the app's windows will: hidden until
// their page is ready, plan 1.4).
requestAnimationFrame(() => window.__TAURI__.core.invoke("win_ready"));
