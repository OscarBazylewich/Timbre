// The tracer's keys, as 1.7.17's: they act wherever the focus is but in a box you type in, a list or a menu. While a
// picture loads or the automatic read runs, only Ctrl+V does. A key whose control is on a tab shows that tab (Rust).

import { isTyping } from "../../lib/ui/dom";
import { anyPopupOpen } from "../../lib/ui/popups";
import type { Tracer } from "./tracer.svelte";

export const LARGER = 1.25;
export const SMALLER = 0.8;

const TOOLS = { t: "trace", d: "draw", e: "erase", h: "pan" } as const;
const ARROWS = { ArrowUp: "up", ArrowDown: "down", ArrowLeft: "left", ArrowRight: "right" } as const;

/** The key as Windows reads a shortcut's letter: the letter a layout with Latin letters gives, else the key's place. */
function keyOf(e: KeyboardEvent): string {
  if (/^[a-z]$/i.test(e.key)) return e.key.toLowerCase();
  const place = /^Key([A-Z])$/.exec(e.code);
  return place && e.key.length === 1 ? place[1].toLowerCase() : e.key;
}

function takesItsKeys(el: Element | null): boolean {
  return isTyping(el) || Boolean(el?.matches("select, [role='combobox'], [role='listbox']"));
}

export function keyDown(tracer: Tracer, e: KeyboardEvent): void {
  if (e.defaultPrevented || anyPopupOpen() || !tracer.state) return;
  const on = document.activeElement;
  const key = keyOf(e);
  const ctrl = e.ctrlKey && !e.altKey;
  const typing = takesItsKeys(on);
  const paste = ctrl && key === "v" && !typing;
  if (tracer.busy && !paste) return;
  if (typing) return;
  if (key === " ") {
    // (a button with the focus is pressed by it)
    if (on?.matches("button, summary, a[href], input")) return;
    e.preventDefault();
    if (!e.repeat) tracer.space = true;
    return;
  }
  if (ctrl && (key === "z" || key === "y")) {
    e.preventDefault();
    void tracer.go("trace_edit", { action: key === "y" || e.shiftKey ? "redo" : "undo", key: true });
    return;
  }
  if (paste) {
    e.preventDefault();
    if (!e.repeat) void tracer.go("trace_load", { from: "clipboard" });
    return;
  }
  if (e.ctrlKey || e.altKey || e.metaKey) return;
  if (key in ARROWS) {
    const arrow = ARROWS[key as keyof typeof ARROWS];
    const line = tracer.selected;
    if (!line || on?.matches("input[type='range'], input[type='radio'], [role='tab']")) return;
    e.preventDefault();
    if ((line[0] === "y") !== (arrow === "up" || arrow === "down")) return;
    void tracer.go("trace_line", { line, arrow, shift: e.shiftKey, zoom: tracer.view.s });
    return;
  }
  if (!tracer.hasPicture || !act(tracer, key)) return;
  e.preventDefault();
}

function act(tracer: Tracer, key: string): boolean {
  if (key in TOOLS) void tracer.go("trace_tool", { tool: TOOLS[key as keyof typeof TOOLS], key: true });
  else if (key === "a") void tracer.go("trace_auto", { key: true });
  else if (key === "s") void tracer.go("trace_edit", { action: "smooth", key: true });
  else if (key === "Delete" || key === "Backspace") void tracer.go("trace_edit", { action: "clear", key: true });
  else if (key === "f") tracer.view.fit();
  else if (key === "+" || key === "=") tracer.view.zoom(LARGER);
  else if (key === "-") tracer.view.zoom(SMALLER);
  else return false;
  return true;
}

export function keyUp(tracer: Tracer, e: KeyboardEvent): void {
  if (e.key === " ") tracer.space = false;
}
