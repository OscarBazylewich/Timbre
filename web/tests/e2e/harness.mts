// The e2e tests' harness (spikes\S1-e2e\DECISION.md, "Rules for G5's harness"): each test file starts one test build
// of the app through rust\app's launcher (cargo build --example e2e_launch): a copy of the app with test-build.txt in a
// session folder of its own in TEMP, every folder the app uses inside it, on a Windows desktop of its own (never the
// owner's screen), in a job object (nothing outlives the run), with WebView2's debugging port on 127.0.0.1. Files share
// nothing, and the tests of one file share its copy: nothing is reset between them, so each goes on from what the one
// before left (TS-B29). A test that needs the app as new starts a Run of its own. Playwright connects to that port and
// finds each window's page by its label (html[data-window], set by the app's ready script); the app's own commands and
// the test build's are called from a page as the page calls them. Plain-words checks go to the runner's check log
// (AUTOEQSTUDIO_CHECK_LOG) as testkit's do, so rust\check counts and names them.
//
// Node runs this TypeScript as it is (types stripped): no syntax that needs compiling. The test build and the
// launcher are built by build.mts before the tests (npm run e2e).

import { type ChildProcessWithoutNullStreams, spawn } from "node:child_process";
import {
  appendFileSync,
  closeSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  realpathSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { createInterface } from "node:readline";
import { fileURLToPath } from "node:url";
import { type Browser, type BrowserContext, type Page, chromium } from "playwright";
import { holdOwner } from "./sweep.mts";

export const WEB = resolve(dirname(fileURLToPath(import.meta.url)), "..", "..");
export const RUST = resolve(WEB, "..", "rust");
/** The test build is a copy of this exe (built with the page in it: --features custom-protocol). */
export const APP_EXE = join(RUST, "target", "debug", "autoeq-studio.exe");
export const LAUNCH_EXE = join(RUST, "target", "debug", "examples", "e2e_launch.exe");

/** AUTOEQSTUDIO_TIME_FACTOR (testkit's rule): a finite number of at least 1 makes every wait that many times longer. */
export const TIME_FACTOR = (() => {
  const f = Number(process.env.AUTOEQSTUDIO_TIME_FACTOR);
  return Number.isFinite(f) && f >= 1 ? f : 1;
})();

/** Whether a run's session folder is kept after it (as testkit's sessions: delete it yourself when done). */
const KEEP = process.env.AUTOEQSTUDIO_KEEP_TEST_FOLDER === "1";

/** The launcher's first line. */
export interface First {
  event: "port" | "started" | "exited" | "failed";
  pid?: number;
  desktop?: string;
  webview2?: string;
  /** Windows' error code for input sent from the test desktop: 5 (access denied), or the test build isn't started. */
  input_refused_error?: number;
  ws?: string;
  ms_to_port?: number;
  exit_code?: number | null;
  why?: string;
}

/** The launcher's last line: how the run ended, and what its watch saw over the whole run. */
export interface Ended {
  event: "ended";
  how: string;
  ended_by_itself: boolean;
  exit_code: number | null;
  ms_to_exit: number | null;
  ms_all_gone: number | null;
  /** The programs that outlasted the test build past the launcher's limit (ms_all_gone null): each with what it is for
   * (its command line's --type), what started it and its age. */
  left: string[];
  /** The programs that ended after the end was asked for, and how many ms after. */
  went: [string, number][];
  test_build_gone: boolean;
  processes: number;
  polls: number;
  /** How often the owner's foreground window was one of the run's (never, else the owner's focus was taken). */
  focus_taken: number;
  /** The most windows of the run on the owner's desktop at once (none, else something showed there). */
  owner_desktop_windows: number;
  test_desktop_shown: number;
  test_desktop_shown_kinds: string[];
  ms_alive: number;
}

/** The launcher's measure: the run's processes (the app and WebView2's) and windows shown, and the app's private
 * bytes, working set and private working set (Task Manager's "Memory"), in bytes. */
export interface Measure {
  event: "measure";
  processes: number;
  /** Those processes, each with what it is for (its --type), what started it and its age. */
  programs: string[];
  /** The run's windows shown on its desktop now, each its class and size ("Class 1200x760"). */
  shown: string[];
  private: number | null;
  working_set: number | null;
  private_working_set: number | null;
  alive: boolean;
}

export interface StartOptions {
  /** The test build's own settings: AUTOEQSTUDIO_READY_LIMIT_MS, AUTOEQSTUDIO_WEBVIEW_LIFE_MS,
   * AUTOEQSTUDIO_FAIL_AT_START. */
  env?: Record<string, string>;
  /** The app's options: --tray, --restarted. */
  args?: string[];
  /** A test copy rather than the test build: no test-build.txt, so the app runs as the released one does (no test
   * commands, no debugging port: only the launcher's measures and the app's log tell of it). */
  testCopy?: boolean;
  /** As on a PC without WebView2. */
  noWebview2?: boolean;
  /** Files put in the session before the start, by their path in it ("studio\\data\\settings.json"). */
  files?: Record<string, string>;
  /** Puts more in the session before the start: files of bytes, or with a time of their own (takeover\left.mts). */
  place?: (session: string) => void;
  /** AutoEQ Studio 1.7.17 beside the test build, for old() and beginOld(): the Python that runs it, and the place of its
   * start.py in the session (`place` puts it there). */
  old?: { python: string; start: string };
}

/** How the app started once more in a run ended (null: it still ran after 30 s). */
export interface Ran {
  event: "ran";
  exit_code: number | null;
  ms: number;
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
  let timer: ReturnType<typeof setTimeout> | undefined;
  const late = new Promise<never>((_, reject) => {
    timer = setTimeout(() => reject(new Error(`${what}: nothing within ${Math.round(ms)} ms`)), ms);
  });
  try {
    return await Promise.race([work, late]);
  } finally {
    clearTimeout(timer);
  }
}

/** What a page says of itself: its window's label, ready, or failed (Rust's words). */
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
  taskbar_button: boolean;
  appwindow: boolean;
  toolwindow: boolean;
  minimize_box: boolean;
  maximize_box: boolean;
  z: number;
  inner: [number, number];
  smallest_inner: [number, number];
  frame: [number, number, number, number];
  area: [number, number, number, number] | null;
  frame_inside_area: boolean;
  scale: number;
  shows: number;
  hides: number;
  activations: number;
  keys_dropped: number;
  fit: { open: [number, number]; smallest: [number | null, number | null] } | null;
  ready_ms: number | null;
  shown_ms: number | null;
  shown_without_ready: boolean | null;
}

