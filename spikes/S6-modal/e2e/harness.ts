// Spike S6's e2e harness: S1's (spikes\S1-e2e\e2e\harness.ts) with S6's programs, the test build's own settings
// (--env) and its Windows state (wins). It starts the test build through s6-launch (a Windows desktop of its own, a
// job object, WebView2's debugging port on a free port), connects Playwright to that port, finds each window's page by
// its window label, and ends the run cleanly. Plain-words checks go to the runner's check log
// (AUTOEQSTUDIO_CHECK_LOG) as testkit's do, so rust\check counts and names them.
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
const PROFILE = process.env.S6_PROFILE === "release" ? "release" : "debug";
/** The test build: S6_APP runs the tests on another one (an earlier commit's, to see a check fail without its fix). */
export const APP_EXE = process.env.S6_APP || join(SPIKE, "target", PROFILE, "s6-app.exe");
const LAUNCH_EXE = join(SPIKE, "target", PROFILE, "s6-launch.exe");

/** AUTOEQSTUDIO_TIME_FACTOR (testkit's rule): a finite number of at least 1 makes every wait that many times longer. */
export const TIME_FACTOR = (() => {
  const f = Number(process.env.AUTOEQSTUDIO_TIME_FACTOR);
  return Number.isFinite(f) && f >= 1 ? f : 1;
})();

/** Where each run gets its folder: S6_SCRATCH, else %TEMP%\aeq-s6-e2e. */
export const SCRATCH = process.env.S6_SCRATCH || join(tmpdir(), "aeq-s6-e2e");

/** s6-launch's first line: the test build started and its browser opened the debugging port. */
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

/** s6-launch's last line: how the run ended, and what its watch saw over the whole run. */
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
  /** The test build's own settings: S6_READY_LIMIT_MS, S6_NEVER_READY, S6_WRONG_ORDER. */
  env?: Record<string, string>;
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

/** What Windows says of one window of the test build (its wins command). */
export interface WinState {
  title: string;
  shown: boolean;
  enabled: boolean;
  minimized: boolean;
  maximized: boolean;
  /** The label of its owner ("" for none). */
  owner: string;
  /** Whether Windows gives it a taskbar button (its styles and owner, by Microsoft's rule). */
  taskbar_button: boolean;
  appwindow: boolean;
  toolwindow: boolean;
  /** Whether its title bar has Windows' minimize and maximize buttons (WS_MINIMIZEBOX, WS_MAXIMIZEBOX). */
  minimize_box: boolean;
  maximize_box: boolean;
  /** How many of the app's windows are above it in Windows' order (0: the highest). */
  z: number;
  /** How often it became the active window (WM_ACTIVATE). */
  activations: number;
  /** The keys Windows sent to the window itself while it waited, dropped (none had the keyboard then). */
  keys_dropped: number;
  /** Its inside, and the smallest inside the person can drag its frame to (WM_GETMINMAXINFO), in logical pixels. */
  inner: [number, number];
  smallest_inner: [number, number];
  /** The frame that shows, and the monitor's work area (or the stand-in), in physical pixels. */
  frame: [number, number, number, number];
  area: [number, number, number, number];
  frame_inside_area: boolean;
  scale: number;
  shows: number;
  hides: number;
  first_show_ms: number | null;
  /** The size it opened at and its smallest (logical pixels), as fit_to_screen gave them for its monitor. */
  fit: { open: [number, number]; smallest: [number | null, number | null] } | null;
  created_ms: number | null;
  ready_ms: number | null;
  shown_ms: number | null;
  hidden_at_build: boolean | null;
  shown_without_ready: boolean | null;
}

/** What Windows says of every open window, and of the app's input. */
export interface Wins {
  windows: Record<string, WinState>;
  /** The windows that block the others, the lowest first. */
  stack: string[];
  /** The setting under the pointer in each window's page, as the page told it: [label, Help entry], the latest last. */
  hover: [string, string][];
  /** The window of the app Windows finds under the person's pointer (on a desktop of its own: its stand-in), or "". */
  pointer: string;
  /** The active window's label, and the label of the window whose web view has the keyboard ("" for none). */
  active: string;
  keyboard: string;
  desktop: string;
  input_desktop: string;
}

/** One run of the test build, driven by Playwright. */
export class Run {
  readonly folder: string;
  readonly port: Port;
  readonly browser: Browser;
  readonly context: BrowserContext;
  times: StartTimes = { port: 0, connected: 0, ready: 0 };
  private readonly child: ChildProcessWithoutNullStreams;
  private readonly next: () => Promise<Line>;
  private ended: Ended | undefined;

  private constructor(
    folder: string,
    child: ChildProcessWithoutNullStreams,
    next: () => Promise<Line>,
    port: Port,
    browser: Browser,
  ) {
    this.folder = folder;
    this.child = child;
    this.next = next;
    this.port = port;
    this.browser = browser;
    this.context = browser.contexts()[0];
  }

  static async start(o: StartOptions): Promise<Run> {
    const folder = join(SCRATCH, o.run);
    mkdirSync(folder, { recursive: true });
    const args = ["--app", APP_EXE, "--work", folder];
    for (const [k, v] of Object.entries(o.env ?? {})) args.push("--env", `${k}=${v}`);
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
      const run = new Run(folder, child, next, port, browser);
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

  /** What Windows says of every window (the test build's wins), asked through the main window's page. */
  async wins(): Promise<Wins> {
    return this.invoke(await this.window("main"), "wins");
  }

  /** The test build's log (what it made, closed, asked, activated), each event with its time. */
  async log(): Promise<(Record<string, unknown> & { event: string })[]> {
    return this.invoke(await this.window("main"), "log");
  }

  /** How many pages of a window there are (a second window of the same label would be a second page). */
  async pagesOf(label: string): Promise<number> {
    let n = 0;
    for (const page of this.context.pages()) if ((await pageState(page))?.window === label) n++;
    return n;
  }

  /** A test command of the test build, through the main window's page. */
  async call<T>(command: string, args: Record<string, unknown> = {}): Promise<T> {
    return this.invoke(await this.window("main"), command, args);
  }

  /** Waits until what Windows says meets `ok` (asked every 10 ms, for up to `ms`), and gives it: the last one seen when
   * it never did (the check then says what it was). */
  async until(ok: (w: Wins) => boolean, ms = 5_000 * TIME_FACTOR): Promise<Wins> {
    const deadline = performance.now() + ms;
    for (;;) {
      const w = await this.wins();
      if (ok(w) || performance.now() > deadline) return w;
      await new Promise((r) => setTimeout(r, 10));
    }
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
