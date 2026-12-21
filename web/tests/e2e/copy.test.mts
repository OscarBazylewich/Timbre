// The released app's environment (plan 1.4, SH-ST-14's successor): WebView2 reads its WEBVIEW2_* variables over the
// app's own options (S1 measured it adds them), so an inherited one could open a debugging port or swap the browser.
// The released app takes them out before any web view is made; only the test build keeps them, for the e2e driver.
// Here a test copy (every folder in its session, no test-build.txt: the app as released) is started with the driver's
// WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: its main window's page loads and the window shows, and no debugging port
// opens. One start for the file.

import { existsSync } from "node:fs";
import { join } from "node:path";
import { after, describe, it } from "node:test";
import { Checks, type Measure, Run, TIME_FACTOR, endChecks } from "./harness.mts";

let run: Run | undefined;

after(async () => {
  await run?.stop();
});

/** A window of the app's own size shown (its page said ready: the browser started and loaded it). */
const windowShown = (m: Measure) =>
  m.shown.some((k) => {
    const [w, h] = (k.split(" ").pop() ?? "0x0").split("x").map(Number);
    return w >= 400 && h >= 300;
  });

describe("the released app's environment", () => {
  it("takes WebView2's variables out, so no debugging port opens", async () => {
    const c = new Checks("copy: the released app takes WebView2's variables out, so no debugging port opens");
    run = await Run.start({ testCopy: true });
    const said = await run.logLine((l) => l.startsWith("Taken out of the environment"));
    const t0 = performance.now();
    let m: Measure = await run.measure();
    while (!windowShown(m) && performance.now() - t0 < 20_000 * TIME_FACTOR) {
      await new Promise((r) => setTimeout(r, 50));
      m = await run.measure();
    }
    const profile = join(run.session, "studio", "data", "WebView2", "EBWebView");
    const port = existsSync(join(profile, "DevToolsActivePort"));
    c.check(
      "SH-ST-14: the released app takes every WEBVIEW2_* variable out of its environment before any web view is made, \
and says which",
      said === "Taken out of the environment (WebView2 reads them over the app's own options): WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS",
      said,
    );
    c.check(
      "SH-ST-14: so its web view runs with the app's own options only: its page loads and its window shows, and no \
debugging port opens",
      windowShown(m) && m.processes >= 3 && existsSync(profile) && !port,
      { measure: m, port },
    );
    endChecks(c, await run.stop(), false);
    c.done();
  });
});
