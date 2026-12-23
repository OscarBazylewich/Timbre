// The parts every window shares, as Edge lays them out and presses them (window_parts.py): the message line, a
// window's last row, Enter on a focused button and on the other controls with an Enter of their own, the dialogs
// and their band, a part that scrolls. Ported from tests\ui\test_window_parts.py. Renamed because the owner's choice
// for the demos changed what they check (the title bar's X is Close: a window's last row has no Close of its own):
//   "window parts: a window's footer: its extras at the left, then its message line, its main action, and Close at
//    the right end (plain: no accent, no symbol), which closes it"
//   "window parts: Enter on a focused button presses that button (a footer's Close, a dialog's Cancel), not the
//    window's main one; the keypad's Enter in a box being typed in is the box's too (never a button Qt chose)"
// Ported from tests\ui\test_window_rules.py, test_window.py and test_screens_fit.py. Renamed because the demos' look
// changed what they check (demo J's dialogs: Cancel first and the verb at the right, 18 px from the window's edges,
// buttons as wide as their words with no smallest width; the demos' thin scroll bar, 10 px in Edge, so the 14 px
// margin keeps 4 px beside it; and the page has no Python objects to let go of). Now "window parts: a name asked for
// in a dialog…", "window parts: a dialog's band…" and "window parts: a part that scrolls…":
//   "dialogs: a name asked for (Rename the device, Save as a target) ends with Windows 11's band, its verb first in
//    the accent, then Cancel, its words 24 px from the edges, as Paste filters' and Set up's"
//   "message boxes: the answer Enter gives in the accent (as Windows 11's dialogs), every button wide enough for its
//    words and none narrower than 64 px"
//   "screens: a scrolling screen's right space follows its scroll bar (2 px beside a bar), and a change of the bar's
//    range after Python let go of the bar is no error"

import { afterEach, expect, test, vi } from "vitest";
import { createRawSnippet, flushSync, type Snippet } from "svelte";
import { render } from "@testing-library/svelte";
import { userEvent } from "vitest/browser";
import Dialog from "../../src/lib/ui/Dialog.svelte";
import Footer from "../../src/lib/ui/Footer.svelte";
import MessageLine from "../../src/lib/ui/MessageLine.svelte";
import ScrollArea from "../../src/lib/ui/ScrollArea.svelte";
import { askText } from "../../src/lib/ui/dialog";
import { enterPresses } from "../../src/lib/ui/enter";
import { READ_MS, SAID_MS, UNDO_MS } from "../../src/lib/ui/message";
import { shownTip, TIP_DELAY_MS } from "../../src/lib/ui/tooltip";
import EnterWindow from "./EnterWindow.svelte";
import { timeLimit } from "../kit/time";

afterEach(() => {
  vi.useRealTimers();
  document.body.querySelectorAll(":scope > div, :scope > dialog").forEach((d) => d.remove());
});

/** A button for a snippet: its words, and what its click adds to `pressed`. */
const button = (words: string, pressed: string[], cls = "btn"): Snippet =>
  createRawSnippet(() => ({
    render: () => `<button type="button" class="${cls}">${words}</button>`,
    setup: (el: Element) => el.addEventListener("click", () => pressed.push(words)),
  }));

const settle = async () => {
  flushSync();
  await new Promise((r) => requestAnimationFrame(() => r(null)));
};

function host(width: number) {
  const d = document.createElement("div");
  d.style.width = `${width}px`;
  document.body.append(d);
  return d;
}

