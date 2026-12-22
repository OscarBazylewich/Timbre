// EQ method and Adjust the target on the test build (W6): the page over the one Studio, on two small files. Calculate
// gives an EQ on the graph, Cancel ends a calculation, Profiles' Edit opens a profile's filters as a manual EQ, and
// the window Adjust the target changes the target. One start of the test build for the file; the calculations use 4
// threads and 1 to 3 filters.

import { existsSync, readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { after, before, describe, it } from "node:test";
import type { Page } from "playwright";
import { Checks, Run, TIME_FACTOR, endChecks } from "./harness.mts";

let run: Run;
let main: Page;

/** A curve as a file has it: a peak of `height` dB at `at` Hz. */
const file = (height: number, at: number) =>
  Array.from({ length: 200 }, (_, i) => 20 * 1000 ** (i / 199))
    .map((hz) => `${hz.toFixed(2)}\t${(70 + height * Math.exp(-((Math.log2(hz / at) / 0.7) ** 2))).toFixed(2)}`)
    .join("\n");

const SETTINGS = {
  eq_app: "apo",
  performance: { cores: 4 },
  best_fit: { filter_counts: [1, 2, 3], gain_max: [6, 9, 12], q_max: [1, 1.5, 2, 3, 4, 5] },
  auto: { enabled: true, manual: ["best_fit.filter_counts", "best_fit.gain_max", "best_fit.q_max"] },
};

before(async () => {
  run = await Run.start({
    files: {
      "studio\\data\\settings.json": JSON.stringify({
        page: "eq",
        hotkey: "F13",
        onoff_hotkey: "F14",
        profiles: { p1: { name: "Day", file: "Day.txt" } },
      }),
      "studio\\data\\eq\\settings.json": JSON.stringify(SETTINGS),
      "apo\\config\\config.txt": "Include: AutoEQ Studio\\switcher.txt\r\n",
      "apo\\config\\AutoEQ Studio\\profiles\\Day.txt":
        "Preamp: -3 dB\r\nFilter 1: ON PK Fc 1000 Hz Gain 3 dB Q 1\r\nFilter 2: OFF PK Fc 200 Hz Gain -2 dB Q 2\r\n",
      "given\\Test IEM 7.txt": file(4, 3000),
      "given\\Test target.txt": file(9, 2000),
    },
  });
  main = await run.window("main");
  for (const [kind, name] of [["target", "Test target.txt"], ["measurement", "Test IEM 7.txt"]]) {
    await run.invoke(main, "files_add", { args: { paths: [join(run.session, "given", name)], kind } });
  }
  await run.invoke(main, "win_tell", { args: { to: "main", message: { type: "InputsChanged" } } });
  await main.locator("[data-curve='meas']").waitFor({ state: "attached" });
});

after(async () => {
  await run?.stop();
});

const by = (name: string, page = main) => page.locator(`[data-guide="${name}"]`);
const line = () => by("progress-line").innerText();
const saved = () => JSON.parse(readFileSync(join(run.session, "studio", "data", "eq", "settings.json"), "utf8"));
const drawn = (key: string) => main.locator(`[data-curve='${key}']`).getAttribute("d");
const LONG = { timeout: 60_000 * TIME_FACTOR };

async function poll<T>(get: () => T | Promise<T>, ok: (v: T) => boolean, ms = 5_000 * TIME_FACTOR): Promise<T> {
  const deadline = performance.now() + ms;
  for (;;) {
    const v = await get();
    if (ok(v) || performance.now() > deadline) return v;
    await new Promise((r) => setTimeout(r, 10));
  }
}

describe("EQ method", () => {
  it("Cancel ends a calculation, and Calculate can be used again", async () => {
    const c = new Checks("EQ method: Cancel ends a calculation, and Calculate can be used again");
    const tries = await poll(() => by("settings-to-try").innerText(), (t) => /\d EQs?, 1 to 3 filters/.test(t));
    await by("calculate").click();
    await by("cancel").click();
    const said = await poll(line, (t) => t === "Canceled", 20_000 * TIME_FACTOR);
    const { status } = await run.invoke<{ status: string }>(main, "run_state", { args: {} });
    c.check(
      "EQ-RUN-01, 05, 06: Settings to try says how many EQs; Cancel, beside Calculate, ends the calculation, which \
says so and leaves no EQ",
      /\d EQs?, 1 to 3 filters/.test(tries) &&
        said === "Canceled" &&
        status === "cancelled" &&
        (await by("calculate").isEnabled()) &&
        (await main.locator("[data-curve='with']").count()) === 0,
      { tries, said, status },
    );
    c.done();
  });

  it("Calculate gives an EQ on the graph", async () => {
    const c = new Checks("EQ method: Calculate gives an EQ on the graph");
    await by("calculate").click();
    await main.locator("[data-curve='with']").waitFor({ state: "attached", ...LONG });
    const tab = await main.locator("[data-guide='pane'] [aria-selected='true']").innerText();
    await main.getByRole("tab", { name: "Choose", exact: true }).click();
    const [said, filters] = [await line(), await by("filters-fold").innerText()];
    const points = (await drawn("with"))!.split("L").length;
    c.check(
      "EQ-RUN-04, 07: Calculate makes an EQ of at most 3 filters, its curve on the graph and its time under the \
button, and Your result comes to the front",
      tab === "Your result" && /^Done in [\d.]+ s$/.test(said) && /Filters\s*[123] · Pre-amp/.test(filters) && points === 480,
      { tab, said, filters, points },
    );
    const version = (await by("listen-version:sel").innerText()).replace(/\s+/g, " ").trim();
    c.check("EW-L14: Listen names the selected EQ by its number", version === "2 Selected EQ (#1)", version);
    c.done();
  });

  it("Profiles' Edit opens a profile's filters as a manual EQ", async () => {
    const c = new Checks("EQ method: Profiles' Edit opens a profile's filters as a manual EQ");
    await main.getByRole("tab", { name: "Profiles", exact: true }).click();
    await by("prof-edit:p1").click();
    const way = () => by("make-way").locator("[aria-selected='true']").innerText();
    const message = await main.locator("[data-bubble='say'] .words", { hasText: "Loaded" }).innerText();
    const tab = await main.locator("[data-guide='pane'] [aria-selected='true']").innerText();
    await main.getByRole("tab", { name: "Choose", exact: true }).click();
    const seen = await poll(way, (t) => t === "Manual");
    const filters = await poll(() => by("filters-fold").innerText(), (t) => /Filters\s*\d+ · Pre-amp -3/.test(t));
    await main.getByRole("tab", { name: "Your result", exact: true }).click();
    await by("hand-close").click();
    const back = await poll(() => by("filters-fold").innerText(), (t) => t !== filters);
    c.check(
      "EQ-MAN-11, 12, 13, 15: the profile's filters are an EQ made by hand, said with their number; Close goes back to \
the calculated EQ",
      tab === "Your result" &&
        seen === "Manual" &&
        /Pre-amp -3\.0 dB/.test(filters) &&
        message === "Loaded “Day” (2 filters) and calculated pre-amp for them" &&
        (await by("hand-close").count()) === 0 &&
        back !== filters,
      { tab, seen, filters, message, back },
    );
    c.done();
  });

  /** Whether the graph while you edit shows with Adjust the target's window over the graph, beside the main window, and
   * over the graph again; and how much of it lies under that window then (px, each way). */
  async function copyWithAdjust() {
    const card = main.locator("[data-guide='live-graph']");
    const move = async (x: number, y: number, there: boolean) => {
      await run.call("place", { label: "adjust", x, y });
      return poll(() => card.isVisible(), (seen) => seen === there);
    };
    await run.call("win_resize", { label: "main", w: 1100, h: 860 });
    await run.call("place", { label: "main", x: 0, y: 0 });
    await run.call("win_resize", { label: "adjust", w: 600, h: 300 });
    const graph = (await main.locator("[data-guide='graph']").boundingBox())!;
    const over = [graph.x + 20, graph.y] as const;
    const copies = [await move(...over, true), await move(graph.x + graph.width, 0, false), await move(...over, true)];
    const [copy, { windows }] = [await card.boundingBox(), await run.wins()];
    const { scale, frame } = windows.adjust;
    const [x, y, w, h] = frame.map((v, i) => (v - (i < 2 ? windows.main.frame[i] : 0)) / scale);
    const common = copy && [
      Math.min(copy.x + copy.width, x + w) - Math.max(copy.x, x),
      Math.min(copy.y + copy.height, y + h) - Math.max(copy.y, y),
    ].map(Math.round);
    return { copies, common, graph };
  }

  it("Adjust the target changes the target, and saves it as one of yours", async () => {
    const c = new Checks("Adjust the target: it changes the target, and saves it as one of yours");
    await main.getByRole("tab", { name: "Choose", exact: true }).click();
    const flat = await drawn("target");
    await by("target-adjust").click();
    const adjust = await run.window("adjust");
    const tilt = by("box:target_adjust.tilt", adjust);
    await tilt.press("ArrowDown");
    const tilted = await poll(() => drawn("target"), (d) => d !== flat);
    const kept = await poll(() => saved().target_adjust?.tilt, (t) => t === -0.1);
    const { copies, common, graph } = await copyWithAdjust();
    c.check(
      "EQ-FLOAT-06, 07, EQ-ADJ-06: the graph while you edit shows while the window lies over the graph, clear of it, and \
goes as the window is moved away",
      copies.join() === "true,false,true" && common !== null && Math.min(...common) <= 0,
      { copies, common, graph },
    );
    await by("adjust-save", adjust).click();
    await adjust.getByRole("textbox", { name: "Name of your target" }).fill("My target");
    await adjust.getByRole("button", { name: "Save", exact: true }).click();
    const mine = await poll(() => main.locator("[data-guide='target-list'] .shown").innerText(), (t) => t === "My target");
    const now = await poll(saved, (s) => s.target_adjust?.tilt === 0);
    const folder = (name: string): boolean =>
      existsSync(run.session) && readdirSync(run.session, { recursive: true }).some((p) => String(p).endsWith(name));
    const there = folder("My target.csv");
    const value = await poll(() => tilt.inputValue(), (v) => v === "0");
    await tilt.press("Escape");
    const gone = await poll(() => run.isOpen("adjust"), (open) => !open);
    c.check(
      "EQ-ADJ-01, 03, 06, 09, 10: a value set in the window draws the target again and is saved; Save as a target keeps the \
target as one of yours, in use, the values at 0; Esc closes the window",
      tilted !== flat && kept === -0.1 && mine === "My target" && now.target_adjust.tilt === 0 && there && value === "0" && !gone,
      { kept, mine, now: now.target_adjust, there, value, gone },
    );
    endChecks(c, await run.stop());
    c.done();
  });
});
