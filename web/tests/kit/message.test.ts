// Where the main window's message goes (src\lib\api\message.ts; SH-MS-01, GH-B01, plan 6.2's I4 q12): at the control
// you used last when you used the keyboard or the mouse in the last minute in any program (Windows' idle time, asked
// of Rust), else at the window's bottom middle. Its time, Undo and Ctrl+Z are the bubble's (tests\ui\bubble.test.ts).

import { afterEach, beforeEach, expect, test } from "vitest";
import { bubbles, bubbleWords, closeBubble } from "../../src/lib/ui/bubbles.svelte";
import { message, RECENT_MS, usedLast } from "../../src/lib/api/message";
import { stubLayout } from "../ui/stub-layout";
import { also, cmdError, useKit } from "./index";

useKit({ app_idle_ms: 1000 });

// (jsdom lays nothing out: a control at 0, 0, 0 × 0 is out of view, and a message there goes to the window's bottom)
beforeEach(() => stubLayout());

afterEach(() => {
  closeBubble("say");
  document.body.querySelectorAll(":scope > .host").forEach((d) => d.remove());
});

function host(html: string): HTMLElement {
  const d = document.createElement("div");
  d.className = "host";
  d.innerHTML = html;
  document.body.append(d);
  return d;
}

/** Where the message went: the anchor's id, or "bottom". */
function where(): string {
  return bubbles.say.anchor?.id ?? "bottom";
}

test(
  "message: at the control you used last (the one with the focus: a button, a drop-down, a box, a number box, a " +
    "tick box, a slider, a text area, a fold's title, a tab) when you used the keyboard or the mouse in the last " +
    "minute, in any program",
  async () => {
    const h = host(`
      <button id="button">Save filters</button>
      <div id="combo" role="combobox" tabindex="0">Lowest error</div>
      <input id="box" type="text" value="My EQ">
      <input id="number" type="text" inputmode="decimal" value="0.5">
      <input id="tick" type="checkbox">
      <input id="slider" type="range">
      <textarea id="area">PK 100</textarea>
      <details><summary id="fold">Settings</summary></details>
      <div role="tablist"><button id="tab" role="tab">Choose</button></div>`);
    const seen: Record<string, string> = {};
    for (const el of h.querySelectorAll<HTMLElement>("[id]")) {
      el.focus();
      await message(`Saved ${el.id}`);
      seen[el.id] = where();
    }
    expect({ seen, words: bubbleWords("say") }).toEqual({
      seen: Object.fromEntries([...h.querySelectorAll("[id]")].map((el) => [el.id, el.id])),
      words: "Saved tab",
    });
  },
);

test(
  "message: at the window's bottom middle when neither the keyboard nor the mouse was used in the last minute, or " +
    "when nothing a message can point at has the focus (nothing, a list's row, a dialog's control, a hidden control)",
  async () => {
    const h = host(`
      <button id="calc">Calculate</button>
      <div role="listbox"><div id="row" role="option" tabindex="-1">Truthear Gate</div></div>
      <dialog open><button id="in-dialog">Cancel</button></dialog>
      <button id="hidden" hidden>Undo</button>`);
    const at = async (id: string | null, idle: number) => {
      also({ app_idle_ms: idle });
      if (id) (h.querySelector(`#${id}`) as HTMLElement).focus();
      else (document.activeElement as HTMLElement | null)?.blur();
      await message("Settings reverted to defaults");
      return where();
    };
    expect({
      quiet: await at("calc", RECENT_MS),
      recent: await at("calc", RECENT_MS - 1),
      nothing: await at(null, 0),
      row: await at("row", 0),
      dialog: await at("in-dialog", 0),
      hiddenOne: (h.querySelector("#hidden") as HTMLElement).focus() ?? usedLast(),
    }).toEqual({ quiet: "bottom", recent: "calc", nothing: "bottom", row: "bottom", dialog: "bottom", hiddenOne: null });
  },
);

test("message: at the control that it is given, also when another one has the focus by then; at the window's bottom after a minute without the keyboard and the mouse", async () => {
  const h = host(`<input id="left" type="text"><input id="next" type="text">`);
  const [left, next] = [...h.querySelectorAll("input")];
  next.focus();
  await message("Must be less than 1", { anchor: left });
  const recent = where();
  also({ app_idle_ms: RECENT_MS });
  await message("Must be less than 1", { anchor: left });
  expect([recent, where()]).toEqual(["left", "bottom"]);
});

test("message: when Windows can't say how long since the last key or mouse use, near the control you used (as 1.7.17)", async () => {
  const h = host(`<button id="use">Use</button>`);
  also({
    app_idle_ms: () => {
      throw cmdError("internal", "GetLastInputInfo failed");
    },
  });
  (h.querySelector("#use") as HTMLElement).focus();
  await message("Saved “EQ” to Speakers");
  expect(where()).toBe("use");
});

test("message: a newer message wins over one still waiting for the idle time, and empty words close the message", async () => {
  host(`<button id="b">Save filters</button>`);
  let letFirstGo: (ms: number) => void = () => {};
  let asked = 0;
  also({
    app_idle_ms: () => {
      asked++;
      return asked === 1 ? new Promise<number>((r) => (letFirstGo = r)) : 5;
    },
  });
  const first = message("Saved 1 file");
  await message("Saved 2 files");
  letFirstGo(5);
  await first;
  const shown = bubbleWords("say");
  await message("");
  expect({ shown, after: bubbleWords("say") }).toEqual({ shown: "Saved 2 files", after: "" });
});

test("message: Undo in it does the undo (lib\\ui's bubble), wherever it goes", async () => {
  host(`<button id="b">Remove</button>`);
  const undone: string[] = [];
  also({ app_idle_ms: RECENT_MS * 2 });
  await message("Removed “Speakers”", { undo: () => undone.push("undo") });
  const words = bubbleWords("say");
  const undo = [...document.querySelectorAll<HTMLButtonElement>("[data-bubble='say'] button")].find((b) =>
    b.textContent?.includes("Undo"),
  );
  undo?.click();
  expect({ words, where: where(), undone, after: bubbleWords("say") }).toEqual({
    words: "Removed “Speakers”",
    where: "bottom",
    undone: ["undo"],
    after: "",
  });
});
