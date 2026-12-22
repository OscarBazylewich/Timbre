// Settings (src\screens\main\settings) with Rust stood in for: its tick boxes, the hotkeys' boxes, Equalizer APO's
// buttons and Features. Ported from tests\ui\test_settings_screen.py, test_onoff_hotkey.py, test_features.py,
// test_window.py, test_window_rules.py, test_fixes_kept.py and test_help_f1.py (names kept). What is laid out (what
// fits, what is in sight) is tests\layout\settings', what Windows, the registry and the files get is tests\e2e's.

import { afterEach, beforeEach, describe, expect, onTestFinished, test } from "vitest";
import { cleanup, fireEvent, waitFor } from "@testing-library/svelte";
import { tick } from "svelte";
import { f1Keys, helpOf } from "../../src/lib/help";
import { bubbleLayer, closeBubble } from "../../src/lib/ui";
import { KEYS } from "../../src/screens/main/settings/features.svelte";
import { boxes } from "../../src/screens/main/boxes.svelte";
import { also, called, cmdError, conventionProblems, dialogs, useKit } from "../kit";
import { BANNERS, fromRust } from "../main/fixture";
import { FILES, REFUSED, Rust, apoState, settings } from "./fixture";

useKit();
bubbleLayer();

let rust: Rust;
beforeEach(() => {
  rust = new Rust();
  also(rust.handlers);
});
afterEach(() => {
  closeBubble("say");
  cleanup();
  boxes.clear();
});

const calls = (name: string) => called().filter((c) => c.name === name).map((c) => c.args);
const bubble = () => document.querySelector(".bubble .words")?.textContent?.trim() ?? "";
const words = (el: Element | null | undefined) => (el?.textContent ?? "").replace(/\s+/g, " ").trim();
const warnings = (c: Element) => [...c.querySelectorAll("p.under.warn")].map(words);

/** A key held down and let go in a box, as the engine tells it. */
async function press(box: HTMLElement, keyCode: number, held: { ctrlKey?: boolean; altKey?: boolean } = {}, key = "") {
  await fireEvent.keyDown(box, { keyCode, key, ...held });
  await fireEvent.keyUp(box, { keyCode, key, ...held });
}
const CTRL_ALT = { ctrlKey: true, altKey: true };

