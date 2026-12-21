# S6: the app's windows, decided

Spike S6 of the move (plan 3.3). Measured 2026-12-20 on this PC: Windows 11 Home 10.0.26300, WebView2
159.0.4402.72, Tauri 2.13.1 (wry 0.58.2, tao 0.38.0), Playwright 1.66.1, Node 26.13.1, Rust 1.100.1, one monitor at
125 % (work area 1920 x 1140 of 1920 x 1200), Windows in dark mode, while other agents were building on the PC. The
same day the verifier's findings were fixed (requests twice at once, requests while a window blocks the others, a
blocking window over Help, title bar buttons, the owner's look's words) and the pointer rule of GH-F01 was built.

**The choice.** Every window is a Tauri window made from Rust by its label, hidden until its page says ready.
- **One window per label, decided under one lock.** Whether a window is open or being made, its record and the change
  of the stack of blocking windows are one step. A second request while it is made (a double-click, two pages asking)
  brings nothing new; a request for an open window brings it to the front; a failed making undoes only its own change.
- **The windows that block the others** (Find, Sources, Other measurements, All results, History, the wait for a
  picture) are owned by the window they open over. While one is open, **every other window of the app waits**, through
  Windows' own EnableWindow, not only its owner: 1.7.17's windows are application-modal, so Find blocks the tracer and
  Adjust the target too ("the tracer cannot get input under a modal window", eq_page_files.py _wait_done). A window
  made or brought forward while one blocks shows under it and waits; the top one keeps the activation.
- **tao takes Windows' WS_DISABLED away** at each show, hide and maximize (it writes the window's styles anew), so the
  app applies the stack's inputs again after each of them.
- **Help** is made once, with no owner, so it keeps its taskbar button. Over a blocking window it gets that window as
  its owner, by the call Qt makes for the same thing (SetWindowLongPtr with GWLP_HWNDPARENT). It never hides and shows
  to change what it blocks, and it follows when the window under it closes by itself.
- **F1** is each page's own (S2's rule). Rust puts Help over the top blocking window. The setting under the pointer in
  another window that takes input counts first, as 1.7.17's (each page tells Rust which setting the pointer is over).
- **On a close**, the windows under take input first, then the app gives the activation to the window that takes
  input, with SetActiveWindow on the window thread. Never Tauri's set_focus.
- **Sizes**: window_parts.fit_to_screen line for line, against the work area of the monitor the window opens on. The
  windows that block the others and Adjust the target have only the ✕ in their title bar, as 1.7.17's dialogs.

All 28 e2e tests (104 checks) and 14 Rust tests pass. 100 timed runs had no failure, the last 40 on the fixed code.
Nothing showed on the owner's screen and the owner's focus was never taken. The real taskbar and real clicks on a
waiting window need the owner's one look (script below, not run).

## The S6 row, criterion by criterion

