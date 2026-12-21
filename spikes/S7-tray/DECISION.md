# S7: the tray without a web view, decided

Spike S7 of the move (plan 3.3). Measured 2026-12-20 on this PC: Windows 11 Home 10.0.26300, one 1920 x 1200 screen
at 125 % scaling, Windows' app mode dark, Rust 1.100.1, windows 0.101.0, Tauri 2.13.1 (tao 0.38.0, wry 0.58.2),
WebView2 as S1 found it (159), and 1.7.17 as the tag python-final (d8313c9) has it, under Python 3.14.7 and PySide6 /
Qt 6.11.2. Other agents were building on the PC all the while: times below vary with that; memory hardly did.

**The choice: winsys's own tray, on a thread of its own, with no web view and no Tauri in it**: Windows' notification
area icon (Shell_NotifyIconW, version 4, 1.7.17's icon id 0), Windows' own popup menu whose items winsys draws in the
demos' look (Direct2D in software, DirectWrite with the page's own Poppins) and whose frame it paints in the page's
colours, balloons handed to Windows exactly as 1.7.17's Qt hands them (only the cut of long words is better), and the
hotkeys on the same hidden window. Tauri runs with no window until the window is asked for; the main window's web
view is destroyed a while after the window closes, and the app is one small process again (2.5 MB private with only
the tray, 12.6 MB after a window was shown and destroyed; release build). Nothing of it reached the owner's screen,
tray, keys or focus: every run was on a Windows desktop of its own, and the owner's look is a script for later.

## The S7 row, criterion by criterion

| Criterion (plan 3.3) | Answer | Shown by |
|---|---|---|
| winsys's tray: the icon, blue or grey | **Yes.** An icon made from pixels (CreateIconIndirect, 32-bit with alpha) at the small-icon size of the tray window's DPI: 20 px at 125 %. Blue with an EQ on, grey off to compare. 1.7.17's Qt hands Windows a 25 px icon at 125 % (measured), which the taskbar shows at its 20 px small-icon size (from memory): the new one is made at that size | the stand-in taskbar reads each icon back (tests\tray.rs, tests\qt.rs) |
| The tooltip, 127 characters at most | **127 UTF-16 units** (NOTIFYICONDATAW's szTip holds 128 with its NUL); an emoji of one code point is 2. The new cut ends at a code point's end, never inside a UTF-16 pair (126 units when such an emoji would be split); 1.7.17's (Qt's) cuts at 127 units and leaves half of it (measured: an older fault, below). An emoji of several code points (a flag, a family, a skin tone, a keycap) can still lose its end ("Not tried, and limits"). The same for a balloon's title (63) and text (255) | tests\tray.rs, tests\qt.rs, words.rs |
| An owner-drawn menu in the demos' look: the bold default item, a readable heading, a tick at the right, the hotkey column | **Yes**, in light, dark and a contrast theme (pictures looked at; `S7_PICTURES` keeps them): Windows' own menu (its keys, its place, what a screen reader reads) with every item drawn by winsys: 32 px rows, the default semibold, the heading in 12 px secondary gray, the EQ in use and its tick in the accent's text colour, the hotkey at the right in 12 px gray, the row under the pointer or the keys filled with 6 px corners, the page's separators, the page's Poppins; the frame's border in the page's line colour, the rows 6 CSS px from the edges as in the page | the menu read back from outside (its items, MSAA), pictures taken inside the test build |
| Balloons with the AppUserModelID | **Handed to Windows as 1.7.17 hands them** (the same flags, icon kind, time and icon size; measured call by call against Qt), with the program's AppUserModelID set before any window (read back). How Windows shows them (a notification, its header, its sound, how long) needs Explorer: the owner's look | tests\qt.rs; the look: look.ps1 |
| Hotkeys on a hidden window | **Yes**: registered on the tray's hidden window (MOD_NOREPEAT); Windows' WM_HOTKEY reaches the app. A hotkey belongs to the whole Windows session, not to a desktop: a second desktop's copy is refused the same key (measured) | tests\tray.rs, tests\hotkeys.rs |
| The app with zero windows | **Yes**: Tauri runs with no window (`--tray`), one process: 2.5 MB private, 1.8 MB private working set (release). Without Tauri at all, 2.4 and 1.4 MB: Tauri's runtime with no window costs about 0.1 MB of private bytes and 0.4 MB of private working set | tests\tray.rs ("main" and "bare") |
| A web view made, and destroyed 30 s after hiding | **Yes** (with 1.5 s in the checks): Open makes the window and WebView2's 6 processes; closing hides it; then the window is destroyed, and WebView2's processes all end 0.3 to 1.1 s later; Open again makes a new one | tests\tray.rs, two rounds |
| Memory with only the tray (a budget, TS-Q06) and no WebView2 process left | Numbers below; the budget proposed for TS-A163 is under "Rules for G5" | tests\tray.rs |
| The menu and the balloon looked at by the owner on a test identity | **Written, not run**: look.ps1 shows the test tray on the owner's screen with a test AppUserModelID and "(test)" in its tooltip; tried here on a desktop of its own (tests\look.rs). The main session asks the owner first: a balloon may play Windows' sound | look.ps1, "The owner's look" below |

