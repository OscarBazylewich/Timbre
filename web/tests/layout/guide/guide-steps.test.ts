// The Guide's steps as Edge draws them: its card, the list of steps, the keys, the wheel and the focus, the markers and
// the checker. On Make an EQ's page and the tracer's window. Ported from tests\eq_screen\test_guide.py and
// tests\eq_screen\test_focus_frame_page.py (names kept).

import { render } from "@testing-library/svelte";
import { emit } from "@tauri-apps/api/event";
import { afterEach, expect, onTestFinished, test, vi } from "vitest";
import { commands, page, userEvent } from "vitest/browser";
import { on } from "../../../src/lib/api/events";
import { called } from "../../../src/lib/api/mock";
import MakeEqGuide from "../../../src/lib/guide/MakeEq.svelte";
import { DATA } from "../../../src/lib/help";
import { bubbleLayer, closeBubble } from "../../../src/lib/ui";
import type { MakeEq } from "../../../src/screens/eq/layout/eq.svelte";
import { eqGraph, named, openGuide, problems, type Action, type Guide, type Step } from "../../../src/lib/guide";
import { held } from "../../eq/fixture";
import { conventionProblems } from "../../kit/conventions";
import { atOnce, drawnAgain, eqPage, inside, putBack, rect, shared, tracerPage, until } from "../../guide/laid";
import { eqSteps } from "../../guide/steps";
import { computed } from "../drawn";

afterEach(putBack);

const CHAPTERS = ["The parts of AutoEQ Studio", "1 · Select", "3 · Calculate and check", "More"];
const step = (title: string, target: string, more: Partial<Step> = {}): Step => ({
  chapter: "1 · Select",
  title,
  text: title,
  target: () => named(target),
  ...more,
});
const middle = (el: Element) => {
  const r = rect(el);
  return { x: r.left + r.width / 2, y: r.top + r.height / 2 };
};

test("guide: → steps through every step to Done; the Settings fold is as it was", async () => {
  const w = await eqPage();
  const before = w.now();
  const g = await w.start();
  const seen: (string | null | undefined)[] = [];
  for (let i = 0; i < 9 && g.guide.open; i++) {
    seen.push(g.title());
    await userEvent.keyboard("{ArrowRight}");
    await g.guide.settled;
  }
  const titles = eqSteps(w.eq).map((s) => s.title);
  // (the step with nothing to show was skipped)
  expect(seen).toEqual(titles.filter((t) => t !== "Not here"));
  expect([g.guide.open, document.querySelector(".guide")]).toEqual([false, null]);
  await drawnAgain(1);
  expect(w.now()).toEqual(before);
});

test("the keys: Enter and Space go on, ← goes back, R plays, P pauses, Esc closes; the page hears none of them", async () => {
  const w = await eqPage();
  const g = await w.start({ still: true });
  const heard: string[] = [];
  const hear = (e: KeyboardEvent) => void heard.push(e.key);
  window.addEventListener("keydown", hear);
  const go = async (key: string) => {
    await userEvent.keyboard(key);
    await g.guide.settled;
    return g.guide.i;
  };
  expect([await go("{Enter}"), await go("{ArrowLeft}"), await go(" "), await go("{ArrowLeft}")]).toEqual([1, 0, 1, 0]);
  // (nothing before the first)
  expect(await go("{ArrowLeft}")).toBe(0);
  await go("r");
  expect(g.guide.playing).toBe(true);
  await go("p");
  expect([g.guide.paused, g.own("pause").getAttribute("aria-label")]).toEqual([true, "Continue"]);
  await go("p");
  expect(g.guide.paused).toBe(false);
  await go("{Control>}z{/Control}");
  await go("x");
  expect(heard.filter((k) => k !== "Control")).toEqual([]);
  // (Help's own key is the page's still)
  await go("{F1}");
  expect(heard.filter((k) => k !== "Control")).toEqual(["F1"]);
  await go("{Escape}");
  expect(g.guide.open).toBe(false);
  window.removeEventListener("keydown", hear);
});

const QUICK: Record<string, { go: (g: Guide) => unknown; shown: number[] }> = {
  "→ three times, then the Guide's end": { go: () => userEvent.keyboard("{ArrowRight}{ArrowRight}{ArrowRight}"), shown: [0, 1, 3] },
  "→ twice, then Esc": { go: () => userEvent.keyboard("{ArrowRight}{ArrowRight}{Escape}"), shown: [0, 1] },
  "→ twice, then the window hides": {
    go: async () => (await userEvent.keyboard("{ArrowRight}{ArrowRight}"), emit("window-hiding", null)),
    shown: [0, 1],
  },
  "→ twice, then the page goes": {
    go: async () => (await userEvent.keyboard("{ArrowRight}{ArrowRight}"), window.dispatchEvent(new Event("pagehide"))),
    shown: [0, 1],
  },
  "three steps chosen at once": { go: (g) => (void g.go(1), void g.go(2), void g.go(3)), shown: [0, 3] },
  "a step chosen and the Guide closed at once": { go: (g) => (void g.go(1), void g.end()), shown: [0] },
};

test("steps chosen quickly, or the Guide's end while one is made ready: only a step still asked for changes the page, and each change goes back", async () => {
  const w = await eqPage();
  const before = w.now();
  let log: string[] = [];
  let rust = held<void>();
  const steps = [0, 1, 2, 3].map((k) =>
    step(`S${k}`, "graph", {
      before: async (staging) => {
        log.push(`before ${k}`);
        staging.undo(() => void log.push(`undo ${k}`));
        staging.stage<number | null>(() => w.eq.marker, (v) => (w.eq.marker = v), 1000 + k);
        if (k) await rust.answer;
        staging.stage<typeof w.eq.pane>(() => w.eq.pane, (v) => (w.eq.pane = v), "result");
      },
    }),
  );
  for (const [how, { go, shown }] of Object.entries(QUICK)) {
    log = [];
    rust = held<void>();
    const { guide } = await w.start({}, steps);
    await go(guide);
    rust.give();
    await guide.settled;
    await guide.end();
    await drawnAgain(1);
    expect(log, how).toEqual(shown.flatMap((k) => [`before ${k}`, `undo ${k}`]));
    expect(w.now(), how).toEqual(before);
  }
  // (closed in the moment it opens: its first step changes nothing)
  log = [];
  const guide = openGuide(steps, { host: ".make-eq" });
  void guide.end(true);
  await guide.settled;
  await drawnAgain(1);
  expect([log, w.now()]).toEqual([[], before]);
});

