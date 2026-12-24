// The focus ring (theme\focus.css, lib\api\focus-ring.ts; GH-R01 to 10), in Edge with real keys and clicks, on a
// window made as the app's: a top bar with a button and a label, a scroll area with a card of controls (the accent
// button, a push button, a ✕ button, a tick box, round buttons, a drop-down, a slider, one that draws its own ring, a
// text box), a list with a button in each row, a button at the right edge of the area, buttons further down, and last
// a button with a menu whose first item moves the focus as the app does. What shows is read from the window's
// picture, light and dark. Ported from tests\ui\test_focus_frame.py (the Guide's check from
// tests\eq_screen\test_focus_frame_page.py, on a stand-in for the Guide). A control that hides or goes gives the focus
// away through moveFocusOff, as each screen does (a page leaves the focus on it: S2). The check of a part that floats
// over the control is this kit's (Make an EQ's own, with its floating graph, is the screen's). Not here: no ring while
// no window of the app is active (GH-R05) is the engine's, measured by S2 in WebView2; Playwright keeps every page of
// these tests focused (a DevTools session of a test can't turn that off), so G5's end-to-end tests check it.
// Renamed, because the page differs from Qt where the check says so (spikes\S2-webview2\DECISION.md):
//   "focus frame: a tick box, a drop-down list and a slider get the frame too; a text box keeps its own focus style
//    (the accent's line under it) and gets none, and a control that draws its own keyboard focus (the property
//    ownFocus) gets none" (a text box's line is round it in the demos' look; data-own-focus is the page's property);
//   "focus frame: with the frame shown, every control of the window keeps its place, its size and its size hint, and
//    each control that Tab gives the focus keeps its own pixels (the frame is drawn round it; Fusion's own focus box,
//    drawn in a button, a tick box and a round button after a key, is gone): one frame in the window" (no size hint
//    or Fusion here);
//   "focus frame: a button at the right edge of a scroll area's view, with no room for the frame there, has its
//    frame's line at the view's edge, and the three other sides as everywhere (a table's first row and a button at
//    the edge of a page had no line there)" (the area keeps the ring's reach as room, S2's rule);
//   "focus frame: while a dialog of the window is active, the window behind shows no frame; the dialog shows none
//    before a key is pressed in it (a window that the app opens shows the frame from its first key), and after Tab in
//    it its button with the focus has the frame; the first window active again, its frame is back" (the app's dialogs
//    are in its page; another window's press is told through the event "pointer-pressed");
//   "focus frame: with the frame on a control, a notch of the mouse wheel on a drop-down list gives the list the focus
//    and no frame (the wheel moves the focus with no mouse button down: the frame went to the list), also while
//    nothing has the focus, and Tab then shows the frame again; a notch on the page, where no control takes it,
//    scrolls the page and the frame stays on its control, the focus that the code moves after it has the frame, and
//    Tab pressed at once after it too" (the wheel gives no control the focus in a page);
//   "focus frame: its code does not run for the events of controls that it does not watch (900 plain events, mouse
//    moves and paints, with the mouse in use and with the frame shown): it is no event filter on the application"
//   (its code is two listeners of the page's own, for keys and presses).

import { afterAll, beforeAll, expect, test } from "vitest";
import { createRawSnippet } from "svelte";
import { render } from "@testing-library/svelte";
import { commands, page, userEvent } from "vitest/browser";
import Button from "../../../src/lib/ui/Button.svelte";
import Select from "../../../src/lib/ui/Select.svelte";
import { focusRing, guideShows, keysInUse, moveFocusOff, ringStats } from "../../../src/lib/api/focus-ring";
import { tellAll } from "../../../src/lib/api/events";
import { standIn, standInOff } from "../../../src/lib/api/mock";
import { contrast } from "../../theme/colour";
import { apart, computed, drawn, hexOf, nextFrame, windowColour } from "../drawn";
import { timeLimit } from "../../kit/time";
import NestedDialogs from "../../kit/NestedDialogs.svelte";
import type { Rgba } from "../../theme/colour";
import { screenCode } from "../../../src/screens/main/screens";
import Find from "../../../src/screens/find/Window.svelte";
import History from "../../../src/screens/history/Window.svelte";
import Others from "../../../src/screens/others/Window.svelte";
import Results from "../../../src/screens/results/Window.svelte";
import Sources from "../../../src/screens/sources/Window.svelte";
import Wait from "../../../src/screens/wait/Window.svelte";
import { Stand } from "../../devices/stand";
import { FEATURES } from "../../eq/fixture";
import { FindStand } from "../../find/stand";
import { allBack, eqWindow } from "../../guide-eq/laid";
import { HistoryStand } from "../../history/stand";
import { HISTORY, OTHERS, RUN } from "../../others/seen";
import { OthersStand } from "../../others/stand";
import { SourcesStand } from "../../sources/stand";
import { Rust, settings as settingsPage } from "../../settings/fixture";
import { STATES } from "../../tracer/stand";
import { WORDS } from "../../wait/words";
import { at as screenAt } from "../devices/screen";
import { closed, guide, openWindow, still } from "../others/laid";
import { open as openTracer, tenth } from "../tracer/open";

const LOOKS = ["light", "dark"] as const;
type Look = (typeof LOOKS)[number];
type Seen = Record<string, unknown>;

const words = (text: string) => createRawSnippet(() => ({ render: () => `<span>${text}</span>` }));
let stopRing: () => void;

beforeAll(() => {
  // (the app's channel stood in for first: the ring's rules listen to the other windows as they start)
  standIn({});
  stopRing = focusRing();
});
afterAll(() => {
  stopRing();
  standInOff();
});

// ---------------------------------------------------------------- the window

interface Win {
  win: HTMLElement;
  [name: string]: HTMLElement;
}

const WINDOW_CSS = `
  #win { position: fixed; left: 0; top: 0; width: 560px; height: 640px; display: flex; flex-direction: column;
    background: var(--bg); line-height: 20px; overflow: hidden; }
  #win .top { display: flex; align-items: center; gap: 12px; height: 48px; padding: 0 12px; flex: none; }
  #win .area { flex: 1; overflow: auto; }
  #win .card { display: flex; flex-direction: column; align-items: flex-start; gap: 8px; padding: 12px; }
  #win .row { display: flex; gap: 8px; flex-wrap: nowrap; align-items: center; }
  #win .row .btn { width: 96px; }
  #win .row .btn.icon-only { width: 32px; }
  #win .list { height: 110px; overflow: auto; align-self: stretch; }
  #win .list > div { display: flex; align-items: center; justify-content: space-between; height: 40px; padding: 0 8px; }
  #win .edge-row { display: flex; justify-content: flex-end; }
  #win .low .btn { width: 140px; }
  #win input[type=range] { width: 160px; }
  #win .textbox { width: 200px; }
`;

