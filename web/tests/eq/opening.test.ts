// Make an EQ opening: whole or not at all, what it says once, the move of an older copy's files, and what waits for it.
// Ported from tests\ui\test_opening_in_steps.py, test_opening.py, test_page.py and test_your_files_words.py (names
// kept). Not here: the page made in steps and ahead of time (plan T4), and Qt's own windows.

import { fireEvent, waitFor } from "@testing-library/svelte";
import { emit } from "@tauri-apps/api/event";
import { tick } from "svelte";
import { beforeEach, expect, test } from "vitest";
import { bubbleWords, closeBubble } from "../../src/lib/ui/bubbles.svelte";
import { NO_PICTURE } from "../../src/screens/eq/layout/pictures.svelte";
import { boxes } from "../../src/screens/main/boxes.svelte";
import { savesDone } from "../../src/screens/main/settings/saves";
import { fromRust, LOG } from "../main/fixture";
import { also, cmdError, conventionProblems, dialogs } from "../kit";
import { argsOf, box, count, FEATURES, frame, held, key, names, openEq, press, Studio, told } from "./fixture";
import { giveParts } from "./parts";

beforeEach(() => {
  giveParts();
  boxes.clear();
  closeBubble("say"); // (it is the program's, not the page's)
});

test("ui: the EQ screen opens with the app's files and draws them (the curves, the automatic settings)", async () => {
  also(new Studio().handlers());
  const w = await openEq();
  expect([w.title(), w.curves(), w.names()]).toEqual([
    "HD 600 → Harman 2018",
    ["target", "meas"],
    { Target: true, Measurement: true },
  ]);
  expect(w.words("error-without-eq")?.replace(/\s+/g, " ")).toBe("Error without EQ 2.23 dB");
  expect(names().indexOf("files_old_places")).toBeLessThan(names().indexOf("eq_open"));
  expect(argsOf("eq_curves")).toEqual([{ settings: expect.any(Object), seq: 1 }]);
  expect(conventionProblems(w.c, { skip: "[role='tab']" })).toEqual([]);
});

test("review: the online database lists are loaded when Make an EQ opens (offline: the saved ones)", async () => {
  const studio = new Studio();
  also(studio.handlers());
  const w = await openEq();
  // (eq_open starts them; once they are in, a target's rig may be known, and with it its conversion)
  studio.rig = { ...studio.rig, applied: true, unit: null, meas_rig: "5128" };
  await fromRust("lists", { loading: true, count: 0, changes: 1 });
  expect(count("eq_state")).toBe(0);
  await fromRust("lists", { loading: false, count: 9, changes: 2 });
  await waitFor(() => expect(Object.keys(w.names())).toContain("Target (for the 5128)"));
  await fromRust("lists", { loading: false, count: 9, changes: 2 });
  expect(count("eq_state")).toBe(1);
});

test("eq page: once first shown, what it kept is said: the files set aside (one box) and the status line (AutoEQ Local's files brought over)", async () => {
  const studio = new Studio();
  studio.notices = {
    imported: "Imported 3 files from AutoEQ Local. Your original AutoEQ Local files were kept.",
    set_aside: ["Couldn't read settings.json.", "Couldn't read history.json. Backed up as history.json.bad."],
  };
  also(studio.handlers());
  await openEq();
  await waitFor(() => expect(document.querySelector("[data-layer]")?.textContent).toContain("Imported 3 files"));
  expect([box("AutoEQ Studio")?.querySelector(".win-body")?.textContent, boxes.shown?.words]).toEqual(
    Array(2).fill("Couldn't read settings.json.\n\nCouldn't read history.json. Backed up as history.json.bad."),
  );
  press(box("AutoEQ Studio")!, "OK");
  await tick();
  expect(boxes.shown).toBeUndefined();
});

