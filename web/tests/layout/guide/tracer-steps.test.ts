// The tracer's Guide (src\lib\guide\steps\tracer) over its window: each step's controls are there with every kind of
// picture, the card is off what is lit, and however and whenever it ends the window, the session behind it and the
// focus are as before; with a picture of yours nothing is asked of Rust. Ported from tests\eq_screen\test_guide.py,
// test_picture_wait.py, tests\tracer\test_trace_window.py and test_trace_graph_type.py (names kept).

import { afterEach, expect, test } from "vitest";
import { commands, userEvent } from "vitest/browser";
import { problems, type Guide } from "../../../src/lib/guide";
import { traceSteps } from "../../../src/lib/guide/steps/tracer/steps";
import { bubbleWords } from "../../../src/lib/ui/bubbles.svelte";
import { atOnce, drawnAgain, inside, rect, shared, until } from "../../guide/laid";
import { allBack, card, ENDS, goTo, key, KINDS, own, playsWhole, tracerWindow } from "../../guide-tracer/laid";
import { SMALL, USUAL } from "../tracer/open";
import { timeLimit } from "../../kit/time";

afterEach(allBack);

/** The tracer's usual window, a 1920 x 1200 laptop at 150 % and at 175 %, and its smallest. */
const SIZES = [USUAL, [1200, 632], [1077, 529], SMALL];

const at = (guide: Guide, title: string) => guide.steps.findIndex((s) => s.title === title);
const lit = (guide: Guide) => [guide.steps[guide.i].target()].flat().filter((el) => el && rect(el as Element).width > 0) as HTMLElement[];
const shown = (el: Element | null | undefined) => (el instanceof HTMLElement ? el.innerText.replaceAll(/\s+/g, " ").trim() : null);
const demos = (guide: Guide) => guide.steps.flatMap((s, i) => (s.demo ? [i] : []));

test("guide: the tracer's Guide opens the sample graph, every step's control is there, its demo traces the sample, and the tracer is empty again after", { timeout: timeLimit(60_000) }, async () => {
  const w = await tracerWindow("empty");
  w.guide("trace-guide").focus();
  const before = w.now();
  const guide = await w.begin();
  const sample = [w.stand.state.name, w.stand.state.traced, w.q("h1").getAttribute("aria-label")];
  const wrong = await problems(guide.steps);
  await goTo(guide, at(guide, "Trace automatically"));
  const traced = w.stand.state.curves.filter((c) => c.traced).length;
  let played = 0;
  for (const i of demos(guide)) {
    await goTo(guide, i);
    const step = w.now();
    await playsWhole(guide);
    await drawnAgain(1);
    // (the side can scroll to what a demo points at)
    expect({ ...w.now(), scrolled: [] }, guide.steps[i].title).toEqual({ ...step, scrolled: [] });
    played++;
  }
  expect(guide.errors).toEqual([]);
  await guide.end();
  await drawnAgain();
  expect([sample, wrong, traced, played >= 7]).toEqual([["Sample graph", false, "Sample graph"], [], 2, true]);
  expect(w.now()).toEqual(before);
  expect(w.asked().filter((name) => name !== "trace_state" && name !== "trace_picture")).toEqual([
    "trace_keep",
    "trace_sample",
    "trace_sample",
    "trace_put_back",
  ]);
});

test("guide: the card's Play demo shows on a step with a demo and not on one without (the tracer's “How to trace a graph”, “Default values” …); Play all steps and the speed are not on the card", async () => {
  const w = await tracerWindow("traced");
  const guide = await w.begin();
  const without: string[] = [];
  for (const [i, s] of guide.steps.entries()) {
    await goTo(guide, i);
    expect(own("play") !== null, s.title).toBe(Boolean(s.demo));
    expect(card().querySelector("[data-guide='guide-play-all'], [data-guide='guide-speed']")).toBeNull();
    if (!s.demo) without.push(s.title);
  }
  expect(without).toEqual([
    "How to trace a graph",
    "Default values",
    "Align with grid lines and follow them",
    "Read labels / Find axes again",
    "The end",
  ]);
});