test("R, Play demo or Play all steps while the next step is made ready: the demo of the step before doesn't play on it, its own does", async () => {
  const w = await eqPage();
  const WAYS: Record<string, (g: Awaited<ReturnType<typeof w.start>>) => unknown> = {
    R: () => userEvent.keyboard("r"),
    "Play demo": (g) => g.own("play").click(),
    "Play all steps": (g) => g.guide.setAll(true),
  };
  for (const demo of [true, false]) {
    for (const [how, press] of Object.entries(WAYS)) {
      if (!demo && how === "Play demo") continue;
      const played: string[] = [];
      const plays = (name: string): Action[] => [{ say: name, run: (d) => (played.push(name), d.wait(1e6)) }];
      const rust = held<void>();
      const ready = vi.fn(() => rust.answer);
      const g = await w.start({ still: true }, [
        step("One", "graph", demo ? { demo: plays("One") } : {}),
        step("Two", "graph", { before: ready, demo: plays("Two") }),
        step("Three", "graph"),
      ]);
      atOnce(g.guide);
      await userEvent.keyboard("{ArrowRight}");
      await press(g);
      await drawnAgain();
      expect([played, g.guide.playing], how).toEqual([[], false]);
      rust.give();
      await until(() => g.guide.playing);
      expect([g.title(), played, ready.mock.calls.length], how).toEqual(["Two", ["Two"], 1]);
      g.guide.setAll(false);
      await g.guide.end();
    }
  }
});

test("Play all steps: R while a demo that is over still puts back what it changed plays it again, and the next step waits for that one's end", async () => {
  const w = await eqPage();
  const back: (() => void)[] = [];
  let played = 0;
  const g = await w.start({ still: true }, [
    step("One", "graph", {
      demo: [
        {
          run: async (demo) => {
            demo.undo(() => new Promise<void>((r) => (played === 1 ? back.push(r) : r())));
            await demo.wait(played++ ? 1e7 : 1);
          },
        },
      ],
    }),
    step("Two", "graph"),
  ]);
  atOnce(g.guide);
  g.guide.setAll(true);
  await until(() => back.length === 1, "the demo's undo");
  await userEvent.keyboard("r");
  back[0]();
  await until(() => played === 2 && g.guide.playing);
  // (the next step would come 0.9 s after a demo: 1.8 ms at this speed)
  await drawnAgain(8);
  expect([g.title(), g.guide.playing]).toEqual(["One", true]);
  g.guide.stopDemo();
  await until(() => g.title() === "Two");
});

const fails = (): never => {
  throw new Error("A fault of the step");
};
/** What a step gives by a function of its own that fails. */
const FAULTS: Record<string, Partial<Step>> = {
  "its words": { text: fails },
  "its control": { target: fails },
  "its stand-in": { target: () => null, alt: fails },
  "its stand-in's words": { target: () => null, alt: () => named("graph"), altText: fails },
  "its demo": { demo: fails },
  "a line of its demo": { demo: [{ say: fails, wait: 1e6 }] },
  "what the card keeps off": { avoid: fails },
};
/** Make an EQ's Guide button with these steps. */
async function fromButton(steps: (eq: MakeEq) => Step[]) {
  const w = await eqPage();
  bubbleLayer();
  const errors = vi.spyOn(console, "error").mockImplementation(() => {});
  onTestFinished(() => errors.mockRestore());
  const told: string[] = [];
  onTestFinished(on("page-fault", (f) => void told.push(f.what)));
  const shown: Guide[] = [];
  render(MakeEqGuide, {
    eq: w.eq,
    from: async () => (eq) => {
      const guide = openGuide(steps(eq), { host: ".make-eq" });
      shown.push(guide);
      return guide;
    },
  });
  await drawnAgain(1);
  return { ...w, told, shown, bubble: () => document.querySelector(".bubble .words")?.textContent?.trim() ?? "" };
}

test("a Guide whose first step fails (its words, its control, its demo) ends, puts all back, logs why and says so in the main window's message", async () => {
  let bad: Partial<Step> | null = {};
  const w = await fromButton((eq) => {
    if (!bad) throw new Error("A fault of the step");
    const before: Step["before"] = (staging) => staging.stage<typeof eq.pane>(() => eq.pane, (v) => (eq.pane = v), "result");
    return [step("One", "graph", { before, ...bad }), step("Two", "graph")];
  });
  const before = w.now();
  const said = `Couldn't open the Guide. Check ${w.shell.log} for details.`;
  expect(w.shell.log).toMatch(/app\.log$/);
  for (const [how, more] of [...Object.entries(FAULTS), ["the steps themselves", null] as const]) {
    bad = more;
    const n = w.shown.length;
    w.shell.startGuide();
    await until(() => w.bubble() === said, `the message for ${how}`);
    expect([w.shown.length - n, document.querySelector(".guide"), w.eq.guide!.shows!()], how).toEqual([more ? 1 : 0, null, false]);
    closeBubble("say");
    await drawnAgain(1);
    // (a message asks how long the PC has been idle)
    const now = w.now();
    expect({ ...now, asked: now.asked.filter((name) => name !== "app_idle_ms") }, how).toEqual(before);
  }
  expect([...new Set(w.told)]).toEqual(["The Guide couldn't show a step", "The Guide couldn't start"]);
});

test("a later step that fails shows its own card with what it has, and the mouse goes on, back and out from it", async () => {
  const w = await eqPage();
  const errors = vi.spyOn(console, "error").mockImplementation(() => {});
  onTestFinished(() => errors.mockRestore());
  const before = w.now();
  for (const [n, [how, more]] of Object.entries(FAULTS).entries()) {
    const g = await w.start({}, [step("One", "graph"), step("Two", "graph", { text: "The words", ...more }), step("Three", "graph")]);
    // (the mouse for the first: a real click takes a second on a busy PC)
    const click = async (name: string) => (n ? g.own(name).click() : userEvent.click(g.own(name)));
    const next = async (name: string) => {
      await click(name);
      await g.guide.settled;
      return g.title();
    };
    expect(await next("next"), how).toBe("Two");
    expect(g.q(".words")!.textContent, how).toBe(/words/.test(how) ? "" : "The words");
    expect(inside(rect(g.card()), 7.5), how).toBe(true);
    // (it keeps its light when it has a control)
    expect(g.guide.holes.length, how).toBe(how === "its control" || how === "its stand-in" ? 0 : 1);
    expect(g.guide.errors.filter((e) => e === "Two: Error: A fault of the step"), how).toHaveLength(1);
    expect([await next("next"), await next("back"), await next("back")], how).toEqual(["Three", "Two", "One"]);
    await next("next");
    await click("close");
    expect(g.guide.open, how).toBe(false);
    await drawnAgain(1);
    expect(w.now(), how).toEqual(before);
  }
});

