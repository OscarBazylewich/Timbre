// The name boxes of Your EQs to compare with real clicks and keys in Edge: what a click does after a new name, the
// caret, the selection and Ctrl+Z. Ported from tests\listen\test_listen_keeps_the_focus.py (names kept).

import { afterEach, expect, test, vi } from "vitest";
import { userEvent } from "vitest/browser";
import { bubbleWords } from "../../../src/lib/ui/bubbles.svelte";
import { drawnAgain, putBack, rect } from "../../eq-filters/laid";
import { focused, HD600, pin, pins } from "../../eq-listen/fixture";
import { laidOut, type Laid } from "../../eq-listen/laid";
import { timeLimit } from "../../kit/time";

afterEach(putBack);

const open = (list = pins(3)) => laidOut(1400, 900, { list, result: true });
const nameBox = (w: Laid, n: number) => w.guide<HTMLInputElement>(`compare-name:${n}`)!;
const kept = (w: Laid) => w.player.lists[HD600].map((p) => p.name);
const caret = (box: HTMLInputElement) => [box.selectionStart!, box.selectionEnd!];
/** The caret put at a place of a name, by hand. */
async function at(w: Laid, n: number, from: number, to = from) {
  const box = nameBox(w, n);
  box.focus();
  box.setSelectionRange(from, to);
  return box;
}
const type = async (w: Laid, keys: string) => {
  await userEvent.keyboard(keys);
  await w.drawn();
};
/** " new" typed at the end of the first name, not recorded yet. */
async function typedNew(w: Laid) {
  const box = await at(w, 1, nameBox(w, 1).value.length);
  await userEvent.keyboard(" new");
  return box;
}
const NEW = "Crinacle's EQ new";
const click = async (w: Laid, guide: string) => {
  await userEvent.click(w.guide(guide)!);
  await w.drawn();
};
/** Another program in front, and this one again: the box is left, and stays the page's active one. */
async function away(box: HTMLInputElement, meanwhile: () => Promise<void> | void) {
  const has = document.hasFocus;
  document.hasFocus = () => false;
  try {
    box.dispatchEvent(new FocusEvent("blur"));
    await meanwhile();
  } finally {
    document.hasFocus = has;
  }
  box.dispatchEvent(new FocusEvent("focus"));
}

test("listen: after a new name in the name box of an EQ to compare, Tab goes to Graph of that row, then to its ✕, and the page does not move (Tab went to The selected EQ, past Graph and ✕ of each row)", async () => {
  const w = await open();
  await typedNew(w);
  const before = w.panel.scrollTop;
  await type(w, "{Tab}");
  expect([focused(), kept(w)[0]]).toEqual(["compare-graph:1", NEW]);
  await type(w, "{Tab}");
  expect([focused(), w.panel.scrollTop]).toEqual(["compare-remove:1", before]);
});

test("listen: after a new name in the name box of an EQ to compare, Shift+Tab goes to ✕ of the row above, and Enter keeps the focus in that name box (each gave the focus to The selected EQ)", async () => {
  const w = await open();
  await at(w, 2, 3);
  await type(w, "x{Enter}");
  expect([focused(), kept(w)[1]]).toEqual(["compare-name:2", "oraxtory1990"]);
  await type(w, "y{Shift>}{Tab}{/Shift}");
  expect([focused(), kept(w)[1]]).toEqual(["compare-remove:1", "oraxytory1990"]);
});

test("listen: after a new name in the name box of an EQ to compare, a mouse click on Graph of a different row records the name and clears that Graph, and that Graph has the focus (the click went to a removed control: Graph did not change)", async () => {
  const w = await open();
  await typedNew(w);
  await click(w, "compare-graph:2");
  expect([kept(w)[0], w.list().map((p) => p.shown), focused()]).toEqual([NEW, [true, false, true], "compare-graph:2"]);
});