## How it was tried

- **The test build** (`s7-tray`, src\main.rs) is the app's shell in small: the tray (src\tray.rs and its parts, as
  winsys will have them) starts first on a thread of its own; Tauri runs with no window; "Open AutoEQ Studio" or a
  click on the icon makes the main window (hidden until its page says ready); closing it hides it, and its web view
  is destroyed after S7_HIDE_MS (30 s in the app). The answers to the tray are 1.7.17's (app.py: an EQ chosen, off to
  compare, the next EQ by the hotkey, each with its balloon), with stand-in devices (demo J's first, each kept by its
  key as the switcher's records are) in place of the switcher. `--bare` is the same tray with no Tauri; `--look` is
  the owner's look. Commands come on stdin; every event goes out as one JSON line.
- **Never on the owner's screen.** Every run starts on a Windows desktop of its own (CreateDesktop, never switched
  to), in a job object that ends it and its web view processes, after checking that Windows refuses input sent from
  that desktop (S1's way). The test build ends at once on the person's desktop (only `--look` may run there).
  AppUserModelIDs are "AutoEQStudio.S7Test…" (1.7.17's "AutoEQStudio.AutoEQStudio" is refused by name), the tray
  window's class is "AutoEQStudioS7TestTray", and hotkeys are refused unless their key is F13 to F24 (keys a usual
  keyboard doesn't have): Ctrl+Alt+E and Ctrl+Alt+Space are refused by name too. A watch looked every 50 ms: no
  window of a run was ever on the owner's desktop, and the owner's foreground window was never one of a run's.
- **The stand-in taskbar.** A desktop of its own has no Explorer, so no notification area: Shell_NotifyIconW finds
  no window of class "Shell_TrayWnd" there and returns FALSE (measured). The checks make a window of that class on
  the test desktop; Windows then hands it each call by WM_COPYDATA: 1,484 bytes, a signature (0x34753423), the NIM_
  message, NOTIFYICONDATAW with its handles in 32 bits (cbSize 956), and with the call that adds the icon the
  program's full path.
  The stand-in keeps every call, reads the icons back (GetIconInfo) and sends clicks back as Windows' notification
  area does for version 4 (the event in lParam's low word, the point in wParam). That Explorer gets the same message
  is from memory (ReactOS's shell code has this layout); what the app hands Windows is measured.
- **The menu, read from outside**: its words, kinds and states as Windows keeps them (MN_GETHMENU,
  GetMenuItemInfoW), what a screen reader reads (MSAA through oleacc, as Narrator and NVDA read Windows' menus), and
  the keys posted to its window (Down, Enter, Esc: the menu's own loop reads them). After each Down the checks wait
  until another item is lit (tests\common's walk): a reading of none lit is the moment between two items, and taken
  as a move it sent the next Down too early (the keys passed the target, or Enter chose another item: the
  verifier's finding, shown by a stand-in menu in tests\tray.rs). **Pictures** are taken inside the
  test build: PrintWindow from another thread of the program makes the menu paint itself into a picture (WM_PRINT,
  the message Windows' menu animation uses: from memory); from another process the same call gave a black picture
  on a desktop of its own (measured, with and without PW_RENDERFULLCONTENT). They are taken once the menu has faded
  in (finding 19).
- **1.7.17's own tray** (tests\qt.rs, python\qt_tray.py): in a copy of python-final (rust\tools\fixtures_common.py:
  stand-in folders, the registry guard, the copy to the Recycle Bin), Qt's QSystemTrayIcon is made as App.__init__
  makes it, and App's own update_tray_icon and tray_message run on it with a stand-in switcher, then a tooltip and a
  balloon longer than Windows' room. The test build then goes through the same steps next to the same stand-in
  taskbar, and the calls are compared. 1.7.17 itself is never started.
- **Run**: `cargo test` in this folder (Rust 1.100.1; the project's .venv, git and PowerShell for tests\qt.rs): 49
  tests in 7 binaries, 20 s once built on a quiet PC (tests\tray.rs 9 to 10 s, tests\qt.rs 5 to 6 s, most of it the
  copy and Python's start; tests\tray.rs took 24 s once while other agents built). After the verifier's findings
  were fixed, tests\tray.rs passed 15 runs in a row. `S7_SCRATCH=<folder>` puts the runs' folders there (default
  `%TEMP%\aeq-s7-spike`, reused; about 6 MB of web view data each); `S7_PICTURES=<folder>` keeps the menu's pictures
  (`cargo test --test tray`). `cargo run --example write_icon` writes icons\icon.ico again from the drawing.

## Numbers (2026-12-20, this PC)

Medians of 3 runs of the release build, with the range, worked out by script from the runs' printed numbers; "MB"
is 1,048,576 bytes. Private: the process's private bytes (commit). Private working set: Task Manager's "Memory"
column. Times vary with the other agents' builds; the fastest of a range is the nearest to a quiet PC.

| What | Measured |
|---|---|
| The program's start to its icon in the taskbar | 45 ms by the program's own clock (45 to 64 ms); 105 ms from asking Windows for the process (98 to 884 ms) |
| Tray only, Tauri with no window: one process | private 2.5 MB (2.5 to 2.6), working set 12.4 MB, private working set 1.8 MB |
| The same with no Tauri at all (`--bare`) | private 2.4 MB, private working set 1.4 MB |
| After the menu was shown (Direct2D, DirectWrite and the font loaded, kept) | private 9.3 MB (9.2 to 9.5), private working set 6.3 MB; `--bare` 5.9 MB private |
| Opening the page's Poppins (two .woff2 files unpacked by DirectWrite), once | 13.9 ms (6.8 to 14.8) |
| The menu's first item drawn, after the right-click (the first menu: fonts included) | 30 ms (28 to 49); debug build 20 ms (18 to 24) |
| The main window open (a small page): processes, private all together | 7 (the app and 6 of WebView2), 103.2 MB (101.7 to 103.8); private working set 66.3 MB; the app itself 12.7 MB |
| Open to the page ready, first and second time | 1.08 s (0.60 to 1.42 s); 0.94 s (0.33 to 1.10 s). A quieter run of the debug build: 0.47 s and 0.34 s |
| After the web view was destroyed: one process | private 12.6 MB (12.3 to 12.9), private working set 8.7 MB |
| The web view destroyed to its last WebView2 process gone | 0.72 s (0.30 to 0.77 s); second round 0.72 s (0.34 to 1.10 s) |
| After giving the memory back (K32EmptyWorkingSet, 1.7.17's trim) | working set 0.5 MB, private working set 0.2 MB; private bytes unchanged |
| The menu at 125 % | 338 x 331 px (10 items), rows 8 px from each edge |

For comparison (research.md round 4, not measured here): the installed 1.7.17 in the tray, 278 MB private with Make
an EQ loaded; the Tauri trial's web view with its window open, 293 MB.

## What was found

1. **A desktop of its own has no notification area, and a stand-in shows exactly what the app hands Windows.**
   Windows sends a tray call to a window of class "Shell_TrayWnd" on the caller's desktop, the call that adds the
   icon with the program's full path after NOTIFYICONDATAW (measured). So tray checks run on a desktop of their own
   like S1's e2e runs, with the stand-in in place of Explorer (G5 can use it for e2e's "tray model", plan 4.1).
2. **1.7.17's tray, measured** (tests\qt.rs): NIM_ADD with NIF_MESSAGE, NIF_ICON, NIF_TIP, NIF_STATE and NIF_SHOWTIP,
   icon id 0, no GUID, then NIM_SETVERSION 4; a 25 px icon at 125 %; each balloon NIF_INFO | NIF_SHOWTIP with
   NIIF_USER | NIIF_LARGE_ICON, uTimeout 4000 and the icon's 256 px picture; the program's path as Python's.
   The Rust tray hands the same version, balloon flags, time, icon kind and size, and icon id; it leaves out
   NIF_STATE, which Qt adds to some calls (what Qt uses it for wasn't looked into).
3. **An icon is known to Windows by its program and its id**: Windows hands the taskbar the program's path when the
   icon is added (measured), and Windows 11 keeps the owner's choice to show an icon in the taskbar's corner by
   program and icon id (HKCU\Control Panel\NotifyIconSettings: from memory, not read). The new exe takes 1.7.17's
   launcher's path (plan 5.2) and the icon takes Qt's id 0, so that choice should carry over (an owner check after
   X1).
4. **With version 4 the plain tooltip needs NIF_SHOWTIP** (Microsoft's NOTIFYICONDATA notes, from memory); 1.7.17's
   Qt sets it when it adds the icon and changes its icon, tooltip or balloon (measured), and so does the Rust tray.
5. **Windows draws a menu's frame in its own grey**: a 1 px border of #a0a0a0, also in dark mode (measured in a
   picture). A hook on the tray thread (WH_CBT, only while the menu shows) catches the menu's window as Windows makes
   it and paints its frame (WM_NCPAINT, and WM_PRINT for the animation and the pictures): the page's --line round
   --menu. Windows 11 also accepted rounded corners and the border colour for it (DwmSetWindowAttribute answered yes);
   what Windows' compositor then draws (corners, border, shadow) isn't in a picture: the owner's look.
6. **Windows' own room inside a menu is 3 px** at 125 % (its 1 px border and 2 px; measured at each paint), where
   the page has 6 CSS px (1 px border, 5 px padding: 7.5 px at 125 %): the rows are moved in 5 px at the sides
   (drawn inset) and the first and last items are 5 px taller; the pictures show every row 8 px from the edges.
7. **Windows' menus stop on items that can't be chosen** (measured): the keys land on the device's heading (and
   "No active device"), drawn with no fill there; 1.7.17's Qt menu skips such items (Qt's rule, from memory), one
   Down fewer. Windows takes an item's first letter as its key when its words have no "&" (MSAA's shortcut "o",
   "t", "e"…; measured).
8. **A screen reader reads each owner-drawn item's words as handed to Windows** (MIIM_STRING with MFT_OWNERDRAW):
   "EQ off, to compare\tCtrl+Alt+Space" whole (the hotkey after a tab stays in the name), roles menu item and
   separator, and the states default, checked and unavailable as set (measured through MSAA); an "&" only when
   doubled (finding 18).
9. **The page's Poppins works in a native menu**: DirectWrite unpacks the page's .woff2 files itself
   (IDWriteFactory5::UnpackFontFile, Windows 10 1703 and later) into a font collection of the process: nothing
   installed. Direct2D draws in software (no graphics card: no driver cache, the same pictures every time).
10. **The tray's own drawing costs more memory than Tauri's runtime**: Direct2D, DirectWrite and the font add 3.5 MB
    private (one menu, `--bare`) to 6.8 MB (menus in light, dark and contrast: 9.3 against 2.5 MB) and keep it;
    Tauri with no window adds about 0.1 MB.
11. **A hotkey is the session's, not the desktop's**: a test build on a second desktop was refused the key the first
    had ("Hot key is already registered."; measured). So any copy that registers the app's keys, on any desktop,
    takes them from the owner's 1.7.17 or is refused them: test copies must register none (AUTOEQSTUDIO_NO_HOTKEYS,
    plan 4.2; R16's guard rule below). Windows' own detection of a key press can't be tried on a desktop that never
    gets the keys: WM_HOTKEY was posted as Windows posts it.
12. **Explorer starting again** ("TaskbarCreated" to the tray's window) puts the icon back with version 4 and its
    tooltip; **a tray that starts before the taskbar** (Windows' sign-in with `--tray`) is refused at first (no
    taskbar) and goes in at "TaskbarCreated" (both measured). That message is broadcast to top-level windows only, so
    the tray's window is a hidden top-level window, not a message-only one (Microsoft's docs, from memory).
13. **The order of DPI awareness matters**: a tray window made before anything sets the program's DPI awareness
    draws at 96 DPI with a 16 px icon (measured, S7_DPI=late), which Windows then stretches, its menu too (from
    memory); Tauri's later call still makes its own windows per monitor (measured). So main sets the process's
    awareness first, and the tray thread sets its own per-monitor context too.
14. **The web view's life works as T4 says**: no WebView2 process before Open; 6 with the window open; none left
    0.3 to 1.1 s after the destroy; made again on Open (faster: 0.33 s at best against 0.47 to 0.60 s). The app
    keeps about 3.3 MB more than before the window (12.6 against 9.3 MB: WebView2's loader and Tauri's window parts,
    by reasoning).
15. **Giving memory back still works** after a destroy: the working set falls to 0.5 MB (0.2 MB private); private
    bytes stay (only Windows' paging decides those).
16. **Older problems of 1.7.17 found** (reported, not changed): a device or profile name with an emoji at Windows'
    cut leaves half the emoji in the tooltip or a balloon (Qt cuts UTF-16 units: measured on all three fields); its
    tray icon is a 25 px picture at 125 %, which the taskbar shows at 20 px (from memory), so a little soft; a name
    with "&" loses it in the tray menu (Qt takes it as the mark of the item's key: QAction("R&B") is drawn and read
    "RB" with the B underlined, "Bass & Treble" read "Bass  Treble": the verifier's measurement in a copy).
17. **The playing device can change while the menu is open, so a choice names its device and profile.** The state
    reaches the tray thread inside the menu's loop (measured: the tooltip changed with the menu still open, still
    showing the first device's items). A choice by its place in the list set the new device's EQ: a click on the
    FiiO's "Truthear GATe (HMS II.3)" after "Speakers (Realtek)" started playing gave the balloon "Speakers
    (Realtek)" / "EQ: Speaker EQ B", and with a profile gone the tooltip said "EQ off" under the blue icon
    (measured before the fix: the verifier's finding). 1.7.17's build_menu ties each item to the device's key and
    the profile's id, so its click sets the EQ shown; menu::Action::Choose now names both: the FiiO gets its EQ and
    the balloon says the FiiO, the playing device keeps its own, and a choice whose profile went changes nothing
    and says nothing (tests\tray.rs's bare run).
18. **Windows takes a single "&" in an item's words as the mark of its key**, owner-drawn or not: a screen reader read
    "R&B Headphones" as "RB Headphones" and "Bass & Treble" as "Bass  Treble", and Space became the key of "Bass &
    Treble" (measured before the fix). reader_text doubles each "&": read as drawn, and each item's key is its first
    letter again. The drawn words never had the problem (draw.rs draws item.text).
19. **Windows fades a menu in as a layered window** (WS_EX_LAYERED, 120 to 170 ms after the right-click; Windows'
    menu fade on: measured). A picture taken in that time usually matches the settled menu, but in 2 of 37 runs it
    held pixels that no item drew (a band of the menu, and words from no window of the run, in place of its top and
    frame), so the frame's check failed. The checks now take a picture only once the window is no longer layered
    (then 15 runs of 15 passed). What the owner sees isn't affected: Windows' own fade.

## Rules for R16, R17 and G5

### R17 (winsys part 2: the tray)

1. Take `src\tray.rs` with its parts (menu.rs, draw.rs, font.rs, frame.rs, theme.rs, words.rs) into
   `rust\winsys\src\tray.rs` with its parts as submodules in `rust\winsys\src\tray\` (a folder R17's files don't
   name yet: below), with their tests. The icon is G5's recorded pictures
   (blue and grey, 16 to 256 px), not src\icon.rs's drawing (a stand-in for the spike).
2. One thread of its own: `SetThreadDpiAwarenessContext(PER_MONITOR_AWARE_V2)` first, then a hidden **top-level**
   window (WS_POPUP, WS_EX_TOOLWINDOW; never message-only); its loop serves the icon, the menu and the hotkeys. The
   app talks to it by posted messages and shared state; it answers through a channel. It never waits on Tauri.
3. The icon: NIM_ADD with NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP, **icon id 0** (1.7.17's), no GUID, then
   NIM_SETVERSION 4. A refused NIM_ADD is not an error: the icon goes in at "TaskbarCreated"
   (RegisterWindowMessage), which also re-adds it whenever Explorer starts again. NIM_DELETE at quit (SH-ST-21).
4. Sizes: the tray icon at `GetSystemMetricsForDpi(SM_CXSMICON, GetDpiForWindow(tray window))`; the balloon icon the
   256 px picture. Words: tooltip 127, balloon title 63, text 255 UTF-16 units, cut at a code point's end
   (words::cut: never half of a UTF-16 pair; an emoji of several code points can still lose its end, "Not tried,
   and limits").
5. Balloons: NIM_MODIFY with NIF_INFO | NIF_SHOWTIP, NIIF_USER | NIIF_LARGE_ICON, uTimeout 4000 (1.7.17's; Windows
   decides the time itself since Vista: from memory). The words are 1.7.17's (SH-TR-03, 13 to 16, SH-HK-04, 05,
   SW-079 to 082); which ones show with notifications off stays as today (R26b).
6. Clicks (version 4): NIN_SELECT and NIN_KEYSELECT show the window; WM_CONTEXTMENU opens the menu at the point in
   wParam (signed 16-bit x and y).
7. The menu: built anew at each opening from studio's state (menu::items, words as 1.7.17's with "Add a profile"
   without "…", the owner's chosen change). Items MFT_OWNERDRAW with their words as MIIM_STRING (Item::reader_text:
   the hotkey after a tab, each "&" doubled), MFS_DEFAULT on Open, MFS_CHECKED on the EQ in use and on "EQ off, to
   compare" while off, MFS_DISABLED on the heading and "No active device"; MENUINFO's background in --menu and
   MNS_NOCHECK. **A choice names the device and the profile the menu showed** (Action::Choose: the device's key and
   the profile's id; "Add a profile" names its device): studio applies it to that device even when another one
   plays by then, ignores it when that device or profile is gone (switcher's set_active; an EQ off to compare still
   ends), and the balloon says that device (1.7.17's set_active_profile). "EQ off, to compare" acts on the device
   playing at the click, as the on/off hotkey (1.7.17's). Before TrackPopupMenuEx
   (TPM_RETURNCMD | TPM_RIGHTBUTTON, right-aligned when SM_MENUDROPALIGNMENT says so): SetForegroundWindow on the
   tray's window, and WM_NULL posted after (Microsoft's TrackPopupMenu notes). The frame hook (frame.rs) only while
   the menu shows. The room: frame.rs and tray.rs measure Windows' own room at each paint and make it up to the
   page's 6 CSS px.
8. The look: draw.rs's sizes and theme.rs's colours (light, dark by AppsUseLightTheme at each opening; a contrast
   theme by Windows' system colours, as the page's forced-colors block). Fonts: the page's Poppins Regular and
   SemiBold. **The rules crate forbids including files from outside a crate** (G1), so winsys keeps its own copy
   of the two .woff2 files and OFL.txt (or the main session lets `rules` allow web\src\theme\fonts). Segoe UI when
   DirectWrite can't open them.
9. Checks: the menu's model, words and cuts as unit tests (as here); the live tray against the stand-in taskbar on a
   desktop of its own (tests\common: Desktop, Shell, Run, walk for the keys, faded_in before a picture), skipped
   with its reason where no desktop can be made, with a state changed while the menu is open and names with "&"
   (tests\tray.rs). The Python checks R17 ports (test_window_rules.py's tray checks, test_app.py's heading,
   test_onoff_hotkey.py's tray item) keep their names; "the tray marks its EQ with a dot" becomes the tick (plan 6.2,
   I3 q17).

### R16 (winsys part 1: the hotkeys and the rest)

1. The hotkeys live on R17's tray window (one hidden window): RegisterHotKey with MOD_NOREPEAT, ids 1 (next EQ) and 2
   (on/off); WM_HOTKEY goes to the app through the tray's channel.
2. **A hotkey is the whole session's** (finding 11). While base's guard is on (a test binary, or
   AUTOEQSTUDIO_TEST_ROOTS), winsys registers no key from the settings at all; a test registers only keys of F13 to
   F24 (as hotkey::test_key), never Ctrl+Alt+E or Ctrl+Alt+Space (the owner's 1.7.17 holds them). Test the refusal on
   the key text alone, never by registering a real key. AUTOEQSTUDIO_NO_HOTKEYS=1 stays for the e2e copies.
3. The AppUserModelID is set before any window of the program (SetCurrentProcessExplicitAppUserModelID; read back
   in tests): the app's from base::Places, a test one for test copies.

### G5 (the app skeleton) and W1

1. main.rs, in S5's order (the start options, a second start's "show", the log, the server, the mutex, the
   AppUserModelID: before any window), then `SetProcessDpiAwarenessContext(PER_MONITOR_AWARE_V2)` (as tao does, but
   before any window of the program's), then the tray thread (winsys, R17), then Tauri. With `--tray` no window is
   made: Tauri runs with none. `RunEvent::ExitRequested { code: None }` → `prevent_exit()`; Exit from the tray →
   `app.exit(0)`; `RunEvent::Exit` → the tray stops (NIM_DELETE), the hotkeys go.
2. The main window is made on Open (hidden until its page says ready, plan 1.4); close hides it and starts a 30 s
   timer; Open within those 30 s cancels it (the spike counts shows and hides: a destroy waits only for its own hide);
   then `destroy()` and its web view and WebView2's processes go; Open makes it again.
3. **TS-A163's successor (test_light becomes the tray's budget test), proposed from these numbers**, on the release
   test build started with `--tray` on a desktop of its own, measured from outside: one process and private bytes
   under 20 MB once its icon is in (S7: 2.5 MB with nothing of the app's own loaded, so room for the switcher, the
   poll and studio's state; 9.3 MB after the menu's drawing loaded); after the main window opened and closed, no
   WebView2 process 2 s × time factor after the destroy, and private bytes under 30 MB (S7: 12.6 MB); after the
   trim, a private working set under 5 MB (S7: 0.2 MB). The main session and the owner set the final numbers
   (plan 4.4) after G5 measures the real app.
4. The e2e harness can put the stand-in taskbar (tests\common's Shell) on its test desktop: the tray's calls become
   checkable, and clicks and menus can be sent the way Windows sends them (keys one Down at a time, each waited out
   as tests\common's walk does; a menu's picture only after its fade, finding 19).

## The owner's look (not run here)

`look.ps1` (in this folder) shows the test tray on the owner's own screen: `s7-tray --look`, the release build (it
builds it first if missing: a few minutes), with the AppUserModelID "AutoEQStudio.S7Test.Look", demo J's device and
EQs, no hotkey, no window, and "AutoEQ Studio (test)" as the tooltip's first line so it can't be mistaken for the
running 1.7.17's icon. The main session asks the owner first: it puts an icon in the taskbar and a balloon may play
Windows' sound. The script prints the steps:

1. Point at the test icon (perhaps behind the arrow by the clock): the tooltip shows the device and its EQ.
2. Right-click it: the menu in the demos' look; move the pointer over the items and try the arrow keys.
3. Choose "Truthear GATe (HMS II.3)": a notification says the new EQ (it may play Windows' sound).
4. Right-click again and choose "EQ off, to compare": the icon turns grey and a notification says so; right-click
   once more: the item is ticked, the tick after the hotkey's words.
5. "Open AutoEQ Studio" does nothing in the look (no window).
6. "Exit AutoEQ Studio" ends it.

What to look at: the menu's corners, border and shadow (Windows' compositor: no picture here could show them), the
font and sizes beside demo J's tray menu, the heading's gray, the tick and the hotkey column, the light and dark
looks (`-Mode light`, `-Mode dark`, or Windows' own), the notification's look, its header (a test AppUserModelID with
no Start menu shortcut may show the program's name rather than "AutoEQ Studio": from memory; the installed app has
its shortcut with the real one, plan 5.2), its sound and how long it stays.

What Windows keeps afterwards (from memory, not looked at): an entry for the test program's icon in the taskbar's
settings (Settings › Personalization › Taskbar › Other system tray icons; HKCU\Control Panel\NotifyIconSettings), and
for its notifications (Settings › System › Notifications; HKCU\Software\Microsoft\Windows\CurrentVersion\Notifications\
Settings\AutoEQStudio.S7Test.Look), plus the notifications themselves in the notification centre until dismissed. All
are harmless; the main session can list and remove them with the owner's yes.

## Not tried, and limits

- Everything Explorer does with the calls: the icon in the real taskbar, the tooltip's look and line breaks, the
  balloon as a notification (header, sound, time, Focus assist), the menu's compositor effects (rounded corners,
  border, shadow), Win+B and Enter on the icon (NIN_KEYSELECT was sent as Windows sends it). The owner's look covers
  the ones a person can see.
- A real key press for a hotkey (a desktop of its own never gets the keys): WM_HOTKEY was posted as Windows posts it.
- One screen and one scaling (125 %): two monitors with different DPI, 100 % and 150 % weren't tried; draw.rs scales
  every size by the menu's monitor, and Windows' own room is measured at each paint.
- Windows 10: not tried (no DWM corners there; DirectWrite's .woff2 unpacking needs 1703 or later).
- A real contrast theme: the contrast look was drawn with the system colours of the current (non-contrast) theme,
  as a contrast theme supplies them (Windows' settings were not changed).
- The main window's page is a small test page, not the app's: the window's 103 MB is WebView2's floor, not the
  app's (G5 measures the real page).
- The real 30 s: the checks wait 1.5 s; the timer is the same code.
- Emoji of several code points: words::cut keeps whole code points, not whole emoji. At the cut a flag can keep its
  first regional letter alone, a family joined by U+200D its first person (with or without the joiner), a skin
  tone or a keycap its base (measured: words.rs's tests). Whole ones need grapheme clusters (Unicode's UAX #29):
  unicode-segmentation 1.14.0 comes into this spike's lock through Tauri, but plan 1.3 lists no such crate for
  winsys: the main session's call. Rare: such an emoji must sit exactly at the 127th, 63rd or 255th unit.
- Once, while other agents built (tests\tray.rs took 24 s, not 9), a menu's first item wasn't drawn within 10 s of
  the right-click (the choice made in it still worked); not seen in the 27 runs after. Not explained: two guesses
  were tried and ruled out (two menus opening at once on two desktops; a menu opened right after a choice, while
  Windows fades the chosen item out: every menu drawn in 6 to 37 ms). The check's note now lists what the test
  build said in that time.

## Changes the plan needs (for the main session)

- 1.3: winsys needs `windows-numerics` 0.101.0 (a part of windows 0.101.0: Direct2D's matrices and points), and
  windows' features for the tray: Win32_Foundation, Win32_Graphics_Direct2D, Win32_Graphics_Direct2D_Common,
  Win32_Graphics_DirectWrite, Win32_Graphics_Dwm, Win32_Graphics_Dxgi_Common, Win32_Graphics_Gdi,
  Win32_System_LibraryLoader, Win32_System_ProcessStatus (the trim), Win32_System_Registry (the app mode, read
  only), Win32_UI_Accessibility (the contrast theme), Win32_UI_Controls (owner-draw), Win32_UI_HiDpi,
  Win32_UI_Input_KeyboardAndMouse (hotkeys), Win32_UI_Shell, Win32_UI_WindowsAndMessaging; Win32_Storage_Xps for
  pictures in its tests; Win32_System_Com (the AppUserModelID read back) and Win32_System_StationsAndDesktops (the
  desktop guard) serve the spike's own checks. Tauri 2.13.1 is needed only by the app crate (the window's web
  view): the tray uses none of it.
- 3.5, R17: its files include `rust\winsys\src\tray\` (the tray's parts).
- 1.3 or G1's rules: the page's Poppins files for winsys (rule 8 for R17).
- 4.2, the guard: "hotkeys: a key is the whole session's (measured, S7): winsys registers none from the settings
  while the guard is on". 4.1: the stand-in taskbar as e2e's tray model.
- 6.2, I3 q20 and I7 q17: the balloons are 1.7.17's call for call; "4 s" is what the app asks, Windows decides
  (from memory).
- 6.2, I3 q28: measured: 127 UTF-16 units, cut at a code point's end (never half of a UTF-16 pair). Whole emoji of
  several code points only with grapheme clusters (1.3: a crate for winsys, if the main session wants it).
- 3.9 for R26b: a tray choice names its device and profile (rule 7 for R17); studio applies it as switcher's
  set_active(key, pid), to that device.
- TS-A163 / TS-Q06: the proposed budget (rule 3 for G5).
- 3.9: this file's rules for R16, R17, G5 and W1; and finding 7 (the keys stop on the heading) for W2's and X3's
  lists of differences from 1.7.17.

## Inventory lines this decides (built by R16, R17, G5 and W1)

SH-TR-01 to 17 (the mechanism; the switcher's words are R17's and R26b's), SH-HK-01 to 09 in part (the keys on the
hidden window: R16), SH-ST-06 (`--tray`: no window), SH-ST-10 (the AppUserModelID, set first), SH-ST-15 (running
with no window), SH-PL-01 (nothing of Make an EQ or of a web view while only the tray runs: T4), SH-PL-06 and SW-096
(the trim), SH-IC-01 (the icon: G5's pictures at the tray's size), SW-077 to 082 (R17), TS-A163 and TS-Q06 (the
budget), plan 6.2's I3 q17 (the tick at the right), I3 q20 and I7 q17 (the balloons), I3 q28 (127 units), I1 q14,
I3 q21, q22, I6 q15 and I8 q6 (T4: measured).

What these checks can't show, and who shows it: the look in the real taskbar and the notification (the owner's look),
a real hotkey press (W1's test build, an owner check), the notification-area choice carried over from 1.7.17
(after X1, an owner check).

## Files

- `src\tray.rs` the tray thread; `src\menu.rs` the menu's model; `src\draw.rs` the items' drawing; `src\font.rs`
  Poppins through DirectWrite; `src\frame.rs` the menu's frame; `src\theme.rs` the colours; `src\words.rs` the words
  and cuts; `src\icon.rs` the spike's icon; `src\hotkey.rs` test keys; `src\guard.rs` the desktop and name guards;
  `src\mem.rs` memory numbers; `src\png.rs` pictures; `src\main.rs` the test build.
- `tests\common\mod.rs` the kit (desktop, job, stand-in taskbar, the menu read back, the key walk, the watch);
  `tests\tray.rs` the main, bare and late runs (22 tests); `tests\qt.rs` against 1.7.17's tray (5);
  `tests\hotkeys.rs` (1); `tests\look.rs` (1); `tests\icon_file.rs` (1); `python\qt_tray.py` 1.7.17's tray on a copy.
- `look.ps1` the owner's look; `examples\write_icon.rs`; `icons\icon.ico`; `page\`; `Cargo.toml`, `Cargo.lock`,
  `build.rs`, `tauri.conf.json`, `capabilities\`, `rustfmt.toml`.
