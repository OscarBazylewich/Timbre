// The parts every window shares (window_parts.py): a message line's times, what Enter does, the gray line of an empty
// list, the warning bar. Their layout (the line never grows, the footer's order, a focused button's Enter, the
// dialogs) is tested in Edge: tests\layout\window-parts.test.ts. Ported from tests\ui\test_window_parts.py.

import { afterEach, expect, test, vi } from "vitest";
import { fireEvent, render } from "@testing-library/svelte";
import MessageLine from "../../src/lib/ui/MessageLine.svelte";
import EmptyText from "../../src/lib/ui/EmptyText.svelte";
import Select from "../../src/lib/ui/Select.svelte";
import WarningBar from "../../src/lib/ui/WarningBar.svelte";
import { READ_MS, SAID_MS, UNDO_MS, messageMs } from "../../src/lib/ui/message";
import { enterPresses } from "../../src/lib/ui/enter";

afterEach(() => {
  vi.useRealTimers();
  document.body.innerHTML = "";
});

/** Does the line keep `words` for exactly `expected` ms (shown 1 ms before, gone at it)? Measured on its own timer;
 * expected Infinity: still shown a minute later. */
async function keeps(line: MessageLine, words: string, expected: number, ms?: number, undo?: () => void) {
  line.say(words, ms, undo);
  if (expected === Infinity) {
    await vi.advanceTimersByTimeAsync(60000);
    return line.shown() === words;
  }
  await vi.advanceTimersByTimeAsync(expected - 1);
  const before = line.shown() === words;
  await vi.advanceTimersByTimeAsync(1);
  return before && line.shown() === "";
}

test(
  "window parts: a time asked for only makes a message stay longer: never under 6 s (20 s with Undo) or what " +
    "its words need; 0 keeps it until the next one",
  async () => {
    vi.useFakeTimers();
    const { component: line } = render(MessageLine);
    const seen = {
      short: await keeps(line, "Saved.", SAID_MS, 4000),
      longWords: await keeps(line, "x".repeat(200), READ_MS * 200, 10000),
      longer: await keeps(line, "Kept.", 30000, 30000),
      undo: await keeps(line, "Removed it.", UNDO_MS, 5000, () => {}),
      untilNext: await keeps(line, "Until the next one.", Infinity, 0),
    };
    expect(seen).toEqual({ short: true, longWords: true, longer: true, undo: true, untilNext: true });
    expect([messageMs("Saved.", 4000), messageMs("x".repeat(200), 10000), messageMs("Removed it.", 5000, true)]).toEqual([
      SAID_MS,
      READ_MS * 200,
      UNDO_MS,
    ]);
  },
);

test("window parts: an Undo that goes gives the focus to the control that had it before, or to the line, never to the page", async () => {
  vi.useFakeTimers();
  const { component: line } = render(MessageLine);
  const from = document.createElement("button");
  document.body.append(from);
  const undo = document.querySelector<HTMLButtonElement>(".undo")!;
  const seen: (boolean | null)[] = [];
  const at = (el: Element | null) => seen.push(document.activeElement === el);
  const offer = () => {
    line.say("Removed it.", undefined, () => at(from));
    from.focus();
    undo.focus();
  };
  offer();
  await fireEvent.click(undo);
  at(from);
  // (its time over)
  offer();
  await vi.advanceTimersByTimeAsync(UNDO_MS);
  at(from);
  // (the control before it is gone)
  offer();
  from.disabled = true;
  line.say("Saved.");
  at(document.querySelector(".message-line"));
  expect(seen).toEqual([true, true, true, true]);
});

/** A window as the Python test made it: a text box, a list, a first button "Show A", a main button "Start". */
function window(withMain: boolean) {
  const root = document.createElement("div");
  root.innerHTML =
    '<input type="text"><div role="listbox" tabindex="0" aria-label="Rows"></div>' +
    '<button type="button">Show A</button><button type="button" class="btn accent">Start</button>';
  document.body.append(root);
  const pressed: string[] = [];
  const [box, list, first, main] = [...root.children] as HTMLElement[];
  first.addEventListener("click", () => pressed.push("Show A"));
  main.addEventListener("click", () => pressed.push("Start"));
  const watch = enterPresses(root, () => (withMain ? main : null));
  return { root, box, list, pressed, watch };
}

