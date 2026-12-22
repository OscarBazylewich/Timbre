// One copy at a time, and the installer's and the restart's starts (SH-ST-03, 09, 20, 21): a second start shows the
// running copy and ends, --quit and --uninstall make the running copy quit, --restarted waits for it; and Exit in the
// tray's menu. Ported from tests\app\test_start.py (names kept). Each run's later starts are in its own session,
// desktop and job.

import { existsSync, readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { after, describe, it } from "node:test";
import { Checks, Run, TIME_FACTOR, endChecks } from "./harness.mts";

const runs: Run[] = [];

async function start(...o: Parameters<typeof Run.start>): Promise<Run> {
  const run = await Run.start(...o);
  runs.push(run);
  return run;
}

after(async () => {
  for (const r of runs) await r.stop();
});

const STARTED = /^AutoEQ Studio .+ started \(/;

/** The start lines of app.log and of the one before it (a start makes a new log once the copy before has let go). */
function starts(run: Run): number {
  const old = join(run.session, "studio", "data", "app.log.old");
  const before = existsSync(old) ? readFileSync(old, "utf8").split(/\r?\n/).map((l) => l.replace(/^\S+ \S+ {2}/, "")) : [];
  return [...before, ...run.appLog()].filter((l) => STARTED.test(l)).length;
}

async function poll<T>(get: () => T | Promise<T>, ok: (v: T) => boolean, ms = 20_000 * TIME_FACTOR): Promise<T> {
  const deadline = performance.now() + ms;
  for (;;) {
    const v = await get();
    if (ok(v) || performance.now() > deadline) return v;
    await new Promise((r) => setTimeout(r, 20));
  }
}

/** What Equalizer APO's stand-in folder holds of AutoEQ Studio's own, by file. */
function apoFiles(run: Run): Record<string, string> {
  const folder = join(run.session, "apo", "config", "AutoEQ Studio");
  const files = readdirSync(folder, { withFileTypes: true }).filter((f) => f.isFile());
  return Object.fromEntries(files.map((f) => [f.name, readFileSync(join(folder, f.name), "utf8")]));
}

describe("one copy at a time", () => {
  it("a second start shows the running copy and ends; --uninstall ends it", async () => {
    const c = new Checks("copies: a second start shows the running copy and ends; --uninstall ends it");
    const run = await start({
      files: {
        "studio\\data\\settings.json": JSON.stringify({
          profiles: { p1: { name: "Test EQ", file: "Test EQ.txt" } },
          devices: { "Headset|EarPods": { name: "Headset", conn: "EarPods", profiles: ["p1"], active: "p1" } },
        }),
        "apo\\config\\config.txt": "Preamp: 0 dB\r\nInclude: AutoEQ Studio\\switcher.txt\r\n",
        "apo\\config\\AutoEQ Studio\\profiles\\Test EQ.txt": "Preamp: -3 dB\r\nFilter 1: ON PK Fc 1000 Hz Gain 3 dB Q 1\r\n",
      },
    });
    await run.call("stand_in_devices", { devices: [["{5}", "Headset", "EarPods"]], playing: "{5}" });
    await run.call("poll_now");
    await run.call("post_close", { label: "main" });
    await run.until((w) => w.windows.main?.shown === false);
    const second = await run.again();
    const w = await run.until((x) => x.windows.main?.shown === true);
    c.check(
      "one copy: starting it again shows the running one and ends; the first keeps running (review 2)",
      second.exit_code === 0 && w.windows.main?.shown === true && starts(run) === 1,
      { second, main: w.windows.main, starts: starts(run) },
    );
    const on = apoFiles(run);
    await run.call("hotkey", { which: "onoff" });
    const off = apoFiles(run);
    const out = await run.again("--uninstall");
    const left = apoFiles(run);
    c.check(
      "SH-ST-21: a quit turns an EQ that is off to compare back on in Equalizer APO's files",
      JSON.stringify(off) !== JSON.stringify(on) && JSON.stringify(left) === JSON.stringify(on),
      { on, off, left },
    );
    const config = readFileSync(join(run.session, "apo", "config", "config.txt"), "utf8");
    const log = readFileSync(join(run.session, "studio", "data", "app.log"), "utf8").split(/\r?\n/).filter(Boolean);
    const unstamped = log.filter((l) => !/^\d{4}-\d\d-\d\d \d\d:\d\d:\d\d {2}/.test(l));
    const end = await run.stop(true);
    c.check(
      "installer: --uninstall makes the running copy quit and takes AutoEQ Studio out of APO's config.txt; the log's every line has its date and time",
      out.exit_code === 0 &&
        end.ended_by_itself &&
        end.exit_code === 0 &&
        config.startsWith("Preamp: 0 dB") &&
        !config.includes("AutoEQ Studio") &&
        log.length > 0 &&
        unstamped.length === 0,
      { out, end, config, unstamped },
    );
    endChecks(c, end);
    c.done();
  });

  it("a page that hangs doesn't hold up a quit, and a restart doesn't ask it", async () => {
    const c = new Checks("copies: a page that hangs doesn't hold up a quit, and a restart doesn't ask it");
    const WAITED = "The quit didn't wait longer for the page's saves";
    const hang = async (run: Run) => {
      const main = await run.window("main");
      await main.evaluate((ms) => {
        setTimeout(() => {
          for (const end = performance.now() + ms; performance.now() < end; );
        }, 0);
      }, 15_000 * TIME_FACTOR);
    };
    const quits = await start();
    await hang(quits);
    const out = await quits.again("--quit");
    const said = quits.appLog();
    c.check(
      "SW-180: a quit asks the page to end its saves and waits a second for one that hangs, then ends",
      out.exit_code === 0 && out.ms > 900 && out.ms < 10_000 * TIME_FACTOR && said.includes(WAITED),
      { out, said },
    );
    endChecks(c, await quits.stop(true));
    const restarts = await start();
    await hang(restarts);
    await restarts.call("restart");
    await restarts.logLine((l) => l === "AutoEQ Studio ended");
    c.check(
      "SH-ST-20: a restart doesn't ask the page to save: the settings on disk aren't this copy's any more",
      !restarts.appLog().includes(WAITED),
      restarts.appLog(),
    );
    endChecks(c, await restarts.stop(true));
    c.done();
  });

  it("Exit AutoEQ Studio in the tray's menu ends the app", async () => {
    const c = new Checks("copies: Exit AutoEQ Studio in the tray's menu ends the app");
    const run = await start();
    const { menu } = await run.call<{ menu: { text: string }[] }>("stand_ins");
    await run.fire(await run.window("main"), "tray", { item: "exit" });
    const end = await run.stop(true);
    c.check(
      "SH-TR-12: the tray's menu ends with a line and Exit AutoEQ Studio, which quits the app",
      menu.at(-1)?.text === "Exit AutoEQ Studio" && menu.at(-2)?.text === "" && end.ended_by_itself && end.exit_code === 0,
      { menu, end },
    );
    endChecks(c, end);
    c.done();
  });

  it("--quit with nothing running", async () => {
    const c = new Checks("copies: --quit with nothing running");
    const run = await start({ args: ["--quit"] });
    c.check(
      "installer: --quit with nothing running ends at once, without an error",
      run.first.event === "exited" && run.first.exit_code === 0,
      run.first,
    );
    c.done();
  });

  it("a restart waits for the old copy", async () => {
    const c = new Checks("copies: a restart waits for the old copy");
    const run = await start({ args: ["--tray"] });
    await run.logLine((l) => l === "Started with no window (--tray)");
    await run.begin("--restarted", "--tray");
    // (nothing comes to say that it waits: it is looked at for a while, and has started nothing)
    await new Promise((r) => setTimeout(r, 700 * TIME_FACTOR));
    const waiting = [await run.begun(), starts(run)];
    const quit = await run.again("--quit");
    const then = await poll(() => starts(run), (n) => n === 2);
    c.check(
      "restart: the copy started by a restore waits for the old one to quit, then starts (one copy at a time)",
      JSON.stringify(waiting) === "[null,1]" && then === 2 && (await run.begun()) === null,
      { waiting, then },
    );
    c.check(
      "restart: --quit asked while a restart waits ends as soon as the old copy has quit, saying it did (exit code 0), not after waiting 15 s for the channel the new copy took over",
      quit.exit_code === 0 && quit.ms < 10_000 * TIME_FACTOR,
      quit,
    );
    await run.logLine((l) => l === "Started with no window (--tray)");
    const last = await run.again("--quit");
    const ended = await poll(() => run.begun(), (code) => code !== null, 10_000 * TIME_FACTOR);
    c.check("installer: --quit makes the running copy quit by itself (exit code 0)", last.exit_code === 0 && ended === 0, { last, ended });
    const end = await run.stop();
    endChecks(c, end, false);
    c.done();
  });
});
