// All results as Edge lays it out: its grid's shade, its table's headings and rows whole at each size. Ported from
// tests\eq_screen\test_all_results.py (names kept); its words and what it does: tests\results.

import { afterEach, expect, test } from "vitest";
import { listen } from "@tauri-apps/api/event";
import { commands, userEvent } from "vitest/browser";
import Window from "../../../src/screens/results/Window.svelte";
import type { Given } from "../../../src/screens/results/results";
import { EIGHTEEN, NINE_BY_SIX, result, run } from "../../results/given";
import { RUN } from "../../others/seen";
import { computed, drawn, hexOf, windowColour } from "../drawn";
import { all, closed, openWindow, problems, q, rect, size, still } from "../others/laid";

afterEach(closed);

const BOXES = ".grid-box, .grid-box *, .table-box, .table-box *";
const open = (given: Given, width = 940, height = 720) =>
  openWindow(Window, { win_args: () => given as never, win_tell: null, win_close: null, help_hover: null }, width, height);
const fill = (el: Element) => hexOf(drawn(getComputedStyle(el).backgroundColor, windowColour()));
const cells = () => all(".grid tbody td button");
const heads = () => all(".table th");

test("all results: opens within a laptop's screen at 150 % and 175 % (above the taskbar, its smallest size too), its parts not squeezed; on a big screen as before (720 high, its smallest 720 x 560)", async () => {
  // (the window's own sizes are Rust's: rust\app\src\rules.rs)
  const bad: Record<string, unknown> = {};
  for (const [name, given] of Object.entries({ RUN, NINE_BY_SIX: run(NINE_BY_SIX), many: run(Array.from({ length: 60 }, (_, i) => result(i, { rows: i % 9, rms: i / 100 }))) })) {
    await open(given);
    for (const [w, h] of [[940, 720], [940, 640], [940, 537], [720, 560], [720, 537]]) {
      await size(w, h);
      // (three rows of the table or more, and five of the grid)
      const room = [rect(q(".table-box")).height >= 140, rect(q(".grid-box")).height >= 200];
      if (problems(BOXES).length || room.includes(false)) bad[`${name} ${w} x ${h}`] = [problems(BOXES), rect(q(".table-box")).height, rect(q(".grid-box")).height];
    }
    await closed();
  }
  expect(bad).toEqual({});
});

test("all results: a window whose contents are long in coming is looked at once it has drawn them (the test looked at an empty one on a busy PC)", async () => {
  const late = () => new Promise((r) => setTimeout(() => r(RUN), 200));
  await openWindow(Window, { win_args: late as never, win_tell: null, win_close: null, help_hover: null }, 940, 720);
  expect(all(".table tbody tr").length).toBeGreaterThan(0);
});

test("all results: opened, its whole grid is in sight when the screen has room (nine filter counts by six Q limits scrolled sideways)", async () => {
  // (the width that the page asks for: Rust gives it, at most 90 % of the screen's, tests\e2e\results.test.mts)
  const asked: number[] = [];
  const opened = async (given: Given) => {
    asked.length = 0;
    const args = async () => {
      await listen<number>("results-width", (e) => void asked.push(e.payload));
      return given as never;
    };
    await openWindow(Window, { win_args: args, win_tell: null, win_close: null, help_hover: null }, 940, 720);
    await expect.poll(() => all(".table tbody tr").length).toBe(given.results.length);
    await still();
    return [...asked];
  };
  const sideways = () => q(".grid-box").scrollWidth - q(".grid-box").clientWidth;
  const wide = await opened(run(NINE_BY_SIX));
  expect([wide.length, wide[0] > 940, wide[0] < 1300, sideways() > 0]).toEqual([1, true, true, true]);
  await size(wide[0], 720);
  expect([sideways(), all(".grid tbody th").map((t) => t.textContent).filter((_, i) => i % 8 === 0)]).toEqual([0, ["2 filters", "up to 10 filters"]]);
  // (the result shown is in bold: whichever it is, the grid stays whole)
  for (const cell of cells().slice(-6)) {
    await userEvent.click(cell);
    expect(sideways()).toBe(0);
  }
  await closed();
  expect(await opened(RUN)).toEqual([]);
});

test("all results: a cell that sounds the same as the target is shaded in the theme's colour for “good” (the others not), light and dark: taken as it's drawn, so it follows the theme", async () => {
  await open(RUN);
  const shades = [];
  for (const scheme of ["light", "dark"] as const) {
    await commands.colorScheme(scheme);
    await still();
    const good = cells().filter((c) => c.matches(".same"));
    shades.push(hexOf(drawn(computed("var(--pill)"))));
    expect([new Set(good.map(fill)), new Set(cells().filter((c) => !good.includes(c)).map(fill))]).toEqual([
      new Set([shades.at(-1)]),
      new Set([hexOf(drawn(windowColour()))]),
    ]);
  }
  expect(shades).toEqual(["#dff6dd", "#393d1b"]);
});

test("all results: in Windows' contrast themes, which have no colour for “good”, such a cell is marked in Windows' highlight instead (it vanished)", async () => {
  await open(RUN);
  await commands.forcedColors(true);
  await still();
  const good = cells().filter((c) => c.matches(".same"));
  expect([good.length, new Set(good.map(fill)), new Set(good.map((c) => hexOf(drawn(getComputedStyle(c).color))))]).toEqual([
    9,
    new Set([hexOf(drawn(computed("Highlight")))]),
    new Set([hexOf(drawn(computed("HighlightText", "color")))]),
  ]);
});

