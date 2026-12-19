// What Enter does in a window or a dialog (SH-WP-06): it presses the window's accent button, or nothing; never a
// button the page would pick by itself. A focused button takes Enter itself (Cancel, Undo), and in a box being typed
// in, Enter is the box's own (a search searches). The keypad's Enter is the same key here.

import { isShown, isTyping } from "./dom";

/** Roles that take Enter themselves: they are pressed by it, or typed in. */
const OWN_ENTER_ROLES = ["button", "tab", "link", "menuitem", "switch", "textbox"];

/** A control that takes Enter itself: a button, a link, a box being typed in. A list, a tick box or a drop-down
 * with the focus leaves it to the window (an open list or menu takes its own Enter before the window sees it). */
function takesEnter(el: Element | null): boolean {
  if (!(el instanceof HTMLElement)) return false;
  if (isTyping(el) || el instanceof HTMLSelectElement) return true;
  if (el instanceof HTMLButtonElement || el instanceof HTMLAnchorElement) return true;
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
  root.addEventListener("keydown", keydown);
  return {
    update(next: Main | { button: Main; boxes?: boolean }) {
      get = typeof next === "function" ? next : next.button;
      boxes = typeof next === "function" ? false : Boolean(next.boxes);
    },
    destroy() {
      root.removeEventListener("keydown", keydown);
    },
  };
}
