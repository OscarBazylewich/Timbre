// All results with a made-up run (given.ts): the grid's cells and rows, the table, its sort, and what a click does.
// Ported from tests\eq_screen\test_all_results.py, test_band_counts.py and test_run_and_result.py (names kept). How it
// is laid out: tests\layout\results.

import { fireEvent, render } from "@testing-library/svelte";
import { expect, test } from "vitest";
import { also, called, cmdError, conventionProblems } from "../kit";
import { gridOf, sortedBy, tableOf, tried, type Given } from "../../src/screens/results/results";
import Window from "../../src/screens/results/Window.svelte";
import { settled } from "../find/stand";
import { EIGHTEEN, NINE_BY_SIX, result, run } from "./given";

const all = <T extends HTMLElement = HTMLElement>(s: string) => [...document.querySelectorAll<T>(s)];
const said = (el: Element | null | undefined) => (el?.textContent ?? "").trim();
const cells = () => all<HTMLButtonElement>(".grid tbody td button");
const gridRows = () => all(".grid tbody th").map(said);
const rows = () => all(".table tbody tr");
const column = (title: string) => {
  const at = all(".table th").findIndex((th) => said(th) === title);
  return rows().map((r) => said(r.children[at]));
};
const heading = (title: string) => all<HTMLButtonElement>(".table th button").find((b) => said(b) === title)!;
const sorted = () => all(".table th").filter((th) => th.ariaSort).map((th) => [said(th), th.ariaSort]);
const asks = (name: string) => called().filter((c) => c.name === name).map((c) => c.args);

async function open(given: Given) {
  also({ win_args: () => given as never, win_tell: null, win_close: null, help_hover: null });
  const page = render(Window);
  await settled();
  return page;
}

test("all results: every result listed, the grid's cells by filter count and max Q (the best per cell), a click shows one (and marks it), the table sorts by value", async () => {
  const { container } = await open(run(EIGHTEEN));
  expect([gridRows(), all(".grid thead th").map(said), rows().length]).toEqual([
    ["4 filters", "6 filters", "8 filters"],
    ["Maximum Q 2", "Maximum Q 4", "Maximum Q 6"],
    18,
  ]);
  // (their names for a screen reader)
  expect(all("table").map((t) => t.ariaLabel)).toEqual(["Error by filter count and maximum Q", "All results"]);
  expect(cells().map((b) => said(b).split(" ")[0])).toEqual(["0.24", "0.25", "0.25", "0.22", "0.23", "0.23", "0.20", "0.21", "0.21"]);
  await fireEvent.click(cells()[2]);
  expect(asks("win_tell")).toEqual([{ to: "main", message: { type: "ShowResult", run: run(EIGHTEEN).run, id: 460 } }]);
  expect(cells().filter((b) => b.classList.contains("shown"))).toEqual([cells()[2]]);
  expect(rows().filter((r) => r.classList.contains("selected")).map((r) => said(r.children[0]))).toEqual(["0.252"]);
  await fireEvent.click(heading("Filters"));
  await fireEvent.click(heading("Filters"));
  expect(column("Filters")).toEqual([8, 6, 4].flatMap((n) => Array(6).fill(String(n))));
  // (its window stays)
  expect(asks("win_close")).toEqual([]);
  expect(conventionProblems(container)).toEqual([]);
});

test("all results: a sort chosen by a click on a heading stays after a click on a row (the table sorted itself by the error again); a window opened again starts with the lowest error first", async () => {
  const given = run([4, 6, 8].flatMap((n) => [2, 4].map((q) => result(n * 10 + q, { n_filters: n, q_max: q, rms: 0.1 * (9 - n) + q / 1000 }))));
  const { unmount } = await open(given);
  expect(sorted()).toEqual([["Error (dB)", "ascending"]]);
  await fireEvent.click(heading("Filters"));
  await fireEvent.click(heading("Filters"));
  await fireEvent.click(rows()[4]);
  expect([sorted(), column("Filters"), asks("win_tell")]).toEqual([
    [["Filters", "descending"]],
    ["8", "8", "6", "6", "4", "4"],
    [{ to: "main", message: { type: "ShowResult", run: given.run, id: 42 } }],
  ]);
  unmount();
  await open(given);
  expect([sorted(), column("Error (dB)")]).toEqual([
    [["Error (dB)", "ascending"]],
    [...column("Error (dB)")].sort((a, b) => parseFloat(a) - parseFloat(b)),
  ]);
});

