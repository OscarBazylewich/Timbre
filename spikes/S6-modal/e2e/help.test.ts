// Spike S6's checks of Help over the windows that block the others (GH-H16, GH-F03, GH-F06, and Help of its own):
// the window under Help closing by itself, Help that was open before Find, F1 in Help, the pointer over a window that
// waits, the tracer, a minimized Help, a held F1. One start of the test build for the file, on a desktop of its own;
// each test starts and ends with only the main window open (settle). Ported checks keep the Python check's words.
//   cargo build, then npm test (in spikes\S6-modal)

import { after, before, describe, it } from "node:test";
import type { Page } from "playwright";
import { Checks, Run, TIME_FACTOR, type Wins } from "./harness.ts";
import {
  VK,
  closeByApp,
  closeByX,
  droppedOf,
  endChecks,
  f1,
  f1On,
  helpsOf,
  inFront,
  isInFront,
  keysOf,
  keysReady,
  openBy,
  pointAt,
  poll,
  press,
  same,
  settle,
} from "./steps.ts";

/** Help's shows and hides so far (Windows' own count). */
const showsOf = (w: Wins) => [w.windows.help?.shows ?? 0, w.windows.help?.hides ?? 0];

/** The Help events of the test build's log (each a help_open). */
async function helpEvents(run: Run): Promise<{ entry: string | null; from: string }[]> {
  return (await run.call<{ event: string; entry: string | null; from: string }[]>("log")).filter((e) => e.event === "help");
}

/** Find open over the main window, its page once in front. */
async function openFind(run: Run): Promise<Page> {
  const find = await openBy(run, await run.window("main"), "Find", "find");
  await inFront(run, "find");
  return find;
}

/** The wait for a picture over Find, its page once in front. */
async function openWait(run: Run, find: Page): Promise<Page> {
  const wait = await openBy(run, find, "Trace Truthear Gate", "wait");
  await inFront(run, "wait");
  return wait;
}

