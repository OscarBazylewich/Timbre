// The main window as Edge lays it out (src\screens\main): its top bar with the names or only the symbols, what fits at
// its smallest size and on a laptop's screen, the bars over the screens, and its colours light and dark. Ported from
// tests\ui\test_titlebar.py, test_window.py, test_fixes_kept.py and test_screens_fit.py (names kept; the names go at
// another width than 1.7.17's, whose tabs had a symbol beside each name). Renamed because the demos' look changed what
// it checks: "window: a screen's room round its cards is 14 px on each side, the top too (as Make an EQ's page)".

import { afterEach, expect, test } from "vitest";
import { cleanup } from "@testing-library/svelte";
import { commands, page, userEvent } from "vitest/browser";
import { called, standIn, standInOff, type Handlers } from "../../../src/lib/api/mock";
import type { AppState } from "../../../src/lib/api/types/AppState.gen";
import { SMALLEST_WIDTH } from "../../../src/screens/main/Bars.svelte";
import { SPARE } from "../../../src/screens/main/TopBar.svelte";
import { BANNERS, COMPARE, RUST, appState, open } from "../../main/fixture";
import { apart, computed, drawn, nextFrame } from "../drawn";

afterEach(async () => {
  cleanup();
  standInOff();
  document.body.querySelectorAll(":scope > div").forEach((d) => d.remove());
  await page.viewport(1040, 760);
});

const rect = (el: Element) => el.getBoundingClientRect();

/** The main window at an inner size (its host is the viewport's size). */
async function at(width: number, height: number, state: Partial<AppState> = {}, more: Handlers = {}) {
  await page.viewport(width, height);
  standIn({ ...RUST, help_hover: null, app_state: () => appState(state), ...more });
  const host = document.createElement("div");
  host.style.cssText = "position: fixed; inset: 0";
  document.body.append(host);
  const w = await open({ target: host });
  await nextFrame();
  await nextFrame();
  return {
    ...w,
    bar: () => w.q(".topbar"),
    narrow: () => w.q(".topbar").classList.contains("narrow"),
    to: async (width: number) => {
      await page.viewport(width, height);
      await nextFrame();
      await nextFrame();
      return w.q(".topbar").classList.contains("narrow");
    },
  };
}

/** What of the window is squeezed, cut or out of it. */
function problems(root: HTMLElement): string[] {
  const out: string[] = [];
  const [width, height] = [innerWidth, innerHeight];
  const bar = root.querySelector(".topbar")!;
  const parts = [...bar.querySelectorAll<HTMLElement>(":scope > .brand, button, :scope > .end")];
  for (const el of [...parts, ...root.querySelectorAll<HTMLElement>(".infobar, .infobar .btn, .infobar p")]) {
    const r = rect(el);
    const name = el.ariaLabel || el.textContent?.trim().slice(0, 30);
    if (r.right > width + 0.5 || r.left < -0.5 || r.bottom > height + 0.5) out.push(`${name}: out of the window`);
    if (el.scrollWidth > el.clientWidth + 1) out.push(`${name}: its words are cut`);
  }
  const across = parts.filter((p) => p.matches(".brand, .nav-item, .cap")).map((p) => [rect(p), p.textContent] as const);
  for (const [i, [a, name]] of across.entries()) {
    if (across.some(([b], j) => j > i && b.left < a.right - 0.5 && b.right > a.left + 0.5)) out.push(`${name}: over another`);
  }
  return out;
}

test("titlebar: the screens' names go only when the bar is narrower than they need, and come back only with room to spare (never squeezed, no switch to and fro)", async () => {
  const w = await at(1200, 760, { page: "eq" });
  const wide = w.narrow();
  // (the width the names need, by halves)
  let [no, yes] = [500, 1200];
  while (yes - no > 1) {
    const mid = Math.floor((no + yes) / 2);
    await w.to(1200);
    if (await w.to(mid)) no = mid;
    else yes = mid;
  }
  await w.to(yes);
  const squeezed = problems(w.c);
  const seen = {
    goes: await w.to(yes - 1),
    stays: await w.to(yes + SPARE - 3),
    back: await w.to(yes + SPARE + 1),
    again: await w.to(yes),
  };
  expect({ wide, squeezed, ...seen }).toEqual({
    wide: false,
    squeezed: [],
    goes: true,
    stays: true,
    back: false,
    again: false,
  });
  // (the names show at the sizes the window opens at, 1.7.17's rule: a laptop's 1077 px at 175 % too)
  expect(yes).toBeLessThan(960);
});

