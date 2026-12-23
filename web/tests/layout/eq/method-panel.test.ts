// EQ method as Edge lays it out in the panel: what fits at the window's smallest size, on laptops at 150 % and 175 %
// and at the size it opens at, real clicks and keys, and its colours. Ported from tests\eq_screen\test_make_way.py,
// test_page.py, test_settings_folds.py, test_settings_places.py, test_settings_sections.py, test_eq_app_list.py,
// test_custom_tag_keeps_the_page.py and test_run_keeps_the_page.py (names kept).

import { cleanup, waitFor } from "@testing-library/svelte";
import { afterEach, expect, test } from "vitest";
import { commands, page, userEvent } from "vitest/browser";
import { standInOff } from "../../../src/lib/api/mock";
import type { AppState } from "../../../src/lib/api/types/AppState.gen";
import { settled } from "../../../src/lib/forms";
import { closeBubble, inView } from "../../../src/lib/ui";
import { runsOf } from "../../../src/screens/eq/method/runs.svelte";
import { contrast } from "../../theme/colour";
import { openMethod, type Page } from "../../eq-method/fixture";
import { settle } from "../../eq-method/settle";
import { MethodStudio, peak, profileRow, RESULT } from "../../eq-method/studio";
import { allBack, eqWindow, type EqWindow } from "../../guide-eq/laid";
import { computed, drawn, nextFrame } from "../drawn";

afterEach(async () => {
  closeBubble("say");
  closeBubble("tell");
  cleanup();
  standInOff();
  document.body.querySelectorAll(":scope > div").forEach((d) => d.remove());
  await commands.colorScheme("light");
  await page.viewport(1040, 760);
});

/** The window's inner sizes: its smallest, a 1920 x 1200 laptop at 175 % and at 150 %, and how it opens. */
const SIZES = [
  [680, 420],
  [1077, 529],
  [1200, 632],
  [1200, 760],
] as const;
const HAND = { ui: { graph: { view: "abs", y: "auto", channels: false, hidden: [] }, make_way: "hand" } } as unknown as Partial<AppState>;

const rect = (el: Element) => el.getBoundingClientRect();
const frames = async () => {
  await nextFrame();
  await nextFrame();
};
async function size(width: number, height: number): Promise<void> {
  await page.viewport(width, height);
  await frames();
}
async function at(width: number, height: number, studio = new MethodStudio(), app: Partial<AppState> = {}): Promise<Page> {
  await page.viewport(width, height);
  const host = document.createElement("div");
  host.style.cssText = "position: fixed; inset: 0";
  document.body.append(host);
  const w = await openMethod({ studio, app, target: host });
  await frames();
  return w;
}
const panel = (w: Page) => w.root.closest<HTMLElement>(".panel")!;
/** Where a fold's title is clicked: at its start, off the controls in its head (Revert to defaults, in its middle). */
const START = { position: { x: 8, y: 12 } };
const settings = async (w: Page) => {
  await userEvent.click(w.guide("eq-settings")!.querySelector("summary")!, START);
  await frames();
};

/** What of EQ method is wider than the panel, or cut without "…". */
function problems(w: Page): string[] {
  const out: string[] = [];
  const within = rect(panel(w));
  for (const el of [...w.root.querySelectorAll<HTMLElement>("*"), ...panel(w).querySelectorAll<HTMLElement>(".foot, .foot *")]) {
    if (!el.checkVisibility() || el.closest("svg")) continue;
    const r = rect(el);
    const name = el.dataset.guide ?? (el.className.toString() || el.tagName);
    if (r.width && (r.left < within.left - 0.5 || r.right > within.right + 0.5)) out.push(`${name}: out of the panel`);
    const css = getComputedStyle(el);
    // (a box you type in scrolls its own text)
    const typed = el.matches("input, textarea");
    if (!typed && el.scrollWidth > el.clientWidth + 1 && css.overflowX !== "visible" && css.textOverflow !== "ellipsis") {
      out.push(`${name}: ${el.scrollWidth} px in ${el.clientWidth}`);
    }
  }
  const p = panel(w);
  if (p.scrollWidth > p.clientWidth) out.push("the panel scrolls sideways");
  return out;
}

