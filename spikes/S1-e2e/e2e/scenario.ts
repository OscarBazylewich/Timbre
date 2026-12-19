// What every run plays, as G5's e2e tests will: type and read in the main window, open the modal Find window, drive
// both windows at once, filter Find's rows by typing, and use a row, which tells the main window and closes Find; then
// the run's clean end. Each step is timed; each result is a plain-words check. Used by app.test.ts, hidden.test.ts
// and soak.ts.

import { type Checks, type Ended, type Run, TIME_FACTOR } from "./harness.ts";

/** Milliseconds each step took. */
export interface StepTimes {
  type: number;
  findOpen: number;
  both: number;
  filter: number;
  use: number;
  findGone: number;
}

const since = (t: number) => performance.now() - t;

/** Waits until a window's page is gone (its window closed): asked every 10 ms, for up to `ms`. */
export async function untilClosed(run: Run, label: string, ms = 5_000 * TIME_FACTOR): Promise<void> {
  const deadline = performance.now() + ms;
  while (await run.isOpen(label)) {
    if (performance.now() > deadline) throw new Error(`the ${label} window was still open after ${ms} ms`);
    await new Promise((r) => setTimeout(r, 10));
  }
}

export const HD6_ROWS = ["Sennheiser HD 600", "Sennheiser HD 650", "Sennheiser HD 660S2", "Sennheiser HD 560S"];

export async function scenario(run: Run, c: Checks): Promise<StepTimes> {
  const main = await run.window("main");
  let t = performance.now();
  const box = main.getByRole("textbox", { name: "Target name" });
  await box.fill("Sennheiser HD 600");
  await box.press("End");
  await main.keyboard.type(" ✓ é");
  const typed = await box.inputValue();
  c.check("words typed by the driver are in the main window's box, letters beyond ASCII too", typed === "Sennheiser HD 600 ✓ é", typed);
  const type = since(t);

  t = performance.now();
  await main.getByRole("button", { name: "Find…" }).click();
  const find = await run.window("find");
  const findOpen = since(t);

  t = performance.now();
  const [mainInfo, findInfo, used, found] = await Promise.all([
    run.winInfo("main"),
    run.winInfo("find"),
    main.locator("#used").textContent(),
    find.locator("#found").textContent(),
  ]);
  const both = since(t);
  c.check("while Find is open, Windows keeps the main window from taking input", mainInfo.enabled === false, mainInfo);
  c.check(
    "Find is owned by the main window, shown or not as the run asks",
    findInfo.owner === "main" && findInfo.shown === (run.case === "shown"),
    findInfo,
  );
  c.check("both windows' pages are read at the same time", used === "Nothing used yet" && found === "30 of 30", {
    used,
    found,
  });

  t = performance.now();
  await find.getByRole("searchbox", { name: "Search" }).fill("hd 6");
  const rows = await find.locator("#rows li span").allTextContents();
  const filter = since(t);
  c.check("words typed in Find's search box leave only the rows that have them", JSON.stringify(rows) === JSON.stringify(HD6_ROWS), rows);

  t = performance.now();
  await find.getByRole("button", { name: "Use Sennheiser HD 650" }).click();
  await main.getByText("Used: Sennheiser HD 650").waitFor();
  const use = since(t);
  t = performance.now();
  await untilClosed(run, "find");
  const findGone = since(t);
  const after = await run.winInfo("main");
  c.check("Use in Find tells the main window, and Find closes", !(await run.isOpen("find")));
  c.check("once Find has closed, the main window takes input again", after.enabled === true, after);
  return { type, findOpen, both, filter, use, findGone };
}

/** The checks of a run's end (s1-launch's last line). */
export function endChecks(c: Checks, e: Ended): void {
  c.check("the test build ends by itself when asked, exit code 0", e.ended_by_itself && e.exit_code === 0, e);
  c.check("its web view processes end by themselves soon after", e.ms_all_gone !== null && e.test_build_gone, e);
  c.check("no window of the run was ever on the owner's desktop", e.owner_desktop_windows === 0, e);
  c.check("the owner's foreground window was never one of the run's", e.focus_taken === 0 && e.polls > 0, e);
}
