// The tray's memory budget (TS-A163, test_light's successor; spikes\S7-tray's rule 3 for G5): once the main window has
// closed and its web view gone (T4), the app is one process again, with WebView2's processes gone and its memory given
// back to Windows (SH-PL-06). The numbers are measured from outside, as Task Manager does. One start of the test build.

import { after, describe, it } from "node:test";
import { Checks, type Measure, Run, TIME_FACTOR, endChecks } from "./harness.mts";

/** How long the test build keeps the hidden main window's web view (AUTOEQSTUDIO_WEBVIEW_LIFE_MS). */
const LIFE_MS = 1500;
const MB = 1024 * 1024;
/** The app's private bytes without its window, this debug build's, in MB. Measured 2026-12-21, opened on Devices: 28 to
 * 29; on Make an EQ 31 to 34, once 35 beside other work (its state, the rigs' and the online lists' part of it); opened
 * 60 times over, 36: it doesn't grow with use. */
const PRIVATE_MB = 38;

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
      `TS-A163, SH-PL-06: then the app's private bytes are under ${PRIVATE_MB} MB and, its memory given back to Windows, its \
private working set under 5 MB`,
      (after.private ?? Infinity) < PRIVATE_MB * MB && (after.private_working_set ?? Infinity) < 5 * MB,
      mb(after),
    );
    endChecks(c, await run.stop(), false);
    c.done();
  });
});
