// "The graph while you edit" on a real page: when it floats, where, that you can move it and give it a size, and what
// it never covers. Ported from tests\eq_screen\test_live_graph.py, test_live_graph_place.py, test_live_graph_cancel.py
// and test_focus_frame_page.py (names kept). The sizes that place.ts works out: tests\eq-filters\floating.test.ts.

import { waitFor } from "@testing-library/svelte";
import { afterEach, expect, test } from "vitest";
import { commands, userEvent } from "vitest/browser";
import type { AppState } from "../../../src/lib/api/types/AppState.gen";
import { drawnAgain, dragBy, laidOut, meets, onTop, putBack, rect, WINDOWS, type Laid } from "../../eq-filters/laid";
import { many } from "../../eq-filters/fixture";
import { ENOUGH_SEEN } from "../../../src/screens/eq/layout/eq.svelte";
import { argsOf } from "../../eq/fixture";
import { computed } from "../drawn";

afterEach(putBack);

const curve = (w: Laid) => w.card()!.querySelector("[data-curve='with']")?.getAttribute("d") ?? null;
const big = (w: Laid) => w.path("with");
const step = async (w: Laid, n = 1, times = 1) => {
  w.at("slider", n).focus({ preventScroll: true });
  for (let i = 0; i < times; i++) await userEvent.keyboard("{ArrowUp}");
  await drawnAgain();
};
/** At 1200 x 760, the filters at the bottom of what shows and the graph out of sight. */
async function floated(o: Parameters<typeof laidOut>[2] = {}, width = 1200, height = 760) {
  const w = await laidOut(width, height, o);
  await w.scrolled(100000);
  return w;
}
const place = (w: Laid) => {
  const [r, page] = [rect(w.card()!), rect(w.c.querySelector(".make-eq")!)];
  return [r.left - page.left, r.top - page.top, r.width, r.height].map(Math.round);
};

test("live graph: scrolled to the filters with the graph out of sight, the graph floats over the page at once, with no edit, and has the page's own curves", async () => {
  const w = await laidOut(1200, 760);
  expect(w.card()).toBeNull();
  await w.scrolled(100000);
  expect(w.card()).not.toBeNull();
  expect([curve(w) !== null, w.card()!.querySelectorAll("[data-curve]").length]).toEqual([true, w.eq.drawing.curves.length]);
  expect(w.card()!.querySelector(".numbers")!.textContent).toMatch(/^Error 0\.30 dB {2}· {2}Pre-amp -\d+\.\d dB$/);
});

test("live graph: it has the target, the measurement and With the EQ only, on the page graph's scale: no preview, no EQ to compare and no channel", async () => {
  const w = await floated();
  const { f, meas } = w.eq.curves!;
  w.eq.previews = [{ key: "1", name: "Other", vals: meas.map((v) => v + 2), body: { src: "db", name: "Other" } }];
  w.eq.pins = [{ name: "Mine", gain: f.map(() => 3), colour: "var(--g-c4)", shown: true }];
  await drawnAgain();
  const drawn = (el: Element) => [...el.querySelectorAll<HTMLElement>("[data-curve]")].map((p) => p.dataset.curve);
  const names = [...w.card()!.querySelectorAll("[data-guide^='live-name']")].length;
  const marks = [w.guide("graph")!, w.card()!].map((el) => [...el.querySelectorAll(".axis-y .num")].map((n) => n.textContent).filter(Boolean));
  expect(drawn(w.guide("graph")!)).toContain("pin:Mine");
  expect([drawn(w.card()!), names]).toEqual([["target", "meas", "with"], 3]);
  expect([Math.max(...marks[1].map(Number)) <= w.eq.drawing.range[1], Math.min(...marks[1].map(Number)) >= w.eq.drawing.range[0]]).toEqual([true, true]);
});

test("live graph: unticked, a scroll to the filters shows nothing; ticked there, it floats at once", async () => {
  const w = await laidOut(1200, 760);
  w.editing.setLive(false);
  await w.scrolled(100000);
  expect(w.card()).toBeNull();
  w.editing.setLive(true);
  await drawnAgain();
  expect(w.card()).not.toBeNull();
});

