// Settings and its dialogs as Edge lays them out: what fits at the window's smallest size, on laptops at 150 % and
// 175 % and beside a large message, the one column with its boxes lined up, and where the focus and the screen go when
// Equalizer APO's button changes. Ported from tests\ui\test_settings_screen.py, test_setup_dialog.py and
// test_window_rules.py (names kept). Not kept, as demo I's one column took their place: test_screens_layout.py's and
// test_screens_fit.py's checks of the four cards (rows of two, 788 px).

import { afterEach, describe, expect, test } from "vitest";
import { cleanup } from "@testing-library/svelte";
import { commands, page, userEvent } from "vitest/browser";
import { standIn, standInOff } from "../../../src/lib/api/mock";
import type { AppState } from "../../../src/lib/api/types/AppState.gen";
import { helpOf } from "../../../src/lib/help";
import { bubbleLayer, inView } from "../../../src/lib/ui";
import { SMALLEST_WIDTH } from "../../../src/screens/main/Bars.svelte";
import { BANNERS } from "../../main/fixture";
import { REFUSED, Rust, SETUP_FULL, apoState, settings } from "../../settings/fixture";
import { nextFrame } from "../drawn";

/** A dialog left open answers as Esc does: one at a time may be open. */
async function closeAll() {
  for (const d of document.querySelectorAll("dialog[open]")) d.dispatchEvent(new Event("cancel", { cancelable: true }));
  await expect.poll(() => document.querySelector("dialog[open]")).toBeNull();
}

afterEach(async () => {
  await closeAll();
  cleanup();
  standInOff();
  document.body.querySelectorAll(":scope > div").forEach((d) => d.remove());
  await commands.pointerAway();
  await commands.forcedColors(false);
  await page.viewport(1040, 760);
});

const rect = (el: Element) => el.getBoundingClientRect();
const open = () => [...document.querySelectorAll<HTMLDialogElement>("dialog[open]")].at(-1)!;

async function at(width: number, height: number, state: Partial<AppState> = {}) {
  await page.viewport(width, height);
  const rust = new Rust(state);
  standIn({ ...rust.handlers, help_hover: null }, { plugin: () => null });
  bubbleLayer();
  const host = document.createElement("div");
  host.style.cssText = "position: fixed; inset: 0";
  document.body.append(host);
  const w = await settings(host);
  await expect.poll(() => w.ctl("hotkey")).not.toBeNull();
  await nextFrame();
  const screen = w.c.querySelector<HTMLElement>(".slot:not([hidden]) .screen")!;
  return { ...w, rust, screen };
}

/** What of `root` is wider than its place, is cut, is squeezed lower than a control, or lies over the next one. */
function problems(root: HTMLElement, within: DOMRect = rect(root)): string[] {
  const out: string[] = [];
  const name = (el: Element) => (el.ariaLabel || el.textContent || "").trim().replace(/\s+/g, " ").slice(0, 40);
  const parts = [...root.querySelectorAll<HTMLElement>("button:not(.clear), .combo, .textbox, label.check, p, h2, h3, li")].filter((el) => inPlace(el));
  for (const el of parts) {
    const r = rect(el);
    if (r.right > within.right + 0.5 || r.left < within.left - 0.5) out.push(`${name(el)}: out of its place`);
    if (el.scrollWidth > el.clientWidth + 1 && !el.matches(".combo")) out.push(`${name(el)}: its words are cut`);
    if (el.matches(".btn, .combo, .textbox") && Math.abs(r.height - 32) > 0.5) out.push(`${name(el)}: ${r.height} px high`);
    if (el.matches("label") && r.height < 26) out.push(`${name(el)}: ${r.height} px high`);
  }
  const boxes = parts.map((el) => [name(el), rect(el)] as const);
  for (const [i, [a, ra]] of boxes.entries()) {
    for (const [b, rb] of boxes.slice(i + 1)) {
      const over = Math.min(ra.right, rb.right) - Math.max(ra.left, rb.left) > 1 && Math.min(ra.bottom, rb.bottom) - Math.max(ra.top, rb.top) > 1;
      if (over) out.push(`${a} lies over ${b}`);
    }
  }
  return out;
}
const inPlace = (el: HTMLElement) => el.checkVisibility();

const LONG = "C:\\Users\\you\\OneDrive - A company\\AVeryLongFolderNameWithoutAnySpacesThatNoLineOfTheWindowHasTheRoomForAtItsSmallestSize\\AutoEQ Studio";
const WORST: Partial<AppState> = {
  hotkey_note: REFUSED("Ctrl+Alt+Shift+Meta+Volume Down"),
  onoff_note: REFUSED("Ctrl+Alt+Space"),
  files_folder: LONG,
  files_custom: true,
  version: `Version 2.0.0 · portable (${LONG})`,
};

