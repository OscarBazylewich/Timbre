// The tracer's window: its top row and drop zone, the keys, the mouse and the fingers on the picture, the boxes, and
// what each step sends to Rust. Ported from tests\tracer\test_trace_window.py, test_trace_look.py, test_trace_load_more.py
// and tests\eq_screen\test_picture_wait.py; where the focus goes is in focus.test.ts, what only Edge can show in
// tests\layout\tracer.

import { emit } from "@tauri-apps/api/event";
import { fireEvent, render, waitFor } from "@testing-library/svelte";
import { beforeEach, expect, test, vi } from "vitest";
import { called, conventionProblems, dialogs } from "../kit";
import stageSource from "../../src/screens/tracer/Stage.svelte?raw";
import Window from "../../src/screens/tracer/Window.svelte";
import controlsCss from "../../src/theme/controls.css?raw";
import { linesOf, recorder } from "./canvas";
import { STATES, Stand, sent } from "./stand";
import { button, key, open, stage, stageSize } from "./page";

beforeEach(stageSize);

const pointer = (type: string, x: number, y: number, more: PointerEventInit = {}) =>
  fireEvent(stage(), new PointerEvent(type, { bubbles: true, cancelable: true, clientX: x, clientY: y, pointerId: 1, ...more }));
/** A point of the picture on the stage of these tests (820 x 600: 2/3 as large, from 10, 60). */
const on = (x: number, y: number): [number, number] => [x * (2 / 3) + 10, y * (2 / 3) + 60];
const rounded = (v: unknown) =>
  JSON.parse(JSON.stringify(v), (_, x) => (typeof x === "number" ? Math.round(x * 1000) / 1000 : x));

test("tracer: each control of the window has its name for the Guide, with and without a picture", async () => {
  const { close } = await open();
  const without = conventionProblems(document.body);
  close();
  await open(STATES.opened);
  expect([without, conventionProblems(document.body)]).toEqual([[], []]);
});

test("tracer: Open image… shows once: in the drop zone with no picture, in the top row beside Remove image with one; after Remove image the drop zone's has the focus", async () => {
  const { stand } = await open();
  const seen = () => ["Open image", "Remove image"].map((n) => [...document.querySelectorAll("button")].filter((b) => (b.ariaLabel ?? b.textContent?.trim()) === n).map((b) => Boolean(b.closest(".drop"))));
  const none = seen();
  stand.on("trace_load", () => ({ ...STATES.opened })).on("trace_remove_image", () => ({ ...STATES.empty }));
  await key("v", { ctrlKey: true });
  await waitFor(stage);
  const one = seen();
  await fireEvent.click(button("Remove image"));
  await waitFor(() => expect(document.activeElement).toBe(button("Open image")));
  expect([none, one, seen()]).toEqual([[[true], []], [[false], [false]], [[true], []]]);
});

test("tracer: the top shows No image, then the picture's name (a heading) with its size; the side has the tabs 1 Axes, 2 Trace and 3 Save, and the tab of the state is on", async () => {
  const { close } = await open();
  const heading = () => document.querySelector("h1")?.ariaLabel;
  const tabs = () => [...document.querySelectorAll("[data-guide^='trace-tab-']")].map((t) => `${t.textContent?.trim()}${t.ariaSelected === "true" ? " on" : ""}`);
  const empty = [heading(), document.querySelector(".size")];
  close();
  await open(STATES.traced);
  expect([empty, heading(), document.querySelector(".size")?.textContent, tabs()]).toEqual([
    ["No image", null],
    "Sample IEM",
    "1200×720",
    ["1Axes", "2Trace on", "3Save"],
  ]);
  await fireEvent.click(document.querySelectorAll("[role='tab']")[2]);
  expect(sent()).toEqual([["trace_set", { what: "tab", value: 2 }]]);
});

test("tracer: no tooltip on the zoom bar and Open image…; Zoom out and Zoom in keep their names for a screen reader", async () => {
  await open(STATES.opened);
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
  try {
    const tips: string[] = [];
    for (const name of ["Zoom out (-)", "Show all", "Zoom in (+)", "Open image", "Remove image", "Guide"]) {
      await fireEvent.pointerEnter(button(name));
      vi.advanceTimersByTime(600);
      const tip = document.querySelector<HTMLElement>("[data-tooltip]:not([hidden])");
      if (tip) tips.push(`${name}: ${tip.textContent}`);
      await fireEvent.pointerLeave(button(name));
    }
    expect(tips).toEqual(["Remove image: Remove image", "Guide: Uses a sample graph if none is open"]);
  } finally {
    vi.useRealTimers();
  }
});

