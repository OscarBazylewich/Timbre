// Sources as Edge lays it out: what fits at the window's smallest size and on laptops at 150 % and 175 %, its table,
// its dialog and the Tab key. Ported from tests\eq_screen\test_sources.py (names kept).

import { cleanup, render } from "@testing-library/svelte";
import { afterEach, expect, test } from "vitest";
import { page, userEvent } from "vitest/browser";
import { standIn, standInOff } from "../../../src/lib/api/mock";
import Window from "../../../src/screens/sources/Window.svelte";
import { settled } from "../../find/stand";
import { SourcesStand } from "../../sources/stand";
import { nextFrame } from "../drawn";

afterEach(async () => {
  cleanup();
  standInOff();
  document.body.querySelectorAll(":scope > div").forEach((d) => d.remove());
  await page.viewport(1040, 760);
});

const all = (s: string) => [...document.querySelectorAll<HTMLElement>(s)];
const q = <T extends HTMLElement = HTMLElement>(s: string) => document.querySelector<T>(s) as T;
const guide = (name: string) => q(`[data-guide="${name}"]`);
const rect = (el: Element) => el.getBoundingClientRect();
const named = (el: Element) => (el as HTMLElement).dataset.guide ?? (el.className.toString() || el.tagName);
const still = async () => {
  await settled();
  await nextFrame();
  await nextFrame();
};

const MINE = ["https://a-website-with-a-long-name.example.org/headphones/graphs/of/every/year/", "https://mine.example.org/"];
const FOLDERS = ["D:\\Music\\Measurements", `C:\\Users\\you\\${"A folder with a long name\\".repeat(5)}Curves`, "%USERPROFILE%\\Curves", "E:\\Old", "F:\\Older"];

async function open(width = 760, height = 820, change: Partial<SourcesStand> = {}) {
  await page.viewport(width, height);
  const stand = new SourcesStand({
    settings: { databases: { off: [], extra: MINE, extra_off: [MINE[1]] }, library: { folders: FOLDERS } },
    ...change,
  });
  standIn(stand.handlers());
  const div = document.createElement("div");
  div.style.cssText = "position: fixed; inset: 0";
  document.body.append(div);
  render(Window, { target: div });
  for (let i = 0; i < 200 && !q(".s-row"); i++) await nextFrame();
  await still();
  return stand;
}

/** What is out of the window or cut without "…", and the controls that lie over each other. */
function problems(): string[] {
  const out: string[] = [];
  const seen = all(".sources *, dialog *").filter((el) => el.checkVisibility({ visibilityProperty: true }) && !el.closest("svg") && rect(el).width);
  for (const el of seen) {
    const r = rect(el);
    if (r.left < -0.5 || r.right > innerWidth + 0.5) out.push(`${named(el)}: out of the window`);
    const cuts = getComputedStyle(el);
    if (el.scrollWidth > el.clientWidth + 1 && el.clientWidth && cuts.overflowX !== "visible" && cuts.textOverflow !== "ellipsis") {
      out.push(`${named(el)}: ${el.scrollWidth} px in ${el.clientWidth}`);
    }
  }
  const scrolls = (el: Element) => el.closest(".s-list, .folder-list, dialog");
  const controls = seen.filter((el) => el.matches("button, .field, .num, .count") && !el.parentElement?.closest("button, .field, .tabs"));
  controls.forEach((a, i) => {
    for (const b of controls.slice(i + 1)) {
      // (a row half scrolled out of its list is cut there; a dialog lies over the window)
      if (scrolls(a) !== scrolls(b)) continue;
      const [m, n] = [rect(a), rect(b)];
      if (Math.min(m.right, n.right) - Math.max(m.left, n.left) > 0.5 && Math.min(m.bottom, n.bottom) - Math.max(m.top, n.top) > 0.5) {
        out.push(`${named(a)} over ${named(b)}`);
      }
    }
  });
  const foot = rect(q(".sources .win-foot"));
  if (foot.bottom > innerHeight + 0.5) out.push("the footer is out of the window");
  const table = q(".s-list");
  if (rect(table).height < 110 || rect(table).bottom > foot.top) out.push(`the databases have ${rect(table).height} px`);
  return out;
}

