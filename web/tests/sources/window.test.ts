// Sources' window with Rust stood in for (stand.ts): the folders, the databases and their switches, Add a database, and
// that every change is saved, told to the main window and undone. Ported from tests\eq_screen\test_sources.py and
// test_help_tags.py (names kept). How it is laid out: tests\layout\sources.

import { fireEvent, render, waitFor } from "@testing-library/svelte";
import { tick } from "svelte";
import { expect, test, vi } from "vitest";
import { called, conventionProblems, dialogs, also, cmdError } from "../kit";
import { entryOfElement } from "../../src/lib/help";
import { LOAD_AFTER_MS } from "../../src/screens/sources/sources.svelte";
import Window from "../../src/screens/sources/Window.svelte";
import { settled } from "../find/stand";
import { rustSource } from "../find/rust";
import { NO_FOLDERS, NOTHING_FOUND, SourcesStand, TITLES } from "./stand";

// (jsdom lays nothing out, and a bubble shows only at a control in sight)
const bubbles = vi.hoisted(() => ({ tell: vi.fn() }));
vi.mock("../../src/lib/ui/bubbles.svelte", async (whole) => ({ ...(await whole<object>()), tell: bubbles.tell }));

const q = <T extends HTMLElement = HTMLElement>(s: string) => document.querySelector<T>(s) as T;
const all = (s: string) => [...document.querySelectorAll<HTMLElement>(s)];
const guide = <T extends HTMLElement = HTMLElement>(name: string) => q<T>(`[data-guide="${name}"]`);
const asks = (name: string) => called().filter((c) => c.name === name).map((c) => c.args as Record<string, unknown>);
const list = () => guide("sources-databases");
const names = () => all(".s-row:not(.group) .name").map((n) => n.textContent);
const row = (name: string) => all(".s-row").find((r) => r.querySelector(".name, b")?.textContent === name) as HTMLElement;
const turn = (name: string) => row(name).querySelector<HTMLButtonElement>(".turn")!;
const state = (name: string) => [turn(name).getAttribute("aria-checked"), row(name).querySelector(".num")?.textContent];
const line = () => q(".message-line .words").textContent;
const undo = async () => {
  await fireEvent.click(q(".message-line .undo"));
  await settled();
};
const press = async (el: Element) => {
  await fireEvent.click(el);
  await settled();
};
const key = async (k: string) => {
  await fireEvent.keyDown(document.activeElement as Element, { key: k });
  await settled();
};
const type = async (name: string, value: string) => {
  await fireEvent.input(guide(name), { target: { value } });
  await settled();
};

async function open(change: Partial<SourcesStand> = {}) {
  const stand = new SourcesStand(change);
  also(stand.handlers());
  const page = render(Window);
  await waitFor(() => expect(all(".s-row").length).toBeGreaterThan(0));
  return { stand, ...page };
}

const withDatabases = (extra: string[], extra_off: string[] = []) => ({
  settings: { databases: { off: [], extra, extra_off }, library: { folders: [] } },
});
const MINE = ["https://first.example.org/", "https://second.example.org/", "https://third.example.org/"];
const SUPER = "Super* Review IEMs";
const SUPER_URL = "https://squig.link/";

// ---------------------------------------------------------------- the databases

test("sources: a database switched off and on, one added by its address (a wrong or repeated address said), switched off and on (kept in the list), the folders added from Windows' folder dialog; offline, squig.link's list isn't fetched", async () => {
  const { stand } = await open({ offline: true });
  await press(turn(SUPER));
  const off = stand.saved?.databases.off;
  await press(turn(SUPER));
  const on = stand.saved?.databases.off;
  await press(guide("sources-add-database"));
  bubbles.tell.mockClear();
  for (const url of ["example.squig.link", "https://example.squig.link/", "https://example.squig.link"]) {
    await type("sources-add-url", url);
    await press(guide("sources-add-button"));
  }
  const said = bubbles.tell.mock.calls;
  const asked = asks("db_directory").length;
  await press(guide("sources-add-close"));
  await press(turn("example.squig.link"));
  const kept = [stand.saved?.databases.extra, stand.saved?.databases.extra_off];
  await press(turn("example.squig.link"));
  dialogs.answer("folder", "C:/Music");
  await press(guide("sources-add-folder"));
  expect([off, on, said.map((c) => c[1]), asked, kept, stand.saved?.databases.extra_off, stand.saved?.library.folders]).toEqual([
    [SUPER_URL],
    [],
    ["Enter a database URL starting with https:// or http://", "Database already added"],
    0,
    [["https://example.squig.link/"], ["https://example.squig.link/"]],
    [],
    ["C:\\Music"],
  ]);
});

