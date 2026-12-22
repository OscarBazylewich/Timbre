// The tray's memory budget (TS-A163, test_light's successor; spikes\S7-tray's rule 3 for G5): once the main window has
// closed and its web view gone (T4), the app is one process again, with WebView2's processes gone and its memory given
// back to Windows (SH-PL-06). The numbers are measured from outside, as Task Manager does. One start of the test build.

import { after, describe, it } from "node:test";
import { Checks, type Measure, Run, TIME_FACTOR, endChecks } from "./harness.mts";

/** How long the test build keeps the hidden main window's web view (AUTOEQSTUDIO_WEBVIEW_LIFE_MS). */
const LIFE_MS = 1500;
const MB = 1024 * 1024;

let run: Run | undefined;

after(async () => {
  await run?.stop();
});

const mb = (m: Measure) => ({
  processes: m.processes,
  private_mb: Math.round(((m.private ?? 0) / MB) * 10) / 10,
  working_set_mb: Math.round(((m.working_set ?? 0) / MB) * 10) / 10,
  private_working_set_mb: Math.round(((m.private_working_set ?? 0) / MB) * 10) / 10,
});

describe("the tray's memory", () => {
  it("after the main window has closed, the app is one small process", async () => {
    const c = new Checks("budget: after the main window has closed, the app is one small process");
    run = await Run.start({ env: { AUTOEQSTUDIO_WEBVIEW_LIFE_MS: String(LIFE_MS) } });
    const open = await run.measure();
    const main = await run.window("main");
    await run.fire(main, "post_close", { label: "main" });
    const t0 = performance.now();
    let after = await run.measure();
    while (after.processes > 1 && performance.now() - t0 < LIFE_MS + 5_000 * TIME_FACTOR) {
      await new Promise((r) => setTimeout(r, 50));
      after = await run.measure();
    }
    const gone = performance.now() - t0;
    console.log(`with the main window open: ${JSON.stringify(mb(open))}; after it went (${Math.round(gone)} ms): ${JSON.stringify(mb(after))}`);
    c.check(
      "TS-A163: no WebView2 process is left once the main window's web view has gone (its time and 2 s)",
      open.processes > 1 && after.processes === 1 && after.alive && gone <= LIFE_MS + 2_000 * TIME_FACTOR,
      { gone: Math.round(gone), left: after.programs, open: mb(open), after: mb(after) },
    );
    c.check(
      "TS-A163, SH-PL-06: then the app's private bytes are under 30 MB and, its memory given back to Windows, its \
private working set under 5 MB (S7's proposed budget)",
      (after.private ?? Infinity) < 30 * MB && (after.private_working_set ?? Infinity) < 5 * MB,
      mb(after),
    );
    endChecks(c, await run.stop(), false);
    c.done();
  });
});
