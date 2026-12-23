// The Guide's demos as Edge draws them: each kind of action, what a demo shows over the page, and all put back however
// and whenever it ends. On Make an EQ's page and the tracer's window. Ported from tests\eq_screen\test_guide.py (names
// kept).

import { emit } from "@tauri-apps/api/event";
import { flushSync } from "svelte";
import { afterEach, expect, onTestFinished, test, vi } from "vitest";
import { commands, page } from "vitest/browser";
import { Clock } from "../../../src/lib/guide/clock";
import { named, type Action, type Demo, type Step } from "../../../src/lib/guide";
import { atOnce, drawnAgain, eqPage, inside, putBack, rect, shared, tracerPage, until, type EqPage } from "../../guide/laid";
import { eqSteps, everyAction, MENU, TARGETS } from "../../guide/steps";
import { counted } from "../../guide/props.svelte";
import Rows from "../../guide/Rows.svelte";
import { computed, pixelsOf } from "../drawn";
import { timeLimit } from "../../kit/time";

afterEach(putBack);

/** A Guide of one step with these actions. */
const only = (demo: readonly Action[], more: Partial<Step> = {}): Step[] => [
  { chapter: "1 · Select", title: "Select a target", text: "The target", target: () => named("target-list"), demo, ...more },
];
/** A demo that shows something and waits there until the test has looked. */
async function showing(w: EqPage, run: (demo: Demo) => unknown, more: Partial<Step> = {}) {
  let shown!: () => void;
  const there = new Promise<void>((r) => (shown = r));
  const g = await w.start(
    { still: true },
    only([{ say: "Look", run: async (demo) => (await run(demo), shown(), demo.wait(60_000)) }], more),
  );
  g.guide.play();
  await there;
  await drawnAgain();
  return g;
}

const ENDS = {
  Esc: (g) => g.key("Escape"),
  "✕": (g) => g.own("close").click(),
  Next: (g) => g.key("ArrowRight"),
  Back: (g) => g.key("ArrowLeft"),
  "Stop demo": (g) => g.own("stop").click(),
  "another step chosen quickly": (g) => (void g.guide.go(0), void g.guide.go(4), void g.guide.go(3)),
  "played again": (g) => g.guide.play(),
  "the window hides": () => void emit("window-hiding", null),
  "the page goes": () => void window.dispatchEvent(new Event("pagehide")),
  "an action throws": null,
} satisfies Record<string, ((g: Awaited<ReturnType<EqPage["start"]>>) => void) | null>;
type End = keyof typeof ENDS;

