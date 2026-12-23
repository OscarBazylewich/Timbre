// The focus stays in sight (UI-RULES 30): what goes while it has the focus gives it back to the control that had it
// before, or, when that one is gone or off, to a neighbour that the opener names; never to the page itself, where the
// keys and a screen reader have nothing.

import { tick } from "svelte";

/** Can it have the focus: in the page, and not off? */
export const usable = (el: Element | null | undefined): el is HTMLElement =>
  el instanceof HTMLElement && el !== document.body && el.isConnected && !el.matches(":disabled");

/** Called as the page is about to be drawn again ($effect.pre): a control of `part` that goes with the focus gives it to
 * the one that `beside` names then. */
export function focusBeside(part: Element | null | undefined, beside: () => HTMLElement | null | undefined): void {
  if (!part?.contains(document.activeElement)) return;
  void tick().then(() => {
    if (document.activeElement === document.body) beside()?.focus({ preventScroll: true });
  });
}

/** What had the focus as each dialog opened. */
const openedFrom = new WeakMap<Element, Element | null>();
/** The dialog that has just gone, until its focus is given back. */
let going: HTMLDialogElement | null = null;

/** Where the focus was before `dialog`: of a dialog opened from one that is gone too, where that one's was. */
function before(dialog: Element): HTMLElement | null {
  const from = openedFrom.get(dialog);
  if (usable(from)) return from;
  const under = from?.closest("dialog");
  if (!under) return null;
  return under.open && usable(under) ? under : before(under);
}

/** Called as `dialog` is about to open. The function it gives is called as the dialog leaves the page: Svelte takes it
 * out before it is closed, so the engine gives the focus back to nothing. */
export function focusBack(dialog: HTMLDialogElement, beside?: () => void): () => void {
  const at = document.activeElement;
  // (one box right after another: the second is opened from where the first was)
  openedFrom.set(dialog, going && !usable(at) ? going : at);
  return () => {
    going = dialog;
    // (once the page is drawn: a control that goes, or comes on again, with the dialog has done so)
    void tick().then(() => {
      if (going === dialog) going = null;
      if (document.activeElement !== document.body) return;
      before(dialog)?.focus({ preventScroll: true });
      // (one that doesn't show takes no focus)
      if (document.activeElement === document.body) beside?.();
    });
  };
}
