// Find's window with Rust stood in for (stand.ts): the search, the tabs and filters, the rows' buttons and menus, the
// keys, its messages, its questions and what the main window is told. Ported from tests\eq_screen\test_picker.py,
// test_web_lists.py, test_fixes_kept.py, test_help_tags.py, test_picker_fit.py and tests\ui\test_features.py (names
// kept). How it is laid out: tests\layout\find.

import { emit } from "@tauri-apps/api/event";
import { fireEvent, render, waitFor } from "@testing-library/svelte";
import { tick } from "svelte";
import { expect, test, vi } from "vitest";
import { called, conventionProblems, also, cmdError } from "../kit";
import { DATA, entryOfElement } from "../../src/lib/help";
import Window from "../../src/screens/find/Window.svelte";
import { rustSource } from "./rust";
import { BROWSE, FLOW, FindStand, GATE, NEEDS_INTERNET, NOTHING_NEW, REFUSED, SUPER, TRACE_TIP, madeUp, settled, type Kind } from "./stand";

// (jsdom lays nothing out, and a bubble shows only at a control in sight)
const bubbles = vi.hoisted(() => ({ tell: vi.fn() }));
vi.mock("../../src/lib/ui/bubbles.svelte", async (whole) => ({ ...(await whole<object>()), tell: bubbles.tell }));

const q = <T extends HTMLElement = HTMLElement>(s: string) => document.querySelector<T>(s) as T;
const all = (s: string) => [...document.querySelectorAll<HTMLElement>(s)];
const guide = <T extends HTMLElement = HTMLElement>(name: string) => q<T>(`[data-guide="${name}"]`);
const rows = () => all(".f-row");
const names = () => rows().map((r) => r.querySelector("b")?.textContent);
const row = (name: string, sub = "") =>
  rows().find((r) => r.querySelector("b")?.textContent?.replace("✓ ", "") === name && r.textContent?.includes(sub)) as HTMLElement;
const button = (within: Element, name: string) =>
  [...within.querySelectorAll("button")].find((b) => (b.getAttribute("aria-label") ?? b.textContent?.trim()) === name) as HTMLButtonElement;
const line = () => q(".message-line .words").textContent;
const undo = () => q<HTMLButtonElement>(".message-line .undo");
const box = () => q("dialog.win");
const asks = (name: string) => called().filter((c) => c.name === name).map((c) => c.args as Record<string, unknown>);
const menu = () => all("[role='menu'] > *").map((m) => (m.classList.contains("msep") ? "|" : m.textContent?.trim()));
const key = (k: string, more = {}) => fireEvent.keyDown(document.activeElement as Element, { key: k, ...more });
const search = async (words: string) => {
  await fireEvent.input(guide("find-search"), { target: { value: words } });
  await settled();
};
async function open(kind: Kind = "measurement", change: Partial<FindStand> = {}, args = {}) {
  const stand = new FindStand(change);
  also(stand.handlers({ kind, ...args }));
  const page = render(Window);
  await waitFor(() => expect(q(".tabs .tab i")).toBeTruthy());
  await settled();
  return { stand, ...page };
}

async function openMenu(name: string) {
  await fireEvent.click(button(document.body, `More actions for ${name}`));
  await tick();
}
const choose = (words: string) => fireEvent.click(all("[role='menu'] [role='menuitem']").find((m) => m.textContent?.trim() === words)!);

// ---------------------------------------------------------------- the list

test("ui: Find… searches the app's files, this PC and the online lists (offline: the saved ones)", async () => {
  await open("measurement", { offline: true });
  await search("gate");
  expect([asks("find_rows").at(-1)?.words, all(".f-head").map((h) => h.textContent), rows().length]).toEqual([
    "gate",
    ["In the app  ·  1", "This PC  ·  2", "Online databases  ·  8"],
    11,
  ]);
  expect([q(".status").textContent, q(".status").getAttribute("aria-description")]).toEqual([
    "Offline",
    "Offline: downloaded online entries are still available",
  ]);
});

test("ui: Find… asks only for the lists' counts while they haven't changed, and doesn't draw its list again", async () => {
  const { stand } = await open();
  await stand.listsMoved();
  await settled();
  const asked = asks("find_rows").length;
  const news = { loading: false, count: stand.db.length, changes: stand.counts.changes };
  for (let i = 0; i < 5; i++) await emit("lists", news);
  // (This PC's search tells the files it has seen many times a second)
  const moving = { scanning: true, cloud: 0, finished: null, error: "", count: 3, app_changes: 1, changes: 1 };
  await emit("library", { ...moving, seen: 1, found: 0 });
  await settled();
  const started = asks("find_rows").length;
  for (let i = 2; i < 9; i++) await emit("library", { ...moving, seen: i * 100, found: i });
  await settled();
  expect([asked > 0, started - asked, asks("find_rows").length - started]).toEqual([true, 1, 0]);
});

test("find: an answer that a newer search overtook is dropped, and Rust is asked for one list at a time", async () => {
  const { stand } = await open();
  let go = () => {};
  stand.held.set("find_rows", new Promise((r) => (go = r)));
  const before = names();
  const asked = asks("find_rows").length;
  for (const words of ["h", "hd", "hd 6"]) await fireEvent.input(guide("find-search"), { target: { value: words } });
  const waiting = [asks("find_rows").length - asked, names()];
  stand.held.clear();
  go();
  await settled();
  const words = asks("find_rows").slice(asked).map((a) => a.words);
  expect([waiting, words, names()]).toEqual([[1, before], ["h", "hd 6"], ["HD 600", "Sennheiser HD 600"]]);
});