test("EQ method: each way, its Settings, a calculation and an EQ made by hand fit the panel at each size of the window", async () => {
  const studio = new MethodStudio().with({ eq_app: "hiby", "best_fit.layout": "bands" });
  studio.profiles = [profileRow("p", "A profile with a name that is much too long for the panel of this window", "Headphones, Speakers")];
  const w = await at(1200, 760, studio);
  await settings(w);
  await userEvent.click(w.guide("calculate")!);
  await studio.progress(35, 36, "35 of 36 EQs", 199);
  const seen: unknown[] = [];
  for (const [width, height] of SIZES) {
    await size(width, height);
    seen.push([width, "automatic", problems(w)]);
  }
  w.way("Manual");
  runsOf(w.eq).begin({ filters: [peak(1000, 3)], source: "from a test" });
  await settle();
  for (const [width, height] of SIZES) {
    await size(width, height);
    seen.push([width, "manual", problems(w)]);
  }
  expect(seen).toEqual(["automatic", "manual"].flatMap((way) => SIZES.map(([width]) => [width, way, []])));
});

test("after a number is typed in Settings, the wheel over its box scrolls the panel on and leaves the number", async () => {
  const w = await at(1200, 632);
  await settings(w);
  const to = w.input("scoring.band_hz.1");
  await userEvent.click(to);
  await userEvent.keyboard("{Control>}a{/Control}12000");
  await settled();
  const before = panel(w).scrollTop;
  await userEvent.wheel(to, { delta: { y: 60 } });
  await waitFor(() => expect(panel(w).scrollTop).toBeGreaterThan(before));
  await settled();
  expect([to.value, w.studio.setting("scoring.band_hz.1")]).toEqual(["12000", 12000]);
});

test("Calculate with a wrong text in Settings, closed and out of sight: the panel shows that box, above Calculate, with the reason at it, in each size of the window", async () => {
  const seen: unknown[] = [];
  for (const [width, height] of SIZES) {
    const w = await at(width, height);
    await settings(w);
    const counts = w.input("best_fit.filter_counts");
    await userEvent.click(counts);
    await userEvent.keyboard("{Control>}a{/Control}abc");
    await userEvent.click(w.guide("eq-settings")!.querySelector("summary")!, START);
    expect(w.guide<HTMLDetailsElement>("eq-settings")!.open).toBe(false);
    panel(w).scrollTop = 0;
    await userEvent.click(w.guide("calculate")!);
    await settled();
    await settle();
    await frames();
    const [box, foot, top] = [rect(counts), rect(w.guide("calculate")!.closest(".foot")!), rect(panel(w)).top];
    const said = document.querySelector<HTMLElement>("[data-bubble='say']")!;
    const near = Math.min(Math.abs(rect(said).top - box.bottom), Math.abs(rect(said).bottom - box.top)) < 20;
    seen.push([width, box.top >= top && box.bottom <= foot.top, document.activeElement === counts, near, !!w.guide("cancel")]);
    closeBubble("say");
    cleanup();
    document.body.querySelectorAll(":scope > div").forEach((d) => d.remove());
  }
  expect(seen).toEqual(SIZES.map(([width]) => [width, true, true, true, false]));
});

test("Calculate stays in sight at the panel's bottom, with its progress, in each size of the window, also with Settings open; what scrolls behind it shows neither through nor under it, and at the end the last setting is clear of it", async () => {
  const w = await at(1200, 760);
  const p = panel(w);
  const seen: unknown[] = [];
  const look = (what: string, name: string) => {
    const [button, box] = [w.guide(name)!, rect(p)];
    const r = rect(button);
    const row = button.closest<HTMLElement>(".foot")!;
    const under = document.elementFromPoint(r.left + 20, Math.min(box.bottom - 2, r.bottom + 6));
    const hit = document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2);
    const inside = r.top >= box.top && r.bottom <= box.bottom;
    if (!(inside && button.contains(hit) && (under === null || row.contains(under)))) seen.push([innerWidth, what, r.top, box.bottom]);
    if (getComputedStyle(row).backgroundColor !== computed("var(--bg)")) seen.push([innerWidth, what, "see-through"]);
  };
  const sizes = async (what: string, name: string) => {
    for (const [width, height] of SIZES) {
      await size(width, height);
      for (const top of [0, 200, 100000]) {
        p.scrollTop = top;
        await frames();
        look(`${what} at ${top}`, name);
      }
    }
  };
  await sizes("closed", "calculate");
  await settings(w);
  await sizes("Settings open", "calculate");
  // (scrolled to the end, the fold ends above the buttons)
  const [fold, row] = [rect(w.guide("eq-settings")!), rect(w.guide("calculate")!.closest(".foot")!)];
  expect(fold.bottom).toBeLessThanOrEqual(row.top + 0.5);
  await userEvent.click(w.guide("calculate")!);
  await w.studio.progress(12, 36, "12 of 36 EQs", 1.6);
  await sizes("while it runs", "cancel");
  await sizes("its line", "progress-line");
  expect(seen).toEqual([]);
});