test(
  "window parts: the message line shows Undo beside what was just done when it can be undone (kept 20 s), and " +
    "Undo puts it back and clears the line; none otherwise (6 s, longer for longer words); the line keeps Undo's " +
    "room, so it never grows and nothing above it moves",
  async () => {
    const putBack: boolean[] = [];
    const { component: line, container } = render(MessageLine, { target: host(520) });
    const box = () => container.querySelector(".message-line")!.getBoundingClientRect();
    const undo = container.querySelector<HTMLButtonElement>("button.undo")!;
    const shows = () => getComputedStyle(undo).visibility === "visible";
    // (how long each message is kept: the time its line asks of the timer. In Edge the test's clock runs with the
    // real one, so the times are read, not waited for: tests\ui\window-parts.test.ts waits for them in jsdom)
    const timer = vi.spyOn(window, "setTimeout");
    const asked = () => Number(timer.mock.calls.at(-1)?.[1]);
    await settle();
    const tall = box().height;
    line.say("Removed “KZ” from your EQs to compare.", undefined, () => putBack.push(true));
    await settle();
    const offered = [shows(), line.shown() !== "", box().height === tall, asked()];
    await userEvent.click(undo);
    await settle();
    const pressed = [putBack, line.shown(), shows(), undo.getBoundingClientRect().width > 0, box().height === tall];
    line.say("Saved.");
    await settle();
    const plain = [shows(), line.shown(), asked()];
    line.say("x".repeat(200));
    const longer = asked();
    timer.mockRestore();
    expect({ offered, pressed, plain, longer }).toEqual({
      offered: [true, true, true, UNDO_MS],
      pressed: [[true], "", false, true, true],
      plain: [false, "Saved.", SAID_MS],
      longer: READ_MS * 200,
    });
  },
);

test(
  "window parts: a message longer than its line is cut at the line's edge, in one line ending in \"…\", and its " +
    "tooltip has the whole message",
  async () => {
    const area = host(260);
    const { component: line, container } = render(MessageLine, { target: area });
    const long = "Removed “Truthear GATe (Wide Bore Tips) (L800 IEM)” from your EQs to compare.";
    line.say(long);
    await settle();
    const words = container.querySelector<HTMLElement>(".message-line .words")!;
    const s = getComputedStyle(words);
    const box = words.getBoundingClientRect();
    const cut = {
      cut: words.scrollWidth > words.clientWidth && s.overflowX === "hidden",
      ending: s.textOverflow,
      oneLine: box.height <= parseFloat(s.lineHeight) + 1,
      inside: box.right <= area.getBoundingClientRect().right,
    };
    await userEvent.hover(words);
    await expect.poll(() => shownTip(), { timeout: timeLimit(TIP_DELAY_MS + 1500) }).toBe(long);
    expect(cut).toEqual({ cut: true, ending: "ellipsis", oneLine: true, inside: true });
  },
);

test(
  "window parts: a window's footer: its extras at the left, then its message line, then its main action at the " +
    "right end; no Close in it (the title bar's X closes the window, the owner's choice for the demos)",
  async () => {
    const pressed: string[] = [];
    const h = host(700);
    h.className = "win";
    const { container } = render(Footer, {
      target: h,
      props: { extras: button("Clear history", pressed), main: button("Start", pressed, "btn accent") },
    });
    await settle();
    const foot = container.querySelector(".win-foot")!;
    const [extra, start] = [...foot.querySelectorAll("button")].filter((b) => !b.classList.contains("undo"));
    const lineBox = foot.querySelector(".message-line")!.getBoundingClientRect();
    const xs = [extra.getBoundingClientRect().left, lineBox.left, start.getBoundingClientRect().left];
    const end = foot.getBoundingClientRect().right - start.getBoundingClientRect().right;
    const names = [...foot.querySelectorAll("button")].map((b) => b.textContent?.trim());
    expect({ ordered: xs.every((x, i) => i === 0 || x > xs[i - 1]), end: Math.round(end), close: names.includes("Close") }).toEqual({
      ordered: true,
      end: 18,
      close: false,
    });
  },
);

test(
  "window parts: Enter on a focused button presses that button (a footer's button, a dialog's Cancel), not the " +
    "window's main one; the keypad's Enter in a box being typed in is the box's too (never a button Qt chose)",
  async () => {
    const pressed: string[] = [];
    const root = host(700);
    root.innerHTML = '<input type="text" class="textbox" aria-label="Search"><button type="button" class="btn">Show A</button>';
    root.querySelector("button")!.addEventListener("click", () => pressed.push("Show A"));
    const footer = render(Footer, { target: root, props: { extras: button("Clear history", pressed), main: button("Start", pressed, "btn accent") } });
    const start = [...footer.container.querySelectorAll("button")].find((b) => b.textContent === "Start")!;
    const watch = enterPresses(root, () => start);
    await settle();
    [...footer.container.querySelectorAll("button")].find((b) => b.textContent === "Clear history")!.focus();
    await userEvent.keyboard("{Enter}");
    const onExtra = [...pressed];
    pressed.length = 0;
    const box = root.querySelector("input")!;
    box.focus();
    box.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", code: "NumpadEnter", location: 3, bubbles: true, cancelable: true }));
    await userEvent.keyboard("{Enter}");
    const inBox = [...pressed];
    watch.destroy();
    const answers: string[] = [];
    const d = render(Dialog, {
      target: host(500),
      props: { open: true, title: "Set up", verb: "Set up", onverb: () => answers.push("Set up"), oncancel: () => answers.push("Cancel"), children: button("x", []) },
    });
    await settle();
    d.getByRole("button", { name: "Cancel" }).focus();
    await userEvent.keyboard("{Enter}");
    await settle();
    expect({ onExtra, inBox, answers, open: document.querySelector("dialog[open]") }).toEqual({
      onExtra: ["Clear history"],
      inBox: [],
      answers: ["Cancel"],
      open: null,
    });
  },
);

