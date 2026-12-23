// The settings boxes (src\lib\forms): how a box is typed in, its tags, its names for a screen reader and its
// tooltip; the rules themselves are Rust's (eqset::forms, checked by its own tests), stood in for here by a few
// answers. Where the boxes go is tested in Edge (tests\layout\kit\forms.test.ts).
// Ported from tests\ui\test_forms.py: its checks of a form made in two halves, the names, the pair's tags, the
// tooltips, "custom ↺", the steps and a value that waits while you type (its checks of the rules are eqset's: the two
// of the steps are in both, each side's half). The rest are this kit's.

import { afterEach, expect, test } from "vitest";
import { fireEvent, render, within } from "@testing-library/svelte";
import Form from "../../src/lib/forms/Form.svelte";
import { settled } from "../../src/lib/forms/turns";
import type { BoxRules, LeftAnswer, Section, StepAnswer, Tag, Typed } from "../../src/lib/forms/types";

const COUNTS = "best_fit.filter_counts";
const Q = "best_fit.q_min";
const Q_TO = "best_fit.q_max";

afterEach(() => {
  document.body.innerHTML = "";
});

/** A box's text as eqset::forms::shown writes it (enough for these values). */
function shown(v: unknown): string {
  if (Array.isArray(v)) {
    const ints = v.every((x) => Number.isInteger(x));
    return ints && v.length > 2 && v.every((x, i) => i === 0 || x === v[i - 1] + 1) ? `${v[0]}-${v.at(-1)}` : v.join(", ");
  }
  return v === null || v === undefined ? "" : String(v);
}

/** Rust's answers stood in for: Filter counts to try (whole numbers, "4-10"), Q from (0.03 to 27, at most its lowest
 * "to" value), Around (Hz) (any number), and what each box was asked, in order. */
function rustRules(S: Record<string, unknown>): BoxRules & { asked: string[] } {
  const asked: string[] = [];
  const read = (path: string, text: string): Typed => {
    const t = text.trim();
    if (path === COUNTS) {
      const m = /^(\d+)-(\d+)$/.exec(t);
      if (m) return { do: "use", value: Array.from({ length: +m[2] - +m[1] + 1 }, (_, i) => +m[1] + i) };
      const parts = t.split(/[,\s]+/).map(Number);
      return t && parts.every(Number.isInteger) ? { do: "use", value: parts } : { do: "bad", words: "Enter integers, e.g. 4-10 or 4, 6, 8" };
    }
    const v = Number(t.replace(",", "."));
    if (!t || !Number.isFinite(v)) return { do: "bad", words: "Enter a number" };
    if (path === Q && (v < 0.03 || v > 27)) return { do: "bad", words: "Allowed: 0.03 to 27" };
    // (a "from" below its lowest "to": eqset's pairs are strict)
    if (path === Q && v >= Math.min(...(S[Q_TO] as number[]))) return { do: "bad", words: `Must be less than ${Math.min(...(S[Q_TO] as number[]))}` };
    return { do: "use", value: v };
  };
  return {
    asked,
    async typed(path, _kind, text) {
      asked.push(`typed ${path} ${text}`);
      return read(path, text);
    },
    async left(path, _kind, text): Promise<LeftAnswer> {
      asked.push(`left ${path} ${text}`);
      const v = Number(text);
      if (path === Q && text.trim() && v < 0.03) return { value: 0.03, show: "0.03", say: "Adjusted to 0.03 (allowed: 0.03 to 27)" };
      if (!text.trim()) return { value: null, show: shown(S[path]), say: null };
      return { value: null, show: null, say: null };
    },
    async step(path, text, n): Promise<StepAnswer> {
      asked.push(`step ${path} ${text} ${n}`);
      const t = read(path, text);
      const bad = t.do === "bad";
      const v = bad ? (S[path] as number) : (t as { value: number }).value;
      const c = Math.round((v + n * 0.1) * 1e6) / 1e6;
      if (c < 0.03 || c >= Math.min(...(S[Q_TO] as number[])) || c === v) {
        return bad ? { do: "show_in_use", text: shown(S[path]) } : { do: "nothing" };
      }
      return { do: "use", text: String(c), value: c };
    },
  };
}