test("while the panel has more behind Calculate, a line and a fade above it say so; at the panel's end they go", async () => {
  const w = await at(1200, 760);
  await settings(w);
  const p = panel(w);
  const line = () => getComputedStyle(w.guide("calculate")!.closest(".foot")!, "::before").borderBottomWidth;
  const seen: string[] = [];
  for (const top of [0, 100_000]) {
    p.scrollTop = top;
    await frames();
    await frames();
    seen.push(line());
  }
  expect(seen).toEqual(["1px", "0px"]);
});

test("make the EQ: with Pasted filters in the smallest window (841 px) the page has no sideways scroll, and the Filters box ends inside the card", async () => {
  const w = await at(841, 600, undefined, HAND);
  await userEvent.click(w.guide("hand-source")!);
  await userEvent.click(page.getByRole("option", { name: "Pasted filters" }));
  const seen: unknown[] = [];
  for (const width of [841, 680]) {
    await size(width, 600);
    const [text, card] = [rect(w.guide("hand-paste")!), rect(panel(w))];
    const page_ = document.scrollingElement!;
    seen.push([problems(w), page_.scrollWidth <= page_.clientWidth, text.right <= card.right - 18, text.height]);
  }
  expect(seen).toEqual([[[], true, true, 110], [[], true, true, 110]]);
});

test("the row of Your EQ app is as high with its ⓘ as without", async () => {
  const w = await at(1200, 760);
  const top = () => rect(w.guide("make-way")!).top;
  const before = top();
  w.eq.set({ eq_app: "peace" });
  await frames();
  expect([!!w.guide("eq-app-about"), top()]).toEqual([true, before]);
});

test("look: a placeholder longer than a list of names' room makes the list no wider (it ends in “…”)", async () => {
  const w = await at(680, 420);
  const words = w.guide("eq-app")!.querySelector<HTMLElement>(".shown")!;
  const before = rect(w.guide("eq-app")!).width;
  words.textContent = "Select your EQ app, or the one that is the most like it if yours isn't here";
  await frames();
  expect(rect(w.guide("eq-app")!).width).toBe(before);
  expect([words.scrollWidth > words.clientWidth, getComputedStyle(words).textOverflow]).toEqual([true, "ellipsis"]);
});

test("look: a choice too long for its drop-down (Your EQ app's longest) ends in “…”, never cut off part-way; one that fits shows whole", async () => {
  const w = await at(680, 420);
  const words = () => w.guide("eq-app")!.querySelector<HTMLElement>(".shown")!;
  const seen: unknown[] = [];
  for (const key of ["fiio", "fxsound"]) {
    w.eq.set({ eq_app: key });
    await frames();
    const el = words();
    seen.push([el.scrollWidth > el.clientWidth, getComputedStyle(el).textOverflow, rect(el).right < rect(w.guide("eq-app")!).right - 20]);
  }
  expect(seen).toEqual([[true, "ellipsis", true], [false, "ellipsis", true]]);
});

test("settings: open, the Settings row has Revert to defaults after its title and no fit range; closed, the fit range and no button", async () => {
  const w = await at(1200, 760);
  const fold = w.guide("eq-settings")!;
  const look = () => {
    const title = rect(fold.querySelector(".strong")!);
    const [button, range] = [w.guide("eq-settings-revert")!, fold.querySelector<HTMLElement>(".when-closed")!];
    return [button.checkVisibility() && rect(button).left - title.right > 0 && rect(button).left - title.right < 40, range.checkVisibility()];
  };
  const closed = look();
  await settings(w);
  expect([closed, look()]).toEqual([[false, true], [true, false]]);
});