test(
  "window parts: Enter on a fold's title opens or closes the fold and presses nothing else; a click on the title " +
    "leaves the focus where it was (1.7.17's fold button takes none from a click), so Enter after it is still the " +
    "box's; a button in the fold's head takes the focus and its Enter as any button",
  async () => {
    const done: string[] = [];
    const w = render(EnterWindow, { target: host(900), props: { done } });
    await settle();
    const title = w.container.querySelector("summary")!;
    const fold = title.parentElement as HTMLDetailsElement;
    title.focus();
    await userEvent.keyboard("{Enter}");
    await settle();
    const opened = fold.open;
    await userEvent.keyboard("{Enter}");
    await settle();
    const keys = { opened, closed: !fold.open, pressed: [...done] };
    done.length = 0;
    const box = w.getByRole("textbox", { name: "File name" });
    box.focus();
    await userEvent.click(title.querySelector(".strong")!);
    await settle();
    const clicked = { open: fold.open, focus: document.activeElement === box };
    await userEvent.keyboard("{Enter}");
    await settle();
    const after = { open: fold.open, pressed: [...done] };
    // (in the head while the fold is open)
    const revert = w.queryByRole("button", { name: "Revert to defaults" });
    let head: unknown = "the fold is closed";
    if (revert) {
      await userEvent.click(revert);
      done.length = 0;
      const focused = document.activeElement === revert;
      await userEvent.keyboard("{Enter}");
      await settle();
      head = { focused, pressed: [...done], open: fold.open };
    }
    expect({ keys, clicked, after, head }).toEqual({
      keys: { opened: true, closed: true, pressed: [] },
      clicked: { open: true, focus: true },
      after: { open: true, pressed: [] },
      head: { focused: true, pressed: ["Revert to defaults"], open: true },
    });
  },
);

test(
  "window parts: a control with an Enter of its own keeps it, and the window's accent button stays unpressed: a " +
    "button (an input's too), a link, a text area's new line, an open drop-down list's choice (by its search box in " +
    "a dialog too), an open menu's choice, a table's chosen row opened; a tick box leaves Enter to the window; a menu " +
    "closed by Enter or Esc gives the focus back to its button",
  async () => {
    const done: string[] = [];
    const w = render(EnterWindow, { target: host(900), props: { done } });
    await settle();
    /** What `keys` did with the focus on `el` (none: where it is). */
    const press = async (el: HTMLElement | null, keys = "{Enter}") => {
      done.length = 0;
      el?.focus();
      await userEvent.keyboard(keys);
      await settle();
      return [...done];
    };
    const open = async (name: string) => {
      await userEvent.click(w.getByRole(name === "Files" ? "button" : "combobox", { name }));
      await settle();
    };
    const notes = w.getByRole("textbox", { name: "Notes" }) as HTMLTextAreaElement;
    const files = w.getByRole("button", { name: "Files" });
    const seen: Record<string, unknown> = {
      button: await press(w.getByRole("button", { name: "Sources" })),
      inputButton: await press(w.getByRole("button", { name: "Copy filters" })),
      link: await press(w.getByRole("link", { name: "Source" })),
      textArea: [await press(notes), notes.value],
      table: await press(w.getByRole("grid", { name: "EQs" })),
      tickBox: await press(w.getByRole("checkbox", { name: "Low shelf" })),
    };
    await open("Best result");
    seen.shortList = await press(null, "{ArrowDown}{Enter}");
    await open("Rig");
    seen.longList = await press(null, "12{Enter}");
    await open("Files");
    seen.menu = [await press(null, "{ArrowDown}{Enter}"), document.activeElement === files];
    // (the focused button's own Enter opens its menu again; Esc closes it)
    seen.menuEsc = [await press(files), document.querySelector("[role='menu']") !== null];
    seen.menuEscBack = [await press(null, "{Escape}"), document.querySelector("[role='menu']") === null, document.activeElement === files];
    w.unmount();
    const d = render(EnterWindow, { target: host(900), props: { done, dialog: true } });
    await settle();
    await userEvent.click(d.getByRole("combobox", { name: "Rig of the target" }));
    await settle();
    seen.dialogList = [await press(null, "12{Enter}"), document.querySelector("dialog[open]") !== null];
    const note = d.queryByRole("textbox", { name: "Note of the target" }) as HTMLTextAreaElement | null;
    seen.dialogTextArea = note ? [await press(note), note.value] : "the dialog is gone";
    const box = d.queryByRole("textbox", { name: "Name of your target" });
    seen.dialogBox = box ? await press(box) : "the dialog is gone";
    expect(seen).toEqual({
      button: ["Sources"],
      inputButton: ["Copy filters"],
      link: ["link"],
      textArea: [[], "\n"],
      table: ["opened row 0"],
      tickBox: ["Calculate"],
      shortList: ["chose Fewest filters"],
      longList: ["chose Rig 12"],
      menu: [["Import EQ files"], true],
      menuEsc: [[], true],
      menuEscBack: [[], true, true],
      dialogList: [["chose Rig 12"], true],
      dialogTextArea: [[], "\n"],
      dialogBox: ["Save"],
    });
  },
);

