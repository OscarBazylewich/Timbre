// The words of Make an EQ's Guide: 1.7.17's (help-data.json), but for the steps whose words this app has shorter or
// with a control's new place; and the steps that go with a feature. Ported from tests\eq_screen\test_guide_words.py
// and test_features_page.py (names kept).

import { afterEach, beforeEach, expect, test } from "vitest";
import { DATA } from "../../src/lib/help";
import { eqSteps } from "../../src/lib/guide/steps/eq/steps";
import { demoOf, EXAMPLE, linesOf, plain, resultText, rigText, stepOf, wordsOf } from "../../src/lib/guide/steps/eq/words";
import type { MakeEq } from "../../src/screens/eq/layout/eq.svelte";
import { FEATURES } from "../eq/fixture";

beforeEach(() => {
  document.body.innerHTML = "<nav data-guide='screens'></nav>";
});
afterEach(() => {
  document.body.innerHTML = "";
});

const steps = (shown: readonly string[] = FEATURES) =>
  eqSteps({ shows: (f: string) => shown.includes(f), curves: null, guided: null, setting: () => 0.25 } as unknown as MakeEq);
const titles = DATA.guide.eq.map((s) => s.title);
const RIGS = [rigText(null), rigText({ target: "711-type coupler", measured: "B&K 5128" })];
/** The words of each step, with those that are made on the page. */
const texts = titles.map((t) => wordsOf(t).text || (t === "Your result" ? resultText(0.25) : RIGS[0]));

test("the steps are 1.7.17's in its order, each with its chapter", () => {
  expect(steps().map((s) => [s.chapter, s.title])).toEqual(DATA.guide.eq.map((s) => [s.chapter, s.title]));
  expect(texts.every((t) => t.length > 60)).toBe(true);
});

test("1.7.17's words stay but for the steps that name a control's new place or were too long", () => {
  const changed = titles.filter((t, i) => {
    const { text } = stepOf(t);
    return typeof text !== "string" || plain(text) !== texts[i];
  });
  expect(changed).toEqual([
    "How to make an EQ",
    "Select a target",
    "Adjust the target (optional)",
    "Select your IEM or headphone",
    "Many results?",
    "Measured on a different rig?",
    "Automatic or manual",
    "Default values",
    "Or make it manually",
    "Graph views",
    "Your result",
    "Edit the filters",
    "Edit on the EQ graph",
    "Save it, or use it on a device",
    "Your devices",
    "Settings",
  ]);
});

test("no control's name has … after it, no line is empty, and each sentence has at most 25 words", () => {
  const demos = DATA.guide.eq.flatMap((s) => Object.keys(s.demo_words).flatMap((d) => linesOf(s.title, d)));
  const says = titles.flatMap((t) => wordsOf(t).says);
  const all = [...texts, ...RIGS, EXAMPLE, ...says, ...demos];
  expect(all.length).toBeGreaterThan(100);
  // (the names of versions, "A, B, C…", and rigs, "711 coupler…)", go on)
  expect(all.filter((words) => /[a-z]…(?!\))/.test(words))).toEqual([]);
  expect(texts.concat(RIGS).filter((t) => !t.trim())).toEqual([]);
  const long = [...texts, ...RIGS].flatMap((t) => t.split(/(?<=[.:;])\s+/)).filter((s) => s.split(/\s+/).length > 25);
  expect(long).toEqual([]);
});

test("a step's or a demo's name that isn't 1.7.17's is a fault, not an empty card", () => {
  expect(() => stepOf("No such step")).toThrow("No such step");
  expect(() => demoOf("Listen", "no_demo")).toThrow("no_demo");
});

test("guide: On, under its slider, disables a filter; Open the Saved EQs folder opens the folder, not Copy", () => {
  const sentences = texts.join(" ").split(/(?<=[.)])\s+/);
  const copies = sentences
    .filter((s) => /\bCopy\b[^.]*\bclipboard\b/.test(s))
    .map((s) => s.slice(s.search(/\bCopy\b/)).split(/,? and Open the Saved EQs folder/)[0]);
  expect(sentences.some((s) => s.includes("On, under its slider,") && s.includes("disables a filter"))).toBe(true);
  expect(copies.length).toBeGreaterThan(0);
  expect(copies.filter((p) => !p.includes("clipboard") || p.includes("folder"))).toEqual([]);
  expect(sentences.some((s) => /Open the Saved EQs folder opens\b/.test(s))).toBe(true);
});

const OF = DATA.guide.step_features as Record<string, string[]>;

test("guide: each title of STEP_FEATURES is a step, and each of its features is one", () => {
  expect(Object.keys(OF).filter((t) => !titles.includes(t))).toEqual([]);
  expect(Object.values(OF).flat().filter((f) => !FEATURES.includes(f))).toEqual([]);
});

test("guide: on Simple the steps of hidden features are left out, the others stay in their sequence", () => {
  // (Graph views too: its lists are a feature here, hidden on Simple)
  const gone = [...Object.keys(OF), "Graph views"];
  expect(steps([]).map((s) => s.title)).toEqual(titles.filter((t) => !gone.includes(t)));
  expect([steps().length, steps([]).length]).toEqual([28, 16]);
});

/** A step's words as its card shows them. */
const textOf = (title: string, shown?: readonly string[]) => {
  const { text } = steps(shown).find((s) => s.title === title)!;
  return typeof text === "function" ? text() : text;
};

test("on Simple no step names Sources, Keep to compare or History, which Simple hides; on Custom each goes with its own feature", () => {
  const named = steps([]).filter((s) => /\bSources\b|Keep to compare|\bHistory\b/.test(textOf(s.title, [])));
  expect(named.map((s) => s.title)).toEqual([]);
  expect(textOf("Many results?", ["sources"])).toMatch(/ Sources sets where Find looks: [^.]*\.$/);
  const compare = [[], ["compare"], ["history"], ["compare", "history"]].map((shown) => textOf("Your EQs to compare", shown).split(". ")[0]);
  expect(compare).toEqual([
    "Add EQs to compare from Your result, an EQ file or pasted filters",
    "Add EQs to compare from Your result (Keep to compare), an EQ file or pasted filters",
    "Add EQs to compare from Your result, an EQ file or pasted filters",
    "Add EQs to compare from Your result (Keep to compare), History, an EQ file or pasted filters",
  ]);
});

test("the Guide's step “Your devices” and Help's steps both say to add AutoEQ Studio to APO the first time", () => {
  const first = /The first time, (also )?click Add AutoEQ Studio to APO/;
  expect([textOf("Your devices"), DATA.steps.at(-1)].map((words) => first.test(words ?? ""))).toEqual([true, true]);
});

test("the step “Select a target” says to use one made for your type, and names Trace only for a blocked download", () => {
  const words = textOf("Select a target");
  expect([words.includes("made for your type: IEM or headphone"), words.includes("If a download is blocked, Trace")]).toEqual([true, true]);
});

test("on Custom each step goes with its own features alone", () => {
  for (const [title, features] of Object.entries({ ...OF, "Graph views": ["graph_views"] })) {
    const without = steps(FEATURES.filter((f) => !features.includes(f))).map((s) => s.title);
    expect(without, title).not.toContain(title);
    expect(steps(features).map((s) => s.title), title).toContain(title);
  }
});

test("the two steps about the top bar go when the page has none", () => {
  document.body.innerHTML = "";
  const now = steps().map((s) => s.title);
  expect(titles.filter((t) => !now.includes(t))).toEqual(["Your devices", "Help, and the end of the Guide"]);
});