test("sources: every change is saved before the main window is told, and Undo takes it back", async () => {
  const { stand } = await open();
  await press(turn(SUPER));
  const order = called().map((c) => c.name).filter((n) => n === "eq_save_settings" || n === "win_tell");
  const done = [line(), state(SUPER), [...stand.told]];
  await undo();
  expect([order, done, state(SUPER), stand.saved?.databases.off, stand.told.length]).toEqual([
    ["eq_save_settings", "win_tell"],
    [`Switched off “${SUPER}”`, ["false", "off"], [{ type: "SettingsChanged" }]],
    ["true", "2,416"],
    [],
    2,
  ]);
});

test("sources: a setting that Make an EQ saves while Sources is open stays as it is there", async () => {
  const { stand } = await open();
  Object.assign(stand.settings, { scoring: { band_hz: [100, 10000] } });
  await press(turn(SUPER));
  expect(stand.saved).toMatchObject({ scoring: { band_hz: [100, 10000] }, databases: { off: [SUPER_URL] } });
});

test("sources: two switches one right after the other are both kept", async () => {
  const { stand } = await open();
  await Promise.all([fireEvent.click(turn(SUPER)), fireEvent.click(turn("Precogvision"))]);
  await settled();
  expect(stand.saved?.databases.off).toEqual([SUPER_URL, "https://precog.squig.link/"]);
});

test("sources: a second press on a switch before the table is drawn again puts it back, a group's too", async () => {
  const { stand } = await open(withDatabases(MINE));
  await Promise.all([fireEvent.click(turn(SUPER)), fireEvent.click(turn(SUPER))]);
  await settled();
  const one = [stand.saved?.databases.off, line(), state(SUPER)[0]];
  await Promise.all([fireEvent.click(turn("Added by you")), fireEvent.click(turn("Added by you"))]);
  await settled();
  const group = [stand.saved?.databases.extra_off, line(), turn("Added by you").getAttribute("aria-checked")];
  // (a row and then its group: the group is no longer all on, so it goes on)
  await Promise.all([fireEvent.click(turn("first.example.org")), fireEvent.click(turn("Added by you"))]);
  await settled();
  expect([one, group, stand.saved?.databases.extra_off]).toEqual([
    [[], `Switched on “${SUPER}”`, "true"],
    [[], "Switched on 3 databases", "true"],
    [],
  ]);
});

test("sources: a switch that couldn't be saved is where the table shows it: the next press tries again", async () => {
  const { stand } = await open();
  const save = stand.handlers().eq_save_settings;
  also({
    eq_save_settings: () => {
      throw cmdError("words", "The disk is full");
    },
  });
  await press(turn(SUPER));
  const failed = [line(), state(SUPER)[0]];
  also({ eq_save_settings: save });
  await press(turn(SUPER));
  expect([failed, stand.saved?.databases.off]).toEqual([["Couldn't save settings: The disk is full", "true"], [SUPER_URL]]);
});

test("sources: switching off a group with ones you added asks nothing, and they stay in the list, off", async () => {
  const { stand } = await open(withDatabases(MINE));
  await press(turn("Added by you"));
  expect([dialogs.asked, names().slice(-3), stand.saved?.databases.extra_off]).toEqual([[], MINE.map((u) => u.slice(8, -1)), MINE]);
});

test("sources: a group's switch puts on those that are off, and Undo switches off only those", async () => {
  const { stand } = await open(withDatabases(MINE, [MINE[1]]));
  const before = turn("Added by you").getAttribute("aria-checked");
  await press(turn("Added by you"));
  const done = [stand.saved?.databases.extra_off, line(), turn("Added by you").getAttribute("aria-checked")];
  await undo();
  expect([before, done, stand.saved?.databases.extra_off]).toEqual(["mixed", [[], "Switched on 1 database", "true"], [MINE[1]]]);
});

test("sources: unticking a database that you added only switches it off: it stays in the list, unticked, “off”", async () => {
  const { stand } = await open(withDatabases(MINE));
  await press(turn("second.example.org"));
  expect([stand.saved?.databases.extra, stand.saved?.databases.extra_off, state("second.example.org")]).toEqual([
    MINE,
    [MINE[1]],
    ["false", "off"],
  ]);
});

