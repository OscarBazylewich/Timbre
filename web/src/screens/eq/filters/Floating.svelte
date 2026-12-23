<!-- "The graph while you edit": the graph's own three curves once more, floating over the page while the filters are in sight and the graph
     is not, with the EQ's error and pre-amp. Moved by its head, sized by its edges; a double-click on its head gives
     its place back to the app. place.ts says where it goes. -->
<script lang="ts">
  import { onMount, untrack } from "svelte";
  import { on } from "../../../lib/api";
  import { moveFocusOff } from "../../../lib/api/focus-ring";
  import CurveNames from "../../../lib/graph/CurveNames.svelte";
  import Graph from "../../../lib/graph/Graph.svelte";
  import { Button } from "../../../lib/ui";
  import { isShown } from "../../../lib/ui/dom";
  import { tip } from "../../../lib/ui/tooltip";
  import { ENOUGH_SEEN } from "../layout/eq.svelte";
  import type { PartProps } from "../layout/slots";
  import { editingOf } from "./editing.svelte";
  import { CURSORS, dragged, edgesAt, placeOf, type Box } from "./place";

  let { eq }: PartProps = $props();
  const editing = untrack(() => editingOf(eq));

  let anchor: HTMLElement;
  let card = $state<HTMLElement>();
  /** Where it is, px from the page's left and top (null: it doesn't show). */
  let at = $state.raw<Box | null>(null);
  /** The page's own left and top in the window. */
  let origin = $state.raw({ x: 0, y: 0 });
  let drag = $state.raw<{ edges: string; x: number; y: number; from: Box; page: Box } | null>(null);
  let cursor = $state("");

  const wanted = $derived(editing.live && eq.curves !== null && (eq.onPage.shown !== null || editing.adjust !== null));
  /** The target, the measurement and With the EQ, on the page graph's scale: no previews, EQs to compare or channels. */
  const MAIN: readonly string[] = ["target", "meas", "with"];
  const drawing = $derived({
    ...eq.drawing,
    curves: eq.drawing.curves.filter((c) => MAIN.includes(c.key)),
    channels: [],
    spread: null,
  });
  const numbers = $derived.by(() => {
    const n = eq.onPage.shown ? eq.onPage.numbers : null;
    return n && n.rms !== null ? `Error ${n.rms.toFixed(2)} dB  ·  Pre-amp ${n.preamp.toFixed(1)} dB` : "";
  });

  const pageEl = () => anchor.parentElement?.querySelector<HTMLElement>(".make-eq") ?? null;

  /** The page over the Listen bar, and its parts, px from the page's left and top. */
  function measure() {
    const el = pageEl();
    const stage = el?.querySelector<HTMLElement>(".stage");
    if (!el || !stage) return null;
    const whole = el.getBoundingClientRect();
    const box = (of: Element | null | undefined): Box | null => {
      if (!isShown(of)) return null;
      const r = of.getBoundingClientRect();
      return { x: r.left - whole.left, y: r.top - whole.top, w: r.width, h: r.height };
    };
    const listen = box(el.querySelector(".listen"));
    const { activeElement } = document;
    return {
      x: whole.left,
      y: whole.top,
      page: { x: 0, y: 0, w: whole.width, h: listen ? listen.y : whole.height },
      stage: box(stage) ?? { x: 0, y: 0, w: 0, h: 0 },
      graph: box(stage.querySelector(".main")),
      filters: box(editing.editor),
      control: editing.editor?.contains(activeElement) ? box(activeElement) : null,
      cancel: box(editing.cancel),
      undo: box(editing.editor?.querySelector("[data-guide='undo-changes']")),
    };
  }

  /** A slider, a knob or a handle is held. Undo changes comes with the first step of a drag: the graph makes way for
   * it once that is let go, not under your eyes. */
  const held = () => eq.held !== null || !!editing.editor?.querySelector(".held");

  function put(): void {
    if (drag || (at && held())) return;
    const now = wanted ? measure() : null;
    if (now) origin = { x: now.x, y: now.y };
    const over = editing.adjust;
    const adjust = now && over && { ...over, x: over.x - now.x, y: over.y - now.y };
    at = now && placeOf({ ...now, graphAway: eq.graphSeen < ENOUGH_SEEN, adjust, mine: editing.place });
  }

  // (once a frame, however much of the page changes in it)
  let next = 0;
  function soon(): void {
    next ||= requestAnimationFrame(() => {
      next = 0;
      put();
    });
  }

  onMount(() => on("adjust-place", (place) => (editing.adjust = place)));

  let sizes: ResizeObserver | null = null;
  onMount(() => {
    const el = pageEl();
    const stage = el?.querySelector(".stage");
    sizes = typeof ResizeObserver === "undefined" ? null : new ResizeObserver(soon);
    if (el) sizes?.observe(el);
    if (stage) sizes?.observe(stage);
    // (the graph column's scroll, and the panel's, which moves Cancel)
    el?.addEventListener("scroll", soon, { passive: true, capture: true });
    // (a slider or a knob let go)
    el?.addEventListener("lostpointercapture", soon);
    // (another control in use)
    el?.addEventListener("focusin", soon);
    return () => {
      cancelAnimationFrame(next);
      sizes?.disconnect();
      el?.removeEventListener("scroll", soon, { capture: true });
      el?.removeEventListener("lostpointercapture", soon);
      el?.removeEventListener("focusin", soon);
    };
  });
  $effect(() => {
    const el = editing.editor;
    if (!el || !sizes) return;
    sizes.observe(el);
    return () => sizes?.unobserve(el);
  });
  // (Cancel goes and comes with its tab of the panel, and what is above it in the panel moves it)
  $effect(() => {
    const { cancel } = editing;
    if (!cancel || typeof ResizeObserver === "undefined") return;
    const follow = new ResizeObserver(soon);
    for (let el: Element | null = cancel; el && el !== pageEl(); el = el.parentElement) follow.observe(el);
    return () => follow.disconnect();
  });
  $effect(() => {
    void [wanted, eq.onPage, eq.curves, eq.graphSeen, eq.held];
    void [editing.place, editing.editor, editing.cancel, editing.adjust, editing.undoChanges];
    untrack(soon);
  });

  // ---------------------------------------------------------------- moved, and given a size

  const edgesOf = (e: MouseEvent) => {
    const r = card!.getBoundingClientRect();
    return edgesAt(e.clientX - r.left, e.clientY - r.top, { w: r.width, h: r.height });
  };
  const onPart = (e: Event) => e.target instanceof Element && e.target.closest("button, .graph") !== null;

  function press(e: PointerEvent & { currentTarget: HTMLElement }): void {
    if (e.button !== 0 || onPart(e) || !at) return;
    const page = measure()?.page;
    if (!page) return;
    drag = { edges: edgesOf(e), x: e.clientX, y: e.clientY, from: at, page };
    e.currentTarget.setPointerCapture?.(e.pointerId);
  }
  function move(e: PointerEvent): void {
    if (!drag) {
      cursor = CURSORS[edgesOf(e)] ?? "";
      return;
    }
    if (!e.buttons) return letGo();
    at = dragged(drag.edges, drag.from, e.clientX - drag.x, e.clientY - drag.y, drag.page);
  }
  function letGo(): void {
    const was = drag;
    drag = null;
    if (!was || !at) return;
    const now = { x: Math.round(at.x), y: Math.round(at.y), w: Math.round(at.w), h: Math.round(at.h) };
    const { from } = was;
    if (Math.abs(at.x - from.x) + Math.abs(at.y - from.y) + Math.abs(at.w - from.w) + Math.abs(at.h - from.h)) {
      editing.setPlace(now);
    }
  }

  function hide(): void {
    if (card) moveFocusOff(card, editing.liveBox);
    editing.setLive(false);
    eq.say("Graph hidden", { undo: () => editing.setLive(true) });
  }