test("titlebar: a hidden top bar keeps its names (it has no width of its own yet); shown, it is measured: narrow, only the symbols, and with room, the names", async () => {
  const w = await at(660, 600, { page: "eq" });
  const host = w.c;
  host.style.display = "none";
  await w.to(650);
  const hidden = w.narrow();
  await w.to(1200);
  host.style.display = "";
  await nextFrame();
  await nextFrame();
  expect([hidden, w.narrow(), await w.to(650)]).toEqual([true, false, true]);
  // (made while hidden: the names)
  cleanup();
  await page.viewport(650, 600);
  const later = document.createElement("div");
  later.style.cssText = "position: fixed; inset: 0; display: none";
  document.body.append(later);
  const v = await open({ target: later });
  await nextFrame();
  const before = v.q(".topbar").classList.contains("narrow");
  later.style.display = "";
  await nextFrame();
  await nextFrame();
  expect([before, v.q(".topbar").classList.contains("narrow")]).toEqual([false, true]);
});

test("window: the top bar has Minimize, Maximize and Close at its end, lines around Guide on Make an EQ only; on a narrow window the screens and Guide show only their symbols (their names in the tooltips and for a screen reader), and nothing is squeezed", async () => {
  const w = await at(640, 420, { page: "eq" });
  const buttons = [...w.bar().querySelectorAll<HTMLElement>("button")];
  const caps = buttons.slice(-3).map((b) => [b.ariaLabel, rect(b).width, Math.round(rect(b).height)]);
  const named = [...buttons.slice(0, 5)].map((b) => [b.ariaLabel, b.textContent?.trim(), b.querySelectorAll("svg").length]);
  const lines = w.c.querySelectorAll(".end > .line").length;
  const [narrow, squeezed] = [w.narrow(), problems(w.c)];
  await userEvent.hover(w.q("[data-guide='guide']"));
  await expect.poll(() => document.querySelector("[data-tooltip]:not([hidden])")?.textContent).toBe("Guide");
  w.shell.show("devices");
  await nextFrame();
  expect({
    narrow: [narrow, w.narrow()],
    caps,
    end: rect(buttons.at(-1)!).right,
    named,
    lines: [lines, w.c.querySelectorAll(".end > .line").length],
    help: w.q("[data-guide='help']").textContent,
    squeezed,
  }).toEqual({
    // (with no Guide the names fit again)
    narrow: [true, false],
    caps: ["Minimize", "Maximize", "Close"].map((n) => [n, 46, 47]),
    end: 640,
    named: ["Make an EQ", "Devices", "Profiles", "Settings", "Guide"].map((n) => [n, "", 1]),
    lines: [2, 0],
    help: "Help",
    squeezed: [],
  });
});

test("window: opens within a laptop's screen at 150 % and 175 % (above the taskbar, its smallest size too), its parts not squeezed; on a big screen at 1200 x 760 (the top bar, the title bar too, has room for the names)", async () => {
  // (the inner sizes that rust\app\src\rules.rs gives for these screens, checked there, and its smallest size)
  const seen: unknown[] = [];
  for (const [width, height] of [[1200, 760], [1200, 632], [1077, 529], [680, 420]]) {
    for (const banner of Object.values(BANNERS)) {
      const w = await at(width, height, { page: "devices", banner, compare: COMPARE });
      seen.push([width, w.narrow(), problems(w.c), document.documentElement.scrollWidth > width]);
      cleanup();
      standInOff();
    }
  }
  // (with no Guide in the bar the names fit at the smallest width too)
  const want = (width: number) => Array(3).fill([width, false, [], false]);
  expect(seen).toEqual([...want(1200), ...want(1200), ...want(1077), ...want(680)]);
});

