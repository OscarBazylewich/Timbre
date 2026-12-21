<!-- The picture with its lines, labels and curves, and what the mouse and the fingers do on it: a line is dragged, the
     tool of 2 Trace is used, the wheel zooms, Move, Space or the middle or right button moves the picture; a finger's
     tap is a click, a finger that moves drags the picture, two fingers zoom it. The Hz and dB under the pointer show at
     its left top corner, the zoom buttons at its right bottom one. -->
<script lang="ts">
  import { onMount } from "svelte";
  import { devicePixelRatio } from "svelte/reactivity/window";
  import Button from "../../lib/ui/Button.svelte";
  import type { Args } from "../../lib/api/maps";
  import { readout } from "./axes";
  import { draw, lineAt, type LineKey } from "./draw";
  import { LARGER, SMALLER } from "./keys";
  import { noFocus } from "./no-focus";
  import type { Drag, Tracer } from "./tracer.svelte";

  let { tracer }: { tracer: Tracer } = $props();
  const view = $derived(tracer.view);
  const tool = $derived(tracer.state?.tool ?? "trace");

  let box = $state<HTMLDivElement>();
  let canvas = $state<HTMLCanvasElement>();
  let mouse = $state<[number, number] | null>(null);
  /** raised when the theme's colours or the font come: drawn again */
  let look = $state(0);

  /** A finger that has gone this far (px, squared) drags the picture: it is no tap. */
  const TAP = 64;

  $effect(() => {
    const el = box ?? null;
    tracer.stage = el;
    return () => {
      if (tracer.stage === el) tracer.stage = null;
    };
  });

  onMount(() => {
    const again = () => look++;
    const watch = typeof ResizeObserver === "undefined" ? null : new ResizeObserver(measure);
    if (box) {
      measure();
      watch?.observe(box);
    }
    const themes = ["(prefers-color-scheme: dark)", "(forced-colors: active)"].map((q) => window.matchMedia?.(q));
    themes.forEach((m) => m?.addEventListener("change", again));
    // (a canvas draws with the font it has: again once the page's own is there)
    document.fonts?.load("600 12px Poppins").then(again, () => {});
    return () => {
      watch?.disconnect();
      themes.forEach((m) => m?.removeEventListener("change", again));
    };
  });

  function measure() {
    if (box) view.resize(box.clientWidth, box.clientHeight);
  }

  /** A colour of the theme as the canvas can take it. */
  function themed(name: string): string {
    const probe = document.createElement("i");
    probe.style.color = `var(${name})`;
    box?.append(probe);
    const colour = getComputedStyle(probe).color;
    probe.remove();
    return colour;
  }
  const colours = $derived.by(() => {
    void look;
    return box ? { edge: themed("--stroke-bottom"), font: getComputedStyle(box).fontFamily } : null;
  });

  const strong = $derived(
    new Set([tracer.pointed, tracer.selected, tracer.drag?.kind === "line" ? tracer.drag.line : null].filter((k) => k !== null)),
  );
  const erased = $derived.by((): [number, number, number, number] | null => {
    const d = tracer.drag;
    return d?.kind === "erase" ? [d.x0, d.y0, d.x1, d.y1] : null;
  });

  $effect(() => {
    const ctx = canvas?.getContext("2d");
    const state = tracer.state;
    if (!canvas || !ctx || !state?.picture || !colours) return;
    void look;
    const scale = devicePixelRatio.current ?? 1;
    const w = Math.round(view.width * scale);
    const h = Math.round(view.height * scale);
    if (canvas.width !== w) canvas.width = w;
    if (canvas.height !== h) canvas.height = h;
    ctx.setTransform(scale, 0, 0, scale, 0, 0);
    draw(ctx, { view, image: tracer.pixels?.image ?? null, state, traces: tracer.traces, strong, box: erased, ...colours });
  });

  const shown = $derived.by(() => {
    const axes = tracer.state?.axes;
    return mouse && axes ? readout(axes, ...view.toPicture(...mouse)) : "";
  });

  const cursor = $derived.by(() => {
    if (tracer.busy) return "default";
    if (tracer.drag?.kind === "pan") return "grabbing";
    if (tracer.space || tool === "pan") return "grab";
    const line = tracer.drag?.kind === "line" ? tracer.drag.line : tool === "draw" ? null : tracer.pointed;
    return line ? (line[0] === "y" ? "ns-resize" : "ew-resize") : "crosshair";
  });

  // ---------------------------------------------------------------- the mouse and the fingers

  // (the fingers on the picture: two of them zoom and move it, and what the first one began doesn't happen)
  const fingers = new Map<number, [number, number]>();

  function at(e: MouseEvent): [number, number] {
    const r = (box as HTMLElement).getBoundingClientRect();
    return [e.clientX - r.left, e.clientY - r.top];
  }

  function down(e: PointerEvent) {
    if (tracer.busy || !tracer.state || (e.target as Element).closest(".zoom")) return;
    box?.focus({ preventScroll: true });
    box?.setPointerCapture?.(e.pointerId);
    const [sx, sy] = at(e);
    const finger = e.pointerType === "touch";
    if (finger) {
      fingers.set(e.pointerId, [sx, sy]);
      if (fingers.size > 1) {
        tracer.drag = null;
        return;
      }
    }
    const pan: Drag = { kind: "pan", sx, sy, ox: view.ox, oy: view.oy };
    if (e.button === 1 || e.button === 2 || tracer.space || tool === "pan") {
      tracer.drag = pan;
      return;
    }
    if (e.button !== 0) return;
    const line = tool === "draw" ? null : lineAt(view, tracer.state.lines, sx, sy);
    tracer.selected = line;
    if (line) {
      tracer.drag = { kind: "line", line };
      return;
    }
    const [x, y] = view.toPicture(sx, sy);
    if (tool === "trace" && finger) tracer.drag = { ...pan, kind: "tap", x, y };
    else if (tool === "trace") trace(x, y);
    else if (tool === "erase") tracer.drag = { kind: "erase", x0: x, y0: y, x1: x, y1: y };
    else {
      tracer.drag = { kind: "draw", x, y };
      void tracer.go("trace_tool", { tool: "draw", points: [[x, y]], start: true });
    }
  }

  function trace(x: number, y: number) {
    void tracer.go("trace_tool", { tool: "trace", points: [[x, y]] });
  }

  function move(e: PointerEvent) {
    if (tracer.busy || !tracer.state) return;
    const [sx, sy] = at(e);
    if (fingers.size > 1) {
      pinch(e.pointerId, sx, sy);
      return;
    }
    if (fingers.has(e.pointerId)) fingers.set(e.pointerId, [sx, sy]);
    mouse = (e.target as Element).closest(".zoom") ? null : [sx, sy];
    let d = tracer.drag;
    if (!d) {
      tracer.pointed = mouse && lineAt(view, tracer.state.lines, sx, sy);
      return;
    }
    if (d.kind === "tap" && (sx - d.sx) ** 2 + (sy - d.sy) ** 2 > TAP) tracer.drag = d = { ...d, kind: "pan" };
    if (d.kind === "pan") {
      view.moveTo(d.ox + sx - d.sx, d.oy + sy - d.sy);
      return;
    }
    const [x, y] = view.toPicture(sx, sy);
    if (d.kind === "line") moveLine(d.line, d.line[0] === "y" ? y : x);
    else if (d.kind === "draw") {
      tracer.drag = { kind: "draw", x, y };
      drawTo([d.x, d.y], [x, y]);
    } else if (d.kind === "erase") tracer.drag = { ...d, x1: x, y1: y };
  }

  function moveLine(line: LineKey, to: number) {
    const args: Args<"trace_line"> = { line, at: to, zoom: view.s };
    // (Rust takes the newest place only, when it is behind the pointer)
    void tracer.go("trace_line", args, { join: (b) => (b.line === line && b.at !== undefined && !b.end ? args : null) });
  }

  function drawTo(from: [number, number], to: [number, number]) {
    void tracer.go(
      "trace_tool",
      { tool: "draw", points: [from, to] },
      { join: (b) => (b.tool === "draw" && b.points ? { ...b, points: [...b.points, to] } : null) },
    );
  }

  function pinch(id: number, sx: number, sy: number) {
    const before = [...fingers.values()];
    fingers.set(id, [sx, sy]);
    const now = [...fingers.values()];
    const apart = ([a, b]: [number, number][]) => Math.hypot(a[0] - b[0], a[1] - b[1]);
    const middle = ([a, b]: [number, number][]) => [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2];
    const [cx, cy] = middle(now);
    const [bx, by] = middle(before);
    if (apart(before) > 0 && apart(now) > 0) view.zoom(apart(now) / apart(before), bx, by);
    view.moveTo(view.ox + cx - bx, view.oy + cy - by);
  }

  function up(e: PointerEvent) {
    const two = fingers.size > 1;
    fingers.delete(e.pointerId);
    const d = tracer.drag;
    tracer.drag = null;
    if (!d || two || tracer.busy || e.type === "pointercancel") return;
    if (d.kind === "tap") trace(d.x, d.y);
    else if (d.kind === "erase") void tracer.go("trace_tool", { tool: "erase", points: [[d.x0, d.y0], [d.x1, d.y1]] });
    else if (d.kind === "line") void tracer.go("trace_line", { line: d.line, end: true, zoom: view.s });
  }

  function leave() {
    mouse = null;
    if (!tracer.drag) tracer.pointed = null;
  }

  function wheel(e: WheelEvent) {
    e.preventDefault();
    if (tracer.busy) return;
    // (the wheel's own steps, 120 a notch, whatever a notch scrolls in Windows' settings)
    const turned = (e as WheelEvent & { wheelDeltaY?: number }).wheelDeltaY ?? -e.deltaY * 1.2;
    view.zoom(1.0015 ** turned, ...at(e));
  }
