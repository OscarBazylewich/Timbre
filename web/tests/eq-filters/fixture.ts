// The filters editor, the handles and the floating graph on Make an EQ's page, with Rust stood in for: the stand-in of
// the page's own tests (tests\eq\fixture.ts), and Rust's rules for the editor's boxes (eqset::forms).

import { fireEvent, waitFor } from "@testing-library/svelte";
import { tick } from "svelte";
import type { EqFilter } from "../../src/lib/api/types/EqFilter.gen";
import type { AppState } from "../../src/lib/api/types/AppState.gen";
import type { FormArgs } from "../../src/lib/api/types/FormArgs.gen";
import type { Handlers } from "../../src/lib/api/mock";
import { settled } from "../../src/lib/forms/turns";
import { editingOf } from "../../src/screens/eq/filters/editing.svelte";
import Filters from "../../src/screens/eq/filters/Filters.svelte";
import Floating from "../../src/screens/eq/filters/Floating.svelte";
import Handles from "../../src/screens/eq/filters/Handles.svelte";
import { openEq, Studio } from "../eq/fixture";
import { giveParts } from "../eq/parts";

/** Demo I's ten filters. */
export const TEN: EqFilter[] = (
  [
    [69, -4.7, 0.57, "LSQ"],
    [119, 0.7, 0.78],
    [530, 2.8, 1.34],
    [1040, 0.7, 5.05],
    [2110, -0.5, 5.05],
    [2860, -2.4, 0.71],
    [4210, 2.7, 5.05],
    [6120, -1.1, 4.33],
    [7480, 1.3, 5.05],
    [9310, 4.8, 1.68, "HSQ"],
  ] as const
).map(([freq, gain, q, type = "PK"]) => ({ type, freq, gain, q, enabled: true }));

/** `n` filters over the whole range, some near each other. */
export const many = (n: number): EqFilter[] =>
  Array.from({ length: n }, (_, i) => ({
    type: "PK",
    freq: Math.round(25 * (18000 / 25) ** (i / Math.max(1, n - 1))),
    gain: Number((6 * Math.sin(i * 1.7)).toFixed(1)),
    q: 1 + (i % 5),
    enabled: i % 7 !== 6,
  }));

export const peak = (freq: number, gain: number, more: Partial<EqFilter> = {}): EqFilter => ({
  type: "PK",
  freq,
  gain,
  q: 1,
  enabled: true,
  ...more,
});

const LIMITS: Record<string, { min: number; max: number; unit?: string }> = {
  "edit.freq": { min: 20, max: 20000, unit: "Hz" },
  "edit.gain": { min: -36, max: 35, unit: "dB" },
  "edit.q": { min: 0.03, max: 27 },
};
const allowed = ({ min, max, unit }: { min: number; max: number; unit?: string }) =>
  `${min} to ${max}${unit ? ` ${unit}` : ""}`;

function read({ path, text }: FormArgs) {
  const limit = LIMITS[path!];
  const words = text!.trim().replace(",", ".");
  const v = words && Number.isFinite(Number(words)) ? Number(words) : null;
  return { limit, v, past: v !== null && (v < limit.min || v > limit.max) };
}

/** Rust's side of the editor's boxes. */
export const BOXES: Handlers = {
  form_typed: (a) => {
    const { limit, v, past } = read(a);
    if (v === null) return { do: "bad", words: "Enter a number" };
    return past ? { do: "bad", words: `Allowed: ${allowed(limit)}` } : { do: "use", value: v };
  },
  form_left: (a) => {
    const { limit, v, past } = read(a);
    if (v === null || !past) return { value: null, show: null, say: null };
    const to = Math.min(limit.max, Math.max(limit.min, v));
    return { value: to, show: String(to), say: `Adjusted to ${to} (allowed: ${allowed(limit)})` };
  },
};

export const PARTS = {
  filters: async () => ({ default: Filters }),
  handles: async () => ({ default: Handles }),
  floating: async () => ({ default: Floating }),
};

export interface Open {
  filters?: readonly EqFilter[] | null;
  target?: HTMLElement;
  app?: Partial<AppState>;
  studio?: Studio;
  /** the Filters fold open */
  open?: boolean;
  parts?: Parameters<typeof giveParts>[0];
}

/** What the stand-in answers: the page's commands and the boxes'. */
export const handlersOf = (studio: Studio, app: Partial<AppState> = {}): Handlers => ({ ...studio.handlers(app), ...BOXES });

export async function openFilters(standIn: (h: Handlers) => void, o: Open = {}) {
  giveParts({ ...PARTS, ...o.parts });
  const studio = o.studio ?? new Studio();
  standIn(handlersOf(studio, o.app));
  const w = await openEq({ target: o.target });
  const filters = o.filters === undefined ? TEN : o.filters;
  if (filters) {
    w.eq.showEq({ id: "1#1", filters });
    await waitFor(() => {
      if (!w.eq.numbers) throw new Error("no numbers yet");
    });
    await tick();
    if (o.open !== false) {
      (w.guide<HTMLDetailsElement>("filters-fold")!).open = true;
      await tick();
    }
  }
  const editing = editingOf(w.eq);
  /** The editor's control of a filter, by its number: at("gain", 2). */
  const at = <T extends HTMLElement = HTMLInputElement>(name: string, n: number) => w.guide<T>(`filter-${name}:${n}`)!;
  return {
    ...w,
    get eq() {
      return w.eq;
    },
    studio,
    editing,
    at,
    filters: () => w.eq.shown?.filters ?? [],
    value: (name: string, n: number) => at(name, n).value,
    handles: () => [...w.c.querySelectorAll<HTMLElement>("[data-handle]")],
    /** Typed into a box (its words replaced), and Rust's answer in. */
    async type(name: string, n: number, text: string) {
      const box = at(name, n);
      box.focus();
      await fireEvent.input(box, { target: { value: text } });
      await settled();
      await tick();
    },
    async enter(name: string, n: number) {
      await fireEvent.keyDown(at(name, n), { key: "Enter" });
      await settled();
      await tick();
    },
    async click(guide: string) {
      const el = w.guide(guide)!;
      el.focus();
      el.click();
      await tick();
    },
  };
}
export type Page = Awaited<ReturnType<typeof openFilters>>;
