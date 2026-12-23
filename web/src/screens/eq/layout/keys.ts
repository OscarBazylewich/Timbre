// Make an EQ's keys: "/" opens Find for a measurement, Ctrl+V takes a picture into the tracer. Not in a box you type
// in (it types or pastes), under an open list, menu or dialog, nor before the page is whole.

import { anyPopupOpen, isTyping } from "../../../lib/ui";
import type { MakeEq } from "./eq.svelte";
import { pasted } from "./pictures.svelte";

/** The letter of a shortcut as Windows reads it: a layout without Latin letters gives the key's place. */
const isV = (e: KeyboardEvent) => e.key.toLowerCase() === "v" || (e.code === "KeyV" && !/^[a-z]$/i.test(e.key));

export function keyDown(eq: MakeEq, e: KeyboardEvent): void {
  if (!eq.ready || e.defaultPrevented || e.repeat || anyPopupOpen() || isTyping(document.activeElement)) return;
  if (e.key === "/" && !e.ctrlKey && !e.altKey && !e.metaKey) {
    e.preventDefault();
    void eq.find("measurement");
  } else if (isV(e) && e.ctrlKey && !e.altKey && !e.shiftKey) {
    e.preventDefault();
    void pasted(eq);
  }
}
