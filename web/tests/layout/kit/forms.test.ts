// Where the settings boxes go (src\lib\forms\Form.svelte, in demo I's Settings grid; SH-FO-10, 12, EQ-SET-02), and
// the fold they sit in (lib\ui\Fold.svelte), in Edge. Ported from tests\ui\test_forms.py's checks of the layout and
// the folds. Two are renamed because demo I decides the fold's look (T11): no fill under the pointer, no chevron on
// the Target card's Adjust (a symbol there), and the content under the title's words, as demo I's Settings:
//   "folds: Windows 11's chevrons (pointing right when closed, down when open), the fold's and the Target card's
//    Adjust's, and a fill when pointed at, as Windows 11's expanders; light and dark"
//   "folds: a fold's chevron and its content start at a card's inset (theme_sheet's CARD), as a card's title and
//    content do; light and dark"
// are the first two checks below.

import { afterEach, expect, test } from "vitest";
import { createRawSnippet } from "svelte";
import { render } from "@testing-library/svelte";
import { commands } from "vitest/browser";
import Form, { LONG, SHORT } from "../../../src/lib/forms/Form.svelte";
import Fold from "../../../src/lib/ui/Fold.svelte";
import type { BoxRules, Section, Tag } from "../../../src/lib/forms/types";
import { apart, computed, drawn, hexOf, nextFrame, pixelsOf, windowColour } from "../drawn";

const rules: BoxRules = {
  typed: async () => ({ do: "bad", words: "" }),
  left: async () => ({ value: null, show: null, say: null }),
  step: async () => ({ do: "nothing" }),
};

afterEach(() => {
  document.body.querySelectorAll(":scope > .form-host").forEach((d) => d.remove());
});

function host(width: number): HTMLElement {
  const d = document.createElement("div");
  d.className = "form-host";
  d.style.cssText = `width: ${width}px; padding: 8px`;
  document.body.append(d);
  return d;
}

function form(width: number, sections: Section[], extra: { tags?: Record<string, Tag>; texts?: Record<string, string>; values?: Record<string, unknown> } = {}) {
  const h = host(width);
  const r = render(Form, {
    target: h,
    props: { sections, texts: extra.texts ?? {}, values: extra.values ?? {}, tags: extra.tags ?? {}, rules, onchange: () => {}, say: () => {} },
  });
  return { h, r };
}

const at = (el: Element) => el.getBoundingClientRect();
const boxOf = (h: HTMLElement, path: string) => h.querySelector<HTMLElement>(`[data-guide='box:${path}']`)!;
const labelOf = (h: HTMLElement, text: string) => [...h.querySelectorAll<HTMLElement>(".label, .head")].find((l) => l.textContent === text)!;

/** The ink of a picture of `el` (its pixels away from the window's colour): its box. */
async function ink(selector: string): Promise<{ w: number; h: number }> {
  await nextFrame();
  const el = document.querySelector(selector)!;
  const { width, height } = el.getBoundingClientRect();
  const px = await pixelsOf(await commands.picture(selector));
  const bg = drawn(windowColour());
  let [x0, y0, x1, y1] = [Infinity, Infinity, -1, -1];
  for (let y = 0; y < Math.floor(height); y++) {
    for (let x = 0; x < Math.floor(width); x++) {
      if (apart(px(x, y), bg) > 40) {
        x0 = Math.min(x0, x);
        y0 = Math.min(y0, y);
        x1 = Math.max(x1, x);
        y1 = Math.max(y1, y);
      }
    }
  }
  return { w: x1 - x0 + 1, h: y1 - y0 + 1 };
}

test("folds: Windows 11's chevrons (pointing right when closed, down when open), in the words' colour; light and dark", async () => {
  const seen: Record<string, unknown> = {};
  for (const look of ["light", "dark"] as const) {
    await commands.colorScheme(look);
    const h = host(700);
    const f = render(Fold, { target: h, props: { title: "Settings", summary: "Fit range 20 Hz–10 kHz" } });
    const chev = h.querySelector<SVGElement>("svg.chev")!;
    chev.id = "fold-chevron";
    const closed = await ink("#fold-chevron");
    h.querySelector("details")!.open = true;
    await nextFrame();
    const open = await ink("#fold-chevron");
    seen[look] = {
      closedPointsRight: closed.h > closed.w,
      openPointsDown: open.w > open.h,
      colour: hexOf(drawn(getComputedStyle(chev).stroke === "none" ? getComputedStyle(chev).color : getComputedStyle(chev).color)) === hexOf(drawn(computed("var(--ink)", "color"))),
    };
    f.unmount();
    h.remove();
  }
  await commands.colorScheme("light");
  const want = { closedPointsRight: true, openPointsDown: true, colour: true };
  expect(seen).toEqual({ light: want, dark: want });
});

