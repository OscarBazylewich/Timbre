// Your result's words, worked out alone: how a result sounds, its line, its lists, its file name, the message after
// Save filters, and the numbers' digits.

import { expect, test } from "vitest";
import type { LayoutRow } from "../../src/lib/api/types/LayoutRow.gen";
import { modeName, type Run } from "../../src/screens/eq/method/runs.svelte";
import * as w from "../../src/screens/eq/result/words";
import { META } from "../eq-method/studio";

const LAYOUTS = META.layouts as unknown as LayoutRow[];
const run = (more: Record<string, unknown>) => ({ mode: "best_fit", n: 1, results: [], ...more }) as unknown as Run;
const result = (more: Record<string, unknown>) => ({ id: 1, filters: [], ...more }) as unknown as w.Look["result"];
const line = (r: Record<string, unknown>, more: Record<string, unknown> = {}) => w.runLine(run(more), result(r), LAYOUTS);

const A = result({ id: 1, ear: 0.18, ear_at: 2500 });
const B = result({ id: 2, ear: 0.47, ear_at: 6200 });
const FAR = result({ id: 1, ear: 0.52, ear_at: 2500 });
const note = (more: Record<string, unknown>, r: w.Look["result"]) => w.pickNote(run({ pick: 1, ear_db: 0.25, ...more }), r).words;

test("result: says it sounds the same as the target, or how far off the closest is and where (none for an old run); the closest one itself isn't said to have fewer filters (review 2)", () => {
  expect(note({ pick_case: "target", results: [A] }, A)).toBe(
    "Audibly matches target: within 0.18 dB (limit: 0.25 dB), using the fewest filters needed",
  );
  expect(note({ best: 1, pick_case: "best", results: [FAR, B] }, FAR)).toBe(
    "Couldn't match target: closest is 0.47 dB off near 6.2 kHz (fewer filters)",
  );
  expect(note({ pick_case: "target", results: [A, B] }, B)).toBe("Within 0.47 dB of target · Peak deviation near 6.2 kHz");
  expect(note({ results: [A] }, A)).toBe("");
  expect(note({ pick_case: "best", results: [FAR] }, FAR)).toBe("Couldn't match target: closest is 0.52 dB off near 2.5 kHz");
});

test("result: a result within the limit that the app did not select shows only how near it is", () => {
  expect(note({ pick_case: "target", results: [B, A] }, result({ id: 3, ear: 0.2, ear_at: 900 }))).toBe("Within 0.20 dB of target");
});

test("band counts: the note of the pick says “bands” for a graphic EQ's result", () => {
  const [a, b, far] = [A, B, FAR].map((r) => ({ ...r, engine: "graphic" }));
  expect(note({ pick_case: "target", results: [a] }, a)).toMatch(/using the fewest bands needed$/);
  expect(note({ pick_case: "best", results: [far, b] }, far)).toMatch(/\(fewer bands\)$/);
});

test("band counts: the line of the result names the band count of the pick, and the range and step of the sliders as Settings to try does", () => {
  const r = { engine: "graphic", layout: "app:fxsound", n_filters: 9, gain_min: -12, gain_max: 12, step: 1 };
  expect(line(r)).toBe("FxSound: 9 bands, -12 to 12 dB (1 dB steps)");
});

test("band counts: the line of a graphic EQ's result keeps a half dB, and a result with no range (an old History entry) still has its line", () => {
  const r = { engine: "graphic", layout: "graphic_10", n_filters: 10 };
  expect(line({ ...r, gain_min: -6.5, gain_max: 6.5, step: 0.5 })).toBe("10-band graphic EQ: 10 bands, -6.5 to 6.5 dB (0.5 dB steps)");
  expect(line(r)).toMatch(/^10-band graphic EQ: 10 bands/);
});