describe("AutoEQ Studio", () => {
  test("settings: each control has its name for the Guide, and its Help entry where Help has one", async () => {
    const w = await settings();
    expect(conventionProblems(w.c, { skip: "[role='tab']" })).toEqual([]);
    await fireEvent.click(w.ctl("features-select"));
    await tick();
    expect(conventionProblems(document, { skip: "[role='tab']" })).toEqual([]);
  });

  test("settings: each tick box shows what is saved, saves a change at once and shows it", async () => {
    const w = await settings();
    const names = ["start-with-windows", "notify", "offline", "onoff-matched", "profiles-matched"];
    const seen = () => names.map((n) => w.box(n).checked);
    const before = seen();
    for (const n of names) await fireEvent.click(w.box(n));
    await waitFor(() => expect(calls("app_state").length).toBeGreaterThan(5));
    expect({ before, after: seen() }).toEqual({
      before: [false, true, false, true, false],
      after: [true, false, true, false, true],
    });
    const sets = ["app_set_autostart", "app_set_notify", "app_set_offline", "sw_set_matched"].map(calls);
    expect(sets).toEqual([
      [{ on: true }],
      [{ on: false }],
      [{ on: true }],
      [{ which: "onoff", on: false }, { which: "profiles", on: true }],
    ]);
  });

  test("settings: a tick that couldn't be saved says why, and the box shows what is saved again; Start with Windows' error is in a box of its name", async () => {
    also({
      app_set_notify: () => {
        throw cmdError("words", "Couldn't save the settings: the disk is full");
      },
      app_set_autostart: { on: false, error: "Couldn't change Start with Windows: access denied" },
    });
    const w = await settings();
    await fireEvent.click(w.box("notify"));
    await waitFor(() => expect(bubble()).toBe("Couldn't save the settings: the disk is full"));
    await waitFor(() => expect(w.box("notify").checked).toBe(true));
    await fireEvent.click(w.box("start-with-windows"));
    await waitFor(() => expect(boxes.shown).toBeDefined());
    expect(boxes.shown).toEqual({
      title: "Start with Windows",
      words: "Couldn't change Start with Windows: access denied",
    });
    await waitFor(() => expect(w.box("start-with-windows").checked).toBe(false));
  });

  test("settings: a box ticked and cleared faster than Rust saves ends as you left it, saved last so", async () => {
    const answer: (() => void)[] = [];
    also({
      app_set_notify: ({ on }) =>
        new Promise<null>((done) => answer.push(() => done(rust.put({ notify: on })))),
    });
    const w = await settings();
    for (let i = 0; i < 4; i++) await fireEvent.click(w.box("notify"));
    await waitFor(() => expect(answer.length).toBe(1));
    answer[0]();
    await waitFor(() => expect(answer.length).toBe(2));
    answer[1]();
    await waitFor(() => expect(calls("app_state").length).toBe(2));
    expect([calls("app_set_notify"), w.box("notify").checked, rust.state.notify]).toEqual([
      [{ on: false }, { on: true }],
      true,
      true,
    ]);
  });

  test("window: Settings' tick box Offline switches the whole app; switched by the code, the box shows it; it has its entry in Help", async () => {
    const w = await settings();
    await fireEvent.click(w.box("offline"));
    await waitFor(() => expect(w.shell.app.offline).toBe(true));
    rust.put({ offline: false });
    await fromRust("offline", { offline: false });
    await waitFor(() => expect(w.box("offline").checked).toBe(false));
    expect([w.box("offline").dataset.help, helpOf("#offline").entry]).toEqual(["#offline", expect.any(String)]);
  });

  test("app: Online / Offline changes the whole app and saves the setting, with no message", async () => {
    const w = await settings();
    await fireEvent.click(w.box("offline"));
    await waitFor(() => expect(w.shell.app.offline).toBe(true));
    await fireEvent.click(w.box("offline"));
    await waitFor(() => expect(w.shell.app.offline).toBe(false));
    expect([calls("app_set_offline"), bubble(), dialogs.asked]).toEqual([[{ on: true }, { on: false }], "", []]);
  });
});

describe("AutoEQ Studio's version, Your files and Backup", () => {
  const card = (c: Element, title: string) => c.querySelector(`[aria-labelledby='${title}']`) as HTMLElement;
  const lines = (c: Element, title: string) => [...card(c, title).querySelectorAll("p")].map((p) => p.textContent);

  test("settings: the version shows at the end of the AutoEQ Studio card, installed or portable with its folder", async () => {
    const seen: unknown[] = [];
    for (const version of ["Version 2.0.0 · installed", "Version 2.0.0 · portable (C:\\AutoEQ Studio)"]) {
      rust.put({ version });
      const w = await settings();
      seen.push([lines(w.c, "set-app"), card(w.c, "set-app").lastElementChild?.textContent]);
      cleanup();
    }
    expect(seen).toEqual([
      [["Version 2.0.0 · installed"], "Version 2.0.0 · installed"],
      [["Version 2.0.0 · portable (C:\\AutoEQ Studio)"], "Version 2.0.0 · portable (C:\\AutoEQ Studio)"],
    ]);
  });

  test("settings: Your files says its folder and whether it is the default one or your own; Backup says what it keeps, and both its buttons' tooltip that loading one restarts AutoEQ Studio", async () => {
    const seen: unknown[] = [];
    for (const files_custom of [false, true]) {
      rust.put({ files_custom });
      const w = await settings();
      seen.push(lines(w.c, "set-files"));
      cleanup();
    }
    const [stored, backs] = [
      "Targets, measurements, and saved EQs are stored in:",
      "Back up your devices, profiles, settings, History, and files to a single .zip",
    ];
    expect(seen).toEqual([
      [stored, `${FILES}   (default)`, backs],
      [stored, `${FILES}   (custom)`, backs],
    ]);
    const w = await settings();
    const tip = (name: string) => [words(w.ctl(name)), w.ctl(name).getAttribute("aria-description")];
    expect(["files-open", "files-change", "backup-save", "backup-load"].map(tip)).toEqual([
      ["Open the folder", null],
      ["Change", null],
      ["Save a backup", "Loading a backup restarts AutoEQ Studio"],
      ["Load a backup", "Loading a backup restarts AutoEQ Studio"],
    ]);
  });
});