test("a step whose part to keep free fails later on keeps its card, and says so once in the log", async () => {
  const w = await eqPage();
  const errors = vi.spyOn(console, "error").mockImplementation(() => {});
  onTestFinished(() => errors.mockRestore());
  let failing = false;
  const avoid = () => (failing ? fails() : named("graph"));
  const g = await w.start({}, [step("One", "graph", { avoid })]);
  failing = true;
  for (const width of [1100, 1000]) {
    await page.viewport(width, 700);
    await drawnAgain(2);
  }
  expect([g.guide.open, g.title(), g.guide.errors]).toEqual([true, "One", ["One: Error: A fault of the step"]]);
});

test("a Guide with no steps at all ends at once and leaves nothing over the page", async () => {
  const w = await fromButton(() => []);
  const before = w.now();
  w.shell.startGuide();
  await until(() => w.shown.length);
  await drawnAgain(1);
  expect([w.shown[0].open, document.querySelector(".guide")]).toEqual([false, null]);
  expect(w.now()).toEqual(before);
});

test("the main window hides on a step that shows Your result: the Guide ends first, so the page keeps the tab that was in front", async () => {
  const w = await fromButton((eq) => [
    step("Your result", "listen", {
      before: (staging) => staging.stage<typeof eq.pane>(() => eq.pane, (v) => (eq.pane = v), "result"),
    }),
  ]);
  const before = w.now();
  w.shell.startGuide();
  await until(() => w.shown[0]?.face);
  expect(w.eq.pane).toBe("result");
  await emit("window-hiding", null);
  await drawnAgain(1);
  const kept = called().findLast((c) => c.name === "session_save")!.args as { eq: { pane: string } };
  expect([kept.eq.pane, w.shown[0].open]).toEqual(["choose", false]);
  expect(w.now()).toEqual(before);
});

test("Stop demo before the demo has started: it doesn't start by itself any more", async () => {
  const w = await eqPage();
  const g = await w.start({ still: true }, [step("One", "graph", { demo: [{ wait: 1e6 }] })]);
  atOnce(g.guide);
  await g.guide.go(0);
  g.guide.stopDemo();
  await drawnAgain(6);
  expect(g.guide.playing).toBe(false);
  await g.guide.go(0);
  await until(() => g.guide.playing);
});

test("guide: ✕ at the card's top right closes the Guide (Close the Guide is its name for a screen reader), no Close the Guide button at the foot; the Demo words gray under the bar; Play all steps and the speed only in the list of steps, and a step clicked there clears Play all steps", async () => {
  const w = await eqPage();
  const g = await w.start({ still: true });
  const [card, close] = [rect(g.card()), rect(g.own("close"))];
  expect(g.own("close").getAttribute("aria-label")).toBe("Close the Guide");
  expect(card.right - close.right).toBeLessThanOrEqual(18);
  expect(close.top - card.top).toBeLessThanOrEqual(18);
  expect(g.card().innerText).not.toContain("Close the Guide");
  const note = g.q(".note")!;
  expect(note.innerText).toBe("Demo · your work does not change");
  expect(rect(note).top).toBeGreaterThan(rect(g.own("next")).bottom);
  expect(getComputedStyle(note).color).toBe(computed("var(--ink2)", "color"));
  expect([g.own("play-all"), g.own("speed")]).toEqual([null, null]);
  await userEvent.click(g.own("steps"));
  expect(g.own("speed")).not.toBeNull();
  g.guide.setAll(true);
  g.guide.openList();
  g.all("[role='option']")[1].click();
  await g.guide.settled;
  expect([g.guide.i, g.guide.all, g.guide.listOpen]).toEqual([1, false, false]);
  await userEvent.click(g.own("close"));
  expect(g.guide.open).toBe(false);
});

test("guide: the card's Play demo shows on a step with a demo and not on one without (the tracer's “How to trace a graph”, “Default values” …); Play all steps and the speed are not on the card", async () => {
  const w = await tracerPage();
  const g = await w.start({ still: true });
  const seen = [];
  for (let i = 0; i < 3; i++) {
    await g.guide.go(i);
    seen.push([g.title(), g.own("play") !== null, g.own("play-all"), g.own("speed")]);
  }
  expect(seen).toEqual([
    ["How to trace a graph", false, null, null],
    ["The image", true, null, null],
    ["Check the axes", true, null, null],
  ]);
});

test("guide: the card's Pause / Resume; the wheel scrolls the page and pauses the demo, Resume scrolls back; the step list (3 of 28 ▾) goes straight to a step", async () => {
  const w = await eqPage(680, 420);
  const pane = () => named("target-list")!.closest<HTMLElement>(".scroll, .pane, .choose") ?? null;
  const g = await w.start({ still: true }, [
    step("One", "target-list", { demo: [{ at: () => named("target-list"), hold: 60_000, say: "Look" }] }),
    step("Two", "graph"),
  ]);
  g.own("play").click();
  await until(() => g.guide.ringed);
  await userEvent.click(g.own("pause"));
  const at = { ...g.guide.pointer! };
  await drawnAgain();
  expect([g.guide.paused, g.own("pause").getAttribute("aria-label"), g.guide.pointer]).toEqual([true, "Continue", at]);
  await userEvent.click(g.own("pause"));
  expect(g.guide.paused).toBe(false);
  // (the part of the page under the wheel)
  const box = w.guide("target-list")!;
  let part = pane() ?? box.parentElement!;
  while (part.scrollHeight <= part.clientHeight + 1 || !/auto|scroll/.test(getComputedStyle(part).overflowY)) part = part.parentElement!;
  const was = part.scrollTop;
  const { x, y } = middle(box);
  g.guide.root!.dispatchEvent(new WheelEvent("wheel", { deltaY: 80, clientX: x, clientY: y, bubbles: true, cancelable: true }));
  await drawnAgain();
  expect([part.scrollTop - was, g.guide.paused]).toEqual([80, true]);
  await userEvent.click(g.own("pause"));
  expect([part.scrollTop, g.guide.paused]).toEqual([was, false]);
  await userEvent.click(g.own("steps"));
  await userEvent.click(g.all("[role='option']")[1]);
  await g.guide.settled;
  expect([g.title(), g.guide.listOpen, g.guide.playing]).toEqual(["Two", false, false]);
});

