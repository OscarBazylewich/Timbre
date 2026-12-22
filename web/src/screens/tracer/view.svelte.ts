// How the picture lies on the stage: `s` screen pixels a picture pixel, its left top corner at `ox`, `oy`. Until you
// zoom or move it, it is fitted into the stage, also when the window changes its size.

/** The room kept round a fitted picture (px, both sides together). */
const ROOM = 20;
const LEAST = 0.05;
const MOST = 40;

export class View {
  s = $state(1);
  ox = $state(0);
  oy = $state(0);
  auto = $state(true);
  /** the stage's size */
  width = $state(0);
  height = $state(0);
  // (the picture's size)
  #w = 0;
  #h = 0;

  resize(width: number, height: number): void {
    this.width = width;
    this.height = height;
    if (this.auto) this.fit();
  }

  /** Another picture: fitted. */
  picture(w: number, h: number): void {
    this.#w = w;
    this.#h = h;
    this.fit();
  }

  /** Show all. */
  fit(): void {
    this.auto = true;
    if (!this.#w || !this.#h || this.width < 30 || this.height < 30) return;
    this.s = Math.min((this.width - ROOM) / this.#w, (this.height - ROOM) / this.#h);
    this.ox = (this.width - this.#w * this.s) / 2;
    this.oy = (this.height - this.#h * this.s) / 2;
  }

  /** `f` times as large; what is at (sx, sy) stays there (none: the stage's middle). */
  zoom(f: number, sx = this.width / 2, sy = this.height / 2): void {
    const [x, y] = this.toPicture(sx, sy);
    this.auto = false;
    this.s = Math.min(Math.max(this.s * f, LEAST), MOST);
    this.ox = sx - x * this.s;
    this.oy = sy - y * this.s;
  }

  moveTo(ox: number, oy: number): void {
    this.auto = false;
    this.ox = ox;
    this.oy = oy;
  }

  toPicture(sx: number, sy: number): [number, number] {
    return [(sx - this.ox) / this.s, (sy - this.oy) / this.s];
  }

  toStage(x: number, y: number): [number, number] {
    return [x * this.s + this.ox, y * this.s + this.oy];
  }
}