describe("the hotkeys", () => {
  test("window: the two hotkeys show as saved, each with its name", async () => {
    const w = await settings();
    expect([w.box("hotkey"), w.box("onoff-hotkey")].map((b) => [b.value, b.ariaLabel])).toEqual([
      ["Ctrl+Alt+E", "Next EQ of the active device"],
      ["Ctrl+Alt+Space", "EQ off and on, to compare"],
    ]);
  });

  test("settings: in a hotkey box, Ctrl only (typing not complete) says no change and the key before stays; a complete key is said once; a key that Windows refuses puts the key before back (saved and in the box); the box's ✕ says no hotkey", async () => {
    rust.refused = ["Ctrl+Alt+J"];
    const w = await settings();
    const box = w.box("hotkey");
    box.focus();
    await fireEvent.keyDown(box, { keyCode: 0x11, key: "Control", ctrlKey: true });
    const typing = box.value;
    await fireEvent.keyUp(box, { keyCode: 0x11, key: "Control" });
    const only = [typing, box.value, calls("app_set_hotkey").length];

    await fireEvent.keyDown(box, { keyCode: 0x11, key: "Control", ctrlKey: true });
    await fireEvent.keyDown(box, { keyCode: 0x4b, key: "k", ...CTRL_ALT });
    await fireEvent.keyDown(box, { keyCode: 0x4b, key: "k", repeat: true, ...CTRL_ALT });
    const held = [box.value, calls("app_set_hotkey").length];
    await fireEvent.keyUp(box, { keyCode: 0x4b, key: "k", ...CTRL_ALT });
    await fireEvent.keyUp(box, { keyCode: 0x11, key: "Control" });
    box.blur();
    await waitFor(() => expect(rust.state.hotkey).toBe("Ctrl+Alt+K"));
    const whole = [box.value, calls("app_set_hotkey")];

    await press(box, 0x4a, CTRL_ALT);
    await waitFor(() => expect(box.value).toBe("Ctrl+Alt+K"));
    const refused = [rust.state.hotkey, warnings(w.c)];

    await fireEvent.click(box.parentElement!.querySelector(".clear")!);
    await waitFor(() => expect(rust.state.hotkey).toBe(""));
    expect({ only, held, whole, refused, cleared: [box.value, calls("app_set_hotkey").at(-1)] }).toEqual({
      only: ["", "Ctrl+Alt+E", 0],
      held: ["Ctrl+Alt+K", 0],
      whole: ["Ctrl+Alt+K", [{ which: "next", text: "Ctrl+Alt+K" }]],
      refused: ["Ctrl+Alt+K", [REFUSED("Ctrl+Alt+J")]],
      cleared: ["", { which: "next", text: "" }],
    });
  });

  test("settings: a hotkey box emptied when the typing has ended asks for no hotkey", async () => {
    const w = await settings();
    const box = w.box("hotkey");
    await press(box, 0x4b, CTRL_ALT);
    await waitFor(() => expect(rust.state.hotkey).toBe("Ctrl+Alt+K"));
    await fireEvent.click(box.parentElement!.querySelector(".clear")!);
    await waitFor(() => expect(rust.state.hotkey).toBe(""));
    await waitFor(() => expect(box.parentElement!.querySelector(".clear")).toBeNull());
    expect(calls("app_set_hotkey").map((a) => (a as { text: string }).text)).toEqual(["Ctrl+Alt+K", ""]);
  });

  test("settings: a key held as the box loses the focus counts, and is said once; the key saved, pressed again, is no change", async () => {
    const w = await settings();
    const box = w.box("onoff-hotkey");
    box.focus();
    await fireEvent.keyDown(box, { keyCode: 0x4b, key: "k", ...CTRL_ALT });
    box.blur();
    await waitFor(() => expect(rust.state.onoff_hotkey).toBe("Ctrl+Alt+K"));
    await press(box, 0x4b, CTRL_ALT);
    expect([box.value, calls("app_set_hotkey")]).toEqual(["Ctrl+Alt+K", [{ which: "onoff", text: "Ctrl+Alt+K" }]]);
  });

  test("settings: a key that can't be a hotkey (the number pad's) leaves the one before; Tab goes on to the next control and is never a hotkey; Print Screen, which only comes as it is let go, is one", async () => {
    const w = await settings();
    const box = w.box("hotkey");
    await press(box, 0x61, {}, "1");
    const pad = box.value;
    const tab = new KeyboardEvent("keydown", { key: "Tab", keyCode: 9, bubbles: true, cancelable: true });
    box.dispatchEvent(tab);
    const kept = [pad, tab.defaultPrevented, calls("app_set_hotkey").length];
    await fireEvent.keyUp(box, { key: "PrintScreen", keyCode: 0x2c });
    await waitFor(() => expect(rust.state.hotkey).toBe("Print"));
    expect(kept).toEqual(["Ctrl+Alt+E", false, 0]);
  });

  test("F1: in each hotkey box of Settings, F1 is recorded as the hotkey (as before 2026-11-11), and Help does not open", async () => {
    onTestFinished(f1Keys("main"));
    const w = await settings();
    for (const name of ["hotkey", "onoff-hotkey"]) {
      w.box(name).focus();
      await press(w.box(name), 0x70, {}, "F1");
    }
    await waitFor(() => expect(rust.state.onoff_hotkey).toBe("F1"));
    expect([rust.state.hotkey, rust.state.onoff_hotkey, calls("win_open")]).toEqual(["F1", "F1", []]);
  });

  test("settings: the two hotkeys as a form, their boxes lined up in one column (Level-matched under them), each with its ✕ in the box and no Clear button", async () => {
    const w = await settings();
    const rows = [...w.c.querySelectorAll("#set-keys ~ .set-row")];
    expect(rows.map((r) => [words(r.querySelector(":scope > span.ink2")), r.querySelectorAll(".keybox > .clear").length])).toEqual([
      ["Next EQ of the active device", 1],
      ["EQ off and on, to compare", 1],
      ["", 0],
    ]);
    expect([...rows[2].querySelectorAll("label")].map(words)).toEqual([
      "Match loudness when EQ is off",
      "Match loudness of a device's profiles",
    ]);
    expect([...w.c.querySelectorAll("button")].filter((b) => words(b) === "Clear")).toEqual([]);
  });

  test("onoff: Settings shows the on/off hotkey as saved (Ctrl+Alt+Space to start with) and Level-matched ticked; the ✕ in its box asks for no key (once); Level-matched unticked is saved; each has its Help entry", async () => {
    const w = await settings();
    const [box, matched] = [w.box("onoff-hotkey"), w.box("onoff-matched")];
    const start = [box.value, matched.checked];
    await fireEvent.click(box.parentElement!.querySelector(".clear")!);
    await fireEvent.click(matched);
    await waitFor(() => expect(rust.state.onoff_matched).toBe(false));
    expect({
      start,
      asked: calls("app_set_hotkey"),
      saved: calls("sw_set_matched"),
      help: [box, matched].map((el) => helpOf(el.dataset.help!).entry !== null),
    }).toEqual({
      start: ["Ctrl+Alt+Space", true],
      asked: [{ which: "onoff", text: "" }],
      saved: [{ which: "onoff", on: false }],
      help: [true, true],
    });
  });

  test("matched profiles: Settings shows the tick box clear to start with; ticked, the setting is saved and shown; the box and its words have their Help entry, and the box has its name", async () => {
    const w = await settings();
    const box = w.box("profiles-matched");
    const start = box.checked;
    await fireEvent.click(box.closest("label")!.querySelector(".words")!);
    await waitFor(() => expect(w.shell.app.profiles_matched).toBe(true));
    expect([start, box.checked, box.labels?.length, words(box.labels?.[0]), helpOf(box.dataset.help!).entry !== null]).toEqual([
      false,
      true,
      1,
      "Match loudness of a device's profiles",
      true,
    ]);
  });

  test("onoff: a key Windows refused is said under its box in the warning colour, and goes after", async () => {
    rust.refused = ["Ctrl+Alt+J"];
    const w = await settings();
    await press(w.box("onoff-hotkey"), 0x4a, CTRL_ALT);
    await waitFor(() => expect(warnings(w.c)).toEqual([REFUSED("Ctrl+Alt+J")]));
    const under = w.c.querySelector("p.under.warn")!.closest(".set-row")!.contains(w.box("onoff-hotkey"));
    await press(w.box("onoff-hotkey"), 0x4b, CTRL_ALT);
    await waitFor(() => expect(warnings(w.c)).toEqual([]));
    expect([under, w.box("onoff-hotkey").value]).toEqual([true, "Ctrl+Alt+K"]);
  });

  test("settings: a problem with the hotkey is said under its box in the warning colour, and goes after; the hotkeys' labels have no ⓘ, and each hotkey box's tooltip is its Help line", async () => {
    const w = await settings();
    rust.put({ hotkey_note: REFUSED("Ctrl+Alt+E") });
    await fromRust("hotkey-note", { which: "next", note: REFUSED("Ctrl+Alt+E") });
    await waitFor(() => expect(warnings(w.c)).toEqual([REFUSED("Ctrl+Alt+E")]));
    const marks = w.c.querySelectorAll("#set-keys ~ .set-row .info-mark").length;
    const tips: (string | undefined)[] = [];
    for (const name of ["hotkey", "onoff-hotkey"]) {
      await fireEvent.pointerEnter(w.box(name), { pointerType: "mouse" });
      await waitFor(() => {
        tips.push(words(document.querySelector("[data-tooltip]:not([hidden])")));
        expect(tips.at(-1)).toBeTruthy();
      });
      await fireEvent.pointerLeave(w.box(name), { pointerType: "mouse" });
      await waitFor(() => expect(document.querySelector("[data-tooltip]:not([hidden])")).toBeNull());
    }
    rust.put({ hotkey_note: "" });
    await fromRust("hotkey-note", { which: "next", note: "" });
    await waitFor(() => expect(warnings(w.c)).toEqual([]));
    expect([marks, tips.filter(Boolean)]).toEqual([0, [helpOf("#hotkey").line, helpOf("#onoff-hotkey").line]]);
  });
});

