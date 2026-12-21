// What the stage draws over its fill: the picture, the red and blue lines with their labels, the marks of the grid
// lines used between them, the axis labels the app read, the curves, and Erase's box.

import type { TraceState } from "../../lib/api/types/TraceState.gen";

export type LineKey = "y1" | "y2" | "x1" | "x2";
export const LINES: readonly LineKey[] = ["y1", "y2", "x1", "x2"];

const RED = "#d93025";
const BLUE = "#1a73e8";
const GREEN = "#16a34a";
/** The curves' colours, in the order of 2 Trace's list. */
export const STROKES = ["#ff00d4", "#00a8e8", "#ff8a00", "#8e44ff", "#00b35f", "#e6b800"] as const;

/** The colour curve `i` is drawn in. */
export function strokeOf(i: number): string {
  return STROKES[i % STROKES.length];
}

/** The columns that a curve's gap is drawn over: as wide as a save joins it. */
const JOINED = 40;

/** A picture that has more than this many screen pixels to one of its own shows them as squares. */
const SQUARES = 2;

/** The part of View that drawing needs. */
export interface Placed {
  s: number;
  width: number;
  height: number;
  toStage(x: number, y: number): [number, number];
}

export interface Scene {
  view: Placed;
  image: CanvasImageSource | null;
  state: Pick<TraceState, "width" | "height" | "lines" | "axes" | "labels" | "cur">;
  traces: readonly (readonly (number | null)[])[];
  /** the lines drawn whole and thicker: pointed at, dragged, selected */
  strong: ReadonlySet<LineKey>;
  /** Erase's box, two corners in the picture's pixels */
  box: readonly [number, number, number, number] | null;
  font: string;
  /** the thin line round the picture, so a white picture's edge shows */
  edge: string;
}

export function draw(ctx: CanvasRenderingContext2D, scene: Scene): void {
  const { view, image, state } = scene;
  const [left, top] = view.toStage(0, 0);
  const [right, bottom] = view.toStage(state.width, state.height);
  ctx.clearRect(0, 0, view.width, view.height);
  if (image) {
    ctx.imageSmoothingEnabled = view.s < SQUARES;
    ctx.imageSmoothingQuality = "high";
    ctx.drawImage(image, left, top, right - left, bottom - top);
  }
  ctx.strokeStyle = scene.edge;
  ctx.lineWidth = 1;
  ctx.strokeRect(left - 0.5, top - 0.5, right - left + 1, bottom - top + 1);

  for (const key of LINES) line(ctx, scene, key, [left, top, right, bottom]);
  marks(ctx, scene);

  ctx.strokeStyle = GREEN;
  ctx.lineWidth = 1.5;
  for (const [x0, y0, x1, y1] of state.labels) {
    const [a, b] = view.toStage(x0 - 2, y0 - 2);
    const [c, d] = view.toStage(x1 + 2, y1 + 2);
    ctx.strokeRect(a, b, c - a, d - b);
  }

  scene.traces.forEach((ys, i) => i !== state.cur && curve(ctx, view, ys, i, false));
  const chosen = scene.traces[state.cur];
  if (chosen) curve(ctx, view, chosen, state.cur, true);

  if (scene.box) {
    const [a, b] = view.toStage(scene.box[0], scene.box[1]);
    const [c, d] = view.toStage(scene.box[2], scene.box[3]);
    ctx.fillStyle = "rgb(217 48 37 / 0.15)";
    ctx.fillRect(a, b, c - a, d - b);
    ctx.strokeStyle = RED;
    ctx.lineWidth = 1;
    ctx.strokeRect(a, b, c - a, d - b);
  }
}

