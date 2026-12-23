// The steps of Make an EQ's Guide (src\lib\guide\steps\eq) over the whole page: each step's controls are there and in
// sight in every state of the page and at every size, its card off what it lights, its tab and fold shown and yours put
// back. Ported from tests\eq_screen\test_guide.py, test_guide_manual_step.py and test_features_page.py (names kept).

import { afterEach, expect, test } from "vitest";
import { commands, page } from "vitest/browser";
import { problems, type Guide } from "../../../src/lib/guide";
import { allSeen, named, scrollAllIntoSight, scrollIntoSight } from "../../../src/lib/guide/measure";
import { called } from "../../../src/lib/api/mock";
import { listenOf } from "../../../src/screens/eq/listen/listen.svelte";
import { runsOf } from "../../../src/screens/eq/method/runs.svelte";
import { drawnAgain, inside, rect, shared, SIZES, until } from "../../guide/laid";
import { allBack, at, card, eqWindow, goTo, hasRoom, key, lit, own, playsWhole, text, changes } from "../../guide-eq/laid";
import { deeds, KINDS, type Kind } from "../../guide-eq/stand";
import { timeLimit } from "../../kit/time";

afterEach(allBack);

/** The steps that can be shown (the others are gray in the list). */
const ready = (guide: Guide) => guide.steps.filter((s) => s.ready?.() !== false);
const words = () => card().querySelector<HTMLElement>(".words")!;
const lines = () => Math.round(words().offsetHeight / parseFloat(getComputedStyle(words()).lineHeight));

/** (test_guide.py's name; its count of five was of one step) */
const MARKED =
  "guide: with Windows' animation effects off, a step's demo is numbered markers on its controls and a list in the card (nothing moves)";

/** Each step shown in turn: what is wrong with its place in the window. */
async function placed(guide: Guide, here: string): Promise<void> {
  for (const [i, s] of guide.steps.entries()) {
    await goTo(guide, i);
    // (a gray step with no control: the next one that has shows)
    if (guide.i !== i && s.ready?.() === false) continue;
    await drawnAgain();
    guide.place();
    await drawnAgain(1);
    const of = `${here}: ${s.title}`;
    expect([guide.i, lines() <= 5, inside(rect(card()), 7.5), guide.holes.length > 0], of).toEqual([i, true, true, true]);
    if (hasRoom(guide)) for (const h of guide.holes) expect(shared(rect(card()), h), of).toBe(0);
  }
}

test("guide: every step of Make an EQ's Guide points at a control that's there and in sight", { timeout: timeLimit(60_000) }, async () => {
  for (const kind of KINDS) {
    const w = await eqWindow(kind);
    const guide = await w.begin();
    expect(await problems(ready(guide)), kind).toEqual([]);
    expect(guide.steps, kind).toHaveLength(28);
    await allBack();
  }
});

for (const size of SIZES) {
  test(`at ${size.join(" × ")}, in every state of the page: the card of each step is inside the window, off what it lights where there is room, with five lines of words or fewer`, { timeout: timeLimit(90_000) }, async () => {
    for (const kind of KINDS) {
      const w = await eqWindow(kind, { size });
      const guide = await w.begin();
      await placed(guide, kind);
      expect(guide.errors).toEqual([]);
      await allBack();
    }
  });
}

test("with the bar over Make an EQ (its EQ can't play), at the window's smallest size, which is higher by the bar then: each step's card is inside the window, off what it lights where there is room, and its control in sight", { timeout: timeLimit(90_000) }, async () => {
  for (const kind of ["nothing", "result"] as const) {
    const w = await eqWindow(kind, { size: SIZES[0], bar: true });
    const high = w.host.querySelector<HTMLElement>(".bars")!.offsetHeight;
    await page.viewport(SIZES[0][0], SIZES[0][1] + high);
    await drawnAgain();
    const guide = await w.begin();
    expect(high, kind).toBeGreaterThan(40);
    expect(await problems(ready(guide)), kind).toEqual([]);
    await placed(guide, `${kind}, with the bar`);
    expect(guide.errors).toEqual([]);
    await allBack();
  }
});

for (const size of SIZES.slice(1)) {
  test(`with the bar over Make an EQ, at ${size.join(" × ")}: the card of each step is inside the window, off what it lights where there is room, with five lines of words or fewer`, { timeout: timeLimit(90_000) }, async () => {
    const w = await eqWindow("result", { size, bar: true });
    const guide = await w.begin();
    await placed(guide, "with the bar");
    expect([w.host.querySelector(".bars") !== null, guide.errors]).toEqual([true, []]);
  });
}