test("folds: a fold's content starts under its title's words, its chevron at the fold's left edge, as demo I's Settings; light and dark", async () => {
  const seen: Record<string, unknown> = {};
  for (const look of ["light", "dark"] as const) {
    await commands.colorScheme(look);
    const h = host(1000);
    const content = createRawSnippet(() => ({ render: () => `<div class="slot"></div>` }));
    const f = render(Fold, { target: h, props: { title: "Settings", open: true, children: content } });
    const slot = h.querySelector<HTMLElement>(".slot")!;
    render(Form, {
      target: slot,
      props: {
        sections: [{ title: "Fit", rows: [{ label: "Same sound below (dB)", boxes: [{ path: "scoring.ear_db", kind: "num" }] }] }],
        texts: { "scoring.ear_db": "0.25" },
        rules,
        onchange: () => {},
        say: () => {},
      },
    });
    await nextFrame();
    const fold = at(h.querySelector("details")!);
    const words = at(h.querySelector("summary .strong")!);
    const chev = at(h.querySelector("summary svg.chev")!);
    seen[look] = {
      chevronAtTheEdge: Math.abs(chev.left - fold.left) <= 1,
      headingUnderTheWords: Math.abs(at(labelOf(h, "Fit")).left - words.left) <= 1,
      labelUnderTheWords: Math.abs(at(labelOf(h, "Same sound below (dB)")).left - words.left) <= 1,
      boxUnderTheWords: Math.abs(at(boxOf(h, "scoring.ear_db")).left - words.left) <= 1,
    };
    f.unmount();
    h.remove();
  }
  await commands.colorScheme("light");
  const want = { chevronAtTheEdge: true, headingUnderTheWords: true, labelUnderTheWords: true, boxUnderTheWords: true };
  expect(seen).toEqual({ light: want, dark: want });
});

test(
  "settings boxes: each label is directly above its box, a section's first box starts where the form's first does, " +
    "a row that shows moves no other box, the section headings in line with the labels under them",
  async () => {
    const wide = { on: false };
    const sections: Section[] = [
      { title: "Best fit", rows: [{ label: "Filter counts to try", boxes: [{ path: "best_fit.filter_counts", kind: "intlist" }] }, { label: "Shelf", boxes: [{ path: "best_fit.low_shelf", kind: "check", text: "Low shelf" }] }] },
      { title: "Website", rows: [{ label: "Which website to copy", boxes: [{ path: "site.profile", kind: "choice", choices: [{ value: "a", text: "listener800" }] }] }, { label: "Around (Hz)", boxes: [{ path: "site.norm_hz", kind: "num" }] }] },
      {
        title: "Saved files",
        rows: [
          { label: "Extra headroom (dB)", boxes: [{ path: "export.extra_headroom", kind: "num" }] },
          { label: "Impulse response sample rate", boxes: [{ path: "export.convolution_rate", kind: "num" }], show: () => wide.on },
        ],
      },
    ];
    const { h, r } = form(700, sections, { values: { "site.profile": "a" } });
    await nextFrame();
    const x = (el: Element) => Math.round(at(el).left);
    const boxes = () =>
      Object.fromEntries(
        [...h.querySelectorAll<HTMLElement>("[data-guide^='box:']")]
          .filter((b) => b.checkVisibility())
          .map((b) => [b.dataset.guide, [x(b), Math.round(at(b).top)]]),
      );
    const before = boxes();
    const seen = {
      counts: x(labelOf(h, "Filter counts to try")) === x(boxOf(h, "best_fit.filter_counts")),
      website: x(labelOf(h, "Which website to copy")) === x(boxOf(h, "site.profile")),
      firstBoxes: [x(boxOf(h, "site.profile")), x(boxOf(h, "export.extra_headroom"))].every((v) => v === x(boxOf(h, "best_fit.filter_counts"))),
      headings: [
        ["Best fit", "Filter counts to try"],
        ["Website", "Which website to copy"],
        ["Saved files", "Extra headroom (dB)"],
      ].every(([a, b]) => Math.abs(x(labelOf(h, a)) - x(labelOf(h, b))) <= 1),
    };
    wide.on = true;
    await r.rerender({ sections: [...sections] });
    await nextFrame();
    const after = boxes();
    const moved = Object.keys(before).filter((k) => JSON.stringify(before[k]) !== JSON.stringify(after[k]));
    expect({ ...seen, moved, hidden: !("box:export.convolution_rate" in before), shows: "box:export.convolution_rate" in after }).toEqual({
      counts: true,
      website: true,
      firstBoxes: true,
      headings: true,
      moved: [],
      hidden: true,
      shows: true,
    });
  },
);