test(
  "window parts: a dialog's band (a line above it): Cancel, then the verb at the right in the accent, Enter's from " +
    "its box too; a question whose verb can't be undone (Delete) has the verb in red first and Cancel at the right, " +
    "the safe default; every button shows its words whole; Esc and the title bar's ✕ cancel",
  async () => {
    /** Does each of the band's buttons show its words whole (none cut by a width of its own)? */
    const whole = () => [...document.querySelectorAll<HTMLElement>("dialog[open] .win-foot button")].map((b) => b.scrollWidth <= b.clientWidth);
    const answers: string[] = [];
    let value = "Headphones (FiiO KA17)";
    const body = createRawSnippet(() => ({
      render: () => `<input type="text" class="textbox" aria-label="Your name for this device">`,
      setup: (el: Element) => {
        (el as HTMLInputElement).value = value;
        el.addEventListener("input", () => (value = (el as HTMLInputElement).value));
      },
    }));
    const question = createRawSnippet(() => ({
      render: () => `<p class="strong">Delete “Galaxy Buds2 Pro (Harman)” and its file?</p>`,
    }));
    const open = (danger: boolean) =>
      render(Dialog, {
        target: host(600),
        props: {
          open: true,
          danger,
          title: danger ? "Delete the profile" : "Rename the device",
          verb: danger ? "Delete" : "Rename",
          onverb: () => answers.push(danger ? "Delete" : "Rename"),
          oncancel: () => answers.push("Cancel"),
          children: danger ? question : body,
        },
      });
    let d = open(false);
    await settle();
    const dialog = document.querySelector("dialog")!;
    const order = [...dialog.querySelectorAll(".win-foot button")].map((b) => [b.textContent, b.classList.contains("accent")]);
    const band = getComputedStyle(dialog.querySelector(".win-foot")!).borderTopWidth;
    const box = dialog.querySelector("input")!;
    const chosen = [document.activeElement === box, box.selectionStart, box.selectionEnd];
    const words = whole();
    await userEvent.keyboard("{Enter}");
    await settle();
    d.unmount();
    for (const way of ["Escape", "x"]) {
      d = open(false);
      await settle();
      if (way === "Escape") await userEvent.keyboard("{Escape}");
      else await userEvent.click(d.getByRole("button", { name: "Close" }));
      await settle();
      d.unmount();
    }
    d = open(true);
    await settle();
    const deleteBand = [...document.querySelectorAll("dialog .win-foot button")].map((b) => [b.textContent, b.className.includes("danger"), b.classList.contains("accent")]);
    const focused = document.activeElement?.textContent;
    const questionWords = whole();
    await userEvent.keyboard("{Enter}");
    expect({ order, band, chosen, answers, question: deleteBand, focused, whole: [words, questionWords] }).toEqual({
      order: [
        ["Cancel", false],
        ["Rename", true],
      ],
      band: "1px",
      chosen: [true, 0, "Headphones (FiiO KA17)".length],
      answers: ["Rename", "Cancel", "Cancel", "Cancel"],
      question: [
        ["Delete", true, false],
        ["Cancel", false, true],
      ],
      focused: "Cancel",
      whole: [
        [true, true],
        [true, true],
      ],
    });
  },
);

