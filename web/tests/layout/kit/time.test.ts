// The time factor in Edge (tests\kit\time.ts): the layout tests' timed checks, as the focus ring's 1 ms, take the
// run's AUTOEQSTUDIO_TIME_FACTOR as the page tests do, though the page in Edge can't read the process's variables.

import { waitFor } from "@testing-library/svelte";
import { expect, test } from "vitest";
import { commands } from "vitest/browser";
import { timeFactor, timeLimit } from "../../kit/time";

test("time factor: the layout tests in Edge take the run's AUTOEQSTUDIO_TIME_FACTOR (1 without it)", async () => {
  const given = await commands.variable("AUTOEQSTUDIO_TIME_FACTOR");
  const want = given === null || given === "" ? 1 : Number(given);
  expect({ factor: timeFactor(), oneMs: timeLimit(1) }).toEqual({ factor: want, oneMs: want });
});

test("a whole test's limit in Edge is Vitest's 15 s for a browser times the time factor, as a timed check's (it stayed 15 s, and a long test failed on a busy PC)", ({ task }) => {
  expect(task.timeout).toBe(timeLimit(15_000));
});

test("the waits in Edge (expect.poll, waitFor) take the time factor too (they gave up after 1 s, and a dialog that came later on a busy PC failed its test)", async () => {
  // (what comes after 1.2 s is waited for with a factor above 1.2; without one it comes at once)
  const late = timeLimit(1_000) > 1_200 ? 1_200 : 0;
  for (const wait of [(there: () => boolean) => expect.poll(there).toBe(true), (there: () => boolean) => waitFor(() => expect(there()).toBe(true))]) {
    const from = performance.now();
    await wait(() => performance.now() - from >= late);
  }
});
