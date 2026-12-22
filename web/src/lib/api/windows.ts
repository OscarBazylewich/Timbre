// Opening another window of the app from a page (plan 1.4 and 2.10).

import { call } from "./call";
import type { JsonValue } from "./types/JsonValue.gen";
import type { Opened } from "./types/Opened.gen";
import type { WindowLabel } from "./types/WindowLabel.gen";
import "./windows.gen";

let opening = 0;

// (listened to only while a window opens, before the page's other listeners)
function drop(e: KeyboardEvent): void {
  e.preventDefault();
  e.stopImmediatePropagation();
}

/** The window `label`, with what it starts with (its page reads it with win_args). It is made hidden and shows once
 * its page is ready; until then the keys typed in this page are dropped, as 1.7.17's windows that block the others
 * take the keyboard at once (S6's rule 13). */
export async function openWindow(label: WindowLabel, args?: JsonValue): Promise<Opened> {
  if (!opening++) window.addEventListener("keydown", drop, true);
  try {
    return await call("win_open", args === undefined ? { label } : { label, args });
  } finally {
    if (!--opening) window.removeEventListener("keydown", drop, true);
  }
}