for (const size of SIZES) {
  test(`the tracer's Guide at ${size.join(" × ")}: each step's controls are there with no picture, with one just opened, traced, and from a website; its card is inside the window, off what is lit and off what the step names, with five lines of words or fewer`, { timeout: timeLimit(60_000) }, async () => {
    for (const kind of KINDS) {
      const w = await tracerWindow(kind, { size });
      const guide = await w.begin();
      expect(await problems(guide.steps), kind).toEqual([]);
      for (const [i, s] of guide.steps.entries()) {
        await goTo(guide, i);
        await drawnAgain();
        const words = card().querySelector<HTMLElement>(".words")!;
        const here = `${kind}: ${s.title}`;
        expect(Math.round(words.offsetHeight / parseFloat(getComputedStyle(words).lineHeight)), here).toBeLessThanOrEqual(5);
        expect([inside(rect(card()), 7.5), guide.holes.length > 0], here).toEqual([true, true]);
        for (const el of lit(guide)) expect(shared(rect(card()), rect(el)), here).toBe(0);
        const off = [s.avoid?.() ?? []].flat().filter((el): el is HTMLElement => el instanceof HTMLElement && rect(el).width > 0);
        for (const el of off) expect(shared(rect(card()), rect(el)), `${here}, ${el.dataset.guide}`).toBe(0);
      }
      expect(guide.errors).toEqual([]);
      await allBack();
    }
  });

  test(`with Windows' animation effects off at ${size.join(" × ")}, the demos of the tracer's Guide are numbered markers, each on its control and off the card`, { timeout: timeLimit(30_000) }, async () => {
    const w = await tracerWindow("empty", { size });
    const guide = await w.begin({ animations: false });
    for (const i of demos(guide)) {
      await guide.go(i);
      guide.play();
      await drawnAgain();
      const marks = [...document.querySelectorAll<HTMLElement>("[data-marker]")];
      const said = card().querySelectorAll(".lines li").length;
      expect(marks.map((m) => Number(m.dataset.marker)), guide.steps[i].title).toEqual(Array.from({ length: said }, (_, n) => n + 1));
      expect(marks.every((m) => shared(rect(m), rect(card())) === 0) && inside(rect(card()), 7.5), guide.steps[i].title).toBe(true);
    }
    expect(guide.errors).toEqual([]);
  });
}

/** The demo of step i ended at its k-th moment in one way, then the Guide; false: it has fewer moments. */
async function endedAt(w: Awaited<ReturnType<typeof tracerWindow>>, i: number, k: number, how: string): Promise<boolean> {
  let [n, there] = [-Infinity, false];
  const guide = await w.begin({
    onmoment: () => {
      if (n++ !== k) return;
      there = true;
      // (from here at the slowest speed, so that the demo is at this moment when it is ended)
      guide.setSpeed(0);
    },
  });
  await goTo(guide, i);
  atOnce(guide);
  n = 0;
  guide.play();
  await until(() => there || !guide.playing, "the demo's moment, or its end");
  if (there) {
    expect(guide.playing, `moment ${k} of ${guide.steps[i].title}`).toBe(true);
    ENDS[how](guide);
    expect(guide.playing, `${how} at moment ${k} of ${guide.steps[i].title}`).toBe(false);
  }
  await guide.settled;
  guide.setSpeed(2);
  await guide.end();
  await drawnAgain(1);
  expect(guide.errors, `${how} at moment ${k} of ${guide.steps[i].title}`).toEqual([]);
  return there;
}

test("the demos of the tracer's Guide on your picture, ended at each of their moments in every way: the window, the session and the focus are as before, and nothing was asked of Rust", { timeout: timeLimit(240_000) }, async () => {
  const w = await tracerWindow("website", { change: { tab: 1 } });
  w.guide("trace-name:0").focus();
  const [before, asked] = [w.now(), w.asked()];
  const ways = Object.keys(ENDS);
  const steps = traceSteps(w.tracer, false);
  for (const [i, s] of steps.entries()) {
    if (!s.demo) continue;
    for (let k = 0; ; k++) {
      const how = ways[(k + i) % ways.length];
      const there = await endedAt(w, i, k, how);
      const now = w.now();
      // (the window that goes gives no focus)
      if (how.startsWith("the ")) {
        now.focus = before.focus;
        w.guide("trace-name:0").focus();
      }
      expect(now, `${how} at moment ${k} of ${s.title}`).toEqual(before);
      if (!there) break;
    }
  }
  expect(w.asked()).toEqual(asked);
});