test("find: a list that can't be read says why, in its place", async () => {
  also(new FindStand().handlers());
  also({
    find_rows: () => {
      throw cmdError("words", "Couldn't read the files in use");
    },
  });
  render(Window);
  await waitFor(() => expect(q("[data-empty]")?.textContent).toBe("Couldn't read the files in use"));
});

test("find: a list whose first answer takes more than 0.3 s says “Loading…” until it comes, and not before", async () => {
  const stand = new FindStand();
  let go = () => {};
  stand.held.set("find_rows", new Promise((r) => (go = r)));
  also(stand.handlers());
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
  try {
    render(Window);
    await settled();
    const words = () => q("[data-empty]")?.textContent;
    vi.advanceTimersByTime(299);
    await tick();
    const early = [asks("find_rows").length, words()];
    vi.advanceTimersByTime(1);
    await tick();
    const late = words();
    go();
    await settled();
    expect([early, late, words(), rows().length]).toEqual([[1, undefined], "Loading…", undefined, 13]);
  } finally {
    vi.useRealTimers();
  }
});

test("find: This PC with nothing new in it says so, and to add a folder in Sources where Sources shows, but not while it is still searched", async () => {
  // (the page adds the step to Rust's words by how they begin)
  const answerRs = rustSource("find/src/answer.rs");
  expect(["No new {what} on this PC", "Searching this PC…"].filter((words) => !answerRs.includes(`"${words}"`))).toEqual([]);
  const seen = [];
  for (const change of [{}, { shown: [] }, { scanning: true }]) {
    const { unmount } = await open("measurement", { pc: [], ...change });
    await fireEvent.click(all(".tab")[2]);
    await settled();
    seen.push(q("[data-empty]").textContent);
    unmount();
  }
  expect(seen).toEqual([`${NOTHING_NEW}. Click Sources to add a folder.`, NOTHING_NEW, "Searching this PC…"]);
});

test("ui: Find…'s source tabs each say how many results the tab shows for the words in the search box (nothing found: 0 on every tab)", async () => {
  await open();
  const said = () => all(".tab i").map((i) => Number(i.textContent));
  const seen = [];
  for (const words of ["", "gate", "zzzz"]) {
    await search(words);
    const counts = said();
    const shown = [];
    for (const tab of all(".tab")) {
      await fireEvent.click(tab);
      await settled();
      shown.push(rows().length);
    }
    await fireEvent.click(all(".tab")[0]);
    await settled();
    seen.push(JSON.stringify(counts) === JSON.stringify(shown), counts.join());
  }
  expect(seen).toEqual([true, "13,2,2,9", true, "11,1,2,8", true, "0,0,0,0"]);
});

test("ui: Find… while the online lists load: “No results · Still loading online lists…”, no row of its own for the lists, “Loading online lists…” above the list", async () => {
  await open("measurement", { loading: true });
  await search("zzzz");
  expect([q("[data-empty]").textContent, rows().length, q(".status").textContent, all(".tab i").map((i) => i.textContent)]).toEqual([
    "No results · Still loading online lists…",
    0,
    "Loading online lists…",
    ["0…", "0", "0", "0…"],
  ]);
});

test("ui: Find…'s rig filter leaves only that rig, and its list counts them", async () => {
  const { stand } = await open();
  await search("gate");
  const rig = guide("find-rig");
  await fireEvent.click(rig);
  await fireEvent.click(all("[role='option']").find((o) => o.textContent?.startsWith("5128"))!);
  await settled();
  const tags = rows().map((r) => r.querySelector(".chip")?.textContent);
  const chosen = rig.querySelector(".shown")?.textContent;
  await fireEvent.click(guide("find-clear"));
  await settled();
  expect([new Set(tags), chosen, stand.saved.measurement, guide<HTMLButtonElement>("find-clear").disabled, rows().length]).toEqual([
    new Set(["5128"]),
    "5128 (2)",
    { rig: "", form: "", site: "", sure: false, dl: false },
    true,
    11,
  ]);
});

test("order: the Target and Measurement lists and Find…'s rows A to Z, numbers as numbers; Find…'s filter lists open with a search box that narrows them, Enter chooses; every drop-down searches when over SEARCH_FROM choices (Advanced's Layout), a short one doesn't; every drop-down A to Z", async () => {
  // (the order is Rust's: rust\find's tests. The other drop-downs: tests\ui and their own screens' tests)
  await open("measurement", { db: madeUp(300) });
  await fireEvent.click(guide("find-source"));
  const box = q<HTMLInputElement>("[role='listbox'] input, .list-search input, [placeholder='Search…']");
  await fireEvent.input(box, { target: { value: "site 140" } });
  await tick();
  const found = all("[role='option']").map((o) => o.textContent?.trim());
  await fireEvent.keyDown(box, { key: "Enter" });
  await settled();
  const chosen = asks("find_rows").at(-1)?.filters;
  await fireEvent.click(guide("find-rig"));
  expect([found[0], found.length, chosen, q("[placeholder='Search…']")]).toEqual([
    "Site 140 (2)",
    1,
    { rig: "", form: "", site: "Site 140", sure: false, dl: false },
    null,
  ]);
});

