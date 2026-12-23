// History on the test build (W10), over a History that 1.7.17 and older versions kept: read without being changed,
// removed and put back, kept to compare, shown, cleared after its question, and all of it there after a new start.
// Ported from tests\eq_screen\test_history_window.py (names kept). Two starts of the test build.

import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { after, describe, it } from "node:test";
import { isDeepStrictEqual } from "node:util";
import type { Page } from "playwright";
import { Checks, Run, TIME_FACTOR, endChecks } from "./harness.mts";
import { until } from "./website.mts";

let run: Run | undefined;
let main: Page;
let kept = { history: "", listen: "", settings: "" };
const LIMIT = { timeout: 120_000 * TIME_FACTOR };

const file = (height: number, at: number) =>
  Array.from({ length: 200 }, (_, i) => 20 * 1000 ** (i / 199))
    .map((hz) => `${hz.toFixed(2)}\t${(70 + height * Math.exp(-((Math.log2(hz / at) / 0.7) ** 2))).toFixed(2)}`)
    .join("\n");
const peak = (freq: number, gain: number) => ({ type: "PK", freq, gain, q: 1.0, enabled: true });

const EQ = "studio\\data\\eq\\";
/** Three EQs: one as 1.7.17 keeps it, with the measurement in use; one of an older version, without most of its parts;
 * and one with a part that this version doesn't know. */
const ENTRIES = [
  { key: "old-1", when: 1_700_000_000, device: "Old IEM", target: "Old target", filters: [peak(200, -2)] },
  {
    key: "s-9-1", base: "s-9-1", when: 1_760_000_000.25, device: "Test IEM 7", target: "Test target", target_file: "Test target.txt",
    meas_files: ["Test IEM 7.txt"], mode: "best_fit", label: "Best fit", saved: true, filters: [peak(3000, 4.5), peak(120, 2)], n_filters: 2,
    rms: 0.31, preamp: -4.62, adjust: {}, rig_convert: true, band: [20, 19000], site: { q: 1.5 }, result: { n_filters: 2, q_max: 2.0, gain_max: 6.0 },
  },
  { key: "odd-1", when: 1_770_000_000, device: "Other IEM", target: "Test target", mode: "manual", label: "Manual (edited)", filters: [peak(900, 1)], n_filters: 1, rms: null, preamp: -1.0, saved: false, later: { note: "from a later version" } },
];
const FILES = {
  "studio\\data\\settings.json": JSON.stringify({ page: "eq", hotkey: "F13", onoff_hotkey: "F14" }),
  [`${EQ}history.json`]: JSON.stringify(ENTRIES),
  "given\\Test IEM 7.txt": file(4, 3000),
  "given\\Test target.txt": file(9, 2000),
};

const path = (name: string) => join(run!.session, EQ, name);
const read = (name: string) => readFileSync(path(name), "utf8");
const json = (name: string) => JSON.parse(read(name));
const by = (name: string) => main.locator(`[data-guide="${name}"]`);

async function start(more: Record<string, string> = {}): Promise<Run> {
  await run?.stop();
  run = await Run.start({ files: { ...FILES, ...more } });
  main = await run.window("main");
  for (const [kind, name] of [["target", "Test target.txt"], ["measurement", "Test IEM 7.txt"]]) {
    await run.invoke(main, "files_add", { args: { paths: [join(run.session, "given", name)], kind } });
  }
  await run.invoke(main, "win_tell", { args: { to: "main", message: { type: "InputsChanged" } } });
  await main.locator("[data-curve='meas']").waitFor({ state: "attached" });
  return run;
}
after(async () => {
  await run?.stop();
});