test("what lies behind Calculate's bar is out of sight for the Guide, which scrolls it clear; the bar's own buttons scroll nothing", async () => {
  const w = await eqWindow("curves");
  (w.guide("eq-settings") as HTMLDetailsElement).open = true;
  await drawnAgain();
  const bar = w.host.querySelector<HTMLElement>("[data-stays]")!;
  const panel = w.host.querySelector<HTMLElement>(".panel")!;
  const calculate = named("calculate")!;
  const behind = [...w.guide("eq-settings")!.querySelectorAll<HTMLElement>("input, button")].filter((el) => el.checkVisibility())[4];
  const hide = () => {
    panel.scrollTop += rect(behind).top - rect(bar).top - 4;
    return allSeen(behind);
  };
  const clear = () => allSeen(behind) && rect(behind).bottom <= rect(bar).top;
  const seen: Record<string, unknown> = {};
  seen.hidden = hide();
  scrollIntoSight(behind);
  seen.one = clear();
  hide();
  scrollAllIntoSight([behind]);
  seen.all = clear();
  hide();
  scrollAllIntoSight([behind, calculate]);
  seen.withCalculate = clear() && allSeen(calculate);
  const at = panel.scrollTop;
  scrollIntoSight(calculate);
  scrollAllIntoSight([calculate]);
  seen.moved = panel.scrollTop - at;
  expect(seen).toEqual({ hidden: false, one: true, all: true, withCalculate: true, moved: 0 });
});

test("guide: at the window's smallest size too every step of Make an EQ's Guide points at a control that's there and in sight", { timeout: timeLimit(60_000) }, async () => {
  for (const kind of ["nothing", "result"] as const) {
    const w = await eqWindow(kind, { size: SIZES[0] });
    const guide = await w.begin();
    expect(await problems(ready(guide)), kind).toEqual([]);
    await allBack();
  }
});

test("guide: at the window's smallest size the Guide shows each step's control in sight as it goes from step to step (the page scrolled once it's laid out again: a fold the step before opened is closed by then)", { timeout: timeLimit(60_000) }, async () => {
  const w = await eqWindow("result", { size: SIZES[0] });
  const guide = await w.begin();
  const lost: string[] = [];
  for (const s of guide.steps) {
    await until(() => guide.face?.title === s.title);
    guide.stopDemo();
    await drawnAgain();
    const seen = lit(guide).some((el) => {
      const { left, top, width, height } = rect(el);
      const [x, y] = [left + Math.min(width / 2, 60), top + Math.min(height / 2, 20)];
      return x > 0 && y > 0 && x < innerWidth && y < innerHeight;
    });
    if (!seen) lost.push(s.title);
    key("ArrowRight");
  }
  expect([lost, guide.open]).toEqual([[], false]);
});

test("guide: → steps through every step to Done; the Settings fold is as it was", { timeout: timeLimit(60_000) }, async () => {
  for (const open of [false, true]) {
    const w = await eqWindow("result");
    const fold = () => w.guide<HTMLDetailsElement>("eq-settings")!.open;
    if (open) w.guide("eq-settings")!.querySelector("summary")!.click();
    await drawnAgain();
    const before = fold();
    const guide = await w.begin();
    const seen: string[] = [];
    while (guide.open && seen.length < 40) {
      await guide.settled;
      seen.push(guide.face!.title);
      key("ArrowRight");
      await drawnAgain(1);
    }
    expect(seen).toEqual(guide.steps.map((s) => s.title));
    expect([before, fold()]).toEqual([open, open]);
    await allBack();
  }
});

for (const size of [SIZES[3], SIZES[0]]) {
  test(`${MARKED}, at ${size.join(" × ")}`, { timeout: timeLimit(60_000) }, async () => {
    const bare: string[] = [];
    for (const kind of ["curves", "result"] as const) {
      const w = await eqWindow(kind, { size });
      const guide = await w.begin({ animations: false });
      for (const [i, s] of guide.steps.entries()) {
        await guide.go(i);
        guide.play();
        // (the floating graph comes with a page that scrolled)
        const page = async () => ({ ...(await w.now("[data-guide='live-graph']")), scrolled: [] });
        const before = await page();
        await drawnAgain();
        const here = `${kind}: ${s.title}`;
        const marks = [...document.querySelectorAll<HTMLElement>("[data-marker]")];
        const said = [...card().querySelectorAll<HTMLElement>(".lines li")].map((li) => text(li)!);
        expect(said.length, here).toBeGreaterThan(0);
        expect(said.filter((line, n) => !line.startsWith(`${n + 1}. `)), here).toEqual([]);
        expect(marks.every((m) => Number(m.dataset.marker) <= said.length && shared(rect(m), rect(card())) === 0), here).toBe(true);
        if (!marks.length) bare.push(here);
        expect([inside(rect(card()), 7.5), guide.pointer, document.querySelector("[data-pointer]")], here).toEqual([true, null, null]);
        expect(changes(before, await page()), here).toEqual([]);
      }
      expect(guide.errors).toEqual([]);
      await allBack();
    }
    // (in the smallest window a control can be out of sight, or under the card)
    if (size === SIZES[3]) expect(bare).toEqual([]);
  });
}

