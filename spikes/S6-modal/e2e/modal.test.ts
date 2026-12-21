// Spike S6's checks of the windows that block the others (EW-F02, EW-S01, GH-H15, GH-F02): owned windows, every
// other window of the app waiting, hidden until ready, centred, Help over each blocking window, the activation and
// the keyboard given back on close, taskbar buttons. One start of the test build for the file (plan 4.4), on a desktop
// of its own; real keys as Windows delivers them (S2's posted messages), the rest through Playwright (S1).
//   cargo build, then npm test (in spikes\S6-modal)

import { after, before, describe, it } from "node:test";
import { Checks, Run, TIME_FACTOR, type WinState, type Wins } from "./harness.ts";
import { closeByX, endChecks, escape, f1On, inFront, isInFront, keysOf, keysReady, openBy, placedOver, same } from "./steps.ts";

/** Each window as Windows first showed it in front, for the taskbar check at the end; Help also once owned. */
const seen: Record<string, WinState> = {};
let helpOwned: WinState | undefined;
function record(w: Wins): void {
  for (const [label, x] of Object.entries(w.windows)) if (x.shown && !seen[label]) seen[label] = x;
  if (w.windows.help?.shown && w.windows.help.owner && !helpOwned) helpOwned = w.windows.help;
}

const sameSize = (a: number[], b: number[]) => Math.abs(a[0] - b[0]) <= 0.5 && Math.abs(a[1] - b[1]) <= 0.5;

