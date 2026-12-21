// The steps the e2e files share: open a window by a click, wait until Windows has it in front, real keys as Windows
// delivers them (posted where the keyboard is: S2's way, on the test build's own desktop only), F1 and Help, the
// title bar's X, and the checks of a run's end (S1's).

import type { Page } from "playwright";
import { type Checks, type Ended, type Run, TIME_FACTOR, type Wins } from "./harness.ts";

export const VK = { F1: 0x70, F4: 0x73, F24: 0x87, SPACE: 0x20, ESCAPE: 0x1b, A: 0x41 };

/** A click on a button of `page` (by its name), then the page of the window it opens, once ready. */
export async function openBy(run: Run, page: Page, button: string, label: string): Promise<Page> {
  await page.getByRole("button", { name: button, exact: true }).click();
  return run.window(label);
}

/** Stands in for the person's pointer at the middle of an element of a window's page (Windows then finds that window
 * under it); on a desktop of its own the real pointer is elsewhere. Gives the element's box. */
export async function pointAt(run: Run, page: Page, label: string, selector: string) {
  const box = await page.locator(selector).boundingBox();
  if (!box) throw new Error(`no ${selector} in the ${label} page`);
  await run.call("stand_in_pointer", { at: [label, box.x + box.width / 2, box.y + box.height / 2] });
  return box;
}

/** Waits until Windows has a window shown, taking input, active and with the keyboard in its web view. */
export function inFront(run: Run, label: string): Promise<Wins> {
  return run.until((w) => {
    const x = w.windows[label];
    return !!x?.shown && x.enabled && w.active === label && w.keyboard === label;
  });
}

/** Whether Windows has a window in front (as inFront waits for). */
export function isInFront(w: Wins, label: string): boolean {
  const x = w.windows[label];
  return !!x?.shown && x.enabled && w.active === label && w.keyboard === label;
}

/** The keys a page acted on so far (its own log). */
export function keysOf(page: Page): Promise<string[]> {
  return page.evaluate(() => (window as unknown as { __keys: { key: string }[] }).__keys.map((k) => k.key));
}

/** The keys a page dropped so far: those that reached it while it asked for a window that makes its own window wait
 * (none on a test build without that rule). */
export function droppedOf(page: Page): Promise<string[]> {
  return page.evaluate(() => ((window as unknown as { __dropped?: string[] }).__dropped ?? []).slice());
}

/** The Help entries a page asked for so far (its F1 rule's log). */
export function helpsOf(page: Page): Promise<(string | null)[]> {
  return page.evaluate(() => (window as unknown as { __helps: (string | null)[] }).__helps.slice());
}

/** S2: the first key posted after a window showed was lost now and then, so F24 (no key of the app) goes until the
 * page has it. Gives the window it went to. */
export async function keysReady(run: Run, page: Page): Promise<string> {
  let to = "";
  for (let i = 0; i < 50; i++) {
    to = await run.call<string>("post_key", { vk: VK.F24 });
    const came = await page
      .waitForFunction(() => (window as unknown as { __keys: { key: string }[] }).__keys.some((k) => k.key === "F24"), null, {
        timeout: 40 * TIME_FACTOR,
        polling: 5,
      })
      .then(() => true, () => false);
    if (came) return to;
  }
  throw new Error(`no posted key reached the ${await page.evaluate(() => document.documentElement.dataset.window)} page`);
}

/** A real key pressed where Windows sends keys now: the label of the window that got it. */
export function press(run: Run, vk: number, repeats = 0): Promise<string> {
  return run.call<string>("post_key", { vk, repeats });
}

/** F1 pressed in `page`'s window with the focus on `selector` (none: as it is): the window it went to, the entry the
 * page asked for, and Help's page once it shows `expect` (by default the entry the page asked for: the setting under
 * the pointer in another window can come first). */
export async function f1(
  run: Run,
  page: Page,
  selector: string | null,
  expect?: string | null,
): Promise<{ to: string; help: Page; entry: string; asked: string }> {
  if (selector) await page.locator(selector).focus();
  await keysReady(run, page);
  const n = (await helpsOf(page)).length;
  const to = await press(run, VK.F1);
  await page.waitForFunction((k) => (window as unknown as { __helps: unknown[] }).__helps.length > k, n);
  const asked = (await helpsOf(page))[n] ?? "";
  const want = expect === undefined ? asked : (expect ?? "");
  const help = await run.window("help");
  await help.waitForFunction((e) => document.documentElement.dataset.entry === e, want);
  return { to, help, entry: want, asked };
}

/** Asks `get` every 10 ms until `ok` holds (for up to `ms`), and gives the last answer. */
export async function poll<T>(get: () => Promise<T>, ok: (x: T) => boolean, ms = 5_000 * TIME_FACTOR): Promise<T> {
  const deadline = performance.now() + ms;
  for (;;) {
    const x = await get();
    if (ok(x) || performance.now() > deadline) return x;
    await new Promise((r) => setTimeout(r, 10));
  }
}

