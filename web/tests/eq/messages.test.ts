// What the other windows tell Make an EQ (plan 2.10), its line at the window's bottom with Undo, and what it saves.
// Ported from tests\ui\test_page.py and test_picker.py (names kept).

import { fireEvent, waitFor } from "@testing-library/svelte";
import { tick } from "svelte";
import { beforeEach, expect, test, vi } from "vitest";
import type { FilesUsed } from "../../src/lib/api/types/FilesUsed.gen";
import type { JsonValue } from "../../src/lib/api/types/JsonValue.gen";
import type { Message } from "../../src/lib/api/types/Message.gen";
import { bubbleWords, closeBubble } from "../../src/lib/ui/bubbles.svelte";
import { Saves, savesDone } from "../../src/screens/eq/layout/saves";
import { boxes } from "../../src/screens/main/boxes.svelte";
import { also, cmdError } from "../kit";
import { argsOf, box, count, FILES, held, openEq, Studio, told } from "./fixture";
import { giveParts } from "./parts";

beforeEach(() => {
  giveParts();
  boxes.clear();
  closeBubble("say"); // (it is the program's, not the page's)
});

const line = () => bubbleWords("say");
const undo = () => fireEvent.click([...document.querySelectorAll<HTMLElement>("[data-layer] button")].find((b) => b.textContent!.trim() === "Undo")!);
type Choice = { active_target: string; excluded: string[] };
const files = (s: unknown) => (s as { files: Choice }).files;

/** Find used a measurement of the online databases: Rust's answer, its files and settings already Rust's. */
function use(studio: Studio): FilesUsed {
  const before = files(studio.settings);
  studio.files = { ...studio.files, measurements: [...studio.files.measurements, { name: "K 702.txt", included: true }] };
  studio.settings = {
    ...studio.settings,
    files: { ...before, excluded: ["IE 900.txt", "HD 600 L.txt", "HD 600 R.txt"] },
  };
  const { settings } = studio;
  return { kind: "measurement", name: "K 702", names: ["K 702.txt"], created: ["K 702.txt"], before, settings, inputs: studio.inputs() };
}

test("eq page: what was just done goes to the window's message line, with Undo beside it when it can be undone (Undo puts it back), none when it can't; no notice card on the page any more (it made the page jump)", async () => {
  const studio = new Studio();
  also(studio.handlers());
  also({
    files_remove: (a) => {
      studio.files = { ...studio.files, measurements: studio.files.measurements.filter((m) => !a.names!.includes(m.name)) };
      return { removed: a.names, settings: a.settings!, inputs: studio.inputs() } as never;
    },
  });
  const w = await openEq();
  await told({ type: "FileUsed", answer: use(studio) as unknown as JsonValue, say: "" });
  await waitFor(() => expect(w.title()).toBe("K 702 → Harman 2018"));
  await waitFor(() => expect(line()).toContain("Measurement set to “K 702” (1 file)"));
  await undo();
  await waitFor(() => expect(w.title()).toBe("HD 600 → Harman 2018"));
  // (the choice goes back before the files that the Use made go)
  expect(argsOf("files_remove").map((a) => [a.kind, a.names, files(a.settings).excluded])).toEqual([
    ["measurement", ["K 702.txt"], ["IE 900.txt"]],
  ]);
  expect(files(studio.settings).excluded).toEqual(["IE 900.txt"]);
  w.eq.say("Settings saved");
  await waitFor(() => expect(line()).toContain("Settings saved"));
  expect([...document.querySelectorAll("[data-layer] button")].map((b) => b.textContent!.trim())).not.toContain("Undo");
});

test("Undo of a Use leaves a choice made since as it is, and only the files that the Use made go", async () => {
  const studio = new Studio();
  also(studio.handlers());
  also({ files_remove: (a) => ({ removed: a.names, settings: a.settings!, inputs: studio.inputs() }) as never });
  const w = await openEq();
  await told({ type: "FileUsed", answer: use(studio) as unknown as JsonValue, say: "Measurement added" });
  await waitFor(() => expect(line()).toContain("Measurement added"));
  w.eq.chooseDevice("IE 900");
  await waitFor(() => expect(w.title()).toBe("IE 900 → Harman 2018"));
  await undo();
  await waitFor(() => expect(count("files_remove")).toBe(1));
  await w.eq.saved();
  expect(files(studio.settings).excluded).toEqual(["HD 600 L.txt", "HD 600 R.txt", "K 702.txt"]);
});

