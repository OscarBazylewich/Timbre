import { tip } from "../../../lib/ui";

/** `use:whole={words}` on a line that ends in "…" where it has no room: the words are whole in its tooltip then. */
export function whole(el: HTMLElement, words: string) {
  let now = words;
  const tooltip = tip(el, "") as { update?: (words: string) => void; destroy?: () => void };
  const measure = () => tooltip.update?.(el.scrollWidth > el.clientWidth ? now : "");
  const watch = typeof ResizeObserver === "undefined" ? null : new ResizeObserver(measure);
  watch?.observe(el);
  return {
    update(next: string) {
      now = next;
      measure();
    },
    destroy() {
      watch?.disconnect();
      tooltip.destroy?.();
    },
  };
}
