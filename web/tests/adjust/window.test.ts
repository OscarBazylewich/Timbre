// Adjust the target beside Make an EQ, both in one page (test_adjust.py, test_settings_folds.py and test_help_tags.py's
// checks of it, names kept).

import { fireEvent, render, waitFor } from "@testing-library/svelte";
import { beforeEach, expect, test } from "vitest";
import { cmdError } from "../../src/lib/api/mock";
import { settled } from "../../src/lib/forms";
import { entryFor } from "../../src/lib/help";
import Adjust from "../../src/screens/adjust/Window.svelte";
import { MethodStudio, noWait, openMethod, settle } from "../eq-method/fixture";
import { argsOf, box, count, press } from "../eq/fixture";
import { also, conventionProblems } from "../kit";

const PARTS = ["Tilt", "Bass", "Half-tilt", "Ear gain", "Treble", "Air"];
const said = (el: Element | null | undefined) => el?.getAttribute("aria-description") ?? "";

beforeEach(() => noWait());

async function done(): Promise<void> {
  await settled();
  await settle();
  await settled();
  await settle();
}

async function open(studio = new MethodStudio()) {
  const page = await openMethod({ studio });
  const { container } = render(Adjust);
  await waitFor(() => {
    if (!container.querySelector(".grid")) throw new Error("no values yet");
  });
  const guide = <T extends HTMLElement = HTMLInputElement>(name: string) => container.querySelector<T>(`[data-guide='${name}']`)!;
  const input = (key: string) => guide(`box:target_adjust.${key}`);
  return {
    page,
    studio,
    c: container,
    guide,
    input,
    value: (key: string) => studio.setting(`target_adjust.${key}`),
    arrow: async (name: string) => {
      const b = [...container.querySelectorAll<HTMLElement>(".numberbox button")].find((x) => x.ariaLabel?.startsWith(name));
      if (!b) throw new Error(`no arrow ${name}`);
      await fireEvent.pointerDown(b);
      await fireEvent.pointerUp(b);
      b.click();
      await done();
    },
    type: async (key: string, words: string) => {
      input(key).focus();
      await fireEvent.input(input(key), { target: { value: words } });
      await done();
    },
    button: async (name: "adjust-clear" | "adjust-save") => {
      guide(name).focus();
      guide(name).click();
      await done();
    },
    message: () => container.querySelector(".said")!.textContent!.trim().replace(/\s*Undo$/, ""),
    undo: async () => {
      [...container.querySelectorAll<HTMLElement>(".said button")].find((b) => b.textContent!.trim() === "Undo")!.click();
      await done();
    },
  };
}

test("target: Adjust…, on the Target row, opens a window with the adjustments and no graph of its own; + and ↑ step the tilt and the target is drawn again; a gain's Hz and Q stay in place, greyed while it's 0; Clear the adjustments puts them back to 0 (Undo, in the window's own line, brings them back); the adjustments show under the Target row", async () => {
  const w = await open();
  const drawn = () => w.page.path("target");
  const flat = drawn();
  expect([w.guide("adjust-clear").disabled, w.guide("adjust-save").disabled, w.input("bass_freq").disabled]).toEqual([true, true, true]);
  await w.arrow("Tilt value (dB/oct) higher");
  await done();
  expect([w.value("tilt"), w.input("tilt").value]).toEqual([0.1, "0.1"]);
  await waitFor(() => expect(drawn()).not.toBe(flat));
  w.input("tilt").focus();
  await fireEvent.keyDown(w.input("tilt"), { key: "ArrowUp" });
  await done();
  expect([w.value("tilt"), w.input("tilt").value]).toEqual([0.2, "0.2"]);
  expect(w.page.c.textContent).toContain("tilt +0.2");
  await w.button("adjust-clear");
  expect([w.value("tilt"), w.input("tilt").value, w.guide("adjust-clear").disabled]).toEqual([0, "0", true]);
  expect(w.message()).toBe("Target adjustments reset to 0.");
  await w.undo();
  expect([w.value("tilt"), w.input("tilt").value]).toEqual([0.2, "0.2"]);
  await w.type("bass_gain", "3");
  expect([w.input("bass_freq").disabled, w.guide("box:target_adjust.bass_q").getAttribute("aria-disabled")]).toEqual([false, null]);
  await w.type("bass_gain", "0");
  expect(w.input("bass_freq").disabled).toBe(true);
  expect(w.c.querySelectorAll("svg [data-curve]")).toHaveLength(0);
});