test("Settings: each label is above its box, the labels and boxes start in one line, and the sections' headings are semibold", async () => {
  const w = await at(1200, 760);
  await settings(w);
  const shown = [...w.root.querySelectorAll<HTMLElement>(".settings-grid .field")].filter((f) => f.checkVisibility());
  const seen = shown.map((f) => {
    const [label, box] = [f.querySelector<HTMLElement>(".label"), f.querySelector<HTMLElement>("[data-guide^='box:']")!];
    if (!label?.textContent) return true;
    const place = box.closest<HTMLElement>(".numberbox, .combo, label") ?? box;
    return rect(label).bottom <= rect(place).top && Math.abs(rect(label).left - rect(place).left) < 1;
  });
  expect(seen).toEqual(shown.map(() => true));
  const heads = [...w.root.querySelectorAll(".settings-grid h3")].map((h) => getComputedStyle(h).fontWeight);
  expect(heads).toEqual(["600", "600", "600", "600"]);
});

test("settings: no tick box's words are cut", async () => {
  const w = await at(680, 420);
  await settings(w);
  const labels = [...w.root.querySelectorAll<HTMLElement>(".settings-grid label")].filter((l) => l.checkVisibility());
  expect(labels.length).toBeGreaterThanOrEqual(9);
  const within = rect(panel(w)).right;
  expect(labels.filter((l) => l.scrollWidth > l.clientWidth + 1 || rect(l).right > within)).toEqual([]);
});

test("settings boxes: a list longer than its box shows its start", async () => {
  const freqs = Array.from({ length: 31 }, (_, i) => 20 + i * 600);
  const w = await at(1200, 760, new MethodStudio().with({ "best_fit.layout": "bands", "best_fit.bands.freqs": freqs }));
  await settings(w);
  const box = w.input("best_fit.bands.freqs");
  expect([box.scrollWidth > box.clientWidth, box.scrollLeft, box.value.startsWith("20, 620")]).toEqual([true, 0, true]);
});

test("settings: Space on a setting's “custom ↺” tag makes the value automatic, the page stays where it is, and the focus goes to the value's box beside the tag, in sight (the page scrolled to the next setting, 121 px)", async () => {
  const w = await at(1200, 632, new MethodStudio().with({ "auto.manual": ["scoring.ear_db"], "scoring.ear_db": 0.4 }));
  await settings(w);
  const tag = w.guide("box-tag:scoring.ear_db")!;
  tag.scrollIntoView({ block: "center" });
  tag.focus({ preventScroll: true });
  const before = panel(w).scrollTop;
  await userEvent.keyboard(" ");
  await settled();
  await settle();
  await frames();
  const box = w.input("scoring.ear_db");
  expect([panel(w).scrollTop, document.activeElement === box, inView(box), w.tag("scoring.ear_db")]).toEqual([before, true, true, "default"]);
});

test("eq page: a click on Calculate leaves the page where it was while the run goes on (it went to the page's top, to the Target row's Adjust…)", async () => {
  const w = await at(1200, 632);
  w.guide("calculate")!.scrollIntoView({ block: "nearest" });
  const before = panel(w).scrollTop;
  await userEvent.click(w.guide("calculate")!);
  await settle();
  await frames();
  expect([panel(w).scrollTop, document.activeElement === w.guide("cancel"), inView(w.guide("cancel")!)]).toEqual([before, true, true]);
  await w.studio.ends("cancelled");
  await frames();
  expect([panel(w).scrollTop, document.activeElement === w.guide("calculate")]).toEqual([before, true]);
});

test("eq page: Space on Calculate (the focus put there with Tab) leaves the page where it was, and the focus goes to Cancel, in sight", async () => {
  const w = await at(1200, 632);
  w.guide("eq-settings")!.querySelector("summary")!.focus();
  await userEvent.keyboard("{Tab}");
  expect(document.activeElement).toBe(w.guide("calculate"));
  const before = panel(w).scrollTop;
  await userEvent.keyboard(" ");
  await settle();
  await frames();
  expect([panel(w).scrollTop, document.activeElement === w.guide("cancel"), inView(w.guide("cancel")!)]).toEqual([before, true, true]);
});

