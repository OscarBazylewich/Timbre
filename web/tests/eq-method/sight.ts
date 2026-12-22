// Is a control in sight? jsdom lays nothing out: every part of the page has this place, in a window of this size.

import { onTestFinished, vi } from "vitest";

export function inSight(yes = true): void {
  const spies = [
    vi.spyOn(Element.prototype, "getBoundingClientRect").mockReturnValue(new DOMRect(10, 10, yes ? 100 : 0, yes ? 30 : 0)),
    vi.spyOn(Element.prototype, "clientWidth", "get").mockReturnValue(1200),
    vi.spyOn(Element.prototype, "clientHeight", "get").mockReturnValue(760),
  ];
  onTestFinished(() => spies.forEach((s) => s.mockRestore()));
}