test("find: the filters are kept for each window apart, and one opened again starts with its own", async () => {
  const kept = { rig: "711", form: "", site: "", sure: true, dl: false };
  const { stand, unmount } = await open("measurement", { saved: { measurement: kept } });
  const first = asks("find_rows")[0].filters;
  await fireEvent.click(guide("find-download"));
  await settled();
  const sent = asks("app_set_ui").at(-1);
  unmount();
  also(stand.handlers({ kind: "target" }));
  render(Window);
  await settled();
  expect([first, sent, asks("find_rows").at(-1)?.filters]).toEqual([
    kept,
    { key: "picker", value: { measurement: { ...kept, dl: true } } },
    { rig: "", form: "", site: "", sure: false, dl: false },
  ]);
});

test("website targets: Find a target shows “Available to download”, and the tick box hides the targets that the app cannot download", async () => {
  await open("target");
  const before = names().includes("JM-1 with a 10 dB bass shelf");
  await fireEvent.click(guide("find-download"));
  await settled();
  expect([before, names().includes("JM-1 with a 10 dB bass shelf"), names().includes("Harman in-ear 2019")]).toEqual([true, false, true]);
});

test("find: Targets and measurements lists the other kind too, marked, and Use adds it as this window's kind", async () => {
  await open("target");
  await fireEvent.click(guide("find-any-kind"));
  await search("truthear gate fahryst");
  const mark = rows()[0].querySelector(".muted.small");
  await fireEvent.click(button(rows()[0], "Use"));
  await settled();
  expect([mark?.textContent, mark?.getAttribute("aria-description"), asks("files_use")[0]]).toEqual([
    "measurement?",
    "Listed as a measurement in the database",
    { src: "db", id: "s2", kind: "target", as: "target" },
  ]);
});

// ---------------------------------------------------------------- a row

test("restyle: in Find… only the Use that Enter presses has the accent (the first row's, the chosen row's once one is chosen, still after the list is drawn again); the others are plain buttons", async () => {
  const { stand } = await open();
  await search("gate");
  const accents = () => rows().flatMap((r, i) => (r.querySelector(".f-use.accent") ? [i] : []));
  const first = accents();
  await fireEvent.click(rows()[2].querySelector("b")!);
  const chosen = accents();
  await stand.listsMoved();
  await settled();
  expect([first, chosen, accents()]).toEqual([[0], [2], [2]]);
});

test("access: Find…'s download mark (beside an online entry) is read as “Downloads when you click Use or Preview” by a screen reader", async () => {
  await open();
  await search("autoeq");
  expect(all("[role='img']").map((m) => m.getAttribute("aria-label"))).toEqual(Array(3).fill("Downloads when you click Use or Preview"));
});

test("Find…: the row of a website entry says trace from website ↗ and has no Preview", async () => {
  await open();
  await search("tangzu");
  const [only] = rows();
  // (demo J: its button says Trace, and the words are the button's tooltip)
  expect([button(only, "Trace").getAttribute("aria-description"), button(only, "Use"), button(only, "Preview")]).toEqual([
    TRACE_TIP,
    undefined,
    undefined,
  ]);
});

test("ui: Find…'s ⋯ of a measurement in the app says Show files / Hide files in words, then Delete… after a line", async () => {
  await open();
  await openMenu("HD 600");
  const hidden = menu();
  await choose("Show files");
  await settled();
  const files = all(".f-file .words").map((f) => f.textContent?.trim());
  await openMenu("HD 600");
  const shown = menu();
  await choose("Hide files");
  await settled();
  expect([hidden, files, shown, all(".f-file").length]).toEqual([
    ["Show files", "|", "Delete"],
    ["HD 600 L.txt", "HD 600 R.txt"],
    ["Hide files", "|", "Delete"],
    0,
  ]);
});

test("speed: Find…'s ⋯ only on the rows in the app, its menu made when it can be needed (its focus made it, with Show files and Delete…), named for its row and in the Tab order; every Use still in one column", async () => {
  await open();
  const more = all("[data-guide^='find-more']");
  const made = all("[role='menu']").length;
  more[0].focus();
  await fireEvent.click(more[0]);
  await tick();
  expect([more.length, more.map((b) => [b.getAttribute("aria-label"), b.tabIndex]), made, menu()]).toEqual([
    2,
    [[`More actions for ${GATE}`, 0], ["More actions for HD 600", 0]],
    0,
    ["Show files", "|", "Delete"],
  ]);
});

test("ui: Find…'s Available to download shows the first line of its Help entry; Hide, Trace a graph image… and Show files have no tooltip", async () => {
  await open("measurement", {}, { previews: [`app:${GATE}`] });
  const described = (el: Element) => el.getAttribute("aria-description") ?? "";
  // (its line in Help is empty since 1.7: no tooltip. Hide is a symbol now, so its tooltip is its name)
  expect([
    DATA.help["#pk-f-dl"].line,
    described(guide("find-download").closest("label")!),
    described(guide("find-trace")),
    described(button(row(GATE), "Hide")),
  ]).toEqual(["", "", "", ""]);
});

// ---------------------------------------------------------------- Preview

