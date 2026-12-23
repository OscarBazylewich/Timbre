// Where the Guide's parts go at the window's sizes: the card never over what the step or its demo is about, all inside
// the window, at 680 px, on laptops at 175 % and at 150 %, at the size it opens at, and in the tracer's smallest
// window. Ported from tests\eq_screen\test_guide.py (names kept).

import { afterEach, expect, test } from "vitest";
import { page, userEvent } from "vitest/browser";
import { named, type Action, type Demo, type Step } from "../../../src/lib/guide";
import { box } from "../../../src/lib/guide/place";
import { drawnAgain, eqPage, inside, putBack, rect, shared, SIZES, tracerPage, until, atOnce } from "../../guide/laid";
import { everyAction, traceSteps } from "../../guide/steps";
import Rows from "../../guide/Rows.svelte";
import { USUAL, SMALL } from "../tracer/open";
import { timeLimit } from "../../kit/time";

afterEach(putBack);

test("the window still moves by its top bar during a Guide: only the Guide's card and its list of steps take the pointer from the bar", async () => {
  const w = await eqPage();
  const g = await w.start({ still: true });
  g.guide.openList();
  const moves = (el: Element) => getComputedStyle(el).getPropertyValue("app-region");
  const bar = document.querySelector(".topbar")!;
  expect(moves(bar)).toBe("drag");
  expect([g.guide.root!, g.q(".shade")!].map(moves)).not.toContain("no-drag");
  expect([g.card(), g.q(".guide-steps")!].map(moves)).toEqual(["no-drag", "no-drag"]);
});

type Guided = Awaited<ReturnType<Awaited<ReturnType<typeof eqPage>>["start"]>>;
const SHOWN = "list,menu,window,note,picture".split(",");

/** What the card may not cover now: the control pointed at, the pointer, what the demo shows, the text it types. */
function covered(g: Guided): string[] {
  const card = rect(g.card());
  const over: string[] = [];
  const look = (name: string, r: Parameters<typeof shared>[0] | null | undefined) => {
    if (r && shared(card, r) > 0) over.push(`${name} (${Math.round(shared(card, r))} px²)`);
  };
  look("the control pointed at", g.guide.ringed);
  const { pointer, arrived, playing } = g.guide;
  if (playing && arrived && pointer) look("the pointer", box(pointer.x, pointer.y, 1, 1));
  for (const kind of SHOWN) for (const el of g.all(`[data-shown='${kind}']`)) look(`the ${kind}`, rect(el));
  for (const t of g.guide.typed) look("the typed text", t.at);
  return over;
}

for (const [width, height] of SIZES) {
  test(`at ${width} × ${height} the card is never over what a demo points at or shows, and all is inside the window`, { timeout: timeLimit(60_000) }, async () => {
    const w = await eqPage(width, height);
    const g = await w.start({ at: 1, still: true });
    const wrong = new Set<string>();
    // (each line's moment with the pointer at rest: the card has had the time to move)
    const lines = everyAction(w.eq).filter((a) => a.say).length;
    g.guide.setSpeed(4);
    g.guide.play();
    let last = -2;
    let still = 0;
    await until(() => {
      const { line, pointer } = g.guide;
      const at = line * 1e6 + (pointer?.x ?? 0) * 1e3 + (pointer?.y ?? 0);
      still = at === last ? still + 1 : 0;
      last = at;
      if (still < 2 || !g.guide.playing) return !g.guide.playing;
      for (const c of covered(g)) wrong.add(`${line + 1}: ${c}`);
      if (!inside(rect(g.card()), 7.5)) wrong.add(`${line + 1}: the card is outside`);
      for (const kind of SHOWN) for (const el of g.all(`[data-shown='${kind}']`)) if (!inside(rect(el), 0)) wrong.add(`${line + 1}: the ${kind} is outside`);
      return false;
    });
    expect([...wrong]).toEqual([]);
    expect(lines).toBe(10);
    expect(g.guide.errors).toEqual([]);
  });

  test(`at ${width} × ${height} a step's card is off its lit controls and all of it shows, on a step with one and with two`, async () => {
    const w = await eqPage(width, height);
    const g = await w.start({ still: true });
    for (const i of [0, 1, 5]) {
      await g.guide.go(i);
      g.guide.stopDemo();
      await drawnAgain(1);
      const card = rect(g.card());
      expect(inside(card, 7.5), g.title()!).toBe(true);
      for (const name of ["steps", "close", "play", "back", "next"]) expect(shared(rect(g.own(name)), card)).toBeGreaterThan(0);
      const words = g.q(".middle")!;
      // (the tests' own second step has twice the lines of any real one)
      if (i !== 1) expect(words.scrollHeight, g.title()!).toBeLessThanOrEqual(words.clientHeight);
      for (const hole of g.guide.holes) expect(shared(card, hole), g.title()!).toBe(0);
    }
  });
}