test("window: a screen has the demos' room round it, 15 px under the top bar and 28 px at its sides, the banner and the compare bar on the same lines; it scrolls up and down only and is 360 px high or more at the window's smallest size", async () => {
  const w = await at(1040, 760, { banner: BANNERS.folder, compare: COMPARE });
  const screen = w.q(".screen");
  const words = rect(screen.querySelector("h2")!);
  const bars = [...w.c.querySelectorAll(".infobar")].map((b) => [rect(b).left, innerWidth - rect(b).right]);
  const { overflowX, overflowY } = getComputedStyle(screen);
  const under = words.top - rect(screen).top;
  await page.viewport(680, 420);
  standInOff();
  cleanup();
  const small = await at(680, 420);
  expect({
    left: words.left,
    under,
    bars,
    scroll: [overflowX, overflowY],
    high: rect(small.q(".screen")).height >= 360,
  }).toEqual({ left: 28, under: 15, bars: [[28, 28], [28, 28]], scroll: ["hidden", "auto"], high: true });
});

test("SH-WN-01: the window makes room for its bars: it tells Rust how high they are at its smallest width, whatever its width is, and only when they change, so a screen is 360 px high or more under them at the smallest size", async () => {
  const seen: unknown[] = [];
  for (const banner of [...Object.values(BANNERS), null]) {
    for (const compare of [null, COMPARE]) {
      const at1040 = await at(1040, 760, { banner, compare });
      const told = () => called().filter((c) => c.name === "win_bars").map((c) => (c.args as { h: number }).h);
      const h = told();
      await at1040.to(700);
      await at1040.to(1200);
      const again = told().length;
      at1040.shell.show("eq");
      await nextFrame();
      const onEq = told().at(-1) ?? 0;
      cleanup();
      standInOff();
      const small = await at(SMALLEST_WIDTH, 420 + (h[0] ?? 0), { banner, compare });
      const bars = small.q(".bars")?.offsetHeight ?? 0;
      seen.push([h, again, rect(small.q(".screen")).height >= 360, onEq < (h[0] ?? 1) || !banner]);
      expect(h).toEqual(bars ? [bars] : []);
      cleanup();
      standInOff();
    }
  }
  expect(seen.map((s) => (s as unknown[]).slice(2))).toEqual(Array(8).fill([true, true]));
  expect(seen.map((s) => (s as [number[], number])[0].length === (s as [number[], number])[1])).toEqual(Array(8).fill(true));
});

test("SH-WN-01: a bar that is there as the page starts is measured again once the app's font has loaded, which its words are wider in", async () => {
  const root = document.documentElement.style;
  let loaded = () => {};
  const ready = new Promise<void>((r) => (loaded = r));
  Object.defineProperty(document, "fonts", { configurable: true, value: { ready } });
  try {
    // (a font that every Windows has, set close: "Arial Narrow" comes with Office, and GitHub's machine lacks it)
    root.setProperty("--font", "Arial");
    root.setProperty("letter-spacing", "-2px");
    const w = await at(SMALLEST_WIDTH, 600, { banner: BANNERS.folder, compare: COMPARE });
    const told = () => called().filter((c) => c.name === "win_bars").map((c) => (c.args as { h: number }).h);
    const before = told();
    root.removeProperty("--font");
    root.removeProperty("letter-spacing");
    loaded();
    await nextFrame();
    const high = w.q(".bars").offsetHeight;
    expect([before.length, before[0] < high, told().at(-1)]).toEqual([1, true, high]);
  } finally {
    root.removeProperty("--font");
    root.removeProperty("letter-spacing");
    delete (document as { fonts?: unknown }).fonts;
  }
});

test("window: the banner and the compare bar in the demos' colours, light and dark (the warning sign in the warning colour, the EQ sign in the accent's text colour); Close under the pointer is Windows' red", async () => {
  const seen: Record<string, unknown> = {};
  for (const look of ["light", "dark"] as const) {
    await commands.colorScheme(look);
    const w = await at(1040, 760, { banner: BANNERS.setup, compare: COMPARE });
    const colour = (s: string, prop: "color" | "backgroundColor") => getComputedStyle(w.q(s))[prop];
    const close = w.q(".captions .x");
    await userEvent.hover(close);
    await nextFrame();
    seen[look] = [
      colour("[data-bar='banner'] svg", "color") === computed("var(--warn)", "color"),
      colour("[data-bar='banner']", "backgroundColor") === computed("var(--warn-bg)"),
      colour("[data-bar='compare'] svg", "color") === computed("var(--accent-text)", "color"),
      apart(drawn(getComputedStyle(close).backgroundColor), drawn("#c42b1c")) === 0,
    ];
    await userEvent.unhover(close);
    cleanup();
    standInOff();
  }
  expect(seen).toEqual({ light: [true, true, true, true], dark: [true, true, true, true] });
});