test("ui: Find…'s Show draws the curve on the graph without using it", async () => {
  const { stand } = await open();
  await fireEvent.click(button(row(GATE), "Preview"));
  await settled();
  const names = [`${GATE} L.txt`, `${GATE} R.txt`];
  const body = { src: "app", kind: "measurement", names, name: GATE };
  expect([stand.told, asks("eq_save_settings").length, asks("files_use").length, !!button(row(GATE), "Hide")]).toEqual([
    [{ type: "PreviewAdd", key: `app:${GATE}`, name: GATE, kind: "measurement", vals: [0, 1, 2], body }],
    0,
    0,
    true,
  ]);
  await fireEvent.click(button(row(GATE), "Hide"));
  await settled();
  expect([stand.told[1], !!button(row(GATE), "Preview")]).toEqual([{ type: "PreviewRemove", key: `app:${GATE}` }, true]);
});

test("ui: after Preview, Find…'s message line says that the curve is on the graph, and to move the window to see it", async () => {
  await open();
  await fireEvent.click(button(row(GATE), "Preview"));
  await settled();
  expect(line()).toBe("Shown on the graph. Move this window to see it.");
});

test("find: a second Preview of a row while it loads is ignored, and five previews leave the newest four on the graph", async () => {
  const { stand } = await open();
  let go = () => {};
  stand.held.set("eq_preview", new Promise((r) => (go = r)));
  await fireEvent.click(button(row("HD 600"), "Preview"));
  await settled();
  await fireEvent.click(button(row("HD 600"), "Preview"));
  await settled();
  const asked = asks("eq_preview").length;
  stand.held.clear();
  go();
  await settled();
  for (const sub of ["Fahryst", "Filk", "Jaytiss", SUPER]) {
    await fireEvent.click(button(row("Truthear Gate", sub), "Preview"));
    await settled();
  }
  expect([asked, asks("find_rows").at(-1)?.previews]).toEqual([1, ["db:s2", "db:s3", "db:s4", "db:s6"]]);
});

test("find: a Preview whose curve can't be read says why in a box titled Preview, puts nothing on the graph, and can be pressed again", async () => {
  const { stand } = await open();
  const answers = stand.handlers();
  also({
    eq_preview: () => {
      throw cmdError("words", "Couldn't read HD 600 L.txt");
    },
  });
  await fireEvent.click(button(row("HD 600"), "Preview"));
  await settled();
  const said = [box()?.getAttribute("aria-label"), box()?.querySelector(".win-body")?.textContent, line(), stand.told.length];
  await fireEvent.click(button(box(), "OK"));
  also({ eq_preview: answers.eq_preview });
  await fireEvent.click(button(row("HD 600"), "Preview"));
  await settled();
  expect([said, box(), stand.told.map((m) => m.type)]).toEqual([["Preview", "Couldn't read HD 600 L.txt", "", 0], null, ["PreviewAdd"]]);
});

test("find: Preview with no target or no measurement in use says what to do first, at the button", async () => {
  const { stand } = await open("measurement", { excluded: ["L", "R"].flatMap((s) => [`${GATE} ${s}.txt`, `HD 600 ${s}.txt`]) });
  bubbles.tell.mockClear();
  const at = button(row("HD 600"), "Preview");
  await fireEvent.click(at);
  await settled();
  expect([bubbles.tell.mock.calls, stand.told, asks("eq_preview").length]).toEqual([
    [[at, "Select a target and measurement first to preview"]],
    [],
    0,
  ]);
});

test("website lists: a Preview whose download the website refuses says so in Find…'s line, opens nothing, and the rows of that database get their links", async () => {
  const { stand } = await open("measurement", { refuses: new Set([SUPER]) });
  await search("super gate");
  await fireEvent.click(button(row("Truthear Gate"), "Preview"));
  await settled();
  expect([line(), stand.told, asks("wait_start").length, rows().map((r) => !!button(r, "Trace") && !button(r, "Preview"))]).toEqual([
    BROWSE(SUPER),
    [],
    0,
    [true, true],
  ]);
});

// ---------------------------------------------------------------- Use

test("ui: Find…'s Use puts a file from this PC into the app and in use", async () => {
  const { stand } = await open();
  await fireEvent.click(button(row("Truthear Gate (oratory1990)"), "Use"));
  await settled();
  // (Rust tells Make an EQ, tests\e2e\find.test.mts)
  expect([asks("files_use"), stand.told, asks("win_close").length]).toEqual([
    [{ src: "pc", id: "p1", kind: "measurement" }],
    [],
    1,
  ]);
});

test("find: Use on a file in the app puts it in use, saved before the main window is told, and closes", async () => {
  const { stand, unmount } = await open();
  await fireEvent.click(button(row("HD 600"), "Use"));
  await settled();
  const measurement = [stand.excluded, stand.told.map((m) => m.type), asks("win_close").length];
  unmount();
  stand.told = [];
  also(stand.handlers({ kind: "target" }));
  render(Window);
  await settled();
  await fireEvent.click(button(row("Diffuse field (5128, -1 dB per octave tilt)"), "Use"));
  await settled();
  const order = called().map((c) => c.name).filter((n) => ["eq_save_settings", "win_tell", "win_close"].includes(n));
  expect([measurement, stand.target, stand.told.map((m) => m.type), order.slice(-3)]).toEqual([
    [[`${GATE} L.txt`, `${GATE} R.txt`], ["UseDevice"], 1],
    stand.targets[0],
    ["UseTarget"],
    ["eq_save_settings", "win_tell", "win_close"],
  ]);
});

