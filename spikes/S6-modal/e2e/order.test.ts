// Spike S6's checks of what the rules guard against, each on a test build started with a setting that breaks or
// removes one rule, on a desktop of its own: the windows under a closing window given their input back only after it
// has gone (the activation then goes to no window of the app), the activation after a close left to Windows alone (a
// hidden Help keeps it), and a page that never says ready (its window still shows, after the time limit).
//   cargo build, then npm test (in spikes\S6-modal)

import { after, before, describe, it } from "node:test";
import { Checks, Run, TIME_FACTOR } from "./harness.ts";
import { closeByX, endChecks, escape, f1, inFront, isInFront, keysReady, openBy, press, VK } from "./steps.ts";

describe("the order matters: the main window takes input again only after Find has gone", { timeout: 60_000 * TIME_FACTOR }, () => {
  let run: Run;
  before(async () => {
    run = await Run.start({ run: `order-wrong-${process.pid}`, env: { S6_WRONG_ORDER: "1" } });
  });
  after(async () => {
    await run?.stop();
  });

  it("with the wrong order, Windows gives the main window no activation back", async (t) => {
    const c = new Checks(t.fullName);
    const find = await openBy(run, await run.window("main"), "Find", "find");
    await inFront(run, "find");
    await keysReady(run, find);
    await press(run, VK.ESCAPE);
    const w = await run.until((x) => !x.windows.find && x.windows.main.enabled);
    // (given time to come: it doesn't)
    const later = await run.until((x) => x.active === "main", 1_000 * TIME_FACTOR);
    c.check(
      "with the wrong order (the main window takes input again only after Find has gone), the main window doesn't get the activation back: the order matters",
      !w.windows.find && later.windows.main.enabled && later.active !== "main",
      { active: later.active, keyboard: later.keyboard },
    );
    endChecks(c, await run.stop());
    c.done();
  });
});

describe("the activation after a close left to Windows alone", { timeout: 60_000 * TIME_FACTOR }, () => {
  let run: Run;
  before(async () => {
    run = await Run.start({ run: `order-alone-${process.pid}`, env: { S6_NO_ACTIVATE: "1" } });
  });
  after(async () => {
    await run?.stop();
  });

  it("Windows gives the owner the activation when a blocking window closes, but not when Help hides", async (t) => {
    const c = new Checks(t.fullName);
    const main = await run.window("main");
    const find = await openBy(run, main, "Find", "find");
    await inFront(run, "find");
    await f1(run, find, "#sure");
    await inFront(run, "help");
    await closeByX(run, "help");
    const hid = await run.until((x) => x.active === "find", 1_000 * TIME_FACTOR);
    c.check(
      "measured: with Windows alone, the hidden Help keeps the activation and the keyboard (so the app gives them to the window under Help itself)",
      hid.active === "help" && hid.keyboard === "help" && !hid.windows.help.shown && hid.windows.find.enabled,
      { active: hid.active, keyboard: hid.keyboard },
    );
    await run.call("activate", { label: "find" });
    await inFront(run, "find");
    const w = await escape(run, find, "find", "main");
    c.check(
      "measured: with Windows alone, Find closed (the main window taking input first) gives the main window the activation and the keyboard: Windows' own rule for a closing window's owner",
      isInFront(w, "main"),
      { active: w.active, keyboard: w.keyboard },
    );
    endChecks(c, await run.stop());
    c.done();
  });
});

describe("a window whose page never says ready", { timeout: 60_000 * TIME_FACTOR }, () => {
  const LIMIT = 1_000;
  let run: Run;
  before(async () => {
    run = await Run.start({ run: `order-late-${process.pid}`, env: { S6_NEVER_READY: "find", S6_READY_LIMIT_MS: String(LIMIT) } });
  });
  after(async () => {
    await run?.stop();
  });

  it("shows after the time limit, so the main window isn't left waiting behind a window that never comes", async (t) => {
    const c = new Checks(t.fullName);
    const main = await run.window("main");
    await main.getByRole("button", { name: "Find", exact: true }).click();
    const made = await run.until((x) => !!x.windows.find && !x.windows.main.enabled);
    const first = made.windows.find;
    const w = await run.until((x) => !!x.windows.find?.shown, 5 * LIMIT * TIME_FACTOR);
    const f = w.windows.find;
    c.check(
      "a window whose page never says ready stays hidden until the time limit (1 s here; 5 s in the test build otherwise), then shows by itself; meanwhile the main window waits",
      first.shown === false &&
        !made.windows.main.enabled &&
        f.shown &&
        f.shown_without_ready === true &&
        f.ready_ms === null &&
        f.shown_ms !== null &&
        f.created_ms !== null &&
        f.shown_ms - f.created_ms >= LIMIT - 5,
      { first: first.shown, find: f },
    );
    const find = await run.window("find");
    const back = await escape(run, find, "find", "main");
    c.check("it then closes as any window: the main window takes input again", isInFront(back, "main") && back.windows.main.enabled, back);
    endChecks(c, await run.stop());
    c.done();
  });
});