/** The window as the app's (test_focus_frame.py's build()), its parts by name. */
function build(): Win {
  if (!document.getElementById("ring-css")) {
    const style = document.createElement("style");
    style.id = "ring-css";
    style.textContent = WINDOW_CSS;
    document.head.append(style);
  }
  const win = document.createElement("div");
  win.id = "win";
  win.innerHTML = `
    <div class="top">
      <button class="btn" data-n="top">Help</button>
      <span data-n="label">A label: a click here moves no focus</span>
    </div>
    <div class="area ring-room" data-n="area">
      <div class="card">
        <p class="card-title" style="margin: 0; height: 20px">A card</p>
        <div class="row">
          <button class="btn accent" data-n="accent">Calculate</button>
          <button class="btn" data-n="push">Find</button>
          <button class="btn icon-only quiet" data-n="x" aria-label="Remove">✕</button>
          <button class="btn" data-n="more">Queue</button>
        </div>
        <label class="check"><input type="checkbox" data-n="tick">Tick box</label>
        <label class="radio"><input type="radio" name="r" data-n="round1" checked>One</label>
        <label class="radio"><input type="radio" name="r" data-n="round2">Two</label>
        <span data-n="combo-place"></span>
        <input type="range" class="slider" data-n="slider">
        <input type="range" class="slider" data-n="own" data-own-focus>
        <input type="text" class="textbox" data-n="edit" value="a text box">
        <div class="list" data-n="list">
          ${Array.from({ length: 8 }, (_, i) => `<div><span>Row ${i}</span><button class="btn" data-n="row${i}">Use</button></div>`).join("")}
        </div>
      </div>
      <div class="edge-row"><button class="btn" data-n="edge">At the edge</button></div>
      <div class="low card">
        ${Array.from({ length: 10 }, (_, i) => `<button class="btn" data-n="low${i}">Lower button ${i}</button>`).join("")}
        <span data-n="menu-place"></span>
      </div>
    </div>`;
  document.body.append(win);
  const w: Win = { win };
  for (const el of win.querySelectorAll<HTMLElement>("[data-n]")) w[el.dataset.n!] = el;
  render(Select<string>, {
    target: w["combo-place"],
    props: { items: [{ value: "1", text: "One" }, { value: "2", text: "Two" }], value: "1", name: "A list", width: 160 },
  });
  w.combo = win.querySelector<HTMLElement>("[role='combobox']")!;
  const menu = render(Button, {
    target: w["menu-place"],
    props: {
      children: words("Use on device"),
      menu: [
        { text: "An item", onclick: () => w.top.focus() },
        { text: "Another item", onclick: () => {} },
      ],
    },
  });
  w.menuButton = menu.getByRole("button", { name: "Use on device" });
  return w;
}

function teardown(w: Win): void {
  w.win.remove();
  document.querySelectorAll("[data-n='menu-place'], .menu, .select-list").forEach((el) => el.remove());
}

// ---------------------------------------------------------------- what shows

/** The ring's two colours in this look, as drawn on the window. */
function colours(): { outer: Rgba; inner: Rgba } {
  const under = hexOf(drawn(windowColour()));
  return { outer: drawn(computed("var(--focus-outer)"), under), inner: drawn(computed("var(--focus-inner)"), under) };
}

type Picture = { at: (x: number, y: number) => Rgba; w: number; h: number };

/** The window's picture as Edge drew it, read once (a whole-window comparison reads every pixel). */
async function picture(): Promise<Picture> {
  await nextFrame();
  await nextFrame();
  const img = new Image();
  img.src = `data:image/png;base64,${await commands.picture("#win")}`;
  await img.decode();
  const [w, h] = [img.naturalWidth, img.naturalHeight];
  const c = document.createElement("canvas");
  c.width = w;
  c.height = h;
  const g = c.getContext("2d", { willReadFrequently: true })!;
  g.drawImage(img, 0, 0);
  const data = g.getImageData(0, 0, w, h).data;
  const at = (x: number, y: number): Rgba => {
    const i = (y * w + x) * 4;
    return { r: data[i] / 255, g: data[i + 1] / 255, b: data[i + 2] / 255, a: 1 };
  };
  return { at, w, h };
}

function box(el: Element) {
  const r = el.getBoundingClientRect();
  const left = Math.round(r.left);
  const top = Math.round(r.top);
  const right = Math.round(r.right) - 1;
  const bottom = Math.round(r.bottom) - 1;
  return { left, top, right, bottom, cx: Math.round((r.left + r.right) / 2), cy: Math.round((r.top + r.bottom) / 2) };
}

/** The colours where a ring has its lines at the middle of each side of `el`, from 3 px out to 1 px out: left, top,
 * right, bottom. */
function sides(el: Element, p: Picture): Rgba[][] {
  const b = box(el);
  const at = (x: number, y: number) => (x >= 0 && y >= 0 && x < p.w && y < p.h ? p.at(x, y) : { r: -1, g: -1, b: -1, a: 1 });
  return [
    [at(b.left - 3, b.cy), at(b.left - 2, b.cy), at(b.left - 1, b.cy)],
    [at(b.cx, b.top - 3), at(b.cx, b.top - 2), at(b.cx, b.top - 1)],
    [at(b.right + 3, b.cy), at(b.right + 2, b.cy), at(b.right + 1, b.cy)],
    [at(b.cx, b.bottom + 3), at(b.cx, b.bottom + 2), at(b.cx, b.bottom + 1)],
  ];
}

const like = (a: Rgba, b: Rgba, most = 2) => apart(a, b) <= most;
const ringLines = (side: Rgba[], most = 2) => {
  const c = colours();
  return like(side[0], c.outer, most) && like(side[1], c.outer, most) && like(side[2], c.inner, most);
};
/** The ring's lines on each side of `el`. At the tip of a round end (a pill's left and right) a line's colour may be 12
 * off: without a graphics card Edge smooths the curve there by 10. The ring's two colours are over 200 apart, so a line
 * in the wrong place or colour is still seen; the straight sides keep 2. */
const ringOn = (el: Element, p: Picture): boolean[] => {
  const pill = parseFloat(getComputedStyle(el).borderTopLeftRadius) * 2 >= el.getBoundingClientRect().height;
  return sides(el, p).map((side, i) => ringLines(side, pill && i % 2 === 0 ? 12 : 2));
};

/** The elements of the window that show a ring now. */
function rings(within = "#win *, dialog *"): Element[] {
  return [...document.querySelectorAll(within)].filter((el) => {
    const s = getComputedStyle(el);
    const after = getComputedStyle(el, "::after");
    // (a flush tab's ring is its ::after; a drop-down's chevron is one too, drawn with borders)
    return (s.outlineStyle !== "none" && s.outlineWidth !== "0px") || (el.matches(".flush-tab") && after.content !== "none" && after.borderTopStyle === "solid");
  });
}

/** Does the ring show on `el`, and on nothing else (as the page's style says: where its pixels go is read from the
 * window's picture by drawn())? */
async function framed(el: Element): Promise<boolean> {
  await nextFrame();
  return rings().length === 1 && rings()[0] === el;
}

/** The ring on `el` as drawn: its two lines on its four sides in the window's picture, and on nothing else. */
async function drawn2(el: Element): Promise<boolean> {
  const p = await picture();
  return ringOn(el, p).every(Boolean) && rings().length === 1 && rings()[0] === el;
}

/** No ring anywhere, and none drawn round `el`. */
async function none(el: Element): Promise<boolean> {
  await nextFrame();
  return rings().length === 0 && !ringOn(el, await picture()).some(Boolean);
}

function nameOf(w: Win, el: Element | null): string | null {
  if (!el || el === document.body) return null;
  return Object.entries(w).find(([, v]) => v === el)?.[0] ?? el.tagName.toLowerCase();
}

/** How many pixels differ between two pictures in a box (its corners left out: the ring goes round them). */
function differ(a: Picture, b: Picture, r?: { left: number; top: number; right: number; bottom: number }, corners = 0): number {
  const area = r ?? { left: 0, top: 0, right: a.w - 1, bottom: a.h - 1 };
  let n = 0;
  for (let y = area.top; y <= area.bottom; y++) {
    for (let x = area.left; x <= area.right; x++) {
      if (corners && Math.min(x - area.left, area.right - x) < corners && Math.min(y - area.top, area.bottom - y) < corners) continue;
      if (!like(a.at(x, y), b.at(x, y))) n++;
    }
  }
  return n;
}

