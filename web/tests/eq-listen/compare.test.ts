// Your EQs to compare: the rows, their names, Graph, ✕ with Undo, and the three ways to add one. Ported from
// tests\listen\test_listen_card.py and test_listen_keeps_the_focus.py (names kept). Real clicks, the caret and Ctrl+Z
// are in tests\layout\eq\listen-names.test.ts; Your result's and History's Keep to compare are those screens' own.

import { fireEvent, waitFor } from "@testing-library/svelte";
import { emit } from "@tauri-apps/api/event";
import { tick } from "svelte";
import { beforeEach, describe, expect, test } from "vitest";
import type { EqFilter } from "../../src/lib/api/types/EqFilter.gen";
import { bubbleWords, closeBubble } from "../../src/lib/ui/bubbles.svelte";
import { countWords, graphNames, newColour, recorded } from "../../src/screens/eq/listen/pins";
import { boxes } from "../../src/screens/main/boxes.svelte";
import { savesDone } from "../../src/screens/main/settings/saves";
import { argsOf, box, count, held, press } from "../eq/fixture";
import { also, cmdError, conventionProblems, dialogs } from "../kit";
import { stubLayout } from "../ui/stub-layout";
import { FILTERS, focused, HD600, openListen, pin, pins, Player, type Open, type Page } from "./fixture";

beforeEach(() => {
  boxes.clear();
  for (const kind of ["say", "tell"] as const) closeBubble(kind);
  stubLayout();
});

/** Your result in front, as its tab shows it. */
async function openRows(o: Open = {}) {
  const w = await openListen(also, o);
  w.eq.pane = "result";
  await tick();
  return w;
}
const peak = (freq: number, more: Partial<EqFilter> = {}): EqFilter => ({ type: "PK", freq, gain: 3, q: 1, enabled: true, ...more });
const names = (w: Page) => w.rows().map((r) => r.querySelector("input")!.value);
const abouts = (w: Page) => w.rows().map((r) => r.querySelector(".about")!.textContent);
const kept = (w: Page, device = HD600) => w.player.lists[device].map((p) => p.name);
const said = () => bubbleWords("say");
/** A device's list is read again. */
const changed = async (w: Page, device: string) => {
  w.listen.compared.changed(device);
  await tick();
};
const says = (words: string) => waitFor(() => expect(said()).toContain(words));
const undo = async (w: Page) => {
  await waitFor(() => expect(document.querySelector(".bubble .undo")).toBeTruthy());
  await fireEvent.click(document.querySelector(".bubble .undo")!);
  await w.done();
};
const boxSays = (words: string) =>
  waitFor(() => expect(box("EQs to compare")?.querySelector(".win-body, p")?.textContent).toContain(words));
const paste = async (w: Page, text: string, name = "") => {
  await w.click("compare-add-paste");
  if (name) await w.type("listen-paste-name", name);
  await w.type("listen-paste-filters", text);
  await w.click("listen-paste-add");
  await w.done();
};

