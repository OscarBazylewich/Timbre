// jsdom lays nothing out (every box 0 × 0 at 0, 0; the window 0 px wide), so code that asks where a control is gets
// no answer; and it has no top layer, so it hides every popover (a menu, a list, a bubble) for good. For the page
// tests of logic and events: each element a box (its data-box="left,top,width,height", else 120 × 32 px at 10, 10),
// the window 1040 × 760, and a popover shown while it is in the page (the components put one there only while it is
// open). Where things really go is tested in Edge (tests\layout).

import { vi } from "vitest";

export function stubLayout(): void {
  if (!document.getElementById("stub-popovers")) {
    const style = document.createElement("style");
    style.id = "stub-popovers";
    style.textContent = "[popover]:not([hidden]) { display: block !important; }";
    document.head.append(style);
  }
  vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(function (this: Element) {
    const box = (this as HTMLElement).dataset?.box?.split(",").map(Number) ?? [10, 10, 120, 32];
    const [left, top, width, height] = box;
    return { left, top, width, height, right: left + width, bottom: top + height, x: left, y: top, toJSON: () => ({}) } as DOMRect;
  });
  Object.defineProperty(document.documentElement, "clientWidth", { configurable: true, get: () => 1040 });
  Object.defineProperty(document.documentElement, "clientHeight", { configurable: true, get: () => 760 });
}
