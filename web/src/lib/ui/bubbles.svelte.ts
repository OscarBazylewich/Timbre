// Bubbles (bubble.py): a few words that point at a control, drawn over the window's controls. One of each kind per
// window (GH-B14):
// - tell(anchor, words): "do this first", at the button you clicked (none: the control with the focus), with ✕; a
//   click at a different place, Esc or a new one closes it.
// - showInfo(mark, words): an ⓘ's words, where its links work (InfoMark.svelte).
// - say(words, {ms, undo, anchor}): the main window's message, near a control or at the window's bottom, for
//   message.ts's time; Undo in it, and Ctrl+Z while it shows. (Which control it goes to is the main window's rule.)
// Their words go to a screen reader as an announcement, never an alert (an alert plays Windows' sound).

import { mount, tick } from "svelte";
import BubbleLayer from "./BubbleLayer.svelte";
import { anyPopupOpen, inPopup } from "./popups";
import { isTyping } from "./dom";
import { messageMs } from "./message";
import { plainText, type Words } from "./words";

export type BubbleKind = "tell" | "info" | "say";

/** How often a bubble follows its control while the window shows (ms). */
export const FOLLOW_MS = 150;

export class BubbleData {
  readonly kind: BubbleKind;
  words = $state<Words>("");
  anchor = $state<HTMLElement | null>(null);
  undo = $state<(() => void) | null>(null);
  links = $state<((key: string) => void) | null>(null);
  /** raised at each showing: the bubble is placed again */
  shown = $state(0);
  /** the bubble's element and its placing, set by Bubble.svelte */
  el: HTMLElement | null = null;
  place: (() => void) | null = null;
  /** how many times its size was measured (the slow part of placing it) */
  measured = 0;
  timer: ReturnType<typeof setTimeout> | undefined;

  constructor(kind: BubbleKind) {
    this.kind = kind;
  }

  get open(): boolean {
    return plainText(this.words) !== "";
  }
}

export const bubbles: Record<BubbleKind, BubbleData> = {
  tell: new BubbleData("tell"),
  info: new BubbleData("info"),
  say: new BubbleData("say"),
};

/** What a screen reader is told: the polite live region of BubbleLayer.svelte. */
export const announced = $state({ words: "" });

let layer: ReturnType<typeof mount> | null = null;
let layerHost: HTMLElement | null = null;

/** The bubbles' layer in this window's page (made once; App.svelte makes it at the start). */
export function bubbleLayer(): void {
  if (layer && layerHost?.isConnected) return;
  layerHost = document.createElement("div");
  layerHost.dataset.layer = "bubbles";
  document.body.append(layerHost);
  layer = mount(BubbleLayer, { target: layerHost });
}

// ---------------------------------------------------------------- following the control

let follow: ReturnType<typeof setInterval> | undefined;

function windowShows(): boolean {
  return document.visibilityState === "visible";
}

/** Is a bubble's follow timer running? (Only while one shows and the window isn't minimized or in the tray.) */
export function following(): boolean {
  return follow !== undefined;
}

function placeAll(): void {
  for (const b of Object.values(bubbles)) if (b.open) b.place?.();
}

function followNow(): void {
  const want = windowShows() && Object.values(bubbles).some((b) => b.open);
  if (want && follow === undefined) follow = setInterval(placeAll, FOLLOW_MS);
  if (!want && follow !== undefined) {
    clearInterval(follow);
    follow = undefined;
  }
}

let visibilityWatched = false;
function watchVisibility(): void {
  if (visibilityWatched) return;
  visibilityWatched = true;
  document.addEventListener("visibilitychange", () => {
    followNow();
    if (windowShows()) placeAll();
  });
  // (the page scrolls or the window resizes: placed at once, not only at the next turn of the timer)
  window.addEventListener("scroll", () => follow !== undefined && placeAll(), { capture: true, passive: true });
  window.addEventListener("resize", () => follow !== undefined && placeAll());
}

// ---------------------------------------------------------------- the watch that closes "do this first" and ⓘ

const watched = new Set<BubbleData>();
let listening = false;

/** Is the app-wide watch on? Only while a "do this first" or ⓘ bubble shows (GH-B16). */
export function watching(): boolean {
  return listening;
}

