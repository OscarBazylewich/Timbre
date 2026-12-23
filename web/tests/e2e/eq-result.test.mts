// Your result on the test build (W7): the page over the one Studio, on two small files. An EQ calculated, saved,
// copied, used on a stand-in device and edited live there, its changes undone (one of an earlier calculation too), and
// the EQ found in History after the app started again. Two starts of the test build: what it does to Equalizer APO is in the session's own folder.

import { existsSync, readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { after, before, describe, it } from "node:test";
import type { Page } from "playwright";
import { Checks, Run, TIME_FACTOR, endChecks } from "./harness.mts";

let run: Run;
let main: Page;
/** What the first start leaves for the second. */
let history = "";

/** A curve as a file has it: a peak of `height` dB at `at` Hz. */
const file = (height: number, at: number) =>
  Array.from({ length: 200 }, (_, i) => 20 * 1000 ** (i / 199))
    .map((hz) => `${hz.toFixed(2)}\t${(70 + height * Math.exp(-((Math.log2(hz / at) / 0.7) ** 2))).toFixed(2)}`)
    .join("\n");

const HISTORY = "studio\\data\\eq\\history.json";
const FILES = {
  "studio\\data\\settings.json": JSON.stringify({ page: "eq", hotkey: "F13", onoff_hotkey: "F14" }),
  "studio\\data\\eq\\settings.json": JSON.stringify({
    eq_app: "apo",
    performance: { cores: 4 },
    best_fit: { filter_counts: [1, 2], gain_max: [6, 9], q_max: [2, 4] },
    auto: { enabled: true, manual: ["best_fit.filter_counts", "best_fit.gain_max", "best_fit.q_max"] },
  }),
  "apo\\config\\config.txt": "Include: AutoEQ Studio\\switcher.txt\r\n",
  "given\\Test IEM 7.txt": file(4, 3000),
  "given\\Test target.txt": file(9, 2000),
};

async function start(more: Record<string, string> = {}): Promise<void> {
  // (a test that failed left its app running, and this file would never end)
  await run?.stop();
  run = await Run.start({ files: { ...FILES, ...more } });
  await run.call("stand_in_devices", { devices: [["{5}", "Headset", "EarPods"]], playing: "{5}" });
  await run.call("poll_now");
  main = await run.window("main");
  for (const [kind, name] of [["target", "Test target.txt"], ["measurement", "Test IEM 7.txt"]]) {
    await run.invoke(main, "files_add", { args: { paths: [join(run.session, "given", name)], kind } });
  }
  await run.invoke(main, "win_tell", { args: { to: "main", message: { type: "InputsChanged" } } });
  await main.locator("[data-curve='meas']").waitFor({ state: "attached" });
}
before(() => start());
after(async () => {
  await run?.stop();
});

const by = (name: string) => main.locator(`[data-guide="${name}"]`);
const said = (words: string) => main.locator("[data-bubble='say'] .words", { hasText: words }).innerText();
/** The message closed: it points at the control used last, and can cover the next one (it goes to the window's bottom
 * when the PC wasn't used for a minute). */
const close = () => main.locator("[data-bubble='say'] .x").click();
const profiles = () => join(run.session, "apo", "config", "AutoEQ Studio", "profiles");
const profile = (name: string) => readFileSync(join(profiles(), name), "utf8");
const LONG = { timeout: 60_000 * TIME_FACTOR };

async function poll<T>(get: () => T | Promise<T>, ok: (v: T) => boolean, ms = 5_000 * TIME_FACTOR): Promise<T> {
  const deadline = performance.now() + ms;
  for (;;) {
    const v = await get();
    if (ok(v) || performance.now() > deadline) return v;
    await new Promise((r) => setTimeout(r, 10));
  }
}

describe("Your result", () => {
  it("an EQ calculated is saved, copied and kept in History", async () => {
    const c = new Checks("Your result: an EQ calculated is saved, copied and kept in History");
    await by("calculate").click();
    await by("save-filters").waitFor(LONG);
    const [title, error] = [await by("result-title").innerText(), await by("result-error").innerText()];
    await by("file-name").fill("My test EQ");
    await by("save-filters").click();
    const saved = await said("Saved ");
    const { output_dir } = await run.invoke<{ output_dir: string }>(main, "eq_state", { args: {} });
    const text = readFileSync(join(output_dir, "My test EQ - filters.txt"), "utf8");
    c.check(
      "EQ-RES-02, 04 and EQ-SAVE-03, 05: Your result shows the calculated EQ with its error, and Save filters writes \
its file into the session's Saved EQs under the File name",
      /^Best fit/.test(title) &&
        /^Error\s+\d+\.\d\d dB$/.test(error) &&
        saved.startsWith("Saved to Saved EQs") &&
        output_dir.startsWith(run.session) &&
        /Preamp: -?[\d.]+ dB[^]*Filter 1: ON /.test(text),
      { title, error, saved, output_dir, text },
    );
    await by("save-filters").click();
    const asked = main.getByRole("dialog", { name: "Save filters" });
    const question = await asked.innerText();
    await asked.getByRole("button", { name: "Cancel" }).click();
    await by("copy-filters").click();
    const copied = await said("Copied filters");
    await close();
    const { entries } = await run.invoke<{ entries: { saved: boolean; device: string }[] }>(main, "hist_list", { args: {} });
    c.check(
      "EQ-SAVE-04, 06 and EQ-HIST-03: saved again, it asks before it writes over the file; Copy says so; History has the \
EQ once",
      question.includes("My test EQ - filters.txt") && copied === "Copied filters" && entries.length === 1 && entries[0].saved,
      { question, copied, entries },
    );
    await by("keep-to-compare").click();
    const kept = await said("Added ");
    const list = JSON.parse(readFileSync(join(run.session, "studio", "data", "eq", "listen.json"), "utf8")) as Record<string, { eqs: { name: string; note: string }[] }>;
    const [device] = Object.keys(list);
    const [first] = list[device].eqs;
    c.check(
      "EQ-SAVE-08: Keep to compare adds the EQ to the measurement's EQs to compare, in Listen's file, named by its number",
      /^#1: Best fit, \d filters?$/.test(first.name) && /^error \d+\.\d\d dB$/.test(first.note) && kept === `Added “${first.name}” to EQs to compare for ${device}`,
      { kept, list },
    );
    await by("open-saved").click();
    const opened = await poll(() => run.call<{ asked: string[] }>("stand_ins"), (s) => s.asked.length > 0);
    c.check(
      "EQ-SAVE-07: Open the Saved EQs folder asks Windows to open the session's folder (the stand-in was asked, no \
window opened)",
      opened.asked.some((a) => a.includes("Saved EQs")),
      opened.asked,
    );
    c.done();
  });

  it("an EQ used on a device follows your edits there, and Undo changes puts it back", async () => {
    const c = new Checks("Your result: an EQ used on a device follows your edits there, and Undo changes puts it back");
    await by("use-on-device").click();
    const row = main.getByRole("menuitem", { name: "Headset (EarPods)" });
    const place = await row.innerText();
    await row.click();
    const said_ = await said("is now the EQ for");
    await close();
    const name = (await poll(() => (existsSync(profiles()) ? readdirSync(profiles()) : []), (f) => f.length > 0))[0];
    const before = profile(name);
    await by("filters-fold").locator("summary").click();
    const gain = main.locator("[data-guide='filter-gain:1']");
    const [error, was] = [await by("result-error").innerText(), await gain.inputValue()];
    await gain.fill("1.5");
    await gain.press("Enter");
    const live = await said("updates live as you edit");
    await close();
    const during = await poll(() => profile(name), (t) => / Gain 1\.5 dB/.test(t));
    const edited = [await by("result-title").innerText(), await by("result-error").innerText()];
    c.check(
      "EQ-USE-02, 03 and EQ-LIVE-01, 02: a device of the menu gets the EQ as a new profile, and an edit is written into \
that profile's file while you edit",
      place.includes("active") &&
        said_.startsWith("“My test EQ” is now the EQ for Headset (EarPods).") &&
        name === "My test EQ.txt" &&
        !/ Gain 1\.5 dB/.test(before) &&
        / Gain 1\.5 dB/.test(during) &&
        live.startsWith("“My test EQ” updates live as you edit.") &&
        edited[0].endsWith("edited") &&
        edited[1] !== error,
      { place, said_, name, before, during, live, edited, error },
    );
    await by("undo-changes").click();
    const back = await said("Restored previous EQ");
    const after_ = profile(name);
    const now = [await gain.inputValue(), await by("result-title").innerText(), await by("undo-changes").count()];
    c.check(
      "EQ-LIVE-03: Undo changes puts the profile's file back byte for byte, and the filters here as they were",
      after_ === before && back === "Restored previous EQ for “My test EQ”" && now[0] === was && !`${now[1]}`.endsWith("edited") && now[2] === 0,
      { before, after_, back, now, was },
    );
    c.done();
  });

  it("Undo changes puts back an EQ of an earlier calculation too", async () => {
    const c = new Checks("Your result: Undo changes puts back an EQ of an earlier calculation too");
    // (another calculation, with other results: Rust then has no filters of the first one's to compare with)
    const { settings } = await run.invoke<{ settings: Record<string, object> }>(main, "eq_state", { args: {} });
    const best_fit = { ...settings.best_fit, filter_counts: [3] };
    await run.invoke(main, "eq_save_settings", { args: { settings: { ...settings, best_fit } } });
    await run.invoke(main, "win_tell", { args: { to: "main", message: { type: "SettingsChanged" } } });
    await main.getByRole("tab", { name: "Choose" }).click();
    await by("calculate").click();
    await by("made-eqs").waitFor(LONG);
    const choose = async (list: string, words: RegExp) => {
      await by(list).click();
      await main.getByRole("option", { name: words }).click();
    };
    const gain = main.locator("[data-guide='filter-gain:1']");
    const type = async (value: string) => {
      await gain.fill(value);
      await gain.press("Enter");
    };
    const file = "My test EQ.txt";
    const has = (value: string) => poll(() => profile(file), (t) => t.includes(` Gain ${value} dB`));

    // The first EQ is still in the profile. Edited there, then shown again without its edits: the profile keeps them.
    await choose("made-eqs", /^#1 /);
    const was = await gain.inputValue();
    await type("1.5");
    const kept = await has("1.5");
    await choose("filter-count", /^1 filter\b/);
    await choose("filter-count", /^2 filters\b/);
    // (worked out just after the EQ is shown: until then the error is still that of the EQ before)
    const db = (words: string) => words.match(/\d+\.\d\d dB/)?.[0];
    const listed = db(await by("filter-count").innerText());
    const error = await poll(() => by("result-error").innerText(), (e) => db(e) === listed);
    const again = [await gain.inputValue(), await by("undo-changes").count(), profile(file) === kept];
    await type("2.5");
    const edited = await has("2.5");
    await by("undo-changes").click();
    const back = await said("Restored previous EQ");
    // (the page's last question to Rust is answered once the error is the shown EQ's again)
    const errorNow = await poll(() => by("result-error").innerText(), (e) => e === error);
    const [after_, now, title] = [profile(file), await gain.inputValue(), await by("result-title").innerText()];
    c.check(
      "EQ-LIVE-03, 04: an EQ of an earlier calculation, shown again and edited: Undo changes puts the profile's file \
back byte for byte as it was before those edits, and the filters here as they were shown",
      / Gain 1\.5 dB/.test(kept) &&
        `${again}` === `${[was, 0, true]}` &&
        / Gain 2\.5 dB/.test(edited) &&
        after_ === kept &&
        back === "Restored previous EQ for “My test EQ”" &&
        now === was &&
        errorNow === error &&
        !title.endsWith("edited") &&
        (await by("undo-changes").count()) === 0,
      { was, kept, again, edited, after_, back, now, error, errorNow, title },
    );
    history = readFileSync(join(run.session, HISTORY), "utf8");
    endChecks(c, await run.stop());
    c.done();
  });

  it("after the app started again, the EQ is in History and shows again with its measurement", async () => {
    const c = new Checks("Your result: after the app started again, the EQ is in History and shows again");
    await start({ [HISTORY]: history });
    const note = await by("eqd-before").innerText();
    const { entries } = await run.invoke<{ entries: Record<string, unknown>[] }>(main, "hist_list", { args: {} });
    const none = await by("no-result").count();
    await run.invoke(main, "win_tell", { args: { to: "main", message: { type: "ShowHistoryEntry", entry: entries[0] } } });
    const shows = await said("Loaded from History");
    const tip = await by("result-title").getAttribute("aria-description");
    const curve = await main.locator("[data-curve='with']").count();
    // (the message no longer names them: the graph's title does)
    const used = await main.locator("h2.title").first().innerText();
    c.check(
      "EQ-HIST-03, 04: the EQ saved is in History after a new start, and its Show brings it back on the graph, with its \
measurement and target",
      note.startsWith("Previously EQ'd once") &&
        entries.length === 1 &&
        none === 1 &&
        shows === "Loaded from History" &&
        used.includes("Test IEM 7") &&
        used.includes("Test target") &&
        (tip ?? "").startsWith("History (") &&
        curve === 1,
      { used, shows, tip, curve, note, none, entries },
    );
    endChecks(c, await run.stop());
    c.done();
  });
});