test("sources: the Off list shows a database that you added and switched off", async () => {
  await open(withDatabases(MINE, [MINE[1]]));
  await press(all("[data-guide^='sources-show']").find((b) => b.textContent?.trim() === "Off") ?? guide("sources-show").querySelectorAll("button")[2]);
  expect(names()).toEqual(["second.example.org"]);
});

test("sources: a database that you added has its “↗ website” (a click opens it) and then its ✕, in a column of its own", async () => {
  await open(withDatabases(MINE));
  const cells = [...row("second.example.org").querySelectorAll("button")].map((b) => b.getAttribute("aria-label"));
  await press(row("second.example.org").querySelector("button")!);
  expect([cells, asks("open_url")]).toEqual([
    ["Open the website of second.example.org", "Remove second.example.org from the list", "second.example.org"],
    [{ url: MINE[1] }],
  ]);
});

test("sources: every database's ↗ website is a quiet button in its row, and the row's text has no “↗ website”", async () => {
  await open(withDatabases(MINE));
  const rows = all(".s-row:not(.group)");
  expect([
    rows.every((r) => r.querySelectorAll("[data-guide^='sources-website']").length === 1),
    rows.some((r) => r.textContent?.includes("website")),
  ]).toEqual([true, false]);
});

test("sources: a database's ✕ removes it, with “Removed …” and Undo; Undo puts it back in its place, still off", async () => {
  const { stand } = await open(withDatabases(MINE, [MINE[1]]));
  await press(row("second.example.org").querySelector("[data-guide^='sources-remove']")!);
  const removed = [stand.saved?.databases, line()];
  await undo();
  expect([removed, stand.saved?.databases]).toEqual([
    [{ off: [], extra: [MINE[0], MINE[2]], extra_off: [] }, "Removed “second.example.org”"],
    { off: [], extra: MINE, extra_off: [MINE[1]] },
  ]);
});

test("sources: Tab passes by the rows' ↗ website (none is in the Tab sequence)", async () => {
  await open(withDatabases(MINE));
  expect(new Set(all("[data-guide^='sources-website']").map((b) => b.tabIndex))).toEqual(new Set([-1]));
});

test("sources: each ↗ website is named “Open the website of <its database>” for a screen reader", async () => {
  await open(withDatabases(MINE));
  expect(all("[data-guide^='sources-website']").map((b) => b.getAttribute("aria-label"))).toEqual(names().map((n) => `Open the website of ${n}`));
});

test("sources: Enter on a database's row opens its website", async () => {
  await open();
  list().focus();
  for (const k of ["ArrowDown", "ArrowDown", "Enter"]) await key(k);
  expect(asks("open_url")).toEqual([{ url: "https://github.com/jaakkopasanen/AutoEq" }]);
});

test("sources: a website that isn't opened (offline) says why in the window's line", async () => {
  await open({ offline: true });
  also({
    open_url: () => {
      throw cmdError("words", "Offline: untick Offline in Settings to open websites");
    },
  });
  await press(all("[data-guide^='sources-website']")[0]);
  expect([line(), q("dialog.win")]).toEqual(["Offline: untick Offline in Settings to open websites", null]);
});

test("sources: a tick changed on a row keeps that row selected and the focus in the list", async () => {
  const { stand } = await open(withDatabases(MINE));
  await press(turn("first.example.org"));
  const pressed = [row("first.example.org").getAttribute("aria-selected"), document.activeElement === list()];
  await key(" ");
  expect([pressed, row("first.example.org").getAttribute("aria-selected"), document.activeElement === list(), stand.saved?.databases.extra_off]).toEqual([
    ["true", true],
    "true",
    true,
    [],
  ]);
});

test("sources: after a database's ✕ removes it, the focus stays in the list", async () => {
  await open(withDatabases(MINE));
  const x = row("first.example.org").querySelector<HTMLElement>("[data-guide^='sources-remove']")!;
  x.focus();
  await press(x);
  expect([row("first.example.org"), document.activeElement === list()]).toEqual([undefined, true]);
});

test("sources: the groups here have Rust's titles, in its order", async () => {
  await open();
  expect(rustSource("databases/src/lists_sites.rs")).toContain(TITLES.map(([key, title]) => `    ("${key}", "${title}"),\n`).join(""));
  const heads = all(".s-row.group").slice(0, 2).map((r) => r.textContent);
  expect(heads.map((words, i) => words?.includes(["1 of 1 on · 8,884", "3 of 3 on · 4,346"][i]))).toEqual([true, true]);
});

