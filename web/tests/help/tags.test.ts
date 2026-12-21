// The help-tag check (plan 3.6, W13): every data-help key of a screen has its Help entry (tests\kit\conventions.ts,
// which each screen's tests run on what they draw), shown to find a key with none, and to pass a part of a setting
// whose key is its setting's ("to" boxes, a list's item).

import { expect, test } from "vitest";
import { conventionProblems } from "../kit";

test("help tags: the names' check finds a Help key with no Help entry, and takes a “to” box's key, a list's item's and a part's with a key around it", () => {
  const d = document.createElement("div");
  d.innerHTML = `
    <input type="text" aria-label="Fit range (Hz) (to)" data-guide="box:scoring.band_hz.1" data-help="scoring.band_hz.1">
    <input type="text" aria-label="Band 4" data-guide="box:best_fit.bands.freqs.4" data-help="best_fit.bands.freqs.4">
    <div data-help="#snd-blind"><button data-guide="blind-best">This one sounds best</button></div>
    <button data-guide="old" data-help="#nothing-like-it">Old</button>
    <button data-guide="gone" data-help="target_adjust.tilt_x">Gone</button>`;
  document.body.append(d);
  const found = conventionProblems(d);
  d.remove();
  expect(found).toEqual([
    '<button "Old">: data-help "#nothing-like-it" has no Help entry',
    '<button "Gone">: data-help "target_adjust.tilt_x" has no Help entry',
  ]);
});