test("target: Save as a target… (shown once the target is adjusted) keeps it as a target of its own, in use, the adjustments back to 0, drawn the same (its rig kept); Undo puts it all back", async () => {
  const studio = new MethodStudio().with({ "target_adjust.tilt": -0.5, "target_adjust.bass_gain": 4 });
  const w = await open(studio);
  const before = structuredClone(studio.settings);
  const FILE = "My bassy target.csv";
  also({
    target_save: (a) => {
      studio.files.targets.push(FILE);
      const settings = { ...a.settings!, files: { ...(a.settings!.files as object), active_target: FILE }, target_adjust: studio.state().defaults.target_adjust };
      studio.settings = settings;
      return { name: FILE, before: a.settings!, settings, inputs: studio.inputs() } as never;
    },
    files_remove: (a) => {
      studio.files.targets = studio.files.targets.filter((t) => !a.names!.includes(t));
      return { inputs: studio.inputs(a.settings!) } as never;
    },
  });
  w.guide("adjust-save").click();
  await waitFor(() => expect(box("Save as a target")).not.toBeNull());
  const asked = box("Save as a target")!;
  const name = asked.querySelector("input")!;
  expect(name.value).toBe("Harman 2018 (adjusted)");
  await fireEvent.input(name, { target: { value: "My bassy target" } });
  press(asked, "Save");
  await done();
  await done();
  expect(argsOf("target_save")[0]).toMatchObject({ name: "My bassy target", settings: { target_adjust: { tilt: -0.5, bass_gain: 4 } } });
  expect([studio.setting("files.active_target"), w.value("tilt"), w.value("bass_gain"), w.input("tilt").value]).toEqual([FILE, 0, 0, "0"]);
  expect(w.message()).toBe("Saved “My bassy target” as your active target");
  await w.undo();
  await done();
  expect(argsOf("files_remove")[0]).toMatchObject({ kind: "target", names: [FILE] });
  expect([studio.setting("files.active_target"), w.value("tilt"), w.value("bass_gain"), w.input("bass_gain").value]).toEqual(["Harman 2018.txt", -0.5, 4, "4"]);
  expect(studio.settings.target_adjust).toEqual(before.target_adjust);
});

test("a target that can't be saved says why in a box, and the values stay", async () => {
  const w = await open(new MethodStudio().with({ "target_adjust.tilt": 0.5 }));
  also({
    target_save: () => {
      throw cmdError("words", "Couldn't save the target: the disk is full.");
    },
  });
  w.guide("adjust-save").click();
  await waitFor(() => expect(box("Save as a target")).not.toBeNull());
  press(box("Save as a target")!, "Save");
  await done();
  expect(box("Save as a target")!.textContent).toContain("Couldn't save the target: the disk is full.");
  expect(w.value("tilt")).toBe(0.5);
});

test("Clear adjustments wins over what you typed: a wrong text goes with its red line, also from a box whose value was 0", async () => {
  const w = await open();
  await w.type("bass_gain", "3");
  await w.type("tilt", "abc");
  expect(w.input("tilt").classList.contains("bad")).toBe(true);
  await w.button("adjust-clear");
  expect([w.input("tilt").value, w.input("tilt").classList.contains("bad"), w.input("bass_gain").value]).toEqual(["0", false, "0"]);
});

test("a value changed in Make an EQ (an Undo there, a restore of the settings) shows in the window", async () => {
  const w = await open();
  w.page.eq.set({ "target_adjust.air_gain": -2 });
  await done();
  expect([w.input("air_gain").value, w.input("air_freq").disabled]).toEqual(["-2", false]);
});

