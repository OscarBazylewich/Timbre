// The demos of Make an EQ's Guide over the whole page: each plays to its end in every state of the page and shows what
// its words say; however and whenever one ends, the page, the settings and what Rust was asked to do are as before.
// Ported from tests\eq_screen\test_guide.py, test_guide_eq_demos.py and test_guide_manual_step.py (names kept).

import { flushSync } from "svelte";
import { afterEach, expect, onTestFinished, test, vi } from "vitest";
import { call } from "../../../src/lib/api";
import type { Guide } from "../../../src/lib/guide";
import { Player } from "../../../src/lib/guide/demo";
import { one } from "../../../src/lib/guide/staging";
import { linesOf } from "../../../src/lib/guide/steps/eq/words";
import type { Finder } from "../../../src/screens/find/find.svelte";
import { listenOf } from "../../../src/screens/eq/listen/listen.svelte";
import { runsOf } from "../../../src/screens/eq/method/runs.svelte";
import { methodOf } from "../../../src/screens/eq/method/way.svelte";
import { device, NO_MENU, profile } from "../../eq-result/studio";
import { atOnce, drawnAgain, inside, rect, shared, SIZES, until } from "../../guide/laid";
import { allBack, at, card, changes, ENDS, eqWindow, goTo, own, playsWhole, text, type EqWindow, type Shape } from "../../guide-eq/laid";
import { deeds, EXAMPLE, GuideStudio, keeps, KINDS, type Kind } from "../../guide-eq/stand";
import { timeLimit } from "../../kit/time";

afterEach(allBack);

const named = (name: string, within: ParentNode = document) => within.querySelector<HTMLElement>(`[data-guide='${name}']`);
/** The window, the menu, the list or the note that a demo shows. */
const thing = (kind: string) => document.querySelector<HTMLElement>(`.guide [data-shown='${kind}']`);
/** The page while a step shows. (Where it is scrolled, and the floating graph that comes with it, follow the demo.) */
const page = async (w: EqWindow) => ({ ...(await w.now("[data-guide='live-graph']")), scrolled: [] });

/** One demo played whole, looked at each time that a wait or a move of it begins. */
async function watch<T>(kind: Kind, title: string, look: (guide: Guide, w: EqWindow) => T, shape: Shape = {}, bring?: (w: EqWindow) => void) {
  const w = await eqWindow(kind, shape);
  bring?.(w);
  await drawnAgain(1);
  const seen: T[] = [];
  let on = false;
  const guide: Guide = await w.begin({
    onmoment: () => {
      if (!on) return;
      flushSync();
      seen.push(look(guide, w));
    },
  });
  await goTo(guide, at(guide, title));
  const before = await page(w);
  on = true;
  await playsWhole(guide);
  on = false;
  await drawnAgain(1);
  expect([guide.errors, changes(before, await page(w))], title).toEqual([[], []]);
  return { w, guide, seen };
}

/** A demo held where `there` first holds. */
async function heldAt(kind: Kind, title: string, there: () => unknown, shape: Shape = {}) {
  const w = await eqWindow(kind, shape);
  let [on, found] = [false, false];
  const guide: Guide = await w.begin({
    onmoment: () => {
      if (!on || found) return;
      flushSync();
      if (!there()) return;
      found = true;
      guide.setSpeed(0);
    },
  });
  await goTo(guide, at(guide, title));
  on = true;
  atOnce(guide);
  guide.play();
  await until(() => found || !guide.playing, `the moment of ${title}`);
  expect([found, guide.errors], title).toEqual([true, []]);
  await drawnAgain();
  return { w, guide };
}

test("guide: every step's demo plays to its end, a view it shows is put back when the tour ends mid-demo, and nothing of yours changed (settings, the graph's view, the search chosen, the file name)", { timeout: timeLimit(200_000) }, async () => {
  for (const [kind, shown] of [...KINDS.map((k) => [k, undefined] as const), ["result", []] as const, ["nothing", []] as const]) {
    const here = `${kind}${shown ? ", Simple" : ""}`;
    const w = await eqWindow(kind, { shown });
    const [before, asked] = [await w.now(), deeds().length];
    const guide = await w.begin();
    let played = 0;
    for (const [i, s] of guide.steps.entries()) {
      if (s.ready?.() === false) continue;
      await goTo(guide, i);
      expect(own("play"), `${here}: ${s.title}`).not.toBeNull();
      const step = await page(w);
      await playsWhole(guide);
      await drawnAgain(1);
      expect(changes(step, await page(w)), `${here}: ${s.title}`).toEqual([]);
      played++;
    }
    expect([guide.errors, played > (kind === "nothing" ? 9 : shown ? 15 : 27)], here).toEqual([[], true]);
    await guide.end();
    await drawnAgain();
    // (nothing had the focus)
    expect(changes(before, { ...(await w.now()), focus: before.focus }), here).toEqual([]);
    expect([deeds().slice(asked), keeps()], here).toEqual([[], w.kept]);
    await allBack();
  }
});

test("the page's state is taken once Choose has measured its buttons, also where the measure comes late (on a busy PC a check that compares the state before and after came a frame early)", async () => {
  const Now = window.ResizeObserver;
  onTestFinished(() => void (window.ResizeObserver = Now));
  window.ResizeObserver = class extends Now {
    constructor(tell: ResizeObserverCallback) {
      super((seen, watch) => void setTimeout(() => tell(seen, watch), 100));
    }
  };
  const w = await eqWindow("curves");
  const foot = w.host.querySelector<HTMLElement>(".above + .foot")!;
  const before = await w.now();
  foot.style.height = "200px";
  await until(() => (foot.previousElementSibling as HTMLElement).style.getPropertyValue("--foot") === "200px");
  foot.style.height = "";
  expect(changes(before, await w.now())).toEqual([]);
});

