// Find as Edge lays it out: what fits at the window's smallest size, on laptops at 150 % and 175 % and at the size it
// opens at, its rows, its tabs and messages, and how fast its list draws. Ported from tests\eq_screen\test_picker.py,
// test_picker_fit.py and test_web_lists.py (names kept).

import { emit } from "@tauri-apps/api/event";
import { cleanup, render } from "@testing-library/svelte";
import { flushSync } from "svelte";
import { afterEach, expect, test } from "vitest";
import { commands, page, userEvent } from "vitest/browser";
import { standIn, standInOff } from "../../../src/lib/api/mock";
import { shownTip } from "../../../src/lib/ui/tooltip";
import { Finder } from "../../../src/screens/find/find.svelte";
import List from "../../../src/screens/find/List.svelte";
import Window from "../../../src/screens/find/Window.svelte";
import { BROWSE, FindStand, GATE, madeUp, settled, type Kind } from "../../find/stand";
import { timeLimit } from "../../kit/time";
import { apart, drawn, nextFrame, pixelsOf, windowColour } from "../drawn";

afterEach(async () => {
  cleanup();
  standInOff();
  document.body.querySelectorAll(":scope > div").forEach((d) => d.remove());
  await page.viewport(1040, 760);
});

/** Its smallest, a 1920 x 1080 laptop's room at 175 % and at 150 % (less the title bar), and how it opens. */
const SIZES = [
  [680, 420],
  [900, 537],
  [900, 640],
  [900, 720],
] as const;

const all = (s: string) => [...document.querySelectorAll<HTMLElement>(s)];
const q = <T extends HTMLElement = HTMLElement>(s: string) => document.querySelector<T>(s) as T;
const guide = (name: string) => q(`[data-guide="${name}"]`);
const rect = (el: Element) => el.getBoundingClientRect();
const rows = () => all(".f-row");
const list = () => q(".f-list");
const say = (words: string) => emit("wait", { got: "timeout", from: "find", words });

async function size(width: number, height: number): Promise<void> {
  await page.viewport(width, height);
  await nextFrame();
  await nextFrame();
}

async function still(): Promise<void> {
  await settled();
  await nextFrame();
  await nextFrame();
}

function host(): HTMLElement {
  const div = document.createElement("div");
  div.style.cssText = "position: fixed; inset: 0";
  document.body.append(div);
  return div;
}

async function open(width = 900, height = 720, change: Partial<FindStand> = {}, kind: Kind = "measurement") {
  await page.viewport(width, height);
  const stand = new FindStand(change);
  standIn(stand.handlers({ kind }));
  render(Window, { target: host() });
  for (let i = 0; i < 200 && !q(".f-row"); i++) await nextFrame();
  await still();
  return stand;
}

const search = async (words: string) => {
  await userEvent.fill(guide("find-search"), words);
  await still();
};

const named = (el: Element) => (el as HTMLElement).dataset.guide ?? (el.className.toString() || el.tagName);

/** What is out of the window or cut without "…", and the controls that lie over each other. */
function problems(): string[] {
  const out: string[] = [];
  const seen = all(".find *").filter((el) => el.checkVisibility({ visibilityProperty: true }) && !el.closest("svg") && rect(el).width);
  for (const el of seen) {
    const r = rect(el);
    if (r.left < -0.5 || r.right > innerWidth + 0.5) out.push(`${named(el)}: out of the window`);
    const cuts = getComputedStyle(el);
    if (el.scrollWidth > el.clientWidth + 1 && el.clientWidth && cuts.overflowX !== "visible" && cuts.textOverflow !== "ellipsis") {
      out.push(`${named(el)}: ${el.scrollWidth} px in ${el.clientWidth}`);
    }
  }
  const controls = seen.filter((el) => el.matches("button, label, .field, .combo, .status, .chip, .message-line .words") && !el.parentElement?.closest("button, label, .field, .combo"));
  const box = rect(list());
  controls.forEach((a, i) => {
    for (const b of controls.slice(i + 1)) {
      if (a.closest(".tabs") && b.closest(".tabs")) continue;
      // (a row half scrolled out of the list is cut there)
      if (!!a.closest(".f-list") !== !!b.closest(".f-list")) continue;
      const [m, n] = [rect(a), rect(b)];
      if (Math.min(m.right, n.right) - Math.max(m.left, n.left) > 0.5 && Math.min(m.bottom, n.bottom) - Math.max(m.top, n.top) > 0.5) {
        out.push(`${named(a)} over ${named(b)}`);
      }
    }
  });
  if (rect(q(".find .win-foot")).bottom > innerHeight + 0.5) out.push("the footer is out of the window");
  if (box.height < 100) out.push(`the list is ${box.height} px high`);
  return out;
}

