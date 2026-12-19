// The bubbles (lib\ui\bubbles.svelte.ts, Bubble.svelte, InfoMark.svelte; bubble.py): links in a "do this first"
// or ⓘ bubble open and the bubble stays, the app-wide watch exists only while one shows, Esc goes to an open menu
// first, a bubble follows its control only while the window shows, a screen reader hears an announcement, the size is
// measured once for its words, words show as their characters. Where a bubble goes and what happens when its control
// scrolls away are tested in Edge (tests\layout\bubble.test.ts). Ported from tests\ui\test_bubble.py; the checks
// after the ported ones cover the bubble lines that file left to others (GH-B04, B09, B10, B14).

import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { fireEvent, render } from "@testing-library/svelte";
import InfoMark from "../../src/lib/ui/InfoMark.svelte";
import Menu from "../../src/lib/ui/Menu.svelte";
import {
  bubbles,
  bubbleWords,
  closeBubble,
  following,
  say,
  showInfo,
  tell,
  watching,
  type BubbleKind,
} from "../../src/lib/ui/bubbles.svelte";
import { shownTip, TIP_DELAY_MS } from "../../src/lib/ui/tooltip";
import { stubLayout } from "./stub-layout";

let place: HTMLElement;

beforeEach(() => {
  stubLayout();
  place = document.createElement("div");
  document.body.append(place);
});

afterEach(async () => {
  vi.useRealTimers();
  for (const kind of ["tell", "info", "say"] as BubbleKind[]) closeBubble(kind);
  // (a bubble is watched from the turn after it shows: a test's watch still to come runs now, on a closed bubble, and
  // not in the next test, where it would watch that test's bubble of its kind before its own turn)
  await nextTurn();
  place.remove();
});

/** A button of the window (a control a bubble can point at). */
function button(words: string): HTMLButtonElement {
  const b = document.createElement("button");
  b.type = "button";
  b.textContent = words;
  place.append(b);
  return b;
}

/** The next turn of the page: a bubble's watch starts then; its words reach the screen reader. */
const nextTurn = () => new Promise((r) => setTimeout(r, 0));

const bubbleOf = (kind: BubbleKind) => document.querySelector<HTMLElement>(`[data-bubble="${kind}"]`);

/** A press and a click at an element, as the pointer makes them. */
async function clickAt(el: Element) {
  await fireEvent.pointerDown(el);
  await fireEvent.click(el);
}

test(
  "bubble: a click on a link in a \"do this first\" bubble opens the link and the bubble stays; a click at a " +
    "different place closes it",
  async () => {
    const opened: string[] = [];
    tell(button("Settings"), [{ link: "page", text: "Open the page" }], (key) => opened.push(key));
    await nextTurn();
    const watched = watching();
    await clickAt(bubbleOf("tell")!.querySelector("a")!);
    const stays = bubbleOf("tell") !== null;
    await clickAt(button("Profiles"));
    expect({ watched, opened, stays, after: bubbleOf("tell"), watching: watching() }).toEqual({
      watched: true,
      opened: ["page"],
      stays: true,
      after: null,
      watching: false,
    });
  },
);

test("bubble: a click on a link in an ⓘ bubble opens the link and the bubble stays", async () => {
  const opened: string[] = [];
  const { getByRole } = render(InfoMark, {
    target: place,
    props: { words: [{ link: "app", text: "Your EQ app" }], name: "Your EQ app", links: (key: string) => opened.push(key) },
  });
  await clickAt(getByRole("button", { name: "About Your EQ app" }));
  await nextTurn();
  await clickAt(bubbleOf("info")!.querySelector("a")!);
  expect({ opened, stays: bubbleOf("info") !== null }).toEqual({ opened: ["app"], stays: true });
});