test("live graph: an edit while the graph is in sight shows nothing more; with the graph scrolled away, the graph floats over the page clear of the slider in use, with the page's own curves, and follows the next edit; scrolled back to the graph, it goes", async () => {
  const w = await laidOut(1200, 760);
  await step(w);
  expect(w.card()).toBeNull();
  await w.scrolled(100000);
  await step(w);
  expect(meets(rect(w.card()!), rect(w.at("slider", 1)))).toBe(false);
  const before = curve(w);
  await step(w, 1, 20);
  await waitFor(() => expect(curve(w)).not.toBe(before));
  await w.scrolled(0);
  expect(w.card()).toBeNull();
  expect(big(w)).not.toBeNull();
});

test("live graph: with the filters at the top of what's shown, it floats at the bottom, clear of them", async () => {
  // (the filters end the page here, so what is under them is made longer, as the result's rows will)
  const w = await laidOut(1200, 760);
  const more = document.createElement("div");
  more.style.height = "900px";
  w.guide("filters-fold")!.after(more);
  await w.scrolled(100000);
  await w.scrolled({ filters: -200 });
  const [card, stage, editor] = [w.card()!, w.stage, w.guide("filters-editor")!].map(rect);
  expect([card.top > stage.top + stage.height / 2, meets(card, editor)]).toEqual([true, false]);
});

test("live graph: unticked, an edit shows nothing and that's kept; ticked again it floats; its ✕ hides it and turns it off (the tick box unticked, kept)", async () => {
  const w = await floated();
  const box = () => w.guide<HTMLInputElement>("live-graph-on")!;
  await userEvent.click(box());
  await step(w);
  expect([w.card(), argsOf("app_set_ui").at(-1)]).toEqual([null, { key: "live_graph", value: false }]);
  await userEvent.click(box());
  await drawnAgain();
  expect(w.card()).not.toBeNull();
  await userEvent.click(w.guide("live-graph-hide")!);
  await drawnAgain();
  expect([w.card(), box().checked, argsOf("app_set_ui").at(-1)]).toEqual([null, false, { key: "live_graph", value: false }]);
});

test("live graph: its ✕ says “Graph hidden” with Undo; Undo turns it on again (the tick box ticked, kept) and shows it again", async () => {
  const w = await floated();
  w.guide("live-graph-hide")!.focus();
  await userEvent.click(w.guide("live-graph-hide")!);
  await waitFor(() => expect(document.querySelector(".bubble")?.textContent).toContain("Graph hidden"));
  // (the focus isn't lost with the ✕)
  expect((document.activeElement as HTMLElement).dataset.guide).toBe("live-graph-on");
  await userEvent.click(document.querySelector<HTMLElement>(".bubble .undo")!);
  await drawnAgain();
  expect([w.card() !== null, w.guide<HTMLInputElement>("live-graph-on")!.checked]).toEqual([true, true]);
  await waitFor(() => expect(argsOf("app_set_ui").at(-1)).toEqual({ key: "live_graph", value: true }));
});

test("live graph: dragged by its head it moves (the same size), and the place is kept", async () => {
  const w = await floated();
  const [x, y, width, height] = place(w);
  expect(argsOf("app_set_ui")).toEqual([]);
  await dragBy(w.card()!, -150, 60, { x: 200, y: 22 });
  await drawnAgain();
  expect(place(w)).toEqual([x - 150, y + 60, width, height]);
  await waitFor(() => expect(argsOf("app_set_ui")).toEqual([{ key: "live_graph_place", value: [x - 150, y + 60, width, height] }]));
});

