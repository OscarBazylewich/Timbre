// What a demo shows over the page: lists, menus, windows, messages, a key's cap, a file's name, a kept graph.

import type { Component } from "svelte";
import type { MenuRow, ShownRows, ShownWindow } from "./index";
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

let next = 0;

export class Thing implements ShownRows, ShownWindow {
  readonly id = ++next;
  readonly what: What;
  el = $state.raw<HTMLElement | null>(null);
  /** where it is in the window; null: with the pointer (a key's cap, a file's name) */
  at = $state.raw<Point | null>(null);
  /** a list is as wide as its box, a window and a picture as wide as said */
  width = $state<number>();
  height = $state<number>();
  /** a window in a small one: no higher than this, with the card under it */
  most = $state<number>();
  marked = $state(-1);
  /** a picture's own fitting (graph.ts) */
  fit: (() => void) | null = null;

  constructor(what: What) {
    this.what = what;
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