test("eq page: made while you're on another screen, it says nothing there; what it kept is said once it shows", async () => {
  const curves = held<void>();
  const studio = new Studio();
  studio.notices = { imported: "Imported 3 files from AutoEQ Local.", set_aside: ["Couldn't read settings.json."] };
  also(studio.handlers());
  also({ eq_curves: async (a) => (await curves.answer, studio.curves(a.settings ?? {}, a.seq ?? null)) });
  const w = await openEq({ waits: false });
  await waitFor(() => expect(count("eq_curves")).toBe(1));
  w.shell.show("devices");
  curves.give();
  await waitFor(() => expect(w.shell.eq).toBe("ready"));
  w.eq.say("Said by a part");
  await frame();
  expect([boxes.shown, bubbleWords("say")]).toEqual([undefined, ""]);
  w.shell.show("eq");
  await waitFor(() => expect(boxes.shown?.words).toBe("Couldn't read settings.json."));
  await waitFor(() => expect(bubbleWords("say")).toContain("Said by a part"));
  // (once it has been seen, it says what it has to say at once, on another screen too)
  boxes.clear();
  w.shell.show("devices");
  w.eq.say("Later");
  await waitFor(() => expect(bubbleWords("say")).toContain("Later"));
  expect(boxes.shown).toBeUndefined();
});

test("eq page: This PC is searched once the page has been seen: not while it's made ahead unseen (searching it then shared Python's lock with the window, and the steps took longer), then once it's shown", async () => {
  const curves = held<void>();
  const studio = new Studio();
  also(studio.handlers());
  also({ eq_curves: async (a) => (await curves.answer, studio.curves(a.settings ?? {}, a.seq ?? null)) });
  const w = await openEq({ waits: false });
  w.shell.show("devices");
  curves.give();
  await waitFor(() => expect(w.shell.eq).toBe("ready"));
  await frame();
  expect(count("lib_scan")).toBe(0);
  w.shell.show("eq");
  await waitFor(() => expect(count("lib_scan")).toBe(1));
  w.shell.show("devices");
  w.shell.show("eq");
  await frame();
  expect(count("lib_scan")).toBe(1);
});

test("eq page: the main window knows these words as a failed opening (the Guide stops waiting), and the log they name has a full path", async () => {
  also(new Studio().handlers());
  also({
    page_fault: undefined,
    eq_open: () => {
      throw cmdError("internal", "the settings can't be read");
    },
  } as never);
  const w = await openEq({ waits: false });
  await waitFor(() => expect(w.shell.eq).toBe("failed"));
  await tick();
  expect(w.c.querySelector("[role='alert']")?.textContent).toBe(
    `Couldn't open Make an EQ: the settings can't be read\nCheck ${LOG} for details.`,
  );
});

test("eq page: “/” (Find…), Ctrl+V (a picture into the tracer) and a picture dropped on the page do nothing until the page is ready (while it's made, they'd open over half a page); ready, “/” opens Find…", async () => {
  const curves = held<void>();
  const studio = new Studio();
  also(studio.handlers());
  also({
    eq_curves: async (a) => (await curves.answer, studio.curves(a.settings ?? {}, a.seq ?? null)),
    trace_load: () => ({ state: { status: "" } }) as never,
  });
  const all = async () => {
    key("/");
    key("v", { ctrlKey: true });
    await emit("tauri://drag-drop", { paths: ["C:\\graph.png"] });
    await tick();
  };
  const w = await openEq({ waits: false });
  await waitFor(() => expect(names()).toContain("eq_curves"));
  await all();
  expect(names()).not.toEqual(expect.arrayContaining(["win_open"]));
  expect(names()).not.toEqual(expect.arrayContaining(["trace_load"]));
  curves.give();
  await waitFor(() => expect(w.shell.eq).toBe("ready"));
  await all();
  await waitFor(() => expect(argsOf("win_open").map((a) => a.label)).toEqual(["find", "tracer", "tracer"]));
});