test("website flow: the tracer's top row shows a name with “<b>” and “<img>” as plain text, whole for a screen reader", async () => {
  const name = "<b>Gate</b> <img src=x> (Hangout 5128)";
  await open({ ...STATES.opened, name });
  const h = document.querySelector("h1") as HTMLElement;
  expect([h.textContent?.trim(), h.ariaLabel, h.querySelector("b, img")]).toEqual([name, name, null]);
});

test("tracer: Open image… opens Windows' file window at your folder with the picture files first, and the file goes to the tracer; cancelled, nothing", async () => {
  await open();
  await fireEvent.click(button("Open image"));
  await waitFor(() => expect(dialogs.asked).toEqual([["open", "A graph to trace"]]));
  const cancelled = sent();
  dialogs.answer("open", "C:\\Graphs\\Gate.png");
  await fireEvent.click(button("Open image"));
  await waitFor(() => expect(sent()).toEqual([["trace_load", { from: "file", path: "C:\\Graphs\\Gate.png" }]]));
  const options = called().find((c) => c.name === "plugin:dialog|open")?.args as { options: Record<string, unknown> };
  expect([cancelled, options.options.defaultPath, options.options.filters]).toEqual([
    [],
    "C:\\Users\\you",
    [
      { name: "Images", extensions: ["png", "jpg", "jpeg", "jfif", "webp", "bmp", "gif", "tif", "tiff"] },
      { name: "All files", extensions: ["*"] },
    ],
  ]);
});

test("tracer: a file dropped on the window goes to the tracer, the first of several; not while a box waits for OK", async () => {
  const { stand } = await open();
  stand.on("trace_load", () => ({ says: { boxes: [{ title: "Trace", words: "Can't read this image file." }] } }));
  await emit("tauri://drag-drop", { paths: ["C:\\a.txt", "C:\\b.png"], position: { x: 1, y: 1 } });
  await waitFor(() => expect(document.querySelector("dialog")?.textContent).toContain("Can't read this image file."));
  await emit("tauri://drag-drop", { paths: ["C:\\b.png"], position: { x: 1, y: 1 } });
  await fireEvent.click(button("OK"));
  expect([sent(), document.querySelector("dialog")]).toEqual([[["trace_load", { from: "drop", path: "C:\\a.txt" }]], null]);
});

test("tracer: a picture opened, pasted or dropped over traced curves: the question of the answer shows with No as the default; No sends nothing more, Yes sends the same step again with yes", async () => {
  const ask = { title: "Replace image", words: "Replace this image and its traced curves?" };
  const path = "C:\\Graphs\\Gate.png";
  dialogs.answer("open", path);
  const ways: [Record<string, unknown>, () => Promise<unknown>][] = [
    [{ from: "clipboard" }, () => key("v", { ctrlKey: true })],
    [{ from: "drop", path }, () => emit("tauri://drag-drop", { paths: [path], position: { x: 1, y: 1 } })],
    [{ from: "file", path }, () => fireEvent.click(button("Open image"))],
  ];
  const { stand } = await open(STATES.traced);
  stand.on("trace_load", ({ yes }) => (yes ? {} : { says: { ask } }));
  const dialog = () => document.querySelector("dialog");
  for (const [args, come] of ways) {
    for (const answer of ["No", "Yes"]) {
      const before = sent().length;
      await come();
      await waitFor(() => expect(document.activeElement).toBe(button("No")));
      expect([dialog()?.ariaLabel, dialog()?.querySelector(".win-body")?.textContent]).toEqual([ask.title, ask.words]);
      await fireEvent.click(button(answer));
      await waitFor(() => expect(dialog()).toBe(null));
      await new Promise((r) => setTimeout(r));
      const steps = [["trace_load", args], ...(answer === "Yes" ? [["trace_load", { ...args, yes: true }]] : [])];
      expect(sent().slice(before)).toEqual(steps);
    }
  }
});