test("sources: a group folds away by its heading, and stays so when the table is drawn again", async () => {
  const { stand } = await open();
  const before = names().length;
  await press(row("IEMs · 711-type coupler").querySelector("b")!);
  const folded = names().length;
  await stand.listsMoved();
  await settled();
  const kept = names().length;
  await press(row("IEMs · 711-type coupler").querySelector("b")!);
  expect([before - folded, kept === folded, names().length === before]).toEqual([3, true, true]);
});

test("sources: a search, and On or Off, show what they find in a folded group too; the plain list has it folded again", async () => {
  await open({ settings: { databases: { off: [SUPER_URL], extra: [], extra_off: [] }, library: { folders: [] } } });
  const heading = () => row("IEMs · 711-type coupler");
  await press(heading().querySelector("b")!);
  const plain = names();
  const seen = [plain.includes(SUPER), heading().getAttribute("aria-expanded")];
  await type("sources-search", "review iem");
  seen.push(names().join(), heading().getAttribute("aria-expanded"));
  // (a press on the heading folds nothing here)
  await press(heading().querySelector("b")!);
  seen.push(names().join());
  await type("sources-search", "");
  seen.push(names().length === plain.length);
  await press(guide("sources-show").querySelectorAll("button")[2]);
  seen.push(names().join());
  await press(guide("sources-show").querySelectorAll("button")[0]);
  expect([seen, names()]).toEqual([[false, "false", SUPER, "true", SUPER, true, SUPER], plain]);
});

test("sources: a database that the app traces from a picture says “· from image” after its count", async () => {
  await open();
  expect(state("Hangout.Audio IEMs (Crinacle, 5128)")).toEqual(["true", "1,204 · from image"]);
});

test("sources: a list that failed to load says why at its row", async () => {
  await open();
  expect([state("Precogvision")[1], row("Precogvision").querySelector(".num")?.getAttribute("aria-description")]).toEqual([
    "failed to load",
    "The website didn't answer in time",
  ]);
});

test("sources: the search finds databases by their words; nothing found says so in the table's middle", async () => {
  await open();
  await type("sources-search", "review iem");
  const found = names();
  await type("sources-search", "zzzz");
  expect([found, names(), q("[data-empty]").textContent]).toEqual([[SUPER], [], NOTHING_FOUND]);
});

test("sources: “In progress…” shows while the lists load, and the table follows when they are in", async () => {
  const { stand } = await open({ loading: true });
  const before = q(".count").textContent;
  await stand.listsMoved({ loading: false });
  await settled();
  expect([before, q(".count").textContent]).toEqual(["In progress…", "7 on · 15,256 curves"]);
});

// ---------------------------------------------------------------- when the lists load

test("sources: the lists load half a second after the last change, once for several; closing loads them at once", async () => {
  await open();
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
  try {
    await press(turn(SUPER));
    vi.advanceTimersByTime(LOAD_AFTER_MS - 1);
    await press(turn("Precogvision"));
    vi.advanceTimersByTime(LOAD_AFTER_MS - 1);
    const before = asks("db_refresh").length;
    vi.advanceTimersByTime(1);
    const after = asks("db_refresh");
    await press(turn(SUPER));
    await key("Escape");
    expect([before, after, asks("db_refresh").length, called().slice(-2).map((c) => c.name)]).toEqual([
      0,
      [{ force: false }],
      2,
      ["db_refresh", "win_close"],
    ]);
  } finally {
    vi.useRealTimers();
  }
});

test("sources: closed straight after a database was switched off or on, it never reaches for its deleted tree", async () => {
  const { stand, unmount } = await open();
  await fireEvent.click(turn(SUPER));
  unmount();
  await settled();
  expect(stand.saved?.databases.off).toEqual([SUPER_URL]);
});

test("sources: Update the lists asks for them anew, Search again searches This PC anew, and the folder button opens the downloads", async () => {
  await open();
  for (const name of ["sources-update", "sources-search-again", "sources-downloads"]) await press(guide(name));
  expect([asks("db_refresh"), asks("lib_scan"), asks("eq_open_folder")]).toEqual([[{ force: true }], [{ force: true }], [{ what: "downloads" }]]);
});

