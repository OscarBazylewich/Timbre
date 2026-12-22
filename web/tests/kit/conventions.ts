// The check of the page's names (src\lib\api\conventions.ts): every control of a screen has data-guide with a name no
// other control of the window has, every control has a name for a screen reader, and every data-help holds a Help key
// that has its Help entry (src\lib\help: F1 opens it). A screen's tests run it on what they render:
//   expect(conventionProblems(container)).toEqual([])

import { GUIDE_ATTR, GUIDE_NAME, HELP_ATTR, HELP_KEY } from "../../src/lib/api/conventions";
import { entryFor } from "../../src/lib/help/data";

/** What a person can use: buttons, boxes, drop-downs, tick and round buttons, sliders, tabs, a fold's title, links. */
const CONTROLS =
  "button, a[href], input:not([type='hidden']), select, textarea, summary, [role='button'], [role='tab'], " +
  "[role='combobox'], [role='checkbox'], [role='radio'], [role='slider'], [role='switch'], [role='spinbutton']";

/** What is no control of its own: the parts of one that Tab doesn't reach (a number box's arrows, a box's clear
 * button, the tabs of a row not chosen), what pops up (menus, lists: their rows go by their words or entries), and
 * the page's layers (bubbles, tooltips). */
const PARTS = "[tabindex='-1'], [role='listbox'] *, [role='menu'] *, .menu, .menu *, [data-layer] *, [data-tooltip] *";

/** The controls that a screen reader names by their own words; a box, a list and a slider need a label. */
const NAMED_BY_WORDS =
  "button, a, summary, [role='button'], [role='tab'], [role='checkbox'], [role='radio'], [role='switch']";

/** What a screen reader reads of a part: its words and its symbols' names, without what is hidden from it. */
function read(node: Node): string {
  if (!(node instanceof Element)) return node.nodeType === Node.TEXT_NODE ? (node.textContent ?? "") : "";
  if (node.getAttribute("aria-hidden") === "true") return "";
  return node.getAttribute("aria-label") ?? [...node.childNodes].map(read).join("");
}

/** A control's name for a screen reader. A box's gray placeholder is none: it goes as you type. */
function saidOf(el: Element): string {
  const by = (el.getAttribute("aria-labelledby") ?? "").split(/\s+/).filter(Boolean);
  const labels = [...((el as HTMLInputElement).labels ?? [])];
  return (
    by.map((id) => el.ownerDocument.getElementById(id)?.textContent ?? "").join(" ").trim() ||
    el.getAttribute("aria-label") ||
    labels.map(read).join(" ").trim() ||
    (el.matches(NAMED_BY_WORDS) ? read(el) : "")
  );
}

function describe(el: Element): string {
  const words = (el.getAttribute("aria-label") ?? el.textContent ?? "").trim().replace(/\s+/g, " ").slice(0, 40);
  return `<${el.tagName.toLowerCase()}${words ? ` "${words}"` : ""}>`;
}

/** A control's name: its own, its fold's (a fold's title), or its row's (a tab: the row's name and its words). */
function nameOf(el: Element): string | null {
  const own = el.getAttribute(GUIDE_ATTR);
  if (own !== null) return own;
  if (el instanceof HTMLElement && el.matches("details > summary:first-of-type")) {
    return el.parentElement?.getAttribute(GUIDE_ATTR) ?? null;
  }
  if (el.getAttribute("role") === "tab") {
    const row = el.closest("[role='tablist']")?.getAttribute(GUIDE_ATTR);
    return row ? `${row}:${el.textContent?.trim()}` : null;
  }
  return null;
}

/** What breaks the conventions in `root`: a control with no name, a name that isn't one, a name on two controls, a
 * control that a screen reader reads as nothing or as a symbol alone ("✕"), a Help key that isn't one or that has no
 * Help entry. `skip`: a selector of parts that the screen leaves without a data-guide on purpose. */
export function conventionProblems(root: ParentNode, { skip }: { skip?: string } = {}): string[] {
  const out: string[] = [];
  const names = new Map<string, Element[]>();
  for (const el of root.querySelectorAll(CONTROLS)) {
    if (el.matches(PARTS) || (skip && el.matches(skip))) continue;
    const name = nameOf(el);
    if (name === null) {
      out.push(`${describe(el)}: no ${GUIDE_ATTR}`);
      continue;
    }
    if (!GUIDE_NAME.test(name)) out.push(`${describe(el)}: ${GUIDE_ATTR} "${name}" isn't a name`);
    names.set(name, [...(names.get(name) ?? []), el]);
  }
  for (const [name, els] of names) {
    if (els.length > 1) out.push(`${GUIDE_ATTR} "${name}" is on ${els.length} controls: ${els.map(describe).join(", ")}`);
  }
  // (a control's parts, menus and bubbles too: a screen reader reads them all)
  for (const el of root.querySelectorAll(CONTROLS)) {
    if (el.closest("[aria-hidden='true']")) continue;
    if (saidOf(el).replace(/[^\p{L}\p{N}]/gu, "").length < 2) out.push(`${describe(el)}: no name for a screen reader`);
  }
  for (const el of root.querySelectorAll(`[${HELP_ATTR}]`)) {
    const key = el.getAttribute(HELP_ATTR) ?? "";
    if (!HELP_KEY.test(key)) out.push(`${describe(el)}: ${HELP_ATTR} "${key}" isn't a Help key`);
    else if (!entryFor(key)) out.push(`${describe(el)}: ${HELP_ATTR} "${key}" has no Help entry`);
  }
  return out;
}
