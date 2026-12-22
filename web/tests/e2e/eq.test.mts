// Make an EQ on the test build (W4): its page over the one Studio. It opens with no files, a target and a measurement
// are added and their curves drawn, and a change just made is saved though the app quits at once. One start of the test
// build for the file.

import { readFileSync } from "node:fs";
import { join } from "node:path";
import { after, before, describe, it } from "node:test";
import type { Page } from "playwright";
import { Checks, Run, TIME_FACTOR, endChecks } from "./harness.mts";

let run: Run;
let main: Page;

/** A curve as a file has it: a peak of `height` dB at 3 kHz. */
const file = (height: number) =>
  Array.from({ length: 200 }, (_, i) => 20 * 1000 ** (i / 199))
    .map((hz) => `${hz.toFixed(2)}\t${(70 + height * Math.exp(-((Math.log2(hz / 3000) / 0.7) ** 2))).toFixed(2)}`)
    .join("\n");

before(async () => {
  run = await Run.start({
    files: {
      "studio\\data\\settings.json": JSON.stringify({ page: "eq" }),
      "given\\Test IEM 7 L.txt": file(4),
      "given\\Test IEM 7 R.txt": file(5),
      "given\\Test target.txt": file(9),
    },
  });
  main = await run.window("main");
});

after(async () => {
  await run?.stop();
});

const saved = () => JSON.parse(readFileSync(join(run.session, "studio", "data", "eq", "settings.json"), "utf8"));
const title = () => main.locator(".make-eq .title").innerText();
const drawn = (key: string) => main.locator(`[data-curve='${key}']`).getAttribute("d");

describe("Make an EQ", () => {
  it("opens with no files yet", async () => {
    const c = new Checks("Make an EQ: opens with no files yet");
    // (EQ method's own box comes with that part's code)
    const placeholders = main.locator(".make-eq .combo.placeholder .shown");
    await placeholders.nth(2).waitFor();
    const boxes = await placeholders.allInnerTexts();
    const words = await main.locator(".make-eq [data-guide='graph'] .words").innerText();
    c.check(
      "EQ-OPEN-01, EQ-FILES-04, EQ-GRAPH-16: it opens whole; with no files its boxes and its graph say what to do",
      boxes.join() === "No targets: click Find or Add,No measurements: click Find or Add,Select your EQ app" &&
        words === "No curves yet. Select a target and a measurement.",
      { boxes, words },
    );
    c.done();
  });

  it("adds files and draws their curves", async () => {
    const c = new Checks("Make an EQ: adds files and draws their curves");
    // (as Add gives Rust the paths that Windows' file window chose: that window never opens in a test)
    const add = async (kind: string, ...names: string[]) => {
      const paths = names.map((name) => join(run.session, "given", name));
      const { said } = await run.invoke<{ said: string[] }>(main, "files_add", { args: { paths, kind } });
      await run.invoke(main, "win_tell", { args: { to: "main", message: { type: "InputsChanged" } } });
      return said;
    };
    const said = [...(await add("target", "Test target.txt")), ...(await add("measurement", "Test IEM 7 L.txt", "Test IEM 7 R.txt"))];
    // (the curves of the second add come after its lists)
    await main.locator("[data-guide='measurement-files']").waitFor();
    await main.locator("[data-curve='meas']").waitFor({ state: "attached" });
    const seen = {
      title: (await title()).replace(/\s+/g, " "),
      list: await main.locator("[data-guide='measurement-list'] .shown").innerText(),
      line: await main.locator("[data-guide='measurement-files']").innerText(),
      points: [(await drawn("target"))!, (await drawn("meas"))!].map((d) => d.split("L").length),
    };
    c.check(
      "EQ-FILES-02, 03, 05, 08, EQ-GRAPH-01, 09: files added are in the lists and in use, L and R as one device, and \
their curves are drawn, 480 points each",
      !said.length &&
        seen.title === "Test IEM 7 → Test target" &&
        seen.list.replace(/\s+/g, " ") === "Test IEM 7 (2 files)" &&
        seen.line.startsWith("2 files selected") &&
        seen.points.join() === "480,480",
      { said, seen },
    );
    c.done();
  });

  it("a quit right after a change loses nothing", async () => {
    const c = new Checks("Make an EQ: a quit right after a change loses nothing");
    const was = await main.locator("[data-guide='rig-change']").isChecked();
    await main.locator("[data-guide='rig-change']").click();
    await main.locator("[data-guide='graph-view']").press("ArrowUp");
    // (the app's own quit, sooner after the change than anyone reaches Quit in the tray's menu)
    await run.fire(main, "quit");
    const deadline = performance.now() + 20_000 * TIME_FACTOR;
    while ((await run.measure()).alive && performance.now() < deadline) await new Promise((r) => setTimeout(r, 20));
    const views = JSON.parse(readFileSync(join(run.session, "studio", "data", "settings.json"), "utf8")).graph;
    c.check(
      "EQ-TIME-01, SW-179: a setting and a view of the graph changed just before Quit are in the files",
      was && saved().rig_convert?.enabled === false && views?.view === "rel",
      { was, now: saved().rig_convert, views },
    );
    endChecks(c, await run.stop(true));
    c.done();
  });
});
