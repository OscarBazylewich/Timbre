// The side's buttons, tabs and tick boxes and the zoom buttons take no focus, by a click or by Tab: Space and the
// letters stay the picture's keys. The boxes you type in, the lists and the slider take it.

const NO_FOCUS =
  "button:not([role='combobox']), summary, [role='tab'], input[type='checkbox'], input[type='radio']";

/** `use:noFocus` on the part that holds them. */
export function noFocus(root: HTMLElement) {
  const each = () => {
    for (const el of root.querySelectorAll<HTMLElement>(NO_FOCUS)) if (el.tabIndex !== -1) el.tabIndex = -1;
  };
  const press = (e: MouseEvent) => {
    if (!(e.target instanceof Element)) return;
    // (a tick box's words too: a press on them presses it)
    const label = e.target.closest("label");
    if (e.target.closest(NO_FOCUS) || label?.control?.matches(NO_FOCUS)) e.preventDefault();
  };
  each();
  const watch = new MutationObserver(each);
  watch.observe(root, { subtree: true, childList: true, attributes: true, attributeFilter: ["tabindex"] });
  root.addEventListener("mousedown", press);
  return {
    destroy() {
      watch.disconnect();
      root.removeEventListener("mousedown", press);
    },
  };
}