test("a step shows its tab, its way and its fold, and yours come back when the step is left", { timeout: timeLimit(60_000) }, async () => {
  const PANE: Record<string, string> = Object.fromEntries([
    ...["How to make an EQ", "Select a target", "Adjust the target (optional)", "Select your IEM or headphone", "Many results?"].map((t) => [t, "Choose"]),
    ...["More than one measurement of the same model?", "Measured on a different rig?", "Automatic or manual", "Your EQ app"].map((t) => [t, "Choose"]),
    ...["Default values", "The settings that the app tries", "Custom values", "Calculate", "Or make it manually"].map((t) => [t, "Choose"]),
    ...["History", "Do you have only an image of a graph?", "Settings"].map((t) => [t, "Choose"]),
    ...["Your result", "Edit the filters", "Edit on the EQ graph", "Save it, or use it on a device", "Your EQs to compare"].map((t) => [t, "Your result"]),
  ]);
  for (const pane of ["choose", "result"] as const) {
    const w = await eqWindow("result");
    w.eq.pane = pane;
    await drawnAgain();
    const yours = pane === "choose" ? "Choose" : "Your result";
    const front = () => text(document.querySelector(".make-eq .panel [role='tab'][aria-selected='true']"));
    const guide = await w.begin();
    for (const [i, s] of guide.steps.entries()) {
      await goTo(guide, i);
      // (the last step lights Settings to try too)
      expect(front(), s.title).toBe(PANE[s.title] ?? (s.title.startsWith("Help") ? "Choose" : yours));
      const open = ["Default values", "Custom values", "Settings"].includes(s.title);
      if (front() === "Choose") expect(w.guide<HTMLDetailsElement>("eq-settings")!.open, s.title).toBe(open);
      const filters = ["Edit the filters", "Edit on the EQ graph"].includes(s.title);
      expect(w.guide<HTMLDetailsElement>("filters-fold")!.open, s.title).toBe(filters);
    }
    await guide.end();
    await drawnAgain();
    expect([front(), w.eq.pane, w.eq.guided]).toEqual([yours, pane, null]);
    await allBack();
  }
});

/** The gray steps of the list. */
const GRAY: Record<Kind, string[]> = {
  nothing: [
    "Check it on the graph", "Graph views", "Your result", "Edit the filters", "Edit on the EQ graph",
    "Save it, or use it on a device", "Listen", "Your EQs to compare", "Compare by ear",
  ],
  curves: [],
  changed: [],
  result: [],
  manual: [],
};

test("with nothing selected the steps about a graph, a result and Listen are gray in the list, and → passes over those with no control; with curves none is gray", async () => {
  for (const kind of KINDS) {
    const w = await eqWindow(kind);
    const guide = await w.begin();
    guide.openList();
    await drawnAgain();
    const gray = [...document.querySelectorAll(".guide [role='option'].gray")].map((o) => text(o)!);
    for (const title of GRAY[kind]) expect(gray.some((t) => t.includes(title)), `${kind}: ${title}`).toBe(true);
    expect(gray, kind).toHaveLength(GRAY[kind].length);
    await allBack();
  }
  const w = await eqWindow("nothing");
  const guide = await w.begin();
  const seen: string[] = [];
  while (guide.open && seen.length < 40) {
    await guide.settled;
    seen.push(guide.face!.title);
    key("ArrowRight");
    await drawnAgain(1);
  }
  expect(guide.steps.map((s) => s.title).filter((t) => !seen.includes(t))).toEqual([
    "Your result",
    "Edit the filters",
    "Save it, or use it on a device",
    "Listen",
    "Compare by ear",
  ]);
  expect(guide.errors).toEqual([]);
});