const key = (k: string) => userEvent.keyboard(k);
const byCode = async (el: HTMLElement) => {
  el.focus();
  await nextFrame();
};

// ---------------------------------------------------------------- the run, once per look (many checks per page)

const seen: Record<Look, Seen> = { light: {}, dark: {} };

async function run(look: Look): Promise<Seen> {
  await commands.colorScheme(look);
  const w = build();
  const d: Seen = {};
  // (when the ring shows doesn't depend on the look: those checks run in light; what it draws runs in both)
  const full = look === "light";
  try {
    // ---- the start: a click (the mouse in use), then the focus put on a button by the code
    await userEvent.click(w.label);
    await byCode(w.top);
    const start = await picture();
    const places = () => Object.fromEntries(Object.entries(w).map(([k, el]) => [k, JSON.stringify(el.getBoundingClientRect())]));
    const before = places();
    d.start = { focus: nameOf(w, document.activeElement), noFrame: await none(w.top) };
    // ---- Tab: the accent button, a push button, a ✕ button
    const tabbed: Seen = {};
    for (const want of ["accent", "push", "x"]) {
      await key("{Tab}");
      const p = await picture();
      tabbed[want] = { focus: nameOf(w, document.activeElement), frame: await drawn2(w[want]), left: ringOn(w[want], p)[0] };
    }
    d.tab = tabbed;
    d.placesKept = JSON.stringify(places()) === JSON.stringify(before);
    d.framesInTheWindow = rings().length;
    // ---- a part that floats over the control with the frame (filled as a menu is): over its right half and the
    // frame's lines there
    const xb = box(w.x);
    const part = document.createElement("div");
    part.style.cssText =
      `position: absolute; z-index: 1; left: ${xb.cx}px; top: ${xb.top - 8}px; width: ${xb.right - xb.cx + 10}px; ` +
      `height: ${xb.bottom - xb.top + 17}px; background: var(--menu)`;
    w.win.append(part);
    const covered = await picture();
    const fill = drawn(computed("var(--menu)"), hexOf(drawn(windowColour())));
    const pb = box(part);
    let notThePart = 0;
    for (let y = pb.top; y <= pb.bottom; y++) for (let x = pb.left; x <= pb.right; x++) if (!like(covered.at(x, y), fill)) notThePart++;
    const xSides = sides(w.x, covered);
    d.covered = {
      focus: nameOf(w, document.activeElement),
      frame: await framed(w.x),
      freeSide: ringLines(xSides[0]),
      coveredSide: xSides[2].every((col) => like(col, fill)),
      framePixelsOnThePart: notThePart,
    };
    part.remove();
    if (full) {
      // ---- a click on a label (it takes no focus): the frame goes, and the picture is the one of the start
      const wasFramed = await framed(w.x);
      await userEvent.click(w.label);
      const after = await picture();
      d.clickOnALabel = { frameBefore: wasFramed, noFrame: await none(w.x), differentFromTheStart: differ(start, after) };
      // ---- a key on the control that a click gave the focus: the frame shows on it; a click on it takes it off
      await userEvent.click(w.x);
      await key(" ");
      d.aKeyAfterAClick = { focus: nameOf(w, document.activeElement), frame: await framed(w.x) };
      const framedX = await framed(w.x);
      await userEvent.click(w.x);
      d.clickOnTheFramedControl = { frameBefore: framedX, focus: nameOf(w, document.activeElement), noFrame: await none(w.x) };
      await key("{Shift}");
      await key("{Control>}c{/Control}");
      d.shiftAloneThenCtrlC = { noFrame: await none(w.x) };
      // ---- Shift+Tab; a click on another button: its focus and no frame; the code then moves the focus
      await key("{Shift>}{Tab}{/Shift}");
      d.shiftTab = { focus: nameOf(w, document.activeElement), frame: await framed(w.push) };
      const framedPush = await framed(w.push);
      await userEvent.click(w.accent);
      d.clickOnAnotherButton = { frameBefore: framedPush, focus: nameOf(w, document.activeElement), noFrame: await none(w.accent) };
      await byCode(w.push);
      d.codeMovesTheFocusMouseInUse = { focus: nameOf(w, document.activeElement), noFrame: await none(w.push) };
      // ---- with the keys in use, the ring follows the focus that the code moves; it goes when nothing has the focus
      await key("{Tab}");
      await byCode(w.accent);
      d.codeMovesTheFocusKeysInUse = { focus: nameOf(w, document.activeElement), frame: await framed(w.accent) };
      w.accent.blur();
      d.nothingHasTheFocus = { focus: nameOf(w, document.activeElement), noFrame: await none(w.accent) };
      // ---- an arrow key (round buttons), after a click
      await userEvent.click(w.round1);
      const byClick = await none(w.round1);
      await key("{ArrowDown}");
      d.arrowKey = { noFrameAfterTheClick: byClick, focus: nameOf(w, document.activeElement), frame: await framed(w.round2) };
      // ---- the other kinds that get the ring, and the two that don't
      const kinds: Seen = {};
      for (const k of ["tick", "combo", "slider", "own", "edit"]) {
        await byCode(w[k]);
        kinds[k] = { focus: nameOf(w, document.activeElement), frame: k === "own" || k === "edit" ? !(await none(w[k])) : await framed(w[k]), frames: rings().length };
      }
      const edit = await picture();
      const e = box(w.edit);
      (kinds.edit as Seen).itsOwnLine = like(edit.at(e.cx, e.bottom), drawn(computed("var(--accent)"), hexOf(drawn(windowColour()))));
      d.kinds = kinds;
    }
    // ---- the ring changes no pixel of the control itself (its rounded corners left out): each control reached with
    // Tab, against the window's picture with no keyboard focus
    (w.round2 as HTMLInputElement).checked = true;
    await userEvent.click(w.label);
    await byCode(w.top);
    const plain = await picture();
    const inside: Seen = {};
    for (let i = 0; i < 8; i++) {
      await key("{Tab}");
      const f = document.activeElement as HTMLElement;
      const radius = Math.ceil(parseFloat(getComputedStyle(f).borderTopLeftRadius) || 0);
      inside[nameOf(w, f) ?? "?"] = differ(plain, await picture(), box(f), Math.min(radius, 16));
    }
    d.pixelsChangedInTheControl = inside;
    // ---- in a list: the button of a row, and the list scrolled
    await byCode(w.row1);
    const inList: Seen = { frame: await drawn2(w.row1) };
    w.list.scrollTop += 1;
    inList.frameAfterTheScroll = await drawn2(w.row1);
    d.list = inList;
    // ---- in a scroll area: the ring goes with its control, and the area cuts it
    const area = w.area;
    await byCode(w.more);
    const sc: Seen = { frame: await drawn2(w.more) };
    const was = box(w.more).top;
    area.scrollTop = 23;
    sc.frameAfterAScroll = box(w.more).top === was - 23 && (await drawn2(w.more));
    const viewTop = Math.round(area.getBoundingClientRect().top);
    area.scrollTop += box(w.more).top - viewTop + 12;
    const cut = await picture();
    const b = box(w.more);
    const c = colours();
    let above = 0;
    for (let y = viewTop - 6; y < viewTop; y++) for (let x = b.left - 3; x <= b.right + 3; x++) if (!like(cut.at(x, y), start.at(x, y))) above++;
    sc.cutByTheView = {
      topOut: b.top === viewTop - 12,
      linesAtItsLeftInTheView: [3, 2, 1].map((k) => cut.at(b.left - k, viewTop + 6)).every((col, i) => like(col, i < 2 ? c.outer : c.inner)),
      pixelsAboveTheView: above,
    };
    area.scrollTop = 0;
    d.scrollArea = sc;
    // ---- at the right edge of the area's view: the ring's line at the view's edge
    await byCode(w.edge);
    w.edge.scrollIntoView({ block: "center" });
    const edgeP = await picture();
    const eb = box(w.edge);
    const view = area.getBoundingClientRect();
    const viewRight = Math.round(view.left + area.clientLeft + area.clientWidth) - 1;
    const all = sides(w.edge, edgeP);
    d.edge = {
      room: viewRight - eb.right,
      lineAtTheViewsEdge: [0, 1].every((k) => like(edgeP.at(viewRight - k, eb.cy), c.outer)),
      otherSides: [all[0], all[1], all[3]].every((side) => ringLines(side)),
    };
    area.scrollTop = 0;
    if (full) {
      // ---- the control gets wider, moves, hides, shows, goes
      const push = w.push;
      await byCode(push);
      const life: Seen = { frame: await framed(push) };
      push.style.width = `${push.offsetWidth + 40}px`;
      life.frameAfterItGotWider = await drawn2(push);
      const top0 = box(push).top;
      const row = push.parentElement!;
      row.style.marginTop = "17px";
      life.frameAfterItMoved = box(push).top === top0 + 17 && (await drawn2(push));
      moveFocusOff(push);
      push.hidden = true;
      const next = document.activeElement as HTMLElement;
      life.hidden = { wentTo: nameOf(w, next), oneFrameOnIt: next !== push && (await framed(next)) };
      push.hidden = false;
      await byCode(push);
      life.frameWhenItShowsAgain = await framed(push);
      moveFocusOff(push);
      push.remove();
      const then = document.activeElement as HTMLElement;
      life.deleted = { wentTo: nameOf(w, then), oneFrameOnIt: then !== push && (await framed(then)) };
      row.style.marginTop = "";
      d.life = life;
      // ---- a dialog open over the window: no ring in it before a key in it; after Tab its button has it; closed, the
      // window's ring is back
      await byCode(w.accent);
      const act: Seen = { frame: await framed(w.accent) };
      const dlg = document.createElement("dialog");
      dlg.setAttribute("aria-label", "A question");
      dlg.innerHTML = `<p>A question</p><button class="btn" data-n="ok">OK</button> <button class="btn" data-n="no">Cancel</button>`;
      document.body.append(dlg);
      dlg.showModal();
      await nextFrame();
      const ok = dlg.querySelector<HTMLElement>("[data-n='ok']")!;
      const no = dlg.querySelector<HTMLElement>("[data-n='no']")!;
      const inDialog = (el: Element) => {
        const s = getComputedStyle(el);
        return s.outlineStyle === "solid" && s.outlineWidth === "2px";
      };
      act.anotherWindow = {
        noFrameBehind: !inDialog(w.accent),
        noFrameInTheDialogBeforeAKey: [ok, no].includes(document.activeElement as HTMLElement) && !inDialog(ok) && !inDialog(no),
      };
      await key("{Tab}");
      (act.anotherWindow as Seen).frameAfterTabInIt = [ok, no].includes(document.activeElement as HTMLElement) && inDialog(document.activeElement!);
      dlg.close();
      dlg.remove();
      await nextFrame();
      act.activeAgain = { focus: nameOf(w, document.activeElement), frame: await framed(w.accent) };
      // (another window's press, told through the event: this window forgets that the keys were in use)
      tellAll("pointer-pressed", { from: "find" });
      await new Promise((r) => setTimeout(r, 0));
      act.afterAPressInAnotherWindow = { focus: nameOf(w, document.activeElement), noFrame: await none(w.accent), keys: keysInUse() };
      d.windows = act;
      // ---- a button's menu
      const mb = w.menuButton;
      const item = () => [...document.querySelectorAll<HTMLElement>(".menu .mi")].find((el) => el.textContent?.includes("An item"))!;
      const tabToMenuButton = async () => {
        await byCode(w.low9);
        await key("{Tab}");
        return { focus: nameOf(w, document.activeElement), frame: await framed(mb) };
      };
      const m: Seen = { tabToTheButton: await tabToMenuButton() };
      await key(" ");
      const shown1 = Boolean(document.querySelector(".menu"));
      await userEvent.click(item());
      m.aClickOnAnItem = { showed: shown1, focus: nameOf(w, document.activeElement), noFrame: await none(w.top) };
      const again = await tabToMenuButton();
      await key(" ");
      const shown2 = Boolean(document.querySelector(".menu"));
      await userEvent.click(w.label);
      m.aClickOutsideTheMenu = { frameBefore: again.frame, showed: shown2, focus: nameOf(w, document.activeElement), noFrame: await none(mb) };
      await userEvent.click(mb);
      const shown3 = Boolean(document.querySelector(".menu"));
      await key("{ArrowDown}");
      await key("{Enter}");
      m.keysInAMenuThatAClickOpened = { showed: shown3, focus: nameOf(w, document.activeElement), frame: await framed(w.top) };
      const again2 = await tabToMenuButton();
      await key(" ");
      const shown4 = Boolean(document.querySelector(".menu"));
      await key("{Escape}");
      m.escInTheMenu = { frameBefore: again2.frame, showed: shown4, focus: nameOf(w, document.activeElement), frame: await framed(mb) };
      d.menu = m;
      // ---- the mouse wheel: a notch on the page moves no focus; a notch on a drop-down moves none either
      area.scrollTop = 0;
      await userEvent.click(w.label);
      await byCode(w.combo);
      await key("{Tab}");
      const whl: Seen = { tab: { focus: nameOf(w, document.activeElement), frame: await framed(w.slider) } };
      const sliderTop = box(w.slider).top;
      const top1 = area.scrollTop;
      await userEvent.wheel(w.win.querySelector(".card")!, { delta: { y: 120 } });
      await nextFrame();
      const moved = area.scrollTop - top1;
      whl.aNotchOnThePage = { moved: moved > 0, focus: nameOf(w, document.activeElement), frameMovedWithIt: box(w.slider).top === sliderTop - moved && (await framed(w.slider)) };
      area.scrollTop = 0;
      await byCode(w.tick);
      whl.codeMovesTheFocusAfterIt = { focus: nameOf(w, document.activeElement), frame: await framed(w.tick) };
      await userEvent.wheel(w.combo, { delta: { y: 120 } });
      area.scrollTop = 0;
      whl.aNotchOnADropDown = { focus: nameOf(w, document.activeElement), frame: await framed(w.tick) };
      w.tick.blur();
      await userEvent.wheel(w.combo, { delta: { y: 120 } });
      area.scrollTop = 0;
      whl.aNotchOnTheListWhileNothingHasTheFocus = { focus: nameOf(w, document.activeElement), noFrame: rings().length === 0 };
      await byCode(w.tick);
      await key("{Tab}");
      const framedRound = await framed(w.round2);
      await userEvent.wheel(w.win.querySelector(".card")!, { delta: { y: 120 } });
      await key("{Tab}");
      whl.aNotchThenTabAtOnce = { frameBefore: framedRound, focus: nameOf(w, document.activeElement), frame: await framed(document.activeElement!) };
      area.scrollTop = 0;
      d.wheel = whl;
      // ---- the cost of one move of the focus, and what the ring's code runs on
      await key("{Tab}");
      const times: Seen = {};
      const move = (a: HTMLElement, b2: HTMLElement) => {
        const took: number[] = [];
        for (let i = 0; i < 200; i++) {
          const t0 = performance.now();
          const el = i % 2 ? b2 : a;
          el.focus();
          void getComputedStyle(el).outlineWidth;
          took.push(performance.now() - t0);
        }
        return took.sort((x, y) => x - y)[100];
      };
      times.inOneParent = move(w.accent, w.more);
      times.toAnotherParent = move(w.top, w.more);
      await userEvent.click(w.label);
      times.mouseInUse = move(w.accent, w.more);
      d.msForOneMove = times;
      const ran: Seen = {};
      const events = (n: number) => {
        for (let i = 0; i < n; i++) {
          w.label.dispatchEvent(new Event("user"));
          w.low5.dispatchEvent(new PointerEvent("pointermove", { clientX: 3 + (i % 5), clientY: 3 }));
          w.label.style.color = i % 2 ? "red" : "";
          void getComputedStyle(w.label).color;
        }
      };
      await byCode(w.accent);
      let calls = ringStats.calls;
      events(300);
      await userEvent.hover(w.label);
      await userEvent.hover(w.low5);
      ran.mouseInUse = ringStats.calls - calls;
      await key("{Tab}");
      ran.frameShownMeanwhile = await framed(document.activeElement!);
      calls = ringStats.calls;
      events(300);
      ran.keysInUse = ringStats.calls - calls;
      w.label.style.color = "";
      d.callsForOtherEvents = ran;
      // ---- the Guide (a stand-in layer): no ring while it shows; ended with Esc the control that gets the focus has it,
      // with a click none
      const guide: Seen = {};
      for (const how of ["Esc", "click"]) {
        await byCode(w.top);
        await key("{Tab}");
        const before2 = await framed(w.accent);
        guideShows(true);
        await key("{ArrowRight}"); // (the Guide's next step)
        const noneWhile = rings().length === 0;
        if (how === "Esc") await key("{Escape}");
        else await userEvent.click(w.label);
        guideShows(false);
        await byCode(w.accent);
        guide[how] = { before: before2, noneWhile, frame: how === "Esc" ? await framed(w.accent) : !(await none(w.accent)) };
      }
      d.guide = guide;
    }
    // ---- the theme changes while the ring shows: drawn again in the new colours
    await byCode(w.top);
    await key("{Tab}");
    const theirs = look === "light" ? "dark" : "light";
    await commands.colorScheme(theirs);
    const otherLook = await drawn2(w.accent);
    await commands.forcedColors(true);
    await nextFrame();
    const forced = getComputedStyle(w.accent);
    const contrastTheme = forced.outlineStyle === "solid" && forced.outlineWidth === "2px";
    await commands.forcedColors(false);
    await commands.colorScheme(look);
    d.themeChanges = { otherLook, contrastTheme, back: await drawn2(w.accent) };
  } finally {
    teardown(w);
  }
  return d;
}

