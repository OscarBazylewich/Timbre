// The floating graph while a calculation goes on, with the page's real Calculate and Cancel. Ported from
// tests\eq_screen\test_live_graph_cancel.py (names kept). Where the graph goes for a Cancel at a given place:
// filters-floating.test.ts.

import { afterEach, expect, test } from "vitest";
import { page, userEvent } from "vitest/browser";
import { drawnAgain, meets, putBack, rect } from "../../eq-filters/laid";
import { PARTS, TEN } from "../../eq-filters/fixture";
import { openMethod } from "../../eq-method/fixture";
import { count } from "../../eq/fixture";
import { editingOf } from "../../../src/screens/eq/filters/editing.svelte";

afterEach(putBack);

/** An EQ on the page, the filters in sight and the graph over the page, with EQ method in the panel. */
async function floated() {
  await page.viewport(1200, 760);
  const host = document.createElement("div");
  host.style.cssText = "position: fixed; inset: 0";
  document.body.append(host);
  const w = await openMethod({ target: host, parts: PARTS });
  w.eq.showEq({ id: "1#1", filters: TEN });
  await drawnAgain();
  w.guide<HTMLDetailsElement>("filters-fold")!.open = true;
  await drawnAgain();
  const stage = w.c.querySelector<HTMLElement>(".stage")!;
  stage.scrollTop = 100000;
  await drawnAgain();
  const card = () => w.guide("live-graph");
  return { ...w, card, curve: () => card()?.querySelector("[data-curve='with']")?.getAttribute("d") };
}
const onTop = (el: Element) => {
  const r = rect(el);
  return document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2)?.closest("button");
};

test("live graph: a job begun with Calculate while the graph floats over the page shows Cancel clear of it (the graph goes while the job runs), and a click at Cancel's middle goes to Cancel; when the job has stopped, the graph floats over the page again", async () => {
  const w = await floated();
  // (the graph where you moved it: over Calculate's row, so the keyboard begins the job)
  const [calculate, make] = [w.guide("calculate")!, w.c.querySelector(".make-eq")!].map(rect);
  editingOf(w.eq).setPlace({ x: calculate.right - make.left + 4, y: calculate.top - make.top - 40, w: 420, h: 260 });
  await drawnAgain();
  const before = rect(w.card()!);
  w.guide("calculate")!.focus();
  await userEvent.keyboard("{Enter}");
  await drawnAgain();
  const cancel = w.guide("cancel")!;
  expect([meets(before, rect(cancel)), w.card(), onTop(cancel) === cancel]).toEqual([true, null, true]);
  await userEvent.click(cancel);
  expect(count("run_cancel")).toBe(1);
  await w.studio.ends("cancelled");
  await drawnAgain();
  expect(rect(w.card()!).toJSON()).toEqual(before.toJSON());
});

test("live graph: while a job runs, the graph that you moved over the panel never lies over Cancel when Cancel comes under it: with Your result shown and Choose again, the panel scrolled, and Settings opened", async () => {
  const w = await floated();
  const make = w.c.querySelector(".make-eq")!;
  const panel = w.root.closest<HTMLElement>(".panel")!;
  /** The graph moved over where this is now. */
  const over = (el: Element) => {
    const [r, page] = [rect(el), rect(make)];
    editingOf(w.eq).setPlace({ x: r.right - page.left - 300, y: r.top - page.top - 100, w: 420, h: 260 });
  };
  const clear = () => {
    const [card, cancel] = [w.card(), w.guide("cancel")!];
    return [card !== null && meets(rect(card), rect(cancel)), onTop(cancel) === cancel];
  };
  over(w.guide("calculate")!);
  w.guide("calculate")!.focus();
  await userEvent.keyboard("{Enter}");
  await drawnAgain();
  expect([w.card(), clear()]).toEqual([null, [false, true]]);
  // (Cancel out of sight: the graph is back at once, and goes again with it)
  await userEvent.click(w.tab("Your result"));
  await drawnAgain();
  expect(w.card()).not.toBeNull();
  await userEvent.click(w.tab("Choose"));
  await drawnAgain();
  expect([w.card(), clear()]).toEqual([null, [false, true]]);
  // (Settings opened moves Cancel down, and the panel's scroll brings it back under the graph)
  w.guide<HTMLElement>("eq-settings")!.querySelector("summary")!.click();
  await drawnAgain();
  expect(w.card()).not.toBeNull();
  panel.scrollTop = 100000;
  const scroller = [panel, ...panel.querySelectorAll<HTMLElement>("*")].find((e) => e.scrollHeight > e.clientHeight + 40 && /auto|scroll/.test(getComputedStyle(e).overflowY))!;
  scroller.scrollTop = 100000;
  await drawnAgain();
  over(w.guide("cancel")!);
  await drawnAgain();
  expect(w.card()).toBeNull();
  scroller.scrollTop = 0;
  await drawnAgain();
  expect(w.card()).not.toBeNull();
  scroller.scrollTop = 100000;
  await drawnAgain();
  expect([w.card(), clear()]).toEqual([null, [false, true]]);
});

test("live graph: in its own place, a job begun with Calculate while the graph floats over the page shows Cancel clear of it (the graph stays), a click at Cancel's middle would go to Cancel, and when the job is done the graph floats with the new result's curves", async () => {
  const w = await floated();
  const old = w.curve();
  await userEvent.click(w.guide("calculate")!);
  await drawnAgain();
  const cancel = w.guide("cancel")!;
  expect([meets(rect(w.card()!), rect(cancel)), onTop(cancel) === cancel]).toEqual([false, true]);
  await w.studio.ends();
  await drawnAgain();
  await expect.poll(() => w.curve() !== old && w.curve() === w.path("with")).toBe(true);
});
