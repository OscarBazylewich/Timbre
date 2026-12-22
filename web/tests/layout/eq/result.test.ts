// Your result as Edge lays it out in the panel: what fits at the window's smallest size, on laptops at 150 % and 175 %
// and at the size it opens at, with long names of files, devices and profiles; its lists' widths, Use on device's menu,
// the Tab keys and its colours. Ported from tests\eq_screen\test_run_and_result.py, test_band_counts.py,
// test_page_rules.py, test_result_narrow.py, test_update_a_profile.py and test_tab_sequence.py (names kept).

import { cleanup } from "@testing-library/svelte";
import { afterEach, expect, test } from "vitest";
import { commands, page, userEvent } from "vitest/browser";
import { standInOff } from "../../../src/lib/api/mock";
import type { RunPayload } from "../../../src/lib/api/types/RunPayload.gen";
import { closeBubble, inView } from "../../../src/lib/ui";
import Filters from "../../../src/screens/eq/filters/Filters.svelte";
import { device, NO_MENU, openResult, peak, profile, ResultStudio, RUN, settle, type ResultPage, type With } from "../../eq-result/fixture";
import { contrast } from "../../theme/colour";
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
const LONG_RUN: RunPayload = {
  ...RUN,
  device: "Truthear x Crinacle Zero Red (Wide Bore Tips) (L800 IEM)",
  target_name: "Diffuse_field_5128_with_a_name_without_one_space_(AutoEq)",
};
const filters = { filters: async () => ({ default: Filters as never }) };

const rect = (el: Element) => el.getBoundingClientRect();
const frames = async () => {
  await nextFrame();
  await nextFrame();
};
async function size(width: number, height: number): Promise<void> {
  await page.viewport(width, height);
  await frames();
}
async function at(width: number, height: number, more: With = {}): Promise<ResultPage> {
  await page.viewport(width, height);
  const host = document.createElement("div");
  host.style.cssText = "position: fixed; inset: 0";
  document.body.append(host);
  const w = await openResult({ target: host, ...more });
  await frames();
  return w;
}
const panel = (w: ResultPage) => w.c.querySelector<HTMLElement>(".panel")!;
const menus = () => [...document.querySelectorAll<HTMLElement>("[role='menu']")];

/** What of Your result is wider than the panel, or cut without "…". */
function problems(w: ResultPage): string[] {
  const out: string[] = [];
  const within = rect(panel(w));
  for (const el of w.card()!.querySelectorAll<HTMLElement>("*")) {
    if (!el.checkVisibility({ visibilityProperty: true }) || el.closest("svg")) continue;
    const r = rect(el);
    const name = el.dataset.guide ?? (el.className.toString() || el.tagName);
    if (r.width && (r.left < within.left - 0.5 || r.right > within.right + 0.5)) out.push(`${name}: out of the panel`);
    const css = getComputedStyle(el);
    // (a box you type in scrolls its own text)
    const typed = el.matches("input");
    if (!typed && el.scrollWidth > el.clientWidth + 1 && css.overflowX !== "visible" && css.textOverflow !== "ellipsis") {
      out.push(`${name}: ${el.scrollWidth} px in ${el.clientWidth}`);
    }
  }
  const p = panel(w);
  if (p.scrollWidth > p.clientWidth) out.push("the panel scrolls sideways");
  if (document.scrollingElement!.scrollWidth > innerWidth) out.push("the page scrolls sideways");
  return out;
}

test("Your result fits the panel at each size of the window, with long names, and its last button can be scrolled to: a calculated EQ of other files, edited, and one by hand", async () => {
  const w = await at(1200, 760, { runs: [RUN, LONG_RUN], studio: new ResultStudio().with({ "export.apo": false }) });
  await w.edit((f) => f.slice(1));
  const seen: unknown[] = [];
  const measure = async (which: string) => {
    for (const [width, height] of SIZES) {
      await size(width, height);
      panel(w).scrollTop = panel(w).scrollHeight;
      await frames();
      seen.push([width, which, problems(w), inView(w.guide("keep-to-compare")!)]);
    }
  };
  await measure("calculated");
  w.runs.begin({ filters: [], source: `from ${"KZ_export_".repeat(12)}.txt` });
  await settle();
  await measure("by hand");
  expect(seen).toEqual(["calculated", "by hand"].flatMap((which) => SIZES.map(([width]) => [width, which, [], true])));
});