test("restyle: Sources fits a laptop's screen at 150 % and 175 % (its size and its smallest above the taskbar): nothing over another, and its bottom row (Update the lists, Open the downloads folder, Close) stays in sight; on a big screen it opens and shrinks as before, without scrolling", async () => {
  // (the window's own sizes are Rust's: rust\app\src\windows. No Close of its own: Windows' title bar has it)
  await open();
  const bad: Record<string, string[]> = {};
  for (const [w, h] of [[760, 820], [760, 640], [560, 640], [760, 537], [560, 537], [560, 700]]) {
    await page.viewport(w, h);
    await still();
    const found = problems();
    const page_ = q(".sources");
    if (page_.scrollHeight > page_.clientHeight) found.push("the page scrolls");
    if (found.length) bad[`${w} x ${h}`] = found;
  }
  // (with a message and its Undo in the last row)
  await page.viewport(560, 537);
  q(".s-row.cols .turn").click();
  await still();
  const said = q(".message-line .words");
  if (problems().length || said.scrollWidth > said.clientWidth) bad["with Undo"] = problems();
  expect([bad, said.textContent]).toEqual([{}, "Switched off “AutoEq (GitHub)”"]);
});

test("sources: a database's switches and numbers stand in columns, the groups' too", async () => {
  await open();
  const lefts = (s: string) => new Set(all(s).map((e) => Math.round(rect(e).left)));
  const rights = (s: string) => new Set(all(s).map((e) => Math.round(rect(e).right)));
  expect([lefts(".s-list .turn").size, rights(".s-list .num").size, rights(".head .num")]).toEqual([1, 1, rights(".s-list .num")]);
});

test("sources: offline, Add a database's empty list says so in its middle (UI-RULES 21)", async () => {
  await open(760, 820, { offline: true });
  guide("sources-add-database").click();
  await still();
  const [line, box] = [q("dialog [data-empty]"), q("dialog .box")];
  const text = document.createRange();
  text.selectNodeContents(line);
  const middle = (r: DOMRect) => r.top + r.height / 2;
  expect([line.textContent, Math.abs(middle(text.getBoundingClientRect()) - middle(rect(box))) <= 2]).toEqual([
    "Offline: untick Offline in Settings to browse squig.link's list",
    true,
  ]);
});

test("sources: Add a database fits the window at its smallest and on a laptop at 175 %", async () => {
  await open(560, 700);
  guide("sources-add-database").click();
  await still();
  const seen = [];
  for (const [w, h] of [[560, 700], [560, 537]]) {
    await page.viewport(w, h);
    await still();
    const [dialog, add] = [rect(q("dialog.win")), rect(guide("sources-add-button"))];
    seen.push([problems(), dialog.top >= 0 && dialog.bottom <= h, add.bottom <= dialog.bottom, q("dialog.win").scrollHeight <= q("dialog.win").clientHeight + 1]);
  }
  expect(seen).toEqual(Array(2).fill([[], true, true, true]));
});

test("sources: an open group has Windows 11's chevron pointing down (open at its top, as Help's contents), and a closed one a chevron pointing right", async () => {
  await open();
  const mark = () => rect(q(".s-row.group svg path, .s-row.group svg use, .s-row.group svg polyline"));
  const opened = mark();
  q(".s-row.group .title").click();
  await still();
  const closed = mark();
  expect([opened.width > opened.height, closed.width < closed.height]).toEqual([true, true]);
});

test("access: Tab goes round Sources' controls only: from Close to its first tab, This PC", async () => {
  // (no Close and no tabs now: from the last button on, Tab leaves the page. Each stop is a control)
  await open();
  guide("sources-remove-folder:0").focus();
  const stops = [];
  for (let i = 0; i < 40 && document.activeElement !== guide("sources-downloads"); i++) {
    await userEvent.tab();
    stops.push(document.activeElement as HTMLElement);
  }
  const wrong = stops.filter((s) => !s.closest("[data-guide]") || s.dataset.guide?.startsWith("sources-website"));
  expect([wrong.map(named), stops.at(-1) === guide("sources-downloads"), stops.includes(q(".s-list"))]).toEqual([[], true, true]);
});

test("sources: Add a database, closed, gives the focus back to its button, and Undo, which goes as it is pressed, to the list it came from", async () => {
  await open();
  await userEvent.click(guide("sources-add-database"));
  await still();
  await userEvent.keyboard("{Escape}");
  await still();
  const closed = document.activeElement === guide("sources-add-database");
  await userEvent.click(q("[data-guide^='sources-remove-folder']"));
  await still();
  const list = document.activeElement;
  await userEvent.click(q(".message-line .undo"));
  await still();
  expect([closed, list !== document.body, document.activeElement === list]).toEqual([true, true, true]);
});
