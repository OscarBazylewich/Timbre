// The app's shell on its test build (plan 3.4, G5): the hidden start and the page that says ready, every folder in the
// session, the log's start line, a window that blocks the others opening and closing, Help over it, a message between
// windows, what Windows is told at each place of the main window (the Tauri trial's 13 checks), the window menu on a
// right-click of the title bar and on Alt+Space, the focus ring while another program is in use, what another program
// sees of the app (its mutex, its DPI awareness), and the end. One start of the test build for the file.

import { type ChildProcessWithoutNullStreams, spawn } from "node:child_process";
import { createInterface } from "node:readline";
import { after, before, describe, it } from "node:test";
import type { Page } from "playwright";
import { Checks, type Ended, Run, TIME_FACTOR, endChecks, heard, inside, listen, within } from "./harness.mts";

// What OtherProgram does on the run's own desktop, never the owner's: a posted key carries no "Alt is held", which the
// browser asks Windows for, so the program shares the input of the browser's thread for that moment
// (spikes\S2-webview2\DECISION.md); and it only makes a window the active one of the app's threads
// (SetActiveWindow), never the PC's foreground window.
const WINDOWS_CALLS = `
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;
public static class Other {
  delegate bool Each(IntPtr h, IntPtr l);
  [StructLayout(LayoutKind.Sequential)] struct Gui { public int size, flags; public IntPtr active, focus, capture, menu, moving, caret; public int l, t, r, b; }
  [StructLayout(LayoutKind.Sequential)] struct Msg { public IntPtr h; public uint m; public IntPtr w, l; public uint time; public int x, y; }
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr OpenDesktopW(string name, uint flags, bool inherit, uint access);
  [DllImport("user32.dll")] static extern bool SetThreadDesktop(IntPtr d);
  [DllImport("user32.dll")] static extern bool EnumWindows(Each f, IntPtr l);
  [DllImport("user32.dll")] static extern bool EnumChildWindows(IntPtr h, Each f, IntPtr l);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out int pid);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] static extern bool GetGUIThreadInfo(uint thread, ref Gui g);
  [DllImport("user32.dll")] static extern bool AttachThreadInput(uint a, uint b, bool on);
  [DllImport("user32.dll")] static extern bool GetKeyboardState(byte[] s);
  [DllImport("user32.dll")] static extern bool SetKeyboardState(byte[] s);
  [DllImport("user32.dll")] static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] static extern bool PeekMessageW(out Msg m, IntPtr h, uint a, uint b, uint remove);
  [DllImport("user32.dll")] static extern IntPtr DispatchMessageW(ref Msg m);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr CreateWindowExW(uint ex, string c, string t, uint style, int x, int y, int w, int h, IntPtr p, IntPtr menu, IntPtr module, IntPtr more);
  [DllImport("user32.dll")] static extern bool ShowWindow(IntPtr h, int how);
  [DllImport("user32.dll")] static extern bool DestroyWindow(IntPtr h);
  [DllImport("user32.dll")] static extern IntPtr SetActiveWindow(IntPtr h);
  [DllImport("user32.dll")] static extern IntPtr GetDpiAwarenessContextForProcess(IntPtr p);
  [DllImport("user32.dll")] static extern bool AreDpiAwarenessContextsEqual(IntPtr a, IntPtr b);
  [DllImport("user32.dll")] static extern int GetAwarenessFromDpiAwarenessContext(IntPtr c);
  [DllImport("kernel32.dll")] static extern uint GetCurrentThreadId();
  [DllImport("kernel32.dll")] static extern bool DuplicateHandle(IntPtr of, IntPtr h, IntPtr to, out IntPtr copy, uint access, bool inherit, uint options);
  [DllImport("kernelbase.dll")] static extern bool CompareObjectHandles(IntPtr a, IntPtr b);
  [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr h);

  static List<IntPtr> Windows(int pid, string kind) {
    var found = new List<IntPtr>();
    Each each = (h, l) => {
      int of;
      var name = new StringBuilder(99);
      GetWindowThreadProcessId(h, out of);
      GetClassNameW(h, name, 99);
      if (of == pid && IsWindowVisible(h) && (kind == "" || name.ToString() == kind)) found.Add(h);
      return true;
    };
    EnumWindows(each, IntPtr.Zero);
    return found;
  }

  // The thread that the keys of the app's web views come in on.
  static uint Browser(int pid) {
    uint thread = 0;
    foreach (var top in Windows(pid, "")) {
      EnumChildWindows(top, (h, l) => {
        int of;
        var name = new StringBuilder(99);
        GetClassNameW(h, name, 99);
        if (name.ToString() == "Chrome_RenderWidgetHostHWND") thread = GetWindowThreadProcessId(h, out of);
        return thread == 0;
      }, IntPtr.Zero);
    }
    return thread;
  }

  // Work on the run's desktop, on a thread of its own that shares the input of the app's windows.
  static void There(string desktop, int pid, Action<string> say, Action<uint> work) {
    new Thread(() => {
      try {
        if (!desktop.StartsWith("aeq-e2e-") || !SetThreadDesktop(OpenDesktopW(desktop, 0, false, 0x1FF))) { say("not on the run's desktop"); return; }
        Msg m;
        PeekMessageW(out m, IntPtr.Zero, 0, 0, 0);
        uint browser = Browser(pid), me = GetCurrentThreadId();
        if (browser == 0 || !AttachThreadInput(me, browser, true)) { say("no web view's thread to share input with"); return; }
        try { work(browser); } finally { AttachThreadInput(me, browser, false); }
      } catch (Exception e) { say(e.Message); }
    }) { IsBackground = true }.Start();
  }

  public static string AltSpace(string desktop, int pid) {
    var done = new System.Collections.Concurrent.BlockingCollection<string>();
    There(desktop, pid, done.Add, (browser) => {
      var g = new Gui { size = Marshal.SizeOf(typeof(Gui)) };
      GetGUIThreadInfo(browser, ref g);
      byte[] before = new byte[256];
      GetKeyboardState(before);
      byte[] held = (byte[])before.Clone();
      held[0x12] |= 0x80;
      held[0xA4] |= 0x80;
      SetKeyboardState(held);
      // (WM_SYSKEYDOWN of Space: its scan code, and Alt held)
      bool posted = PostMessageW(g.focus, 0x104, (IntPtr)0x20, (IntPtr)(1 | 0x39 << 16 | 1 << 29));
      int menus = 0;
      for (int i = 0; i < 2000 && menus == 0; i++) { Thread.Sleep(5); menus = Windows(pid, "#32768").Count; }
      SetKeyboardState(before);
      var kind = new StringBuilder(99);
      GetClassNameW(g.focus, kind, 99);
      done.Add(posted ? "menus: " + menus + ", the key sent to " + kind : "no window has the keyboard");
    });
    return done.Take();
  }

  static volatile bool away;
  public static string Away(string desktop, int pid) {
    var done = new System.Collections.Concurrent.BlockingCollection<string>();
    away = true;
    There(desktop, pid, done.Add, (browser) => {
      IntPtr h = CreateWindowExW(0, "Static", "Another program", 0x80000000, 0, 0, 200, 100, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero);
      ShowWindow(h, 8);
      SetActiveWindow(h);
      done.Add("away");
      Msg m;
      while (away) { while (PeekMessageW(out m, IntPtr.Zero, 0, 0, 1)) DispatchMessageW(ref m); Thread.Sleep(2); }
      DestroyWindow(h);
    });
    return done.Take();
  }
  public static string Back() { away = false; return "back"; }

  public static string Dpi(int pid) {
    var c = GetDpiAwarenessContextForProcess(System.Diagnostics.Process.GetProcessById(pid).Handle);
    return AreDpiAwarenessContextsEqual(c, (IntPtr)(-4)) ? "per monitor, version 2" : "awareness " + GetAwarenessFromDpiAwarenessContext(c);
  }

  // Found by its name as Setup finds it, and among the app's own handles: the e2e files run side by side, and every
  // test build's mutex has the same name.
  public static string Mutex(string name, int pid) {
    Mutex m;
    if (!System.Threading.Mutex.TryOpenExisting(name, out m)) return "none";
    using (m) {
      IntPtr app = System.Diagnostics.Process.GetProcessById(pid).Handle, copy;
      for (int h = 4; h < 0x10000; h += 4) {
        if (!DuplicateHandle(app, (IntPtr)h, (IntPtr)(-1), out copy, 0, false, 2)) continue;
        bool same = CompareObjectHandles(copy, m.SafeWaitHandle.DangerousGetHandle());
        CloseHandle(copy);
        if (same) return "held by the app";
      }
    }
    return "held by another program";
  }
}`;

