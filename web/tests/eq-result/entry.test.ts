// The key of an EQ in History is the one that 1.7.17 and Rust make for the same filters (rust\store's recorded ones).

import { expect, test } from "vitest";
import recordedText from "../../../rust/store/tests/fixtures/store.json?raw";
import type { EqFilter } from "../../src/lib/api/types/EqFilter.gen";
import { fingerprint } from "../../src/screens/eq/result/entry";

type Case = [filters: string, answer: { ok: { text: string } }];
const cases = (JSON.parse(recordedText) as { history: { fingerprints: Case[] } }).history.fingerprints;
/** The page's filters: a type of letters and three numbers. */
const isPage = (f: Partial<EqFilter>) =>
  /^\w+$/.test(String(f.type)) && [f.freq, f.gain, f.q].every(Number.isFinite) && typeof f.enabled !== "number";

test("History's keys: the fingerprint of the page's filters is the one 1.7.17 made", async () => {
  const mine = cases.filter(([text]) => {
    const filters = JSON.parse(text) as Partial<EqFilter>[];
    return filters.every((f) => typeof f.type === "string" && isPage(f)) && !text.includes("-0.0");
  });
  expect(mine.length).toBeGreaterThan(6);
  for (const [text, answer] of mine) {
    expect([text, await fingerprint(JSON.parse(text) as EqFilter[])]).toEqual([text, JSON.parse(answer.ok.text)]);
  }
});
