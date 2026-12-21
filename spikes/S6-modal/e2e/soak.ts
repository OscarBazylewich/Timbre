// Timed runs of the windows' main path, each a whole start, the path and a clean end: Find over the main window, F1
// in Find (Help over Find), Help's X (Find back in front), Sources over Find and Esc, Esc in Find (the main window back
// in front). Each step is timed from the action to Windows' state that ends it; the moment before Find and Help show
// (the window under them waits with no keyboard) from the test build's own log; then the totals, and the results as
// JSON. Exit code 1 when any run failed.
//   node e2e/soak.ts [--runs 20] [--parallel 1] [--out <file.json>]

import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { parseArgs } from "node:util";
import { Checks, Run, SCRATCH, type StartTimes } from "./harness.ts";
import { VK, closeByX, endChecks, inFront, isInFront, keysReady, openBy, press } from "./steps.ts";

const { values: o } = parseArgs({
  options: {
    runs: { type: "string", default: "20" },
    parallel: { type: "string", default: "1" },
    out: { type: "string" },
  },
});
const runs = Number(o.runs);
const parallel = Number(o.parallel);
if (!(runs >= 1 && parallel >= 1)) throw new Error("--runs and --parallel are whole numbers of at least 1");
const stamp = Date.now().toString(36);

interface Steps {
  /** A click on Find to Find shown in front (activated, with the keyboard). */
  findOpen: number;
  /** F1 posted in Find to Help shown in front, over Find. */
  helpOver: number;
  /** Help's X to Find in front again. */
  helpClosed: number;
  /** A click on Sources to Sources in front; Esc to Find in front again. */
  sourcesOpen: number;
  sourcesClosed: number;
  /** Esc in Find to the main window in front again. */
  findClosed: number;
}

/** From the test build's own log (its clock): a request for a blocking window to the window under it giving up the
 * keyboard (keys before that reach the page that asked, which drops them), and from then to the window shown (keys
 * then go to the waiting window itself, which drops them). Find's first opening, and Help's first making over Find. */
interface Moments {
  findRequestToKeyboardTaken: number;
  findKeyboardTakenToShown: number;
  helpRequestToKeyboardTaken: number;
  helpKeyboardTakenToShown: number;
}

interface Result {
  i: number;
  ok: boolean;
  error?: string;
  start?: StartTimes;
  steps?: Partial<Steps>;
  moments?: Partial<Moments>;
  stop?: number;
  total: number;
}

type Entry = Record<string, unknown> & { event: string; ms: number };

/** The ms of the first log entry of `event` for `window` after `from` ms. */
function at(log: Entry[], event: string, window: string, from: number): number | undefined {
  return log.find((e) => e.event === event && e.window === window && e.ms >= from)?.ms;
}

function moments(log: Entry[]): Partial<Moments> {
  const m: Partial<Moments> = {};
  for (const [asked, under, key] of [["find", "main", "find"], ["help", "find", "help"]] as const) {
    const request = at(log, "request", asked, 0);
    const taken = request === undefined ? undefined : at(log, "keyboard taken", under, request);
    const shown = taken === undefined ? undefined : at(log, "shown", asked, taken);
    if (request !== undefined && taken !== undefined) m[`${key}RequestToKeyboardTaken`] = taken - request;
    if (taken !== undefined && shown !== undefined) m[`${key}KeyboardTakenToShown`] = shown - taken;
  }
  return m;
}

async function timed(steps: Partial<Steps>, name: keyof Steps, work: () => Promise<unknown>): Promise<void> {
  const t = performance.now();
  await work();
  steps[name] = performance.now() - t;
}