test("review: “/” opens Find…; a picture pasted on Make an EQ opens the tracer with it", async () => {
  also(new Studio().handlers());
  let status = "";
  also({ trace_load: () => ({ state: { status } }) as never });
  const w = await openEq();
  await told({ type: "PreviewAdd", key: "k1", name: "Other", kind: "measurement", vals: [], body: {} });
  key("/");
  await waitFor(() => expect(count("win_open")).toBe(1));
  expect(argsOf("win_open")[0]).toEqual({
    label: "find",
    args: {
      kind: "measurement",
      previews: ["k1"],
      measurements: [
        { name: "HD 600", files: [{ name: "HD 600 L.txt", included: true }, { name: "HD 600 R.txt", included: true }] },
        { name: "IE 900", files: [{ name: "IE 900.txt", included: false }] },
      ],
    },
  });
  key("v", { ctrlKey: true });
  await waitFor(() => expect(argsOf("win_open")[1]?.label).toBe("tracer"));
  expect(argsOf("trace_load")).toEqual([{ from: "files", away: true }]);
  // (with no picture on the clipboard nothing opens; a dropped file that is no picture is left alone)
  status = NO_PICTURE;
  key("v", { ctrlKey: true });
  await waitFor(() => expect(count("trace_load")).toBe(2));
  await emit("tauri://drag-drop", { paths: ["C:\\curve.txt"] });
  // (of several files dropped at once, the first picture)
  await emit("tauri://drag-drop", { paths: ["C:\\curve.txt", "C:\\graph.TIFF", "C:\\b.png"] });
  await waitFor(() => expect(argsOf("trace_load")[2]).toEqual({ from: "drop", path: "C:\\graph.TIFF", away: true }));
  await waitFor(() => expect(count("win_open")).toBe(3));
  // (typed in a box, "/" and Ctrl+V are the box's; on another screen they are not this page's)
  const typing = document.createElement("input");
  document.body.append(typing);
  typing.focus();
  key("/");
  key("v", { ctrlKey: true });
  typing.remove();
  w.shell.show("devices");
  await tick();
  key("/");
  expect([count("win_open"), count("trace_load")]).toEqual([3, 3]);
});

test("eq page: a picture pasted or dropped on Make an EQ over curves traced in the tracer asks here first: No leaves the tracer as it is and closed, Yes loads the picture and opens it", async () => {
  also(new Studio().handlers());
  const ask = { title: "Replace image", words: "Replace the image and traced curves in the tracer?" };
  also({ trace_load: ({ yes }) => ({ state: { status: "" }, ask: yes ? null : ask }) as never });
  await openEq();
  const answer = async (text: string) => {
    await waitFor(() => expect(document.activeElement?.textContent).toBe("No"));
    const box = document.activeElement?.closest("dialog") as HTMLDialogElement;
    expect([box.ariaLabel, box.querySelector(".win-body")?.textContent?.trim()]).toEqual([ask.title, ask.words]);
    await fireEvent.click([...box.querySelectorAll("button")].find((b) => b.textContent === text) as HTMLButtonElement);
    await waitFor(() => expect(box.open).toBe(false));
  };
  key("v", { ctrlKey: true });
  await answer("No");
  await tick();
  expect([count("trace_load"), count("win_open")]).toEqual([1, 0]);
  key("v", { ctrlKey: true });
  await answer("Yes");
  await waitFor(() => expect(argsOf("win_open").map((a) => a.label)).toEqual(["tracer"]));
  await emit("tauri://drag-drop", { paths: ["C:\\graph.png"] });
  await answer("Yes");
  await waitFor(() => expect(count("win_open")).toBe(2));
  expect(argsOf("trace_load").slice(2)).toEqual([
    { from: "files", away: true, yes: true },
    { from: "drop", path: "C:\\graph.png", away: true },
    { from: "drop", path: "C:\\graph.png", away: true, yes: true },
  ]);
});

test("features: with Trace hidden (as in Simple), a picture pasted or dropped on Make an EQ opens the tracer with it all the same", async () => {
  const shown = FEATURES.filter((f) => f !== "trace");
  also(new Studio().handlers({ features: { mode: "custom", on: shown, defaults: true, shown } }));
  also({ trace_load: () => ({ state: { status: "" } }) as never });
  await openEq();
  key("v", { ctrlKey: true });
  await waitFor(() => expect(argsOf("win_open").map((a) => a.label)).toEqual(["tracer"]));
  await emit("tauri://drag-drop", { paths: ["C:\\graph.png"] });
  await waitFor(() => expect(argsOf("win_open").map((a) => a.label)).toEqual(["tracer", "tracer"]));
  expect(argsOf("trace_load").map((a) => a.from)).toEqual(["files", "drop"]);
});