test("guide: the step list's chapter headings are as Windows 11's (and Find…'s) group headings: their words as written (“1 · Choose”, not capitals), semibold, the list's own size and text colour", async () => {
  const w = await eqPage();
  const g = await w.start({ still: true });
  g.guide.openList();
  const row = g.q("[role='option'] .grow")!;
  const heads = g.all(".head");
  expect(heads.map((h) => h.innerText)).toEqual(CHAPTERS);
  for (const h of heads) {
    const s = getComputedStyle(h);
    expect([s.fontWeight, s.fontSize, s.color, s.textTransform]).toEqual([
      "600",
      getComputedStyle(row).fontSize,
      computed("var(--ink)", "color"),
      "none",
    ]);
  }
  // (a heading isn't a step to choose)
  heads[1].click();
  expect([g.guide.i, g.guide.listOpen]).toEqual([0, true]);
});

test("guide: the step list's button shows Windows 11's chevron after its words, the drop-downs' own, clear of its words and its edge (not a typed ▾); light and dark", async () => {
  const w = await eqPage();
  const g = await w.start({ still: true });
  for (const look of ["light", "dark"] as const) {
    await commands.colorScheme(look);
    await drawnAgain();
    const button = g.own("steps");
    const [words, chevron, edge] = [button.querySelector("span")!, button.querySelector("svg")!, rect(button)];
    expect(button.innerText).toBe("The parts of AutoEQ Studio · 1 of 6");
    expect(rect(chevron).left - rect(words).right).toBeGreaterThanOrEqual(5);
    expect(edge.right - rect(chevron).right).toBeGreaterThanOrEqual(5);
    expect(getComputedStyle(button).color).toBe(computed("var(--ink2)", "color"));
  }
});

test("guide: the list of steps stays inside the window (above its button when the card is low), Play all steps and the speed in sight at its foot; ticking Play all steps closes the list", async () => {
  const w = await eqPage();
  // (as many as Make an EQ's, their titles the app's)
  const many = DATA.guide.eq.map((s, i) => step(s.title, i ? "graph" : "target-list", { chapter: s.chapter }));
  const g = await w.start({ still: true }, many);
  const seen: string[] = [];
  for (const [width, height] of [[1200, 760], [1077, 529], [680, 420]]) {
    await page.viewport(width, height);
    await drawnAgain();
    for (const y of [8, height]) {
      g.guide.closeList();
      g.guide.card = { x: 200, y: Math.min(y, height - g.card().offsetHeight - 8) };
      await drawnAgain(1);
      await g.guide.go(20);
      g.guide.openList();
      await drawnAgain();
      const [list, rows] = [g.q(".guide-steps")!, g.q(".rows")!];
      const now = g.q("[role='option'].now")!;
      const where = `${width} × ${height}, the card at ${g.guide.card.y}`;
      expect(inside(rect(list), 7.5), where).toBe(true);
      expect(inside(rect(g.own("play-all")), 8) && inside(rect(g.own("speed")), 8), where).toBe(true);
      expect(rows.scrollHeight, where).toBeGreaterThan(rows.clientHeight);
      // (the step now is in the middle, in bold)
      expect(Math.abs(middle(now).y - middle(rows).y), where).toBeLessThan(40);
      expect(getComputedStyle(now).fontWeight).toBe("600");
      seen.push(where);
    }
  }
  expect(seen).toHaveLength(6);
  g.own("play-all").click();
  expect([g.guide.listOpen, g.guide.all]).toEqual([false, true]);
});

test("guide: Play all steps has no tooltip", async () => {
  const w = await eqPage();
  const g = await w.start({ still: true });
  g.guide.openList();
  await userEvent.hover(g.own("play-all").closest("label") ?? g.own("play-all"));
  await new Promise((r) => setTimeout(r, 900));
  expect([...document.querySelectorAll<HTMLElement>(".tip")].filter((t) => t.checkVisibility()).map((t) => t.innerText)).toEqual([]);
  expect(g.own("play-all").title).toBe("");
});

test("the list of steps by the keys: ↑ ↓ Home End move, Enter opens the step, Esc closes the list alone; a step not available is gray and opens the nearest", async () => {
  const w = await eqPage();
  const g = await w.start({ still: true });
  const active = () => g.q(".mi.active")?.innerText.replace(/\s+/g, " ").trim();
  g.guide.openList();
  expect(document.activeElement).toBe(g.q("[role='listbox']"));
  await userEvent.keyboard("{ArrowDown}{ArrowDown}");
  expect(active()).toBe("3 Not here");
  expect(getComputedStyle(g.q(".mi.active")!).color).toBe(computed("var(--muted)", "color"));
  await userEvent.keyboard("{End}{ArrowUp}{Home}{ArrowUp}");
  expect(active()).toBe("1 How to make an EQ · demo");
  await userEvent.keyboard("{Escape}");
  expect([g.guide.open, g.guide.listOpen, document.activeElement]).toEqual([true, false, g.guide.root]);
  g.guide.openList();
  await userEvent.keyboard("{ArrowDown}{ArrowDown}{Enter}");
  await g.guide.settled;
  expect([g.title(), g.guide.listOpen]).toEqual(["Your result", false]);
  // (going back over it finds the one before)
  await userEvent.keyboard("{ArrowLeft}");
  await g.guide.settled;
  expect(g.title()).toBe("Select a target");
});

