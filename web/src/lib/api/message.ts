// Where the main window's message goes (bubble.py's Messages.say, SH-MS-01): at the control you used last (the one
// with the focus, when it is a button, a drop-down, a box, a slider or a text area) if you used the keyboard or the
// mouse in the last minute, in any program (Windows' idle time, `app_idle_ms`: plan 6.2, I4 q12); else at the
// window's bottom middle. The bubble itself, its time, its Undo and Ctrl+Z are lib\ui's say().

import { isShown } from "../ui/dom";
import { closeBubble, say } from "../ui/bubbles.svelte";
import { call } from "./call";
import "./windows.gen";

/** A message goes near the control you used only if you used the keyboard or the mouse this recently (ms). */
export const RECENT_MS = 60000;

// (the kinds of control a message can point at: bubble.py's _focus_in. Not lists, tables, menus or the page itself)
const POINTABLE =
  "button, summary, select, textarea, input:not([type='hidden']), [role='button'], [role='combobox'], " +
  "[role='slider'], [role='spinbutton'], [role='checkbox'], [role='radio'], [role='switch'], [role='tab']";

/** The control a message can point at: the one with the focus, if it shows and is of those kinds. A control of a
 * dialog is another window's, as in 1.7.17, where each dialog is a window of its own. */
export function usedLast(): HTMLElement | null {
  const f = document.activeElement;
  if (!(f instanceof HTMLElement) || f === document.body || !isShown(f)) return null;
  return f.matches(POINTABLE) && !f.closest("[role='listbox'], [role='menu'], .menu, dialog") ? f : null;
}

export interface SayOptions {
  ms?: number | null;
  undo?: () => void;
  /** the control that the words are about, when it isn't the one with the focus any more (a box you have left) */
  anchor?: HTMLElement | null;
}

let latest = 0;

/** The message `words`, near `anchor` or the control you used last, or at the window's bottom, for at least `ms`
 * (lib\ui's messageMs: 6 s, 20 s with Undo, longer for long words; 0: until the next one); `undo`: what its Undo does.
 * A newer message wins over one still waiting for the idle time; empty words close it. */
export async function message(words: string, opts: SayOptions = {}): Promise<void> {
  const mine = ++latest;
  if (!words) {
    closeBubble("say");
    return;
  }
  const near = opts.anchor ?? usedLast();
  // (0 when Windows can't say, as winsys.idle_ms: the message then goes near the control)
  const idle = await call("app_idle_ms").catch(() => 0);
  if (mine !== latest) return;
  say(words, { ms: opts.ms, undo: opts.undo, anchor: idle < RECENT_MS ? near : null });
}
