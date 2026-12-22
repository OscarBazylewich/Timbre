// The graph's rules (lib\graph): its scales, its curves' names and colours, the values under the pointer. Ported from
// tests\ui\test_graph.py and test_live_graph_place.py where the page isn't needed.

import { expect, test } from "vitest";
import { changesSomething, drawingOf, readout, type Given, type Parts } from "../../src/lib/graph/drawing";
import { across, area, autoRange, eqStep, eqTop, fixedRange, hzAt, line, marks, middleOf, nearest } from "../../src/lib/graph/scales";

const f = [20, 100, 1000, 10000, 20000];
const given: Given = {
  f,
  target: [60, 61, 62, 63, 40],
  meas: [66, 60, 62, 58, 41],
  channels: [],
  channelNames: [],
  convertedFor: null,
  uncertainty: null,
  band: [20, 10000],
};
const parts = (o: Omit<Partial<Parts>, "given" | "views"> & { given?: Partial<Given>; views?: Partial<Parts["views"]> } = {}): Parts => ({
  withEq: null,
  previews: [],
  pins: [],
  filesOff: new Set(),
  ...o,
  given: { ...given, ...o.given },
  views: { view: "abs", y: "auto", channels: false, hidden: [], ...o.views },
});
const draw = (o: Parameters<typeof parts>[0] = {}) => drawingOf(parts(o));

test("graph: 20 Hz to 20 kHz on a log scale, and a place gives its frequency back", () => {
  expect([across(20), across(200), across(20000)].map((x) => x.toFixed(4))).toEqual(["0.0000", "0.3333", "1.0000"]);
  expect(hzAt(across(1234))).toBeCloseTo(1234, 6);
});

test("graph: Automatic goes 2 dB past the highest and lowest value, out to 5 dB, 60 dB at most", () => {
  expect(autoRange([[52.9, 73.1]])).toEqual([50, 80]);
  expect(autoRange([[53, 73]])).toEqual([50, 75]);
  expect(autoRange([[-90, null, 20]])).toEqual([-35, 25]);
  expect(autoRange([])).toEqual([-15, 15]);
});

test("graph: a fixed Y range is centred on the target from 100 Hz to 10 kHz (on 0 dB in Difference), its ends on 5 dB", () => {
  expect(middleOf(f, given.target)).toBe(62);
  expect(fixedRange(30, 62)).toEqual([45, 75]);
  // (47.5 lies between 45 and 50: Python's round takes the even one of 9 and 10 fives)
  expect(fixedRange(30, 62.5)).toEqual([50, 80]);
  expect(fixedRange(30, 57.5)).toEqual([40, 70]);
  expect(draw({ views: { y: "40" } }).range).toEqual([40, 80]);
  expect(draw({ views: { y: "40", view: "rel" } }).range).toEqual([-20, 20]);
});

test("EQ graph: 6 dB each way at least, with room over the curve and over the handles", () => {
  expect([eqTop([1, -2]), eqTop([1, -20]), eqTop([1, 2], [-10])]).toEqual([6, 23, 12.5]);
  expect([6, 12, 20, 40].map((top) => marks([-top, top], eqStep(top)))).toEqual([
    [-5, 0, 5],
    [-10, -5, 0, 5, 10],
    [-10, 0, 10],
    [-20, 0, 20],
  ]);
});

test("graph: a line is broken where a curve has no value", () => {
  expect(line(f, [10, 0, null, 0, 5], [0, 10])).toBe("M0 0L233 1000M899.7 1000L1000 500");
  expect(area([20, 20000], [5, 10], null, [-10, 10])).toBe("M0 250L1000 0L1000 500L0 500Z");
});

test("graph views: Relative to target (the target at 0 dB, the axis Δ dB): each curve is its difference from the target", () => {
  const d = draw({ views: { view: "rel" }, withEq: given.target });
  expect(d.curves.map((c) => [c.key, c.vals])).toEqual([
    ["target", [0, 0, 0, 0, 0]],
    ["meas", [6, -1, 0, -5, 1]],
    ["with", [0, 0, 0, 0, 0]],
  ]);
  expect(d.range).toEqual([-10, 10]);
});

test("graph: the values under the pointer are the nearest point's, with their units: signs in Difference, kHz from 1000 Hz", () => {
  expect([nearest(f, 55), nearest(f, 65), nearest(f, 5), nearest(f, 99999)]).toEqual([0, 1, 0, 4]);
  expect(readout(draw(), 950)).toBe("1.00 kHz  ·  Target 62.0 dB  ·  Measurement 62.0 dB");
  expect(readout(draw({ views: { view: "rel" } }), 20)).toBe("20 Hz  ·  Target +0.0 dB  ·  Measurement +6.0 dB");
  expect(readout(draw({ views: { view: "rel" }, withEq: given.meas }), 10000)).toBe(
    "10.00 kHz  ·  Target +0.0 dB  ·  Measurement -5.0 dB  ·  With the EQ -5.0 dB",
  );
});