/** The Guide ended by `how` at the kth moment of step i's demo; false: the demo has no such moment. */
async function endedAt(w: EqWindow, i: number, k: number, how: string): Promise<boolean> {
  let [n, there] = [-Infinity, false];
  const guide: Guide = await w.begin({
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
  const here = `${how} at moment ${k} of ${guide.steps[i].title}`;
  if (there) {
    expect(guide.playing, here).toBe(true);
    ENDS[how](guide);
    expect(guide.playing, here).toBe(false);
  }
  await guide.settled;
  guide.setSpeed(2);
  await guide.end();
  await drawnAgain(1);
  expect(guide.errors, here).toEqual([]);
  return there;
}

for (const kind of ["curves", "result"] as const) {
  // (three parts, so that a failure names its part)
  for (const part of [0, 1, 2]) {
    test(`with ${kind === "curves" ? "the example, the demos of steps" : "your EQ, of the steps that show an EQ the demos"} ${part + 1}, ${part + 4}, ${part + 7}… ended at each of their moments in every way: the page is as before, and nothing was asked of Rust but what it works out`, { timeout: timeLimit(240_000) }, async () => {
      const w = await eqWindow(kind);
      // (a step that shows Manual takes Calculate away for a while: another element after it)
      const calculate = () => named("calculate")!;
      calculate().scrollIntoView({ block: "center" });
      calculate().focus({ preventScroll: true });
      await drawnAgain();
      const [before, asked, kept] = [await w.now(), deeds().length, w.kept];
      const probe = await w.begin();
      // (the steps before Calculate show the same with an EQ of yours and with none)
      const steps = probe.steps.map((s, i) => ({ ...s, i })).filter((s) => kind === "curves" || !/^(The|1|2) /.test(s.chapter));
      await probe.end();
      await drawnAgain(1);
      const ways = Object.keys(ENDS);
      let moments = 0;
      for (const { i } of steps.filter((_, n) => n % 3 === part)) {
        for (let k = 0; ; k++) {
          const how = ways[(k + i) % ways.length];
          const there = await endedAt(w, i, k, how);
          const now = await w.now();
          // (the window that goes gives no focus)
          if (how.startsWith("the ")) {
            now.focus = before.focus;
            calculate().focus({ preventScroll: true });
          }
          expect(changes(before, now), `${how} at moment ${k} of step ${i + 1}`).toEqual([]);
          if (!there) break;
          moments++;
        }
      }
      expect(moments).toBeGreaterThan(kind === "curves" ? 60 : 30);
      expect([deeds().slice(asked), keeps()]).toEqual([[], kept]);
    });
  }
}

test("the demo of a target changed for another rig, ended at each of its moments in every way: Rust still counts an EQ's error on the curves that the graph shows", { timeout: timeLimit(60_000) }, async () => {
  const w = await eqWindow("changed");
  const error = async () => (await call("eq_numbers", { filters: EXAMPLE, settings: w.eq.settings })).rms;
  const [before, ways] = [await error(), Object.keys(ENDS)];
  const probe = await w.begin();
  const i = at(probe, "Measured on a different rig?");
  await probe.end();
  let k = 0;
  for (; await endedAt(w, i, k, ways[k % ways.length]); k++) expect(await error(), `ended at moment ${k}`).toBe(before);
  expect(await error(), "played whole").toBe(before);
  expect(k).toBeGreaterThan(5);
});

test("guide: during a blind test of your own, the demo of Compare by ear starts no test and leaves yours as it was (its sequence, the names shown, the line and the counts)", async () => {
  const w = await eqWindow("result");
  const { versions } = listenOf(w.eq);
  const yours = () => [versions.order, versions.revealed, versions.said, versions.active, versions.row.map((v, i) => versions.name(v, i))];
  versions.beginBlind();
  versions.pick();
  flushSync();
  const before = yours();
  const shown: unknown[] = [];
  let on = false;
  const guide: Guide = await w.begin({
    onmoment: () => {
      if (!on) return;
      flushSync();
      shown.push(yours(), w.eq.guided?.versions ?? null);
    },
  });
  await goTo(guide, at(guide, "Compare by ear"));
  const step = await page(w);
  on = true;
  await playsWhole(guide);
  on = false;
  await drawnAgain(1);
  expect([guide.errors, changes(step, await page(w)), before[1]]).toEqual([[], [], true]);
  expect(shown.length).toBeGreaterThan(0);
  for (const s of shown) expect([null, before]).toContainEqual(s);
  await guide.end();
  // (the counts: a second round of the same pick)
  versions.again();
  versions.choose(before[3] as string);
  versions.pick();
  expect(versions.said).toMatch(/: 2 of 2 rounds$/);
});

test("live edit: the Guide's demos edit an EQ that a device has on and its file stays, and yours goes on after them", async () => {
  const w = await eqWindow("result");
  const written = () => deeds().filter((name) => name === "eq_edit").length;
  w.studio.applied = { id: w.eq.shown!.id, pid: "daily" };
  const [first, ...rest] = w.eq.shown!.filters;
  w.eq.edit([{ ...first, gain: 1.5 }, ...rest]);
  flushSync();
  await until(() => named("undo-changes"), "Undo changes");
  await until(() => !w.eq.unanswered(w.eq.shown!.id), "the edit's answer");
  await drawnAgain();
  const [before, asked] = [await w.now(), deeds().length];
  expect(written()).toBe(1);
  for (const title of ["Edit the filters", "Edit on the EQ graph", "Save it, or use it on a device"]) {
    const guide = await w.begin();
    await goTo(guide, at(guide, title));
    await playsWhole(guide);
    expect(guide.errors, title).toEqual([]);
    await guide.end();
    await drawnAgain();
    expect(changes({ ...before, focus: null }, { ...(await w.now()), focus: null }), title).toEqual([]);
  }
  expect([deeds().slice(asked), named("undo-changes") !== null]).toEqual([[], true]);
  w.eq.edit([{ ...first, gain: 2 }, ...rest]);
  await until(() => written() === 2, "your next edit, written");
});

test("guide: the demos that use Find… (choose the measurement, many results) play to their end while Find… draws its rows again (as it does while its lists load), reaching for no row that's gone", async () => {
  for (const title of ["Select your IEM or headphone", "Many results?"]) {
    let drawn = 0;
    const { guide } = await watch("curves", title, (g) => {
      for (const t of g.things) {
        const finder = "props" in t.what ? ((t.what.props as { shown?: Finder }).shown ?? null) : null;
        if (!finder) continue;
        const { answer } = finder;
        finder.answer = null;
        flushSync();
        finder.answer = JSON.parse(JSON.stringify(answer)) as typeof answer;
        flushSync();
        drawn++;
      }
    });
    expect([guide.errors, drawn > 5], title).toEqual([[], true]);
    await allBack();
  }
});

test("guide: Adjust's demo takes a typed value away when the graph goes back (one typed value at a time, never the three)", async () => {
  const { w, seen } = await watch("curves", "Adjust the target (optional)", (guide, { eq }) => ({
    typed: guide.typed.map((t) => t.text),
    bent: Boolean(eq.guided?.target),
  }));
  expect(Math.max(...seen.map((s) => s.typed.length))).toBe(1);
  const typed = seen.map((s) => s.typed[0] ?? "").filter((t, i, all) => t !== all[i - 1]);
  const whole = typed.filter((t) => ["", "-0.5", "4", "-1.5"].includes(t)).filter((t, i, all) => t !== all[i - 1]);
  expect(whole).toEqual(["", "-0.5", "", "4", "", "-1.5", ""]);
  expect(seen.some((s) => s.bent && s.typed[0] === "4")).toBe(true);
  expect(w.eq.guided?.target ?? null).toBeNull();
});

test("guide: Adjust's demo opens the rows on the page and types in their own boxes, in sight, the card off the rows", async () => {
  for (const size of [SIZES[0], SIZES[3]]) {
    const { seen } = await watch("curves", "Adjust the target (optional)", (guide) => {
      const typed = guide.typed[0];
      if (!typed) return null;
      const box = one(typed.el)! as HTMLElement;
      const rows = named("target-adjustments");
      return { box: box.dataset.guide, rows: rows !== null, inside: inside(rect(box)), covered: rows && shared(rect(card()), rect(rows)) };
    }, { size });
    const typing = seen.filter((s) => s !== null);
    expect([...new Set(typing.map((s) => s.box))], String(size)).toEqual(["tilt", "bass_gain", "treble_gain"].map((k) => `box:target_adjust.${k}`));
    expect(typing.filter((s) => !s.rows || !s.inside || s.covered !== 0), String(size)).toEqual([]);
    await allBack();
  }
});

const WINDOWS = [
  "Select a target",
  "Select your IEM or headphone",
  "Many results?",
  "More than one measurement of the same model?",
  "History",
];

/** What is wrong with the window that a demo shows: its frame, its controls, the card. */
function wrong(): string[] {
  const [frame, whole] = [thing("window")!, thing("window")!.querySelector<HTMLElement>(".whole")!];
  const [f, w] = [rect(frame), rect(whole)];
  const out: string[] = [];
  if (!inside(f)) out.push(`frame outside the window: ${JSON.stringify(f)}`);
  if (w.left < f.left - 1 || w.right > f.right + 1) out.push("wider than its frame");
  if (shared(rect(card()), f) > 0) out.push(`the card over it: ${JSON.stringify([rect(card()), f])}`);
  const inList = (el: Element) => el.closest("[role='list'], [role='listbox'], [data-guide='find-list'], [data-guide='others-list']") !== null;
  for (const el of whole.querySelectorAll<HTMLElement>("button, input, [role='combobox'], [role='tab']")) {
    if (inList(el) || !el.checkVisibility() || rect(el).width < 2) continue;
    el.scrollIntoView({ block: "nearest", inline: "nearest" });
    const r = rect(el);
    const seen = r.left >= f.left - 1 && r.right <= f.right + 1 && r.top >= f.top - 1 && r.bottom <= f.bottom + 1;
    if (!seen) out.push(`out of sight: ${el.dataset.guide ?? text(el)} ${JSON.stringify(r)}`);
  }
  return out;
}

test("guide: every window a demo shows (Find…, Which measurement, History) fits its frame (as wide as it; one taller than the tour has room for scrolls inside it), its buttons and boxes all in sight (or scrolled to), and the card beside it, not over it, at the app's own size (1040 x 760) and at the window's smallest (965 x 433)", { timeout: timeLimit(60_000) }, async () => {
  // (this app's sizes: 1200 × 760 as it opens, 680 × 420 the smallest)
  const faults: string[] = [];
  for (const size of [SIZES[3], SIZES[0]]) {
    for (const title of WINDOWS) {
      await heldAt("result", title, () => thing("window")?.querySelector("button"), { size });
      faults.push(...wrong().map((f) => `${size.join(" × ")}, ${title}: ${f}`));
      await allBack();
    }
  }
  expect(faults).toEqual([]);
});

test("guide: the “Several measurements of the same model?” demo asks for Which measurement at least as tall as that window's smallest size and what its wrapped words need (it asked for 640, under its smallest, 660)", async () => {
  // (a window tall enough that the demo's own limit applies, not 70 % of it; the window's smallest here: rules.rs, "others")
  await heldAt("result", "More than one measurement of the same model?", () => thing("window")?.querySelector("button"), { size: [1100, 1000] });
  const body = thing("window")!.querySelector<HTMLElement>(".win-body")!;
  expect(rect(thing("window")!.querySelector(".whole")!).height).toBeGreaterThanOrEqual(690);
  expect(body.scrollHeight).toBeLessThanOrEqual(body.clientHeight);
});

test("guide: at the window's smallest, the History demo shows History's rows with words that keep room to be read (squeezed beside the buttons, they were a column about 100 px wide)", async () => {
  await heldAt("result", "History", () => thing("window")?.querySelector(".h-row"), { size: SIZES[0] });
  const frame = thing("window")!;
  const rows = [...frame.querySelectorAll<HTMLElement>(".h-row .words")].map((el) => rect(el).width);
  expect(rows).toHaveLength(3);
  expect([rect(frame).width < 681, Math.min(...rows) >= 240], `${rows}`).toEqual([true, true]);
});

test("guide: the demo of Save shows the menu of Use on device with only that button lit and no typed name", async () => {
  for (const size of [SIZES[3], SIZES[0]]) {
    const { guide, w } = await heldAt("result", "Save it, or use it on a device", () => thing("menu"), { size });
    const button = rect(named("use-on-device", w.host)!);
    expect([guide.holes.length, guide.typed]).toEqual([1, []]);
    const [hole] = guide.holes;
    expect(hole.left <= button.left && hole.right >= button.right && hole.top <= button.top && hole.bottom >= button.bottom).toBe(true);
    await allBack();
  }
});

test("guide: the EQ graph's demo, with a result: a drag of a handle, then the sliders, the wheel and the right-click, and the double-click", async () => {
  const { w, seen } = await watch("result", "Edit on the EQ graph", (guide, { eq }) => ({
    said: guide.said,
    first: eq.onPage.shown?.filters[0],
    yours: eq.shown?.filters[0],
  }));
  // (while the handle moves, its place is told: “180 Hz · +1.0 dB”)
  const told = (s: string) => / k?Hz · /.test(s);
  expect(seen.some((s) => told(s.said))).toBe(true);
  const lines = seen.map((s) => s.said).filter((s) => s && !told(s)).filter((s, i, all) => s !== all[i - 1]);
  expect(lines).toEqual(linesOf("Edit on the EQ graph", "drag_actions").slice(1));
  const yours = w.eq.shown!.filters[0];
  expect(new Set(seen.map((s) => s.yours))).toEqual(new Set([yours]));
  const moved = seen.at(-1)!.first!;
  expect([Math.abs(moved.freq / yours.freq - 1) > 0.2, moved.gain !== yours.gain]).toEqual([true, true]);
});

test("guide: the “Many results?” demo points at a ⇄ rig tag only once its row is in sight in Find… (further down the list, the pointer and the tag's words went past the list's end)", async () => {
  for (const size of [SIZES[3], SIZES[0]]) {
    const { seen } = await watch(
      "curves",
      "Many results?",
      (guide) => {
        const [note, list, pointer] = [thing("note"), thing("window")?.querySelector("[data-guide='find-list']"), guide.pointer];
        if (!note || !list || !pointer) return null;
        const chip = [...list.querySelectorAll<HTMLElement>(".chip")].find((el) => {
          const r = rect(el);
          return pointer.x >= r.left - 1 && pointer.x <= r.right + 1 && pointer.y >= r.top - 1 && pointer.y <= r.bottom + 1;
        });
        if (!chip) return null;
        const [r, l, f] = [rect(chip), rect(list), rect(thing("window")!)];
        return { words: text(chip)!, seen: r.top >= Math.max(l.top, f.top) - 1 && r.bottom <= Math.min(l.bottom, f.bottom) + 1 };
      },
      { size },
    );
    const chips = seen.filter((s) => s !== null);
    expect([chips.some((s) => s.words.includes("⇄")), chips.every((s) => s.seen)], size.join(" × ")).toEqual([true, true]);
    await allBack();
  }
});

test("guide: the Source list the “Many results?” demo shows has its search box above its rows, a word typed in it in the text's colour (typed words, not the box's grey hint), the rows those with the word, as the real long list's; not a row of the list (“🔍  crin”)", async () => {
  await heldAt("curves", "Many results?", () => thing("list"));
  const list = thing("list")!;
  const [box, typed] = [list.querySelector<HTMLElement>(".search")!, list.querySelector<HTMLElement>(".search .typed")!];
  const rows = [...list.querySelectorAll<HTMLElement>("[data-row]")];
  const word = text(typed)!;
  expect(word).toBe("crin");
  expect(rows.length).toBeGreaterThan(0);
  expect(rect(box).bottom).toBeLessThanOrEqual(rect(rows[0]).top);
  expect(rows.filter((r) => !text(r)!.toLowerCase().includes(word) || text(r)!.startsWith("🔍"))).toEqual([]);
  expect(getComputedStyle(typed).color).toBe(getComputedStyle(rows[0]).color);
});

const LONG = "Speakers (Realtek(R) High Definition Audio, the second output of the dock)";
const OTHER = "Radio (Sony)";
/** The rows of a menu, the real one's or the demo's: their words, and what stands at their end. */
const rowsOf = (menu: Element) =>
  [...menu.querySelectorAll<HTMLElement>(".mi")].map((r) => `${text(r.querySelector(".grow"))} | ${text(r.querySelector(".end")) ?? ""}`);

test("the Use on device demo's menu beside the real one", { timeout: timeLimit(30_000) }, async (t) => {
  const seen: { demo: string[]; real: string[]; under: number }[] = [];
  for (const tv of ["TV (NVIDIA)", "A TV"]) {
    const studio = new GuideStudio("result");
    const devices = [device("headset", "Headset (EarPods)", "active"), device("speakers", LONG), device("tv", tv), device("zone", "Zone (Dell)")];
    studio.menu = {
      ...NO_MENU,
      // (Rust gives them A to Z by the name shown)
      devices: tv === "A TV" ? [devices[2], devices[0], devices[1], devices[3]] : devices,
      other_devices: [device("radio", OTHER, "not connected")],
      update_on: [profile("daily", "Daily, a profile with a long name that the menu cuts in the middle", [LONG, "Zone (Dell)"])],
      update_others: [profile("night", "Night")],
    };
    const { w, guide } = await heldAt("result", "Save it, or use it on a device", () => thing("menu"), { studio });
    const demo = rowsOf(thing("menu")!);
    const under = [...guide.holes, ...guide.typed.map((of) => of.at), rect(thing("menu")!)].filter((b) => shared(rect(card()), b) > 0).length;
    await guide.end();
    w.eq.pane = "result";
    await drawnAgain();
    named("use-on-device", w.host)!.click();
    const menu = () => document.querySelector("[role='menu']");
    await until(menu);
    seen.push({ demo, real: rowsOf(menu()!), under });
    await allBack();
  }
  const [first, second] = seen;
  await t.annotate(JSON.stringify(first.demo));

  // guide: the Use on device demo's rows are the real menu's, in its sequence (a device with a nickname first), with the
  // same words, a long device name cut as the menu cuts it: the connected devices, Other devices and Update a profile
  expect(first.demo).toEqual(first.real);
  expect(second.demo).toEqual(second.real);
  expect([first.demo[0], first.demo[2], first.demo[3]]).toEqual(["Headset (EarPods) | active", "TV (NVIDIA) | connected", "Zone (Dell) | connected"]);
  expect(first.demo[1]).toMatch(/^Speakers \(Realtek.*….*dock\) \| connected$/);
  expect(first.demo.slice(4).map((r) => r.split(" |")[0])).toEqual(["Other devices", "Update a profile"]);
  expect(second.demo[0]).toBe("A TV | connected");

  // guide: the device that is not connected is in the real menu's Other devices, not in the demo's rows
  expect(seen.flatMap((s) => s.demo).filter((r) => r.includes(OTHER))).toEqual([]);

  // guide: while the Use on device demo points at its menu, nothing that the Guide draws over its card (a lit part, a
  // typed name) is under the card
  expect(seen.map((s) => s.under)).toEqual([0, 0]);
});

for (const key of ["empty", "paste"] as const) {
  test(`guide: the demo of “Or make it manually” (Start from on ${key}) plays to its end, and the EQ method card keeps one height while it plays`, async () => {
    for (const size of [SIZES[3], SIZES[0]]) {
      const { seen } = await watch(
        "curves",
        "Or make it manually",
        (_, w) => ({
          source: text(named("hand-source")),
          // (Your result is in front from Add filter on)
          height: w.eq.front === "choose" ? rect(w.host.querySelector(".eq-method")!).height : null,
        }),
        { size },
        ({ eq }) => {
          methodOf(eq)!.setWay("hand");
          methodOf(eq)!.choose(key, undefined);
        },
      );
      const there = seen.filter((s) => s.height !== null);
      expect(new Set(there.map((s) => s.source)), size.join(" × ")).toEqual(new Set(["An empty EQ", "Pasted filters", "An EQ file"]));
      expect(new Set(there.map((s) => s.height)).size, `${size.join(" × ")}: ${there.map((s) => s.height)}`).toBe(1);
      await allBack();
    }
  });

  test(`guide: after the demo of “Or make it manually” (Start from on ${key}), Start from, its rows, Add filter, the button's words, the pasted text and the page's runs are as before`, async () => {
    const w = await eqWindow("curves");
    const method = methodOf(w.eq)!;
    method.setWay("hand");
    method.choose(key, undefined);
    method.text = key === "paste" ? "Filter 1: ON PK Fc 300 Hz Gain 2 dB Q 1" : "";
    await drawnAgain();
    const now = () => ({
      source: text(named("hand-source")),
      pasted: named("hand-paste") && (named("hand-paste") as HTMLTextAreaElement).value,
      add: named("hand-add") !== null,
      button: text(named("hand-start")),
      kept: [method.way, method.source, method.name, method.text],
      runs: [runsOf(w.eq).list.length, runsOf(w.eq).run],
    });
    const before = now();
    expect(before.pasted === null).toBe(key === "empty");
    const guide = await w.begin();
    await goTo(guide, at(guide, "Or make it manually"));
    await playsWhole(guide);
    await guide.end();
    await drawnAgain();
    expect([guide.errors, now()]).toEqual([[], before]);
  });
}

// ---------------------------------------------------------------- what each demo lights, points at, clicks and shows

/** A control by its name for the Guide: its own, or its words (a tab, a list's row), or what it is a part of. */
function nameOf(el: Element): string {
  const own = (el as HTMLElement).dataset.guide;
  if (own) return own.replace(/:db.*|:app.*/, "");
  if (el.matches("[role='tab']")) return `the tab ${text(el)}`;
  if (el.matches("[data-row]")) return `the row “${text(el.querySelector(".grow"))}”`;
  const inner = el.querySelector<HTMLElement>("[data-guide]");
  return inner ? `the part of ${inner.dataset.guide}` : `${text(el)}, in ${nameOf(el.parentElement!.closest("[data-guide]")!)}`;
}

/** A demo's curve by its name, and the page's own curve that it lies on now. */
function curveOf(curve: SVGElement): string {
  const own = [...document.querySelectorAll<SVGElement>("[data-guide='graph'] .plot [data-curve]")];
  const on = own.find((o) => o.getAttribute("d") === curve.getAttribute("d"));
  return `${curve.dataset.demoCurve}${curve.hasAttribute("stroke-dasharray") ? ", dashed" : ""}${on ? `, on ${on.dataset.curve}` : ""}`;
}

/** A demo played whole, told in its order: its words, what is lit, what the pointer goes to and clicks, what is typed
 * and shown over the page, the curve it draws, and what `page` tells of the page meanwhile, each as it changes. */
async function told(kind: Kind, title: string, page?: () => unknown): Promise<string[]> {
  const story: string[] = [];
  const now = new Map<string, string>();
  const tell = (what: string, words: string) => {
    const was = now.get(what) ?? "";
    now.set(what, words);
    if (was === words) return;
    // (letter by letter: the whole word is told)
    if (what === "types" && was && words.startsWith(was)) story[story.length - 1] = `${what} ${words}`;
    else if (words) story.push(`${what} ${words}`);
  };
  let to: string[] = [];
  const { point, ripple } = Player.prototype;
  const spies = [
    vi.spyOn(Player.prototype, "point").mockImplementation(function (this: Player, on, ...at) {
      const el = one(on);
      if (el) to.push(`goes to ${nameOf(el)}`);
      return point.call(this, on, ...at);
    }),
    vi.spyOn(Player.prototype, "ripple").mockImplementation(function (this: Player) {
      const last = story.findLastIndex((s) => s.startsWith("goes to "));
      story[last] = story[last].replace("goes to", "clicks");
      return ripple.call(this);
    }),
  ];
  onTestFinished(() => spies.forEach((spy) => spy.mockRestore()));
  await watch(kind, title, (guide) => {
    tell("says", guide.said);
    tell("lights", guide.spots.map(nameOf).join(", "));
    const shown = guide.things.map(({ what }) => (what.kind === "window" ? `the window ${what.title}` : "text" in what ? `the ${what.kind} “${what.text}”` : `the ${what.kind}`));
    tell("shows", shown.join(", "));
    tell("draws", [...document.querySelectorAll<SVGElement>("path[data-demo-curve]")].map(curveOf).join("; "));
    const [typed] = guide.typed.slice(-1);
    tell("types", typed ? `in ${nameOf(typed.el)}: ${typed.text}` : "");
    if (page) tell("the page:", JSON.stringify(page()));
    // (a list's rows on the way to one)
    for (const place of to) {
      if (place.includes("the row “") && story.at(-1)?.startsWith("goes to the row “")) story.pop();
      story.push(place);
    }
    to = [];
  });
  for (const spy of spies) spy.mockRestore();
  return story;
}

const words = (name: string) => () => text(named(name));
const drawnCurves = () => [...document.querySelectorAll<SVGElement>("[data-guide='graph'] .plot [data-curve]")];
/** How much of the graph is under the card, 0 to 1. */
const onGraph = () => shared(rect(card()), rect(named("graph")!)) / shared(rect(named("graph")!), rect(named("graph")!));
const SHOWN: { title: string; kind: Kind; page?: () => unknown; shown: string }[] = [
  {
    title: "Select a target",
    kind: "result",
    page: words("target-list"),
    shown: `
      says Click Find on the Target row
      lights the part of target-list
      the page: "Harman 2018"
      clicks target-find
      says Type a part of a name
      shows the window Find a target
      clicks find-search
      types in find-search: diffuse field
      says Click the target that you want. The graph shows it
      goes to Diffuse field 5128 saved, in find-list
      clicks find-use
      lights target-list
      the page: "Diffuse field 5128"
      goes to target-list
      lights target-list, graph
      draws Diffuse field 5128 (demo), dashed, on target
      shows the note “Diffuse field 5128: on the graph (dashed)”
      draws Diffuse field 5128 (demo), dashed
    `,
  },
  {
    title: "Select your IEM or headphone",
    kind: "result",
    page: words("measurement-list"),
    shown: `
      says Click Find on the Measurement row (or press /)
      lights the part of measurement-list
      the page: "HD 600 (2 files)"
      clicks measurement-find
      says Type the name of the manufacturer or of the model
      shows the window Find a measurement
      clicks find-search
      types in find-search: hd 600
      says Click the measurement that you want. The graph shows it
      goes to ✓ HD 600 2 files · all selected, in find-list
      clicks find-use
      lights measurement-list
      the page: "HD 600"
      goes to measurement-list
      lights measurement-list, graph
      draws HD 600 (demo), on meas
      shows the note “HD 600: on the graph”
    `,
  },
  {
    title: "Select your IEM or headphone",
    kind: "nothing",
    page: words("measurement-list"),
    shown: `
      says Click Find on the Measurement row (or press /)
      lights the part of measurement-list
      the page: "No measurements: click Find or Add"
      clicks measurement-find
      says Type the name of the manufacturer or of the model
      shows the window Find a measurement
      clicks find-search
      types in find-search: truthear gate
      says Click the measurement that you want. The graph shows it
      goes to Truthear Gate Super Review · in-ear · AutoEq (GitHub), in find-list
      clicks find-use
      lights measurement-list
      the page: "Truthear Gate"
      goes to measurement-list
    `,
  },
  {
    title: "More than one measurement of the same model?",
    kind: "result",
    page: words("others-status"),
    shown: `
      says Click “Other measurements of this model”
      lights other-measurements
      the page: null
      clicks other-measurements
      says All measurements of your model, sorted for your target. The window shows how it sorts them
      shows the window Other measurements of this model
      draws Target, dashed; Measurement
      the page: "All measurements of “HD 600” in the online databases, this PC and the app, sorted for your target. (The Guide does not download them.)"
      goes to others-model
      says The rig, how much they agree, the bass seal and the seatings
      goes to others-chart
      says Search finds them. Use gives you one measurement, or the average of some measurements on one rig
      clicks others-search
    `,
  },
  {
    title: "Automatic or manual",
    kind: "result",
    page: () => text(document.querySelector("[data-guide='make-way'] [aria-selected='true']")),
    shown: `
      says Each tab shows its steps
      lights make-way
      the page: "Automatic"
      goes to make-way
      says Manual: Start from, then Start
      clicks the tab Manual
      lights make-way, hand-source, hand-start
      the page: "Manual"
      goes to hand-start
      says Automatic: Settings to try, then Calculate
      clicks the tab Automatic
      lights make-way, hand-source, hand-start, settings-to-try, calculate
      the page: "Automatic"
      goes to calculate
    `,
  },
  {
    title: "Your EQ app",
    kind: "result",
    page: () => [text(named("eq-app")), named("eq-app-about")?.getAttribute("aria-description")],
    shown: `
      says Click Your EQ app
      lights eq-app
      the page: ["Select your EQ app",null]
      clicks eq-app
      says Apps and devices by name, each with its systems
      shows the list
      clicks the row “Poweramp / Poweramp Equalizer · Android”
      the page: ["Poweramp / Poweramp Equalizer · Android",null]
      says The EQ stays in its limits, and Save filters saves the file that the app imports
      lights eq-app, eq-app-about
      the page: ["Poweramp / Poweramp Equalizer · Android","5–32 bands · ±15 dB · Q 0.1–12 Source"]
      goes to eq-app-about
      says The ⓘ after its label: its limits and their source
      goes to eq-app-about
      says Not in the list: an “Other” entry at the top, parametric or graphic
      shows the list
      clicks the row “Other graphic EQ · 10 bands”
      the page: ["Other graphic EQ · 10 bands","5–32 bands · ±15 dB · Q 0.1–12 Source"]
      says A graphic EQ: its bands
      the page: ["Other graphic EQ · 10 bands","10 fixed bands (1-octave) · 31.25 Hz–16 kHz · Q 1.41"]
      goes to eq-app-about
    `,
  },
  {
    title: "Custom values",
    kind: "result",
    page: () => [(named("eq-settings-revert") as HTMLButtonElement).disabled, ...[...document.querySelectorAll("[data-guide^='box-tag:']")].map(text).filter((t) => t?.startsWith("custom"))],
    shown: `
      says Type your value. Press Enter
      lights eq-settings
      the page: [false]
      clicks box:best_fit.filter_counts
      types in box:best_fit.filter_counts: 1-8
      shows the key “Enter”
      says It shows “custom ↺”. Click it to make it default again
      the page: [false,"custom ↺"]
      goes to box-tag:best_fit.filter_counts
      says Or Revert to defaults for all your values
      goes to eq-settings-revert
    `,
  },
  {
    title: "Calculate",
    kind: "result",
    page: () => [(named("calculate") as HTMLButtonElement).disabled, named("progress")?.getAttribute("aria-valuenow"), words("progress-line")()],
    shown: `
      says Click Calculate
      lights calculate, settings-to-try
      the page: [false,null,null]
      clicks calculate
      lights calculate, settings-to-try, cancel, progress, progress-line
      the page: [true,"0","In progress…"]
      says Cancel stops it
      goes to cancel
      says The bar and the line show how much is completed while the app calculates
      says The graph shows your measurement with the EQ (purple)
      lights calculate, settings-to-try, cancel, progress, progress-line, graph
      the page: [true,"100","Best fit (adding filters): 5/5 · 4 s"]
      draws With the EQ (demo), on meas
      shows the note “With the EQ: near the target”
      draws With the EQ (demo), on with
    `,
  },
  {
    title: "Check it on the graph",
    kind: "result",
    page: words("graph-values"),
    shown: `
      says With the EQ, your measurement (orange) changes to the purple curve, near the dashed target
      lights graph
      draws With the EQ (demo), on meas
      the page: ""
      draws With the EQ (demo), on with
      says Move the mouse on the graph: its values show above it
      goes to graph
      lights graph, graph-values
      the page: "118 Hz · Target 61.1 dB · Measurement 63.0 dB · With the EQ 57.6 dB"
      says The dB of each curve at that frequency
      goes to graph
      the page: "2.58 kHz · Target 69.7 dB · Measurement 69.9 dB · With the EQ 71.0 dB"
    `,
  },
  {
    title: "Graph views",
    kind: "result",
    page: () => [text(named("graph-view")), text(named("graph-y-range")), drawnCurves().some((c) => c.dataset.curve === "meas"), (named("graph-channels") as HTMLInputElement).checked, onGraph() < 0.05],
    shown: `
      says Difference from target: the difference to correct
      lights graph-view, graph-y-range, curve-names, the part of graph-channels
      the page: ["Frequency response","Automatic",true,false,true]
      clicks graph-view
      shows the list
      clicks the row “Difference from target”
      the page: ["Difference from target","Automatic",true,false,true]
      lights graph-view, graph-y-range, curve-names, the part of graph-channels, graph
      says Y range: zoom in (for example, 30 dB)
      clicks graph-y-range
      shows the list
      clicks the row “30 dB”
      the page: ["Difference from target","30 dB",true,false,true]
      says Click a name: its curve is hidden. Click again: it shows
      clicks curve-names
      the page: ["Difference from target","30 dB",false,false,true]
      says Channels: the curve of each file and their average
      clicks the part of graph-channels
      the page: ["Difference from target","30 dB",false,true,true]
    `,
  },
  {
    title: "Your result",
    kind: "curves",
    page: words("filter-count"),
    shown: `
      says The difference from the target, in the fit range
      lights result-title, result-line, result-error, result-preamp, result-gain, result-q, filter-count
      the page: "6 filters · 2.87 dB ✓ recommended"
      goes to result-error
      says If the sound is the same as the target, as the ear hears it
      goes to result-title
      says Set this pre-amp in your EQ app
      goes to result-preamp
      says “Number of filters”: the best result for each number of filters
      shows the list
      clicks the row “4 filters · 3.04 dB”
      the page: "4 filters · 3.04 dB"
    `,
  },
  {
    title: "Edit the filters",
    kind: "result",
    page: () => [named("filter-slider:1")?.getAttribute("aria-valuenow"), text(named("result-error")), named("live-graph") !== null],
    shown: `
      says Change a value: the numbers and the graph change with it
      lights filters-editor, the part of live-graph-on
      the page: ["-5","Error 2.01 dB",false]
      goes to filter-gain:1
      says Enter a gain: its slider, the numbers and the graph follow
      the page: ["-5","Error 2.01 dB",true]
      clicks filter-gain:1
      types in filter-gain:1: -3.0
      the page: ["-3","Error 2.01 dB",true]
      says If you cannot see the graph, a copy of it shows on the page
      lights filters-editor, the part of live-graph-on, live-graph
      the page: ["-3","Error 1.80 dB",true]
      goes to live-graph
      says Its ✕ hides it, with Undo in the message
      goes to live-graph-hide
      says A slider for each filter: its gain, filled from 0 dB
      says Under each slider, a knob for the frequency and a knob for the Q: drag one up or down
      goes to filter-freq-knob:1
      says ✕ removes a filter, with Undo in the message
      goes to filter-remove:1
    `,
  },
  {
    title: "Listen",
    kind: "result",
    page: () => [text(named("listen-sound")), text(named("listen-play")), text(document.querySelector("[data-version][aria-checked='true']"))],
    shown: `
      says Select a sound, play it, and change the version
      lights listen
      the page: ["Music (short loop)","Play","2 Selected EQ (#1)"]
      goes to listen-sound
      says Music, noise, a sweep, a tone or your audio file
      shows the list
      clicks the row “Pink noise”
      the page: ["Pink noise","Play","2 Selected EQ (#1)"]
      says Play (the demo makes no sound)
      clicks listen-play
      the page: ["Pink noise","Stop","2 Selected EQ (#1)"]
      says The volume: start at a low value
      goes to listen-volume
      says Change the version (keys 1-9)
      clicks listen-version:sel
      clicks listen-version:off
      the page: ["Pink noise","Stop","1 EQ off"]
    `,
  },
  {
    title: "Compare by ear",
    kind: "result",
    page: () => text(document.querySelector("[data-version]"))?.replace(/=.*/, "= its name"),
    shown: `
      says Same level, and a blind test
      lights listen
      the page: "1 EQ off"
      goes to listen-same-level
      says Same level: the same loudness for each version
      goes to listen-same-level
      says Blind test: the versions show as A, B, C… in a random sequence
      clicks listen-blind
      the page: "1 A"
      says Listen to each version. Then click “This one sounds best”
      clicks listen-blind-best
      the page: "1 A = its name"
      shows the note “The names show, with the version that you picked. Try again mixes them again.”
    `,
  },
  {
    title: "History",
    kind: "result",
    shown: `
      says History: your previous EQs
      lights history
      clicks history
      shows the window History
      says Your previous EQs, by date. Show opens one with its files. Its ⋯ has Copy, Keep to compare and Remove from History
      goes to history-list
      says Search by measurement, target or method
      goes to history-search
      says History keeps: saved or copied EQs, or the result of every run
      goes to history-keeps
      says Show “Previously EQ'd” below Measurement, when History has an EQ for it
      goes to history-before
      says Below Measurement: a message if History has an EQ for it. Show in History opens these EQs
      lights history, show-in-history
      goes to show-in-history
    `,
  },
];

test("the demo of each step lights, points at, clicks, types and shows what its lines say, in their order: the row, the name, the values and the curve are on the page while it plays", { timeout: timeLimit(60_000) }, async () => {
  for (const { title, kind, page, shown } of SHOWN) {
    const lines = shown.trim().split("\n").map((l) => l.trim());
    expect(await told(kind, title, page), `${title}, ${kind}`).toEqual(lines);
    await allBack();
  }
});
