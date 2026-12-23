// History's window with Rust stood in for (stand.ts): the list by day, the search and the ticks, what History keeps,
// each row's Show and ⋯, Undo, and Clear history. Ported from tests\eq_screen\test_history_window.py,
// test_band_counts.py, test_settings_places.py, test_help_tags.py and tests\listen\test_listen_card.py (names kept).
// How it is laid out: tests\layout\history. What Make an EQ then does: tests\eq-result\history.test.ts.

import { cleanup, fireEvent, render } from "@testing-library/svelte";
import { expect, test, vi } from "vitest";
import { also, called, conventionProblems } from "../kit";
import { entryOfElement } from "../../src/lib/help";
import { NO_DEVICE } from "../../src/screens/eq/listen/compared.svelte";
import { savesDone } from "../../src/screens/main/settings/saves";
import Window from "../../src/screens/history/Window.svelte";
import { settled } from "../find/stand";
import { at, entry, filters, HistoryStand, type Entry } from "./stand";

// (jsdom lays nothing out, and a bubble shows only at a control in sight)
const bubbles = vi.hoisted(() => ({ tell: vi.fn() }));
vi.mock("../../src/lib/ui/bubbles.svelte", async (whole) => ({ ...(await whole<object>()), tell: bubbles.tell }));

const q = <T extends HTMLElement = HTMLElement>(s: string) => document.querySelector<T>(s) as T;
const all = <T extends HTMLElement = HTMLElement>(s: string) => [...document.querySelectorAll<T>(s)];
const guide = <T extends HTMLElement = HTMLElement>(name: string) => q<T>(`[data-guide="${name}"]`);
const said = (el: Element | null | undefined) => (el?.textContent ?? "").trim().replace(/\s+/g, " ");
const rows = () => all(".h-row");
const names = () => rows().map((r) => said(r.querySelector(".name")));
const abouts = () => rows().map((r) => said(r.querySelector(".about")));
const mores = () => all("[data-guide^='history-more:']");
const shows = () => all<HTMLButtonElement>("[data-guide^='history-show:']");
const line = () => said(q(".message-line .words"));
const undo = () => q<HTMLButtonElement>(".message-line .undo");
const empty = () => said(q("[data-empty]"));
const asks = (name: string) => called().filter((c) => c.name === name).map((c) => c.args as Record<string, unknown>);
const menu = () => all("[role='menu'] > *").map((m) => (m.classList.contains("msep") ? "|" : said(m)));

async function open(change: Partial<HistoryStand> = {}) {
  const stand = new HistoryStand(change);
  also(stand.handlers());
  const page = render(Window);
  await settled();
  return { stand, ...page };
}
async function act(row: number, words: string) {
  mores()[row].focus();
  await fireEvent.click(mores()[row]);
  await settled();
  await fireEvent.click(all("[role='menuitem']").find((m) => said(m) === words)!);
  await settled();
}
const type = async (words: string) => {
  await fireEvent.input(guide("history-search"), { target: { value: words } });
  await settled();
};

// ---------------------------------------------------------------- the list

test("History lists the EQs by day, the newest first: the IEM and its target, how it came in, and what it is", async () => {
  const old = new Date(2024, 2, 5, 9, 7).getTime() / 1000;
  const { container } = await open({
    entries: [
      entry(0, { when: old, mode: "autoeq", saved: false, n_filters: 10, rms: null, preamp: -6.63 }),
      entry(1, { when: at(1, "08:30"), mode: "manual", label: "Manual (edited)", saved: false, n_filters: 2 }),
      entry(2, { when: at(0, "00:01"), device: "Truthear GATe", target: "Harman 2019", rms: 0.114, n_filters: 10 }),
    ],
  });
  const day = (ago: number) => new Date(at(ago, "12:00") * 1000).toLocaleDateString("en-GB", { weekday: "long" });
  expect(all(".day").map(said)).toEqual([day(0), day(1), "5 March 2024"]);
  expect(names()).toEqual([
    "Truthear GATe → Harman 2019 · saved/copied",
    "Look IEM → Look target · edited",
    "Look IEM → Look target",
  ]);
  expect(abouts()).toEqual([
    "00:01 · Best fit · 10 filters · error 0.11 dB · pre-amp -1.0 dB",
    "08:30 · Manual · 2 filters · error 0.50 dB · pre-amp -1.0 dB",
    "09:07 · AutoEq · 10 filters · error – · pre-amp -6.7 dB",
  ]);
  expect(conventionProblems(container)).toEqual([]);
});

