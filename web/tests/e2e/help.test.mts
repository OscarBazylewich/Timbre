// The Help window on the test build (plan 3.6, W13; spikes\S6-modal\DECISION.md's rules 5, 6 and 8): its page at the
// entry asked for, F1 in Help, the window's smallest size and a laptop's screen, and Help over the windows that block
// the others (GH-H02, H03, H15, H16, GH-F01 to F06). Ported from tests\eq_screen\test_help_f1.py and
// tests\ui\test_help_f1.py (names kept), as S6's spike ported them on its stand-in pages.
//
// F1 is a real key, as Windows delivers it to a window's page, whose F1 rule src\App.svelte puts in. The main window,
// Find, Sources, the wait, Other measurements, History and the tracer show no screen of their own yet (their units
// build them): F1 there is pressed on a stand-in for the window's control, tagged with that control's Help key. A link
// elsewhere and the Help button ask Rust for Help directly (help_open: an entry, or none). One start of the test build
// for the file; each test starts and ends with only the main window open (settle).
//
// With AUTOEQSTUDIO_PICTURES=<folder>, the last test also takes pictures of the Help window, light and dark, into it.

import { after, before, describe, it } from "node:test";
import { mkdirSync } from "node:fs";
import { join } from "node:path";
import type { Page } from "playwright";
import { Checks, Run, TIME_FACTOR, type Wins, endChecks } from "./harness.mts";

const VK = { F1: 0x70, F23: 0x86, F24: 0x87 };

let run: Run;
let main: Page;

before(async () => {
  run = await Run.start();
  main = await run.window("main");
});

after(async () => {
  await run?.stop();
});

const same = (a: unknown, b: unknown) => JSON.stringify(a) === JSON.stringify(b);

/** Whether Windows has a window in front: shown, taking input, active, its web view with the keyboard. */
function isInFront(w: Wins, label: string): boolean {
  const x = w.windows[label];
  return !!x?.shown && x.enabled && w.active === label && w.keyboard === label;
}

function inFront(label: string): Promise<Wins> {
  return run.until((w) => isInFront(w, label));
}

/** A window opened from a page, as its button opens it; its page once in front. */
async function openFrom(page: Page, label: string, args: Record<string, unknown> = {}): Promise<Page> {
  await run.invoke(page, "win_open", { args: { label, args } });
  const opened = await run.window(label);
  await inFront(label);
  return opened;
}

/** Help asked for from a page by a link elsewhere (an entry) or the Help button (none). */
async function helpFrom(page: Page, entry?: string): Promise<unknown> {
  return run.invoke(page, "help_open", { args: entry ? { entry } : {} });
}

/** A stand-in for a window's control in its page (the window's own controls are its unit's), tagged with Help key
 * `key` ("": with none), given the focus; with no key, no control has the focus. */
async function focusOn(page: Page, key?: string, id = "f1-stand-in"): Promise<void> {
  await page.evaluate(
    ([k, i]) => {
      let box = document.getElementById(i as string) as HTMLInputElement | null;
      if (k === null) {
        (document.activeElement as HTMLElement | null)?.blur();
        return;
      }
      if (!box) {
        box = document.createElement("input");
        box.id = i as string;
        document.body.append(box);
      }
      if (k) box.dataset.help = k as string;
      else delete box.dataset.help;
      box.focus();
    },
    [key ?? null, id] as const,
  );
}

/** The pointer moved in a window's page onto a stand-in for its control tagged with Help key `key`, by the driver's
 * pointer events in that page (Windows' own pointer doesn't move): the page's pointer rule tells Rust. */
async function pointTo(page: Page, key: string): Promise<void> {
  await page.evaluate((k) => {
    let part = document.getElementById("hover-stand-in");
    if (!part) {
      part = document.createElement("div");
      part.id = "hover-stand-in";
      part.style.cssText = "position: fixed; left: 10px; top: 10px; width: 80px; height: 30px";
      document.body.append(part);
    }
    part.dataset.help = k;
  }, key);
  await page.mouse.move(40, 25);
}

/** What Help's page shows: its heading and the row chosen in its contents. */
function helpShows(help: Page): Promise<{ heading: string; row: string | null }> {
  return help.evaluate(() => ({
    heading: document.querySelector(".help-page h2")?.textContent ?? "",
    row: document.querySelector<HTMLElement>("[role='treeitem'][aria-selected='true']")?.dataset.row ?? null,
  }));
}

/** Waits until Help's page shows `entry`'s row chosen (its page follows the entry Rust sends). */
async function helpAt(help: Page, entry: string): Promise<boolean> {
  return help
    .waitForFunction((e) => document.querySelector<HTMLElement>("[role='treeitem'][aria-selected='true']")?.dataset.row === e, entry, {
      timeout: 5_000 * TIME_FACTOR,
      polling: 10,
    })
    .then(() => true, () => false);
}

/** Help's shows and hides so far (Windows' own count). */
const showsOf = (w: Wins) => [w.windows.help?.shows ?? 0, w.windows.help?.hides ?? 0];

