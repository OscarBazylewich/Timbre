// The tracer's Guide on the test build, over the app's one Studio: with no picture, the sample graph opens and is
// traced for real, the whole Guide goes by Next, and at its end the tracer is as it was, also when its window closes in
// the middle; a picture of yours isn't touched. Each step's place and each demo's end are tested over a stand-in
// (tests\layout\guide\tracer-steps.test.ts), what the session keeps in Rust (tests\trace_window\loads.rs).

import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { after, before, describe, it } from "node:test";
import type { Page } from "playwright";
import { Checks, Run, TIME_FACTOR, endChecks } from "./harness.mts";

const LIMIT = { timeout: 120_000 * TIME_FACTOR };

let run: Run;
let main: Page;

before(async () => {
  run = await Run.start();
  main = await run.window("main");
}, LIMIT);

after(async () => {
  await run?.stop();
}, LIMIT);

type State = Record<string, unknown> & { name: string; busy: string; tab: number; traced: boolean; curves: { traced: boolean }[] };

async function trace(command: string, args: Record<string, unknown> = {}): Promise<State> {
  return ((await run.invoke(main, command, { args })) as { state: State }).state;
}

/** The session but for its counters: they only rise. */
async function now(): Promise<State> {
  const { rev: _, traces_rev: __, traces: ___, ...state } = await trace("trace_state");
  return state as State;
}

/** The session once it is ready: nothing loads and no automatic read runs. */
async function until(ready: (s: State) => boolean): Promise<State> {
  const deadline = performance.now() + 20_000 * TIME_FACTOR;
  for (;;) {
    const state = await now();
    if ((ready(state) && state.busy === "") || performance.now() > deadline) return state;
    await new Promise((r) => setTimeout(r, 20));
  }
}

async function openTracer(): Promise<Page> {
  await run.invoke(main, "win_open", { args: { label: "tracer" } });
  const page = await run.window("tracer");
  await run.until((w) => w.windows.tracer?.shown === true);
  await page.locator("[data-guide='trace-guide']").waitFor();
  return page;
}

async function closeTracer(): Promise<void> {
  await run.call("post_close", { label: "tracer" });
  await run.until((w) => !w.windows.tracer);
}

/** What had the focus, the tab in sight and the picture's name on the tracer's page. */
const shows = (page: Page) =>
  page.evaluate(() => ({
    focus: document.activeElement?.getAttribute("data-guide"),
    tab: document.querySelector("[data-guide^='trace-tab-'][aria-selected='true']")?.getAttribute("data-guide"),
    name: document.querySelector("h1")?.getAttribute("aria-label"),
    guide: document.querySelector(".guide-card") !== null,
  }));

/** The Guide opens with a click on its button, and goes to its end by Next: each step's title. */
async function wholeGuide(page: Page): Promise<string[]> {
  await page.locator("[data-guide='trace-guide']").click();
  const card = page.locator(".guide-card");
  const titles: string[] = [];
  for (let n = 1; n <= 14; n++) {
    await card.getByText(`${n} of 14`).waitFor();
    titles.push(await card.locator("h3").innerText());
    await page.locator("[data-guide='guide-next']").click();
  }
  await card.waitFor({ state: "detached" });
  return titles;
}

