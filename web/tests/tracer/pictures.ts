// The page of the tracer's pictures (pictures.html, served by Vite while pictures.mjs takes them): the tracer's window
// over the stand-in of its tests, with the Guide's sample graph as its picture. The script sets window.sample (the
// graph as a data: address) and calls show(state, change).

import "../../src/theme/tokens.css";
import "../../src/theme/base.css";
import "../../src/theme/controls.css";
import "../../src/theme/focus.css";
import { mount } from "svelte";
import App from "../../src/App.svelte";
import { standIn } from "../../src/lib/api/mock";
import type { TraceState } from "../../src/lib/api/types/TraceState.gen";
import { STATES, Stand } from "./stand";

type Page = {
  sample: string;
  show: (state: keyof typeof STATES, change?: Partial<TraceState>) => Promise<void>;
  __TAURI_INTERNALS__: { invoke: (cmd: string, args: unknown) => Promise<unknown> };
};
const page = window as unknown as Page;

async function pixels(address: string): Promise<ArrayBuffer> {
  const image = new Image();
  image.src = address;
  await image.decode();
  const canvas = new OffscreenCanvas(image.naturalWidth, image.naturalHeight);
  const ctx = canvas.getContext("2d") as OffscreenCanvasRenderingContext2D;
  ctx.drawImage(image, 0, 0);
  return ctx.getImageData(0, 0, canvas.width, canvas.height).data.buffer as ArrayBuffer;
}

page.show = async (state, change = {}) => {
  standIn({});
  const stand = new Stand({ ...STATES[state], ...change }).install();
  stand.on("trace_set", ({ value }) => (value === "abc" ? { says: { bad: "Enter a number" } } : undefined));
  // (the stand-in's answers go through JSON; the picture's bytes come as Rust sends them)
  const { invoke } = page.__TAURI_INTERNALS__;
  page.__TAURI_INTERNALS__.invoke = (cmd, args) => (cmd === "trace_picture" ? pixels(page.sample) : invoke(cmd, args));
  mount(App, { target: document.body, props: { label: "tracer" } });
  await document.fonts.ready;
};
document.documentElement.dataset.ready = "";
