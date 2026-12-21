// The tracer's window in the page's tests: its page opened over the stand-in, its controls by name, its keys.

import { fireEvent, render, waitFor } from "@testing-library/svelte";
import type { TraceState } from "../../src/lib/api/types/TraceState.gen";
import Window from "../../src/screens/tracer/Window.svelte";
import { STATES, Stand } from "./stand";

/** jsdom lays nothing out: the stage as a window of about its usual size has it. */
export function stageSize(): void {
  for (const [name, size] of [["clientWidth", 820], ["clientHeight", 600]] as const) {
    Object.defineProperty(HTMLElement.prototype, name, {
      configurable: true,
      get(this: HTMLElement) {
        return this.classList.contains("stage") ? size : 0;
      },
    });
  }
  // (the tests' pointers are events alone: there is none to keep)
  HTMLElement.prototype.setPointerCapture = () => {};
  // (jsdom draws nothing, and says so each time it is asked)
  HTMLCanvasElement.prototype.getContext = () => null;
}

/** The window's page opens over a session with this state. */
export async function open(state: TraceState = STATES.empty): Promise<{ stand: Stand; close: () => void }> {
  const stand = new Stand(state).install();
  const { unmount } = render(Window);
  await waitFor(() => {
    if (!document.querySelector(state.picture ? ".stage" : ".drop")) throw new Error("the window shows nothing yet");
  });
  // (the focus that the opening gives)
  await waitFor(() => {
    if (document.activeElement === document.body && !(state.busy && !state.picture)) throw new Error("no focus yet");
  });
  return { stand, close: unmount };
}

export function stage(): HTMLElement {
  const el = document.querySelector<HTMLElement>(".stage");
  if (!el) throw new Error("no picture shows");
  return el;
}

/** The button of this name that shows. */
export function button(name: string): HTMLButtonElement {
  const all = [...document.querySelectorAll("button")];
  const el = all.find((b) => (b.getAttribute("aria-label") ?? b.textContent?.trim()) === name);
  if (!el) throw new Error(`no button "${name}"`);
  return el;
}

/** A key pressed where the focus is. */
export async function key(k: string, more: KeyboardEventInit = {}): Promise<void> {
  await fireEvent.keyDown(document.activeElement ?? document.body, { key: k, code: /^[a-z]$/i.test(k) ? `Key${k.toUpperCase()}` : "", ...more });
}

/** You go to a control with Tab (`mouse`: with a press on it). */
export async function goTo(el: HTMLElement, mouse = false): Promise<void> {
  if (mouse) await fireEvent.pointerDown(el);
  else await key("Tab");
  el.focus();
}
