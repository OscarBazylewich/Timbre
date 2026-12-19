// What pops up over a window and takes its keys while open: a menu, a drop-down's list, a dialog. They are
// windows of their own in a desktop app; here they are parts of the page, so the page keeps their list: Esc goes to
// the one open last (a menu before a bubble: GH-B07), a press in one is not "a click elsewhere" for a bubble
// (GH-B08), and the one open last takes the mouse wheel.

const open: HTMLElement[] = [];

// (as Qt's pop-ups take the wheel: a turn of it outside the one open last scrolls nothing, so the part under a list or
// a menu can't move its control away from it. On the list itself the wheel scrolls the list)
function wheel(e: WheelEvent): void {
  const last = open.findLast((el) => el.isConnected);
  if (last && !(e.target instanceof Node && last.contains(e.target))) e.preventDefault();
}

/** `el` is open from now until the returned function is called. */
export function popupOpened(el: HTMLElement): () => void {
  // (not passive: the engine takes a wheel listener on the document as passive unless told, and ignores its
  // preventDefault)
  if (open.length === 0) document.addEventListener("wheel", wheel, { capture: true, passive: false });
  open.push(el);
  return () => {
    const i = open.lastIndexOf(el);
    if (i >= 0) open.splice(i, 1);
    if (open.length === 0) document.removeEventListener("wheel", wheel, { capture: true });
  };
}

/** Is any menu, list or dialog open? */
export function anyPopupOpen(): boolean {
  return open.some((el) => el.isConnected);
}

/** Is `node` inside an open menu, list or dialog? */
export function inPopup(node: EventTarget | null): boolean {
  return node instanceof Node && open.some((el) => el.isConnected && el.contains(node));
}

/** Show `el` in the page's top layer (above everything, never cut by the part it opens from), as a popover. */
export function showOnTop(el: HTMLElement): void {
  if (!el.isConnected) return;
  try {
    if (!el.matches(":popover-open")) el.showPopover?.();
  } catch {
    // (an engine without popovers, or one that can't parse :popover-open: jsdom in the page tests. Shown in place)
  }
}