// ---------------------------------------------------------------- what fits

test("restyle: Find… opens within a laptop's screen at 150 % and 175 % (above the taskbar, its bottom row in sight); on a big screen it opens as before", async () => {
  // (the window's own sizes are Rust's: rust\app\src\windows)
  const bad: Record<string, string[]> = {};
  for (const kind of ["measurement", "target"] as const) {
    const stand = await open(900, 720, { offline: true }, kind);
    for (const [w, h] of SIZES) {
      await size(w, h);
      if (problems().length) bad[`${kind} ${w} x ${h}`] = problems();
    }
    await stand.listsMoved({ offline: false, loading: true, scanning: true, tabCount: "3,456" });
    await size(680, 420);
    if (problems().length) bad[`${kind}, its lists loading`] = problems();
    cleanup();
    standInOff();
  }
  expect(bad).toEqual({});
});

test("restyle: Find…, for a measurement or a target, as narrow as the Guide's frame for it (598 px at the app's own size, 523 at its smallest): its filters on two lines when they don't fit on one, every box's choice and every button's and tick's words whole, nothing over another, a long name ending in “…”, the status line whole", async () => {
  const seen = [];
  for (const kind of ["measurement", "target"] as const) {
    for (const width of [598, 523]) {
      await open(width, 560, { loading: true }, kind);
      await search(kind === "measurement" ? "wide bore" : "diffuse field");
      const [name] = all(".f-name b");
      const boxes = all(".lists .shown, .status, .ticks .words").filter((b) => b.scrollWidth > b.clientWidth).map((b) => b.textContent);
      const lines = rect(guide("find-known-rig")).top > rect(guide("find-rig")).bottom ? 2 : 1;
      seen.push([kind, width, lines, problems(), boxes, width === 598 || name.scrollWidth <= name.clientWidth || getComputedStyle(name).textOverflow === "ellipsis"]);
      cleanup();
      standInOff();
    }
  }
  expect(seen).toEqual(["measurement", "target"].flatMap((k) => [598, 523].map((w) => [k, w, 2, [], [], true])));
});

test("restyle: Find… made narrower after it opens (900 to its smallest, or narrower at the same height) lays its rows out again, as wide as the list: every row's controls (its rig tag, Files, ✕, Use) stay in sight; and made wider again", async () => {
  await open();
  const seen = [];
  for (const [w, h] of [[680, 420], [1000, 700], [860, 700]]) {
    await size(w, h);
    const wide = list().clientWidth;
    const ends = rows().map((r) => Math.max(...[...r.children].map((c) => rect(c).right)) - rect(list()).left);
    seen.push([rows().length >= 3, rows().every((r) => Math.abs(rect(r).width - wide) < 1), Math.max(...ends) <= wide]);
  }
  expect(seen).toEqual(Array(3).fill([true, true, true]));
});