test("Tab goes through Manual in its order, Settings and its buttons last", async () => {
  const w = await at(1200, 760, undefined, HAND);
  runsOf(w.eq).finished(RESULT, false);
  runsOf(w.eq).begin({ filters: [], source: "from a test" });
  await frames();
  w.guide("eq-app")!.focus();
  const order: (string | undefined)[] = [];
  for (let i = 0; i < 6; i++) {
    await userEvent.keyboard("{Tab}");
    const el = document.activeElement as HTMLElement;
    order.push(el.dataset.guide ?? el.closest<HTMLElement>("[data-guide]")?.dataset.guide);
  }
  expect(order).toEqual(["make-way", "hand-source-about", "hand-source", "eq-settings", "hand-start", "hand-add"]);
});

test("settings: Tab goes from Sample rate to CPU cores, the last box (its place in the Tab sequence follows the box)", async () => {
  const w = await at(1200, 760);
  await settings(w);
  w.guide("box:site.sample_rate")!.focus();
  await userEvent.keyboard("{Tab}");
  expect(document.activeElement).toBe(w.input("performance.cores"));
});

test("look: the accent's text colour, which the “custom ↺” tags have, and the graph's legend, the axes' grey: each 4.5:1 on its card, light and dark", async () => {
  const w = await at(1200, 760, new MethodStudio().with({ "auto.manual": ["scoring.ear_db"], "scoring.ear_db": 0.4 }));
  await settings(w);
  const read: Record<string, number> = {};
  for (const scheme of ["light", "dark"] as const) {
    await commands.colorScheme(scheme);
    await frames();
    const under = computed("var(--bg)");
    const parts = {
      tag: w.guide("box-tag:scoring.ear_db")!,
      default: w.guide("box-tag:best_fit.filter_counts")!,
      name: w.c.querySelector("[data-guide='curve-names'] .name")!,
      axis: w.c.querySelector("[data-guide='graph'] .axis-y .num")!,
      line: w.root.querySelector(".tries")!,
    };
    for (const [name, el] of Object.entries(parts)) {
      read[`${name}, ${scheme}`] = contrast(drawn(getComputedStyle(el).color, under), drawn(under));
    }
  }
  expect(Object.entries(read).filter(([, c]) => c < 4.5)).toEqual([]);
});

// ---------------------------------------------------------------- Tab through the whole page

const STOPS = "button, input, select, textarea, summary, a[href], [tabindex]";
/** The page's controls that Tab stops at: each shows, is on, and is in the Tab sequence. */
const stops = (w: EqWindow) =>
  [...w.host.querySelector(".make-eq")!.querySelectorAll<HTMLInputElement>(STOPS)].filter(
    (el) => el.tabIndex >= 0 && !el.disabled && !el.closest("[inert]") && el.checkVisibility({ visibilityProperty: true }) && !(el.type === "radio" && el.name && !el.checked),
  );
const nameOf = (el: Element) => (el as HTMLElement).dataset.guide ?? `${el.tagName} ${el.ariaLabel || el.textContent?.trim().slice(0, 30)}`;

/** Where a part of the page is (a part that only holds others, display: contents, is where they are). */
function boxOf(el: Element): DOMRect {
  const inside = document.createRange();
  inside.selectNodeContents(el);
  return getComputedStyle(el).display === "contents" ? inside.getBoundingClientRect() : rect(el);
}

/** Why the step from `a` to `b` goes back on the page (null: it goes on). The two parts of their nearest common parent
 * that hold them are compared: b's part is above a's part, or left of it in the same row. */
function goesBack(a: Element, b: Element): string | null {
  // (an EQ to compare: its Graph, then its ✕, which is at the end of its name's line: listen-names.test.ts)
  if (nameOf(b).replace("compare-remove", "compare-graph") === nameOf(a)) return null;
  let [inA, inB] = [a, b];
  while (!inA.parentElement!.contains(b)) inA = inA.parentElement!;
  while (inB.parentElement !== inA.parentElement) inB = inB.parentElement!;
  const [ra, rb] = [boxOf(inA), boxOf(inB)];
  if (rb.bottom <= ra.top) return "up";
  return rb.top < ra.bottom && rb.right <= ra.left ? "to the left in its row" : null;
}

/** The controls that real `keys` give the focus to, from `first`. */
async function keysFrom(first: HTMLElement, keys: string): Promise<Element[]> {
  first.focus({ preventScroll: true });
  const got: Element[] = [first];
  const heard = (e: FocusEvent) => void got.push(e.target as Element);
  document.addEventListener("focusin", heard);
  await userEvent.keyboard(keys);
  document.removeEventListener("focusin", heard);
  return got;
}

