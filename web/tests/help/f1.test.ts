// F1's rule in a window's page (src\lib\help\f1.ts; S2's rule, S6's rules 8 and 13): which entry it asks Help for,
// which keys it leaves alone, what it tells Rust of the pointer, and the keys a window that blocks drops while Help is
// asked for. Real key and pointer events of the page (jsdom); the windows' side is the e2e tests' (help.test.mts).

import { afterEach, beforeEach, expect, test } from "vitest";
import { f1Keys } from "../../src/lib/help/f1";
import { also, called, useKit } from "../kit";

useKit({ help_open: "made", help_hover: null });

let host: HTMLElement;
let stop: () => void = () => {};

beforeEach(() => {
  host = document.createElement("div");
  host.innerHTML = `
    <label data-help="best_fit.filter_counts"><span id="words">Filter counts to try</span><input id="counts"></label>
    <div data-help="scoring.band_hz"><input id="from"><input id="to"></div>
    <input id="search">
    <input id="hotkey">
    <div data-help="#pk-f-sure"><input id="sure" type="checkbox"></div>`;
  document.body.append(host);
});

afterEach(() => {
  stop();
  host.remove();
});

const asked = () => called().filter((c) => c.name === "help_open").map((c) => c.args);
const hovers = () => called().filter((c) => c.name === "help_hover").map((c) => c.args);
const el = (id: string) => host.querySelector<HTMLElement>(`#${id}`)!;

function press(target: Element, init: KeyboardEventInit = {}): KeyboardEvent {
  const e = new KeyboardEvent("keydown", { key: "F1", code: "F1", bubbles: true, cancelable: true, ...init });
  target.dispatchEvent(e);
  return e;
}

function point(target: Element | null, at: Element = target ?? document.body) {
  at.dispatchEvent(new PointerEvent("pointermove", { bubbles: true }));
  if (!target) document.body.dispatchEvent(new PointerEvent("pointerout", { bubbles: true, relatedTarget: null }));
}

const settle = () => new Promise((r) => setTimeout(r, 0));

test("F1: Help at the entry of the control with the focus (a part of a setting: its setting's; a “to” box: its “from” box's), else at its page; the key taken from the page", async () => {
  stop = f1Keys("main");
  el("counts").focus();
  const e = press(el("counts"));
  el("to").focus();
  press(el("to"));
  el("search").focus();
  press(el("search"));
  await settle();
  expect([asked(), e.defaultPrevented]).toEqual([[{ entry: "set-best-fit-filter-counts" }, { entry: "set-scoring-band-hz" }, {}], true]);
});

test("F1: the setting under the pointer comes before the control with the focus; the pointer gone from the page, the focus counts again", async () => {
  stop = f1Keys("main");
  el("search").focus();
  point(el("words"));
  press(el("search"));
  point(null);
  press(el("search"));
  await settle();
  expect(asked()).toEqual([{ entry: "set-best-fit-filter-counts" }, {}]);
});

test("F1: a setting that was under the pointer and has left the page (its part was taken away) gives way to the control with the focus", async () => {
  stop = f1Keys("main");
  el("counts").focus();
  point(el("from"));
  el("from").closest("[data-help]")!.remove();
  press(el("counts"));
  await settle();
  expect(asked()).toEqual([{ entry: "set-best-fit-filter-counts" }]);
});

test("F1: a setting under the pointer whose key has no Help entry gives way to the control with the focus, as 1.7.17's help_here; a part tagged with an empty key is passed over, as entry_of_widget does", async () => {
  host.insertAdjacentHTML(
    "beforeend",
    `<div data-help="nothing"><span id="no-entry">Words</span></div>
     <div data-help="scoring.band_hz"><span data-help=""><span id="empty-key">Words</span></span></div>`,
  );
  stop = f1Keys("main");
  el("counts").focus();
  point(el("no-entry"));
  press(el("counts"));
  point(el("empty-key"));
  press(el("counts"));
  el("search").focus();
  point(el("no-entry"));
  press(el("search"));
  await settle();
  expect(asked()).toEqual([{ entry: "set-best-fit-filter-counts" }, { entry: "set-scoring-band-hz" }, {}]);
});