describe("Help over the windows that block the others, on a test build shown on a desktop of its own", { timeout: 120_000 * TIME_FACTOR }, () => {
  let run: Run;
  before(async () => {
    run = await Run.start({ run: `help-${process.pid}` });
  });
  after(async () => {
    await run?.stop();
  });

  for (const f1InHelp of [false, true]) {
    it(`Help over the wait stays open when the wait and then Find close by themselves (GH-H16; ${f1InHelp ? "then F1 in Help too" : "F1 in the wait"})`, async (t) => {
      const c = new Checks(t.fullName);
      await settle(run);
      const find = await openFind(run);
      const wait = await openWait(run, find);
      const { help } = await f1(run, wait, "#paste");
      if (f1InHelp) await f1(run, help, "#help-q");
      let w = await inFront(run, "help");
      const before = showsOf(w);
      const out: Record<string, boolean> = {};
      out["Help over the wait"] = isInFront(w, "help") && same(w.stack, ["find", "wait", "help"]) && w.windows.help.owner === "wait";
      // (the wait closes as its picture's arrival closes it, then Find as eq_page_files.py _wait_done does)
      w = await closeByApp(run, "wait");
      w = await run.until((x) => same(x.stack, ["find", "help"]));
      out["wait closed: Help shown, over Find…"] = !!w.windows.help?.shown && w.windows.help.owner === "find" && isInFront(w, "help") && !w.windows.find.enabled;
      w = await closeByApp(run, "find");
      w = await run.until((x) => x.stack.length === 0);
      out["Find… closed: Help shown"] = !!w.windows.help?.shown;
      out["Find… closed: no window blocks the others"] = w.stack.length === 0 && w.windows.help.owner === "" && w.windows.main.enabled && w.windows.help.enabled;
      c.check(
        "F1: Help opened over the wait for a picture stays open when the wait and then Find… close by themselves, and then blocks nothing (each window takes input again)",
        same(out, {
          "Help over the wait": true,
          "wait closed: Help shown, over Find…": true,
          "Find… closed: Help shown": true,
          "Find… closed: no window blocks the others": true,
        }),
        out,
      );
      c.check(
        "when the windows under Help close, Help never hides: it changes owner where it is and keeps the activation",
        same(showsOf(w), before) && isInFront(w, "help"),
        { before, after: showsOf(w), active: w.active, keyboard: w.keyboard },
      );
      await settle(run);
      c.done();
    });
  }

  it("Help over Sources stays where it is when Find, under Sources, closes (GH-H16)", async (t) => {
    const c = new Checks(t.fullName);
    await settle(run);
    const find = await openFind(run);
    await f1(run, find, "#sure");
    await closeByX(run, "help");
    await inFront(run, "find");
    const src = await openBy(run, find, "Sources", "sources");
    await inFront(run, "sources");
    await f1(run, src, "#folders");
    let w = await inFront(run, "help");
    const out: Record<string, unknown> = { "Help over Sources": same(w.stack, ["find", "sources", "help"]) && w.windows.help.owner === "sources" };
    const before = showsOf(w);
    // (Find closes while Sources and Help stay open)
    w = await closeByApp(run, "find");
    w = await run.until((x) => same(x.stack, ["sources", "help"]));
    const after = showsOf(w);
    out["show events of Help"] = after[0] - before[0];
    out["Help still over Sources"] = !!w.windows.help?.shown && w.windows.help.owner === "sources" && isInFront(w, "help");
    c.check(
      "F1: Help over Sources does not hide and show again when Find… (the window that Help was over before) closes",
      same(out, { "Help over Sources": true, "show events of Help": 0, "Help still over Sources": true }) && after[1] === before[1],
      { ...out, hides: after[1] - before[1] },
    );
    c.check(
      "Sources, owned by Find, is handed to the main window before Find goes (Windows would take it down with Find), and still waits under Help",
      !!w.windows.sources?.shown && w.windows.sources.owner === "main" && !w.windows.sources.enabled && !w.windows.main.enabled,
      w,
    );
    await settle(run);
    c.done();
  });

  for (const over of [true, false]) {
    it(`a minimized Help when the window under it goes (GH-H16; ${over ? "over a window that it blocks" : "a window of its own"})`, async (t) => {
      const c = new Checks(t.fullName);
      await settle(run);
      const find = await openFind(run);
      const wait = over ? await openWait(run, find) : null;
      await f1(run, wait ?? find, wait ? "#paste" : "#sure");
      await inFront(run, "help");
      await run.call("set_state", { label: "help", state: "minimized" });
      let w = await run.until((x) => !!x.windows.help?.minimized);
      const out: Record<string, boolean> = { minimized: w.windows.help.minimized };
      w = await closeByApp(run, wait ? "wait" : "find");
      w = await run.until((x) => (over ? same(x.stack, ["find", "help"]) && !x.windows.help.minimized : x.stack.length === 0));
      out["after: minimized"] = w.windows.help.minimized;
      out["after: blocks"] = w.stack.at(-1) === "help" && w.windows.help.enabled && !w.windows.find?.enabled;
      c.check(
        "F1: a minimized Help over the wait comes back when the wait closes (it then blocks Find…); a minimized Help over Find… stays minimized when Find… closes (it then blocks nothing)",
        same(out, { minimized: true, "after: minimized": !over, "after: blocks": over }),
        out,
      );
      w = await run.until((x) => isInFront(x, over ? "help" : "main"));
      c.check(
        over
          ? "Help that comes back over Find takes the activation and the keyboard"
          : "Help that stays minimized leaves the activation and the keyboard to the main window",
        isInFront(w, over ? "help" : "main"),
        { active: w.active, keyboard: w.keyboard },
      );
      await settle(run);
      c.done();
    });
  }

  it("Help open before Find comes over Find with F1 there; F1 in Help keeps it there (GH-F06)", async (t) => {
    const c = new Checks(t.fullName);
    await settle(run);
    const main = await run.window("main");
    const { entry } = await f1(run, main, "#filters");
    let w = await inFront(run, "help");
    const before = !!w.windows.help.shown && w.windows.help.owner === "" && w.stack.length === 0 && w.windows.main.enabled;
    c.check("F1 in the main window opens Help at the control's entry, as a window of its own that blocks nothing", before && entry === "set-best-fit-filter-counts", { entry, w });
    const find = await openBy(run, main, "Find", "find");
    w = await inFront(run, "find");
    c.check("Help, open as a window of its own, waits too while Find is open", !!w.windows.help.shown && !w.windows.help.enabled && same(w.stack, ["find"]), w);
    const r = await f1On(run, "find", find, "#sure", "set-pk-f-sure");
    c.check(
      "F1: with Help open before Find… opens, F1 in Find… opens the entry in Help, in front and with input; Find… stays open",
      r.ok && before,
      { ...r.seen, "Help open before Find…, it blocks nothing": before },
    );
    const { help, to } = await f1(run, find, "#sure");
    const inHelp = await f1(run, help, "#help-q");
    w = await inFront(run, "help");
    const seen: boolean[] = [!!w.windows.help.shown, same(w.stack, ["find", "help"]) && w.windows.help.owner === "find" && isInFront(w, "help")];
    w = await closeByX(run, "help");
    w = await run.until((x) => isInFront(x, "find"));
    seen.push(isInFront(w, "find") && w.stack.at(-1) === "find");
    c.check(
      "F1: F1 in Help, opened over Find…, keeps Help shown and the top window (with input); closed, Find… is the top window again",
      to === "find" && inHelp.to === "help" && same(seen, [true, true, true]),
      { to, inHelp: inHelp.to, seen },
    );
    await settle(run);
    c.done();
  });

  it("with Help a window of its own again after it blocked Find, F1 in Help and in the page each open Help once (GH-F04)", async (t) => {
    const c = new Checks(t.fullName);
    await settle(run);
    const find = await openFind(run);
    await f1On(run, "find", find, "#sure", "set-pk-f-sure");
    await closeByApp(run, "find");
    const main = await run.window("main");
    await main.getByRole("button", { name: "Help", exact: true }).click();
    const help = await run.window("help");
    await inFront(run, "help");
    let n = (await helpEvents(run)).length;
    await f1(run, help, "#help-q");
    const inHelp = (await helpEvents(run)).slice(n);
    await run.call("activate", { label: "main" });
    await inFront(run, "main");
    n = (await helpEvents(run)).length;
    const { entry } = await f1(run, main, "#filters");
    const inPage = (await helpEvents(run)).slice(n);
    const seen = {
      "F1 in Help (a window of its own)": inHelp.length,
      "F1 in the page, Help open": inPage.length === 1 && inPage[0].entry === "set-best-fit-filter-counts" && entry === inPage[0].entry,
    };
    c.check(
      "F1: with Help open as a window of its own after it blocked Find…, F1 in Help and F1 in the page each open Help one time",
      same(seen, { "F1 in Help (a window of its own)": 1, "F1 in the page, Help open": true }),
      { seen, inHelp, inPage },
    );
    await settle(run);
    c.done();
  });

  it("the pointer counts only over the window in front: over the main window behind Find, F1 gives Find's control (GH-F03)", async (t) => {
    const c = new Checks(t.fullName);
    await settle(run);
    const main = await run.window("main");
    const find = await openFind(run);
    // (the driver's pointer reaches the main window's page though Windows blocks that window: S1. So the main page
    // believes the pointer is over its setting, as a stale hover would)
    const box = await pointAt(run, main, "main", "#filters");
    await main.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
    const hovered = await main.evaluate(() => document.getElementById("filters")?.matches(":hover") ?? false);
    const [mainKeys, mainHelps] = [(await keysOf(main)).length, (await helpsOf(main)).length];
    const { entry, to } = await f1(run, find, "#sure");
    const mainGot = { keys: (await keysOf(main)).slice(mainKeys), helps: (await helpsOf(main)).slice(mainHelps) };
    c.check(
      "F1: with Find… open and the pointer over Make an EQ behind it, F1 opens the entry of Find…'s control with the focus, not the one of the setting behind",
      hovered && to === "find" && entry === "set-pk-f-sure" && mainGot.keys.length === 0 && mainGot.helps.length === 0,
      { hovered, to, entry, mainGot },
    );
    await closeByX(run, "help");
    await inFront(run, "find");
    const src = await find.locator("#sources").boundingBox();
    if (src) await find.mouse.move(src.x + src.width / 2, src.y + src.height / 2);
    const under = await f1(run, find, "#sure");
    c.check("F1 in Find with the pointer over its own Sources: Help at Sources' entry (the setting under the pointer before the control with the focus)", under.entry === "pk-src", under.entry);
    await settle(run);
    c.done();
  });

  it("the pointer over a setting of another window that takes input counts, as 1.7.17's (GH-F01); behind Find it doesn't (GH-F03)", async (t) => {
    const c = new Checks(t.fullName);
    await settle(run);
    const main = await run.window("main");
    const tracer = await openBy(run, main, "Trace a graph image", "tracer");
    await inFront(run, "tracer");
    // (the person puts a smaller main window to the left of the tracer, so the pointer can rest on the tracer's
    // setting while the main window is in front; put back at the end)
    const was = (await run.wins()).windows.main;
    await run.call("win_resize", { label: "main", w: 480, h: 400 });
    await run.call("place", { label: "main", x: 0, y: 0 });
    await run.call("place", { label: "tracer", x: 520, y: 0 });
    // (the pointer leaves the main window's settings and rests on the tracer's Target of the graph: with a real
    // pointer each page sees that; the driver moves each page's pointer itself, and the person's pointer is stood in
    // where Windows finds the tracer)
    await main.mouse.move(2, 2);
    const box = await pointAt(run, tracer, "tracer", "#graph-target");
    await tracer.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
    let w = await run.until((x) => same(x.hover, [["tracer", "tr-target-line"]]) && x.pointer === "tracer");
    const told = same(w.hover, [["tracer", "tr-target-line"]]) && w.pointer === "tracer";
    await run.call("activate", { label: "main" });
    await inFront(run, "main");
    const r = await f1(run, main, "#filters", "tr-target-line");
    w = await inFront(run, "help");
    c.check(
      "F1: in the main window with the pointer over the tracer's Target of the graph, Help opens at that setting's entry, not at the main window's control with the focus (1.7.17 looks under the pointer in any window of the app)",
      told && r.to === "main" && r.asked === "set-best-fit-filter-counts" && r.entry === "tr-target-line" && w.stack.length === 0,
      { told, to: r.to, asked: r.asked, entry: r.entry, stack: w.stack },
    );
    await closeByX(run, "help");
    await inFront(run, "main");
    // (the pointer moves onto the main window, while the tracer's page still says it is over Target of the graph, as a
    // page that never heard the pointer leave)
    await pointAt(run, main, "main", ".brand");
    await main.locator("#filters").focus();
    await keysReady(run, main);
    const moved = await run.wins();
    const n = (await helpEvents(run)).length;
    const to = await press(run, VK.F1);
    const chosen = (await poll(() => helpEvents(run), (e) => e.length > n)).slice(n).map((e) => e.entry);
    w = await inFront(run, "help");
    c.check(
      "F1: with the pointer moved off the tracer onto the main window, the tracer's last setting under the pointer counts no more, though its page never heard the pointer leave: Help at the main window's control with the focus (Windows says which window is under the pointer)",
      to === "main" && same(chosen, ["set-best-fit-filter-counts"]) && same(moved.hover, [["tracer", "tr-target-line"]]) && moved.pointer === "main" &&
        isInFront(w, "help"),
      { to, chosen, hover: moved.hover, pointer: moved.pointer },
    );
    await closeByX(run, "help");
    await inFront(run, "main");
    await pointAt(run, tracer, "tracer", "#graph-target");
    const find = await openFind(run);
    const behind = await f1(run, find, "#sure");
    c.check(
      "F1: with Find open, the pointer over the tracer (which waits behind Find) counts no more: Help at Find's control with the focus",
      behind.to === "find" && behind.entry === "set-pk-f-sure",
      { to: behind.to, entry: behind.entry },
    );
    await settle(run);
    await run.call("win_resize", { label: "main", w: was.inner[0], h: was.inner[1] });
    await run.call("place", { label: "main", x: (was.frame[0] - was.area[0]) / was.scale, y: (was.frame[1] - was.area[1]) / was.scale });
    c.done();
  });

  it("F1 in the tracer, a window of its own, opens Help as a window of its own (GH-F02)", async (t) => {
    const c = new Checks(t.fullName);
    await settle(run);
    const main = await run.window("main");
    const tracer = await openBy(run, main, "Trace a graph image", "tracer");
    await inFront(run, "tracer");
    const { to, entry } = await f1(run, tracer, "#graph-target");
    const w = await inFront(run, "help");
    c.check(
      "F1: in the tracer (a window of its own), F1 on a tagged control opens its entry in Help, which blocks nothing, as before",
      to === "tracer" && entry === "tr-target-line" && w.stack.length === 0 && w.windows.help.owner === "" && w.windows.tracer.enabled && w.windows.main.enabled,
      { to, entry, w },
    );
    await settle(run);
    c.done();
  });

  it("a minimized Help comes back with F1 and with the Help button, maximized as it was (GH-H02)", async (t) => {
    const c = new Checks(t.fullName);
    await settle(run);
    const main = await run.window("main");
    const seen: Record<string, boolean[]> = {};
    for (const [way, maximized] of [["F1", false], ["the Help button", false], ["F1", true], ["the Help button", true]] as const) {
      await main.getByRole("button", { name: "Help", exact: true }).click();
      await inFront(run, "help");
      await run.call("set_state", { label: "help", state: maximized ? "maximized" : "normal" });
      await run.until((x) => x.windows.help.maximized === maximized);
      await run.call("set_state", { label: "help", state: "minimized" });
      let w = await run.until((x) => x.windows.help.minimized);
      const before = w.windows.help.minimized;
      await run.call("activate", { label: "main" });
      await inFront(run, "main");
      if (way === "F1") await f1(run, main, "#filters");
      else await main.getByRole("button", { name: "Help", exact: true }).click();
      w = await run.until((x) => isInFront(x, "help") && !x.windows.help.minimized);
      seen[`${way}, maximized ${maximized}`] = [before, w.windows.help.shown, w.windows.help.minimized, w.windows.help.maximized];
      await run.call("set_state", { label: "help", state: "normal" });
      await settle(run);
    }
    c.check(
      "Help: a minimized Help comes back with F1 and with the Help button, in view and not minimized; a maximized Help comes back maximized",
      same(seen, {
        "F1, maximized false": [true, true, false, false],
        "the Help button, maximized false": [true, true, false, false],
        "F1, maximized true": [true, true, false, true],
        "the Help button, maximized true": [true, true, false, true],
      }),
      seen,
    );
    c.done();
  });

  it("a held F1 in Find opens Help once (GH-F04)", async (t) => {
    const c = new Checks(t.fullName);
    await settle(run);
    const find = await openFind(run);
    await find.locator("#sure").focus();
    await keysReady(run, find);
    // (the F1 keydowns that reach Find's page: the press it acts on, and repeats it drops while it asks for Help; once
    // Find waits it has no keyboard, so later repeats reach no page, as Qt drops them in a blocked window)
    const f1Keys = async () => [...(await keysOf(find)), ...(await droppedOf(find))].filter((k) => k === "F1").length;
    const acted = async () => (await keysOf(find)).filter((k) => k === "F1").length;
    const [keys, actedBefore, helps, events] = [await f1Keys(), await acted(), (await helpsOf(find)).length, (await helpEvents(run)).length];
    const to = await press(run, VK.F1, 3);
    await run.window("help");
    await inFront(run, "help");
    const got = {
      to,
      reached: (await f1Keys()) - keys,
      actedOn: (await acted()) - actedBefore,
      helps: (await helpsOf(find)).length - helps,
      opens: (await helpEvents(run)).length - events,
    };
    c.check(
      "F1: a held F1 in Find (its repeats) opens Help once",
      got.to === "find" && got.reached >= 1 && got.reached <= 4 && got.actedOn === 1 && got.helps === 1 && got.opens === 1,
      got,
    );
    await settle(run);
    c.done();
  });

  it("the run ends cleanly: nothing on the owner's desktop, the owner's focus never taken, nothing left running", async (t) => {
    const c = new Checks(t.fullName);
    endChecks(c, await run.stop());
    c.done();
  });
});