describe("the screen", () => {
  test("settings: in a small window (the banner showing) its boxes and buttons keep their size, and the screen scrolls instead", async () => {
    const w = await at(SMALLEST_WIDTH, 420, { banner: BANNERS.folder, ...WORST });
    const controls = w.screen.querySelectorAll(".btn, .combo, .textbox, label.check").length;
    expect([w.c.querySelectorAll(".infobar").length, controls, problems(w.screen)]).toEqual([1, 16, []]);
    expect(w.screen.scrollHeight).toBeGreaterThan(w.screen.clientHeight + 100);
    expect(w.screen.scrollWidth).toBe(w.screen.clientWidth);
  });

  test("window: at its smallest it fits a laptop's screen (no taller than 560 px, the banner showing) and leaves the screens 360 px", async () => {
    const w = await at(SMALLEST_WIDTH, 560, { banner: BANNERS.folder });
    expect(rect(w.screen).bottom).toBeLessThanOrEqual(560);
    expect(w.screen.clientHeight).toBeGreaterThanOrEqual(360);
  });

  test("settings: everything fits on a laptop at 150 % and 175 %, and in a wide window, where the column stays 720 px wide at the left", async () => {
    const seen: unknown[] = [];
    // (a 1920 × 1080 screen at 150 % and 175 %, less the taskbar, and a wide window)
    for (const [width, height] of [[1280, 672], [1097, 569], [1920, 1032]]) {
      for (const how of ["linked", "not"] as const) {
        const w = await at(width, height, { ...WORST, apo: apoState(how) });
        const column = rect(w.screen.querySelector(".column")!);
        seen.push([problems(w.screen), Math.round(column.width), Math.round(column.left)]);
        cleanup();
        standInOff();
      }
    }
    expect(seen).toEqual(Array(6).fill([[], 720, 28]));
  });

  test("settings: the hotkeys' boxes, Features' list and the Match loudness boxes start on one line, the boxes 220 px wide with their ✕ inside", async () => {
    const w = await at(1040, 760);
    const starts = ["features", "hotkey", "onoff-hotkey", "onoff-matched", "profiles-matched"].map((n) => Math.round(rect(w.ctl(n)).left));
    const boxes = ["hotkey", "onoff-hotkey"].map((n) => rect(w.ctl(n)));
    const inside = ["hotkey", "onoff-hotkey"].map((n) => {
      const [b, x] = [rect(w.ctl(n)), rect(w.ctl(n).parentElement!.querySelector(".clear")!)];
      return x.right < b.right && x.left > b.right - 40 && x.top > b.top && x.bottom < b.bottom;
    });
    expect([new Set(starts).size, boxes.map((b) => b.width), inside]).toEqual([1, [220, 220], [true, true]]);
  });

  test("settings: in a narrow window Remove AutoEQ Studio from APO goes to a line of its own, in line with the buttons over it; in a wide one it stands apart from them", async () => {
    const gap = async (width: number) => {
      const w = await at(width, 760);
      const [conf, folder, remove] = ["apo-configurator", "apo-folder", "apo-remove"].map((n) => rect(w.ctl(n)));
      const seen = [remove.top > folder.bottom, Math.round(remove.left - conf.left), Math.round(remove.left - folder.right)];
      cleanup();
      standInOff();
      return seen;
    };
    expect((await gap(SMALLEST_WIDTH)).slice(0, 2)).toEqual([true, 0]);
    const [below, , apart] = await gap(1040);
    expect([below, apart]).toEqual([false, 12]);
  });

  test("settings: Your files' Change… and Open the folder have the Help line of Your files as their tooltip", async () => {
    const w = await at(1040, 960);
    const line = helpOf("#files-folder").line;
    const tips: (string | null | undefined)[] = [];
    for (const name of ["files-change", "files-open"]) {
      await userEvent.hover(w.ctl(name));
      if (line) await expect.poll(() => document.querySelector("[data-tooltip]:not([hidden])")).not.toBeNull();
      else await new Promise((r) => setTimeout(r, 0));
      tips.push(document.querySelector("[data-tooltip]:not([hidden])")?.textContent ?? "");
    }
    expect([tips, [w.ctl("files-change").dataset.help, w.ctl("files-open").dataset.help]]).toEqual([
      [line, line],
      ["#files-folder", "#files-folder"],
    ]);
  });
});

