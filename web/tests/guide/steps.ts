// A small Guide for the engine's tests, on Make an EQ's page as its other tests open it (tests\eq\fixture.ts) and on
// the tracer's window: a step with one lit control and with two, a stand-in, one that is skipped, and demos with every
// kind of action. Their words are the app's own (help-data.json) where a picture shows them.

import { DATA } from "../../src/lib/help";
import { eqGraph, fill, named, type Action, type Demo, type Step } from "../../src/lib/guide";
import type { MakeEq } from "../../src/screens/eq/layout/eq.svelte";
import { F } from "../eq/fixture";
import Rows from "./Rows.svelte";

const words = (guide: "eq" | "tracer", title: string, values = {}) => {
  const step = DATA.guide[guide].find((s) => s.title === title)!;
  return { chapter: step.chapter, title, text: fill(step.text, values), says: step.says.map((s) => fill(s, values)) };
};

export const TARGETS = ["Harman 2018", "Diffuse field 5128", "Flat"];
/** what the demos do with their curve (dB) */
const peak = (height: number) => F.map((hz) => height * Math.exp(-((Math.log2(hz / 3000) / 0.6) ** 2)));

/** Every kind of action, each a line of the card. */
export function everyAction(eq: MakeEq): Action[] {
  const graph = eqGraph(eq);
  const target = () => named("target-list");
  const base = () => (eq.curves?.target ?? F.map(() => 60)) as number[];
  return [
    { at: target, say: "Select the target: the sound that you want" },
    {
      click: () => named("graph-view"),
      say: "Click View",
      then: (demo) => demo.stage<typeof eq.staged>(() => eq.staged, (v) => (eq.staged = v), { view: "rel" }),
    },
    { type: () => named("measurement-list"), text: "hd 600", say: "Type a part of a name", keep: true },
    {
      drag: () => named("eq-graph"),
      from: [0.3, 0.5],
      to: [0.6, 0.25],
      set: (part) => (eq.marker = 200 + 2000 * part),
      undo: () => void (eq.marker = null),
      label: (part) => `${Math.round(200 + 2000 * part)} Hz`,
      say: "Drag a handle",
    },
    { note: () => named("graph"), text: "Calculated in 3.4 s: 5 filters", place: "inside", say: "A message shows" },
    { key: "Enter", say: "Press Enter" },
    { spot: () => named("measurement-list"), say: "The measurement" },
    { wait: 200 },
    {
      say: "Select a target in the list",
      run: async (demo) => {
        demo.untype(() => named("measurement-list"));
        await demo.choose(target, TARGETS, 0, 2);
        const menu = demo.menu(() => named("target-add"), MENU);
        await demo.wait(300);
        await demo.row(menu, 1);
        demo.close(menu);
      },
    },
    { say: "The window Find", run: (demo) => findDemo(demo) },
    {
      say: "The graph changes",
      run: async (demo) => {
        await demo.keepGraph(graph, () => named("target-add"));
        const curve = demo.curve(graph, { vals: base(), name: "Harman 2018 (demo)", colour: "var(--g-c3)", dash: "5 3" });
        await demo.morph(curve, base(), base().map((v, i) => v + peak(6)[i]));
        await demo.wait(400);
      },
    },
  ];
}

export const MENU = [
  { text: "Headset (EarPods)", end: "active", checked: true },
  { text: "Speakers (Realtek(R) Audio)", end: "connected" },
  null,
  { text: "Other devices", more: true },
  { text: "Update a profile", more: true, disabled: true },
];

async function findDemo(demo: Demo): Promise<void> {
  const win = demo.window(Rows, { count: 24 }, { title: "Find a target", width: 720, height: 360 });
  await demo.wait(300);
  await demo.type(() => win.named("rows-search"), "harman", { keep: true });
  await demo.click(() => win.named("rows-use:20"));
  demo.close(win);
}

export function eqSteps(eq: MakeEq): Step[] {
  const first = words("eq", "How to make an EQ");
  const [target, measurement, , , graph] = first.says;
  return [
    {
      ...first,
      target: () => [named("target-list"), named("measurement-list")],
      demo: [
        { at: () => named("target-list"), say: target },
        { at: () => named("measurement-list"), say: measurement },
        { at: () => named("graph"), say: graph },
      ],
    },
    { ...words("eq", "Select a target"), target: () => named("target-list"), demo: () => everyAction(eq) },
    // (there is no such control: the step is skipped)
    { chapter: "1 · Select", title: "Not here", text: "Not here", target: () => named("not-here"), ready: () => false },
    {
      chapter: "3 · Calculate and check",
      title: "Your result",
      text: "Not shown",
      altText: "The result shows here.",
      target: () => named("not-here"),
      alt: () => named("listen"),
      before: (staging) => staging.stage<typeof eq.pane>(() => eq.pane, (v) => (eq.pane = v), "result"),
      altDemo: [{ at: () => named("listen"), say: "Your result" }],
    },
    { chapter: "3 · Calculate and check", title: "The graph", text: "The graph shows the curves.", target: () => named("graph") },
    {
      ...words("eq", "Help, and the end of the Guide"),
      target: () => named("help"),
      demo: [{ at: () => named("help"), say: "Help: every setting and term, and common problems" }],
      buttons: [{ text: "Open Help", act: () => (document.body.dataset.opened = "help") }],
    },
  ];
}

export function traceSteps(): Step[] {
  const tools = words("tracer", "The image");
  return [
    { ...words("tracer", "How to trace a graph", { sample: "" }), target: () => document.querySelector(".stage") },
    {
      ...tools,
      target: () => document.querySelector(".stage"),
      demo: [
        { at: () => document.querySelector(".stage"), say: tools.says[0] },
        { drag: () => document.querySelector(".stage"), from: [0.35, 0.6], to: [0.55, 0.45], say: tools.says[1] },
      ],
    },
    {
      ...words("tracer", "Check the axes"),
      target: () => named("trace-tabs"),
      demo: ["axes", "trace", "save"].map((name, i) => ({
        at: () => named(`trace-tab-${name}`),
        say: words("tracer", "Check the axes").says[i],
      })),
    },
  ];
}
