// The words of the Guides' steps from help-data.json, filled in as Python wrote them.

import { expect, test } from "vitest";
import { DATA } from "../../src/lib/help";
import type { GuidePiece } from "../../src/lib/help/data";
import { fill } from "../../src/lib/guide/words";

test("numbers as Python's formats write them", () => {
  const written = (format: string, v: unknown) => fill({ pieces: [{ code: "v", format }] as GuidePiece[] }, { v });
  expect([written("g", 48000), written("g", 0.5), written("g", 3)]).toEqual(["48000", "0.5", "3"]);
  expect([written(".2f", 2.226), written("+.1f", 1.25), written("+.1f", -6), written(",", 48000)]).toEqual(["2.23", "+1.3", "-6.0", "48,000"]);
  expect(written("g", "as it is")).toBe("as it is");
  expect(() => written("x", 1)).toThrow("a number format it doesn't know");
});

test("a choice, and a value that is missing", () => {
  const words = { pieces: ["Click ", { if: "found", then: ["Use"], else: ["Find…"] }] as GuidePiece[] };
  expect([fill(words, { found: true }), fill(words, { found: false }), fill("Plain")]).toEqual(["Click Use", "Click Find…", "Plain"]);
  expect(() => fill(words)).toThrow("The Guide's words need a value for: found");
});

test("every step's words of both Guides can be filled in", () => {
  // (each value that the data names, whatever it is)
  const values = new Proxy({}, { has: () => true, get: () => 0 }) as Record<string, unknown>;
  const all = [...DATA.guide.eq, ...DATA.guide.tracer].flatMap((s) => [s.text, ...s.says]);
  expect(all.length).toBeGreaterThan(60);
  for (const words of all) expect(fill(words, values).trim()).not.toBe("");
});