/** The help_open requests Rust took so far (its log: the entry each asked for and the window it came from). */
async function helpEvents(): Promise<{ entry: string | null; from: string }[]> {
  return (await run.log()).filter((e) => e.event === "help") as unknown as { entry: string | null; from: string }[];
}

/** S2: the first key posted after a window showed was lost now and then, so F24 (no key of the app) goes until the
 * page has it; then every key Windows sent the page before is in it. The page's keys are kept from here on (__keys).
 * Gives the window it went to. */
async function keysReady(page: Page): Promise<string> {
  await page.evaluate(() => {
    const w = window as unknown as { __keys?: string[] };
    if (!w.__keys) window.addEventListener("keydown", (e) => w.__keys?.push(e.key), true);
    w.__keys = [];
  });
  for (let i = 0; i < 50; i++) {
    const to = await run.call<string>("post_key", { vk: VK.F24 });
    const came = await page
      .waitForFunction(() => (window as unknown as { __keys: string[] }).__keys.includes("F24"), null, { timeout: 40 * TIME_FACTOR, polling: 5 })
      .then(() => true, () => false);
    if (came) return to;
  }
  throw new Error("no posted key reached the page");
}

/** A real F1 in the page that has the keyboard (held for `repeats` repeats, `then` a second key right after it), once
 * Rust has taken the request it makes: the window the key went to. */
async function f1(page: Page, o: { repeats?: number; then?: number } = {}): Promise<string> {
  await keysReady(page);
  const n = (await helpEvents()).length;
  const to = await run.call<string>("post_key", { vk: VK.F1, ...o });
  for (let i = 0; i < 200 * TIME_FACTOR && (await helpEvents()).length === n; i++) await new Promise((r) => setTimeout(r, 10));
  return to;
}

/** A real F1 in Help (its search box with the focus): the window the key went to. */
async function f1InHelp(help: Page): Promise<string> {
  await help.locator("input[data-guide='help-search']").focus();
  return f1(help);
}

/** A real F1 in a window's page on a stand-in for its control tagged with Help key `key` (none: no control with the
 * focus): the window the key went to. */
async function f1At(page: Page, key?: string): Promise<string> {
  await focusOn(page, key);
  return f1(page);
}

/** Only the main window open and in front, Help hidden (each test's start and end). */
async function settle(): Promise<void> {
  let w = await run.wins();
  if (w.windows.help?.shown) {
    if (w.windows.help.minimized) await run.call("set_state", { label: "help", state: "restored" });
    await run.call("set_state", { label: "help", state: "normal" });
    await run.call("post_close", { label: "help" });
  }
  for (const label of [...w.stack].reverse().filter((l) => l !== "help").concat(w.windows.tracer ? ["tracer"] : [])) {
    for (const page of run.context?.pages() ?? []) {
      const of = await page.evaluate(() => document.documentElement.dataset.window).catch(() => null);
      if (of === label) await run.fire(page, "win_close", { args: {} });
    }
    await run.until((x) => !x.windows[label]);
  }
  await run.call("stand_in_pointer", {});
  await run.call("activate", { label: "main" });
  w = await run.until((x) => x.stack.length === 0 && !x.windows.help?.shown && isInFront(x, "main") && Object.keys(x.windows).every((l) => l === "main" || l === "help"));
  if (!(w.stack.length === 0 && isInFront(w, "main"))) throw new Error(`the windows didn't settle: ${JSON.stringify(w)}`);
}

/** A real F1 on a control of the top blocking window `label`, tagged with Help key `key` (its entry `entry`): what Help
 * shows and whether it is usable, then Help closed and the window under it as it is then (test_help_f1.py's
 * _f1_on). */
async function f1On(page: Page, label: string, key: string, entry: string) {
  const to = await f1At(page, key);
  const help = await run.window("help");
  const at = await helpAt(help, entry);
  const w = await inFront("help");
  const seen: Record<string, unknown> = {
    entry,
    "F1 went to": to,
    "help shown": !!w.windows.help?.shown,
    "at the entry": at,
    "help on top (takes input)": w.stack.at(-1) === "help" && w.windows.help.owner === label && isInFront(w, "help"),
    "window under it open": !!w.windows[label]?.shown && !w.windows[label].enabled,
  };
  const box = help.locator("input[data-guide='help-search']");
  await box.focus();
  await keysReady(help);
  await run.call("post_text", { text: "rig" });
  seen["typed in Help's search"] = await box.inputValue();
  await box.fill("");
  await run.call("post_close", { label: "help" });
  const back = await inFront(label);
  seen["after Help closes: the window on top again"] = back.stack.at(-1) === label && isInFront(back, label);
  const ok =
    to === label &&
    seen["help shown"] === true &&
    at &&
    seen["help on top (takes input)"] === true &&
    seen["window under it open"] === true &&
    seen["typed in Help's search"] === "rig" &&
    seen["after Help closes: the window on top again"] === true;
  return { ok, seen };
}