describe("Equalizer APO's button changes", () => {
  /** Settings in a small window, scrolled so the button is at the bottom of the screen, just in sight. */
  async function small(button: string, state: Partial<AppState>, height = 420) {
    const w = await at(SMALLEST_WIDTH, height, state);
    const b = w.ctl(button);
    w.screen.scrollTop += rect(b).bottom - rect(w.screen).bottom + 2;
    await nextFrame();
    return { ...w, before: { top: w.screen.scrollTop, room: w.screen.clientHeight, seen: inView(b) } };
  }
  const press = async (name: string) => {
    await expect.poll(() => document.querySelector<HTMLButtonElement>(`[data-guide="${name}"]`)?.disabled).toBe(false);
    document.querySelector<HTMLButtonElement>(`[data-guide="${name}"]`)!.click();
  };

  test("settings: Remove AutoEQ Studio from APO… gives the focus to Add AutoEQ Studio to APO…, in sight; the screen moves no farther than the room that the banner takes (it scrolled to Your files' Open the folder)", async () => {
    const w = await small("apo-remove", {});
    await press("apo-remove");
    await press("talk-yes");
    await expect.poll(() => document.activeElement === w.ctl("apo-add")).toBe(true);
    await nextFrame();
    const add = rect(w.ctl("apo-add"));
    // (Add shows at the left, where the first of the buttons is: a line over Remove at this width)
    expect([w.before.seen, w.ctl("apo-remove"), w.before.room - w.screen.clientHeight]).toEqual([true, null, 0]);
    expect([add.top >= rect(w.screen).top, add.bottom <= rect(w.screen).bottom]).toEqual([true, true]);
    expect(Math.abs(w.screen.scrollTop - w.before.top)).toBeLessThanOrEqual(1);
  });

  test("settings: Add AutoEQ Studio to APO… (its window's OK) gives the focus to Remove AutoEQ Studio from APO…, in sight; the screen moves no farther than the room that the banner takes", async () => {
    const w = await small("apo-add", { apo: apoState("not") });
    await press("apo-add");
    await press("setup-add");
    await expect.poll(() => document.activeElement === w.ctl("apo-remove")).toBe(true);
    await nextFrame();
    const remove = rect(w.ctl("apo-remove"));
    expect([w.before.seen, w.ctl("apo-add"), remove.bottom <= rect(w.screen).bottom + 0.5]).toEqual([true, null, true]);
    // (Remove is on the line under: the screen moves by that line, no farther)
    expect(w.screen.scrollTop - w.before.top).toBeLessThanOrEqual(40);
  });

  test("settings, in the app's theme: Remove AutoEQ Studio from APO… at the bottom of a small screen gives the focus to Add AutoEQ Studio to APO…, in sight; no banner comes on Settings, so the screen keeps its room", async () => {
    const w = await small("apo-remove", {}, 380);
    standIn({
      ...w.rust.handlers,
      help_hover: null,
      apo_remove: () => w.rust.put({ apo: apoState("not"), banner: BANNERS.setup }),
    });
    await press("apo-remove");
    await press("talk-yes");
    await expect.poll(() => document.activeElement === w.ctl("apo-add")).toBe(true);
    await nextFrame();
    expect([w.before.seen, w.c.querySelectorAll(".infobar").length, w.screen.clientHeight, inView(w.ctl("apo-add"))]).toEqual([
      true,
      0,
      w.before.room,
      true,
    ]);
  });
});