test("sources: a change that can't be saved says so and is not kept", async () => {
  await open();
  also({
    eq_save_settings: () => {
      throw cmdError("words", "The disk is full");
    },
  });
  await press(turn(SUPER));
  expect([line(), state(SUPER)[0]]).toEqual(["Couldn't save settings: The disk is full", "true"]);
});

// ---------------------------------------------------------------- Add a database

test("sources: the gray line above squig.link's list is hidden while the list loads, and shows when the list did not load and with the number of databases", async () => {
  const { stand } = await open({ directory: null });
  let go = () => {};
  const loads = new Promise<void>((r) => (go = r));
  const answer = stand.handlers().db_directory as () => { items: [] };
  also({
    db_directory: async () => {
      await loads;
      return answer();
    },
  });
  const seen = () => [q("dialog.win p.small")?.textContent, q("dialog.win [data-empty]")?.textContent];
  await press(guide("sources-add-database"));
  const loading = seen();
  go();
  await settled();
  const failed = seen();
  await press(guide("sources-add-close"));
  stand.directory = [
    { name: "Example", type: "IEMs", group: "iem", url: "https://example.squig.link/" },
    { name: "Sample", type: "IEMs", group: "iem", url: "https://sample.squig.link/" },
  ];
  await press(guide("sources-add-database"));
  expect([loading, failed, seen()]).toEqual([
    [undefined, "Loading squig.link's list…"],
    [
      "You can still add a database by URL below",
      "Couldn't load squig.link's list. Check your connection and reopen Sources in 10 minutes.",
    ],
    ["2 squig.link databases", undefined],
  ]);
});

test("sources: squig.link's list marks those added; a click puts an address in the box, a double-click adds it, and the dialog stays", async () => {
  const { stand } = await open();
  await press(guide("sources-add-database"));
  const marks = () => all(".one").map((r) => r.querySelector(".acc")?.textContent);
  const before = marks();
  await press(all(".one")[0]);
  const box = guide<HTMLInputElement>("sources-add-url").value;
  await fireEvent.dblClick(all(".one")[0]);
  await settled();
  expect([before, box, stand.saved?.databases.extra, marks(), !!q("dialog.win"), line()]).toEqual([
    ["", "", "✓ Added"],
    "https://example.squig.link/",
    ["https://example.squig.link/"],
    ["✓ Added", "", "✓ Added"],
    true,
    "Database added. Loading list…",
  ]);
  await undo();
  expect(stand.saved?.databases.extra).toEqual([]);
});

test("sources: squig.link's list shows 60 at once and how many more, and its search finds by name and type", async () => {
  const many = Array.from({ length: 90 }, (_, i) => ({ name: `Site ${i}`, type: i % 2 ? "5128" : "IEMs", group: "iem", url: `https://s${i}.squig.link/` }));
  await open({ directory: many });
  await press(guide("sources-add-database"));
  const first = [all(".one").length, q(".more").textContent];
  await type("sources-add-search", "site 5128");
  const some = all(".one").length;
  await type("sources-add-search", "zzz");
  expect([first, some, all(".one").length, q("dialog.win [data-empty]").textContent]).toEqual([
    [60, "30 more: keep typing to filter"],
    45,
    0,
    "No matches. Try a different search.",
  ]);
});

test("sources: squig.link's list with one address twice shows every database, and both are marked once it is added", async () => {
  const lab = (type: string) => ({ name: "Lab A", type, group: "iem", url: "https://laba.squig.link/" });
  const other = { name: "Other", type: "IEMs", group: "iem", url: "https://other.squig.link/" };
  await open({ directory: [lab("IEMs"), lab("Headphones"), other] });
  await press(guide("sources-add-database"));
  const shown = () => all(".one").map((r) => [...r.children].map((c) => c.textContent).join(" ").trim());
  const first = [shown(), q("dialog.win p.small").textContent, q("dialog.win [data-empty]")?.textContent];
  await type("sources-add-search", "lab");
  const found = shown();
  await fireEvent.dblClick(all(".one")[1]);
  await settled();
  expect([first, found, shown()]).toEqual([
    [["Lab A IEMs", "Lab A Headphones", "Other IEMs"], "3 squig.link databases", undefined],
    ["Lab A IEMs", "Lab A Headphones"],
    ["Lab A IEMs ✓ Added", "Lab A Headphones ✓ Added"],
  ]);
});

