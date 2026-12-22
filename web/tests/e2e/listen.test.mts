// Listen on the test build (W8): the bar over the one Studio, with the silent stand-in for the sound card (a test build
// opens none: rust\app\src\parts.rs). It plays and marks the graph, says why a sound can't play, and what you chose
// last and your EQs to compare are in their files though the app quits at once. One start of the test build.

import { readFileSync } from "node:fs";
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

  it("stops as the window hides, and keeps the name being typed", async () => {
    const c = new Checks("Listen: stops as the window hides, and keeps the name being typed");
    const eqs = [{ key: "typed", name: "Before", note: "pasted", filters: [{ ...peak, freq: 500 }], shown: true, color: 0 }];
    await run.invoke(main, "listen_save", { args: { device: DEVICE, eqs } });
    await run.invoke(main, "win_tell", { args: { to: "main", message: { type: "ListenChanged", device: DEVICE } } });
    await at("listen-version:typed").waitFor();
    await main.getByRole("tab", { name: "Your result" }).click();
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
    // (as History's window adds one)
    const eqs = [{ key: "one", name: "First", note: "pasted", filters: [peak], shown: true, color: 0 }];
    await run.invoke(main, "listen_save", { args: { device: DEVICE, eqs } });
    await run.invoke(main, "win_tell", { args: { to: "main", message: { type: "ListenChanged", device: DEVICE } } });
    await at("listen-version:one").waitFor();
    await main.locator("[data-curve='pin:First']").waitFor({ state: "attached" });
    await main.getByRole("tab", { name: "Your result" }).click();
    await at("compare-name:1").fill("  Renamed   EQ ");
    await at("compare-name:1").press("Enter");
    const shown = [await at("compare-name:1").inputValue(), await at("listen-version:one").innerText()];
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