/** Words typed into Help's search box as Windows delivers them (the box focused first): what the box then holds. */
export async function typeInHelp(run: Run, help: Page, text: string): Promise<{ to: string; got: string }> {
  await help.locator("#help-q").fill("");
  await help.locator("#help-q").focus();
  const to = await run.call<string>("post_text", { text });
  await help.waitForFunction((t) => (document.getElementById("help-q") as HTMLInputElement).value === t, text, {
    timeout: 2_000 * TIME_FACTOR,
  }).catch(() => {});
  return { to, got: await help.locator("#help-q").inputValue() };
}

/** The title bar's X of a window, as Windows carries it out, then Windows' state once it has gone (Help: hidden). */
export async function closeByX(run: Run, label: string): Promise<Wins> {
  await run.call("post_close", { label });
  return run.until((w) => (label === "help" ? !w.windows.help?.shown : !w.windows[label]));
}

/** A window closed by the app's own close (Esc, Cancel, or by itself as the wait when its picture comes). */
export async function closeByApp(run: Run, label: string): Promise<Wins> {
  await run.call("win_close", { label });
  return run.until((w) => (label === "help" ? !w.windows.help?.shown : !w.windows[label]));
}

/** Whether the frame `a` is where the rule puts it (rules.rs place): centred over the frame `over`, then moved inside
 * the work area `area`; within 2 px (physical pixels, [x, y, w, h]). */
export function placedOver(a: number[], over: number[], area: number[]): boolean {
  const at = (o: number, ow: number, w: number, lo: number, room: number) =>
    Math.max(lo, Math.min(lo + room - w, o + Math.trunc((ow - w) / 2)));
  const x = at(over[0], over[2], a[2], area[0], area[2]);
  const y = at(over[1], over[3], a[3], area[1], area[3]);
  return Math.abs(a[0] - x) <= 2 && Math.abs(a[1] - y) <= 2;
}

/** F1 on `selector` of the top blocking window `label` (shown by `page`): what Help shows and whether it is usable,
 * then Help closed by its X and the window under it as it is then (the Python test's _f1_on). */
export async function f1On(
  run: Run,
  label: string,
  page: Page,
  selector: string | null,
  want: string | null,
  onFront?: (w: Wins) => void,
) {
  const { to, help, entry } = await f1(run, page, selector);
  const w = await inFront(run, "help");
  onFront?.(w);
  const h = w.windows.help;
  const typed = await typeInHelp(run, help, "rig");
  await closeByX(run, "help");
  const back = await run.until((x) => isInFront(x, label));
  const seenNow = {
    "F1 went to": to,
    entry,
    "help shown": h.shown,
    "at the entry": entry === (want ?? ""),
    "help on top (takes input)": isInFront(w, "help") && h.owner === label && w.stack.at(-1) === "help",
    "the window under it waits": w.windows[label].enabled === false,
    "window under it open": w.windows[label].shown,
    "typed in Help's search": typed.got,
    "after Help closes: the window on top again": isInFront(back, label) && back.stack.at(-1) === label,
  };
  const ok =
    to === label &&
    seenNow["help shown"] &&
    seenNow["at the entry"] &&
    seenNow["help on top (takes input)"] &&
    seenNow["the window under it waits"] &&
    seenNow["window under it open"] &&
    typed.to === "help" &&
    typed.got === "rig" &&
    seenNow["after Help closes: the window on top again"];
  return { ok, seen: seenNow };
}

/** A real Esc in the window that has the keyboard (its page closes it), then Windows' state once `then` is in front. */
export async function escape(run: Run, page: Page, label: string, then: string): Promise<Wins> {
  await keysReady(run, page);
  await press(run, VK.ESCAPE);
  return run.until((w) => !w.windows[label] && isInFront(w, then));
}

/** Closes every window but the main one (the top blocking window first, then Help, the tracer and Adjust the target),
 * then makes the main window the one in use, with the main page's pointer on no setting (the driver's pointer of
 * each page stays where a test left it; a real pointer is in one window only) and no stand-in for the person's pointer:
 * each test starts from there. */
export async function settle(run: Run): Promise<Wins> {
  // (a test build without the stand-in has nothing to clear)
  await run.call("stand_in_pointer", { at: null }).catch(() => {});
  for (let i = 0; i < 12; i++) {
    const w = await run.wins();
    const top = w.stack.at(-1);
    const other = top ?? ["help", "tracer", "adjust"].find((l) => (l === "help" ? w.windows.help?.shown : w.windows[l]));
    if (!other) break;
    if (other === "help" && w.windows.help.minimized) await run.call("set_state", { label: "help", state: "restored" });
    await closeByApp(run, other);
  }
  await (await run.window("main")).mouse.move(2, 2);
  await run.call("activate", { label: "main" });
  return run.until((w) => isInFront(w, "main") && !w.hover?.length);
}

export const same = (a: unknown, b: unknown) => JSON.stringify(a) === JSON.stringify(b);

/** The checks of a run's end (s6-launch's last line): S1's. */
export function endChecks(c: Checks, e: Ended): void {
  c.check("the test build ends by itself when asked, exit code 0", e.ended_by_itself && e.exit_code === 0, e);
  c.check("its web view processes end by themselves soon after", e.ms_all_gone !== null && e.test_build_gone, e);
  c.check("no window of the run was ever on the owner's desktop", e.owner_desktop_windows === 0, e);
  c.check("the owner's foreground window was never one of the run's", e.focus_taken === 0 && e.polls > 0, e);
}
