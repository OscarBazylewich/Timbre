// A menu's rows (demo J's menus): items, notes that can't be chosen, separators.

export interface MenuEntry {
  kind?: "item";
  text: string;
  onclick?: () => void;
  /** the default item, in semibold */
  strong?: boolean;
  /** an on/off item that is on: a tick at its right, in the accent's text colour */
  checked?: boolean;
  /** the menu stays open after it is chosen: one of several ticks that are set together */
  stays?: boolean;
  /** the chosen one of a group: a dot at its right */
  dot?: boolean;
  /** words at its right: a state ("active"), a hotkey */
  end?: string;
  danger?: boolean;
  disabled?: boolean;
  tip?: string;
  /** a submenu, opened by its row (a chevron at its right) */
  items?: MenuItem[];
}

export type MenuItem = MenuEntry | { kind: "note"; text: string } | { kind: "separator" };

/** Can the row be chosen (or open its submenu)? */
export function choosable(item: MenuItem): item is MenuEntry {
  return (item.kind ?? "item") === "item" && !(item as MenuEntry).disabled;
}

/** A point or a control a menu opens at. */
export type MenuAnchor = HTMLElement | { x: number; y: number };

/** Where a menu of size w × h opens: under its control (its left edge at the control's), over it when there is no
 * room below; a submenu at its row's right, or its left with no room; at a point below and right of it. Always
 * inside the window. */
export function placeMenu(
  at: { left: number; top: number; right: number; bottom: number },
  w: number,
  h: number,
  win: { w: number; h: number },
  side: "below" | "right",
): { x: number; y: number } {
  let x: number;
  let y: number;
  if (side === "right") {
    x = at.right + w <= win.w - 4 ? at.right - 2 : at.left - w + 2;
    y = at.top - 6;
    if (y + h > win.h - 4) y = win.h - 4 - h;
  } else {
    x = at.left;
    y = at.bottom + 2;
    if (y + h > win.h - 4 && at.top - 2 - h >= 4) y = at.top - 2 - h;
    else if (y + h > win.h - 4) y = win.h - 4 - h;
  }
  x = Math.max(4, Math.min(x, win.w - w - 4));
  y = Math.max(4, y);
  return { x, y };
}