test("an EQ kept by an older version (parts missing, or a key twice in the file) shows, and reading it changes nothing", async () => {
  const bare = { key: "old", when: at(3, "10:00"), device: "Old IEM", target: "Old target", filters: filters(3) };
  // (as Rust gives it)
  const read = { ...bare, mode: "", label: "", n_filters: 0, rms: null, preamp: 0 };
  const given: Entry[] = [
    bare,
    read,
    { key: "none", filters: [] },
    entry(9, { result: { engine: "graphic" }, mode: "best_fit", n_filters: 10 }),
  ];
  const before = JSON.stringify(given);
  const { stand } = await open({ entries: given });
  expect(abouts()[0]).toContain("· 10 bands ·");
  expect(abouts().slice(2)).toEqual(Array(2).fill("10:00 · 3 filters · error – · pre-amp 0.0 dB"));
  expect([rows().length, all(".day").length]).toEqual([4, 3]);
  expect([JSON.stringify(stand.entries), asks("hist_restore"), asks("hist_remove"), asks("eq_save_settings"), stand.told]).toEqual([
    before, [], [], [], [],
  ]);
  // (and it goes to Make an EQ as it is)
  await fireEvent.click(shows()[2]);
  await settled();
  expect(stand.told).toEqual([{ type: "ShowHistoryEntry", entry: read }]);
});

test("ui: a long History draws its first rows at once and the rest after; a typed search waits a moment", async () => {
  // (a search waits for nothing here: its first rows are drawn at the key, tests\kit\redraws.test.ts)
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
  try {
    await open({ entries: Array.from({ length: 120 }, (_, i) => entry(i, { device: i % 2 ? "HD 600" : "Look IEM" })) });
    const first = rows().length;
    await vi.advanceTimersByTimeAsync(100);
    const every = rows().length;
    await type("hd");
    const searched = [rows().length, names()[0]];
    await vi.advanceTimersByTimeAsync(100);
    const found = rows().length;
    await type("no such words at all");
    expect([first, every, searched, found, rows().length]).toEqual([
      40, 120, [40, "HD 600 → Look target · saved/copied"], 60, 0,
    ]);
  } finally {
    vi.useRealTimers();
  }
});

test("search: every word in the IEM, the target, the method or its label; This measurement only narrows it to the measurement in use", async () => {
  const { stand } = await open({
    onlyDevice: true,
    entries: [
      entry(0, { device: "HD 600", mode: "manual", label: "Manual" }),
      entry(1, { target: "Harman 2018" }),
      entry(2, { mode: "site_sweep", label: "Website best settings (edited)" }),
    ],
  });
  expect([names().length, guide<HTMLInputElement>("history-only").checked]).toEqual([2, true]);
  expect(guide<HTMLInputElement>("history-search").placeholder).toBe("Search measurements, targets and methods…");
  await fireEvent.click(guide("history-only"));
  await settled();
  expect(names()).toHaveLength(3);
  const found: Record<string, number> = {};
  for (const words of ["HARMAN look", "manual", "best settings look", "edited", "harman manual"]) {
    await type(words);
    found[words] = rows().length;
  }
  expect(found).toEqual({ "HARMAN look": 1, manual: 1, "best settings look": 1, edited: 1, "harman manual": 0 });
  expect(empty()).toBe("No matching EQs. Try a different search.");
  // (Enter in the box presses nothing)
  await type("");
  guide("history-search").focus();
  await fireEvent.keyDown(guide("history-search"), { key: "Enter" });
  await settled();
  expect(stand.told).toEqual([]);
});

test("with This measurement only ticked, a list with nothing to show says to untick it, by its name", async () => {
  await open({ onlyDevice: true });
  await type("no such words");
  const typed = empty();
  await type(" ");
  expect([rows().length, typed]).toEqual([3, "No matching EQs. Try a different search or untick This measurement only."]);
  cleanup();
  await open({ onlyDevice: true, device: "HD 600" });
  expect([rows().length, empty()]).toEqual([0, "No EQs for this measurement. Untick This measurement only to see the others."]);
});