test("the demo of “The graph shows” ended at each of its moments in each of the ways, on the sample graph: the tracer is as before", { timeout: timeLimit(240_000) }, async () => {
  const w = await tracerWindow("empty", { change: { tab: 2 } });
  w.guide("trace-guide").focus();
  const before = w.now();
  const i = traceSteps(w.tracer, true).findIndex((s) => s.title === "The graph shows");
  const ways = Object.keys(ENDS);
  let k = 0;
  for (; ; k++) {
    let there = false;
    // (each moment in two of the ways)
    for (const how of [ways[k % ways.length], ways[(k * 3 + 2) % ways.length]]) {
      there = await endedAt(w, i, k, how);
      await until(() => !w.stand.state.picture && !w.tracer.staged);
      await w.follows();
      await drawnAgain(1);
      const now = w.now();
      if (how.startsWith("the ")) {
        now.focus = before.focus;
        w.guide("trace-guide").focus();
      }
      expect(now, `${how} at moment ${k}`).toEqual(before);
    }
    if (!there) break;
  }
  expect(k).toBeGreaterThan(10);
});

test("trace: the tracer's Guide shows a step's tab, and the tab that you had comes back when it closes (with your picture, and on the sample graph)", async () => {
  const on = () => shown(document.querySelector("[role='tab'][data-guide^='trace-tab-'][aria-selected='true']"));
  const tabs = ["1 Axes", "2 Trace", "3 Save"];
  const chapters: Record<string, string> = { "1 · Axes": tabs[0], "2 · Trace": tabs[1], "3 · Save": tabs[2] };
  for (const kind of ["traced", "empty"] as const) {
    // (each tab as yours: a step that shows no tab of its own can't pass because yours is the right one)
    for (const tab of [0, 1, 2] as const) {
      const yours = tabs[tab];
      const w = await tracerWindow(kind, { change: { tab } });
      const guide = await w.begin();
      for (const [i, s] of guide.steps.entries()) {
        await goTo(guide, i);
        expect(on(), `${kind}, with ${yours} as your tab: ${s.title}`).toBe(chapters[s.chapter] ?? yours);
        expect(w.host.querySelectorAll("[data-guide='trace-defaults']")).toHaveLength(1);
      }
      expect(guide.steps.map((s) => s.chapter)).toEqual(expect.arrayContaining(Object.keys(chapters)));
      await guide.end();
      await drawnAgain();
      expect([on(), w.stand.state.tab, w.stand.state.name]).toEqual([yours, tab, kind === "empty" ? "No image" : "Sample IEM"]);
      await allBack();
    }
  }
});

test("guide: the tracer's Guide ended on a step of another tab gives the focus back to the box of 1 Axes that had it (it went to Open image…)", async () => {
  const w = await tracerWindow("traced", { change: { tab: 0 } });
  const box = w.guide("trace-d1");
  box.focus();
  const guide = await w.begin();
  await goTo(guide, at(guide, "Correct the curve"));
  expect(rect(box).width).toBe(0);
  key("Escape");
  await drawnAgain(1);
  expect([w.tracer.tab, document.activeElement === box, guide.open]).toEqual([0, true, false]);
});

test("words that you typed in a box stay in it through the Guide, also ones that aren't used, and nothing is sent", async () => {
  const w = await tracerWindow("traced", { change: { tab: 0 } });
  const box = w.guide("trace-d1");
  await userEvent.fill(box, "9x");
  const asked = w.asked().length;
  const guide = await w.begin();
  await goTo(guide, at(guide, "The graph shows"));
  await guide.end();
  await drawnAgain(1);
  // (the box is left as the Guide takes the focus, as by a click)
  expect([w.guide("trace-d1") === box, w.asked().slice(asked).filter((n) => n !== "trace_set")]).toEqual([true, []]);
});