function line(ctx: CanvasRenderingContext2D, scene: Scene, key: LineKey, picture: [number, number, number, number]): void {
  const { view, state } = scene;
  const [left, top, right, bottom] = picture;
  const { at, words } = state.lines[key];
  const across = key[0] === "y";
  const colour = across ? RED : BLUE;
  const strong = scene.strong.has(key);
  const [x, y] = view.toStage(at, at);
  ctx.strokeStyle = colour;
  ctx.lineWidth = strong ? 2.5 : 1.5;
  ctx.setLineDash(strong ? [] : [6, 4]);
  ctx.beginPath();
  if (across) {
    ctx.moveTo(left, y);
    ctx.lineTo(right, y);
  } else {
    ctx.moveTo(x, top);
    ctx.lineTo(x, bottom);
  }
  ctx.stroke();
  ctx.setLineDash([]);

  ctx.font = `600 12px ${scene.font}`;
  const width = ctx.measureText(words).width + 8;
  let lx = across ? Math.max(4, left + 4) : x + 3;
  const ly = across ? y : Math.min(bottom, view.height) - 14;
  // (at the right edge: at the line's left)
  if (lx + width > Math.min(right, view.width) - 2) lx -= width + 6;
  ctx.fillStyle = colour;
  ctx.beginPath();
  ctx.roundRect(lx, ly - 9, width, 18, 3);
  ctx.fill();
  ctx.fillStyle = "#fff";
  ctx.textAlign = "center";
  ctx.textBaseline = "middle";
  ctx.fillText(words, lx + width / 2, ly + 0.5);
  ctx.textAlign = "left";
  ctx.textBaseline = "alphabetic";
}

/** Uneven axes: a short mark and its value at each grid line used between the main lines. */
function marks(ctx: CanvasRenderingContext2D, { view, state, font }: Scene): void {
  const axes = state.axes;
  if (!axes) return;
  const [left, top] = view.toStage(axes.left, axes.top);
  ctx.font = `400 11px ${font}`;
  ctx.lineWidth = 1.5;
  let taken = -Infinity;
  ctx.strokeStyle = ctx.fillStyle = BLUE;
  axes.x.slice(1, -1).forEach(([p], i) => {
    const [x] = view.toStage(p, 0);
    const words = axes.x_words[i];
    ctx.beginPath();
    ctx.moveTo(x, top);
    ctx.lineTo(x, top + 10);
    ctx.stroke();
    // (a value that would lie on the one before is left out)
    if (x + 2 <= taken) return;
    ctx.fillText(words, x + 2, top + 20);
    taken = x + 2 + ctx.measureText(words).width + 4;
  });
  taken = -Infinity;
  ctx.strokeStyle = ctx.fillStyle = RED;
  axes.y.slice(1, -1).forEach(([p], i) => {
    const [, y] = view.toStage(0, p);
    ctx.beginPath();
    ctx.moveTo(left, y);
    ctx.lineTo(left + 10, y);
    ctx.stroke();
    if (y - 12 <= taken) return;
    ctx.fillText(axes.y_words[i], left + 13, y + 4);
    taken = y;
  });
}

function curve(ctx: CanvasRenderingContext2D, view: Placed, ys: readonly (number | null)[], i: number, chosen: boolean): void {
  ctx.beginPath();
  let last = -Infinity;
  ys.forEach((row, col) => {
    if (row === null) return;
    const [x, y] = view.toStage(col + 0.5, row + 0.5);
    if (col - last > JOINED) ctx.moveTo(x, y);
    else ctx.lineTo(x, y);
    last = col;
  });
  if (last < 0) return;
  ctx.globalAlpha = chosen ? 1 : 0.75;
  ctx.strokeStyle = strokeOf(i);
  ctx.lineWidth = chosen ? 2.5 : 1.5;
  ctx.lineJoin = "round";
  ctx.stroke();
  ctx.globalAlpha = 1;
}

/** The line within 6 px of a point of the stage: the nearest, a red one before a blue one as near. */
export function lineAt(view: Placed, lines: TraceState["lines"], sx: number, sy: number): LineKey | null {
  let best: LineKey | null = null;
  let near = 6;
  for (const key of LINES) {
    const [x, y] = view.toStage(lines[key].at, lines[key].at);
    const d = Math.abs(key[0] === "y" ? y - sy : x - sx);
    if (d < near) [near, best] = [d, key];
  }
  return best;
}