test("live graph: dragged by its corner it gets that size (its top left stays), never narrower than its smallest width; the size is kept, and it stays there at each new placing", async () => {
  const w = await floated();
  const [x, y, width, height] = place(w);
  await dragBy(w.card()!, -90, 70, { x: width - 3, y: height - 3 });
  await drawnAgain();
  expect(place(w)).toEqual([x, y, width - 90, height + 70]);
  await dragBy(w.card()!, 2000, 0, { x: 3, y: 150 });
  await drawnAgain();
  const small = place(w);
  expect(small).toEqual([x + width - 90 - 320, y, 320, height + 70]);
  await waitFor(() => expect(argsOf("app_set_ui").at(-1)).toEqual({ key: "live_graph_place", value: small }));
  await w.scrolled(0);
  expect(w.card()).toBeNull();
  await w.scrolled(100000);
  expect(place(w)).toEqual(small);
});

test("live graph: a kept place outside a smaller view is used inside the view (the kept place stays); a double-click on its head gives the app's place and size again, and nothing is kept", async () => {
  const ui = { live_graph_place: [5000, 5000, 9000, 9000] } as unknown as AppState["ui"];
  const w = await floated({ app: { ui } });
  const [x, y, width] = place(w);
  expect([x, y, width]).toEqual([0, 0, 1200]);
  expect(rect(w.card()!).bottom).toBeLessThanOrEqual(rect(w.guide("listen")!).top + 1);
  expect([w.editing.place, argsOf("app_set_ui")]).toEqual([{ x: 5000, y: 5000, w: 9000, h: 9000 }, []]);
  await userEvent.dblClick(w.card()!, { position: { x: 500, y: 22 } });
  await drawnAgain();
  expect(place(w).slice(2)).toEqual([560, 250]);
  await waitFor(() => expect(argsOf("app_set_ui")).toEqual([{ key: "live_graph_place", value: null }]));
});

/** A Cancel over the page, as a job shows it (W6's), this far from the window's left and top. */
function cancelAt(w: Laid, left: number, top: number): HTMLElement {
  const b = document.createElement("button");
  b.textContent = "Cancel";
  b.style.cssText = `position: fixed; left: ${left}px; top: ${top}px; width: 90px; height: 32px`;
  w.c.querySelector(".make-eq")!.append(b);
  return b;
}

test("live graph: in the window's smallest width (841 px), with a Cancel that reaches into the graph's place, a job begun with Calculate while the graph floats over the page shows Cancel clear of it (the graph goes while the job runs), and a click at Cancel's middle goes to Cancel", async () => {
  // (the smallest window has no room for the graph at all: here the size it opens at)
  const w = await floated();
  const card = rect(w.card()!);
  const cancel = cancelAt(w, card.left + 100, card.top + 40);
  w.editing.cancel = cancel;
  await drawnAgain();
  expect([w.card(), onTop(cancel) === cancel]).toEqual([null, true]);
});

test("live graph: when the job has stopped, the graph floats over the page again", async () => {
  const w = await floated();
  const before = place(w);
  const cancel = cancelAt(w, rect(w.card()!).left + 100, rect(w.card()!).top + 40);
  w.editing.cancel = cancel;
  await drawnAgain();
  expect(w.card()).toBeNull();
  cancel.remove();
  w.editing.cancel = null;
  await drawnAgain();
  expect(place(w)).toEqual(before);
});

test("live graph: in a window 1200 px wide, where its place is clear of Cancel, the floating graph stays shown while a job runs, the same size and as far from the left, and a click at Cancel's middle would go to Cancel", async () => {
  const w = await floated();
  const before = place(w);
  const cancel = cancelAt(w, 1050, 300);
  w.editing.cancel = cancel;
  await drawnAgain();
  expect([place(w), onTop(cancel) === cancel]).toEqual([before, true]);
});

test("adjust: with the page's graph in sight and the filters not, no copy of the graph shows; Adjust…'s window over the graph brings the copy; the window away from the graph takes it away", async () => {
  const w = await laidOut(1200, 760, { open: false });
  expect(w.card()).toBeNull();
  const graph = rect(w.guide("graph")!);
  const window = { x: graph.left, y: graph.top, w: graph.width, h: graph.height };
  w.editing.adjust = window;
  await drawnAgain();
  expect(w.card()).not.toBeNull();
  w.editing.adjust = { ...window, x: 1000, w: 190 };
  await drawnAgain();
  expect(w.card()).toBeNull();
});