/** What Windows says of every open window, and of the app's input. */
export interface Wins {
  windows: Record<string, WinState>;
  stack: string[];
  hover: [string, string][];
  pointer: string;
  active: string;
  keyboard: string;
  desktop: string;
  input_desktop: string;
}

type Invoke = (cmd: string, args?: unknown) => Promise<unknown>;

/** One run of the test build. */
export class Run {
  readonly session: string;
  readonly first: First;
  readonly browser: Browser | undefined;
  readonly context: BrowserContext | undefined;
  /** Milliseconds from asking for the run to the main page ready (or to the launcher's first line, with no window). */
  startMs = 0;
  private readonly child: ChildProcessWithoutNullStreams;
  private readonly next: () => Promise<Line>;
  /** owner.lock, held while the run lasts (sweep.mts): no other run's sweep takes the session folder. */
  private lock: number | undefined;
  private ended: Ended | undefined;

  private constructor(
    session: string,
    lock: number,
    child: ChildProcessWithoutNullStreams,
    next: () => Promise<Line>,
    first: First,
    browser: Browser | undefined,
  ) {
    this.session = session;
    this.lock = lock;
    this.child = child;
    this.next = next;
    this.first = first;
    this.browser = browser;
    this.context = browser?.contexts()[0];
  }

  /** A test build started in a new session folder. With a window, once its main page is ready. */
  static async start(o: StartOptions = {}): Promise<Run> {
    if (!existsSync(APP_EXE) || !existsSync(LAUNCH_EXE)) {
      throw new Error("the test build isn't built: npm run e2e builds it (tests\\e2e\\build.mts)");
    }
    // (spelled the long way, as the app spells its places: TEMP is often written short, C:\Users\LONGNA~1)
    const session = realpathSync.native(mkdtempSync(join(tmpdir(), "aeq-e2e-")));
    const lock = holdOwner(session, KEEP);
    for (const [path, text] of Object.entries(o.files ?? {})) {
      const at = join(session, path);
      if (!inside(at, session)) throw new Error(`${path} is outside the session`);
      mkdirSync(dirname(at), { recursive: true });
      writeFileSync(at, text);
    }
    o.place?.(session);
    const args = ["--app", APP_EXE, "--session", session];
    for (const [k, v] of Object.entries(o.env ?? {})) args.push("--env", `${k}=${v}`);
    for (const a of o.args ?? []) args.push("--arg", a);
    if (o.testCopy) args.push("--test-copy");
    if (o.old) args.push("--old", o.old.python, join(session, o.old.start));
    if (o.noWebview2) args.push("--no-webview2");
    // (the launcher's own write guard follows AUTOEQSTUDIO_TEST_ROOTS: a run's session is its own)
    const env = { ...process.env };
    delete env.AUTOEQSTUDIO_TEST_ROOTS;
    const t0 = performance.now();
    const child = spawn(LAUNCH_EXE, args, { stdio: ["pipe", "pipe", "inherit"], windowsHide: true, env });
    const next = lines(child);
    let browser: Browser | undefined;
    try {
      const first = (await within("the launcher's first line", 90_000 * TIME_FACTOR, next())) as unknown as First;
      if (first.event === "failed" || first.event === "closed") {
        throw new Error(`the test build didn't start: ${JSON.stringify(first)}`);
      }
      if (first.event === "port" && first.ws) {
        // noDefaults: the pages keep what the program and Windows give them (else Playwright makes every page light:
        // S1); Playwright's leftovers go in the session, not in TEMP.
        browser = await chromium.connectOverCDP(first.ws, {
          noDefaults: true,
          artifactsDir: join(session, "playwright"),
          timeout: 30_000 * TIME_FACTOR,
        });
        // (with noDefaults Playwright leaves the browser's downloads as they are: a page's download would go to your
        // Downloads, S1; the app downloads through Rust, never through a page)
        const cdp = await browser.newBrowserCDPSession();
        await cdp.send("Browser.setDownloadBehavior", { behavior: "deny" });
      }
      const run = new Run(session, lock, child, next, first, browser);
      if (browser) await run.window("main");
      run.startMs = performance.now() - t0;
      return run;
    } catch (e) {
      await browser?.close().catch(() => {});
      child.stdin.end("end\n");
      // (the session folder goes with the next e2e run's sweep, once the launcher has ended too)
      closeSync(lock);
      throw e;
    }
  }

