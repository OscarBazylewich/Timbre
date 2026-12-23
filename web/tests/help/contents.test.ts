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
import { OURS, PY, type Shown } from "./fixture";

afterEach(() => cleanup());

/** A page's words as plain text, a line for each heading, paragraph and bullet (as QTextBrowser's toPlainText). */
function pageLines(root: ParentNode): string[] {
  return [...root.querySelectorAll("h2, h3, p, li")]
    .map((el) => (el.textContent ?? "").replace(/\s+/g, " ").trim())
    .filter(Boolean);
}

/** What shows, without this app's own entries. */
function shown(c: Contents): Shown {
  return { rows: c.rows().map((r) => r.id).filter((id) => !OURS.has(id)), open: c.openGroups(), current: c.current, page: c.page };
}
/** The entries a search found, without this app's own. */
const foundOf = (c: Contents) => c.found && c.found - c.rows().filter((r) => OURS.has(r.id)).length;

/** What 2.0 says otherwise (2026-12-22): an EQ's edits stay with it, so nothing waits for them any more; Equalizer APO's
 * way is Use on device; a control that Simple hides says so; what Select features shows on Simple; the blind test's button. */
const SIMPLE_HIDES = "“Other measurements of this model” below Measurement (Simple hides it: Settings › Features › Advanced)";
const REWORDED: [string, string][] = [
  [
    "Listen to the EQ. Click Save filters.",
    "Listen to the EQ. For Equalizer APO, click Use on device. The first time, also click Add AutoEQ Studio to APO on the Devices screen. For a different EQ app, click Save filters.",
  ],
  [
    "Equalizer APO: Click “Save filters”. Then add",
    "Equalizer APO: Click “Use on device” and select the device. The first time, also click “Add AutoEQ Studio to APO” on the Devices screen. Or click “Save filters”. Then add",
  ],
  ["“Other measurements of this model” below Measurement finds", `${SIMPLE_HIDES} finds`],
  ["Use “Other measurements of this model” below Measurement.", `Use ${SIMPLE_HIDES}.`],
  [
    "With Simple or Advanced, the window shows the features of that selection, and you cannot change them.",
    "With Simple, the window shows the features that Simple hides. With Advanced, it shows all of them. You cannot change them there.",
  ],
  [" Start begins it again. If the calculated EQ shown has edits, a profile starts only with Start.", " Start begins it again."],
  [" A calculated EQ shown stays in EQs that you made.", " A calculated EQ shown stays in EQs that you made, with its edits. Add filter in Your result adds a filter to the EQ shown."],
  // (the player's Stop is in the same bar: 2026-12-22)
  [" Stop shows the versions with their names again.", " End test shows the versions with their names again."],
  [
    "If your measurement comes from another rig, a line below the graph tells you. Rig change adjusts the target for that rig.",
    "If your measurement comes from another rig, Rig change adjusts the target for that rig. The target's name above the graph shows it, for example “Target (for the 5128)”.",
  ],
  [
    "The message tells you this. Rig change (below Measurement) disables it.",
    "The target's name above the graph is then only “Target”. Rig change (below Measurement) turns the change off.",
  ],
  [
    "If your measurement comes from such a database, the message below the graph gives its name.",
    "When the app uses it, the target's name above the graph has the name of the database.",
  ],
  [
    "A message below the graph tells you this. The app changes",
    "The target's name above the graph shows this, for example “Target (for the 5128)”. The app changes",
  ],
  [
    "Drag, paste or open a image there.",
    "Drag, paste or open an image there.",
  ],
  [
    "Select it as Your EQ app. Save filters writes its file to your Saved EQs folder (“Open the Saved EQs folder” in Your result).",
    "Select it as Your EQ app. For Equalizer APO, click Use on device. For other apps, Save filters writes the file to your Saved EQs folder (“Open the Saved EQs folder” in Your result).",
  ],
  [
    "In config.txt, the EQ of a different app is also active.",
    "In config.txt, the EQ of a different app is also on.",
  ],
  [
    "(its downloads folder).",
    "(its downloads folder). If you uninstall the app, your targets, measurements and saved EQs stay. The uninstaller asks if it also deletes the settings, History and downloaded curves.",
  ],
  [
    "Undo, adjacent to the message at the bottom, puts your settings back.",
    "Undo in the message puts your settings back.",
  ],
  [
    "Then the window shows Undo at the bottom.",
    "Then the message has Undo.",
  ],
  [
    "the names do not have an effect on the sound that you hear. Listen",
    "the names do not have an effect on the sound that you hear. The test leaves out an EQ that plays the same as another. Listen",
  ],
  [
    "The window has the Features list too: select Custom there to tick your own, or another selection to see what it shows.",
    "The window has the Features list too: select Custom there to tick your own.",
  ],
  [
    "↑ ↓ or the mouse wheel change the value by one step.",
    "↑ ↓ or the mouse wheel change the value by one step. After you type, the wheel scrolls the page until you click the box again.",
  ],
  // (Adjust is on the page, not in a window: 2026-12-22)
  [
    "Opens a window with the target adjustments. The graph of the page shows each change. If you cannot see the graph, a copy of it shows on the page.",
    "Opens the target adjustments under the Target row, and closes them again. The graph shows each change.",
  ],
  ["Value: how much (+ increases, − decreases).", "dB: how much (+ increases, − decreases)."],
  [
    "Hz and Q are gray while the value is 0, because they have no effect then. Below the Target row, the app shows the adjustments that you made.",
    "Hz and Q are gray while the dB value is 0, because they have no effect then. While the adjustments are closed, a line under the Target row shows the ones that you made.",
  ],
  ["Undo, adjacent to the message at the bottom of the window, sets", "Undo, in the message, sets"],
  ["Undo, adjacent to the message at the bottom of the window, undoes", "Undo, in the message, undoes"],
];
const GONE = [
  "If the calculated EQ shown has edits, it starts nothing, so the edits aren't lost. Use Add filter in Your result, or Undo all first. Add filter in Your result adds a filter to the EQ shown.",
  "The copy also shows while the Adjust the target window is open, if you cannot see the graph. Before you calculate an EQ, it shows the target and your measurement.",
];
const said = (page: readonly string[] | undefined) =>
  page?.filter((line) => !GONE.includes(line)).map((line) => REWORDED.reduce((s, [was, now]) => s.replace(was, now), line));

