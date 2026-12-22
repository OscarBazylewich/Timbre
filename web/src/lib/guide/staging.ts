// What a step or a demo changes, and its way back (index.ts: "What puts things back").

import { fault } from "../api/faults";
import { Stopped } from "./clock";
import type { Staging, Undo, Where } from "./index";
import { shownOf } from "./measure";

/** The control that a demo names: the first that shows. */
export function one(where: Where): HTMLElement | null {
  if (typeof where === "function") return shownOf(where())[0] ?? null;
  if (where && !(where instanceof Element)) return shownOf(where.el)[0] ?? null;
  return shownOf(where as Element | null | undefined)[0] ?? null;
}

/** The words that a control shows: its text node (a drop-down lays every choice in its box and shows one). */
function wordsOf(control: Element): Text | null {
  const root = control.querySelector(".t.shown") ?? control;
  const all = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
  while (all.nextNode()) if (all.currentNode.nodeValue?.trim()) return all.currentNode as Text;
  return null;
}

export class Stage implements Staging {
  #undos: Undo[] = [];
  #ended = false;
  #back: Promise<void> | null = null;

  get ended(): boolean {
    return this.#ended;
  }

  /** Nothing more can be staged: the step is being left. */
  shut(): void {
    this.#ended = true;
  }

  undo(fn: Undo): void {
    if (this.#ended) throw new Stopped();
    this.#undos.push(fn);
  }

  stage<T>(get: () => T, put: (value: T) => void, value: T): void {
    const old = get();
    let staged = old;
    this.undo(() => {
      if (Object.is(get(), staged)) put(old);
    });
    try {
      put(value);
    } finally {
      staged = get();
    }
  }

  stageWords(control: Where, words: string): void {
    const el = one(control);
    const node = el && wordsOf(el);
    if (!node) return;
    this.stage<string | null>(
      () => node.nodeValue,
      (v) => (node.nodeValue = v),
      words,
    );
  }

  stageTicked(box: Where, on: boolean): void {
    const el = one(box);
    const input = el instanceof HTMLInputElement ? el : el?.querySelector("input");
    if (!input) return;
    if (input.type === "radio") return this.#stageRadio(input, on);
    this.stage(
      () => input.checked,
      (v) => (input.checked = v),
      on,
    );
  }

  /** What is staged is which button of the group is on: the browser turns the others off by itself. */
  #stageRadio(input: HTMLInputElement, on: boolean): void {
    const group = () =>
      input.name
        ? [...(input.getRootNode() as ParentNode).querySelectorAll<HTMLInputElement>("input[type=radio]")].filter(
            (r) => r.name === input.name && r.form === input.form,
          )
        : [input];
    const chosen = () => group().find((r) => r.checked) ?? null;
    this.stage<HTMLInputElement | null>(
      chosen,
      (v) => {
        for (const r of group()) r.checked = r === v;
      },
      on ? input : input.checked ? null : chosen(),
    );
  }

  stageValue(box: Where, value: string): void {
    const el = one(box);
    if (!(el instanceof HTMLInputElement || el instanceof HTMLTextAreaElement)) return;
    const slider = el instanceof HTMLInputElement && el.type === "range";
    // (a slider's filled part follows --v, which its component sets with its value)
    const filled = () => slider && el.style.setProperty("--v", `${part(el)}%`);
    const was = el.style.getPropertyValue("--v");
    this.stage(
      () => el.value,
      (v) => {
        el.value = v;
        if (was) filled();
      },
      value,
    );
  }

  /** Everything back, last first; nothing more can be staged. A promise when an undo needs one; `now`: none is waited
   * for (the window goes). */
  putBack(now = false): Promise<void> | void {
    this.#ended = true;
    if (this.#back && !now) return this.#back;
    while (this.#undos.length) {
      const fn = this.#undos.pop()!;
      try {
        const wait = fn();
        if (!(wait instanceof Promise)) continue;
        const done = wait.catch(failed);
        if (now) continue;
        this.#back = done.then(() => {
          this.#back = null;
          return this.putBack();
        });
        return this.#back;
      } catch (e) {
        failed(e);
      }
    }
  }
}

function part(el: HTMLInputElement): number {
  const [low, high] = [Number(el.min || 0), Number(el.max || 100)];
  return high > low ? ((Number(el.value) - low) / (high - low)) * 100 : 0;
}

function failed(e: unknown): void {
  if (!(e instanceof Stopped)) fault("The Guide couldn't put something back", e);
}

/** `fn` once `wait` is over: at once when there is nothing to wait for. */
export function after(wait: Promise<void> | void, fn: () => Promise<void> | void): Promise<void> | void {
  return wait instanceof Promise ? wait.then(fn) : fn();
}