test(
  "window parts: a name asked for in a dialog: its title, its words, a box with its text chosen (or its gray " +
    "example when empty), a gray note under it, then Cancel and the verb; at least 420 px wide; the text given, " +
    "or nothing when cancelled",
  async () => {
    const asked = askText({ title: "Save as a target", label: "Name of your target", text: "Diffuse field 5128 (adjusted)", verb: "Save" });
    await settle();
    const dialog = document.querySelector<HTMLDialogElement>("dialog[open]")!;
    const box = dialog.querySelector("input")!;
    const look = {
      title: dialog.querySelector(".win-title")?.textContent,
      words: dialog.querySelector(".label")?.textContent,
      chosen: [box.selectionStart, box.selectionEnd],
      wide: dialog.getBoundingClientRect().width >= 420,
      band: [...dialog.querySelectorAll(".win-foot button")].map((b) => b.textContent),
    };
    await userEvent.keyboard("My target{Enter}");
    const given = await asked;
    const again = askText({ title: "Rename the device", label: "Your name for this device", placeholder: "Headphones (FiiO KA17)", note: "Leave blank to use the Windows name", verb: "Rename" });
    await settle();
    const second = document.querySelector<HTMLDialogElement>("dialog[open]")!;
    const empty = second.querySelector("input")!;
    const note = second.querySelector(".win-body p")!;
    const gray = {
      example: empty.placeholder,
      exampleGray: getComputedStyle(empty, "::placeholder").color === getComputedStyle(note).color || getComputedStyle(empty, "::placeholder").color !== getComputedStyle(empty).color,
      note: [note.textContent, note.classList.contains("ink2")],
    };
    await userEvent.keyboard("{Escape}");
    expect({ look, given, gray, cancelled: await again }).toEqual({
      look: { title: "Save as a target", words: "Name of your target", chosen: [0, 29], wide: true, band: ["Cancel", "Save"] },
      given: "My target",
      gray: { example: "Headphones (FiiO KA17)", exampleGray: true, note: ["Leave blank to use the Windows name", true] },
      cancelled: null,
    });
  },
);

test(
  "window parts: a part that scrolls keeps its cards where they are when its scroll bar comes (the bar goes in " +
    "its right margin), and is never narrower than what it holds needs (no card is cut)",
  async () => {
    const outer = host(500);
    outer.style.cssText = "width: 500px; height: 300px; display: flex";
    const card = createRawSnippet(() => ({ render: () => `<div class="card-under-test" style="height: 100px; background: var(--field)"></div>` }));
    const r = render(ScrollArea, { target: outer, props: { children: card } });
    await settle();
    const area = outer.querySelector<HTMLElement>(".scroll-area")!;
    area.style.flex = "1";
    const cardEl = () => area.querySelector<HTMLElement>(".card-under-test")!;
    await settle();
    const before = cardEl().getBoundingClientRect().right;
    cardEl().style.height = "1000px";
    await settle();
    const bar = area.offsetWidth - area.clientWidth;
    const after = cardEl().getBoundingClientRect().right;
    const inMargin = area.getBoundingClientRect().right - bar - after;
    r.unmount();
    // (in a part narrower than its content: as wide as the content needs)
    const narrow = host(150);
    narrow.style.cssText = "width: 150px; display: flex";
    const wide = createRawSnippet(() => ({ render: () => `<div style="min-width: 300px; height: 40px"></div>` }));
    render(ScrollArea, { target: narrow, props: { children: wide } });
    await settle();
    const holder = narrow.querySelector<HTMLElement>(".scroll-area")!;
    expect({
      still: Math.abs(after - before) < 0.5,
      bar: bar > 0,
      inMargin: inMargin >= 1.5 && inMargin <= 14,
      notCut: holder.getBoundingClientRect().width >= 300 && holder.scrollWidth <= holder.clientWidth,
    }).toEqual({ still: true, bar: true, inMargin: true, notCut: true });
  },
);