/** A form as the page holds one (test_forms.py's _Boxes): a value set is kept and its tag is "custom ↺"; "custom ↺"
 * gives the automatic value back, its tag "default". */
function page(sections: Section[], start: Record<string, unknown>, opts: { tags?: Record<string, Tag>; auto?: Record<string, unknown>; why?: Record<string, string>; help?: (p: string) => string; allowed?: (p: string) => string } = {}) {
  const S: Record<string, unknown> = { ...start };
  const tags: Record<string, Tag> = { ...(opts.tags ?? {}) };
  const said: string[] = [];
  const changes: [string, unknown][] = [];
  const rules = rustRules(S);
  const texts = () => Object.fromEntries(Object.entries(S).map(([k, v]) => [k, shown(v)]));
  const props = () => ({
    sections,
    texts: texts(),
    values: { ...S },
    tags: { ...tags },
    why: opts.why,
    help: opts.help,
    allowed: opts.allowed,
    rules,
    onchange(path: string, value: unknown) {
      changes.push([path, value]);
      if (JSON.stringify(S[path]) === JSON.stringify(value)) return;
      S[path] = value;
      if (path in tags) tags[path] = "yours";
      void r.rerender(props());
    },
    onmakeauto(path: string) {
      S[path] = opts.auto?.[path];
      tags[path] = "auto";
      void r.rerender(props());
    },
    say: (w: string) => said.push(w),
  });
  const r = render(Form, { props: props() });
  const box = (name: string) =>
    within(r.container).getByRole(name.startsWith("Low") || name.startsWith("Equalizer") ? "checkbox" : "textbox", { name }) as HTMLInputElement;
  return { r, S, tags, said, changes, rules, box, update: () => r.rerender(props()) };
}

const BEST_FIT: Section = {
  title: "Best fit",
  rows: [
    { label: "Filter counts to try", boxes: [{ path: COUNTS, kind: "intlist" }] },
    { label: "Q from", boxes: [{ path: Q, kind: "num", steps: true }] },
  ],
};

/** Typed into a box as the keys do: the caret in it, its text replaced, then the answers. */
async function type(el: HTMLInputElement, text: string) {
  el.focus();
  el.value = text;
  await fireEvent.input(el);
  await settled();
}

async function key(el: HTMLElement, k: string) {
  await fireEvent.keyDown(el, { key: k });
  await settled();
}

test(
  "settings boxes: a form made in two halves (add_sections) is the one made at once: the same boxes, names for a " +
    "screen reader, labels, rows shown and hidden, and its boxes' changes said to the form's owner",
  async () => {
    const rate = { on: false };
    const sections: Section[] = [
      BEST_FIT,
      {
        title: "Website",
        rows: [
          { label: "Which website to copy", boxes: [{ path: "site.profile", kind: "choice", choices: [{ value: "a", text: "listener800" }] }] },
          { label: "Frequency from", boxes: [{ path: "site.freq_low", kind: "num" }, { path: "site.freq_high", kind: "num" }] },
        ],
      },
      {
        title: "Saved files",
        rows: [
          { label: "", boxes: [{ path: "export.apo", kind: "check", text: "Equalizer APO / squig.link filters (.txt)" }] },
          { label: "Impulse response sample rate", boxes: [{ path: "export.convolution_rate", kind: "num" }], show: () => rate.on },
        ],
      },
      { title: "History", rows: [{ label: "History keeps", boxes: [{ path: "history.keep", kind: "choice", choices: [{ value: "saved", text: "Saved" }] }], show: () => rate.on }] },
    ];
    const values = { [COUNTS]: [4, 5, 6], [Q]: 0.5, [Q_TO]: [1, 2], "export.apo": false };
    const seen = (root: HTMLElement) => ({
      fields: [...root.querySelectorAll("[data-guide^='box:']")].map((el) => el.getAttribute("data-guide")),
      names: [...root.querySelectorAll("[data-guide^='box:']")].map((el) => el.getAttribute("aria-label") ?? el.closest("label")?.textContent?.trim()),
      labels: [...root.querySelectorAll(".label, .head")].map((el) => el.textContent),
      rows: root.querySelectorAll(".field").length,
      shown: [...root.querySelectorAll(".field, .head")].map((el) => !el.hasAttribute("hidden")),
    });
    const whole = page(sections, values);
    const halves = page(sections.slice(0, 2), values);
    await halves.r.rerender({ sections });
    const a = seen(whole.r.container);
    const b = seen(halves.r.container);
    await fireEvent.click(halves.box("Equalizer APO / squig.link filters (.txt)"));
    expect({ same: JSON.stringify(a) === JSON.stringify(b), rows: b.rows, told: halves.changes }).toEqual({
      same: true,
      rows: 7,
      told: [["export.apo", true]],
    });
  },
);