test("restyle: Find…'s rows keep their whole height at Windows 11's text size (no name or button cut)", async () => {
  await open();
  const cut = rows().filter((r) => {
    const [name, use] = [r.querySelector(".f-name")!, r.querySelector(".f-use")!];
    return rect(name).height > rect(r).height || rect(use).height < 30 || rect(use).bottom > rect(r).bottom || rect(use).top < rect(r).top;
  });
  // (every line starts where the one before it ends: lines.ts's heights are the ones drawn)
  const lines = all(".f-list .line");
  const gaps = lines.slice(1).map((l, i) => Math.round(rect(l).top - rect(lines[i]).bottom));
  expect([rows().length > 5, cut, new Set(gaps)]).toEqual([true, [], new Set([0])]);
});

test("find: the longest tag of a rig (“5128? ⇄”) is whole, at the window's smallest too", async () => {
  await open(680, 420, { tagEnd: "? ⇄" });
  await search("wide bore");
  const tags = all(".f-row .chip");
  expect([tags.map((t) => t.textContent), tags.filter((t) => t.scrollWidth > t.clientWidth)]).toEqual([["5128? ⇄", "5128? ⇄"], []]);
});

test("find: every Use is in one column, whatever the row", async () => {
  await open();
  await search("gate");
  expect(new Set(all(".f-use").map((b) => `${rect(b).left} ${rect(b).width}`)).size).toBe(1);
});

test("restyle: Find…'s ⋯ (a measurement, each of its files, a target: its menu has Delete…) is quiet as every row's: no fill or border until pointed at", async () => {
  await open();
  const more = guide(`find-more:${encodeURIComponent(`app:${GATE}`)}`);
  const fill = () => drawn(getComputedStyle(more).backgroundColor, windowColour());
  const still = apart(fill(), drawn(windowColour()));
  await userEvent.hover(more);
  await nextFrame();
  expect([still, getComputedStyle(more).borderTopWidth, apart(fill(), drawn(windowColour())) > 4]).toEqual([0, "0px", true]);
});

// ---------------------------------------------------------------- the tabs and the message line

test("Find…: each source tab's label is whole at 680, 900 and 1000 px with 0, 12 and 3,456 results (also with “…” while This PC is searched)", async () => {
  const stand = await open();
  const bad = [];
  for (const width of [680, 900, 1000]) {
    await size(width, 720);
    for (const tabCount of ["0", "12", "3,456"]) {
      for (const scanning of [false, true]) {
        await stand.listsMoved({ tabCount, scanning });
        await still();
        const tabs = all(".tab");
        const wrong = tabs.filter((t) => t.scrollWidth > t.clientWidth || rect(t).right > width || rect(t).height > 40);
        if (tabs.length !== 4 || !tabs[2].textContent?.includes(tabCount + (scanning ? "…" : "")) || wrong.length) {
          bad.push([width, tabCount, scanning, wrong.map((t) => t.textContent)]);
        }
      }
    }
  }
  expect(bad).toEqual([]);
});

const LONG = "Audio Discourse headphones (Headphones, 5128)";
const MESSAGES = [
  "Offline: untick Offline in Settings to open this entry",
  "Couldn't open the website for this entry",
  "No website link found for this entry",
  BROWSE(LONG),
  "Timed out after 10 minutes without a screenshot. Select the entry again.",
  "Couldn't apply selection: The file is not in the app. Select the file again in Find….",
];
for (const look of ["light", "dark"] as const) {
  test(`Find… (${look}): each message of its message line is whole at 680, 900 and 1000 px (it wraps to more lines when it is longer than the line), and in the window`, async () => {
    const name = "Truthear Gate (Wide Bore Tips) L1 5128.txt";
    await open(900, 720, { targets: [name], target: name, devices: {} }, "target");
    await commands.colorScheme(look);
    const bad: unknown[] = [];
    const words = () => q(".message-line .words");
    const whole = (said: string, width: number) => {
      const [w, foot] = [words(), rect(q(".find .win-foot"))];
      const fine = w.textContent === said && w.scrollWidth <= w.clientWidth && w.scrollHeight <= w.clientHeight + 1;
      const inside = rect(w).right <= width - 17 && rect(w).top >= foot.top && rect(w).bottom <= innerHeight && foot.bottom <= innerHeight + 0.5;
      if (!fine || !inside) bad.push([width, said, rect(w).toJSON()]);
    };
    for (const width of [680, 900, 1000]) {
      await size(width, 720);
      for (const said of MESSAGES) {
        await say(said);
        await nextFrame();
        await nextFrame();
        whole(said, width);
      }
    }
    // (with Undo at its right)
    guide(`find-more:${encodeURIComponent(`app:${name.replace(".txt", "")}`)}`).click();
    await nextFrame();
    all("[role='menuitem']")[0].click();
    await still();
    for (const width of [680, 900, 1000]) {
      await size(width, 720);
      whole(`Moved “${name}” to Measurement`, width);
      const undo = rect(q(".message-line .undo"));
      if (undo.right > width || undo.left < rect(words()).right || undo.width < 40) bad.push([width, "Undo", undo.toJSON()]);
    }
    expect(bad).toEqual([]);
  });
}