describe("the tracer's Guide", () => {
  it("no picture: the whole Guide by Next over the sample graph, and the tracer as before", LIMIT, async () => {
    const c = new Checks("tracer's Guide: the whole Guide over the sample graph, and the tracer as before");
    const page = await openTracer();
    // (settings and a tab of yours, which the sample graph changes for itself)
    for (const [what, value] of [["tol", 33], ["ppo", 24], ["snap", false], ["shows", "target"]]) await trace("trace_set", { what, value });
    await page.locator("[data-guide='trace-tab-save']").click();
    const before = await now();
    await page.locator("[data-guide='trace-guide']").click();
    await page.locator(".guide-card").getByText("1 of 14").waitFor();
    const sample = await now();
    await page.keyboard.press("Escape");
    const back = await until((s) => s.name === "No image");
    c.check("the sample graph opens for the Guide, and closes with Esc on its first step", sample.name === "Sample graph" && same(back, before), {
      sample: sample.name,
      changed: changed(back, before),
    });
    let most = 0;
    const watch = setInterval(() => void now().then((s) => (most = Math.max(most, s.curves.filter((x) => x.traced).length))).catch(() => {}), 50);
    const titles = await wholeGuide(page).finally(() => clearInterval(watch));
    const end = await until((s) => s.name === "No image");
    c.check("every step by Next, with both curves of the sample graph traced for real", titles.length === 14 && titles[13] === "The end" && most === 2, {
      titles,
      most,
    });
    c.check("at the end the tracer's values, settings and tab are the ones of before", same(end, before), changed(end, before));
    // (the page draws what Rust said, and gives the focus back, a moment later)
    await page
      .waitForFunction(() => document.activeElement?.getAttribute("data-guide") === "trace-guide", null, { timeout: 5_000 * TIME_FACTOR })
      .catch(() => {});
    const page_ = await shows(page);
    c.check(
      "at the end the page shows no image, your tab, and the focus on the Guide button",
      page_.name === "No image" && page_.tab === "trace-tab-save" && page_.focus === "trace-guide" && !page_.guide,
      page_,
    );
    c.done();
  });

  it("the window closes in the middle of the Guide: the tracer is as before when it opens again", LIMIT, async () => {
    const c = new Checks("tracer's Guide: the window closes in the middle of it");
    let page = await run.window("tracer");
    const before = await now();
    await page.locator("[data-guide='trace-guide']").click();
    const card = page.locator(".guide-card");
    for (let n = 1; n <= 7; n++) {
      await card.getByText(`${n} of 14`).waitFor();
      if (n < 7) await page.locator("[data-guide='guide-next']").click();
    }
    const middle = await now();
    await closeTracer();
    const closed = await now();
    page = await openTracer();
    const page_ = await shows(page);
    c.check("closed on “Trace automatically”: the sample graph is gone, and the tracer's values are the ones of before", middle.name === "Sample graph" && same(closed, before), {
      middle: middle.name,
      changed: changed(closed, before),
    });
    c.check("opened again, the window shows no image and no Guide", page_.name === "No image" && !page_.guide, page_);
    c.done();
  });

  it("a picture of yours: the whole Guide by Next changes nothing of it", LIMIT, async () => {
    const c = new Checks("tracer's Guide: a picture of yours isn't touched");
    await closeTracer();
    await trace("trace_load", { from: "drop", path: picture("my graph"), away: true });
    const page = await openTracer();
    await page.locator(".stage canvas").waitFor();
    const before = await until((s) => s.name === "my graph");
    const titles = await wholeGuide(page);
    const end = await now();
    c.check("your picture, its values, curves, names and tab are the same after the Guide", before.name === "my graph" && titles.length === 14 && same(end, before), changed(end, before));
    c.done();
  });

  it("the main window closed to the tray leaves the tracer's Guide open", LIMIT, async () => {
    const c = new Checks("tracer's Guide: the main window closes to the tray meanwhile");
    const page = await run.window("tracer");
    await page.locator("[data-guide='trace-guide']").click();
    await page.locator(".guide-card").getByText("1 of 14").waitFor();
    await page.locator("[data-guide='guide-next']").click();
    await run.call("post_close", { label: "main" });
    await run.until((w) => w.windows.main?.shown === false);
    await page.locator("[data-guide='guide-next']").click();
    await page.locator(".guide-card").getByText("3 of 14").waitFor();
    c.check("the Guide goes on in the tracer's window", (await shows(page)).guide, await shows(page));
    await page.keyboard.press("Escape");
    await page.locator(".guide-card").waitFor({ state: "detached" });
    await run.call("show_main");
    await run.until((w) => w.windows.main?.shown === true);
    c.done();
  });

  it("the run ends cleanly", LIMIT, async () => {
    const c = new Checks("tracer's Guide: the run ends cleanly");
    endChecks(c, await run.stop());
    c.done();
  });
});

const same = (a: State, b: State) => changed(a, b).length === 0;
/** The parts of the session that differ, each with both values. */
function changed(a: State, b: State): string[] {
  const keys = [...new Set([...Object.keys(a), ...Object.keys(b)])];
  return keys.filter((k) => JSON.stringify(a[k]) !== JSON.stringify(b[k])).map((k) => `${k}: ${JSON.stringify(a[k])}, was ${JSON.stringify(b[k])}`);
}

/** A picture that is no graph, as a BMP file in the session. */
function picture(name: string): string {
  const [width, height] = [120, 80];
  const b = Buffer.alloc(54 + width * 3 * height, 200);
  b.fill(0, 0, 54);
  b.write("BM");
  for (const [i, n] of [b.length, 0, 54, 40, width, height].entries()) b.writeUInt32LE(n, 2 + i * 4);
  b.writeUInt16LE(1, 26);
  b.writeUInt16LE(24, 28);
  const path = join(run.session, `${name}.bmp`);
  writeFileSync(path, b);
  return path;
}