test("settings boxes: a screen reader says a tick box's own words (never the setting's path), and a box's label", () => {
  const p = page(
    [
      {
        title: "Saved files",
        rows: [
          { label: "", boxes: [{ path: "export.apo", kind: "check", text: "Equalizer APO / squig.link filters (.txt)" }] },
          { label: "Shelf", boxes: [{ path: "best_fit.low_shelf", kind: "check", text: "Low shelf" }] },
          { label: "Around (Hz)", boxes: [{ path: "site.norm_hz", kind: "num" }] },
          { label: "Frequency from", boxes: [{ path: "site.freq_low", kind: "num" }, { path: "site.freq_high", kind: "num" }] },
        ],
      },
    ],
    { "export.apo": true, "best_fit.low_shelf": false, "site.norm_hz": 500, "site.freq_low": 20, "site.freq_high": 10000 },
  );
  const names = [...p.r.container.querySelectorAll("input")].map((el) => [
    el.dataset.help,
    el.getAttribute("aria-label") ?? el.closest("label")?.textContent?.trim(),
  ]);
  expect(names).toEqual([
    ["export.apo", "Equalizer APO / squig.link filters (.txt)"],
    ["best_fit.low_shelf", "Low shelf"],
    ["site.norm_hz", "Around (Hz)"],
    // (a pair: its second box says that it is the "to" one)
    ["site.freq_low", "Frequency from"],
    ["site.freq_high", "Frequency from (to)"],
  ]);
});

test(
  "settings boxes: a pair with both values automatic shows one “automatic”; with one value custom, each box keeps " +
    "its own tag, so “custom ↺” resets only its box",
  async () => {
    const p = page(
      [{ title: "Best fit", rows: [{ label: "Gain from (dB)", boxes: [{ path: "best_fit.gain_min", kind: "num" }, { path: "best_fit.gain_max", kind: "numlist" }] }] }],
      { "best_fit.gain_min": -16, "best_fit.gain_max": [6] },
    );
    const seen: Record<string, string[]> = {};
    for (const [name, tags] of [
      ["both auto", { "best_fit.gain_min": "auto", "best_fit.gain_max": "auto" }],
      ["from custom", { "best_fit.gain_min": "yours", "best_fit.gain_max": "auto" }],
      ["to custom", { "best_fit.gain_min": "auto", "best_fit.gain_max": "yours" }],
      ["both custom", { "best_fit.gain_min": "yours", "best_fit.gain_max": "yours" }],
      ["only to", { "best_fit.gain_max": "auto" }],
      ["both auto again", { "best_fit.gain_min": "auto", "best_fit.gain_max": "auto" }],
    ] as [string, Record<string, Tag>][]) {
      await p.r.rerender({ tags });
      seen[name] = [...p.r.container.querySelectorAll(".tags > *")].map((t) => t.textContent ?? "");
    }
    expect(seen).toEqual({
      "both auto": ["default"],
      "from custom": ["custom ↺", "default"],
      "to custom": ["default", "custom ↺"],
      "both custom": ["custom ↺", "custom ↺"],
      "only to": ["default"],
      "both auto again": ["default"],
    });
  },
);