for (const [width, height] of [SMALL, USUAL]) {
  test(`in the tracer's window at ${width} × ${height} the card is off the image that a demo draws on, and off its controls`, async () => {
    const w = await tracerPage([width, height]);
    const g = await w.start({ still: true }, traceSteps());
    for (const i of [1, 2]) {
      await g.guide.go(i);
      g.guide.play();
      await until(() => g.guide.ringed);
      await new Promise((r) => setTimeout(r, 200));
      expect(covered(g), g.title()!).toEqual([]);
      expect(inside(rect(g.card()), 7.5)).toBe(true);
    }
  });
}

const one = (demo: readonly Action[], more: Partial<Step> = {}): Step[] => [
  { chapter: "1 · Select", title: "Select a target", text: "The target ".repeat(20), target: () => named("target-list"), demo, ...more },
];

test("guide: the card keeps off a rectangle and a control that the demo uses (the last of them and a window of the demo 8 times), goes off a marker, and is placed again when the markers show; a demo's list is as wide as its drop-down", async () => {
  const w = await eqPage();
  const g = await w.start({ still: true }, one([
    {
      say: "Look",
      run: async (demo) => {
        demo.keepClear(box(620, 100, 560, 640));
        demo.keepClear(() => named("eq-graph"));
        demo.list(() => named("target-list"), ["Harman 2018", "Flat"]);
        await demo.wait(60_000);
      },
    },
  ]));
  g.guide.play();
  await until(() => g.shown("list"));
  await new Promise((r) => setTimeout(r, 200));
  const card = () => rect(g.card());
  expect(shared(card(), { left: 620, top: 100, right: 1180, bottom: 740 })).toBe(0);
  expect(shared(card(), rect(w.guide("eq-graph")!))).toBe(0);
  expect(Math.round(rect(g.shown("list")!).width)).toBe(Math.round(rect(w.guide("target-list")!).width));
  await g.guide.end();
  const marks = await w.start({ animations: false }, one([{ at: () => named("graph"), say: "The graph" }]));
  marks.guide.stopDemo();
  marks.guide.card = { x: 200, y: 200 };
  marks.guide.play();
  await drawnAgain();
  expect(marks.marks()).toEqual([1]);
  expect(shared(rect(marks.card()), rect(marks.q("[data-marker]")!))).toBe(0);
});

test("guide: two lit parts that touch or almost touch (step 1's Target and Measurement rows) are lit as one, the ring's sides running straight past where they meet (no notch)", async () => {
  const w = await eqPage();
  const make = (top: number) => {
    const el = document.createElement("div");
    el.style.cssText = `position: absolute; left: 100px; top: ${top}px; width: 300px; height: 60px`;
    w.host.append(el);
    return el;
  };
  const [a, b] = [make(200), make(270)];
  const g = await w.start({ still: true }, one([], { target: () => [a, b], demo: undefined }));
  expect(g.guide.holes).toEqual([{ left: 94, top: 194, right: 406, bottom: 336 }]);
  a.remove();
  b.remove();
});

test("while a demo plays in a small window the card leaves out the step's words, and has them again after", async () => {
  const w = await eqPage(680, 420);
  const g = await w.start({ still: true }, one([
    { say: "Look", run: async (demo) => (demo.window(Rows, { count: 30 }, { title: "Find", width: 720, height: 360 }), demo.wait(60_000)) },
  ]));
  const words = () => g.q(".words")!.checkVisibility();
  expect(words()).toBe(true);
  g.guide.play();
  await until(() => g.shown("window"));
  await new Promise((r) => setTimeout(r, 200));
  expect([words(), g.all(".lines li").map((li) => li.innerText)]).toEqual([false, ["1. Look"]]);
  // (its buttons are all there)
  for (const name of ["play", "pause", "stop", "back", "next", "close", "steps"]) expect(g.own(name).checkVisibility(), name).toBe(true);
  expect(shared(rect(g.card()), rect(g.shown("window")!))).toBe(0);
  g.guide.stopDemo();
  await drawnAgain();
  expect(words()).toBe(true);
});

test("a window made smaller and larger: the card, the list of steps and what a demo shows stay inside it", async () => {
  const w = await eqPage();
  const g = await w.start({ at: 1, still: true });
  for (const [width, height] of [...SIZES, [900, 500], [1600, 1000]]) {
    await page.viewport(width, height);
    await drawnAgain();
    expect(inside(rect(g.card()), 7.5), `${width} × ${height}`).toBe(true);
    await userEvent.click(g.own("steps"));
    expect(inside(rect(g.q(".guide-steps")!), 7.5), `${width} × ${height}`).toBe(true);
    g.guide.closeList();
  }
  atOnce(g.guide);
});

const [SMALLEST, LAPTOP, , OPENS] = SIZES;
/** From one of the window's sizes to another. */
const RESIZED = [
  ...[SMALLEST, LAPTOP, [720, 480], [800, 500], [1500, 900]].map((to) => [OPENS, to]),
  [SMALLEST, OPENS],
];