beforeAll(async () => {
  for (const look of LOOKS) seen[look] = await run(look);
}, timeLimit(120_000));

function both(part: string): Record<Look, unknown> {
  return { light: seen.light[part], dark: seen.dark[part] };
}

const bothAre = (want: unknown) => ({ light: want, dark: want });

/** A check of when the ring shows (the same in each look): the light run's. */
const once = (part: string) => seen.light[part];

// ---------------------------------------------------------------- the checks

test(
  "focus frame: Tab shows the frame on the accent button, on a push button and on a ✕ button: a 2 px line in the " +
    "frame's outer colour and a 1 px line in its inner colour, on all four sides, light and dark (no button showed " +
    "clearly that it has the focus)",
  () => {
    const want = Object.fromEntries(["accent", "push", "x"].map((k) => [k, { focus: k, frame: true, left: true }]));
    expect(both("tab")).toEqual(bothAre(want));
  },
);

test(
  "focus frame: its outer line keeps 3:1 on a card and on the window, and its inner line 3:1 on the accent button " +
    "and against the outer line, light and dark (clear on the accent button too)",
  async () => {
    const low: string[] = [];
    for (const look of LOOKS) {
      await commands.colorScheme(look);
      await nextFrame();
      const under = hexOf(drawn(windowColour()));
      const c = (name: string) => drawn(computed(`var(${name})`), under);
      for (const [a, b] of [
        ["--focus-outer", "--card"],
        ["--focus-outer", "--bg"],
        ["--focus-inner", "--accent"],
        ["--focus-outer", "--focus-inner"],
      ]) {
        const ratio = contrast(c(a), c(b));
        if (ratio < 3) low.push(`${look}: ${a} on ${b} ${ratio.toFixed(2)}`);
      }
    }
    await commands.colorScheme("light");
    expect(low).toEqual([]);
  },
);

