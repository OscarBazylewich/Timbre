// Listen's blind test: ported from tests\listen\test_blind_test.py and test_listen_keeps_the_focus.py (names kept).

import { tick } from "svelte";
import { beforeEach, expect, test } from "vitest";
import { entryOfElement } from "../../src/lib/help";
import { bubbleWords, closeBubble } from "../../src/lib/ui/bubbles.svelte";
import { key } from "../eq/fixture";
import { also } from "../kit";
import { stubLayout } from "../ui/stub-layout";
import { FILTERS, focused, openListen, pin, pins, type Page } from "./fixture";

beforeEach(() => closeBubble("say"));

const OWN = ["1 EQ off", "2 Selected EQ (#1)", "3 Crinacle's EQ", "4 oratory1990"];
const LETTERS = ["1 A", "2 B", "3 C", "4 D"];
const four = () => openListen(also, { list: pins(2) });
const names = (w: Page) => Object.fromEntries(w.listen.versions.all.map((v) => [v.key, v.label]));
const order = (w: Page) => w.listen.versions.order;
const press1to9 = async (w: Page, n: number) => {
  key(String(n));
  await w.done();
};
/** This one sounds best, with this version heard. */
const pick = async (w: Page, version: string) => {
  await press1to9(w, order(w)!.indexOf(version) + 1);
  await w.click("listen-blind-best");
};

test("blind test: Blind test shows the versions as A, B, C… with no names, in a random sequence of all of them, the first one (A) playing", async () => {
  const w = await four();
  expect([w.texts(), w.blind()]).toEqual([OWN, ["Blind test"]]);
  await w.click("listen-blind");
  expect(w.texts()).toEqual(LETTERS);
  expect([...order(w)!].sort()).toEqual(["a", "b", "off", "sel"]);
  expect(w.active()).toBe(order(w)![0]);
  // (no name, colour or level tells which is which)
  for (const n of [1, 2, 3, 4]) {
    expect(w.version(n).classList.contains("seg")).toBe(false);
    expect(w.version(n).getAttribute("aria-description")).toBe(`Key ${n}`);
  }
});

test("blind test: while the names are hidden, This one sounds best and End test show; Blind test and Try again do not, nor the line of the pick", async () => {
  const w = await four();
  await w.click("listen-blind");
  expect([w.blind(), w.picked()]).toEqual([["This one sounds best", "End test"], null]);
});

test("blind test: the keys 1-9 choose by letter (2 is B, 4 is D, 1 is A), not by the versions' own sequence", async () => {
  const w = await four();
  await w.click("listen-blind");
  for (const n of [2, 4, 1]) {
    await press1to9(w, n);
    expect(w.active()).toBe(order(w)![n - 1]);
  }
});

test("blind test: each Blind test mixes the versions again (20 starts: more than one sequence, each one of all the versions)", async () => {
  const w = await four();
  const { versions } = w.listen;
  const seen = Array.from({ length: 20 }, () => {
    versions.beginBlind();
    return versions.order!.join(" ");
  });
  expect(new Set(seen).size).toBeGreaterThan(1);
  expect(new Set(seen.map((s) => s.split(" ").sort().join(" ")))).toEqual(new Set(["a b off sel"]));
});

test("blind test: This one sounds best shows each version's name after its letter (“A = name”), in the same sequence", async () => {
  const w = await four();
  await w.click("listen-blind");
  const mixed = order(w)!;
  await w.click("listen-blind-best");
  expect(w.texts()).toEqual(mixed.map((k, i) => `${i + 1} ${"ABCD"[i]} = ${names(w)[k]}`));
});

test("blind test: the line under the buttons says which version was the pick: “You picked B = name”, with no count in the first round", async () => {
  const w = await four();
  await w.click("listen-blind");
  const second = order(w)![1];
  await pick(w, second);
  expect(w.picked()).toBe(`You picked B = ${names(w)[second]}`);
});

test("blind test: after the pick, Try again and End test show; Blind test and This one sounds best do not", async () => {
  const w = await four();
  await w.click("listen-blind");
  await w.click("listen-blind-best");
  expect(w.blind()).toEqual(["Try again", "End test"]);
});

test("blind test: a second This one sounds best in the same round counts nothing", async () => {
  const w = await four();
  await w.click("listen-blind");
  await w.click("listen-blind-best");
  const said = w.picked();
  w.listen.versions.pick();
  await tick();
  expect([w.picked(), w.listen.versions.kept().rounds]).toEqual([said, 1]);
});