test("before a result there is an example on the real card in the steps about a result, and it goes with them: no EQ is made, kept in History or heard", { timeout: timeLimit(30_000) }, async () => {
  const w = await eqWindow("curves");
  const before = await w.now();
  const guide = await w.begin();
  for (const title of ["Your result", "Edit the filters", "Edit on the EQ graph", "Save it, or use it on a device"]) {
    await goTo(guide, at(guide, title));
    expect(text(w.guide("result-line")), title).toContain("An example for the Guide, from your files");
    expect(text(words()), title).toMatch(/\(Before you calculate, this is an example from your files\.\)$/);
    expect(w.host.querySelectorAll("[data-handle]"), title).toHaveLength(6);
    expect([w.eq.shown, runsOf(w.eq).run, w.eq.history, listenOf(w.eq).versions.all.map((v) => v.key)], title).toEqual([null, null, [], ["off"]]);
  }
  await goTo(guide, at(guide, "Listen"));
  expect(w.eq.guided?.run ?? null).toBeNull();
  await goTo(guide, at(guide, "Your result"));
  await guide.end();
  await drawnAgain();
  expect(changes({ ...before, focus: null }, { ...(await w.now()), focus: null })).toEqual([]);
  expect(deeds()).toEqual(expect.not.arrayContaining(["hist_add", "eq_export", "listen_save", "eq_edit"]));
});

test("with an EQ of yours the steps about a result show it, with no word of an example", async () => {
  for (const kind of ["result", "manual"] as const) {
    const w = await eqWindow(kind);
    const guide = await w.begin();
    await goTo(guide, at(guide, "Your result"));
    expect([text(words())!.includes("example"), w.eq.guided?.run ?? null, w.guide("result-line")?.innerText ?? ""]).toEqual([false, null, expect.not.stringContaining("example")]);
    await allBack();
  }
});

test("an example that Rust can't make: the steps with no controls then are passed over, and the Guide goes on", async () => {
  const w = await eqWindow("curves", { rust: { eq_example_filters: () => Promise.reject(new Error("no example")) } });
  const guide = await w.begin();
  // (Your result and the filters have no controls then: the Guide goes to the next step that has)
  await goTo(guide, at(guide, "Your result"));
  expect([guide.face?.title, w.eq.guided?.run ?? null, guide.open]).toEqual(["Edit on the EQ graph", null, true]);
  expect(text(words())).not.toContain("example");
});

test("a target changed for the measurement's rig: the step tells both rigs and lights the target's name on the graph; else it lights the measurement's line", async () => {
  const seen: unknown[] = [];
  for (const kind of ["changed", "curves", "nothing"] as const) {
    const w = await eqWindow(kind);
    const guide = await w.begin();
    await goTo(guide, at(guide, "Measured on a different rig?"));
    seen.push([text(words())!.split(". ")[0], lit(guide).map((el) => el.dataset.guide ?? el.className.split(" ")[0])]);
    await allBack();
  }
  expect(seen).toEqual([
    ["Your measurement is from the B&K 5128, and the target is for the 711-type coupler", ["curve-names"]],
    ["The line below Measurement shows its rig (B&K 5128, 711 coupler…)", ["measurement-files"]],
    ["The line below Measurement shows its rig (B&K 5128, 711 coupler…)", ["field"]],
  ]);
});

test("Your EQ app: with an app chosen its ⓘ is lit too; with none, only the list, and the words say when the ⓘ shows", async () => {
  const seen: unknown[] = [];
  for (const app of ["poweramp", null]) {
    const w = await eqWindow("curves", { settings: { eq_app: app } });
    const guide = await w.begin();
    await goTo(guide, at(guide, "Your EQ app"));
    seen.push([w.guide("eq-app-about") !== null, guide.holes.length, text(words())!.includes("With an app selected")]);
    expect(await problems([guide.steps[guide.i]])).toEqual([]);
    await allBack();
  }
  expect(seen).toEqual([[true, 2, false], [false, 1, true]]);
});

test("Default values: with the automatic settings off, its own words and demo (no “default” shows)", async () => {
  const w = await eqWindow("curves", { settings: { "auto.enabled": false } });
  const guide = await w.begin();
  await goTo(guide, at(guide, "Default values"));
  expect(card().querySelectorAll(".lines li")).toHaveLength(2);
  expect(text(words())).not.toContain("Point at “default”");
  expect(await problems([guide.steps[guide.i]])).toEqual([]);
});