test("a press or a right-click on the page under the Guide reaches nothing of it, on what is lit and on what is dimmed; with the list of steps open, the press closes the list alone", async () => {
  const w = await eqPage();
  const g = await w.start({ at: 1, still: true });
  const heard: string[] = [];
  for (const kind of ["pointerdown", "mousedown", "click", "contextmenu", "focusin"]) {
    w.host.addEventListener(kind, (e) => void heard.push(`${kind} on ${(e.target as HTMLElement).closest<HTMLElement>("[data-guide]")?.dataset.guide}`), { capture: true });
  }
  const press = (name: string, button: "left" | "right" = "left") => userEvent.click(g.guide.root!, { position: middle(w.guide(name)!), button });
  const lit = (name: string) => g.guide.holes.some((h) => shared(h, rect(w.guide(name)!)) > 0);
  expect([lit("target-list"), lit("graph-view")]).toEqual([true, false]);
  for (const name of ["target-list", "graph-view"]) {
    await press(name);
    await press(name, "right");
    expect([g.guide.open, g.guide.i, document.activeElement], name).toEqual([true, 1, g.guide.root]);
    g.guide.openList();
    await press(name);
    expect([g.guide.listOpen, g.guide.open, g.guide.i], name).toEqual([false, true, 1]);
  }
  expect([heard, document.querySelector("[role='listbox']")]).toEqual([[], null]);
  // (the same press with no Guide over the page does reach it)
  await g.guide.end();
  heard.length = 0;
  await userEvent.click(w.guide("graph-view")!);
  expect(heard).toContain("click on graph-view");
});

test("the card's bottom row: Back is off on the first step only; Next is in the accent and reads Done on the last step, where it ends the Guide; Start again shows on the last step only and goes to the first", async () => {
  const w = await eqPage();
  const g = await w.start({ still: true }, [step("One", "graph"), step("Two", "graph", { buttons: [{ text: "Open Help", act: () => {} }] }), step("Three", "graph")]);
  const row = () => ({
    title: g.title(),
    again: g.own("again")?.innerText ?? null,
    back: [g.own("back").innerText, g.own("back").disabled],
    next: [g.own("next").innerText, g.own("next").matches(".accent")],
  });
  const press = async (name: string) => {
    await userEvent.click(g.own(name));
    await g.guide.settled;
    return row();
  };
  const [one, two, three] = [
    { title: "One", again: null, back: ["Back", true], next: ["Next", true] },
    { title: "Two", again: null, back: ["Back", false], next: ["Next", true] },
    { title: "Three", again: "Start again", back: ["Back", false], next: ["Done", true] },
  ];
  expect([row(), await press("next"), await press("back"), await press("next"), await press("next")]).toEqual([one, two, one, two, three]);
  expect(await press("again")).toEqual(one);
  await press("next");
  await press("next");
  await userEvent.click(g.own("next"));
  expect(g.guide.open).toBe(false);
});

test("the speed of the demos: the slider by the keyboard, its words beside it, kept for the next Guide", async () => {
  const w = await eqPage();
  const g = await w.start({ still: true });
  g.guide.openList();
  const slider = g.own("speed") as unknown as HTMLInputElement;
  expect([slider.getAttribute("aria-label"), slider.getAttribute("aria-valuetext")]).toEqual(["Demo speed", "1×"]);
  slider.focus();
  const seen = [];
  for (const key of ["{End}", "{ArrowLeft}", "{Home}", "{ArrowRight}"]) {
    await userEvent.keyboard(key);
    seen.push([g.q(".speed .value")!.innerText, slider.getAttribute("aria-valuetext")]);
  }
  expect(seen).toEqual([["4×", "4×"], ["2×", "2×"], ["¼×", "¼×"], ["½×", "½×"]]);
  expect(g.guide.i).toBe(0);
  await g.guide.end();
  const next = await w.start({ still: true });
  expect(next.guide.speed).toBe(1);
});

test("Play all steps goes through the steps and their demos to the last one", async () => {
  const w = await eqPage();
  const look = (name: string): Action[] => [{ at: () => named(name), say: name }];
  const g = await w.start({ still: true }, [
    step("One", "target-list", { demo: look("target-list") }),
    step("Two", "graph"),
    step("Three", "graph", { demo: look("graph") }),
  ]);
  atOnce(g.guide);
  const seen: string[] = [];
  const note = () => {
    const now = `${g.title()}${g.guide.playing ? " plays" : ""}`;
    if (seen.at(-1) !== now) seen.push(now);
  };
  // (a step with no demo lasts 5 ms here: a busy PC draws no frame of it)
  const changes = new MutationObserver(note);
  changes.observe(document.body, { subtree: true, childList: true, characterData: true });
  onTestFinished(() => changes.disconnect());
  g.guide.setAll(true);
  await until(() => {
    note();
    return g.guide.last && seen.includes("Three plays") && !g.guide.playing;
  });
  expect(seen.filter((s) => s.endsWith("plays"))).toEqual(["One plays", "Three plays"]);
  expect(seen).toContain("Two");
  await drawnAgain(10);
  expect([g.title(), g.guide.open]).toEqual(["Three", true]);
});

test("Play all steps: the next step 0.9 s after a demo or Stop demo, after 1.2 s and 0.2 s a word (2.6 s at least) with none, after 2.6 s and 1.2 s a marker, all by the speed; none after the last", async () => {
  const w = await eqPage();
  const words = (n: number) => Array(n).fill("word").join(" ");
  const look = { say: "Look", at: () => named("graph") };
  let demo: Action[] = [{ wait: 1 }];
  const steps = [
    step("Short", "graph", { text: words(5) }),
    step("Long", "graph", { text: words(20) }),
    step("Demo", "graph", { demo: () => demo }),
    step("Last", "graph"),
  ];
  const timer = vi.spyOn(window, "setTimeout");
  /** (the Guide's own waits for a step: its card is placed 120 ms after a move) */
  const waits = () => timer.mock.calls.map(([, ms]) => ms).filter((ms) => ms && ms >= 300);
  try {
    let g = await w.start({ still: true }, steps);
    g.guide.setAll(true);
    expect(waits().at(-1)).toBe(2600);
    await g.guide.go(1);
    expect(waits().at(-1)).toBe(5200);
    g.guide.setSpeed(3);
    await g.guide.go(1);
    expect(waits().at(-1)).toBe(2600);
    // (500 times as fast: a demo's end, and what comes after it)
    atOnce(g.guide);
    timer.mockClear();
    await g.guide.go(2);
    await until(() => g.title() === "Last");
    expect(timer.mock.calls.map(([, ms]) => ms)).toContain(900 / 500);
    demo = [look, look];
    g.guide.setSpeed(2);
    await g.guide.go(2);
    g.guide.play();
    await drawnAgain(1);
    timer.mockClear();
    g.own("stop").click();
    expect(waits()).toEqual([900]);
    await until(() => g.title() === "Last");
    expect(g.guide.open).toBe(true);
    timer.mockClear();
    g.guide.setAll(true);
    expect(waits()).toEqual([]);
    await g.guide.end();
    g = await w.start({ at: 2, still: true, animations: false }, steps);
    timer.mockClear();
    g.guide.setAll(true);
    expect([g.marks().length, waits()]).toEqual([2, [5000]]);
  } finally {
    timer.mockRestore();
  }
});