/** The demo of a step ended at its k-th moment in one way, then the Guide; false: it has fewer moments. */
async function endedAt(w: Pick<EqPage, "start">, step: number, k: number, how: End): Promise<boolean> {
  let n = 0;
  let there = false;
  const g = await w.start({
    at: step,
    still: true,
    onmoment: () => {
      if (n++ !== k) return;
      there = true;
      if (how === "an action throws") throw new Error("A demo's own error");
    },
  });
  atOnce(g.guide);
  n = 0;
  g.guide.play();
  await until(() => there || !g.guide.playing, "the demo's moment, or its end");
  if (there) {
    ENDS[how]?.(g);
    if (how === "the window hides" || how === "the page goes" || how === "Esc" || how === "✕") {
      expect(g.guide.open, how).toBe(false);
    }
  }
  await g.guide.settled;
  g.guide.setSpeed(2);
  await g.guide.end();
  await drawnAgain(1);
  if (there && how === "an action throws") {
    expect(g.guide.errors).toEqual([expect.stringMatching(/Error: A demo's own error$/)]);
  } else expect(g.guide.errors, `${how} at moment ${k}`).toEqual([]);
  return there;
}

test(
  "a demo ended at each of its moments, in every way: the page, its state, the settings and what Rust was asked are as before",
  { timeout: timeLimit(240_000) },
  async () => {
    const w = await eqPage();
    const before = w.now();
    const ways = Object.keys(ENDS) as End[];
    let k = 0;
    for (; ; k++) {
      // (each moment in two of the ways, every way at a tenth of the moments and more)
      const [a, b] = [ways[k % ways.length], ways[(k * 3 + 5) % ways.length]];
      const there = await endedAt(w, 1, k, a);
      expect(w.now(), `${a} at moment ${k}`).toEqual(before);
      if (!there) break;
      await endedAt(w, 1, k, b);
      expect(w.now(), `${b} at moment ${k}`).toEqual(before);
    }
    expect(k).toBeGreaterThan(50);
  },
);

test("the first moment of each action, ended in every way, puts all back", { timeout: timeLimit(240_000) }, async () => {
  const w = await eqPage();
  const before = w.now();
  // (the moments at which a line of the card begins)
  const firsts: number[] = [];
  let [n, line] = [0, -1];
  const g = await w.start({ at: 1, still: true, onmoment: () => (n++, g?.guide.line !== line && firsts.push(n - 1), (line = g?.guide.line ?? -1)) });
  atOnce(g.guide);
  [n, line, firsts.length] = [0, -1, 0];
  g.guide.play();
  await until(() => !g.guide.playing);
  await g.guide.end();
  expect(firsts).toHaveLength(everyAction(w.eq).filter((a) => a.say).length);
  for (const k of firsts) {
    for (const how of Object.keys(ENDS) as End[]) {
      expect(await endedAt(w, 1, k + 1, how)).toBe(true);
      expect(w.now(), `${how} at moment ${k + 1}`).toEqual(before);
    }
  }
});

test("the tracer's demos ended at each of their moments leave its window and what Rust was asked as before", { timeout: timeLimit(60_000) }, async () => {
  const w = await tracerPage();
  const before = w.now();
  const ways = Object.keys(ENDS) as End[];
  for (const step of [1, 2]) {
    for (let k = 0; ; k++) {
      const how = ways[(k + step) % ways.length];
      if (!(await endedAt(w, step, k, how))) break;
      expect(w.now(), `${how} at moment ${k} of step ${step + 1}`).toEqual(before);
    }
  }
});

test("a demo that plays to its end leaves its step as it was, and all is put back at the Guide's end", async () => {
  const w = await eqPage();
  const before = w.now();
  const seen = new Set<string>();
  const look = () => {
    if (w.eq.staged) seen.add("a view");
    if (w.eq.marker !== null) seen.add("a drag");
    for (const kind of ["list", "menu", "window", "note", "key"]) if (g.shown(kind)) seen.add(kind);
    if (document.querySelector("[data-demo-curve]")) seen.add("a curve");
    if (w.guide("target-list")!.innerText.trim() === "Flat") seen.add("words");
  };
  const g = await w.start({ at: 1, still: true, onmoment: () => g && look() });
  const [step, lit] = [w.now(), g.guide.holes];
  atOnce(g.guide);
  g.guide.play();
  await until(() => !g.guide.playing);
  expect([...seen].toSorted()).toEqual("a curve,a drag,a view,key,list,menu,note,window,words".split(","));
  expect(g.guide.errors).toEqual([]);
  expect(w.now()).toEqual(step);
  expect(g.guide.holes).toEqual(lit);
  await g.guide.end();
  await drawnAgain(1);
  expect(w.now()).toEqual(before);
});

test("the window hides while an undo still waits: the rest is put back at once, each once", async () => {
  const w = await eqPage();
  const undone: string[] = [];
  let answer!: () => void;
  const g = await w.start(
    { still: true, onend: () => void undone.push("the end") },
    only([
      {
        say: "Look",
        run: async (demo) => {
          demo.undo(() => void undone.push("the first"));
          demo.undo(() => (undone.push("Rust is asked"), new Promise<void>((r) => (answer = r))));
          await demo.wait(60_000);
        },
      },
    ]),
  );
  g.guide.play();
  await drawnAgain(1);
  g.key("Escape");
  expect(undone).toEqual(["Rust is asked"]);
  expect(g.guide.open).toBe(false);
  void emit("window-hiding", null);
  g.guide.end(true);
  expect(undone).toEqual(["Rust is asked", "the first", "the end"]);
  answer();
  await drawnAgain(1);
  expect(undone).toEqual(["Rust is asked", "the first", "the end"]);
});

const at = (el: Element, x = 0.5, y = 0.5) => ({ x: rect(el).left + rect(el).width * x, y: rect(el).top + rect(el).height * y });
/** A control's place with px of room round it: 3 for the ring, 6 for what is lit. */
const around = (el: Element, by: number) => {
  const { left, top, right, bottom } = rect(el);
  return { left: left - by, top: top - by, right: right + by, bottom: bottom + by };
};

/** A demo played whole: what `look` sees as each of its moves and waits begins, and how long its waits are (ms at the
 * usual speed). */
async function moments<T>(w: EqPage, demo: Action[], look: (g: Awaited<ReturnType<EqPage["start"]>>) => T) {
  const waits = vi.spyOn(Clock.prototype, "wait");
  onTestFinished(() => waits.mockRestore());
  const seen: T[] = [];
  const g = await w.start({ still: true, onmoment: () => g && (flushSync(), seen.push(look(g))) }, only(demo));
  atOnce(g.guide);
  g.guide.play();
  await until(() => !g.guide.playing);
  expect(g.guide.errors).toEqual([]);
  return { g, seen, waits: waits.mock.calls.map(([ms]) => ms) };
}

test("“at”: the pointer goes to its point of the control, which has its ring while the pointer is on it, and stays 0.9 s unless set", async () => {
  const w = await eqPage();
  const [first, second] = [w.guide("measurement-list")!, w.guide("graph")!];
  const demo: Action[] = [{ at: () => first, x: 0.25, y: 0.75, say: "Look" }, { at: () => second, hold: 300 }];
  const { seen, waits } = await moments(w, demo, ({ guide }) => ({ ring: guide.ringed, at: guide.pointer }));
  // (a move and a stay for each, then the wait at a demo's end; the pointer comes from the card)
  expect(seen.slice(1)).toEqual([
    { ring: around(first, 3), at: at(first, 0.25, 0.75) },
    { ring: null, at: at(first, 0.25, 0.75) },
    { ring: around(second, 3), at: at(second) },
    { ring: null, at: at(second) },
  ]);
  expect([seen[0].ring, waits]).toEqual([null, [900, 300, 400]]);
});

test("the ring round a control that a demo points at is dashed, in the accent, with the page as it is inside it and dimmed outside", async () => {
  const w = await eqPage();
  const control = w.guide("measurement-list")!;
  const { right, top, height } = rect(control);
  // (inside the control's right edge and outside the ring there: the card's shadow is at its left)
  const points = [right - 5, right + 9].map((x) => [x, top + height / 2].map(Math.round));
  const colours = async (of: string) => {
    const pixel = await pixelsOf(await commands.picture(of));
    return points.map(([x, y]) => pixel(x, y));
  };
  const before = await colours("body > div");
  const g = await w.start({ still: true }, only([{ say: "Look", run: (demo) => demo.at(() => control, { hold: 60_000 }) }]));
  atOnce(g.guide);
  g.guide.play();
  await until(() => g.guide.ringed);
  g.guide.pause();
  await drawnAgain();
  const s = getComputedStyle(g.q(".ring")!);
  expect([s.borderTopStyle, s.borderTopWidth, s.borderTopColor]).toEqual(["dashed", "2px", computed("var(--accent)", "color")]);
  const [inside, outside] = await colours(".guide");
  expect(inside).toEqual(before[0]);
  // (0.55 of black over it)
  expect(outside.g).toBeCloseTo(before[1].g * 0.45, 1);
});

test("“spot” moves the light to its controls, the control that the pointer goes to is lit too, and “wait” only waits", async () => {
  const w = await eqPage();
  const [target, measurement, graph] = ["target-list", "measurement-list", "graph-view"].map((name) => w.guide(name)!);
  const lit = (...controls: HTMLElement[]) => controls.map((el) => around(el, 6));
  const demo: Action[] = [
    { spot: () => measurement, say: "The measurement" },
    { wait: 700 },
    { at: () => graph, say: "The graph" },
    { spot: () => [target, graph], say: "Both" },
  ];
  const { g, seen, waits } = await moments(w, demo, ({ guide }) => [guide.holes, guide.pointer && guide.arrived]);
  expect(seen).toEqual([
    [lit(measurement), false],
    [lit(measurement), false],
    [lit(measurement, graph), false],
    [lit(measurement, graph), true],
    [lit(target, graph), true],
    [lit(target, graph), true],
  ]);
  expect(waits).toEqual([150, 700, 900, 150, 400]);
  expect(g.guide.holes).toEqual(lit(target));
});

test("after a demo that went down its page, the step's own controls are lit again, the first of them scrolled into sight, and the card is off them", async () => {
  const w = await eqPage(1200, 500);
  const target = w.guide("target-list")!;
  let part = target.parentElement!;
  while (!/auto|scroll/.test(getComputedStyle(part).overflowY)) part = part.parentElement!;
  const far = document.createElement("div");
  far.style.cssText = "height: 30px; margin: 900px 0 20px";
  part.append(far);
  const g = await w.start({ still: true }, only([{ at: () => far, say: "Look" }]));
  const [before, seen] = [g.guide.holes, () => shared(rect(target), rect(part))];
  const whole = seen();
  atOnce(g.guide);
  g.guide.play();
  await until(() => g.guide.ringed);
  expect(seen()).toBe(0);
  await until(() => !g.guide.playing);
  await drawnAgain();
  expect(seen()).toBe(whole);
  expect(g.guide.holes).toEqual([around(target, 6)]);
  expect(before).toHaveLength(1);
  expect(shared(rect(g.card()), g.guide.holes[0])).toBe(0);
});

test("guide: a message a demo shows is as tall as its words, a key it shows sits beside the pointer's “demo” tag, and both go when the demo stops", async () => {
  const w = await eqPage();
  const words = "Calculated in 3.4 s: 5 filters\nPre-amp −6.0 dB";
  const g = await showing(w, async (demo) => {
    void demo.note(words, () => named("graph"), { hold: 60_000 }).catch(() => {});
    void demo.key("Enter", 60_000).catch(() => {});
  });
  const [note, key, tag] = [g.shown("note")!, g.shown("key")!, g.q(".tag")!];
  expect(note.scrollHeight).toBeLessThanOrEqual(note.clientHeight);
  expect(note.innerText).toBe(words);
  expect(rect(note).height).toBeGreaterThan(2 * 18);
  expect(rect(key).left).toBeGreaterThanOrEqual(rect(tag).right + 4);
  expect(shared(rect(key), rect(tag))).toBe(0);
  g.guide.stopDemo();
  await drawnAgain();
  expect([g.shown("note"), g.shown("key"), g.q("[data-pointer]")]).toEqual([null, null, null]);
});

test("guide: a demo's window whose parts come to need more room after it opens gets a taller frame, kept inside the Guide (its parts were squeezed into the frame it opened with), and one that comes to need more than the Guide has scrolls inside its frame", async () => {
  const w = await eqPage();
  const props = counted(3);
  const g = await showing(w, (demo) => demo.window(Rows, props, { title: "Find a target", width: 560 }));
  const frame = g.shown("window")!;
  const part = frame.querySelector<HTMLElement>(".part")!;
  const seen = () => ({ high: Math.round(rect(frame).height), scrolls: part.scrollHeight > part.clientHeight + 1 });
  const first = seen();
  props.count = 7;
  await drawnAgain(4);
  const grown = seen();
  expect(inside(rect(frame), 8)).toBe(true);
  props.count = 60;
  await drawnAgain(4);
  const most = seen();
  expect([first.scrolls, grown.scrolls, most.scrolls]).toEqual([false, false, true]);
  expect(grown.high).toBe(first.high + 4 * 44);
  expect(most.high).toBe(innerHeight - 16);
  expect(inside(rect(frame), 8)).toBe(true);
  expect(shared(rect(frame), rect(g.card()))).toBe(0);
});

test("a window that a demo shows takes no click, no key and no focus", async () => {
  const w = await eqPage();
  let used = 0;
  const g = await showing(w, (demo) => demo.window(Rows, { count: 3, onuse: () => used++ }, { title: "Find", width: 560 }));
  const use = g.q("[data-guide='rows-use:1']")!;
  const { left, top, width, height } = rect(use);
  const hit = document.elementFromPoint(left + width / 2, top + height / 2);
  expect(use.contains(hit)).toBe(false);
  use.focus();
  expect(document.activeElement).toBe(g.guide.root);
  expect(used).toBe(0);
});

test("the wheel over a list in a window that a demo shows scrolls that list, not the page, and the demo waits; Continue puts the list back", async () => {
  const w = await eqPage();
  const g = await showing(w, (demo) => demo.window(Rows, { count: 24 }, { title: "Find", width: 720, height: 360 }));
  const list = g.q("[data-guide='rows']")!;
  const { left, top, width, height } = rect(list);
  const page = () => [...w.host.querySelectorAll("*")].map((el) => el.scrollTop);
  const before = page();
  const turn = { deltaY: 120, clientX: left + width / 2, clientY: top + height / 2, bubbles: true, cancelable: true };
  g.guide.root!.dispatchEvent(new WheelEvent("wheel", turn));
  expect([list.scrollTop, g.guide.paused, g.guide.away, page()]).toEqual([120, true, true, before]);
  g.guide.pause();
  expect([list.scrollTop, g.guide.paused]).toEqual([0, false]);
});

test("guide: a drop-down's list a demo shows looks as the real one: the row in use filled with the accent's bar beside it, the mark following the pointer, the rows as tall and their words where the real list has them, just under its box; a long list with its search box above its rows, as the real one's", async () => {
  const w = await eqPage();
  const box = w.guide("target-list")!;
  const look = (list: Element) => {
    const rows = [...list.querySelectorAll<HTMLElement>(".mi")];
    return rows.map((row) => {
      const [r, words] = [rect(row), document.createRange()];
      words.selectNodeContents(row.querySelector(".grow")!);
      const at = words.getBoundingClientRect();
      const s = getComputedStyle(row);
      const tick = row.querySelector(".tick");
      return {
        text: row.innerText.trim(),
        high: r.height,
        from: Math.round(r.top - rect(box).bottom),
        words: Math.round(at.left - rect(box).left),
        colour: s.color,
        fill: s.backgroundColor,
        tick: tick && Math.round(rect(tick).right - rect(box).left),
      };
    });
  };
  box.click();
  await drawnAgain();
  const real = look(document.querySelector(".select-list")!);
  const rows = real.map((r) => r.text);
  box.click();
  await drawnAgain();
  const g = await showing(w, async (demo) => demo.list(() => named("target-list"), rows, { chosen: rows.indexOf("Harman 2018") }));
  const list = g.shown("list")!;
  expect(look(list)).toEqual(real);
  expect(real).toHaveLength(TARGETS.length);
  expect(Math.round(rect(list).top - rect(box).bottom)).toBe(2);
  expect(Math.round(rect(list).width)).toBe(Math.round(rect(box).width));
  await g.guide.end();
  const long = await showing(w, (demo) =>
    demo.list(() => named("target-list"), Array.from({ length: 16 }, (_, i) => `Target ${i}`), { search: "tar" }),
  );
  const search = long.q("[data-shown='list'] .search")!;
  expect(search.innerText.trim()).toBe("tar");
  expect(rect(search).bottom).toBeLessThanOrEqual(rect(long.q("[data-shown='list'] .mi")!).top);
});

test("guide: a menu a demo shows looks as a real one: the row pointed at filled without a bar, the rows as tall and their words where the real menu has them, its corners square, a submenu's chevron where the real one's is", async () => {
  const w = await eqPage();
  const g = await showing(w, async (demo) => demo.row(demo.menu(() => named("target-add"), MENU), 1));
  const menu = g.shown("menu")!;
  const rows = [...menu.querySelectorAll<HTMLElement>(".mi")];
  expect(rows.map((r) => r.innerText.trim().replace(/\s+/g, " "))).toEqual([
    "Headset (EarPods) active",
    "Speakers (Realtek(R) Audio) connected",
    "Other devices",
    "Update a profile",
  ]);
  expect(rows.map((r) => r.classList.contains("active"))).toEqual([false, true, false, false]);
  expect(rows[1].matches(".mi") && getComputedStyle(rows[1]).backgroundColor).not.toBe(getComputedStyle(rows[2]).backgroundColor);
  // (the words at a row's end and its tick, as Menu.svelte's, don't touch)
  const [end, tick] = [document.createRange(), rows[0].querySelector(".tick")!];
  end.selectNodeContents(rows[0].querySelector(".end")!.firstChild!);
  expect(rows[0].querySelector(".end")!.textContent!.trim()).toBe("active");
  expect(rect(tick).left - end.getBoundingClientRect().right).toBeCloseTo(6, 0);
  const chevrons = rows.map((r) => r.querySelector(".end svg:not(.tick)")).map((c) => c && Math.round(rect(c).right));
  expect(chevrons[2]).toBe(chevrons[3]);
  expect(rows[3].classList.contains("disabled")).toBe(true);
  // (the pointer is on the row that is filled)
  const { x, y } = g.guide.pointer!;
  expect(rows[1].matches(".active") && x > rect(rows[1]).left && y > rect(rows[1]).top && y < rect(rows[1]).bottom).toBe(true);
  expect(shared(rect(menu), rect(g.card()))).toBe(0);
});

test("guide: a window that a demo shows under a control starts its gap and one pixel under the control's last row of pixels, and the card is placed at once", async () => {
  const w = await eqPage();
  const g = await showing(w, (demo) => demo.menu(() => named("target-add"), MENU));
  expect(Math.round(rect(g.shown("menu")!).top - rect(w.guide("target-add")!).bottom)).toBe(2);
  expect(shared(rect(g.card()), rect(g.shown("menu")!))).toBe(0);
});

test("guide: a demo's words are in the card, in the line of the action that plays now (the words of a moment, as a drag's value, in place of the action's own); no box follows the pointer", async () => {
  const w = await eqPage();
  const g = await showing(w, (demo) => demo.say("1.5 dB"));
  const lines = () => g.all(".lines li").map((li) => li.innerText);
  expect(lines()).toEqual(["1. 1.5 dB"]);
  expect(g.q(".beside")!.innerText.trim()).toBe("demo");
  g.guide.stopDemo();
  await drawnAgain(1);
  expect(lines()).toEqual(["1. Look"]);
});

test("text typed over a field shows in the field's own font and place; the field keeps its value", async () => {
  const w = await eqPage();
  const field = w.guide("measurement-list")!;
  const words = field.innerText;
  const g = await showing(w, (demo) => demo.type(() => named("measurement-list"), "hd 600", { keep: true, hold: 1 }));
  const typed = g.q(".field")!;
  expect(typed.innerText).toBe("hd 600");
  expect(getComputedStyle(typed).fontSize).toBe(getComputedStyle(field).fontSize);
  for (const side of ["left", "top", "width", "height"] as const) {
    expect(Math.abs(rect(typed)[side] - rect(field)[side]), side).toBeLessThanOrEqual(1);
  }
  expect(field.innerText).toBe(words);
});

test("a control's words, tick and value staged by a demo show, tell the page nothing, and go back", async () => {
  const w = await eqPage();
  const tick = w.guide("rig-convert")?.querySelector("input") ?? w.host.querySelector<HTMLInputElement>("input[type='checkbox']")!;
  const was = tick.checked;
  const before = w.now();
  let heard = 0;
  tick.addEventListener("change", () => heard++);
  const g = await showing(w, (demo) => {
    demo.stageTicked(tick, !was);
    demo.stageWords(() => named("target-list"), "Flat");
  });
  expect([tick.checked, w.words("target-list")!.includes("Flat")]).toEqual([!was, true]);
  await g.guide.end();
  await drawnAgain(1);
  expect(heard).toBe(0);
  expect(w.now()).toEqual(before);
});

test("a value that the app changed while a demo showed another one stays the app's", async () => {
  const w = await eqPage();
  const g = await showing(w, (demo) => demo.stage(() => w.eq.marker, (v) => (w.eq.marker = v), 1000));
  w.eq.marker = 440;
  await g.guide.end();
  expect(w.eq.marker).toBe(440);
});

test("a demo's curve is drawn on the graph's scale and follows its view, with its name in the names' line", async () => {
  const w = await eqPage();
  const target = w.eq.curves!.target as number[];
  const g = await showing(w, (demo) => {
    demo.curve(w.graph(), { vals: target, name: "Harman 2018 (demo)", colour: "var(--g-c3)" });
  });
  const mine = () => document.querySelector("path[data-demo-curve]")!.getAttribute("d");
  expect(mine()).toBe(w.path("target"));
  expect(document.querySelector("[data-guide='curve-names']")!.textContent).toContain("Harman 2018 (demo)");
  const abs = mine();
  flushSync(() => (w.eq.staged = { view: "rel" }));
  await until(() => mine() !== abs);
  w.eq.staged = null;
  await g.guide.end();
  expect(document.querySelector("[data-demo-curve]")).toBeNull();
});

test("review: a resized window keeps the Guide's graph picture inside it, laid out again", async () => {
  const w = await eqPage(680, 420);
  const g = await showing(w, (demo) => demo.keepGraph(w.graph(), () => named("target-add")));
  const kept = g.shown("picture")!;
  expect(kept.querySelector("svg path")).not.toBeNull();
  // (a copy has none of the names that the Guide finds controls by)
  expect(kept.querySelector("[data-guide]")).toBeNull();
  expect([inside(rect(kept)), shared(rect(kept), rect(g.card()))]).toEqual([true, 0]);
  const wide = rect(kept).width;
  await page.viewport(720, 480);
  await drawnAgain();
  expect(rect(kept).width).not.toBe(wide);
  expect([inside(rect(kept)), inside(rect(g.card()), 8), shared(rect(kept), rect(g.card()))]).toEqual([true, true, 0]);
  const copy = rect(kept.firstElementChild!);
  expect(copy.width).toBeLessThanOrEqual(rect(kept).width);
  expect(copy.height).toBeLessThanOrEqual(rect(kept).height);
});

test("a kept graph draws the page's graph again as it changes", async () => {
  const w = await eqPage(680, 420);
  const g = await showing(w, (demo) => demo.keepGraph(w.graph(), () => named("target-add")));
  const line = () => g.shown("picture")!.querySelector("[data-curve='target']")!.getAttribute("d");
  const was = line();
  w.eq.staged = { view: "rel" };
  await until(() => line() !== was);
  expect(line()).toBe(w.path("target"));
  w.eq.staged = null;
});

test("a control that isn't there is waited over, and the demo goes on", async () => {
  const w = await eqPage();
  const gone = () => named("not-here");
  let reached = false;
  const g = await w.start(
    { still: true },
    only([
      { at: gone, say: "a" },
      { click: gone, say: "b" },
      { type: gone, text: "x", say: "c" },
      { drag: gone, from: [0, 0], to: [1, 1], say: "d" },
      { spot: gone, say: "e" },
      { run: () => void (reached = true) },
    ]),
  );
  atOnce(g.guide);
  g.guide.play();
  await until(() => !g.guide.playing);
  expect([reached, g.guide.errors]).toEqual([true, []]);
});

test("a demo that fails is logged, put back, and the next step's plays", async () => {
  const w = await eqPage();
  const steps = [
    ...only([
      {
        say: "Look",
        run: (demo) => {
          demo.stage(() => w.eq.marker, (v) => (w.eq.marker = v), 1000);
          throw new Error("A fault in a demo");
        },
      },
    ]),
    eqSteps(w.eq)[0],
  ];
  const g = await w.start({ still: true }, steps);
  g.guide.play();
  await until(() => !g.guide.playing);
  expect(g.guide.errors).toEqual(["Select a target: Error: A fault in a demo"]);
  expect(w.eq.marker).toBeNull();
  await g.guide.go(1);
  g.guide.play();
  await until(() => g.guide.line === 0 && g.guide.ringed);
  expect(g.title()).toBe("How to make an EQ");
});