describe("adding", () => {
  test("listen: Keep to compare adds the result once (kept for this IEM, on the graph, a version to hear)", async () => {
    const w = await openRows({ card: { n: 3, mode: "best_fit", edited: false } });
    await waitFor(() => expect(w.eq.numbers?.rms).toBe(0.3));
    await w.click("compare-add-selected");
    await says("Added “#3: Best fit, 3 filters” to EQs to compare for HD 600");
    expect(w.player.lists[HD600]).toMatchObject([
      { name: "#3: Best fit, 3 filters", note: "error 0.30 dB", shown: true, color: 0, filters: FILTERS },
    ]);
    expect(w.texts().at(-1)).toBe("3 #3: Best fit, 3 filters");
    await waitFor(() => expect(w.curves()).toContain("pin:#3: Best fit, 3 filters"));
    await w.click("compare-add-selected");
    await says("Already in EQs to compare");
    expect(kept(w)).toHaveLength(1);
  });

  test("the selected EQ is named as it is: made by hand, edited, or none to add", async () => {
    const w = await openRows({ card: { n: 2, mode: "manual", edited: true } });
    await w.click("compare-add-selected");
    expect(kept(w)).toEqual(["#2: Manual, 3 filters (edited)"]);
    w.eq.showEq(null);
    await w.done();
    await w.click("compare-add-selected");
    expect(bubbleWords("tell")).toBe("No EQ to add. Calculate an EQ or create a manual EQ first.");
  });

  test("with Manual hidden (Simple), The selected EQ with no EQ yet doesn't name it", async () => {
    const w = await openRows({ filters: null, hidden: ["manual"] });
    await w.click("compare-add-selected");
    expect(bubbleWords("tell")).toBe("No EQ to add. Calculate an EQ first.");
  });

  test("listen: Keep to compare of a graphic EQ's result names it with “N bands”, keeps its engine, and its row counts bands", async () => {
    const w = await openRows({ card: { n: 1, mode: "best_fit", edited: false, engine: "graphic" } });
    await w.click("compare-add-selected");
    expect(w.player.lists[HD600]).toMatchObject([{ name: "#1: Best fit, 3 bands", engine: "graphic" }]);
    expect(abouts(w)[0]).toMatch(/^3 bands/);
  });

  test("listen: an EQ of one filter is “1 filter” in the list of EQs to compare (History's Keep to compare and the card's; it said “1 filters”), of two “2 filters”", async () => {
    const w = await openRows({ filters: [peak(1000), peak(2000, { enabled: false })] });
    await w.click("compare-add-selected");
    expect(kept(w)).toEqual(["#1: Best fit, 1 filter"]);
    expect(abouts(w)[0]).toMatch(/^1 filter( ·|$)/);
    expect([countWords(2), countWords(1, "graphic")]).toEqual(["2 filters", "1 band"]);
  });

  test("review: Listen refuses an EQ with no filter switched on; a new EQ to compare takes a colour not in use", async () => {
    const w = await openRows({ filters: [peak(1000, { enabled: false })], list: [pin("a", "A", { color: 0 }), pin("b", "B", { color: 2 })] });
    await w.click("compare-add-selected");
    expect(bubbleWords("tell")).toBe("This EQ has no filters to compare");
    expect(kept(w)).toEqual(["A", "B"]);
    await w.listen.compared.add("C", [peak(50)]);
    expect(w.list().at(-1)!.color).toBe(1);
    expect(newColour([0, 1, 2, 3].map((color) => pin("x", "x", { color })))).toBe(4);
  });

  test("listen: a full list of EQs to compare is refused with the limit that the service gave, not always 12", async () => {
    const player = new Player(pins(3));
    player.max = 3;
    const w = await openRows({ player });
    await w.click("compare-add-selected");
    expect(bubbleWords("tell")).toBe("EQs to compare is full (max 3). Remove one first.");
  });

  test("a list edited by hand, with keys that the bar has already or that come twice: every EQ shows, each with a key of its own", async () => {
    const list = pins(4).map((p, i) => ({ ...p, key: ["off", "sel", "a", "a"][i] }));
    const w = await openListen(also, { list });
    const keys = w.listen.compared.list.map((p) => p.key);
    expect([keys[2], new Set([...keys, "off", "sel"]).size]).toEqual(["a", 6]);
    expect(w.texts().slice(2)).toEqual(list.map((p, i) => `${i + 3} ${p.name}`));
    // (read again they are the same, so the version chosen stays)
    w.version(6).click();
    await changed(w, HD600);
    await w.done();
    expect([w.listen.compared.list.map((p) => p.key), w.active()]).toEqual([keys, keys[3]]);
    expect(count("listen_list")).toBe(2);
  });

  test("The selected EQ is added also when its error can't be worked out", async () => {
    const w = await openRows();
    also({ eq_numbers: () => Promise.reject(cmdError("words", "Stand-in: no numbers")) });
    await w.click("compare-add-selected");
    await w.done();
    expect(w.list().map((p) => [p.name, p.note])).toEqual([[expect.stringMatching(/^#1: Best fit, /), ""]]);
  });

  test("with no measurement chosen yet, an EQ to add says to select one first", async () => {
    const w = await openRows({ list: pins(1) });
    const { compared } = w.listen;
    compared.device = null;
    await w.click("compare-add-selected");
    expect(bubbleWords("tell")).toBe(
      "Select a measurement first. Comparison lists are stored per IEM or headphone.",
    );
  });

  test("listen: the window's line says an EQ added to the EQs to compare (with its IEM) and one removed", async () => {
    const w = await openRows();
    w.player.texts["a"] = { filters: [peak(500)] };
    await paste(w, "a", "Mine");
    await says("Added “Mine” to EQs to compare for HD 600");
    await w.click("compare-remove:1");
    await says("Removed “Mine” from EQs to compare");
  });

  test("review: Listen: the tone's frequency shown from the start; a pasted EQ says so; ✕ offers Undo, which puts it back", async () => {
    const w = await openRows({ choices: { src: "tone" } });
    expect(w.bar().querySelector(".hz")!.textContent).toBe("632 Hz");
    w.player.texts["PK 500"] = { filters: [peak(500)] };
    await paste(w, "PK 500");
    expect([names(w), abouts(w)]).toEqual([["Pasted EQ"], ["1 filter · pasted"]]);
    await w.click("compare-remove:1");
    expect(names(w)).toEqual([]);
    await undo(w);
    expect(names(w)).toEqual(["Pasted EQ"]);
  });

  test("listen: Paste filters… asks in Windows 11's dialog, its main action named by its verb (Add, in the accent, on the band below); cancelled, nothing is added and the window goes", async () => {
    const w = await openRows();
    await w.click("compare-add-paste");
    const dialog = box("Paste filters")!;
    expect(dialog.querySelector(".win-foot .accent")!.textContent!.trim()).toBe("Add");
    expect(dialog.textContent).toContain("Paste Equalizer APO lines, REW filters, or “frequency gain Q” (one per line)");
    expect(focused()).toBe("listen-paste-name");
    expect(conventionProblems(dialog)).toEqual([]);
    press(dialog, "Cancel");
    await w.done();
    expect(box("Paste filters")).toBeNull();
    expect([count("eq_read_filters"), focused()]).toEqual([0, "compare-add-paste"]);
  });

  test("Enter in the name of Paste filters adds, and in its text it is a new line", async () => {
    const w = await openRows();
    w.player.texts["PK 500"] = { filters: [peak(500)] };
    await w.click("compare-add-paste");
    await w.type("listen-paste-filters", "PK 500");
    await fireEvent.keyDown(document.activeElement!, { key: "Enter" });
    expect(box("Paste filters")).toBeTruthy();
    await w.type("listen-paste-name", "By Enter");
    await fireEvent.keyDown(document.activeElement!, { key: "Enter" });
    await w.done();
    expect(names(w)).toEqual(["By Enter"]);
  });

  test("listen: text with only items that an EQ here can't have, and text with no filters: each is refused with its own words, and no EQ is added", async () => {
    const w = await openRows();
    w.player.texts["low-pass"] = { left_out: ["1 low-pass", "1 notch"] };
    await paste(w, "low-pass");
    expect(bubbleWords("tell")).toBe("Unsupported items: 1 low-pass · 1 notch");
    await paste(w, "nothing");
    expect(bubbleWords("tell")).toBe("No filters found in this text");
    expect(kept(w)).toEqual([]);
  });

  test("listen: those two refusals are a bubble at the button (Paste filters…), not a message box", async () => {
    const w = await openRows();
    await paste(w, "nothing");
    expect([bubbleWords("tell"), boxes.shown]).toEqual(["No filters found in this text", undefined]);
  });

  test("listen: an EQ file or pasted text is read as By hand reads it (a Room EQ Wizard export: its peak and its shelf), and what an EQ here can't have (its low-pass) is said", async () => {
    const w = await openRows();
    const path = "D:\\EQs\\KZ v1.2.txt";
    w.player.texts[path] = { filters: [peak(100), peak(9000, { type: "HSQ" })], left_out: ["1 low-pass"] };
    dialogs.answer("open", path);
    await w.click("compare-add-file");
    await waitFor(() => expect(kept(w)).toEqual(["KZ v1.2"]));
    expect(abouts(w)).toEqual(["2 filters · from KZ v1.2.txt"]);
    expect(argsOf("eq_read_filters")[0]).toMatchObject({ path, listen: true });
    await boxSays("Skipped unsupported items in “KZ v1.2” (only peaking and shelf filters are supported): 1 low-pass");
  });

  test("From an EQ file: the window closed adds nothing; a file that can't be read is said in a box", async () => {
    const w = await openRows({ app: { import_folder: "D:\\Old" } });
    dialogs.answer("open", null);
    await w.click("compare-add-file");
    expect(count("eq_read_filters")).toBe(0);
    dialogs.answer("open", "D:\\gone.txt");
    also({ eq_read_filters: () => Promise.reject(cmdError("words", "Couldn't read gone.txt")) as never });
    await w.click("compare-add-file");
    await boxSays("Couldn't read gone.txt");
    expect(argsOf("plugin:dialog|open")[0].options).toMatchObject({ title: "An EQ file", defaultPath: "C:\\Users\\you" });
  });

  test("listen: the three that add an EQ to compare (The selected EQ, From an EQ file…, Paste filters…: By hand's words and order) show Windows 11's add symbol beside their words, no typed “+”, and a screen reader reads what each adds; the Guide's step points at each of them", async () => {
    // (demo I has their words alone, with no symbol: the owner's look)
    const w = await openRows();
    const adds = ["compare-add-selected", "compare-add-file", "compare-add-paste"].map((g) => w.guide(g)!);
    expect(adds.map((b) => b.textContent!.trim())).toEqual(["The selected EQ", "From an EQ file", "Paste filters"]);
    expect(adds.map((b) => b.getAttribute("aria-label"))).toEqual([
      "Add the selected EQ",
      "Add from an EQ file",
      "Add filters that you paste",
    ]);
  });
});

describe("the rows", () => {
  test("listen: with no EQs to compare, one line tells the two ways to get one (Keep to compare, or add an EQ with a button below the line)", async () => {
    const w = await openRows();
    const none = w.c.querySelector(".sect .none")!;
    expect(none.textContent!.trim()).toBe("No saved EQs yet. Click Keep to compare on a result, or add one below.");
  });

  test("with Keep to compare hidden (Simple), the line of an empty list doesn't name it", async () => {
    const w = await openRows({ hidden: ["compare"] });
    expect(w.c.querySelector(".sect .none")!.textContent!.trim()).toBe("No EQs to compare yet. Add one below.");
  });

  test("listen: the line of an empty list of EQs to compare follows the measurement: with no measurement it tells to select one, and when a measurement with no EQs comes it tells how to add an EQ", async () => {
    const w = await openRows();
    const none = () => w.c.querySelector(".sect .none")!.textContent!.trim();
    w.listen.compared.device = null;
    await tick();
    expect(none()).toBe("Select a measurement");
    w.listen.compared.device = "HD 600";
    await tick();
    expect(none()).toMatch(/^No saved EQs yet/);
  });

  test("restyle: each EQ to compare's ✕ is quiet as every ✕ (no fill or border until pointed at)", async () => {
    const w = await openRows({ list: pins(2) });
    expect([...w.c.querySelectorAll(".row .x")].map((x) => x.classList.contains("quiet"))).toEqual([true, true]);
  });

  test("listen: each EQ to compare's ✕ has no tooltip, and a screen reader reads what it removes", async () => {
    const w = await openRows({ list: pins(1) });
    const x = w.guide("compare-remove:1")!;
    expect(x.getAttribute("aria-label")).toBe("Remove Crinacle's EQ from the EQs to compare");
    expect(x.getAttribute("aria-description")).toBeNull();
  });

  test("access: each EQ to compare's name box has a name a screen reader reads (“Name of” its EQ)", async () => {
    const w = await openRows({ list: pins(2) });
    expect(w.guide("compare-name:1")!.getAttribute("aria-label")).toBe("Name of Crinacle's EQ");
    expect(w.guide("compare-graph:2")!.getAttribute("aria-label")).toBe("Show oratory1990 on the graph");
    expect(conventionProblems(w.c.querySelector(".sect")!)).toEqual([]);
  });

  test("Graph takes an EQ off the graph and puts it back, and is kept; each has its own colour", async () => {
    const w = await openRows({ list: pins(2) });
    const drawn = () => w.eq.pins.filter((p) => p.shown).map((p) => [p.name, p.colour, p.gain.length]);
    await waitFor(() =>
      expect(drawn()).toEqual([
        ["Crinacle's EQ", "var(--g-pin1)", 480],
        ["oratory1990", "var(--g-pin2)", 480],
      ]),
    );
    const asked = count("eq_numbers");
    await w.click("compare-graph:1");
    expect(drawn().map(([name]) => name)).toEqual(["oratory1990"]);
    expect(w.player.lists[HD600].map((p) => p.shown)).toEqual([false, true]);
    await w.click("compare-graph:1");
    expect(drawn()).toHaveLength(2);
    expect(count("eq_numbers")).toBe(asked); // (its curve is known)
  });

  test("the sample rate changed: their curves are worked out again", async () => {
    const w = await openRows({ list: pins(1) });
    await waitFor(() => expect(w.eq.pins[0]?.gain).toHaveLength(480));
    const own = () => argsOf("eq_numbers").filter((a) => (a.filters as EqFilter[])[0].freq === 100).length;
    const before = own();
    w.eq.set({ "site.sample_rate": 96000 });
    await waitFor(() => expect(own()).toBe(before + 1));
  });

  test("two EQs with one name have each their own over the graph, and its ✕ removes the right one", async () => {
    expect(graphNames([pin("a", "Mine"), pin("b", "Mine"), pin("c", "Mine (2)"), pin("d", "Mine")])).toEqual([
      "Mine",
      "Mine (3)",
      "Mine (2)",
      "Mine (4)",
    ]);
    const w = await openRows({ list: [pin("a", "Mine"), pin("b", "Mine", { color: 1, note: "second" })] });
    await waitFor(() => expect(w.eq.pins.map((p) => p.name)).toEqual(["Mine", "Mine (2)"]));
    w.eq.onUnpin!("Mine (2)");
    await w.done();
    expect(w.list().map((p) => p.key)).toEqual(["a"]);
  });

  test("listen: the ✕ after the name of an EQ to compare, above the graph, removes it from EQs to compare as its ✕ on the card does; Undo puts it back", async () => {
    const w = await openRows({ list: pins(2) });
    await waitFor(() => expect(w.name("oratory1990")).toBeTruthy());
    const x = w.name("oratory1990").closest(".one")!.querySelector<HTMLElement>("button:not(.name)")!;
    x.click();
    await w.done();
    expect([names(w), kept(w)]).toEqual([["Crinacle's EQ"], ["Crinacle's EQ"]]);
    await undo(w);
    expect(kept(w)).toEqual(["Crinacle's EQ", "oratory1990"]);
  });

  test("listen: ✕ removes an EQ to compare; Stop stops and the mark goes", async () => {
    const w = await openRows({ list: pins(1), choices: { src: "tone" } });
    await w.click("listen-play");
    await w.click("compare-remove:1");
    expect([w.rows(), kept(w)]).toEqual([[], []]);
    await w.click("listen-play");
    expect([w.player.playing, w.eq.marker]).toEqual([false, null]);
  });

  test("listen: the Undo of ✕ puts the EQ back and says Restored, with the name of the EQ and the IEM", async () => {
    const w = await openRows({ list: pins(1) });
    await w.click("compare-remove:1");
    await undo(w);
    await says("Restored “Crinacle's EQ” to EQs to compare for HD 600");
  });

  for (const elsewhere of [false, true]) {
    test(`Undo of ✕ puts the EQ back as it was, in its place: its key, its colour, and off the graph as before${elsewhere ? " (after another IEM was chosen)" : ""}`, async () => {
      const list = pins(3).map((p, i) => (i === 1 ? { ...p, shown: false } : p));
      const w = await openRows({ list });
      await w.click("compare-remove:2");
      expect(w.texts().slice(2)).toEqual(["3 Crinacle's EQ", "4 My warm one"]);
      if (elsewhere) {
        w.eq.chooseDevice("IE 900");
        await waitFor(() => expect(names(w)).toEqual([]));
      }
      await undo(w);
      await says("Restored “oratory1990” to EQs to compare for HD 600");
      expect(w.player.lists[HD600]).toEqual(list);
      if (!elsewhere) expect(w.texts().slice(2)).toEqual(["3 Crinacle's EQ", "4 oratory1990", "5 My warm one"]);
    });
  }

  test("Undo after another IEM was chosen puts the EQ back in the list it came from", async () => {
    const w = await openRows({ list: pins(1) });
    w.player.lists["IE 900"] = [pin("i", "For the IE 900")];
    await w.click("compare-remove:1");
    w.eq.chooseDevice("IE 900");
    await waitFor(() => expect(names(w)).toEqual(["For the IE 900"]));
    await undo(w);
    await says("Restored “Crinacle's EQ” to EQs to compare for HD 600");
    expect([kept(w), kept(w, "IE 900"), names(w)]).toEqual([["Crinacle's EQ"], ["For the IE 900"], ["For the IE 900"]]);
  });
});

describe("the list of each IEM", () => {
  test("Undo of ✕ says that the list is full when an EQ of another window took the place", async () => {
    const player = new Player(pins(3));
    player.max = 3;
    const w = await openRows({ player });
    await w.click("compare-remove:1");
    player.lists[HD600].push(pin("h", "From History"));
    await changed(w, HD600);
    await waitFor(() => expect(names(w)).toHaveLength(3));
    (document.activeElement as HTMLElement).blur();
    await undo(w);
    await says("EQs to compare is full (max 3). Remove one first.");
    expect(kept(w)).toEqual(["oratory1990", "My warm one", "From History"]);
  });

  test("Undo of ✕ after another IEM was chosen adds no second one of an EQ that is there again, and says so", async () => {
    const player = new Player(pins(2));
    const w = await openRows({ player });
    await w.click("compare-remove:2");
    w.eq.chooseDevice("IE 900");
    await waitFor(() => expect(names(w)).toEqual([]));
    player.lists[HD600].push({ ...pins(2)[1], key: "h", name: "From History" });
    await undo(w);
    await says("Already in EQs to compare");
    expect(kept(w)).toEqual(["Crinacle's EQ", "From History"]);
  });

  test("another measurement shows its own list, and its curves only over its own graph", async () => {
    const w = await openRows({ list: pins(2) });
    await waitFor(() => expect(w.eq.pins).toHaveLength(2));
    const list = held<void>();
    also({ listen_list: ({ device }) => list.answer.then(() => ({ eqs: [pin("i", `For ${device}`)], max: 12 })) as never });
    w.eq.chooseDevice("IE 900");
    await waitFor(() => expect(w.eq.curves?.name).toBe("IE 900"));
    await tick();
    expect(w.eq.pins).toEqual([]);
    list.give();
    await waitFor(() => expect(names(w)).toEqual(["For IE 900"]));
    await waitFor(() => expect(w.eq.pins.map((p) => p.name)).toEqual(["For IE 900"]));
  });

  test("listen: an EQ that comes into the list while the name box of a different EQ has the focus (Keep to compare in the window of History): the list shows the new EQ in a new row, and the name box keeps the focus, its caret and its selected letters", async () => {
    const w = await openRows({ list: pins(1) });
    const name = w.guide<HTMLInputElement>("compare-name:1")!;
    name.focus();
    name.setSelectionRange(2, 5);
    w.player.lists[HD600].push(pin("h", "From History", { color: 1 }));
    await changed(w, HD600);
    await waitFor(() => expect(names(w)).toEqual(["Crinacle's EQ", "From History"]));
    expect(document.activeElement).toBe(name);
    expect([name.selectionStart, name.selectionEnd]).toEqual([2, 5]);
    // (another IEM's list is read when that IEM is chosen)
    const read = count("listen_list");
    await changed(w, "IE 900");
    expect(count("listen_list")).toBe(read);
  });

  test("changes made one after another are saved in their order, and Undo waits for them", async () => {
    const w = await openRows({ list: pins(3) });
    const first = held<void>();
    const { player } = w;
    let calls = 0;
    also({
      listen_save: (a) => (calls++ ? Promise.resolve() : first.answer).then(() => player.save(a)) as never,
    });
    w.guide("compare-graph:1")!.click();
    w.guide("compare-graph:2")!.click();
    w.listen.compared.rename("c", "Third");
    await tick();
    expect([calls, names(w)]).toEqual([1, ["Crinacle's EQ", "oratory1990", "Third"]]);
    let over = false;
    void savesDone().then(() => (over = true)); // (a restart, or files put back, waits for them)
    await tick();
    expect(over).toBe(false);
    first.give();
    await w.done();
    expect([calls, kept(w), player.lists[HD600].map((p) => p.shown)]).toEqual([
      3,
      ["Crinacle's EQ", "oratory1990", "Third"],
      [false, false, true],
    ]);
    await waitFor(() => expect(over).toBe(true));
  });

  test("a change made while the list waits to be read again stays in sight", async () => {
    const w = await openRows({ list: pins(3) });
    const [first, second] = [held<void>(), held<void>()];
    const { player } = w;
    let calls = 0;
    also({
      listen_save: (a) => (calls++ ? second.answer : first.answer).then(() => player.save(a)) as never,
    });
    w.guide("compare-graph:1")!.click();
    const read = count("listen_list");
    await changed(w, HD600);
    w.listen.compared.rename("c", "Third");
    await tick();
    first.give();
    await waitFor(() => expect([count("listen_list"), calls]).toEqual([read + 1, 2]));
    await tick();
    expect(names(w)).toEqual(["Crinacle's EQ", "oratory1990", "Third"]);
    second.give();
    await w.done();
    expect([names(w), kept(w)]).toEqual([names(w), ["Crinacle's EQ", "oratory1990", "Third"]]);
  });

  test("a change that can't be saved is said, and the list is as it is kept", async () => {
    const w = await openRows({ list: pins(2) });
    also({ listen_save: () => Promise.reject(cmdError("words", "Couldn't save: the disk is full")) as never });
    await w.click("compare-remove:1");
    await boxSays("Couldn't save: the disk is full");
    expect(names(w)).toEqual(["Crinacle's EQ", "oratory1990"]);
    expect(said()).toBe("");
  });
});

describe("the names", () => {
  const rename = async (w: Page, n: number, text: string, how: "Enter" | "blur" = "Enter") => {
    const name = w.guide<HTMLInputElement>(`compare-name:${n}`)!;
    name.focus();
    await fireEvent.input(name, { target: { value: text } });
    if (how === "Enter") await fireEvent.keyDown(name, { key: "Enter" });
    else name.blur();
    await w.done();
    return name;
  };

  test("listen: that Enter records the new name: the list of the card and its file have it, and the button of its version shows it", async () => {
    const w = await openRows({ list: pins(2) });
    const name = await rename(w, 2, "New name");
    expect([kept(w)[1], w.list()[1].name, w.texts()[3], document.activeElement]).toEqual([
      "New name",
      "New name",
      "4 New name",
      name,
    ]);
    expect(name.getAttribute("aria-label")).toBe("Name of New name");
  });

  test("listen: a space typed at the end or at the start of the name of an EQ to compare, then Enter: the name box shows the recorded name, which has no space at its two ends, with the caret at its end (the box kept the space, and the recorded name had none)", async () => {
    const w = await openRows({ list: pins(1) });
    for (const text of ["Warm ", " Warm"]) {
      const name = await rename(w, 1, text);
      expect([name.value, name.selectionStart, name.selectionEnd, kept(w)]).toEqual(["Warm", 4, 4, ["Warm"]]);
    }
  });

  test("listen: one more letter at the end of a name of 80 characters, then Enter or Tab: the name box shows the 80 recorded characters, as the button of its version (the box kept each letter: 81 characters, then 82, and the recorded name had 80)", async () => {
    const long = "x".repeat(80);
    const w = await openRows({ list: [pin("a", long)] });
    for (const how of ["Enter", "blur"] as const) {
      const name = await rename(w, 1, `${long}y`, how);
      expect([name.value, w.texts()[2]]).toEqual([long, `3 ${long}`]);
    }
    expect([...recorded("🎧".repeat(81))]).toHaveLength(80);
  });

  test("listen: Enter or Tab in the name box of an EQ to compare with no text in it: the EQ keeps its name, and the name box shows that name again (the box stayed empty)", async () => {
    const w = await openRows({ list: pins(1) });
    for (const how of ["Enter", "blur"] as const) {
      const name = await rename(w, 1, "  ", how);
      expect([name.value, kept(w)]).toEqual(["Crinacle's EQ", ["Crinacle's EQ"]]);
    }
    expect(count("listen_save")).toBe(0);
  });

  test("listen: a calculation that ends while the name box of an EQ to compare has no text (the person removed the name to type a new name): the box stays empty with the focus, and the letter typed then is the new name (the recorded name came into the box again, and the letter went to its end)", async () => {
    const w = await openRows({ list: pins(1) });
    const name = w.guide<HTMLInputElement>("compare-name:1")!;
    name.focus();
    await fireEvent.input(name, { target: { value: "" } });
    w.eq.showEq({ id: "another", filters: FILTERS.slice(1) });
    await w.done();
    expect([name.value, document.activeElement, w.guide("compare-name:1")]).toEqual(["", name, name]);
  });

  test("a new name is recorded as the main window hides, in the box as typed, also after a row above it went", async () => {
    const w = await openRows({ list: pins(3) });
    await w.click("compare-remove:1");
    const name = w.guide<HTMLInputElement>("compare-name:2")!;
    name.focus();
    await fireEvent.input(name, { target: { value: "Typed " } });
    await emit("window-hiding", null);
    await w.done();
    expect([name.value, document.activeElement, kept(w)]).toEqual(["Typed ", name, ["oratory1990", "Typed"]]);
  });

  test("a new name that can't be saved while a mouse button is still down: the box shows the name as it is kept", async () => {
    const w = await openRows({ list: pins(2) });
    also({ listen_save: () => Promise.reject(cmdError("words", "Couldn't save: the disk is full")) as never });
    await fireEvent.pointerDown(document.body);
    const name = await rename(w, 1, "New name", "blur");
    await boxSays("Couldn't save: the disk is full");
    await waitFor(() => expect(name.value).toBe("Crinacle's EQ"));
    await fireEvent.pointerUp(document.body);
    await w.done();
    expect([names(w), w.texts()[2]]).toEqual([["Crinacle's EQ", "oratory1990"], "3 Crinacle's EQ"]);
  });

  test("a new name is on the version's button only once the mouse button is up, also when its save is over before", async () => {
    const w = await openRows({ list: pins(2) });
    await fireEvent.pointerDown(document.body);
    await rename(w, 1, "New name", "blur");
    expect([kept(w)[0], w.texts()[2]]).toEqual(["New name", "3 Crinacle's EQ"]);
    await fireEvent.pointerUp(document.body);
    await waitFor(() => expect(w.texts()[2]).toBe("3 New name"));
  });

  test("a name recorded while another window reads the list again stays, with what is typed after it", async () => {
    const w = await openRows({ list: pins(1) });
    const name = await rename(w, 1, "First");
    await fireEvent.input(name, { target: { value: "First and" } });
    await changed(w, HD600);
    await w.done();
    expect([name.value, kept(w)]).toEqual(["First and", ["First"]]);
  });
});

describe("the focus", () => {
  test("listen: Space on ✕ of an EQ to compare removes it and gives the focus to ✕ of the row now in its place (the focus went to The selected EQ, where the next Space added an EQ); Space on that ✕ removes the last EQ and gives the focus to The selected EQ, the control below the empty list", async () => {
    const w = await openRows({ list: pins(2) });
    await w.click("compare-remove:1");
    expect([focused(), names(w)]).toEqual(["compare-remove:1", ["oratory1990"]]);
    await w.click("compare-remove:1");
    expect([focused(), names(w)]).toEqual(["compare-add-selected", []]);
  });

  test("listen: Space on ✕ of the last EQ of the list removes it and gives the focus to ✕ of the row above it (the focus went to The selected EQ)", async () => {
    const w = await openRows({ list: pins(2) });
    await w.click("compare-remove:2");
    expect(focused()).toBe("compare-remove:1");
  });

  test("listen: Space on Graph of an EQ to compare keeps the focus on that Graph, and the next Space sets Graph on again; the page does not move (the focus went to The selected EQ, and the next Space did not change Graph)", async () => {
    const w = await openRows({ list: pins(2) });
    for (const shown of [false, true]) {
      await w.click("compare-graph:1");
      expect([focused(), w.player.lists[HD600][0].shown]).toEqual(["compare-graph:1", shown]);
    }
  });
});