test("guide: when the Guide ends, the focus goes back to the control that had it (Calculate, after the demo of Calculate; the tracer's Guide button), else to a control in sight (it stayed on the hidden Guide)", async () => {
  const w = await tracerWindow("empty");
  const button = w.guide("trace-guide");
  await userEvent.click(button);
  await until(() => card());
  const sample = w.stand.state.name;
  key("Escape");
  await until(() => !w.stand.state.picture && document.activeElement === button);
  await drawnAgain();
  expect([sample, document.activeElement === button, w.stand.state.name]).toEqual(["Sample graph", true, "No image"]);
});

test("tracer's Guide: the steps of 3 · Save are “The graph shows” (it has the 4 types and Target of the graph), “Save” (the add button and Save .txt…) and “The end”; each control of each step is there", async () => {
  const w = await tracerWindow("traced");
  const guide = await w.begin();
  const titles = guide.steps.map((s) => s.title);
  expect(await problems(guide.steps)).toEqual([]);
  await goTo(guide, at(guide, "The graph shows"));
  const [words, on] = [shown(card().querySelector(".words"))!, lit(guide).map((el) => el.dataset.guide)];
  await goTo(guide, at(guide, "Save"));
  expect(titles.slice(-3)).toEqual(["The graph shows", "Save", "The end"]);
  expect(titles).not.toContain("Compensated graphs");
  expect(on).toEqual([undefined, "trace-shows"]);
  for (const part of ["“A measurement”", "“A target line”", "a type “as the difference from a target”", "Target of the graph"]) {
    expect(words).toContain(part);
  }
  expect(lit(guide).map(shown)).toEqual(["Add as measurement", "Save .txt"]);
  expect(shown(card().querySelector(".words"))).toContain("The add button has the name of the selected type");
});

/** What 3 Save shows, looked at each time the demo of "The graph shows" begins to wait or to move. */
async function watchShows(shows: "measurement" | "difference" | "target") {
  const type = { shows, from_target: shows === "difference", add: shows === "target" ? "Add as target" : "Add as measurement" };
  const w = await tracerWindow("traced", { change: { tab: 2 } });
  w.stand.change({ save: { ...w.stand.state.save, ...type } });
  w.tracer.refresh();
  await w.follows();
  await drawnAgain(1);
  const looks = () => ({
    shows: shown(w.q("[data-guide='trace-shows'] .t.shown")),
    target: Boolean(w.guide("trace-comp")),
    add: shown(w.guide("trace-add")),
    gray: shown(w.guide("trace-what")),
  });
  const [before, during, told] = [looks(), [] as ReturnType<typeof looks>[], new Set<string>()];
  const guide = await w.begin({
    onmoment: () => {
      if (!guide?.playing) return;
      during.push(looks());
      told.add(guide.said);
    },
  });
  await goTo(guide, at(guide, "The graph shows"));
  await playsWhole(guide);
  await drawnAgain(1);
  expect(guide.errors).toEqual([]);
  return { w, guide, before, during, told, after: looks() };
}

test("tracer's Guide: the demo of “The graph shows” shows a difference from a target with Target of the graph under the list, and after it the list, the add button and the gray line are as before (no work of the user)", async () => {
  const { w, before, during, after } = await watchShows("measurement");
  expect(during).toContainEqual({ shows: "A measurement as the difference from a target", target: true, add: "Add as measurement", gray: "" });
  expect([before.shows, before.target]).toEqual(["A measurement", false]);
  expect(after).toEqual(before);
  expect(w.asked()).not.toContain("trace_set");
});

test("tracer's Guide: the demo of “The graph shows” tells “The 4 types of graph” at the open list, and then what Target of the graph is", async () => {
  const { told } = await watchShows("measurement");
  expect([...told]).toEqual(["Click The graph shows", "The 4 types of graph", "The target that the app adds to the curve"]);
});

test("the demo of “The graph shows” with a difference from a target chosen already shows a target line, whose add button has the name of the type", async () => {
  const { during, told, before, after } = await watchShows("difference");
  expect(during).toContainEqual({ shows: "A target line", target: false, add: "Add as target", gray: "" });
  expect([...told].at(-1)).toBe("The add button has the name of the type");
  expect(after).toEqual(before);
});

