// What a step of the Guide shows on Make an EQ's page (eq.guided) and the real windows in its demos (`shown`): only
// looked at. Yours stays as it is under it, is what the page keeps, and shows again when it goes.

import { fireEvent, render } from "@testing-library/svelte";
import { emit } from "@tauri-apps/api/event";
import { flushSync, tick, type Component } from "svelte";
import { beforeEach, expect, test } from "vitest";
import { called, standIn } from "../../src/lib/api/mock";
import type { Guided } from "../../src/screens/eq/layout/guided";
import { editingOf } from "../../src/screens/eq/filters/editing.svelte";
import { listenOf } from "../../src/screens/eq/listen/listen.svelte";
import { methodOf } from "../../src/screens/eq/method/way.svelte";
import { Finder } from "../../src/screens/find/find.svelte";
import FindWindow from "../../src/screens/find/Window.svelte";
import { History } from "../../src/screens/history/history.svelte";
import HistoryWindow from "../../src/screens/history/Window.svelte";
import { Others } from "../../src/screens/others/others.svelte";
import OthersWindow from "../../src/screens/others/Window.svelte";
import { openEq } from "../eq/fixture";
import { settle } from "../eq-method/settle";
import { allParts, bring, compared, deeds, EXAMPLE, features, GuideStudio, keeps, type Kind } from "./stand";

beforeEach(allParts);

async function open(kind: Kind) {
  const studio = new GuideStudio(kind);
  standIn(studio.handlersNow(features()));
  const w = await openEq();
  await settle();
  bring(w.eq, kind);
  await settle();
  await compared(w.eq).idle();
  const show = async (guided: Guided | null) => {
    w.eq.guided = guided;
    flushSync();
    await tick();
  };
  const fold = (name: string) => w.guide<HTMLDetailsElement>(name)!;
  return { ...w, studio, show, fold, eq: w.eq };
}
const front = () => document.querySelector(".make-eq [data-guide='pane'] [aria-selected='true']")?.textContent?.trim();

test("the tab, the way, Start from, the app, a calculation and the folds that a step shows are laid over yours, and yours come back", async () => {
  const w = await open("result");
  const method = methodOf(w.eq)!;
  const yours = () => [w.eq.pane, method.way, method.source, method.settingsOpen, method.job.running, w.eq.setting("eq_app")];
  const drawn = () => [
    front(),
    w.guide("calculate") !== null,
    w.guide("hand-source")?.textContent?.trim(),
    w.guide("cancel") !== null,
    w.guide("progress-line")?.textContent?.trim(),
    w.fold("filters-fold").open,
    w.guide("eq-app")!.textContent!.trim(),
  ];
  const [before, page] = [yours(), drawn()];
  await emit("window-hiding", null);
  const [kept, asked] = [keeps(), deeds().length];
  const another = w.eq.state.eq_apps.find((a) => a.key !== w.eq.setting("eq_app") && a.key !== "poweramp")!;
  const other = before[0] === "choose" ? "result" : "choose";
  await w.show({
    pane: other,
    way: "hand",
    source: "paste",
    app: another.key,
    filtersOpen: true,
    job: { running: true, done: 30, total: 100, line: "Tries 3 of 6" },
  });
  const now = drawn();
  expect(now[0]).not.toBe(page[0]);
  expect([now[1], now[3], now[4], now[5]]).toEqual([false, true, "Tries 3 of 6", true]);
  expect([w.guide("hand-paste") !== null, now[6]]).toEqual([true, expect.stringContaining(another.name)]);
  expect(yours()).toEqual(before);
  // (what the page keeps as its window hides is yours, not the step's)
  await emit("window-hiding", null);
  expect(keeps()).toEqual(kept);
  await w.show(null);
  expect([drawn(), yours(), deeds().slice(asked)]).toEqual([page, before, []]);
});

