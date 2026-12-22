// The words of the tracer's Guide: 1.7.17's (help-data.json), but for the steps whose words this app has shorter.

import { expect, test } from "vitest";
import { DATA } from "../../src/lib/help";
import { fill } from "../../src/lib/guide";
import { traceSteps } from "../../src/lib/guide/steps/tracer/steps";
import { SAMPLE_CLOSES, SHOWS_SAYS, TOOL_SAYS } from "../../src/lib/guide/steps/tracer/words";
import type { Tracer } from "../../src/screens/tracer/tracer.svelte";
import { STATES } from "../tracer/stand";

const steps = (sample = false) => traceSteps({ state: STATES.traced } as Tracer, sample);
const says = () =>
  steps().flatMap((s) => (Array.isArray(s.demo) ? s.demo.flatMap((a) => ("say" in a && typeof a.say === "string" ? [a.say] : [])) : []));

test("tracer's Guide: the first step keeps all its facts (open, examine the axes that the app found, trace, Trace automatically, save as a measurement or a target)", () => {
  const { text } = steps()[0];
  for (const fact of ["open an image", "check the axes that the app found", "trace the curve", "Trace automatically", "as a measurement or a target"]) {
    expect(text).toContain(fact);
  }
});

test("the steps are 1.7.17's in its order, with its words but for the five that are shorter here", () => {
  const now = steps();
  const before = DATA.guide.tracer;
  expect(now.map((s) => [s.chapter, s.title])).toEqual(before.map((s) => [s.chapter, s.title]));
  const words = before.map((s) => fill(s.text, { 'getattr(tw, "sample_open", False)': false }));
  const others = now.filter((s, i) => s.text !== words[i]).map((s) => s.title);
  expect(others).toEqual(["How to trace a graph", "The image", "Default values", "Line settings", "Save"]);
  for (const s of now) expect(s.text.length, s.title).toBeLessThanOrEqual(Math.max(...words.map((w) => w.length)));
});

test("only on the sample graph does the first step say that it closes with the Guide", () => {
  expect(steps(true)[0].text).toBe(steps()[0].text + SAMPLE_CLOSES);
  expect(steps(true).slice(1).map((s) => s.text)).toEqual(steps().slice(1).map((s) => s.text));
});

test("no control's name has … after it, and no line of a demo is empty", () => {
  const all = [...steps(true).map((s) => s.text), ...says(), ...SHOWS_SAYS, ...TOOL_SAYS];
  expect(all.length).toBeGreaterThan(30);
  // (the names of curves, "L, R…", go on; a control's name ends in a small letter)
  expect(all.filter((words) => /[a-z]…/.test(words) || !words.trim())).toEqual([]);
});