test("all results: the only gray line is “Click a result to show it in Your result”; under the grid there is no note (it told the lowest error, the highlighted cells and “up to … filters”)", async () => {
  await open(run([1, 2].flatMap((n) => [2, 4].map((q) => result(n * 10 + q, { n_filters: n, rows: n, q_max: q })))));
  expect([all("p.muted").map(said), all(".grid").length, gridRows()]).toEqual([
    ["Click a result to show it in Your result"],
    1,
    ["1 filter", "2 filters"],
  ]);
});

test("a cell that sounds the same as the target is marked, by the run's own limit or 0.25 dB", async () => {
  const two = [result(1, { ear: 0.25, q_max: 1 }), result(2, { ear: 0.26, q_max: 2 }), result(3, { ear: undefined, q_max: 3 })];
  const marked = (given: Given) => gridOf(given)!.rows[0].cells.map((c) => c?.same);
  expect([marked(run(two)), marked(run(two, { ear_db: null })), marked(run(two, { ear_db: 0.3 }))]).toEqual([
    [true, false, false],
    [true, false, false],
    [true, true, false],
  ]);
});

test("all results: the grid's rows say how many filters their results have, as the result card does (grouped by the filters the run added, shelves and yours aside, they said “9 filters” for results of 10 and a Retry's row “0 filters”); which results share a row is as before", () => {
  const runs = {
    "a shelf with each": [1, 2].flatMap((n) => [2, 4].map((q) => result(n * 10 + q, { rows: n, n_filters: n + 1, q_max: q, low_shelf: true }))),
    "a Retry": [2, 4].map((q) => result(q, { rows: 0, n_filters: 10, q_max: q, yours: 10, keep: false })),
    "a filter left out of one": [2, 4].map((q) => result(q, { rows: 9, n_filters: q === 2 ? 10 : 9, q_max: q, low_shelf: true })),
  };
  const words = Object.fromEntries(Object.entries(runs).map(([name, rs]) => [name, gridOf(run(rs))!.rows.map((r) => r.words)]));
  expect(words).toEqual({
    "a shelf with each": ["2 filters", "3 filters"],
    "a Retry": ["10 filters"],
    "a filter left out of one": ["up to 10 filters"],
  });
});

test("all results: Best fit's rows say how many filters the run tried, different for every row (“6 filters”, then “up to 7 filters” … “up to 10 filters” where a result kept fewer; they read “6–7 filters” … “6–10 filters”, alike), never fewer than a result there has; a cell whose result kept fewer says its own count (“· 6f”), as the website sweep's cells do", () => {
  const rs = [5, 6, 7, 8, 9].flatMap((n) =>
    [1, 2].map((q) => result(n * 10 + q, { rows: n, n_filters: q === 1 && n >= 6 ? 6 : n + 1, q_max: q, low_shelf: true, max_boost: 5 })),
  );
  const grid = gridOf(run(rs))!;
  expect(grid.rows.map((r) => r.words)).toEqual(["6 filters", "up to 7 filters", "up to 8 filters", "up to 9 filters", "up to 10 filters"]);
  expect(grid.rows.map((r) => r.cells.map((c) => c?.about))).toEqual([
    ["maximum +5.0", "maximum +5.0"],
    ...Array(4).fill(["maximum +5.0 · 6f", "maximum +5.0"]),
  ]);
});

test("all results: how many filters a result tried, asked of the window or of the class: its rows, shelves and your filters", () => {
  expect(tried(result(1, { rows: 4, low_shelf: true, high_shelf: false, yours: 1 }))).toBe(6);
});

test("all results: the table's Rows column shows only for the website's methods, its filter rows (for Best fit it showed the run's own count of the filters it added: “1” for a result of 2 filters, nothing for a Retry)", async () => {
  const rs = [1, 2].map((n) => result(n, { rows: n, n_filters: n + 1, q_max: 2, freq_high: 10000 }));
  const { unmount } = await open(run(rs));
  expect(all(".table th").map(said)).toEqual(["Error (dB)", "Filters", "Range", "Gain", "Maximum Q", "Maximum gain", "Pre-amp"]);
  unmount();
  await open(run(rs, { mode: "site_sweep", run: 3 }));
  expect([said(all("h2")[0]), column("Rows"), column("Range")]).toEqual([
    "Error by filter rows and maximum Q (#3)",
    ["1", "2"],
    ["20–10000", "20–10000"],
  ]);
  expect(cells().map(said)).toEqual(["0.50  (10k · 2f)", "0.50  (10k · 3f)"]);
});

test("all results: a row of the website's grid says its number of filter rows", () => {
  const grid = gridOf(run([1, 2].map((n) => result(n, { rows: n })), { mode: "site_sweep" }))!;
  expect(grid.rows.map((r) => r.words)).toEqual(["1 row", "2 rows"]);
});

