// The page's controls as the Guide sees them: do they show, where, which parts scroll them, and scrolling them into
// sight.

import { GUIDE_ATTR } from "../api/conventions";
import { isShown } from "../ui/dom";
import type { Found } from "./index";
import { box, cut, height, round, width, type Box, type Point } from "./place";

/** The control with this data-guide name. */
export function named(name: string, root: ParentNode = document): HTMLElement | null {
  return root.querySelector<HTMLElement>(`[${GUIDE_ATTR}="${name}"]`);
}

export const windowSize = () => ({
  width: document.documentElement.clientWidth,
  height: document.documentElement.clientHeight,
});

/** The controls that show of what a step or an action gave. */
export function shownOf(found: Found | readonly Found[]): HTMLElement[] {
  return (Array.isArray(found) ? (found as readonly Found[]) : [found as Found]).filter(isShown);
}

/** How much of a part's height shows `el`: less where a bar stays at its bottom (data-stays: Choose's buttons) and the
 * rest scrolls behind it. */
function heightFor(part: HTMLElement, el: Element): number {
  const bar = scrolls(part) ? part.querySelector("[data-stays]") : null;
  if (!bar || bar.contains(el) || el.contains(bar) || scrollerOf(bar) !== part) return part.clientHeight;
  const { top, height: tall } = bar.getBoundingClientRect();
  const low = top - part.getBoundingClientRect().top - part.clientTop;
  return tall ? Math.max(0, Math.min(part.clientHeight, low)) : part.clientHeight;
}
const scrolls = (el: Element): boolean => /auto|scroll/.test(getComputedStyle(el).overflowY);
function scrollerOf(el: Element): Element | null {
  let p = el.parentElement;
  while (p && !scrolls(p)) p = p.parentElement;
  return p;
}
/** In a bar that stays at `part`'s bottom: `part` doesn't scroll it. */
const stays = (el: Element, part: Element): boolean => {
  const bar = el.closest("[data-stays]");
  return bar !== null && scrollerOf(bar) === part;
};

/** The parts round `el` that cut what they hold, the nearest first, each with what it shows. One that is fixed in the
 * window is cut by nothing further out. */
function* cutters(el: Element): Generator<[HTMLElement, Box]> {
  let fixed = getComputedStyle(el).position === "fixed";
  for (let p = el.parentElement; p && p !== document.body && !fixed; p = p.parentElement) {
    const s = getComputedStyle(p);
    fixed = s.position === "fixed";
    if (s.overflowX === "visible" && s.overflowY === "visible") continue;
    const r = p.getBoundingClientRect();
    yield [p, box(r.left + p.clientLeft, r.top + p.clientTop, p.clientWidth, heightFor(p, el))];
  }
}

const whole = (el: Element): Box => {
  const { left, top, right, bottom } = el.getBoundingClientRect();
  return { left, top, right, bottom };
};

/** What shows of a control, in the window; empty (its right before its left) when it is scrolled away. */
export function boxOf(el: Element): Box {
  let b = whole(el);
  for (const [, view] of cutters(el)) b = cut(b, view);
  return b;
}
/** Does all of it show? */
export function allSeen(el: Element, room = 0): boolean {
  const [b, w] = [boxOf(el), whole(el)];
  const win = windowSize();
  return height(b) >= height(w) - room && width(b) >= width(w) - room && b.top >= 0 && b.left >= 0 && b.right <= win.width &&
    b.bottom <= win.height;
}

const scrollsDown = (el: Element): boolean =>
  el.scrollHeight > el.clientHeight + 1 && scrolls(el);

/** The parts that scroll up and down with `el` in them, the nearest first, with what each shows. */
export function pagesOf(el: Element): [HTMLElement, Box][] {
  return [...cutters(el)].filter(([p]) => scrollsDown(p));
}
/** What every part round `el` that cuts it shows, the nearest first. */
export const viewsOf = (el: Element): [HTMLElement, Box][] => [...cutters(el)];