</script>

<!-- (its keys are the window's, keys.ts; Tab passes it: a click or a new picture gives it the focus) -->
<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
<div
  bind:this={box}
  class="stage"
  style:cursor
  tabindex="-1"
  role="group"
  aria-label={tracer.state?.name}
  aria-disabled={tracer.busy}
  data-guide="trace-picture"
  onpointerdown={down}
  onpointermove={move}
  onpointerup={up}
  onpointercancel={up}
  onpointerleave={leave}
  onmousedown={(e) => e.button === 1 && e.preventDefault()}
  oncontextmenu={(e) => e.preventDefault()}
  onwheel={wheel}
>
  <canvas bind:this={canvas} aria-hidden="true"></canvas>
  {#if shown && !tracer.busy}<div class="readout" data-readout>{shown}</div>{/if}
  <div class="zoom" use:noFocus inert={tracer.busy}>
    <Button icon="zoom_out" name="Zoom out (-)" data-guide="trace-zoom-out" onclick={() => view.zoom(SMALLER)} />
    <Button data-guide="trace-show-all" onclick={() => view.fit()}>Show all</Button>
    <Button icon="zoom_in" name="Zoom in (+)" data-guide="trace-zoom-in" onclick={() => view.zoom(LARGER)} />
  </div>
</div>

<style>
  .stage {
    position: relative;
    min-width: 0;
    min-height: 0;
    overflow: hidden;
    background: var(--field-disabled);
    border-radius: var(--radius-card);
    /* (a line round it in Windows' contrast themes, which take the fill away) */
    outline: 1px solid transparent;
    outline-offset: -1px;
    touch-action: none;
    user-select: none;
  }
  canvas {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
  }
  .readout {
    position: absolute;
    left: 12px;
    top: 12px;
    padding: 0 8px;
    font: 600 12px/24px var(--font);
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
    background: var(--menu);
    border: 1px solid var(--stroke);
    border-radius: 4px;
    pointer-events: none;
  }
  .zoom {
    position: absolute;
    right: 12px;
    bottom: 12px;
    display: flex;
    gap: 2px;
    padding: 4px;
    cursor: default;
    background: var(--menu);
    border: 1px solid var(--line);
    border-radius: var(--radius-pop);
  }
  .zoom[inert] {
    opacity: 0.5;
  }
</style>
