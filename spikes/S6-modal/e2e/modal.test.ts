// Spike S6's checks of the windows that block the others (EW-F02, EW-S01, GH-H15, GH-F02): owned windows, every
// other window of the app waiting, hidden until ready, centred, Help over each blocking window, the activation and
// the keyboard given back on close, taskbar buttons. One start of the test build for the file (plan 4.4), on a desktop
// of its own; real keys as Windows delivers them (S2's posted messages), the rest through Playwright (S1).
//   cargo build, then npm test (in spikes\S6-modal)

import { after, before, describe, it } from "node:test";
import type { Page } from "playwright";
import { Checks, Run, TIME_FACTOR, type WinState, type Wins } from "./harness.ts";
import {
  VK,
  closeByApp,
  closeByX,
  droppedOf,
  endChecks,
  escape,
  f1,
  f1On,
  inFront,
  isInFront,
  keysOf,
  keysReady,
  openBy,
  placedOver,
  poll,
  press,
  same,
  settle,
} from "./steps.ts";

/** Each window as Windows first showed it in front, for the taskbar check at the end; Help also once owned. */
const seen: Record<string, WinState> = {};
let helpOwned: WinState | undefined;
function record(w: Wins): void {
  for (const [label, x] of Object.entries(w.windows)) if (x.shown && !seen[label]) seen[label] = x;
  if (w.windows.help?.shown && w.windows.help.owner && !helpOwned) helpOwned = w.windows.help;
}

const sameSize = (a: number[], b: number[]) => Math.abs(a[0] - b[0]) <= 0.5 && Math.abs(a[1] - b[1]) <= 0.5;

/** How many times the test build made a window, and how many requests for it it answered (its log). */
async function counts(run: Run, label: string): Promise<{ made: number; asked: number }> {
  const log = await run.log();
  const of = (event: string) => log.filter((e) => e.event === event && e.window === label).length;
  return { made: of("made"), asked: of("asked") };
}

/** A command called from `page` without waiting for its answer, and without the page's own rules (a page asking for a
 * window drops keys until the answer; this request doesn't): Rust's side alone. */
function fire(page: Page, command: string, args: Record<string, unknown>): Promise<void> {
  return page.evaluate(
    ([c, a]) => {
      const inv = (window as unknown as { __TAURI__: { core: { invoke: (c: string, a: unknown) => Promise<unknown> } } }).__TAURI__.core.invoke;
      void inv(c as string, a).catch(() => {});
    },
    [command, args] as const,
  );
}

