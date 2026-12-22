// Other measurements on the test build (W10), over the one Studio: a model's files on this PC ranked for the target, an
// average put in use and undone, a website's entry that gives no file traced from a picture, and a search stopped by the
// window's close (a database is a server of the test's own on 127.0.0.1, in website.mts' lists). Ported from
// tests\eq_screen\test_compare_window.py (names kept). One start of the test build.

import { type Server, createServer } from "node:http";
import type { AddressInfo } from "node:net";
import { join } from "node:path";
import { after, before, describe, it } from "node:test";
import type { Page } from "playwright";
import { Checks, Run, TIME_FACTOR, endChecks } from "./harness.mts";
import { copyPicture, ENTRY, ENTRY_NAME, LISTS, stopped, until } from "./website.mts";

let run: Run;
let main: Page;
let server: Server;
const LIMIT = { timeout: 120_000 * TIME_FACTOR };
const site = () => `http://127.0.0.1:${(server.address() as AddressInfo).port}/slow/`;
/** The files asked of the database, and its answers, which wait for `letGo`. */
let [asked, answered] = [0, 0];
let letGo = () => {};
const go = new Promise<void>((ready) => (letGo = ready));
/** More than the app downloads at a time (6). */
const SLOW = 14;

const file = (height: number, at = 3000) =>
  Array.from({ length: 200 }, (_, i) => 20 * 1000 ** (i / 199))
    .map((hz) => `${hz.toFixed(2)}\t${(70 + height * Math.exp(-((Math.log2(hz / at) / 0.7) ** 2))).toFixed(2)}`)
    .join("\n");

const lists = () => {
  const [path] = Object.keys(LISTS) as (keyof typeof LISTS)[];
  const items = Array.from({ length: SLOW }, (_, i) => ({ kind: "measurement", name: `Slow Phone ${i + 1}`, sub: "", tag: "slow", ref: { file: `slow${i}` } }));
  const slow = { time: Date.now() / 1000, v: 2, conf: { base: site(), channels: ["L"], samples: 0 }, items };
  return { [path]: JSON.stringify({ ...JSON.parse(LISTS[path]), [site()]: slow }) };
};

before(async () => {
  server = createServer(async (_ask, answer) => {
    const n = ++asked;
    await go;
    answer.on("finish", () => answered++);
    answer.writeHead(200, { "Content-Type": "text/plain" }).end(file(3 + n / 10));
  });
  await new Promise<void>((ready) => server.listen(0, "127.0.0.1", ready));
  run = await Run.start({
    files: {
      ...lists(),
      "studio\\data\\eq\\settings.json": JSON.stringify({ databases: { extra: [site()] } }),
      "studio\\data\\settings.json": JSON.stringify({ page: "eq", offline: true, hotkey: "F13", onoff_hotkey: "F14" }),
      "given\\Truthear Gate - B&K 5128 L.txt": file(4),
      "given\\Truthear Gate - B&K 5128 R.txt": file(5),
      "given\\Test 5128 target.txt": file(9),
      "home\\Downloads\\Truthear Gate 2 - B&K 5128 L.txt": file(6),
      "home\\Downloads\\Truthear Gate 2 - B&K 5128 R.txt": file(6.5),
      "home\\Downloads\\Truthear Gate 3 - 711 L.txt": file(8, 2500),
    },
  });
  main = await run.window("main");
  const paths = (...names: string[]) => names.map((name) => join(run.session, "given", name));
  await run.invoke(main, "files_add", { args: { paths: paths("Test 5128 target.txt"), kind: "target" } });
  await run.invoke(main, "files_add", { args: { paths: paths("Truthear Gate - B&K 5128 L.txt", "Truthear Gate - B&K 5128 R.txt"), kind: "measurement" } });
  await run.invoke(main, "win_tell", { args: { to: "main", message: { type: "InputsChanged" } } });
  await main.locator("[data-guide='measurement-list'] .shown", { hasText: ENTRY }).waitFor();
});
after(async () => {
  await run?.stop();
  letGo();
  server?.closeAllConnections();
  server?.close();
});

async function openOthers(): Promise<Page> {
  await main.locator("[data-guide='other-measurements']").click();
  const page = await run.window("others");
  await run.until((w) => w.active === "others");
  return page;
}
/** Another model searched for, once the window's own first search has ended. */
async function search(page: Page, name: string): Promise<void> {
  const button = page.locator("[data-guide='others-search']:not([disabled])");
  await button.waitFor({ timeout: 30_000 * TIME_FACTOR });
  await page.locator("[data-guide='others-model']").fill(name);
  await button.click();
}
const inUse = async () => (await main.locator("[data-guide='measurement-list'] .shown").innerText()).replace(/\s+/g, " ");

