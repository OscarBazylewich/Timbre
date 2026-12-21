// The app's shell on its test build (plan 3.4, G5): the hidden start and the page that says ready, every folder in the
// session, the log's start line, a command not built yet, a window that blocks the others opening and closing, Help
// over it, a message between windows, what Windows is told at each place of the main window (the Tauri trial's 13
// checks), the window menu on a right-click of the title bar, and the end. One start of the test build for the file.

import { after, before, describe, it } from "node:test";
import type { Page } from "playwright";
import { Checks, type Ended, Run, TIME_FACTOR, endChecks, inside } from "./harness.mts";

let run: Run;
let main: Page;

before(async () => {
  run = await Run.start();
  main = await run.window("main");
});

after(async () => {
  await run?.stop();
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

/** Listens in a page for an event from Rust (Tauri's own event channel, as the page's on() does), keeping each payload
 * in window.__events[name]. */
async function listen(page: Page, name: string): Promise<void> {
  await page.evaluate(async (event) => {
    type Internals = {
      transformCallback: (f: (e: { payload: unknown }) => void) => number;
      invoke: (cmd: string, args: unknown) => Promise<unknown>;
    };
    const w = window as unknown as { __TAURI_INTERNALS__: Internals; __events?: Record<string, unknown[]> };
    const events = (w.__events ??= {});
    events[event] = [];
    const handler = w.__TAURI_INTERNALS__.transformCallback((e) => events[event].push(e.payload));
    await w.__TAURI_INTERNALS__.invoke("plugin:event|listen", { event, target: { kind: "Any" }, handler });
  }, name);
}

function heard(page: Page, name: string): Promise<unknown[]> {
  return page.evaluate((n) => (window as unknown as { __events: Record<string, unknown[]> }).__events[n] ?? [], name);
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

  it("a command not built yet says so", async () => {
    const c = new Checks("shell: a command not built yet says so");
    const got = await run.attempt(main, "eq_open", { args: {} });
    c.check(
      "contract: a command of a part not built yet answers an internal error \"<command>: not built yet\", never a call \
that hangs",
      JSON.stringify(got) === JSON.stringify({ error: { kind: "internal", words: "eq_open: not built yet" } }),
      got,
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
    // (W1 builds the top bar; a stand-in of its parts as the page will draw them: the empty bar and the brand drag the
    // window, the tab and the caption buttons are the page's own controls)
    const parts = await main.evaluate(() => {
      const bar = document.createElement("div");
      bar.style.cssText = "position:fixed;left:0;top:0;right:0;height:40px;display:flex;app-region:drag;z-index:9";
      bar.innerHTML =
        '<span id="brand" style="width:120px">AutoEQ Studio</span><button id="tab" style="app-region:no-drag">Make an EQ</button>' +
        '<span style="flex:1"></span><button id="min" style="width:46px;app-region:no-drag">-</button>' +
        '<button id="max" style="width:46px;app-region:no-drag">+</button><button id="close" style="width:46px;app-region:no-drag">x</button>';
      document.body.append(bar);
      const mid = (id: string) => {
        const r = (document.getElementById(id) as HTMLElement).getBoundingClientRect();
        return [r.left + r.width / 2, r.top + r.height / 2];
      };
      const max = (document.getElementById("max") as HTMLElement).getBoundingClientRect();
      return {
        points: {
          "empty part of the bar": [innerWidth / 2, 20],
          "the app's name": mid("brand"),
          "a tab (Make an EQ)": mid("tab"),
          "minimize button": mid("min"),
          "maximize button": mid("max"),
          "close button": mid("close"),
          "the page's middle": [innerWidth / 2, innerHeight / 2],
        },
        max: { x: max.left, y: max.top, w: max.width, h: max.height },
      };
    });
    await run.invoke(main, "win_max_rect", { args: parts.max });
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
    await run.invoke(main, "win_caption", { args: { action: "maximize" } });
    const back = await run.until((w) => w.windows.main?.maximized === false);
    c.check(
      "SH-TB-05: the page's Maximize again restores the window to its size",
      !back.windows.main.maximized && JSON.stringify(back.windows.main.frame) === JSON.stringify(before.frame),
      { before: before.frame, after: back.windows.main.frame },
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
    c.done();
  });

  it("the run ends cleanly", async () => {
    const c = new Checks("shell: the run ends cleanly");
    const end: Ended = await run.stop();
    endChecks(c, end);
    c.done();
  });
});