test("focus frame: the focus put on a button by the code, after a click, shows no frame", () => {
  expect(both("start")).toEqual(bothAre({ focus: "top", noFrame: true }));
});

test(
  "focus frame: a click takes the frame off (on a label that takes no focus: the window's picture is then, pixel " +
    "for pixel, the one before the keyboard was used; on the control with the frame), a click on a button gives it " +
    "the focus and no frame, the focus that the code moves after a click shows none, and Shift by itself or a key " +
    "with Ctrl (Ctrl+C) shows none",
  () => {
    const got = Object.fromEntries(
      ["clickOnALabel", "clickOnTheFramedControl", "clickOnAnotherButton", "codeMovesTheFocusMouseInUse", "shiftAloneThenCtrlC"].map((k) => [k, once(k)]),
    );
    expect(got).toEqual({
      clickOnALabel: { frameBefore: true, noFrame: true, differentFromTheStart: 0 },
      clickOnTheFramedControl: { frameBefore: true, focus: "x", noFrame: true },
      clickOnAnotherButton: { frameBefore: true, focus: "accent", noFrame: true },
      codeMovesTheFocusMouseInUse: { focus: "push", noFrame: true },
      shiftAloneThenCtrlC: { noFrame: true },
    });
  },
);

test(
  "focus frame: Shift+Tab and an arrow key that moves the focus (round buttons, after a click) show the frame; a " +
    "key pressed on a control that a click gave the focus (Space on a ✕ button) shows it there; with the keyboard in " +
    "use it follows the focus that the code moves, and it goes when nothing has the focus",
  () => {
    const got = Object.fromEntries(
      ["aKeyAfterAClick", "shiftTab", "arrowKey", "codeMovesTheFocusKeysInUse", "nothingHasTheFocus"].map((k) => [k, once(k)]),
    );
    expect(got).toEqual({
      aKeyAfterAClick: { focus: "x", frame: true },
      shiftTab: { focus: "push", frame: true },
      arrowKey: { noFrameAfterTheClick: true, focus: "round2", frame: true },
      codeMovesTheFocusKeysInUse: { focus: "accent", frame: true },
      nothingHasTheFocus: { focus: null, noFrame: true },
    });
  },
);

