// `--tray` (Windows' sign-in, SH-ST-06, T4, SH-PL-01, BE-OPEN-08): the app starts with no window at all, so no web
// view, no WebView2 process and nothing of the page is made while only the tray runs. One start of the test build.

import { after, describe, it } from "node:test";
import { Checks, Run, TIME_FACTOR, endChecks } from "./harness.mts";

let run: Run | undefined;

after(async () => {
  await run?.stop();
});

describe("--tray", () => {
  it("the app starts with no window and no web view", async () => {
    const c = new Checks("tray: the app starts with no window and no web view");
    run = await Run.start({ args: ["--tray"] });
    const ran = await run.logLine((l) => l === "Started with no window (--tray)");
    // (nothing comes to say that no window was made: the watch looks on for a while after the start's last step,
    // long enough for a web view to have started its processes: 0.3 to 1 s, S7)
    await new Promise((r) => setTimeout(r, 1_500 * TIME_FACTOR));
    const tray = await run.measure();
    console.log(`with no window: ${JSON.stringify(tray)}`);
    const end = await run.stop();
    const big = end.test_desktop_shown_kinds.filter((k) => {
      const [w, h] = (k.split(" ").pop() ?? "0x0").split("x").map(Number);
      return w >= 100 && h >= 100;
    });
    c.check(
      "SH-ST-06, SH-ST-15: with --tray the app runs with no window: none shown on its desktop, and it keeps running \
until it is ended",
      run.first.event === "started" && ran !== undefined && big.length === 0 && !end.ended_by_itself,
      { first: run.first, ran, end },
    );
    c.check(
      "T4, SH-PL-01, BE-OPEN-08: while only the tray runs no web view is made: the app is one process, no WebView2",
      end.processes === 1,
      end,
    );
    c.check(
      "TS-A163: with no window the app's private bytes are under 20 MB (S7's proposed budget for the tray alone)",
      tray.processes === 1 && (tray.private ?? Infinity) < 20 * 1024 * 1024,
      tray,
    );
    endChecks(c, end, false);
    c.done();
  });

  it("a problem with the settings opens the window, which says it", async () => {
    const c = new Checks("tray: a problem with the settings opens the window, which says it");
    run = await Run.start({ args: ["--tray"], files: { "studio\\data\\settings.json": "{ damaged" } });
    const said = await run.logLine((l) => l.startsWith("Couldn't read settings.json. Backed it up as "));
    let shown = await run.measure();
    for (const until = performance.now() + 10_000 * TIME_FACTOR; shown.processes < 2 && performance.now() < until;) {
      await new Promise((r) => setTimeout(r, 100));
      shown = await run.measure();
    }
    const log = run.appLog();
    const end = await run.stop();
    c.check(
      "SH-ST-18: damaged settings at Windows' sign-in open the main window, whose page says it, and go to the log",
      said !== undefined && shown.processes > 1 && !log.includes("Started with no window (--tray)"),
      { said, shown, log },
    );
    endChecks(c, end, false);
    c.done();
  });
});