test("all results: a run of a graphic EQ's band counts shows no error grid (each count has its own Q) and no Range column (its bands are fixed), and the table has a row for each of the 5 results, the pick marked, the slider range without decimals", async () => {
  const counts = [5, 7, 10, 15, 31];
  const rs = counts.map((n, i) => result(i, { engine: "graphic", n_filters: n, rms: 1 / n, q_max: n / 7, gain_min: -12.0, gain_max: 12.0 }));
  await open(run(rs, { pick: 2 }));
  expect([all(".grid, h2").length, column("Filters").map(Number).sort((a, b) => a - b), new Set(column("Gain"))]).toEqual([
    0,
    counts,
    new Set(["-12 to 12"]),
  ]);
  expect(all(".table th").map(said)).not.toContain("Range");
  expect(column("Error (dB)").filter((w) => w.includes("✓ recommended"))).toEqual(["0.100  ✓ recommended"]);
});

test("result: the app's pick has one word, “recommended”, in the title, Number of filters and All results…", async () => {
  // (the title and Number of filters: tests\eq-result\card.test.ts)
  await open(run([result(1, { rms: 0.123456 }), result(2, { rms: 0.2 })], { pick: 2 }));
  expect(column("Error (dB)")).toEqual(["0.123", "0.200  ✓ recommended"]);
});

test("all results: a run of more results than the table lists says that the lowest errors are listed; a run that fits says nothing", async () => {
  const many = (n: number) => Array.from({ length: n }, (_, i) => result(i, { rms: (n - i) / 1000, n_filters: i % 7 }));
  const { unmount } = await open(run(many(500)));
  expect([all("p.muted").length, rows().length]).toEqual([1, 500]);
  unmount();
  await open(run(many(520)));
  expect([all("p.muted").map(said)[1], rows().length, column("Error (dB)").at(-1)]).toEqual([
    "The 500 lowest errors are listed",
    500,
    "0.500",
  ]);
  // (sorted another way, it is the same 500)
  await fireEvent.click(heading("Filters"));
  expect(Math.max(...column("Error (dB)").map(parseFloat))).toBe(0.5);
});

test("the table's cells as today's: +5.8, a pre-amp rounded down to 0.1 dB, nothing where a result has none; those go last in every order", async () => {
  const rs = [
    result(1, { rms: 0.3, preamp: -6.63, max_boost: 0 }),
    result(2, { rms: 0.1, preamp: null, freq_low: undefined, gain_min: undefined, q_max: undefined }),
    result(3, { rms: 0.2, preamp: -0.04, q_max: 1.41 }),
  ];
  await open(run(rs));
  expect([column("Pre-amp"), column("Maximum gain"), column("Range"), column("Gain"), column("Maximum Q")]).toEqual([
    ["", "-0.1", "-6.7"],
    ["+5.8", "+5.8", "+0.0"],
    ["", "20–19000", "20–19000"],
    ["", "-12 to 12", "-12 to 12"],
    ["", "1.41", "2"],
  ]);
  const by = (down: boolean) => tableOf(run(rs), { key: "preamp", down }).map((r) => r.id);
  expect([by(false), by(true)]).toEqual([[1, 3, 2], [3, 1, 2]]);
  expect(sortedBy({ key: "rms", down: false }, "q_max")).toEqual({ key: "q_max", down: false });
});

test("a cell with no result does nothing; a result that Make an EQ isn't told of stays as it was, and why is said", async () => {
  const given = run([result(1, { rows: 4, q_max: 2, rms: 0.1 }), result(2, { rows: 5, q_max: 3 })]);
  await open(given);
  const none = all(".grid .none");
  expect(none.map(said)).toEqual(["–", "–"]);
  await fireEvent.click(none[0]);
  expect(asks("win_tell")).toEqual([]);
  also({
    win_tell: () => {
      throw cmdError("words", "The main window is closed");
    },
  });
  await fireEvent.click(cells()[1]);
  await settled();
  expect([said(all("dialog p")[0]), said(all(".table .selected")[0]?.children[0])]).toEqual([
    "The main window is closed",
    "0.100  ✓ recommended",
  ]);
});

test("ui: Enter in All results presses nothing, and Esc closes it", async () => {
  await open(run(NINE_BY_SIX));
  const down = (key: string) => fireEvent.keyDown(document.activeElement!, { key });
  await down("Enter");
  expect([asks("win_tell"), asks("win_close")]).toEqual([[], []]);
  await down("Escape");
  expect(asks("win_close")).toEqual([{}]);
});
