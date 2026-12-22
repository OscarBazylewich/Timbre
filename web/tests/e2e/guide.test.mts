// Make an EQ's Guide on the test build, over the app's one Studio: the whole Guide by Next from a page with nothing
// selected and over two small files, ended in the middle of a demo, the top bar under it, and the window hidden while a
// step shows. No file of the run's stand-in folders (settings, session, History, targets, profiles, Equalizer APO's)
// changes by it. Each step's place and each demo's end are tested over a stand-in (tests\layout\guide\eq-*.test.ts).

import { createHash } from "node:crypto";
import { existsSync, readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { after, before, describe, it } from "node:test";
import type { Locator, Page } from "playwright";
import { Checks, Run, TIME_FACTOR, endChecks } from "./harness.mts";

const LIMIT = { timeout: 120_000 * TIME_FACTOR };
/** A curve as a file has it: a peak of `height` dB at `at` Hz. */
const file = (height: number, at: number) =>
  Array.from({ length: 200 }, (_, i) => 20 * 1000 ** (i / 199))
    .map((hz) => `${hz.toFixed(2)}\t${(70 + height * Math.exp(-((Math.log2(hz / at) / 0.7) ** 2))).toFixed(2)}`)
    .join("\n");
const FILES = {
  "studio\\data\\settings.json": JSON.stringify({ page: "eq", hotkey: "F13", onoff_hotkey: "F14", told_tray: true }),
  "studio\\data\\eq\\settings.json": JSON.stringify({ eq_app: "apo", performance: { cores: 4 } }),
  "apo\\config\\config.txt": "Include: AutoEQ Studio\\switcher.txt\r\n",
  // (a target for one rig and a measurement from another, by their names: Rig change changes the target)
  "given\\Harman in-ear 2019 (711).txt": file(9, 2000),
  "given\\Truthear Gate (Hangout 5128).txt": file(4, 3000),
};

let run: Run;
let main: Page;

before(async () => {
  run = await Run.start({ files: FILES });
  await run.call("stand_in_devices", { devices: [["{5}", "Headset", "EarPods"]], playing: "{5}" });
  await run.call("poll_now");
  main = await run.window("main");
  await by("guide").waitFor();
  await by("settings-to-try").waitFor();
  // (the search of your folders, which begins with the app, keeps what it found)
  await poll(() => existsSync(join(run.session, "studio", "data", "eq", "cache", "library.json")), Boolean, 20_000 * TIME_FACTOR);
}, LIMIT);
after(async () => {
  await run?.stop();
}, LIMIT);

const by = (name: string): Locator => main.locator(`[data-guide="${name}"]`);
const card = () => main.locator(".guide-card");
const next = () => by("guide-next").click();

async function poll<T>(get: () => T | Promise<T>, ok: (v: T) => boolean, ms = 5_000 * TIME_FACTOR): Promise<T> {
  const deadline = performance.now() + ms;
  for (;;) {
    const v = await get();
    if (ok(v) || performance.now() > deadline) return v;
    await new Promise((r) => setTimeout(r, 10));
  }
}

/** The page's settings are in their file. (After other files, the automatic settings are worked out for them, and then
 * saved: a save still to come would count as a change by the Guide.) */
async function saved(): Promise<void> {
  const differ = async () => {
    const shown = await main.evaluate(() =>
      [...document.querySelectorAll<HTMLInputElement>(".make-eq input[data-guide^='box:']")]
        .filter((b) => b.value.trim() !== "" && Number.isFinite(Number(b.value)))
        .map((b) => [b.dataset.guide!.slice("box:".length), Number(b.value)] as const),
    );
    const { settings } = await run.invoke<{ settings: object }>(main, "eq_state", { args: {} });
    const kept = (path: string) => path.split(".").reduce<unknown>((o, k) => (o as Record<string, unknown> | undefined)?.[k], settings);
    return shown.length ? shown.filter(([path, v]) => kept(path) !== v) : ["no box shows"];
  };
  const left = await poll(differ, (d) => !d.length, 20_000 * TIME_FACTOR);
  if (left.length) throw new Error(`The settings shown aren't saved: ${JSON.stringify(left)}`);
}

/** The web view's own files, Playwright's, the run's TEMP (Edge's alone: the app puts nothing there), locks and the app's
 * log: written all the time. */
const NOT_YOURS = /^(playwright|tmp)$|webview|app\.log$|\.lock$/i;
/** The files under a folder of the run, by their path in it. (No folder of NOT_YOURS is opened: theirs come and go.) */
function under(folder = ""): string[] {
  return readdirSync(join(run.session, folder), { withFileTypes: true })
    .filter((e) => !NOT_YOURS.test(e.name))
    .flatMap((e) => (e.isDirectory() ? under(join(folder, e.name)) : [join(folder, e.name)]));
}

/** Every file of the stand-in folders with its content's print, once the app has no file half written (it writes a
 * .tmp, which then takes the file's place). */
async function files(): Promise<Record<string, string>> {
  const out: Record<string, string> = {};
  for (const path of await poll(() => under(), (all) => !all.some((path) => path.endsWith(".tmp")))) {
    out[path] = createHash("sha1").update(readFileSync(join(run.session, path))).digest("hex");
  }
  return out;
}
function changed(a: Record<string, string>, b: Record<string, string>): string[] {
  return [...new Set([...Object.keys(a), ...Object.keys(b)])].filter((k) => a[k] !== b[k]);
}

/** What the page shows of yours: the tab, the way, the lists, the EQs, the folds, the values of its boxes. */
const shows = () =>
  main.evaluate(() => {
    const at = (name: string) => document.querySelector<HTMLElement>(`[data-guide='${name}']`);
    return {
      tab: at("pane")?.querySelector("[aria-selected='true']")?.textContent?.trim(),
      way: at("make-way")?.querySelector("[aria-selected='true']")?.textContent?.trim(),
      lists: ["target-list", "measurement-list", "eq-app", "graph-view", "graph-y-range"].map((n) => at(n)?.textContent?.trim()),
      folds: [...document.querySelectorAll<HTMLDetailsElement>(".make-eq details")].map((d) => d.open),
      boxes: [...document.querySelectorAll<HTMLInputElement>(".make-eq input, .make-eq textarea")].map((b) => `${b.closest("[data-guide]")?.getAttribute("data-guide")}: ${b.value} ${b.checked}`),
      curves: [...document.querySelectorAll(".make-eq [data-curve]")].map((p) => p.getAttribute("d")),
      eq: at("result-title")?.textContent?.trim() ?? null,
      guide: document.querySelector(".guide-card") !== null,
    };
  });

const same = (a: unknown, b: unknown) => JSON.stringify(a) === JSON.stringify(b);
/** The parts of the page that differ, now and before. */
function differ(now: object, before: object): Record<string, unknown> {
  const was = before as Record<string, unknown>;
  const out: Record<string, unknown> = {};
  for (const [k, v] of Object.entries(now)) {
    if (same(v, was[k])) continue;
    out[k] = Array.isArray(v) && Array.isArray(was[k]) ? v.filter((x, i) => x !== (was[k] as unknown[])[i]).slice(0, 5) : [v, was[k]];
  }
  return out;
}
const settings = () => JSON.parse(readFileSync(join(run.session, "studio", "data", "settings.json"), "utf8")) as Record<string, unknown>;

/** The Guide opens with a click on its button. */
async function begin(): Promise<void> {
  await by("guide").click();
  await card().getByText(/^.*1 of 28/).first().waitFor();
}
const title = () => card().locator("h3").textContent();
/** To the next step that shows: its title, or null after the last. */
async function toNext(now: string | null): Promise<string | null> {
  await next();
  // (a step can wait for Rust's example, for seconds on a busy PC: a second Next would then pass over it)
  const then = await poll(async () => ((await card().count()) ? title() : null), (t) => t !== now, 20_000 * TIME_FACTOR);
  if (then === now) throw new Error(`No step came after “${now}”`);
  return then;
}
/** The whole Guide by Next: each step's title. */
async function whole(): Promise<string[]> {
  await begin();
  const titles: string[] = [];
  for (let t = await title(); t !== null && titles.length < 30; t = await toNext(t)) titles.push(t);
  return titles;
}

describe("Make an EQ's Guide", () => {
  it("nothing selected: the whole Guide by Next, and nothing of yours changed", LIMIT, async () => {
    const c = new Checks("Guide: the whole Guide by Next from a page with nothing selected");
    await saved();
    const [page, before] = [await shows(), await files()];
    const titles = await whole();
    const [now, then] = [await shows(), await files()];
    c.check(
      "every step whose controls are there shows, from the first to the last",
      titles.length >= 20 && titles[0] === "How to make an EQ" && titles.at(-1) === "Help, and the end of the Guide",
      titles,
    );
    c.check("the page is as before", same(now, page), differ(now, page));
    c.check("no file of the settings, the session, the profiles or Equalizer APO's folder changed", same(then, before), changed(then, before));
    c.done();
  });

  it("two files and no EQ: the whole Guide by Next with the example that Rust makes from them, and nothing kept of it", LIMIT, async () => {
    const c = new Checks("Guide: the whole Guide by Next with the example from your files");
    const most = by("box:best_fit.q_max");
    const first = await most.inputValue();
    for (const [kind, name] of [["target", "Harman in-ear 2019 (711).txt"], ["measurement", "Truthear Gate (Hangout 5128).txt"]]) {
      await run.invoke(main, "files_add", { args: { paths: [join(run.session, "given", name)], kind } });
    }
    await run.invoke(main, "win_tell", { args: { to: "main", message: { type: "InputsChanged" } } });
    await main.locator("[data-curve='meas']").waitFor({ state: "attached" });
    // (the automatic settings are worked out from the new files)
    await poll(() => most.inputValue(), (v) => v !== first);
    await saved();
    const [page, before] = [await shows(), await files()];
    await begin();
    const titles: string[] = [];
    let example = "";
    for (let t = await title(); t !== null && titles.length < 30; t = await toNext(t)) {
      titles.push(t);
      if (t === "Your result") {
        example = await by("result-line").innerText();
        c.check("the example is on the graph with its filters", (await main.locator("[data-curve='with']").count()) > 0 && /\d · Pre-amp/.test(await by("filters-fold").innerText()));
      }
    }
    const [now, then] = [await shows(), await files()];
    const { entries } = await run.invoke<{ entries: unknown[] }>(main, "hist_list", { args: {} });
    c.check("all 28 steps show, with an example that says it is one", titles.length === 28 && example.includes("An example for the Guide"), { titles, example });
    c.check("the page is as before, with no EQ, and History has none", same(now, page) && now.eq === null && entries.length === 0, { ...differ(now, page), entries });
    c.check("no file changed", same(then, before), changed(then, before));
    c.done();
  });

  it("ended while a demo shows the target for its own rig: Rust still counts on the curves that the graph shows", LIMIT, async () => {
    const c = new Checks("Guide: the demo of Rig change leaves the curves that Rust counts on");
    const counted = async () => {
      const filters = [{ type: "PK", freq: 1000, gain: 3, q: 1, enabled: true }];
      const { rms } = await run.invoke<{ rms: number | null }>(main, "eq_numbers", { args: { filters } });
      const example = await run.invoke<unknown[]>(main, "eq_example_filters", { args: {} });
      return { rms, example };
    };
    const names = await by("curve-names").innerText();
    c.check("the target shown is changed for the measurement's rig", /for the 5128/.test(names), names);
    const before = await counted();
    await begin();
    const wanted = "Measured on a different rig?";
    for (let t = await title(); t !== null && t !== wanted; t = await toNext(t));
    await card().getByText("Rig change off: the target for its rig").waitFor();
    await main.keyboard.press("Escape");
    await card().waitFor({ state: "detached" });
    const now = await counted();
    c.check("GH-E07: an EQ's error is as before the demo", before.rms !== null && same(now.rms, before.rms), [before.rms, now.rms]);
    c.check("GH-D21: the example's filters are too", before.example.length > 0 && same(now.example, before.example), [before.example, now.example]);
    c.done();
  });

  it("ended with Esc in the middle of a demo: the window that it showed is gone, and nothing changed", LIMIT, async () => {
    const c = new Checks("Guide: closed in the middle of a demo");
    const [page, before] = [await shows(), await files()];
    await begin();
    const wanted = "Select your IEM or headphone";
    for (let t = await title(); t !== null && t !== wanted; t = await toNext(t));
    // (its demo begins by itself, and shows Find in the page)
    const frame = main.locator(".guide [data-shown='window']");
    await frame.waitFor();
    await frame.locator("[data-guide='find-list'] .f-row").first().waitFor();
    const windows = Object.keys((await run.wins()).windows);
    await main.keyboard.press("Escape");
    await card().waitFor({ state: "detached" });
    const [now, then] = [await shows(), await files()];
    c.check("Find was only shown in the page: no window opened", same(windows, ["main"]), windows);
    c.check("the page is as before, and no file changed", (await frame.count()) === 0 && same(now, page) && same(then, before), {
      now,
      changed: changed(then, before),
    });
    c.done();
  });

  it("the top bar under the Guide still moves the window, and its card is the Guide's own", LIMIT, async () => {
    const c = new Checks("Guide: the window moves by its top bar while the Guide shows");
    await begin();
    const points = await main.evaluate(() => {
      const bar = document.querySelector("[data-guide='screens']")!.getBoundingClientRect();
      const guide = document.querySelector("[data-guide='guide']")!.getBoundingClientRect();
      const card = document.querySelector(".guide-card")!.getBoundingClientRect();
      return [
        ["bar", (bar.right + guide.left) / 2, bar.top + bar.height / 2],
        ["card", card.left + card.width / 2, card.top + card.height / 2],
      ] as [string, number, number][];
    });
    type Hits = Record<string, { answer: number | null }>;
    // (2: Windows' own title bar, which a drag moves the window by; 1: the page's)
    const hits = await poll(
      () => run.call<Hits>("hit_test", { label: "main", points }),
      (h) => h.bar?.answer === 2 && h.card?.answer === 1,
      3_000 * TIME_FACTOR,
    );
    c.check("GH-O12: the top bar's empty part is the window's title bar under the Guide's cover, and the card isn't", hits.bar?.answer === 2 && hits.card?.answer === 1, hits);
    await main.keyboard.press("Escape");
    await card().waitFor({ state: "detached" });
    c.done();
  });

  it("the window hides while a step shows: the Guide has ended when it shows again, with the page as before", LIMIT, async () => {
    const c = new Checks("Guide: the window hides during a step and shows again");
    const [page, before, mine] = [await shows(), await files(), settings()];
    await begin();
    const wanted = "Edit the filters";
    for (let t = await title(); t !== null && t !== wanted; t = await toNext(t));
    const during = await shows();
    await run.call("post_close", { label: "main" });
    await run.until((w) => w.windows.main?.shown === false);
    await run.call("show_main");
    await run.until((w) => w.windows.main?.shown === true);
    main = await run.window("main");
    const now = await poll(shows, (s) => !s.guide && same(s, page));
    c.check("the step showed your result's tab with the example", during.guide && during.tab === "Your result" && during.eq !== null && page.eq === null, during);
    c.check("shown again, the window has no Guide, and the page is as before", same(now, page), differ(now, page));
    // (the page keeps its state as it hides: its session file may be written again)
    const kept = changed(await files(), before);
    c.check("no setting, profile or file of yours changed", kept.every((f) => /session/i.test(f)), { kept, ...differ(settings(), mine) });
    await begin();
    c.check("the Guide opens again", (await title()) === "How to make an EQ");
    await main.keyboard.press("Escape");
    c.done();
  });

  it("the run ends cleanly", LIMIT, async () => {
    const c = new Checks("Guide: the run ends cleanly");
    const faults = run.appLog().filter((l) => /guide/i.test(l));
    c.check("the app's log has no fault of the Guide", faults.length === 0, faults);
    endChecks(c, await run.stop());
    c.done();
  });
});
