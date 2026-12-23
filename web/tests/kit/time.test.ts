// The time factor in the page tests (tests\kit\time.ts): what they wait for may take that much longer.

import { waitFor } from "@testing-library/svelte";
import { expect, test } from "vitest";
import { timeLimit } from "./time";

test("the page tests' waits (expect.poll, waitFor) and a whole test's limit take the run's AUTOEQSTUDIO_TIME_FACTOR", async ({ task }) => {
  expect(task.timeout).toBe(timeLimit(5_000));
  // (what comes after 1.2 s is waited for with a factor above 1.2; without one it comes at once)
  const late = timeLimit(1_000) > 1_200 ? 1_200 : 0;
  for (const wait of [(there: () => boolean) => expect.poll(there).toBe(true), (there: () => boolean) => waitFor(() => expect(there()).toBe(true))]) {
    const from = performance.now();
    await wait(() => performance.now() - from >= late);
  }
});