test(
  "bubble: the app-wide watch is on while a \"do this first\" bubble shows, and goes as it closes (by its ✕ " +
    "or its time), not at the next press",
  async () => {
    tell(button("Settings"), "Do this first.");
    await nextTurn();
    const on = watching();
    await fireEvent.click(bubbleOf("tell")!.querySelector("button[aria-label='Close the message']")!);
    const byX = watching();
    tell(button("Settings"), "Do this first.");
    await nextTurn();
    // (closed by the code, the way a bubble's own timer closes it)
    closeBubble("tell");
    const byTime = watching();
    expect({ on, byX, byTime }).toEqual({ on: true, byX: false, byTime: false });
  },
);

test("bubble: Esc closes an open menu first and the bubble stays; the next Esc closes the bubble", async () => {
  const anchor = button("Settings");
  tell(anchor, "Do this first.");
  await nextTurn();
  let menuOpen = true;
  const menu = render(Menu, {
    target: place,
    props: { items: [{ text: "One", onclick: () => {} }], anchor: button("Add"), onclose: () => (menuOpen = false) },
  });
  const opened = document.activeElement?.getAttribute("role") === "menu";
  await fireEvent.keyDown(document.activeElement!, { key: "Escape" });
  const first = { menu: menuOpen, bubble: bubbleOf("tell") !== null };
  menu.unmount();
  await fireEvent.keyDown(anchor, { key: "Escape" });
  expect({ opened, first, bubble: bubbleOf("tell") }).toEqual({ opened: true, first: { menu: false, bubble: true }, bubble: null });
});

test(
  "bubble: a message's bubble follows its control while the window shows, stops while the window is in the " +
    "tray or minimized, and follows again when it shows; it stops when it closes",
  async () => {
    let state: DocumentVisibilityState = "visible";
    const visibility = vi.spyOn(document, "visibilityState", "get").mockImplementation(() => state);
    try {
      say("Kept until the next one.", { ms: 0, anchor: button("Save filters") });
      const shown = following();
      const states: Record<string, [boolean, boolean]> = {};
      // (in the tray or minimized, Windows hides the window's page: the engine says so by its visibility)
      for (const name of ["tray", "minimized"]) {
        state = "hidden";
        document.dispatchEvent(new Event("visibilitychange"));
        const off = following();
        state = "visible";
        document.dispatchEvent(new Event("visibilitychange"));
        states[name] = [off, following()];
      }
      say("");
      expect({ shown, states, after: following() }).toEqual({
        shown: true,
        states: { tray: [false, true], minimized: [false, true] },
        after: false,
      });
    } finally {
      visibility.mockRestore();
    }
  },
);

test(
  "bubble: a bubble's words go to a screen reader as an announcement, and no alert is sent (the alert plays " +
    "Windows' sound)",
  async () => {
    tell(button("Settings"), "Do this first.");
    await nextTurn();
    const live = document.querySelector("[aria-live]");
    expect({
      role: live?.getAttribute("role"),
      live: live?.getAttribute("aria-live"),
      words: live?.textContent,
      alerts: document.querySelectorAll("[role='alert'], [aria-live='assertive']").length,
    }).toEqual({ role: "status", live: "polite", words: "Do this first.", alerts: 0 });
  },
);

test(
  "bubble: placed again with the same words it is not measured again and stays as it is; with new words it " +
    "is measured once",
  async () => {
    tell(button("Settings"), "Do this first.");
    await nextTurn();
    const b = bubbles.tell;
    const el = bubbleOf("tell")!;
    const before = b.measured;
    const at = [el.style.left, el.style.top];
    for (let i = 0; i < 5; i++) b.place?.();
    const same = [b.measured - before, [el.style.left, el.style.top]];
    b.words = "Do this first, then the other one.";
    await nextTurn();
    b.place?.();
    expect({ same, again: b.measured - before }).toEqual({ same: [0, at], again: 1 });
  },
);