test("tracer: several message boxes show one after the other, each with its title; a failed step says why in one", async () => {
  const { stand } = await open(STATES.opened);
  stand.on("trace_auto", () => ({ says: { boxes: [{ title: "Trace", words: "One." }, { title: "Trace", words: "Two." }] } }));
  await key("a");
  const seen: unknown[] = [];
  for (let i = 0; i < 2; i++) {
    const box = await waitFor(() => button("OK").closest("dialog") as HTMLDialogElement);
    seen.push([box.ariaLabel, box.querySelector(".win-body")?.textContent]);
    await fireEvent.click(button("OK"));
  }
  stand.on("trace_auto", () => {
    throw { kind: "words", words: "The disk is full." };
  });
  await key("a");
  await waitFor(() => expect(document.querySelector("dialog .win-body")?.textContent).toBe("The disk is full."));
  expect(seen).toEqual([["Trace", "One."], ["Trace", "Two."]]);
});

test("tracer: when its first state doesn't come, the window says why in its own place, with no box over it", async () => {
  new Stand().install().on("trace_state", () => {
    throw { kind: "words", words: "The disk is full." };
  });
  render(Window);
  await waitFor(() => expect(document.querySelector("[role='alert']")?.textContent).toBe("The disk is full."));
  expect(document.querySelector("dialog")).toBe(null);
});

test("tracer: a control that has the focus before the window's first state comes keeps it", async () => {
  let go = () => {};
  const stand = new Stand(STATES.opened).install();
  stand.hold = new Promise((r) => (go = r));
  render(Window);
  const box = document.body.appendChild(document.createElement("input"));
  box.focus();
  go();
  await waitFor(() => stage());
  await new Promise((r) => setTimeout(r));
  expect(document.activeElement).toBe(box);
  box.remove();
});

test("website flow: a held Ctrl+V (one press and 5 repeats) pastes one time", async () => {
  await open(STATES.opened);
  await key("v", { ctrlKey: true });
  for (let i = 0; i < 5; i++) await key("v", { ctrlKey: true, repeat: true });
  expect(sent()).toEqual([["trace_load", { from: "clipboard" }]]);
});

test("tracer: the letters, Delete and Ctrl+Z, Ctrl+Shift+Z and Ctrl+Y do their steps; with another key held, or with no picture, the letters do nothing", async () => {
  const { close } = await open(STATES.opened);
  for (const k of ["t", "D", "e", "h", "a", "s", "Delete", "Backspace"]) await key(k);
  await key("z", { ctrlKey: true });
  await key("Z", { ctrlKey: true, shiftKey: true });
  await key("y", { ctrlKey: true });
  await key("a", { ctrlKey: true });
  await key("a", { altKey: true });
  const tool = (t: string) => ["trace_tool", { tool: t, key: true }];
  const edit = (action: string) => ["trace_edit", { action, key: true }];
  await waitFor(() =>
    expect(sent()).toEqual([
      tool("trace"),
      tool("draw"),
      tool("erase"),
      tool("pan"),
      ["trace_auto", { key: true }],
      edit("smooth"),
      edit("clear"),
      edit("clear"),
      edit("undo"),
      edit("redo"),
      edit("redo"),
    ]),
  );
  close();
  await open();
  const before = sent().length;
  for (const k of ["t", "a", "Delete", "f", "+"]) await key(k);
  expect(sent().length - before).toBe(0);
});

test("tracer: a letter of a layout with other letters does the step of its place (Russian: the key of A)", async () => {
  await open(STATES.opened);
  await key("ф", { code: "KeyA" });
  await key("я", { code: "KeyZ", ctrlKey: true });
  await waitFor(() => expect(sent()).toEqual([["trace_auto", { key: true }], ["trace_edit", { action: "undo", key: true }]]));
});

test("tracer: a tool key while a large picture loads over a picture changes nothing", async () => {
  const { stand } = await open(STATES.opened);
  stand.change({ busy: "load", status: "Opening image…" });
  await key("v", { ctrlKey: true });
  await waitFor(() => expect(stage().ariaDisabled).toBe("true"));
  const before = sent().length;
  for (const k of ["e", "a", "Delete", " "]) await key(k);
  await key("z", { ctrlKey: true });
  await pointer("pointerdown", ...on(500, 300));
  expect([sent().length - before, stage().style.cursor]).toEqual([0, "default"]);
});