test("help: every page of Help says what 1.7.17's said, line for line, but for what 2.0 does otherwise (the start, All settings, each group, each entry, and a search with no result)", () => {
  const differ: string[] = [];
  const all = anchors().filter((a) => !OURS.has(a));
  const titles = [...OURS].map((id) => BY_ID.get(id)?.title);
  for (const a of all) {
    const { container } = render(HelpPage, { page: a, onEntry: () => {} });
    if (JSON.stringify(pageLines(container).filter((line) => !titles.includes(line))) !== JSON.stringify(said(PY.pages[a]))) differ.push(a);
    cleanup();
  }
  const { container } = render(HelpPage, { page: "start", noResults: true, onEntry: () => {} });
  expect({ pages: all.length, differ, none: pageLines(container) }).toEqual({
    pages: Object.keys(PY.pages).length,
    differ: [],
    none: [PY.ui.no_results],
  });
});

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

/** Where a key goes to one of this app's own entries, which come first there: [the steps' name, the step, the entry]. */
const TO_OURS: readonly (readonly [string, number, string])[] = [["a result's group closed in a search, Right", 4, "q-target"]];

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
      const ours = TO_OURS.find(([name, at]) => name === s.name && at === i)?.[2];
      want.push([s.name, i, ours ? { ...s.after[i], current: ours, page: ours } : s.after[i]]);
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

test("help: “which target” opens the question which target is best, which says to use one made for the type, and for the rig", () => {
  const pages = ["which target", "which target is best"].map((q) => {
    const c = new Contents();
    c.setSearch(q);
    return c.page;
  });
  const words = JSON.stringify(BY_ID.get("q-target")?.body);
  expect([pages, words.includes("made for your type: IEM or headphone"), words.includes("the rig of your measurement")]).toEqual([
    ["q-target", "q-target"],
    true,
    true,
  ]);
});

test("help: what people type when their EQ does nothing finds the question about it, whose page doesn't show the words added for the search", () => {
  const typed = [
    "EQ does nothing", "EQ doesn't work", "can't hear EQ", "no sound", "not working", "not playing", "won't apply",
    "restart Windows", "link", "profile missing",
  ];
  const missed = typed.filter((q) => {
    const c = new Contents();
    c.setSearch(q);
    return !c.rows().some((r) => r.id === "q-applies");
  });
  const { container } = render(HelpPage, { page: "q-applies", onEntry: () => {} });
  expect([missed, container.textContent?.includes("does nothing")]).toEqual([[], false]);
});

test("help: “quieter”, “too quiet”, “move my files” and “uninstall” find the question that answers them, whose page says what uninstalling does to your files", () => {
  const first = ["quieter", "too quiet", "move my files", "uninstall"].map((q) => {
    const c = new Contents();
    c.setSearch(q);
    return c.page;
  });
  const { container } = render(HelpPage, { page: "q-files", onEntry: () => {} });
  expect([first, container.textContent?.includes("your targets, measurements and saved EQs stay")]).toEqual([
    ["q-preamp", "q-preamp", "q-files", "q-files"],
    true,
  ]);
});

test("help: nothing says that a message below the graph tells of another rig (this app has none: the target's name above the graph shows the rig), nor calls an EQ active", () => {
  const texts = [...BY_ID.values()].flatMap((e) => e.body.flat());
  expect(texts.filter((t) => /(line|message) below the graph|EQ[^.]* is (also )?active/.test(t))).toEqual([]);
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