test("with no measurement on the graph there is no This measurement only", async () => {
  await open({ device: null, onlyDevice: true });
  expect([guide("history-only"), rows().length]).toEqual([null, 3]);
});

test("history: an empty History shows every empty list's gray line in the list (No EQs, and what to do), no other label", async () => {
  await open({ entries: [] });
  expect([empty(), said(guide("history-list"))]).toEqual(["No EQs yet. Saved or copied EQs appear here.", ""]);
});

test("a History that can't be read says why, in its place", async () => {
  await open({ fails: { hist_list: "Couldn't read history.json" } });
  expect([empty(), guide<HTMLButtonElement>("history-clear").disabled]).toEqual(["Couldn't read history.json", true]);
});

test("history: a saved result of a graphic EQ reads “N bands” in the History window", async () => {
  await open({ entries: [entry(0, { n_filters: 10, result: { engine: "graphic" } })] });
  expect(abouts()[0]).toContain("· 10 bands ·");
});

// ---------------------------------------------------------------- the look

test("history: a row has Show (the main one, its accent) and ⋯, a quiet button with its symbol (the row's card shows through it, light and dark), its menu Copy, Keep to compare and Remove from the history", async () => {
  await open();
  expect([said(shows()[0]), mores()[0].classList.contains("quiet"), !!mores()[0].querySelector("svg")]).toEqual(["Show", true, true]);
  await fireEvent.click(mores()[0]);
  await settled();
  expect(menu()).toEqual(["Copy", "Keep to compare", "|", "Remove from History"]);
});

test("history: only the first row's Show (the newest) is in the accent, the others plain (every row's was: a column of accent buttons); every Show has Windows 11's symbol beside its words", async () => {
  const { stand } = await open();
  expect(shows().map((b) => [b.classList.contains("accent"), !!b.querySelector("svg")])).toEqual([[true, true], [false, true], [false, true]]);
  expect(shows()[0].ariaDescription).toBe("Load this EQ, with its target and measurement if found");
  // (Enter presses it)
  (document.activeElement as HTMLElement).blur();
  await fireEvent.keyDown(q("main"), { key: "Enter" });
  await settled();
  expect([stand.told, asks("win_close").length]).toEqual([[{ type: "ShowHistoryEntry", entry: stand.entries[2] }], 1]);
});

test("history: each row's ⋯ has the name of its EQ for a screen reader (“More actions for” the IEM → the target, and its time): no two the same", async () => {
  await open();
  const read = mores().map((b) => b.ariaLabel!);
  expect([read.length, new Set(read).size]).toEqual([3, 3]);
  expect(read.filter((n) => !n.startsWith("More actions for Look IEM → Look target, "))).toEqual([]);
});

test("help: Find…, Which measurement, History and Sources show the lines of the text survey (area 22), and the controls whose line went keep their name and their Help entry", async () => {
  // (Find's and Sources': tests\find and tests\main; Which measurement's: tests\others)
  await open();
  const only = guide("history-only");
  expect([only.closest("label")!.ariaDescription, said(only.closest("label")), entryOfElement(only)]).toEqual([
    null,
    "This measurement only",
    "set-hist-this",
  ]);
});

test("features: with Keep to compare hidden (Settings › Features), a row's ⋯ hasn't it", async () => {
  await open({ shown: new HistoryStand().shown.filter((f) => f !== "compare") });
  await fireEvent.click(mores()[0]);
  await settled();
  expect(menu()).toEqual(["Copy", "|", "Remove from History"]);
});

// ---------------------------------------------------------------- what History keeps