/** Each part round `el` scrolled no more than it needs, for `el` to show with room above and under it. */
export function scrollIntoSight(el: Element, room = 60, beside = 40): void {
  for (const [part] of viewsOf(el)) {
    const s = getComputedStyle(part);
    const b = whole(el);
    const r = part.getBoundingClientRect();
    const near = (low: number, high: number, from: number, size: number, want: number): number => {
      const keep = Math.max(0, Math.min(want, (size - (high - low)) / 2));
      if (low - keep < from || high - low > size) return low - keep - from;
      return high + keep > from + size ? high + keep - from - size : 0;
    };
    if (/auto|scroll/.test(s.overflowY) && !stays(el, part)) {
      const shows = heightFor(part, el);
      const seen = b.top <= r.top + part.clientTop && b.bottom >= r.top + part.clientTop + shows;
      if (!seen) part.scrollTop += near(b.top, b.bottom, r.top + part.clientTop, shows, room);
    }
    if (/auto|scroll/.test(s.overflowX)) {
      const seen = b.left <= r.left + part.clientLeft && b.right >= r.left + part.clientLeft + part.clientWidth;
      if (!seen) part.scrollLeft += near(b.left, b.right, r.left + part.clientLeft, part.clientWidth, beside);
    }
  }
}

/** The page scrolled so the controls show together, in its upper part when they fit, their top when they don't; left
 * alone when they are in sight. Controls in no one page: each brought into sight, the first last. */
export function scrollAllIntoSight(els: readonly Element[]): void {
  if (!els.length) return;
  const page = pagesOf(els[0])[0]?.[0];
  const moving = els.filter((el) => page && !stays(el, page));
  if (!page || !moving.length || !els.every((el) => page.contains(el))) {
    for (const el of els.toReversed()) scrollIntoSight(el);
    return;
  }
  const all = moving.map(whole).reduce(round);
  const shows = heightFor(page, moving[0]);
  const from = page.getBoundingClientRect().top + page.clientTop;
  const [top, bottom] = [all.top - from, all.bottom - from];
  const room = shows - (bottom - top);
  if (top < 8 || bottom > shows - 8) page.scrollTop += top - (room >= 32 ? Math.max(16, room * 0.3) : 16);
  for (const [outer] of viewsOf(page)) if (scrollsDown(outer)) scrollIntoSight(els[0]);
}

const area = (el: Element): number => el.clientWidth * el.clientHeight;

/** The innermost part under a point that scrolls up and down: of what a demo shows there (`over`, which takes no
 * pointer), else of the page. */
export function pageAt({ x, y }: Point, guide: Element | null, over: readonly (HTMLElement | null)[]): HTMLElement | null {
  const under = (el: Element): boolean => {
    const b = boxOf(el);
    return x >= b.left && x < b.right && y >= b.top && y < b.bottom;
  };
  for (const shown of over) {
    if (!shown || !under(shown)) continue;
    const parts = [shown, ...shown.querySelectorAll<HTMLElement>("*")].filter((el) => scrollsDown(el) && under(el));
    if (parts.length) return parts.reduce((a, b) => (area(b) < area(a) ? b : a));
  }
  const all = document.elementsFromPoint?.(x, y) ?? [];
  const page = all.find((el) => !guide?.contains(el) && el !== document.documentElement && el !== document.body);
  for (let p: Element | null = page ?? null; p; p = p.parentElement) if (scrollsDown(p)) return p as HTMLElement;
  return null;
}

/** What the scrolling keys scroll with nothing lit in sight: the outermost part that hides the control, else the
 * nearest that scrolls it. */
export function pageHiding(el: Element): HTMLElement | null {
  const pages = pagesOf(el);
  const b = whole(el);
  const hiding = pages.filter(([, v]) => b.bottom <= v.top || b.top >= v.bottom);
  return (hiding.at(-1) ?? pages[0])?.[0] ?? null;
}

/** A Svelte action: `fn` in the frame after its element's size changed (sooner, a new size of its own making would be
 * the browser's error "ResizeObserver loop"). */
export function sized(el: HTMLElement, fn: () => void): { destroy: () => void } | void {
  if (typeof ResizeObserver === "undefined") return;
  let next = 0;
  const watch = new ResizeObserver(() => {
    cancelAnimationFrame(next);
    next = requestAnimationFrame(fn);
  });
  watch.observe(el);
  return {
    destroy: () => {
      cancelAnimationFrame(next);
      watch.disconnect();
    },
  };
}

/** The page laid out after a change: its state drawn, and one frame for what measures itself (none comes to a window
 * that doesn't show). */
export function laidOut(): Promise<void> {
  return new Promise((done) => {
    const late = setTimeout(done, 50);
    requestAnimationFrame(() => {
      clearTimeout(late);
      done();
    });
  });
}
