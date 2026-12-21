// How the page names its controls (plan 1.5; tests\kit\conventions.ts checks a screen against these):
// - data-guide="<name>" on every control: the Guide finds a control by it, never by its words (inventory 4 §7). A
//   name is lowercase words joined by "-" ("calculate", "target-find", "use-on-device"); a control of a list or of a
//   setting adds its key after ":" ("box:best_fit.q_min", "filter-gain:3", "find-row:ab12cd34ef56"), so no two
//   controls of a window share a name. A fold's title is named by its fold, a tab by its row of tabs.
// - data-help="<key>" where the control has Help: F1 opens its entry, its tooltip is the key's line when it has none
//   of its own (GH-F08 to F12). The keys are Help's own ("eq_app", "#auto-on", "slot:target", "target_adjust.tilt"):
//   no spaces. F1 on a part without a key finds the nearest one around it.

export const GUIDE_ATTR = "data-guide";
export const HELP_ATTR = "data-help";

export const GUIDE_NAME = /^[a-z][a-z0-9]*(?:-[a-z0-9]+)*(?::\S+)?$/;
export const HELP_KEY = /^\S+$/;

/** A control's name for the Guide: `name`, and a list's or a setting's key after it. */
export function guideName(name: string, key?: string | number): string {
  return key === undefined ? name : `${name}:${key}`;
}

/** The Help key of `el` or of the nearest part around it that has one (F1's rule). */
export function helpKeyOf(el: Element | null): string | null {
  return el?.closest(`[${HELP_ATTR}]`)?.getAttribute(HELP_ATTR) ?? null;
}