async function one(i: number): Promise<Result> {
  const t0 = performance.now();
  let run: Run | undefined;
  const steps: Partial<Steps> = {};
  try {
    run = await Run.start({ run: `soak-${stamp}-${i}` });
    const r = run;
    const c = new Checks(`soak run ${i}`, true);
    const main = await r.window("main");
    let find = main;
    await timed(steps, "findOpen", async () => {
      find = await openBy(r, main, "Find", "find");
      await inFront(r, "find");
    });
    await find.locator("#sure").focus();
    await keysReady(r, find);
    await timed(steps, "helpOver", async () => {
      await press(r, VK.F1);
      const w = await r.until((x) => isInFront(x, "help") && x.windows.help.owner === "find");
      c.check("Help over Find, in front", isInFront(w, "help") && w.windows.help.owner === "find", w);
    });
    await timed(steps, "helpClosed", async () => {
      await closeByX(r, "help");
      const w = await r.until((x) => isInFront(x, "find"));
      c.check("Find in front again", isInFront(w, "find"), w);
    });
    let src = find;
    await timed(steps, "sourcesOpen", async () => {
      src = await openBy(r, find, "Sources", "sources");
      await inFront(r, "sources");
    });
    await keysReady(r, src);
    await timed(steps, "sourcesClosed", async () => {
      await press(r, VK.ESCAPE);
      const w = await r.until((x) => !x.windows.sources && isInFront(x, "find"));
      c.check("Find in front again after Sources", isInFront(w, "find"), w);
    });
    await keysReady(r, find);
    await timed(steps, "findClosed", async () => {
      await press(r, VK.ESCAPE);
      const w = await r.until((x) => !x.windows.find && isInFront(x, "main"));
      c.check("the main window in front again", isInFront(w, "main") && w.windows.main.enabled, w);
    });
    const m = moments(await r.log() as Entry[]);
    const t = performance.now();
    const ended = await r.stop();
    const stop = performance.now() - t;
    endChecks(c, ended);
    c.done();
    return { i, ok: true, start: r.times, steps, moments: m, stop, total: performance.now() - t0 };
  } catch (e) {
    await run?.stop().catch(() => undefined);
    return { i, ok: false, error: e instanceof Error ? e.message : String(e), steps, total: performance.now() - t0 };
  }
}

const sec = (ms?: number) => (ms === undefined ? "  -  " : (ms / 1000).toFixed(2));
const results: Result[] = [];
let next = 1;
await Promise.all(
  Array.from({ length: parallel }, async () => {
    while (next <= runs) {
      const i = next++;
      const r = await one(i);
      results.push(r);
      const why = r.error ? `  (${r.error.split("\n")[0]})` : "";
      console.log(
        `run ${String(i).padStart(2)} ${r.ok ? "ok  " : "FAIL"} ready ${sec(r.start?.ready)} s  Find ${sec(r.steps?.findOpen)} s  ` +
          `Help ${sec(r.steps?.helpOver)} s  back ${sec(r.steps?.helpClosed)} s  end ${sec(r.stop)} s  whole ${sec(r.total)} s${why}`,
      );
    }
  }),
);
results.sort((a, b) => a.i - b.i);

/** The median, fastest and slowest of the runs that passed: in seconds, or in ms (`ms`) for the short moments. */
function stat(name: string, pick: (r: Result) => number | undefined, ms = false): void {
  const v = results
    .filter((r) => r.ok)
    .map(pick)
    .filter((x): x is number => x !== undefined)
    .sort((a, b) => a - b);
  if (!v.length) return;
  const mid = v.length / 2;
  const median = v.length % 2 ? v[Math.floor(mid)] : (v[mid - 1] + v[mid]) / 2;
  const f = (x: number) => (ms ? `${x.toFixed(1)} ms` : `${sec(x)} s`);
  console.log(`${name.padEnd(52)} median ${f(median)}, fastest ${f(v[0])}, slowest ${f(v[v.length - 1])}`);
}
stat("start to the main page ready", (r) => r.start?.ready);
stat("a click on Find to Find in front", (r) => r.steps?.findOpen);
stat("F1 in Find to Help in front, over Find", (r) => r.steps?.helpOver);
stat("Help's X to Find in front again", (r) => r.steps?.helpClosed);
stat("a click on Sources to Sources in front", (r) => r.steps?.sourcesOpen);
stat("Esc in Sources to Find in front again", (r) => r.steps?.sourcesClosed);
stat("Esc in Find to the main window in front", (r) => r.steps?.findClosed);
stat("a request for Find to the main window's keyboard taken", (r) => r.moments?.findRequestToKeyboardTaken, true);
stat("then to Find shown (keys dropped meanwhile)", (r) => r.moments?.findKeyboardTakenToShown, true);
stat("a request for Help (made) to Find's keyboard taken", (r) => r.moments?.helpRequestToKeyboardTaken, true);
stat("then to Help shown (keys dropped meanwhile)", (r) => r.moments?.helpKeyboardTakenToShown, true);
stat("the end (quit, processes gone)", (r) => r.stop);
stat("a whole run", (r) => r.total);
const failed = results.filter((r) => !r.ok).length;
console.log(`${runs} runs (${parallel} at a time): ${failed ? `${failed} failed` : "no failure"}`);
const out = o.out ?? join(SCRATCH, `soak-${stamp}.json`);
mkdirSync(dirname(out), { recursive: true });
writeFileSync(out, JSON.stringify({ runs, parallel, results }, null, 1));
console.log(`results: ${out}`);
process.exit(failed ? 1 : 0);