test("the demo of “Save” says what the add button does for the type of graph that is chosen", async () => {
  for (const [shows, words] of [
    ["measurement", "It adds the curves to the app and uses them"],
    ["target", "It adds the selected curve to the app as a target"],
  ] as const) {
    const { guide } = await watchShows(shows);
    await goTo(guide, at(guide, "Save"));
    expect([...card().querySelectorAll(".lines li")].map(shown)).toEqual([`1. ${words}`, "2. How the app saves the curve", "3. A .txt file for other apps"]);
    await allBack();
  }
});

test("website flow: the Guide's step Save keeps its card off Add the target line as target… and 3 Save's note", async () => {
  for (const size of SIZES) {
    const w = await tracerWindow("website", { size });
    const over: string[] = [];
    let looks = 0;
    const guide = await w.begin({
      onmoment: () => {
        if (!guide?.playing) return;
        looks++;
        for (const name of ["trace-target-line", "trace-note"]) {
          if (shared(rect(card()), rect(w.q(`[data-guide='${name}']`))) > 0) over.push(`${name} at ${size}`);
        }
      },
    });
    await goTo(guide, at(guide, "Save"));
    await playsWhole(guide);
    expect([over, looks > 5, rect(w.guide("trace-note")).width > 0]).toEqual([[], true, true]);
    await allBack();
  }
});

test("a picture of yours that opens while the Guide shows stays, with nothing traced on it, and the Guide goes on", async () => {
  const w = await tracerWindow("empty");
  const guide = await w.begin();
  const { rev: _, ...sample } = w.stand.state;
  w.stand.change({ ...sample, name: "Mine", picture: 99 });
  w.tracer.refresh();
  await until(() => w.tracer.state?.name === "Mine");
  await goTo(guide, at(guide, "Trace automatically"));
  expect([guide.open, guide.face?.title, w.stand.state.traced]).toEqual([true, "Trace automatically", false]);
  await guide.end();
  await drawnAgain(1);
  expect([w.stand.state.name, w.stand.state.traced, w.q("h1").getAttribute("aria-label")]).toEqual(["Mine", false, "Mine"]);
});

test("3 · Save opened from the list, before any step of 2 · Trace: the sample graph's curves are traced, so its buttons can be explained", async () => {
  const w = await tracerWindow("empty");
  const guide = await w.begin();
  await goTo(guide, at(guide, "Save"));
  expect([w.stand.state.traced, shown(w.guide("trace-add")), w.guide("trace-add")?.matches(":disabled")]).toEqual([true, "Add as measurement", false]);
});

test("the window goes while the Guide shows the sample graph: Rust is asked to put the tracer back before anything is waited for", async () => {
  const w = await tracerWindow("empty");
  const guide = await w.begin();
  await goTo(guide, at(guide, "Save"));
  window.dispatchEvent(new Event("pagehide"));
  expect([guide.open, w.asked().at(-1)]).toEqual([false, "trace_put_back"]);
});

test("the Guide's first step fails: the sample graph closes, the tracer is as before, and its window says that the Guide couldn't open", async () => {
  const w = await tracerWindow("empty", { change: { tab: 1 } });
  const before = w.now();
  // (the first step's control can't be found: its own function fails)
  const find = Document.prototype.querySelector;
  Document.prototype.querySelector = function (this: Document, selector: string) {
    if (selector.includes("trace-picture")) throw new Error("A step's own error");
    return find.call(this, selector);
  } as typeof find;
  let guide: Guide;
  try {
    guide = await w.begin();
    await until(() => !guide.open && !w.tracer.staged);
  } finally {
    Document.prototype.querySelector = find;
  }
  await drawnAgain();
  expect(bubbleWords("say")).toBe("Couldn't open the Guide. Check C:\\Users\\you\\app.log for details.");
  expect(w.asked()).toContain("trace_put_back");
  expect({ ...w.now(), focus: null }).toEqual({ ...before, focus: null });
});

test("the tracer's Guide in a contrast theme: what is lit has its frame, and the card is off it", async () => {
  await commands.forcedColors(true);
  const w = await tracerWindow("traced");
  const guide = await w.begin();
  await goTo(guide, at(guide, "Trace manually"));
  expect(lit(guide).map(shown)).toEqual(["Click curve", "Draw", "Erase", "Move"]);
  for (const el of lit(guide)) expect(shared(rect(card()), rect(el))).toBe(0);
});
