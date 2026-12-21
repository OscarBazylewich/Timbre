// The time factor in Edge (tests\kit\time.ts): the layout tests' timed checks, as the focus ring's 1 ms, take the
// run's AUTOEQSTUDIO_TIME_FACTOR as the page tests do, though the page in Edge can't read the process's variables.

import { expect, test } from "vitest";
import { commands } from "vitest/browser";
import { timeFactor, timeLimit } from "../../kit/time";

test("time factor: the layout tests in Edge take the run's AUTOEQSTUDIO_TIME_FACTOR (1 without it)", async () => {
  const given = await commands.variable("AUTOEQSTUDIO_TIME_FACTOR");
  const want = given === null || given === "" ? 1 : Number(given);
  expect({ factor: timeFactor(), oneMs: timeLimit(1) }).toEqual({ factor: want, oneMs: want });
});
