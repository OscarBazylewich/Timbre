// Help's contents and the page after each search and each entry gone to against 1.7.17's (fixtures\python-help.json), in
// the order the recorder made them on one window (the groups' open state carries from one step to the next, as in
// 1.7.17). A search finds letters inside words, so "studio", "auto" and "eq" found every entry with the app's old name:
// here the words have that name again.

import { expect, test, vi } from "vitest";
import { Contents } from "../../src/lib/help/contents";
import { OURS, PY, type Shown } from "./fixture";

vi.mock("../../src/lib/help/help-data.json?raw", async (original) => {
  const words = (await original<{ default: string }>()).default;
  const said = " If you had the app when its name was AutoEQ Studio, its folders keep that name.";
  return { default: words.replace(said, "").replaceAll("a Timbre", "an AutoEQ Studio").replaceAll("Timbre", "AutoEQ Studio") };
});

/** What shows, without this app's own entries. */
function shown(c: Contents): Shown {
  return { rows: c.rows().map((r) => r.id).filter((id) => !OURS.has(id)), open: c.openGroups(), current: c.current, page: c.page };
}
/** The entries a search found, without this app's own. */
const foundOf = (c: Contents) => c.found && c.found - c.rows().filter((r) => OURS.has(r.id)).length;

/** A search that finds one entry more here, first of its group: "How do you put the EQ into your app?" names Equalizer
 * APO now, so that search opens it. */
function wider(s: (typeof PY.searches)[number]): typeof s {
  if (s.q !== "Equalizer APO") return s;
  const rows = s.rows.flatMap((r) => (r === "questions" ? [r, "q-load"] : [r]));
  return { ...s, rows, current: "q-load", page: "q-load", found: (s.found ?? 0) + 1 };
}

test("help: the contents and the page follow 1.7.17's for each search and each entry gone to (the rows in sight, the groups open, the current row, the page, the count found)", () => {
  const c = new Contents();
  const seen: unknown[] = [shown(c)];
  const want: unknown[] = [PY.first];
  for (const s of PY.searches.map(wider)) {
    c.setSearch("");
    c.showEntry(s.cleared ? "start" : (s.start ?? ""));
    c.setSearch(s.q);
    if (s.cleared) c.setSearch("");
    seen.push({ ...shown(c), q: s.q, ...(s.cleared ? {} : { found: foundOf(c), noResults: c.noResults }) });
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
