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
      log.some((l) => l.startsWith("AutoEQ Studio ") && l.includes(" started (")) &&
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
          "The start failed: Microsoft Edge WebView2 Runtime isn't installed. Download it from Microsoft's website, then start AutoEQ Studio again.",
        ),
      { first: run.first, log },
    );
    endChecks(c, end, false);
    c.done();
  });
});
