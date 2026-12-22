// The wait window "Image from the website" as a real window of the test build: over Find…, which it blocks; as high as
// its page's words need, on a screen with little room too; asked for again; closed by Esc and by its title bar's ✕.
// And the tracer asked for again while it is minimized. Ported from tests\eq_screen\test_picture_wait.py and
// tests\tracer\test_trace_front.py. The wait itself (the clipboard, Downloads, the tracer's picture) is tested in Rust
// (studio's tests\trace_window\wait.rs); no test here presses Paste the image, which would read the real clipboard.

import { after, before, describe, it } from "node:test";
import type { Page } from "playwright";
import { WORDS } from "../wait/words.ts";
import { Checks, Run, type WinState, endChecks } from "./harness.mts";

let run: Run;
let main: Page;
let find: Page;

before(async () => {
  run = await Run.start();
  main = await run.window("main");
  await run.invoke(main, "win_open", { args: { label: "find", args: { kind: "measurement" } } });
  find = await run.window("find");
  // (an entry that no list has: no wait starts, and the app now hears the height that a wait window's page tells)
  await run.attempt(find, "wait_start", { args: { id: "none" } });
});

after(async () => {
  await run?.stop();
});

const near = (a: number, b: number, by = 2) => Math.abs(a - b) <= by;

/** The height that the page's words need, in its own pixels, and whether they scroll. */
const words = (page: Page) =>
  page.evaluate(() => {
    const main = document.querySelector("main") as HTMLElement;
    const foot = document.querySelector("footer") as HTMLElement;
    return { need: (document.querySelector(".words") as HTMLElement).scrollHeight + foot.offsetHeight, scrolls: main.scrollHeight > main.clientHeight };
  });

async function openWait(): Promise<{ page: Page; w: WinState; stack: string[]; active: string; find: WinState }> {
  await run.invoke(find, "win_open", { args: { label: "wait", args: WORDS } });
  const page = await run.window("wait");
  await page.evaluate(() => document.fonts.ready.then(() => null));
  const { need } = await words(page);
  const s = await run.until((x) => x.active === "wait" && x.windows.wait?.shown && near(x.windows.wait.inner[1], need));
  return { page, w: s.windows.wait, stack: s.stack, active: s.active, find: s.windows.find };
}

const goes = () => run.until((x) => !x.windows.wait && x.windows.find?.enabled === true && x.active === "find");
/** What the wait window's page asks for when its words need this height. */
const needs = (page: Page, height: number) => run.invoke(page, "plugin:event|emit", { event: "wait-height", payload: height });