/** Another program on this PC (Windows PowerShell), for what only one can see of the app, or do to it: a question a
 * line, an answer a line. */
class OtherProgram {
  private readonly child: ChildProcessWithoutNullStreams;
  private readonly answers: AsyncIterator<string>;

  constructor() {
    const script = `$ProgressPreference = 'SilentlyContinue'
$ErrorActionPreference = 'Stop'
try { Add-Type -TypeDefinition '${WINDOWS_CALLS.replaceAll("'", "''")}' } catch { [Console]::WriteLine("$_"); exit 1 }
while ($null -ne ($line = [Console]::In.ReadLine())) {
  $asked = $line.Split(' ')
  $what = $asked[0]
  try { [Console]::WriteLine([Other]::$what.Invoke([object[]]@($asked | Select-Object -Skip 1))) } catch { [Console]::WriteLine("$_") }
}`;
    this.child = spawn("powershell.exe", ["-NoProfile", "-NonInteractive", "-Command", script], { windowsHide: true });
    this.answers = createInterface({ input: this.child.stdout })[Symbol.asyncIterator]();
  }

  async ask(what: "AltSpace" | "Away" | "Back" | "Dpi" | "Mutex", ...rest: (string | number)[]): Promise<string> {
    this.child.stdin.write(`${[what, ...rest].join(" ")}\n`);
    // (its first answer waits for its C# to be compiled: 1 s alone, more beside all the other tests)
    const said = await within(`the other program's ${what}`, 60_000 * TIME_FACTOR, this.answers.next());
    return said.done ? "the other program ended" : said.value;
  }