</script>

<div hidden bind:this={anchor}></div>
{#if wanted && at}
  <!-- svelte-ignore a11y_no_noninteractive_element_interactions (moved and sized with the mouse; its place is the app's
       without) -->
  <section
    bind:this={card}
    class="card"
    aria-label="The graph while you edit"
    data-guide="live-graph"
    data-help="#live-graph"
    style:left={`${origin.x + at.x}px`}
    style:top={`${origin.y + at.y}px`}
    style:width={`${at.w}px`}
    style:height={`${at.h}px`}
    style:cursor={cursor || undefined}
    onpointerdown={press}
    onpointermove={move}
    onpointerup={letGo}
    onlostpointercapture={letGo}
    onpointerleave={() => (cursor = drag ? cursor : "")}
    onmousedown={(e) => e.preventDefault()}
    ondblclick={(e) => {
      if (!onPart(e) && !edgesOf(e)) editing.setPlace(null);
    }}
  >
    <div class="head">
      <h3 use:tip={"Drag: move · Drag edge: resize · Double-click: automatic place and size"}>The graph while you edit</h3>
      <span class="numbers">{numbers}</span>
      <Button
        kind="quiet"
        icon="close"
        name="Hide the graph while you edit"
        tooltip="Hide graph"
        onclick={hide}
        data-guide="live-graph-hide"
        data-help="#live-graph"
      />
    </div>
    <div class="names">
      <CurveNames
        curves={drawing.curves}
        ontoggle={(key) => eq.toggleCurve(key)}
        guide="live"
        data-help="#curve-names"
      />
    </div>
    <Graph {drawing} marker={eq.marker} />
  </section>
{/if}

<style>
  .card {
    position: fixed;
    z-index: 5;
    display: grid;
    grid-template-rows: auto auto minmax(0, 1fr);
    padding: 8px 12px 8px 12px;
    border: 1px solid var(--line);
    border-radius: var(--radius-pop);
    background: var(--bg);
    box-shadow: var(--shadow-notice);
    touch-action: none;
    user-select: none;
  }
  .head {
    display: flex;
    align-items: center;
    gap: 12px;
    min-width: 0;
  }
  h3 {
    flex: none;
    font-size: 13px;
    font-weight: 600;
  }
  .numbers {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    color: var(--ink2);
    font-size: 12px;
    font-variant-numeric: tabular-nums;
    text-overflow: ellipsis;
    white-space: pre;
  }
  .head :global(.btn) {
    flex: none;
    width: 28px;
    height: 28px;
    padding: 0;
    color: var(--ink2);
  }
  .head :global(.btn svg) {
    width: 11px;
    height: 11px;
  }
  /* (two lines of names at most: the curves keep their room) */
  .names {
    max-height: 50px;
    margin-bottom: 6px;
    overflow: hidden auto;
    scrollbar-width: thin;
    scrollbar-color: var(--scroll) transparent;
  }
</style>
