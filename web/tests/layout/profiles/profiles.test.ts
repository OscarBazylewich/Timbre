// Profiles as Edge lays it out (src\screens\main\profiles): the columns' widths, what fits at the window's smallest
// size and on a laptop's screen, and a name typed in its place. Ported from tests\ui\test_screens_fit.py and
// test_profiles_screen.py. Renamed because demo I has no symbols beside a button's words: "profiles: the table as
// Windows 11 draws one (…), no column's words cut, and Windows 11's symbols beside its buttons' words".

import { cleanup } from "@testing-library/svelte";
import { afterEach, beforeEach, expect, test } from "vitest";
import { page, userEvent } from "vitest/browser";
import { standInOff } from "../../../src/lib/api/mock";
import { Stand } from "../../devices/stand";
import { nextFrame } from "../drawn";
import { LONG, SIZES, at, problems, rect } from "../devices/screen";

let stand: Stand;
beforeEach(() => {
  stand = new Stand();
});
afterEach(async () => {
  cleanup();
  standInOff();
  document.body.querySelectorAll(":scope > div").forEach((d) => d.remove());
  await page.viewport(1040, 760);
});

const cell = (row: HTMLElement, i: number) => row.querySelectorAll("td")[i];
const lines = (el: Element) => {
  const words = document.createRange();
  words.selectNodeContents(el);
  return new Set([...words.getClientRects()].map((r) => Math.round(r.top))).size;
};
const isCut = (el: Element) => [el, ...el.querySelectorAll("*")].some((x) => x.scrollWidth > x.clientWidth + 1 && x.clientWidth > 0);

test("profiles: with a profile used by many devices, “Used by” takes at most 30 % of the table, the Name column keeps 150 px or more at the window's smallest width, the table needs no sideways scroll bar, and the cell's tooltip has all the devices", async () => {
  stand.profiles.push({ id: "long", name: LONG, line: "10 filters, pre-amp -12.65 dB", missing: true });
  for (const [i, d] of stand.devices.entries()) {
    d.nickname = `A long name for this device to fill the column ${i}`;
    d.profiles = ["p1", "long"];
  }
  const all = stand.table().find((r) => r.id === "p1")!.used_by;
  expect(all.split("A long name").length).toBe(4);
  const seen: unknown[] = [];
  for (const size of SIZES) {
    const w = await at("profiles", stand, size);
    const row = w.all("tbody tr").find((r) => r.textContent!.includes("EarPods"))!;
    const table = rect(w.q("table")).width;
    const used = cell(row, 2);
    await userEvent.hover(used.querySelector(".cut")!);
    await expect.poll(() => document.querySelector("[data-tooltip]:not([hidden])")?.textContent).toBe(all);
    seen.push({
      used: rect(used).width <= table * 0.3 + 1,
      says: rect(used).width >= 72,
      name: rect(cell(row, 0)).width >= 150,
      // (one line, and "(file missing)" under it)
      eq: w.all("td.eq").some((c) => isCut(c) || lines(c) > (c.textContent!.includes("missing") ? 2 : 1)),
      problems: problems(w.q(".profiles")),
    });
    cleanup();
  }
  expect(seen).toEqual(SIZES.map(() => ({ used: true, says: true, name: true, eq: false, problems: [] })));
});

test("profiles: the table as Windows 11 draws one (headings at the left, no grid, rows of 36 px), no column's words cut", async () => {
  const w = await at("profiles", stand, [1040, 760]);
  const rows = w.all("tbody tr");
  const heads = w.all("th");
  expect({
    cut: w.all("th, td").filter((c) => !c.matches(".tools") && isCut(c)).map((c) => c.textContent),
    heights: rows.every((r) => rect(r).height >= 36),
    // (each heading over its column's words)
    left: heads.slice(0, 4).map((h, i) => Math.abs(rect(h).left - rect(cell(rows[0], i)).left) < 1),
    grid: rows.flatMap((r) => [...r.querySelectorAll("td")]).some((c) => parseFloat(getComputedStyle(c).borderRightWidth) > 0),
  }).toEqual({ cut: [], heights: true, left: [true, true, true, true], grid: false });
});

test("profiles: with many profiles the table scrolls under its headings and the buttons above; ↓ and End bring the chosen row in view, not under the headings", async () => {
  for (let i = 1; i <= 40; i++) stand.profiles.push({ id: `m${i}`, name: `Many ${i}` });
  const w = await at("profiles", stand, SIZES[0]);
  w.by("prof-table").focus();
  const inView = () => {
    const [r, head, wrap] = [rect(w.q("tr.selected")), rect(w.q("th")), rect(w.q(".table-wrap"))];
    return [w.q("tr.selected td").textContent!.trim(), r.top >= head.bottom - 1, r.bottom <= wrap.bottom + 1];
  };
  const seen: unknown[] = [];
  for (const key of ["{End}", "{Home}", "{End}{ArrowUp>30/}"]) {
    await userEvent.keyboard(key);
    await nextFrame();
    seen.push(inView());
  }
  const head = rect(w.q("th"));
  expect([seen, Math.round(head.top - rect(w.q(".table-wrap")).top), rect(w.by("prof-import")).top > 0]).toEqual([
    [["Samson", true, true], ["Buds", true, true], ["Many 11", true, true]],
    0,
    true,
  ]);
});

test("profiles: a name typed in its place stays where the name was, inside its column, and the row keeps its height", async () => {
  const w = await at("profiles", stand, SIZES[0]);
  const row = w.all("tbody tr")[1];
  const before = [rect(row.querySelector("[data-name] .cut")!).left, rect(row).height];
  await userEvent.dblClick(row.querySelector("[data-name] .cut")!);
  await nextFrame();
  const input = w.by("prof-name") as HTMLInputElement;
  const s = getComputedStyle(input);
  expect(rect(input).left).toBeGreaterThanOrEqual(rect(w.q(".table-wrap")).left); // (its ring isn't cut)
  const words = rect(input).left + parseFloat(s.paddingLeft) + parseFloat(s.borderLeftWidth);
  expect([Math.abs(words - before[0]) <= 1.5, rect(row).height, rect(input).right <= rect(cell(row, 1)).left, document.activeElement === input]).toEqual([
    true,
    before[1],
    true,
    true,
  ]);
});

test("profiles: an empty table keeps its headings in one row, and its line is in the middle under them", async () => {
  stand.profiles = [];
  const w = await at("profiles", stand, SIZES[0]);
  const tops = new Set(w.all("th").map((h) => Math.round(rect(h).top)));
  const [wrap, line] = [rect(w.q(".table-wrap")), rect(w.q("[data-empty]"))];
  expect([tops.size, line.left >= wrap.left && line.right <= wrap.right, line.bottom > rect(w.q("thead")).bottom, problems(w.q(".profiles"))]).toEqual([
    1,
    true,
    true,
    [],
  ]);
});