test("history: History keeps is a list in the History window (its label above it, its Help, no tooltip), and a choice there is the setting, saved", async () => {
  const { stand } = await open();
  const box = guide("history-keeps");
  expect([said(box.querySelector(".t.shown")), box.ariaLabel, box.dataset.help, box.ariaDescription, said(q("#history-keeps"))]).toEqual([
    "Saved or copied EQs",
    "History keeps",
    "history.keep",
    null,
    "History keeps",
  ]);
  await fireEvent.click(box);
  await settled();
  expect(all("[role='option']").map(said)).toEqual(["Saved or copied EQs", "The result of every run, and the EQs that you save"]);
  await fireEvent.click(all("[role='option']")[1]);
  await savesDone();
  // (the other settings as they were, and Make an EQ reads them again)
  expect([stand.settings, stand.told]).toEqual([
    { history: { keep: "all", eqd_before: true }, eq_app: "apo" },
    [{ type: "SettingsChanged" }],
  ]);
});

test("history: the tick box “Show a message below Measurement if History has an EQ for it” is at the top of the History window, with History keeps, above the list; a click there is the setting, saved", async () => {
  const { stand } = await open();
  const box = guide<HTMLInputElement>("history-before");
  const above = box.compareDocumentPosition(guide("history-list")) & Node.DOCUMENT_POSITION_FOLLOWING;
  expect([box.checked, said(box.closest("label")), box.dataset.help, above > 0]).toEqual([
    true,
    "Show “Previously EQ'd” below Measurement",
    "history.eqd_before",
    true,
  ]);
  await fireEvent.click(box);
  await savesDone();
  expect(stand.settings.history).toEqual({ keep: "saved", eqd_before: false });
  await fireEvent.click(box);
  await savesDone();
  expect(stand.settings.history).toEqual({ keep: "saved", eqd_before: true });
});

test("two settings changed at once are both kept; one that can't be saved is said and goes back", async () => {
  const { stand } = await open();
  await fireEvent.click(guide("history-keeps"));
  await settled();
  await fireEvent.click(all("[role='option']")[1]);
  await fireEvent.click(guide("history-before"));
  await savesDone();
  expect(stand.settings.history).toEqual({ keep: "all", eqd_before: false });
  stand.fails.eq_save_settings = "the disk is full";
  await fireEvent.click(guide("history-before"));
  await savesDone();
  await settled();
  expect([line(), guide<HTMLInputElement>("history-before").checked]).toEqual(["Couldn't save settings: the disk is full", false]);
});

// ---------------------------------------------------------------- a row's buttons

test("Copy takes the EQ's filters that are on, and its pre-amp, and says so; History isn't given it again", async () => {
  const own = [...filters(2), { ...filters(1)[0], enabled: false }];
  const { stand } = await open({ entries: [entry(0, { filters: own, preamp: -3.2 })] });
  await act(0, "Copy");
  expect([asks("eq_copy"), line()]).toEqual([[{ settings: stand.settings, filters: filters(2), preamp: -3.2 }], "Copied filters"]);
  stand.fails.eq_copy = "The clipboard is in use";
  await act(0, "Copy");
  expect([said(q("dialog .win-title")), said(q("dialog p"))]).toEqual(["Copy", "The clipboard is in use"]);
});

test("ui: the History window lists the EQs (this IEM only) and ✕ removes one, with Undo in its own line that puts it back as it was", async () => {
  const { stand } = await open({ onlyDevice: true, entries: [entry(0, { device: "HD 600" }), entry(1), entry(2)] });
  const was = [...stand.entries];
  await act(1, "Remove from History");
  expect([rows().length, stand.entries, line(), undo().classList.contains("gone")]).toEqual([
    1,
    [was[0], was[2]],
    "Removed “Look IEM → Look target” from History",
    false,
  ]);
  await fireEvent.click(undo());
  await settled();
  expect([rows().length, stand.entries]).toEqual([2, was]);
  // (Make an EQ hears of each: its line under Measurement counts them)
  expect(stand.told).toEqual([{ type: "HistoryChanged" }, { type: "HistoryChanged" }]);
});

test("history: Remove from the history gives the focus to the ⋯ of the row in its place, else of the row before it (the last row), else to the search box (the focus went to no control)", async () => {
  await open();
  const seen: unknown[] = [];
  for (const row of [1, 1, 0]) {
    await act(row, "Remove from History");
    const now = document.activeElement as HTMLElement;
    seen.push(now === guide("history-search") ? "search box" : mores().indexOf(now));
  }
  expect([seen, rows().length]).toEqual([[1, 0, "search box"], 0]);
});