describe("the Help window", { timeout: 300_000 * TIME_FACTOR }, () => {
  it("on a laptop's screen Help opens within the room, its page beside the contents still wide enough to read", async () => {
    const c = new Checks("help: on a laptop's screen Help opens within the room");
    // (the first Help of the run: made with the room of a 1920 x 1080 laptop at 175 % above its taskbar, as
    // tests\helpers\qt.py stands it in; fit_to_screen's numbers for every window are rust\app's rules tests)
    await run.call("stand_in", { size: [1097, 569] });
    await helpFrom(main);
    const help = await run.window("help");
    const w = await inFront("help");
    await run.call("stand_in", {});
    const h = w.windows.help;
    const page = await help.evaluate(() => document.querySelector(".help-page")?.getBoundingClientRect().width ?? 0);
    c.check(
      "help: on a laptop's screen at 175 % (1097 x 569 above the taskbar) Help opens within the room, its title bar \
too, and its page beside the contents is still wide enough to read",
      !!h && h.inner[0] <= 1097 && h.inner[1] + 32 <= 569 && h.inner[1] >= 420 && h.frame_inside_area && page >= 300,
      { inner: h?.inner, fit: h?.fit, page },
    );
    c.check(
      "GH-H02: Help is a window of its own, \"Help - AutoEQ Studio\", with its taskbar button, minimize and maximize, \
blocking nothing; asked for the first time with no entry, it shows How to make an EQ",
      h?.title === "Help - AutoEQ Studio" && h.taskbar_button && h.minimize_box && h.maximize_box && h.owner === "" && w.stack.length === 0 &&
        (await helpShows(help)).heading === "How to make an EQ",
      { h, shows: await helpShows(help) },
    );
    await settle();
    c.done();
  });

  it("Help opens at the entry asked for, shows the newest, keeps its page when none is asked for, and F1 in it keeps it", async () => {
    const c = new Checks("help: Help opens at the entry asked for and shows the newest");
    // (F1 on a setting in the main window, then a link elsewhere, then the Help button)
    await f1At(main, "best_fit.filter_counts");
    const help = await run.window("help");
    const first = (await helpAt(help, "set-best-fit-filter-counts")) && (await helpShows(help)).heading === "Filter counts to try";
    await inFront("help");
    await helpFrom(main, "q-error");
    const newest = await helpAt(help, "q-error");
    await helpFrom(main);
    await new Promise((r) => setTimeout(r, 100 * TIME_FACTOR));
    const kept = (await helpShows(help)).row === "q-error";
    c.check(
      "GH-H04, GH-F01: Help opens at the entry asked for (its row chosen, its page shown); asked again, the same Help \
shows the newest entry; asked with none, it keeps the page it shows",
      first && newest && kept,
      { first, newest, kept, shows: await helpShows(help) },
    );
    const n = (await helpEvents()).length;
    const to = await f1InHelp(help);
    const asked = (await helpEvents()).slice(n);
    const w = await inFront("help");
    c.check(
      "F1 in Help asks for Help once from Help itself, and Help stays where it is, at its page",
      to === "help" && asked.length === 1 && asked[0].from === "help" && w.stack.length === 0 && (await helpShows(help)).row === "q-error",
      { to, asked, stack: w.stack },
    );
    await settle();
    c.done();
  });

  it("its window has a smallest size, the page beside the contents still wide enough to read", async () => {
    const c = new Checks("help: its window has a smallest size");
    await helpFrom(main);
    const help = await run.window("help");
    await inFront("help");
    // (the person's drag is held to the smallest size, which Windows asks the window for: WM_GETMINMAXINFO; a size the
    // app itself asks for isn't, S6 measured. So: the smallest Windows holds the window to, and the page at that size)
    const before = (await run.wins()).windows.help;
    const was = before.inner;
    const smallest = before.smallest_inner;
    const got = await run.call<[number, number]>("win_resize", { label: "help", w: smallest[0], h: smallest[1] });
    await run.until((x) => x.windows.help.inner[0] < was[0]);
    const page = await help.evaluate(() => document.querySelector(".help-page")?.getBoundingClientRect().width ?? 0);
    c.check(
      "help: its window has a smallest size, the page beside the contents still wide enough to read",
      smallest[0] >= 680 && smallest[1] >= 400 && Math.abs(got[0] - smallest[0]) <= 1 && page >= 300,
      { smallest, got, page },
    );
    await run.call("win_resize", { label: "help", w: was[0], h: was[1] });
    await settle();
    c.done();
  });

  it("a minimized Help comes back with F1 and with the Help button, maximized as it was", async () => {
    const c = new Checks("help: a minimized Help comes back");
    const seen: Record<string, boolean[]> = {};
    for (const [way, maximized] of [
      ["F1", false],
      ["the Help button", false],
      ["F1", true],
      ["the Help button", true],
    ] as const) {
      await helpFrom(main);
      await inFront("help");
      await run.call("set_state", { label: "help", state: maximized ? "maximized" : "normal" });
      await run.until((x) => x.windows.help.maximized === maximized);
      await run.call("set_state", { label: "help", state: "minimized" });
      let w = await run.until((x) => x.windows.help.minimized);
      const before = w.windows.help.minimized;
      await run.call("activate", { label: "main" });
      await inFront("main");
      if (way === "F1") await f1At(main, "best_fit.filter_counts");
      else await helpFrom(main);
      w = await run.until((x) => isInFront(x, "help") && !x.windows.help.minimized);
      seen[`${way}, maximized ${maximized}`] = [before, w.windows.help.shown, w.windows.help.minimized, w.windows.help.maximized];
      await settle();
    }
    c.check(
      "Help: a minimized Help comes back with F1 and with the Help button, in view and not minimized; a maximized Help \
comes back maximized",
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

  it("F1 in the windows that block the others: Help in front of the top one, with input; the window under stays", async () => {
    const c = new Checks("help: F1 in the windows that block the others");
    const find = await openFrom(main, "find", { kind: "measurement" });
    let r = await f1On(find, "find", "#pk-f-sure", "set-pk-f-sure");
    c.check(
      "F1: in Find… (it blocks the other windows), F1 on Known rig opens its entry in Help; Help is in front and takes \
input, Find… stays open and is the top window again when Help closes",
      r.ok,
      r.seen,
    );
    const wait = await openFrom(find, "wait", { entry: "Truthear Gate" });
    r = await f1On(wait, "wait", "#pw-paste", "set-pw-paste");
    c.check(
      "F1: in the wait for a picture (over Find…), F1 on Paste the image opens its entry in Help, which is in front and \
takes input; the wait stays open",
      r.ok,
      r.seen,
    );
    await run.fire(wait, "win_close", { args: {} });
    await inFront("find");
    const sources = await openFrom(find, "sources");
    r = await f1On(sources, "sources", "library.folders", "set-library-folders");
    c.check(
      "F1: in Sources (over Find…: two windows that block the others), F1 on the folders opens their entry in Help, in \
front and with input; Sources stays open",
      r.ok,
      r.seen,
    );
    await settle();
    const others = await openFrom(main, "others");
    r = await f1On(others, "others", "#cmp-q", "set-cmp-q");
    c.check(
      "F1: in Which measurement, F1 on the model's box opens its entry in Help, in front and with input; the window \
stays open",
      r.ok,
      r.seen,
    );
    await settle();
    const history = await openFrom(main, "history");
    r = await f1On(history, "history", "#hist-this", "set-hist-this");
    c.check("F1: in History, F1 on Only this IEM opens its entry in Help, in front and with input; History stays open", r.ok, r.seen);
    await settle();
    c.done();
  });

  for (const f1InHelpToo of [false, true]) {
    it(`Help over the wait stays open when the wait and then Find close by themselves (${f1InHelpToo ? "then F1 in Help too" : "F1 in the wait"})`, async () => {
      const c = new Checks(`help: Help over the wait when the wait ends (${f1InHelpToo ? "then F1 in Help too" : "F1 in the wait"})`);
      const find = await openFrom(main, "find", { kind: "measurement" });
      const wait = await openFrom(find, "wait", { entry: "Truthear Gate" });
      await f1At(wait, "#pw-paste");
      const help = await run.window("help");
      await inFront("help");
      if (f1InHelpToo) await f1InHelp(help);
      let w = await inFront("help");
      const before = showsOf(w);
      const out: Record<string, boolean> = {};
      out["Help over the wait"] = isInFront(w, "help") && same(w.stack, ["find", "wait", "help"]) && w.windows.help.owner === "wait";
      // (the wait closes as its picture's arrival closes it, then Find as Make an EQ does then)
      await run.fire(wait, "win_close", { args: {} });
      w = await run.until((x) => same(x.stack, ["find", "help"]) && isInFront(x, "help"));
      out["wait closed: Help shown, over Find…"] = !!w.windows.help?.shown && w.windows.help.owner === "find" && isInFront(w, "help") && !w.windows.find.enabled;
      await run.fire(find, "win_close", { args: {} });
      w = await run.until((x) => x.stack.length === 0 && !x.windows.find);
      out["Find… closed: Help shown"] = !!w.windows.help?.shown;
      out["Find… closed: no window blocks the others"] =
        w.stack.length === 0 && w.windows.help.owner === "" && w.windows.main.enabled && w.windows.help.enabled;
      c.check(
        "F1: Help opened over the wait for a picture stays open when the wait and then Find… close by themselves, and \
then blocks nothing (each window takes input again)",
        same(out, {
          "Help over the wait": true,
          "wait closed: Help shown, over Find…": true,
          "Find… closed: Help shown": true,
          "Find… closed: no window blocks the others": true,
        }),
        out,
      );
      w = await run.until((x) => isInFront(x, "help"));
      c.check(
        "when the windows under Help close, Help never hides: it changes owner where it is and keeps the activation",
        same(showsOf(w), before) && isInFront(w, "help"),
        { before, after: showsOf(w), active: w.active, keyboard: w.keyboard },
      );
      await settle();
      c.done();
    });
  }

  it("Help over Sources stays where it is when Find, under Sources, closes", async () => {
    const c = new Checks("help: Help over Sources when Find closes");
    const find = await openFrom(main, "find", { kind: "measurement" });
    await f1At(find, "#pk-f-sure");
    await inFront("help");
    await run.call("post_close", { label: "help" });
    await inFront("find");
    const sources = await openFrom(find, "sources");
    await f1At(sources, "library.folders");
    let w = await inFront("help");
    const out: Record<string, unknown> = { "Help over Sources": same(w.stack, ["find", "sources", "help"]) && w.windows.help.owner === "sources" };
    const before = showsOf(w);
    await run.fire(find, "win_close", { args: {} });
    w = await run.until((x) => same(x.stack, ["sources", "help"]) && !x.windows.find);
    const afterShows = showsOf(w);
    out["show events of Help"] = afterShows[0] - before[0];
    out["Help still over Sources"] = !!w.windows.help?.shown && w.windows.help.owner === "sources" && isInFront(w, "help");
    c.check(
      "F1: Help over Sources does not hide and show again when Find… (the window that Help was over before) closes",
      same(out, { "Help over Sources": true, "show events of Help": 0, "Help still over Sources": true }) && afterShows[1] === before[1],
      { ...out, hides: afterShows[1] - before[1] },
    );
    await settle();
    c.done();
  });

  it("when the windows under Help close, Help never hides and shows again", async () => {
    // (1.7.17's check, "F1: when the windows under Help close, Help hides and shows one time (to block nothing), not
    // two", counted the one hide and show Qt needs to change a window's modality; Help changes its owner where it is
    // now (S6's rule 5): renamed, and 0 where it said 1)
    const c = new Checks("help: when the windows under Help close, Help never hides and shows again");
    const find = await openFrom(main, "find", { kind: "measurement" });
    const wait = await openFrom(find, "wait", { entry: "Truthear Gate" });
    await f1At(wait, "#pw-paste");
    await inFront("help");
    // (the wait gets a picture; Help is closed and asked for again with no entry, over Find; then Find closes, as the
    // page does)
    await run.fire(wait, "win_close", { args: {} });
    await run.until((x) => same(x.stack, ["find", "help"]));
    await run.call("post_close", { label: "help" });
    await inFront("find");
    await helpFrom(find);
    let w = await inFront("help");
    const before = showsOf(w);
    await run.fire(find, "win_close", { args: {} });
    w = await run.until((x) => x.stack.length === 0 && !x.windows.find);
    w = await run.until((x) => isInFront(x, "help"));
    const out = {
      "show events after": showsOf(w)[0] - before[0],
      "hides after": showsOf(w)[1] - before[1],
      "Help shown, blocks nothing": !!w.windows.help?.shown && w.windows.help.owner === "" && w.windows.main.enabled && w.stack.length === 0,
    };
    c.check(
      "F1: when the windows under Help close, Help never hides and shows again: it changes owner where it is (to block \
nothing)",
      same(out, { "show events after": 0, "hides after": 0, "Help shown, blocks nothing": true }),
      out,
    );
    await settle();
    c.done();
  });

  for (const over of [true, false]) {
    it(`a minimized Help when the window under it goes (${over ? "over a window that it blocks" : "a window of its own"})`, async () => {
      const c = new Checks(`help: a minimized Help when the window under it goes (${over ? "over a window that it blocks" : "a window of its own"})`);
      const find = await openFrom(main, "find", { kind: "measurement" });
      const wait = over ? await openFrom(find, "wait", { entry: "Truthear Gate" }) : null;
      await f1At(wait ?? find, wait ? "#pw-paste" : "#pk-f-sure");
      await inFront("help");
      await run.call("set_state", { label: "help", state: "minimized" });
      let w = await run.until((x) => !!x.windows.help?.minimized);
      const out: Record<string, boolean> = { minimized: w.windows.help.minimized };
      await run.fire(wait ?? find, "win_close", { args: {} });
      w = await run.until((x) => (over ? same(x.stack, ["find", "help"]) && !x.windows.help.minimized : x.stack.length === 0 && !x.windows.find));
      out["after: minimized"] = w.windows.help.minimized;
      out["after: blocks"] = w.stack.at(-1) === "help" && w.windows.help.enabled && !w.windows.find?.enabled;
      c.check(
        "F1: a minimized Help over the wait comes back when the wait closes (it then blocks Find…); a minimized Help over \
Find… stays minimized when Find… closes (it then blocks nothing)",
        same(out, { minimized: true, "after: minimized": !over, "after: blocks": over }),
        out,
      );
      await settle();
      c.done();
    });
  }

  it("Help open before Find comes over Find with F1 there; F1 in Help keeps it there", async () => {
    const c = new Checks("help: Help open before Find comes over Find with F1 there");
    await helpFrom(main, "set-best-fit-filter-counts");
    let w = await inFront("help");
    const before = !!w.windows.help.shown && w.windows.help.owner === "" && w.stack.length === 0 && w.windows.main.enabled;
    await run.call("activate", { label: "main" });
    await inFront("main");
    const find = await openFrom(main, "find", { kind: "measurement" });
    w = await run.wins();
    const waits = !!w.windows.help.shown && !w.windows.help.enabled && same(w.stack, ["find"]);
    const r = await f1On(find, "find", "#pk-f-sure", "set-pk-f-sure");
    c.check(
      "F1: with Help open before Find… opens, F1 in Find… opens the entry in Help, in front and with input; Find… stays \
open",
      r.ok && before && waits,
      { ...r.seen, "Help open before Find…, it blocks nothing": before, "Help waits while Find is open": waits },
    );
    await f1At(find, "#pk-f-sure");
    const help = await run.window("help");
    await inFront("help");
    const to = await f1InHelp(help);
    w = await inFront("help");
    const seen = [!!w.windows.help.shown, same(w.stack, ["find", "help"]) && w.windows.help.owner === "find" && isInFront(w, "help")];
    await run.call("post_close", { label: "help" });
    w = await inFront("find");
    seen.push(isInFront(w, "find") && w.stack.at(-1) === "find");
    c.check(
      "F1: F1 in Help, opened over Find…, keeps Help shown and the top window (with input); closed, Find… is the top \
window again",
      to === "help" && same(seen, [true, true, true]),
      { to, seen },
    );
    await settle();
    c.done();
  });

  it("with Help a window of its own again after it blocked Find, F1 in Help and in the page each open Help once", async () => {
    const c = new Checks("help: F1 in Help and in the page each open Help once");
    const find = await openFrom(main, "find", { kind: "measurement" });
    await f1At(find, "#pk-f-sure");
    const help = await run.window("help");
    await inFront("help");
    await run.fire(find, "win_close", { args: {} });
    await run.until((x) => x.stack.length === 0 && !x.windows.find);
    await inFront("help");
    let n = (await helpEvents()).length;
    await f1InHelp(help);
    const inHelp = (await helpEvents()).slice(n);
    await run.call("activate", { label: "main" });
    await inFront("main");
    n = (await helpEvents()).length;
    await f1At(main, "best_fit.filter_counts");
    await inFront("help");
    const inPage = (await helpEvents()).slice(n);
    const seen = {
      "F1 in Help (a window of its own)": inHelp.length,
      "F1 in the page, Help open": inPage.length === 1 && inPage[0].entry === "set-best-fit-filter-counts" && (await helpAt(help, "set-best-fit-filter-counts")),
    };
    c.check(
      "F1: with Help open as a window of its own after it blocked Find…, F1 in Help and F1 in the page each open Help \
one time",
      same(seen, { "F1 in Help (a window of its own)": 1, "F1 in the page, Help open": true }),
      { seen, inHelp, inPage },
    );
    await settle();
    c.done();
  });

  it("the pointer counts over another window that takes input, and only there", async () => {
    const c = new Checks("help: the pointer over another window");
    const tracer = await openFrom(main, "tracer");
    // (the person puts a smaller main window beside the tracer, so the pointer can rest on the tracer's setting while
    // the main window is in front; put back at the end)
    const was = (await run.wins()).windows.main;
    await run.call("win_resize", { label: "main", w: 480, h: 400 });
    await run.call("place", { label: "main", x: 0, y: 0 });
    await run.call("place", { label: "tracer", x: 520, y: 0 });
    // (the pointer over the tracer's setting: its page tells Rust, by its pointer rule; and the person's pointer is
    // stood in on the tracer, where Windows finds it)
    await pointTo(tracer, "#tr-target-line");
    await run.call("stand_in_pointer", { at: ["tracer", 100, 100] });
    await run.call("activate", { label: "main" });
    await inFront("main");
    let w = await run.until((x) => x.hover.length > 0);
    const told = same(w.hover, [["tracer", "set-tr-target-line"]]) && w.pointer === "tracer";
    await f1At(main, "best_fit.filter_counts");
    const help = await run.window("help");
    const atTracer = await helpAt(help, "set-tr-target-line");
    c.check(
      "F1: in the main window with the pointer over the tracer's Target of the graph, Help opens at that setting's entry, \
not at the main window's control with the focus (1.7.17 looks under the pointer in any window of the app)",
      told && atTracer,
      { told, hover: w.hover, pointer: w.pointer, shows: await helpShows(help) },
    );
    await run.call("post_close", { label: "help" });
    await run.call("activate", { label: "main" });
    await inFront("main");
    // (the pointer moves onto the main window; the tracer's page never heard it leave)
    await run.call("stand_in_pointer", { at: ["main", 100, 100] });
    await f1At(main, "best_fit.filter_counts");
    const offTracer = await helpAt(help, "set-best-fit-filter-counts");
    c.check(
      "F1: with the pointer moved off the tracer onto the main window, the tracer's last setting under the pointer \
counts no more, though its page never heard the pointer leave: Help at the main window's control with the focus \
(Windows says which window is under the pointer)",
      offTracer,
      await helpShows(help),
    );
    await run.call("post_close", { label: "help" });
    await run.call("stand_in_pointer", { at: ["tracer", 100, 100] });
    await run.call("activate", { label: "main" });
    await inFront("main");
    const find = await openFrom(main, "find", { kind: "measurement" });
    // (the main window's page too says its setting is under the pointer, as a page that waits still believes)
    await pointTo(main, "best_fit.filter_counts");
    await run.until((x) => x.hover.some(([l]) => l === "main"));
    await run.call("stand_in_pointer", { at: ["main", 100, 100] });
    await f1At(find, "#pk-f-sure");
    const behind = await helpAt(help, "set-pk-f-sure");
    w = await inFront("help");
    c.check(
      "F1: with Find… open and the pointer over Make an EQ behind it, F1 opens the entry of Find…'s control with the \
focus, not the one of the setting behind",
      behind && w.stack.at(-1) === "help" && w.hover.some(([l, e]) => l === "main" && e === "set-best-fit-filter-counts"),
      { shows: await helpShows(help), stack: w.stack, hover: w.hover },
    );
    await settle();
    // (the main page's pointer off its setting: Rust keeps no setting of it for the tests after)
    await main.mouse.move(200, 200);
    await run.until((x) => !x.hover.some(([l]) => l === "main"));
    await run.call("win_resize", { label: "main", w: was.inner[0], h: was.inner[1] });
    if (was.area) await run.call("place", { label: "main", x: (was.frame[0] - was.area[0]) / was.scale, y: (was.frame[1] - was.area[1]) / was.scale });
    c.done();
  });

  it("F1 in the tracer, a window of its own, opens Help as a window of its own", async () => {
    const c = new Checks("help: F1 in the tracer");
    const tracer = await openFrom(main, "tracer");
    // (F1, then F23 right after it in the same step: the tracer's page asks for Help once, by the one F1 rule every
    // page has, and takes the next key at once; the F1 of a window that blocks drops it until Rust answers)
    await focusOn(tracer, "#tr-target-line");
    const n = (await helpEvents()).length;
    const to = await f1(tracer, { then: VK.F23 });
    const help = await run.window("help");
    const at = await helpAt(help, "set-tr-target-line");
    const w = await inFront("help");
    const asked = (await helpEvents()).slice(n);
    const next = await tracer
      .waitForFunction(() => (window as unknown as { __keys: string[] }).__keys.includes("F23"), null, { timeout: 2_000 * TIME_FACTOR, polling: 10 })
      .then(() => true, () => false);
    c.check(
      "F1: in the tracer (a window of its own), F1 on a tagged control opens its entry in Help, which blocks nothing, as \
before; the tracer gets no F1 shortcut of its own",
      to === "tracer, then tracer" &&
        at &&
        asked.length === 1 &&
        asked[0].from === "tracer" &&
        next &&
        w.stack.length === 0 &&
        w.windows.help.owner === "" &&
        w.windows.tracer.enabled &&
        w.windows.main.enabled,
      { to, asked, "the next key went through": next, w },
    );
    await settle();
    c.done();
  });

  it("Find gets one F1 of its own, which a held F1 gives once", async () => {
    // (Find's F1 is the page's rule, which takes F1 from any of its controls: a stand-in for its search box)
    const c = new Checks("help: Find's own F1");
    const find = await openFrom(main, "find", { kind: "measurement" });
    await focusOn(find, "");
    const n = (await helpEvents()).length;
    const to = await f1(find, { repeats: 3 });
    await inFront("help");
    await run.call("post_close", { label: "help" });
    await inFront("find");
    // (every key Windows sent Find's page is in it: no request came later)
    await keysReady(find);
    const asked = (await helpEvents()).slice(n);
    c.check(
      "F1: Find… gets one F1 of its own, an application shortcut, which a held F1 gives once",
      to === "find" && asked.length === 1 && asked[0].from === "find",
      { to, asked },
    );
    await settle();
    c.done();
  });

  it("a window that blocks with no control that takes the focus gets its F1, a second one over it too, and the focus that moves keeps one F1", async () => {
    const c = new Checks("help: F1 of a window with no control that takes the focus");
    const seen: Record<string, unknown> = {};
    // (a real F1 in the window `label`: where each request for Help came from, then Help closed)
    const f1From = async (page: Page, label: string) => {
      const n = (await helpEvents()).length;
      await f1(page);
      await inFront("help");
      const asked = (await helpEvents()).slice(n);
      await run.call("post_close", { label: "help" });
      await inFront(label);
      return asked.map((e) => e.from);
    };
    // (Find with the focus out of its search box: no control of its page has it)
    const find = await openFrom(main, "find", { kind: "measurement" });
    await focusOn(find);
    seen["no control with the focus"] = await find.evaluate(() => document.activeElement === document.body);
    seen["its F1"] = await f1From(find, "find");
    const sources = await openFrom(find, "sources");
    seen["second over it: its F1"] = await f1From(sources, "sources");
    await focusOn(sources, "", "box-2");
    await focusOn(sources, "", "box-1");
    seen["the focus moves in the second: its F1"] = await f1From(sources, "sources");
    c.check(
      "F1: a window that blocks the others and has no control that takes the focus gets its F1; a second one over it \
gets its F1; the focus that moves in a window keeps one F1 there",
      same(seen, {
        "no control with the focus": true,
        "its F1": ["find"],
        "second over it: its F1": ["sources"],
        "the focus moves in the second: its F1": ["sources"],
      }),
      seen,
    );
    await settle();
    c.done();
  });

  it("All settings, a theme change, and Help over the next window when the one under it closes", async () => {
    const c = new Checks("help: All settings, a theme change and Help over the next window");
    const find = await openFrom(main, "find", { kind: "measurement" });
    const wait = await openFrom(find, "wait", { entry: "Truthear Gate" });
    await helpFrom(wait, "settings");
    const help = await run.window("help");
    await helpAt(help, "settings");
    const seen: Record<string, unknown> = {};
    seen["All settings"] = await help.evaluate(() => {
      const p = document.querySelector(".help-page");
      return [(p?.textContent ?? "").replace(/\s+/g, " ").includes("change the value by one step."), !!p?.querySelector("ul a")];
    });
    // (a long page scrolled down in light, then Windows' app mode turns dark: the same page, where it was, in the new
    // colours; Windows' own mode is stood in for by the driver's media emulation, never changed)
    await help.emulateMedia({ colorScheme: "light" });
    await helpFrom(wait, "load-eq");
    await helpAt(help, "load-eq");
    const look = () =>
      help.evaluate(() => {
        const p = document.querySelector<HTMLElement>(".help-page") as HTMLElement;
        return { text: p.textContent, top: p.scrollTop, link: getComputedStyle(p.querySelector("a") as Element).color };
      });
    await help.evaluate(() => {
      (document.querySelector(".help-page") as HTMLElement).scrollTop = 200;
    });
    const light = await look();
    await help.emulateMedia({ colorScheme: "dark" });
    await help.evaluate(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))));
    const dark = await look();
    await help.emulateMedia({ colorScheme: null });
    seen.theme = [light.top === 200 && dark.top === 200, dark.text === light.text, dark.link !== light.link];
    await run.fire(wait, "win_close", { args: {} });
    const w = await run.until((x) => same(x.stack, ["find", "help"]) && isInFront(x, "help"));
    seen["in front"] = isInFront(w, "help") && w.windows.help.owner === "find";
    c.check(
      "help: All settings has its first lines and its list; a theme change draws the page that shows again; Help shown \
again after the window under it closed is in front and active",
      same(seen, { "All settings": [true, true], theme: [true, true, true], "in front": true }),
      { seen, light: { ...light, text: undefined }, dark: { ...dark, text: undefined } },
    );
    await settle();
    c.done();
  });

  it("pictures of the Help window, light and dark (with AUTOEQSTUDIO_PICTURES)", async () => {
    const folder = process.env.AUTOEQSTUDIO_PICTURES;
    if (!folder) return;
    mkdirSync(folder, { recursive: true });
    await helpFrom(main, "set-best-fit-filter-counts");
    const help = await run.window("help");
    await inFront("help");
    await helpAt(help, "set-best-fit-filter-counts");
    // (at 1.7.17's size, as demo J draws it: the groups closed but those around the page, nothing with the focus)
    await run.call("win_resize", { label: "help", w: 1000, h: 760 });
    const box = help.locator("input[data-guide='help-search']");
    for (const look of ["light", "dark"] as const) {
      await help.emulateMedia({ colorScheme: look });
      for (const [name, entry] of [
        ["filter-counts", "set-best-fit-filter-counts"],
        ["start", "start"],
        ["questions", "q-treble"],
        ["settings-group", "sg-settings-fit"],
      ] as const) {
        // (a search with no result, cleared, closes the groups but those around the page shown: the entry's)
        await helpFrom(main, entry);
        await helpAt(help, entry);
        await box.fill("zzzz qqqq");
        await box.fill("");
        await help.evaluate(() => {
          (document.activeElement as HTMLElement | null)?.blur();
          return new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
        });
        const path = join(folder, `help-new-${look}-${name}.png`);
        await help.screenshot({ path, animations: "disabled" });
        console.log(path);
      }
      await box.fill("rig change");
      await help.evaluate(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))));
      await help.screenshot({ path: join(folder, `help-new-${look}-search.png`), animations: "disabled" });
      await box.fill("");
    }
    await help.emulateMedia({ colorScheme: null });
    await settle();
  });

  it("the run ends cleanly", async () => {
    const c = new Checks("help: the run ends cleanly");
    endChecks(c, await run.stop());
    c.done();
  });
});