test("all results: the grid's corner is drawn as its headings (the card's colour), not a grey block", async () => {
  await open(RUN);
  expect(fill(q(".grid thead td"))).toBe(fill(q(".grid thead th")));
});

test("all results: each heading of the table is drawn whole at 780 px and at the window's smallest size (as wide as in a very wide window); the column that the table is sorted by has room for its arrow beside its heading", async () => {
  await open(run(EIGHTEEN, { mode: "site_sweep" }), 1600, 720);
  const wide = heads().map((h) => rect(q(".head", h) ?? h).width);
  for (const [w, h] of [[780, 720], [720, 560]]) {
    await size(w, h);
    const whole = heads().map((th, i) => th.scrollWidth <= th.clientWidth && (!q(".head", th) || Math.abs(rect(q(".head", th)).width - wide[i]) < 1));
    expect(whole).toEqual(heads().map(() => true));
    // (sorted by each column in turn, its arrow in its own column, over no word)
    for (const th of heads().filter((t) => q(".head", t))) {
      await userEvent.click(q(".head", th));
      const arrow = rect(q(".arrow", th));
      const words = document.createRange();
      words.selectNodeContents(q(".head", th).firstChild!);
      const text = words.getBoundingClientRect();
      const beside = arrow.left >= text.right - 0.5 || arrow.right <= text.left + 0.5;
      expect([getComputedStyle(q(".arrow", th)).visibility, arrow.left >= rect(th).left && arrow.right <= rect(th).right, beside]).toEqual(["visible", true, true]);
    }
  }
});

test("all results: the grid's rows say “1 filter”, “2 filters”; its columns never narrower than their numbers (in bold, as the one shown)", async () => {
  for (const [w, h] of [[940, 720], [720, 560]]) {
    await open(run(NINE_BY_SIX.map((r) => ({ ...r, low_shelf: false, n_filters: r.rows as number }))), w, h);
    expect(all(".grid tbody th").slice(0, 2).map((t) => t.textContent)).toEqual(["1 filter", "2 filters"]);
    for (const cell of cells().slice(0, 12)) await userEvent.click(cell, { force: true });
    expect([...cells(), ...all(".grid th")].filter((c) => c.scrollWidth > c.clientWidth).map((c) => c.textContent)).toEqual([]);
    await closed();
  }
});

test("all results: in a narrow window a wide grid scrolls sideways, its last row whole above the scroll bar (the bar covered it)", async () => {
  await open(run(NINE_BY_SIX), 720, 900);
  const box = q(".grid-box");
  box.scrollTo(box.scrollWidth, box.scrollHeight);
  await still();
  const [last, name] = [rect(cells().at(-1)!), rect(all(".grid tbody th").at(-1)!)];
  const edge = rect(box);
  expect([box.scrollWidth > box.clientWidth, last.bottom <= edge.top + box.clientHeight + 0.5, last.right <= edge.left + box.clientWidth + 0.5]).toEqual([true, true, true]);
  // (its rows' names and its headings stay in sight)
  expect([name.left, rect(all(".grid thead th").at(-1)!).top]).toEqual([edge.left, edge.top]);
});

test("all results: the grid and the table in Windows 11's table look, as Profiles and Run several: no grid lines, each heading at the left over its words, the grid's rows told apart by a line under each in the theme's colour for lines (light and dark), the table's by their shade", async () => {
  // (demo J's look: numbers with a sign stand at the right, their headings over them, and the table's rows are told
  // apart by their room, the one at the pointer and the one shown by their shade)
  await open(RUN);
  const start = (el: Element) => {
    const words = document.createRange();
    words.selectNodeContents(el);
    return words.getBoundingClientRect();
  };
  const row = all(".table tbody tr")[1];
  heads().forEach((h, i) => {
    const [head, cell] = [start((q(".head", h) ?? h).firstChild!.parentElement!.firstChild as never), start(row.children[i])];
    if (h.matches(".num")) expect(Math.abs(head.right - cell.right)).toBeLessThan(1.5);
    else expect(Math.abs(head.left - cell.left)).toBeLessThan(1.5);
  });
  for (const scheme of ["light", "dark"] as const) {
    await commands.colorScheme(scheme);
    await still();
    const lines = new Set(all(".grid tbody td, .grid tbody th").map((c) => {
      const look = getComputedStyle(c);
      return [look.borderBottomWidth, hexOf(drawn(look.borderBottomColor, windowColour())), look.borderLeftWidth, look.borderRightWidth].join(" ");
    }));
    expect(lines).toEqual(new Set([`1px ${hexOf(drawn(computed("var(--line)"), windowColour()))} 0px 0px`]));
    await userEvent.hover(row);
    const plain = all(".table tbody tr")[3];
    expect([fill(row.children[0]) !== fill(plain.children[0]), fill(q(".table tr.selected td"))]).toEqual([true, hexOf(drawn(computed("var(--tint)"), windowColour()))]);
  }
});

test("all results: its columns are as wide as the new rows need when the table is made again", async () => {
  await open(RUN, 720, 560);
  const cut = () => all(".table td").filter((c) => c.scrollWidth > c.clientWidth).length;
  const before = cut();
  await userEvent.click(all(".table .head").at(-1)!);
  await still();
  expect([before, cut(), q(".table-box").scrollWidth <= q(".table-box").clientWidth]).toEqual([0, 0, true]);
});