test("removed one after another without waiting, each goes; a removal that fails says why and leaves the row", async () => {
  const { stand } = await open();
  let give = () => {};
  stand.held.set("hist_remove", new Promise<void>((done) => (give = done)));
  await act(0, "Remove from History");
  await act(1, "Remove from History");
  expect(asks("hist_remove")).toHaveLength(1);
  give();
  await settled();
  expect([asks("hist_remove").map((a) => a.names), stand.entries.map((e) => e.key)]).toEqual([[["look2"], ["look1"]], ["look0"]]);
  stand.fails.hist_remove = "history.json is in use";
  await act(0, "Remove from History");
  expect([said(q("dialog .win-title")), said(q("dialog p")), rows().length]).toEqual([
    "Remove from History",
    "history.json is in use",
    1,
  ]);
});

// ---------------------------------------------------------------- Keep to compare

const kept = (stand: HistoryStand) => stand.told.filter((m) => m.type === "KeepToCompare");

test("listen: History's Keep to compare adds an EQ made for another IEM, named by that IEM, and says in History's own line that it won't sound as intended", async () => {
  const { stand } = await open({ entries: [entry(0, { device: "Another IEM", when: at(0, "14:02") })] });
  await act(0, "Keep to compare");
  const day = new Date().toLocaleDateString("en-GB", { weekday: "long" });
  expect(kept(stand)).toEqual([
    { type: "KeepToCompare", device: "Look IEM", name: `Another IEM, 1 filter (${day} 14:02)`, note: "made for Another IEM", filters: filters(1), engine: null },
  ]);
  expect(line()).toBe("Added to EQs to compare. Built for Another IEM, so it won't sound accurate on Look IEM.");
});

test("listen: History's Keep to compare of an EQ that's in the list already says so in History's own line", async () => {
  // (kept a moment ago, the main window still saves it; or in the list as Rust has it)
  const { stand } = await open();
  await act(0, "Keep to compare");
  expect(line()).toBe("Added to EQs to compare");
  await act(0, "Keep to compare");
  expect([kept(stand).length, line()]).toEqual([1, "Already in EQs to compare"]);
  stand.listen["Look IEM"] = [{ key: "a", filters: filters(1, 1) }];
  await act(1, "Keep to compare");
  expect([kept(stand).length, line()]).toEqual([1, "Already in EQs to compare"]);
});

