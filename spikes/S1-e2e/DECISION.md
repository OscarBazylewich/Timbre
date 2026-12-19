# S1: the end-to-end driver, decided

Spike S1 of the move (plan 3.3). Measured 2026-12-19 on this PC: Windows 11 Home 10.0.26300, WebView2 159.0.4402.55,
Tauri 2.13.1 (wry 0.58.2, tao 0.38.0), Playwright 1.66.1 (built for Chromium 161: its browsers.json), Node 26.13.1,
125 % display scaling, Windows in dark mode, while other agents were building on the PC.

**The choice: Playwright 1.66.1, the npm library alone, attached to WebView2's debugging port, with a small Rust
launcher that starts the test build on a Windows desktop of its own, inside a job object.** It met every criterion of
the S1 row (table below): 243 timed runs and every test run passed, nothing showed on the owner's screen, and the
owner's focus was never taken. tauri-driver was not tried: it needs msedgedriver.exe, a program from Microsoft that
the owner has not allowed to be downloaded. On paper it does the same thing through two more programs and that
version-matched download. Asking the owner for it is not worth it now.

## The S1 row, criterion by criterion

| Criterion (plan 3.3) | Result | How it was measured |
|---|---|---|
| Drives a hidden test build without taking the focus | **Yes.** The windows show only on a desktop of the launcher's own (CreateDesktop, never switched to). In 243 runs (4,298 looks, one every 50 ms) the owner's foreground window was never one of the run's, and no window of the run was ever on the owner's desktop. Windows that never show at all work too | the launcher's watch (`src\launch`), every run; `e2e\hidden.test.ts` |
| Reaches two windows at once (main and a modal Find) | **Yes.** Both pages are open to the driver together; one `Promise.all` reads both in 10 to 30 ms. Find is owned by the main window, and Windows keeps the main window from taking input while Find is open | `e2e\scenario.ts`, every run |
| Clicks, types and reads the DOM | **Yes**: Playwright's locators (role and name), `fill`, `keyboard.type` (letters beyond ASCII too), `press`, `textContent`, `inputValue`, waits for text, pictures | `e2e\app.test.ts`, `scenario.ts` |
| 20 runs in a row with no failure | **Yes**: 20 in a row, then 100 in a row, 20 of windows never shown, 20 warm starts, 20 of the release build, 40 with 4 at a time, 3 more and a last 20 of the final code: 243, no failure. Each run is a new start, the whole scenario and a clean end | `node e2e/soak.ts` |
| Time from start to ready | **0.40 s** (median; 0.37 to 0.70 s) from asking for a run to the main page ready, with the Playwright connection; the release build 0.38 s (0.36 to 0.58 s); 4 at a time 0.71 s (0.54 to 0.85 s). The very first start after a build: 0.87 s | the soak's timings (Numbers below) |
| Works on GitHub's windows-latest | **Should, not proven**: nothing it needs is missing there except perhaps the WebView2 Runtime and an interactive desktop, which the first push will show (section "GitHub's windows-latest") | reasoning; pushing is the owner's |
| Needs no browser download | **Yes**: the `playwright` package has no install script and downloads nothing (npm 11.20.0 installed 2 packages); it drives the WebView2 Runtime already on the PC | `package-lock.json` |
| tauri-driver's msedgedriver.exe (review) | Not downloaded (not allowed); compared on paper below | tauri-driver 2.2.0's source (in the local cargo registry) |

## How it works