test("find: while one Use downloads, its row says so and every Use is off; Preview still works", async () => {
  const { stand } = await open();
  let go: () => void = () => {};
  stand.held.set("files_use", new Promise((r) => (go = r)));
  await fireEvent.click(button(row("Truthear Gate", "Filk"), "Use"));
  await settled();
  const uses = all(".f-use") as HTMLButtonElement[];
  const seen = [rows().filter((r) => r.textContent?.includes("Downloading…")).length, uses.every((b) => b.disabled)];
  await fireEvent.dblClick(row("HD 600").querySelector("b")!);
  await fireEvent.click(button(row("HD 600"), "Preview"));
  await settled();
  const asked = [asks("files_use").length, stand.told.map((m) => m.type)];
  go();
  await settled();
  expect([seen, asked, asks("win_close").length]).toEqual([[1, true], [1, ["PreviewAdd"]], 1]);
});

test("ui: offline, an online entry never downloaded says it needs the internet (nothing fetched)", async () => {
  await open("measurement", { offline: true });
  await fireEvent.click(button(row("Truthear Gate", "Filk"), "Use"));
  await settled();
  const said = [box().getAttribute("aria-label"), q("#box-words").textContent, asks("win_close").length];
  await fireEvent.click(guide("box-ok"));
  await settled();
  expect([said, box(), (button(row("HD 600"), "Use") as HTMLButtonElement).disabled]).toEqual([["Use", NEEDS_INTERNET, 0], null, false]);
});

test("website lists: Use whose download the website refuses (HTTP 403) goes on with the trace in the same Use: the share link opens and the wait window shows", async () => {
  await open("measurement", { refuses: new Set([SUPER]) });
  await search("super gate");
  await fireEvent.click(button(row("Truthear Gate"), "Use"));
  await settled();
  expect([asks("wait_start"), asks("win_close").length]).toEqual([[{ id: "s6", as: "measurement", from: "find" }], 0]);
});

test("website lists: Find…'s line tells what occurs", async () => {
  await open("measurement", { refuses: new Set([SUPER]) });
  await search("super gate");
  await fireEvent.click(button(row("Truthear Gate"), "Use"));
  await settled();
  expect(line()).toBe(REFUSED(SUPER));
});

test("website lists: after the refusal the rows of that database have their links (Use only, no Preview)", async () => {
  await open("measurement", { refuses: new Set([SUPER]) });
  await search("super gate");
  await fireEvent.click(button(row("Truthear Gate"), "Use"));
  await settled();
  expect(rows().map((r) => [!!button(r, "Trace"), !!button(r, "Preview"), (r.querySelector(".f-use") as HTMLButtonElement).disabled])).toEqual(
    Array(2).fill([true, false, false]),
  );
});

test("Find…: the website flow's messages measured here are the words that ui\\eq_page_files.py says", () => {
  // (in Rust now: the wait's words, the refusals' and the Trace button's)
  const [waitRs, downloadsRs, answerRs] = ["studio/src/wait.rs", "databases/src/downloads.rs", "find/src/answer.rs"].map(rustSource);
  expect([
    FLOW.filter((words) => !waitRs.includes(`"${words}"`)),
    [BROWSE, REFUSED].filter((words) => !downloadsRs.includes(`"${words("{site}")}"`)),
    answerRs.includes(`"${TRACE_TIP}"`),
  ]).toEqual([[], [], true]);
});

test("website targets: Use opens the share link of the target and shows the wait window", async () => {
  await open("target");
  await fireEvent.click(button(row("JM-1 with a 10 dB bass shelf"), "Trace"));
  await settled();
  expect([asks("wait_start"), asks("files_use").length, asks("win_close").length]).toEqual([[{ id: "t1", as: "target", from: "find" }], 0, 0]);
});

test("website lists: an entry with no link opens nothing, starts no wait and says so", async () => {
  await open();
  also({ wait_start: { then: "line", words: "No website link found for this entry" } });
  await fireEvent.click(button(row("Tangzu XuanWu Gate"), "Trace"));
  await settled();
  expect([line(), asks("win_open").length]).toEqual(["No website link found for this entry", 0]);
});

// ---------------------------------------------------------------- a file's own commands

test("ui: a file's tick in Find… saves the files with Find…'s own line for a problem", async () => {
  const { stand } = await open();
  await openMenu(GATE);
  await choose("Show files");
  await settled();
  const tick = () => all(".f-file input")[1] as HTMLInputElement;
  await fireEvent.click(tick());
  await settled();
  const saved = [stand.excluded, stand.told.map((m) => m.type), tick().checked];
  also({
    eq_save_settings: () => {
      throw cmdError("words", "The disk is full");
    },
  });
  await fireEvent.click(tick());
  await settled();
  expect([saved, line(), tick().checked]).toEqual([
    [["HD 600 L.txt", "HD 600 R.txt", `${GATE} R.txt`], ["FilesTicked"], false],
    "Couldn't apply selection: The disk is full",
    false,
  ]);
});

test("find: two ticks one right after the other are both kept", async () => {
  const { stand } = await open("measurement", { excluded: [] });
  await openMenu("HD 600");
  await choose("Show files");
  await settled();
  const ticks = all(".f-file input");
  await Promise.all([fireEvent.click(ticks[0]), fireEvent.click(ticks[1])]);
  await settled();
  expect(stand.excluded).toEqual(["HD 600 L.txt", "HD 600 R.txt"]);
});