test("listen: an EQ of one filter is “1 filter” in the list of EQs to compare (History's Keep to compare and the card's; it said “1 filters”), of two “2 filters”", async () => {
  // (the card's: tests\eq-listen\compare.test.ts)
  const { stand } = await open({ entries: [entry(1, { filters: filters(2) }), entry(0)] });
  await act(0, "Keep to compare");
  await act(1, "Keep to compare");
  expect(kept(stand).map((m) => [m.name.replace(/\(.*/, ""), m.note])).toEqual([
    ["Best fit, 1 filter ", "from History · error 0.50 dB"],
    ["Best fit, 2 filters ", "from History · error 0.50 dB"],
  ]);
});

test("history: Keep to compare names the EQ of a graphic result “Best fit, N bands (day time)” and gives Listen its engine", async () => {
  const { stand } = await open({ entries: [entry(0, { filters: filters(10), result: { engine: "graphic" }, rms: null })] });
  await act(0, "Keep to compare");
  const [m] = kept(stand);
  expect([m.name.startsWith("Best fit, 10 bands ("), m.engine, m.note]).toEqual([true, "graphic", "from History"]);
});

test("history: when Keep to compare cannot add an EQ (no filters, the list is full), the bubble that says why is in the History window, where you are (it was behind History)", async () => {
  const off = [{ ...filters(1)[0], enabled: false }];
  const { stand } = await open({ entries: [entry(0, { filters: off }), entry(1), entry(2)] });
  bubbles.tell.mockClear();
  await act(2, "Keep to compare");
  // (one sent a moment ago counts, though the main window hasn't saved it yet)
  stand.max = 2;
  stand.listen["Look IEM"] = [{ key: "a", filters: filters(3, 9) }];
  await act(0, "Keep to compare");
  await act(1, "Keep to compare");
  expect(bubbles.tell.mock.calls).toEqual([
    [mores()[2], "This EQ has no filters to compare"],
    [mores()[1], "EQs to compare is full (max 2). Remove one first."],
  ]);
  expect(kept(stand)).toHaveLength(1);
});

test("Keep to compare with no measurement on the graph says what to do first, in the words of Listen", async () => {
  const { stand } = await open({ device: null });
  bubbles.tell.mockClear();
  await act(0, "Keep to compare");
  expect([bubbles.tell.mock.calls, stand.told]).toEqual([[[mores()[0], NO_DEVICE]], []]);
});

// ---------------------------------------------------------------- Clear history

test("ui: History's Clear the history… is off with nothing in it (as Windows' commands with nothing to act on), on with entries", async () => {
  const { unmount } = await open({ entries: [] });
  const off = guide<HTMLButtonElement>("history-clear").disabled;
  unmount();
  await open();
  expect([off, guide<HTMLButtonElement>("history-clear").disabled]).toEqual([true, false]);
});

test("ui: History's Clear the history… with one EQ asks “Delete the EQ from History?” (it said “all 1 EQs”), with two “Delete all 2 EQs”", async () => {
  const asked: string[] = [];
  for (const entries of [[entry(0)], [entry(0), entry(1)]]) {
    const { stand, unmount } = await open({ entries });
    await fireEvent.click(guide("history-clear"));
    await settled();
    asked.push(said(q("dialog p")));
    // (Cancel has the focus, and Enter: it can't be undone)
    expect([said(q("dialog .win-title")), document.activeElement === guide("history-clear-cancel")]).toEqual(["Clear history", true]);
    await fireEvent.click(guide("history-clear-cancel"));
    await settled();
    expect([q("dialog"), stand.entries.length]).toEqual([null, entries.length]);
    unmount();
  }
  const rest = "Saved files remain in your Saved EQs folder.";
  expect(asked).toEqual([`Delete the EQ from History? ${rest}`, `Delete all 2 EQs from History? ${rest}`]);
});

test("history: Clear the history… says no message after it clears (the emptied list shows “No EQs yet”), and none with nothing to clear", async () => {
  const { stand } = await open();
  await fireEvent.click(guide("history-clear"));
  await settled();
  await fireEvent.click(guide("history-clear-yes"));
  await settled();
  expect([asks("hist_remove"), line(), empty(), guide<HTMLButtonElement>("history-clear").disabled]).toEqual([
    [{ all: true }],
    "",
    "No EQs yet. Saved or copied EQs appear here.",
    true,
  ]);
  expect(stand.told).toEqual([{ type: "HistoryChanged" }]);
});

test("history: deleted straight after it's drawn again keeping its place (✕), nothing reaches for its list afterwards", async () => {
  const wrong = vi.spyOn(console, "error");
  const { stand, unmount } = await open();
  let give = () => {};
  stand.held.set("hist_remove", new Promise<void>((done) => (give = done)));
  await act(1, "Remove from History");
  unmount();
  give();
  await settled();
  expect([document.querySelector(".h-row"), wrong.mock.calls]).toEqual([null, []]);
  // (it went all the same, and Make an EQ hears of it)
  expect([stand.entries.length, stand.told]).toEqual([2, [{ type: "HistoryChanged" }]]);
});

test("Esc closes the window once what it changed is saved; a menu or the question takes it first", async () => {
  const { stand } = await open();
  await fireEvent.click(guide("history-clear"));
  await settled();
  await fireEvent.keyDown(document.activeElement!, { key: "Escape" });
  expect(asks("win_close")).toEqual([]);
  await fireEvent.click(guide("history-clear-cancel"));
  await settled();
  let give = () => {};
  stand.held.set("eq_save_settings", new Promise<void>((done) => (give = done)));
  await fireEvent.click(guide("history-before"));
  await fireEvent.keyDown(q("main"), { key: "Escape" });
  await settled();
  expect(asks("win_close")).toEqual([]);
  give();
  await settled();
  expect([stand.told, asks("win_close").length]).toEqual([[{ type: "SettingsChanged" }], 1]);
});