- **The test build** (`src\app\main.rs`, `page\`): a Tauri 2 main window and a Find window, both from one page (the
  window's label picks what it shows, as the app's index.html will). Find… opens Find owned by the main window, and
  the main window is disabled (Windows' own modality) until Find closes. Use in Find tells the main window by a Tauri
  event and closes Find. Each window shows once its page says ready (`html[data-ready]`). The test build ends at
  once, before making any window, if it finds itself on the person's desktop ("Default", or the one that gets the
  keys).
- **The launcher** (`src\launch\main.rs`, `s1-launch.exe`), started by the harness for each run:
  1. makes a desktop of its own in its own window station (WinSta0 here);
  2. checks that Windows refuses input sent from that desktop (a thread put there sends a mouse move of 0 pixels:
     Windows answers 0 inputs sent, error 5 "access denied"); otherwise it doesn't start the test build;
  3. starts the test build there, suspended, in a job object (end with the job; no crash box: the job's
     DIE_ON_UNHANDLED_EXCEPTION and the inherited error mode), then lets it run;
  4. gives it `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=0` (and removes every other
     WEBVIEW2_* variable), TEMP and TMP in the run's folder;
  5. waits for `<web view data>\EBWebView\DevToolsActivePort` written by this start (the browser's free port and
     its address), and prints `{"event": "port", "ws": "ws://127.0.0.1:<port>/devtools/browser/<id>", …}`;
  6. watches until the harness writes "stop" (or its input ends: the harness's process gone), then waits for the
     test build to end by itself, then for its web view processes, closes the job (ending whatever is left) and
     prints what it saw (`{"event": "ended", …}`).
- **The harness** (`e2e\harness.ts`): starts the launcher, connects Playwright to the port
  (`chromium.connectOverCDP(ws, { noDefaults: true, artifactsDir })`), finds each window's page by its label once
  it says ready, calls the test build's commands from a page (`__TAURI__.core.invoke`), and ends a run: the test
  build's own quit, Playwright lets go, "stop" to the launcher. Plain-words checks (`Checks`) print as testkit's do
  and go to the check log that `rust\check` reads (AUTOEQSTUDIO_CHECK_LOG).
- **The tests** (`e2e\app.test.ts`, `e2e\hidden.test.ts`): 12 tests, 46 checks; Node's own test runner runs the two
  files side by side, each with one start of the test build. **The soak** (`e2e\soak.ts`): N runs, each timed.
- Node 26 runs the TypeScript as it is (types stripped): no build step and no package beyond `playwright`.

Run it, in `spikes\S1-e2e`: `cargo build` (and `cargo build --release` for `S1_PROFILE=release`), `npm ci`, then
`npm test` (2.4 to 2.5 s), or `node e2e/soak.ts [--runs 20] [--parallel 1] [--case shown|hidden] [--warm]`.
`S1_SCRATCH=<folder>` puts the runs' folders there (default `%TEMP%\aeq-s1-e2e`); each run leaves about 6 MB of
web view data, and nothing deletes them: delete the folder after.

## Numbers (2026-12-19, this PC)

Medians with the fastest and slowest, worked out by script from the soak's results: the 183 runs one at a time of the
debug build, unless said.

| What | Measured |
|---|---|
| Asking for a run to the launcher's port line | 0.25 s (0.22 to 0.30 s); of it, the launcher's own start to the port: 0.23 s (0.21 to 0.29 s) |
| … to Playwright connected | 0.31 s (0.29 to 0.35 s) |
| The program's own clock: its start to Tauri's setup, to the main page ready | 0.01 s; 0.34 s (0.33 to 0.36 s; the last 20 runs): the launcher, the connection and the harness's asking add about 0.05 s to the program's own start |
| … to the main page ready (the "start to ready") | 0.40 s (0.37 to 0.70 s); the release build 0.38 s (0.36 to 0.58 s); warm (the same web view folder again) 0.38 s (0.37 to 0.41 s); 4 at a time 0.71 s (0.54 to 0.85 s); the first start after a build 0.87 s |
| A click on Find… to Find's page ready | 0.15 s (0.13 to 0.26 s); 4 at a time 0.22 s |
| Both windows read at once (two commands and two texts) | 0.02 s (0.01 to 0.03 s) |
| Use in Find to the main window showing the name | 0.02 s (0.02 to 0.06 s) |
| The end: quit, the test build gone, its web view processes gone | 0.20 s (0.16 to 0.35 s); the web view processes end 0.15 s after the program (0.14 to 0.32 s; 0.91 s the most with 4 at a time) |
| A whole run (start, the scenario, the end) | 0.85 s (0.78 to 1.14 s); the release build 0.83 s; 4 at a time 1.37 s each (1.21 to 2.09 s) |
| `npm test`: 2 files side by side, 12 tests, 46 checks | 2.4 to 2.5 s from the command to its end |
| Loading Playwright in Node | 0.17 to 0.22 s per test file |
| Processes per run | 8: the test build and 7 of WebView2 |
| The harness's process killed in the middle of a run / the launcher killed | nothing of the run left after 0.39 s / 0.47 s (each including the 0.3 s of the process list) |
| A run's folder | 5.8 MB (WebView2's data) |

## What was found, and what each means for G5

1. **The variable adds to the program's options; it can't take one away.** With the program giving its own options
   and the launcher's `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS`, the browser had both (`--disable-features=…
   --disable-gpu --remote-debugging-port=0`). With a switch given by both, the program's value won (the variable's
   `--disable-features=msSmartScreenProtection` was dropped). So the harness can add the port (and `--disable-gpu`)
   but can't change the app's own options, and **the release exe must take WEBVIEW2_* out of its environment** (plan
   1.4), or an inherited variable would open a debugging port in the owner's app.
2. **Playwright changes the pages unless told not to.** Connected the default way, Playwright made every page light
   while Windows was dark (`prefers-color-scheme: light`); with `noDefaults: true` the page kept Windows' dark, as Tauri
   gives it. When Playwright lets go, its changes go too (a later connection saw dark). So: `noDefaults: true`, and
   a test that wants light or dark asks for it (`page.emulateMedia({ colorScheme })`, then `null` to give it back).
3. **Every page says it has the focus while Playwright is attached** (`document.hasFocus()` true in the main window
   and in Find at once): Playwright turns on the DevTools focus emulation in every page (its coreBundle.js:
   `Emulation.setFocusEmulationEnabled`, even with `noDefaults`). Meanwhile Windows called neither window active
   (tao's `is_focused` false for both on the test desktop). So no e2e test can learn where the real focus is: focus
   and focus-ring tests stay as S2 measured them (posted messages, or page tests).
4. **The driver's input goes to the page, not through Windows.** A Playwright click reached the main window's page
   while Windows had the main window disabled under Find; typing there worked too. As S2 found for keys, the
   DevTools input skips Windows and WebView2's AcceleratorKeyPressed. So modality is checked by what Windows says
   (`IsWindowEnabled`, the owner: the test build's `win_info`), never by a click that should fail; keys the program
   handles (Alt+Space, the hotkey path) need S2's posted messages or Rust tests.
5. **Windows that never show work fully.** With the windows never shown, the pages still say `visible` and draw
   frames (51 frames in 300 ms): wry tells WebView2 the web view is visible whatever the window is (read in wry 0.58.2
   webview2\mod.rs, `SetIsVisible`); clicks with Playwright's checks, typing, pictures and Find all worked, 20 runs.
   Showing them on the test desktop costs nothing more (0.40 s either way) and is the app's own path (hidden until
   ready, then shown), so window state checks (shown, size, owner) are real: **show them there**.
6. **Tauri's `set_focus` can press Alt for you.** When Windows won't make the window the foreground one, tao 0.38.0
   sends an Alt press and release with SendInput, then tries again (window.rs, `force_window_active`, read, not
   measured on the real screen). From the test desktop Windows refuses any input (measured at each start: 0 sent,
   error 5), so the launcher checks that before every start. On the owner's real screen it is the app's own
   behaviour: W1 should know it (an Alt reaching another app can open its menu bar; from memory).
7. **A desktop of its own keeps apart windows, keys, mouse and focus, nothing else** (from memory, not measured):
   the clipboard and the global atoms belong to the window station (shared with the owner's desktop), and files, the
   registry, sounds, notifications (toasts), the tray (whether its icon would reach the owner's taskbar wasn't
   tried) and hotkeys (whether one registered on the test desktop fires there or on the owner's wasn't tried) belong
   to the user's session. So the plan's stand-ins stay needed in e2e: the clipboard (the picture wait, Copy), no
   hotkeys, no tray balloons, the silent audio sink, every folder in the session.
8. **The work area on the test desktop is the real screen's**: 1920 x 1140 of 1920 x 1200 (the taskbar's 60 px
   taken off), so fit_to_screen sizes windows there as on the owner's screen.
9. **What Windows counts as shown there**: the two Tauri windows, tao's "Tao Thread Event Target" (14 x 14) and two
   0 x 0 "UAC Input Indicator" windows of the run's processes; with the windows never shown, only the last three.
10. **The port**: a free one at each start (`--remote-debugging-port=0`), on 127.0.0.1 only (netstat: LISTENING on
    127.0.0.1), so runs side by side never collide, and Windows' firewall has nothing to ask (it asks only about
    listening beyond this PC: from memory). While a run lasts, any program of the PC could connect to it (the
    DevTools protocol has no password): fine for a test build, never in the release.
11. **Closing and opening**: a window closed takes its page away (gone 0 to 30 ms after its close); opened again it
    is a new page, found again by its label.

## Rules for G5's harness

1. **Driver**: `playwright` 1.66.1 (already in `web\package.json`), the library alone, with Node's own test runner:
   `"e2e": "node --test tests/e2e/"`. No @playwright/test, tauri-driver or webdriverio. Test files in TypeScript that
   Node runs as it is: no syntax that needs compiling (parameter properties, enums, namespaces).
2. **One start per test file** (TS-C15), in a new session folder: warm starts are hardly faster (0.38 s against
   0.40 s), so each file gets a clean WebView2 profile almost for free (TS-B29). Node runs the files side by side (4
   at once measured).
3. **The launcher is a small Rust program** (s1-launch's successor; a bin target of `rust\testkit` fits, as testkit
   owns the sessions; G5 decides). Never Node for it: Node can't make a desktop or a job object. It:
   - makes a desktop of its own and **never falls back to the person's desktop**: no desktop, no start;
   - checks that Windows refuses input from that desktop before each start (finding 6);
   - starts the test build suspended, in a job object with KILL_ON_JOB_CLOSE and DIE_ON_UNHANDLED_EXCEPTION, with
     SEM_NOGPFAULTERRORBOX, then resumes it (TS-B21: nothing outlives the run, no crash box anywhere);
   - builds the environment from scratch: every WEBVIEW2_* variable out, then
     `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=0 --disable-gpu`, and TS-B19's folders (data,
     APO config, EQ Switcher's settings, Documents, Downloads, APPDATA, LOCALAPPDATA, TEMP) inside the session,
     AUTOEQSTUDIO_NO_HOTKEYS=1; it refuses to start when one isn't inside the session;
   - takes the port from `EBWebView\DevToolsActivePort` only when written after this start (a reused folder keeps
     the last one), and gives `ws://127.0.0.1:<port><path>`: the port is on 127.0.0.1 only, and "localhost", which
     Playwright's own reading of that file uses, can mean the IPv6 address first (from memory);
   - ends the run when its input ends (the test process gone), so a crashed test leaves nothing (measured).
4. **Connect** with `chromium.connectOverCDP(ws, { noDefaults: true, artifactsDir: <session folder>, timeout })`:
   `noDefaults` for finding 2; `artifactsDir` keeps Playwright's temporary folder in the session (without it, it
   makes `%TEMP%\playwright-artifacts-*`: 293 of them, all older than this spike, were in TEMP).
