// What a demo shows over the page: lists, menus, windows, messages, a key's cap, a file's name, a kept graph.

import type { Component } from "svelte";
import type { MenuRow, NotePlace, ShownRows, ShownWindow } from "./index";
import { named } from "./measure";
import type { Point } from "./place";

export type What =
  | { kind: "list"; rows: readonly MenuRow[]; chosen: number; long: boolean; search?: string }
  | { kind: "menu"; rows: readonly (MenuRow | null)[] }
  | {
      kind: "window";
      part: Component<Record<string, unknown>>;
      props: Record<string, unknown>;
      title: string;
      width: number;
      height?: number;
    }
  | { kind: "note" | "key" | "file"; text: string }
  | { kind: "picture"; source: HTMLElement; page: HTMLElement | null };

/** Beside the control that it is near: the gap, and a message's side of it. */
export interface Beside {
  gap?: number;
  place?: NotePlace;
}

let next = 0;

export class Thing implements ShownRows, ShownWindow {
  readonly id = ++next;
  readonly what: What;
  /** the control it is near, and how: it is placed there again when the window is resized */
  readonly near: HTMLElement | null;
  readonly beside: Beside;
  el = $state.raw<HTMLElement | null>(null);
  /** where it is in the window; null: with the pointer (a key's cap, a file's name) */
  at = $state.raw<Point | null>(null);
  /** a list is as wide as its box, a window and a picture as wide as said */
  width = $state<number>();
  height = $state<number>();
  /** a window in a small one: no higher than this, with the card under it */
  most = $state<number>();
  /** a window with the card at its right */
  side = false;
  marked = $state(-1);
  /** a picture's own fitting (graph.ts) */
  fit: (() => void) | null = null;

  constructor(what: What, near: HTMLElement | null = null, beside: Beside = {}) {
    this.what = what;
    this.near = near;
    this.beside = beside;
  }

  row(i: number): HTMLElement | null {
    return this.el?.querySelector<HTMLElement>(`[data-row="${i}"]`) ?? null;
  }

  mark(i: number): void {
    this.marked = i;
  }

  named(name: string): HTMLElement | null {
    return this.el && named(name, this.el);
  }

  /** The window of the app that it shows, for the wheel. */
  get scrolls(): boolean {
    return this.what.kind === "window" || this.what.kind === "list";
  }
}
