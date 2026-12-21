// Spike S6's checks of fit_to_screen's sizes on real windows (SH-WP-01; EW-F03, EW-S01, EW-O02, EW-R02, EW-H01,
// GH-H03, TR-101, EQ-ADJ-01): each window opens at the size the rule gives for its monitor, its smallest size is what
// the person can drag it to, and its frame stays inside the work area. The laptop screens are stood in, as the Python
// tests stand in QScreen.availableGeometry: a 1920 x 1080 laptop at 150 % and 175 % (1280 x 672 and 1097 x 569 above
// its taskbar), and a big screen (1920 x 1032). One start for the file, on a desktop of its own.
//   cargo build, then npm test (in spikes\S6-modal)

import { after, before, describe, it } from "node:test";
import type { Page } from "playwright";
import { Checks, Run, TIME_FACTOR, type WinState, type Wins } from "./harness.ts";
import { closeByX, endChecks, escape, f1, inFront, openBy, settle } from "./steps.ts";

const SMALL_SCREENS: [number, number][] = [
  [1280, 672],
  [1097, 569],
];
const BIG_SCREEN: [number, number] = [1920, 1032];

/** 1.7.17's sizes (each window's fit_to_screen call), for the big screen: [opens at, smallest]. */
const SIZES: Record<string, [[number, number], [number | null, number | null]]> = {
  find: [[900, 720], [680, 420]],
  sources: [[760, 820], [560, 700]],
  wait: [[568, 360], [null, null]],
  others: [[940, 860], [700, 690]],
  results: [[940, 720], [720, 560]],
  history: [[760, 640], [520, 380]],
  adjust: [[410, 365], [410, null]],
  tracer: [[1320, 860], [null, null]],
  help: [[1000, 760], [680, 420]],
};

const near = (a: number, b: number) => Math.abs(a - b) <= 0.5;

/** How a window opened on a screen of `free` logical pixels: at fit_to_screen's size, its smallest that the person
 * can drag it to, its frame inside the work area, its title bar within the 40 px the rule keeps for it. */
function measure(x: WinState, free: [number, number]) {
  const fit = x.fit;
  const titleBar = x.frame[3] / x.scale - x.inner[1];
  return {
    inner: x.inner,
    fit,
    smallest: x.smallest_inner,
    titleBar: Math.round(titleBar * 10) / 10,
    ok:
      !!fit &&
      near(x.inner[0], fit.open[0]) &&
      near(x.inner[1], fit.open[1]) &&
      (fit.smallest[0] === null || near(x.smallest_inner[0], fit.smallest[0])) &&
      (fit.smallest[1] === null || near(x.smallest_inner[1], fit.smallest[1])) &&
      fit.open[0] <= free[0] - 20 &&
      fit.open[1] <= free[1] - 40 &&
      titleBar <= 40 &&
      x.frame_inside_area,
  };
}

describe("fit_to_screen's sizes on the test build's windows, shown on a desktop of its own", { timeout: 180_000 * TIME_FACTOR }, () => {
  let run: Run;
  const seen: Record<string, Record<string, ReturnType<typeof measure>>> = {};
  before(async () => {
    run = await Run.start({ run: `fit-${process.pid}` });
  });
  after(async () => {
    await run?.stop();
  });

  it("every window opens within each screen at fit_to_screen's size, its smallest size too", async (t) => {
    const c = new Checks(t.fullName);
    const main = await run.window("main");
    for (const screen of [...SMALL_SCREENS, BIG_SCREEN]) {
      await settle(run);
      await run.call("stand_in", { size: screen });
      const key = `${screen[0]} x ${screen[1]}`;
      const take = (w: Wins, label: string) => {
        seen[label] ??= {};
        seen[label][key] = measure(w.windows[label], screen);
      };
      const find = await openBy(run, main, "Find", "find");
      take(await inFront(run, "find"), "find");
      for (const [button, label] of [["Sources", "sources"], ["Trace Truthear Gate", "wait"]] as const) {
        const page = await openBy(run, find, button, label);
        take(await inFront(run, label), label);
        await escape(run, page, label, "find");
      }
      await escape(run, find, "find", "main");
      for (const [button, label] of [
        ["Other measurements of this model", "others"],
        ["All 2 results", "results"],
        ["History", "history"],
        ["Adjust", "adjust"],
      ] as const) {
        const page: Page = await openBy(run, main, button, label);
        take(await inFront(run, label), label);
        await escape(run, page, label, "main");
      }
      await openBy(run, main, "Trace a graph image", "tracer");
      take(await inFront(run, "tracer"), "tracer");
      await closeByX(run, "tracer");
      await run.call("activate", { label: "main" });
      await inFront(run, "main");
      await f1(run, main, "#filters");
      take(await inFront(run, "help"), "help");
      // (one Help for the whole app, kept when closed: dropped here, so each screen makes it with that screen's room)
      await run.call("drop_help");
      await run.until((w) => !w.windows.help);
    }
    await run.call("stand_in", { size: null });
    for (const [label, [open, smallest]] of Object.entries(SIZES)) {
      const s = seen[label] ?? {};
      const big = s[`${BIG_SCREEN[0]} x ${BIG_SCREEN[1]}`];
      const small = SMALL_SCREENS.map(([w, h]) => s[`${w} x ${h}`]);
      const title = label === "help" ? "Help" : label;
      c.check(
        `${title}: opens within a laptop's screen at 150 % and 175 % (its frame above the taskbar, its smallest size too); on a big screen at ${open[0]} x ${open[1]}${smallest[0] || smallest[1] ? `, smallest ${smallest[0] ?? "its parts'"} x ${smallest[1] ?? "its parts'"}` : ""}, as 1.7.17`,
        small.every((m) => m?.ok) && !!big?.ok && JSON.stringify(big.fit?.open) === JSON.stringify(open) && JSON.stringify(big.fit?.smallest) === JSON.stringify(smallest),
        s,
      );
    }
    c.done();
  });

  it("the main window opened within this PC's screen at fit_to_screen's size", async (t) => {
    const c = new Checks(t.fullName);
    const w = await settle(run);
    const m = w.windows.main;
    const free: [number, number] = [m.area[2] / m.scale, m.area[3] / m.scale];
    const got = measure(m, free);
    c.check(
      "the main window (no Windows title bar: its page draws the top bar) opens at fit_to_screen's size for this screen, 1200 x 760 where there is room, inside the work area",
      got.ok && (free[1] - 40 < 760 || (near(m.inner[0], 1200) && near(m.inner[1], 760))),
      { got, free },
    );
    c.done();
  });

  it("a size asked by the app itself is not held to a window's smallest: only the person's drag is", async (t) => {
    const c = new Checks(t.fullName);
    await settle(run);
    const find = await openBy(run, await run.window("main"), "Find", "find");
    const w = await inFront(run, "find");
    const asked = await run.call<number[]>("win_resize", { label: "find", w: 1, h: 1 });
    c.check(
      "measured: Tauri's set_size under the smallest gives what was asked (WM_GETMINMAXINFO holds only the person's drag), so the app keeps its own sizes within each window's smallest",
      asked[0] < 100 && asked[1] < 100 && w.windows.find.smallest_inner[0] >= 680,
      { asked, smallest: w.windows.find.smallest_inner },
    );
    await escape(run, find, "find", "main");
    c.done();
  });

  it("the run ends cleanly: nothing on the owner's desktop, the owner's focus never taken, nothing left running", async (t) => {
    const c = new Checks(t.fullName);
    endChecks(c, await run.stop());
    c.done();
  });
});
