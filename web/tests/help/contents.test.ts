// Help's contents and pages (src\lib\help\contents.ts, HelpPage.svelte) against 1.7.17's HelpWindow on the same
// words (fixtures\python-help.json): every page line for line, and the contents and the page after each search and
// each entry gone to, in the order the recorder made them on one window (the groups' open state carries from one
// step to the next, as in 1.7.17). Then tests\ui\test_help.py's checks of the search and of going to an entry.

import { afterEach, expect, test } from "vitest";
import { cleanup, render } from "@testing-library/svelte";
import HelpPage from "../../src/lib/help/HelpPage.svelte";
import { Contents } from "../../src/lib/help/contents";
import { BY_ID, anchors } from "../../src/lib/help/data";
import eqAppsText from "../../../rust/eqset/data/eq_apps.json?raw";
import { PY, type Shown } from "./fixture";

afterEach(() => cleanup());

/** A page's words as plain text, a line for each heading, paragraph and bullet (as QTextBrowser's toPlainText). */
function pageLines(root: ParentNode): string[] {
  return [...root.querySelectorAll("h2, h3, p, li")]
    .map((el) => (el.textContent ?? "").replace(/\s+/g, " ").trim())
    .filter(Boolean);
}

function shown(c: Contents): Shown {
  return { rows: c.rows().map((r) => r.id), open: c.openGroups(), current: c.current, page: c.page };
}

/** What 2.0 says otherwise. An EQ's edits stay with it (2026-12-22), so nothing waits for them any more. */
const REWORDED: [string, string][] = [
  [" Start begins it again. If the calculated EQ shown has edits, a profile starts only with Start.", " Start begins it again."],
  [" A calculated EQ shown stays in EQs that you made.", " A calculated EQ shown stays in EQs that you made, with its edits. Add filter in Your result adds a filter to the EQ shown."],
  // (the player's Stop is in the same bar: 2026-12-22)
  [" Stop shows the versions with their names again.", " End test shows the versions with their names again."],
];
const GONE =
  "If the calculated EQ shown has edits, it starts nothing, so the edits aren't lost. Use Add filter in Your result, or Undo all first. Add filter in Your result adds a filter to the EQ shown.";
const said = (page: readonly string[] | undefined) =>
  page?.filter((line) => line !== GONE).map((line) => REWORDED.reduce((s, [was, now]) => s.replace(was, now), line));

test("help: every page of Help says what 1.7.17's said, line for line, but for what 2.0 does otherwise (the start, All settings, each group, each entry, and a search with no result)", () => {
  const differ: string[] = [];
  const all = anchors();
  for (const a of all) {
    const { container } = render(HelpPage, { page: a, onEntry: () => {} });
    if (JSON.stringify(pageLines(container)) !== JSON.stringify(said(PY.pages[a]))) differ.push(a);
    cleanup();
  }
  const { container } = render(HelpPage, { page: "start", noResults: true, onEntry: () => {} });
  expect({ pages: all.length, differ, none: pageLines(container) }).toEqual({
    pages: Object.keys(PY.pages).length,
    differ: [],
    none: [PY.ui.no_results],
  });
});

test("help: the contents and the page follow 1.7.17's for each search and each entry gone to (the rows in sight, the groups open, the current row, the page, the count found)", () => {
  const c = new Contents();
  const seen: unknown[] = [shown(c)];
  const want: unknown[] = [PY.first];
  for (const s of PY.searches) {
    c.setSearch("");
    c.showEntry(s.cleared ? "start" : (s.start ?? ""));
    c.setSearch(s.q);
    if (s.cleared) c.setSearch("");
    seen.push({ ...shown(c), q: s.q, ...(s.cleared ? {} : { found: c.found, noResults: c.noResults }) });
    want.push({ ...{ rows: s.rows, open: s.open, current: s.current, page: s.page }, q: s.q, ...(s.cleared ? {} : { found: s.found, noResults: s.no_results }) });
  }
  c.setSearch("zzzz qqqq");
  for (const g of PY.goes) {
    c.setSearch("");
    c.showEntry("start");
    c.setSearch(g.q);
    c.showEntry(g.entry);
    seen.push({ ...shown(c), search: c.search });
    want.push({ rows: g.rows, open: g.open, current: g.current, page: g.page, search: g.search });
  }
  expect(seen.length).toBe(1 + PY.searches.length + PY.goes.length);
  expect(seen).toEqual(want);
});