test("website flow: while the automatic read runs, the Guide button does not accept input (and accepts it after)", async () => {
  const { stand } = await open({ ...STATES.opened, busy: "read", status: "Analyzing graph…" });
  const off = () => [(button("Guide") as HTMLButtonElement).disabled, document.querySelector<HTMLElement>(".steps")?.inert, document.querySelector(".side > .status")?.textContent];
  const during = off();
  stand.change({ busy: "", status: "" });
  await waitFor(() => expect(off()[0]).toBe(false));
  expect([during, off()]).toEqual([[true, true, "Analyzing graph…"], [false, false, ""]]);
});

test("tracer: while labels are read, the page asks for the next change and shows it", async () => {
  const { stand } = await open({ ...STATES.opened, reading_labels: true });
  stand.change({ reading_labels: false, status: "Axis values read" });
  await waitFor(() => expect(document.querySelector(".side > .status")?.textContent).toBe("Axis values read"));
  const asks = called().filter((c) => c.name === "trace_state");
  expect(asks.at(-1)?.args).toEqual({ wait: STATES.opened.rev, have: STATES.opened.traces_rev });
});

test("tracer: an answer older than the one shown is dropped, and a picture that another one replaced is not drawn", async () => {
  const { stand } = await open(STATES.opened);
  stand.on("trace_auto", () => ({ says: { state: { ...STATES.opened, rev: 1, name: "Old" } } as never }));
  await key("a");
  await waitFor(() => expect(sent().length).toBe(1));
  const old = document.querySelector("h1")?.ariaLabel;
  // (picture 2's pixels are gone when the page asks: 3 is there)
  stand.gone = (n) => n === 2 && stand.change({ picture: 3, name: "Third" });
  stand.change({ picture: 2, name: "Second" });
  await fireEvent.focus(window);
  await waitFor(() => expect(document.querySelector("h1")?.ariaLabel).toBe("Third"));
  expect(old).toBe("Sample IEM");
});

test("tracer: a press on a line takes it, a drag sends its place with the zoom, the end comes last; then the arrow keys move it along its axis, 10 times as far with Shift", async () => {
  await open(STATES.opened);
  const x = 500;
  await pointer("pointermove", ...on(x, 78));
  const over = stage().style.cursor;
  await pointer("pointerdown", ...on(x, 78));
  await pointer("pointermove", ...on(x, 100));
  await pointer("pointerup", ...on(x, 100));
  await key("ArrowUp");
  await key("ArrowDown", { shiftKey: true });
  await key("ArrowLeft");
  await pointer("pointerdown", ...on(x, 300));
  await key("ArrowUp");
  const zoom = 0.667;
  await waitFor(() =>
    expect(rounded(sent())).toEqual([
      ["trace_line", { line: "y1", at: 100, zoom }],
      ["trace_line", { line: "y1", end: true, zoom }],
      ["trace_line", { line: "y1", arrow: "up", shift: false, zoom }],
      ["trace_line", { line: "y1", arrow: "down", shift: true, zoom }],
      ["trace_tool", { tool: "trace", points: [[500, 300]] }],
    ]),
  );
  expect(over).toBe("ns-resize");
});

test("tracer: the line under the pointer or selected (a dragged one is) is drawn solid and thicker, the others dashed", async () => {
  const { ctx, calls } = recorder();
  HTMLCanvasElement.prototype.getContext = (() => ctx) as unknown as HTMLCanvasElement["getContext"];
  await open(STATES.opened);
  // (y1, y2, x1, x2: true for a solid line of 2.5 px)
  const solid = () => linesOf(calls).map((l) => l.width === 2.5 && !l.dash.length);
  const [none, top, left] = [[false, false, false, false], [true, false, false, false], [false, false, true, false]];
  await waitFor(() => expect(solid()).toEqual(none));
  await pointer("pointermove", ...on(500, 76));
  await waitFor(() => expect(solid()).toEqual(top));
  await pointer("pointermove", ...on(500, 300));
  await waitFor(() => expect(solid()).toEqual(none));
  // (dragged: the pointer is over no line, as this session leaves it where it was)
  await pointer("pointerdown", ...on(96, 300));
  await pointer("pointermove", ...on(200, 300));
  await waitFor(() => expect(solid()).toEqual(left));
  // (selected: let go, and the pointer has left the picture)
  await pointer("pointerup", ...on(200, 300));
  await pointer("pointerleave", 0, 0);
  await waitFor(() => expect(solid()).toEqual(left));
  await pointer("pointerdown", ...on(500, 300));
  await waitFor(() => expect(solid()).toEqual(none));
});

