<!-- The EQ graph under the graph: what the EQ shown does (dB), filled from 0 dB. `handles` is drawn on it (W5's
     handles: { range, plot }, the scale they stand on and the plot's element, for the pointer's place). -->
<script lang="ts">
  import type { Snippet } from "svelte";
  import type { DataAttributes } from "../ui/attrs";
  import { area, EMPTY_EQ, eqStep, eqTop, line, marks, UNITS, type Range, type Values } from "./scales";
  import Plot from "./Plot.svelte";

  interface Props extends DataAttributes {
    f: readonly number[];
    /** what the EQ does (null: no EQ) */
    gain: Values | null;
    /** the dB its handles stand at: the scale has room for them */
    tops?: readonly number[];
    /** half the scale while a handle is held (it stays, or the handle would jump); null: from the curve */
    held?: number | null;
    tooltip?: string;
    /** the gray words in its middle with no EQ, or one with no filters */
    empty?: string;
    handles?: Snippet<[{ range: Range; plot: HTMLDivElement | undefined }]>;
  }
  let { f, gain, tops = [], held = null, tooltip, empty = "", handles, ...data }: Props = $props();

  let plot = $state<HTMLDivElement>();
  const top = $derived(held ?? (gain ? eqTop(gain, tops) : EMPTY_EQ));
  const range = $derived<Range>([-top, top]);
</script>

<Plot
  bind:el={plot}
  {range}
  majors={marks(range, eqStep(top))}
  unit="EQ dB"
  name="EQ graph"
  {tooltip}
  {...data}
>
  {#if gain && f.length}
    <path class="fill" d={area(f, gain, null, range)} />
  {/if}
  <line class="zero" class:plain={!gain} x1="0" x2={UNITS} y1={UNITS / 2} y2={UNITS / 2} />
  {#if gain && f.length}
    <path class="eq" d={line(f, gain, range)} />
  {/if}
  {#snippet over()}
    {#if empty}<p class="words">{empty}</p>{/if}
    {@render handles?.({ range, plot })}
  {/snippet}
</Plot>

<style>
  .fill {
    fill: var(--g-eq);
    opacity: 0.22;
  }
  .eq {
    fill: none;
    stroke: var(--g-eq);
    stroke-width: 1.6;
    stroke-linejoin: round;
    vector-effect: non-scaling-stroke;
  }
  .zero {
    stroke: var(--g-eq);
    stroke-width: 1;
    vector-effect: non-scaling-stroke;
  }
  .zero.plain {
    stroke: var(--g-axis);
  }
  /* (on the graph's own colour: the 0 dB line stops at the words' edges) */
  .words {
    position: absolute;
    inset: 0;
    width: fit-content;
    height: fit-content;
    max-width: calc(100% - 16px);
    margin: auto;
    padding: 2px 10px;
    color: var(--muted);
    text-align: center;
    background: var(--bg);
    pointer-events: none;
  }
</style>
