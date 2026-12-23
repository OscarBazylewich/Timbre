// The main window on the test build (W1): its page over the one Studio, whose tray, hotkeys, devices, registry and
// sound are stand-ins: the banner, the compare bar from the on/off hotkey to "Enable it again", a message near the
// button that asked, the screens and where the tray sends you, F1, the page's faults in the log, the close to the tray
// (Listen stops), and the page made again as it was. Ported from tests\ui\test_window.py, test_onoff_hotkey.py and test_window_eq_opening.py (names kept). One
// start of the test build for the file.

import { readFileSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { after, before, describe, it } from "node:test";
import type { Page } from "playwright";
import { Checks, Run, TIME_FACTOR, endChecks, heard, listen } from "./harness.mts";

const LIFE_MS = 1500;
const KEY = "Headset|EarPods";

let run: Run;
let tracer: Page;

interface StandIns {
  real: boolean;
  icon_on: boolean;
  tooltip: string;
  menu: { text: string; ticked: boolean }[];
  balloons: [string, string][];
  asked: string[];
}

const LINKED = "Include: Timbre\\switcher.txt\r\n";
const CONFIG = () => join(run.session, "apo", "config", "config.txt");

before(async () => {
  run = await Run.start({
    env: { AUTOEQSTUDIO_WEBVIEW_LIFE_MS: String(LIFE_MS) },
    files: {
      "studio\\data\\settings.json": JSON.stringify({
        page: "profiles",
        hotkey: "F13",
        onoff_hotkey: "F14",
        profiles: { p1: { name: "Test EQ", file: "Test EQ.txt" } },
        devices: { [KEY]: { name: "Headset", conn: "EarPods", profiles: ["p1"], active: "p1" } },
      }),
      "apo\\config\\config.txt": LINKED,
      "apo\\config\\Timbre\\profiles\\Test EQ.txt": "Preamp: -3 dB\r\nFilter 1: ON PK Fc 1000 Hz Gain 3 dB Q 1\r\n",
    },
  });
  await run.call("stand_in_devices", { devices: [["{5}", "Headset", "EarPods"]], playing: "{5}" });
  await run.call("poll_now");
});

after(async () => {
  await run?.stop();
});

async function poll<T>(get: () => Promise<T>, ok: (v: T) => boolean, ms = 5_000 * TIME_FACTOR): Promise<T> {
  const deadline = performance.now() + ms;
  for (;;) {
    const v = await get();
    if (ok(v) || performance.now() > deadline) return v;
    await new Promise((r) => setTimeout(r, 10));
  }
}

/** The notification that the app runs on in the tray, each time it was shown. */
const inTheTray = async () => (await standIns()).balloons.filter(([title]) => title === "Running in the system tray");
const standIns = () => run.call<StandIns>("stand_ins");
const tab = (p: Page, name: string) => p.getByRole("tab", { name, exact: true });
const bar = (p: Page, which: "banner" | "compare") => p.locator(`[data-bar='${which}']`);
const shown = (p: Page) => p.evaluate(() => document.querySelector<HTMLElement>(".slot:not([hidden])")?.dataset.screen ?? null);
const settings = () => JSON.parse(readFileSync(join(run.session, "studio", "data", "settings.json"), "utf8"));

describe("the main window", () => {
  it("opens on the screen shown last, over stand-ins for every part of this PC", async () => {
    const c = new Checks("main: opens on the screen shown last, over stand-ins");
    const main = await run.window("main");
    const s = await standIns();
    const w = (await run.wins()).windows.main;
    c.check(
      "parts: the test build in its run has a stand-in for every part of this PC: its tray, hotkeys, devices, \
registry, sound and web pages are never the real ones",
      s.real === false && s.asked.length === 0,
      s,
    );
    c.check(
      "tray: the stand-in has what the real icon would show: the device playing and its EQ, and Open Timbre first",
      s.icon_on && s.tooltip.includes("Headset") && s.tooltip.includes("Test EQ") && s.menu[0]?.text === "Open Timbre",
      s,
    );
    c.check(
      "SH-WN-01, SH-WN-02: the main window opens at its size, whole, on the screen shown last; its smallest size is \
680 x 420",
      (await shown(main)) === "profiles" &&
        w.fit !== null &&
        Math.abs(w.inner[0] - w.fit.open[0]) <= 1 &&
        Math.abs(w.inner[1] - w.fit.open[1]) <= 1 &&
        w.smallest_inner[0] === 680 &&
        w.shown_without_ready === false,
      { shown: await shown(main), w },
    );
    c.done();
  });

  it("another device that plays is seen by itself", async () => {
    const c = new Checks("main: another device that plays is seen by itself");
    const main = await run.window("main");
    await tab(main, "Devices").click();
    // (no poll_now here: the app's own timer, every 1.5 s, is what is tested)
    const said = async (ok: (s: StandIns) => boolean) => {
      const s = await poll(standIns, ok, 15_000 * TIME_FACTOR);
      return { icon: s.icon_on, tooltip: s.tooltip, heading: s.menu[2]?.text };
    };
    const was = await said(() => true);
    await run.call("stand_in_devices", { devices: [["{5}", "Headset", "EarPods"], ["{6}", "Speakers", "Dock"]], playing: "{6}" });
    const plugged = await said((s) => s.tooltip.includes("Speakers"));
    const card = main.locator(".screens").getByText("Speakers", { exact: false }).first();
    const inTheWindow = await card.waitFor().then(() => true, () => false);
    await run.call("stand_in_devices", { devices: [["{5}", "Headset", "EarPods"]], playing: "{5}" });
    const back = await said((s) => s.tooltip.includes("Headset"));
    c.check(
      "SH-TR-17: a device plugged in that plays now is in the tray's icon, tooltip and menu and in the window with \
nothing asked for (the app looks at the devices by itself), and the one before once it plays again",
      was.icon && !plugged.icon && plugged.tooltip.includes("Speakers") && !!plugged.heading?.includes("Speakers") && inTheWindow && JSON.stringify(back) === JSON.stringify(was),
      { was, plugged, inTheWindow, back },
    );
    await tab(main, "Profiles").click();
    await poll(async () => settings().page, (p) => p === "profiles");
    c.done();
  });

  it("a tab's click saves the screen", async () => {
    const c = new Checks("main: a tab's click saves the screen");
    const main = await run.window("main");
    await tab(main, "Settings").click();
    const saved = await poll(async () => settings().page, (p) => p === "settings");
    await main.keyboard.press("ArrowLeft");
    c.check("SH-WN-02, SH-AX-04: a tab's click shows and saves its screen, and the arrows go to the next one", saved === "settings" && (await shown(main)) === "profiles", {
      saved,
      now: await shown(main),
    });
    c.done();
  });

  it("the banner says that Equalizer APO isn't linked to Timbre", async () => {
    const c = new Checks("main: the banner says that Equalizer APO isn't linked to Timbre");
    const main = await run.window("main");
    const playing = await standIns();
    writeFileSync(CONFIG(), "Preamp: 0 dB\r\n");
    const blocked = await poll(standIns, (s) => !s.icon_on, 15_000 * TIME_FACTOR);
    const on: string[] = [];
    // (the page hears of it just after the tray does)
    await tab(main, "Make an EQ").click();
    await bar(main, "banner").waitFor().catch(() => undefined);
    for (const name of ["Make an EQ", "Settings", "Profiles", "Devices"]) {
      await tab(main, name).click();
      if (await bar(main, "banner").isVisible()) on.push(name);
    }
    const words = await bar(main, "banner").locator("p").innerText();
    c.check(
      "SW-005, SH-BN-03: with config.txt not including Timbre the banner says so on Devices and Profiles, not \
on Settings, whose card says it; on Make an EQ too, as the device that plays has an EQ on",
      on.join() === "Make an EQ,Profiles,Devices" && words === "Equalizer APO isn't linked to Timbre, so EQ won't apply.",
      { on, words },
    );
    writeFileSync(CONFIG(), LINKED);
    const again = await poll(standIns, (s) => s.icon_on, 15_000 * TIME_FACTOR);
    c.check(
      "tray: with config.txt not including Timbre its icon and tooltip don't say that the EQ is on, and they do \
again once it does (the app looks at the file by itself)",
      playing.icon_on && !blocked.icon_on && blocked.tooltip.endsWith("EQ not playing. See Devices.") && again.icon_on && again.tooltip === playing.tooltip,
      { playing: playing.tooltip, blocked: blocked.tooltip, again: again.tooltip },
    );
    c.done();
  });

  it("the on/off hotkey shows the compare bar, and its button ends it", async () => {
    const c = new Checks("main: the on/off hotkey shows the compare bar, and its button ends it");
    const main = await run.window("main");
    await run.call("hotkey", { which: "onoff" });
    await bar(main, "compare").waitFor();
    const words = await bar(main, "compare").locator("p").innerText();
    const off = await standIns();
    await bar(main, "compare").getByRole("button", { name: "Enable it again" }).click();
    await bar(main, "compare").waitFor({ state: "detached" });
    const on = await poll(standIns, (s) => s.tooltip.includes("Test EQ"));
    c.check(
      "SH-BN-04, SH-HK: the on/off hotkey turns the playing device's EQ off for now: the bar says so on the screen \
shown, with the key that turns it back on",
      words.startsWith("EQ off, to compare") && words.includes("Headset") && words.includes("Press F14 to turn EQ back on."),
      words,
    );
    c.check(
      "SH-BN-04: Enable it again turns the EQ back on, in the tray too, and the bar goes",
      on.tooltip.includes("Test EQ") && off.tooltip !== on.tooltip,
      { off: off.tooltip, on: on.tooltip },
    );
    c.done();
  });

  it("at its smallest size the window grows for a bar, so the screen keeps its room", async () => {
    const c = new Checks("main: at its smallest size the window grows for a bar");
    const main = await run.window("main");
    const screen = () => main.evaluate(() => document.querySelector(".screens")!.getBoundingClientRect().height);
    const size = async (ok: (h: number) => boolean) => {
      const w = (await run.until((x) => ok(x.windows.main.inner[1]))).windows.main;
      return { inner: w.inner[1], least: w.smallest_inner[1], maximized: w.maximized };
    };
    const seen: Record<string, unknown> = {};
    await tab(main, "Make an EQ").click();
    const free = (await run.until((x) => x.windows.main.smallest_inner[1] <= 421)).windows.main.smallest_inner[1];
    await run.call("win_resize", { label: "main", w: 680, h: free });
    const none = await size((h) => h <= 421);
    const plain = await screen();
    await tab(main, "Devices").click();
    // (what the banner is about)
    writeFileSync(CONFIG(), "Preamp: 0 dB\r\n");
    await run.call("poll_now");
    const banner = await size((h) => h > none.inner);
    const withBanner = await poll(screen, (h) => h >= 360);
    await run.call("hotkey", { which: "onoff" });
    await bar(main, "compare").waitFor();
    const both = await size((h) => h > banner.inner);
    const withBoth = await poll(screen, (h) => h >= 360);
    Object.assign(seen, { none, plain, banner, withBanner, both, withBoth });
    c.check(
      "SH-WN-01: the screen area is never under 360 px high: at the smallest size with no bar, the banner, or the banner \
and the compare bar, whose coming makes the window higher",
      Math.min(plain, withBanner, withBoth) >= 360 && none.inner < banner.inner && banner.inner < both.inner,
      seen,
    );
    // (maximized, a bar that comes or goes leaves the window as it is)
    await run.call("set_state", { label: "main", state: "maximized" });
    await bar(main, "compare").getByRole("button", { name: "Enable it again" }).click();
    await bar(main, "compare").waitFor({ state: "detached" });
    await run.call("hotkey", { which: "onoff" });
    await bar(main, "compare").waitFor();
    const big = await size(() => true);
    await run.call("set_state", { label: "main", state: "normal" });
    const back = await size((h) => h === both.inner);
    await bar(main, "compare").getByRole("button", { name: "Enable it again" }).click();
    await bar(main, "compare").waitFor({ state: "detached" });
    const least = await size(() => true);
    writeFileSync(CONFIG(), LINKED);
    await run.call("poll_now");
    await bar(main, "banner").waitFor({ state: "detached" });
    await tab(main, "Make an EQ").click();
    const small = await poll(async () => (await size(() => true)).least, (h) => h <= none.least);
    c.check(
      "SH-WN-01: a bar that comes while the window is maximized leaves it so; when the bars go the window keeps its \
size and can be made smaller again",
      big.maximized && !back.maximized && back.inner === both.inner && least.inner === both.inner && small === none.least,
      { big, back, least, small },
    );
    await run.call("win_resize", { label: "main", w: 1200, h: 760 });
    await tab(main, "Devices").click();
    c.done();
  });

  it("F1 opens Help over the main window's screens", async () => {
    const c = new Checks("main: F1 opens Help");
    const main = await run.window("main");
    await tab(main, "Devices").focus();
    await run.until((w) => w.keyboard === "main");
    const got = await run.call<string>("post_key", {});
    // (a window made: 0.3 s alone, 15 s beside all the other tests)
    const w = await run.until((x) => x.windows.help?.shown === true, 30_000 * TIME_FACTOR);
    c.check("SH-HG-01, SH-HG-02: F1 in the main window opens Help, one window that blocks nothing", got === "main" && w.windows.help?.shown === true && w.windows.main.enabled, {
      got,
      help: w.windows.help,
    });
    await run.call("post_close", { label: "help" });
    await run.until((x) => x.windows.help?.shown === false);
    c.done();
  });

  it("a bubble over the title bar takes its own clicks, and a message shows near the button used last", async () => {
    const c = new Checks("main: a message shows near the button used last");
    const main = await run.window("main");
    // (Equalizer APO gone from its stand-in folder, and Offline: the banner's button can only say so)
    rmSync(join(run.session, "apo"), { recursive: true, force: true });
    await run.invoke(main, "app_set_offline", { args: { on: true } });
    await run.call("stand_in_idle", { ms: 0 });
    await run.call("stand_in_devices", { devices: [], playing: null });
    await run.call("poll_now");
    const get = bar(main, "banner").getByRole("button", { name: "Get Equalizer APO" });
    await get.click();
    const bubble = main.locator(".bubble");
    await bubble.waitFor();
    const [said, b, g] = [await bubble.locator(".words").innerText(), await bubble.boundingBox(), await get.boundingBox()];
    const asked = (await standIns()).asked;
    c.check(
      "SH-ON-03, SW-003, GH-B01: Get Equalizer APO while offline opens nothing and says so in a bubble at the button",
      said === "Offline: untick Offline in Settings to open websites" && asked.length === 0 && !!b && !!g && Math.abs(b.y - (g.y + g.height)) < 30 && b.x < g.x + g.width && b.x + b.width > g.x,
      { said, asked, b, g },
    );
    // (put over the bar's empty part, as a bubble at a control of the bar is)
    const [x, y] = await main.evaluate(() => {
      const el = document.querySelector(".bubble") as HTMLElement;
      el.style.cssText += ";left:420px;top:4px;right:auto;bottom:auto;margin:0;transform:none";
      const r = el.getBoundingClientRect();
      return [r.left + r.width / 2, 24];
    });
    type Hits = Record<string, { answer: number | null }>;
    const hits = await poll(() => run.call<Hits>("hit_test", { label: "main", points: [["bubble", x, y]] }), (h) => h.bubble?.answer === 1, 3_000 * TIME_FACTOR);
    c.check(
      "titlebar: a bubble or the Guide's card over the top bar is the window's own (its ✕ and words are clicked, not \
dragged); the bar is the title bar again when the bubble closes, and under the Guide's cover",
      hits.bubble?.answer === 1,
      hits,
    );
    await bubble.getByRole("button", { name: "Close the message" }).click();
    const back = await poll(() => run.call<Hits>("hit_test", { label: "main", points: [["bubble", x, y]] }), (h) => h.bubble?.answer === 2, 3_000 * TIME_FACTOR);
    c.check("SH-TB-13: the bubble gone, the bar's empty part moves the window again", back.bubble?.answer === 2, back);
    await run.invoke(main, "app_set_offline", { args: { on: false } });
    await get.click();
    const web = await poll(async () => (await standIns()).asked, (a) => a.length > 0);
    c.check("SW-003: online, Get Equalizer APO asks for Equalizer APO's page (a stand-in: no browser opens)", web.length === 1 && web[0].includes("https://sourceforge.net/projects/equalizerapo/"), web);
    c.done();
  });

  it("a fault of the page is in app.log, with its details", async () => {
    const c = new Checks("main: a fault of the page is in app.log, with its details");
    const main = await run.window("main");
    await main.evaluate(() => {
      const redraw = () => {
        throw new Error("PAGE-FAULT-1");
      };
      setTimeout(redraw);
      setTimeout(redraw);
      void Promise.reject(new Error("PAGE-FAULT-2"));
    });
    await run.logLine((l) => l.includes("PAGE-FAULT-1"));
    await run.logLine((l) => l.includes("PAGE-FAULT-2"));
    const log = run.appLog();
    const [one, two] = ["Error: PAGE-FAULT-1", "Error: PAGE-FAULT-2"].map((e) => log.indexOf(e));
    c.check(
      "SH-WN-10: a fault of the page is in app.log with its window and its stack, one that comes again only once: \
“Check … for details.” sends you there",
      one > 0 &&
        two > 0 &&
        log[one - 1] === "A fault in the page of the window main: A fault nothing caught" &&
        log[one + 1].startsWith("    at redraw") &&
        log[two - 1] === "A fault in the page of the window main: A promise's fault nothing caught" &&
        log.filter((l) => l.includes("PAGE-FAULT-1")).length === 1,
      log.slice(-12),
    );
    c.done();
  });

  it("closed to the tray, it says so once, and comes back as it was", async () => {
    const c = new Checks("main: closed to the tray and back");
    const main = await run.window("main");
    await run.invoke(main, "win_open", { args: { label: "tracer" } });
    tracer = await run.window("tracer");
    // (kept by the page before this one: a screen not made since keeps it through each hide)
    await run.invoke(main, "session_save", { args: { eq: { run: 7 } } });
    await listen(tracer, "audio-state");
    await run.call("play");
    const plays = await poll(() => heard(tracer, "audio-state"), (s) => s.length > 0);
    await main.locator(".topbar").getByRole("button", { name: "Close", exact: true }).click();
    await run.until((w) => w.windows.main?.shown === false);
    const stopped = await poll(() => heard(tracer, "audio-state"), (s) => s.length > 1);
    c.check(
      "SH-WN-05, EQ-PRE-07: Listen stops as the window closes to the tray",
      JSON.stringify([plays, stopped]) === JSON.stringify([[true], [true, false]].map((all) => all.map((playing) => ({ playing, error: null })))),
      { plays, stopped },
    );
    const said = await poll(inTheTray, (b) => b.length > 0);
    const gone = await run.until((w) => !w.windows.main, LIFE_MS + 5_000 * TIME_FACTOR);
    c.check(
      "window: closing it leaves the app in the tray (said once, in the words of the text survey)",
      !gone.windows.main &&
        said.length === 1 &&
        said[0][1] === "Device EQs remain active. Right-click the tray icon to switch EQs or quit." && settings().told_tray === true,
      { said, windows: Object.keys(gone.windows) },
    );
    // the tray's "Add a profile…": the window made again, on Devices
    await run.invoke(tracer, "session_save", { args: { eq: { run: 8 } } });
    await run.call("tray", { item: "add", device: KEY });
    const again = await run.window("main");
    const at = await shown(again);
    await tab(again, "Profiles").click();
    await run.call("tray", { item: "add", device: KEY });
    const then = await poll(() => shown(again), (s) => s === "devices");
    c.check(
      "tray: Add a profile…, under the playing device, asks for Devices on that device: a window made for it opens \
there, and one that shows another screen goes there",
      at === "devices" && then === "devices",
      { at, then },
    );
    await again.locator(".topbar").getByRole("button", { name: "Close", exact: true }).click();
    await run.until((w) => w.windows.main?.shown === false);
    const kept = await poll(() => run.invoke(tracer, "session_load", { args: {} }), (k) => k !== null);
    await new Promise((r) => setTimeout(r, 100));
    const [once, still] = [(await inTheTray()).length, await run.invoke(tracer, "session_load", { args: {} })];
    c.check(
      "T4: what the page keeps (session_save, as the window hides) comes back to the page made again, which keeps it \
through its own hide; the notification isn't said again",
      JSON.stringify([(kept as { eq?: unknown } | null)?.eq, still]) === JSON.stringify([{ run: 8 }, kept]) && once === 1,
      { kept, still, once },
    );
    c.done();
  });

  it("the run ends cleanly", async () => {
    const c = new Checks("main: the run ends cleanly");
    await run.call("restart");
    const said = await run.logLine((l) => l.startsWith("The app starts again"));
    await run.logLine((l) => l === "Timbre ended");
    c.check(
      "SH-ST-20: a restart asked for while the window is hidden starts a new copy with no window, then this one quits",
      said === "The app starts again, with no window",
      said,
    );
    endChecks(c, await run.stop(true));
    c.done();
  });
});