describe("the wait window", () => {
  it("opens over Find… with its words, as high as they need", async () => {
    const c = new Checks("wait: opens over Find…");
    const { page, w, stack, active, find: under } = await openWait();
    const text = await page.evaluate(() => document.body.innerText);
    c.check(
      "website flow: Use on a website entry opens its link in the browser and shows the wait window with the entry's \
name (the window: its title, over Find…)",
      w.shown && active === "wait" && text.includes("“Truthear Gate”") && w.title === "Image from the website" && w.owner === "find",
      { w, text },
    );
    c.check(
      "website flow: the wait window is window modal on Find… and does not block (Find… stays open)",
      stack.join() === "find,wait" && under.shown && !under.enabled,
      { stack, under },
    );
    const said = await words(page);
    const [fx, fy, fw, fh] = under.frame;
    const [x, y, wide, high] = w.frame;
    c.check(
      "TR-1115: the wait window is 568 px wide and as high as its words need, none of them scrolled, in the middle of \
Find…",
      w.inner[0] === 568 && near(w.inner[1], said.need) && !said.scrolls && near(x + wide / 2, fx + fw / 2) && near(y + high / 2, fy + fh / 2),
      { w, said, under: under.frame },
    );
    const again = await run.invoke(main, "win_open", { args: { label: "wait", args: WORDS } });
    const s = await run.wins();
    c.check(
      "TR-1001: asked for again, the open wait window comes to the front, and nothing new is made",
      again === "in front" && s.active === "wait" && (await run.log()).filter((e) => e.event === "made" && e.window === "wait").length === 1,
      { again, active: s.active },
    );
    c.done();
  });

  it("grows with its words, and stays on its screen", async () => {
    const c = new Checks("wait: its height");
    const page = await run.window("wait");
    const before = (await run.wins()).windows.wait;
    await needs(page, before.inner[1] + 40);
    const grown = (await run.until((x) => near(x.windows.wait.inner[1], before.inner[1] + 40))).windows.wait;
    c.check(
      "TR-1115: more words make the wait window higher: it grows downward, its top and width stay",
      near(grown.inner[1], before.inner[1] + 40) && grown.frame[1] === before.frame[1] && grown.inner[0] === before.inner[0],
      { before: before.frame, grown: grown.frame },
    );
    await run.call("stand_in", { size: [1097, 340] });
    await needs(page, before.inner[1] + 40);
    const room = Math.round(340 * grown.scale);
    const top = grown.area?.[1] ?? 0;
    const small = (await run.until((x) => x.windows.wait.frame[3] <= room && x.windows.wait.frame[1] + x.windows.wait.frame[3] <= top + room)).windows.wait;
    await run.call("stand_in", {});
    const [, y, , h] = small.frame;
    c.check(
      "website flow: on a screen with 340 px of room, the wait window is not higher than the room (with its title \
bar), and all of it is in the room",
      h <= room && h > room - 3 && y >= top && y + h <= top + room,
      { frame: small.frame, room },
    );
    c.done();
  });

  it("closes by Esc and by its title bar's ✕, and Find… takes input again", async () => {
    const c = new Checks("wait: closes");
    const page = await run.window("wait");
    // (not waited for: its page goes with it)
    void page.keyboard.press("Escape").catch(() => {});
    const esc = await goes();
    await openWait();
    await run.call("post_close", { label: "wait" });
    const cross = await goes();
    c.check(
      "TR-1108: Esc and the title bar's ✕ each close the wait window; Find… takes input again and has the activation",
      [esc, cross].every((s) => !s.windows.wait && s.windows.find.enabled && s.active === "find" && s.stack.join() === "find"),
      [esc.stack, cross.stack],
    );
    c.done();
  });

  it("the tracer comes to the front as it was", async () => {
    const c = new Checks("tracer: comes to the front as it was");
    await run.fire(find, "win_close", { args: {} });
    await run.until((x) => !x.windows.find && x.active === "main");
    await run.invoke(main, "win_open", { args: { label: "tracer" } });
    await run.window("tracer");
    await run.until((x) => x.windows.tracer?.shown === true);
    const seen: Record<string, unknown>[] = [];
    for (const maximized of [false, true]) {
      await run.call("set_state", { label: "tracer", state: maximized ? "maximized" : "normal" });
      await run.until((x) => x.windows.tracer.maximized === maximized);
      await run.call("set_state", { label: "tracer", state: "minimized" });
      const was = (await run.until((x) => x.windows.tracer.minimized)).windows.tracer.minimized;
      await run.invoke(main, "win_open", { args: { label: "tracer" } });
      const s = await run.until((x) => !x.windows.tracer.minimized && x.active === "tracer");
      const t = s.windows.tracer;
      seen.push({ maximized, was, minimized: t.minimized, shown: t.shown, active: s.active, now: t.maximized });
    }
    c.check(
      "EQ-PIC-03: a minimized tracer that is opened again is not minimized, is in view and has the activation (each \
way that brings it to the front opens it so)",
      seen.every((s) => s.was === true && s.minimized === false && s.shown === true && s.active === "tracer"),
      seen,
    );
    c.check(
      "tracer: a maximized tracer that was minimized comes back maximized; a usual one, not maximized",
      seen.every((s) => s.now === s.maximized),
      seen,
    );
    c.done();
  });

  it("the run ends cleanly", async () => {
    const c = new Checks("wait: the run ends cleanly");
    endChecks(c, await run.stop());
    c.done();
  });
});