test("listen: after a new name in the name box of an EQ to compare, a mouse click on ✕ of a different row records the name and removes the EQ of that row (the click went to a removed control: the EQ stayed in the list)", async () => {
  const w = await open();
  await typedNew(w);
  await click(w, "compare-remove:2");
  expect(kept(w)).toEqual([NEW, "My warm one"]);
});

test("listen: after a new name in the name box of an EQ to compare, a mouse click on Graph of the same row records the name and clears that Graph", async () => {
  const w = await open();
  await typedNew(w);
  await click(w, "compare-graph:1");
  expect([kept(w)[0], w.list()[0].shown]).toEqual([NEW, false]);
});

test("a new name, then ✕ of its own row removes that EQ, with its new name in Undo's words", async () => {
  const w = await open();
  await typedNew(w);
  await click(w, "compare-remove:1");
  expect(kept(w)).toEqual(["oratory1990", "My warm one"]);
  await vi.waitFor(() => expect(bubbleWords("say")).toContain(`Removed “${NEW}” from EQs to compare`), timeLimit(1_000));
  await userEvent.click(document.querySelector(".bubble .undo")!);
  await w.drawn();
  expect(bubbleWords("say")).toContain(`Restored “${NEW}” to EQs to compare for HD 600`);
  expect(kept(w)).toEqual([NEW, "oratory1990", "My warm one"]);
});

test("a new name is recorded as another program takes the keyboard, so that a quit from the tray keeps it, and the list and its version show it", async () => {
  const w = await open();
  const box = await typedNew(w);
  await away(box, async () => {
    await w.drawn();
    expect([box.value, kept(w)[0], w.texts()[2]]).toEqual([NEW, NEW, `3 ${NEW}`]);
  });
  expect([focused(), caret(box)]).toEqual(["compare-name:1", [NEW.length, NEW.length]]);
});

test("listen: after a new name in the name box of an EQ to compare, a mouse click on a version's button records the name and selects that version; the button of the EQ shows the new name", async () => {
  const w = await open();
  await typedNew(w);
  // (the new name widens the bar's buttons: the one clicked is the one that was under the pointer)
  await userEvent.click(w.version(4));
  await w.drawn();
  expect([w.active(), w.texts()[2]]).toEqual(["b", `3 ${NEW}`]);
});

test("listen: after a new name in the name box of an EQ to compare, a mouse click in the name box of a different row records the name and gives that box the focus: the letters typed then go into that box", async () => {
  const w = await open();
  await typedNew(w);
  await click(w, "compare-name:2");
  expect(focused()).toBe("compare-name:2");
  await type(w, "{End}ok{Enter}");
  expect(kept(w)).toEqual([NEW, "oratory1990ok", "My warm one"]);
});

test("listen: after a new name in the name box of an EQ to compare, a mouse click on a list of the card (Sound) records the name and opens that list; the button of the EQ shows the new name when the list closes", async () => {
  const w = await open();
  await typedNew(w);
  await click(w, "listen-sound");
  expect(document.querySelector(".select-list")).not.toBeNull();
  await type(w, "{Escape}");
  expect([kept(w)[0], w.texts()[2]]).toEqual([NEW, `3 ${NEW}`]);
});

test("listen: after a new name in the name box of an EQ to compare, a mouse click in the name box of a different row puts the caret where the click was, and a drag there selects the letters under it: the letter typed then goes there, as with no new name before (the caret went to the end of the name with nothing selected, and the letter went there)", async () => {
  const w = await open();
  const box = nameBox(w, 2);
  const where = async (x: number) => {
    await userEvent.click(box, { position: { x, y: 16 } });
    await w.drawn();
    return caret(box);
  };
  const plain = await where(40);
  expect(plain[0]).toBeGreaterThan(0);
  expect(plain[0]).toBeLessThan("oratory1990".length);
  await typedNew(w);
  expect(await where(40)).toEqual(plain);
  await type(w, "Z");
  expect(box.value).toBe(`oratory1990`.slice(0, plain[0]) + "Z" + "oratory1990".slice(plain[0]));
  // a drag from there to the box's start
  await typedNew(w);
  await userEvent.dragAndDrop(box, box, { sourcePosition: { x: 60, y: 16 }, targetPosition: { x: 1, y: 16 }, steps: 6 } as object);
  await w.drawn();
  const [from, to] = caret(box);
  expect([from, to > from]).toEqual([0, true]);
});