test("eq page: the result card's labelled rows (Runs this session, Fewer or more filters, File name) start their boxes in one column; an EQ by hand's Close is on the card's title line, away from Runs this session's Remove", async () => {
  const w = await at(1200, 760, { runs: [RUN, RUN] });
  const lefts = ["made-eqs", "filter-count", "file-name"].map((g) => Math.round(rect(w.guide(g)!).left));
  expect(new Set(lefts).size).toBe(1);
  w.runs.begin({ filters: [peak(1000, 2)], source: "pasted" });
  await settle();
  const [title, close, remove] = ["result-title", "hand-close", "made-remove"].map((g) => rect(w.guide(g)!));
  const middle = (r: DOMRect) => (r.top + r.bottom) / 2;
  expect(Math.abs(middle(title) - middle(close))).toBeLessThanOrEqual(1);
  expect(close.left).toBeGreaterThan(title.left);
  expect(remove.top - close.bottom).toBeGreaterThan(40);
});

const ONE: RunPayload = { ...RUN, results: [{ ...RUN.results[0], id: 9, filters: [peak(100, 1)], n_filters: 1, rms: 12.34 }, ...RUN.results] };

test("result: Number of filters keeps one width, its longest line whole (All results… does not move); 1 filter without “s”", async () => {
  const w = await at(1200, 760, { runs: [ONE] });
  const seen = new Set<string>();
  for (const words of await w.rows("filter-count")) {
    await w.choose("filter-count", words);
    const [box, all] = [rect(w.guide("filter-count")!), rect(w.guide("all-results")!)];
    seen.add([box.width, all.left].map(Math.round).join(" "));
  }
  expect(seen.size).toBe(1);
  expect((await w.rows("filter-count"))[0]).toBe("1 filter  ·  12.34 dB");
});

/** Whether these words show whole in the list's box. */
function whole(w: ResultPage, words: string): boolean {
  const shown = w.guide("filter-count")!.querySelector<HTMLElement>(".shown")!;
  const had = shown.textContent;
  shown.textContent = words;
  const fits = shown.scrollWidth <= shown.clientWidth;
  shown.textContent = had;
  return fits;
}
const GRAPHIC = { ...RUN, results: RUN.results.map((r) => ({ ...r, engine: "graphic", layout: "graphic_31" })) };

test("band counts: each item of the list fits the width of the list (its longest item)", async () => {
  const w = await at(1077, 529, { runs: [GRAPHIC] });
  for (const words of await w.rows("filter-count")) expect(whole(w, words), words).toBe(true);
});

test("band counts: the width of Number of filters takes the longer of the two words of a count, “filters” and “bands”", async () => {
  const w = await at(680, 420, { runs: [RUN] });
  // (a graphic EQ has 31 bands at most)
  for (const count of ["30 filters", "31 bands"]) {
    expect(whole(w, `${count}  ·  9.99 dB  ✓ recommended`), count).toBe(true);
  }
});

test("result: File name shows the start of its name (the box showed the end of a long one)", async () => {
  const w = await at(1200, 760, { runs: [LONG_RUN] });
  const box = w.guide<HTMLInputElement>("file-name")!;
  expect([box.scrollWidth > box.clientWidth, box.scrollLeft]).toEqual([true, 0]);
  await userEvent.click(box);
  await userEvent.keyboard("{End}");
  await frames();
  expect(box.scrollLeft).toBeGreaterThan(0);
  await userEvent.keyboard("{Tab}");
  await frames();
  expect(box.scrollLeft).toBe(0);
});

test("a calculation done while the panel is scrolled down: Your result comes to the front from its top", async () => {
  const w = await at(1077, 529, { runs: [RUN] });
  w.eq.pane = "choose";
  await frames();
  panel(w).scrollTop = panel(w).scrollHeight;
  expect(panel(w).scrollTop).toBeGreaterThan(0);
  w.runs.finished(RUN, false);
  w.eq.pane = "result";
  await frames();
  expect([panel(w).scrollTop, inView(w.guide("result-title")!), inView(w.guide("result-error")!)]).toEqual([0, true, true]);
});

