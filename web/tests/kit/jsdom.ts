// What the page tests' DOM (jsdom) lacks and the page's parts use: a <dialog>'s show, showModal and close (jsdom 31
// has the element, not its methods). In Edge (the layout tests) the engine's own are used.

/** A dialog's methods where the DOM has none: open sets its `open` attribute, close takes it off and tells "close". */
export function dialogMethods(): void {
  if (typeof HTMLDialogElement === "undefined") return;
  const p = HTMLDialogElement.prototype as HTMLDialogElement & Record<string, unknown>;
  if (typeof p.close === "function") return;
  const show = function (this: HTMLDialogElement) {
    this.setAttribute("open", "");
  };
  Object.defineProperty(p, "show", { configurable: true, value: show });
  Object.defineProperty(p, "showModal", { configurable: true, value: show });
  Object.defineProperty(p, "close", {
    configurable: true,
    value(this: HTMLDialogElement, value?: string) {
      if (!this.hasAttribute("open")) return;
      this.removeAttribute("open");
      if (value !== undefined) this.returnValue = value;
      this.dispatchEvent(new Event("close"));
    },
  });
}
