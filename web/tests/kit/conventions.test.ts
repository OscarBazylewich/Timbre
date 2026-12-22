// The page's names (src\lib\api\conventions.ts) and their check (tests\kit\conventions.ts): each fault planted once
// and found, and none found where a screen keeps the conventions, the base components' parts among them.

import { expect, test } from "vitest";
import { render } from "@testing-library/svelte";
import Fold from "../../src/lib/ui/Fold.svelte";
import NumberBox from "../../src/lib/ui/NumberBox.svelte";
import Segmented from "../../src/lib/ui/Segmented.svelte";
import { guideName, helpKeyOf, GUIDE_NAME } from "../../src/lib/api/conventions";
import { conventionProblems } from "./index";

function host(html: string): HTMLElement {
  const d = document.createElement("div");
  d.innerHTML = html;
  document.body.append(d);
  return d;
}

test(
  "names: the check finds a control with no data-guide, a name that isn't one, a name on two controls, a Help key " +
    "that isn't one, and a control with no name for a screen reader (a symbol alone, or a box with a placeholder only)",
  () => {
    const h = host(`
      <button>Calculate</button>
      <button data-guide="Save filters">Save filters</button>
      <button data-guide="copy">Copy</button>
      <a href="#x" data-guide="copy">Copy again</a>
      <input type="text" aria-label="File name" data-guide="file-name" data-help="x name">
      <button data-guide="close">✕</button>
      <button data-guide="more" aria-label="More actions">⋯</button>
      <button data-guide="view"><svg role="img" aria-label="View"></svg></button>
      <button data-guide="undo"><span aria-hidden="true">Undo</span></button>
      <button data-guide="gone" aria-hidden="true"></button>
      <input type="text" placeholder="Name" data-guide="name">
      <label>Volume <input type="range" data-guide="volume"></label>
      <h2 id="rig-label">Rig</h2><div role="combobox" aria-labelledby="rig-label" data-guide="rig"></div>
      <div role="combobox" data-guide="view-list">Smoothed</div>`);
    const found = conventionProblems(h);
    h.remove();
    expect(found).toEqual([
      '<button "Calculate">: no data-guide',
      '<button "Save filters">: data-guide "Save filters" isn\'t a name',
      'data-guide "copy" is on 2 controls: <button "Copy">, <a "Copy again">',
      '<button "✕">: no name for a screen reader',
      '<button "Undo">: no name for a screen reader',
      "<input>: no name for a screen reader",
      '<div "Smoothed">: no name for a screen reader',
      '<input "File name">: data-help "x name" isn\'t a Help key',
    ]);
  },
);

test(
  "names: none found where every control is named: a list's rows by their keys, a fold's title by its fold, the tabs " +
    "of a named row, a number box (its arrows are its parts), what pops up and the page's layers left out",
  () => {
    const h = host(`
      <button data-guide="calculate" data-help="#auto-on">Calculate</button>
      <input type="text" aria-label="Q from" data-guide="box:best_fit.q_min" data-help="best_fit.q_min">
      <button data-guide="find-row:ab12cd34ef56">Use</button>
      <button data-guide="find-row:0f0f0f0f0f0f">Use</button>
      <div role="listbox"><div role="option" tabindex="-1">Truthear Gate</div></div>
      <div class="menu"><button>Delete</button></div>
      <div data-layer="bubbles"><button aria-label="Close the message">x</button></div>
      <button data-guide="later" data-own-focus>Not now</button>
      <button>Left out on purpose</button>`);
    const fold = render(Fold, { target: h, props: { title: "Settings", "data-guide": "settings" } });
    const tabs = render(Segmented<string>, {
      target: h,
      props: { items: [{ value: "auto", text: "Automatic" }, { value: "manual", text: "Manual" }], value: "auto", "data-guide": "way" },
    });
    const box = render(NumberBox, { target: h, props: { name: "Tilt (dB/oct)", arrows: true, "data-guide": "box:target_adjust.tilt" } });
    const found = conventionProblems(h, { skip: "button:not([data-guide]):not([aria-label])" });
    const keys = [GUIDE_NAME.test(guideName("filter-gain", 3)), GUIDE_NAME.test(guideName("box", "scoring.band_hz.1"))];
    const help = helpKeyOf(h.querySelector("[data-guide='calculate']"));
    fold.unmount();
    tabs.unmount();
    box.unmount();
    h.remove();
    expect({ found, keys, help }).toEqual({ found: [], keys: [true, true], help: "#auto-on" });
  },
);

test("names: F1's key of a part with none is the nearest one around it", () => {
  const h = host(`<div data-help="scoring.band_hz"><label><span id="inner">Fit range</span></label></div>`);
  const got = [helpKeyOf(h.querySelector("#inner")), helpKeyOf(document.body)];
  h.remove();
  expect(got).toEqual(["scoring.band_hz", null]);
});
