// What the three windows show in their pictures (tests\others\pictures.mjs), made up: the measurements of one model,
// a run, and History. 1.7.17's windows were pictured with the same (pictures.mjs, data).

import type { CmpItem } from "../../src/lib/api/types/CmpItem.gen";
import { at, entry, filters, type Entry } from "../history/stand";
import { result, run } from "../results/given";
import { answer, item, NOTE, RIGS } from "./stand";

const TARGET = "Diffuse field 5128 -1dB per octave (AutoEq)";
const good = (words: string) => ({ sign: "+", words });
const bad = (words: string) => ({ sign: "−", words });
const one = (k: number, more: Partial<CmpItem>) => item(k, { name: "Truthear Gate", ...more });

export const OTHERS = answer(
  [
    one(0, {
      name: "Truthear GATe - B&K 5128, 10 seatings", source: "Files on this PC", score: 94, n_files: 10, dev: 0.4, also: ["Hangout.Audio 5128"],
      reasons: [good("Same rig as your target"), good("Average of 10 seatings"), good("Reaches 20 kHz")],
    }),
    one(1, { source: "Hangout.Audio 5128", score: 81, reasons: [good("Same rig as your target"), bad("One seating only")] }),
    one(2, { name: "Truthear Gate (wide bore tips)", source: "Super* Review", score: 74, variant: "wide bore tips", reasons: [good("Same rig as your target"), bad("Other ear tips: wide bore tips")] }),
    one(3, {
      source: "HypetheSonics", rig: "711", rig_name: RIGS["711"], sure: false, score: 48,
      reasons: [bad("Another rig than your target's: off above about 2 kHz"), bad("Its rig is a guess, from the website"), bad("Stops at 16 kHz")],
    }),
    one(4, { source: "oratory1990", rig: "43AG", rig_name: RIGS["43AG"], score: 41, reasons: [bad("Another rig than your target's: off above about 2 kHz")] }),
  ],
  {
    query: "Truthear Gate", target: `${TARGET}.csv`, how: "from its name",
    errors: ["Truthear Gate (Listener): The website didn't answer in 20 seconds."],
    links: [
      { id: "l1", name: "Truthear Gate", site: "RTINGS.com", rig: "B&K 5128", link: "https://example.invalid/gate" },
      { id: "l2", name: "Truthear Gate (deep fit)", site: "Precogvision", rig: "711", link: "https://example.invalid/deep" },
    ],
  },
);
export const OTHERS_NOTED = answer([3, 4, 5].map((k) => one(k, { source: `Site ${k}`, rig: "711", rig_name: RIGS["711"], score: 58 - 5 * k })), {
  query: "Truthear Gate", target: `${TARGET}.csv`, note: NOTE,
});
export const OTHERS_NONE = answer([], { query: "No such model", target: `${TARGET}.csv` });

export const RUN = run(
  [3, 5, 6, 7, 8, 10].flatMap((n) =>
    [1, 2, 3, 5].map((q, j) =>
      result(n * 10 + q, {
        rows: n - 1, low_shelf: true, n_filters: q === 1 && n > 7 ? 7 : n, q_max: q, rms: Math.round((1.5 / n + 0.12 / (j + 1)) * 1000) / 1000,
        ear: n > 6 && q > 1 ? 0.2 : 0.6, max_boost: 3 + j + n / 5, preamp: -(3 + j + n / 5) - 0.23,
      }),
    ),
  ),
  { pick: 72, shown: 72 },
);
export const BANDS = run(
  [5, 7, 10, 15, 31].map((n, i) => result(i, { engine: "graphic", n_filters: n, rms: 2.4 / n, q_max: Math.round((n / 7) * 100) / 100 })),
  { pick: 2, shown: 2, run: 3 },
);

export const HISTORY: Entry[] = [
  entry(0, { when: new Date(2026, 10, 18, 18, 3).getTime() / 1000, device: "Sennheiser HD 600", target: "Harman 2018 over-ear", mode: "autoeq", label: "AutoEq", n_filters: 10, rms: 0.31, preamp: -6.2, saved: false }),
  entry(1, { when: at(3, "21:12"), device: "Moondrop Blessing 3", target: TARGET, n_filters: 7, rms: 0.29, preamp: -4.7, result: { engine: "graphic" } }),
  entry(2, { when: at(1, "09:41"), device: "Truthear GATe - B&K 5128, 10 seatings", target: TARGET, mode: "manual", label: "Manual (edited)", n_filters: 5, rms: 0.62, preamp: -3.1, saved: false }),
  entry(3, { when: at(0, "00:02"), device: "Truthear GATe - B&K 5128, 10 seatings", target: "JM-1 with a 10 dB bass shelf", n_filters: 6, rms: 0.24, preamp: -5.55 }),
  entry(4, { when: at(0, "00:05"), device: "Truthear GATe - B&K 5128, 10 seatings", target: TARGET, filters: filters(7), rms: 0.19, preamp: -6.63 }),
];
