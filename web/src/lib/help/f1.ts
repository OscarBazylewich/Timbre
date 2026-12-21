// F1 in a window's page (S2's rule, S6's rule 8; GH-F01 to F05): Help at the entry of the setting under the pointer,
// else (no setting there, or its key has no entry) of the control with the focus, else at the page it shows, as
// 1.7.17's Window.help_here. And Rust is told each change of the setting under the pointer (help_hover), so F1 in
// another window can use it as 1.7.17 looks under the pointer anywhere in the app (Rust asks Windows which window is
// under the pointer, and leaves out one that waits).
//
// - F1 alone: not with Ctrl, Alt, Shift or Win, not a held key's repeat, not taken by a control first (a hotkey box
//   of Settings records F1 in its own keydown and stops it). No text of the app names the key (the owner's rule).
// - A window that blocks the others waits while Help is over it: from F1 until Rust's answer the page drops the keys
//   typed (S6's rule 13), as Rust takes the keyboard from it in that time.
// - One rule per page, however often it is put in (the window's screen and the page's start may both ask for it).

import { call } from "../api/call";
import { TAGGED, entryOfElement } from "./data";

/** The windows that make every other window wait while they are open (rust\app\src\rules.rs, Kind::Modal). */
export const BLOCKING: readonly string[] = ["find", "sources", "others", "results", "history", "wait"];

const IN = Symbol.for("autoeq-studio.f1");

type Marked = Window & { [IN]?: () => void };

/** F1's rule and the pointer's report in this page, for the window labelled `label`; gives the function that takes
 * them out again. */
export function f1Keys(label: string): () => void {
  const w = window as Marked;
  if (w[IN]) return () => {};
  // (the part with a Help key under the pointer: none when there is none, or the pointer left the page. No event
  // says that a part under a resting pointer was taken off the page: F1 looks)
  let under: Element | null = null;
  let told: string | null = null;
  let asking = 0;

  const tell = () => {
    const entry = entryOfElement(under);
    if (entry === told) return;
    told = entry;
    call("help_hover", entry ? { entry } : {}).catch(() => {});
  };
  const move = (e: PointerEvent) => {
    under = e.target instanceof Element ? e.target.closest(TAGGED) : null;
    tell();
  };
  const out = (e: PointerEvent) => {
    if (e.relatedTarget) return;
    under = null;
    tell();
  };
  // (listened first, in the capture phase: no other listener of the page sees a key dropped while Help is asked for)
  const drop = (e: KeyboardEvent) => {
    if (!asking) return;
    e.preventDefault();
    e.stopImmediatePropagation();
  };
  const key = (e: KeyboardEvent) => {
    if (e.key !== "F1" || e.ctrlKey || e.altKey || e.shiftKey || e.metaKey || e.repeat || e.defaultPrevented) return;
    e.preventDefault();
    if (!under?.isConnected) under = null;
    const entry = entryOfElement(under) ?? entryOfElement(document.activeElement);
    const waits = BLOCKING.includes(label);
    if (waits) asking++;
    call("help_open", entry ? { entry } : {})
      .catch(() => {})
      .finally(() => {
        if (waits) asking--;
      });
  };
  window.addEventListener("keydown", drop, true);
  window.addEventListener("keydown", key);
  document.addEventListener("pointermove", move);
  document.addEventListener("pointerout", out);
  const stop = () => {
    window.removeEventListener("keydown", drop, true);
    window.removeEventListener("keydown", key);
    document.removeEventListener("pointermove", move);
    document.removeEventListener("pointerout", out);
    delete w[IN];
  };
  w[IN] = stop;
  return stop;
}
