// The tracer's window on the test build: what only the shell can tell its session (studio's tracer_session.rs), the
// close of the window, however it closes. What the session does with it is tested in Rust (tests\trace_window).

import { after, before, describe, it } from "node:test";
import type { Page } from "playwright";
import { Checks, Run, endChecks } from "./harness.mts";

let run: Run;
let main: Page;

before(async () => {
  run = await Run.start();
  main = await run.window("main");
});

after(async () => {
  await run?.stop();
});

const TOLD = "tracer told of its close";

describe("the tracer's window", () => {
  it("each close reaches the tracer's session, before the window can open again", async () => {
    const c = new Checks("tracer: each close reaches the tracer's session");
    const times: number[] = [];
    // (the title bar's ✕, then the page's own win_close; the second window is a new one with a watch of its own)
    for (const close of ["✕", "win_close"]) {
      await run.invoke(main, "win_open", { args: { label: "tracer" } });
      const tracer = await run.window("tracer");
      await run.until((w) => w.windows.tracer?.shown === true);
      if (close === "✕") await run.call("post_close", { label: "tracer" });
      else await run.fire(tracer, "win_close", { args: {} });
      await run.until((w) => !w.windows.tracer);
      times.push((await run.log()).filter((e) => e.event === TOLD).length);
    }
    c.check("TR-108: the tracer's session is told of each close of its window, once", times.join() === "1,2", times);
    c.done();
  });

  it("the run ends cleanly", async () => {
    const c = new Checks("tracer: the run ends cleanly");
    endChecks(c, await run.stop());
    c.done();
  });
});
