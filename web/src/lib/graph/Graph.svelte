<!-- Make an EQ's graph (drawing.ts says what is on it): the measurement, the target, the EQ's result, previews and EQs
     to compare. No zoom, no pan. The floating copy (W5) is this one again, smaller, with the same drawing. -->
<script lang="ts">
  import type { DataAttributes } from "../ui/attrs";
  import type { Drawing } from "./drawing";
  import { across, area, line, marks, UNITS } from "./scales";
  import Plot from "./Plot.svelte";

  interface Props extends DataAttributes {
    drawing: Drawing;
    /** the frequency Listen plays now (Hz) */
    marker?: number | null;
    /** the gray words of the empty graph */
    empty?: string;
    onpoint?: (hz: number) => void;
    onleave?: () => void;
  }
  let { drawing, marker = null, empty = "", onpoint, onleave, ...data }: Props = $props();

  const majors = $derived(marks(drawing.range, 5));
  const minors = $derived(marks(drawing.range, 1).filter((db) => db % 5 !== 0));
  const names = $derived(drawing.curves.filter((c) => !c.hidden).map((c) => c.name));
</script>

<Plot
  range={drawing.range}
  {majors}
  {minors}
  unit={drawing.rel ? "Δ dB" : "dB"}
  name={names.length ? `Graph: ${names.join(", ")}` : "Graph"}
  {onpoint}
  {onleave}
  {...data}
>
  {#each drawing.shades as [from, to] (from)}
    <rect class="band" x={across(from) * UNITS} y="0" width={(across(to) - across(from)) * UNITS} height={UNITS} />
  {/each}
  {#each drawing.channels as vals, i (i)}
    <path class="channel" d={line(drawing.f, vals, drawing.range)} />
  {/each}
  {#if drawing.spread}
    <path class="spread" d={area(drawing.f, drawing.spread[1], drawing.spread[0], drawing.range)} />
  {/if}
  {#each drawing.curves as c (c.key)}
    {#if !c.hidden}
      <path
        class="curve"
        data-curve={c.key}
        d={line(drawing.f, c.vals, drawing.range)}
        stroke-width={c.width}
        stroke-dasharray={c.dash}
        style:stroke={c.colour}
      />
    {/if}
  {/each}
  {#if marker !== null}
    <line class="marker" x1={across(marker) * UNITS} x2={across(marker) * UNITS} y1="0" y2={UNITS} />
  {/if}
  {#snippet over()}
    {#if empty}<p class="words">{empty}</p>{/if}
  {/snippet}
</Plot>

<style>
  .band {
    fill: var(--g-band);
  }
  .curve,
  .channel {
    fill: none;
    stroke-linejoin: round;
    vector-effect: non-scaling-stroke;
  }
  .channel {
    stroke: var(--muted);
    stroke-width: 1;
    opacity: 0.6;
  }
  .spread {
    fill: var(--g-tgt);
    opacity: 0.16;
  }
  .marker {
    stroke: var(--g-c4);
    stroke-width: 1.5;
    vector-effect: non-scaling-stroke;
  }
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
  }
</style>
