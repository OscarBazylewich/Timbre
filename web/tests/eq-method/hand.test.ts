// Manual (test_by_hand.py, test_make_way.py and test_update_a_profile.py's checks of it, names kept): an EQ made by
// hand from each source, Add filter and Close.

import { fireEvent } from "@testing-library/svelte";
import { beforeEach, expect, test } from "vitest";
import type { EqFilter } from "../../src/lib/api/types/EqFilter.gen";
import type { EqText } from "../../src/lib/api/types/EqText.gen";
import { editingOf } from "../../src/screens/eq/filters/editing.svelte";
import { listenOf } from "../../src/screens/eq/listen/listen.svelte";
import { runsOf } from "../../src/screens/eq/method/runs.svelte";
import Result from "../../src/screens/eq/result/Result.svelte";
import { FILTERS, argsOf, box, count } from "../eq/fixture";
import { also, cmdError, dialogs } from "../kit";
import { RESULT, line, MethodStudio, openMethod, peak, profileEq, profileRow, settle, told, undo, type Opened, type Page } from "./fixture";
import { inSight } from "./sight";

const hand = { ui: { graph: { view: "abs", y: "auto", channels: false, hidden: [] }, make_way: "hand" } } as unknown as Opened["app"];
const NONE_FOUND = [
  "No filters found. Supported formats:",
  "• Equalizer APO lines (Filter 1: ON PK Fc 100 Hz Gain 3 dB Q 1)",
  "• Room EQ Wizard filters",
  "• Peace presets",
  "• One filter per line: frequency, gain, Q",
  "",
  "Only peaking and shelf filters are supported here.",
].join("\n");
const read = (filters: EqFilter[], left_out: string[] = []): EqText => ({ filters, preamp: null, left_out, format: "Equalizer APO" });

beforeEach(() => inSight());

const manual = (more: Opened = {}) => openMethod({ app: hand, ...more });
/** Your result too, which has Close. */
const withResult: Opened = { parts: { result: async () => ({ default: Result as never }) } };
/** A calculated EQ on the page, and Manual in front. */
async function calculated(): Promise<Page> {
  const w = await openMethod();
  runsOf(w.eq).finished(RESULT, false);
  w.way("Manual");
  await settle();
  return w;
}
async function paste(w: Page, text: string, name = ""): Promise<void> {
  await w.choose("hand-source", "Pasted filters");
  await fireEvent.input(w.guide("hand-paste-name")!, { target: { value: name } });
  await fireEvent.input(w.guide("hand-paste")!, { target: { value: text } });
  await w.click("hand-start");
}
const shown = (w: Page) => runsOf(w.eq).run;

test("by hand: Start empty puts an EQ of your own on the result card (titled By hand, no filter counts to choose from, a line saying how to add one, Listen there); Add filter adds one, the numbers and the name following", async () => {
  const w = await manual();
  await w.click("hand-start");
  expect(shown(w)).toMatchObject({ mode: "manual", n: 1, source: "from scratch", device: "HD 600" });
  expect(w.eq.shown!.filters).toEqual([]);
  expect(w.eq.pane).toBe("result");
  await w.click("hand-add");
  expect(w.eq.shown!.filters).toEqual([peak(1000, 0)]);
});

test("by hand: From an EQ file… reads a Room EQ Wizard export (its peak and its LS 12dB shelf, moved to its centre); the low-pass it can't have is said in a box; the source and its name follow", async () => {
  const w = await manual();
  const path = "C:\\Users\\you\\Documents\\KZ export.txt";
  dialogs.answer("open", path);
  also({ eq_read_filters: read([peak(100, 3), { type: "LSQ", freq: 105, gain: 4, q: 0.7, enabled: true }], ["Filter 3 (LP)"]) });
  await w.choose("hand-source", "An EQ file");
  await w.click("hand-start");
  expect(argsOf("eq_read_filters")[0]).toMatchObject({ path });
  expect(shown(w)).toMatchObject({ source: "from KZ export.txt", source_name: "KZ export", left_out: ["Filter 3 (LP)"] });
  expect(w.eq.shown!.filters).toHaveLength(2);
  expect(box("Manual")!.textContent).toContain(
    "Skipped unsupported items in “KZ export” (only peaking and shelf filters are supported): Filter 3 (LP)",
  );
});