test("help: the contents' keys follow 1.7.17's while the current row is out of sight (its group closed, or a search hid it: it stays the current one), and with no current row (Tab into the contents makes the first row the current one, a click below the rows none)", () => {
  const seen: unknown[] = [];
  const want: unknown[] = [];
  for (const s of PY.keys) {
    const c = new Contents();
    for (const [i, [kind, arg = ""]] of s.steps.entries()) {
      if (kind === "entry") c.showEntry(arg);
      else if (kind === "search") c.setSearch(arg);
      else if (kind === "chevron") c.setGroupOpen(arg, !c.isOpen(arg));
      else if (kind === "click") {
        // (a row clicked: ContentsTree's choose)
        c.current = arg;
        c.choose(arg);
      } else if (kind === "tab") c.focusIn();
      else if (kind === "key") c.key(arg);
      // (click_empty: the focus a press of the pointer gives marks no row)
      seen.push([s.name, i, { ...shown(c), search: c.search }]);
      want.push([s.name, i, s.after[i]]);
    }
  }
  expect(seen.length).toBeGreaterThan(40);
  expect(seen).toEqual(want);
});

test("help: the search keeps the entries with every word; going to an entry clears a search that hid it and lights it", () => {
  const c = new Contents();
  c.setSearch("rig change database"); // ("rig change" alone is in 16 entries)
  const found = c.found;
  c.setSearch("zzzz qqqq");
  const none = c.noResults;
  c.setSearch("rig");
  c.showEntry("set-best-fit-filter-counts");
  expect([found > 0 && found < 15, none, c.search, c.page, c.current]).toEqual([
    true,
    true,
    "",
    "set-best-fit-filter-counts",
    "set-best-fit-filter-counts",
  ]);
});

test("help: a search with results after one without shows a result on the page (not “No results”), chosen in the contents", () => {
  const c = new Contents();
  c.showEntry("rig-tags");
  c.setSearch("zzzz qqqq");
  const none = c.noResults;
  c.setSearch("rig change database");
  const shownRow = c.rows().some((r) => r.id === c.current);
  expect([none, c.noResults, BY_ID.has(c.current ?? ""), shownRow, c.page === c.current]).toEqual([true, false, true, true, true]);
});

test("help: a search keeps the entry that was open on the page when it is one of the results", () => {
  const c = new Contents();
  c.showEntry("unit-conversion");
  c.setSearch("rig change");
  expect([c.page, c.current]).toEqual(["unit-conversion", "unit-conversion"]);
});

test("help: clearing the search closes the groups, but not the group of the entry on the page", () => {
  const c = new Contents();
  c.setSearch("filter");
  const now = c.page;
  c.setSearch("");
  const around: string[] = [];
  for (let p = c.rows().find((r) => r.id === now)?.parent; p; p = c.rows().find((r) => r.id === p)?.parent) around.push(p);
  const others = c.openGroups().filter((g) => !around.includes(g));
  expect({ entry: BY_ID.has(now), around: around.length > 0 && around.every((g) => c.isOpen(g)), others, page: c.page }).toEqual({
    entry: true,
    around: true,
    others: [],
    page: now,
  });
});

test("help: going to an entry opens its page once, and its row is the current one", () => {
  const c = new Contents();
  const before = c.shown;
  c.showEntry("set-best-fit-filter-counts");
  expect([c.shown - before, c.page, c.current]).toEqual([1, "set-best-fit-filter-counts", "set-best-fit-filter-counts"]);
});

test("help: the search finds the entry “Load the EQ in your EQ app” by the name of each app of the Your EQ app list, and a name that only this entry has shows the entry on the page", () => {
  const c = new Contents();
  const names = Object.values((JSON.parse(eqAppsText) as { apps: Record<string, { name: string }> }).apps).map((a) => a.name);
  const missed = names.filter((n) => {
    c.setSearch(n);
    return !c.rows().some((r) => r.id === "load-eq") || c.found < 1;
  });
  c.setSearch("Qudelix-T71"); // (a name that only this entry has: the page shows the entry)
  const { container } = render(HelpPage, { page: c.page, onEntry: () => {} });
  const shownNow = [c.found, c.page, pageLines(container).some((l) => l.includes("Qudelix-T71: In the PEQ of the Qudelix app"))];
  c.setSearch("");
  expect({ missed, count: names.length > 30, shownNow }).toEqual({ missed: [], count: true, shownNow: [1, "load-eq", true] });
});
