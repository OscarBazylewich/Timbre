// The focus ring's helpers (src\lib\api\focus-ring.ts) that need no drawing: a press on the title bar's empty part
// keeps the focus, where the focus goes when its control hides or goes, keys and presses that code sends don't count,
// and a dialog forgets its keys as it closes. What the ring draws and when: tests\layout\kit\focus-ring.test.ts.

import { afterEach, beforeEach, expect, test } from "vitest";
import { dragRegion, focusRing, guideShows, keysInUse, moveFocusOff, nextTabStop } from "../../src/lib/api/focus-ring";
import { dialogMethods } from "./jsdom";

let stop: () => void;
beforeEach(() => {
  dialogMethods();
  stop = focusRing();
});
afterEach(() => {
  stop();
  document.body.innerHTML = "";
});

function host(html: string): HTMLElement {
  const d = document.createElement("div");
  d.innerHTML = html;
  document.body.append(d);
  return d;
}

test("focus ring: a press on the title bar's empty part keeps the focus where it was; a press on one of its buttons doesn't", () => {
  const h = host(`<div id="bar"><span id="brand">AutoEQ Studio</span><button id="help">Help</button></div>`);
  const action = dragRegion(h.querySelector<HTMLElement>("#bar")!);
  const press = (id: string) => !h.querySelector(`#${id}`)!.dispatchEvent(new MouseEvent("mousedown", { bubbles: true, cancelable: true }));
  const kept = { brand: press("brand"), bar: press("bar"), help: press("help") };
  action.destroy();
  expect({ kept, after: press("brand") }).toEqual({ kept: { brand: true, bar: true, help: false }, after: false });
});

test(
  "focus ring: a control that goes gives the focus to the next one in the Tab order (the one before it at the end, " +
    "or one the screen names), skipping what doesn't show, is turned off or Tab doesn't reach; nothing left: no focus",
  () => {
    const h = host(`
      <button id="a">Add filter</button>
      <div id="row"><button id="b">Remove</button><input id="b2" type="text"></div>
      <button id="hidden" hidden>Undo</button><button id="off" disabled>Sort</button><button id="part" tabindex="-1">x</button>
      <button id="c">Close</button>`);
    const $ = (id: string) => h.querySelector<HTMLElement>(`#${id}`)!;
    const seen: Record<string, string | undefined> = {};
    $("b2").focus();
    moveFocusOff($("row"));
    seen.next = document.activeElement?.id;
    $("c").focus();
    moveFocusOff($("c"));
    seen.atTheEnd = document.activeElement?.id;
    $("a").focus();
    moveFocusOff($("a"), $("c"));
    seen.named = document.activeElement?.id;
    $("c").focus();
    moveFocusOff($("a"));
    seen.notItsFocus = document.activeElement?.id;
    const lone = host(`<button id="only">Only</button>`).querySelector<HTMLElement>("#only")!;
    h.remove();
    lone.focus();
    moveFocusOff(lone);
    seen.nothingLeft = document.activeElement === document.body ? "body" : document.activeElement?.id;
    expect({ seen, stop: nextTabStop(lone) }).toEqual({
      seen: { next: "c", atTheEnd: "b2", named: "c", notItsFocus: "c", nothingLeft: "body" },
      stop: null,
    });
  },
);

test("focus ring: keys and presses that code sends don't count, only the person's own; the Guide's mark comes and goes", () => {
  host(`<button id="a">Calculate</button>`);
  window.dispatchEvent(new KeyboardEvent("keydown", { key: "Tab" }));
  const afterCodeKey = keysInUse();
  document.documentElement.dataset.keys = "";
  document.body.dispatchEvent(new PointerEvent("pointerdown", { bubbles: true }));
  const afterCodePress = keysInUse();
  guideShows(true);
  const shows = "guideShows" in document.documentElement.dataset;
  guideShows(false);
  expect({ afterCodeKey, afterCodePress, shows, after: "guideShows" in document.documentElement.dataset }).toEqual({
    afterCodeKey: false,
    afterCodePress: true,
    shows: true,
    after: false,
  });
});

test("focus ring: a dialog forgets its keys as it closes, and the ring's rules go when the page takes them away", () => {
  const d = document.createElement("dialog");
  d.innerHTML = `<button>OK</button>`;
  document.body.append(d);
  d.showModal();
  d.dataset.keys = "";
  d.close();
  const forgot = !("keys" in d.dataset);
  document.documentElement.dataset.keys = "";
  stop();
  const gone = !("keys" in document.documentElement.dataset);
  stop = focusRing();
  expect({ forgot, gone }).toEqual({ forgot: true, gone: true });
});