test("bubble: a press takes a hidden bubble and a deleted one off the watch, and is not kept from its control", async () => {
  const seen: [boolean, boolean, boolean][] = [];
  for (const away of [(el: HTMLElement) => (el.hidden = true), (el: HTMLElement) => el.remove()]) {
    tell(button("Settings"), "Do this first.");
    await nextTurn();
    away(bubbleOf("tell")!);
    const target = button("Profiles");
    let reached = false;
    target.addEventListener("pointerdown", () => (reached = true));
    const before = watching();
    const ev = new PointerEvent("pointerdown", { bubbles: true, cancelable: true });
    const notKept = target.dispatchEvent(ev) && reached;
    seen.push([before, notKept, watching()]);
    closeBubble("tell");
  }
  expect(seen).toEqual([
    [true, true, false],
    [true, true, false],
  ]);
});

test("message: a name with tags shows as its characters", async () => {
  const name = '<b>Bold</b><img src="file://attacker.example/share/a.png">';
  say(`Removed “${name}” from this device`);
  await nextTurn();
  const words = bubbleOf("say")!.querySelector(".words")!;
  expect({ text: words.textContent?.trim(), tags: words.querySelectorAll("b, img").length }).toEqual({
    text: `Removed “${name}” from this device`,
    tags: 0,
  });
});

test("message: the app's own words are as they were", async () => {
  say("Saved 3 files");
  await nextTurn();
  expect([bubbleWords("say"), bubbleOf("say")!.querySelector(".words")!.textContent?.trim()]).toEqual(["Saved 3 files", "Saved 3 files"]);
});

test("bubble: one bubble of each kind per window: a new message replaces the words, a new \"do this first\" the one before", async () => {
  const anchor = button("Settings");
  say("Saved.");
  say("Saved again.");
  tell(anchor, "Do this first.");
  tell(anchor, "Do that first.");
  await nextTurn();
  expect({
    say: [...document.querySelectorAll("[data-bubble='say'] .words")].map((w) => w.textContent?.trim()),
    tell: [...document.querySelectorAll("[data-bubble='tell'] .words")].map((w) => w.textContent?.trim()),
  }).toEqual({ say: ["Saved again."], tell: ["Do that first."] });
});

test("bubble: the press that opened a \"do this first\" bubble doesn't close it; the watch starts at the next turn", async () => {
  const b = button("Calculate");
  b.addEventListener("pointerdown", () => tell(b, "Select a target and a measurement first."));
  await clickAt(b);
  const kept = bubbleOf("tell") !== null;
  await nextTurn();
  expect({ kept, watching: watching() }).toEqual({ kept: true, watching: true });
});

test("bubble: every bubble has ✕ (tooltip \"Close\", name \"Close the message\"), and Undo when it can undo (tooltip \"Undo (Ctrl+Z)\")", async () => {
  vi.useFakeTimers();
  const undone: string[] = [];
  tell(button("Settings"), "Do this first.");
  say("Removed “KZ” from EQs to compare", { undo: () => undone.push("undo") });
  await vi.advanceTimersByTimeAsync(0);
  const xs = [...document.querySelectorAll("[data-bubble] button[aria-label='Close the message']")];
  await fireEvent.pointerEnter(xs[0], { clientX: 5, clientY: 5 });
  await vi.advanceTimersByTimeAsync(TIP_DELAY_MS);
  const tip = shownTip();
  const undo = bubbleOf("say")!.querySelector<HTMLButtonElement>("button.undo")!;
  const undoTip = undo.getAttribute("aria-description");
  // (Ctrl+Z in the window while the message shows: the same Undo)
  await fireEvent.keyDown(window, { key: "z", ctrlKey: true });
  expect({ xs: xs.length, tip, undoTip, undone, said: bubbleOf("say") }).toEqual({
    xs: 2,
    tip: "Close",
    undoTip: "Undo (Ctrl+Z)",
    undone: ["undo"],
    said: null,
  });
});

test(
  "bubble: an ⓘ: its words in its tooltip, a click shows them in a bubble; hidden with no words; named \"About " +
    "<name>\" (or \"More information\") with its words as its description",
  async () => {
    const words = "Double-click the graph or click Add filter to add bands";
    const { getByRole, rerender } = render(InfoMark, { target: place, props: { words, name: "Start from" } });
    const mark = getByRole("button", { name: "About Start from" });
    const described = mark.getAttribute("aria-description");
    await clickAt(mark);
    const shown = bubbleWords("info");
    const plain = render(InfoMark, { target: place, props: { words: "A note." } });
    const unnamed = plain.getByRole("button", { name: "More information" }) !== null;
    await rerender({ words: "", name: "Start from" });
    expect({ described, shown, unnamed, hidden: place.querySelectorAll("button[aria-label='About Start from']").length }).toEqual({
      described: words,
      shown: words,
      unnamed: true,
      hidden: 0,
    });
  },
);