describe("Equalizer APO", () => {
  const buttons = (c: Element) => [...c.querySelectorAll("[aria-labelledby='set-apo'] button")].map(words);

  test("settings: Equalizer APO's part shows its state and only the buttons that do something: linked, not linked, and not installed", async () => {
    const seen: unknown[] = [];
    for (const how of ["linked", "not", "none"] as const) {
      rust.put({ apo: apoState(how) });
      const w = await settings();
      const state = w.c.querySelector<HTMLElement>("[aria-labelledby='set-apo'] .state")!;
      seen.push([words(state), state.classList.contains("good"), state.querySelectorAll("svg").length, buttons(w.c)]);
      cleanup();
    }
    const [conf, folder] = ["Open APO's Configurator", "Open APO's config folder"];
    expect(seen).toEqual([
      ["✓ Connected to Equalizer APO (linked in config.txt)", true, 0, [conf, folder, "Remove AutoEQ Studio from APO"]],
      ["Not connected to Equalizer APO", false, 1, ["Add AutoEQ Studio to APO", conf, folder]],
      ["Equalizer APO isn't installed, or its config folder couldn't be found", false, 1, []],
    ]);
  });

  test("settings: APO's Configurator, its config folder and your files' folder open; what went wrong is said in a box of its own title", async () => {
    const w = await settings();
    const press = async (name: string) => {
      await fireEvent.click(w.ctl(name));
      await tick();
    };
    for (const name of ["apo-configurator", "apo-folder", "files-open"]) await press(name);
    const opened = [calls("apo_open"), calls("files_open_folder").length, boxes.shown];
    also({
      apo_open: ({ what }) => {
        throw cmdError("words", `Couldn't open ${what}`);
      },
      files_open_folder: () => {
        throw cmdError("words", "Couldn't open your folder");
      },
    });
    const said: unknown[] = [];
    for (const name of ["apo-configurator", "apo-folder", "files-open"]) {
      await press(name);
      await waitFor(() => expect(boxes.shown).toBeDefined());
      said.push(boxes.shown);
      boxes.clear();
    }
    expect(opened).toEqual([[{ what: "configurator" }, { what: "config" }], 1, undefined]);
    expect(said).toEqual([
      { title: "APO's Configurator", words: "Couldn't open configurator" },
      { title: "Open the folder", words: "Couldn't open config" },
      { title: "Your files", words: "Couldn't open your folder" },
    ]);
  });

  test("settings: Remove AutoEQ Studio from APO asks first; after No nothing changes and the button keeps the focus; after Yes Add AutoEQ Studio to APO has it", async () => {
    const w = await settings();
    w.ctl("apo-remove").focus();
    await fireEvent.click(w.ctl("apo-remove"));
    await waitFor(() => expect(w.dialog()).toBeDefined());
    const said = (part: string) => [...w.dialog()!.querySelectorAll(part)].map(words);
    expect([said(".win-title"), said(".win-body p"), said(".win-foot button")]).toEqual([
      ["Remove AutoEQ Studio from APO"],
      [
        "Remove AutoEQ Studio from Equalizer APO?",
        "This removes its line from config.txt and re-enables any lines it disabled. Your profiles are kept.",
      ],
      ["No", "Yes"],
    ]);
    await fireEvent.click(w.ctl("talk-no"));
    await waitFor(() => expect(w.dialog()).toBeUndefined());
    const no = [calls("apo_remove").length, w.ctl("apo-remove") !== null];
    dialogs.answer("dialog", "Yes");
    await fireEvent.click(w.ctl("apo-remove"));
    await waitFor(() => expect(document.activeElement).toBe(w.ctl("apo-add")));
    expect([no, calls("apo_remove").length, dialogs.asked]).toEqual([
      [0, true],
      1,
      [["dialog", "Remove AutoEQ Studio from APO"], ["dialog", "Remove AutoEQ Studio from APO"]],
    ]);
  });

  test("settings: a config.txt that couldn't be written is said in the question's own box, and AutoEQ Studio stays in APO", async () => {
    also({
      apo_remove: () => {
        throw cmdError("words", "Couldn't update config.txt: access denied");
      },
    });
    const w = await settings();
    await fireEvent.click(w.ctl("apo-remove"));
    await fireEvent.click(w.ctl("talk-yes"));
    await waitFor(() => expect(words(w.dialog()?.querySelector(".win-body"))).toBe("Couldn't update config.txt: access denied"));
    await fireEvent.click(w.ctl("talk-ok"));
    await waitFor(() => expect(w.dialog()).toBeUndefined());
    expect(w.ctl("apo-remove")).not.toBeNull();
  });

  test("settings: config.txt changed outside AutoEQ Studio: the button that comes takes the focus of the one that goes, and none comes when the focus is elsewhere", async () => {
    const w = await settings();
    w.ctl("apo-remove").focus();
    rust.put({ apo: apoState("not") });
    await fromRust("switcher", { what: "apo" });
    await waitFor(() => expect(document.activeElement).toBe(w.ctl("apo-add")));
    w.box("notify").focus();
    rust.put({ apo: apoState("linked") });
    await fromRust("switcher", { what: "apo" });
    await waitFor(() => expect(w.ctl("apo-remove")).not.toBeNull());
    expect(document.activeElement).toBe(w.box("notify"));
  });

  test("settings: no banner on Settings when APO isn't loading AutoEQ Studio (its card has the same button); the banner stays on Devices and Profiles, and on Settings when APO's config folder cannot be written", async () => {
    rust.put({ apo: apoState("not"), banner: BANNERS.setup });
    const w = await settings();
    const shown = () => w.c.querySelectorAll(".infobar").length;
    const seen = [shown()];
    for (const name of ["Devices", "Profiles", "Settings"]) {
      await fireEvent.click(w.tab(name));
      seen.push(shown());
    }
    rust.put({ banner: BANNERS.folder });
    await fromRust("switcher", { what: "apo" });
    await waitFor(() => expect(shown()).toBe(1));
    expect(seen).toEqual([0, 1, 1, 0]);
  });
});