test("blind test: Try again hides the names again (A, B, C…), mixed again with A playing; This one sounds best and End test show", async () => {
  const w = await four();
  await w.click("listen-blind");
  await w.click("listen-blind-best");
  await w.click("listen-blind-again");
  expect([w.texts(), w.blind(), w.picked()]).toEqual([LETTERS, ["This one sounds best", "End test"], null]);
  expect(w.active()).toBe(order(w)![0]);
  expect([...order(w)!].sort()).toEqual(["a", "b", "off", "sel"]);
});

test("blind test: from the second round the line also counts how often each version was the pick, the most picked first (2 of 2, then 2 of 3 and 1 of 3)", async () => {
  const w = await four();
  await w.click("listen-blind");
  await pick(w, "a");
  await w.click("listen-blind-again");
  await pick(w, "a");
  const letter = () => "ABCD"[order(w)!.indexOf(w.active()!)];
  expect(w.picked()).toBe(`You picked ${letter()} = Crinacle's EQ · Crinacle's EQ: 2 of 2 rounds`);
  await w.click("listen-blind-again");
  await pick(w, "off");
  expect(w.picked()).toBe(`You picked ${letter()} = EQ off · Crinacle's EQ: 2 of 3 rounds · EQ off: 1 of 3 rounds`);
});

test("blind test: a new Blind test starts its counts again", async () => {
  const w = await four();
  await w.click("listen-blind");
  await w.click("listen-blind-best");
  await w.click("listen-blind-stop");
  await w.click("listen-blind");
  expect(w.listen.versions.kept()).toMatchObject({ rounds: 0, picks: [] });
  expect(w.picked()).toBeNull();
});

for (const picked of [false, true]) {
  test(`blind test: End test (${picked ? "after" : "before"} a pick) shows the versions with their names in their own sequence, hides the line of the pick, and only Blind test shows`, async () => {
    const w = await four();
    await w.click("listen-blind");
    if (picked) await w.click("listen-blind-best");
    await w.click("listen-blind-stop");
    expect([w.texts(), w.picked(), w.blind()]).toEqual([OWN, null, ["Blind test"]]);
  });
}

test("blind test: after End test, the keys 1-9 choose the versions in their own sequence again", async () => {
  const w = await four();
  await w.click("listen-blind");
  await w.click("listen-blind-stop");
  await press1to9(w, 2);
  expect(w.active()).toBe("sel");
});

test("blind test: with one version, Blind test starts nothing and says in a bubble at the button that it needs two versions", async () => {
  const w = await openListen(also, { filters: null });
  stubLayout();
  await w.click("listen-blind");
  expect([w.texts(), w.blind()]).toEqual([["1 EQ off"], ["Blind test"]]);
  expect(bubbleWords("tell")).toBe(
    "Blind test requires two different versions. Calculate an EQ, create a manual EQ, or add an EQ to compare.",
  );
});

test("blind test: an EQ to compare removed during a test: the test goes on with a sequence of the versions that are left (A, B, C, names hidden), and one of them plays", async () => {
  const w = await four();
  await w.click("listen-blind");
  await press1to9(w, order(w)!.indexOf("a") + 1);
  await w.listen.compared.remove("a");
  await w.done();
  expect([w.texts(), w.blind()]).toEqual([LETTERS.slice(0, 3), ["This one sounds best", "End test"]]);
  expect([...order(w)!].sort()).toEqual(["b", "off", "sel"]);
  expect(order(w)).toContain(w.active());
});

test("blind test: an EQ to compare added during a test: the sequence has it too (A to D, names hidden)", async () => {
  const w = await openListen(also, { list: pins(1) });
  await w.click("listen-blind");
  await w.listen.compared.add("New", [{ freq: 50, gain: 1, q: 1 }]);
  await w.done();
  expect(w.texts()).toEqual(LETTERS);
  expect(order(w)).toHaveLength(4);
});

test("a test ends when only one version is left, and another EQ shown keeps it going", async () => {
  const w = await openListen(also);
  await w.click("listen-blind");
  const mixed = order(w);
  w.eq.showEq({ id: "another", filters: FILTERS.slice(1) });
  await w.done();
  expect(order(w)).toEqual(mixed);
  w.eq.showEq(null);
  await w.done();
  expect([order(w), w.texts(), w.blind()]).toEqual([null, ["1 EQ off"], ["Blind test"]]);
});