  /** The page of a window, once it says ready: found by its window label (every window loads the same page). */
  async window(label: string, ms = 20_000 * TIME_FACTOR): Promise<Page> {
    const deadline = performance.now() + ms;
    for (;;) {
      for (const page of this.context?.pages() ?? []) {
        const s = await pageState(page);
        if (s?.window !== label) continue;
        if (s.failed) throw new Error(`the ${label} window's page failed: ${s.failed}`);
        if (s.ready) {
          page.setDefaultTimeout(5_000 * TIME_FACTOR);
          return page;
        }
      }
      if (performance.now() > deadline) throw new Error(`no ready page for the window "${label}" within ${ms} ms`);
      // (a page's own state can't call Node: asked again every 15 ms by the DevTools protocol, which works in a window
      // that isn't shown too)
      await new Promise((r) => setTimeout(r, 15));
    }
  }

  /** Whether a window's page is there (a window that went takes its page away). */
  async isOpen(label: string): Promise<boolean> {
    for (const page of this.context?.pages() ?? []) if ((await pageState(page))?.window === label) return true;
    return false;
  }

  /** A command called from a page, as the page itself calls it (Tauri's own invoke: the page's call() sends
   * `{ args }`; the test build's commands take their parts by name). */
  async invoke<T>(page: Page, command: string, args: Record<string, unknown> = {}): Promise<T> {
    return page.evaluate(
      ([c, a]) =>
        (window as unknown as { __TAURI_INTERNALS__: { invoke: Invoke } }).__TAURI_INTERNALS__.invoke(c as string, a),
      [command, args] as const,
    ) as Promise<T>;
  }

  /** A command called from a page and not waited for (a window closing itself: its page goes before any answer). */
  async fire(page: Page, command: string, args: Record<string, unknown> = {}): Promise<void> {
    await page.evaluate(
      ([c, a]) => {
        void (window as unknown as { __TAURI_INTERNALS__: { invoke: Invoke } }).__TAURI_INTERNALS__
          .invoke(c as string, a)
          .catch(() => {});
      },
      [command, args] as const,
    );
  }

  /** A command called from a page: its answer as { ok } or its error as { error }, as the page gets them. */
  async attempt(page: Page, command: string, args: Record<string, unknown> = {}): Promise<{ ok?: unknown; error?: unknown }> {
    return page.evaluate(
      ([c, a]) =>
        (window as unknown as { __TAURI_INTERNALS__: { invoke: Invoke } }).__TAURI_INTERNALS__.invoke(c as string, a).then(
          (ok) => ({ ok }),
          (error) => ({ error }),
        ),
      [command, args] as const,
    );
  }