test("find: a file moved to Measurement is said in Find…'s own line with Undo (nothing behind it, in the main window's), and Undo moves it back", async () => {
  // (Find's own line is its unit's, W9; this is the main window's side)
  const studio = new Studio();
  also(studio.handlers());
  also({ files_move: null } as never);
  const w = await openEq();
  const moved: Message = { type: "FileMoved", kind: "measurement", name: "Flat.txt", before: { active_target: "Flat.txt" }, say: "" };
  await told(moved);
  await waitFor(() => expect(count("eq_curves")).toBe(2));
  expect(line()).toBe("");
  // (with Find closed, the words come here, with their Undo)
  await told({ ...moved, say: "“Flat” moved to Measurement" });
  await waitFor(() => expect(line()).toContain("“Flat” moved to Measurement"));
  await undo();
  await waitFor(() => expect(w.title()).toBe("HD 600 → Flat"));
  expect(argsOf("files_move")).toEqual([{ kind: "target", name: "Flat.txt", settings: expect.any(Object) }]);
  also({
    files_move: () => {
      throw cmdError("words", "Flat.txt is open");
    },
  });
  await told({ ...moved, say: "Moved" });
  await waitFor(() => expect(line()).toContain("Moved"));
  await undo();
  await waitFor(() => expect(box("Undo")?.textContent).toContain("Flat.txt is open"));
});

test("files changed by another window are the files in use at once; the settings changed here that aren't saved yet stay", async () => {
  const studio = new Studio();
  also(studio.handlers());
  const w = await openEq();
  const saving = held<void>();
  also({
    eq_save_settings: async (a) => {
      await saving.answer;
      studio.settings = { ...a.settings!, files: { active_target: "Flat.txt", excluded: ["IE 900.txt"] } };
      return { inputs: studio.inputs() };
    },
  });
  w.eq.set({ "history.eqd_before": false });
  await told({ type: "FilesTicked", answer: {} });
  expect(count("eq_state")).toBe(0); // (what this page saves is saved first)
  saving.give();
  await waitFor(() => expect(w.title()).toBe("HD 600 → Flat"));
  expect(w.eq.setting("history.eqd_before")).toBe(false);
  studio.settings = { ...studio.settings, rig_convert: { enabled: false } };
  await told({ type: "SettingsChanged" });
  await waitFor(() => expect(w.guide<HTMLInputElement>("rig-change")!.checked).toBe(false));
});

/** Adjust or History's keeps saved a setting, and its message is in; Rust's answer with it comes when the test lets it. */
async function changedElsewhere(studio: Studio, change: Record<string, unknown>) {
  const answer = held<void>();
  studio.settings = { ...studio.settings, ...change };
  const then = studio.state();
  also({ eq_state: async () => (await answer.answer, then) });
  await told({ type: "SettingsChanged" });
  await waitFor(() => expect(count("eq_state")).toBe(1));
  also({ eq_state: () => studio.state() });
  return answer.give as () => void;
}
const ADJUSTED = { target_adjust: { tilt: 2, bass_gain: 0 } };

test("a setting changed here while the ones of another window are on their way stays, and so does the other window's, on the page and saved", async () => {
  const studio = new Studio();
  also(studio.handlers());
  const w = await openEq();
  const answer = await changedElsewhere(studio, ADJUSTED);
  w.eq.set({ "history.eqd_before": false });
  const both = () => [w.eq.setting("history.eqd_before"), w.eq.setting("target_adjust.tilt")];
  expect(both()).toEqual([false, 0]); // (shown at once)
  // (saved now, the page's older settings would go over the other window's)
  await tick();
  expect(count("eq_save_settings")).toBe(0);
  answer();
  await waitFor(() => expect(both()).toEqual([false, 2]));
  await w.eq.saved();
  const kept = { history: { eqd_before: false, keep: "saved" }, ...ADJUSTED };
  expect(studio.settings).toMatchObject(kept);
  w.eq.set({ eq_app: "a" });
  await w.eq.saved();
  expect(studio.settings).toMatchObject({ ...kept, eq_app: "a" });
});

test("a target selected while the settings of another window are on their way stays selected, with the other window's settings", async () => {
  const studio = new Studio();
  also(studio.handlers());
  const w = await openEq();
  const answer = await changedElsewhere(studio, ADJUSTED);
  w.eq.chooseTarget("Flat.txt");
  answer();
  await waitFor(() => expect(w.title()).toBe("HD 600 → Flat"));
  await w.eq.saved();
  expect([w.eq.target, w.eq.setting("target_adjust.tilt")]).toEqual(["Flat.txt", 2]);
  expect(studio.settings).toMatchObject({ files: { active_target: "Flat.txt" }, ...ADJUSTED });
});