// ---------------------------------------------------------------- the filters' tools beside a result

/** Whether each of the filters' tools is in sight, on one line, and what scrolls sideways. */
async function tools(w: ResultPage): Promise<unknown> {
  const fold = w.guide<HTMLDetailsElement>("filters-fold")!;
  if (!fold.open) await userEvent.click(fold.querySelector("summary")!);
  const row = w.guide("filter-tools")!;
  row.scrollIntoView({ block: "center" });
  await frames();
  const all = ["filter-add", "filter-sort", "filter-undo-all"].map((g) => w.guide(g)!);
  const middles = all.map((el) => (rect(el).top + rect(el).bottom) / 2);
  return [problems(w), all.map(inView), Math.max(...middles) - Math.min(...middles) <= 3];
}
const FITS = [[], [true, true, true], true];

test("eq page: with a result in the window's smallest width (841 px), Make an EQ has no sideways scroll, and each of the filters' tools is in view, on one line: in light and in dark (the tools were one row of 869 px in 779 px of room: the page scrolled sideways by 90 px)", async () => {
  const w = await at(841, 600, { parts: filters });
  for (const scheme of ["light", "dark"] as const) {
    await commands.colorScheme(scheme);
    for (const width of [841, 680]) {
      await size(width, 600);
      expect(await tools(w), `${width} ${scheme}`).toEqual(FITS);
    }
  }
});

test("eq page: a manual EQ in the window's smallest width has no sideways scroll, and each of the filters' tools is in view, on one line", async () => {
  const w = await at(680, 420, { parts: filters, runs: [], hand: {} });
  expect(await tools(w)).toEqual(FITS);
});

// ---------------------------------------------------------------- Use on device's menu

const NAME = "Truthear x Crinacle Zero Red to Harman in-ear 2019 v2 - best fit 10f with a very long name, 80 ch".slice(0, 80);
const SPEAKERS = "Speakers (Realtek(R) High Definition Audio)";
const DOCK = "Speakers (Realtek(R) High Definition Audio, the second output of the dock)";

/** Use on device's menu open, at Update a profile when it has it. */
async function opened(menu: Partial<ResultStudio["menu"]>, width = 1200): Promise<ResultPage> {
  const studio = new ResultStudio();
  studio.menu = { ...NO_MENU, ...menu };
  const w = await at(width, 760, { studio });
  await w.pick(...(menu.update_on || menu.update_others ? ["Update a profile"] : []));
  await frames();
  return w;
}
/** The two texts of the menu row that has these words, how wide the widest menu is, and whether each is in the window. */
function row(words: string) {
  const el = menus()
    .flatMap((m) => [...m.querySelectorAll<HTMLElement>("[role='menuitem']")])
    .find((r) => r.textContent!.includes(words))!;
  const end = el.querySelector(".end, .place, .key")?.textContent?.trim() ?? "";
  const all = el.textContent!.trim();
  return { name: all.slice(0, all.length - end.length).trim(), end, tip: el.getAttribute("aria-description") ?? "", el };
}
const widest = () => Math.max(...menus().map((m) => rect(m).width));
const inWindow = () => menus().every((m) => rect(m).left >= 0 && rect(m).right <= innerWidth && rect(m).bottom <= innerHeight);

test("update a profile: a profile name of 80 characters and a long Windows device name are cut with “…” so the menu and Update a profile stay narrower than 700 px; the tooltip has the whole name and the device; a short name stays whole", async () => {
  await opened({ update_on: [profile("long", NAME, [SPEAKERS]), profile("daily", "Daily", ["Headset (EarPods)"])] });
  const long = row("Truthear");
  expect([NAME.length, long.name.includes("…"), widest() < 700, inWindow()]).toEqual([80, true, true, true]);
  expect(long.tip).toContain(`Updates “${NAME}” with this EQ.`);
  expect(long.tip).toContain(`${SPEAKERS} uses the new EQ immediately.`);
  expect([row("Daily").name, row("Daily").end]).toEqual(["Daily", "active on Headset (EarPods)"]);
});