test("Make an EQ: a Best fit result's line names its filters, Q and gain, and your filters first", () => {
  const r = { layout: "any", n_filters: 6, q_max: 5, gain_max: 10, rows: 1 };
  expect(line(r)).toBe("6 filters, Q ≤ 5, gain ≤ +10 dB");
  expect(line({ ...r, yours: 2, keep: true })).toBe("your 2 + 4 added · 6 filters, Q ≤ 5, gain ≤ +10 dB");
  expect(line({ ...r, yours: 2 })).toBe("your 2 (adjusted) + 4 added · 6 filters, Q ≤ 5, gain ≤ +10 dB");
  expect(line({ ...r, rows: 0, yours: 6, keep: true })).toMatch(/^only your 6 · /);
  expect(line({ ...r, rows: 0, yours: 6 })).toMatch(/^your 6 \(adjusted\) · /);
});

test("an EQ kept from the website's two ways still has its name and its line", () => {
  const r = { n_filters: 2, rows: 2, freq_low: 20, freq_high: 10000, gain_min: -12, gain_max: 6, q_min: 0.2, q_max: 6 };
  expect(line(r, { mode: "site_sweep" })).toBe("2 rows · 20–10000 Hz · -12 to 6 dB · Q 0.2–6");
  expect(line({ ...r, rows: 1 }, { mode: "site_single" })).toMatch(/^1 row · /);
  expect(["site_single", "site_sweep", "best_fit", "manual", "autoeq"].map(modeName)).toEqual([
    "Website AutoEQ",
    "Website best settings",
    "Best fit",
    "Manual",
    "AutoEq",
  ]);
});

test("ui: the result's own name is <IEM> to <target> - <n> filters; a graphic EQ's says bands (no method, no “5f”)", () => {
  const look = { run: run({ device: "A", target_name: "B" }), result: A, edited: false, layouts: LAYOUTS };
  expect(w.autoName(look, 1)).toBe("A to B - 1 filter");
  expect(w.autoName({ ...look, result: { ...A, engine: "graphic" } }, 10)).toBe("A to B - 10 bands");
  expect(w.autoName({ ...look, edited: true }, 6)).toBe("A to B - 6 filters, edited");
});

test("ui: the message line after Save filters gives a note with no period one when a sentence follows it (never two periods), and leaves the last note as it is", () => {
  const skipped = "Skipped convolution file: couldn't generate one from these filters";
  const many = "Note: this EQ has 25 filters (some apps limit imports to 20).";
  expect(w.savedLine([])).toBe("Saved to Saved EQs");
  expect(w.savedLine([many, skipped])).toBe(`Saved to Saved EQs. ${many} ${skipped}`);
  expect(w.savedLine([skipped, many])).toBe(`Saved to Saved EQs. ${skipped}. ${many}`);
});

test("a profile's name has 80 letters at most: a longer automatic one is cut before its end, one typed with no “ - ” or a long part after it at its end", () => {
  const long = "x".repeat(90);
  expect(w.profileName("A to B - 5 filters")).toBe("A to B - 5 filters");
  expect(w.profileName(`${"x".repeat(68)} - 5 filters`)).toBe(`${"x".repeat(68)} - 5 filters`);
  expect(w.profileName(`${long} - 5 filters`)).toBe(`${"x".repeat(67)}… - 5 filters`);
  expect(w.profileName(long)).toBe("x".repeat(80));
  expect(w.profileName(`A - ${long}`)).toBe(`A - ${"x".repeat(76)}`);
  expect([...w.profileName(`${"🎧".repeat(90)} - 5 filters`)].length).toBe(80);
});

test("a number that is exactly in the middle of two goes to the even digit, as in the files and in 1.7.17", () => {
  expect([0.125, 0.375, -0.125, 2.5, 0.126, 2.675].map((v) => w.fixed(v, 2))).toEqual(["0.12", "0.38", "-0.12", "2.50", "0.13", "2.67"]);
  expect([0.25, 0.75, -6.25, 5.85].map((v) => w.fixed(v, 1))).toEqual(["0.2", "0.8", "-6.2", "5.8"]);
});

test("a pre-amp's words are what is saved: rounded down to 0.1 dB, never “-0.0”", () => {
  expect([-6.63, -6.6, -0.04, 0, -0, 1.29, -5.300000000000001].map(w.preampText)).toEqual(["-6.7", "-6.6", "-0.1", "0.0", "0.0", "1.2", "-5.3"]);
});