test("review: Tab stays in the Guide (the controls under it can't be reached)", async () => {
  const w = await eqPage();
  const g = await w.start({ at: 1, still: true });
  const seen: string[] = [];
  const at = () => (document.activeElement === g.guide.root ? "the Guide" : (document.activeElement as HTMLElement).dataset.guide!);
  const round = ["guide-steps", "guide-close", "guide-play", "guide-back", "guide-next", "the Guide"];
  for (let i = 0; i < 7; i++) {
    await userEvent.keyboard("{Tab}");
    seen.push(at());
  }
  expect(seen).toEqual([...round, "guide-steps"]);
  await userEvent.keyboard("{Shift>}{Tab}{Tab}{/Shift}");
  expect(at()).toBe("guide-next");
  // (and nothing puts it under the Guide)
  w.guide("target-list")!.focus();
  expect(at()).toBe("the Guide");
  // (each control works by the keyboard where Tab is)
  await userEvent.keyboard("{Tab}{Enter}");
  expect(g.guide.listOpen).toBe(true);
  await userEvent.keyboard("{Escape}{Tab}{Tab}{Enter}");
  expect(g.guide.open).toBe(false);
});

test("the page under the Guide has no focus frame, and the Guide's own controls have theirs from Tab", async () => {
  const w = await eqPage();
  w.guide("target-list")!.focus();
  const g = await w.start({ still: true });
  expect("guideShows" in document.documentElement.dataset).toBe(true);
  await userEvent.keyboard("{Tab}");
  const s = getComputedStyle(g.own("steps"));
  expect([s.outlineStyle, s.outlineWidth]).toEqual(["solid", "2px"]);
  await g.guide.end();
  expect("guideShows" in document.documentElement.dataset).toBe(false);
});

test("guide: when the Guide ends, the focus goes back to the control that had it (Calculate, after the demo of Calculate; the tracer's Guide button), else to a control in sight (it stayed on the hidden Guide)", async () => {
  const w = await eqPage();
  const had = w.guide("target-list")!;
  had.focus();
  let g = await w.start({ at: 1, still: true });
  await g.guide.end();
  expect(document.activeElement).toBe(had);
  // (gone meanwhile: the first in sight of the Guide's part of the page, and nothing scrolls)
  g = await w.start({ still: true });
  had.hidden = true;
  await g.guide.end();
  const now = document.activeElement as HTMLElement;
  expect(now).not.toBe(had);
  expect(now.closest(".make-eq") !== null && inside(rect(now))).toBe(true);
  had.hidden = false;
  // (made again meanwhile, as a part that a step hid: the one with its name)
  had.focus();
  g = await w.start({ still: true });
  const again = had.cloneNode(true) as HTMLElement;
  had.replaceWith(again);
  await g.guide.end();
  expect(document.activeElement).toBe(again);
});

test("the Guide ends when its part of the page no longer shows; a step's own button acts after the Guide's end", async () => {
  const w = await eqPage();
  let g = await w.start({ still: true });
  w.host.querySelector<HTMLElement>(".make-eq")!.hidden = true;
  await until(() => !g.guide.open);
  w.host.querySelector<HTMLElement>(".make-eq")!.hidden = false;
  const order: string[] = [];
  g = await w.start({ still: true, onend: () => void order.push("the end") }, [
    step("Help", "help", { buttons: [{ text: "Open Help", act: () => order.push("Open Help") }], after: () => void order.push("after") }),
  ]);
  await userEvent.click(g.own("own"));
  expect(order).toEqual(["after", "the end", "Open Help"]);
});

test("review: the Guide's ring is cut to what its scroll area shows", async () => {
  const w = await eqPage(1200, 632);
  const g = await w.start({ still: true }, [step("The EQ's graph", "eq-graph")]);
  const graph = w.guide("eq-graph")!;
  let part = graph.parentElement!;
  while (!/auto|scroll/.test(getComputedStyle(part).overflowY)) part = part.parentElement!;
  await page.viewport(1200, 500);
  part.scrollTop = 0;
  await until(() => Math.abs((g.guide.holes[0]?.bottom ?? 0) - (rect(part).bottom + 6)) < 2 || rect(graph).bottom <= rect(part).bottom);
  const [hole] = g.guide.holes;
  expect(rect(graph).bottom).toBeGreaterThan(rect(part).bottom);
  expect(hole.top).toBeCloseTo(rect(graph).top - 6, 0);
  expect(hole.bottom - hole.top).toBeLessThan(rect(graph).height);
});

test("guide: with Windows' animation effects off, a step's demo is numbered markers on its controls and a list in the card (nothing moves)", async () => {
  const w = await eqPage();
  await commands.reducedMotion(true);
  const g = await w.start();
  await until(() => g.marks().length);
  expect(g.marks()).toEqual([1, 2, 3]);
  expect(g.all(".lines li").map((li) => li.innerText)).toEqual(
    DATA.guide.eq[0].says.map((_, i) => expect.stringMatching(new RegExp(`^${i + 1}\\. `))).slice(0, 3),
  );
  expect([g.guide.playing, g.q("[data-pointer]"), g.own("play").getAttribute("aria-label")]).toEqual([false, null, "Show the steps"]);
  for (const [i, name] of ["target-list", "measurement-list", "graph"].entries()) {
    const mark = middle(g.q(`[data-marker='${i + 1}']`)!);
    expect(Math.hypot(mark.x - middle(w.guide(name)!).x, mark.y - middle(w.guide(name)!).y), name).toBeLessThan(1.5);
  }
});

