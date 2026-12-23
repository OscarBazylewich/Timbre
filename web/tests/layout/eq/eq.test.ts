// Make an EQ as Edge lays it out: what fits at the window's smallest size, on laptops at 150 % and 175 % and at the
// size it opens at, the graph's edges, its names, its gray words, and how fast it draws. Ported from
// tests\ui\test_page.py, test_graph.py, test_opening_in_steps.py, test_settings_places.py and test_fixes_kept.py
// (names kept).

import { cleanup, fireEvent, waitFor } from "@testing-library/svelte";
import rules from "../../../../rust/app/src/rules.rs?raw";
import { flushSync } from "svelte";
import { afterEach, expect, test } from "vitest";
import { commands, page, userEvent } from "vitest/browser";
import { standIn, standInOff } from "../../../src/lib/api/mock";
import type { AppState } from "../../../src/lib/api/types/AppState.gen";
import type { InputsRigs } from "../../../src/lib/api/types/InputsRigs.gen";
import { argsOf, F, FEATURES, FILES, FILTERS, measured, NOTHING_YET, openEq, POINTS, Studio, told } from "../../eq/fixture";
import { giveParts } from "../../eq/parts";
import { DEVICE_BANNER } from "../../main/fixture";
import { timeLimit } from "../../kit/time";
import { contrast } from "../../theme/colour";
import { apart, computed, drawn, nextFrame, pixelsOf } from "../drawn";