test(
  "focus frame: a tick box, a drop-down list and a slider get the frame too; a text box keeps its own focus style " +
    "(the accent's line round it) and gets none, and a control that draws its own keyboard focus (data-own-focus) " +
    "gets none",
  () => {
    expect(once("kinds")).toEqual({
      tick: { focus: "tick", frame: true, frames: 1 },
      combo: { focus: "combo", frame: true, frames: 1 },
      slider: { focus: "slider", frame: true, frames: 1 },
      own: { focus: "own", frame: false, frames: 0 },
      edit: { focus: "edit", frame: false, frames: 0, itsOwnLine: true },
    });
  },
);

test(
  "focus frame: with the frame shown, every control of the window keeps its place and its size, and each control " +
    "that Tab gives the focus keeps its own pixels (the frame is drawn round it): one frame in the window",
  () => {
    const want = Object.fromEntries(["accent", "push", "x", "more", "tick", "round2", "combo", "slider"].map((k) => [k, 0]));
    expect({ kept: both("placesKept"), inside: both("pixelsChangedInTheControl"), count: both("framesInTheWindow") }).toEqual({
      kept: bothAre(true),
      inside: bothAre(want),
      count: bothAre(1),
    });
  },
);

test(
  "focus frame: a part that floats over the control with the frame (as the graph over Make an EQ's page, a bubble " +
    "or the Guide) covers the frame: its lines show where the part leaves the control free, and none on the part; " +
    "light and dark",
  () => {
    expect(both("covered")).toEqual(bothAre({ focus: "x", frame: true, freeSide: true, coveredSide: true, framePixelsOnThePart: 0 }));
  },
);

test(
  "focus frame: the frame of a button in a list's row is in the list's view, and stays on its button when the list " +
    "scrolls (the view moves all that is in it)",
  () => {
    expect(both("list")).toEqual(bothAre({ frame: true, frameAfterTheScroll: true }));
  },
);

test(
  "focus frame: in a scroll area the frame is in the area's view: it moves with its control when the page scrolls, " +
    "and a control half out of the view has its frame cut with it (no pixel of it out of the view)",
  () => {
    expect(both("scrollArea")).toEqual(
      bothAre({ frame: true, frameAfterAScroll: true, cutByTheView: { topOut: true, linesAtItsLeftInTheView: true, pixelsAboveTheView: 0 } }),
    );
  },
);

test(
  "focus frame: a button at the right edge of a scroll area's view has its frame's line at the view's edge (the " +
    "area keeps the ring's reach as room), and the three other sides as everywhere",
  () => {
    expect(both("edge")).toEqual(bothAre({ room: 3, lineAtTheViewsEdge: true, otherSides: true }));
  },
);

test(
  "focus frame: the frame stays on a control that gets wider or moves; when the control hides or is deleted, the " +
    "frame goes to the control that gets the focus (none is left behind), and it is back on a control that shows " +
    "again with the focus",
  () => {
    expect(once("life")).toEqual({
      frame: true,
      frameAfterItGotWider: true,
      frameAfterItMoved: true,
      hidden: { wentTo: "x", oneFrameOnIt: true },
      frameWhenItShowsAgain: true,
      deleted: { wentTo: "x", oneFrameOnIt: true },
    });
  },
);

test(
  "focus frame: while a dialog of the window is open, the window behind shows no frame; the dialog shows none " +
    "before a key is pressed in it (a window that the app opens shows the frame from its first key), and after Tab " +
    "in it its button with the focus has the frame; the dialog closed, the window's frame is back; a press in " +
    "another window of the app takes it off",
  () => {
    expect(once("windows")).toEqual({
      frame: true,
      anotherWindow: { noFrameBehind: true, noFrameInTheDialogBeforeAKey: true, frameAfterTabInIt: true },
      activeAgain: { focus: "accent", frame: true },
      afterAPressInAnotherWindow: { focus: "accent", noFrame: true, keys: false },
    });
  },
);

/** A dialog opened from a dialog (G4a's Dialog in another's content), step by step: where the focus is, which controls
 * show a ring and which dialogs have the keys, each control named "<its dialog's title>: <its words>". */
async function nestedDialogs(): Promise<Seen> {
  const nameIn = (el: Element | null) =>
    el ? `${el.closest("dialog")?.getAttribute("aria-label") ?? "page"}: ${el.getAttribute("aria-label") ?? el.textContent?.trim()}` : null;
  const now = async () => {
    await nextFrame();
    return {
      focus: nameIn(document.activeElement),
      rings: rings().map(nameIn),
      keys: [...document.querySelectorAll("dialog[data-keys]")].map((d) => d.getAttribute("aria-label")),
    };
  };
  await userEvent.click(document.body);
  const shown = render(NestedDialogs);
  try {
    const out: Seen = { opened: await now() };
    await key("{Shift>}{Tab}{Tab}{/Shift}");
    out.shiftTabToAdd = await now();
    await key("{Enter}");
    out.enterOpensTheSecond = await now();
    await byCode(document.querySelector<HTMLElement>("dialog[aria-label='A problem'] .flush-tab")!);
    out.theCodeFocusesItsFlushTab = await now();
    await key("{Shift>}{Tab}{/Shift}");
    out.shiftTabInTheSecond = await now();
    await key("{Tab}");
    out.tabBackToTheFlushTab = await now();
    await key("{Escape}");
    // (a dialog's close event comes a task after it closes)
    await new Promise((r) => setTimeout(r, 0));
    out.escClosesTheSecond = await now();
    return out;
  } finally {
    shown.unmount();
  }
}

test(
  "focus frame: a dialog opened from a dialog (in its content, as a problem shown over Set up) shows no frame before " +
    "a key is pressed in it, though the keys were in use in the dialog it opened from, also on a tab with no padding " +
    "at its sides; after Shift+Tab in it its button with the focus has the frame, and so has that tab after Tab; " +
    "closed with Esc, the frame is back on the button that opened it",
  async () => {
    const both = ["Set up", "A problem"];
    expect(await nestedDialogs()).toEqual({
      opened: { focus: "Set up: Done", rings: [], keys: [] },
      shiftTabToAdd: { focus: "Set up: Add", rings: ["Set up: Add"], keys: ["Set up"] },
      enterOpensTheSecond: { focus: "A problem: OK", rings: [], keys: ["Set up"] },
      theCodeFocusesItsFlushTab: { focus: "A problem: Table", rings: [], keys: ["Set up"] },
      shiftTabInTheSecond: { focus: "A problem: Close", rings: ["A problem: Close"], keys: both },
      tabBackToTheFlushTab: { focus: "A problem: Table", rings: ["A problem: Table"], keys: both },
      escClosesTheSecond: { focus: "Set up: Add", rings: ["Set up: Add"], keys: ["Set up"] },
    });
  },
);

test(
  "focus frame: a button's menu opened with Space: a click on one of its items, which moves the focus as the app " +
    "does, leaves no frame, and a click outside the menu takes the frame off its button (a menu takes the clicks " +
    "itself and moves no focus: the frame stayed); a menu opened with a click and used with the keys (Down, Enter) " +
    "leaves the frame where the focus goes; after Esc the frame is on the button again",
  () => {
    expect(once("menu")).toEqual({
      tabToTheButton: { focus: "menuButton", frame: true },
      aClickOnAnItem: { showed: true, focus: "top", noFrame: true },
      aClickOutsideTheMenu: { frameBefore: true, showed: true, focus: null, noFrame: true },
      keysInAMenuThatAClickOpened: { showed: true, focus: "top", frame: true },
      escInTheMenu: { frameBefore: true, showed: true, focus: "menuButton", frame: true },
    });
  },
);

