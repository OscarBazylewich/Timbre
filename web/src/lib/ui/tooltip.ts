// Tooltips in the demos' look (demo J's .tip: the menus' colour, a thin line, small words), not the engine's own
// (its tooltips ignore the theme). `use:tip={words}` on any element. A screen reader reads the words as the
// element's description, unless they are its name already (a symbol-only button is named by its tooltip).

import { readerName } from "./words";

/** How long the pointer rests before the words show (ms), and the longest they stay. */
export const TIP_DELAY_MS = 500;
export const TIP_MAX_MS = 15000;

let box: HTMLDivElement | null = null;
let showing: HTMLElement | null = null;
let timer: ReturnType<typeof setTimeout> | undefined;
let hideTimer: ReturnType<typeof setTimeout> | undefined;

function tipBox(): HTMLDivElement {
  if (box?.isConnected) return box;
  box = document.createElement("div");
  box.className = "tip";
  box.setAttribute("popover", "manual");
  box.setAttribute("aria-hidden", "true");
  box.dataset.tooltip = "";
  document.body.append(box);
  return box;
}

/** The tooltip shown now: its words, or null. */
export function shownTip(): string | null {
  return showing && box && !box.hidden ? box.textContent : null;
}

export function hideTip(): void {
  clearTimeout(timer);
  clearTimeout(hideTimer);
  showing = null;
  if (box) {
    box.hidden = true;
    try {
      box.hidePopover?.();
    } catch {
      // (not shown as a popover: jsdom)
    }
  }
}

function show(node: HTMLElement, words: string, x: number, y: number): void {
  const b = tipBox();
  b.textContent = words;
  b.hidden = false;
  try {
    if (!b.matches(":popover-open")) b.showPopover?.();
  } catch {
    // (jsdom)
  }
  showing = node;
  // (under the pointer, as Windows puts it; above it when there is no room below; always inside the window)
  const w = b.offsetWidth;
  const h = b.offsetHeight;
  const W = document.documentElement.clientWidth;
  const H = document.documentElement.clientHeight;
  let top = y + 20;
  if (top + h > H - 4) top = Math.max(4, y - 8 - h);
  const left = Math.max(4, Math.min(x, W - w - 4));
  b.style.left = `${left}px`;
  b.style.top = `${top}px`;
  clearTimeout(hideTimer);
  hideTimer = setTimeout(hideTip, TIP_MAX_MS);
}

function nameOf(node: HTMLElement): string {
  return (node.getAttribute("aria-label") ?? node.textContent ?? "").trim();
}

export function tip(node: HTMLElement, words: string | null | undefined) {
  let current = words ?? "";
  let px = 0;
  let py = 0;

  const describe = () => {
    if (current && readerName(current) !== readerName(nameOf(node))) node.setAttribute("aria-description", current);
    else node.removeAttribute("aria-description");
  };
  const enter = (e: PointerEvent) => {
    px = e.clientX;
    py = e.clientY;
    clearTimeout(timer);
    if (!current) return;
    timer = setTimeout(() => {
      if (node.isConnected && current) show(node, current, px, py);
    }, TIP_DELAY_MS);
  };
  const move = (e: PointerEvent) => {
    px = e.clientX;
    py = e.clientY;
  };
  const leave = () => {
    clearTimeout(timer);
    if (showing === node) hideTip();
  };

  node.addEventListener("pointerenter", enter);
  node.addEventListener("pointermove", move);
  node.addEventListener("pointerleave", leave);
  node.addEventListener("pointerdown", leave);
  node.addEventListener("keydown", leave);
  node.addEventListener("wheel", leave, { passive: true });
  describe();

  return {
    update(next: string | null | undefined) {
      current = next ?? "";
      describe();
      if (showing === node) {
        if (current) tipBox().textContent = current;
        else hideTip();
      }
    },
    destroy() {
      node.removeEventListener("pointerenter", enter);
      node.removeEventListener("pointermove", move);
      node.removeEventListener("pointerleave", leave);
      node.removeEventListener("pointerdown", leave);
      node.removeEventListener("keydown", leave);
      node.removeEventListener("wheel", leave);
      if (showing === node) hideTip();
    },
  };
}
