// The sweep of the session folders that e2e runs leave behind (sweep.mts): only the folders whose run has ended go to
// the Recycle Bin, by testkit's rules; and a run holds its own folder while it lasts. The rules are checked on made-up
// folders in a folder of this test's own, with a stand-in for the Recycle Bin (each test run would otherwise put its
// folders in the owner's); one start of the test build (--tray) for the locks a real run holds.

import { closeSync, existsSync, mkdirSync, mkdtempSync, rmSync, utimesSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { after, describe, it } from "node:test";
import { Checks, Run } from "./harness.mts";
import { NO_OWNER_AFTER_MS, held, holdLock, holdOwner, sweep } from "./sweep.mts";

let run: Run | undefined;

after(async () => {
  await run?.stop();
});

describe("the sweep of ended runs' folders", () => {
  it("takes only the folders whose run has ended", () => {
    const c = new Checks("sweep: it takes only the folders whose run has ended");
    // (not named as a run's folder: no other e2e run's sweep takes it)
    const top = mkdtempSync(join(tmpdir(), "aeq-sweep-test-"));
    const made = (name: string, owner?: string) => {
      const path = join(top, name);
      mkdirSync(path);
      if (owner !== undefined) writeFileSync(join(path, "owner.txt"), owner);
      return path;
    };
    const ended = made("aeq-e2e-ended", "4242 1797860000\n");
    writeFileSync(join(ended, "owner.lock"), "");
    const running = made("aeq-e2e-running");
    const locks = [holdOwner(running, false)];
    const launching = made("aeq-e2e-launcher-runs", "4242 1797860000\n");
    locks.push(holdLock(join(launching, "launcher.lock")));
    const kept = made("aeq-e2e-kept", "4242 1797860000 kept\n");
    const unreadable = made("aeq-e2e-unreadable", "4242 1797860000\n");
    locks.push(holdLock(join(unreadable, "owner.txt")));
    const fresh = made("aeq-e2e-new");
    const old = made("aeq-e2e-old");
    const dayAgo = (Date.now() - NO_OWNER_AFTER_MS - 60_000) / 1000;
    utimesSync(old, dayAgo, dayAgo);
    const other = made("aeq-rust-tests-1-0", "4242 1797860000\n");
    writeFileSync(join(top, "aeq-e2e-a-file"), "x");
    const given: string[] = [];
    let taken: string[] = [];
    try {
      taken = sweep(top, (paths) => {
        given.push(...paths);
        for (const p of paths) {
          try {
            rmSync(p, { recursive: true, force: true });
          } catch {
            // (a folder a process still holds can't go: said by the check below)
          }
        }
        return paths.filter((p) => !existsSync(p));
      });
    } finally {
      for (const l of locks) closeSync(l);
    }
    const left = [running, launching, kept, unreadable, fresh, other, join(top, "aeq-e2e-a-file")];
    c.check(
      "e2e: the next run sends to the Recycle Bin only the e2e runs' folders whose run has ended (owner.lock and \
launcher.lock free) and one without owner.txt untouched for a day; never one still held by its test or its launcher, \
one kept, one whose owner.txt can't be read, a newer one without owner.txt, nor anything not named aeq-e2e-*",
      JSON.stringify([...given].sort()) === JSON.stringify([ended, old].sort()) &&
        JSON.stringify(taken) === JSON.stringify(given) &&
        left.every((p) => existsSync(p)),
      { given, taken, left: left.filter((p) => existsSync(p)) },
    );
    rmSync(top, { recursive: true, force: true });
    c.done();
  });

  it("a run holds its folder while it lasts", async () => {
    const c = new Checks("sweep: a run holds its folder while it lasts");
    run = await Run.start({ args: ["--tray"] });
    const session = run.session;
    const locks = ["owner.lock", "launcher.lock"].map((l) => held(join(session, l)));
    // (a sweep now, with a stand-in that takes nothing: what it would give to the Recycle Bin)
    const given: string[] = [];
    sweep(dirname(session), (paths) => {
      given.push(...paths);
      return [];
    });
    await run.stop();
    c.check(
      "e2e: while a run lasts its test's process holds owner.lock and its launcher launcher.lock, so no other run's \
sweep takes its folder; the run removes it as it ends",
      locks.every(Boolean) &&
        !given.includes(session) &&
        (process.env.AUTOEQSTUDIO_KEEP_TEST_FOLDER === "1" || !existsSync(session)),
      { locks, given, session },
    );
    c.done();
  });
});