test("website targets: the row of the target in light and dark (read back)", async () => {
  await open(900, 720, {}, "target");
  const seen = [];
  for (const look of ["light", "dark"] as const) {
    await commands.colorScheme(look);
    await nextFrame();
    const at = await pixelsOf(await commands.picture(".find"));
    const trace = all(".f-use").find((b) => b.textContent?.trim() === "Trace")!;
    const { r, g, b } = at(Math.round(rect(trace).left - 20), Math.round(rect(trace).top + 10));
    seen.push([Math.min(r, g, b) > 0.9, Math.max(r, g, b) < 0.15]);
  }
  expect(seen).toEqual([[true, false], [false, true]]);
});

// ---------------------------------------------------------------- the list

test("ui: Find… drawn again with the same search keeps its place in the list and the selected row", async () => {
  const stand = await open(900, 720, { db: madeUp(3000) });
  await userEvent.click(all(".tab")[3]);
  await still();
  list().scrollTop = 5000;
  await still();
  const at = rows().find((r) => rect(r).top > rect(list()).top + 60)!;
  await userEvent.click(at.querySelector("b")!);
  const name = at.querySelector("b")?.textContent;
  await stand.listsMoved({ loading: true });
  await still();
  const same = [list().scrollTop, q(".f-row.selected b")?.textContent === name];
  await search("fakeone 1");
  expect([same, list().scrollTop, q(".f-row.selected")]).toEqual([[5000, true], 0, null]);
});

test("find: ↓ held goes past the rows in sight, the chosen one always whole in the list, and back up to the heading", async () => {
  await open(900, 540);
  await search("");
  for (let i = 0; i < 12; i++) await userEvent.keyboard("{ArrowDown}");
  await nextFrame();
  const inList = () => {
    const [r, l] = [rect(q(".f-row.selected")), rect(list())];
    return r.top >= l.top - 0.5 && r.bottom <= l.bottom + 0.5;
  };
  const down = [inList(), list().scrollTop > 0];
  for (let i = 0; i < 12; i++) await userEvent.keyboard("{ArrowUp}");
  await nextFrame();
  expect([down, inList(), list().scrollTop]).toEqual([[true, true], true, 0]);
});

test("find: a row's focused button keeps the focus while the list scrolls past it, and Tab goes through the rows", async () => {
  await open(900, 720, { db: madeUp(400) });
  await userEvent.click(all(".tab")[3]);
  await still();
  const use = rows()[1].querySelector<HTMLElement>(".f-use")!;
  use.focus();
  list().scrollTop = 6000;
  await still();
  const kept = document.activeElement === use;
  await userEvent.tab();
  expect([kept, document.activeElement?.closest(".f-list") !== null]).toEqual([true, true]);
});