test("a window, a list and a message that a demo shows are fitted again when the window is resized: as wide, as high and where they are when the step is opened at that size, with the card off them", { timeout: timeLimit(60_000) }, async () => {
  const w = await eqPage();
  const box = () => named("target-list");
  const SHOWS: Record<string, (demo: Demo) => unknown> = {
    window: (demo) => demo.window(Rows, { count: 24 }, { title: "Find", width: 720, height: 360 }),
    "a tall window": (demo) => demo.window(Rows, { count: 40 }, { title: "Find", width: 560 }),
    list: (demo) => demo.list(box, ["Harman 2018", "Flat"]),
    note: (demo) => void demo.note("Calculated in 3.4 s: 5 filters", box, { hold: 60_000 }).catch(() => {}),
  };
  const look = (g: Guided) => {
    const shown = g.q("[data-shown]")!;
    const { left, top, width, height } = rect(shown);
    return {
      at: [left, top, width, height].map(Math.round),
      most: shown.style.maxHeight,
      inside: inside(rect(shown), 7.5) && inside(rect(g.card()), 7.5),
      under: Math.round(shared(rect(g.card()), rect(shown))),
      // (the card with the step's words where they are read as it opens)
      words: g.q(".words")!.checkVisibility(),
    };
  };
  for (const [name, show] of Object.entries(SHOWS)) {
    const play = async () => {
      const g = await w.start({ still: true }, one([{ say: "Look", run: async (demo) => (show(demo), demo.wait(60_000)) }]));
      g.guide.play();
      await until(() => g.q("[data-shown]"));
      await drawnAgain(4);
      return g;
    };
    for (const [from, [width, height]] of RESIZED) {
      await page.viewport(from[0], from[1]);
      const g = await play();
      await page.viewport(width, height);
      await drawnAgain(4);
      const resized = look(g);
      await g.guide.end();
      const there = await play();
      const opened = look(there);
      await there.guide.end();
      const what = `${name}, ${from.join(" × ")} to ${width} × ${height}`;
      expect(resized, what).toEqual(opened);
      expect([opened.inside, opened.under], what).toEqual([true, 0]);
    }
  }
});

test("a message over a control, or in its corner, stays inside the window when the window is resized, also when the control is out of sight then", { timeout: timeLimit(60_000) }, async () => {
  const w = await eqPage();
  for (const [name, place] of [["filters-fold", "over"], ["filters-fold", "inside"], ["eq-graph", "over"], ["eq-graph", "inside"], ["eq-method", "inside"]] as const) {
    for (const [from, to] of RESIZED) {
      await page.viewport(from[0], from[1]);
      const demo: Parameters<typeof one>[0] = [{ note: () => named(name), text: "Calculated in 3.4 s: 5 filters", place, hold: 60_000 }];
      const g = await w.start({ still: true }, one(demo));
      g.guide.play();
      await until(() => g.q("[data-shown]"));
      await page.viewport(to[0], to[1]);
      await drawnAgain(4);
      expect(inside(rect(g.q("[data-shown]")!), 7.5), `${place} ${name}, ${from.join(" × ")} to ${to.join(" × ")}`).toBe(true);
      await g.guide.end();
    }
  }
});

test("in the smallest window with Windows' animation effects off the card is narrower and off the lit controls, also when it can't keep off every marker", async () => {
  const w = await eqPage(680, 420);
  const g = await w.start({ animations: false });
  await until(() => g.marks().length);
  await drawnAgain();
  // (the graph's marker has no free place there)
  expect(g.marks()).toEqual([1, 2]);
  expect(g.guide.holes).toHaveLength(2);
  for (const hole of g.guide.holes) expect(shared(rect(g.card()), hole)).toBe(0);
  expect(inside(rect(g.card()), 7.5)).toBe(true);
});

test("the pointer of a demo heading within 24 px of the card moves the card off that place at once; further away it stays", async () => {
  const w = await eqPage();
  const seen: Record<string, unknown> = {};
  for (const [how, away] of [["on it", -40], ["20 px beside it", 20], ["30 px beside it", 30]] as const) {
    let gone!: () => void;
    const there = new Promise<void>((r) => (gone = r));
    const g = await w.start({ still: true }, one([
      {
        say: "Look",
        run: async (demo) => {
          const was = rect(g.card());
          const to = { x: was.left - away, y: was.top + was.height / 2 };
          const going = demo.move(to, 60_000);
          // (nothing has been waited for: not the 0.12 s of a card placed after a move)
          const { x, y } = g.guide.card;
          const now = { left: x, top: y, right: x + was.width, bottom: y + was.height };
          const clear = { left: to.x - 70, top: to.y - 50, right: to.x + 70, bottom: to.y + 50 };
          seen[how] = [x !== Math.round(was.left) || y !== Math.round(was.top), shared(now, clear) === 0];
          gone();
          await going;
        },
      },
    ]));
    g.guide.play();
    await there;
    await g.guide.end();
  }
  expect(seen).toEqual({ "on it": [true, true], "20 px beside it": [true, true], "30 px beside it": [false, false] });
});