describe("the dialogs", () => {
  async function setUp(width: number, height: number) {
    const w = await at(width, height, { apo: apoState("not") });
    w.rust.setup = SETUP_FULL;
    w.ctl("apo-add").click();
    await expect.poll(() => open()?.ariaLabel).toBe("Add AutoEQ Studio to Equalizer APO");
    await nextFrame();
    return { ...w, d: open(), body: open().querySelector<HTMLElement>(".win-body")! };
  }

  test("set up: its words wrap (no wider than 800 px), every tick box's words whole, and its lists show all their rows", async () => {
    const w = await setUp(1040, 760);
    const [lines, files] = ["Enabled lines in config.txt", "EQ files to add as profiles"].map((n) => w.d.querySelector<HTMLElement>(`[aria-label="${n}"]`)!);
    expect([rect(w.d).width, problems(w.d)]).toEqual([520, expect.any(Array)]);
    expect([...w.d.querySelectorAll<HTMLElement>("label .words")].filter((l) => l.scrollWidth > l.clientWidth + 1)).toEqual([]);
    // (3 lines and 4 files whole, and a part of the next one: the rest by scrolling)
    const whole = (list: HTMLElement) => [...list.children].filter((r) => rect(r).bottom <= rect(list).bottom + 0.5).length;
    expect([whole(lines), whole(files)]).toEqual([3, 4]);
    expect([lines.scrollHeight > lines.clientHeight, files.scrollHeight > files.clientHeight]).toEqual([true, true]);
    // (with fewer they show all, and nothing scrolls)
    await closeAll();
    cleanup();
    standInOff();
    const v = await at(1040, 760, { apo: apoState("not") });
    v.rust.setup = { ...SETUP_FULL, others: SETUP_FULL.others.slice(0, 3), files: SETUP_FULL.files.slice(0, 4) };
    v.ctl("apo-add").click();
    await expect.poll(() => open()?.isConnected).toBe(true);
    await nextFrame();
    const lists = [...open().querySelectorAll<HTMLElement>("ul, .files")].map((l) => l.scrollHeight <= l.clientHeight);
    expect(lists).toEqual([true, true]);
  });

  test("set up: in the smallest window its buttons stay in sight, its middle scrolls, and nothing of it is cut", async () => {
    const w = await setUp(SMALLEST_WIDTH, 420);
    const d = rect(w.d);
    const foot = rect(w.d.querySelector(".win-foot")!);
    expect([d.top >= 16, d.bottom <= 404, foot.bottom <= d.bottom + 0.5, inView(w.ctl("setup-add")), w.body.scrollHeight > w.body.clientHeight]).toEqual(Array(5).fill(true));
    w.ctl("setup-switcher-quit").scrollIntoView({ block: "nearest" });
    await nextFrame();
    expect([inView(w.ctl("setup-switcher-quit")), w.body.scrollWidth <= w.body.clientWidth]).toEqual([true, true]);
  });

  test("select features: all its boxes show in three columns with nothing scrolled, at the usual size, on a laptop at 175 % and in the smallest window", async () => {
    const seen: unknown[] = [];
    for (const [width, height] of [[1040, 760], [1097, 569], [SMALLEST_WIDTH, 420]]) {
      const w = await at(width, height);
      w.ctl("features-select").click();
      await expect.poll(() => open()?.ariaLabel).toBe("Features");
      await nextFrame();
      const d = open();
      const body = d.querySelector<HTMLElement>(".win-body")!;
      const columns = new Set([...d.querySelectorAll(".part-of")].map((p) => Math.round(rect(p).left))).size;
      seen.push([columns, problems(d), body.scrollHeight <= body.clientHeight, d.querySelectorAll("input").length]);
      cleanup();
      standInOff();
    }
    expect(seen).toEqual(Array(3).fill([3, [], true, 15]));
  });

  test("your files: the three answers of its question stand on one line, and a folder's long path wraps in its box", async () => {
    const w = await at(SMALLEST_WIDTH, 420);
    standIn(
      { ...w.rust.handlers, help_hover: null, files_folder_check: null, files_folder_count: { same: false, count: 1214 } },
      { plugin: () => LONG },
    );
    w.ctl("files-change").click();
    await expect.poll(() => open()?.ariaLabel).toBe("Your AutoEQ Studio files");
    await nextFrame();
    const tops = new Set([...open().querySelectorAll(".win-foot .btn")].map((b) => Math.round(rect(b).top)));
    expect([tops.size, problems(open())]).toEqual([1, []]);
  });

  test("settings: in a contrast theme the lines of config.txt have a frame, as every box has", async () => {
    await commands.forcedColors(true);
    const w = await setUp(1040, 760);
    expect(getComputedStyle(w.d.querySelector("ul")!).borderTopWidth).toBe("1px");
  });

  test("a dialog can't be closed while it works, also by Esc twice (the engine closes a dialog itself at the second)", async () => {
    const w = await at(1040, 760, { apo: apoState("not") });
    let answer!: () => void;
    standIn({ ...w.rust.handlers, help_hover: null, apo_add: () => new Promise((r) => (answer = () => r({ problems: [], words: null }))) });
    w.ctl("apo-add").click();
    await expect.poll(() => open()?.isConnected).toBe(true);
    await userEvent.click(w.ctl("setup-add"));
    for (let i = 0; i < 4; i++) await userEvent.keyboard("{Escape}");
    await nextFrame();
    const busy = [open()?.open, open()?.matches(":modal"), w.ctl("setup-cancel").disabled];
    answer();
    await expect.poll(() => document.querySelector("dialog[open]")).toBeNull();
    expect(busy).toEqual([true, true, true]);
  });
});