test("find: a name longer than its room ends in “…” and its tooltip gives it whole", async () => {
  const long = "Sennheiser HD 600 Limited Anniversary Edition with the thick worn velour pads and the balanced cable, left and right";
  await open(680, 420, { devices: { [long]: ["a.txt"] }, excluded: [] });
  const name = q(".f-name b");
  await userEvent.hover(name);
  for (let i = 0; i < 90 && !shownTip(); i++) await nextFrame();
  expect([name.scrollWidth > name.clientWidth, getComputedStyle(name).textOverflow, shownTip()]).toEqual([true, "ellipsis", long]);
});

// ---------------------------------------------------------------- the speed

const COUNT = 30_000;
const p95 = (times: number[]) => [...times].sort((a, b) => a - b)[Math.floor(times.length * 0.95)];
const round = (n: number) => Math.round(n * 10) / 10;

test("ui: Find…'s long list makes its first rows at once and the rest after (typing doesn't wait for 120 rows)", async () => {
  // (Rust's answers made before the clock starts: its own search is timed in rust\find's tests)
  const stand = await open(900, 720, { db: madeUp(COUNT) });
  const words = ["f", "fa", "fak", "fake", "fakeo", "fakeon", "fakeone", "fakeone ", "fakeone 1", "fakeone 12"];
  const filters = { rig: "", form: "", site: "", sure: false, dl: false };
  const answers = new Map(["", ...words].map((w) => [w, stand.rows({ kind: "measurement", tab: "all", words: w, filters })]));
  stand.rows = (ask) => answers.get(ask.words ?? "")!;
  const box = guide("find-search") as HTMLInputElement;
  const [taken, drawnIn]: [number[], number[]] = [[], []];
  for (let round = 0; round < 3; round++) {
    for (const w of ["", ...words]) {
      box.value = w;
      const start = performance.now();
      box.dispatchEvent(new InputEvent("input", { bubbles: true }));
      taken.push(performance.now() - start);
      await settled();
      void list().offsetHeight;
      drawnIn.push(performance.now() - start);
    }
  }
  const said = { key: round(p95(taken)), list: round(p95(drawnIn)), rows: rows().length };
  console.log(`speed: Find with ${COUNT} entries, a key press ${JSON.stringify(said)} (ms, 95 of 100)`);
  expect([said.key <= timeLimit(16), said.list <= timeLimit(100), said.rows < 40, said]).toEqual([true, true, true, said]);
});

test("speed: a list of 30,000 rows is first drawn and scrolls a step within a frame", async () => {
  await page.viewport(900, 720);
  const stand = new FindStand({ db: madeUp(COUNT), more: 1000 });
  const answer = stand.rows({ kind: "measurement", tab: "db", words: "", filters: { rig: "", form: "", site: "", sure: false, dl: false } });
  const finder = new Finder(() => {});
  const div = host();
  div.style.display = "flex";
  render(List, { target: div, props: { finder } });
  await nextFrame();
  const start = performance.now();
  flushSync(() => (finder.answer = answer));
  void list().offsetHeight;
  const first = performance.now() - start;
  await nextFrame();
  const [steps, jumps]: [number[], number[]] = [[], []];
  for (let i = 1; i <= 120; i++) {
    // (a turn of the wheel, and every tenth a jump, as the scroll bar dragged)
    const to = list().scrollTop + (i % 10 ? 100 : 100_000);
    const begun = performance.now();
    list().scrollTop = to;
    flushSync(() => list().dispatchEvent(new Event("scroll")));
    void list().offsetHeight;
    (i % 10 ? steps : jumps).push(performance.now() - begun);
    if (i % 10 === 0) await nextFrame();
  }
  const said = { first: round(first), step: round(p95(steps)), jump: round(p95(jumps)) };
  console.log(`speed: Find's list of ${COUNT} rows ${JSON.stringify(said)} (ms)`);
  expect([answer.lines.length, list().scrollTop > 1e6, said.first <= timeLimit(100), said.step <= timeLimit(16), said.jump <= timeLimit(16), said]).toEqual([COUNT, true, true, true, true, said]);
});
