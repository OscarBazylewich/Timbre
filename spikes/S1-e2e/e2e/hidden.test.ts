// Spike S1's checks for windows that never show (the test build's S1_CASE "hidden"), still on a desktop of their own:
// the driver does everything there too. Measured on this PC (2026-12-19, WebView2 159.0.4402.55): the page of a window
// that never showed says it is visible and keeps drawing frames, because wry tells WebView2 the web view is visible
// (wry 0.58.2 webview2\mod.rs: SetIsVisible(true)) whatever the window is.
//   cargo build, then npm test (in spikes\S1-e2e)

import { readFileSync } from "node:fs";
import { join } from "node:path";
import { after, before, describe, it } from "node:test";
import { Checks, Run, TIME_FACTOR } from "./harness.ts";
import { endChecks, scenario } from "./scenario.ts";

describe("Playwright over WebView2's debugging port, the test build's windows never shown", { timeout: 120_000 * TIME_FACTOR }, () => {
  let run: Run;
  before(async () => {
    run = await Run.start({ run: `test-hidden-${process.pid}`, case: "hidden" });
  });
  after(async () => {
    await run?.stop();
  });

  it("a window that never showed keeps a page that says it is visible and draws frames", async (t) => {
    const c = new Checks(t.fullName);
    const main = await run.window("main");
    const info = await run.winInfo("main");
    c.check("Windows says the main window isn't shown", info.shown === false, info);
    const state = await main.evaluate(() => document.visibilityState);
    c.check("its page says it is visible", state === "visible", state);
    const from = await main.evaluate(() => (window as unknown as { __frames: number }).__frames);
    // (polled at each frame the page draws: it ends only if frames come)
    const drawn = await main
      .waitForFunction((n) => (window as unknown as { __frames: number }).__frames >= n, from + 10, { polling: "raf", timeout: 2_000 * TIME_FACTOR })
      .then(() => true, () => false);
    c.check("its page draws frames (requestAnimationFrame runs)", drawn, { from });
    c.done();
  });

  it("the driver types, clicks and reads in both windows, the modal Find open over the main window", async (t) => {
    const c = new Checks(t.fullName);
    await scenario(run, c);
    c.done();
  });

  it("a picture of a window that never showed is the whole page", async (t) => {
    const c = new Checks(t.fullName);
    const main = await run.window("main");
    const size = (await run.winInfo("main")).inner_size;
    const file = join(run.folder, "pictures", "main-never-shown.png");
    await main.screenshot({ path: file });
    const b = readFileSync(file);
    const got = [b.readUInt32BE(16), b.readUInt32BE(20)];
    c.check("the picture has the window's size", got[0] === size[0] && got[1] === size[1], { got, size, file });
    c.done();
  });

  it("the run ends cleanly, and no window of the program was ever shown", async (t) => {
    const c = new Checks(t.fullName);
    const ended = await run.stop();
    endChecks(c, ended);
    c.check("no window of the program showed, even on the test desktop", !ended.test_desktop_shown_kinds.some((k) => k.startsWith("Tauri Window")), ended.test_desktop_shown_kinds);
    c.done();
  });
});