async function openHistory(): Promise<Page> {
  await by("history").click();
  const page = await run!.window("history");
  await run!.until((w) => w.active === "history");
  await page.locator(".h-row, [data-empty]").first().waitFor();
  return page;
}
const names = async (page: Page) => (await page.locator(".h-row .name").allInnerTexts()).map((t) => t.replace(/\s+/g, " ").trim());
async function choose(page: Page, row: string, words: string): Promise<void> {
  await page.locator(".h-row", { hasText: row }).locator("[data-guide^='history-more:']").click();
  await page.getByRole("menuitem", { name: words }).click();
}
/** Does an entry of the file still have the parts it had? (its filters' parts can stand in another order; "later" is
 * no part of an EQ, and History's file loses it when it is next written, as in 1.7.17) */
const same = (was: Record<string, unknown>, now: Record<string, unknown>) =>
  Object.entries(was).every(([part, value]) => part === "later" || isDeepStrictEqual(now[part], value));
const line = (page: Page, words: string) => page.locator(".message-line .words", { hasText: words }).waitFor();

describe("History", () => {
  it("EQs of older versions are listed as they are; one removed comes back with Undo, one goes to EQs to compare", LIMIT, async () => {
    const c = new Checks("History: EQs of older versions, Undo, and Keep to compare");
    const r = await start();
    const before = read("history.json");
    const page = await openHistory();
    const listed = await names(page);
    const about = (await page.locator(".h-row .about").allInnerTexts()).map((t) => t.replace(/\s+/g, " ").trim());
    c.check(
      "EW-H01 to H06: History lists the EQs that 1.7.17 and older versions kept, the newest first, one without its parts \
too, and reading them writes nothing: the file is byte for byte as it was",
      listed.join("|") === "Other IEM → Test target · edited|Test IEM 7 → Test target · saved/copied|Old IEM → Old target" &&
        / · Manual · 1 filter · error – · pre-amp -1\.0 dB$/.test(about[0]) &&
        / · Best fit · 2 filters · error 0\.31 dB · pre-amp -4\.7 dB$/.test(about[1]) &&
        / · 1 filter · error – · pre-amp 0\.0 dB$/.test(about[2]) &&
        read("history.json") === before,
      { listed, about, same: read("history.json") === before },
    );

    await choose(page, "Old IEM", "Remove from History");
    await line(page, "Removed “Old IEM → Old target” from History");
    const without = json("history.json").map((e: { key: string }) => e.key);
    await page.locator(".message-line .undo:not(.gone)").click();
    await page.locator(".h-row", { hasText: "Old IEM" }).waitFor();
    const back = json("history.json");
    c.check(
      "EW-H12, H13: Remove from History takes the EQ out of the file, and Undo puts it back in its place, each EQ with \
its own time, words, filters and scores",
      without.join() === "s-9-1,odd-1" && back.length === 3 && ENTRIES.every((e, i) => same(e, back[i])),
      { without, back },
    );

    // (the main window's own list of the same measurement: it adds the EQ, and shows it)
    await choose(page, "Other IEM", "Keep to compare");
    await line(page, "Built for Other IEM, so it won't sound accurate on Test IEM 7.");
    await main.locator("[data-guide='compare-name:1']").waitFor({ state: "attached" });
    await until(async () => existsSync(path("listen.json")));
    const lists = json("listen.json") as Record<string, { eqs: Record<string, unknown>[] }>;
    const [added] = lists["Test IEM 7"]?.eqs ?? [];
    c.check(
      "EW-H10 and EQ-HIST-08: Keep to compare adds the EQ to the EQs to compare of the measurement in use, its name and note saying \
the IEM it was made for, in the file and in Make an EQ at once",
      String(added?.name).startsWith("Other IEM, 1 filter (") && added?.note === "made for Other IEM" && (added?.filters as { freq: number }[])[0].freq === 900,
      lists,
    );

    await page.locator("[data-guide='history-keeps']").click();
    await page.getByRole("option", { name: "The result of every run" }).click();
    await page.locator("[data-guide='history-before']").click();
    const own = () => json("settings.json").history as { keep?: string; eqd_before?: boolean } | undefined;
    await until(async () => own()?.keep === "all" && own()?.eqd_before === false);
    const gone = await until(async () => (await by("eqd-before").count()) === 0);
    // (the main window saves its own copy of the settings after a change: it must have taken these in)
    await by("rig-change").evaluate((box: HTMLInputElement) => box.click());
    await until(async () => json("settings.json").rig_convert?.enabled === false);
    c.check(
      "EW-H04, H05: History keeps and Show “Previously EQ'd” are saved at once, Make an EQ follows them, and they stay \
after it saves its settings",
      own()?.keep === "all" && own()?.eqd_before === false && gone,
      { own: own(), gone },
    );

    await page.locator(".h-row", { hasText: "Test IEM 7" }).getByRole("button", { name: "Show" }).click().catch(() => {});
    const w = await r.until((x) => !x.windows.history && x.active === "main");
    await main.locator("[data-bubble='say'] .words", { hasText: "From History: Test IEM 7 → Test target" }).waitFor();
    c.check(
      "EW-H08: Show closes History and shows the EQ in Make an EQ, over its measurement and target",
      !w.windows.history && ((await by("result-title").getAttribute("aria-description")) ?? "").startsWith("History ("),
      { active: w.active, title: await by("result-title").getAttribute("aria-description") },
    );
    kept = { history: read("history.json"), listen: read("listen.json"), settings: read("settings.json") };
    endChecks(c, await r.stop());
    c.done();
  });

  it("after a new start nothing is lost; Clear history asks first, and a file that can't be read is said", LIMIT, async () => {
    const c = new Checks("History: after a new start, Clear history, and a file that can't be read");
    const r = await start({ [`${EQ}history.json`]: kept.history, [`${EQ}listen.json`]: kept.listen, [`${EQ}settings.json`]: kept.settings });
    let page = await openHistory();
    const listed = await names(page);
    const keeps = (await page.locator("[data-guide='history-keeps'] .shown").first().innerText()).trim();
    const compared = await by("compare-name:1").inputValue();
    c.check(
      "EW-H: after a new start History has the same EQs, what it keeps is as chosen, and the EQ kept to compare is in its list",
      listed.length === 3 && read("history.json") === kept.history && keeps.startsWith("The result of every run") && compared.startsWith("Other IEM, 1 filter ("),
      { listed, keeps, compared },
    );

    const ask = page.getByRole("dialog", { name: "Clear history" });
    await page.locator("[data-guide='history-clear']").click();
    const words = (await ask.innerText()).replace(/\s+/g, " ");
    await ask.getByRole("button", { name: "Cancel" }).click();
    await ask.waitFor({ state: "detached" });
    const after_ = json("history.json").length;
    await page.locator("[data-guide='history-clear']").click();
    await ask.getByRole("button", { name: "Delete" }).click();
    await page.locator("[data-empty]").waitFor();
    const none = {
      file: json("history.json").length,
      empty: await page.locator("[data-empty]").innerText(),
      off: await page.locator("[data-guide='history-clear']").isDisabled(),
      compare: json("listen.json")["Test IEM 7"].eqs.length,
    };
    c.check(
      "EW-H14 to H16: Clear history asks before it deletes all 3 EQs; Cancel keeps them, Delete empties History and its \
file, and the EQs to compare stay",
      words.includes("Delete all 3 EQs from History? Saved files remain in your Saved EQs folder.") &&
        after_ === 3 &&
        none.file === 0 &&
        none.empty === "No EQs yet. Saved or copied EQs appear here." &&
        none.off &&
        none.compare === 1,
      { words, after_, none },
    );
    void page.keyboard.press("Escape").catch(() => {});
    await r.until((w) => !w.windows.history && w.active === "main");

    writeFileSync(path("history.json"), "{cut off");
    page = await openHistory();
    const box = main.getByRole("dialog");
    const said = await until(async () => (await box.count()) > 0 && (await box.first().innerText()).includes("Couldn't read"));
    c.check(
      "review: a data file that can't be read (History's) is said, kept as .bad",
      said && readFileSync(path("history.json.bad"), "utf8") === "{cut off",
      { said, bad: existsSync(path("history.json.bad")) },
    );
    endChecks(c, await r.stop());
    c.done();
  });
});
