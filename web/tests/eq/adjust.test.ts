// Adjust under the Target row of Make an EQ (test_adjust.py, test_settings_folds.py and test_help_tags.py's checks of
// it, names kept).

import { fireEvent, waitFor } from "@testing-library/svelte";
import { beforeEach, expect, test } from "vitest";
import { cmdError } from "../../src/lib/api/mock";
import { settled } from "../../src/lib/forms";
import { entryFor } from "../../src/lib/help";
import { bubbles, bubbleWords, undoMessage } from "../../src/lib/ui/bubbles.svelte";
import { MethodStudio, noWait, openMethod, settle, type Opened } from "../eq-method/fixture";
import { argsOf, box, count, FEATURES, press } from "./fixture";
import { also, conventionProblems } from "../kit";
import { fromRust } from "../main/fixture";

const PARTS = ["Tilt", "Bass", "Half-tilt", "Ear gain", "Treble", "Air"];
const said = (el: Element | null | undefined) => el?.getAttribute("aria-description") ?? "";

beforeEach(() => noWait());

async function done(): Promise<void> {
  await settled();
  await settle();
  await settled();
  await settle();
}

async function open(studio = new MethodStudio(), more: Opened = {}) {
  const page = await openMethod({ studio, ...more });
  await page.click("target-adjust");
  const container = page.guide("target-adjustments")!;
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
    message: () => (bubbles.say.open ? bubbleWords("say") : ""),
    undo: async () => {
      expect(undoMessage()).toBe(true);
      await done();
    },
  };
}

test("target: Adjust, on the Target row, shows the adjustments under the row; + and ↑ step the tilt and the target is drawn again; a gain's Hz and Q stay in place, greyed while it's 0; Clear the adjustments puts them back to 0 (Undo brings them back)", async () => {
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
  await w.button("adjust-clear");
  expect([w.value("tilt"), w.input("tilt").value, w.guide("adjust-clear").disabled]).toEqual([0, "0", true]);
  expect(w.message()).toBe("Target adjustments reset to 0.");
  await w.undo();
  expect([w.value("tilt"), w.input("tilt").value]).toEqual([0.2, "0.2"]);
  await w.type("bass_gain", "3");
  expect([w.input("bass_freq").disabled, w.guide("box:target_adjust.bass_q").getAttribute("aria-disabled")]).toEqual([false, null]);
  await w.type("bass_gain", "0");
  expect(w.input("bass_freq").disabled).toBe(true);
});

test("Adjust is closed at the start; its button opens and closes it and says so to a screen reader; closed, a line under the row says what is adjusted, and open it doesn't (the boxes show it)", async () => {
  const page = await openMethod({ studio: new MethodStudio().with({ "target_adjust.tilt": -1, "target_adjust.bass_gain": 4 }) });
  const button = page.guide("target-adjust")!;
  const seen = () => [button.ariaExpanded, page.guide("target-adjustments") !== null, page.words("target-adjusted")];
  const line = "Adjusted: tilt −1 dB/oct, bass +4 dB";
  expect([seen(), button.ariaPressed]).toEqual([["false", false, line], null]);
  await page.click("target-adjust");
  expect(seen()).toEqual(["true", true, null]);
  expect(document.getElementById(button.getAttribute("aria-controls")!)).toBe(page.guide("target-adjustments"));
  await page.click("target-adjust");
  expect([seen(), count("win_open")]).toEqual([["false", false, line], 0]);
});

test("the page made again after its web view went shows Adjust open if you left it open", async () => {
  for (const open of [true, false]) {
    const page = await openMethod({ rust: { session_load: { "eq-adjust": open } as never } });
    expect(page.guide("target-adjustments") !== null).toBe(open);
    await fromRust("window-hiding");
    expect(argsOf("session_save").at(-1)).toMatchObject({ "eq-adjust": open });
    page.unmount();
  }
});

test("closed with a value past its limit just typed, Adjust still uses the limit and says so", async () => {
  const w = await open();
  await w.type("tilt", "9");
  w.input("tilt").blur();
  w.page.guide("target-adjust")!.click();
  await done();
  expect(w.page.guide("target-adjustments")).toBeNull();
  expect([w.value("tilt"), w.message()]).toEqual([3.7, "Adjusted to 3.7 (allowed: -3.7 to 3.7)"]);
});

test("with Adjust hidden in Features, its button and its open rows go", async () => {
  const studio = new MethodStudio();
  const w = await open(studio);
  const shown = FEATURES.filter((f) => f !== "adjust");
  const { app_state } = studio.handlersNow();
  also({ app_state: (a) => ({ ...(app_state as (a: unknown) => object)(a), features: { mode: "custom", on: shown, defaults: true, shown } }) as never });
  await fromRust("switcher", { what: "settings" });
  await waitFor(() => expect(w.page.guide("target-adjust")).toBeNull());
  expect(w.page.guide("target-adjustments")).toBeNull();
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

test("a value changed in Make an EQ (an Undo there, a restore of the settings) shows in Adjust's boxes", async () => {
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

test("ui: Adjust: the column title dB has no tooltip (the ⓘ after it has the words); Hz and Q have theirs", async () => {
  const w = await open();
  const head = Object.fromEntries([...w.c.querySelectorAll(".head")].map((h) => [h.textContent!.trim(), said(h)]));
  expect(head).toEqual({
    dB: "",
    Hz: "Shelf start frequency, or center frequency for half-tilt and ear gain",
    Q: "Shelf slope, or ear gain width",
  });
  expect(said(w.guide("adjust-about"))).toBe(
    "Use ↑/↓ in the dB and Q fields, or the scroll wheel in dB. Hz and Q apply only when dB isn't 0.",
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

test("every control of Adjust has its name, and its Help entry", async () => {
  const w = await open();
  expect(conventionProblems(w.c)).toEqual([]);
  expect(entryFor("target_adjust.tilt")).not.toBeNull();
  const unnamed = [...w.c.querySelectorAll("input, button, [role='combobox']")].filter((e) => !(e.ariaLabel || e.textContent!.trim()));
  expect(unnamed).toEqual([]);
});