test("by hand: Pasted filters reads the Filters box of the card (Equalizer APO lines, a switched-off filter staying off) with the name of its Name box, opens no window of its own, and empties the two boxes", async () => {
  const w = await manual();
  also({ eq_read_filters: read([peak(100, 3), peak(200, -2, 1, false)]) });
  await paste(w, "Filter 1: ON PK Fc 100 Hz Gain 3 dB Q 1\nFilter 2: OFF PK Fc 200 Hz Gain -2 dB Q 1", " My paste ");
  expect(argsOf("eq_read_filters")[0]).toMatchObject({ text: expect.stringContaining("Filter 2: OFF") });
  expect(w.eq.shown!.filters.map((f) => f.enabled)).toEqual([true, false]);
  expect(shown(w)).toMatchObject({ source_name: "My paste", source: "from pasted filters", results: [{ n_filters: 1 }] });
  expect(line()).toBe("Loaded “My paste” (2 filters) and calculated pre-amp for them");
  const boxesNow = ["hand-paste-name", "hand-paste"].map((g) => w.guide<HTMLInputElement>(g)!.value);
  expect(boxesNow).toEqual(["", ""]);
  expect(document.querySelector("dialog[open]")).toBeNull();
});

test("by hand: Start with an empty Filters box (spaces only) starts nothing, says to paste first in a bubble at Start and gives the focus to the box; a text with no filters says so in a bubble at Start (no box), stays in the Filters box and gets the focus; with no name the EQ is “Pasted EQ”", async () => {
  const w = await manual();
  await paste(w, "   ");
  expect(told()).toBe("Paste filters in the Filters box first");
  expect(count("eq_read_filters")).toBe(0);
  expect(document.activeElement).toBe(w.guide("hand-paste"));
  also({ eq_read_filters: read([]) });
  await paste(w, "no filters here");
  expect(told()).toBe(NONE_FOUND);
  expect(w.guide<HTMLTextAreaElement>("hand-paste")!.value).toBe("no filters here");
  expect(document.activeElement).toBe(w.guide("hand-paste"));
  expect(document.querySelector("dialog[open]")).toBeNull();
  expect(shown(w)).toBeNull();
  also({ eq_read_filters: read([peak(100, 3)]) });
  await paste(w, "100 3 1");
  expect(shown(w)!.source_name).toBe("Pasted EQ");
});

test("by hand: an EQ file with no filters says “No filters found” and its formats in a bubble at Start (no box that waits for OK), and starts nothing", async () => {
  const w = await manual();
  dialogs.answer("open", "C:\\Users\\you\\notes.txt");
  also({ eq_read_filters: read([]) });
  await w.choose("hand-source", "An EQ file");
  await w.click("hand-start");
  expect(told()).toBe(NONE_FOUND);
  expect(document.querySelector("dialog[open]")).toBeNull();
  expect(shown(w)).toBeNull();
});

test("by hand: a profile with no filters opened from Profiles' Edit says “No filters found” in the window's message (Start wasn't clicked), with no box, and starts nothing", async () => {
  const w = await openMethod();
  w.studio.profileEqs = { p1: profileEq("Empty one", []) };
  w.eq.editProfile("p1");
  await settle();
  expect([line(), told()]).toEqual([NONE_FOUND, ""]);
  expect(document.querySelector("dialog[open]")).toBeNull();
  expect(shown(w)).toBeNull();
});

test("filters of a kind that an EQ here can't have are named when there is no other", async () => {
  const w = await manual();
  also({ eq_read_filters: read([], ["Filter 1 (LP)", "Filter 2 (NO)"]) });
  await paste(w, "Filter 1: ON LP Fc 100 Hz");
  expect(told()).toBe(
    "No editable filters found (Filter 1 (LP) · Filter 2 (NO)).\n\nOnly peaking and shelf filters are supported here.",
  );
});

test("by hand: Add filter in EQ method with no EQ shown starts a manual EQ with its first filter (a peak at 1 kHz, 0 dB, Q 1); a second click adds one more to the same EQ", async () => {
  const w = await manual();
  await w.click("hand-add");
  const { key } = shown(w)!;
  expect(w.eq.shown!.filters).toEqual([peak(1000, 0)]);
  expect(w.eq.pane).toBe("choose");
  await w.click("hand-add");
  expect([w.eq.shown!.filters.length, shown(w)!.key, runsOf(w.eq).list.length]).toEqual([2, key, 1]);
});