function press(e: Event): void {
  for (const b of [...watched]) {
    if (!b.el?.isConnected || b.el.hidden || !b.open) {
      forget(b);
      continue;
    }
    // (a press on the bubble: its ✕, its links, its words; a press in a menu, a list or a dialog is in another
    // window as far as the bubble goes)
    if (b.el.contains(e.target as Node) || inPopup(e.target)) continue;
    closeBubble(b.kind);
  }
}

function key(e: KeyboardEvent): void {
  if (e.key !== "Escape" || anyPopupOpen()) return; // (Esc goes to an open menu or list first; the bubble stays)
  const open = [...watched].filter((b) => b.open && b.el?.isConnected);
  if (!open.length) return;
  for (const b of open) closeBubble(b.kind);
  e.preventDefault();
  e.stopPropagation();
}

function watch(b: BubbleData): void {
  watched.add(b);
  if (!listening) {
    listening = true;
    document.addEventListener("pointerdown", press, true);
    window.addEventListener("keydown", key, true);
  }
}

function forget(b: BubbleData): void {
  watched.delete(b);
  if (listening && watched.size === 0) {
    listening = false;
    document.removeEventListener("pointerdown", press, true);
    window.removeEventListener("keydown", key, true);
  }
}

// ---------------------------------------------------------------- showing and closing

function show(kind: BubbleKind, words: Words, anchor: HTMLElement | null, undo: (() => void) | null, links: ((key: string) => void) | null) {
  bubbleLayer();
  watchVisibility();
  const b = bubbles[kind];
  clearTimeout(b.timer);
  b.words = words;
  b.anchor = anchor;
  b.undo = undo;
  b.links = links;
  b.shown += 1;
  announced.words = "";
  void tick().then(() => {
    announced.words = plainText(words);
  });
  followNow();
  return b;
}

/** The control a "do this first" goes to when the caller names none: the one with the focus, if any. */
function focusedControl(): HTMLElement | null {
  const f = document.activeElement;
  return f instanceof HTMLElement && f !== document.body && f.isConnected ? f : null;
}

/** "Do this first" at `anchor` (the button you clicked; null: the control with the focus). Closes on a click at a
 * different place, ✕, Esc or a new one. */
export function tell(anchor: HTMLElement | null, words: Words, links?: (key: string) => void): void {
  const at = anchor ?? focusedControl();
  if (!at) return;
  const b = show("tell", words, at, null, links ?? null);
  // (watched from the next turn: the click that opened it is over by then, GH-B09)
  setTimeout(() => b.open && watch(b), 0);
}

/** An ⓘ's words at the ⓘ. */
export function showInfo(mark: HTMLElement, words: Words, links?: (key: string) => void): void {
  if (!plainText(words)) return;
  const b = show("info", words, mark, null, links ?? null);
  setTimeout(() => b.open && watch(b), 0);
}

let undoKeys = false;
function ctrlZ(e: KeyboardEvent): void {
  if (!(e.ctrlKey && !e.altKey && !e.shiftKey && e.key.toLowerCase() === "z")) return;
  if (isTyping(document.activeElement)) return; // (a box being typed in undoes its own typing)
  if (undoMessage()) e.preventDefault();
}

/** The main window's message: `words` near `anchor` (null: the window's bottom middle) for messageMs's time; with
 * `undo`, Undo in it and Ctrl+Z while it shows. Empty words close it. */
export function say(words: string, opts: { ms?: number | null; undo?: () => void; anchor?: HTMLElement | null } = {}): void {
  if (!words) {
    closeBubble("say");
    return;
  }
  const b = show("say", words, opts.anchor ?? null, opts.undo ?? null, null);
  const ms = messageMs(words, opts.ms, Boolean(opts.undo));
  if (ms) b.timer = setTimeout(() => closeBubble("say"), ms);
  if (!undoKeys) {
    undoKeys = true;
    window.addEventListener("keydown", ctrlZ);
  }
}

/** The message's Undo, if it shows one: done, and the message closed. Returns whether there was one. */
export function undoMessage(): boolean {
  const b = bubbles.say;
  const fn = b.open ? b.undo : null;
  if (!fn) return false;
  closeBubble("say");
  fn();
  return true;
}

export function closeBubble(kind: BubbleKind): void {
  const b = bubbles[kind];
  clearTimeout(b.timer);
  b.words = "";
  b.anchor = null;
  b.undo = null;
  b.links = null;
  forget(b);
  followNow();
}

/** The words a bubble of a kind shows now ("" when closed). */
export function bubbleWords(kind: BubbleKind): string {
  return bubbles[kind].open ? plainText(bubbles[kind].words) : "";
}