| Criterion (plan 3.3, S6) | Result | How it was measured |
|---|---|---|
| Owned Tauri windows with the owner disabled while open | **Yes.** `WebviewWindowBuilder::owner` gives an owned window (tao: WS_POPUP, no WS_EX_APPWINDOW). While it is open its owner, and every other window of the app, has IsWindowEnabled false. Closed, all take input again. The other windows wait from before the window is made, and a second request while it is made changes nothing: two requests for Find at once, a double-click, or a second one 10 to 400 ms later all give one Find with the main window waiting | `modal.test.ts`, every blocking window; `order.test.ts` |
| Help over a modal window | **Yes.** Help, owned by the top blocking window, takes input while that window and every other one wait. It keeps its taskbar button there (WS_EX_APPWINDOW). When the window under it closes by itself, Help goes over the next one, or becomes a window of its own, with **0 hides and 0 shows** (Windows' own count of WM_WINDOWPOSCHANGED). Two requests for Help at once make one Help | `modal.test.ts`, `help.test.ts` |
| F1 inside a modal window | **Yes.** A real F1, posted where Windows sends keys now (S2's way), goes to the top window's page only. That page asks for Help with its control's entry. The main window's page got no key and asked for nothing | both files, each blocking window |
| The focus back on close | **Yes.** After each close, the window under is the active window, its web view has the keyboard, and its page still has the control that had the focus. A real key then reaches it. Windows itself gives the activation to a closing owned window's owner when the owner took input first. When Help hides, Windows gave it to no window (measured), so the app gives it. With the order wrong, no window of the app had the activation | `modal.test.ts`, `order.test.ts` |
| Taskbar buttons | **Main, tracer, Help: one each** (no owner, or WS_EX_APPWINDOW). **Find, Sources, the wait, Other measurements, History, All results, Adjust the target: none** (owned, no WS_EX_APPWINDOW). This is by Windows' documented rule, read from each window's styles and owner. A desktop of its own has no taskbar, so the real one is the owner's look. Their title bars: minimize and maximize on the main window, the tracer and Help only | `modal.test.ts` |
| Hidden until ready | **Yes.** Each window is made hidden, its first show comes after its page said ready and after it was placed, and it shows once. A page that never says ready: the window shows after the limit (5 s; 1 s in the test), so no window is left waiting behind one that never comes | `modal.test.ts`, `order.test.ts` |
| fit_to_screen's sizes | **Yes**, for the nine windows on the two laptop screens stood in (1280 x 672, 1097 x 569) and a big one (1920 x 1032): each opens at the rule's size, its smallest is what the person can drag it to, and its frame stays inside the work area. On the big screen each opens at 1.7.17's numbers. The main window: this PC's screen. The real title bar is 31.2 px (logical) at 125 %, within the 40 the rule keeps for it | `fit.test.ts`; `rules.rs` tests |
| EW-F02 | Find over Make an EQ, the main window waits until it closes, also with two requests for Find at once or a double-click; closed, its window and page are gone ("let go") | `modal.test.ts` |
| EW-S01 | Sources over Find (owned by Find), Find and the main window wait; title "Sources: where Find looks" (no "…": plan 6.2); 760 x 820, smallest 560 x 700, within the screen | `modal.test.ts`, `fit.test.ts` |
| GH-H15 | Help over Find, Which measurement, Sources, History and the wait (and All results) blocks too: in front, with input; the window under stays open and takes input again after; from the main window and the tracer, a window of its own | `modal.test.ts`, `help.test.ts` |
| GH-H16 | The wait, then Find, close by themselves: Help goes over Find, then blocks nothing, and keeps the activation. Minimized over the wait, it comes back; minimized over Find, it stays minimized and the main window takes the activation. Find closing under Sources leaves Help over Sources with no hide or show | `help.test.ts` |
| GH-F02 | Every window's page has its F1, a window with no control that takes the focus too (All results); the tracer's opens a Help that blocks nothing | `modal.test.ts`, `help.test.ts` |
| GH-F03 | With Find open and the main page believing the pointer is over its setting (the driver's hover reaches a waiting page: S1), F1 gave Find's control's entry, and the main page got no key. The same with the pointer over the tracer behind Find | `help.test.ts` |

## How it works

- **The test build** (`src\app\`): the ten windows of plan 1.4, all from one page (`page\`, plain HTML and JavaScript;
  the label picks what it shows), each with S2's F1 rule. `rules.rs` holds the rules as plain code that cargo tests
  check without a window: the kinds and their title bar buttons, the titles, fit_to_screen, where a window opens, and
  the stack of blocking windows with each one's owner. `main.rs` wires them to Tauri; `win.rs` is Windows' side.
  - Each window has a record from the request that asks for it until Tauri has destroyed it: being made, made, or
    closing. The record and the stack change under one lock; `settle` then makes every window's owner and input follow
    the stack, on the window thread.
  - The app's commands: `win_open`, `help_open`, `help_hover` (a page's setting under the pointer), `win_ready`,
    `win_args`, `win_close`. The test commands (`wins`, `post_key`, `post_text`, `post_close`, `activate`, `set_state`,
    `stand_in`, `win_resize`, `drop_help`) refuse to run unless the program is on a desktop of its own. The test build
    ends before making a window if it finds itself on the person's desktop, unless started with `--look`.
- **The launcher** (`src\launch\`): S1's (`spikes\S1-e2e\src\launch\main.rs`), with S6's variables and
  `--env S6_NAME=value`. It makes a desktop of its own and checks that Windows refuses input from it before each start.
  It starts the test build there in a job object, gives it the debugging port, and watches the owner's desktop and
  foreground window for the whole run.
- **The harness** (`e2e\harness.ts`): S1's, plus `wins()`, `log()` and `until()`. `wins()` gives what Windows says of
  every window: owner, taking input, shown, minimized, taskbar styles, title bar buttons, place in Windows' order,
  frame, work area, the fit asked for, the smallest the person can drag it to, shows, hides and activations. It also
  gives the active window, the window with the keyboard, and each page's setting under the pointer. `log()` gives the
  test build's log, with the answer to every request. `until()` asks Windows' state every 10 ms. `e2e\steps.ts` holds
  the shared steps; real keys are posted to the browser thread's focus window after S2's F24 warm-up.
- **The tests**: `modal.test.ts` (8), `help.test.ts` (13), `fit.test.ts` (4) and `order.test.ts` (3, each with a
  setting that breaks or removes one rule). Node runs the four files side by side, each with one start of the test
  build. Each test of `help.test.ts` starts and ends with only the main window open (`settle`).
- Run it, in `spikes\S6-modal`: `cargo build`, `npm ci`, then `npm test` (15 to 18 s on the last runs), `cargo test`
  (14 tests), `node e2e/soak.ts [--runs 20] [--parallel 1]`. `S6_SCRATCH=<folder>` puts the runs' folders there
  (default `%TEMP%\aeq-s6-e2e`); `S6_APP=<exe>` runs the tests on another build of the test build (an earlier
  commit's, to see a check fail without its fix). Each run leaves about 6 MB of web view data in its folder and nothing
  deletes it: delete the folder after.

## What was tried, and what was found

1. **Only the owner waits, or every window.** Windows' dialogs disable their owner only. That would let the tracer,
   Adjust the target and a Help of its own take input while Find is open, which 1.7.17 doesn't (Qt's
   application-modal windows block them). **Chosen: every window but the top blocking one waits.** The tracer then
   can't add a file while Find is open, and the wait's picture still reaches the tracer once Find has closed (1.7.17's
   order).
2. **An owned window made with no position starts at the main monitor's corner.** Windows places a WS_POPUP window
   made with CW_USEDEFAULT at (0, 0) (measured: whole rectangle at 0, 0). So each owned window is made at its owner's
   corner, which puts it on the owner's monitor at that monitor's scale. While still hidden, it is centred by its
   measured frame (DWMWA_EXTENDED_FRAME_BOUNDS gives it for a hidden window too) and moved inside the work area. An
   owner near the screen's edge gives a window that is not centred; that is the rule working.
3. **Help over a blocking window: a change of owner, not a new window.** SetWindowLongPtrW(GWLP_HWNDPARENT) on the
   window thread, the call Qt makes to change a window's transient parent (qwindowswindow.cpp; from memory).
   GetWindow(GW_OWNER) then gives the new owner and Windows keeps Help above it. WS_EX_APPWINDOW, which tao gives
   every window made with no owner, keeps its taskbar button. 1.7.17 hides and shows Help to change its modality (Qt
   takes it only at a show); that is not needed here. **Windows destroys a window's owned windows with
   it**, so before a window goes, the windows above it get their next owner (Find closing under Sources hands Sources
   to the main window: checked).
4. **F1.** The real key goes where Windows sends keys: the browser thread's focus window. All web views of the program
   share one browser input thread (S2), and its focus window is in the active window's web view (GetAncestor with
   GA_ROOT gives the program's window). A window that waits gets no key and no pointer. The page that gets F1 knows
   the setting under the pointer in itself; for the pointer over another window, see 15.
5. **The activation after a close.** Windows alone: a closing owned window gives the activation to its owner when the
   owner took input first (measured: Find gave it to the main window, Sources to Find). **When Help hides, Windows gave
   it to no window**: the hidden Help kept the activation and the keyboard, and a key went nowhere (measured on the
   test desktop; Help is an overlapped window, not a popup). So the app gives it itself with SetActiveWindow, which
   sends no input and never takes the foreground from another program. Help over a window that closes keeps it,
   unless it stays minimized; then the closing window's owner takes it. With the order wrong (the windows under take
   input only after the window has gone), no window of the app had the activation or the keyboard: the order matters
   (Raymond Chen, "The correct order for disabling and enabling windows", The Old New Thing, 2004; from memory).
6. **Hidden until ready.** Made with `visible(false)` and `focused(false)`, then shown by Tauri's `show()` once the page
   has said ready and the window is placed, whichever comes last (each checked under the lock, so it shows once). tao
   uses SW_SHOW there, so Windows activates the window and wry then gives its web view the keyboard. Measured: made to
   page ready 212 ms (Find), page ready to the first show 7 ms. A page that never says ready shows after the limit;
   the test build logs it. The record is made before the window, so a page that loads fast finds its args.
7. **The others wait before the blocking window is made.** At first the windows were disabled after the build. A check
   caught the main window still taking input while Find existed (four test builds at once): the gap is closed in the
   code, as Windows' dialogs disable their owner first.
8. **Sizes.** fit_to_screen ported line for line. The real title bar was 31.2 logical px at 125 %, so a window's frame
   fits in its "free − 40". **Tauri's set_size isn't held to the smallest size** (measured: 1 x 1 asked gave 0.8 x
   0.8). Windows holds only the person's drag to it, through WM_GETMINMAXINFO. So code that sizes a window (All
   results' wider grid, W10) keeps it within the smallest itself.
9. **Taskbar buttons can't be seen on a desktop of its own** (no taskbar there: explorer runs on the owner's desktop
   only). They are read from each window's owner and styles by Windows' rule: a window has a button when it has no
   owner and no WS_EX_TOOLWINDOW, or has WS_EX_APPWINDOW (Microsoft's "The Taskbar" and "Extended Window Styles";
   from memory). The owner's look checks the real taskbar.
10. **What the driver sees.** As S1 found, Playwright's clicks and hovers reach a page whose window Windows blocks, and
    every page says it has the focus. So all modality and focus checks read Windows: IsWindowEnabled, GW_OWNER, and
    GetGUIThreadInfo's active window (the window thread) and focus window (the browser thread).
11. **Two requests for one window at once** (the verifier's finding). Tauri knows a window's label only once its web
    view is made, about 200 ms after the request. Before the fix, two requests for Find at once answered "ok" and "no
    window find to own find", and the failed one took Find out of the stack: the main window took input while Find was
    open (also for a driver's double-click, and for a second request up to 100 ms later). Two requests for Help made
    two Help windows. Fixed: the app's own record of each window and the stack change in one step under one lock. The
    second request answers "being made" (or "in front" once the window shows). Measured after the fix: a second request
    0, 10, 20, 50, 100, 150, 250 and 400 ms after the first gives one Find with the main window waiting; Help 0 to
    250 ms later, one Help shown once. The new checks fail on the earlier build (`S6_APP`) and pass on this one.
12. **A request during a close** waits for the window to go (Tauri destroys it right after its close request, and its
    label can't be used before), then makes it again. Sent from the main page 0 to 10 ms after a close: 6 of 22
    requests came while the close was under way and waited; every outcome was one consistent state (Find closed and
    the main window in front, or a new Find over a waiting main window).
13. **Requests for other windows while one blocks** (the verifier's finding). The tracer asked for while Find was open
    took input beside Find, and a request for Adjust the target (which waited) gave it the activation and the keyboard,
    so a key went nowhere. Two causes: the inputs weren't applied for windows that don't block, and **tao writes a
    window's styles anew at each show, hide and maximize, which takes WS_DISABLED away** (tao 0.38.0
    window_state.rs, apply_diff; Tauri's own `set_enabled` is the same EnableWindow, so it has the same weakness).
    Fixed: every window's input follows the stack after it is made and after each show, hide and maximize. A window
    that waits shows right under the top blocking window, and the top one keeps the activation, as Windows does when a
    waiting window is clicked and as 1.7.17's Qt gives the activation back to its modal window. tao's show (SW_SHOW)
    still activates the new window for a moment within that step: measured 1 activation, also with the window made
    WS_EX_NOACTIVATE for its show; the activation and the keyboard are Find's again before the step ends. A window
    asked for while its owner is minimized (Windows then hides it) comes back with its owner.
14. **A blocking window asked for over Help** (the verifier's finding). It goes over Help, owned by Help (rule 3's
    "goes over the top one", as 1.7.17's latest modal window). When the window under Help then closed, the stack was
    emptied and every window took input while that window was still open. Fixed: Help alone leaves the stack (it
    blocks nothing); the windows over it still block. Each blocking window is owned by the window under it in the
    stack, the lowest by the window it was asked from (else the main window), and owners change from the lowest up:
    Help asked for again goes over the top one, after that window has been handed to the window under it, so no window
    owns its own owner.
15. **The pointer over another window** (GH-F01; the verifier's unproven line). 1.7.17's F1 opens the setting under the
    pointer anywhere in the app (window.py help_here, QApplication.widgetAt), except in a window that waits behind a
    blocking one. Built: each page tells Rust when the setting under its pointer changes (`help_hover`; a page that
    the pointer leaves tells "none"), and F1 in another window takes it when that window takes input, is shown and isn't
    minimized. Measured: F1 in the main window with the pointer over the tracer's Target of the graph opened
    tr-target-line; with Find open, the same pointer counted no more. The real pointer reaches only one window at a
    time; the driver moves each page's pointer by itself, so the tests put the main page's pointer on no setting first.
16. **Title bar buttons** (the verifier's finding). tao gives every window minimize and maximize unless told not to
    (tao 0.38.0 window_state.rs, to_window_styles). 1.7.17's Find, Sources, Other measurements, All results, History,
    the wait and Adjust the target are QDialogs with only the ✕; a minimized Find would have had no taskbar button
    while every other window waited. Fixed: those windows are made `minimizable(false)` and `maximizable(false)`
    (WS_MINIMIZEBOX and WS_MAXIMIZEBOX checked). Code can still minimize a window (ShowWindow ignores the styles); no
    code of the app does.

## Numbers (2026-12-20, this PC, the debug build)

| What | Earlier code, one at a time, 20 runs | Earlier code, one at a time, 20 runs (CPU 71 % busy) | Earlier code, four at a time, 20 runs | Fixed code, one at a time, 20 runs (CPU 25 to 40 %) | Fixed code, four at a time, 20 runs (CPU 47 to 79 %) |
|---|---|---|---|---|---|
| Start to the main page ready | 0.83 s (0.59 to 1.12) | 1.55 s (1.19 to 2.16) | 1.92 s (1.17 to 2.41) | 0.54 s (0.42 to 0.60) | 0.91 s (0.65 to 1.09) |
| A click on Find to Find in front (activated, with the keyboard) | 0.33 s (0.26 to 0.51) | 0.52 s (0.38 to 0.84) | 0.64 s (0.46 to 0.80) | 0.20 s (0.17 to 0.23) | 0.28 s (0.21 to 0.33) |
| F1 in Find to Help in front, over Find (Help's first making included) | 0.27 s (0.21 to 0.51) | 0.43 s (0.30 to 0.84) | 0.55 s (0.42 to 0.98) | 0.16 s (0.13 to 0.18) | 0.24 s (0.20 to 0.43) |
| Help's X to Find in front again | 0.04 s (0.02 to 0.07) | 0.06 s (0.04 to 0.15) | 0.13 s (0.05 to 0.24) | 0.02 s (0.02 to 0.03) | 0.06 s (0.03 to 0.11) |
| A click on Sources to Sources in front | 0.29 s (0.20 to 0.46) | 0.49 s (0.33 to 0.76) | 0.57 s (0.44 to 0.99) | 0.18 s (0.15 to 0.23) | 0.27 s (0.20 to 0.41) |
| Esc in Sources to Find in front again | 0.06 s (0.04 to 0.10) | 0.09 s (0.06 to 0.14) | 0.13 s (0.07 to 0.32) | 0.03 s (0.03 to 0.04) | 0.07 s (0.05 to 0.14) |
| Esc in Find to the main window in front | 0.05 s (0.04 to 0.07) | 0.08 s (0.05 to 0.16) | 0.16 s (0.06 to 0.29) | 0.03 s (0.02 to 0.04) | 0.07 s (0.04 to 0.12) |
| The end (quit, the processes gone) | 0.48 s | 0.78 s | 0.69 s | 0.31 s (0.25 to 0.34) | 0.38 s (0.30 to 0.42) |
| A whole run | 2.56 s | 4.33 s | 5.47 s | 1.57 s (1.30 to 1.67) | 2.47 s (2.04 to 2.81) |

Medians, with the fastest and slowest. The PC's load (other agents' builds) changes these numbers more than the code
does: the fixed code's runs came at a quieter time (the processor's load read before and after each series), so the
columns don't compare the two codes. The start is slower than S1's 0.40 s before any window exists. The WebView2
browser's own start (the launcher's port line) came at 0.39 to 1.08 s, against S1's 0.25 s, so the PC's load, not
these rules. The program's own clock: setup at 11 to 21 ms, the main window made at 485 to 690 ms. `npm test`: 28
tests, 104 checks, 15 to 18 s on the last runs (15 to 38 s earlier, by the load).

## Rules for G5 and W1

1. **Made hidden, shown when ready.** Every window is made from Rust by label with `visible(false)` and
   `focused(false)`, shown by `show()` once its page has called `win_ready` and the window is placed: Windows activates
   it and wry gives its web view the keyboard. A page that hasn't said ready after 5 s shows anyway (logged). Every
   window has the same data folder and browser options (one browser, S2) and `browser_accelerator_keys(false)` (S2).
   The window's record (its args) exists before the window, so its page finds them however fast it loads.
2. **The kinds** (the table in `rules.rs`):

   | Window | Owner | Taskbar button | Minimize, maximize | Blocks the others |
   |---|---|---|---|---|
   | main | none (no Windows title bar) | yes | Windows' styles kept (its page draws the buttons) | no |
   | tracer | none | yes | yes | no |
   | Help | none, or the window under it | yes (WS_EX_APPWINDOW) | yes | over a blocking window, yes |
   | Find, Sources, Other measurements, All results, History, the wait | the window under it, the lowest by the window it opens from | no | no: only the ✕ | yes |
   | Adjust the target | the window it opens from (the main one) | no | no: only the ✕ | no |

3. **One stack of blocking windows and one record per window, in Rust, under one lock** (`rules::Stack`, the records'
   phases: being made, made, closing).
   - A request decides in one step: open and shown → to the front ("in front"); being made → nothing ("being made");
     closing → wait until it has gone, then make it again; else its record and its place in the stack are made, then
     the window ("made"). A failed making undoes only its own record and its place in the stack.
   - While the stack isn't empty, only its top takes input. Every other window of the app waits, through
     EnableWindow(false): the main window, the tracer, Adjust the target, a Help of its own, the lower blocking
     windows. Apply it **before** a blocking window is made, after any window is made, and **again after every show,
     hide and maximize** (tao takes WS_DISABLED away then; Tauri's `set_enabled` doesn't help).
   - A request to open a blocking window from a window that waits still goes over the top one, also over Help.
   - A window made or brought forward while it waits goes right under the top blocking window
     (SetWindowPos), and the top one gets the activation back in the same step.
4. **Owners follow the stack.** Each blocking window is owned by the window under it; the lowest by the window it was
   asked from, or the main window when that one is gone, closing or Help; Help by nothing while it blocks nothing.
   After every change of the stack the owners are set from the lowest up, on the window thread, so no window ever
   owns its own owner. **Placing:** an owned window is made at its owner's corner (the builder's `position`), then,
   still hidden, centred over its owner's frame by its own measured frame, and moved inside the work area. A window of
   its own goes where Windows puts it (1.7.17 lets Windows place its own windows too), moved inside the work area. If
   Windows puts it on another monitor than the window it opens from, it is fitted to that one.
5. **Help.** Made once, with no owner, also for two requests at once (the second gives the newest entry, which Help's
   page takes: its page listens for `help-entry` before it reads its args). `help_open {entry, from}`:
   Stack::help gives
   - **Over(t)**: owner t, then the stack's inputs, then shown, un-minimized and activated;
   - **Own**: no owner;
   - **Stays** (F1 in Help while it blocks): only the entry.

   Help further down the stack (a blocking window went over it) moves over the top one. Never hide Help to change what
   it blocks. Help goes over the stack's top whatever `from` says, as 1.7.17's activeModalWidget.
6. **Closing**, in `CloseRequested`, before Tauri destroys the window:
   1. its record says closing, and it leaves the stack;
   2. Help, if it was right over it, follows (over the window now under it; with none, Help leaves the stack and
      blocks nothing, while a window over Help still blocks), and comes back if it was minimized and now blocks a
      window; the owners follow the stack; any other window it owns gets its owner;
   3. the stack's inputs;
   4. the activation goes, by SetActiveWindow on the window thread, to the top blocking window, else to Help if it
      followed and isn't minimized, else to its owner.

   Help itself: `prevent_close`, the inputs, hide, the owners (Help's none), the inputs again, then the activation to
   the top blocking window or to the app's next window below Help in Windows' order. **Never close a blocking window
   with `destroy()`**: no `CloseRequested` runs, and Windows takes its owned windows down with it.
7. **Never Tauri's `set_focus`** (tao's force_window_active presses Alt; S1). To bring a window forward: un-minimize
   it and the windows that own it if minimized (a minimized owner hides the windows it owns), then SetActiveWindow on
   the window thread; for a window that waits, rule 3's last point. That works while the app is the one in use,
   which is when the person asks for it. The test build has a test that its code calls no set_focus; G5 can add the
   same to the rules crate.
8. **F1** (W1 and W13): S2's page rule in every window. The entry is the setting under the pointer in that page
   (pointermove; none after the pointer leaves the page), else the control with the focus, else none. Then
   `help_open {entry, from}`. Each page also calls `help_hover {entry}` when its setting under the pointer changes (and
   none when the pointer leaves it); when the pointer isn't over a setting of `from`, Rust takes the latest such entry
   of another window that takes input, is shown and isn't minimized (1.7.17's widgetAt). No window needs anything
   more: a window that waits gets no key, and its pointer doesn't count.
9. **Sizes** (G5): fit_to_screen in logical px against the work area of the window's monitor (`current_monitor()`,
   `work_area()` divided by `scale_factor()`). The smallest size goes in `min_inner_size`; the builder takes both, so
   0 stands for "the parts' own". Code that sizes a window keeps it within its smallest itself.
10. **Titles**: today's words without "…" (plan 6.2): "Find a target", "Find a measurement", "Sources: where Find
    looks", "Other measurements of this model", "All N results of #n", "History", "Image from the website", "Help -
    AutoEQ Studio", "Trace a graph image - AutoEQ Studio", "Adjust the target", and "AutoEQ Studio".
11. **The e2e harness** (G5): S1's, plus a test-build-only command like `wins`. It gives each window's owner, taking
    input, shown, minimized, taskbar styles, title bar buttons, place in Windows' order, frame and work area, shows,
    hides and activations, and GetGUIThreadInfo's active window (the window thread) and focus window (the browser
    input thread), and the pages' settings under the pointer. The log keeps every request's answer, so a test can wait
    for both answers of a double-click. Real keys are posted to the browser thread's focus window, after the F24
    warm-up. Modality is checked through what Windows says, never by a click that should fail.
12. **The main window** (W1): its page draws the title bar (`decorations(false)`). While it waits, Windows takes no
    input there, its caption buttons and drag region included. Whether 1.7.17 lets its window move while Find is open
    is a question for the owner's look (step 1).

## The Python checks and the spike's

Ported checks keep the Python check's words (TS-Q04). W13 ports the rest of `test_help_f1.py` with its page.

| Python test (tests\eq_screen\test_help_f1.py unless named) | Here |
|---|---|
| test_f1_in_find, test_f1_in_the_wait_window, test_f1_in_sources_over_find, test_f1_in_which_measurement, test_f1_in_history | ported, `modal.test.ts`. test_f1_in_history's words name the tick "Only this IEM", an older name: 1.7.17's tick reads "This measurement only" (history_window.py); the port keeps the words (TS-Q04) |
| test_pointer_over_a_blocked_window, test_f1_in_help_over_find, test_help_open_before_find, test_one_help_for_each_f1 (less its "Help has its own F1", a Qt shortcut), test_help_when_the_wait_ends (both), test_help_hides_and_shows_only_when_it_must, test_a_minimized_help_when_its_window_goes (both); ui\test_help_f1.py test_a_minimized_help_comes_back | ported, `help.test.ts` |
| test_f1_in_the_tracer_as_before | ported less its last part ("the tracer gets no F1 shortcut of its own": no page has a shortcut object) |
| test_f1_of_a_window_that_blocks, test_f1_of_a_window_with_no_control_that_takes_the_focus | the new app's versions: "a held F1 in Find (its repeats) opens Help once"; F1 in All results with no control focused (Qt's shortcut counts have no successor) |
| test_help_shows_once_when_its_window_goes | changed: Help never hides now ("Help never hides: it changes owner where it is"). **W13's port expects 0 hides, not one**: the "one time" was Qt's need to hide and show to change modality |
| test_other_keys_go_on; ui\test_help_f1.py test_f1_in_the_main_window, test_f1_in_the_hotkey_boxes | a page's own keys (lists, menus, Ctrl+F1, hotkey boxes): S2 measured them; W13, W3 |
| The fit_to_screen tests of Find, Sources, Help, the main window, the tracer (test_fits_a_small_screen) | the window's side here, with new names: the size, the smallest, the frame inside the work area. Their page side ("its bottom row in sight", "its parts not squeezed") is the W units' layout tests |
| tests\eq_screen\test_picture_wait.py test_one_wait_at_a_time | not ported (W12's, with the wait's page). Its window side is rule 3's "in front": a second request for an open window brings it forward and makes nothing, shown here for Find (`modal.test.ts`) |

## The owner's look (not run: the main session asks first)

- **Before**: `cargo build` in `spikes\S6-modal` (about 2 minutes the first time), then double-click `look.cmd`. It
  starts the test build on your own screen with these steps in its main window. Nothing else starts: no tray icon, no
  hotkey, no sound of its own. Its web view keeps its data in `target\look`. A click on a window that waits plays
  Windows' default sound, as with every Windows dialog.
- **Steps**:
  1. Click Find. Find a measurement opens in the middle of the main window. Click the main window, or drag it by its
     top bar: nothing happens there; Windows flashes Find.
  2. The taskbar shows one button for the test build: Find has none of its own, and its title bar has only the ✕.
  3. In Find, click Known rig, then press F1. Help opens over Find at set-pk-f-sure, with a taskbar button of its
     own. Click Find: Windows flashes Help.
  4. Type in Help's search box: the letters go there. Close Help with its ✕. Press Space: Known rig changes (Find has
     the keys again).
  5. Click Sources: it opens over Find. With the pointer on the list of folders (not on the word Folders above it),
     press F1: Help opens over Sources at set-library-folders. Close Help, then press Esc: Sources closes. Press
     Space: Known rig changes.
  6. Click Trace on the Truthear Gate row: the wait opens over Find. Click "Stand-in: the picture comes in 10 s",
     then Paste the image, and press F1: Help opens over the wait. 10 seconds later the wait and Find close by
     themselves. Help stays open, and the main window takes clicks again.
  7. Click Trace a graph image: the tracer opens with a taskbar button of its own. With the pointer on Target of the
     graph (don't open its list), press F1: Help comes in front at tr-target-line; the tracer and the main window
     still take clicks.
  8. Click Adjust: Adjust the target opens in front of the main window, with no taskbar button. The main window still
     takes clicks.
  9. Each window opened within the screen, above the taskbar. Close the windows, then the main one with its ✕ at the
     top right.
- **To tell back**: any step that didn't go as written, and whether 1.7.17 lets you move its main window while Find is
  open (step 1).

## Not tried, and limits

- The real taskbar, real mouse clicks on a waiting window, Windows' flash and sound, and Windows' own activation after
  Help hides on the real screen: the owner's look. A desktop of its own has no taskbar and refuses input sent from it.
- More than one monitor, and scales other than 125 %: SH-WP-01's "its owner's monitor" is in the code (each window is
  made and fitted on its owner's monitor, `rules.rs`'s placing tests cover a second monitor's rectangle) but no run
  had a second monitor. It needs a PC with two monitors, or the owner.
- Windows' own ways to minimize (Win+Down, the window menu's greyed Minimize) on a window without WS_MINIMIZEBOX: by
  Windows' styles, not tried (no shell on a desktop of its own).
- The real pointer over two windows: the driver moves each page's pointer by itself; with a real pointer only one
  page has a setting under it at a time (the pages tell Rust when it leaves them).
- The release build, GitHub, and the Svelte page: the page here is plain HTML and JavaScript; the rules are Rust's.
- 1.7.17's behaviour was read from its code and tests, not run.

## Changes the plan needs (for the main session)

- 1.4: "Modal windows … disable their owner's input" becomes "**every other window of the app waits**
  (EnableWindow), as 1.7.17's application-modal windows". Help over a blocking window **changes its owner**. A window
  whose page never says ready **shows after 5 s**. The windows that block the others and Adjust the target have only
  the ✕ (`minimizable(false)`, `maximizable(false)`).
- 2.7: `win_open` answers "made", "being made" or "in front", decides under one lock with the stack, gives a blocking
  window the stack's top (else `from`) as its owner, and applies the waiting before making it. `help_open` follows
  `rules::Stack::help`. A new command `help_hover {entry}` (each page's setting under the pointer, GH-F01). A window
  closes only through `CloseRequested`, never `destroy()`.
- G5: the rules above. The test build's commands `wins`, `post_key`, `post_text`, `post_close`, `activate`, `stand_in`
  for the harness, refused off a desktop of its own. A rules-crate check that no code calls Tauri's `set_focus`.
- W13: its port of test_help_shows_once_when_its_window_goes expects 0 hides (above); every page calls `help_hover`.
  W10: All results' wider grid keeps its smallest size itself (finding 8).

## Inventory lines this decides

- EW-F02, EW-S01, GH-H15, GH-H16, GH-F01 (where Help opens: the pointer in any window that takes input, then the
  focus), GH-F02, GH-F03: decided and shown on the test build (built by G5, W1, W9, W10, W12, W13).
- In part: SH-WP-01 (one monitor only), EW-F03, EW-O01, EW-O02, EW-R01, EW-R02 (its wider grid is W10's), EW-H01,
  EQ-ADJ-01, GH-H02 (one Help, also for two requests at once; the real taskbar is the owner's look), GH-H03, TR-101,
  TR-1101 (sizes, titles and windows); GH-F04 (a held F1 here; Ctrl+F1 and a page's other keys are S2's, built by W13),
  GH-F06 (F1's way between windows); TR-1001 (a second request brings the open window forward), TR-1009 (the wait
  over the asking window).

## Files

- `src\app\main.rs` the test build's windows, records, commands and closes; `src\app\rules.rs` the rules and their 10
  tests; `src\app\win.rs` Windows' side.
- `src\launch\main.rs` S1's launcher for S6, with its 4 tests.
- `page\` the page of the ten windows (index.html, app.js, app.css).
- `e2e\harness.ts`, `e2e\steps.ts`; `e2e\modal.test.ts`, `help.test.ts`, `fit.test.ts`, `order.test.ts`; `e2e\soak.ts`.
- `look.cmd` the owner's look; `Cargo.toml`, `Cargo.lock` (S1's versions), `build.rs`, `tauri.conf.json`,
  `capabilities\`, `icons\` (S1's icon), `rustfmt.toml`, `package.json`, `package-lock.json`.
