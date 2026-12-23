// A start that fails (SH-ST-13): the fault goes to the log, the app ends with exit code 1, and a test copy shows no
// box (AUTOEQSTUDIO_NO_MESSAGE_BOX: a box nobody clicks would hold the start up). The test build's own setting
// AUTOEQSTUDIO_FAIL_AT_START makes the fault, after the log's start line.

import { describe, it } from "node:test";
import { Checks, Run, endChecks } from "./harness.mts";

describe("a failed start", () => {
  it("is said in the log and ends the app with exit code 1", async () => {
    const c = new Checks("failed start: it is said in the log and ends the app with exit code 1");
    const run = await Run.start({ env: { AUTOEQSTUDIO_FAIL_AT_START: "1" } });
    const log = run.appLog();
    const end = await run.stop();
    c.check(
      "SH-ST-13: a fault at the start ends the app with exit code 1, with no box for a test copy (it ended by itself)",
      run.first.event === "exited" && run.first.exit_code === 1,
      run.first,
    );
    c.check(
      "SH-ST-13: the fault and where it happened go to the log, after its start line",
      log.some((l) => l.startsWith("Timbre ") && l.includes(" started (")) &&
        log.some((l) => l.startsWith("A fault in main: a fault at the start") && /\(.+\.rs:\d+\)$/.test(l)) &&
        log.some((l) => l.startsWith("The start failed: a fault at the start")),
      log,
    );
    endChecks(c, end, false);
    c.done();
  });

  it("on a PC without WebView2 says what to install", async () => {
    const c = new Checks("failed start: on a PC without WebView2 it says what to install");
    const run = await Run.start({ noWebview2: true });
    const log = run.appLog();
    const end = await run.stop();
    c.check(
      "start: without WebView2 the app ends with exit code 1 and says what to install (the installer brings no WebView2)",
      run.first.event === "exited" &&
        run.first.exit_code === 1 &&
        log.includes(
          "The start failed: Microsoft Edge WebView2 Runtime isn't installed. Download it from Microsoft's website, then start Timbre again.",
        ),
      { first: run.first, log },
    );
    endChecks(c, end, false);
    c.done();
  });

  it("on a PC without WebView2 the app in the tray says so when its window is asked for", async () => {
    const c = new Checks("failed start: without WebView2 the app in the tray says so when its window is asked for");
    const run = await Run.start({ noWebview2: true, args: ["--tray"] });
    const up = await run.logLine((l) => l === "Started with no window (--tray)");
    const second = await run.again();
    const said = await run.logLine((l) =>
      l === "The window didn't open: Microsoft Edge WebView2 Runtime isn't installed. Download it from Microsoft's website, then start Timbre again.");
    const quit = await run.again("--quit");
    const end = await run.stop();
    c.check(
      "start: in the tray without WebView2 a second start says what to install (its box: not in a test copy), and the app runs on",
      up !== undefined && second.exit_code === 0 && said !== undefined && quit.exit_code === 0 && end.ended_by_itself,
      { up, second, said, quit, end },
    );
    endChecks(c, end, false);
    c.done();
  });
});