test("settings boxes: a screen reader reads the tooltip of a box, with its limits, after its name; nothing for a box with no tooltip", () => {
  const lines: Record<string, string> = { "scoring.ear_db": "Smaller differences count as the same sound", "scoring.band_hz.0": "The error is measured only in this range", "scoring.band_hz.1": "The error is measured only in this range" };
  const limits: Record<string, string> = { "scoring.ear_db": "Allowed: 0.05 to 2 dB", "scoring.band_hz.0": "Allowed: 20 to 20000 Hz", "scoring.band_hz.1": "Allowed: 20 to 20000 Hz" };
  const p = page(
    [
      {
        title: "Saved files",
        rows: [
          { label: "", boxes: [{ path: "export.apo", kind: "check", text: "Equalizer APO / squig.link filters (.txt)" }] },
          { label: "Shelf", boxes: [{ path: "best_fit.low_shelf", kind: "check", text: "Low shelf" }] },
          { label: "Same sound below (dB)", boxes: [{ path: "scoring.ear_db", kind: "num" }] },
          { label: "Fit range (Hz)", boxes: [{ path: "scoring.band_hz.0", kind: "num" }, { path: "scoring.band_hz.1", kind: "num" }] },
          { label: "Layout", boxes: [{ path: "best_fit.layout", kind: "choice", choices: [{ value: "x", text: "Parametric" }] }] },
        ],
      },
    ],
    { "export.apo": true, "best_fit.low_shelf": true, "scoring.ear_db": 0.25, "scoring.band_hz.0": 20, "scoring.band_hz.1": 10000, "best_fit.layout": "x" },
    { help: (path) => lines[path] ?? "", allowed: (path) => limits[path] ?? "" },
  );
  const described = Object.fromEntries(
    [...p.r.container.querySelectorAll("[data-help]")].map((el) => [el.getAttribute("data-help"), el.getAttribute("aria-description")]),
  );
  expect(described).toEqual({
    "export.apo": null,
    "best_fit.low_shelf": null,
    "scoring.ear_db": "Smaller differences count as the same sound\nAllowed: 0.05 to 2 dB",
    "scoring.band_hz.0": "The error is measured only in this range\nAllowed: 20 to 20000 Hz",
    "scoring.band_hz.1": "The error is measured only in this range\nAllowed: 20 to 20000 Hz",
    "best_fit.layout": null,
  });
});

// (which entry a "to" box shares is Help's lookup, as 1.7.17's help_window.help_key: ".1" shares ".0", but
// "best_fit.gain_max" has an entry of its own. So the form asks by each box's own setting)
test("settings boxes: each box's Help line and Help key are asked by its own setting's path, a “to” box's too", () => {
  const asked = new Set<string>();
  const p = page(
    [
      {
        title: "Limits",
        rows: [
          { label: "Fit range (Hz)", boxes: [{ path: "scoring.band_hz.0", kind: "num" }, { path: "scoring.band_hz.1", kind: "num" }] },
          { label: "Gain from (dB)", boxes: [{ path: "best_fit.gain_min", kind: "num" }, { path: "best_fit.gain_max", kind: "numlist" }] },
        ],
      },
    ],
    { "scoring.band_hz.0": 20, "scoring.band_hz.1": 10000, "best_fit.gain_min": -7, "best_fit.gain_max": [6, 9] },
    { help: (path) => (asked.add(path), "") },
  );
  const keys = [...p.r.container.querySelectorAll("[data-help]")].map((el) => el.getAttribute("data-help"));
  expect({ asked: [...asked].sort(), keys }).toEqual({
    asked: ["best_fit.gain_max", "best_fit.gain_min", "scoring.band_hz.0", "scoring.band_hz.1"],
    keys: ["scoring.band_hz.0", "scoring.band_hz.1", "best_fit.gain_min", "best_fit.gain_max"],
  });
});