test("F1: Ctrl+F1, Alt+F1, Shift+F1, Win+F1 and a held F1's repeats open nothing; a control that takes F1 itself (a hotkey box) keeps it", async () => {
  stop = f1Keys("main");
  el("hotkey").addEventListener("keydown", (e) => {
    e.preventDefault();
    e.stopPropagation();
  });
  el("counts").focus();
  for (const mod of ["ctrlKey", "altKey", "shiftKey", "metaKey"] as const) press(el("counts"), { [mod]: true });
  press(el("counts"), { repeat: true });
  press(el("hotkey"));
  // (a held F1: one press and its repeats open Help once)
  press(el("counts"));
  press(el("counts"), { repeat: true });
  press(el("counts"), { repeat: true });
  await settle();
  expect(asked()).toEqual([{ entry: "set-best-fit-filter-counts" }]);
});

test("F1: the page tells Rust each change of the setting under the pointer (its entry, none off a setting or off the page), and nothing for a move within one", async () => {
  stop = f1Keys("main");
  point(el("words"));
  point(el("counts"));
  point(el("from"));
  point(el("to"));
  point(el("search"));
  point(el("sure"));
  point(null);
  await settle();
  expect(hovers()).toEqual([{ entry: "set-best-fit-filter-counts" }, { entry: "set-scoring-band-hz" }, {}, { entry: "set-pk-f-sure" }, {}]);
});

test("F1: in a window that blocks the others, the keys typed after F1 are dropped until Rust has answered (Help goes over that window, which then waits); in a window of its own they go on", async () => {
  let answer: (v: "made") => void = () => {};
  also({ help_open: () => new Promise<"made">((r) => (answer = r)) });
  const got: string[] = [];
  const listen = (e: KeyboardEvent) => got.push(e.key);
  window.addEventListener("keydown", listen);
  try {
    stop = f1Keys("find");
    el("sure").focus();
    press(el("sure"));
    const dropped = press(el("sure"), { key: "Escape", code: "Escape" });
    const whileAsking = [...got];
    answer("made");
    await settle();
    await settle();
    const through = press(el("sure"), { key: "Escape", code: "Escape" });
    const answered = [...got, dropped.defaultPrevented, through.defaultPrevented];
    stop();
    got.length = 0;
    also({ help_open: "made" });
    stop = f1Keys("tracer");
    press(el("sure"));
    press(el("sure"), { key: "Escape", code: "Escape" });
    expect({ whileAsking, answered, after: called().filter((c) => c.name === "help_open").length, own: got }).toEqual({
      whileAsking: ["F1"],
      answered: ["F1", "Escape", true, false],
      after: 2,
      own: ["F1", "Escape"],
    });
  } finally {
    window.removeEventListener("keydown", listen);
  }
});

test("F1: in Find…, F1 opens Help from the search box, a drop-down's list and a menu, and after it each takes its other keys as before (typing, Backspace, Down, Esc)", async () => {
  // (the page's side, in Find, a window that blocks the others: stand-ins for its search box, a drop-down's list and a
  // menu, each with its own keys; Find's own controls are W9's)
  host.insertAdjacentHTML("beforeend", `<input id="q"><div id="list" role="listbox" tabindex="-1"></div><div id="menu" role="menu" tabindex="-1"></div>`);
  const took: string[] = [];
  const keys: [string, string[]][] = [
    ["q", ["g", "a", "t", "e", "Backspace"]],
    ["list", ["ArrowDown", "Escape"]],
    ["menu", ["ArrowDown"]],
  ];
  for (const [id] of keys) {
    el(id).addEventListener("keydown", (e) => {
      if (e.key !== "F1" && !e.defaultPrevented) took.push(`${id} ${e.key}`);
    });
  }
  stop = f1Keys("find");
  for (const [id, after] of keys) {
    el(id).focus();
    press(el(id));
    await settle();
    for (const k of after) press(el(id), { key: k, code: k });
  }
  expect({ help: asked(), took }).toEqual({
    help: [{}, {}, {}],
    took: keys.flatMap(([id, after]) => after.map((k) => `${id} ${k}`)),
  });
});

test("F1: one rule for a page, however often it is put in (the window's screen and the page's start): one F1 asks for Help once", async () => {
  stop = f1Keys("main");
  const again = f1Keys("main");
  el("counts").focus();
  press(el("counts"));
  again();
  press(el("counts"));
  await settle();
  expect(asked().length).toBe(2);
});