test("by hand: Add filter in EQ method with a calculated EQ shown starts a new manual EQ and leaves the calculated one as it was, in this session's runs", async () => {
  const w = await calculated();
  await w.click("hand-add");
  expect(shown(w)).toMatchObject({ mode: "manual", n: 2 });
  expect(w.eq.shown!.filters).toEqual([peak(1000, 0)]);
  const [first] = runsOf(w.eq).list;
  expect([first.mode, first.results[0].filters, first.edit]).toEqual(["best_fit", FILTERS, undefined]);
});

test("by hand: Add filter in EQ method with a calculated EQ that has edits starts nothing and says why in a bubble at the button: the edits are still on the result card", async () => {
  const w = await calculated();
  const edited = [peak(500, 5)];
  w.eq.edit(edited);
  await settle();
  await w.click("hand-add");
  expect(told()).toBe("Can't start an empty EQ: the EQ shown has edits. Use Add filter in Your result, or Undo all first.");
  expect([w.eq.shown!.filters, runsOf(w.eq).list.length]).toEqual([edited, 1]);
});

test("by hand: a device's profile opens as an EQ by hand; Use on device › Update puts the edit back into it (its name and device kept, still on)", async () => {
  const studio = new MethodStudio();
  studio.profiles = [profileRow("p1", "HD 600 quiet", "Headphones")];
  studio.profileEqs = { p1: profileEq("HD 600 quiet", [peak(100, 3), peak(200, 2, 1, false)]) };
  const w = await manual({ studio });
  await w.choose("hand-source", "Profile: HD 600 quiet  ·  Headphones");
  // (chosen, it begins: Start is for beginning it once more)
  expect(shown(w)).toMatchObject({ mode: "manual", profile: "p1", source: "from “HD 600 quiet”", source_name: "HD 600 quiet" });
  expect(w.eq.shown).toEqual({ id: "profile:p1:1", filters: [peak(100, 3), peak(200, 2, 1, false)] });
  expect(argsOf("eq_read_profile")).toHaveLength(1);
  w.eq.edit([peak(100, 4)]);
  expect(w.eq.shown!.id).toBe("profile:p1:1");
});

test("by hand: An empty EQ, An EQ file and Pasted filters, selected in Start from, start nothing (they wait for their button)", async () => {
  const w = await calculated();
  for (const source of ["An EQ file", "Pasted filters", "An empty EQ"]) await w.choose("hand-source", source);
  expect([shown(w)!.mode, runsOf(w.eq).list.length, dialogs.asked]).toEqual(["best_fit", 1, []]);
});

test("by hand: a device's profile selected in Start from starts at once as a manual EQ with its filters, and Start stays", async () => {
  const studio = new MethodStudio();
  studio.profiles = [profileRow("p1", "Daily")];
  studio.profileEqs = { p1: profileEq("Daily", [peak(1000, 2)]) };
  const w = await manual({ studio });
  await w.choose("hand-source", "Profile: Daily");
  expect([shown(w)!.mode, w.eq.shown!.filters, runsOf(w.eq).list.length]).toEqual(["manual", [peak(1000, 2)], 1]);
  expect(w.words("hand-start")).toBe("Start");
});

test("by hand: A copy of the selected EQ, selected with an EQ shown, starts at once", async () => {
  const w = await calculated();
  await w.choose("hand-source", "A copy of the selected EQ");
  expect([shown(w)!.mode, shown(w)!.source, w.eq.shown!.filters]).toEqual(["manual", "copy of #1 (Best fit)", FILTERS]);
});

test("by hand: with a calculated EQ shown that has edits, a profile selected starts nothing and a bubble at Start says why; Start then starts it", async () => {
  const w = await openMethod();
  w.studio.profiles = [profileRow("p1", "HD 600 quiet")];
  w.studio.profileEqs = { p1: profileEq("HD 600 quiet", [peak(100, 3)]) };
  runsOf(w.eq).finished(RESULT, false);
  w.eq.edit([peak(500, 5)]);
  w.way("Manual");
  await settle();
  await w.choose("hand-source", "Profile: HD 600 quiet");
  expect(told()).toBe("The EQ shown has edits. Click Start to replace it.");
  expect(shown(w)!.mode).toBe("best_fit");
  await w.click("hand-start");
  expect(shown(w)!.profile).toBe("p1");
});