test("settings boxes: a mouse click on “custom ↺” with the caret in a list's box shows the automatic value in the box", async () => {
  const p = page([BEST_FIT], { [COUNTS]: [4, 5, 6], [Q]: 0.5, [Q_TO]: [1, 2] }, { tags: { [COUNTS]: "auto" }, auto: { [COUNTS]: [1, 2, 3] } });
  const box = p.box("Filter counts to try");
  await type(box, "4-9");
  const tag = () => p.r.container.querySelector<HTMLElement>(".tags > *")!;
  const before = [tag().textContent, p.S[COUNTS]];
  // (a press on the tag takes no focus: the caret stays in the box)
  const kept = !(await fireEvent.mouseDown(tag()));
  await fireEvent.click(tag());
  await settled();
  expect({ before, kept, after: [p.S[COUNTS], box.value, tag().textContent, document.activeElement === box] }).toEqual({
    before: ["custom ↺", [4, 5, 6, 7, 8, 9]],
    kept: true,
    after: [[1, 2, 3], "1-3", "default", true],
  });
});

test("settings boxes: a mouse click on “custom ↺” with the caret in a number box shows the automatic value", async () => {
  const p = page(
    [{ title: "Website", rows: [{ label: "Around (Hz)", boxes: [{ path: "site.norm_hz", kind: "num" }] }] }],
    { "site.norm_hz": 1000 },
    { tags: { "site.norm_hz": "yours" }, auto: { "site.norm_hz": 500 } },
  );
  const box = p.box("Around (Hz)");
  await type(box, "123");
  const tag = p.r.container.querySelector<HTMLElement>(".tags > *")!;
  await fireEvent.mouseDown(tag);
  await fireEvent.click(tag);
  await settled();
  const nowTag = p.r.container.querySelector(".tags > *")?.textContent;
  expect([p.S["site.norm_hz"], box.value, nowTag, document.activeElement === box]).toEqual([500, "500", "default", true]);
});

test("settings boxes: ↑ ↓ and the wheel (only while the box has the focus) step a number box by its step, with no − and +", async () => {
  const p = page([BEST_FIT], { [COUNTS]: [4, 5, 6], [Q]: 0.5, [Q_TO]: [1, 2] });
  const q = p.box("Q from");
  q.focus();
  await key(q, "ArrowUp");
  await key(q, "ArrowUp");
  const keys = [q.value, p.S[Q]];
  await fireEvent.wheel(q, { deltaY: 120 });
  await settled();
  const wheel = q.value;
  p.box("Filter counts to try").focus();
  await fireEvent.wheel(q, { deltaY: -120 });
  await settled();
  const noFocus = [q.value, p.S[Q]];
  const buttons = p.r.container.querySelectorAll("button").length;
  expect({ keys, wheel, noFocus, buttons }).toEqual({ keys: ["0.7", 0.7], wheel: "0.6", noFocus: ["0.6", 0.6], buttons: 0 });
});

test(
  "settings boxes: ↑ in a “from” box one step under its lowest “to” value, and ↓ in a box at its lowest limit, " +
    "leave the number as it is",
  async () => {
    const got = [];
    for (const [start, k] of [
      [0.9, "ArrowUp"],
      [0.03, "ArrowDown"],
    ] as [number, string][]) {
      const p = page([BEST_FIT], { [COUNTS]: [4, 5, 6], [Q]: start, [Q_TO]: [1, 2] });
      const q = p.box("Q from");
      q.focus();
      await key(q, k);
      got.push([q.value, p.S[Q], q.getAttribute("aria-invalid")]);
      p.r.unmount();
    }
    expect(got).toEqual([
      ["0.9", 0.9, null],
      ["0.03", 0.03, null],
    ]);
  },
);

