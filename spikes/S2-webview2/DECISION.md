# S2: WebView2's keys and media features, decided

Spike S2 of the move (plan 3.3). Measured 2026-12-19 on this PC: Windows 11 Home 10.0.26300, WebView2 159.0.4402.55,
Tauri 2.13.1 (wry 0.58.2, tao 0.38.0, webview2-com 0.39.1), at 125 % display scaling. Windows' settings at the time
(read, never changed): app mode dark, Animation effects on, no contrast theme.

The short answer: F1 reaches the page and is easy to handle there; the window menu needs code of the app's own
(neither Alt+Space nor a right-click on the title bar opens it by itself); light and dark follow Windows through
Tauri; `:focus-visible` plus a few small rules (a keyboard flag that a press in any window clears, room for the ring
where a box clips it) matched 1.7.17's focus frame in every step tried; a name box counts UTF-16 and keeps emoji
whole, and the app must cut names by code points itself.

## How it was measured

- **The test build** (`src\`, `page\`): a Tauri 2 window with the page of the spike, and in the main run a second
  window ("other", as Find over the main window). A thread of its own sends input, reads what the pages and the
  program got, writes a report (JSON) and quits. `tests\probe.rs` starts it and checks each answer below (30 checks,
  3.3 to 3.7 s).
- **Never on the owner's screen**: the tests start the test build on a Windows desktop of its own (CreateDesktop,
  never switched to), in a job object that ends it and its web view processes. The test build refuses to send any
  input unless it runs on such a desktop. There the windows show and can be active, so the pages get input as real
  windows would; nothing reaches the owner's screen, keyboard or mouse, and no focus is taken. The web view's data
  folder is the run's own (Tauri would otherwise make `%LOCALAPPDATA%\<identifier>`). The browser draws without
  the graphics card (`--disable-gpu`): in the first runs, before that option, the graphics driver kept shaders of the
  test build in `%LOCALAPPDATA%\AMD\DxCache` (seen; nothing else outside the run's folder changed, checked). No
  Windows setting was changed; the media features were emulated. Windows' own handling of a title bar press (its
  move) and double-click (its maximize) ran there, on the test build's window only (restored after).
- **Two kinds of input**, kept apart; each answer below says which one it came from:
  - *real*: Windows key and mouse messages posted to the web view's own windows, as Windows delivers them: a key to
    the window that has the keyboard in the browser's input thread (Chrome_WidgetWin_1, read with
    GetGUIThreadInfo), a click to the page's window (Chrome_RenderWidgetHostHWND), a press or right-click to the
    window that answers "title bar" over a drag region. The browser's message handling, Windows' default handling
    and WebView2's AcceleratorKeyPressed all run. Ctrl or Alt held: the browser thread's key state says so
    (AttachThreadInput and SetKeyboardState on the test build's own desktop), because a posted message carries no
    key state;
  - *synthetic*: the DevTools protocol's Input.dispatchKeyEvent and Input.dispatchMouseEvent, called from inside the
    program (CallDevToolsProtocolMethod: no debugging port).
- **The ring read from pictures**: where a check says "a line", the page reads the pixels of a DevTools screenshot
  (device pixels, 9 to 20 ms each) on each side of the control, from its edge to 4 px out, in light.
- Run: `cargo test` in this folder (Rust 1.100.1). `S2_SCRATCH=<folder>` puts the runs' folders there (default
  `%TEMP%\aeq-s2-spike`, reused by each run); `S2_PICTURES=1` also saves 14 pictures of the ring there (dark and
  light, 4 times the size).

## The answers

| Question (plan 3.3, S2) | Answer | From |
|---|---|---|
| Does F1 reach the page? | Yes: one keydown and one keyup, `key` and `code` "F1", 9 to 14 ms after the press. Before the page, WebView2 shows it to the program (AcceleratorKeyPressed, not handled by Tauri or wry), so the program could keep it from the page. With two windows, an F1 in one reaches that window's page only | real and synthetic |
| A held F1's repeats told apart? | Yes: the repeats' keydowns have `event.repeat` true (Windows' bit 30); the program sees them as WasKeyDown. The page's rule (below) opened Help once for a press and three repeats | real and synthetic |
| Ctrl+F1? | It reaches the page with `ctrlKey` true; WebView2 does nothing with it; the page's rule ignores it (Help opened 0 times) | real and synthetic |
| F1 in a text box, in a hotkey box, in a menu | Text box: Help opens, the text is untouched. A hotkey box that takes keys in its own keydown (stopPropagation) records "F1" and Help doesn't open (GH-F05). With a menu of the page open: one keydown, Help once | real and synthetic |
| Alt+Space gives Windows' window menu? | **No.** WebView2 has the keyboard; it shows Alt+Space to the program as AcceleratorKeyPressed ("system key down", VK_SPACE, Alt), gives the page only Space's keyup, and nothing reaches the program's window (no WM_SYSCHAR, no WM_SYSCOMMAND), so Windows never opens the menu | real; synthetic: nothing reaches Windows either |
| A right-click on a drag region gives the window menu? | **Not by itself.** Over `app-region: drag`, a window of WebView2's own in the program (class Chrome_WidgetWin_0) answers HTCAPTION, gets the right button and passes WM_NCRBUTTONUP (HTCAPTION, the point) on to the program's window; Windows' default handling of that made no WM_CONTEXTMENU and opened no menu. The page gets nothing of it. A `no-drag` button in the bar answers HTCLIENT | real. Caveat: on a desktop of its own Windows' default handling started no menu even for SC_KEYMENU and WM_CONTEXTMENU sent straight to the window, while the program's own TrackPopupMenu did start one; so "Windows would open it on the real screen" can't be ruled out here: an owner check |
| A left press and a double-click on a drag region (SH-TB-06) | The press: WebView2's drag region window asks the program's window for Windows' move (WM_SYSCOMMAND SC_MOVE with HTCAPTION, 61458), and Windows' move loop runs (here ended at once by the button's release). After it, WebView2 hands the **page** the press too: pointerdown, mousedown, mouseup and click, placed where the pointer is (two presses 480 px apart gave the same point, away from the title bar on the test desktop), so on the real screen on the title bar. A double-click reaches the program's window, whose default handling asks Windows to maximize (WM_SYSCOMMAND SC_MAXIMIZE); on the test desktop Windows maximized the window in one run and not in the others, so it isn't shown there | real. The window following the pointer, Snap and the maximize on the real screen: owner check 7 |
| `prefers-color-scheme` follows Windows' app mode live? | Yes, **through Tauri, not WebView2**: Tauri sets the web view's PreferredColorScheme to light or dark itself when the window is made (never "auto"; read back: "dark") and again when tao reads WM_SETTINGCHANGE (tauri-runtime-wry 2.14.0 lib.rs, tao 0.38.0 event_loop.rs and dark_mode.rs, which read AppsUseLightTheme and count a contrast theme as light). That path, driven by Tauri's set_theme: the page followed within 2 ms, one `change` event each time | at start agrees with Windows (dark); the live path measured through set_theme; Windows' own change: owner check 1 |
| `prefers-reduced-motion` follows Animation effects? | Not shown. At start the page says no-preference and Windows has effects on, but no-preference is also the browser's default, so that agreement proves nothing alone. The browser's own option `--force-prefers-reduced-motion` gives `reduce` from the start, and the DevTools emulation changes it live (the page's CSS went to `transition: 0s`). Whether WebView2 reads Windows' setting, and follows it live, can't be shown without changing the setting | at start: real Windows state (one state only, the default one); the rest emulated; the follow: owner check 2 |
| `forced-colors` follows the contrast themes? | At start it agrees (no contrast theme). `--force-high-contrast` gives `forced-colors: active` and `prefers-contrast: more` from the start, with Windows' own colours in place of the page's; the DevTools emulation does the same live | emulated; the follow: owner check 3 |
| `:focus-visible` against the focus frame (GH-R01 to 10) | Alone it differs from 1.7.17 where the table below says so in bold; with the rules below the ring matched 1.7.17's frame in every step tried. Where the focus itself goes differs after a control hides or is taken away: a rule for the screens | synthetic (most steps), real (title bar, second window, 5 key and click steps: same results) |
| Emoji caret positions in a name box | The box counts UTF-16 code units (an emoji is 2) and keeps emoji whole: a caret set between the two halves stays there, but a letter typed there goes after the emoji; the left arrow and Backspace take a whole emoji (also joined ones, skin tones, flags, keycaps); `maxlength` counts UTF-16. Python and Rust (`chars()`) count code points | real (keys, WM_CHAR) and synthetic (typed text) |

### `:focus-visible` alone and with the rules (steps in `tests\probe.rs`)

| Step | 1.7.17's frame | `:focus-visible` alone | With the rules |
|---|---|---|---|
| a window opens and focuses its first control | none until a key | **ring** | none |
| click a button | none | none | none |
| Tab, Shift+Tab, an arrow that moves the focus | frame | ring | ring |
| click, then Shift alone | none | **ring** | none |
| click, then Ctrl+M (a chord) | none | none | none |
| click, then Space, a letter, the right arrow | frame | ring | ring |
| ring on, then a mouse press on that control | none | **ring stays** | none |
| ring on, then a click on words that are no control | none (the focus stays) | none (the focus goes to the page) | none |
| the wheel over a drop-down | (Qt: the drop-down takes the focus, no frame) | the focus doesn't move | the focus doesn't move |
| ring on, then a wheel turn that scrolls an area | frame stays | ring stays | ring stays |
| click a text box | not a ring kind | **matches** (always, for text boxes) | no ring (not a ring kind) |
| Esc, then the app moves the focus (the Guide ends by key) | frame | ring | ring |
| a click, then the app moves the focus (the Guide ends by click) | none | none | none |
| ring on, then a Guide shows | none (the Guide keeps the focus) | **ring** | none (`html[data-guide]`) |
| a button at the top-left edge of a scrolling area | frame, its line at the view's edge | **cut: no line at the left and top** | whole, its line on the view's edge (room) |
| Tab to a button half out of sight in a scrolling area | Qt scrolls it in, frame | scrolled in, **its bottom line cut** | scrolled in, whole (scroll padding) |
| a part that floats over the control | covers the frame | covers the ring | covers the ring |
| the control moves | frame goes with it | ring goes with it | ring goes with it |
| the control hides, then a key | the focus and the frame go to another control | **the hidden control keeps the focus** (nothing drawn); the key finds the focus on the body | the screen moves the focus (rule) |
| the control is taken away | the frame goes to the control that gets the focus | **no control has the focus**, nothing drawn | the screen moves the focus (rule) |
| a button's menu: Space, then a click on an item that moves the focus | none | none | none |
| a button's menu: Space, then a click outside it | none | none | none |
| a button's menu: a click, then Down and Enter | frame where the focus goes | ring | ring |
| a button's menu: Space, then Esc | frame on the button | ring | ring |
| another window of the app active, then this one again | none, then frame again | none, then ring again | none, then ring again |
| ring on, a press in another window, then this one active again | none until a key here | **ring at once** | none (the pages tell each other) |
| ring on, then a right-click on the title bar's empty part | (not measured: see the title bar's rules) | **ring stays** (the page gets nothing) | none (Rust tells the pages) |
| ring on, then a press on the title bar's empty part | none, the focus stays | none, **the focus goes to the page's body** | none, the focus stays |

## Rules for G4b and the screens

### F1 (W1, W13; GH-F01, F04, F05)

- One keydown listener per window on `window`, bubble phase: `key === "F1"`, no Ctrl, Alt, Shift or Win, not
  `repeat`, not `defaultPrevented` → `preventDefault()` and open Help once. A control that takes F1 itself (Settings'
  hotkey boxes) handles it in its own keydown and calls `stopPropagation()`.
- Rust must not take F1 in AcceleratorKeyPressed (that would keep it from the hotkey boxes). Each window's page gets
  the keys only while that window has the keyboard (measured: an F1 in the second window reached its page only), and
  a menu of the page passes F1 on once, so "two F1s at once count as one" needs nothing more. With the window menu
  that Rust opens, F1 goes to Windows' menu loop, which sends WM_HELP to the menu's window (Microsoft's WM_HELP
  documentation; not measured): Help doesn't open then, as nothing handles WM_HELP.
- No text names the F1 key (GH-F07): nothing here changes that.

### The window menu and the title bar (G5, W1; SH-TB-06, SH-TB-07)

- Rust opens the window menu, as 1.7.17's `titlebar.py` does: `TrackPopupMenu(GetSystemMenu(hwnd), TPM_RETURNCMD
  …)` with the items set on or off by `window_menu_states(maximized)` (Restore only when maximized; Move, Size and
  Maximize only when not; Minimize and Close always), then the chosen command posted as WM_SYSCOMMAND. Measured: the
  program's own TrackPopupMenu does start a menu (on the test desktop its window was refused by the spike's guard).
- On a right-click: in the main window's subclass (G5 already has one for the maximize button), WM_NCRBUTTONUP with
  HTCAPTION, sent on by WebView2's drag-region window, opens the menu at the point given; the message is not passed
  to Windows' default handling, so no second menu can open.
- On Alt+Space: in AcceleratorKeyPressed, a "system key down" of VK_SPACE with Alt: SetHandled(true) and open the
  same menu below the window's top-left corner, where Windows puts it.
- A press on the title bar's empty part (the left or right button) is a press for the focus ring (GH-R03): in the
  same subclass, WM_SYSCOMMAND whose low word is SC_MOVE | HTCAPTION (0xF012: the left button, a move asked for by
  the mouse on the title bar; a move chosen with the keys has no HTCAPTION) and WM_NCRBUTTONUP with HTCAPTION emit
  `pointer-pressed` to every window, then go on as before. (The page also gets the left press after Windows' move,
  but the right one never.) 1.7.17 counts a press on its title bar as a press too (focus_frame.py's
  NonClientAreaMouseButtonPress); its own title bar code takes the right button's messages before Qt sees a press,
  so there its frame may stay on a right-click (from reading titlebar.py, not measured); the inventory line says any
  press takes it off, and so does this rule.
- The page keeps the focus where it was on a press on the title bar's drag region, as Windows' own title bar and
  1.7.17 do: `mousedown` on the drag region (not on its controls) calls `preventDefault()`. WebView2 hands the page
  the left press after Windows' move, at the pointer: without the rule the focus went to the page's body (measured
  synthetically, the press placed on the title bar; with real messages the press landed where the test desktop's
  pointer was).
- `app-region: drag` on the empty bar and the brand, `no-drag` on every control in the bar: measured as title bar
  and page as wanted.

### WebView2's own keys (G5)

- Every window is made with `browser_accelerator_keys(false)`: with WebView2's default, F5 reloaded the page (a
  window's page and its state gone; by Microsoft's list for AreBrowserAcceleratorKeysEnabled, not measured: Ctrl+R
  does the same, Ctrl+F, Ctrl+P and F12 open the browser's own tools). With it off, F5 came to the page instead,
  F1 still did, the program still saw both, and Ctrl+Z still undid a name box's edit (EW-L28). Ctrl+= zoomed nothing
  either way (Tauri leaves zoom keys off).

### Light, dark, contrast and motion (G4a, G4b, W14)

- Light and dark: `@media (prefers-color-scheme: dark)` only. Never give a window a theme (Tauri's `theme`, in Rust
  or tauri.conf.json): Tauri would then stop following Windows. In a contrast theme Tauri says light; the page's
  `@media (forced-colors: active)` rules decide the colours then, with Windows' colour keywords (Canvas, CanvasText,
  ButtonFace, ButtonText, Highlight, HighlightText, LinkText, GrayText). Forced colours drop `box-shadow`.
- `color-scheme: light dark` on `:root` (G4a's tokens.css): without it the browser's own parts stay light in dark
  (seen: the scroll bar in the first pictures); with it they follow.
- Reduced motion (GH-M01): the Guide reads `matchMedia("(prefers-reduced-motion: reduce)").matches` as it starts,
  as 1.7.17 reads the setting once. **`app_motion` is not built now**; it comes (W1, a few lines over
  SPI_GETCLIENTAREAANIMATION) only if owner check 2 shows that WebView2 doesn't follow Windows.
- GH-M02's successor (tests decide the motion, not the PC): the e2e driver emulates the feature (DevTools
  `Emulation.setEmulatedMedia`) or the test build is started with `--force-prefers-reduced-motion` in
  WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS; page tests stub `matchMedia`. No AUTOEQSTUDIO_ANIMATIONS in the page.
- A media query's `change` event comes with the page's next frame, not at once: a test waits for a frame before
  counting events.

### The focus ring (G4b: `web\src\theme\focus.css` and the kit; GH-R01 to 10)

The candidate is in `page\probe.css` and `page\probe.js`; the pictures were looked at (dark and light, 125 %).

- The kinds (GH-R04): `button, select, input[type=checkbox], input[type=radio], input[type=range]` (and the app's
  own controls that act as buttons); never text boxes (they keep their own line), lists, tables, the graph, the
  tracer's picture, a control with its own ring. No other element keeps the browser's own ring: `:focus { outline:
  none }` for all (the browser draws one on any element that matches `:focus-visible`, a menu that takes the focus
  among them).
- The look (GH-R01): `outline: 2px solid var(--focus-outer); outline-offset: 1px; box-shadow: 0 0 0 1px
  var(--focus-inner)` on `:focus-visible`. The outline follows the control's corners (a pill stays a pill; 4 px
  corners give 7 px outside). At 125 % Chromium draws the lines as whole device pixels: 2 and 1 device pixels (1.6 px
  and 0.8 px in CSS).
- The keyboard flag (GH-R02, R03, R05): `html[data-keys]` in front of the ring's selector, kept with a lower weight
  than a control's own ring (`html[data-keys]:where(:not([data-guide]))`: a plain `:not()` there gave the tabs an
  outline as well, by CSS's weights). Two listeners per window in the capture phase: a keydown that is not a modifier
  alone (Shift, Control, Alt, Meta, AltGraph, CapsLock, NumLock, ScrollLock, OS) and has no Ctrl, Alt or Win sets
  `data-keys`; any `pointerdown` removes it **and tells every other window** (the event `pointer-pressed`, emitted
  from the page), whose pages remove theirs: 1.7.17 forgets the keys of all its windows at a press in any of them
  (focus_frame.py `_mouse`), so after a click in Find the main window shows no frame until a key in it, also
  when Find then closed by Esc. Rust emits the same event for a press on the title bar (above). One event per
  press, none per key.
- Room for the ring (GH-R06): every box that clips its content (a scrolling area, `overflow: hidden` or `clip`)
  keeps the ring's reach, 3 px (`--ring-reach`; 8 px at the sides of a row of flush tabs), as `padding` round its
  controls and as `scroll-padding`, so a move of the focus by key scrolls a control in with its whole ring. A card
  doesn't clip its controls (no `overflow: hidden` for rounded corners). With that, a control whole in its area
  always has its whole ring, and at the area's edge the ring's line lies within the view's two outermost device
  pixels (at 125 %: the second one, or both): what 1.7.17's check says ("its frame's line at the view's edge,
  and the three other sides as everywhere"), so G4b's port of test_it_goes_with_its_control keeps that check's
  label and reads the line there (as `ringSides` does). A control that the area cuts has its ring cut with it, as
  1.7.17's. Left over: a wheel turn can leave a whole control within
  3 px of the area's edge, and its ring is then cut on that side, where 1.7.17 draws the line at the edge; the next
  scroll or key ends it (not measured: it needs that exact scroll).
- A tab with no padding at its sides (GH-R07): no outline; a `::after` with `inset: -3px calc(-1 * clamp(3px,
  var(--tab-gap, 10px) - 2px, 8px))`, a 2 px border, 7 px corners and the inner line as an inset shadow; the tab
  row sets `--tab-gap` to its own gap (6 px gave 4 px, as focus_frame.py's side_margin).
- What holds by CSS itself (measured): nothing moves (an outline takes no room); the ring goes with its control
  (moved, scrolled); a part that floats over the control (the graph over Make an EQ's page, a bubble, the Guide's
  layers) covers its ring (measured with a part placed by `position: absolute`, as a floating part is); the
  theme's colours live (GH-R10: light, dark and forced colours).
- A control that hides keeps the focus (nothing is drawn for it) until the next key, which finds the focus on the
  page's body and presses nothing; a control taken away leaves no control with the focus. 1.7.17 (Qt) gives the
  focus to another control, which then has the frame. So a screen that hides or takes away the control that has the
  focus gives the focus to a control itself (the next one in the Tab order, or the one the screen means). G4b's
  kit can offer one helper for it.
- A button's menu (the demos' menus, in the page): opened by a click, Space or Enter it takes the focus; the arrows
  move in it; Esc closes it and gives the focus back to its button; a press outside closes it; an item that acts
  moves the focus as the app does. The ring then follows 1.7.17 in the four cases of test_a_menu_of_a_button (a
  click on an item, a click outside, Down and Enter, Esc). While it shows, the menu has the focus, not its button
  as in Qt: no ring until an arrow puts the focus on an item.
- The Guide (GH-R08): while it shows, `html[data-guide]` takes the ring off the page (measured), as 1.7.17's Guide
  keeps the focus in itself; after it ends with Esc, `data-keys` is set and the control that gets the focus shows the
  ring; after a click, not (measured with the app moving the focus).
- Cost (GH-R09): 300 moves of the focus with the ring's style worked out: median under 0.1 ms (the page's timer
  steps), worst 0.5 to 1.1 ms over the runs. No app-wide watch beyond the two listeners and the event.
- `element.focus({focusVisible: false})` works in this WebView2 (and `true`), should a screen need it.

### Name boxes and text (W2, W8, every rename box; TS-T43, EW-L28)

- Lengths and cuts in code points, as 1.7.17: Rust cuts (`chars().take(80)` after trimming) and the box shows what
  Rust kept. Not `maxlength` and not `String.length` in the page: both count UTF-16 (80 emoji are 160).
- Caret and selection: the box's own positions (`selectionStart`, UTF-16) are kept only while the text is the
  same (setting the same text again kept them); never turn them into code points and back.
- A name recorded with other text (trimmed, cut): put it in as an edit, `select()` then
  `document.execCommand("insertText", false, name)`: Ctrl+Z then gives the typed text back, with WebView2's browser
  keys on and off. Setting `value` from code loses it (measured: Ctrl+Z did not bring the typed text back).
- No lone half of a UTF-16 pair may reach Rust: Tauri's channel refused one ("unexpected end of hex escape") and the
  command failed. Typing in the box made none (a letter typed between the halves went after the emoji: synthetic
  typing); code that cuts strings by UTF-16 can. G4b's `call()` can replace lone halves with U+FFFD before sending.
- A trap for the porters: Rust's `trim()` keeps the separators U+001C to U+001F (measured), Python's `str.strip()`
  takes them off (from memory): the port trims as Python does.

### For the e2e driver and harness (S1, G5)

- A desktop of its own works for WebView2 and Tauri: the pages load, input is handled, the DevTools protocol works,
  `Page.captureScreenshot` gives pictures, the windows can be shown and activated there, Windows' move loop runs and
  ends there.
- `--disable-gpu` for every test build: the graphics driver then writes no shader cache in `%LOCALAPPDATA%`
  (with the card, the AMD driver did); the pictures looked the same.
- Before testing keys, send a harmless key (F24) until the page logs it: the first key posted after the window
  showed was lost in 3 runs of about 100, though the page had the focus and the program saw the key in
  AcceleratorKeyPressed. With that warm-up, 40 runs in a row passed (the first try always came through).
- Keys posted to Chrome_RenderWidgetHostHWND reach the page but skip AcceleratorKeyPressed; post them to the
  browser thread's focus window (GetGUIThreadInfo) for Windows' real path. Ctrl, Alt and Shift need the key state.
- A DevTools answer holding a lone UTF-16 half never comes back (measured: no answer in 1 s, while the next call
  answered at once): the page must not hand such strings to the driver.
- Without focus, `:focus` and `:focus-visible` never match: `Emulation.setFocusEmulationEnabled` or an active
  window on the test desktop. A page that loses the focus while it is emulated keeps saying it has it after the
  emulation ends (seen: a second window shown meanwhile): turn the emulation off before windows change.
- WebView2 makes its drag regions' windows anew when the page's layout changes: a window found over the title bar
  earlier is gone later (a message posted to it never came back); look it up again before each use.
- Two windows of one program share one WebView2 environment only with the same data folder and the same browser
  options; both pages then run in one browser input thread.

## Numbers (2026-12-19, this PC, the spike's debug build)

| What | Measured |
|---|---|
| Program start to the page ready, warm and with a new web view data folder | 0.30 to 0.47 s (the very first start of the day: 2.1 s); 0.30 to 0.41 s without the graphics card, also with a second window |
| A posted F1 to the page's keyup | 9 to 14 ms |
| Tauri's set_theme to the page's new colour scheme | 0 to 2 ms |
| 300 moves of the focus with the ring worked out | median under 0.1 ms, worst 0.5 to 1.1 ms |
| A screenshot read for the ring's lines | 9 to 20 ms |
| A press in one window to the other window's page told (Tauri's event, the pages' own clock) | 0.9 to 1.4 ms |
| A press on the title bar handled by the program and Windows (the move loop, ended by the release) | 4 to 5 ms |
| The 30 checks (four test builds at once) | 3.3 to 3.7 s (the main run 2.5 s of it); 4.4 s with the 14 pictures; the final code passed 10 runs in a row (and 15 just before its last small step) |
| The web view's data folder per run | 5.7 MB (the run's folder, reused) |

## Owner checks (not done: they need the real screen and Windows' own settings; asked first)

1. App mode: Settings › Personalization › Colors › "Choose your mode", Light then Dark, with a test build's window
   open: its page follows each time (Tauri's path above).
2. Animation effects: Settings › Accessibility › Visual effects › Animation effects off, then a test build started:
   the Guide shows numbered markers. Then on again with the window open (and the Guide started again). If WebView2
   doesn't follow, W1 builds `app_motion`.
3. Contrast themes: Settings › Accessibility › Contrast themes, one on and off again with a test build open: the
   page takes the theme's colours and gives them back.
4. The window menu, once G5 or W1 has built it: a right-click on the empty title bar opens it once at the pointer;
   Alt+Space opens it at the top-left; the right items are on and off, maximized and not.
5. The emoji panel (Win+.) in a name box: the emoji goes in whole and the caret moves over it (Windows' text
   services: not tried here).
6. F1 pressed for real: Help opens once (a real key also makes Windows' own WM_KEYF1 and WM_HELP, which posted
   messages don't; nothing in Tauri handles them: from memory).
7. The title bar, once G5 or W1 has built it (with the plan's look at its feel, W1): a drag moves the window and Snap
   works; a double-click maximizes and restores it; after a press or a drag there, the focus ring is gone and the
   control that had the focus still has it (Tab goes on from there).

## Not tried, and limits

- Windows' default window-menu handling on the real screen (see the right-click caveat): not needed if Rust opens
  the menu itself as above.
- The window following the pointer in a real drag, Snap, and the maximize of a double-click on the real screen
  (owner check 7). Snap layouts at the maximize button are G5's (its HTMAXBUTTON child window, not the drag region).
- A wheel turn that leaves a whole control within 3 px of an area's edge (the room rule's one gap, above).
- Input method editors and the emoji panel (text services).
- A release build: the spike is a debug build (DevTools on: F12 and Ctrl+Shift+I would open them; never pressed).
  The keys measured don't depend on it.
- One display scaling (125 %), one Windows state of each setting (dark, effects on, no contrast theme).

## Changes the plan needs (for the main session)

- 1.4 and G5: `browser_accelerator_keys(false)` on every window; the window menu (right-click and Alt+Space) is the
  app's own code in G5's window subclass and AcceleratorKeyPressed handler (above); never a window `theme`; the
  subclass emits `pointer-pressed` at a press on the title bar (WM_SYSCOMMAND 0xF012, WM_NCRBUTTONUP with
  HTCAPTION).
- 2.9: one more event, `pointer-pressed` (no payload): emitted by each page's kit at a mouse press and by Rust at a
  press on the title bar; every window listens (it forgets that the keyboard was in use).
- 1.5 and G4b: the focus ring as above (`focus.css`, the two listeners and the event in the kit, the title bar's
  `mousedown` rule, a helper that moves the focus off a control that hides); light and dark follow Windows through
  Tauri.
- G4a: `color-scheme: light dark` on `:root`.
- The screens (W units): the ring's room in every box that clips (padding and scroll padding of `--ring-reach`, no
  clipping cards); a screen that hides or takes away the control with the focus moves the focus.
- 2.7: `app_motion` stays unbuilt unless owner check 2 fails; GH-M02 becomes the driver's emulation.
- 4.2 (the guard): the e2e harness can use a desktop of its own for every test build (nothing on the owner's
  screen, no focus taken) as this spike does, and start the test build's browser with `--disable-gpu` (no shader
  cache of the graphics driver in `%LOCALAPPDATA%`).
- `.gitignore`: tauri-build writes `gen\schemas\` (317 KB, made again at each build) beside each Tauri crate:
  `/spikes/**/gen/` (and later `rust/app/gen/`) want ignoring.

## Inventory lines this decides (built by later units)

- GH-F01 in part (F1 reaches each window's own page), GH-F04 (a held F1, Ctrl+F1, a menu of the page open, two
  windows; the window menu's WM_HELP from Microsoft's documentation), GH-F05 (W1, W13). Not here: where Help opens
  (the rest of GH-F01), F1 in a window that blocks the others, the pointer over a blocked window and Help over a
  blocking window (GH-F02, F03, F06): S6's and W13's (plan 3.3, S6).
- GH-M01 and M02 (motion: W14, the e2e driver); whether Windows' setting reaches the page is owner check 2.
- GH-R01 to R10 and SH-TH-13 (the ring: G4b, with the screens' room and focus rules above).
- SH-TB-06 (the drag region's hit test, its press and double-click reaching the program; the drag, Snap and the
  maximize on the real screen: owner check 7) and SH-TB-07 (the window menu: decided here, built by G5 and W1, owner
  check 4).
- SH-TH-01 and SH-TH-03 (light, dark and contrast: G4a, G4b; Windows' own change: owner checks 1 and 3).
- EW-L28 (a name box's caret, selection and Ctrl+Z, with the browser keys on and off; recording the name on Enter,
  Tab or a click: W8), TS-T43 (counting names: every port of a name).

## Files

- `src\main.rs` the test build (and its second window); `src\probes.rs` the measurements; `src\hooks.rs` the
  program's log, guards and the telling of a title bar press (no menu window is ever made, no beep); `src\win.rs`
  Windows' side (desktops, posted keys, key state, settings read only); `src\cdp.rs` the DevTools protocol from
  inside the program, in either window.
- `page\` the page: the F1 rule, the hotkey box, the candidate ring with its keyboard flag, room and Guide rules,
  the press told to the other windows, a button's menu, the probes and the reading of the pictures.
- `tests\probe.rs` the 30 checks; `tests\launch\mod.rs` the desktop of its own and the job object.