test(
  'settings boxes: a "from … to" pair is exactly as wide as one long box, its tags after it in the tags\' column ' +
    "(never on a box), and a tick box's long words are not cut when the form is wide enough",
  async () => {
    const long = "Convolution impulse response: Viper4Android, JamesDSP, EasyEffects, Roon, foobar2000 (.wav)";
    const { h } = form(
      1100,
      [
        {
          title: "Best fit",
          rows: [
            { label: "Filters from (Hz)", boxes: [{ path: "a.0", kind: "num" }, { path: "a.1", kind: "num" }] },
            { label: "Layout", boxes: [{ path: "best_fit.layout", kind: "choice", choices: [{ value: "x", text: "Parametric" }] }] },
            { label: "", boxes: [{ path: "export.convolution", kind: "check", text: long }] },
          ],
        },
      ],
      { tags: { "a.0": "yours", "a.1": "auto", "best_fit.layout": "auto" }, values: { "best_fit.layout": "x" } },
    );
    await nextFrame();
    const a = at(boxOf(h, "a.0"));
    const b = at(boxOf(h, "a.1"));
    const layout = at(boxOf(h, "best_fit.layout"));
    const pairTags = [...boxOf(h, "a.1").closest(".field")!.querySelectorAll(".tags > *")].map(at);
    const layoutTag = at(boxOf(h, "best_fit.layout").closest(".field")!.querySelector(".tags > *")!);
    const conv = boxOf(h, "export.convolution").closest("label")!;
    const words = conv.querySelector<HTMLElement>(".words")!;
    const onABox = pairTags.some((t) => [a, b].some((bx) => t.left < bx.right && bx.left < t.right));
    expect({
      pair: Math.round(b.right - a.left),
      long: Math.round(layout.width),
      tagsTwo: pairTags.length,
      onABox,
      tagsAfter: pairTags[0].left >= b.right,
      sameGap: Math.round(pairTags[0].left - b.right) === Math.round(layoutTag.left - layout.right),
      notCut: words.scrollWidth <= words.clientWidth + 1 && words.scrollHeight <= words.clientHeight + 1,
    }).toEqual({ pair: LONG, long: LONG, tagsTwo: 2, onABox: false, tagsAfter: true, sameGap: true, notCut: true });
  },
);

test("settings boxes: after a cell that ends its group's row, the next cell starts a row at the left, though the width holds more cells", async () => {
  const { h } = form(1600, [
    {
      title: "Saved files",
      rows: [
        { label: "", boxes: [{ path: "export.apo", kind: "check", text: "Equalizer APO / squig.link filters (.txt)" }] },
        { label: "", boxes: [{ path: "export.graphic", kind: "check", text: "GraphicEQ for Wavelet (.txt)" }], endsRow: true },
        { label: "More headroom (dB)", boxes: [{ path: "export.extra_headroom", kind: "num" }] },
        { label: "Q from", boxes: [{ path: "best_fit.q_min", kind: "num" }, { path: "best_fit.q_max", kind: "numlist" }] },
      ],
    },
  ]);
  await nextFrame();
  const cell = (path: string) => at(boxOf(h, path).closest(".field")!);
  const [apo, graphic, head] = [cell("export.apo"), cell("export.graphic"), cell("export.extra_headroom")];
  expect({ sameRow: apo.top === graphic.top, below: head.top > graphic.top, left: head.left === apo.left, threeColumns: graphic.left > apo.left }).toEqual({
    sameRow: true,
    below: true,
    left: true,
    threeColumns: true,
  });
});

test("settings boxes: a “from” number and its list of “to” values are one pair as wide as one long box (the number short)", async () => {
  const { h } = form(1100, [{ title: "Best fit", rows: [{ label: "Q from", boxes: [{ path: "best_fit.q_min", kind: "num" }, { path: "best_fit.q_max", kind: "numlist" }] }] }]);
  await nextFrame();
  const lo = at(boxOf(h, "best_fit.q_min"));
  const hi = at(boxOf(h, "best_fit.q_max"));
  expect({ short: Math.round(lo.width), pair: Math.round(hi.right - lo.left) }).toEqual({ short: SHORT, pair: LONG });
});

test(
  "settings boxes: cells in as many columns as the form's width holds, each at least 470 px (two in 1000 px, one in " +
    "700 px); a number box 110 px wide, every other box 360 px",
  async () => {
    const sections: Section[] = [
      {
        title: "Fit",
        rows: [
          { label: "Same sound below (dB)", boxes: [{ path: "scoring.ear_db", kind: "num" }] },
          { label: "Filter counts to try", boxes: [{ path: "best_fit.filter_counts", kind: "intlist" }] },
          { label: "Best result", boxes: [{ path: "scoring.pick", kind: "choice", choices: [{ value: "fewest", text: "Fewest filters for the same sound" }] }] },
        ],
      },
    ];
    const columns = async (width: number) => {
      const { h, r } = form(width, sections, { values: { "scoring.pick": "fewest" } });
      await nextFrame();
      const lefts = new Set([...h.querySelectorAll(".field")].map((c) => Math.round(at(c).left)));
      const widths = ["scoring.ear_db", "best_fit.filter_counts", "scoring.pick"].map((p) => Math.round(at(boxOf(h, p)).width));
      const cellsWide = [...h.querySelectorAll(".field")].every((c) => at(c).width >= 470 || at(c).width >= at(h).width - 40);
      r.unmount();
      h.remove();
      return { columns: lefts.size, widths, cellsWide };
    };
    expect({ wide: await columns(1000), narrow: await columns(700) }).toEqual({
      wide: { columns: 2, widths: [SHORT, LONG, LONG], cellsWide: true },
      narrow: { columns: 1, widths: [SHORT, LONG, LONG], cellsWide: true },
    });
  },
);