test("tracer: the pointer is a cross, up-down arrows over a red line and left-right arrows over a blue one (not with Draw), an open hand with Move", async () => {
  const seen: Record<string, string[]> = {};
  for (const tool of ["trace", "erase", "draw", "pan"]) {
    const { close } = await open({ ...STATES.opened, tool } as typeof STATES.opened);
    seen[tool] = [];
    for (const at of [on(500, 300), on(500, 636), on(1160, 300)]) {
      await pointer("pointermove", ...at);
      seen[tool].push(stage().style.cursor);
    }
    close();
  }
  const lines = ["crosshair", "ns-resize", "ew-resize"];
  expect(seen).toEqual({ trace: lines, erase: lines, draw: Array(3).fill("crosshair"), pan: Array(3).fill("grab") });
});

test("tracer: the Hz and dB under the pointer show at the picture's top left corner in a box like the tooltips', gone when the pointer leaves, none while a value of the axes is missing", async () => {
  const words = () => document.querySelector("[data-readout]")?.textContent ?? null;
  const first = await open(STATES.opened);
  const before = words();
  // (the picture's own grid lines: 2000 Hz at 805, 60 dB at 412)
  await pointer("pointermove", ...on(805, 412));
  const over = words();
  // (jsdom has no sheet of a component: the stage's own, put in here with the tooltips' and stand-in colours)
  const sheet = document.head.appendChild(document.createElement("style"));
  sheet.textContent = `:root { --menu: rgb(1, 2, 3); --line: rgb(4, 5, 6); --stroke: rgb(7, 8, 9) }
    ${controlsCss} ${/<style>([^]*)<\/style>/.exec(stageSource)?.[1]}`;
  const tip = document.body.appendChild(document.createElement("div"));
  tip.className = "tip";
  const look = (el: Element) => {
    const s = getComputedStyle(el);
    return [s.backgroundColor, s.borderTopWidth, s.borderTopStyle];
  };
  const box = document.querySelector("[data-readout]") as Element;
  const { position, left, top } = getComputedStyle(box);
  const looks = [look(box), look(tip)];
  tip.remove();
  sheet.remove();
  await pointer("pointerleave", 0, 0);
  const gone = words();
  first.close();
  await open({ ...STATES.opened, axes: null });
  await pointer("pointermove", ...on(805, 412));
  expect([before, over, gone, words()]).toEqual([null, "2.00 kHz · +60.0 dB", null, null]);
  expect([position, left, top]).toEqual(["absolute", "12px", "12px"]);
  expect(looks).toEqual(Array(2).fill(["rgb(1, 2, 3)", "1px", "solid"]));
});

test("tracer: a line dragged faster than Rust answers sends its newest place only, and Draw keeps every point", async () => {
  const { stand, close } = await open(STATES.opened);
  let go = () => {};
  stand.hold = new Promise<void>((r) => (go = r));
  await pointer("pointerdown", ...on(500, 76));
  for (const y of [80, 90, 100]) await pointer("pointermove", ...on(500, y));
  await pointer("pointerup", ...on(500, 100));
  go();
  await waitFor(() => expect(rounded(sent()).map((s: [string, { at?: number; end?: boolean }]) => s[1].at ?? s[1].end)).toEqual([80, 100, true]));
  close();
  const draw = await open({ ...STATES.opened, tool: "draw" });
  draw.stand.hold = new Promise<void>((r) => (go = r));
  const before = sent().length;
  // (Draw starts on a line too: it takes none)
  await pointer("pointerdown", ...on(500, 76));
  for (const at of [510, 520, 530]) await pointer("pointermove", ...on(at, 80));
  await pointer("pointerup", ...on(530, 80));
  go();
  await waitFor(() =>
    expect(rounded(sent().slice(before))).toEqual([
      ["trace_tool", { tool: "draw", points: [[500, 76]], start: true }],
      ["trace_tool", { tool: "draw", points: [[500, 76], [510, 80], [520, 80], [530, 80]] }],
    ]),
  );
});