test("adjust: with the graph and the filters out of sight, the copy shows while Adjust…'s window is open, and goes when it closes", async () => {
  const w = await laidOut(1077, 529, { open: false });
  // (room under the last fold, as the parts of the other units take it)
  const under = document.createElement("div");
  under.style.cssText = "flex: none; height: 700px";
  (w.guide("filters-fold")!.parentElement as HTMLElement).append(under);
  await w.scrolled(100000);
  const seen = [w.eq.graphSeen < ENOUGH_SEEN, w.card() !== null];
  w.editing.adjust = { x: 700, y: 20, w: 360, h: 300 };
  await drawnAgain();
  seen.push(w.card() !== null);
  w.editing.adjust = null;
  await drawnAgain();
  expect([...seen, w.card() !== null]).toEqual([true, false, true, false]);
});

test("adjust: before an EQ is made, the copy of the graph that shows with Adjust…'s window has the target and the measurement only, and no numbers", async () => {
  const w = await laidOut(1200, 760, { filters: null });
  const graph = rect(w.guide("graph")!);
  w.editing.adjust = { x: graph.left, y: graph.top, w: graph.width, h: graph.height };
  await drawnAgain();
  const card = w.card()!;
  expect([...card.querySelectorAll<HTMLElement>("[data-curve]")].map((p) => p.dataset.curve)).toEqual(["target", "meas"]);
  expect(card.querySelector(".numbers")!.textContent).toBe("");
});

test("eq page: the graph that floats over the page while the filters are edited is above the focus frame of a control of the page (the frame is put directly above the page, not above all that is in the view)", async () => {
  const w = await floated();
  const card = rect(w.card()!);
  // (every point of it goes to it: nothing of the page, nor a control's ring, is over it)
  for (const [x, y] of [[20, 20], [card.width / 2, card.height / 2], [card.width - 6, card.height - 6], [6, card.height / 2]]) {
    expect(w.card()!.contains(document.elementFromPoint(card.left + x, card.top + y))).toBe(true);
  }
});

test("at each window size, the warning bar over the page or not, it floats whole over the page, clear of the control in use, or doesn't show where it would hide the filters", async () => {
  const shown: boolean[] = [];
  const over: string[] = [];
  let small = 0;
  let w: Laid | undefined;
  for (const { size, bar } of WINDOWS) {
    if (!w || bar !== !!w.c.querySelector(".bars")) {
      await putBack();
      w = await laidOut(1200, 760, { filters: many(20), bar });
    }
    await w.size(size[0], size[1]);
    await w.scrolled(100000);
    w.at("q", 1).focus();
    await drawnAgain();
    shown.push(w.card() !== null);
    if (!w.card()) continue;
    for (const filters of [null, 30]) {
      if (filters) await w.scrolled({ filters });
      const [stage, listen] = [w.stage, w.guide("listen")!].map(rect);
      const used = ["q:1", "gain:2", "slider:2", "gain:3", "slider:3"].map((name) => w!.guide(`filter-${name}`)!);
      for (const el of used.filter((el) => rect(el).top >= stage.top && rect(el).bottom <= stage.bottom)) {
        el.focus({ preventScroll: true });
        await drawnAgain();
        const card = w.card()!;
        const r = rect(card);
        const here = `${size.join(" x ")}${bar ? " with the bar" : ""}, ${el.dataset.guide}`;
        expect([r.left >= stage.left, r.right <= stage.right, r.top >= stage.top, r.bottom <= listen.top], here).toEqual(Array(4).fill(true));
        expect(card.scrollWidth, here).toBeLessThanOrEqual(card.clientWidth);
        if (meets(r, rect(el))) over.push(here);
        small += Number(r.width < 560);
      }
    }
  }
  expect(shown).toEqual([false, ...Array(6).fill(true)]);
  expect(over).toEqual([]);
  // (its smallest size, where no corner has room beside the control)
  expect(small).toBeGreaterThan(0);
});

