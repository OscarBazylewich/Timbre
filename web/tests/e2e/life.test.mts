// The main window's life (T4, SH-WN-05, SH-WN-06, SH-ST-15): its ✕ hides it to the tray and the app keeps running;
// its page is told first; its web view goes a while after (30 s in the app; the test build is given 1.5 s); shown
// again within that time it is the same page, shown after it is made again. One start of the test build for the file.
// The tracer stays open meanwhile, a window of its own whose page the test calls the app from (the tray's Open is
// R17's).

import { after, before, describe, it } from "node:test";
import type { Page } from "playwright";
import { Checks, Run, TIME_FACTOR, endChecks } from "./harness.mts";

/** How long the test build keeps the hidden main window's web view (AUTOEQSTUDIO_WEBVIEW_LIFE_MS). */
const LIFE_MS = 1500;

let run: Run;
let tracer: Page;

before(async () => {
  run = await Run.start({ env: { AUTOEQSTUDIO_WEBVIEW_LIFE_MS: String(LIFE_MS) } });
  const main = await run.window("main");
  await run.invoke(main, "win_open", { args: { label: "tracer" } });
  tracer = await run.window("tracer");
});

after(async () => {
  await run?.stop();
});

async function poll<T>(get: () => Promise<T>, ok: (v: T) => boolean, ms: number): Promise<T> {
  const deadline = performance.now() + ms;
  for (;;) {
    const v = await get();
    if (ok(v) || performance.now() > deadline) return v;
    await new Promise((r) => setTimeout(r, 10));
  }
}

/** A mark left in a page: still there later only if it is the same page (the same web view). */
function mark(page: Page, value: string): Promise<void> {
  return page.evaluate((v) => {
    (window as unknown as { __mark: string }).__mark = v;
  }, value);
}

function markOf(page: Page): Promise<string | null> {
  return page.evaluate(() => (window as unknown as { __mark?: string }).__mark ?? null).catch(() => null);
}