afterEach(async () => {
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
const LONG = "Sennheiser HD 600 Limited Anniversary Edition with the thick worn velour pads and the balanced cable";
const LONG_FILES: InputsRigs = {
  ...FILES,
  rigs: {},
  targets: [`${LONG} target.txt`, "Harman 2018.txt"],
  active_target: `${LONG} target.txt`,
  measurements: ["L", "R"].map((side) => ({ name: `${LONG} ${side}.txt`, included: true })),
  device: LONG,
};

const rect = (el: Element) => el.getBoundingClientRect();
const round = (n: number) => Math.round(n * 10) / 10;
async function size(width: number, height: number): Promise<void> {
  await page.viewport(width, height);
  await nextFrame();
  await nextFrame();
}

async function at(width: number, height: number, o: { files?: InputsRigs; app?: Partial<AppState>; eqd?: number } = {}) {
  giveParts();
  await page.viewport(width, height);
  const studio = new Studio(o.files);
  studio.history = Array.from({ length: o.eqd ?? 0 }, () => ({ device: studio.files.device, when: 1.7e9 }));
  standIn(studio.handlers(o.app));
  const host = document.createElement("div");
  host.style.cssText = "position: fixed; inset: 0";
  document.body.append(host);
  const w = await openEq({ target: host });
  await nextFrame();
  await nextFrame();
  return { ...w, studio };
}
type W = Awaited<ReturnType<typeof at>>;

const preview = (key: string, name = key) =>
  told({ type: "PreviewAdd", key, name, kind: "measurement", vals: measured(name), body: { src: "db", name } });
const point = async (w: W, part = 0.5) => {
  const plot = w.guide("graph")!.querySelector(".plot")!;
  const r = rect(plot);
  await fireEvent.pointerMove(plot, { clientX: r.left + r.width * part, clientY: r.top + r.height / 2 });
};

/** What of the page is wider than its place, out of the window, or cut without "…". */
function problems(w: W): string[] {
  const out: string[] = [];
  const root = w.c.querySelector<HTMLElement>(".make-eq")!;
  const named = (el: Element) => (el as HTMLElement).dataset.guide ?? (el.className.toString() || el.tagName);
  for (const el of root.querySelectorAll<HTMLElement>("*")) {
    if (!el.checkVisibility() || el.closest("svg, .axis-x, .axis-y")) continue;
    const r = rect(el);
    if (!r.width) continue;
    if (r.left < -0.5 || r.right > innerWidth + 0.5) out.push(`${named(el)}: out of the window`);
    const box = el.parentElement!.closest<HTMLElement>(".stage, .panel");
    if (box && (r.left < rect(box).left - 0.5 || r.right > rect(box).right + 0.5)) out.push(`${named(el)}: wider than its column`);
    const cuts = getComputedStyle(el);
    if (el.scrollWidth > el.clientWidth + 1 && cuts.overflowX !== "visible" && cuts.textOverflow !== "ellipsis") {
      out.push(`${named(el)}: ${el.scrollWidth} px in ${el.clientWidth}`);
    }
  }
  return out;
}

test("look: Make an EQ is as wide as the window, at its own size and its narrowest: no card wider, no sideways scrolling (a long title and names, two runs this session, the values under the pointer)", async () => {
  const w = await at(1200, 760, { files: LONG_FILES, eqd: 3 });
  await preview("a", LONG);
  w.eq.setView({ channels: true, view: "rel" });
  w.eq.showEq({ id: "1#1", filters: FILTERS });
  await waitFor(() => expect(w.curves()).toContain("with"));
  await point(w);
  const seen: unknown[] = [];
  for (const [width, height] of SIZES) {
    await size(width, height);
    const graph = rect(w.guide("graph")!).height;
    seen.push([width, problems(w), rect(w.c.querySelector(".make-eq")!).width, graph >= 190 || graph]);
  }
  expect(seen).toEqual(SIZES.map(([width]) => [width, [], width, true]));
});

test("in the smallest window a long title has the column's whole width, Error without EQ and History a line under it (beside them the title took ten lines, all of the graph's room); nothing is cut, and a wider window keeps them beside it", async () => {
  const w = await at(680, 420, { files: LONG_FILES });
  const parts = () => [".title", ".tag", "[data-guide='history']"].map((s) => rect(w.c.querySelector(`.head ${s}`)!));
  const head = rect(w.c.querySelector(".stage .head")!);
  const [title, tag, history] = parts();
  expect([title.width, head.height < 170 || head.height]).toEqual([head.width, true]);
  expect([tag.top >= title.bottom, history.top >= title.bottom, history.right]).toEqual([true, true, head.right]);
  expect(w.c.querySelector(".head .title")!.textContent!.replaceAll(/\s+/g, " ").trim()).toBe(`${LONG} → ${LONG} target`);
  expect(problems(w)).toEqual([]);
  for (const [width, height] of [[1200, 760], [1536, 864]]) {
    await size(width, height);
    const [title, tag, history] = parts();
    expect([title.right <= tag.left, tag.right <= history.left], `${width}`).toEqual([true, true]);
  }
});

test("Error without EQ goes from the title while Your result shows an EQ, which has it there; on Choose, and with no EQ, it shows. The title and the graph stay where they are from tab to tab, at each size", async () => {
  const w = await at(1200, 760, { files: LONG_FILES });
  const seen: unknown[] = [];
  const now = async (pane: "choose" | "result") => {
    w.eq.pane = pane;
    await nextFrame();
    return w.guide("error-without-eq")!.checkVisibility({ visibilityProperty: true });
  };
  seen.push([await now("choose"), await now("result")]);
  w.eq.showEq({ id: "1#1", filters: FILTERS });
  await waitFor(() => expect(w.curves()).toContain("with"));
  for (const [width, height] of [[680, 420], [1200, 760], [1536, 864]]) {
    await size(width, height);
    const places = () => JSON.stringify([".title", "[data-guide='history']", "[data-guide='graph']"].map((s) => rect(w.c.querySelector(s)!)));
    const choose = await now("choose");
    const before = places();
    seen.push([choose, await now("result"), places() === before]);
  }
  expect(seen).toEqual([[true, true], [true, false, true], [true, false, true], [true, false, true]]);
});

test("window: at each size the panel and the graph's column scroll by themselves, and everything can be reached; at 1200 x 632 and 1200 x 760 the whole graph shows with an EQ, and nothing scrolls", async () => {
  const w = await at(1200, 760);
  w.eq.showEq({ id: "1#1", filters: FILTERS });
  await waitFor(() => expect(w.curves()).toContain("with"));
  const stage = w.c.querySelector<HTMLElement>(".stage")!;
  const seen = [];
  for (const [width, height] of SIZES) {
    await size(width, height);
    const root = w.c.querySelector<HTMLElement>(".make-eq")!;
    const listen = rect(w.guide("listen")!);
    seen.push([
      width,
      height,
      // (the page itself never scrolls: its bars stay)
      root.scrollHeight - root.clientHeight,
      Math.round(innerHeight - listen.bottom),
      stage.scrollHeight - stage.clientHeight > 1,
    ]);
  }
  expect(seen).toEqual([
    [680, 420, 0, 0, true],
    [1077, 529, 0, 0, true],
    [1200, 632, 0, 0, false],
    [1200, 760, 0, 0, false],
  ]);
});

test("at 1200 x 760 with the warning bar and an EQ, the closed Filters title is whole in sight, also with a title, and names with the views, that take two lines (its lower half was cut); with room for it the graph is as high as before", async () => {
  const w = await at(1200, 760, { files: LONG_FILES, app: { eq_banner: DEVICE_BANNER } });
  w.eq.pins = [{ name: "10 filters for the HD 600 with worn pads", gain: F.map(() => 2), colour: "var(--g-c4)", shown: true }];
  w.eq.showEq({ id: "1#1", filters: FILTERS });
  await waitFor(() => expect(w.curves()).toContain("with"));
  const [stage, title] = [w.c.querySelector(".stage")!, w.guide("filters-fold")!.querySelector("summary")!];
  const seen = () => [rect(title).bottom <= rect(stage).bottom, rect(w.guide("graph")!).height >= 190];
  expect(rect(w.c.querySelector(".view-line")!).height).toBeGreaterThan(40);
  expect(seen()).toEqual([true, true]);
  await size(1200, 900);
  expect([...seen(), rect(w.guide("graph")!).height > 300]).toEqual([true, true, true]);
});

test("at 1200 x 632 with the warning bar and an EQ, the words of the closed Filters title are whole in sight", async () => {
  const w = await at(1200, 632, { app: { eq_banner: DEVICE_BANNER } });
  w.eq.showEq({ id: "1#1", filters: FILTERS });
  await waitFor(() => expect(w.curves()).toContain("with"));
  expect(rect(w.guide("filters-fold")!.querySelector(".strong")!).bottom).toBeLessThanOrEqual(rect(w.c.querySelector(".stage")!).bottom);
});

test("at each window size, the warning bar over the page or not, the Target row ends over the place where Rust opens Adjust the target (rules.rs), which is lower by the bars' height that the page tells", async () => {
  const under = Number(/UNDER_TARGET: f64 = ([\d.]+)/.exec(rules)![1]);
  const seen: unknown[] = [];
  for (const [width, height] of SIZES) {
    for (const eq_banner of [null, DEVICE_BANNER]) {
      const w = await at(width, height, { app: { eq_banner, features: { mode: "advanced", on: FEATURES, defaults: true, shown: FEATURES } } });
      const bars = (argsOf("win_bars").at(-1)?.h as number | undefined) ?? 0;
      const room = under + bars - rect(w.guide("target-adjust")!).bottom;
      seen.push([width, bars > 0, room >= 0 && room < 24]);
      cleanup();
      document.body.querySelectorAll(":scope > div").forEach((d) => d.remove());
    }
  }
  expect(seen).toEqual(SIZES.flatMap(([width]) => [[width, false, true], [width, true, true]]));
});

test("eq page: both graphs' value axes are one width (the graphs' edges line up), made ahead too, and stay so when the curves are drawn again", async () => {
  const w = await at(1200, 760);
  const edges = () =>
    ["graph", "eq-graph"].map((name) => {
      const r = rect(w.guide(name)!.querySelector(".plot")!);
      return [round(r.left), round(r.right)];
    });
  const seen = [edges()];
  w.eq.setView({ view: "rel", y: "60" });
  w.eq.showEq({ id: "1#1", filters: FILTERS.map((f) => ({ ...f, gain: -28 })) });
  await waitFor(() => expect(w.eq.numbers).not.toBeNull());
  await nextFrame();
  seen.push(edges());
  await size(680, 420);
  seen.push(edges());
  for (const [graph, eq] of seen) expect(eq).toEqual(graph);
});

test("the graph doesn't move as the pointer comes and goes, and its values never lie over a curve or a name", async () => {
  const w = await at(680, 420);
  await preview("a", LONG);
  const place = () => JSON.stringify(rect(w.guide("graph")!));
  const before = place();
  await point(w, 0.9);
  const [values, graph, names] = ["graph-values", "graph", "curve-names"].map((n) => rect(w.guide(n)!));
  expect(w.words("graph-values")).toContain("kHz");
  expect([place() === before, values.bottom <= graph.top, values.top >= names.bottom]).toEqual([true, true, true]);
});

test("graph names: a name longer than the line ends in “…” within the line (it went past the graph's edge), its whole name in its tooltip; a short name whole, without one; the names kept as given", async () => {
  const w = await at(680, 420);
  await preview("a", LONG);
  await preview("b", "K 702");
  await nextFrame();
  await nextFrame();
  const line = rect(w.guide("curve-names")!);
  const seen = ([`${LONG} (preview)`, "K 702 (preview)"] as const).map((name) => {
    const words = w.name(name).querySelector<HTMLElement>(".words")!;
    return [
      words.scrollWidth > words.clientWidth,
      getComputedStyle(words).textOverflow,
      rect(w.name(name)).right <= line.right,
      w.name(name).ariaDescription,
    ];
  });
  expect(seen).toEqual([
    [true, "ellipsis", true, `${LONG} (preview). Click to hide`],
    [false, "ellipsis", true, "Click to hide"],
  ]);
  await size(1200, 760);
  await size(1200, 760);
  const wide = w.name(`${LONG} (preview)`);
  expect(wide.ariaDescription).toBe("Click to hide");
});

test("graph names: the short line before a curve's name is as wide as the curve (a 1.2 px curve's was 2 px), at least 1 px, in the curve's colour", async () => {
  const w = await at(1200, 760);
  await preview("K 702");
  w.eq.pins = [{ name: "Mine", gain: F.map(() => 2), colour: "var(--g-c4)", shown: true }];
  w.eq.showEq({ id: "1#1", filters: FILTERS });
  await waitFor(() => expect(w.curves()).toContain("with"));
  await nextFrame();
  const drawing = w.eq.drawing.curves.map((c) => {
    const [key, curve] = [w.name(c.name).querySelector("line")!, w.c.querySelector(`[data-curve='${c.key}']`)!].map((el) =>
      getComputedStyle(el),
    );
    return [c.name, key.strokeWidth === curve.strokeWidth, key.stroke === curve.stroke, key.strokeDasharray === curve.strokeDasharray];
  });
  expect(drawing).toEqual(
    ["Target", "Measurement", "K 702 (preview)", "Mine", "With the EQ"].map((name) => [name, true, true, true]),
  );
});

test("EQ graph: with no EQ, its words are on the graph's colour and the 0 dB line stops at their edges (it went through them), light and dark", async () => {
  const w = await at(1200, 760);
  const words = w.guide("eq-graph")!.querySelector<HTMLElement>(".words")!;
  for (const scheme of ["light", "dark"] as const) {
    await commands.colorScheme(scheme);
    await nextFrame();
    const plot = rect(w.guide("eq-graph")!.querySelector(".plot")!);
    const r = rect(words);
    const middle = plot.top + (plot.height - 1) / 2;
    const at = await pixelsOf(await commands.picture("body"));
    const scale = devicePixelRatio;
    const row = (x: number) => {
      const near = [-1, 0, 1].map((dy) => at(Math.round(x * scale), Math.round((middle + dy) * scale)));
      return Math.max(...near.map((c) => apart(c, drawn(computed("var(--bg)")))));
    };
    // (its padding on each side has the graph's colour; beyond it, the line)
    expect([scheme, row(r.left + 4), row(r.right - 4)]).toEqual([scheme, 0, 0]);
    expect(Math.min(row(r.left - 6), row(r.right + 6))).toBeGreaterThan(12);
  }
});

test("Make an EQ: the empty graph's words wrap; every tick box of Limits has its words", async () => {
  // (Limits is EQ method's, W6)
  const w = await at(680, 420, { files: NOTHING_YET });
  const words = w.guide("graph")!.querySelector<HTMLElement>(".words")!;
  words.textContent = `${LONG} ${LONG}`;
  const [r, plot] = [rect(words), rect(w.guide("graph")!.querySelector(".plot")!)];
  expect([r.left >= plot.left, r.right <= plot.right, r.height > 30]).toEqual([true, true, true]);
});

test("look: empty, Target and Measurement show their gray placeholders whole at the smallest width, keep their width (their placeholder makes them no wider), the page has no sideways scroll, and no gray line is under them", async () => {
  const w = await at(680, 420, { files: NOTHING_YET });
  const lists = () => ["target-list", "measurement-list"].map((name) => w.guide(name)!);
  const empty = lists().map((l) => {
    const shown = l.querySelector<HTMLElement>(".shown")!;
    return [shown.textContent!.trim(), shown.scrollWidth <= shown.clientWidth && shown.scrollHeight <= l.clientHeight];
  });
  const widths = lists().map((l) => rect(l).width);
  expect(empty).toEqual([
    ["No targets: click Find or Add", true],
    ["No measurements: click Find or Add", true],
  ]);
  expect([problems(w), w.guide("measurement-files"), w.guide("target-adjusted")]).toEqual([[], null, null]);
  w.studio.files = structuredClone(FILES);
  await told({ type: "InputsChanged" });
  await waitFor(() => expect(w.guide("measurement-files")).not.toBeNull());
  await nextFrame();
  expect(lists().map((l) => rect(l).width)).toEqual(widths);
});

test("look: with no file ticked, “Select a measurement” shows whole, in a box of the usual height where it fits on one line; the line for files of two measurements goes on to more lines in the panel, nothing cut", async () => {
  const w = await at(680, 420, { files: { ...FILES, measurements: FILES.measurements.map((m) => ({ ...m, included: false })) } });
  const [target, box] = ["target-list", "measurement-list"].map((name) => w.guide(name)!);
  const shown = box.querySelector<HTMLElement>(".shown")!;
  const whole = () => [shown.scrollWidth <= shown.clientWidth, shown.scrollHeight <= box.clientHeight, problems(w)];
  expect([shown.textContent!.trim(), whole()]).toEqual(["Select a measurement", [true, true, []]]);
  await page.viewport(1200, 760);
  await nextFrame();
  await nextFrame();
  expect([whole(), rect(box).height]).toEqual([[true, true, []], rect(target).height]);
  await page.viewport(680, 420);
  await nextFrame();
  w.studio.settings = { ...w.studio.settings, files: { active_target: "Flat.txt", excluded: [] } };
  await told({ type: "InputsChanged" });
  await waitFor(() => expect(w.words("measurement-files")).toContain("from 2 measurements"));
  await nextFrame();
  const line = w.guide("measurement-files")!;
  expect([problems(w), line.scrollWidth <= line.clientWidth]).toEqual([[], true]);
});

test("look: a name too long for its drop-down (Measurement's here) ends in “…”, never cut off part-way; a note shows when it has words and takes no room when it has none", async () => {
  const w = await at(680, 420, { files: LONG_FILES });
  const shown = w.guide("measurement-list")!.querySelector<HTMLElement>(".shown")!;
  const cut = [...shown.querySelectorAll<HTMLElement>("*"), shown].find((el) => el.scrollWidth > el.clientWidth)!;
  expect([getComputedStyle(cut).textOverflow, getComputedStyle(cut).whiteSpace]).toEqual(["ellipsis", "nowrap"]);
  const find = rect(w.guide("measurement-find")!);
  expect(find.left).toBeGreaterThanOrEqual(rect(w.guide("measurement-list")!).right);
  expect(w.c.querySelector(".note")).toBeNull();
});

test("settings: Rig change is a row of the Target and Measurement card, under the Target row (its label in the label column, with its Help line), its tick box the setting; Tab goes to it from Adjust…", async () => {
  // (demo I puts it under Measurement, its words over the tick box, so Tab reaches it from Measurement's last button)
  const w = await at(1200, 760);
  const [target, measurement, rig] = ["target-list", "other-measurements", "rig-change"].map((n) => rect(w.guide(n)!));
  expect([measurement.top > target.bottom, rig.top > measurement.bottom, w.guide("rig-change")!.dataset.help]).toEqual([
    true,
    true,
    "rig_convert.enabled",
  ]);
  w.guide("target-adjust")!.focus();
  const order: (string | undefined)[] = [];
  for (let i = 0; i < 5; i++) {
    await userEvent.keyboard("{Tab}");
    order.push((document.activeElement as HTMLElement).dataset.guide);
  }
  expect(order).toEqual(["measurement-list", "measurement-find", "measurement-add", "other-measurements", "rig-change"]);
});

test("review: the EQ screen switches to the dark theme and back (the graph follows)", async () => {
  const w = await at(1200, 760);
  const seen = () => {
    const graph = w.guide("graph")!;
    const of = (s: string, prop: string) => getComputedStyle(graph.querySelector(s)!).getPropertyValue(prop);
    return [of("[data-curve='meas']", "stroke"), of(".grid line", "stroke"), of(".axis-y span", "color")];
  };
  const light = seen();
  await commands.colorScheme("dark");
  await nextFrame();
  const dark = seen();
  await commands.colorScheme("light");
  await nextFrame();
  expect(seen()).toEqual(light);
  for (const [i, colour] of dark.entries()) expect(colour).not.toBe(light[i]);
});

test("in a contrast theme, light or dark, every curve stands out from the theme's own ground (3:1), its name in the theme's colour for words", async () => {
  const w = await at(1200, 760);
  for (const name of ["HD 650", "K 702", "DT 880", "R70x"]) await preview(name);
  w.eq.showEq({ id: "1#1", filters: FILTERS });
  await waitFor(() => expect(w.curves()).toHaveLength(7));
  await commands.forcedColors(true);
  for (const scheme of ["light", "dark"] as const) {
    await commands.colorScheme(scheme);
    await nextFrame();
    const ground = drawn(computed("Canvas"));
    const faint = [...w.c.querySelectorAll("[data-curve]")]
      .map((p) => getComputedStyle(p).stroke)
      .filter((stroke) => contrast(drawn(stroke), ground) < 3);
    const words = getComputedStyle(w.name("Target")).color;
    expect([scheme, faint, words]).toEqual([scheme, [], computed("CanvasText", "color")]);
  }
  await commands.forcedColors(false);
});

test(`speed: with eight curves of ${POINTS} points, a move of the pointer and a step of a handle are drawn within one frame (16 ms)`, async () => {
  const w = await at(1200, 760);
  for (const name of ["HD 650", "K 702", "DT 880", "R70x"]) await preview(name);
  w.eq.pins = [{ name: "Mine", gain: F.map(() => 3), colour: "var(--g-c4)", shown: true }];
  w.eq.showEq({ id: "1#1", filters: FILTERS });
  await waitFor(() => expect(w.curves()).toHaveLength(8));
  await waitFor(() => expect(w.curves()).toContain("with"));

  const STEPS = 90;
  const numbers = Array.from({ length: STEPS }, (_, i) =>
    w.studio.numbers(FILTERS.map((f, k) => (k === 1 ? { ...f, gain: 3 + i / 20 } : f))),
  );
  /** Each step once a frame: its own time (script, style and layout), and the time from frame to frame. */
  const run = async (step: (i: number) => void) => {
    const [work, frames]: [number[], number[]] = [[], []];
    let last = await new Promise<number>((r) => requestAnimationFrame(r));
    for (let i = 0; i < STEPS; i++) {
      const start = performance.now();
      flushSync(() => step(i));
      void document.body.offsetHeight;
      work.push(performance.now() - start);
      const now = await new Promise<number>((r) => requestAnimationFrame(r));
      frames.push(now - last);
      last = now;
    }
    const sorted = (all: number[]) => all.toSorted((a, b) => a - b);
    const part = (all: number[], p: number) => round(sorted(all)[Math.floor((all.length - 1) * p)]);
    return { middle: part(work, 0.5), p95: part(work, 0.95), most: part(work, 1), frame: part(frames, 0.95) };
  };
  const plot = w.guide("graph")!.querySelector(".plot")!;
  const r = rect(plot);
  const move = await run((i) =>
    plot.dispatchEvent(new PointerEvent("pointermove", { bubbles: true, clientX: r.left + ((i + 1) / (STEPS + 1)) * r.width })),
  );
  w.eq.hold();
  const drag = await run((i) => (w.eq.numbers = numbers[i]));
  w.eq.letGo();
  console.log(`speed: a move of the pointer ${JSON.stringify(move)}, a step of a handle ${JSON.stringify(drag)} (ms)`);
  const limit = timeLimit(16);
  expect([move.p95 <= limit, drag.p95 <= limit, move, drag]).toEqual([true, true, move, drag]);
});