test("two profiles selected one right after the other: the last one is shown, also when its answer comes first", async () => {
  const w = await openMethod();
  w.studio.profiles = [profileRow("p1", "Daily"), profileRow("p2", "Quiet")];
  const eqs = { p1: profileEq("Daily", [peak(100, 3)]), p2: profileEq("Quiet", [peak(200, 1)]) };
  const waiting: (() => void)[] = [];
  also({ eq_read_profile: (a) => new Promise((give) => waiting.push(() => give(eqs[a.id as "p1"]))) });
  w.way("Manual");
  await settle();
  await w.choose("hand-source", "Profile: Daily");
  await w.choose("hand-source", "Profile: Quiet");
  while (waiting.length) {
    waiting.pop()!();
    await settle();
  }
  expect([shown(w)!.profile, w.eq.shown!.filters]).toEqual(["p2", [peak(200, 1)]]);
});

test("handles: with no EQ shown, a double-click on the EQ graph begins an EQ by hand with that filter", async () => {
  // (the double-click itself: tests\eq-filters\handles.test.ts)
  const w = await openMethod();
  editingOf(w.eq).addFromGraph(peak(2500, 0));
  await settle();
  const run = shown(w)!;
  expect([run.mode, run.source, w.eq.shown!.filters, w.wayNow()]).toEqual(["manual", "from EQ graph", [peak(2500, 0)], "Manual"]);
  // (with an EQ shown it only adds)
  editingOf(w.eq).addFromGraph(peak(300, 0));
  await settle();
  expect([w.eq.shown!.filters.length, runsOf(w.eq).list.length]).toEqual([2, 1]);
});

test("a profile that can't be read says why, and one that has gone says nothing", async () => {
  const w = await openMethod();
  w.eq.editProfile("gone");
  await settle();
  expect([shown(w), document.querySelector("dialog[open]")]).toEqual([null, null]);
  also({
    eq_read_profile: () => {
      throw cmdError("words", "Couldn't read this profile's file.");
    },
  });
  w.eq.editProfile("p1");
  await settle();
  expect(box("Manual")!.textContent).toContain("Couldn't read this profile's file.");
});

test("by hand: A copy of the selected EQ starts another EQ by hand with its filters as they are now, the one before kept in this session's runs", async () => {
  const w = await manual();
  await w.click("hand-add");
  await w.choose("hand-source", "A copy of the selected EQ");
  const [first, second] = runsOf(w.eq).list;
  expect(second).toMatchObject({ mode: "manual", source: "copy of manual EQ", n: 2 });
  expect(w.eq.shown!.filters).toEqual([peak(1000, 0)]);
  w.eq.edit([peak(1000, 6)]);
  expect(first.results[0].filters).toEqual([peak(1000, 0)]);
});

test("a copy of an EQ of History made one of 1.6's website ways says that way", async () => {
  const w = await calculated();
  const { key: _key, n: _n, ...run } = shown(w)!;
  runsOf(w.eq).again({ ...run, mode: "site_sweep", history: "s-1-1" });
  await w.choose("hand-source", "A copy of the selected EQ");
  expect(shown(w)!.source).toBe("copy of #2 (Website best settings)");
});

test("a copy of a calculated EQ says which, has its edits, and the name typed for it", async () => {
  const w = await calculated();
  runsOf(w.eq).ownName = "Mine";
  w.eq.edit([peak(500, 5)]);
  await w.choose("hand-source", "A copy of the selected EQ");
  expect(shown(w)).toMatchObject({ source: "copy of #1 (Best fit)", source_name: "Mine", results: [{ start: [peak(500, 5)] }] });
  expect(runsOf(w.eq).ownName).toBe("");
});

test("make the EQ: Manual's main button reads “Import an EQ file…” for an EQ file (it asks for the file), else “Start”; a copy of the selected EQ with none on the result card says so in a bubble at Start, and starts nothing", async () => {
  const w = await manual();
  expect([w.words("hand-start"), w.guide("hand-start")!.ariaLabel]).toEqual(["Start", "Start (Manual)"]);
  await w.choose("hand-source", "An EQ file");
  expect([w.words("hand-start"), w.guide("hand-start")!.ariaLabel]).toEqual(["Import an EQ file", "Import an EQ file (Manual)"]);
  await w.click("hand-start");
  expect(dialogs.asked).toEqual([["open", "An EQ file"]]);
  await w.choose("hand-source", "A copy of the selected EQ");
  await w.click("hand-start");
  expect(told()).toBe("No EQ in results yet. Calculate one first or start from a different item.");
  expect(shown(w)).toBeNull();
});

