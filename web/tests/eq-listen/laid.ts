// Listen on Make an EQ's page as Edge lays it out, for the layout tests (tests\layout\eq\listen-*.test.ts).

import { page } from "vitest/browser";
import { standIn } from "../../src/lib/api/mock";
import { tick } from "svelte";
import { drawnAgain } from "../eq-filters/laid";
import { openListen, type Open } from "./fixture";

export async function laidOut(width: number, height: number, o: Open & { result?: boolean } = {}) {
  await page.viewport(width, height);
  const host = document.createElement("div");
  host.style.cssText = "position: fixed; inset: 0";
  document.body.append(host);
  const w = await openListen(standIn, { target: host, ...o });
  if (o.result) w.eq.pane = "result";
  await tick();
  await drawnAgain();
  return {
    ...w,
    get eq() {
      return w.eq;
    },
    panel: w.c.querySelector<HTMLElement>(".panel")!,
    async size(width: number, height: number) {
      await page.viewport(width, height);
      await drawnAgain();
    },
    async drawn() {
      await w.done();
      await drawnAgain();
    },
  };
}
export type Laid = Awaited<ReturnType<typeof laidOut>>;
