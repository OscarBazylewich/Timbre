// Where Make an EQ's parts go: each is made by its own unit, found when its file exists (no list to edit), and gets
// { eq } (eq.svelte.ts says what it offers). Until then the page shows its place, empty.
//
//   filters  Filters.svelte   (W5) in the Filters fold under the graphs, while an EQ is shown
//            Handles.svelte   (W5) over the EQ graph's plot, with an EQ or none: { eq, range, plot }, the dB of its top
//                             and bottom and its element (a place on it: scales.ts's across() and range)
//            Floating.svelte  (W5) over the page: "The graph while you edit"
//   method   Method.svelte    (W6) in Choose, under its title "EQ method"
//   result   Result.svelte    (W7) Your result
//   listen   Compare.svelte   (W8) at the end of Your result: Your EQs to compare
//            Bar.svelte       (W8) the bar at the window's bottom, shown once there are curves or an EQ
//   lib\guide\MakeEq.svelte   (W14) the Guide, over the page: it sets eq.guide
//
// All of them are made as the page opens and stay: a part in the tab that isn't in front is only hidden.

import type { Component } from "svelte";
import type { Range } from "../../../lib/graph/scales";
import type { MakeEq } from "./eq.svelte";

export interface PartProps {
  eq: MakeEq;
}
export interface HandlesProps extends PartProps {
  range: Range;
  plot: HTMLDivElement | undefined;
}

export const PARTS = {
  filters: "../filters/Filters.svelte",
  handles: "../filters/Handles.svelte",
  floating: "../filters/Floating.svelte",
  method: "../method/Method.svelte",
  result: "../result/Result.svelte",
  compare: "../listen/Compare.svelte",
  listen: "../listen/Bar.svelte",
  guide: "../../../lib/guide/MakeEq.svelte",
} as const;
export type PartName = keyof typeof PARTS;

/** A part's code, why it couldn't be loaded, or nothing yet. */
export type Part = { code: Component<HandlesProps> } | { error: unknown } | null;
export type Parts = Record<PartName, Part>;
export type PartLoaders = Record<string, () => Promise<{ default: Component<HandlesProps> }>>;

const built = import.meta.glob([
  "../filters/{Filters,Handles,Floating}.svelte",
  "../method/Method.svelte",
  "../result/Result.svelte",
  "../listen/{Bar,Compare}.svelte",
  "../../../lib/guide/MakeEq.svelte",
]) as PartLoaders;

/** The code of every part that is built, before the page shows: it appears whole. */
export async function loadParts(from: PartLoaders = built): Promise<Parts> {
  const load = async (path: string): Promise<Part> => {
    try {
      return path in from ? { code: (await from[path]()).default } : null;
    } catch (error) {
      return { error };
    }
  };
  const loaded = await Promise.all(Object.entries(PARTS).map(async ([name, path]) => [name, await load(path)]));
  return Object.fromEntries(loaded) as Parts;
}
