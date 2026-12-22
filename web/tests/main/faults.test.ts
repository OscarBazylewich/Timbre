// A page's faults on their way to app.log (src\lib\api\faults.ts): the ones nothing caught, and what is told of an
// error. That they reach the log is tests\e2e\main.test.mts's; a screen that can't open, window.test.ts's.

import { expect, onTestFinished, test } from "vitest";
import { StudioError } from "../../src/lib/api/errors";
import { on } from "../../src/lib/api/events";
import { details, watchFaults } from "../../src/lib/api/faults";
import type { PageFault } from "../../src/lib/api/types/PageFault.gen";

const turn = () => new Promise((r) => setTimeout(r, 0));

test("faults: a fault that nothing caught goes to the log with its stack, one that comes again only once, and none once the page stops watching", async () => {
  const told: PageFault[] = [];
  onTestFinished(on("page-fault", (f) => told.push(f)));
  await turn();
  const stop = watchFaults();
  const thrown = new ErrorEvent("error", { message: "Uncaught Error: a", error: new Error("a") });
  const rejected = Object.assign(new Event("unhandledrejection"), { reason: { kind: "words", words: "b" } });
  for (const e of [thrown, thrown, rejected]) window.dispatchEvent(e);
  window.dispatchEvent(new ErrorEvent("error", { message: "Script error.", filename: "x.js", lineno: 3, colno: 4 }));
  window.dispatchEvent(new ErrorEvent("error", { message: "ResizeObserver loop completed with undelivered notifications." }));
  stop();
  window.dispatchEvent(Object.assign(new Event("unhandledrejection"), { reason: "after" }));
  await turn();
  expect(told).toEqual([
    { window: "main", what: "A fault nothing caught", error: expect.stringMatching(/^Error: a\n\s+at /) },
    { window: "main", what: "A promise's fault nothing caught", error: "b" },
    { window: "main", what: "A fault nothing caught", error: "Script error. (x.js:3:4)" },
  ]);
});

test("faults: an error's details are its words, its stack and the command it came from, whatever was thrown", () => {
  const bare = Object.assign(new Error("no stack"), { stack: undefined });
  const other = Object.assign(new Error("its words"), { stack: "    at f (x.js:1:2)" });
  expect([details(bare), details(other), details("words"), details(undefined)]).toEqual([
    "no stack",
    "its words\n    at f (x.js:1:2)",
    "words",
    "undefined",
  ]);
  expect(details(new StudioError("internal", "eq_open: a panic", "eq_open"))).toMatch(
    /^StudioError: eq_open: a panic\n\s+at [^]*\n\(the command eq_open\)$/,
  );
});