describe("the main window's life", () => {
  it("shown again before its time, the main window keeps its page", async () => {
    const c = new Checks("life: shown again before its time, the main window keeps its page");
    const main = await run.window("main");
    await mark(main, "first");
    await main.evaluate(() => {
      (window as unknown as { __hiding: number }).__hiding = 0;
      const w = window as unknown as {
        __hiding: number;
        __TAURI_INTERNALS__: { transformCallback: (f: () => void) => number; invoke: (c: string, a: unknown) => Promise<unknown> };
      };
      const handler = w.__TAURI_INTERNALS__.transformCallback(() => w.__hiding++);
      return w.__TAURI_INTERNALS__.invoke("plugin:event|listen", { event: "window-hiding", target: { kind: "Any" }, handler });
    });
    await run.call("post_close", { label: "main" });
    const hidden = await run.until((w) => w.windows.main?.shown === false);
    const told = await poll(() => main.evaluate(() => (window as unknown as { __hiding: number }).__hiding), (n) => n > 0, 2_000 * TIME_FACTOR);
    c.check(
      "SH-WN-05, SH-ST-15: the main window's ✕ hides it; the app keeps running with no window shown (the tracer's page \
still answers)",
      hidden.windows.main?.shown === false && (await run.invoke(tracer, "win_args", { args: {} })) !== undefined,
      hidden.windows.main,
    );
    c.check("T4: the main window's page is told before it hides (window-hiding), to keep its snapshot", told === 1, told);
    const shown = await run.invoke(tracer, "show_main");
    const back = await run.until((w) => w.windows.main?.shown === true && w.active === "main");
    // (past the web view's time: a hide whose time had come would have taken the page by now)
    await new Promise((r) => setTimeout(r, LIFE_MS + 500 * TIME_FACTOR));
    const page = await run.window("main");
    c.check(
      "SH-WN-06: shown again (the tray's Open) within the web view's time, the main window comes to the front with its \
page as it was, and its web view stays",
      shown === "in front" && back.windows.main?.shown === true && (await markOf(page)) === "first" && back.active === "main",
      { shown, main: back.windows.main, active: back.active },
    );
    c.done();
  });

  it("the main window's web view goes a while after it hides, and is made again when it shows", async () => {
    const c = new Checks("life: the main window's web view goes a while after it hides, and is made again");
    const before = await run.window("main");
    await mark(before, "second");
    const t0 = performance.now();
    await run.call("post_close", { label: "main" });
    const gone = await poll(() => run.wins(), (w) => !w.windows.main, LIFE_MS + 5_000 * TIME_FACTOR);
    const after = performance.now() - t0;
    const pageGone = await poll(() => run.isOpen("main"), (open) => !open, 3_000 * TIME_FACTOR);
    c.check(
      "T4, SH-PL-01: the hidden main window and its web view go after their time (1.5 s here, 30 s in the app); the \
app runs on with no main window",
      !gone.windows.main && !pageGone && after >= LIFE_MS - 50 && !!gone.windows.tracer,
      { after: Math.round(after), windows: Object.keys(gone.windows) },
    );
    const log = await run.log();
    c.check(
      "T4: the shell's record says the main web view went, after the window hid",
      log.some((e) => e.event === "main web view goes") && log.some((e) => e.event === "gone" && e.window === "main"),
      log.slice(-12),
    );
    const shown = await run.invoke(tracer, "show_main");
    const page = await run.window("main");
    const w = await run.until((x) => x.windows.main?.shown === true);
    c.check(
      "SH-WN-06, T4: shown again after that, the main window is made again (a new page), hidden until its page is \
ready, then shown",
      shown === "made" && (await markOf(page)) === null && w.windows.main?.shown === true && w.windows.main.shown_without_ready === false,
      { shown, main: w.windows.main },
    );
    c.done();
  });

  it("asked for in the moment its web view goes, the main window shows all the same", async () => {
    const c = new Checks("life: asked for in the moment its web view goes, the main window shows all the same");
    // (the test build holds the moment, so each request comes into it every time)
    const since = async (from: number) => (await run.log()).filter((e) => (e.ms as number) > from);
    const heldAt = async (moment: string) => {
      const from = ((await run.log()).at(-1)?.ms ?? 0) as number;
      await run.invoke(tracer, "hold", { at: moment });
      await run.invoke(tracer, "post_close", { label: "main" });
      await poll(() => since(from), (l) => l.some((e) => e.event === "held"), LIFE_MS + 5_000 * TIME_FACTOR);
      return from;
    };
    await mark(await run.window("main"), "third");
    let from = await heldAt("the main web view may go");
    const first = await run.invoke(tracer, "show_main");
    await run.invoke(tracer, "hold", {});
    // (the hidden window's last step has ended, either way)
    const log = await poll(() => since(from), (l) => l.some((e) => /^main web view (stays|goes)$/.test(e.event)), 5_000 * TIME_FACTOR);
    const w = await run.until((x) => x.windows.main?.shown === true);
    const page = await run.window("main");
    c.check(
      "SH-WN-06: the tray's Open in the last moment before the hidden window's web view goes shows the window, with its \
page as it was",
      first === "in front" && w.windows.main?.shown === true && (await markOf(page)) === "third" && !log.some((e) => e.event === "main web view goes"),
      { first, main: w.windows.main, log },
    );
    from = await heldAt("the main web view goes");
    const asked = run.invoke(tracer, "show_main");
    await poll(() => since(from), (l) => l.some((e) => e.event === "waits for its close"), 1_500);
    await run.invoke(tracer, "hold", {});
    const second = await asked;
    const again = await run.window("main");
    const v = await run.until((x) => x.windows.main?.shown === true);
    c.check(
      "SH-WN-06: an Open once the web view's close is decided waits until the window has gone, then makes it again and \
shows it",
      second === "made" && (await markOf(again)) === null && v.windows.main?.shown === true,
      { second, main: v.windows.main },
    );
    c.done();
  });

  it("the run ends cleanly", async () => {
    const c = new Checks("life: the run ends cleanly");
    endChecks(c, await run.stop());
    c.done();
  });
});
