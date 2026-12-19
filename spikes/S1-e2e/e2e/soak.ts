// The S1 row's "20 runs in a row with no failure": each run a whole start, the scenario (scenario.ts) and a clean end,
// with each run's times; then the totals, and the results as JSON. Exit code 1 when any run failed.
//   node e2e/soak.ts [--runs 20] [--parallel 1] [--case shown|hidden] [--warm] [--out <file.json>]
// Without --warm each run gets a new folder (a new web view data folder), as each e2e file of G5's harness will;
// --warm reuses one folder per worker (a later start of the same copy).

import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { parseArgs } from "node:util";
import { Checks, type Ended, Run, SCRATCH, type StartTimes } from "./harness.ts";
import { endChecks, scenario, type StepTimes } from "./scenario.ts";

const { values: o } = parseArgs({
  options: {
    runs: { type: "string", default: "20" },
    parallel: { type: "string", default: "1" },
    case: { type: "string", default: "shown" },
    warm: { type: "boolean", default: false },
    out: { type: "string" },
  },
});
const runs = Number(o.runs);
const parallel = Number(o.parallel);
if (!(runs >= 1 && parallel >= 1)) throw new Error("--runs and --parallel are whole numbers of at least 1");
const kind = o.case === "hidden" ? "hidden" : "shown";
const stamp = Date.now().toString(36);

interface Result {
  i: number;
  ok: boolean;
  error?: string;
  toPort?: number;
  /** The program's own clock (its `times` command): Tauri's setup, and the main page ready, after its start. */
  program?: { setup_ms: number; ready: { label: string; ms: number }[] };
  start?: StartTimes;
  steps?: StepTimes;
  stop?: number;
  total: number;
  ended?: Ended;
}

async function one(i: number, worker: number): Promise<Result> {
  const t0 = performance.now();
  let run: Run | undefined;
  try {
    run = await Run.start({ run: o.warm ? `soak-warm-${kind}-${worker}` : `soak-${stamp}-${i}`, case: kind });
    const c = new Checks(`soak run ${i}`, true);
    const program = await run.invoke<Result["program"]>(await run.window("main"), "times");
    const steps = await scenario(run, c);
    const t = performance.now();
    const ended = await run.stop();
    const stop = performance.now() - t;
    endChecks(c, ended);
    c.done();
    const total = performance.now() - t0;
    return { i, ok: true, toPort: run.port.ms_to_port, program, start: run.times, steps, stop, total, ended };
  } catch (e) {
    const ended = await run?.stop().catch(() => undefined);
    return { i, ok: false, error: e instanceof Error ? e.message : String(e), total: performance.now() - t0, ended };
  }
}

const sec = (ms?: number) => (ms === undefined ? "  -  " : (ms / 1000).toFixed(2));
const results: Result[] = [];
let next = 1;
await Promise.all(
  Array.from({ length: parallel }, async (_, worker) => {
    while (next <= runs) {
      const i = next++;
      const r = await one(i, worker);
      results.push(r);
      const why = r.error ? `  (${r.error.split("\n")[0]})` : "";
      console.log(
        `run ${String(i).padStart(2)} ${r.ok ? "ok  " : "FAIL"} port ${sec(r.start?.port)} s  connected ${sec(r.start?.connected)} s  ` +
          `ready ${sec(r.start?.ready)} s  Find ${sec(r.steps?.findOpen)} s  Use ${sec(r.steps?.use)} s  end ${sec(r.stop)} s  ` +
          `whole ${sec(r.total)} s${why}`,
      );
    }
  }),
);
results.sort((a, b) => a.i - b.i);

function stat(name: string, pick: (r: Result) => number | undefined): void {
  const v = results
    .filter((r) => r.ok)
    .map(pick)
    .filter((x): x is number => x !== undefined)
    .sort((a, b) => a - b);
  if (!v.length) return;
  const mid = v.length / 2;
  const median = v.length % 2 ? v[Math.floor(mid)] : (v[mid - 1] + v[mid]) / 2;
  console.log(`${name.padEnd(36)} median ${sec(median)} s, fastest ${sec(v[0])} s, slowest ${sec(v[v.length - 1])} s`);
}
stat("program: its start to Tauri's setup", (r) => r.program?.setup_ms);
stat("program: its start to the main page ready", (r) => r.program?.ready.find((x) => x.label === "main")?.ms);
stat("launcher: start to the port", (r) => r.toPort);
stat("start to the port (Node's clock)", (r) => r.start?.port);
stat("start to Playwright connected", (r) => r.start?.connected);
stat("start to the main page ready", (r) => r.start?.ready);
stat("typing in the main window", (r) => r.steps?.type);
stat("a click on Find… to Find ready", (r) => r.steps?.findOpen);
stat("both windows read at once", (r) => r.steps?.both);
stat("typing in Find, rows read", (r) => r.steps?.filter);
stat("Use to the main window told", (r) => r.steps?.use);
stat("Find's page gone", (r) => r.steps?.findGone);
stat("the end (quit, processes gone)", (r) => r.stop);
stat("a whole run", (r) => r.total);
const failed = results.filter((r) => !r.ok).length;
const shape = `${kind}, ${o.warm ? "warm" : "each in a new folder"}, ${parallel} at a time`;
console.log(`${runs} runs (${shape}): ${failed ? `${failed} failed` : "no failure"}`);
const out = o.out ?? join(SCRATCH, `soak-${kind}-${stamp}.json`);
mkdirSync(dirname(out), { recursive: true });
writeFileSync(out, JSON.stringify({ runs, parallel, kind, warm: o.warm, results }, null, 1));
console.log(`results: ${out}`);
process.exit(failed ? 1 : 0);