test(
  "bubble: one Esc closes one bubble (bubble.py's watch): with a \"do this first\" and an ⓘ bubble showing, the " +
    "first Esc closes the one shown first and the next Esc the other; the watch goes with the last",
  async () => {
    tell(button("Calculate"), "Select a target and a measurement first.");
    showInfo(button("About Start from"), "Double-click the graph to add a band.");
    await nextTurn();
    const both = [bubbleWords("tell"), bubbleWords("info")];
    await fireEvent.keyDown(document.body, { key: "Escape" });
    const first = [bubbleWords("tell"), bubbleWords("info"), watching()];
    await fireEvent.keyDown(document.body, { key: "Escape" });
    expect({ both, first, second: [bubbleWords("tell"), bubbleWords("info"), watching()] }).toEqual({
      both: ["Select a target and a measurement first.", "Double-click the graph to add a band."],
      first: ["", "Double-click the graph to add a band.", true],
      second: ["", "", false],
    });
  },
);

test(
  "bubble: a \"do this first\" bubble at a control that doesn't show is not shown and its words don't go to a " +
    "screen reader (bubble.py closes it before it announces), and the one showing before closes",
  async () => {
    tell(button("Settings"), "Do this first.");
    await nextTurn();
    const before = bubbleWords("tell");
    const hidden = button("Calculate");
    hidden.hidden = true;
    tell(hidden, "Select a target and a measurement first.");
    await nextTurn();
    await nextTurn();
    const live = document.querySelector("[aria-live]")!;
    expect({
      before,
      shown: bubbleOf("tell"),
      told: live.textContent?.includes("Select a target"),
      watching: watching(),
    }).toEqual({ before: "Do this first.", shown: null, told: false, watching: false });
  },
);

test(
  "message: Ctrl+Z undoes it with any keyboard layout: by the letter Z on a layout with Latin letters (AZERTY's " +
    "Z too, where QWERTY has W), by Z's key on one without (a Russian layout's я), never by another letter",
  async () => {
    const keys = {
      "US Z": { key: "z", code: "KeyZ" },
      "Russian я": { key: "я", code: "KeyZ" },
      "AZERTY's Z": { key: "z", code: "KeyW" },
      "AZERTY's W": { key: "w", code: "KeyZ" },
    };
    const undone: Record<string, boolean> = {};
    for (const [name, k] of Object.entries(keys)) {
      undone[name] = false;
      say("Removed “KZ” from EQs to compare", { undo: () => (undone[name] = true) });
      await fireEvent.keyDown(window, { ...k, ctrlKey: true });
      say("");
    }
    expect(undone).toEqual({ "US Z": true, "Russian я": true, "AZERTY's Z": true, "AZERTY's W": false });
  },
);

test("bubble: a press on the bubble (its words) keeps it, and so does a press in an open menu or list (another window as far as the bubble goes)", async () => {
  tell(button("Settings"), "Do this first.");
  await nextTurn();
  await clickAt(bubbleOf("tell")!.querySelector(".words")!);
  const onWords = bubbleOf("tell") !== null;
  let open = true;
  const menu = render(Menu, {
    target: place,
    props: { items: [{ text: "Copy filters", onclick: () => {} }], anchor: button("Add"), onclose: () => (open = false) },
  });
  await fireEvent.pointerDown(document.querySelector(".menu .mi")!);
  const inMenu = [bubbleOf("tell") !== null, open];
  menu.unmount();
  expect({ onWords, inMenu, watching: watching() }).toEqual({ onWords: true, inMenu: [true, true], watching: true });
});
