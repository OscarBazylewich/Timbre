// The page of the Guide's pictures (pictures.html, served by Vite while pictures.mjs takes them): the Guide of the
// engine's tests over Make an EQ or the tracer, a demo stopped at one of its lines.

import "../../src/theme/tokens.css";
import "../../src/theme/base.css";
import "../../src/theme/controls.css";
import "../../src/theme/focus.css";
import { mount, tick } from "svelte";
import { openGuide, type Guide } from "../../src/lib/guide";
import { standIn } from "../../src/lib/api/mock";
import { bubbleLayer } from "../../src/lib/ui";
import { Shell } from "../../src/screens/main/shell.svelte";
import Window from "../../src/screens/main/Window.svelte";
import Tracer from "../../src/screens/tracer/Window.svelte";
import { FILTERS, Studio } from "../eq/fixture";
import { giveParts, stand } from "../eq/parts";
import WithParts from "../eq/WithParts.svelte";
import { STATES, Stand } from "../tracer/stand";
import { eqSteps, traceSteps } from "./steps";

export interface Look {
  page?: "eq" | "tracer";
  /** its number, from 1 */
  step: number;
  /** the demo's line (from 1) that plays, and how long it has (ms); left out: before the demo */
  line?: number;
  after?: number;
  list?: boolean;
}

const pause = (ms: number) => new Promise((r) => setTimeout(r, ms));

async function eq(): Promise<Guide> {
  giveParts();
  standIn(new Studio().handlers());
  const shell = new Shell();
  mount(Window, { target: document.body, props: { shell, code: async (screen) => (screen === "eq" ? WithParts : null) } });
  while (shell.eq !== "ready") await pause(10);
  const page = stand.eq!;
  page.showEq({ id: "1#1", filters: FILTERS });
  while (!page.numbers) await pause(10);
  await tick();
  return openGuide(eqSteps(page), { host: ".make-eq" });
}

async function tracer(): Promise<Guide> {
  standIn({});
  const to = new Stand(STATES.traced);
  const white = Array(STATES.traced.width * STATES.traced.height * 4).fill(250);
  to.pixels = () => white;
  to.install();
  mount(Tracer, { target: document.body });
  while (!document.querySelector(".stage")) await pause(10);
  await pause(200);
  return openGuide(traceSteps(), { host: ".tracer" });
}

async function show({ page = "eq", step, line, after = 0, list }: Look): Promise<string> {
  bubbleLayer();
  await document.fonts.ready;
  const guide = await (page === "eq" ? eq() : tracer());
  await guide.settled;
  await guide.go(step - 1);
  // (this one's demo doesn't start by itself in a picture of the step alone)
  if (line === undefined || !guide.glide) await pause(700);
  if (line === undefined && guide.playing) guide.stopDemo();
  if (line !== undefined && guide.glide) {
    guide.setSpeed(4);
    guide.play();
    while (guide.line < line - 1) await pause(5);
    guide.setSpeed(2);
    await pause(after);
    guide.pause();
  }
  if (list) guide.openList();
  await pause(200);
  return guide.errors.join("; ");
}
Object.assign(window, { show });
document.documentElement.dataset.ready = "";