test(
  "focus frame: with the frame on a control, a notch of the mouse wheel on a drop-down list moves no focus and the " +
    "frame stays (the wheel gives no control the focus in the page), also while nothing has the focus; a notch on " +
    "the page, where no control takes it, scrolls the page and the frame stays on its control, the focus that the " +
    "code moves after it has the frame, and Tab pressed at once after it too",
  () => {
    expect(once("wheel")).toEqual({
      tab: { focus: "slider", frame: true },
      aNotchOnThePage: { moved: true, focus: "slider", frameMovedWithIt: true },
      codeMovesTheFocusAfterIt: { focus: "tick", frame: true },
      aNotchOnADropDown: { focus: "tick", frame: true },
      aNotchOnTheListWhileNothingHasTheFocus: { focus: null, noFrame: true },
      aNotchThenTabAtOnce: { frameBefore: true, focus: "combo", frame: true },
    });
  },
);

test(
  "focus frame: one move of the focus takes less than 1 ms with the frame (the median of 200 moves): in one " +
    "parent, to another parent (the frame goes from the window to a scroll area's view and back), and with the " +
    "mouse in use",
  () => {
    const limit = timeLimit(1);
    const times = once("msForOneMove") as Record<string, number>;
    const slow = Object.entries(times).filter(([, ms]) => !(ms >= 0 && ms < limit));
    expect({ slow, moves: Object.keys(times) }).toEqual({ slow: [], moves: ["inOneParent", "toAnotherParent", "mouseInUse"] });
  },
);

test(
  "focus frame: its code runs for no event but keys and presses (900 plain events, mouse moves and restyles, with " +
    "the mouse in use and with the frame shown): two listeners of the page's own, no watch of every event",
  () => {
    expect(once("callsForOtherEvents")).toEqual({ mouseInUse: 0, frameShownMeanwhile: true, keysInUse: 0 });
  },
);

test(
  "guide: while the Guide shows, the page under it has no focus frame (the Guide keeps the focus), also on its next " +
    "step; ended with Esc, the control of the page that gets the focus has the frame (the keyboard is in use); ended " +
    "with a click on its ✕, there is no frame",
  () => {
    expect(once("guide")).toEqual({
      Esc: { before: true, noneWhile: true, frame: true },
      click: { before: true, noneWhile: true, frame: false },
    });
  },
);

test("focus frame: drawn again in the theme's colours when Windows' look changes (light and dark, a contrast theme), the focus where it was", () => {
  expect(both("themeChanges")).toEqual(bothAre({ otherLook: true, contrastTheme: true, back: true }));
});

/** A row of tabs as a card's, with no padding at their sides (flush): two 20 px apart, then two 6 px apart, between
 * buttons. For each tab that Tab gives the focus: how far out its ring is (left, top, right, bottom), its three lines'
 * colours at its left and right, the pixels between those lines and the tab and how many changed, and how many of
 * the tab itself changed. */
async function flushTabs(): Promise<Seen> {
  const host = document.createElement("div");
  host.id = "win";
  host.style.cssText = "position: fixed; left: 0; top: 0; width: 560px; height: 200px; padding: 16px; background: var(--bg); line-height: 20px";
  const tab = (name: string) =>
    `<button class="flush-tab" data-n="${name}" style="width: 80px; height: 28px; padding: 0; border: 0; background: none; font: inherit; color: var(--ink)">${name}</button>`;
  host.innerHTML = `
    <div style="display: flex; align-items: center; gap: 20px; --tab-gap: 20px; height: 48px">
      <button class="btn" data-n="first" style="width: 80px">First</button>${tab("Automatic")}${tab("Manual")}
    </div>
    <div style="display: flex; align-items: center; gap: 6px; --tab-gap: 6px; height: 48px">${tab("Table")}${tab("Sliders")}
      <button class="btn" data-n="add" style="width: 96px; margin-left: 18px">Add filter</button>
    </div>`;
  document.body.append(host);
  const el = (n: string) => host.querySelector<HTMLElement>(`[data-n='${n}']`)!;
  try {
    await userEvent.click(host);
    await byCode(el("first"));
    const plain = await picture();
    const names = ["Automatic", "Manual", "Table", "Sliders"];
    const places = () => names.map((n) => JSON.stringify(el(n).getBoundingClientRect())).join();
    const before = places();
    const c = colours();
    const out: Seen = {};
    for (const name of names) {
      await key("{Tab}");
      const t = el(name);
      if (document.activeElement !== t) {
        out[name] = "Tab didn't get there";
        continue;
      }
      const p = await picture();
      const b = box(t);
      // (the ring's outermost line at the middle of each side: the first pixel of the outer colour, from 12 px out)
      const far = (dx: number, dy: number, x: number, y: number) => {
        for (let k = 12; k >= 1; k--) if (like(p.at(x + dx * k, y + dy * k), c.outer)) return k;
        return 0;
      };
      const [l, tp, r, bt] = [far(-1, 0, b.left, b.cy), far(0, -1, b.cx, b.top), far(1, 0, b.right, b.cy), far(0, 1, b.cx, b.bottom)];
      const lines = [
        [b.left - l, b.left - l + 1, b.left - l + 2],
        [b.right + r, b.right + r - 1, b.right + r - 2],
      ].every((xs) => xs.every((x, i) => like(p.at(x, b.cy), i < 2 ? c.outer : c.inner)));
      const between = [
        ...Array.from({ length: Math.max(0, l - 3) }, (_, i) => b.left - l + 3 + i),
        ...Array.from({ length: Math.max(0, r - 3) }, (_, i) => b.right + 1 + i),
      ];
      let inTab = 0;
      for (let y = b.top; y <= b.bottom; y++) {
        for (let x = b.left; x <= b.right; x++) {
          const corner = Math.min(x - b.left, b.right - x) < 4 && Math.min(y - b.top, b.bottom - y) < 4;
          if (!corner && !like(p.at(x, y), plain.at(x, y))) inTab++;
        }
      }
      out[name] = {
        out: [l, tp, r, bt],
        lines,
        between: between.length,
        changedBetween: between.filter((x) => !like(p.at(x, b.cy), plain.at(x, b.cy))).length,
        changedInTheTab: inTab,
      };
    }
    out.placesKept = places() === before;
    return out;
  } finally {
    host.remove();
  }
}

test(
  "focus frame: the frame of a tab with no padding at its sides is 8 px out at its left and right, with 5 clear " +
    "pixels between its lines and the tab, and 3 px out above and below; when the next tab of the row is 6 px away, " +
    "it is 4 px out at the two sides, 2 px from that tab; each tab keeps its place, its size and its pixels (3 px " +
    "out, the frame's lines touched the words of the tab)",
  async () => {
    const got: Record<string, Seen> = {};
    for (const look of LOOKS) {
      await commands.colorScheme(look);
      got[look] = await flushTabs();
    }
    await commands.colorScheme("light");
    const far = { out: [8, 3, 8, 3], lines: true, between: 10, changedBetween: 0, changedInTheTab: 0 };
    const near = { ...far, out: [4, 3, 4, 3], between: 2 };
    expect(got).toEqual(bothAre({ Automatic: far, Manual: far, Table: near, Sliders: near, placesKept: true }));
  },
);

// ---------------------------------------------------------------- the app's own windows

/** The controls that get the ring (theme\focus.css). */
const RINGED = "button, summary, [role='combobox']:not(input), [role='button']:not(input), input[type='checkbox'], input[type='radio'], input[type='range']";

