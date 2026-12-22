// The slots of the main window's screens: each is made by its own unit, found when it is built (no list to edit).
//
//   Make an EQ   src\screens\eq\layout\Screen.svelte        (W4)
//   Devices      src\screens\main\devices\Screen.svelte     (W2)
//   Profiles     src\screens\main\profiles\Screen.svelte    (W2)
//   Settings     src\screens\main\settings\Screen.svelte    (W3)
//
// A screen gets { shell, shown }: the shell (shell.svelte.ts) and whether it is the screen shown. It is made the first
// time it is shown, with the window's whole area under the bars as its box, and stays behind the others after. Its own
// root takes the class "screen" (Window.svelte: the demos' space round it, scrolling up and down), or a layout of its
// own. Make an EQ says shell.eqReady() or shell.eqFailed(): until then "Opening Make an EQ…" shows over it.

import type { Component } from "svelte";
import type { Screen } from "../../lib/api/types/Screen.gen";
import type { Shell } from "./shell.svelte";

export interface ScreenProps {
  shell: Shell;
  shown: boolean;
}

export type Loader = () => Promise<{ default: Component<ScreenProps> }>;

const built = {
  ...import.meta.glob<{ default: Component<ScreenProps> }>("./{devices,profiles,settings}/Screen.svelte"),
  ...import.meta.glob<{ default: Component<ScreenProps> }>("../eq/layout/Screen.svelte"),
};

export function slotPath(screen: Screen): string {
  return screen === "eq" ? "../eq/layout/Screen.svelte" : `./${screen}/Screen.svelte`;
}

/** The code of a screen (null: not built yet). */
export async function screenCode(
  screen: Screen,
  from: Record<string, Loader> = built,
): Promise<Component<ScreenProps> | null> {
  const load = from[slotPath(screen)];
  return load ? (await load()).default : null;
}