describe("the windows that block the others, on a test build shown on a desktop of its own", { timeout: 120_000 * TIME_FACTOR }, () => {
  let run: Run;
  before(async () => {
    run = await Run.start({ run: `modal-${process.pid}` });
  });
  after(async () => {
    await run?.stop();
  });

  it("Find opens over the main window, which waits until Find closes and then takes input again (EW-F02)", async (t) => {
    const c = new Checks(t.fullName);
    const main = await run.window("main");
    let w = await inFront(run, "main");
    record(w);
    // (the tracer and Adjust the target first: Find blocks them too, as 1.7.17's application-modal windows do)
    await openBy(run, main, "Trace a graph image", "tracer");
    w = await inFront(run, "tracer");
    record(w);
    const tr = w.windows.tracer;
    c.check("the tracer opens as a window of its own, with its taskbar button, and blocks nothing", tr.owner === "" && tr.taskbar_button && w.windows.main.enabled && w.stack.length === 0, w);
    await openBy(run, main, "Adjust", "adjust");
    w = await inFront(run, "adjust");
    record(w);
    const adj = w.windows.adjust;
    c.check(
      "Adjust the target opens in front of the main window, owned by it, with no taskbar button, and blocks nothing",
      adj.owner === "main" && !adj.taskbar_button && adj.title === "Adjust the target" && w.windows.main.enabled && w.windows.tracer.enabled && w.stack.length === 0,
      w,
    );
    const find = await openBy(run, main, "Find", "find");
    w = await inFront(run, "find");
    record(w);
    const f = w.windows.find;
    c.check("Find a measurement opens owned by the main window, with no taskbar button of its own", f.owner === "main" && !f.taskbar_button && f.title === "Find a measurement", f);
    c.check(
      "while Find is open the main window waits (Windows gives it no input), and so do the tracer and Adjust the target",
      !w.windows.main.enabled && !w.windows.tracer.enabled && !w.windows.adjust.enabled && f.enabled && same(w.stack, ["find"]),
      w,
    );
    c.check(
      "Find shows only once its page has said ready: hidden when made, its first show after the page said ready, one show",
      f.hidden_at_build === true && f.ready_ms !== null && f.first_show_ms !== null && f.first_show_ms >= f.ready_ms && f.shows === 1 && f.hides === 0,
      f,
    );
    c.check(
      "Find opens centred over the main window (moved inside the work area if need be) at the size fit_to_screen gives, its smallest size too",
      placedOver(f.frame, w.windows.main.frame, f.area) && f.frame_inside_area && f.fit !== null && sameSize(f.inner, f.fit.open) && sameSize(f.smallest_inner, f.fit.smallest as number[]),
      { find: f, main: w.windows.main.frame },
    );
    c.check("Find is the active window, and its page has the keyboard", w.active === "find" && w.keyboard === "find", w);
    const mainKeys = (await keysOf(main)).length;
    const went = await keysReady(run, find);
    c.check("a key pressed now goes to Find's page, not to the main window's", went === "find" && (await keysOf(main)).length === mainKeys, { went, mainKeys });
    w = await escape(run, find, "find", "main");
    c.check("Esc closes Find and lets it go: its window and its page are gone", !w.windows.find && !(await run.isOpen("find")), w);
    c.check(
      "once Find has closed, the main window, the tracer and Adjust the target take input again",
      w.windows.main.enabled && w.windows.tracer.enabled && w.windows.adjust.enabled && w.stack.length === 0,
      w,
    );
    const focused = await main.evaluate(() => document.activeElement?.id ?? "");
    const back = await keysReady(run, main);
    c.check(
      "the main window gets the activation, and its page the keyboard, back on the control that had the focus (Find)",
      isInFront(w, "main") && focused === "find" && back === "main",
      { active: w.active, keyboard: w.keyboard, focused, back },
    );
    await closeByX(run, "adjust");
    await closeByX(run, "tracer");
    c.done();
  });

  it("Sources opens over Find, owned by Find, and Find waits; Esc closes it and Find takes input again (EW-S01)", async (t) => {
    const c = new Checks(t.fullName);
    const main = await run.window("main");
    const find = await openBy(run, main, "Find", "find");
    await inFront(run, "find");
    const src = await openBy(run, find, "Sources", "sources");
    let w = await inFront(run, "sources");
    record(w);
    const s = w.windows.sources;
    c.check('Sources opens over Find, owned by it, titled "Sources: where Find looks", with no taskbar button', s.owner === "find" && s.title === "Sources: where Find looks" && !s.taskbar_button, s);
    c.check(
      "while Sources is open, Find and the main window wait; Sources alone takes input",
      !w.windows.find.enabled && !w.windows.main.enabled && s.enabled && same(w.stack, ["find", "sources"]) && isInFront(w, "sources"),
      w,
    );
    c.check(
      "Sources opens centred over Find (moved inside the work area if need be) at the size fit_to_screen gives, its smallest size too",
      placedOver(s.frame, w.windows.find.frame, s.area) && s.frame_inside_area && s.fit !== null && sameSize(s.inner, s.fit.open) && sameSize(s.smallest_inner, s.fit.smallest as number[]),
      { sources: s, find: w.windows.find.frame },
    );
    w = await escape(run, src, "sources", "find");
    const focused = await find.evaluate(() => document.activeElement?.id ?? "");
    c.check(
      "Esc closes Sources: Find takes input again, with the activation and the keyboard, back on the control that had the focus; the main window still waits",
      !w.windows.sources && isInFront(w, "find") && focused === "sources" && !w.windows.main.enabled && same(w.stack, ["find"]),
      { w, focused },
    );
    await escape(run, find, "find", "main");
    c.done();
  });

  it("F1 in each window that blocks the others opens Help over it; closed, that window takes input again (GH-H15, GH-F02)", async (t) => {
    const c = new Checks(t.fullName);
    const main = await run.window("main");
    const find = await openBy(run, main, "Find", "find");
    await inFront(run, "find");
    let r = await f1On(run, "find", find, "#sure", "set-pk-f-sure", record);
    c.check(
      "F1: in Find… (it blocks the other windows), F1 on Known rig opens its entry in Help; Help is in front and takes input, Find… stays open and is the top window again when Help closes",
      r.ok,
      r.seen,
    );
    const src = await openBy(run, find, "Sources", "sources");
    await inFront(run, "sources");
    r = await f1On(run, "sources", src, "#folders", "set-library-folders", record);
    c.check("F1: in Sources (over Find…: two windows that block the others), F1 on the folders opens their entry in Help, in front and with input; Sources stays open", r.ok, r.seen);
    await escape(run, src, "sources", "find");
    const wait = await openBy(run, find, "Trace Truthear Gate", "wait");
    const w = await inFront(run, "wait");
    record(w);
    c.check(
      "the wait for a picture opens over Find, owned by it, with no taskbar button; Find and the main window wait",
      w.windows.wait.owner === "find" && !w.windows.wait.taskbar_button && w.windows.wait.title === "Image from the website" && !w.windows.find.enabled && !w.windows.main.enabled,
      w,
    );
    r = await f1On(run, "wait", wait, "#paste", "pw-paste", record);
    c.check("F1: in the wait for a picture (over Find…), F1 on Paste the image opens its entry in Help, which is in front and takes input; the wait stays open", r.ok, r.seen);
    await escape(run, wait, "wait", "find");
    await escape(run, find, "find", "main");
    for (const [button, label, selector, entry, name] of [
      ["Other measurements of this model", "others", "#model", "cmp-q", "F1: in Which measurement, F1 on the model's box opens its entry in Help, in front and with input; the window stays open"],
      ["History", "history", "#this-only", "hist-this", "F1: in History, F1 on Only this IEM opens its entry in Help, in front and with input; History stays open"],
      ["All 2 results", "results", null, null, "F1: in All results (no control there takes the focus), F1 opens Help at its page, over the window, in front and with input; All results stays open"],
    ] as const) {
      const page = await openBy(run, main, button, label);
      const x = await inFront(run, label);
      record(x);
      const opened = x.windows[label].owner === "main" && !x.windows[label].taskbar_button && !x.windows.main.enabled && same(x.stack, [label]);
      r = await f1On(run, label, page, selector, entry, record);
      c.check(name, opened && r.ok, { opened: x.windows[label], ...r.seen });
      await escape(run, page, label, "main");
    }
    c.done();
  });

  it("taskbar buttons: the main window, the tracer and Help have one each, Help also over a blocking window; the owned windows have none", (t) => {
    const c = new Checks(t.fullName);
    const buttons = Object.fromEntries(Object.entries(seen).map(([label, x]) => [label, x.taskbar_button]));
    c.check(
      "by Windows' rule (no owner, or WS_EX_APPWINDOW), the main window, the tracer and Help have a taskbar button; Find, Sources, the wait, Other measurements, History, All results and Adjust the target have none",
      same(buttons, { ...buttons, main: true, tracer: true, help: true, find: false, sources: false, wait: false, others: false, history: false, results: false, adjust: false }) && Object.keys(buttons).length === 10,
      buttons,
    );
    c.check("Help over a blocking window, owned by it, keeps its taskbar button (WS_EX_APPWINDOW)", !!helpOwned && helpOwned.owner !== "" && helpOwned.appwindow && helpOwned.taskbar_button, helpOwned);
    c.done();
  });

  it("the run ends cleanly: nothing on the owner's desktop, the owner's focus never taken, nothing left running", async (t) => {
    const c = new Checks(t.fullName);
    endChecks(c, await run.stop());
    c.done();
  });
});