describe("Features", () => {
  const box = (key: string) => document.querySelector<HTMLInputElement>(`[data-guide="features-box-${key.replace("_", "-")}"]`)!;
  const all = () => KEYS.map(box);
  const ticked = () => KEYS.filter((k) => box(k).checked);
  const line = () => words(document.querySelector("dialog .words"));
  async function pick(list: HTMLElement, name: string) {
    await fireEvent.click(list);
    const row = [...document.querySelectorAll(".select-list [role='option']")].find((o) => words(o) === name)!;
    await fireEvent.click(row);
    await tick();
  }
  const settled = (mode: string) => waitFor(() => expect(rust.state.features.mode).toBe(mode));

  test("settings: Features shows Advanced with no selection kept, its choices A to Z", async () => {
    const w = await settings();
    const list = w.ctl("features");
    const shown = words(list.querySelector(".t.shown"));
    await fireEvent.click(list);
    const rows = [...document.querySelectorAll(".select-list [role='option']")].map(words);
    expect([shown, rows]).toEqual(["Advanced", ["Advanced", "Custom", "Simple"]]);
  });

  test("settings: Simple leaves the on/off hotkey and the two Match loudness settings in sight", async () => {
    const w = await settings();
    await pick(w.ctl("features"), "Simple");
    await settled("simple");
    expect(["onoff-hotkey", "onoff-matched", "profiles-matched"].every((n) => w.ctl(n) !== null)).toBe(true);
  });

  test("the window on Simple, on Custom and on Advanced", async () => {
    const w = await settings();
    await pick(w.ctl("features"), "Simple");
    await settled("simple");
    expect(rust.mine, "settings: on Simple a hidden setting is its default").toBe(0);
    expect(w.ctl("features-box-defaults"), "settings: the tick box for hidden features is not in Settings (Select features…'s window has it)").toBeNull();
    await fireEvent.click(w.ctl("features-select"));
    await tick();
    expect(w.dialog()?.ariaLabel).toBe("Features");
    const defaults = box("defaults");
    expect([all().length, ticked()], "select features: a tick box for each feature, none ticked on Simple, all in sight").toEqual([14, []]);
    expect(
      [all().every((b) => b.disabled), line(), defaults.disabled, defaults.checked],
      `select features: on Simple no feature's box can be used, a tick changes nothing, and the first line says to select Custom; "Hidden features use their default values" can be used, ticked at the start`,
    ).toEqual([true, "Simple shows these features. To select your own, select Custom.", false, true]);

    const list = w.ctl("features-box-mode");
    await pick(list, "Custom");
    await settled("custom");
    expect(
      [all().some((b) => b.disabled), ticked(), defaults.checked, words(w.ctl("features").querySelector(".t.shown")), line()],
      `select features: Custom selected in the window's own Features list: every box can be used at once, Settings' list follows; a first Custom starts from what Simple showed, "Hidden features use their default values" ticked as it was`,
    ).toEqual([false, [], true, "Custom", "Tick the features to show"]);
    await fireEvent.click(box("trace"));
    await waitFor(() => expect(rust.state.features.shown).toEqual(["trace"]));
    expect(ticked(), "select features: with Custom a tick shows its feature at once").toEqual(["trace"]);

    await pick(list, "Advanced");
    await settled("advanced");
    const advanced = [ticked().length, all().every((b) => b.disabled)];
    expect(
      [...advanced, defaults.checked, defaults.disabled],
      "select features: on Advanced every feature shows ticked and no box can be used: the last row's box shows its tick, gray (Advanced hides nothing)",
    ).toEqual([14, true, true, true]);
    await pick(list, "Custom");
    await settled("custom");
    expect(
      [ticked(), all().some((b) => b.disabled)],
      "select features: Advanced selected in the window shows every feature ticked, none to use; Custom again has its own ticks",
    ).toEqual([["trace"], false]);

    await pick(list, "Simple");
    await settled("simple");
    expect(defaults.disabled, "select features: Simple selected again in the window: the last row's box can be used at once").toBe(false);
    await fireEvent.click(defaults);
    await waitFor(() => expect(rust.mine).toBe(5));
    expect(
      [rust.state.features.mode, rust.state.features.defaults, rust.mine],
      `select features: "Hidden features use their default values" cleared on Simple is kept, Simple stays, and your hidden setting comes back`,
    ).toEqual(["simple", false, 5]);
    await pick(list, "Custom");
    await settled("custom");
    expect([defaults.checked, rust.mine], "select features: Custom has the same tick: not ticked, your setting in use").toEqual([false, 5]);
    await fireEvent.click(defaults);
    await waitFor(() => expect(rust.mine).toBe(0));
    expect(rust.state.features.defaults, "select features: the box ticked on Custom is kept, and a hidden setting is its default").toBe(true);

    await fireEvent.click(w.ctl("features-box-close"));
    await waitFor(() => expect(w.dialog()).toBeUndefined());
    await pick(w.ctl("features"), "Simple");
    await settled("simple");
    expect([rust.mine, rust.aside], "settings: Simple again: a hidden feature's value is its default, and yours aside").toEqual([0, 5]);
    await pick(w.ctl("features"), "Advanced");
    await waitFor(() => expect(rust.mine).toBe(5));
    expect(rust.aside, "settings: Advanced brings your value back").toBeNull();
  });

  test("select features: a selection that couldn't be saved says why, and the one in use shows again", async () => {
    also({
      features_set: () => {
        throw cmdError("words", "Couldn't save the settings: the disk is full");
      },
    });
    const w = await settings();
    await pick(w.ctl("features"), "Simple");
    await waitFor(() => expect(bubble()).toBe("Couldn't save the settings: the disk is full"));
    await waitFor(() => expect(words(w.ctl("features").querySelector(".t.shown"))).toBe("Advanced"));
  });

  test("select features: two features ticked at once are both kept", async () => {
    rust.put({ features: { mode: "custom", on: ["history"], defaults: true, shown: ["history"] } });
    const w = await settings();
    await fireEvent.click(w.ctl("features-select"));
    await tick();
    box("trace").click();
    box("adjust").click();
    box("history").click();
    await waitFor(() => expect(rust.state.features.on).toEqual(["trace", "adjust"]));
    await waitFor(() => expect(ticked()).toEqual(["adjust", "trace"]));
  });
});