/** What is wrong with the page's Tab sequence as the page is now ([]: nothing), with real keys. */
async function wrong(w: EqWindow): Promise<string[]> {
  await settle();
  await frames();
  const all = stops(w);
  const tabs = "{Tab}".repeat(all.length - 1);
  const there = await keysFrom(all[0], tabs);
  // (Shift held all the way, as by hand: pressed anew for each step it was three keys a step, and a busy PC ran out of time)
  const back = await keysFrom(all.at(-1)!, `{Shift>}${tabs}{/Shift}`);
  const out = there.slice(1).flatMap((b, i) => (goesBack(there[i], b) ? [`${nameOf(there[i])} -> ${nameOf(b)}: ${goesBack(there[i], b)}`] : []));
  const names = all.map(nameOf);
  // (the page has more controls than this in each state)
  if (all.length < 16) out.push(`only ${names.join(", ")}`);
  if (there.length !== all.length || there.some((el, i) => el !== all[i])) out.push(`Tab: ${there.map(nameOf).join(", ")}; the page has ${names.join(", ")}`);
  if (back.length !== all.length || back.toReversed().some((el, i) => el !== all[i])) out.push(`Shift+Tab: ${back.map(nameOf).join(", ")}`);
  return out;
}
const titleOf = (w: EqWindow, name: string) => w.guide(name)!.querySelector<HTMLElement>("summary")!;
/** A tab of the page. */
const way = (name: string) => userEvent.click(page.getByRole("tab", { name, exact: true }));
const startFrom = async (w: EqWindow, name: string) => {
  await userEvent.click(w.guide("hand-source")!);
  await userEvent.click(page.getByRole("option", { name }));
};
/** One key on `from`, and what has the focus then. */
const after = async (from: HTMLElement, key = "{Tab}") => (await keysFrom(from, key)).at(-1) as HTMLElement;

test("eq page: with no result, the Tab sequence goes down the page (never back up, nor back to the left in a row), stops at every control of the Tab order that shows, and Shift+Tab goes the opposite way: Automatic, Settings open, and Manual with Settings open and closed", async () => {
  const w = await eqWindow("curves");
  const open = () => w.guide<HTMLDetailsElement>("eq-settings")!.open;
  const seen: unknown[] = [open(), await wrong(w)];
  await userEvent.click(titleOf(w, "eq-settings"), START);
  seen.push(open(), await wrong(w));
  await way("Manual");
  seen.push(open(), await wrong(w));
  await userEvent.click(titleOf(w, "eq-settings"), START);
  seen.push(open(), await wrong(w));
  await allBack();
  expect(seen).toEqual([false, [], true, [], true, [], false, []]);
});

test("eq page: on Manual with Pasted filters and with An empty EQ, the Tab sequence goes down the page, stops at every control of the Tab order that shows, and Shift+Tab goes the opposite way: Start from, Name, then Filters; Add filter right after Start", async () => {
  const w = await eqWindow("curves");
  await way("Manual");
  await startFrom(w, "Pasted filters");
  const seen: unknown[] = [await wrong(w)];
  const order = stops(w).map(nameOf);
  await startFrom(w, "An empty EQ");
  seen.push(await wrong(w));
  const next = nameOf(await after(w.guide("hand-start")!));
  await allBack();
  expect(seen).toEqual([[], []]);
  const from = order.indexOf("hand-source");
  expect([order.slice(from, from + 4), next]).toEqual([["hand-source", "hand-paste-name", "hand-paste-about", "hand-paste"], "hand-add"]);
});

test("eq page: Tab in Manual's Filters box goes to the next control and does not change the text (no tab character)", async () => {
  const w = await eqWindow("curves");
  await way("Manual");
  await startFrom(w, "Pasted filters");
  const box = w.guide<HTMLTextAreaElement>("hand-paste")!;
  await userEvent.fill(box, "Filter 1: ON PK Fc 100 Hz Gain 3 dB Q 1");
  const next = await after(box);
  const got = [box.value, next === stops(w)[stops(w).indexOf(box as never) + 1], rect(next).top >= rect(box).bottom];
  await allBack();
  expect(got).toEqual(["Filter 1: ON PK Fc 100 Hz Gain 3 dB Q 1", true, true]);
});

