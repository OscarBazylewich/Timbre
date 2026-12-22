// Runs made up for All results, as Your result gives them to its window (card.svelte.ts, openResults).

import type { About, Given } from "../../src/screens/results/results";

export function result(id: number, more: Partial<About> = {}): About {
  return {
    id, rms: 0.5, n_filters: 4, rows: 4, q_max: 2, max_boost: 5.8, preamp: -6.63, ear: 1, low_shelf: false, high_shelf: false,
    yours: 0, freq_low: 20, freq_high: 19000, gain_min: -12, gain_max: 12, ...more,
  };
}

export function run(results: About[], more: Partial<Given> = {}): Given & { count: number } {
  const best = [...results].sort((a, b) => a.rms! - b.rms!)[0].id;
  return { mode: "best_fit", run: 1, pick: best, ear_db: 0.25, results, shown: best, count: results.length, ...more };
}

/** 4, 6 and 8 filters by maximum Q 2, 4 and 6, two results each: 18. */
export const EIGHTEEN = [4, 6, 8].flatMap((n) =>
  [2, 4, 6].flatMap((q) =>
    [0, 1].map((k) =>
      result(n * 100 + q * 10 + k, { n_filters: n, rows: n, q_max: q, rms: 0.2 + 0.01 * (8 - n) + 0.002 * q + k * 0.0001 }),
    ),
  ),
);

/** A run of 1 to 9 filters, each with a low shelf, by six maximum Qs; at Q 1 only 6 filters were kept. */
export const NINE_BY_SIX = Array.from({ length: 9 }, (_, i) => i + 1).flatMap((n) =>
  [1, 1.5, 2, 3, 4, 5].map((q) =>
    result(n * 100 + q * 10, {
      rows: n, n_filters: q > 1 || n < 6 ? n + 1 : 6, q_max: q, max_boost: 10, low_shelf: true, rms: 0.05 + 0.1 * (10 - n) + 0.01 * q,
      ear: n > 7 ? 0.2 : 1,
    }),
  ),
);
