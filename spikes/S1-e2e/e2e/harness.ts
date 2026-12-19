// Spike S1's e2e harness, as G5's will be (DECISION.md, "Rules for G5's harness"): it starts the test build through
// s1-launch (a Windows desktop of its own, a job object, WebView2's debugging port on a free port), connects
// Playwright to that port, finds each window's page by its window label, and ends the run cleanly. Plain-words checks
// go to the runner's check log (AUTOEQSTUDIO_CHECK_LOG) as testkit's do, so rust\check counts and names them.
//
// Node 26 runs this TypeScript as it is (types stripped): no build step, no package beyond playwright.

import { type ChildProcessWithoutNullStreams, spawn } from "node:child_process";
import { appendFileSync, mkdirSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { createInterface } from "node:readline";
import { fileURLToPath } from "node:url";
import { type Browser, type BrowserContext, type Page, chromium } from "playwright";

const SPIKE = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const PROFILE = process.env.S1_PROFILE === "release" ? "release" : "debug";
export const APP_EXE = join(SPIKE, "target", PROFILE, "s1-app.exe");
const LAUNCH_EXE = join(SPIKE, "target", PROFILE, "s1-launch.exe");

/** AUTOEQSTUDIO_TIME_FACTOR (testkit's rule): a finite number of at least 1 makes every wait that many times longer. */
export const TIME_FACTOR = (() => {
  const f = Number(process.env.AUTOEQSTUDIO_TIME_FACTOR);
  return Number.isFinite(f) && f >= 1 ? f : 1;
})();

/** Where each run gets its folder: S1_SCRATCH, else %TEMP%\aeq-s1-e2e. */
export const SCRATCH = process.env.S1_SCRATCH || join(tmpdir(), "aeq-s1-e2e");

/** s1-launch's first line: the test build started and its browser opened the debugging port. */
export interface Port {
  event: "port";
  pid: number;
  station: string;
  desktop: string;
  webview2: string;
  /** Windows' error code for input sent from the test desktop: 5 (access denied), or the test build isn't started. */
  input_refused_error: number;
  port: number;
  ws: string;
  ms_to_port: number;
}

/** s1-launch's last line: how the run ended, and what its watch saw over the whole run. */
export interface Ended {
  event: "ended";
  how: string;
  ended_by_itself: boolean;
  exit_code: number | null;
  ms_to_exit: number | null;
  left_at_exit: number;
  ms_all_gone: number | null;
  test_build_gone: boolean;
  processes: number;
  polls: number;
  focus_taken: number;
  focus_classes: string[];
  owner_desktop_windows: number;
  test_desktop_windows: number;
  test_desktop_shown: number;
  /** Each shown window of the run seen on the test desktop: its class and size in pixels. */
  test_desktop_shown_kinds: string[];
  ms_alive: number;
}

export interface StartOptions {
  /** The run's folder name under SCRATCH: the same name again reuses the web view's data (a warm start). */
  run: string;
  /** "shown": the windows show on the test desktop once ready; "hidden": never. */
  case?: "shown" | "hidden";
  /** "own": the program gives the browser its options (Tauri's and --disable-gpu); "none": wry's own. */
  appArgs?: "own" | "none";
  /** More Chromium switches, after the debugging port. */
  browserArgs?: string;
}

/** Milliseconds since the run was asked for: the launcher's port, Playwright connected, the main page ready. */
export interface StartTimes {
  port: number;
  connected: number;
  ready: number;
}

type Line = Record<string, unknown> & { event: string };

function lines(child: ChildProcessWithoutNullStreams): () => Promise<Line> {
  const queue: Line[] = [];
  const waiting: ((l: Line) => void)[] = [];
  let closed = false;
  const reader = createInterface({ input: child.stdout });
  reader.on("line", (text) => {
    let line: Line;
    try {
      line = JSON.parse(text);
    } catch {
      line = { event: "text", text };
    }
    const w = waiting.shift();
    if (w) w(line);
    else queue.push(line);
  });
  reader.on("close", () => {
    closed = true;
    for (const w of waiting.splice(0)) w({ event: "closed" });
  });
  return () => {
    const next = queue.shift();
    if (next) return Promise.resolve(next);
    if (closed) return Promise.resolve({ event: "closed" });
    return new Promise((r) => waiting.push(r));
  };
}

export async function within<T>(what: string, ms: number, work: Promise<T>): Promise<T> {
  let timer: NodeJS.Timeout | undefined;
  const late = new Promise<never>((_, reject) => {
    timer = setTimeout(() => reject(new Error(`${what}: nothing within ${Math.round(ms)} ms`)), ms);
  });
  try {
    return await Promise.race([work, late]);
  } finally {
    clearTimeout(timer);
  }
}

/** What a page says of itself: its window's label, ready, or failed (the page's own words). */
interface PageState {
  window: string | null;
  ready: boolean;
  failed: string | null;
}

async function pageState(page: Page): Promise<PageState | null> {
  return page
    .evaluate(() => {
      const d = document.documentElement.dataset;
      return { window: d.window ?? null, ready: d.ready === "1", failed: d.failed ?? null };
    })
    .catch(() => null);
}

/** One run of the test build, driven by Playwright. */
export class Run {
  readonly folder: string;
  /** "shown" or "hidden", as started. */
  readonly case: "shown" | "hidden";
  readonly port: Port;
  readonly browser: Browser;
  readonly context: BrowserContext;
  times: StartTimes = { port: 0, connected: 0, ready: 0 };
  private readonly child: ChildProcessWithoutNullStreams;
  private readonly next: () => Promise<Line>;
  private ended: Ended | undefined;

  private constructor(
    folder: string,
    shown: "shown" | "hidden",
    child: ChildProcessWithoutNullStreams,
    next: () => Promise<Line>,
    port: Port,
    browser: Browser,
  ) {
    this.folder = folder;
    this.case = shown;
    this.child = child;
    this.next = next;
    this.port = port;
    this.browser = browser;
    this.context = browser.contexts()[0];
  }

  static async start(o: StartOptions): Promise<Run> {
    const folder = join(SCRATCH, o.run);
    mkdirSync(folder, { recursive: true });
    const args = ["--app", APP_EXE, "--work", folder, "--case", o.case ?? "shown", "--app-args", o.appArgs ?? "own"];
    if (o.browserArgs) args.push("--browser-args", o.browserArgs);
    const t0 = performance.now();
    const child = spawn(LAUNCH_EXE, args, { stdio: ["pipe", "pipe", "inherit"], windowsHide: true });
    const next = lines(child);
    let browser: Browser | undefined;
    try {
      const first = await within("the launcher's first line", 60_000 * TIME_FACTOR, next());
      if (first.event !== "port") throw new Error(`the test build didn't start: ${JSON.stringify(first)}`);
      const port = first as unknown as Port;
      const tPort = performance.now() - t0;
      // noDefaults: the pages keep what the program and Windows give them (without it Playwright makes every page
      // light, whatever Windows' app mode is: measured); a test asks for light or dark itself. Playwright's leftovers
      // go in the run's folder, not in TEMP.
      browser = await chromium.connectOverCDP(port.ws, {
        noDefaults: true,
        artifactsDir: join(folder, "playwright"),
        timeout: 30_000 * TIME_FACTOR,
      });
      const tConnected = performance.now() - t0;
      const run = new Run(folder, o.case ?? "shown", child, next, port, browser);
      await run.window("main");
      run.times = { port: tPort, connected: tConnected, ready: performance.now() - t0 };
      return run;
    } catch (e) {
      // (the launcher closes the job when its input ends: nothing of this run stays)
      await browser?.close().catch(() => {});
      child.stdin.end();
      throw e;
    }
  }

  /** The page of a window, once it says ready: found by its window label (every window loads the same page). */
  async window(label: string, ms = 20_000 * TIME_FACTOR): Promise<Page> {
    const deadline = performance.now() + ms;
    for (;;) {
      for (const page of this.context.pages()) {
        const s = await pageState(page);
        if (s?.window !== label) continue;
        if (s.failed) throw new Error(`the ${label} window's page failed: ${s.failed}`);
        if (s.ready) {
          page.setDefaultTimeout(5_000 * TIME_FACTOR);
          return page;
        }
      }
      if (performance.now() > deadline) throw new Error(`no ready page for the window "${label}" within ${ms} ms`);
      // (a page's own state can't call Node: asked again every 15 ms, by the DevTools protocol, which works in a
      // window that isn't shown too)
      await new Promise((r) => setTimeout(r, 15));
    }
  }

  /** Whether a window's page is still there (a closed window's page goes). */
  async isOpen(label: string): Promise<boolean> {
    for (const page of this.context.pages()) if ((await pageState(page))?.window === label) return true;
    return false;
  }

  /** A command of the test build, called from a page, as the page itself calls it. */
  async invoke<T>(page: Page, command: string, args: Record<string, unknown> = {}): Promise<T> {
    return page.evaluate(
      ([c, a]) => (window as unknown as { __TAURI__: { core: { invoke: (c: string, a: unknown) => Promise<unknown> } } })
        .__TAURI__.core.invoke(c as string, a),
      [command, args] as const,
    ) as Promise<T>;
  }

  /** What Windows says of a window (the test build's win_info), asked through the main window's page. */
  async winInfo(label: string): Promise<Record<string, any>> {
    return this.invoke(await this.window("main"), "win_info", { label });
  }

  /** Ends the run: the test build is asked to quit, Playwright lets go, the launcher ends what is left and says what
   * it saw. Safe to call twice. */
  async stop(): Promise<Ended> {
    if (this.ended) return this.ended;
    const page = this.context.pages()[0];
    // (not waited for: the page goes with the program)
    await page
      ?.evaluate(() => {
        void (window as unknown as { __TAURI__: { core: { invoke: (c: string) => Promise<unknown> } } }).__TAURI__.core.invoke(
          "quit",
        );
      })
      .catch(() => {});
    await this.browser.close().catch(() => {});
    this.child.stdin.end("stop\n");
    let last: Line;
    try {
      last = await within("the launcher's last line", 30_000 * TIME_FACTOR, this.next());
    } catch (e) {
      // (its job closes with it: nothing of the run stays)
      this.child.kill();
      throw e;
    }
    if (last.event !== "ended") throw new Error(`the launcher ended without its report: ${JSON.stringify(last)}`);
    this.ended = last as unknown as Ended;
    return this.ended;
  }
}

/** One line: line breaks shown as ⏎, at most 300 characters (testkit's short()). */
function short(detail: unknown): string {
  const text = typeof detail === "string" ? detail : JSON.stringify(detail) ?? String(detail);
  const one = text
    .split(/\r?\n/)
    .map((l) => l.trim())
    .filter(Boolean)
    .join(" ⏎ ");
  return [...one].length <= 300 ? one : `${[...one].slice(0, 299).join("")}…`;
}

/** Plain-words checks, as testkit's: each prints "ok   name" or "FAIL name  (detail)"; a failed one doesn't stop the
 * test, which fails at done() naming every failed check. With AUTOEQSTUDIO_CHECK_LOG set, each adds one JSON line to
 * that file ({"event": "check", "test", "name", "ok", "detail"}), from which rust\check builds its summary. */
export class Checks {
  private readonly failed: string[] = [];
  private readonly test: string;
  private readonly quiet: boolean;
  /** quiet: only failed checks are printed (the soak's many runs). */
  constructor(test: string, quiet = false) {
    this.test = test;
    this.quiet = quiet;
  }

  check(name: string, ok: boolean, detail: unknown = ""): boolean {
    const d = ok ? "" : short(detail);
    if (!ok || !this.quiet) console.log(ok ? `ok   ${name}` : `FAIL ${name}  (${d})`);
    if (!ok) this.failed.push(name);
    const log = process.env.AUTOEQSTUDIO_CHECK_LOG;
    if (log) {
      mkdirSync(dirname(log), { recursive: true });
      appendFileSync(log, `${JSON.stringify({ event: "check", test: this.test, name, ok, detail: d })}\n`);
    }
    return ok;
  }

  done(): void {
    if (this.failed.length) throw new Error(`${this.failed.length} check(s) failed: ${this.failed.join("; ")}`);
  }
}
