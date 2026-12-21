// The focus ring's rules in a window (focus_frame.py's "only while the keyboard is in use", as spike S2 measured
// WebView2: spikes\S2-webview2\DECISION.md). The ring itself is theme\focus.css: the engine's :focus-visible on the
// control with the focus, while the keys are in use in its window. Here, which window that is:
// - a key (not a modifier alone, no Ctrl, Alt or Win chord) marks the window it was pressed in: the page
//   (html[data-keys]), or the dialog open over it (dialog[data-keys]: in 1.7.17 a dialog is a window of its own, which
//   shows no frame until a key in it);
// - any mouse press takes every mark off, in this page and, through the event "pointer-pressed", in the app's other
//   windows (1.7.17 forgets the keys of all its windows at a press in any of them); Rust tells every window of a press
//   on a title bar the same way;
// - a dialog loses its mark as it closes;
// - while the Guide shows (html[data-guide-shows]) no ring shows.
// Only the person's own keys and presses count (isTrusted), not ones that code sends.

import { isShown } from "../ui/dom";
import { on, tellAll } from "./events";
import "./kit-contract";

const MODIFIERS = new Set(["Shift", "Control", "Alt", "Meta", "AltGraph", "CapsLock", "NumLock", "ScrollLock", "OS"]);

/** How many times the ring's code ran: the tests check that it runs for keys and presses only. */
export const ringStats = { calls: 0 };

// (this page among the windows: its own press, told to every window, comes back to it too)
const me = `${Date.now().toString(36)}-${Math.random().toString(36).slice(2)}`;

function modal(d: HTMLDialogElement): boolean {
  try {
    return d.matches(":modal");
  } catch {
    return d.open && !d.classList.contains("inline"); // (an engine that can't read :modal: jsdom)
  }
}

/** The window a key is pressed in: the dialog open over the page, else the page. */
function windowOfKeys(): HTMLElement {
  const own = document.activeElement?.closest("dialog");
  if (own instanceof HTMLDialogElement && own.open && modal(own)) return own;
  const open = [...document.querySelectorAll("dialog")].filter((d) => d.open && modal(d));
  return open.at(-1) ?? document.documentElement;
}

function forgetKeys(): void {
  delete document.documentElement.dataset.keys;
  for (const d of document.querySelectorAll<HTMLElement>("dialog[data-keys]")) delete d.dataset.keys;
}

function keydown(e: KeyboardEvent): void {
  ringStats.calls++;
  if (!e.isTrusted || MODIFIERS.has(e.key) || e.ctrlKey || e.altKey || e.metaKey) return;
  windowOfKeys().dataset.keys = "";
}

function pointerdown(e: PointerEvent): void {
  ringStats.calls++;
  if (!e.isTrusted) return;
  forgetKeys();
  tellAll("pointer-pressed", { from: me });
}

function closed(e: Event): void {
  if (e.target instanceof HTMLDialogElement) delete e.target.dataset.keys;
}

let stop: (() => void) | null = null;

/** The ring's rules in this window (the page calls it once, as it starts); returns what takes them away. */
export function focusRing(): () => void {
  if (stop) return stop;
  window.addEventListener("keydown", keydown, true);
  document.addEventListener("pointerdown", pointerdown, true);
  document.addEventListener("close", closed, true);
  const off = on("pointer-pressed", (p) => {
    ringStats.calls++;
    if (p?.from !== me) forgetKeys();
  });
  stop = () => {
    window.removeEventListener("keydown", keydown, true);
    document.removeEventListener("pointerdown", pointerdown, true);
    document.removeEventListener("close", closed, true);
    off();
    forgetKeys();
    stop = null;
  };
  return stop;
}

/** Are the keys in use in the window the focus is in? */
export function keysInUse(): boolean {
  return "keys" in windowOfKeys().dataset;
}

/** The Guide shows (no ring on the page under it), or ended. Ended with a key, the control that gets the focus has
 * the ring; with a click, none: the press already took the mark off. */
export function guideShows(shows: boolean): void {
  if (shows) document.documentElement.dataset.guideShows = "";
  else delete document.documentElement.dataset.guideShows;
}

/** `use:dragRegion` on a title bar's empty part: a press there leaves the focus where it was, as on Windows' own
 * title bar (WebView2 hands the page the left press after Windows' move, and the focus went to the page's body: S2). */
export function dragRegion(node: HTMLElement) {
  const press = (e: MouseEvent) => {
    if (!(e.target instanceof Element) || !e.target.closest(FOCUSABLE)) e.preventDefault();
  };
  node.addEventListener("mousedown", press);
  return { destroy: () => node.removeEventListener("mousedown", press) };
}

const FOCUSABLE = "a[href], button, input, select, textarea, summary, [tabindex], [contenteditable='true']";

/** Can Tab reach `el`? */
function tabStop(el: Element): el is HTMLElement {
  if (!(el instanceof HTMLElement) || !el.matches(FOCUSABLE) || el.tabIndex < 0) return false;
  if ((el as HTMLButtonElement).disabled || el.closest("[inert]")) return false;
  return isShown(el) && !(el instanceof HTMLInputElement && el.type === "hidden");
}

/** The control Tab goes to after `el` (and all it holds), else the one before it: what gets the focus when `el`
 * goes. */
export function nextTabStop(el: Element): HTMLElement | null {
  const stops = [...document.querySelectorAll(FOCUSABLE)].filter((c) => tabStop(c) && !el.contains(c)) as HTMLElement[];
  const after = stops.find((c) => el.compareDocumentPosition(c) & Node.DOCUMENT_POSITION_FOLLOWING);
  return after ?? stops.filter((c) => el.compareDocumentPosition(c) & Node.DOCUMENT_POSITION_PRECEDING).at(-1) ?? null;
}

/** Before a control that has the focus (or holds it) hides or goes: the focus to `to`, else to the next control in
 * the Tab order. Qt does this itself; a browser leaves the focus on what hid, or on nothing (S2), so a screen that
 * hides the control with the focus calls this first, while the control still shows. */
export function moveFocusOff(el: Element, to?: HTMLElement | null): void {
  const f = document.activeElement;
  if (!(f instanceof HTMLElement) || !el.contains(f)) return;
  const next = to ?? nextTabStop(el);
  if (next) next.focus();
  else f.blur();
}