test("a wrong value is red and not used, and nothing is said while you type; past a limit it moves to it as you leave the box, said", async () => {
  const w = await open();
  await w.type("tilt", "9");
  expect([w.input("tilt").ariaInvalid, w.value("tilt"), w.message()]).toEqual(["true", 0, ""]);
  w.input("tilt").blur();
  await done();
  expect([w.input("tilt").value, w.value("tilt"), w.message()]).toEqual(["3.7", 3.7, "Adjusted to 3.7 (allowed: -3.7 to 3.7)"]);
  await w.type("tilt", "abc");
  w.input("tilt").blur();
  await done();
  expect([w.input("tilt").value, w.value("tilt"), w.message()]).toEqual(["abc", 3.7, "Enter a number"]);
});

test("ui: Adjust…: the column title Value has no tooltip (the ⓘ after it has the words); Hz and Q have theirs", async () => {
  const w = await open();
  const head = Object.fromEntries([...w.c.querySelectorAll(".head")].map((h) => [h.textContent!.trim(), said(h)]));
  expect(head).toEqual({
    Value: "",
    Hz: "Shelf start frequency, or center frequency for half-tilt and ear gain",
    Q: "Shelf slope, or ear gain width",
  });
  expect(said(w.guide("adjust-about"))).toBe(
    "Use ↑/↓ or the scroll wheel in the Value and Q fields. Hz and Q apply only when value isn't 0.",
  );
});

test("help: Adjust the target: the name of a row and its value box show the same line and limits", async () => {
  const w = await open();
  const rows = Object.fromEntries([...w.c.querySelectorAll(".name")].map((n) => [n.textContent, said(n)]));
  const keys = ["tilt", "bass_gain", "halftilt_gain", "ear_gain", "treble_gain", "air_gain"];
  expect(Object.keys(rows)).toEqual(PARTS);
  expect(Object.values(rows)).toEqual(keys.map((k) => said(w.input(k))));
  expect(rows.Tilt).toMatch(/^Tilts the full target: − gives more bass, \+ gives more treble\nAllowed: /);
  expect(rows.Air).toMatch(/^Boosts \(\+\) or cuts \(−\) upper treble \(“air”\) above ~10 kHz\nAllowed: /);
  expect(PARTS.map((p) => rows[p].split("\n").length)).toEqual([2, 1, 2, 1, 1, 2]);
});

test("help: Adjust the target: an Hz box shows only its limits, a Q list no tooltip", async () => {
  const w = await open(new MethodStudio().with({ "target_adjust.bass_gain": 3, "target_adjust.ear_gain": 1 }));
  expect(said(w.input("bass_freq"))).toMatch(/^Allowed: [^\n]+$/);
  expect([said(w.input("bass_q")), said(w.input("ear_q"))]).toEqual(["", ""]);
});

test("every control of the window has its name, and its Help entry", async () => {
  const w = await open();
  expect(conventionProblems(w.c)).toEqual([]);
  expect(entryFor("target_adjust.tilt")).not.toBeNull();
  const unnamed = [...w.c.querySelectorAll("input, button, [role='combobox']")].filter((e) => !(e.ariaLabel || e.textContent!.trim()));
  expect(unnamed).toEqual([]);
});

test("Esc closes the window, but not from the question of the name", async () => {
  const w = await open(new MethodStudio().with({ "target_adjust.tilt": 0.5 }));
  also({ win_close: null });
  w.guide("adjust-save").click();
  await waitFor(() => expect(box("Save as a target")).not.toBeNull());
  await fireEvent.keyDown(document.activeElement!, { key: "Escape" });
  await done();
  expect(count("win_close")).toBe(0);
  press(box("Save as a target")!, "Cancel");
  await done();
  await fireEvent.keyDown(w.input("tilt"), { key: "Escape" });
  expect(count("win_close")).toBe(1);
});
