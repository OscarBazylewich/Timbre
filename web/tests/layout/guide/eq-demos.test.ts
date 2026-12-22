// The demos of Make an EQ's Guide over the whole page: each plays to its end in every state of the page and shows what
// its words say; however and whenever one ends, the page, the settings and what Rust was asked to do are as before.
// Ported from tests\eq_screen\test_guide.py, test_guide_eq_demos.py and test_guide_manual_step.py (names kept).

import { flushSync } from "svelte";
import { afterEach, expect, test } from "vitest";
import { call } from "../../../src/lib/api";
import type { Guide } from "../../../src/lib/guide";
import { linesOf } from "../../../src/lib/guide/steps/eq/words";
import type { Finder } from "../../../src/screens/find/find.svelte";
import { listenOf } from "../../../src/screens/eq/listen/listen.svelte";
import { runsOf } from "../../../src/screens/eq/method/runs.svelte";
import { methodOf } from "../../../src/screens/eq/method/way.svelte";
import { device, NO_MENU, profile } from "../../eq-result/studio";
import { atOnce, drawnAgain, inside, rect, shared, SIZES, until } from "../../guide/laid";
import { allBack, at, card, changes, ENDS, eqWindow, goTo, own, playsWhole, text, type EqWindow, type Shape } from "../../guide-eq/laid";
import { deeds, EXAMPLE, GuideStudio, keeps, KINDS, type Kind } from "../../guide-eq/stand";

afterEach(allBack);

const named = (name: string, within: ParentNode = document) => within.querySelector<HTMLElement>(`[data-guide='${name}']`);
/** The window, the menu, the list or the note that a demo shows. */
const thing = (kind: string) => document.querySelector<HTMLElement>(`.guide [data-shown='${kind}']`);
/** The page while a step shows. (Where it is scrolled, and the floating graph that comes with it, follow the demo.) */
const page = (w: EqWindow) => ({ ...w.now("[data-guide='live-graph']"), scrolled: [] });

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
  const before = page(w);
  on = true;
  await playsWhole(guide);
  on = false;
  await drawnAgain(1);
  expect([guide.errors, changes(before, page(w))], title).toEqual([[], []]);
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

test("guide: every step's demo plays to its end, a view it shows is put back when the tour ends mid-demo, and nothing of yours changed (settings, the graph's view, the search chosen, the file name)", { timeout: 200_000 }, async () => {
  for (const [kind, shown] of [...KINDS.map((k) => [k, undefined] as const), ["result", []] as const, ["nothing", []] as const]) {
    const here = `${kind}${shown ? ", Simple" : ""}`;
    const w = await eqWindow(kind, { shown });
    const [before, asked] = [w.now(), deeds().length];
    const guide = await w.begin();
    let played = 0;
    for (const [i, s] of guide.steps.entries()) {
      if (s.ready?.() === false) continue;
      await goTo(guide, i);
      expect(own("play"), `${here}: ${s.title}`).not.toBeNull();
      const step = page(w);
      await playsWhole(guide);
      await drawnAgain(1);
      expect(changes(step, page(w)), `${here}: ${s.title}`).toEqual([]);
      played++;
    }
    expect([guide.errors, played > (kind === "nothing" ? 9 : shown ? 15 : 27)], here).toEqual([[], true]);
    await guide.end();
    await drawnAgain();
    // (nothing had the focus)
    expect(changes(before, { ...w.now(), focus: before.focus }), here).toEqual([]);
    expect([deeds().slice(asked), keeps()], here).toEqual([[], w.kept]);
    await allBack();
  }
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
    test(`with ${kind === "curves" ? "the example, the demos of steps" : "your EQ, of the steps that show an EQ the demos"} ${part + 1}, ${part + 4}, ${part + 7}… ended at each of their moments in every way: the page is as before, and nothing was asked of Rust but what it works out`, { timeout: 240_000 }, async () => {
      const w = await eqWindow(kind);
      // (a step that shows Manual takes Calculate away for a while: another element after it)
      const calculate = () => named("calculate")!;
      calculate().scrollIntoView({ block: "center" });
      calculate().focus({ preventScroll: true });
      await drawnAgain();
      const [before, asked, kept] = [w.now(), deeds().length, w.kept];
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
          const now = w.now();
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

test("the demo of a target changed for another rig, ended at each of its moments in every way: Rust still counts an EQ's error on the curves that the graph shows", { timeout: 60_000 }, async () => {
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
  const step = page(w);
  on = true;
  await playsWhole(guide);
  on = false;
  await drawnAgain(1);
  expect([guide.errors, changes(step, page(w)), before[1]]).toEqual([[], [], true]);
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
  const [before, asked] = [w.now(), deeds().length];
  expect(written()).toBe(1);
  for (const title of ["Edit the filters", "Edit on the EQ graph", "Save it, or use it on a device"]) {
    const guide = await w.begin();
    await goTo(guide, at(guide, title));
    await playsWhole(guide);
    expect(guide.errors, title).toEqual([]);
    await guide.end();
    await drawnAgain();
    expect(changes({ ...before, focus: null }, { ...w.now(), focus: null }), title).toEqual([]);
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

const WINDOWS = [
  "Select a target",
  "Adjust the target (optional)",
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

test("guide: every window a demo shows (Find…, Which measurement, History) fits its frame (as wide as it; one taller than the tour has room for scrolls inside it), its buttons and boxes all in sight (or scrolled to), and the card beside it, not over it, at the app's own size (1040 x 760) and at the window's smallest (965 x 433)", { timeout: 60_000 }, async () => {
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

test("the Use on device demo's menu beside the real one", { timeout: 30_000 }, async (t) => {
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
