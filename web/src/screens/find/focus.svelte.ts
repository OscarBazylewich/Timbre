// The focus stays in sight (UI-RULES 30): a control that had it and is gone gives it to what stands beside it, never to
// the page itself, where ↑ ↓ and a screen reader have nothing.

/** For a window with questions and boxes over it (Settings' Frame, MessageBox): they leave the page before they close,
 * so the engine gives the focus back to nothing. Once `over` is false the control it came from has it again, or
 * `beside` when that control is gone. Called as the window's component starts. */
export function focusBack(over: () => boolean, beside: () => void): void {
  let before: Element | null = null;
  $effect.pre(() => {
    if (over()) before ??= document.activeElement;
  });
  $effect(() => {
    if (over() || !before) return;
    const from = before;
    before = null;
    if (document.activeElement !== document.body) return;
    if (from instanceof HTMLElement && from !== document.body && usable(from)) from.focus({ preventScroll: true });
    else beside();
  });
}

/** Can it have the focus: in the page, and not off? */
export const usable = (el: Element): boolean => el.isConnected && !el.matches(":disabled");