test("update a profile: a long profile name is cut in the middle: the row keeps its start and its end (the end, “… 10f”, tells automatic names apart)", async () => {
  await opened({ update_others: [profile("long", NAME)] });
  const { name } = row("Truthear");
  expect([name.startsWith(NAME.slice(0, 8)), name.endsWith(NAME.slice(-5).trim()), name.includes("…")]).toEqual([true, true, true]);
});

test("update a profile: on words too long for their room cut the first device's name, not the count: the row of Update a profile ends with “and 1 more device”, has “…”, fits in its room, and the menus stay narrower than 700 px; the tooltip names the two devices", async () => {
  await opened({ update_on: [profile("night", "Night", [SPEAKERS, "TV (NVIDIA)"])] });
  const { end, tip, el } = row("Night");
  expect(end).toMatch(/^active on Speakers \(R.*… and 1 more device$/);
  expect([el.scrollWidth <= el.clientWidth, widest() < 700]).toEqual([true, true]);
  expect(tip).toContain(`${SPEAKERS} and TV (NVIDIA) use the new EQ immediately.`);
});

test("update a profile: the on words of one device with a name of 60 or more characters are cut too: “active on …” with “…”, in their room", async () => {
  await opened({ update_on: [profile("solo", "Solo", [DOCK])] });
  const { end, el } = row("Solo");
  expect(end).toMatch(/^active on Speakers \(Realtek.*…$/);
  expect(el.scrollWidth).toBeLessThanOrEqual(el.clientWidth);
});

for (const letter of ["W", "i"]) {
  test(`use on device: device names of 80 characters (${letter}) wider than the room of the Update rows are cut in the middle with “…”, names that fit stay whole, and the menu stays narrower than 700 px`, async () => {
    const names = [`Speakers (${letter.repeat(69)})`, `TV (R&D ${letter.repeat(69)})`];
    await opened({ devices: names.map((name, i) => device(String(i), name)) });
    const cut = letter === "W";
    const [first, second] = [row("Speakers ("), row("TV (R&D")];
    expect(names[0]).toHaveLength(80);
    expect([first.name, second.name].map((n) => n.includes("…"))).toEqual([cut, cut]);
    expect([first.tip, second.tip]).toEqual(cut ? names : ["", ""]);
    if (cut) expect(first.name.endsWith("W)")).toBe(true);
    else expect([first.name, second.name]).toEqual(names);
    expect([widest() < 700, inWindow()]).toEqual([true, true]);
  });
}

test("use on device: the tooltip of a cut device row has the whole name; a name with & shows && in the row and one & in the tooltip", async () => {
  // (Qt drew "&&" as one "&"; here the row's own words have the one that shows)
  const name = `TV (R&D ${"W".repeat(69)})`;
  await opened({ devices: [device("tv", name)] });
  expect([row("TV").name.startsWith("TV (R&D"), row("TV").tip]).toEqual([true, name]);
});

test("use on device: a short device name stays whole", async () => {
  await opened({ devices: [device("h", "Headset (EarPods)", "active"), device("d", DOCK)] });
  expect([row("Headset").name, row("Headset").end]).toEqual(["Headset (EarPods)", "active"]);
});

test("Use on device's menu and Update a profile are in the window at its smallest size", async () => {
  await opened({ devices: [device("s", DOCK)], update_on: [profile("long", NAME, [DOCK, "TV"])] }, 680);
  await size(680, 420);
  expect([inWindow(), widest() <= 680]).toEqual([true, true]);
});

test("update a profile: the longest message (a held group) shows fully in its bubble in light and dark: all words, no cut line, in the window, with Undo", async () => {
  const words =
    "Updated “Daily”. Equalizer APO isn't linked to AutoEQ Studio. Click Add AutoEQ Studio to APO in Devices. After that, Headset (EarPods) uses the new EQ immediately. " +
    `${SPEAKERS} has its EQ bypassed for comparison. ${SPEAKERS} uses the new EQ afterward. TV (NVIDIA) uses the new EQ when you connect it`;
  const w = await at(1077, 529);
  const seen: unknown[] = [];
  for (const scheme of ["light", "dark"] as const) {
    await commands.colorScheme(scheme);
    w.eq.say(words, { undo: () => {} });
    await settle();
    await frames();
    const bubble = document.querySelector<HTMLElement>("[data-bubble='say']")!;
    const text = bubble.querySelector<HTMLElement>(".words")!;
    const r = rect(bubble);
    const undo = [...bubble.querySelectorAll("button")].some((b) => b.textContent!.trim() === "Undo" && inView(b));
    const inside = r.left >= 0 && r.right <= innerWidth && r.top >= 0 && r.bottom <= innerHeight;
    seen.push([text.textContent!.trim() === words, text.scrollHeight <= text.clientHeight + 1, inside, undo]);
  }
  expect(seen).toEqual(Array(2).fill([true, true, true, true]));
});

// ---------------------------------------------------------------- keys and colours

/** The controls of the card that show, by row and then from the left. */
function inOrder(w: ResultPage): HTMLElement[] {
  const all = [...w.card()!.querySelectorAll<HTMLElement>("button, input, [role='combobox']")].filter((el) => el.checkVisibility() && !el.matches("[disabled], [aria-disabled='true']"));
  const line = (el: HTMLElement) => rect(el).top + rect(el).height / 2;
  return all.sort((a, b) => (Math.abs(line(a) - line(b)) > 8 ? line(a) - line(b) : rect(a).left - rect(b).left));
}
async function tabbed(from: HTMLElement, n: number, keys = "{Tab}"): Promise<Element[]> {
  from.focus();
  const seen: Element[] = [from];
  for (let i = 1; i < n; i++) {
    await userEvent.keyboard(keys);
    seen.push(document.activeElement!);
  }
  return seen;
}

test("eq page: with an EQ by hand, the Tab sequence goes down the page, stops at every control that shows, and Shift+Tab goes the opposite way: its filters, a filter added, and a filter removed", async () => {
  const w = await at(1200, 760, { hand: { filters: [peak(100, 1), peak(200, 2)] } });
  const check = async (state: string) => {
    const all = inOrder(w);
    expect(all.map((el) => el.dataset.guide), state).toEqual([
      "hand-close", "made-eqs", "made-remove", "file-name", "save-filters", "copy-filters", "open-saved", "use-on-device", "keep-to-compare",
    ]);
    expect(await tabbed(all[0], all.length), state).toEqual(all);
    expect(await tabbed(all.at(-1)!, all.length, "{Shift>}{Tab}{/Shift}"), state).toEqual([...all].reverse());
  };
  await check("its filters");
  await w.edit((f) => [...f, peak(300, 1)]);
  await check("a filter added");
  await w.edit((f) => f.slice(1));
  await check("a filter removed");
});

test("Tab goes through a calculated EQ's card in its order, and the keys choose, save and open the menu", async () => {
  const w = await at(1200, 760, { runs: [RUN, RUN] });
  const all = inOrder(w);
  expect(all.map((el) => el.dataset.guide)).toEqual([
    "made-eqs", "made-remove", "filter-count", "all-results", "file-name", "save-filters", "copy-filters", "open-saved", "use-on-device", "keep-to-compare",
  ]);
  expect(await tabbed(all[0], all.length)).toEqual(all);
  w.guide("use-on-device")!.focus();
  await userEvent.keyboard(" ");
  await settle();
  await frames();
  await userEvent.keyboard("{ArrowDown}{Escape}");
  await frames();
  expect([menus().length, document.activeElement]).toEqual([0, w.guide("use-on-device")]);
});

test("the card's gray words are 4.5:1 on the panel, light and dark", async () => {
  const w = await at(1200, 760, { runs: [LONG_RUN] });
  const read: Record<string, number> = {};
  for (const scheme of ["light", "dark"] as const) {
    await commands.colorScheme(scheme);
    await frames();
    const under = computed("var(--bg)");
    for (const el of [w.guide("result-line")!, w.guide("result-without")!, w.guide("result-gain")!, w.card()!.querySelector(".label")!]) {
      read[`${el.textContent!.trim().slice(0, 20)}, ${scheme}`] = contrast(drawn(getComputedStyle(el).color, under), drawn(under));
    }
  }
  expect(Object.keys(read)).toHaveLength(8);
  expect(Object.entries(read).filter(([, c]) => c < 4.5)).toEqual([]);
});
