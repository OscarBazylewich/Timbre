// The wait window "Image from the website" as a real window of the test build: over Find…, which it blocks; as high as
// its page's words need, on a screen with little room too; asked for again; closed by Esc and by its title bar's ✕.
// And the tracer asked for again while it is minimized. Ported from tests\eq_screen\test_picture_wait.py and
// tests\tracer\test_trace_front.py. The wait goes from its start to the tracer here, with the app's own Studio and
// stand-ins for the browser, the clipboard and Downloads (website.mts; the parts of a test copy, never the real ones);
// what counts as a new picture is tested in Rust (studio's tests\trace_window\wait.rs).

import { renameSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { after, before, describe, it } from "node:test";
import type { BrowserContext, Page } from "playwright";
import { WORDS } from "../wait/words.ts";
import { Checks, Run, TIME_FACTOR, type WinState, endChecks, heard, listen } from "./harness.mts";
import { ENTRY, ENTRY_NAME, LISTS, copyPicture, downloads, png, startWait, stopped, until, useEntry, waitNow } from "./website.mts";

/** "At once" (ms) for the tracer after the wait window went: more on a slow PC, yet always less than the 2 s that the
 * app gives a window to close (wait.rs's CLOSE_LIMIT, which no time factor makes longer). */
const AT_ONCE = Math.min(500 * TIME_FACTOR, 1_500);

let run: Run;
let main: Page;
let find: Page;

before(async () => {
  run = await Run.start({ files: LISTS });
  main = await run.window("main");
  find = await openFind();
  // (an entry that no list has: no wait starts, and the app now hears the height that a wait window's page tells)
  await run.attempt(find, "wait_start", { args: { id: "none" } });
});

async function openFind(): Promise<Page> {
  await run.invoke(main, "win_open", { args: { label: "find", args: { kind: "measurement" } } });
  const page = await run.window("find");
  await run.until((w) => w.windows.find?.shown === true && w.active === "find");
  return page;
}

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

  it("Cancel, Esc, the ✕ and the asking window's close each stop the wait", async () => {
    const c = new Checks("wait: each close stops the wait");
    const stops: Record<string, unknown> = {};
    const ways: Record<string, (page: Page) => unknown> = {
      Cancel: (page) => page.getByRole("button", { name: "Cancel" }).click(),
      Esc: (page) => page.keyboard.press("Escape"),
      "✕": () => run.call("post_close", { label: "wait" }),
      "Find… closed": () => run.fire(find, "win_close", { args: {} }),
    };
    let good = true;
    for (const [name, close] of Object.entries(ways)) {
      const page = await startWait(run, find);
      const before = await waitNow(run);
      // (not waited for: a page goes with its window)
      void Promise.resolve(close(page)).catch(() => {});
      const asks = name !== "Find… closed";
      const w = await run.until((x) => !x.windows.wait && (asks ? x.active === "find" : !x.windows.find));
      const now = await stopped(run);
      stops[name] = { before, now, windows: Object.keys(w.windows) };
      good &&= before.waiting && before.listens === 1 && !now.waiting && now.listens === 0;
      good &&= !w.windows.wait && Boolean(w.windows.find) === asks;
      if (!asks) find = await openFind();
    }
    c.check(
      "TR-1108: Cancel, Esc, the title bar's ✕ and the close of the window that asked each close the wait window and \
stop the wait: nothing listens to the clipboard for it any more",
      good,
      stops,
    );
    await copyPicture(run, 10);
    const w = await run.wins();
    c.check(
      "website flow: after Cancel, a new picture on the clipboard does nothing",
      !(await waitNow(run)).waiting && !w.windows.tracer && w.windows.find?.shown === true,
      w.stack,
    );
    c.done();
  });

  it("a picture closes both windows, and the tracer opens with it", async () => {
    const c = new Checks("wait: a picture closes both windows, and the tracer opens with it");
    const page = await startWait(run, find);
    const { asked } = await run.call<{ asked: string[] }>("stand_ins");
    const text = await page.evaluate(() => document.body.innerText);
    c.check(
      "website flow: Use on a website entry opens its link in the browser and shows the wait window with the entry's \
name",
      asked.at(-1)?.includes("https://graph.hangout.audio/iem/5128/?share=Gate") === true && text.includes(`“${ENTRY}”`),
      { asked, text },
    );
    // (the page is stopped before it hears of the picture, until the app has found the wait window open and is about to
    // close it: then the page closes it by itself, and the app goes on)
    const moment = "a window closes for the picture";
    await run.call("hold", { at: moment });
    const cdp = await (run.context as BrowserContext).newCDPSession(page);
    await cdp.send("Debugger.enable");
    await cdp.send("Debugger.pause");
    await copyPicture(run, 20);
    const held = async () => (await run.log()).some((e) => e.event === "held" && e.at === moment);
    const found = await until(held);
    const open = (await run.wins()).windows;
    await cdp.send("Debugger.resume");
    const between = await run.until((w) => !w.windows.wait);
    const early = (await run.wins()).windows;
    await run.call("hold", {});
    const w = await run.until((x) => !x.windows.find && x.windows.tracer?.shown === true && x.active === "tracer");
    const log = await run.log();
    const at = (event: string, window: string) => log.findLastIndex((e) => e.event === event && e.window === window);
    // (by the shell's clock, from the hold's end to the tracer asked for: no time of the test's own is in it)
    const took = (log[at("request", "tracer")]?.ms as number) - (log.findLast((e) => e.event === "let go")?.ms as number);
    c.check(
      "website flow: the wait window's page closes it by itself just before the app does: the app sees that it is gone \
and opens the tracer at once, not after its limit for a close",
      found &&
        open.wait?.shown === true &&
        !between.windows.wait &&
        !early.tracer &&
        w.active === "tracer" &&
        took >= 0 &&
        took < AT_ONCE &&
        !log.some((e) => e.event === "not gone for the picture"),
      { took, found, open: Object.keys(open), early: Object.keys(early), active: w.active, log: log.slice(-12) },
    );
    c.check(
      "website flow: the wait window and Find… are gone before the tracer is asked for (it would open under a window \
that blocks it)",
      at("gone", "wait") > 0 && at("gone", "wait") < at("gone", "find") && at("gone", "find") < at("request", "tracer"),
      log.slice(-12),
    );
    const tracer = await run.window("tracer");
    const name = tracer.locator("h1.name");
    await tracer.locator(".stage canvas").waitFor();
    const shows = await name.getAttribute("aria-label");
    const now = await stopped(run);
    c.check(
      "website flow: a new picture on the clipboard closes the wait window and Find…, and the tracer opens with it",
      !w.windows.wait && !w.windows.find && w.windows.tracer?.shown === true && !now.waiting && now.listens === 0,
      { windows: Object.keys(w.windows), now },
    );
    c.check("website flow: the tracer gets the name “Truthear Gate (Hangout 5128)”", shows === ENTRY_NAME, shows);
    // (no window of the test's hidden desktop is the one in use, so for the app the person is in another program)
    let said: string[][] = [];
    await until(async () => (said = (await run.call<{ balloons: string[][] }>("stand_ins")).balloons).length > 0);
    c.check(
      "website flow: with another program in use, one message says that the picture came (SH-TR-16)",
      said.length === 1 && said[0][0] === "Graph screenshot captured",
      said,
    );
    c.done();
  });

  it("Paste the image, and a picture file in Downloads", async () => {
    const c = new Checks("wait: Paste the image, and a picture file in Downloads");
    await run.call("post_close", { label: "tracer" });
    await run.until((w) => !w.windows.tracer);
    find = await openFind();
    await run.call("copy");
    await waitNow(run, { look: 20 });
    const page = await startWait(run, find);
    await page.getByRole("button", { name: "Paste the image" }).click();
    const note = await page.getByRole("alert").innerText();
    const still = await waitNow(run, { listed: true });
    c.check(
      "website flow: Paste the image with no picture says so, and the wait continues",
      note.includes("No image on clipboard") && still.waiting,
      { note, still },
    );
    // (under its name in one step, as a browser does)
    const folder = downloads(run);
    writeFileSync(join(folder, "graph.part"), png(30));
    renameSync(join(folder, "graph.part"), join(folder, "graph.png"));
    const w = await run.until((x) => !x.windows.wait && !x.windows.find && x.active === "tracer");
    c.check(
      "website flow: a new picture file in Downloads ends the wait, and the tracer opens with it",
      still.listed && !w.windows.wait && !w.windows.find && w.windows.tracer?.shown === true,
      { still, windows: Object.keys(w.windows) },
    );
    await run.window("tracer");
    await run.call("post_close", { label: "tracer" });
    await run.until((x) => !x.windows.tracer);
    find = await openFind();
    c.done();
  });

  it("the time limit, and a copied picture file", async () => {
    const c = new Checks("wait: the time limit, and a copied picture file");
    await listen(find, "wait");
    // (long enough for the wait window to show first)
    await waitNow(run, { limit: 1_000 * TIME_FACTOR });
    const before = (await run.log()).length;
    await useEntry(run, find);
    const since = async () => (await run.log()).slice(before).filter((e) => e.window === "wait").map((e) => e.event);
    const over = await until(async () => (await since()).includes("gone"));
    const w = await goes();
    const events = await since();
    const now = await stopped(run);
    const news = await heard(find, "wait");
    c.check(
      "TR-1114: at its time limit the wait stops and its window closes; the window that asked is told the words for its \
line, takes input again, and no tracer opens",
      over &&
        events.includes("shown") &&
        !now.waiting &&
        now.listens === 0 &&
        !w.windows.wait &&
        !w.windows.tracer &&
        w.windows.find?.enabled === true &&
        JSON.stringify(news) ===
          JSON.stringify([
            { got: "timeout", from: "find", words: "Timed out after 10 minutes without a screenshot. Select the entry again." },
          ]),
      { events, now, news, stack: w.stack },
    );
    // (the app's own time limit again)
    await waitNow(run, { look: 20 });
    await startWait(run, find);
    const path = join(run.session, "graph from the website.png");
    writeFileSync(path, png(40));
    await run.call("copy", { file: path });
    const end = await run.until((x) => !x.windows.wait && !x.windows.find && x.active === "tracer");
    const tracer = await run.window("tracer");
    await tracer.locator(".stage canvas").waitFor();
    const name = await tracer.locator("h1.name").getAttribute("aria-label");
    c.check(
      "TR-1111: a picture file copied on the clipboard ends the wait too: both windows close, and the tracer opens with \
it under the entry's name",
      !end.windows.wait && !end.windows.find && end.windows.tracer?.shown === true && name === ENTRY_NAME,
      { name, windows: Object.keys(end.windows) },
    );
    await run.call("post_close", { label: "tracer" });
    await run.until((x) => !x.windows.tracer);
    find = await openFind();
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