test("blind test: an EQ just kept to compare plays as the Selected EQ does, so the test leaves it out (Try again too) while Listen's versions keep it; after an edit, a new test has it", async () => {
  const w = await openListen(also, { list: [pin("copy", "#1: Best fit, 3 filters", { filters: FILTERS })] });
  expect(w.texts()).toHaveLength(3);
  await w.click("listen-blind");
  expect([w.texts(), [...order(w)!].sort()]).toEqual([["1 A", "2 B"], ["off", "sel"]]);
  await w.click("listen-blind-best");
  await w.click("listen-blind-again");
  expect([...order(w)!].sort()).toEqual(["off", "sel"]);
  await w.click("listen-blind-stop");
  expect(w.texts()).toHaveLength(3);
  w.eq.showEq({ id: "run:1:0", filters: FILTERS.map((f, i) => (i ? f : { ...f, gain: f.gain + 1 })) });
  await w.done();
  await w.click("listen-blind");
  expect([...order(w)!].sort()).toEqual(["copy", "off", "sel"]);
});

test("blind test: the Selected EQ kept to compare during a test doesn't mix it again; another EQ added does, still without the copy, and a version of the new sequence plays", async () => {
  const w = await openListen(also);
  await w.click("listen-blind");
  const mixed = order(w);
  await w.listen.compared.add("Copy", FILTERS);
  await w.done();
  expect([order(w), w.listen.versions.all.length]).toEqual([mixed, 3]);
  w.listen.versions.choose(w.list()[0].key);
  await w.listen.compared.add("New", [{ freq: 50, gain: 1, q: 1 }]);
  await w.done();
  expect([...order(w)!].sort()).toEqual([w.list()[1].key, "off", "sel"].sort());
  expect(w.active()).toBe(order(w)![0]);
  await w.click("listen-blind-best");
  expect(w.picked()).toMatch(/^You picked A = /);
});

test("blind test: a Selected EQ with no filter on is EQ off: alone it starts no test, and with an EQ to compare the test leaves it out", async () => {
  const w = await openListen(also, { filters: FILTERS.map((f) => ({ ...f, enabled: false })) });
  stubLayout();
  await w.click("listen-blind");
  expect([order(w), bubbleWords("tell")]).toEqual([null, expect.stringMatching(/^Blind test requires two different versions\./)]);
  await w.listen.compared.add("New", [{ freq: 50, gain: 1, q: 1 }]);
  await w.done();
  await w.click("listen-blind");
  expect([...order(w)!].sort()).toEqual([w.list()[0].key, "off"].sort());
});

test("blind test: with every filter turned off during a test, Try again ends it, as one version is left to test, and says at Blind test that it needs two, as Blind test does", async () => {
  const w = await openListen(also);
  stubLayout();
  await w.click("listen-blind");
  w.eq.showEq({ id: "same", filters: FILTERS.map((f) => ({ ...f, enabled: false })) });
  await w.done();
  await w.click("listen-blind-best");
  await w.click("listen-blind-again");
  await w.done();
  const ended = [order(w), w.blind(), w.picked(), focused(), bubbleWords("tell")];
  closeBubble("tell");
  await w.click("listen-blind");
  expect(ended).toEqual([null, ["Blind test"], null, "listen-blind", bubbleWords("tell")]);
  expect(bubbleWords("tell")).toMatch(/^Blind test requires two different versions\./);
});

test("blind test: a version removed during a test: the line of the last pick goes, and the next line counts only versions that are there (no key shown)", async () => {
  const w = await four();
  await w.click("listen-blind");
  await pick(w, "a");
  await w.listen.compared.remove("a");
  await w.done();
  expect(w.picked()).toBeNull();
  await pick(w, "b");
  expect(w.picked()).toMatch(/^You picked [A-C] = oratory1990 · oratory1990: 1 of 2 rounds$/);
});

for (const defaults of [true, false]) {
  test(`blind test: Blind test hidden in Settings › Features (hidden features ${defaults ? "" : "not "}at their defaults) ends a test that runs: the names back in their own sequence, its buttons and its line hidden`, async () => {
    const w = await four();
    await w.click("listen-blind");
    await w.click("listen-blind-best");
    const { features } = w.shell.app;
    const shown = features.shown.filter((f) => f !== "hide_names");
    w.shell.app = { ...w.shell.app, features: { ...features, defaults, shown } };
    await w.done();
    expect([w.texts(), w.blind(), w.picked(), order(w)]).toEqual([OWN, [], null, null]);
  });
}

