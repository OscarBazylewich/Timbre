// One page for every window: the window's label picks its screen. A window's screen is
// src\screens\<label>\Window.svelte, found when it is built (each W unit adds its own: no list here to edit).

import type { Component } from "svelte";
import NotBuilt from "./NotBuilt.svelte";

/** The app's windows, by the labels Rust makes them with (rust\app\src\windows.rs). */
export const WINDOWS = [
  "main",
  "find",
  "sources",
  "others",
  "results",
  "history",
  "adjust",
  "wait",
  "help",
  "tracer",
] as const;

export type WindowLabel = (typeof WINDOWS)[number];

type Loader = () => Promise<{ default: Component }>;

const built: Record<string, Loader> = import.meta.glob<{ default: Component }>("./screens/*/Window.svelte");

/** Where a window's screen is. */
export function screenPath(label: string): string {
  return `./screens/${label}/Window.svelte`;
}

export interface Screen {
  component: Component<Record<string, unknown>>;
  props: Record<string, unknown>;
}

/** The screen of the window labelled `label`: its own once built; the gallery of the components in a development
 * build only; else a line that says it isn't built yet. */
export async function screenFor(label: string, screens: Record<string, Loader> = built): Promise<Screen> {
  if (import.meta.env.DEV && label === "gallery") {
    const gallery = await import("./gallery/Gallery.svelte");
    return { component: gallery.default as Component<Record<string, unknown>>, props: {} };
  }
  const load = (WINDOWS as readonly string[]).includes(label) ? screens[screenPath(label)] : undefined;
  if (load) return { component: (await load()).default as Component<Record<string, unknown>>, props: {} };
  return { component: NotBuilt as Component<Record<string, unknown>>, props: { label } };
}