test("eq page: while a run goes on, Tab on Cancel gives the focus to the next control down the page, and the page does not go up (the focus went to the Target row's Adjust…, and the page to its top); Shift+Tab on Cancel goes to Settings", async () => {
  const w = await eqWindow("curves", { size: [1200, 632] });
  w.host.querySelector(".panel")!.scrollTop = 60;
  w.guide("calculate")!.focus();
  await userEvent.keyboard(" ");
  await w.studio.progress(3, 36, "3 of 36 EQs", 2);
  await frames();
  const [cancel, panel] = [w.guide("cancel")!, w.host.querySelector(".panel")!];
  const running = [document.activeElement === cancel, w.guide<HTMLButtonElement>("calculate")!.disabled];
  const at = panel.scrollTop;
  const next = await after(cancel);
  const goes = [rect(next).top >= rect(cancel).bottom, panel.scrollTop >= at];
  const back = (await after(cancel, "{Shift>}{Tab}{/Shift}")) === titleOf(w, "eq-settings");
  const seen = await wrong(w);
  await w.studio.ends("cancelled");
  await allBack();
  expect([running, at > 0, goes, back]).toEqual([[true, true], true, [true, true], true]);
  expect(seen, "while a run goes on, the Tab sequence goes down the page, stops at every control of the Tab order that shows, and Shift+Tab goes the opposite way").toEqual([]);
});

test("eq page: with a result, the Tab sequence goes down the page, stops at every control of the Tab order that shows, and Shift+Tab goes the opposite way: the filters on the sliders, and 20 filters", async () => {
  const w = await eqWindow("result", { size: [1200, 900] });
  await userEvent.click(titleOf(w, "filters-fold"));
  const seen = [await wrong(w)];
  const { shown } = w.eq;
  w.eq.edit(Array.from({ length: 20 }, (_, i) => ({ ...shown!.filters[0], freq: 40 * (i + 1) })));
  seen.push(await wrong(w));
  await allBack();
  expect(seen).toEqual([[], []]);
});

test("eq page: with a result, the Tab sequence goes down the page, stops at every control of the Tab order that shows, and Shift+Tab goes the opposite way: the EQs to compare, and a blind test (before and after a pick)", async () => {
  const w = await eqWindow("result", { size: [1200, 900] });
  await userEvent.click(titleOf(w, "filters-fold"));
  w.eq.edit(w.eq.shown!.filters.slice(0, 2));
  await way("Your result");
  const seen = [await wrong(w)];
  await userEvent.click(w.guide("listen-blind")!);
  seen.push(await wrong(w));
  await userEvent.click(w.guide("listen-blind-best")!);
  seen.push(await wrong(w));
  await allBack();
  expect(seen).toEqual([[], [], []]);
});

test("Manual, Start with An empty EQ: Add filter, which the result's words name, is in sight under the graphs at the window's usual size, and the EQ graph says that a double-click adds a filter", async () => {
  const w = await eqWindow("curves");
  await way("Manual");
  await userEvent.click(w.guide("hand-start")!);
  await frames();
  const add = w.guide("filter-add")!;
  expect(w.words("result-note")).toContain("click Add filter");
  expect([inView(add), rect(add).bottom <= rect(w.host.querySelector(".stage")!).bottom]).toEqual([true, true]);
  expect(w.guide("eq-graph")!.querySelector(".words")!.textContent).toBe("Double-click here to add a filter");
  await userEvent.click(add);
  await frames();
  expect([w.eq.shown!.filters.length, w.guide("eq-graph")!.querySelector(".words")]).toEqual([1, null]);
  await allBack();
});

test("eq page: with an EQ by hand, the Tab sequence goes down the page, stops at every control of the Tab order that shows, and Shift+Tab goes the opposite way: its filters, a filter added, and a filter removed", async () => {
  const w = await eqWindow("manual", { size: [1200, 900] });
  await userEvent.click(titleOf(w, "filters-fold"));
  const seen: unknown[] = [w.eq.shown!.filters.length, await wrong(w)];
  await userEvent.click(w.guide("filter-add")!);
  seen.push(w.eq.shown!.filters.length, await wrong(w));
  await userEvent.click(w.guide("filter-remove:1")!);
  seen.push(w.eq.shown!.filters.length, await wrong(w));
  await allBack();
  expect(seen).toEqual([2, [], 3, [], 2, []]);
});