test("your files: an older copy's files are offered before Make an EQ opens; moved, said, and it opens with them", async () => {
  const studio = new Studio();
  also(studio.handlers());
  also({
    files_old_places: { offer: true, folder: "C:\\New", places: ["C:\\Old\\inputs"], count: 3 },
    files_move_old: { folder: "C:\\New", moved: 3, renamed: 1, highest: 2 },
  });
  const w = await openEq({ waits: false });
  const title = "Your AutoEQ Studio files";
  await waitFor(() => expect(box(title)).not.toBeNull());
  const buttons = [...box(title)!.querySelectorAll(".win-foot button")].map((b) => b.textContent?.trim());
  expect([buttons, document.activeElement?.textContent?.trim(), count("eq_open")]).toEqual([
    ["Not at this time", "Select a different folder", "Move them"],
    "Move them",
    0,
  ]);
  expect(box(title)!.querySelector(".win-body")?.textContent).toContain(
    "C:\\New\n\nFound 3 files from a previous version in:\nC:\\Old\\inputs\n\nMove them to the current folder? Existing files won't be overwritten.",
  );
  expect(conventionProblems(box(title)!)).toEqual([]);
  press(box(title)!, "Move them");
  await waitFor(() => expect(box(title)?.textContent).toContain("Moved 3 files to C:\\New."));
  expect([argsOf("files_move_old"), count("eq_open")]).toEqual([[{ choice: "move" }], 0]);
  press(box(title)!, "OK");
  await waitFor(() => expect(w.shell.eq).toBe("ready"));
  expect(document.querySelector("dialog[open]")).toBeNull();
});

test("your files: not now opens the page as it is; a different folder is checked, gets the files, and the app starts again with it, nothing loaded meanwhile", async () => {
  const studio = new Studio();
  const title = "Your AutoEQ Studio files";
  also(studio.handlers());
  const problems = ["That folder can't be used", null];
  also({
    files_old_places: { offer: true, folder: "C:\\New", places: ["C:\\Old"], count: 1 },
    files_folder_check: () => problems.shift() ?? null,
    files_move_old: () => {
      throw cmdError("words", "a file is open");
    },
    files_folder_change: { moved: { moved: 0, renamed: 0, highest: 0 }, folder: "D:\\Mine", restart: true },
    app_restart: null,
  });
  dialogs.answer("folder", "D:\\Mine");
  const later = await openEq({ waits: false });
  await waitFor(() => expect(box(title)).not.toBeNull());
  box(title)!.dispatchEvent(new Event("cancel", { cancelable: true }));
  await waitFor(() => expect(later.shell.eq).toBe("ready"));
  expect([count("files_move_old"), count("eq_open")]).toEqual([0, 1]);
  later.unmount();

  const w = await openEq({ waits: false });
  await waitFor(() => expect(box(title)).not.toBeNull());
  press(box(title)!, "Select a different folder");
  await waitFor(() => expect(box(title)?.textContent).toContain("That folder can't be used"));
  press(box(title)!, "OK");
  await waitFor(() => expect(box(title)?.textContent).toContain("Couldn't move all files (a file is open). You'll be prompted"));
  // (the folder is yours first: a move that stops halfway has left its files where the app looks)
  const order = names().filter((n) => n === "files_folder_change" || n === "files_move_old");
  expect([order, argsOf("files_folder_change"), argsOf("files_move_old")]).toEqual([
    ["files_folder_change", "files_move_old"],
    [{ folder: "D:\\Mine", move: false }],
    [{ choice: "move", folder: "D:\\Mine" }],
  ]);
  press(box(title)!, "OK");
  await waitFor(() => expect(count("app_restart")).toBe(1));
  await frame();
  expect([w.shell.eq === "ready", count("eq_open")]).toEqual([false, 1]);
});

test("your files: an older copy's folders that can't be looked at keep nothing from opening", async () => {
  also(new Studio().handlers());
  also({
    files_old_places: () => {
      throw cmdError("words", "no access");
    },
  });
  expect((await openEq()).title()).toBe("HD 600 → Harman 2018");
});