test("settings boxes: ↓ in a box with a bad text (abc) whose value is at its limit shows the value in use, its bad mark gone", async () => {
  const p = page([BEST_FIT], { [COUNTS]: [4, 5, 6], [Q]: 0.03, [Q_TO]: [1, 2] });
  const q = p.box("Q from");
  await type(q, "abc");
  const badBefore = q.getAttribute("aria-invalid");
  await key(q, "ArrowDown");
  expect([badBefore, q.value, q.getAttribute("aria-invalid"), p.S[Q]]).toEqual(["true", "0.03", null, 0.03]);
});

test("forms: a value that comes while you type in the box waits; with the caret elsewhere it shows", async () => {
  const p = page([{ title: "Saved files", rows: [{ label: "Extra headroom (dB)", boxes: [{ path: "export.extra_headroom", kind: "num" }] }] }], { "export.extra_headroom": 1 });
  const box = p.box("Extra headroom (dB)");
  box.focus();
  const typing = document.activeElement === box;
  p.S["export.extra_headroom"] = 7.5;
  await p.update();
  const kept = box.value;
  box.blur();
  await settled();
  await p.update();
  expect({ typing, kept: kept.includes("7.5"), shown: box.value }).toEqual({ typing: true, kept: false, shown: "7.5" });
});

test(
  "settings boxes: a wrong value turns the box red with its reason as its tooltip, and isn't used; its reason is said " +
    "as you leave the box or press Enter, not while you type; leaving a value past a limit moves it there and says " +
    "“Adjusted to …”; an emptied box shows the value in use again",
  async () => {
    const p = page([BEST_FIT], { [COUNTS]: [4, 5, 6], [Q]: 0.5, [Q_TO]: [1, 2] }, { allowed: (path) => (path === Q ? "Allowed: 0.03 to 27" : "") });
    const q = p.box("Q from");
    await type(q, "1.5");
    const wrong = { invalid: q.getAttribute("aria-invalid"), tip: q.getAttribute("aria-description"), said: [...p.said], used: p.S[Q] };
    await key(q, "Enter");
    const entered = [...p.said];
    q.blur();
    await settled();
    const left = [...p.said];
    // (put right before you leave it: nothing to say)
    await type(q, "1.5");
    await type(q, "0.5");
    q.blur();
    await settled();
    const right = [p.said.length, q.getAttribute("aria-invalid")];
    await type(q, "0.01");
    q.blur();
    await settled();
    const adjusted = { text: q.value, used: p.S[Q], said: p.said.at(-1), invalid: q.getAttribute("aria-invalid"), tip: q.getAttribute("aria-description") };
    await type(q, "");
    q.blur();
    await settled();
    expect({ wrong, entered, left, right, adjusted, emptied: q.value }).toEqual({
      wrong: { invalid: "true", tip: "Must be less than 1", said: [], used: 0.5 },
      entered: ["Must be less than 1"],
      left: ["Must be less than 1", "Must be less than 1"],
      right: [2, null],
      adjusted: { text: "0.03", used: 0.03, said: "Adjusted to 0.03 (allowed: 0.03 to 27)", invalid: null, tip: "Allowed: 0.03 to 27" },
      emptied: "0.03",
    });
  },
);

