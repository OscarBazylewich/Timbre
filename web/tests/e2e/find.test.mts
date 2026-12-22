// Find and Sources on the test build, over the one Studio: Find opened from Make an EQ searches the session's own
// folders (the home folder is the session's; the app is offline and the tests' guard keeps the web client on this PC),
// shows a file on the graph, puts it in use and it is undone there; and a change in Sources is kept. Ported from
// tests\eq_screen\test_picker.py (names kept). One start of the test build for the file.

import { existsSync, readFileSync } from "node:fs";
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
      "studio\\data\\settings.json": JSON.stringify({ page: "eq", offline: true }),
      "given\\Test IEM 7 L.txt": file(4),
      "given\\Test IEM 7 R.txt": file(5),
      "given\\Test target.txt": file(9),
      "home\\Downloads\\Other IEM 5 L.txt": file(6),
      "home\\Downloads\\Other IEM 5 R.txt": file(7),
    },
  });
  main = await run.window("main");
  for (const [kind, names] of [["target", ["Test target.txt"]], ["measurement", ["Test IEM 7 L.txt", "Test IEM 7 R.txt"]]] as const) {
    const paths = names.map((name) => join(run.session, "given", name));
    await run.invoke(main, "files_add", { args: { paths, kind } });
    await run.invoke(main, "win_tell", { args: { to: "main", message: { type: "InputsChanged" } } });
  }
  await main.locator("[data-curve='meas']").waitFor({ state: "attached" });
});

after(async () => {
  await run?.stop();
});

const saved = () => JSON.parse(readFileSync(join(run.session, "studio", "data", "eq", "settings.json"), "utf8"));
const inUse = async () => (await main.locator("[data-guide='measurement-list'] .shown").innerText()).replace(/\s+/g, " ");
const curves = () => main.locator("[data-curve]").evaluateAll((all) => all.map((c) => c.getAttribute("data-curve")));
const row = (find: Page, name: string) => find.locator(".f-row", { hasText: name });

async function openFind(): Promise<Page> {
  await main.locator("[data-guide='measurement-find']").click();
  const find = await run.window("find");
  await run.until((w) => w.active === "find");
  return find;
}

describe("Find and Sources", () => {
  it("Find shows a file of this PC on the graph, puts it in use, and Undo takes it away", async () => {
    const c = new Checks("Find: previews, uses and undoes a file");
    const find = await openFind();
    await find.locator("[data-guide='find-search']").fill("other iem");
    await row(find, "Other IEM 5").waitFor();
    const headings = await find.locator(".f-head").allInnerTexts();
    c.check(
      "ui: Find… searches the app's files, this PC and the online lists (offline: the saved ones)",
      headings.length === 1 && headings[0].startsWith("This PC") && (await find.locator(".status").innerText()) === "Offline",
      { headings },
    );

    const before = await curves();
    await row(find, "Other IEM 5").getByRole("button", { name: "Preview" }).click();
    await row(find, "Other IEM 5").getByRole("button", { name: "Hide" }).waitFor();
    await main.waitForFunction((n) => document.querySelectorAll("[data-curve]").length > n, before.length);
    const shown = { curves: await curves(), inUse: await inUse(), line: await find.locator(".message-line .words").innerText() };
    c.check(
      "ui: Find…'s Show draws the curve on the graph without using it",
      shown.curves.length === before.length + 1 && shown.inUse === "Test IEM 7 (2 files)" && shown.line === "Shown on the graph behind this window",
      { before, shown },
    );

    await row(find, "Other IEM 5").getByRole("button", { name: "Use", exact: true }).click().catch(() => {});
    const gone = await run.until((w) => !w.windows.find && w.active === "main");
    await main.locator("[data-guide='measurement-list'] .shown", { hasText: "Other IEM 5" }).waitFor();
    const said = main.locator(".bubble", { hasText: "Measurement set to" });
    await said.waitFor();
    const files = ["L", "R"].map((s) => join(run.session, "studio", "inputs", "measurement", `Other IEM 5 ${s}.txt`));
    const used = { inUse: await inUse(), files: files.map((f) => existsSync(f)), stack: gone.stack };
    c.check("ui: Find…'s Use puts a file from this PC into the app and in use", used.inUse === "Other IEM 5 (2 files)" && !gone.windows.find, used);

    await said.getByRole("button", { name: "Undo" }).click();
    await main.locator("[data-guide='measurement-list'] .shown", { hasText: "Test IEM 7" }).waitFor();
    const list = await run.invoke<{ inputs: { measurements: { name: string }[] } }>(main, "eq_state", { args: {} });
    const names = list.inputs.measurements.map((m) => m.name);
    c.check(
      "review: Use offers Undo, which takes the file it made away and puts the measurement back",
      names.join() === "Test IEM 7 L.txt,Test IEM 7 R.txt",
      { names },
    );
    c.done();
  });

  it("Sources, over Find, keeps a change and Undo takes it back", async () => {
    const c = new Checks("Sources: keeps a change");
    const find = await openFind();
    await find.locator("[data-guide='find-sources']").click();
    const sources = await run.window("sources");
    const over = await run.until((w) => w.active === "sources");
    const first = sources.locator(".s-row.cols").first();
    await first.waitFor();
    const turn = first.getByRole("switch");
    const was = await turn.getAttribute("aria-checked");
    await turn.click();
    const undo = sources.locator(".message-line .undo:not(.gone)");
    await undo.waitFor();
    const off = { state: await turn.getAttribute("aria-checked"), saved: saved().databases?.disabled };
    // (main saves its own copy of the settings after a change: it must have taken this one in)
    await main.locator("[data-guide='rig-change']").evaluate((box: HTMLInputElement) => box.click());
    const deadline = performance.now() + 10_000 * TIME_FACTOR;
    while (saved().rig_convert?.enabled !== false && performance.now() < deadline) await new Promise((r) => setTimeout(r, 20));
    const kept = saved().rig_convert?.enabled === false && saved().databases?.disabled;
    await undo.click();
    await sources.locator(".s-row.cols").first().locator("[aria-checked='true']").waitFor();
    c.check(
      "sources: a database switched off is saved at once and stays off after the main window saves its settings; Undo switches it on again",
      over.stack.join() === "find,sources" && was === "true" && off.state === "false" && off.saved?.length === 1 && kept?.length === 1 && !saved().databases?.disabled?.length,
      { stack: over.stack, was, off, kept, now: saved().databases },
    );

    // (not waited for: its page goes with it)
    void sources.keyboard.press("Escape").catch(() => {});
    const back = await run.until((w) => !w.windows.sources && w.active === "find");
    c.check("sources: Esc closes it, and Find… takes input again", back.stack.join() === "find" && back.windows.find.enabled, back.stack);
    c.done();
  });

  it("Trace a graph image opens the tracer in front, and Find closes", async () => {
    const c = new Checks("Find: Trace a graph image");
    const find = await run.window("find");
    await find.locator("[data-guide='find-trace']").click().catch(() => {});
    await run.window("tracer");
    const w = await run.until((x) => !x.windows.find && x.windows.tracer?.shown === true && x.active === "tracer");
    c.check("TR-001: Find… has closed, and the tracer is shown and has the activation", !w.windows.find && w.active === "tracer" && w.windows.main.enabled, {
      active: w.active,
      stack: w.stack,
    });
    endChecks(c, await run.stop());
    c.done();
  });
});