describe("Other measurements", () => {
  it("the model's measurements are ranked for the target, and an average put in use can be undone", LIMIT, async () => {
    const c = new Checks("Other measurements: ranked for the target; an average, and its Undo");
    const was = await inUse();
    const page = await openOthers();
    const cards = page.locator(".card:not(.average)");
    await cards.first().waitFor({ timeout: 30_000 * TIME_FACTOR });
    await search(page, ENTRY);
    await cards.nth(2).waitFor({ timeout: 30_000 * TIME_FACTOR });
    const scores = (await page.locator(".score b").allInnerTexts()).map(Number);
    const seen = {
      model: await page.locator("[data-guide='others-model']").inputValue(),
      status: await page.locator("[data-guide='others-status']").innerText(),
      names: await page.locator(".card:not(.average) .name b").allInnerTexts(),
      scores,
      reasons: await cards.evaluateAll((all) => all.map((card) => card.querySelectorAll("li").length)),
      lines: await page.locator("[data-guide='others-chart'] path[data-line]").count(),
      ours: await cards.first().locator(".about").innerText(),
    };
    c.check(
      "ui: Which measurement to use ranks the model's measurements for the target (each with its score and reasons)",
      seen.model.includes(ENTRY) &&
        scores.length >= 3 &&
        scores.every((s, i) => s > 0 && s <= 100 && (!i || scores[i - 1] >= s)) &&
        seen.reasons.every((n) => n > 0) &&
        seen.lines === scores.length &&
        seen.ours.includes("B&K 5128"),
      seen,
    );

    const average = page.locator("[data-guide^='others-use-average:']");
    const words = await average.innerText();
    await average.click().catch(() => {});
    const w = await run.until((x) => !x.windows.others && x.active === "main");
    const said = main.locator(".bubble", { hasText: "Measurement set to" });
    await said.waitFor();
    const now = await inUse();
    await said.getByRole("button", { name: "Undo" }).click();
    const back = await until(async () => (await inUse()) === was);
    const left = await run.invoke<{ inputs: { measurements: { name: string }[] } }>(main, "eq_state", { args: {} });
    c.check(
      "EW-O16, O17: the average of the measurements on one rig is saved and put in use, the window closes, and Undo in \
Make an EQ takes its file away and puts the measurement back",
      words === "Use the average of 2" && !w.windows.others && now !== was && now.includes("average") && back && left.inputs.measurements.length === 2,
      { words, was, now, back, files: left.inputs.measurements },
    );
    c.done();
  });

  it("an average put in use shows in Make an EQ also when its window closes at once", LIMIT, async () => {
    const c = new Checks("Other measurements: closed right after Use the average");
    const was = await inUse();
    for (const wait of [0, 15, 40]) {
      const page = await openOthers();
      const cards = page.locator(".card:not(.average)");
      await search(page, ENTRY);
      await cards.nth(2).waitFor({ timeout: 30_000 * TIME_FACTOR });
      await page.locator("[data-guide^='others-use-average:']").click();
      await new Promise((r) => setTimeout(r, wait));
      await run.fire(page, "win_close", { args: {} }).catch(() => {});
      await run.until((x) => !x.windows.others && x.active === "main");
      const said = main.locator(".bubble", { hasText: "Measurement set to" });
      const told = await until(async () => (await said.count()) === 1);
      const now = await inUse();
      c.check(`EW-O24: closed ${wait} ms after the click, the average is in use and said with Undo`, told && now.includes("average"), { told, now });
      if (told) await said.getByRole("button", { name: "Undo" }).click();
      await until(async () => (await inUse()) === was);
    }
    c.done();
  });

  it("a website's entry that gives no file is traced from a picture", LIMIT, async () => {
    const c = new Checks("Other measurements: a website's entry is traced from a picture");
    await run.invoke(main, "app_set_offline", { args: { on: false } });
    const page = await openOthers();
    const link = page.locator("[data-guide^='others-link:']", { hasText: ENTRY });
    await search(page, ENTRY);
    await link.waitFor({ timeout: 30_000 * TIME_FACTOR });
    await link.click();
    const over = await run.until((w) => w.active === "wait" && w.windows.wait?.shown === true);
    const { asked: opened } = await run.call<{ asked: string[] }>("stand_ins");
    c.check(
      "Which measurement: a link of a website entry starts the wait (the browser, then the wait window on top)",
      over.stack.join() === "others,wait" && opened.some((a) => a.includes("https://graph.hangout.audio/")),
      { stack: over.stack, opened },
    );
    await copyPicture(run, 90);
    const w = await run.until((x) => !x.windows.wait && !x.windows.others && x.windows.tracer?.shown === true && x.active === "tracer");
    const tracer = await run.window("tracer");
    await tracer.locator(".stage canvas").waitFor();
    const name = await tracer.locator("h1.name").getAttribute("aria-label");
    await stopped(run);
    c.check(
      "Which measurement: the window closes when the picture comes, and the tracer gets it with the entry",
      !w.windows.others && !w.windows.wait && name === ENTRY_NAME,
      { windows: Object.keys(w.windows), name },
    );
    await run.call("post_close", { label: "tracer" });
    await run.until((x) => !x.windows.tracer && x.active === "main");
    c.done();
  });

  it("a search that runs when the window closes is stopped", LIMIT, async () => {
    const c = new Checks("Other measurements: a search that runs when the window closes is stopped");
    const page = await openOthers();
    await search(page, "Slow Phone");
    const six = await until(async () => asked === 6);
    const status = await page.locator("[data-guide='others-status']").innerText();
    void page.keyboard.press("Escape").catch(() => {});
    const w = await run.until((x) => !x.windows.others && x.active === "main");
    // (the close's own stop comes a moment after the window went: a command asked after it is answered after it)
    for (let i = 0; i < 5; i++) await run.invoke(main, "db_status", { args: {} });
    letGo();
    const got = await until(async () => answered === 6);
    // (the next files would be asked for at once)
    for (let i = 0; i < 20; i++) await run.invoke(main, "db_status", { args: {} });
    c.check(
      "EW-O24: Esc closes the window while its search downloads, and no more is downloaded than the 6 files already asked for",
      six && status.startsWith("Searching for “Slow Phone”") && !w.windows.others && got && asked === 6,
      { asked, answered, status },
    );
    endChecks(c, await run.stop());
    c.done();
  });
});