test("listen: after that click, the card shows the new name: in its name box, on the button of its version, and in the names of its row that a screen reader reads", async () => {
  const w = await open();
  await typedNew(w);
  await click(w, "compare-name:2");
  expect([nameBox(w, 1).value, w.texts()[2]]).toEqual([NEW, `3 ${NEW}`]);
  expect(["name", "graph", "remove"].map((g) => w.guide(`compare-${g}:1`)!.getAttribute("aria-label"))).toEqual([
    `Name of ${NEW}`,
    `Show ${NEW} on the graph`,
    `Remove ${NEW} from the EQs to compare`,
  ]);
});

test("listen: Enter in the name box of an EQ to compare, with no new name, keeps the caret where a click put it, between two letters of the name", async () => {
  const w = await open();
  const box = await at(w, 2, 4);
  await type(w, "{Enter}");
  expect([caret(box), focused()]).toEqual([[4, 4], "compare-name:2"]);
});

test("listen: a letter typed in the middle of the name of an EQ to compare, then Enter: the name box of that row has the focus with the caret after that letter, and the next letter goes there (the caret went to the end of the name, and the next letter went there)", async () => {
  const w = await open();
  const box = await at(w, 2, 4);
  await type(w, "X{Enter}");
  expect([caret(box), kept(w)[1]]).toEqual([[5, 5], "oratXory1990"]);
  await type(w, "Y{Enter}");
  expect(kept(w)[1]).toBe("oratXYory1990");
});

test("listen: letters selected with Shift and an arrow key after a typed letter, then Enter: the name is recorded, and the same letters stay selected in the name box of that row with the caret at the same end of them, the left end or the right end (nothing was selected, with the caret at the end of the name)", async () => {
  const w = await open();
  for (const [arrow, end, direction] of [["ArrowLeft", [3, 5], "backward"], ["ArrowRight", [5, 7], "forward"]] as const) {
    const box = await at(w, 2, 4);
    await type(w, `X{Shift>}{${arrow}}{${arrow}}{/Shift}{Enter}`);
    expect([caret(box), box.selectionDirection]).toEqual([end, direction]);
  }
});

test("listen: a calculation that ends after a letter typed in the middle of the name of an EQ to compare keeps the focus in that name box with the caret after that letter, and the next letter goes there (the caret went to the end of the name, and the next letter went there)", async () => {
  const w = await open();
  const box = await at(w, 2, 4);
  await userEvent.keyboard("X");
  w.eq.showEq({ id: "another", filters: pins(1)[0].filters });
  await w.drawn();
  expect([caret(box), kept(w)[1]]).toEqual([[5, 5], "oratory1990"]);
  await type(w, "Y{Enter}");
  expect(kept(w)[1]).toBe("oratXYory1990");
});

test("listen: Enter after a new name that the app records with fewer characters (a space at its start, two spaces between two letters, more than 80 characters): the name box of that row has the focus with the caret at the end of the recorded name and nothing selected, and the next letter goes to the end of the name", async () => {
  const w = await open([pin("a", "abcdef"), pin("b", "x".repeat(80), { color: 1 })]);
  const box = await at(w, 1, 0);
  await type(w, " {Enter}");
  expect([box.value, caret(box)]).toEqual(["abcdef", [6, 6]]);
  await at(w, 1, 3);
  await type(w, "  {Enter}");
  expect([box.value, caret(box)]).toEqual(["abc def", [7, 7]]);
  await type(w, "g{Enter}");
  expect(kept(w)[0]).toBe("abc defg");
  const long = await at(w, 2, 2);
  await type(w, "y{Enter}");
  expect([long.value, caret(long), focused()]).toEqual(["xxy" + "x".repeat(77), [80, 80], "compare-name:2"]);
});