test("a box of the filters under the floating graph gets the focus: the graph makes way at once, and is back where it was once the focus is out of the filters", async () => {
  const w = await floated({}, 1077, 529);
  const before = place(w);
  const box = w.at("gain", 3);
  expect(meets(rect(w.card()!), rect(box))).toBe(true);
  box.focus({ preventScroll: true });
  await drawnAgain();
  expect(meets(rect(w.card()!), rect(box))).toBe(false);
  w.guide("target-list")!.focus({ preventScroll: true });
  await drawnAgain();
  expect(place(w)).toEqual(before);
});

test("Undo changes, which the message about a device's EQ names, shows clear of the floating graph; the graph makes way for it only once the slider whose drag brought the button is let go", async () => {
  const w = await floated();
  const before = place(w);
  const button = () => w.guide("undo-changes");
  /** Where the graph is at each step of the drag that has the button. */
  const during: number[][] = [];
  const step = (e: PointerEvent) => {
    if (!e.buttons) return;
    w.editing.undoChanges ??= () => {};
    void drawnAgain().then(() => w.c.querySelector(".slider.held") && button() && during.push(place(w)));
  };
  document.addEventListener("pointermove", step);
  await dragBy(w.at("slider", 1), 0, -30);
  document.removeEventListener("pointermove", step);
  await drawnAgain();
  expect(during.length).toBeGreaterThan(0);
  expect(during.every((at) => `${at}` === `${before}`)).toBe(true);
  expect(place(w)).not.toEqual(before);
  expect([onTop(button()!) === button(), meets(rect(w.card()!), rect(w.at("slider", 1)))]).toEqual([true, false]);
  // (the button gone, back where it was)
  (document.activeElement as HTMLElement).blur();
  w.editing.undoChanges = null;
  await drawnAgain();
  expect(place(w)).toEqual(before);
});

test("a click or a drag on the floating graph leaves the focus on the control in use, and its colours are the theme's", async () => {
  const w = await floated();
  w.at("q", 1).focus({ preventScroll: true });
  await userEvent.click(w.card()!, { position: { x: 300, y: 22 } });
  await dragBy(w.card()!, -20, 10, { x: 300, y: 22 });
  expect((document.activeElement as HTMLElement).dataset.guide).toBe("filter-q:1");
  const ground = () => getComputedStyle(w.card()!).backgroundColor;
  const light = ground();
  await commands.colorScheme("dark");
  await drawnAgain();
  expect([ground(), ground() !== light]).toEqual([computed("var(--bg)"), true]);
});

test("a click on a curve's name on the floating graph hides that curve on both graphs, and moves nothing; its edges and corners show the arrow that sizes it", async () => {
  const w = await floated();
  const before = place(w);
  const both = () => [w.c, w.card()!].map((el) => el.querySelectorAll("[data-curve='meas']").length);
  expect(both()).toEqual([2, 1]);
  const name = [...w.card()!.querySelectorAll<HTMLElement>("[data-guide^='live-name']")].find((b) => b.textContent!.includes("Measurement"))!;
  await userEvent.click(name);
  await drawnAgain();
  expect([both(), place(w), w.editing.place]).toEqual([[0, 0], before, null]);
  const [, , width, height] = before;
  const cursors = [];
  for (const position of [{ x: 2, y: 120 }, { x: width / 2, y: height - 5 }, { x: width - 5, y: height - 5 }, { x: 200, y: 22 }]) {
    await userEvent.hover(w.card()!, { position });
    cursors.push(w.card()!.style.cursor);
  }
  expect(cursors).toEqual(["ew-resize", "ns-resize", "nwse-resize", ""]);
});

test("a filter added while the graph floats places it again, clear of the control in use", async () => {
  const w = await floated({ filters: [] });
  await userEvent.click(w.guide("filter-add")!);
  await w.scrolled(100000);
  w.at("gain", 1).focus({ preventScroll: true });
  await drawnAgain();
  expect(w.card()).not.toBeNull();
  expect(meets(rect(w.card()!), rect(w.at("gain", 1)))).toBe(false);
});