test("guide: with Windows' animation effects off, the markers' layer is drawn again when the step list opens or closes, when the card is placed, when a marker moves (the card then placed again) and when another marker is covered (the card left where it is); not when nothing changed", async () => {
  const w = await eqPage();
  const g = await w.start({ animations: false });
  await until(() => g.marks().length === 3);
  // (the card over the list's side of the page, its list over the third marker)
  const third = middle(w.guide("graph")!);
  g.guide.card = { x: third.x - 100, y: third.y - 90 };
  g.guide.mark();
  await drawnAgain(1);
  expect(g.marks()).toEqual([1, 2]);
  g.guide.place();
  await drawnAgain(1);
  expect(g.marks()).toEqual([1, 2, 3]);
  const at = g.guide.card;
  g.guide.openList();
  await drawnAgain();
  const list = rect(g.q(".guide-steps")!);
  const free = [1, 2, 3].filter((n) => {
    const m = middle(w.guide(["target-list", "measurement-list", "graph"][n - 1])!);
    return shared(list, { left: m.x - 13, right: m.x + 13, top: m.y - 13, bottom: m.y + 13 }) === 0;
  });
  expect(g.marks()).toEqual(free);
  g.guide.closeList();
  await drawnAgain(1);
  expect([g.marks(), g.guide.card]).toEqual([[1, 2, 3], at]);
  const drawn = g.guide.marks;
  g.guide.follow();
  expect(g.guide.marks).toBe(drawn);
});

/** The part of the page that scrolls with a control in it, and whether some of the control shows in it. */
function pageOf(el: HTMLElement) {
  let part = el.parentElement!;
  while (part.scrollHeight <= part.clientHeight + 1 || !/auto|scroll/.test(getComputedStyle(part).overflowY)) part = part.parentElement!;
  return { part, seen: () => shared(rect(el), rect(part)) > 0 };
}
/** (a page long enough to scroll what a step lights out of sight) */
function longer(part: HTMLElement): void {
  const more = document.createElement("div");
  more.style.height = "900px";
  part.append(more);
}

test("what a step lights is scrolled into sight together, in the page's upper part (its top there when it is taller than the page), and left where it is when it is in sight", async () => {
  const w = await eqPage(1200, 500);
  const { part } = pageOf(w.guide("target-list")!);
  longer(part);
  const long = part.lastElementChild as HTMLElement;
  long.style.position = "relative";
  const make = (top: number, height: number) => {
    const el = document.createElement("div");
    el.style.cssText = `position: absolute; left: 20px; top: ${top}px; width: 200px; height: ${height}px`;
    long.append(el);
    return el;
  };
  const [first, second, tall] = [make(300, 30), make(400, 30), make(200, 650)];
  const g = await w.start({ still: true }, [
    step("Two controls", "", { target: () => [first, second] }),
    step("Too tall", "", { target: () => tall }),
  ]);
  /** From the top of what the page shows. */
  const from = (el: Element) => Math.round(rect(el).top - rect(part).top - part.clientTop);
  const go = async (i: number, scrolled: number) => {
    part.scrollTop = scrolled;
    await g.guide.go(i);
    return part.scrollTop;
  };
  // (their page out of sight above them, then under them, then one of the two in sight)
  const under = first.offsetTop + long.offsetTop - part.clientHeight + 40;
  for (const scrolled of [0, 100000, under]) {
    await go(0, scrolled);
    expect(from(first), `${scrolled}`).toBeGreaterThanOrEqual(16);
    expect(from(first), `${scrolled}`).toBeLessThan(part.clientHeight / 3);
    expect(from(second) + 30, `${scrolled}`).toBeLessThanOrEqual(part.clientHeight);
  }
  expect(tall.offsetHeight).toBeGreaterThan(part.clientHeight);
  await go(1, 0);
  expect(from(tall)).toBe(16);
  // (low in the page, and whole)
  const low = second.offsetTop + long.offsetTop + 30 + 10 - part.clientHeight;
  expect([await go(0, low), g.guide.holes.length]).toEqual([low, 2]);
});

test("window: on the first step of Make an EQ's Guide, Page Down takes what is lit out of sight, and the Guide's Up, Down and Page Up still scroll the page: Page Up brings what is lit back (once nothing lit was in sight, the 4 keys did nothing)", async () => {
  const w = await eqPage(1200, 500);
  const pane = w.guide("target-list")!;
  longer(pageOf(pane).part);
  const g = await w.start({ still: true });
  const { part, seen } = pageOf(pane);
  const at = part.scrollTop;
  const after: [number, boolean][] = [];
  for (const key of ["{PageDown}", "{ArrowUp}", "{ArrowDown}", "{PageUp}"]) {
    await userEvent.keyboard(key);
    await drawnAgain(1);
    after.push([part.scrollTop - at, seen()]);
  }
  const page = part.clientHeight;
  expect([seen(), g.guide.holes.length > 0]).toEqual([true, true]);
  expect(after).toEqual([[page, false], [page - 60, false], [page, false], [0, true]]);
});

test("window: with Windows' animation effects off, Show the steps with the page scrolled away from what the step lights brings the page back to it (the page went to the last control of the demo)", async () => {
  const w = await eqPage(1200, 500);
  const pane = w.guide("target-list")!;
  longer(pageOf(pane).part);
  const g = await w.start({ animations: false });
  await until(() => g.marks().length);
  const marks = g.marks();
  const { part, seen } = pageOf(pane);
  const whole = () => {
    const [view, box] = [rect(part), rect(pane)];
    return box.top >= view.top && box.bottom <= view.bottom;
  };
  await userEvent.keyboard("{PageDown}");
  await drawnAgain(1);
  // (a marker goes with its control: none hangs where the control was)
  expect([seen(), g.marks().includes(1)]).toEqual([false, false]);
  await userEvent.click(g.own("play"));
  await drawnAgain();
  expect([whole(), g.marks()]).toEqual([true, marks]);
});

test("window: with Windows' animation effects off, a marker that the card or the open step list is over isn't drawn; the card, placed again, goes off the marker, and the list closed shows it again", async () => {
  const w = await eqPage();
  const g = await w.start({ animations: false });
  await until(() => g.marks().length === 3);
  const mark = middle(g.q("[data-marker='1']")!);
  g.guide.card = { x: mark.x - 200, y: mark.y - 60 };
  g.guide.mark();
  await drawnAgain(1);
  expect(g.marks()).not.toContain(1);
  g.guide.place();
  await drawnAgain(1);
  expect([g.marks(), shared(rect(g.card()), rect(g.q("[data-marker='1']")!))]).toEqual([[1, 2, 3], 0]);
  g.guide.openList();
  const list = g.q(".guide-steps")!;
  list.style.translate = `${mark.x - middle(list).x}px ${mark.y - middle(list).y}px`;
  g.guide.mark();
  await drawnAgain(1);
  expect(g.marks()).not.toContain(1);
  g.guide.closeList();
  await drawnAgain(1);
  expect(g.marks()).toEqual([1, 2, 3]);
});

