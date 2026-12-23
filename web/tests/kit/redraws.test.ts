// The redraw counter (tests\kit\redraws.ts, TS-T42), shown on a stand-in part with and without the Svelte trial's
// mistake: an effect that reads a value and writes it again redraws without end, which svelte-check doesn't see.

import { expect, test, vi } from "vitest";
import { render } from "@testing-library/svelte";
import Looping from "./Looping.svelte";
import { redraws } from "./index";

test("redraws: a click that changes one line redraws once, and the page is quiet after it", async () => {
  const r = render(Looping);
  const got = await redraws(r.container, () => r.getByRole("button", { name: "Add filter" }).click());
  r.unmount();
  expect({ redraws: got.redraws, quiet: got.quiet, line: got.changes >= 1 }).toEqual({ redraws: 1, quiet: true, line: true });
});

test(
  "redraws: an effect that reads a value and writes it again a turn later redraws without end, and the counter " +
    "says so: it reaches its limit, never quiet",
  async () => {
    const r = render(Looping, { loop: true });
    const got = await redraws(r.container, () => {}, { limit: 30 });
    r.unmount();
    expect({ quiet: got.quiet, many: got.redraws >= 30 }).toEqual({ quiet: false, many: true });
  },
);

test("redraws: on a busy PC, where each turn comes 60 ms late, one that redraws without end isn't taken for quiet", async () => {
  // (a clock that jumps by 60 ms at each look, as when the PC gave the page no turn meanwhile)
  let late = 0;
  const now = performance.now.bind(performance);
  const clock = vi.spyOn(performance, "now").mockImplementation(() => now() + (late += 60));
  try {
    const r = render(Looping, { loop: true });
    const got = await redraws(r.container, () => {}, { limit: 30, longestMs: 60_000 });
    r.unmount();
    expect({ quiet: got.quiet, many: got.redraws >= 30 }).toEqual({ quiet: false, many: true });
  } finally {
    clock.mockRestore();
  }
});