/** HD 600's files shown, and its first one ticked, with GATe in use. */
async function tickOther() {
  const { stand } = await open();
  await openMenu("HD 600");
  await choose("Show files");
  await settled();
  const ticks = () => all(".f-file input") as HTMLInputElement[];
  await fireEvent.click(ticks()[0]);
  await settled();
  return { stand, ticks };
}
const GATE_FILES = [`${GATE} L.txt`, `${GATE} R.txt`];

test("find: a file ticked of a measurement that isn't in use puts that one in use, said with Undo: two headphones are never averaged by a tick", async () => {
  const { stand } = await tickOther();
  const switched = [stand.excluded, line(), !undo().classList.contains("gone"), names().filter((n) => n?.startsWith("✓"))];
  await fireEvent.click(undo());
  await settled();
  expect([switched, stand.excluded, line(), stand.told.map((m) => m.type)]).toEqual([
    [["HD 600 R.txt", ...GATE_FILES], "Measurement set to “HD 600”", true, ["✓ HD 600"]],
    ["HD 600 L.txt", "HD 600 R.txt"],
    "",
    ["FilesTicked", "FilesTicked"],
  ]);
});

const undoShows = () => !undo().classList.contains("gone");

test("find: Undo of such a tick changes nothing once another file was ticked after it: it goes from the line with that tick", async () => {
  const { stand, ticks } = await tickOther();
  await fireEvent.click(ticks()[1]);
  const gone = [line(), undoShows()];
  await settled();
  const both = stand.excluded;
  await fireEvent.click(undo());
  await settled();
  expect([gone, both, stand.excluded, ticks().map((t) => t.checked), line()]).toEqual([
    ["", false],
    GATE_FILES,
    GATE_FILES,
    [true, true],
    "",
  ]);
});

test("find: two files of another measurement ticked one right after the other: what was put in use is said with no Undo, which would do nothing", async () => {
  const { stand } = await open();
  await openMenu("HD 600");
  await choose("Show files");
  await settled();
  const ticks = all(".f-file input");
  await Promise.all([fireEvent.click(ticks[0]), fireEvent.click(ticks[1])]);
  await settled();
  expect([stand.excluded, line(), undoShows()]).toEqual([GATE_FILES, "Measurement set to “HD 600”", false]);
});

test("find: the Undo of a move goes once a file is ticked after it (it would take that tick back too); a message with no Undo stays", async () => {
  const { stand } = await open();
  for (const name of [GATE, "HD 600"]) {
    await openMenu(name);
    await choose("Show files");
    await settled();
  }
  await openMenu("HD 600 L.txt");
  await choose("Move to Target");
  await settled();
  const moved = [line(), undoShows()];
  const tick = async () => {
    await fireEvent.click(all(".f-file input")[0]);
    await settled();
  };
  await tick();
  const ticked = [line(), undoShows(), stand.excluded.includes(GATE_FILES[0])];
  await fireEvent.click(button(row(GATE), "Preview"));
  await settled();
  const said = line();
  await tick();
  expect([moved, ticked, said, line()]).toEqual([["Moved “HD 600 L.txt” to Target", true], ["", false, true], SHOWN, SHOWN]);
});
const SHOWN = "Shown on the graph. Move this window to see it.";

test("find: a file ticked with no measurement in use, or one more of the one in use, says nothing", async () => {
  const { stand } = await open("measurement", { excluded: [...GATE_FILES, "HD 600 L.txt", "HD 600 R.txt"] });
  await openMenu("HD 600");
  await choose("Show files");
  await settled();
  for (const i of [0, 1]) {
    await fireEvent.click(all(".f-file input")[i]);
    await settled();
  }
  expect([stand.excluded, line()]).toEqual([GATE_FILES, ""]);
});

/** A target as the list shows it. */
const bare = (name: string) => name.replace(/\.txt$/, "");

test("find: a target that isn't in use, or the last one, moved to Measurement: only the move is said", async () => {
  const { stand } = await open("target");
  const said = [];
  for (const name of stand.targets.toSorted((a, b) => Number(a === stand.target) - Number(b === stand.target))) {
    await openMenu(bare(name));
    await choose("Move to Measurement");
    await settled();
    said.push([line(), `Moved “${bare(name)}” to Measurement`]);
  }
  expect(said.map(([now]) => now)).toEqual(said.map(([, want]) => want));
  expect([said.length, stand.targets]).toEqual([2, []]);
});

test("find: a file moved to Measurement is said in Find…'s own line with Undo (nothing behind it, in the main window's), and Undo moves it back", async () => {
  const { stand } = await open("target");
  const [name] = [stand.target];
  await openMenu("Harman 2018");
  const items = menu();
  await choose("Move to Measurement");
  await settled();
  const moved = [line(), !undo().classList.contains("gone"), stand.targets.includes(name), stand.told.map((m) => "say" in m && m.say)];
  await fireEvent.click(undo());
  await settled();
  expect([items, moved, stand.targets.includes(name), stand.target, stand.told.map((m) => m.type)]).toEqual([
    ["Move to Measurement", "|", "Delete"],
    [`Moved “${bare(name)}” to Measurement. The target is now “${bare(stand.targets.find((n) => n !== name)!)}”.`, true, false, [""]],
    true,
    name,
    ["FileMoved", "FileMoved"],
  ]);
});