/** Which sides of the ring round `el` are cut by a part that it is in, by the window, or lie under another part. */
function cutSides(el: HTMLElement): string[] {
  const own = el.getBoundingClientRect();
  const [x, y] = [el.matches(".flush-tab") ? -parseFloat(getComputedStyle(el, "::after").left) : 3, 3];
  const ring = { left: own.left - x, top: own.top - y, right: own.right + x, bottom: own.bottom + y };
  const cut = new Set<string>();
  const within = (name: string, r: { left: number; top: number; right: number; bottom: number }) => {
    if (ring.left < r.left - 0.5) cut.add(`left by ${name}`);
    if (ring.top < r.top - 0.5) cut.add(`top by ${name}`);
    if (ring.right > r.right + 0.5) cut.add(`right by ${name}`);
    if (ring.bottom > r.bottom + 0.5) cut.add(`bottom by ${name}`);
  };
  within("the window", { left: 0, top: 0, right: innerWidth, bottom: innerHeight });
  for (let up = el.parentElement; up && up !== document.body; up = up.parentElement) {
    const { display, overflow } = getComputedStyle(up);
    if (display === "inline" || overflow === "visible") continue;
    const r = up.getBoundingClientRect();
    const [left, top] = [r.left + up.clientLeft, r.top + up.clientTop];
    within(`${up.tagName.toLowerCase()}.${up.className}`, { left, top, right: left + up.clientWidth, bottom: top + up.clientHeight });
  }
  const [cx, cy] = [(own.left + own.right) / 2, (own.top + own.bottom) / 2];
  for (const [side, px, py] of [["left", ring.left + 1, cy], ["top", cx, ring.top + 1], ["right", ring.right - 1, cy], ["bottom", cx, ring.bottom - 1]] as const) {
    for (const over of document.elementsFromPoint(px, py)) {
      if (over.contains(el) || el.contains(over)) break;
      const { position, backgroundColor } = getComputedStyle(over);
      if (position !== "static" && backgroundColor !== "rgba(0, 0, 0, 0)") cut.add(`${side} under ${over.tagName.toLowerCase()}.${over.className}`);
    }
  }
  return [...cut];
}
/** Tab pressed through all of the window (or of the dialog over it): each control whose ring isn't as it must be, and
 * how many had one. Before the first key, none shows. */
async function tabbed(): Promise<{ faults: string[]; ringed: number }> {
  const faults: string[] = [];
  const seen = new Set<Element>();
  // (the tracer's canvas has a line of 1 px in no colour, for the contrast themes)
  const shown = () => rings("*").filter((el) => el.matches(".flush-tab") || getComputedStyle(el).outlineWidth === "2px");
  const part = document.querySelector("dialog[open]") ?? document;
  [...part.querySelectorAll<HTMLButtonElement>(RINGED)].find((el) => el.tabIndex >= 0 && !el.disabled && el.checkVisibility({ visibilityProperty: true }))!.focus();
  if (shown().length) faults.push("a ring before a key");
  let ringed = 0;
  for (;;) {
    await key("{Tab}");
    const el = document.activeElement as HTMLElement;
    if (el === document.body) continue;
    if (seen.has(el)) return { faults, ringed };
    seen.add(el);
    if (el.matches("[data-own-focus]")) continue;
    const gets = el.matches(RINGED);
    const now = shown();
    const cut = gets ? cutSides(el) : [];
    if (gets) ringed++;
    if (now.length !== Number(gets) || (gets && now[0] !== el) || cut.length) {
      faults.push(`${el.dataset.guide ?? (el.ariaLabel || el.textContent?.trim())}: ${now.length} rings, ${cut.join(", ")}`);
    }
  }
}

type Size = [number, number];
const historyWindow = (...size: Size) => openWindow(History, new HistoryStand({ entries: HISTORY, device: "Truthear GATe", shown: FEATURES }).handlers(), ...size);
const sourcesWindow = (...size: Size) => {
  const settings = { databases: { off: [], extra: ["https://mine.example.org/"], extra_off: [] }, library: { folders: ["D:\\Music", "E:\\Old"] } };
  return openWindow(Sources, new SourcesStand({ settings }).handlers(), ...size);
};
/** A dialog, opened by a click. */
const thenClick = (open: (...size: Size) => Promise<unknown>, button: string) => async (...size: Size) => {
  await open(...size);
  await userEvent.click(guide(button));
};
async function settingsScreen(width: number, height: number) {
  await page.viewport(width, height);
  standIn({ ...new Rust().handlers, help_hover: null }, { plugin: () => null });
  const host = document.createElement("div");
  host.style.cssText = "position: fixed; inset: 0";
  document.body.append(host);
  await settingsPage(host);
}

/** Each window with how it opens, at its usual size and at a small one, where its parts scroll. */
const WINDOWS: [string, (...size: Size) => Promise<unknown>, ...Size[]][] = [
  ["Make an EQ, a result", (...size) => eqWindow("result", { size }), [1200, 760], [965, 433]],
  ["Make an EQ, by hand", (...size) => eqWindow("manual", { size }), [1200, 760], [965, 433]],
  ["Devices", (...size) => screenAt("devices", new Stand(), size), [1077, 549], [680, 420]],
  ["Profiles", (...size) => screenAt("profiles", new Stand(), size), [1077, 549], [680, 420]],
  ["Settings", settingsScreen, [1077, 549], [680, 420]],
  ["All results", (...size) => openWindow(Results, { win_args: () => RUN as never, win_tell: null, win_close: null, help_hover: null }, ...size), [940, 720], [720, 480]],
  ["History", historyWindow, [760, 640], [620, 420]],
  ["Find", (...size) => openWindow(Find, new FindStand({}).handlers({ kind: "measurement" }), ...size), [900, 720], [680, 420]],
  ["Sources", sourcesWindow, [760, 820], [600, 480]],
  ["Other measurements", (...size) => openWindow(Others, new OthersStand({ found: () => OTHERS }).handlers(), ...size), [940, 860], [760, 500]],
  ["Adjust", thenClick((...size) => eqWindow("curves", { size }), "target-adjust"), [1200, 760], [680, 420]],
  ["the wait for a picture", (...size) => openWindow(Wait, { win_args: WORDS as never, win_close: null, wait_cancel: null }, ...size), [568, 360]],
  ["the tracer", (...size) => openTracer(tenth(STATES.opened), size), [1300, 820], [860, 520]],
  ["a question", thenClick(historyWindow, "history-clear"), [760, 640]],
  ["Add a database", thenClick(sourcesWindow, "sources-add-database"), [600, 480]],
];

test("each window of the app shows no ring before a key is pressed in it; then, from Tab to Tab, each button, tick box, drop-down list and slider has the ring, whole on its four sides, and a control of another type has none", { timeout: timeLimit(60_000) }, async () => {
  const seen: Record<string, unknown> = {};
  // (Edge can take longer than a screen's opener waits to read a screen's code for the first time)
  await Promise.all((["eq", "devices", "profiles", "settings"] as const).map((screen) => screenCode(screen)));
  try {
    for (const [name, open, ...sizes] of WINDOWS) {
      for (const size of sizes) {
        delete document.documentElement.dataset.keys;
        await open(...size);
        await still();
        const { faults, ringed } = await tabbed();
        seen[`${name}, ${size.join(" x ")}`] = [faults, ringed > 0];
        await allBack();
        await closed();
      }
    }
  } finally {
    standIn({});
  }
  expect(seen).toEqual(Object.fromEntries(Object.keys(seen).map((name) => [name, [[], true]])));
});
