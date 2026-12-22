// The page of the pictures of the tracer's Guide (pictures.html, served by Vite while pictures.mjs takes them): the
// real Guide over the sample graph, a step's demo held at one of its lines.

import "../../src/theme/tokens.css";
import "../../src/theme/base.css";
import "../../src/theme/controls.css";
import "../../src/theme/focus.css";
import { mount } from "svelte";
import start from "../../src/lib/guide/steps/tracer/start";
import { standIn } from "../../src/lib/api/mock";
import { bubbleLayer } from "../../src/lib/ui";
import { Tracer } from "../../src/screens/tracer/tracer.svelte";
import Window from "../../src/screens/tracer/Window.svelte";
import { STATES, Stand } from "../tracer/stand";
import { SAMPLE_TRACED, withSample } from "./session";

export interface Look {
  /** its number, from 1 */
  step: number;
  /** the demo's line (from 1) that plays, and how long it has (ms); left out: before the demo */
  line?: number;
  after?: number;
}

const pause = (ms: number) => new Promise((r) => setTimeout(r, ms));

/** A graph as a website has it: a grid and two curves on white. */
function graph(width: number, height: number): number[] {
  const canvas = Object.assign(document.createElement("canvas"), { width, height });
  const ctx = canvas.getContext("2d")!;
  ctx.fillStyle = "#fff";
  ctx.fillRect(0, 0, width, height);
  ctx.strokeStyle = "#d5d5d5";
  for (let i = 0; i <= 10; i++) {
    for (const [x0, y0, x1, y1] of [[0, (i * height) / 10, width, (i * height) / 10], [(i * width) / 10, 0, (i * width) / 10, height]]) {
      ctx.beginPath();
      ctx.moveTo(x0, y0);
      ctx.lineTo(x1, y1);
      ctx.stroke();
    }
  }
  // (the curves where the stand-in's traced lines are, whole)
  SAMPLE_TRACED.traces!.forEach((rows, i) => {
    ctx.strokeStyle = ["#e8743b", "#2a6fdb"][i];
    ctx.lineWidth = 4;
    ctx.beginPath();
    rows.forEach((y, x) => y !== null && ctx.lineTo(x, y));
    ctx.stroke();
  });
  return [...ctx.getImageData(0, 0, width, height).data];
}

async function show({ step, line, after = 0 }: Look): Promise<string> {
  let tracer: Tracer | undefined;
  const begins = Tracer.prototype.start;
  Tracer.prototype.start = function (this: Tracer) {
    tracer = this;
    return begins.call(this);
  };
  standIn({});
  const note = "Detected 28 frequency grid lines (20 Hz–20 kHz). Verify against the image labels.";
  const stand = withSample(new Stand(STATES.empty), (s) => ({ ...s, axis_note: note }));
  stand.pixels = () => graph(STATES.opened.width, STATES.opened.height);
  stand.install();
  mount(Window, { target: document.body });
  bubbleLayer();
  await document.fonts.ready;
  while (!document.querySelector(".drop")) await pause(10);
  const guide = await start(tracer!);
  await guide.settled;
  guide.stopDemo();
  await guide.go(step - 1);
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
  await pause(200);
  return guide.errors.join("; ");
}
Object.assign(window, { show });
document.documentElement.dataset.ready = "";