test("find: Delete asks first, with Cancel as its default; Delete takes the files out, and a file's own menu moves or deletes only it", async () => {
  const { stand } = await open();
  await openMenu("HD 600");
  await choose("Delete");
  await tick();
  const asked = [q("#find-delete-words").textContent?.replace(/\s+/g, " ").trim(), document.activeElement === guide("find-delete-cancel")];
  await fireEvent.click(guide("find-delete-cancel"));
  await settled();
  const kept = [asks("files_remove").length, !!row("HD 600")];
  await openMenu("HD 600");
  await choose("Delete");
  await tick();
  await fireEvent.click(guide("find-delete-yes"));
  await settled();
  expect([asked, kept, asks("files_remove"), row("HD 600"), stand.told.map((m) => m.type), line()]).toEqual([
    ["Delete “HD 600” (2 files) from AutoEQ Studio? Original files in other folders won't be affected.", true],
    [0, true],
    [{ kind: "measurement", names: ["HD 600 L.txt", "HD 600 R.txt"] }],
    undefined,
    ["InputsChanged"],
    "Deleted “HD 600”",
  ]);
  await openMenu(GATE);
  await choose("Show files");
  await settled();
  await openMenu(`${GATE} L.txt`);
  expect(menu()).toEqual(["Move to Target", "|", "Delete"]);
});

test("find: the target in use deleted: its message names the target that is in use now; of another target, or the last one, it says only what was deleted", async () => {
  const { stand } = await open("target");
  const [first, second] = stand.targets;
  const asked: (string | undefined)[] = [];
  const remove = async (name: string) => {
    await openMenu(bare(name));
    await choose("Delete");
    await tick();
    asked.push(q("#find-delete-words").textContent?.trim().split("” (")[0]);
    await fireEvent.click(guide("find-delete-yes"));
    await settled();
    return line();
  };
  const inUse = [stand.target, await remove(second), await remove(first)];
  stand.targets = [first, second];
  stand.target = second;
  await stand.listsMoved();
  await settled();
  expect([inUse, await remove(first)]).toEqual([
    [second, `Deleted “${bare(second)}”. The target is now “${bare(first)}”.`, `Deleted “${bare(first)}”`],
    `Deleted “${bare(first)}”`,
  ]);
  // (a target as the list shows it, in the question too)
  expect(asked).toEqual([second, first, first].map((name) => `Delete “${bare(name)}`));
});

test("find: a move or a deletion that Rust refuses is said in a box with its name", async () => {
  await open("target");
  also({
    files_move: () => {
      throw cmdError("words", "The file is open in another program");
    },
    files_remove: () => {
      throw cmdError("words", "The file is open in another program");
    },
  });
  const seen = [];
  await openMenu("Harman 2018");
  await choose("Move to Measurement");
  await settled();
  seen.push([box().getAttribute("aria-label"), q("#box-words").textContent]);
  await fireEvent.click(guide("box-ok"));
  await openMenu("Harman 2018");
  await choose("Delete");
  await tick();
  await fireEvent.click(guide("find-delete-yes"));
  await settled();
  seen.push([box().getAttribute("aria-label"), q("#box-words").textContent]);
  expect(seen).toEqual(["Move", "Delete"].map((t) => [t, "The file is open in another program"]));
});

// ---------------------------------------------------------------- the keys

test("find: the search box has the focus as it opens; ↑ ↓ move over the rows only, Enter uses the one chosen, Esc closes", async () => {
  await open();
  await search("gate");
  const at = document.activeElement === guide("find-search");
  const chosen = () => rows().findIndex((r) => r.classList.contains("selected"));
  const seen = [];
  for (const k of ["ArrowDown", "ArrowDown", "ArrowDown", "ArrowUp"]) {
    await key(k);
    seen.push(chosen());
  }
  await key("Enter");
  await settled();
  const used = [asks("files_use")[0]?.id, asks("win_close").length];
  await key("Escape");
  expect([at, seen, used, asks("win_close").length]).toEqual([true, [0, 1, 2, 1], ["p1", 1], 2]);
});

test("find: Enter pressed before the list has caught up with the words typed uses that list's first row", async () => {
  await open();
  await fireEvent.input(guide("find-search"), { target: { value: "fahryst" } });
  await key("Enter");
  await settled();
  expect(asks("files_use").map((a) => a.id)).toEqual(["s2"]);
});

test("review: Enter in Find…'s and History's search boxes presses no button (no source reset, no EQ brought back)", async () => {
  await open();
  await fireEvent.click(all(".tab")[3]);
  guide("find-search").focus();
  await search("zzzz qqqq none");
  await key("Enter");
  await settled();
  // (History's own: its window's tests)
  expect([asks("win_close").length, asks("win_open").length, q(".tab.selected").textContent?.trim().startsWith("Online databases")]).toEqual([0, 0, true]);
});

test("ui: Enter presses the button that has the focus, in Find… and in Which measurement to use", async () => {
  const { stand } = await open();
  const sources = guide("find-sources");
  sources.focus();
  // (a focused button's Enter is the engine's click: the window must leave the key alone)
  const left = await key("Enter");
  await fireEvent.click(sources);
  await settled();
  expect([left, asks("files_use").length, stand.opened]).toEqual([true, 0, ["sources"]]);
});

test("find: a double-click on a row is its Use; on its buttons it is not", async () => {
  await open();
  await fireEvent.dblClick(row("Truthear Gate", "Filk").querySelector(".chip")!);
  await settled();
  const first = asks("files_use").map((a) => a.id);
  await fireEvent.dblClick(button(row("HD 600"), "Preview"));
  await settled();
  expect([first, asks("files_use").length]).toEqual([["s3"], 1]);
});

