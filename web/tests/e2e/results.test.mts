// All results on the test build (W10): a run with several filter counts and maximum Qs, every result of it in the
// window, one shown in Make an EQ by a click while the window stays, and Esc; and how wide it opens. One start of the
// test build.

import { join } from "node:path";
import { after, before, describe, it } from "node:test";
import type { Page } from "playwright";
import { EIGHTEEN, NINE_BY_SIX, run as made } from "../results/given.ts";
import { Checks, Run, TIME_FACTOR, endChecks } from "./harness.mts";
import { until } from "./website.mts";

let run: Run;
let main: Page;

/** A curve as a file has it: a peak of `height` dB at `at` Hz. */
const file = (height: number, at: number) =>
  Array.from({ length: 200 }, (_, i) => 20 * 1000 ** (i / 199))
    .map((hz) => `${hz.toFixed(2)}\t${(70 + height * Math.exp(-((Math.log2(hz / at) / 0.7) ** 2))).toFixed(2)}`)
    .join("\n");

before(async () => {
  run = await Run.start({
    files: {
      "studio\\data\\settings.json": JSON.stringify({ page: "eq", hotkey: "F13", onoff_hotkey: "F14" }),
      "studio\\data\\eq\\settings.json": JSON.stringify({
        performance: { cores: 4 },
        best_fit: { filter_counts: [1, 2, 3], gain_max: [6], q_max: [2, 4], random_starts: 0, seed_with_site: false },
        auto: { enabled: true, manual: ["best_fit.filter_counts", "best_fit.gain_max", "best_fit.q_max", "best_fit.random_starts", "best_fit.seed_with_site"] },
      }),
      "given\\Test IEM 7.txt": file(4, 3000),
      "given\\Test target.txt": file(9, 1500),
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

const by = (name: string) => main.locator(`[data-guide="${name}"]`);

describe("All results", () => {
  it("opens wide enough for its whole grid when the screen has room", { timeout: 60_000 * TIME_FACTOR }, async () => {
    const c = new Checks("All results: how wide it opens");
    /** Opened with a run made up, on a screen with this room (logical pixels). */
    const opened = async (results: typeof EIGHTEEN, room: [number, number], wide: boolean) => {
      await run.call("stand_in", { size: room });
      await run.invoke(main, "win_open", { args: { label: "results", args: made(results) } });
      const page = await run.window("results");
      const s = await run.until((w) => w.active === "results" && (!wide || w.windows.results.inner[0] > 940));
      const w = s.windows.results;
      const sideways = await page.locator(".grid-box").evaluate((box) => box.scrollWidth - box.clientWidth);
      const middle = ([x, , width]: number[]) => x + width / 2;
      const right = w.frame[0] + w.frame[2] - (w.area?.[0] ?? 0);
      const off = middle(w.frame) - middle(s.windows.main.frame);
      void page.keyboard.press("Escape").catch(() => {});
      await run.until((x) => !x.windows.results && x.active === "main");
      return { inner: w.inner, smallest: w.smallest_inner, sideways, off, right: right / w.scale };
    };
    const big = await opened(NINE_BY_SIX, [1920, 1032], true);
    c.check(
      "EW-R02: All results opens wider than 940 px for a grid of nine filter counts by six maximum Qs when the screen has \
room, all of the grid in sight, in the middle of Make an EQ; its height (720) and its smallest size (720 x 560) stay",
      big.inner[0] > 940 && big.sideways === 0 && Math.abs(big.off) <= 2 && Math.abs(big.inner[1] - 720) <= 1 &&
        Math.abs(big.smallest[0] - 720) <= 1 && Math.abs(big.smallest[1] - 560) <= 1,
      big,
    );
    const laptop = await opened(NINE_BY_SIX, [1097, 569], true);
    c.check(
      "EW-R02: on a laptop's screen at 175 % it opens at most 90 % as wide as the screen, all of it on the screen, and the \
grid scrolls sideways",
      Math.abs(laptop.inner[0] - 1097 * 0.9) <= 1 && laptop.sideways > 0 && laptop.right <= 1098,
      laptop,
    );
    const small = await opened(EIGHTEEN, [1920, 1032], false);
    await run.call("stand_in", {});
    c.check("EW-R02: a grid with room at 940 px opens the window at 940 px", Math.abs(small.inner[0] - 940) <= 1 && small.sideways === 0, small);
    c.done();
  });

  it("every result of a run, one shown in Make an EQ by a click", { timeout: 120_000 * TIME_FACTOR }, async () => {
    const c = new Checks("All results: every result of a run, one shown in Make an EQ by a click");
    await by("calculate").click();
    await by("all-results").waitFor({ timeout: 90_000 * TIME_FACTOR });
    const count = Number((await by("all-results").innerText()).match(/\d+/)?.[0]);
    await by("all-results").click();
    const page = await run.window("results");
    const open = await run.until((w) => w.active === "results");
    await page.locator(".table tbody tr").first().waitFor();
    const rows = page.locator(".table tbody tr");
    const errors = (await page.locator(".table tbody td:first-child").allInnerTexts()).map((t) => parseFloat(t));
    const marked = await page.locator(".table tbody tr.selected").innerText();
    const grid = {
      rows: await page.locator(".grid tbody th").allInnerTexts(),
      columns: await page.locator(".grid thead th").allInnerTexts(),
      cells: await page.locator(".grid tbody button").count(),
    };
    c.check(
      "EQ-RES-05 and EW-R01 to R09: All results opens over Make an EQ with the run's number and count in its title, lists \
each result, the lowest error first, has the lowest of each filter count and maximum Q in its grid, and marks the \
result shown, the recommended one",
      open.windows.main?.enabled === false &&
        open.windows.results?.title === `All ${count} results of #1` &&
        (await rows.count()) === count &&
        count >= 4 &&
        errors.every((e, i) => !i || errors[i - 1] <= e) &&
        marked.includes("✓ recommended") &&
        grid.rows.length >= 2 &&
        grid.columns.join() === "Maximum Q 2,Maximum Q 4" &&
        grid.cells > 0,
      { title: open.windows.results?.title, count, errors, marked, grid },
    );

    const [title, error] = [await by("result-title").innerText(), await by("result-error").innerText()];
    const other = page.locator(".table tbody tr:not(.selected)").last();
    const its = (await other.innerText()).split("\t").map((t) => t.trim());
    await other.click();
    const shows = await until(async () => (await by("result-error").innerText()).includes(Number(its[0]).toFixed(2)));
    const now = {
      title: await by("result-title").innerText(),
      error: await by("result-error").innerText(),
      filters: await by("filter-count").innerText(),
      marked: (await page.locator(".table tbody tr.selected").innerText()).split("\t")[0].trim(),
      open: await run.isOpen("results"),
    };
    c.check(
      "EW-R10, R11: a click on a result shows it in Your result, with its filters and error, and All results stays open, \
that result marked",
      shows && now.error !== error && now.filters.startsWith(its[1]) && now.marked === its[0] && now.open,
      { title, error, its, now },
    );

    await page.locator("[data-guide='results-sort:n_filters']").click();
    await page.locator("[data-guide='results-sort:n_filters']").click();
    const counts = (await page.locator(".table tbody td:nth-child(2)").allInnerTexts()).map(Number);
    void page.keyboard.press("Escape").catch(() => {});
    const back = await run.until((w) => !w.windows.results && w.active === "main");
    c.check(
      "EW-R07, R12: a heading clicked twice sorts from the most filters to the fewest; Esc closes the window, and Make an \
EQ takes input again with the result chosen",
      counts.every((n, i) => !i || counts[i - 1] >= n) && !back.windows.results && back.windows.main.enabled && (await by("result-error").innerText()) === now.error,
      { counts, active: back.active },
    );
    endChecks(c, await run.stop());
    c.done();
  });
});
