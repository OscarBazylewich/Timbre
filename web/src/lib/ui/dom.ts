// Small questions about the page's elements, shared by the components.

/** Does `el` show: in the page, not hidden, not inside something hidden? */
export function isShown(el: Element | null | undefined): el is HTMLElement {
  if (!(el instanceof HTMLElement) || !el.isConnected || el.closest("[hidden]")) return false;
  const check = (el as HTMLElement & { checkVisibility?: () => boolean }).checkVisibility;
  return typeof check === "function" ? check.call(el) : true;
}

/** Is some of `el` in view: not scrolled out of any part that cuts what it holds, nor out of the window? */
export function inView(el: Element | null | undefined): boolean {
  if (!isShown(el)) return false;
  let r = el.getBoundingClientRect();
  let { left, top, right, bottom } = r;
  for (let p = el.parentElement; p; p = p.parentElement) {
    const s = getComputedStyle(p);
    if (s.overflowX !== "visible" || s.overflowY !== "visible") {
      r = p.getBoundingClientRect();
      left = Math.max(left, r.left);
      top = Math.max(top, r.top);
      right = Math.min(right, r.right);
      bottom = Math.min(bottom, r.bottom);
    }
  }
  right = Math.min(right, document.documentElement.clientWidth);
  bottom = Math.min(bottom, document.documentElement.clientHeight);
  return right > Math.max(left, 0) && bottom > Math.max(top, 0);
}

/** A control where the keys are its own (typing): a text box, a text area, an editable part. */
export function isTyping(el: Element | null): boolean {
  if (!(el instanceof HTMLElement)) return false;
  if (el.isContentEditable || el instanceof HTMLTextAreaElement) return true;
  return el instanceof HTMLInputElement && !["checkbox", "radio", "button", "submit", "reset", "range"].includes(el.type);
}

let next = 0;
/** An id for an element no other element of the page has. */
export function newId(prefix: string): string {
  next += 1;
  return `${prefix}-${next}`;
}