test("find: Esc closes an open menu, a question or a list first, and the window at the next one", async () => {
  await open();
  await openMenu("HD 600");
  // (jsdom has no popovers, so the menu took no focus)
  await key("Escape");
  const under = asks("win_close").length;
  await fireEvent.keyDown(q("[role='menu']"), { key: "Escape" });
  await tick();
  const menus = [all("[role='menu']").length, asks("win_close").length];

  await openMenu("HD 600");
  await choose("Delete");
  await tick();
  await key("Escape");
  const asked = asks("win_close").length;
  await fireEvent.click(guide("find-delete-cancel"));
  await tick();
  await key("Escape");
  expect([under, menus, asked, asks("win_close").length]).toEqual([0, [0, 0], 0, 1]);
});

// ---------------------------------------------------------------- the footer

test("find: Sources opens over it, and once it is closed the lists and This PC are looked at again", async () => {
  await open();
  const looks = () => [asks("db_refresh").length, asks("lib_scan").length, asks("find_rows").length];
  await fireEvent.focus(window);
  const before = looks();
  await fireEvent.click(guide("find-sources"));
  await settled();
  await fireEvent.focus(window);
  await settled();
  expect(looks().map((n, i) => n - before[i])).toEqual([1, 1, 1]);
});

test("find: Trace a graph image opens the tracer, and Find closes", async () => {
  const { stand } = await open();
  await fireEvent.click(guide("find-trace"));
  await settled();
  expect([stand.opened, asks("win_close").length]).toEqual([["tracer"], 1]);
});

test("features: Simple hides a gated control and keeps the selection in the settings", async () => {
  const { stand } = await open("measurement", { shown: [] });
  expect([guide("find-sources"), guide("find-trace"), stand.shown, asks("app_set_ui").length]).toEqual([null, null, [], 0]);
  // (a website entry is traced all the same: it has no other way into the app)
  await search("tangzu");
  await fireEvent.click(button(rows()[0], "Trace"));
  await settled();
  expect(asks("wait_start").map((a) => a.from)).toEqual(["find"]);
});

test("features: Custom shows only the ticked features", async () => {
  await open("measurement", { shown: ["trace"] });
  expect([guide("find-sources"), !!guide("find-trace")]).toEqual([null, true]);
});

// ---------------------------------------------------------------- names and Help

test("help: Find…, Which measurement, History and Sources show the lines of the text survey (area 22), and the controls whose line went keep their name and their Help entry", async () => {
  await open();
  const seen = (name: string) => {
    const el = guide(name);
    const says = (el.closest("label") ?? el).getAttribute("aria-description");
    return [el.getAttribute("aria-label") ?? el.closest("label")?.textContent?.trim(), says, entryOfElement(el)];
  };
  // (the other windows' own controls: their windows' tests)
  expect(["find-rig", "find-type", "find-source", "find-known-rig", "find-download", "find-any-kind"].map(seen)).toEqual([
    ["Rig", null, "set-pk-filters"],
    ["Type", null, "set-pk-filters"],
    ["Source", null, "set-pk-filters"],
    ["Known rig", "Hide entries with an unknown, guessed, or mixed rig", "set-pk-f-sure"],
    ["Available to download", null, "set-pk-f-dl"],
    ["Targets and measurements", null, "set-pk-anykind"],
  ]);
});

test("Find…: the source tabs have no tooltip and keep their name for a screen reader; their Help entry says what “…” after a number means (This PC is still searched, the online lists still load); F1 on a tab opens that entry", async () => {
  await open();
  const tabs = all(".tab");
  const body = JSON.stringify(DATA.settings.flatMap((g) => g.items).find((i) => i.key === "#pk-src")?.body);
  expect([
    tabs.map((t) => [t.firstChild?.textContent?.trim(), t.getAttribute("aria-description"), entryOfElement(t)]),
    body.includes("“…” after the number of This PC: the app continues to search this PC"),
    body.includes("“…” as the number of All or Online databases: the app continues to load the online lists."),
  ]).toEqual([["All", "In the app", "This PC", "Online databases"].map((n) => [n, null, "set-pk-src"]), true, true]);
});

test("access: every control on Make an EQ and in its windows has a name a screen reader reads, and Tab reaches it", async () => {
  await open();
  await openMenu(GATE);
  await choose("Show files");
  await settled();
  const unnamed = all("button, input, [role='combobox'], [role='list']").filter(
    (el) => !(el.getAttribute("aria-label") ?? el.closest("label")?.textContent ?? el.textContent)?.trim(),
  );
  // (Undo hides while there is nothing to undo. Make an EQ's and the other windows' controls: their own tests)
  expect([unnamed, conventionProblems(document.body, { skip: ".undo" })]).toEqual([[], []]);
});

test("find: the time limit of a website's wait is said in its line", async () => {
  await open();
  const words = "Timed out after 10 minutes without a screenshot. Select the entry again.";
  await emit("wait", { got: "timeout", from: "find", words });
  await settled();
  expect(line()).toBe(words);
});

test("find: of a list of 30,000 rows only those in sight are in the page", async () => {
  await open("measurement", { db: madeUp(30_000), more: 1000 });
  await fireEvent.click(all(".tab")[3]);
  await settled();
  expect([q(".tab.selected i").textContent, rows().length < 40, names()[0]]).toEqual(["30,000", true, "Fakeone 0"]);
});
