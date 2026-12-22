// 1.7.17 and this app on one PC while you go over, or back: only one of them runs at a time. A second start of either
// shows the one that runs, and either's --quit (the installer's) closes it. 1.7.17 is a test build of its own code (the
// git tag python-final), in the run's session and on its desktop, with the test build's folders, so both have the test
// build's channel; its settings there take no hotkey and never go online. One start of the test build, two of 1.7.17.

import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { after, before, describe, it } from "node:test";
import { Checks, Run, TIME_FACTOR, endChecks } from "../harness.mts";
import * as python from "./python.mts";

const LIMIT = { timeout: 120_000 * TIME_FACTOR };
const why = python.missing();
if (why) console.log(`skipped: ${why}`);
const QUIET = { notify: false, hotkey: "", onoff_hotkey: "", offline: true, page: "devices", told_tray: true };

describe("1.7.17 and this app, running together", { skip: why || false }, () => {
  let run: Run;
  const settings = () => JSON.parse(readFileSync(join(run.session, "studio", "data", "settings.json"), "utf8"));

  before(async () => {
    run = await Run.start({
      place: (session) => {
        python.unpack(session);
        mkdirSync(join(session, "studio", "data"), { recursive: true });
        writeFileSync(join(session, "studio", "data", "settings.json"), JSON.stringify(QUIET, null, 1));
      },
      old: { python: python.python(true), start: python.START },
    });
  }, LIMIT);
  after(async () => {
    await run?.stop(true);
  });

  /** The windows of the run on its desktop, once `ok` takes them (asked every 50 ms). */
  async function shown(ok: (windows: string[]) => boolean): Promise<string[]> {
    const deadline = performance.now() + 20_000 * TIME_FACTOR;
    for (;;) {
      const { shown } = await run.measure();
      if (ok(shown) || performance.now() > deadline) return shown;
      await new Promise((r) => setTimeout(r, 50));
    }
  }
  const qt = (windows: string[]) => windows.filter((w) => /^Qt\w* /.test(w));

  it("a second start of 1.7.17 shows this app, and 1.7.17's --quit closes it", LIMIT, async () => {
    const c = new Checks("together: a second start of 1.7.17 shows this app, and 1.7.17's --quit closes it");
    const main = await run.window("main");
    await run.fire(main, "post_close", { label: "main" });
    const hidden = await run.until((w) => w.windows.main?.shown === false);
    const second = await run.old();
    const front = await run.until((w) => w.windows.main?.shown === true);
    c.check(
      "together: while this app waits in the tray, starting 1.7.17 brings this app's window back and ends at once: never both",
      hidden.windows.main?.shown === false && second.exit_code === 0 && front.windows.main?.shown === true,
      { hidden: hidden.windows.main?.shown, second, front: front.windows.main?.shown },
    );
    const quit = await run.old("--quit");
    const gone = !(await run.measure()).alive;
    c.check("together: 1.7.17's --quit (its installer's) closes this app and waits until it has gone", quit.exit_code === 0 && gone, { quit, gone });
    c.done();
  });

  it("a second start of this app shows 1.7.17, and this app's --quit closes it", LIMIT, async () => {
    const c = new Checks("together: a second start of this app shows 1.7.17, and this app's --quit closes it");
    await run.beginOld("--tray");
    const started = await run.logLine((l) => l.startsWith("AutoEQ Studio 1.7.17 started"), 60_000 * TIME_FACTOR);
    const before = qt(await shown(() => true));
    const second = await run.again();
    const now = qt(await shown((w) => qt(w).length > 0));
    c.check(
      "together: while 1.7.17 waits in the tray, starting this app shows 1.7.17's window and ends at once: never both",
      started !== undefined && before.length === 0 && second.exit_code === 0 && now.length === 1 && (await run.begun()) === null,
      { started, before, second, now },
    );
    const quit = await run.again("--quit");
    const left = qt((await run.measure()).shown);
    // (the .venv's pythonw.exe only starts the real Python, 1.7.17's own process, whose end --quit waits for, and ends
    // itself a moment after it with its exit code)
    let code = await run.begun();
    for (const end = performance.now() + 5_000 * TIME_FACTOR; code === null && performance.now() < end; code = await run.begun()) {
      await new Promise((r) => setTimeout(r, 10));
    }
    c.check(
      "together: this app's --quit (its installer's) closes 1.7.17 and waits until it has gone",
      quit.exit_code === 0 && left.length === 0 && code === 0,
      { quit, left, code },
    );
    const s = settings();
    c.check(
      "together: 1.7.17 leaves the settings that keep it quiet here as they are: no hotkeys, and Offline",
      s.hotkey === "" && s.onoff_hotkey === "" && s.offline === true,
      s,
    );
    endChecks(c, await run.stop(true));
    c.done();
  });
});
