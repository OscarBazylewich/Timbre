// Colours as Edge draws them, for the layout tests.

import { timeLimit } from "../kit/time";
import type { Rgba } from "../theme/colour";

const canvas = document.createElement("canvas");
canvas.width = canvas.height = 1;
const pen = canvas.getContext("2d", { willReadFrequently: true })!;

/** A CSS colour (any form the engine reads: rgb(), oklab(), a system colour…) as drawn over `under` (opaque). */
export function drawn(css: string, under: string = "#ffffff"): Rgba {
  pen.clearRect(0, 0, 1, 1);
  pen.fillStyle = under;
  pen.fillRect(0, 0, 1, 1);
  pen.fillStyle = css;
  pen.fillRect(0, 0, 1, 1);
  const [r, g, b] = pen.getImageData(0, 0, 1, 1).data;
  return { r: r / 255, g: g / 255, b: b / 255, a: 1 };
}

/** A colour as "#rrggbb". */
export function hexOf(c: Rgba): string {
  return `#${[c.r, c.g, c.b].map((x) => Math.round(x * 255).toString(16).padStart(2, "0")).join("")}`;
}

/** The largest difference of two colours in one of red, green and blue (0 to 255). */
export function apart(a: Rgba, b: Rgba): number {
  return Math.max(...(["r", "g", "b"] as const).map((k) => Math.round(Math.abs(a[k] - b[k]) * 255)));
}

/** What the page's window is drawn in now (its --bg). */
export function windowColour(): string {
  return getComputedStyle(document.body).backgroundColor;
}

/** A probe element's computed colour for `value` in property `prop` (a token: "var(--muted)"). */
export function computed(value: string, prop: "color" | "background-color" = "background-color"): string {
  const probe = document.createElement("div");
  probe.style.setProperty(prop, value);
  document.body.append(probe);
  const out = getComputedStyle(probe).getPropertyValue(prop);
  probe.remove();
  return out;
}

/** The colour at a point of a picture (a PNG in base64, as the picture command gives it), read back through a
 * canvas. */
export async function pixelsOf(png: string): Promise<(x: number, y: number) => Rgba> {
  const img = new Image();
  img.src = `data:image/png;base64,${png}`;
  await img.decode();
  const c = document.createElement("canvas");
  c.width = img.naturalWidth;
  c.height = img.naturalHeight;
  const g = c.getContext("2d", { willReadFrequently: true })!;
  g.drawImage(img, 0, 0);
  return (x, y) => {
    const [r, gr, b] = g.getImageData(x, y, 1, 1).data;
    return { r: r / 255, g: gr / 255, b: b / 255, a: 1 };
  };
}

/** The largest difference of two pictures (PNGs in base64) in one pixel's red, green or blue (0 to 255; 255 for pictures
 * of different sizes). Not whether their bytes are the same: without a graphics card Edge draws one and the same page
 * with a few pixels up to 2 apart. */
export async function farthest(a: string, b: string): Promise<number> {
  const [p, q] = await Promise.all([a, b].map(async (png) => {
    const img = new Image();
    img.src = `data:image/png;base64,${png}`;
    await img.decode();
    const c = document.createElement("canvas");
    [c.width, c.height] = [img.naturalWidth, img.naturalHeight];
    const g = c.getContext("2d", { willReadFrequently: true })!;
    g.drawImage(img, 0, 0);
    return g.getImageData(0, 0, c.width, c.height);
  }));
  if (p.width !== q.width || p.height !== q.height) return 255;
  let most = 0;
  for (let i = 0; i < p.data.length; i++) most = Math.max(most, Math.abs(p.data[i] - q.data[i]));
  return most;
}

/** Wait until the page has drawn again (a change of look reaches the styles by then). */
export function nextFrame(): Promise<void> {
  return new Promise((r) => requestAnimationFrame(() => r()));
}

/** Frame after frame until `is` holds, at most 3 s times the time factor: the check after it then says what is wrong. */
export async function framesUntil(is: () => unknown): Promise<void> {
  for (const end = performance.now() + timeLimit(3_000); !is() && performance.now() < end; ) await nextFrame();
}
