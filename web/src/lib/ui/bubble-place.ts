// Where a bubble goes (bubble.py's place): under its control's middle, over it when there is no room below,
// always inside the window; a message without a control at the window's bottom middle, over a bar there (data-foot).

/** The point's height (px). */
export const ARROW = 8;
/** The words wrap at this width (px). */
export const WORDS = 380;

export interface Box {
  left: number;
  top: number;
  width: number;
  height: number;
}

export interface Placed {
  /** the card's top-left corner */
  x: number;
  y: number;
  /** the point is above the card (the bubble under its control) */
  below: boolean;
  /** the point's middle, from the card's left; null without a control */
  point: number | null;
}

/** size: the card's own size (the point not counted); win: the window's inner size. */
export function placeBubble(anchor: Box | null, size: { w: number; h: number }, win: { w: number; h: number }): Placed {
  const { w } = size;
  if (anchor === null) {
    return { x: Math.max(8, Math.floor((win.w - w) / 2)), y: Math.max(8, win.h - size.h - 16), below: true, point: null };
  }
  const h = size.h + ARROW;
  const bottom = anchor.top + anchor.height;
  let y = bottom + 2;
  const below = !(y + h > win.h - 4 && anchor.top - 2 - h >= 4);
  if (!below) y = anchor.top - 2 - h;
  y = Math.max(4, Math.min(y, win.h - h - 4));
  const centre = anchor.left + anchor.width / 2;
  const x = Math.max(8, Math.min(Math.round(centre - w / 2), win.w - w - 8));
  const point = Math.max(16, Math.min(Math.round(centre - x), w - 16));
  return { x, y: below ? y + ARROW : y, below, point };
}