test("the Settings fold opened by a step tells Settings open, and it is closed again after it; one of yours stays open", async () => {
  const w = await open("curves");
  const method = methodOf(w.eq)!;
  for (const open of [false, true]) {
    const fold = w.fold("eq-settings");
    fold.open = open;
    await fireEvent(fold, new Event("toggle"));
    for (const shown of [true, false]) {
      await w.show({ settingsOpen: shown });
      // (the browser tells a fold's opening, whoever opened it)
      await fireEvent(fold, new Event("toggle"));
      expect([fold.open, method.settingsOpen]).toEqual([shown, open]);
    }
    await w.show(null);
    await fireEvent(fold, new Event("toggle"));
    expect([fold.open, method.settingsOpen]).toEqual([open, open]);
  }
});

test("Adjust opened by a step is closed again after it; yours stays open, also through a step that shows it closed", async () => {
  const w = await open("curves");
  const rows = () => w.guide("target-adjustments") !== null;
  for (const mine of [false, true]) {
    if (mine) await fireEvent.click(w.guide("target-adjust")!);
    for (const adjustOpen of [true, false]) {
      await w.show({ adjustOpen });
      expect(rows()).toBe(adjustOpen);
    }
    await w.show(null);
    expect(rows()).toBe(mine);
  }
});

test("the filters that a step shows are on the page (the sliders, the handles, the pre-amp), and yours is the EQ that is edited, sent and kept", async () => {
  const w = await open("result");
  const [yours, numbers] = [w.eq.shown!, w.eq.numbers];
  const handles = () => document.querySelectorAll("[data-handle]").length;
  const n = handles();
  const filters = EXAMPLE.map((f) => ({ ...f, enabled: true }));
  await w.show({ filtersOpen: true, eq: { shown: { ...yours, id: "guide", filters }, numbers: w.studio.numbers(filters) } });
  expect([handles(), n === filters.length]).toEqual([filters.length, false]);
  expect(w.guide("filter-gain:6")).not.toBeNull();
  const editing = editingOf(w.eq);
  expect([w.eq.shown, w.eq.numbers, editing.filters, editing.edited]).toEqual([yours, numbers, yours.filters, false]);
  await w.show(null);
  expect([handles(), w.guide("filter-gain:6")]).toEqual([n, null]);
});

test("Listen: a step's Stop, version and blind test are only drawn; nothing plays and your test isn't begun", async () => {
  const w = await open("result");
  const { sound, versions } = listenOf(w.eq);
  const order = versions.all.map((v) => v.key).toReversed();
  const [real, active, asked] = [versions.order, versions.active, called().length];
  const play = () => w.guide("listen-play")!.textContent!.trim();
  expect(play()).toBe("Play");
  await w.show({ playing: true, versions: { order, revealed: false, said: "", active: order[0] } });
  expect([play(), sound.playing, versions.order, versions.active]).toEqual(["Stop", false, real, active]);
  expect(w.guide("listen-blind-best")).not.toBeNull();
  await w.show(null);
  expect([play(), w.guide("listen-blind-best"), called().length]).toEqual(["Play", null, asked]);
});

const WINDOWS: [string, () => [Component<never>, object]][] = [
  ["Find", () => [FindWindow as never, { shown: new Finder(() => {}) }]],
  ["Other measurements", () => [OthersWindow as never, { shown: new Others(() => {}) }]],
  ["History", () => [HistoryWindow as never, { shown: new History(() => {}) }]],
];

for (const [name, made] of WINDOWS) {
  test(`${name} shown by a demo asks Rust for nothing, hears nothing, and takes no focus and no key`, async () => {
    // (no command is stood in for: each would be a fault)
    standIn({});
    const button = document.createElement("button");
    document.body.append(button);
    button.focus();
    const [part, props] = made();
    const shown = render(part as Component, { props });
    await settle();
    expect(shown.container.textContent!.length).toBeGreaterThan(20);
    for (const key of ["Escape", "a", "ArrowDown", "Enter"]) {
      const e = new KeyboardEvent("keydown", { key, bubbles: true, cancelable: true });
      button.dispatchEvent(e);
      expect(e.defaultPrevented, key).toBe(false);
    }
    await emit("win-told", null);
    await settle();
    shown.unmount();
    await settle();
    expect([called().map((c) => c.name), document.activeElement === button]).toEqual([[], true]);
    button.remove();
  });
}