/** Two requests for a window from `page` at the same moment, as a page that asks twice does: their answers. */
function twice(page: Page, command: string, args: Record<string, unknown>): Promise<string[]> {
  return page.evaluate(
    ([c, a]) => {
      const inv = (window as unknown as { __TAURI__: { core: { invoke: (c: string, a: unknown) => Promise<unknown> } } }).__TAURI__.core.invoke;
      const one = () => inv(c as string, a).then(String, (e) => `refused: ${e}`);
      return Promise.all([one(), one()]);
    },
    [command, args] as const,
  );
}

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

  it("two requests for a window at once open one window: Find twice, a double-click on Find, Help twice, a double-click on Help (EW-F02, GH-H02)", async (t) => {
    const c = new Checks(t.fullName);
    const main = await run.window("main");
    await inFront(run, "main");
    let before = await counts(run, "find");
    const answers = await twice(main, "win_open", { label: "find", from: "main", args: { kind: "measurement" } });
    let find = await run.window("find");
    let w = await inFront(run, "find");
    let now = await counts(run, "find");
    c.check(
      "two requests for Find at once: one makes it, the other finds it being made (no refusal)",
      same([...answers].sort(), ["being made", "made"]) && now.asked - before.asked === 2,
      answers,
    );
    c.check(
      "two requests for Find at once open one Find, and the main window waits until it closes",
      now.made - before.made === 1 && (await run.pagesOf("find")) === 1 && same(w.stack, ["find"]) && !w.windows.main.enabled && isInFront(w, "find"),
      { made: now.made - before.made, stack: w.stack, main: w.windows.main.enabled, active: w.active, keyboard: w.keyboard },
    );
    w = await escape(run, find, "find", "main");
    c.check("Find closed: the main window takes input again, in front", isInFront(w, "main") && w.stack.length === 0, w);

    before = await counts(run, "find");
    await main.getByRole("button", { name: "Find", exact: true }).dblclick();
    find = await run.window("find");
    now = await poll(() => counts(run, "find"), (x) => x.asked - before.asked >= 2);
    w = await inFront(run, "find");
    c.check(
      "a double-click on Find (both clicks reach the page: the driver's reach a window that waits) opens one Find, and the main window waits",
      now.asked - before.asked === 2 && now.made - before.made === 1 && (await run.pagesOf("find")) === 1 && same(w.stack, ["find"]) && !w.windows.main.enabled && isInFront(w, "find"),
      { asked: now.asked - before.asked, made: now.made - before.made, stack: w.stack, main: w.windows.main.enabled },
    );
    await escape(run, find, "find", "main");

    // (Help is made at its first request: dropped first, so each part here makes it)
    await run.call("drop_help");
    await run.until((x) => !x.windows.help);
    before = await counts(run, "help");
    await main.getByRole("button", { name: "Help", exact: true }).dblclick();
    await run.window("help");
    now = await poll(() => counts(run, "help"), (x) => x.asked - before.asked >= 2);
    w = await inFront(run, "help");
    c.check(
      "a double-click on the Help button makes one Help, a window of its own, shown once",
      now.asked - before.asked === 2 && now.made - before.made === 1 && (await run.pagesOf("help")) === 1 && w.windows.help.shows === 1 && w.windows.help.owner === "" && w.stack.length === 0,
      { asked: now.asked - before.asked, made: now.made - before.made, pages: await run.pagesOf("help"), help: w.windows.help },
    );
    await closeByX(run, "help");
    await run.call("drop_help");
    await run.until((x) => !x.windows.help);
    await inFront(run, "main");
    find = await openBy(run, main, "Find", "find");
    await inFront(run, "find");
    before = await counts(run, "help");
    const helpAnswers = await twice(find, "help_open", { entry: null, from: "find" });
    await run.window("help");
    w = await inFront(run, "help");
    now = await counts(run, "help");
    c.check(
      "two requests for Help at once over Find make one Help, over Find, blocking the others, shown once",
      same([...helpAnswers].sort(), ["being made", "made"]) && now.made - before.made === 1 && (await run.pagesOf("help")) === 1 && same(w.stack, ["find", "help"]) && w.windows.help.owner === "find" && w.windows.help.shows === 1 && !w.windows.find.enabled,
      { answers: helpAnswers, made: now.made - before.made, stack: w.stack, help: w.windows.help },
    );
    await closeByX(run, "help");
    await inFront(run, "find");

    // (a request in the moment of Find's close, from the main page, whose code still runs while the window waits:
    // before the close runs it finds Find open, during it waits for Find to go)
    const outcomes: unknown[] = [];
    let consistent = true;
    for (const delay of [0, 1, 2, 4]) {
      const pair = await main.evaluate((ms) => {
        const inv = (window as unknown as { __TAURI__: { core: { invoke: (c: string, a: unknown) => Promise<unknown> } } }).__TAURI__.core.invoke;
        const closed = inv("win_close", { label: "find" }).then(() => "closed", (e) => `refused: ${e}`);
        const asked = new Promise<string>((r) => {
          setTimeout(() => r(inv("win_open", { label: "find", from: "main", args: { kind: "measurement" } }).then(String, (e) => `refused: ${e}`)), ms);
        });
        return Promise.all([closed, asked]);
      }, delay).catch((e) => ["page gone", String(e)]);
      w = await run.until((x) => (!x.windows.find && isInFront(x, "main")) || (!!x.windows.find?.shown && isInFront(x, "find")));
      const pages = await run.pagesOf("find");
      const ok = pair[1] === "made"
        ? same(w.stack, ["find"]) && !w.windows.main.enabled && isInFront(w, "find") && pages === 1
        : pair[1] === "in front" && w.stack.length === 0 && isInFront(w, "main") && w.windows.main.enabled && pages === 0;
      consistent &&= ok;
      outcomes.push({ delay, answers: pair, stack: w.stack });
      if (!w.windows.find) {
        await run.invoke(main, "win_open", { label: "find", from: "main", args: { kind: "measurement" } });
        await inFront(run, "find");
      }
      find = await run.window("find");
    }
    c.check(
      "a request for Find in the moment of its close leaves one state: Find closed and the main window in front, or a new Find over a waiting main window",
      consistent,
      outcomes,
    );
    await escape(run, find, "find", "main");
    c.done();
  });

  it("a key typed before a blocking window shows reaches no window: Esc after Sources and after Trace, F1 then Esc, a key on the main window after Find is asked for (EW-F02, rule 3)", async (t) => {
    const c = new Checks(t.fullName);
    const main = await run.window("main");
    /** Only the main window open, then Find over it, in front: each part starts there, whatever the last part left. */
    const findAgain = async (): Promise<Page> => {
      await settle(run);
      const page = await openBy(run, main, "Find", "find");
      await inFront(run, "find");
      return page;
    };
    /** The moment's end: the window asked for in front, or Find gone (closed by a key that reached it). */
    const outcome = (label: string) => run.until((x) => isInFront(x, label) || !x.windows.find);
    /** The keys a page acted on since the `n`th, or why they can't be read. */
    const since = (page: Page, n: number) => keysOf(page).then((k) => k.slice(n), () => "its page is gone");

    let n = 0;
    let w: Wins;

    // (a key on the main window: posted once it waits for Find, then at once after a click on Find)
    await settle(run);
    await main.locator("#filters").focus();
    await keysReady(run, main);
    const text = await main.locator("#filters").inputValue();
    n = (await keysOf(main)).length;
    await fire(main, "win_open", { label: "find", from: "main", args: { kind: "measurement" } });
    w = await run.until((x) => x.windows.main.enabled === false);
    const mainWaits = { find: !!w.windows.find?.shown, active: w.active, keyboard: w.keyboard };
    const typed = await press(run, VK.A);
    w = await inFront(run, "find");
    const after = { keys: (await keysOf(main)).slice(n), text: await main.locator("#filters").inputValue() };
    await settle(run);
    n = (await keysOf(main)).length;
    await main.getByRole("button", { name: "Find", exact: true }).click();
    const typedAtOnce = await press(run, VK.A);
    const w2 = await inFront(run, "find");
    const atOnceKeys = (await keysOf(main)).slice(n);
    c.check(
      "a key typed on the main window after Find is asked for reaches no window: the main page acts on none (its box keeps its text), and Find opens in front",
      !mainWaits.find && mainWaits.keyboard === "" && typed === "main (no keyboard)" && after.keys.length === 0 && after.text === text && isInFront(w, "find") &&
        atOnceKeys.length === 0 && isInFront(w2, "find"),
      { mainWaits, typed, after, text, typedAtOnce, atOnceKeys, dropped_by_page: await droppedOf(main) },
    );

    // (a request that doesn't drop keys in its page: Rust's side alone; the keys are posted once Find waits, while
    // Sources' web view is being made)
    let find = await findAgain();
    await keysReady(run, find);
    n = (await keysOf(find)).length;
    await fire(find, "win_open", { label: "sources", from: "find" });
    w = await run.until((x) => x.windows.find?.enabled === false);
    const moment = { sources: !!w.windows.sources?.shown, active: w.active, keyboard: w.keyboard };
    const esc = await press(run, VK.ESCAPE);
    const altF4 = await run.call<string>("post_key", { vk: VK.F4, alt: true }).catch((e) => `refused: ${e}`);
    w = await outcome("sources");
    let acted = await since(find, n);
    c.check(
      "while Sources is being made, Find waits with no keyboard: an Esc then reaches no page and an Alt+F4 closes nothing; Sources opens over Find",
      !moment.sources && moment.active === "find" && moment.keyboard === "" && esc === "find (no keyboard)" && altF4 === "find (no keyboard)" &&
        isInFront(w, "sources") && same(w.stack, ["find", "sources"]) && Array.isArray(acted) && !acted.includes("Escape") && w.windows.find.keys_dropped >= 2,
      { moment, esc, altF4, stack: w.stack, active: w.active, keyboard: w.keyboard, acted, dropped_by_find: w.windows.find?.keys_dropped },
    );

    // (the page's own request: Esc posted at once after the click)
    find = await findAgain();
    n = (await keysOf(find)).length;
    await find.getByRole("button", { name: "Trace Truthear Gate", exact: true }).click();
    const escWait = await press(run, VK.ESCAPE);
    w = await outcome("wait");
    acted = await since(find, n);
    c.check(
      "Esc pressed at once after Trace on a row: Find, which asked for the wait, doesn't act on it (its page drops it, or no window has the keyboard); the wait opens over Find",
      isInFront(w, "wait") && same(w.stack, ["find", "wait"]) && Array.isArray(acted) && !acted.includes("Escape"),
      { escWait, stack: w.stack, active: w.active, acted, dropped_by_page: await droppedOf(find).catch(() => "its page is gone") },
    );

    // (Help made anew, its longest wait: F1 and Esc posted in one step, two keys typed before the app can act on the
    // first, so both reach Find's page before Rust's step)
    await settle(run);
    await run.call("drop_help");
    await run.until((x) => !x.windows.help);
    find = await findAgain();
    await find.locator("#sure").focus();
    await keysReady(run, find);
    n = (await keysOf(find)).length;
    const atOnce = await run.call<string>("post_key", { vk: VK.F1, then: VK.ESCAPE });
    w = await outcome("help");
    acted = await since(find, n);
    c.check(
      "F1 then Esc at once in Find: Help opens over Find, and Find stays open (its page asked for Help, so it drops the Esc)",
      atOnce === "find, then find" && isInFront(w, "help") && same(w.stack, ["find", "help"]) && w.windows.help.owner === "find" &&
        Array.isArray(acted) && !acted.includes("Escape"),
      { atOnce, stack: w.stack, acted, dropped_by_page: await droppedOf(find).catch(() => "its page is gone") },
    );

    // (Help made anew again: Esc posted once Find waits for it)
    await settle(run);
    await run.call("drop_help");
    await run.until((x) => !x.windows.help);
    find = await findAgain();
    await keysReady(run, find);
    n = (await keysOf(find)).length;
    await press(run, VK.F1);
    w = await run.until((x) => x.windows.find?.enabled === false);
    const waiting = { help: !!w.windows.help?.shown, active: w.active, keyboard: w.keyboard };
    const escHelp = await press(run, VK.ESCAPE);
    w = await outcome("help");
    acted = await since(find, n);
    c.check(
      "Esc pressed once Find waits for Help, before Help shows: no window has the keyboard, Find stays open and Help opens over it",
      !waiting.help && waiting.keyboard === "" && escHelp === "find (no keyboard)" && isInFront(w, "help") && same(w.stack, ["find", "help"]) &&
        w.windows.help.owner === "find" && Array.isArray(acted) && !acted.includes("Escape"),
      { waiting, escHelp, stack: w.stack, acted },
    );

    await settle(run);
    c.done();
  });

  it("a window asked for while Find is open waits behind Find, and Find keeps the activation and the keyboard (rule 3)", async (t) => {
    const c = new Checks(t.fullName);
    const main = await run.window("main");
    await openBy(run, main, "Adjust", "adjust");
    await inFront(run, "adjust");
    const find = await openBy(run, main, "Find", "find");
    await inFront(run, "find");
    // (a late request from a page: the main page waits, but a page's code can still ask)
    await run.invoke(main, "win_open", { label: "tracer", from: "main" });
    await run.window("tracer");
    let w = await run.until((x) => !!x.windows.tracer?.shown && isInFront(x, "find"));
    const tr = w.windows.tracer;
    c.check(
      "the tracer, made while Find is open, shows under Find and waits; Find keeps the activation and the keyboard",
      tr.shown && !tr.enabled && tr.z > w.windows.find.z && isInFront(w, "find") && same(w.stack, ["find"]),
      { tracer: { enabled: tr.enabled, z: tr.z, activations: tr.activations }, find: w.windows.find.z, active: w.active, keyboard: w.keyboard },
    );
    const adjust = await run.window("adjust");
    await run.invoke(main, "win_open", { label: "adjust", from: "main" });
    w = await run.until((x) => isInFront(x, "find"));
    const [findKeys, adjustKeys] = [(await keysOf(find)).length, (await keysOf(adjust)).length];
    const went = await keysReady(run, find);
    c.check(
      "Adjust the target asked for again while Find is open comes up under Find and still waits: Find keeps the activation, and a key goes to Find",
      isInFront(w, "find") && !w.windows.adjust.enabled && w.windows.adjust.z > w.windows.find.z && went === "find" && (await keysOf(adjust)).length === adjustKeys && (await keysOf(find)).length > findKeys,
      { active: w.active, keyboard: w.keyboard, adjust: w.windows.adjust.enabled, went },
    );
    await run.call("set_state", { label: "main", state: "minimized" });
    w = await run.until((x) => x.windows.main.minimized && !x.windows.find.shown);
    const hidden = w.windows.main.minimized && !w.windows.find.shown;
    await run.invoke(main, "win_open", { label: "find", from: "main" });
    w = await run.until((x) => isInFront(x, "find") && !x.windows.main.minimized);
    c.check(
      "Find asked for again while the main window is minimized (Windows hides Find with it): the main window comes back and Find is in front",
      hidden && !w.windows.main.minimized && w.windows.main.shown && isInFront(w, "find") && same(w.stack, ["find"]),
      { hidden, main: w.windows.main, active: w.active, keyboard: w.keyboard },
    );
    w = await escape(run, find, "find", "main");
    c.check(
      "Find closed: the main window, the tracer and Adjust the target take input again",
      w.windows.main.enabled && w.windows.tracer.enabled && w.windows.adjust.enabled && isInFront(w, "main"),
      w,
    );
    await closeByX(run, "tracer");
    await closeByX(run, "adjust");
    c.done();
  });

  it("a blocking window asked for over Help still blocks when the window under Help closes; Help then goes over it (rule 3)", async (t) => {
    const c = new Checks(t.fullName);
    const main = await run.window("main");
    const find = await openBy(run, main, "Find", "find");
    await inFront(run, "find");
    await f1(run, find, "#sure");
    await inFront(run, "help");
    // (a late request from Find's page, which waits under Help)
    await run.invoke(find, "win_open", { label: "sources", from: "find" });
    const src = await run.window("sources");
    let w = await inFront(run, "sources");
    c.check(
      "Sources asked for from Find while Help is over Find goes over Help, owned by Help, and alone takes input",
      same(w.stack, ["find", "help", "sources"]) && w.windows.sources.owner === "help" && isInFront(w, "sources") && !w.windows.help.enabled && !w.windows.find.enabled,
      { stack: w.stack, owner: w.windows.sources.owner, active: w.active },
    );
    w = await closeByApp(run, "find");
    w = await run.until((x) => same(x.stack, ["sources"]) && isInFront(x, "sources"));
    c.check(
      "Find closes under Help: Help blocks nothing any more, but Sources still does: Sources alone takes input, Help and the main window wait",
      same(w.stack, ["sources"]) && isInFront(w, "sources") && !w.windows.help.enabled && w.windows.help.owner === "" && !w.windows.main.enabled && w.windows.sources.owner === "main",
      { stack: w.stack, help: w.windows.help, main: w.windows.main.enabled, sources: w.windows.sources.owner },
    );
    // (the pointer on the word Folders, which has no Help entry in 1.7.17 either, then on the list of folders)
    const label = await src.locator("label[for=folders]").boundingBox();
    if (label) await src.mouse.move(label.x + label.width / 2, label.y + label.height / 2);
    const onLabel = await f1(run, src, null);
    await closeByX(run, "help");
    await inFront(run, "sources");
    const list = await src.locator("#folders").boundingBox();
    if (list) await src.mouse.move(list.x + list.width / 2, list.y + 8);
    const onList = await f1(run, src, null);
    w = await inFront(run, "help");
    c.check(
      "F1 in Sources with the pointer on the list of folders opens set-library-folders (the owner's look, step 5); on the word Folders above it, Help's start page, as 1.7.17 tags only the list",
      onList.entry === "set-library-folders" && onLabel.entry === "",
      { onLabel: onLabel.entry, onList: onList.entry },
    );
    c.check(
      "F1 in Sources then puts Help over Sources, and Sources is first handed to the main window, so no window owns its own owner",
      same(w.stack, ["sources", "help"]) && w.windows.help.owner === "sources" && w.windows.sources.owner === "main" && isInFront(w, "help"),
      { stack: w.stack, help: w.windows.help.owner, sources: w.windows.sources.owner },
    );
    await closeByX(run, "help");
    await inFront(run, "sources");
    w = await escape(run, src, "sources", "main");
    c.check("Sources closed: every window takes input again, the main window in front", w.stack.length === 0 && isInFront(w, "main") && w.windows.main.enabled, w);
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
    const boxes = Object.fromEntries(Object.entries(seen).map(([label, x]) => [label, [x.minimize_box, x.maximize_box]]));
    const yes = [true, true];
    const no = [false, false];
    c.check(
      "title bar buttons: the main window (Windows' styles kept for Snap; its page draws them), the tracer and Help have minimize and maximize; Find, Sources, the wait, Other measurements, History, All results and Adjust the target have only the ✕, as 1.7.17's dialogs",
      same(boxes, { ...boxes, main: yes, tracer: yes, help: yes, find: no, sources: no, wait: no, others: no, history: no, results: no, adjust: no }) && Object.keys(boxes).length === 10,
      boxes,
    );
    const titles = Object.fromEntries(Object.entries(seen).map(([label, x]) => [label, x.title]));
    c.check(
      "each window's title is today's words (EW-F01, EW-S01 less its \"…\", EW-O01, EW-R01, EW-H01, TR-1101, GH-H02, TR-101, EQ-ADJ-01, SH-WN-01)",
      same(titles, {
        ...titles,
        main: "AutoEQ Studio",
        find: "Find a measurement",
        sources: "Sources: where Find looks",
        others: "Other measurements of this model",
        results: "All 2 results of #1",
        history: "History",
        wait: "Image from the website",
        help: "Help - AutoEQ Studio",
        tracer: "Trace a graph image - AutoEQ Studio",
        adjust: "Adjust the target",
      }) && Object.keys(titles).length === 10,
      titles,
    );
    c.done();
  });

  it("the run ends cleanly: nothing on the owner's desktop, the owner's focus never taken, nothing left running", async (t) => {
    const c = new Checks(t.fullName);
    endChecks(c, await run.stop());
    c.done();
  });
});