test("blind test: shown again, only Blind test shows, and no test runs", async () => {
  const w = await openListen(also, { list: pins(2), hidden: ["hide_names"] });
  expect(w.blind()).toEqual([]);
  const { features } = w.shell.app;
  w.shell.app = { ...w.shell.app, features: { ...features, shown: [...features.shown, "hide_names"] } };
  await w.done();
  expect([w.blind(), order(w)]).toEqual([["Blind test"], null]);
});

test("listen: Blind test, used with a click or with Space, gives the focus to This one sounds best; that one gives it to Try again, and End test gives it back to Blind test; each button that goes out of view gives the focus to the one in its place, in the same row, and the page does not move", async () => {
  const w = await four();
  await w.click("listen-blind");
  expect(focused()).toBe("listen-blind-best");
  await w.click("listen-blind-best");
  expect(focused()).toBe("listen-blind-again");
  await w.click("listen-blind-stop");
  expect(focused()).toBe("listen-blind");
});

test("a version's button keeps the focus as Try again mixes them, and one that goes gives it to the version heard", async () => {
  const w = await openListen(also, { list: [...pins(2), pin("z", "Last")] });
  w.version(5).focus();
  w.listen.versions.beginBlind();
  await w.done();
  expect(focused()).toBe("listen-version:z");
  await w.listen.compared.remove("z");
  await w.done();
  expect(focused()).toBe(`listen-version:${w.active()}`);
});

test("listen: Blind test names the versions A, B, C … (A playing) until This one sounds best; End test gives their names back", async () => {
  const w = await openListen(also, { list: pins(1) });
  await w.click("listen-blind");
  expect([w.texts(), w.active()]).toEqual([["1 A", "2 B", "3 C"], order(w)![0]]);
  await w.click("listen-blind-best");
  expect(w.texts().every((t) => t.includes(" = "))).toBe(true);
  await w.click("listen-blind-stop");
  expect(w.texts()).toEqual(OWN.slice(0, 3));
});

test("help: Sound, Volume, Tone from … to and Your EQs to compare of Listen show no tooltip, and keep their name for a screen reader and their entry in Help", async () => {
  const w = await openListen(also, { choices: { src: "tone" } });
  w.eq.pane = "result";
  await tick();
  const compare = w.c.querySelector("[aria-label='Your EQs to compare']")!;
  // (the two boxes have a name each now: both were “Tone: from … to”)
  const parts = [w.guide("listen-sound")!, w.guide("listen-volume")!, w.guide("listen-tone-from")!, w.guide("listen-tone-to")!, compare];
  expect(parts.map((el) => [el.getAttribute("aria-label"), el.getAttribute("aria-description")])).toEqual(
    ["Sound", "Volume", "Tone from", "Tone to", "Your EQs to compare"].map((name) => [name, null]),
  );
  expect(parts.map(entryOfElement)).not.toContain(null);
});

test("help: Same level and Blind test keep the tooltip of their own, which a screen reader reads (no line of Help)", async () => {
  const w = await four();
  const told = (guide: string) => w.guide(guide)!.closest("[aria-description]")?.getAttribute("aria-description");
  expect([told("listen-same-level"), told("listen-blind")]).toEqual([
    "Matches loudness across versions",
    "Shuffles and hides names as A, B, C…",
  ]);
});

test("help: the 4 buttons of the blind test open the entry Blind test, and a screen reader names each by its words, not “Blind test” for each", async () => {
  const w = await four();
  const seen = () =>
    [...w.bar().querySelectorAll<HTMLElement>(".blind button")].map((b) => [
      b.getAttribute("aria-label") ?? b.textContent!.trim(),
      entryOfElement(b),
    ]);
  const entry = seen()[0][1];
  expect(entry).toBeTruthy();
  expect(seen()).toEqual([["Blind test", entry]]);
  await w.click("listen-blind");
  expect(seen()).toEqual([["This one sounds best", entry], ["End test", entry]]);
  await w.click("listen-blind-best");
  expect(seen()).toEqual([["Try again", entry], ["End test", entry]]);
});