5. **Find windows by label**: every window loads the same page, so the URL says nothing; the page sets
   `html[data-window]` and `html[data-ready]`, and the harness asks each page for them (by the DevTools protocol, which
   answers in a window never shown too) until the window it wants says ready.
6. **Windows' state through a test command** (`win_info` here): shown, enabled, owner, size, the desktop. The
   foreground can't be measured on a desktop that doesn't get the keys (finding 3): "comes to the front" tests check
   what the app asked of Windows and the window order, or are owner checks.
7. **The driver's input is the page's** (finding 4). Real Windows input only through S2's posted messages, to the
   test build on its own desktop.
8. **End each run cleanly**: the app's own quit (G5's `--quit` or a test-only command), `browser.close()` (it only
   disconnects: the pages are the app's), then "stop" to the launcher, whose last line says the exit code, whether
   the web view processes ended by themselves, and what the watch saw; the e2e checks read it (as
   `scenario.ts`'s `endChecks`).
9. **Pictures** (the W units, T11): `page.emulateMedia({ colorScheme: "light" | "dark" })`, `page.screenshot()` (the
   window's size in device pixels), then `emulateMedia({ colorScheme: null })`; forced colours the same way
   (`forcedColors: "active"`). They work for windows never shown too.
10. **Waits**: Playwright's own waits (locators, `waitFor`), and for the app's state the harness asks every 10 to 15
    ms; every limit times AUTOEQSTUDIO_TIME_FACTOR.
11. **Check names and the runner**: each check is a plain-words line through `Checks` (testkit's format into
    AUTOEQSTUDIO_CHECK_LOG), so `rust\check` counts and names them; a ported Python check keeps its name (TS-Q04).
12. **Versions**: keep Playwright near WebView2's Chromium (1.66.1 knows 161; WebView2 here is 159). If a WebView2
    update breaks the connection, the fix is a newer `playwright` (one npm package, no program).

## tauri-driver on paper

What tauri-driver 2.2.0 does on Windows (read in its source, `src\server.rs` and `src\webdriver.rs`): a WebDriver
server (port 4444) that starts `msedgedriver.exe` (found on PATH or by `--native-driver`; port 4445), rewrites a new
session's `tauri:options` (application, args, webviewOptions) into Edge's (`ms:edgeOptions` with `binary` and
`browserName: "webview2"`), and passes every other request on. It sets TAURI_WEBVIEW_AUTOMATION=true, which does
nothing on Windows (tauri-runtime-wry 2.14.0 passes it to wry, whose web_context.rs uses it only for Linux's web
view). msedgedriver then starts the app and attaches to WebView2 through the same DevTools debugging port this spike
uses (from memory: Microsoft's WebView2 WebDriver page).

| | Playwright over the port (this spike) | tauri-driver 2.2.0 + webdriverio 10.2.0 |
|---|---|---|
| Programs | the test build, the launcher | the test build, the launcher, tauri-driver (`cargo install`), msedgedriver.exe |
| Downloads | 2 npm packages, no program | msedgedriver.exe from Microsoft, of the WebView2 Runtime's own major version (159 here), again after each WebView2 update (Evergreen updates about every 4 weeks: from memory), or the msedgedriver-tool crate, which downloads it the same way; webdriverio and its 23 direct packages (npm's cache), and its @wdio/utils downloads browser drivers by itself when none is given (from memory) |
| Two windows at once | both pages at once | one window at a time: WebDriver switches between window handles (from memory) |
| A desktop of its own, a job | the launcher starts the app | the launcher would start tauri-driver there, whose children inherit the desktop and the job (not tried) |
| Runs side by side | a free port each | two fixed ports per run, to be given each time (`--port`, `--native-port`) |
| Speed | one WebSocket | each command an HTTP request through two servers before the same DevTools protocol (not measured) |
| GitHub | `npm ci` | GitHub's image has an msedgedriver for its Edge (from memory), which needn't match its WebView2: a download step |
| What it would add | | the W3C WebDriver standard and Tauri's own guide; the app started by the driver (the launcher must start it anyway) |

**Is the download worth asking the owner for? No.** Playwright met every criterion; tauri-driver would add a program
to download again at each WebView2 update and nothing the tests need. Ask only if a WebView2 update ever breaks
Playwright's connection and a newer Playwright doesn't mend it: then the comparison can be measured.

## GitHub's windows-latest (reasoned: pushing is the owner's)

- **Packages**: `npm ci` installs `playwright` with the page's packages (new-app.yml already does), and it downloads no
  browser. Rust builds the launcher with the rest.
- **WebView2 Runtime**: needed, and not certain on the image (from memory: GitHub's Windows images have Microsoft
  Edge; whether the separate WebView2 Runtime is there depends on the image's Windows). The launcher prints its
  version (`webview2` in its first line; empty when none): G5's e2e part should end with a plain reason then
  ("no WebView2 Runtime on this computer"). Installing it there would be a download from Microsoft: the owner's call.
- **An interactive desktop**: GitHub's hosted Windows runners run jobs in a logged-on session where UI automation
  works (from memory: the image ships WinAppDriver), so CreateDesktop in WinSta0 should work. The launcher uses its
  own window station's name rather than assuming WinSta0, and refuses to start without a desktop of its own, so a
  runner without one fails with that reason instead of showing anything.
- **Input refused**: a runner's test desktop isn't the input desktop either, so the input check should pass as here.
- **Screen**: a smaller screen there (1024 x 768, from memory): tests read sizes from Windows (`win_info`), never fixed
  numbers. No graphics card is used anyway (`--disable-gpu`).
- **Time**: 4 threads and TIME_FACTOR 4: a start to ready of about 1 s there (estimate; 4 at a time here took 0.54 to
  0.85 s), far within every limit.
- What the first push shows: the launcher's first line (webview2, desktop, input_refused_error) in the e2e part's
  output, kept 7 days on a failure (new-app.yml).

## Not tried, and limits

- tauri-driver and msedgedriver (not allowed to download); everything about them above is from their source or from
  memory.
- GitHub (can't push).
- Hotkeys, the tray, notifications and the clipboard on a desktop of its own (finding 7): the plan's stand-ins.
- The window menu, F1's real path, keys with Ctrl or Alt through Windows: S2's way, not the driver's.
- One display scaling (125 %), dark mode only on the real side (light came from the emulation), one WebView2.
- The spike's page is plain HTML and JavaScript, not the Svelte page; the driver doesn't care which.

## Changes the plan needs (for the main session)

- 1.3: the e2e driver row: `playwright` 1.66.1 alone (already pinned for G4a), with Node's test runner; not
  @playwright/test, tauri-driver or webdriverio. Type checks of the e2e files would need `@types/node`, not in 1.3's
  list: the main session decides.
- 1.4: confirmed: the release exe takes WEBVIEW2_* out (finding 1); the test build keeps them.
- 4.2 and TS-B22 ("e2e windows hidden"): the windows show on a desktop of their own (finding 5), which keeps them off
  the owner's screen; the launcher's input check and watch prove it at each run.
- G5: the launcher (rules 3), the check log, `noDefaults`, finding 6 for W1.
- G3: the e2e script is `node --test tests/e2e/` in `web\` (G5 writes it).

## Inventory lines this decides

- TS-Q02 (inventory 8's question; I8 q2 in the plan): Playwright over WebView2's debugging port.
- The rules for G5's TS-B19 to B22, B28, B29 and TS-C15 (the harness), and TS-A089 and A099 (the rebuilt helpers):
  built by G5 from `e2e\harness.ts` and `src\launch`.

## Files

- `src\app\main.rs` the test build; `page\` its page (both windows).
- `src\launch\main.rs` the launcher (and its 4 Rust tests: options, the port file, the environment twice).
- `e2e\harness.ts` the harness and the checks; `e2e\scenario.ts` the run's steps and end checks;
  `e2e\app.test.ts` and `e2e\hidden.test.ts` the 12 tests; `e2e\soak.ts` the timed runs.
- `Cargo.toml`, `Cargo.lock`, `build.rs`, `tauri.conf.json`, `capabilities\`, `icons\` (S2's icon), `rustfmt.toml`,
  `package.json`, `package-lock.json`.