test(
  "window parts: Enter presses the window's accent button (Start), or nothing when it has none, never the " +
    "first button Qt finds by itself (Show A); in a box being typed in, Enter is the box's own",
  () => {
    const seen: Record<string, string[]> = {};
    for (const withMain of [true, false]) {
      const w = window(withMain);
      for (const [name, el] of [
        ["list", w.list],
        ["box", w.box],
      ] as const) {
        el.focus();
        fireEvent.keyDown(el, { key: "Enter" });
        seen[`${withMain}, ${name}`] = [...w.pressed];
        w.pressed.length = 0;
      }
      // (the keypad's Enter is the same key; with Ctrl, Alt or Shift it is not Enter's)
      w.list.focus();
      fireEvent.keyDown(w.list, { key: "Enter", code: "NumpadEnter" });
      fireEvent.keyDown(w.list, { key: "Enter", ctrlKey: true });
      seen[`${withMain}, keypad`] = [...w.pressed];
      w.watch.destroy();
      w.root.remove();
    }
    expect(seen).toEqual({
      "true, list": ["Start"],
      "true, box": [],
      "true, keypad": ["Start"],
      "false, list": [],
      "false, box": [],
      "false, keypad": [],
    });
  },
);

test(
  "window parts: a drop-down with the focus leaves Enter to the window, as Qt's drop-down does: Enter presses the " +
    "window's accent button (Start), or nothing when it has none, and its list stays closed",
  async () => {
    const seen: Record<string, unknown> = {};
    for (const withMain of [true, false]) {
      const root = document.createElement("div");
      document.body.append(root);
      const { getByRole } = render(Select<string>, {
        target: root,
        props: { items: [{ value: "apo", text: "Equalizer APO" }, { value: "peace", text: "Peace" }], value: "apo", name: "Your EQ app" },
      });
      const main = document.createElement("button");
      main.type = "button";
      main.className = "btn accent";
      main.textContent = "Start";
      root.append(main);
      const pressed: string[] = [];
      main.addEventListener("click", () => pressed.push("Start"));
      const watch = enterPresses(root, () => (withMain ? main : null));
      const box = getByRole("combobox", { name: "Your EQ app" });
      box.focus();
      await fireEvent.keyDown(box, { key: "Enter" });
      seen[withMain ? "with Start" : "without"] = { pressed, list: box.getAttribute("aria-expanded") };
      watch.destroy();
    }
    expect(seen).toEqual({ "with Start": { pressed: ["Start"], list: "false" }, without: { pressed: [], list: "false" } });
  },
);

test("window parts: an empty list or table shows one gray line in its middle, which goes with the first row and comes back with none", async () => {
  const { container, rerender } = render(EmptyText, { rows: 0, text: "No filters. Click Add filter." });
  const line = () => container.querySelector("[data-empty]");
  const empty = line()?.textContent;
  await rerender({ rows: 1, text: "No filters. Click Add filter." });
  const gone = line() === null;
  await rerender({ rows: 0, text: "No filters. Click Add filter." });
  expect({ empty, gone, back: line()?.className }).toEqual({
    empty: "No filters. Click Add filter.",
    gone: true,
    back: "empty",
  });
});

test("window parts: a warning bar: the warning sign (read as \"Warning\"), its words wrapping, its action's button at the right", async () => {
  const done: string[] = [];
  const { getByRole, container } = render(WarningBar, {
    text: "Equalizer APO isn't installed on this device, so EQ won't apply.",
    action: "Open APO Configurator",
    onaction: () => done.push("open"),
  });
  const bar = container.querySelector(".infobar")!;
  const parts = [...bar.children].map((el) => el.tagName.toLowerCase());
  await fireEvent.click(getByRole("button", { name: "Open APO Configurator" }));
  expect({
    sign: getByRole("img", { name: "Warning" }).getAttribute("data-icon"),
    words: bar.querySelector("p")?.textContent,
    parts,
    done,
  }).toEqual({
    sign: "warning",
    words: "Equalizer APO isn't installed on this device, so EQ won't apply.",
    parts: ["svg", "p", "button"],
    done: ["open"],
  });
});