test("profiles: Edit in Make an EQ hands its profile over once, when the page is ready and the part that opens it is there; the newest of two", async () => {
  also(new Studio().handlers());
  const w = await openEq();
  w.shell.show("devices");
  w.shell.show("eq", { profile: "p1" });
  await tick();
  w.shell.show("eq", { profile: "p2" });
  await tick();
  const given: string[] = [];
  const off = w.eq.onProfile((id) => given.push(id));
  expect([w.shell.goal, given]).toEqual([null, ["p2"]]);
  w.shell.show("eq", { profile: "p3" });
  await tick();
  off();
  expect(given).toEqual(["p2", "p3"]);
});

test("profiles: Edit in Make an EQ while the page opens waits until it is ready", async () => {
  const curves = held<void>();
  const studio = new Studio();
  also(studio.handlers());
  also({ eq_curves: async (a) => (await curves.answer, studio.curves(a.settings ?? {}, a.seq ?? null)) });
  const w = await openEq({ waits: false });
  await waitFor(() => expect(names()).toContain("eq_curves"));
  w.shell.show("eq", { profile: "p1" });
  await tick();
  const early = w.shell.goal?.profile;
  curves.give();
  await waitFor(() => expect(w.shell.eq).toBe("ready"));
  await tick();
  const given: string[] = [];
  w.eq.onProfile((id) => given.push(id));
  expect([early, w.shell.goal, given]).toEqual(["p1", null, ["p1"]]);
});

test("a restore, a move of your files and Settings' Features wait for what Make an EQ still saves", async () => {
  const studio = new Studio();
  const saved = held<void>();
  const save = studio.handlers().eq_save_settings as (a: never) => unknown;
  also(studio.handlers());
  also({ eq_save_settings: (async (a: never) => (await saved.answer, save(a))) as never });
  const w = await openEq();
  w.eq.set({ "scoring.band_hz": [30, 9000] });
  let done = false;
  const all = savesDone().then(() => (done = true));
  await frame();
  const early = done;
  saved.give();
  await all;
  expect([early, done]).toEqual([false, true]);
});

test("a quit waits for the edits of an EQ that aren't in Rust yet: the one on its way and the newest after it", async () => {
  const studio = new Studio();
  also(studio.handlers());
  const w = await openEq();
  const [first, now] = [held<null>(), studio.handlers().eq_edit as (a: unknown) => unknown];
  also({ eq_edit: (a) => first.answer.then(() => now(a)) as never });
  const peak = (gain: number) => [{ type: "PK", freq: 100, gain, q: 1, enabled: true }];
  w.eq.showEq({ id: "1", filters: peak(0) });
  for (const gain of [1, 2, 3]) w.eq.edit(peak(gain));
  await waitFor(() => expect(count("eq_edit")).toBe(1));
  let done = false;
  const all = savesDone().then(() => (done = true));
  await frame();
  const early = done;
  first.give(null);
  await all;
  const gains = argsOf("eq_edit").map((a) => (a.filters as { gain: number }[])[0].gain);
  expect([early, gains]).toEqual([false, [1, 3]]);
});

test("the page made again shows the tab and the previews it had, and doesn't offer the move again", async () => {
  const studio = new Studio();
  also(studio.handlers());
  const body = { src: "db", id: "x" } as const;
  also({ session_load: { eq: { pane: "result", previews: [{ key: "k", name: "Kept", vals: [], body }] } } });
  const w = await openEq();
  await waitFor(() => expect(w.names()).toHaveProperty("Kept (preview)"));
  expect([w.eq.pane, count("files_old_places")]).toEqual(["result", 0]);
  await fromRust("window-hiding");
  expect(argsOf("session_save")).toEqual([
    { eq: { pane: "result", previews: [{ key: "k", name: "Kept", vals: expect.any(Array), body }] }, "eq-adjust": false },
  ]);
});