test("listen: an emoji at the end of the name of an EQ to compare (2 positions in the name box), a space, then Enter: the name is recorded with no space, and the caret is at the end of the name, after the emoji; the next letter and Enter put that letter after the emoji in the name box, in the list of the card, in its file and on the button of its version (the caret went between the two halves of the emoji, and the next letter took the emoji out of the name)", async () => {
  const w = await open([pin("a", "Bass 🎧")]);
  const box = await at(w, 1, 7);
  await type(w, " {Enter}");
  expect([box.value, caret(box)]).toEqual(["Bass 🎧", [7, 7]]);
  await type(w, "a{Enter}");
  expect([box.value, w.list()[0].name, kept(w)[0], w.texts()[2]]).toEqual(["Bass 🎧a", "Bass 🎧a", "Bass 🎧a", "3 Bass 🎧a"]);
});

test("listen: an emoji typed in the middle of the name of an EQ to compare, then Enter: the name is recorded with the emoji, the caret is immediately after the emoji, and the next letter goes there (the caret went to the end of the name, and the next letter went there)", async () => {
  const w = await open([pin("a", "abcd")]);
  const box = await at(w, 1, 2);
  document.execCommand("insertText", false, "🎧");
  await type(w, "{Enter}");
  expect([kept(w)[0], caret(box)]).toEqual(["ab🎧cd", [4, 4]]);
  await type(w, "x{Enter}");
  expect(kept(w)[0]).toBe("ab🎧xcd");
});

test("listen: the name box of an EQ to compare with no text in it stays empty while the person uses a different program (the person can get a name there), and the letter typed after that is the new name", async () => {
  const w = await open();
  const box = await at(w, 1, 0, 99);
  await userEvent.keyboard("{Delete}");
  await away(box, w.drawn);
  expect([box.value, kept(w)[0]]).toEqual(["", "Crinacle's EQ"]);
  await type(w, "N{Enter}");
  expect(kept(w)[0]).toBe("N");
});

test("listen: text typed in the name box of an EQ to compare, then a different program (the box keeps the text), then Tab or a click on a different control with no new letter: the name box shows the recorded name (the box kept its text: two spaces between two letters, 85 letters, spaces at the start, no text, or a space at the end)", async () => {
  const w = await open();
  for (const [text, recorded] of [["a  b", "a b"], ["x".repeat(85), "x".repeat(80)], ["  c", "c"], ["", "c"], ["d ", "d"]]) {
    for (const then of ["Tab", "click"]) {
      const box = await at(w, 1, 0, 999);
      if (text) document.execCommand("insertText", false, text);
      else await userEvent.keyboard("{Delete}");
      await away(box, w.drawn);
      expect([box.value, kept(w)[0]]).toEqual([text, recorded]);
      if (then === "Tab") await type(w, "{Tab}");
      else await click(w, "compare-name:2");
      expect([box.value, kept(w)[0]]).toEqual([recorded, recorded]);
    }
  }
});

test("listen: letters typed in the name of an EQ to compare, then Enter, then Ctrl+Z: the letters go out of the name box, as in a text box of Windows, and the next Enter records the name without them (Ctrl+Z did nothing: after Enter, the name box was a new control with no step to undo)", async () => {
  const w = await open();
  const box = await at(w, 1, 13);
  await type(w, "abc{Enter}");
  expect(kept(w)[0]).toBe("Crinacle's EQabc");
  await type(w, "{Control>}z{/Control}");
  expect(box.value).toBe("Crinacle's EQ");
  await type(w, "{Enter}");
  expect(kept(w)[0]).toBe("Crinacle's EQ");
});