  /** A test build's command, from a page that is there (the next one when a page goes while it asks: the main window
   * whose web view goes, say). */
  async call<T>(command: string, args: Record<string, unknown> = {}): Promise<T> {
    let gone: unknown;
    for (const page of this.context?.pages() ?? []) {
      if (page.isClosed()) continue;
      try {
        return await this.invoke<T>(page, command, args);
      } catch (e) {
        if (!String(e).includes("has been closed")) throw e;
        gone = e;
      }
    }
    throw gone ?? new Error(`no page to call ${command} from`);
  }

  /** What Windows says of every window (the test build's wins). */
  wins(): Promise<Wins> {
    return this.call("wins");
  }

  /** The shell's own record (each request, window made, shown, closed…), each with its time. */
  log(): Promise<(Record<string, unknown> & { event: string })[]> {
    return this.call("log");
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

  /** The app's log (app.log in the session's data folder): its lines, each without its time stamp. */
  appLog(): string[] {
    const path = join(this.session, "studio", "data", "app.log");
    if (!existsSync(path)) return [];
    return readFileSync(path, "utf8")
      .split(/\r?\n/)
      .filter(Boolean)
      .map((l) => l.replace(/^\d{4}-\d\d-\d\d \d\d:\d\d:\d\d {2}/, ""));
  }

  /** Waits until the app's log has a line that `ok` takes (looked at every 20 ms), or `ms` passed. */
  async logLine(ok: (line: string) => boolean, ms = 10_000 * TIME_FACTOR): Promise<string | undefined> {
    const deadline = performance.now() + ms;
    for (;;) {
      const found = this.appLog().find(ok);
      if (found !== undefined || performance.now() > deadline) return found;
      await new Promise((r) => setTimeout(r, 20));
    }
  }

  /** The run's processes and the test build's memory, measured by the launcher from outside. */
  async measure(): Promise<Measure> {
    this.child.stdin.write("measure\n");
    const line = await within("the launcher's measure", 10_000 * TIME_FACTOR, this.next());
    if (line.event !== "measure") throw new Error(`the launcher said ${JSON.stringify(line)}`);
    return line as unknown as Measure;
  }

  /** The app started once more in this run's session, and how it ended: a second start, --quit, --uninstall. */
  again(...options: string[]): Promise<Ran> {
    return this.ran("run", options);
  }

  /** 1.7.17 (StartOptions.old) started in this run's session, and how it ended: a second start, --quit. */
  old(...options: string[]): Promise<Ran> {
    return this.ran("run-old", options);
  }

  private async ran(how: string, options: string[]): Promise<Ran> {
    const line = await this.tell([how, ...options].join(" "), 40_000);
    if (line.event !== "ran") throw new Error(`the launcher said ${JSON.stringify(line)}`);
    return line as unknown as Ran;
  }

  /** The app started once more in this run's session, to stay (--restarted): its process id. begun() says how it is. */
  begin(...options: string[]): Promise<number> {
    return this.beganAs("begin", options);
  }

  /** 1.7.17 (StartOptions.old) started in this run's session, to stay: its process id. begun() says how it is. */
  beginOld(...options: string[]): Promise<number> {
    return this.beganAs("begin-old", options);
  }

  private async beganAs(how: string, options: string[]): Promise<number> {
    const line = await this.tell([how, ...options].join(" "), 10_000);
    if (line.event !== "begun") throw new Error(`the launcher said ${JSON.stringify(line)}`);
    return line.pid as number;
  }

  /** The exit code of the app started with begin() or beginOld(); null while it runs. */
  async begun(): Promise<number | null> {
    return (await this.tell("begun", 10_000)).exit_code as number | null;
  }

  private tell(line: string, ms: number): Promise<Line> {
    this.child.stdin.write(`${line}\n`);
    return within(`the launcher's answer to "${line}"`, ms * TIME_FACTOR, this.next());
  }

  /** Ends the run: the app is asked to quit (its own quit, through a page), Playwright lets go, the launcher ends
   * what is left and says what it saw; with no page, the launcher ends the run with the job. The session folder goes
   * (kept with AUTOEQSTUDIO_KEEP_TEST_FOLDER=1; a run that never gets here leaves it to the next run's sweep,
   * sweep.mts). Safe to call twice. `quits`: the app is quitting already (a restart, --uninstall), so it is only
   * waited for: its pages may be gone, and the run would end at once, before the app has. `then`: what to do with the
   * session once the app has ended, before the folder goes. */
  async stop(quits = false, then?: () => void): Promise<Ended> {
    if (this.ended) return this.ended;
    const page = quits ? undefined : this.context?.pages()[0];
    // (not waited for: the page goes with the program)
    const asked = page
      ? await page
          .evaluate(() => {
            void (window as unknown as { __TAURI_INTERNALS__: { invoke: Invoke } }).__TAURI_INTERNALS__
              .invoke("quit")
              .catch(() => {});
          })
          .then(() => true, () => false)
      : quits;
    await this.browser?.close().catch(() => {});
    this.child.stdin.end(asked ? "stop\n" : "end\n");
    let last: Line;
    try {
      last = await within("the launcher's last line", 60_000 * TIME_FACTOR, this.next());
      then?.();
    } catch (e) {
      // (its job closes with it: nothing of the run stays)
      this.child.kill();
      throw e;
    } finally {
      this.dropSession();
    }
    if (last.event !== "ended") throw new Error(`the launcher ended without its report: ${JSON.stringify(last)}`);
    this.ended = last as unknown as Ended;
    return this.ended;
  }

  private dropSession(): void {
    if (this.lock !== undefined) closeSync(this.lock);
    this.lock = undefined;
    if (KEEP) {
      console.log(`The run's folder is kept (AUTOEQSTUDIO_KEEP_TEST_FOLDER=1; delete it yourself): ${this.session}`);
      return;
    }
    // (the web view's processes may hold their files for a moment after they end)
    rmSync(this.session, { recursive: true, force: true, maxRetries: 20, retryDelay: 100 });
  }
}

/** Listens in a page for an event from Rust (Tauri's own event channel, as the page's on() does), keeping each payload
 * in window.__events[name]. */
export async function listen(page: Page, name: string): Promise<void> {
  await page.evaluate(async (event) => {
    type Internals = {
      transformCallback: (f: (e: { payload: unknown }) => void) => number;
      invoke: (cmd: string, args: unknown) => Promise<unknown>;
    };
    const w = window as unknown as { __TAURI_INTERNALS__: Internals; __events?: Record<string, unknown[]> };
    const events = (w.__events ??= {});
    events[event] = [];
    const handler = w.__TAURI_INTERNALS__.transformCallback((e) => events[event].push(e.payload));
    await w.__TAURI_INTERNALS__.invoke("plugin:event|listen", { event, target: { kind: "Any" }, handler });
  }, name);
}

/** What listen() kept of an event so far. */
export function heard(page: Page, name: string): Promise<unknown[]> {
  return page.evaluate((n) => (window as unknown as { __events: Record<string, unknown[]> }).__events[n] ?? [], name);
}

/** Whether a path is inside a folder (Windows: any case, either slash). */
export function inside(path: string, folder: string): boolean {
  const norm = (p: string) => resolve(p).replaceAll("/", "\\").toLowerCase().replace(/\\+$/, "");
  return norm(path) === norm(folder) || norm(path).startsWith(`${norm(folder)}\\`);
}

/** One line: line breaks shown as ⏎, at most 300 characters (testkit's short()). */
function short(detail: unknown): string {
  const text = typeof detail === "string" ? detail : (JSON.stringify(detail) ?? String(detail));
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
  constructor(test: string) {
    this.test = test;
  }

  check(name: string, ok: boolean, detail: unknown = ""): boolean {
    const d = ok ? "" : short(detail);
    console.log(ok ? `ok   ${name}` : `FAIL ${name}  (${d})`);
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

/** The checks of a run's end (S1's): the test build ended by itself when asked, every process of the run went, and
 * nothing of it ever reached the owner's screen or focus.
 *
 * The web view's processes go by themselves within about 0.2 s of the app. They have threads of a low priority, which
 * get no time while other programs keep every processor busy: they then stay for many seconds (measured 2026-12-21: up
 * to 18 s, whether or not the app closes its web views first). So rust\check runs the e2e tests with nothing beside
 * them. */
export function endChecks(c: Checks, end: Ended, byItself = true): void {
  if (byItself) {
    c.check(
      "e2e: the test build ends by itself when the app's own quit is asked for (exit code 0), and its web view's \
processes go with it",
      end.ended_by_itself && end.exit_code === 0 && end.ms_all_gone !== null && end.test_build_gone,
      // (what is left first: a check's detail is cut after 300 characters)
      { left: end.left, how: end.how, exit_code: end.exit_code, ms_to_exit: end.ms_to_exit, went: end.went },
    );
  }
  c.check(
    "e2e: nothing of the test build ever showed on the owner's desktop or took the owner's focus",
    end.owner_desktop_windows === 0 && end.focus_taken === 0 && end.polls > 0,
    end,
  );
}
