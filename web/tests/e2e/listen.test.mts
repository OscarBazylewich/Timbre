// Listen on the test build (W8): the bar over the one Studio, with the silent stand-in for the sound card (a test build
// opens none: rust\app\src\parts.rs). It plays and marks the graph, says why a sound can't play, and what you chose
// last and your EQs to compare are in their files though the app quits at once. One start of the test build.

import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { after, before, describe, it } from "node:test";
import type { Page } from "playwright";
import { Checks, Run, TIME_FACTOR, endChecks } from "./harness.mts";

let run: Run;
let main: Page;
const DEVICE = "Test IEM 7";

const file = (height: number) =>
  Array.from({ length: 200 }, (_, i) => 20 * 1000 ** (i / 199))
    .map((hz) => `${hz.toFixed(2)}\t${(70 + height * Math.exp(-((Math.log2(hz / 3000) / 0.7) ** 2))).toFixed(2)}`)
    .join("\n");

before(async () => {
  run = await Run.start({
    files: {
      "studio\\data\\settings.json": JSON.stringify({ page: "eq", listen: { src: "sweep", vol: -40 } }),
      [`given\\${DEVICE}.txt`]: file(4),
      "given\\Test target.txt": file(9),
      "given\\Not a sound.mp3": "words",
    },
  });
  main = await run.window("main");
  for (const [kind, name] of [["target", "Test target.txt"], ["measurement", `${DEVICE}.txt`]]) {
    await run.invoke(main, "files_add", { args: { paths: [join(run.session, "given", name)], kind } });
  }
  await run.invoke(main, "win_tell", { args: { to: "main", message: { type: "InputsChanged" } } });
  await main.locator("[data-guide='listen-play']").waitFor();
});

after(async () => {
  await run?.stop();
});

const at = (guide: string) => main.locator(`[data-guide='${guide}']`);
const data = (...parts: string[]) => JSON.parse(readFileSync(join(run.session, "studio", "data", ...parts), "utf8"));
const peak = { type: "PK", freq: 1000, gain: 3, q: 1, enabled: true };
/** An EQ's version on the bar, by its name. */
const version = (name: string) => main.locator("[data-guide^='listen-version:']", { hasText: name });

/** One EQ to compare and no other: those there are removed, and History's window says this one (Keep to compare). */
async function keepOnly(name: string, filters: object[]): Promise<void> {
  await main.getByRole("tab", { name: "Your result" }).click();
  const removes = main.locator("[data-guide^='compare-remove:']");
  for (let left = await removes.count(); left; left--) {
    await removes.first().click();
    await main.waitForFunction((n) => document.querySelectorAll("[data-guide^='compare-remove:']").length < n, left);
  }
  const message = { type: "KeepToCompare", device: DEVICE, name, note: "pasted", filters, engine: null };
  await run.invoke(main, "win_tell", { args: { to: "main", message } });
  await version(name).waitFor();
}

