<!-- A Guide over the whole window (tour.py): the page dimmed but for what is lit, what a demo shows, the card, the list
     of steps, and on top the demo's pointer and marks. The window's top bar keeps moving the window (regions.css). -->
<script lang="ts">
  import "./regions.css";
  import Card from "./Card.svelte";
  import type { Guide } from "./guide.svelte";
  import Marks from "./Marks.svelte";
  import { height, width, type Box } from "./place";
  import Pointer from "./Pointer.svelte";
  import StepList from "./StepList.svelte";
  import Things from "./Things.svelte";

  let { guide }: { guide: Guide } = $props();

  function down(e: PointerEvent) {
    const on = e.target as HTMLElement;
    if (!guide.listEl?.contains(on) && !on.closest("[data-guide='guide-steps']")) guide.closeList();
  }
  /** A press gives no control the focus (the Guide's keys stay its own), but in the list of steps. */
  function press(e: MouseEvent) {
    if (!guide.listEl?.contains(e.target as Node)) e.preventDefault();
  }
  function wheel(node: HTMLElement) {
    const turn = (e: WheelEvent) => guide.wheel(e);
    node.addEventListener("wheel", turn, { passive: false });
    return { destroy: () => node.removeEventListener("wheel", turn) };
  }
</script>

{#snippet part(b: Box, by: number, rx: number, fill: string)}
  <rect x={b.left - by} y={b.top - by} width={width(b) + 2 * by} height={height(b) + 2 * by} {rx} {fill} />
{/snippet}

<!-- svelte-ignore a11y_no_noninteractive_element_interactions (a press outside the list of steps closes it; the keys
     are guide.svelte.ts's) -->
<div
  bind:this={guide.root}
  class="guide"
  popover="manual"
  role="dialog"
  aria-modal="true"
  aria-label="Guide"
  tabindex="-1"
  data-layer="guide"
  onpointerdown={down}
  onmousedown={press}
  oncontextmenu={(e) => e.preventDefault()}
  use:wheel
>
  <svg class="shade" aria-hidden="true">
    <mask id="guide-dim" maskUnits="userSpaceOnUse" x="0" y="0" width="100%" height="100%">
      <rect width="100%" height="100%" fill="#fff" />
      {#each guide.holes as h, i (i)}{@render part(h, 0, 8, "#000")}{/each}
      {#if guide.ringed}{@render part(guide.ringed, 0, 8, "#000")}{/if}
    </mask>
    <!-- (the outline of all the lit parts together: 1 px in and 1 px out of their edges, less what is inside them) -->
    <mask id="guide-ring" maskUnits="userSpaceOnUse" x="0" y="0" width="100%" height="100%">
      <rect width="100%" height="100%" fill="#fff" />
      {#each guide.holes as h, i (i)}{@render part(h, -1, 7, "#000")}{/each}
    </mask>
    <rect class="dim" width="100%" height="100%" mask="url(#guide-dim)" />
    <g class="lit" mask="url(#guide-ring)">
      {#each guide.holes as h, i (i)}{@render part(h, 1, 9, "currentColor")}{/each}
    </g>
  </svg>
  <Things {guide} />
  <Marks {guide} />
  {#if guide.face}<Card {guide} face={guide.face} />{/if}
  {#if guide.listOpen}<StepList {guide} />{/if}
  <Pointer {guide} />
</div>

<style>
  .guide {
    position: fixed;
    inset: 0;
    width: 100%;
    height: 100%;
    max-width: none;
    max-height: none;
    margin: 0;
    padding: 0;
    overflow: hidden;
    color: var(--ink);
    background: none;
    border: 0;
    outline: none;
    font: inherit;
    cursor: default;
    user-select: none;
  }
  .shade {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    forced-color-adjust: none;
  }
  .dim {
    fill: rgb(0 0 0 / 0.55);
  }
  .lit {
    color: var(--accent);
  }
  /* (the page has no ring while a Guide shows, focus.css: the Guide's own controls have it, as the page's do) */
  .guide :global(:is(button, input[type="checkbox"], input[type="range"]):focus-visible) {
    outline: 2px solid var(--focus-outer);
    outline-offset: 1px;
    box-shadow: 0 0 0 1px var(--focus-inner);
  }
</style>