test("listen: letters and a space typed at the end of the name of an EQ to compare, then Enter (the name is recorded with no space at its end, and the box shows it), then Ctrl+Z: the first one puts the typed text into the box again, the second one takes it out, and the next Enter records the name without the letters (Ctrl+Z did nothing: the box got the recorded name as a new text, with no step to undo)", async () => {
  const w = await open();
  const box = await at(w, 1, 13);
  await type(w, "abc {Enter}");
  expect(box.value).toBe("Crinacle's EQabc");
  await type(w, "{Control>}z{/Control}");
  expect(box.value).toBe("Crinacle's EQabc ");
  await type(w, "{Control>}z{/Control}");
  expect(box.value).toBe("Crinacle's EQ");
  await type(w, "{Enter}");
  expect(kept(w)[0]).toBe("Crinacle's EQ");
});

test("listen: a letter typed in the middle of a name of an EQ to compare that is wider than its box, then Enter: the name stays where it is in the box, and the caret also (the name moved under the caret: 254 px in a box of 744 px)", async () => {
  const w = await open([pin("a", "A name that is wider than its box in the panel, with more words")]);
  const box = await at(w, 1, 40);
  await userEvent.keyboard("X");
  await drawnAgain();
  const before = [box.scrollLeft, caret(box)];
  expect(box.scrollWidth).toBeGreaterThan(rect(box).width);
  await type(w, "{Enter}");
  expect([box.scrollLeft, caret(box)]).toEqual(before);
});

test("listen: a word and a space typed in the name box of an EQ to compare, then a different program, then a second word: the name box keeps the space while the person uses that program, and the name has the two words with the space between them (the box lost the space, and the two words became one word)", async () => {
  const w = await open();
  const box = await at(w, 1, 0, 99);
  await userEvent.keyboard("Two ");
  await away(box, w.drawn);
  expect([box.value, caret(box), kept(w)[0]]).toEqual(["Two ", [4, 4], "Two"]);
  await userEvent.keyboard("words");
  expect([box.value, kept(w)[0]]).toEqual(["Two words", "Two"]);
  await type(w, "{Enter}");
  expect(kept(w)[0]).toBe("Two words");
});

test("listen: a calculation that ends after a word and a space typed in the name box of an EQ to compare: the box keeps the space, the name is recorded only at Enter, and the second word typed then comes after the space (the calculation recorded the first word, the space went out of the box, and the two words became one word)", async () => {
  const w = await open();
  const box = await at(w, 1, 0, 99);
  await userEvent.keyboard("Two ");
  w.eq.showEq({ id: "another", filters: pins(1)[0].filters });
  await w.drawn();
  expect([box.value, kept(w)[0]]).toEqual(["Two ", "Crinacle's EQ"]);
  await type(w, "words{Enter}");
  expect(kept(w)[0]).toBe("Two words");
});

test("listen: letters typed in the name of an EQ to compare, then a calculation that ends, then Ctrl+Z: the letters go out of the name box (Ctrl+Z did nothing: the name box was a new control, and the calculation recorded the name with the letters)", async () => {
  const w = await open();
  const box = await at(w, 1, 13);
  await userEvent.keyboard("abc");
  w.eq.showEq({ id: "another", filters: pins(1)[0].filters });
  await w.drawn();
  await type(w, "{Control>}z{/Control}");
  expect([box.value, kept(w)[0]]).toEqual(["Crinacle's EQ", "Crinacle's EQ"]);
});

test("listen: a click on Graph of an EQ to compare keeps the focus on that Graph, and a click on ✕ gives the focus to ✕ of the row now in its place (each gave the focus to The selected EQ)", async () => {
  const w = await open();
  await click(w, "compare-graph:1");
  expect(focused()).toBe("compare-graph:1");
  await click(w, "compare-remove:1");
  expect([focused(), kept(w)]).toEqual(["compare-remove:1", ["oratory1990", "My warm one"]]);
});