describe("Listen", () => {
  it("plays through the stand-in and marks the graph", async () => {
    const c = new Checks("Listen: plays through the stand-in and marks the graph");
    const opened = [await at("listen-sound").locator(".shown").innerText(), await at("listen-volume").inputValue()];
    await at("listen-play").click();
    await at("listen-play").getByText("Stop").waitFor();
    const mark = main.locator("[data-guide='graph'] line.marker");
    await mark.waitFor({ state: "attached" });
    const tooltip = await at("listen-version:off").getAttribute("aria-description");
    await at("listen-play").click();
    await at("listen-play").getByText("Play").waitFor();
    await mark.waitFor({ state: "detached" });
    c.check(
      "EW-L05, 07, 23, SW-180: the bar opens with the sound and the volume kept, plays the sweep with its frequency marked on the graph, \
tells each version's level, and Stop takes the mark away",
      opened.join() === "Sweep 20 Hz-20 kHz,-40" && /^Key 1 · Level -?\d+\.\d dB$/.test(tooltip ?? ""),
      { opened, tooltip },
    );
    c.done();
  });

  it("says why a sound can't play", async () => {
    const c = new Checks("Listen: says why a sound can't play");
    const none = await run.attempt(main, "audio_play", { args: { source: "file" } });
    const path = join(run.session, "given", "Not a sound.mp3");
    const read = await run.invoke<{ words: string; read: boolean }>(main, "audio_open_file", { args: { path } });
    c.check(
      "EW-L12, 13: your audio file with none read is missing (the page asks for one), and one that isn't a sound says what to use",
      (none.error as { kind?: string })?.kind === "missing" &&
        !read.read &&
        read.words === "Couldn't read Not a sound.mp3. Use an MP3, FLAC, WAV, or OGG file.",
      { none, read },
    );
    c.done();
  });

  it("checks the tone's range and reads pasted filters", async () => {
    const c = new Checks("Listen: checks the tone's range and reads pasted filters");
    await at("listen-sound").click();
    await main.getByRole("option", { name: "Tone (select a frequency)" }).click();
    const [from, to] = [at("listen-tone-from"), at("listen-tone-to")];
    const tip = async (box: typeof from, words: string) => {
      await main.waitForFunction(([guide, words]) => (document.querySelector(`[data-guide='${guide}']`)?.getAttribute("aria-description") ?? "") === words, [
        await box.getAttribute("data-guide"),
        words,
      ]);
      return words;
    };
    await from.fill("5000,7");
    const part = await tip(from, "Integers only: 20 to 20000 Hz");
    await from.press("Tab");
    await main.getByText("Adjusted to 5001 (allowed: 20 to 20000 Hz)").first().waitFor();
    const left = await from.inputValue();
    await to.fill("100");
    const pair = await tip(to, "Must be at least 5001 Hz");
    await to.fill("9000");
    await tip(to, "");
    await main.getByRole("tab", { name: "Your result" }).click();
    await at("compare-add-paste").click();
    await at("listen-paste-name").fill("Forum EQ");
    await at("listen-paste-filters").fill("Preamp: -3 dB\nFilter 1: ON PK Fc 100 Hz Gain 3 dB Q 1\n2000 -2.5 1.4");
    await at("listen-paste-add").click();
    await main.locator("[data-curve='pin:Forum EQ']").waitFor({ state: "attached" });
    // (on the graph at once; in the file as Rust answers)
    const file = join(run.session, "studio", "data", "eq", "listen.json");
    const deadline = performance.now() + 5_000 * TIME_FACTOR;
    while (!existsSync(file) && performance.now() < deadline) await new Promise((r) => setTimeout(r, 20));
    const kept = data("eq", "listen.json")[DEVICE]?.eqs[0];
    c.check(
      "EW-L11: the tone's From and To follow the app's own rules: a part of a number and a To under From are red with why, and leaving a box moves its value",
      [part, left, pair].join() === "Integers only: 20 to 20000 Hz,5001,Must be at least 5001 Hz",
      { part, left, pair },
    );
    c.check(
      "EW-L33: pasted filters are read by the app and added to EQs to compare, on the graph and in the list's file",
      kept?.name === "Forum EQ" && kept.filters.length >= 1 && kept.filters[0].freq === 100 && kept.filters[0].gain === 3,
      kept,
    );
    await at("listen-sound").click();
    await main.getByRole("option", { name: "Sweep 20 Hz-20 kHz" }).click();
    c.done();
  });

  it("stops as the window hides, and keeps the name being typed", async () => {
    const c = new Checks("Listen: stops as the window hides, and keeps the name being typed");
    await keepOnly("Before", [{ ...peak, freq: 500 }]);
    await at("listen-play").click();
    await at("listen-play").getByText("Stop").waitFor();
    await at("compare-name:1").click();
    await main.keyboard.type(" and");
    await run.call("post_close", { label: "main" });
    const hidden = await run.until((w) => w.windows.main?.shown === false);
    const now = () => main.evaluate(() => document.querySelector("[data-guide='listen-play']")?.textContent?.trim());
    const name = () => data("eq", "listen.json")[DEVICE]?.eqs[0].name as string;
    const deadline = performance.now() + 5_000 * TIME_FACTOR;
    while (((await now()) !== "Play" || name() === "Before") && performance.now() < deadline) {
      await new Promise((r) => setTimeout(r, 20));
    }
    c.check("EW-L38: the sound stops when the main window closes to the tray", (await now()) === "Play", {
      hidden: hidden.windows.main,
      play: await now(),
    });
    c.check(
      "EW-L28: a name still being typed in its box is in its file once the window is in the tray (a quit from there keeps it)",
      name().includes(" and") && (await at("compare-name:1").inputValue()) === name(),
      { kept: name(), box: await at("compare-name:1").inputValue() },
    );
    await run.call("show_main");
    await run.until((w) => w.windows.main?.shown === true);
    c.done();
  });

  it("keeps the EQs to compare and the choices of the last moment", async () => {
    const c = new Checks("Listen: keeps the EQs to compare and the choices of the last moment");
    await keepOnly("First", [peak]);
    await main.locator("[data-curve='pin:First']").waitFor({ state: "attached" });
    await at("compare-name:1").fill("  Renamed   EQ ");
    await at("compare-name:1").press("Enter");
    const shown = [await at("compare-name:1").inputValue(), await version("Renamed EQ").innerText()];
    await at("listen-volume").press("ArrowRight");
    await at("listen-same-level").click();
    await run.fire(main, "quit");
    const deadline = performance.now() + 20_000 * TIME_FACTOR;
    while ((await run.measure()).alive && performance.now() < deadline) await new Promise((r) => setTimeout(r, 20));
    const [kept, choices] = [data("eq", "listen.json")[DEVICE]?.eqs, data("settings.json").listen];
    c.check(
      "EW-L24, 26, 29, SW-180: an EQ added elsewhere comes into the list, the bar and the graph; its new name, the volume and Same level \
changed just before Quit are in their files",
      shown[0] === "Renamed EQ" &&
        shown[1].replace(/\s+/g, " ") === "2 Renamed EQ" &&
        kept?.length === 1 &&
        kept[0].name === "Renamed EQ" &&
        choices.vol === -39 &&
        choices.lm === false &&
        choices.src === "sweep",
      { shown, kept, choices },
    );
    endChecks(c, await run.stop(true));
    c.done();
  });
});