test("tracer: Erase sends the two corners of its box when the button is let go", async () => {
  await open({ ...STATES.opened, tool: "erase" });
  await pointer("pointerdown", ...on(300, 200));
  await pointer("pointermove", ...on(400, 260));
  const before = sent();
  await pointer("pointerup", ...on(400, 260));
  expect([before, rounded(sent())]).toEqual([[], [["trace_tool", { tool: "erase", points: [[300, 200], [400, 260]] }]]]);
});

/** Where the picture is: the point of it under (400, 300), from a click there. */
async function under(): Promise<number[]> {
  await pointer("pointerdown", 400, 300);
  await pointer("pointerup", 400, 300);
  const last = await waitFor(() => {
    const s = sent().at(-1);
    if (s?.[0] !== "trace_tool") throw new Error("not sent yet");
    return s;
  });
  return rounded((last[1].points as number[][])[0]);
}

test("tracer: Space held, Move and the middle and right buttons move the picture; F shows all of it again", async () => {
  await open(STATES.opened);
  const start = await under();
  const drag = async (button = 0) => {
    await pointer("pointerdown", 400, 300, { button });
    const cursor = stage().style.cursor;
    await pointer("pointermove", 440, 320);
    await pointer("pointerup", 440, 320, { button });
    return cursor;
  };
  await key(" ");
  const cursors = [stage().style.cursor, await drag()];
  await fireEvent.keyUp(window, { key: " " });
  cursors.push(stage().style.cursor);
  const moved = [await under()];
  await drag(1);
  moved.push(await under());
  await drag(2);
  moved.push(await under());
  await key("f");
  expect([start, moved, await under(), cursors]).toEqual([
    [585, 360],
    [[525, 330], [465, 300], [405, 270]],
    [585, 360],
    ["grab", "grabbing", "crosshair"],
  ]);
});

test("tracer: the wheel zooms at the pointer (a notch 1.2 times), + and - and the zoom buttons at the middle", async () => {
  await open(STATES.opened);
  const start = await under();
  const wheel = new WheelEvent("wheel", { bubbles: true, cancelable: true, clientX: 400, clientY: 300, deltaY: -100 });
  Object.defineProperty(wheel, "wheelDeltaY", { value: 120 });
  await fireEvent(stage(), wheel);
  const same = await under();
  await fireEvent.wheel(stage(), { clientX: 0, clientY: 300, deltaY: -100 });
  const left = await under();
  await key("f");
  await key("+");
  const plus = await under();
  await key("-");
  const back = await under();
  await fireEvent.click(button("Zoom in (+)"));
  expect([wheel.defaultPrevented, same, left[0] < start[0], plus, back, await under()]).toEqual([
    true,
    start,
    true,
    [588, 360],
    start,
    [588, 360],
  ]);
});

test("tracer: two fingers zoom about their centre and drag the picture; a finger that moves drags it (a tap would trace)", async () => {
  await open(STATES.opened);
  const finger = (type: string, id: number, x: number, y: number) =>
    pointer(type, x, y, { pointerId: id, pointerType: "touch" });
  // (a tap: a trace when the finger goes)
  await finger("pointerdown", 1, 400, 300);
  const pressed = sent().length;
  await finger("pointermove", 1, 404, 303);
  await finger("pointerup", 1, 404, 303);
  const tapped = rounded(sent());
  // (a finger that moves)
  await finger("pointerdown", 1, 400, 300);
  await finger("pointermove", 1, 430, 300);
  await finger("pointerup", 1, 430, 300);
  const dragged = [sent().length, await under()];
  await key("f");
  // (two fingers, 100 px apart round 400, 300: to 200 px apart round 420, 300)
  const count = sent().length;
  await finger("pointerdown", 1, 350, 300);
  await finger("pointerdown", 2, 450, 300);
  await finger("pointermove", 1, 320, 300);
  await finger("pointermove", 2, 520, 300);
  await finger("pointerup", 1, 320, 300);
  await finger("pointerup", 2, 520, 300);
  const traced = sent().length - count;
  // (the point that was between the fingers is between them still, 2 times as large: 20 px is 15 of the picture)
  const zoomed = await under();
  expect([pressed, tapped, dragged, traced, zoomed]).toEqual([
    0,
    [["trace_tool", { tool: "trace", points: [[585, 360]] }]],
    [1, [540, 360]],
    0,
    [570, 360],
  ]);
});