test("the settings of another window are taken when a change of the files follows them at once, and what is saved goes on after an answer that failed", async () => {
  const studio = new Studio();
  also(studio.handlers());
  const w = await openEq();
  const answer = await changedElsewhere(studio, ADJUSTED);
  studio.settings = { ...studio.settings, rig_convert: { enabled: false } };
  await told({ type: "SettingsChanged" });
  await told({ type: "InputsChanged" });
  answer();
  await waitFor(() => expect(w.eq.setting("rig_convert.enabled")).toBe(false));
  await w.eq.saved();
  const gate = held<void>();
  also({
    eq_state: async () => {
      await gate.answer;
      throw cmdError("words", "the disk is full");
    },
  });
  const before = count("eq_state");
  await told({ type: "SettingsChanged" });
  await waitFor(() => expect(count("eq_state")).toBe(before + 1));
  w.eq.set({ eq_app: "b" });
  gate.give();
  await waitFor(() => expect(line()).toContain("the disk is full"));
  await w.eq.saved();
  expect(studio.settings).toMatchObject({ eq_app: "b", rig_convert: { enabled: false } });
});

test("a message for a part that isn't there yet waits for it, and so does one that comes while the page opens", async () => {
  also(new Studio().handlers());
  const { eq_curves } = new Studio().handlers();
  const curves = held<void>();
  also({ eq_curves: async (a) => (await curves.answer, (eq_curves as (a: unknown) => never)(a)) });
  const w = await openEq({ waits: false });
  await waitFor(() => expect(count("eq_curves")).toBe(1));
  await told({ type: "ShowResult", run: 1, id: 7 });
  const { stand } = await import("./parts");
  await waitFor(() => expect(stand.eq).toBeNull());
  curves.give();
  await waitFor(() => expect(w.shell.eq).toBe("ready"));
  const [result, entry] = [vi.fn(), vi.fn()];
  const off = stand.eq!.on("ShowResult", result);
  stand.eq!.on("ShowHistoryEntry", entry);
  expect(result.mock.calls).toEqual([[{ type: "ShowResult", run: 1, id: 7 }]]);
  await told({ type: "ShowHistoryEntry", entry: {} as never });
  await told({ type: "ShowResult", run: 1, id: 8 });
  off();
  await told({ type: "ShowResult", run: 1, id: 9 });
  expect([result.mock.calls.map(([m]) => m.id), entry.mock.calls.length]).toEqual([[7, 8], 1]);
});

test("a setting goes to Rust in the moment it changes (a quit doesn't wait), one save at a time and the newest last; a window opens once they are saved", async () => {
  const studio = new Studio();
  also(studio.handlers());
  const w = await openEq();
  const first = held<void>();
  const sent: unknown[] = [];
  also({
    eq_save_settings: async (a) => {
      sent.push((a.settings as { eq_app: string }).eq_app);
      if (sent.length === 1) await first.answer;
      return { inputs: FILES };
    },
  });
  for (const app of ["a", "b", "c"]) w.eq.set({ eq_app: app });
  expect(sent).toEqual(["a"]);
  void w.eq.open("others");
  let done = false;
  void savesDone().then(() => (done = true));
  await tick();
  expect([count("win_open"), done]).toEqual([0, false]);
  first.give();
  await waitFor(() => expect(count("win_open")).toBe(1));
  expect([sent, done]).toEqual([["a", "c"], true]);
  // (it changed no curve)
  expect(count("eq_curves")).toBe(1);
  also({
    eq_save_settings: () => {
      throw cmdError("words", "the disk is full");
    },
  });
  w.eq.set({ eq_app: "d" });
  await waitFor(() => expect(line()).toContain("Couldn't save settings: the disk is full"));
});

test("saves: each answer is of a save that began after it was asked for, a failed one too", async () => {
  let value = 0;
  const gates = [held<number>(), held<number>()];
  const saves = new Saves(async () => {
    const mine = value;
    await (mine < 2 ? gates[mine].answer : null);
    if (mine === 0) throw new Error("no");
    return mine;
  });
  const one = saves.save();
  value = 1;
  const [two, same] = [saves.save(), saves.save()];
  expect(two).toBe(same);
  gates[0].give(0);
  await expect(one).rejects.toThrow("no");
  value = 2;
  const three = saves.save();
  gates[1].give(0);
  expect([await two, await three, saves.busy]).toEqual([1, 2, null]);
});