test("settings boxes: a text that was wrong because of its pair's other box is used once that box is changed: on leaving, and when the page asks for a wrong one", async () => {
  const p = page([BEST_FIT], { [COUNTS]: [4, 5, 6], [Q]: 0.5, [Q_TO]: [1, 2] });
  const q = p.box("Q from");
  const form = p.r.component as unknown as { wrong(): Promise<{ box: HTMLElement; words: string } | null> };
  await type(q, "1.5");
  expect(await form.wrong()).toEqual({ box: q, words: "Must be less than 1" });
  p.S[Q_TO] = [2, 3];
  await p.update();
  expect([await form.wrong(), p.S[Q], q.getAttribute("aria-invalid")]).toEqual([null, 1.5, null]);
  await type(q, "2.5");
  p.S[Q_TO] = [4];
  await p.update();
  q.blur();
  await settled();
  expect([p.S[Q], q.value, q.getAttribute("aria-invalid"), p.said]).toEqual([2.5, "2.5", null, []]);
});

test("settings boxes: after you typed a number the wheel scrolls the page and leaves the number; it steps it again after ↑ ↓, a new click in the box, or the focus given to it again", async () => {
  const p = page([BEST_FIT], { [COUNTS]: [4, 5, 6], [Q]: 0.4, [Q_TO]: [1, 2] });
  const q = p.box("Q from");
  /** The number after a notch down, and whether the page scrolls. */
  const wheel = async () => {
    const scrolls = await fireEvent.wheel(q, { deltaY: 120 });
    await settled();
    return [q.value, scrolls];
  };
  await type(q, "0.8");
  const typed = await wheel();
  await key(q, "Enter");
  const entered = await wheel();
  await key(q, "ArrowUp");
  const stepped = await wheel();
  await type(q, "0.6");
  await fireEvent.pointerDown(q);
  const clicked = await wheel();
  await type(q, "0.7");
  q.blur();
  q.focus();
  const again = await wheel();
  expect({ typed, entered, stepped, clicked, again }).toEqual({
    typed: ["0.8", true],
    entered: ["0.8", true],
    stepped: ["0.8", false],
    clicked: ["0.5", false],
    again: ["0.6", false],
  });
});

test(
  "settings boxes: Adjust the target's boxes have two small arrows at their right (“Increase (or press ↑)” and " +
    "“Decrease (or press ↓)”, named “<label> higher” and “<label> lower”, out of the Tab order) that step them as " +
    "↑ ↓ do",
  async () => {
    const p = page([{ rows: [{ label: "Q from", boxes: [{ path: Q, kind: "num", arrows: true }] }] }], { [Q]: 0.5, [Q_TO]: [1, 2] });
    const up = p.r.getByRole("button", { name: "Q from higher" });
    const down = p.r.getByRole("button", { name: "Q from lower" });
    await fireEvent.pointerDown(up, { button: 0 });
    await fireEvent.pointerUp(up);
    await settled();
    const afterUp = p.S[Q];
    await fireEvent.pointerDown(down, { button: 0 });
    await fireEvent.pointerUp(down);
    await settled();
    const q = p.box("Q from");
    q.focus();
    await key(q, "ArrowUp");
    expect({
      tips: [up.getAttribute("aria-description"), down.getAttribute("aria-description")],
      tab: [up.tabIndex, down.tabIndex],
      afterUp,
      afterDown: [q.value, p.S[Q]],
    }).toEqual({ tips: ["Increase (or press ↑)", "Decrease (or press ↓)"], tab: [-1, -1], afterUp: 0.6, afterDown: ["0.6", 0.6] });
  },
);

test("settings boxes: “custom ↺” reached with Tab and pressed with Space hands the setting back, and its box gets the focus as the tag turns to “default”", async () => {
  const p = page([BEST_FIT], { [COUNTS]: [4, 5, 6], [Q]: 0.5, [Q_TO]: [1, 2] }, { tags: { [COUNTS]: "yours" }, auto: { [COUNTS]: [1, 2, 3] } });
  const tag = p.r.getByRole("button", { name: "custom ↺" });
  tag.focus();
  await fireEvent.click(tag); // (Space on a button clicks it)
  await settled();
  const box = p.box("Filter counts to try");
  expect({ focus: document.activeElement === box, text: box.value, tag: p.r.container.querySelector(".tags > *")?.textContent }).toEqual({
    focus: true,
    text: "1-3",
    tag: "default",
  });
});