test("hidden values: Simple shows the graph as at the start, and ends the blind test that ran (the versions with their names)", async () => {
  // (the blind test is Listen's, W8)
  const studio = new Studio();
  let features = { mode: "advanced", on: [] as string[], defaults: true, shown: ["graph_views"] };
  let graph = { view: "rel", y: "40", channels: true, hidden: [] as string[] };
  also(studio.handlers());
  const { app_state } = studio.handlers();
  also({
    app_state: (a) => ({ ...(app_state as (a: unknown) => object)(a), features, ui: { graph } }) as never,
    features_set: (a) => ({ features, settings: { ...a.settings, eq_app: "kept" }, changed: ["eq settings"] }),
  });
  const w = await openEq();
  expect([w.unit(), w.eq.setting("eq_app")]).toEqual(["Δ dB", "kept"]);
  features = { mode: "simple", on: [], defaults: true, shown: [] };
  graph = { view: "abs", y: "auto", channels: false, hidden: [] };
  studio.settings = { ...studio.settings, eq_app: "" };
  await fromRust("switcher", { what: "settings" });
  await waitFor(() => expect(w.unit()).toBe("dB"));
  await waitFor(() => expect(w.eq.setting("eq_app")).toBe(""));
});

/** Rust's side of Settings › Features and of the graph's views: the selection now, and "graph" of settings.json. */
function withFeatures(studio: Studio, shown: string[], view: string) {
  const rust = {
    features: { mode: "custom", on: shown, defaults: true, shown },
    graph: { view, y: "auto", channels: false, hidden: [] as string[] },
  };
  const { app_state } = studio.handlers();
  also({
    app_state: (a) =>
      ({ ...(app_state as (a: unknown) => object)(a), features: rust.features, ui: { graph: rust.graph } }) as never,
    app_set_ui: (a) => {
      if (a.key === "graph") rust.graph = { ...rust.graph, ...(a.value as object) };
      return null;
    },
  });
  return rust;
}

test("hidden values: a view that Settings › Features put aside isn't saved again by a later click on a curve's name", async () => {
  const studio = new Studio();
  also(studio.handlers());
  const rust = withFeatures(studio, ["graph_views"], "abs");
  const w = await openEq();
  w.eq.setView({ view: "rel" });
  await waitFor(() => expect(rust.graph.view).toBe("rel"));
  rust.features = { mode: "simple", on: [], defaults: true, shown: [] };
  rust.graph = { ...rust.graph, view: "abs" };
  await fromRust("switcher", { what: "settings" });
  await waitFor(() => expect(w.unit()).toBe("dB"));
  await fireEvent.click(w.name("Target"));
  await waitFor(() => expect(rust.graph.hidden).toEqual(["target"]));
  expect([rust.graph.view, argsOf("app_set_ui").at(-1)!.value]).toEqual(["abs", { hidden: ["target"] }]);
});

test("hidden values: a page that opens in Simple with a view put aside as it opens shows the graph as at the start", async () => {
  const studio = new Studio();
  also(studio.handlers());
  const rust = withFeatures(studio, [], "rel");
  also({
    features_set: (a) => {
      rust.graph = { ...rust.graph, view: "abs" };
      return { features: rust.features, settings: a.settings!, changed: ["eq graph"] };
    },
  });
  const w = await openEq();
  expect([w.unit(), w.eq.view.view, w.guide("graph-view")]).toEqual(["dB", "abs", null]);
});

test("hidden values: Settings › Features changed while the page opens: it opens with what is in sight then", async () => {
  const curves = held<void>();
  const studio = new Studio();
  also(studio.handlers());
  const rust = withFeatures(studio, ["graph_views"], "rel");
  also({ eq_curves: async (a) => (await curves.answer, studio.curves(a.settings ?? {}, a.seq ?? null)) });
  const w = await openEq({ waits: false });
  await waitFor(() => expect(count("eq_curves")).toBe(1));
  rust.features = { mode: "simple", on: [], defaults: true, shown: [] };
  rust.graph = { ...rust.graph, view: "abs" };
  await fromRust("switcher", { what: "settings" });
  await waitFor(() => expect(w.shell.app.features.mode).toBe("simple"));
  curves.give();
  await waitFor(() => expect(w.shell.eq).toBe("ready"));
  await waitFor(() => expect([w.unit(), count("eq_state")]).toEqual(["dB", 1]));
});