test("Import an EQ file opens in Saved EQs once there is that folder, else in your own folder", async () => {
  const { home } = new MethodStudio().state();
  for (const there of [true, false]) {
    const studio = new MethodStudio();
    const folder = there ? studio.state().output_dir : "C:\\Users\\you\\Documents";
    const w = await manual({ studio, app: { ...hand, import_folder: folder } });
    await w.choose("hand-source", "An EQ file");
    await w.click("hand-start");
    expect(argsOf("plugin:dialog|open").at(-1)).toMatchObject({ options: { defaultPath: there ? folder : home } });
    w.unmount();
  }
});

test("by hand: with no measurement chosen, the EQ graph still shows the EQ (the graph above it is empty)", async () => {
  const studio = new MethodStudio();
  studio.files.measurements = [];
  const w = await manual({ studio });
  await w.click("hand-add");
  w.eq.edit([peak(1000, 6)]);
  await settle();
  expect(w.eq.curves).toBeNull();
  expect(w.guide("eq-graph")!.querySelector("path.eq")).not.toBeNull();
  expect(shown(w)!.device).toBeUndefined();
});

test("by hand: an EQ by hand keeps your changes when another run is shown and it's chosen again in Runs this session (Revert still goes back to how it began)", async () => {
  const w = await calculated();
  const runs = runsOf(w.eq);
  await w.click("hand-add");
  w.eq.edit([peak(1000, 6)]);
  const [auto, mine] = runs.list;
  runs.show(auto);
  expect([w.eq.shown!.filters, runs.edited]).toEqual([FILTERS, false]);
  runs.show(mine);
  await settle();
  expect([w.eq.shown!.filters, runs.edited, runs.orig]).toEqual([[peak(1000, 6)], true, []]);
});

test("by hand: Close (an EQ by hand's only) goes back to what was shown before it: with nothing before, the page as it was (no card, no EQ on the graph or in Listen, nothing left in this session's runs); after a run, that run (Close hidden again); one you changed stays in Runs this session, to come back to as you left it", async () => {
  const w = await manual(withResult);
  const runs = runsOf(w.eq);
  expect(w.guide("hand-close")).toBeNull();
  await w.click("hand-start");
  await w.click("hand-close");
  expect([w.eq.shown, shown(w), runs.list, w.guide("hand-close"), line()]).toEqual([null, null, [], null, ""]);
  runs.finished(RESULT, false);
  await w.click("hand-add");
  w.eq.edit([peak(1000, 6)]);
  await w.click("hand-close");
  expect([shown(w)!.n, w.eq.shown!.filters, w.guide("hand-close")]).toEqual([2, FILTERS, null]);
  expect(runs.list.map((r) => r.mode)).toEqual(["best_fit", "manual"]);
  runs.show(runs.list[1]);
  await settle();
  expect(w.eq.shown!.filters).toEqual([peak(1000, 6)]);
});

test("by hand: Close on an EQ by hand as it began (pasted) takes it off this session's runs with Undo in the window's line, and Undo brings it back as it was; an empty one goes without a word", async () => {
  const w = await manual(withResult);
  also({ eq_read_filters: read([peak(100, 3)]) });
  await paste(w, "100 3 1", "Mine");
  await w.click("hand-close");
  expect([line(), runsOf(w.eq).list]).toEqual(["Closed “#1 · Manual”", []]);
  await undo();
  expect(shown(w)).toMatchObject({ source_name: "Mine", n: 1 });
  expect(w.eq.shown!.filters).toEqual([peak(100, 3)]);
});

test("the newest 20 of the EQs made are kept", async () => {
  const w = await openMethod();
  const runs = runsOf(w.eq);
  for (let i = 0; i < 23; i++) runs.finished(RESULT, false);
  expect([runs.list.length, runs.list[0].n, runs.list.at(-1)!.n]).toEqual([20, 4, 23]);
});

test("Listen is told which EQ is on the card: its number, whether it was made by hand or calculated, and whether it was edited", async () => {
  const w = await calculated();
  const card = () => listenOf(w.eq).card?.();
  expect(card()).toEqual({ n: 1, mode: "best_fit", edited: false, engine: runsOf(w.eq).result!.engine });
  await w.click("hand-start");
  expect(card()).toMatchObject({ n: 2, mode: "manual", edited: false });
  runsOf(w.eq).show(null);
  expect(card()).toBeNull();
});