test(
  "settings boxes: “default”'s tooltip says how the default was set, else “Edit to make it custom”, and a click on " +
    "it does nothing; “custom ↺”'s says “Click to revert to default”",
  async () => {
    const p = page(
      [{ title: "Best fit", rows: [{ label: "Filter counts to try", boxes: [{ path: COUNTS, kind: "intlist" }] }, { label: "Q from", boxes: [{ path: Q, kind: "num" }] }] }],
      { [COUNTS]: [4, 5, 6], [Q]: 0.5, [Q_TO]: [1, 2] },
      { tags: { [COUNTS]: "auto", [Q]: "auto" }, why: { [COUNTS]: "Set for your measurement's peaks" }, auto: { [COUNTS]: [1, 2, 3] } },
    );
    const tips = () => [...p.r.container.querySelectorAll(".tags > *")].map((t) => [t.textContent, t.getAttribute("aria-description")]);
    const defaults = tips();
    await fireEvent.click(p.r.container.querySelector(".tags > *")!);
    const clicked = { S: p.S[COUNTS], tags: { ...p.tags } };
    p.tags[COUNTS] = "yours";
    await p.update();
    expect({ defaults, clicked, custom: tips()[0] }).toEqual({
      defaults: [
        ["default", "Set for your measurement's peaks"],
        ["default", "Edit to make it custom"],
      ],
      clicked: { S: [4, 5, 6], tags: { [COUNTS]: "auto", [Q]: "auto" } },
      custom: ["custom ↺", "Click to revert to default"],
    });
  },
);

test(
  "settings boxes: a row hides while it doesn't apply and keeps what it holds; a section whose rows all hide hides " +
    "with its heading, and shows again with them",
  async () => {
    const on = { rate: true };
    const p = page(
      [
        BEST_FIT,
        { title: "Saved files", rows: [{ label: "Impulse response sample rate", boxes: [{ path: "export.convolution_rate", kind: "num" }], show: () => on.rate }] },
      ],
      { [COUNTS]: [4, 5, 6], [Q]: 0.5, [Q_TO]: [1, 2], "export.convolution_rate": 48000 },
    );
    const shownParts = () => [...p.r.container.querySelectorAll(".head, .field")].filter((el) => !el.hasAttribute("hidden")).map((el) => el.querySelector(".label")?.textContent ?? el.textContent);
    const all = shownParts();
    const rate = p.box("Impulse response sample rate");
    rate.focus();
    rate.value = "4410";
    on.rate = false;
    await p.update();
    const hidden = shownParts();
    on.rate = true;
    await p.update();
    expect({ all, hidden, back: shownParts(), same: p.box("Impulse response sample rate") === rate }).toEqual({
      all: ["Best fit", "Filter counts to try", "Q from", "Saved files", "Impulse response sample rate"],
      hidden: ["Best fit", "Filter counts to try", "Q from"],
      back: ["Best fit", "Filter counts to try", "Q from", "Saved files", "Impulse response sample rate"],
      same: true,
    });
  },
);

test("settings boxes: the answers to a box typed in fast come in the order asked, and the last text's answer stays", async () => {
  const p = page([BEST_FIT], { [COUNTS]: [4, 5, 6], [Q]: 0.5, [Q_TO]: [1, 2] });
  const box = p.box("Filter counts to try");
  box.focus();
  for (const t of ["4", "4-", "4-7"]) {
    box.value = t;
    await fireEvent.input(box);
  }
  await settled();
  expect({ asked: p.rules.asked, used: p.S[COUNTS], invalid: box.getAttribute("aria-invalid") }).toEqual({
    asked: [`typed ${COUNTS} 4`, `typed ${COUNTS} 4-`, `typed ${COUNTS} 4-7`],
    used: [4, 5, 6, 7],
    invalid: null,
  });
});
