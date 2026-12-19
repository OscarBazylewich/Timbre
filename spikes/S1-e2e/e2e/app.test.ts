// Spike S1's checks: Playwright 1.66.1 drives the Tauri test build over WebView2's debugging port, the windows shown
// on a desktop of their own (nothing on the owner's screen, the owner's focus never taken). One start for the file
// (plan 4.4), the tests in order. Each check is what was measured on this PC (2026-12-19, WebView2 159.0.4402.55), so a
// later WebView2, Playwright or Tauri that behaves otherwise fails here and says what changed.
//   cargo build, then npm test (in spikes\S1-e2e)

import { readFileSync } from "node:fs";
import { join } from "node:path";
import { after, before, describe, it } from "node:test";
import { Checks, Run, TIME_FACTOR } from "./harness.ts";
import { endChecks, scenario, untilClosed } from "./scenario.ts";

/** A PNG's size in pixels, from its header. */
function pngSize(file: string): [number, number] {
  const b = readFileSync(file);
  return [b.readUInt32BE(16), b.readUInt32BE(20)];
}

describe("Playwright over WebView2's debugging port, the test build shown on a desktop of its own", { timeout: 120_000 * TIME_FACTOR }, () => {
  let run: Run;
  before(async () => {
    run = await Run.start({ run: `test-shown-${process.pid}` });
  });
  after(async () => {
    await run?.stop();
  });

  it("the test build starts on a desktop of its own, and its page says ready", async (t) => {
    const c = new Checks(t.fullName);
    const info = await run.winInfo("main");
    c.check(
      "the main window is on the test build's own desktop, not the one that gets the keys",
      info.desktop === run.port.desktop && info.desktop.startsWith("aeq-s1-") && info.desktop !== info.input_desktop,
      info,
    );
    c.check("Windows refuses input sent from the test desktop (access denied)", run.port.input_refused_error === 5, run.port);
    c.check("the main window shows there, at its size in device pixels", info.shown === true && info.inner_size[0] === Math.round(900 * info.scale) && info.inner_size[1] === Math.round(640 * info.scale), info);
    c.check("WebView2's version is known", /^\d+\.\d+\.\d+\.\d+$/.test(run.port.webview2), run.port);
    // (0.4 to 1.3 s on this PC: a hang shows here)
    c.check("the page is ready within 10 s of the start", run.times.ready < 10_000 * TIME_FACTOR, run.times);
    c.done();
  });

  it("the driver types, clicks and reads in both windows, the modal Find open over the main window", async (t) => {
    const c = new Checks(t.fullName);
    await scenario(run, c);
    c.done();
  });

  it("the driver's input goes to the page, not through Windows: it reaches a window that Windows blocks", async (t) => {
    const c = new Checks(t.fullName);
    const main = await run.window("main");
    await main.getByRole("button", { name: "Find…" }).click();
    const find = await run.window("find");
    const before = Number(await main.locator("#clicks").textContent());
    await main.getByRole("button", { name: "Count" }).click();
    const clicks = Number(await main.locator("#clicks").textContent());
    const info = await run.winInfo("main");
    c.check("a click from the driver reaches the main window's page while Find blocks it", info.enabled === false && clicks === before + 1, { info, before, clicks });
    const [mainFocus, findFocus] = await Promise.all([
      main.evaluate(() => document.hasFocus()),
      find.evaluate(() => document.hasFocus()),
    ]);
    // (Playwright turns on the DevTools protocol's focus emulation in every page it attaches to)
    c.check("both pages say they have the focus while the driver is attached", mainFocus && findFocus, { mainFocus, findFocus });
    await find.keyboard.press("Escape");
    await untilClosed(run, "find");
    c.done();
  });

  it("a key the driver presses reaches the page once (F1)", async (t) => {
    const c = new Checks(t.fullName);
    const main = await run.window("main");
    const before = await main.evaluate(() => (window as unknown as { __keys: unknown[] }).__keys.length);
    await main.keyboard.press("F1");
    const keys = await main.evaluate((n) => (window as unknown as { __keys: { key: string }[] }).__keys.slice(n), before);
    c.check("one keydown of F1 reaches the page", keys.length === 1 && keys[0].key === "F1", keys);
    c.done();
  });

  it("the web view's browser gets the program's options and the driver's port, and draws without the graphics card", async (t) => {
    const c = new Checks(t.fullName);
    const session = await run.browser.newBrowserCDPSession();
    const info = (await session.send("SystemInfo.getInfo")) as { commandLine: string; gpu: { featureStatus: Record<string, string> } };
    await session.detach();
    const line = info.commandLine;
    c.check("the program's own options are there", line.includes(" --disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection ") && line.includes(" --disable-gpu "), line);
    c.check("the launcher's port option is there too (WebView2 adds the variable's options to the program's)", line.includes(" --remote-debugging-port=0 "), line);
    c.check("the web view's data is in the run's folder", line.includes(`--user-data-dir="${join(run.folder, "webview", "EBWebView")}"`), line);
    c.check("pictures are drawn without the graphics card", info.gpu.featureStatus.gpu_compositing === "disabled_software", info.gpu.featureStatus);
    c.done();
  });

  it("the pages keep Windows' light or dark: the driver changes nothing unless a test asks", async (t) => {
    const c = new Checks(t.fullName);
    const main = await run.window("main");
    const info = await run.winInfo("main");
    const dark = await main.evaluate(() => matchMedia("(prefers-color-scheme: dark)").matches);
    // (Tauri gives the web view Windows' app mode: S2; Playwright would make every page light without noDefaults)
    c.check("the main page is dark exactly when Windows' app mode is", info.windows_dark !== null && dark === info.windows_dark, { dark, info });
    c.done();
  });

  it("pictures of both windows, in light and in dark", async (t) => {
    const c = new Checks(t.fullName);
    const main = await run.window("main");
    await main.getByRole("button", { name: "Find…" }).click();
    const find = await run.window("find");
    await find.getByRole("searchbox", { name: "Search" }).fill("sennheiser");
    for (const [label, page] of [["main", main], ["find", find]] as const) {
      const size = (await run.winInfo(label)).inner_size;
      for (const scheme of ["light", "dark"] as const) {
        await page.emulateMedia({ colorScheme: scheme });
        const file = join(run.folder, "pictures", `${label}-${scheme}.png`);
        await page.screenshot({ path: file });
        const got = pngSize(file);
        c.check(`a picture of ${label} in ${scheme}, the window's size`, got[0] === size[0] && got[1] === size[1], { got, size, file });
      }
      const dark = await page.evaluate(() => getComputedStyle(document.body).backgroundColor);
      await page.emulateMedia({ colorScheme: null });
      c.check(`${label}'s page takes the dark colours while dark is asked for`, dark === "rgb(27, 25, 34)", dark);
    }
    console.log(`pictures in ${join(run.folder, "pictures")}`);
    await find.keyboard.press("Escape");
    await untilClosed(run, "find");
    c.done();
  });

  it("the run ends cleanly: nothing on the owner's desktop, the focus never taken, nothing left running", async (t) => {
    const c = new Checks(t.fullName);
    const ended = await run.stop();
    endChecks(c, ended);
    c.done();
  });
});