test("guide: the step “Or make it manually” lights Add filter with An empty EQ in Start from, and not with Pasted filters (Add filter hidden there)", async () => {
  const names: Record<string, (string | undefined)[]> = {};
  for (const source of ["empty", "paste"]) {
    const w = await eqWindow("curves");
    const guide = await w.begin();
    await goTo(guide, at(guide, "Or make it manually"));
    w.eq.guided = { ...w.eq.guided, source };
    await drawnAgain();
    names[source] = lit(guide).map((el) => el.dataset.guide);
    await allBack();
  }
  expect([names.empty.includes("hand-add"), names.paste.includes("hand-add"), names.paste.includes("hand-start")]).toEqual([true, false, true]);
});

test("guide: on Simple every step that stays points at a control in sight", { timeout: timeLimit(60_000) }, async () => {
  for (const kind of KINDS) {
    const w = await eqWindow(kind, { shown: [] });
    const guide = await w.begin();
    expect(guide.steps, kind).toHaveLength(16);
    expect(await problems(ready(guide)), kind).toEqual([]);
    await allBack();
  }
});

test("guide: on Simple no demo action goes to a hidden feature's control", async () => {
  const hidden = new Set<string>();
  const w = await eqWindow("result");
  const all = [...w.host.querySelectorAll<HTMLElement>("[data-guide]")].map((el) => el.dataset.guide!);
  await allBack();
  const simple = await eqWindow("result", { shown: [] });
  const now = new Set([...simple.host.querySelectorAll<HTMLElement>("[data-guide]")].map((el) => el.dataset.guide!));
  for (const name of all) if (!now.has(name)) hidden.add(name);
  expect(hidden.size).toBeGreaterThan(5);
  // (a step's action whose control is gone would be a problem; a demo's own calls look for their controls as they play)
  const guide = await simple.begin();
  const asked = new Set<string>();
  const find = Document.prototype.querySelector;
  Document.prototype.querySelector = function (this: Document, selector: string) {
    const found = find.call(this, selector);
    const name = /\[data-guide=['"]([^'"]+)['"]\]/.exec(selector)?.[1];
    if (name && hidden.has(name) && found) asked.add(name);
    return found;
  } as typeof find;
  try {
    expect(await problems(ready(guide))).toEqual([]);
  } finally {
    Document.prototype.querySelector = find;
  }
  expect([...asked]).toEqual([]);
});

test("Open Help on the last step ends the Guide, then opens Help", async () => {
  const order: unknown[] = [];
  let guide: Guide | null = null;
  const w = await eqWindow("result", { rust: { help_open: () => void order.push(["help", guide?.open, w.eq.guided]) as never } });
  guide = await w.begin();
  await goTo(guide, guide.steps.length - 1);
  const button = [...card().querySelectorAll("button")].find((b) => text(b) === "Open Help")!;
  button.click();
  await until(() => order.length);
  expect(order).toEqual([["help", false, null]]);
  expect(called().filter((c) => c.name === "help_open")).toHaveLength(1);
});

test("guide: when the Guide ends, the focus goes back to the control that had it (Calculate, after the demo of Calculate; the tracer's Guide button), else to a control in sight (it stayed on the hidden Guide)", async () => {
  const w = await eqWindow("result", { size: [1200, 632] });
  for (const ending of ["after the demo of Calculate", "on the first step"]) {
    const calculate = w.guide("calculate")!;
    calculate.scrollIntoView({ block: "center" });
    calculate.focus({ preventScroll: true });
    await drawnAgain();
    const { scrolled } = await w.now();
    const guide = await w.begin();
    // (the step before it takes Calculate away for a moment: Manual's rows show)
    if (ending.startsWith("after")) {
      for (const title of ["Automatic or manual", "Calculate"]) {
        await goTo(guide, at(guide, title));
        await playsWhole(guide);
      }
    }
    key("Escape");
    await drawnAgain();
    const now = w.guide("calculate")!;
    expect([guide.open, document.activeElement === now, inside(rect(now))], ending).toEqual([false, true, true]);
    expect((await w.now()).scrolled, ending).toEqual(scrolled);
  }
});

test("Make an EQ's Guide in a contrast theme: what is lit has its frame, and the card is off it", async () => {
  await commands.forcedColors(true);
  const w = await eqWindow("result");
  const guide = await w.begin();
  for (const title of ["Select a target", "Your result", "Listen"]) {
    await goTo(guide, at(guide, title));
    await drawnAgain();
    guide.place();
    await drawnAgain(1);
    for (const h of guide.holes) expect(shared(rect(card()), h), title).toBe(0);
    expect(own("stop") ?? own("play"), title).not.toBeNull();
  }
});