  end(): void {
    this.child.stdin.end();
  }
}

let run: Run;
let main: Page;
let other: OtherProgram;

before(async () => {
  other = new OtherProgram();
  run = await Run.start();
  main = await run.window("main");
});

after(async () => {
  await run?.stop();
  other?.end();
});

/** Waits until `ok` holds for what `get` gives (asked every 10 ms, up to `ms`), and gives the last one. */
async function poll<T>(get: () => Promise<T>, ok: (v: T) => boolean, ms = 5_000 * TIME_FACTOR): Promise<T> {
  const deadline = performance.now() + ms;
  for (;;) {
    const v = await get();
    if (ok(v) || performance.now() > deadline) return v;
    await new Promise((r) => setTimeout(r, 10));
  }
}

describe("the shell", () => {
  it("the hidden test build starts and its page says ready", async () => {
    const c = new Checks("shell: the hidden test build starts and its page says ready");
    const w = await run.until((x) => !!x.windows.main?.shown);
    const m = w.windows.main;
    c.check(
      "e2e: the test build starts on a desktop of its own (Windows refuses input sent from it), its main page says \
ready, and the window shows there",
      run.first.input_refused_error === 5 && !!m?.shown && w.desktop !== w.input_desktop && w.desktop.startsWith("aeq-e2e-"),
      { first: run.first, desktop: w.desktop, input: w.input_desktop, shown: m?.shown },
    );
    console.log(`start to the main page ready: ${Math.round(run.startMs)} ms (WebView2 ${run.first.webview2})`);
    c.check(
      "SH-WN-01: the main window is titled AutoEQ Studio, has a taskbar button, no owner and no Windows title bar \
buttons of its own (the page draws them), and opens within the screen's free room",
      m?.title === "AutoEQ Studio" && m.taskbar_button && m.owner === "" && m.frame_inside_area && m.shown_without_ready === false,
      m,
    );
    const fit = m?.fit;
    c.check(
      "SH-WP-01: the main window opens at fit_to_screen's size for its monitor (1200 x 760 where there is room)",
      !!fit && Math.abs(m.inner[0] - fit.open[0]) <= 1 && Math.abs(m.inner[1] - fit.open[1]) <= 1 && fit.open[0] <= 1200,
      { inner: m?.inner, fit },
    );
    c.done();
  });

  it("every folder of the test build is in its session", async () => {
    const c = new Checks("shell: every folder of the test build is in its session");
    const p = await run.call<Record<string, unknown>>("places");
    const folders = ["program", "data", "log", "settings", "root", "default_files", "cache", "downloads", "eq_switcher_settings", "temp", "webview"];
    const outside = folders.filter((k) => !inside(String(p[k]), run.session));
    const apo = p.apo as [string, string] | null;
    c.check(
      "TS-B19: the test build's data, your files, Documents, EQ Switcher's settings, Equalizer APO's config folder, \
downloads, caches and TEMP are all inside its session",
      outside.length === 0 && !!apo && inside(apo[1], run.session),
      { outside, p },
    );
    c.check(
      "TS-B20: the test build's WebView2 profile is inside its session (its own data folder's WebView2)",
      inside(String(p.webview), run.session) && String(p.webview).endsWith("\\data\\WebView2"),
      p.webview,
    );
    c.check(
      "SH-ST-04, SH-ST-10, TS-T09: the test build runs under its own names: a test channel, the test build's mutex, \
the test app id (Windows has it as the process's own), never 1.7.17's",
      p.test_build === true &&
        /^AutoEQStudio-.+-test[0-9a-f]{8}$/.test(String(p.channel)) &&
        p.mutex === "AutoEQStudioRunning-test" &&
        p.app_id === "AutoEQStudio.AutoEQStudioTest" &&
        p.app_id_set === p.app_id,
      p,
    );
    const held = await other.ask("Mutex", String(p.mutex), run.first.pid ?? 0);
    c.check(
      "SH-ST-05: while the app runs it holds its mutex, and another program (the installer) finds it by that name",
      held === "held by the app",
      held,
    );
    const dpi = await other.ask("Dpi", run.first.pid ?? 0);
    c.check(
      "SH-TB-14, TS-A174: Windows has the app as one that draws each window at its own monitor's scale (per monitor, \
version 2), so it never stretches a window",
      dpi === "per monitor, version 2",
      dpi,
    );
    const log = run.appLog();
    const apoFolder = apo ? apo[1] : "";
    c.check(
      "SH-ST-11, SH-ST-12: the log is app.log in the data folder, each line stamped with the time; its start line \
says the version, from its folder, and APO's config folder",
      log.some((l) => /^AutoEQ Studio \d+\.\d+\.\d+ started \(from its folder; APO config folder: (.+)\)$/.test(l) && l.endsWith(`${apoFolder})`)),
      log,
    );
    c.done();
  });

  it("a window that blocks the others opens over the main window and closes", async () => {
    const c = new Checks("shell: a window that blocks the others opens over the main window and closes");
    const answer = await run.invoke(main, "win_open", { args: { label: "find", args: { kind: "target" } } });
    const find = await run.window("find");
    const w = await run.until((x) => x.active === "find" && !x.windows.main?.enabled);
    const f = w.windows.find;
    c.check(
      "EW-F02: Find opens over the main window, owned by it, and the main window waits (takes no input) while it is open",
      answer === "made" && !!f?.shown && f.enabled && f.owner === "main" && w.windows.main?.enabled === false && w.stack.join() === "find",
      { answer, w },
    );
    c.check(
      "S6: a window that blocks the others has no taskbar button and only the ✕ (no minimize or maximize), and its \
title is today's words",
      !!f && !f.taskbar_button && !f.minimize_box && !f.maximize_box && f.title === "Find a target",
      f,
    );
    const args = await run.invoke(find, "win_args", { args: {} });
    c.check("plan 2.10: a window gets what it was opened with (win_args)", JSON.stringify(args) === JSON.stringify({ kind: "target" }), args);
    const again = await run.invoke(main, "win_open", { args: { label: "find" } }).catch((e) => e);
    c.check("S6: a second request for an open window brings it to the front and makes nothing new", again === "in front", again);

    // Help over Find (GH-H15), then closed
    const help = await run.invoke(find, "help_open", { args: { entry: "set-pk-f-sure" } });
    await run.window("help");
    const h = await run.until((x) => x.windows.help?.shown === true && x.active === "help");
    c.check(
      "GH-H15: Help asked for from Find goes over Find (owned by it), with a taskbar button of its own, and Find and \
the main window wait",
      help === "made" &&
        h.windows.help?.owner === "find" &&
        h.windows.help.taskbar_button &&
        h.windows.find?.enabled === false &&
        h.windows.main?.enabled === false,
      h,
    );
    await run.call("post_close", { label: "help" });
    const back = await run.until((x) => x.windows.help?.shown === false && x.windows.find?.enabled === true && x.active === "find");
    c.check(
      "GH-H16: Help's ✕ hides it (one Help for the app); Find takes input again and has the activation",
      back.windows.help?.shown === false && back.windows.find?.enabled === true && back.active === "find" && back.windows.main?.enabled === false,
      back,
    );

    // a message from Find to the main window (plan 2.10)
    await listen(main, "told");
    await run.invoke(find, "win_tell", { args: { to: "main", message: { type: "SettingsChanged" } } });
    const told = await poll(() => heard(main, "told"), (t) => t.length > 0);
    c.check(
      "plan 2.10: win_tell gives the main window's page the told event, from the window that asked",
      JSON.stringify(told) === JSON.stringify([{ from: "find", message: { type: "SettingsChanged" } }]),
      told,
    );

    await run.fire(find, "win_close", { args: {} });
    const closed = await run.until((x) => !x.windows.find && x.windows.main?.enabled === true && x.active === "main");
    const pageGone = await poll(() => run.isOpen("find"), (open) => !open);
    c.check(
      "EW-F02: closed, Find and its page go; the main window takes input again and has the activation",
      !closed.windows.find && closed.windows.main?.enabled === true && closed.active === "main" && !pageGone && closed.stack.length === 0,
      closed,
    );
    c.done();
  });

  it("Windows is told the title bar's parts and the window's edges (the Tauri trial's check)", async () => {
    const c = new Checks("shell: Windows is told the title bar's parts and the window's edges");
    const parts = await main.evaluate(() => {
      const mid = (part: Element) => {
        const r = part.getBoundingClientRect();
        return [r.left + r.width / 2, r.top + r.height / 2];
      };
      const named = (name: string) => document.querySelector(`.topbar button[aria-label="${name}"]`) as Element;
      const [tab] = document.querySelectorAll(".topbar [role='tab']");
      const [tabs, end] = [".topbar .nav", ".topbar .end"].map((s) => (document.querySelector(s) as Element).getBoundingClientRect());
      return {
        points: {
          "empty part of the bar": [(tabs.right + end.left) / 2, 24],
          "the app's name": mid(document.querySelector(".topbar .brand") as Element),
          "a tab (Make an EQ)": mid(tab),
          "minimize button": mid(named("Minimize")),
          "maximize button": mid(named("Maximize")),
          "close button": mid(named("Close")),
          "the page's middle": [innerWidth / 2, innerHeight / 2],
        },
      };
    });
    // (WebView2 makes its drag regions' windows when the page's layout is drawn: the bar's region is in once
    // Windows answers "title bar" over it)
    const points = Object.entries(parts.points).map(([name, [x, y]]) => [name, x, y]);
    const want: Record<string, number> = {
      "empty part of the bar": 2,
      "the app's name": 2,
      "a tab (Make an EQ)": 1,
      "minimize button": 1,
      "maximize button": 9,
      "close button": 1,
      "the page's middle": 1,
      "left edge": 10,
      "right edge": 11,
      "top edge": 12,
      "bottom edge": 15,
      "bottom-right corner": 17,
      "top-left corner": 13,
    };
    type Hits = Record<string, { answer: number | null; by: string | null }>;
    const hits = await poll(
      () => run.call<Hits>("hit_test", { label: "main", points }),
      (h) => Object.entries(want).every(([k, v]) => h[k]?.answer === v),
      3_000 * TIME_FACTOR,
    );
    const wrong = Object.entries(want).filter(([k, v]) => hits[k]?.answer !== v).map(([k, v]) => `${k}: ${hits[k]?.answer} by ${hits[k]?.by}, not ${v}`);
    c.check(
      "SH-TB-06, SH-TB-08, SH-TB-09, TS-A174: Windows is told the title bar where the page drags (the empty bar, the \
name), the maximize button over Maximize (Snap layouts), the page at its own controls, and the frame at each edge and \
corner: 13 of 13 as in the Tauri trial",
      wrong.length === 0,
      wrong,
    );
    c.done();
  });

  it("maximized, the main window fills its monitor's work area", async () => {
    const c = new Checks("shell: maximized, the main window fills its monitor's work area");
    const before = (await run.wins()).windows.main;
    await run.invoke(main, "win_caption", { args: { action: "maximize" } });
    const big = await run.until((w) => w.windows.main?.maximized === true);
    const m = big.windows.main;
    const [x, y, w, h] = m.frame;
    const [ax, ay, aw, ah] = m.area ?? [0, 0, 0, 0];
    c.check(
      "SH-TB-10: maximized (the page's Maximize), the main window fills its monitor's work area and no more (not under \
the taskbar), and still takes input",
      m.maximized && Math.abs(x - ax) <= 1 && Math.abs(y - ay) <= 1 && Math.abs(w - aw) <= 2 && Math.abs(h - ah) <= 2 && m.enabled,
      { frame: m.frame, area: m.area },
    );
    // (a maximized window's own sides lie outside its monitor, as every program's: the page's edges are what the
    // pointer gets to)
    type Hits = Record<string, { answer: number | null }>;
    const edges = async () => {
      const points = await main.evaluate(() => {
        const [r, b] = [innerWidth - 1, innerHeight - 1];
        return [["left", 0, b / 2], ["right", r, b / 2], ["top", r / 2, 0], ["bottom", r / 2, b], ["top left", 0, 0], ["bottom right", r, b]];
      });
      const hits = await run.call<Hits>("hit_test", { label: "main", points });
      return points.map(([name]) => hits[name]?.answer);
    };
    const sizes = (answer: number | null) => answer === null || (answer >= 10 && answer <= 17);
    const full = await poll(edges, (e) => !e.some(sizes), 3_000 * TIME_FACTOR);
    await run.invoke(main, "win_caption", { args: { action: "maximize" } });
    const back = await run.until((w) => w.windows.main?.maximized === false);
    c.check(
      "SH-TB-05: the page's Maximize again restores the window to its size",
      !back.windows.main.maximized && JSON.stringify(back.windows.main.frame) === JSON.stringify(before.frame),
      { before: before.frame, after: back.windows.main.frame },
    );
    const small = await poll(edges, (e) => e[2] === 12, 3_000 * TIME_FACTOR);
    c.check(
      "SH-TB-09: maximized, no edge or corner of the main window sizes it; restored, its top edge does again",
      full.length === 6 && !full.some(sizes) && small[2] === 12,
      { full, small },
    );
    c.done();
  });

  it("a right-click on the title bar opens Windows' window menu and tells every page of the press", async () => {
    const c = new Checks("shell: a right-click on the title bar opens Windows' window menu");
    await listen(main, "pointer-pressed");
    const w = await run.wins();
    const [x, y, fw] = w.windows.main.frame;
    const at = [x + Math.round(fw / 2), y + 10];
    // (as WebView2's drag region passes the right button's release on: WM_NCRBUTTONUP with HTCAPTION, at the point)
    const WM_NCRBUTTONUP = 0x00a5;
    const lparam = ((at[1] & 0xffff) << 16) | (at[0] & 0xffff);
    await run.call("post_message", { label: "main", msg: WM_NCRBUTTONUP, wparam: 2, lparam });
    const menus = await poll(() => run.call<number[]>("menus"), (m) => m.length > 0);
    const pressed = await poll(() => heard(main, "pointer-pressed"), (p) => p.length > 0);
    c.check(
      "SH-TB-07: a right-click on the title bar's empty part opens Windows' window menu (the app's own: WebView2 keeps \
it from Windows)",
      menus.length === 1,
      menus,
    );
    c.check(
      "S2: a press on the title bar tells every page (pointer-pressed with nothing), which then shows no focus ring",
      JSON.stringify(pressed) === "[null]",
      pressed,
    );
    if (menus.length) await run.call("post_key_to_menu", { menu: menus[0], vk: 0x1b });
    const gone = await poll(() => run.call<number[]>("menus"), (m) => m.length === 0);
    c.check("SH-TB-07: Esc closes the window menu, and nothing is chosen", gone.length === 0 && (await run.wins()).windows.main.shown, gone);
    const keys = await run.until((x) => x.keyboard === "main");
    const said = await other.ask("AltSpace", keys.desktop, run.first.pid ?? 0);
    // (a menu that Windows opens by itself, for a key that the app leaves alone, holds up the app: it never answers, and
    // no later test could go on, so the app is ended)
    const byKey = await within("the open menus", 10_000 * TIME_FACTOR, run.call<number[]>("menus")).catch(() => null);
    if (!byKey) process.kill(run.first.pid ?? 0);
    for (const menu of byKey ?? []) await run.call("post_key_to_menu", { menu, vk: 0x1b });
    c.check(
      "SH-TB-07, SH-AX-04: Alt+Space in the page opens the window menu, the app's own too: the app goes on under it",
      said === "menus: 1, the key sent to Chrome_WidgetWin_1" && byKey?.length === 1,
      { said, byKey, keyboard: keys.keyboard },
    );
    if (byKey) await poll(() => run.call<number[]>("menus"), (m) => m.length === 0);
    c.done();
  });

  it("the focus ring shows only while a window of the app is in use", async () => {
    const c = new Checks("shell: the focus ring shows only while a window of the app is in use");
    const ring = () =>
      main.evaluate(() => {
        const el = document.activeElement as HTMLElement;
        return { on: el.getAttribute("aria-label") ?? el.textContent, line: getComputedStyle(el).outlineStyle, keys: "keys" in document.documentElement.dataset };
      });
    // (Playwright makes each page believe that it always has the focus: not here. Only what a session turned on itself
    // can it turn off)
    const cdp = await run.context!.newCDPSession(main);
    const believe = (enabled: boolean) => cdp.send("Emulation.setFocusEmulationEnabled", { enabled });
    await believe(true);
    await believe(false);
    await main.locator(".topbar").getByRole("button", { name: "Minimize", exact: true }).focus();
    await main.keyboard.press("Tab");
    const used = await poll(ring, (r) => r.line === "solid");
    const { desktop } = await run.wins();
    const said = await other.ask("Away", desktop, run.first.pid ?? 0);
    const w = await run.until((x) => x.active !== "main");
    const away = await poll(ring, (r) => r.line === "none");
    await run.call("activate", { label: "main" });
    const back = await poll(ring, (r) => r.line === "solid");
    await other.ask("Back");
    await believe(true);
    c.check(
      "GH-R05, TS-A159: after Tab the control with the focus has the ring; none while another program's window is in \
use; it is there again once the app's is",
      used.line === "solid" && said === "away" && w.active !== "main" && away.line === "none" && away.on === used.on && back.line === "solid",
      { used, said, active: w.active, away, back },
    );
    c.done();
  });

  it("the run ends cleanly", async () => {
    const c = new Checks("shell: the run ends cleanly");
    await run.fire(main, "restart");
    const said = await run.logLine((l) => l.startsWith("The app starts again"));
    await run.logLine((l) => l === "AutoEQ Studio ended");
    c.check(
      "SH-ST-20: a restart asked for while the window shows starts a new copy that shows its window, then this one quits",
      said === "The app starts again, with its window",
      said,
    );
    const end: Ended = await run.stop(true);
    endChecks(c, end);
    c.done();
  });
});