test("graph: a hidden curve leaves the values and the automatic scale, its name stays; with every one hidden the scale is the target's and the measurement's", () => {
  const some = draw({ views: { hidden: ["meas"] } });
  expect(some.curves.map((c) => [c.name, c.hidden])).toEqual([
    ["Target", false],
    ["Measurement", true],
  ]);
  expect([some.readings.map((r) => r.name), some.range]).toEqual([["Target"], [35, 65]]);
  expect(draw({ views: { hidden: ["meas", "target"] } }).range).toEqual(draw().range);
});

test("graph: a manual EQ with no filters changes nothing, so the graph has no \"With the EQ\" curve, name or values", () => {
  expect([changesSomething([0, 0.005, -0.005]), changesSomething([0, -0.006])]).toEqual([false, true]);
  expect(draw().curves.map((c) => c.key)).not.toContain("with");
});

test("graph: a converted target names what it is for, with how far off it may be around it, only while it shows", () => {
  const uncertainty = [1, 1, 2, 2, 3];
  const on = draw({ given: { convertedFor: "the 5128", uncertainty } });
  expect([on.curves[0].name, on.spread]).toEqual(["Target (for the 5128)", [[59, 60, 60, 61, 37], [61, 62, 64, 65, 43]]]);
  expect(on.readings[0].name).toBe("Target");
  expect(draw({ given: { convertedFor: "the 5128", uncertainty }, views: { hidden: ["target"] } }).spread).toBeNull();
  expect(draw({ given: { uncertainty } }).spread).toBeNull();
});

test("graph: each file's curve behind the average only with Channels ticked and more than one file; Files takes one out", () => {
  const channels = [given.meas, given.target];
  const channelNames = ["A L.txt", "A R.txt"];
  const lines = (o: Parameters<typeof parts>[0]) => draw(o).channels.length;
  const views = { channels: true };
  expect([
    lines({ given: { channels, channelNames } }),
    lines({ given: { channels, channelNames }, views }),
    lines({ given: { channels, channelNames }, views, filesOff: new Set(["A R.txt"]) }),
    lines({ given: { channels: [given.meas], channelNames: ["A.txt"] }, views }),
  ]).toEqual([0, 2, 1, 0]);
});

test("graph: outside the fit range it is shaded, on each side that has something", () => {
  expect(draw().shades).toEqual([[10000, 20000]]);
  expect(draw({ given: { band: [30, 20000] } }).shades).toEqual([[20, 30]]);
});

test("graph: two previews with one name (a model from two databases), and two EQs to compare with one, are curves of their own", () => {
  const previews = ["db:crinacle|HD 650|", "db:oratory1990|HD 650|"].map((key) => ({ key, name: "HD 650", vals: given.meas }));
  const pin = { name: "Mine", gain: [1, 0, 0, 0, 0], colour: "var(--g-c4)", shown: true };
  const d = draw({ previews, pins: [pin, pin], withEq: given.meas });
  expect(new Set(d.curves.map((c) => c.id)).size).toBe(7);
  // (what settings.json holds of a hidden one is its name, as in 1.7.17)
  expect(d.curves.slice(2, 6).map((c) => c.key)).toEqual(["preview:HD 650", "preview:HD 650", "pin:Mine", "pin:Mine"]);
});

test("graph: previews are dotted in turn, EQs to compare dashed in their own colours over the measurement, those of other curves left out", () => {
  const preview = (name: string, vals = given.meas) => ({ key: name, name, vals });
  const d = draw({
    previews: [preview("One"), preview("Short", [1, 2]), preview("Two")],
    pins: [
      { name: "Mine", gain: [1, 0, 0, 0, 0], colour: "var(--g-c4)", shown: true },
      { name: "Off", gain: [1, 0, 0, 0, 0], colour: "var(--g-c5)", shown: false },
    ],
  });
  expect(d.curves.slice(2).map(({ key, name, colour, remove }) => [key, name, colour, remove])).toEqual([
    ["preview:One", "One (preview)", "var(--g-c3)", "Remove preview"],
    ["preview:Two", "Two (preview)", "var(--g-c4)", "Remove preview"],
    ["pin:Mine", "Mine", "var(--g-c4)", "Remove from EQs to compare"],
  ]);
  expect(d.curves.at(-1)!.vals).toEqual([67, 60, 62, 58, 41]);
  // (they are no values under the pointer, nor of the automatic scale, as in 1.7.17)
  expect(d.readings.map((r) => r.name)).toEqual(["Target", "Measurement"]);
});
