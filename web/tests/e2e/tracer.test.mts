// The tracer's window on the test build, over the app's one Studio: its page gets the session's state, a picture of
// yours shows in it, each close of the window reaches the session (studio's tracer_session.rs) and so a website's
// entry isn't kept for a picture of yours, and it comes to the front as it was; and every command of the contract
// that is built finds what it needs in the running app. What the session does is tested in Rust (tests\trace_window).
// Two checks are ported from tests\tracer\test_trace_front.py (names kept).

import { copyFileSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { after, before, describe, it } from "node:test";
import type { Page } from "playwright";
import { Checks, RUST, Run, TIME_FACTOR, endChecks, heard, listen } from "./harness.mts";
import { ENTRY_NAME, LISTS, copyPicture, startWait } from "./website.mts";

let run: Run;
let main: Page;

before(async () => {
  run = await Run.start({ files: LISTS });
  main = await run.window("main");
});

after(async () => {
  await run?.stop();
});

const TOLD = "tracer told of its close";

interface TraceState {
  name: string;
  picture: number;
  width: number;
  height: number;
  busy: string;
  status: string;
}

/** A picture that is no graph, as a BMP file in the session: `blue` makes each one another picture. */
function picture(name: string, width: number, height: number, blue: number): string {
  const row = Math.ceil((width * 3) / 4) * 4;
  const b = Buffer.alloc(54 + row * height);
  b.write("BM");
  for (const [i, n] of [b.length, 0, 54, 40, width, height].entries()) b.writeUInt32LE(n, 2 + i * 4);
  b.writeUInt16LE(1, 26);
  b.writeUInt16LE(24, 28);
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) b.set([blue, (x * 255) / width, (y * 255) / height], 54 + y * row + x * 3);
  }
  const path = join(run.session, `${name}.bmp`);
  writeFileSync(path, b);
  return path;
}

/** trace_state or another step of the tracer's from the main window's page: its state, or its error. */
async function trace(command: string, args: Record<string, unknown> = {}): Promise<{ state?: TraceState; error?: unknown }> {
  const got = await run.attempt(main, command, { args });
  return got.error === undefined ? { state: (got.ok as { state: TraceState }).state } : { error: got.error };
}

/** The tracer's state once nothing loads and no automatic read runs. */
async function settled(): Promise<TraceState | undefined> {
  const deadline = performance.now() + 20_000 * TIME_FACTOR;
  for (;;) {
    const { state } = await trace("trace_state");
    if (state?.busy === "" || performance.now() > deadline) return state;
    await new Promise((r) => setTimeout(r, 10));
  }
}

async function openTracer(): Promise<Page> {
  await run.invoke(main, "win_open", { args: { label: "tracer" } });
  const page = await run.window("tracer");
  await run.until((w) => w.windows.tracer?.shown === true);
  return page;
}

/** A picture from a website, by the wait itself: the entry asked for on Make an EQ, then a picture copied. */
async function fromWebsite(blue: number): Promise<void> {
  await startWait(run, main);
  await copyPicture(run, blue);
  await run.window("tracer");
  await run.until((w) => !w.windows.wait && w.windows.tracer?.shown === true && w.active === "tracer");
}

async function closeTracer(): Promise<void> {
  await run.call("post_close", { label: "tracer" });
  await run.until((w) => !w.windows.tracer);
}

