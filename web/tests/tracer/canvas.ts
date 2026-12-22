// A canvas that keeps the calls made on it (jsdom draws nothing): what the tracer's stage draws, read by its tests.

export interface Call {
  name: string;
  args: unknown[];
  stroke: string;
  fill: string;
  width: number;
  /** the line's dashes; empty: a solid line */
  dash: number[];
  alpha: number;
  smooth: boolean;
}

/** A canvas that keeps each call with the colours and widths it was made with; a letter is 6 px wide. */
export function recorder(): { ctx: CanvasRenderingContext2D; calls: Call[] } {
  const calls: Call[] = [];
  const set: Record<string, unknown> = { globalAlpha: 1, imageSmoothingEnabled: true };
  let dash: number[] = [];
  const ctx = new Proxy(set, {
    get(_, name: string) {
      if (name === "measureText") return (words: string) => ({ width: words.length * 6 });
      if (name === "setLineDash") return (to: number[]) => void (dash = to);
      if (name in set) return set[name];
      return (...args: unknown[]) =>
        void calls.push({
          name,
          args,
          stroke: String(set.strokeStyle),
          fill: String(set.fillStyle),
          width: Number(set.lineWidth),
          dash,
          alpha: Number(set.globalAlpha),
          smooth: Boolean(set.imageSmoothingEnabled),
        });
    },
    set(_, name: string, value) {
      set[name] = value;
      return true;
    },
  });
  return { ctx: ctx as unknown as CanvasRenderingContext2D, calls };
}

/** The four lines as they were drawn last: each its colour, its way, its width and its dashes. */
export function linesOf(calls: Call[]): { colour: string; across: boolean; width: number; dash: number[] }[] {
  const from = calls.findLastIndex((c) => c.name === "clearRect");
  return calls.slice(from).flatMap((c, i, now) => {
    const [to, end] = [now[i + 1], now[i + 2]];
    if (c.name !== "moveTo" || to?.name !== "lineTo" || end?.name !== "stroke") return [];
    const across = c.args[1] === to.args[1];
    const long = Math.abs(Number(to.args[across ? 0 : 1]) - Number(c.args[across ? 0 : 1])) > 100;
    return long ? [{ colour: end.stroke, across, width: end.width, dash: end.dash }] : [];
  });
}
