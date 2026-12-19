// What Enter does in a window or a dialog (SH-WP-06): it presses the window's accent button, or nothing; never a
// button the page would pick by itself. A control with an Enter of its own keeps it: a focused button (Cancel, Undo),
// a link, a fold's title, a box being typed in (a search searches), an open list or menu (it chooses), a table that
// opens its chosen row. The keypad's Enter is the same key here.

import { on } from "svelte/events";
import { isShown, isTyping } from "./dom";

/** Roles that take Enter themselves: they are pressed by it, or typed in. */
const OWN_ENTER_ROLES = ["button", "tab", "link", "menuitem", "switch", "textbox"];

/** A control whose own default action is Enter's: a button, a link, a fold's title (a details' own summary: Enter
 * opens or closes it, as 1.7.17's fold button), a box being typed in. A list, a tick box or a drop-down with the
 * focus leaves it to the window, as Qt's do; an open list or menu, or a table that opens a row, uses its Enter in its
 * own handler (enterPresses runs after those). */
function takesEnter(el: Element | null): boolean {
  if (!(el instanceof HTMLElement)) return false;
  if (isTyping(el) || el instanceof HTMLSelectElement) return true;
  if (el instanceof HTMLButtonElement || el instanceof HTMLAnchorElement) return true;
  if (el instanceof HTMLInputElement && ["button", "submit", "reset"].includes(el.type)) return true;
  if (el.matches("details > summary:first-of-type")) return true;
  return OWN_ENTER_ROLES.includes(el.getAttribute("role") ?? "");
}

function pressable(b: HTMLElement | null | undefined): b is HTMLElement {
  if (!isShown(b)) return false;
  if (b instanceof HTMLButtonElement && b.disabled) return false;
  return b.getAttribute("aria-disabled") !== "true";
}

type Main = () => HTMLElement | null | undefined;

/** `use:enterPresses={() => mainButton}` on a window's root. In a dialog, `{ button, boxes: true }`: Enter in its
 * one-line box presses its main button too (Rename, Save: as Windows' dialogs do); a text area keeps its Enter. */
export function enterPresses(root: HTMLElement, main: Main | { button: Main; boxes?: boolean }) {
  let get = typeof main === "function" ? main : main.button;
  let boxes = typeof main === "function" ? false : Boolean(main.boxes);
  const keydown = (e: KeyboardEvent) => {
    if (e.key !== "Enter" || e.ctrlKey || e.altKey || e.metaKey || e.shiftKey || e.defaultPrevented) return;
    const focus = document.activeElement;
    const oneLineBox = focus instanceof HTMLInputElement && isTyping(focus);
    if (takesEnter(focus) && !(boxes && oneLineBox)) return;
    e.preventDefault();
    const b = get();
    if (pressable(b)) b.click();
  };
  // (Svelte's `on`, not addEventListener: the components' own keys (an open menu's or list's Enter, a table's) are
  // Svelte's delegated handlers, which run where the page is mounted, outside this root. A listener added here the
  // plain way runs before them, so their Enter pressed the window's button too; `on` runs them first, and an Enter
  // they used (stopped, or its default prevented) never comes here)
  const off = on(root, "keydown", keydown);
  return {
    update(next: Main | { button: Main; boxes?: boolean }) {
      get = typeof next === "function" ? next : next.button;
      boxes = typeof next === "function" ? false : Boolean(next.boxes);
    },
    destroy() {
      off();
    },
  };
}