describe("the tracer's window", () => {
  it("the page shows the app's own tracer, and a picture of yours in it", async () => {
    const c = new Checks("tracer: the page shows the app's own tracer, and a picture of yours in it");
    const empty = await trace("trace_state");
    c.check(
      "tracer: in the running app its commands reach the one Studio: trace_state answers the tracer's state, with no \
image yet",
      empty.state?.name === "No image" && empty.state.picture === 0,
      empty,
    );
    const loaded = await trace("trace_load", { from: "drop", path: picture("my graph", 120, 80, 0), away: true });
    const page = await openTracer();
    const shows = page.locator("h1.name");
    await page.locator(".stage canvas").waitFor();
    const size = await page.locator(".stage canvas").boundingBox();
    c.check(
      "tracer: a small picture file loaded with trace_load shows in the tracer's window, with its name",
      loaded.state?.width === 120 &&
        loaded.state.height === 80 &&
        (await shows.getAttribute("aria-label")) === "my graph" &&
        !!size &&
        size.width > 100,
      { loaded, size },
    );
    await closeTracer();
    c.done();
  });

  it("each close reaches the tracer's session, before the window can open again", async () => {
    const c = new Checks("tracer: each close reaches the tracer's session");
    const told = async () => (await run.log()).filter((e) => e.event === TOLD).length;
    const first = await told();
    const times: number[] = [];
    // (the title bar's ✕, then the page's own win_close; the second window is a new one with a watch of its own)
    for (const close of ["✕", "win_close"]) {
      const tracer = await openTracer();
      if (close === "✕") await run.call("post_close", { label: "tracer" });
      else await run.fire(tracer, "win_close", { args: {} });
      await run.until((w) => !w.windows.tracer);
      times.push((await told()) - first);
    }
    c.check("TR-108: the tracer's session is told of each close of its window, once", times.join() === "1,2", times);
    c.done();
  });

  it("a website's entry isn't kept for a picture of yours after the tracer closed", async () => {
    const c = new Checks("tracer: a website's entry isn't kept for a picture of yours after the tracer closed");
    // (the automatic read finds no graph in it)
    await fromWebsite(60);
    const website = await settled();
    const yours = async (name: string, blue: number) => {
      const got = await trace("trace_load", { from: "drop", path: picture(name, 120, 80, blue), away: true });
      return { now: got.state?.name, then: (await settled())?.name };
    };
    const open = await yours("a better one", 120);
    await closeTracer();
    const closed = await yours("mine", 180);
    c.check(
      "TR-108: a website's picture with a poor read, the tracer closed, a picture loaded from Make an EQ: it is your \
own picture, with its own name, not the website's entry; with the tracer still open the better picture keeps the entry",
      website?.name === ENTRY_NAME &&
        website.status.includes("Copy a new graph image") &&
        open.then === ENTRY_NAME &&
        closed.now === "mine" &&
        closed.then === "mine",
      { website, open, closed },
    );
    c.done();
  });

  it("the tracer comes to the front as it was", async () => {
    const c = new Checks("tracer: the tracer comes to the front as it was");
    await openTracer();
    let blue = 0;
    const open = () => run.invoke(main, "win_open", { args: { label: "tracer" } });
    const ways: Record<string, () => Promise<unknown>> = {
      "Trace a graph image…": open,
      "a paste on the page": async () => {
        await trace("trace_load", { from: "drop", path: picture("pasted", 90, 60, ++blue), away: true });
        await open();
      },
      "a picture from a website": async () => {
        await fromWebsite(++blue);
      },
    };
    const seen: Record<string, [boolean, boolean, boolean, boolean, string]> = {};
    for (const [name, way] of Object.entries(ways)) {
      for (const maximized of [false, true]) {
        await run.call("activate", { label: "tracer" });
        await run.call("set_state", { label: "tracer", state: maximized ? "maximized" : "normal" });
        await run.until((w) => w.windows.tracer.maximized === maximized);
        await run.call("set_state", { label: "tracer", state: "minimized" });
        const was = await run.until((w) => w.windows.tracer.minimized);
        await run.call("activate", { label: "main" });
        await way();
        const w = await run.until((x) => !x.windows.tracer.minimized && x.active === "tracer");
        const t = w.windows.tracer;
        seen[`${name}, ${maximized ? "maximized" : "usual"}`] = [
          was.windows.tracer.minimized,
          t.minimized,
          t.shown,
          t.maximized === maximized,
          w.active,
        ];
      }
    }
    const all = Object.values(seen);
    c.check(
      "tracer: a minimized tracer is not minimized and is in view after each way that brings it to the front",
      all.length === 6 && all.every(([was, min, shown, , active]) => was && !min && shown && active === "tracer"),
      seen,
    );
    c.check(
      "tracer: a maximized tracer that was minimized comes back maximized; a usual one, not maximized",
      all.every((s) => s[3]),
      seen,
    );
    await run.call("set_state", { label: "tracer", state: "maximized" });
    await run.call("activate", { label: "main" });
    await open();
    const front = await run.until((w) => w.active === "tracer");
    c.check(
      "tracer: a maximized tracer behind the main window comes to the front still maximized",
      front.active === "tracer" && front.windows.tracer.maximized && front.windows.tracer.z === 0,
      front.windows.tracer,
    );
    await run.call("set_state", { label: "tracer", state: "normal" });
    const [least, asked] = [(await run.wins()).windows.tracer, [860, 560]];
    const at = least.fit?.smallest ?? [null, null];
    c.check(
      "SH-WP-01: the tracer can't be made smaller than 860 x 560 (less on a screen with less room), where its page \
still fits",
      least.smallest_inner.every((v, i) => at[i] !== null && Math.abs(v - at[i]) <= 1 && at[i] <= asked[i]) &&
        (least.area === null || least.area[3] / least.scale < 640 || at[1] === 560),
      least,
    );
    await closeTracer();
    c.done();
  });

  it("every command that is built finds what it needs in the running app", async () => {
    const c = new Checks("commands: every command that is built finds what it needs in the running app");
    // (read from the app's own files, so a command whose part gets built is asked from then on)
    const folder = join(RUST, "app", "src", "commands");
    const text = (f: string) => readFileSync(join(folder, f), "utf8");
    const list = /generate_handler!\[([^\]]+)\]/.exec(text("mod.rs"))?.[1] ?? "";
    const names = [...list.matchAll(/(\w+)::(\w+)/g)].filter((m) => m[1] !== "test").map((m) => m[2]);
    const parts = readdirSync(folder).filter((f) => !["mod.rs", "test.rs"].includes(f)).map(text).join("\n");
    const stubs = names.filter((n) => parts.includes(`stub("${n}", args)`));
    // (a command that takes nothing gets {}; these need more to get past their arguments. app_restart ends the app:
    // main.test.mts asks for the restart it makes)
    const needs: Record<string, unknown> = {
      win_open: { label: "tracer" },
      win_close: { label: "history" },
      win_caption: { action: "maximize" },
      win_max_rect: await main.evaluate(() => {
        const r = (document.querySelector(".captions button:nth-child(2)") as HTMLElement).getBoundingClientRect();
        return { x: r.x, y: r.y, w: r.width, h: r.height };
      }),
      win_tell: { to: "find", message: { type: "InputsChanged" } },
      help_open: {},
      win_bars: { h: 0 },
    };
    const wrong: Record<string, unknown> = {};
    const saysNotBuilt: string[] = [];
    for (const name of names.filter((n) => n !== "app_restart")) {
      const { error } = await run.attempt(main, name, { args: needs[name] ?? {} });
      const words = error === undefined ? "" : JSON.stringify(error);
      if (/not built yet/.test(words)) saysNotBuilt.push(name);
      // (Tauri's words: for a state a command takes as a parameter, for one its body asks for, for wrong arguments)
      else if (/state not managed|before manage\(\)|invalid args/i.test(words)) wrong[name] = error;
    }
    c.check(
      "commands: every command of the contract that has a real body answers something other than \"not built yet\", and \
none misses a state that the app's start gives; only the parts not built yet say so",
      Object.keys(wrong).length === 0 &&
        saysNotBuilt.join() === stubs.filter((n) => n !== "app_restart").join() &&
        names.length > 100 &&
        names.length - stubs.length > 30,
      { wrong, saysNotBuilt: saysNotBuilt.filter((n) => !stubs.includes(n)), built: names.length - stubs.length },
    );
    c.done();
  });

  it("tracer: a file that the tracer added is told to the main window, also when its window closes at once", async () => {
    const c = new Checks("tracer: a file added is told to the main window");
    const path = join(run.session, "added graph.png");
    copyFileSync(join(RUST, "studio", "src", "tracer_sample.png"), path);
    await trace("trace_load", { from: "drop", path, away: true });
    await settled();
    const page = await openTracer();
    for (const [what, value] of Object.entries({ d1: "10", d2: "-10", f1: "100", f2: "10000" })) await trace("trace_set", { what, value });
    await trace("trace_auto");
    await settled();
    await listen(main, "told");
    const told = async () => ((await heard(main, "told")) as { message: { type: string } }[]).map((t) => t.message.type);
    await run.fire(page, "trace_add", { args: {} });
    await closeTracer();
    const deadline = performance.now() + 5_000 * TIME_FACTOR;
    while (!(await told()).length && performance.now() < deadline) await new Promise((r) => setTimeout(r, 20));
    c.check("the main window is told once that its files changed", (await told()).join() === "InputsChanged", await told());
    c.done();
  });

  it("the run ends cleanly", async () => {
    const c = new Checks("tracer: the run ends cleanly");
    endChecks(c, await run.stop());
    c.done();
  });
});