test("the list of steps closes when Windows' colours change, and the Guide goes on", async () => {
  const w = await eqPage();
  const g = await w.start({ still: true });
  g.guide.openList();
  await commands.colorScheme("dark");
  await until(() => !g.guide.listOpen);
  expect(g.guide.open).toBe(true);
});

test("guide: the checker lets the page settle after each step's preparation and again before it measures the step's control", async () => {
  const w = await eqPage();
  const events: string[] = [];
  const late = document.createElement("div");
  // (on a busy PC a frame can take longer than laidOut's 50 ms for a window that doesn't show: here only the frame counts)
  const wait = window.setTimeout.bind(window);
  const timers = vi.spyOn(window, "setTimeout").mockImplementation(((fn: () => void, ms?: number) => wait(fn, ms === 50 ? 5000 : ms)) as typeof setTimeout);
  const found = await problems([
    step("Late", "graph", {
      before: (staging) => {
        events.push("before");
        // (the page shows it a frame later)
        requestAnimationFrame(() => {
          events.push("shown");
          late.style.cssText = "position: absolute; left: 100px; top: 100px; width: 50px; height: 50px";
          w.host.append(late);
        });
        staging.undo(() => late.remove());
      },
      target: () => (events.push("measured"), late),
    }),
  ]);
  timers.mockRestore();
  expect(found).toEqual([]);
  expect(events).toEqual(["before", "shown", "measured"]);
  expect(late.isConnected).toBe(false);
});

test("the checker names each step and action that points at nothing, and one with no words", async () => {
  const w = await eqPage();
  const before = w.now();
  const away = document.createElement("div");
  away.style.cssText = "position: fixed; left: -200px; top: 10px; width: 50px; height: 50px";
  w.host.append(away);
  const hidden = document.createElement("div");
  hidden.hidden = true;
  w.host.append(hidden);
  const found = await problems([
    step("Fine", "graph", { demo: [{ at: () => named("graph") }, { wait: 5 }, { click: () => named("nowhere") }] }),
    step("Gone", "nowhere"),
    step("Hidden", "x", { target: () => hidden, alt: () => null }),
    step("Away", "x", { target: () => away }),
    step("A stand-in", "nowhere", { alt: () => named("graph"), altText: " " }),
  ]);
  away.remove();
  hidden.remove();
  expect(found.map((p) => `${p.n} ${p.title}: ${p.why}`)).toEqual([
    "1 Fine: demo action 3: no control",
    "2 Gone: no control",
    "3 Hidden: not shown (and its stand-in: no control)",
    "4 Away: outside the window (-200, 10, 50, 50)",
    "5 A stand-in: no words",
  ]);
  expect(w.now()).toEqual(before);
  // (the tests' own steps have none, but the one that is there to be skipped)
  expect((await problems(eqSteps(w.eq))).map((p) => p.title)).toEqual(["Not here"]);
});

test("every control of the Guide has a name for a screen reader; the card tells each step; the pictures of a demo are hidden from it", async () => {
  const w = await eqPage();
  const g = await w.start({ at: 1 });
  await until(() => g.guide.playing);
  g.guide.openList();
  expect(conventionProblems(g.guide.root!)).toEqual([]);
  for (const c of g.all("button, input")) {
    expect(c.getAttribute("aria-label") || c.innerText.trim() || c.closest("label")?.innerText.trim(), c.outerHTML).toBeTruthy();
  }
  const root = g.guide.root!;
  expect([root.getAttribute("role"), root.getAttribute("aria-modal"), root.getAttribute("aria-label")]).toEqual(["dialog", "true", "Guide"]);
  expect(g.q("[aria-live='polite']")!.innerText).toContain("Select a target");
  expect(g.q(".progress")!.getAttribute("aria-valuetext")).toBe("2 of 6");
  expect(g.q("[data-pointer]")!.closest("[aria-hidden='true']")).not.toBeNull();
  expect(g.all("[role='option'][aria-selected='true']")).toHaveLength(1);
});

/** A demo caught in each look, with what is lit, the ring and the trail drawn. */
async function drawnIn(look: "light" | "dark") {
  const w = await eqPage();
  await commands.colorScheme(look);
  const g = await w.start({ still: true }, [
    step("A drag", "graph", { demo: [{ drag: () => named("graph"), from: [0.3, 0.5], to: [0.6, 0.5], hold: 60_000, say: "Drag" }] }),
  ]);
  return g;
}

test("guide: what's lit, what a demo points at and a drag's trail are drawn in the accent (Windows' own colour, no longer the graph's pink), the card's “Demo” tag in gray, and Complete the demo a quiet button as the app's others (no longer a link's look, the control audit of 2026-11-27), light and dark", async () => {
  for (const look of ["light", "dark"] as const) {
    const g = await drawnIn(look);
    g.own("play").click();
    await until(() => g.q("line"));
    const accent = computed("var(--accent)", "color");
    const colour = (s: string, prop: "color" | "stroke" | "borderTopColor" | "backgroundColor") => getComputedStyle(g.q(s)!)[prop];
    expect([colour(".lit", "color"), colour("line", "stroke"), colour(".ring", "borderTopColor"), colour(".tag", "backgroundColor")]).toEqual(
      [accent, accent, accent, accent],
    );
    expect(colour(".note", "color")).toBe(computed("var(--ink2)", "color"));
    expect(getComputedStyle(g.own("stop")).backgroundColor).toBe(getComputedStyle(g.own("back")).backgroundColor);
    await putBack();
  }
});

test("guide: the card's buttons have Windows 11's symbols beside their words (Play demo …), drawn again in the theme's text colour when the theme changes while the Guide is open", async () => {
  const g = await drawnIn("light");
  const seen: string[] = [];
  for (const look of ["light", "dark"] as const) {
    await commands.colorScheme(look);
    const play = g.own("play");
    // (the button's colour fades to the new one)
    await until(() => getComputedStyle(play).color === computed("var(--ink2)", "color"), `the ${look} colour`);
    expect([play.getAttribute("aria-label"), play.querySelector("svg") !== null]).toEqual(["Play demo", true]);
    expect(getComputedStyle(play.querySelector("svg")!).color).toBe(getComputedStyle(play).color);
    seen.push(getComputedStyle(play).color);
  }
  expect(seen[0]).not.toBe(seen[1]);
});

test("the graph's place for a demo is the page's own graph", async () => {
  const w = await eqPage();
  expect(eqGraph(w.eq).el()).toBe(w.guide("graph"));
});