test("sources: a database added says “Database added” offline, and “Database added. Loading list…” online", async () => {
  const said = [];
  for (const offline of [true, false]) {
    const { unmount } = await open({ offline });
    await press(guide("sources-add-database"));
    await type("sources-add-url", "https://example.squig.link/");
    guide("sources-add-url").focus();
    await key("Enter");
    said.push(line());
    unmount();
  }
  expect(said).toEqual(["Database added", "Database added. Loading list…"]);
});

// ---------------------------------------------------------------- the folders

test("sources: an empty list of folders says that Downloads, Documents, Desktop and Music are searched", async () => {
  await open();
  expect(q(".folder-list").textContent?.trim()).toBe(NO_FOLDERS);
});

test("sources: Add a folder… opens Windows' folder dialog and adds the folder chosen at the end, a row each; a folder already in the list is said in a bubble", async () => {
  const { stand } = await open();
  bubbles.tell.mockClear();
  for (const picked of ["C:/Music", "D:\\Curves", "c:\\music\\"]) {
    dialogs.answer("folder", picked);
    await press(guide("sources-add-folder"));
  }
  expect([stand.saved?.library.folders, all(".path").map((p) => p.textContent), bubbles.tell.mock.calls, dialogs.asked]).toEqual([
    ["C:\\Music", "D:\\Curves"],
    ["C:\\Music", "D:\\Curves"],
    [[guide("sources-add-folder"), "Folder already added"]],
    Array(3).fill(["folder", "Add a folder"]),
  ]);
});

test("sources: a folder's ✕ removes it, with “Removed …” and Undo; Undo puts it back in its place; with none left, the list says what is searched", async () => {
  const settings = { databases: { off: [], extra: [], extra_off: [] }, library: { folders: ["C:\\Music", "D:\\Curves"] } };
  const { stand } = await open({ settings });
  const x = () => q("[data-guide^='sources-remove-folder']");
  await press(x());
  const removed = [stand.saved?.library.folders, line()];
  await undo();
  const undone = stand.saved?.library.folders;
  await press(x());
  await press(x());
  expect([removed, undone, stand.saved?.library.folders, q(".folder-list").textContent?.trim()]).toEqual([
    [["D:\\Curves"], "Removed “Music”"],
    ["C:\\Music", "D:\\Curves"],
    [],
    NO_FOLDERS,
  ]);
});

test("sources: a folder added can be undone, and This PC is searched again after either", async () => {
  const { stand } = await open();
  dialogs.answer("folder", "C:/Music");
  await press(guide("sources-add-folder"));
  const said = line();
  await undo();
  await key("Escape");
  expect([said, stand.saved?.library.folders, asks("lib_scan")]).toEqual(["Added “Music”", [], [{ force: false }]]);
});

test("sources: Undo puts back a folder that the list had twice, in its place", async () => {
  const folders = ["C:\\Music", "D:\\Curves", "C:\\Music"];
  const { stand } = await open({ settings: { databases: { off: [], extra: [], extra_off: [] }, library: { folders } } });
  await press(q("[data-guide^='sources-remove-folder']"));
  await undo();
  expect([stand.saved?.library.folders, all(".path").length]).toEqual([folders, 3]);
});

// ---------------------------------------------------------------- the keys, names and Help

test("sources: Esc closes Add a database first, then the window", async () => {
  await open();
  await press(guide("sources-add-database"));
  await fireEvent.keyDown(guide("sources-add-search"), { key: "Escape" });
  await settled();
  const first = asks("win_close").length;
  await press(guide("sources-add-close"));
  await key("Escape");
  expect([first, asks("win_close").length]).toEqual([0, 1]);
});

test("help: Find…, Which measurement, History and Sources show the lines of the text survey (area 22), and the controls whose line went keep their name and their Help entry", async () => {
  await open();
  const folders = q(".folder-list");
  expect([folders, list()].map((el) => [el.getAttribute("aria-label"), el.getAttribute("aria-description"), entryOfElement(el)])).toEqual([
    ["Folders to search", null, "set-library-folders"],
    ["Online databases", null, "set-databases"],
  ]);
});

test("sources: every control has a name a screen reader reads and a place for the Guide", async () => {
  await open({
    settings: { databases: { off: [], extra: MINE, extra_off: [] }, library: { folders: ["C:\\Music"] } },
  });
  await press(guide("sources-add-database"));
  await tick();
  expect(conventionProblems(document.body, { skip: ".undo" })).toEqual([]);
});
