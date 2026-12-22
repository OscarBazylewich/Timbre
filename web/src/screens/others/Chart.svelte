<!-- The chart of Other measurements: every one levelled together, the best for your target (or the one whose card the
     pointer is on) in front; the pointer on an average's box draws that average. The lines' names stand over it. -->
<script lang="ts">
  import type { CmpAnswer } from "../../lib/api/types/CmpAnswer.gen";
  import type { CmpItem } from "../../lib/api/types/CmpItem.gen";
  import Plot from "../../lib/graph/Plot.svelte";
  import { EMPTY_DB, line, marks } from "../../lib/graph/scales";
  import { LINES, lineOf, meanOf, namesOf, rangeOf, stepFor, type Average, type Line } from "./ranked";

  interface Props {
    answer: CmpAnswer | null;
    averages: readonly Average[];
    /** the measurement whose card the pointer is on, by its hash */
    hot: string | null;
    /** the ticked ones of the average whose box the pointer is on */
    mean: readonly CmpItem[];
  }
  let { answer, averages, hot, mean }: Props = $props();

  /** The most it is high, its axis included (px); less in a low window. */
  const HIGH_PX = 230;
  let box = $state<HTMLDivElement>();
  let height = $state(HIGH_PX);

  const range = $derived(answer?.items.length ? rangeOf(answer) : EMPTY_DB);
  const names = $derived(answer ? namesOf(answer, averages) : []);
  const front = $derived(answer?.items.find((c) => c.hash === hot) ?? answer?.items[0]);
  const majors = $derived(marks(range, stepFor(range, height - 26)));

  $effect(() => {
    if (!box || typeof ResizeObserver === "undefined") return;
    const el = box;
    const watch = new ResizeObserver(() => (height = el.clientHeight));
    watch.observe(el);
    return () => watch.disconnect();
  });
</script>

{#snippet curve(a: CmpAnswer, vals: readonly number[], as: Line)}
  {@const look = LINES[as]}
  <path
    data-line={as}
    d={line(a.f, vals, range)}
    stroke-width={look.width}
    stroke-dasharray={look.dash}
    style:stroke={look.colour}
  />
{/snippet}

<div class="names" role="group" aria-label="Lines on the chart" data-guide="others-names">
  {#each names as { name, line: as } (as)}
    {@const look = LINES[as]}
    <span class="one">
      <svg width="20" height="4" aria-hidden="true">
        <line x1="0" x2="20" y1="2" y2="2" stroke-width={look.width} stroke-dasharray={look.dash} style:stroke={look.colour} />
      </svg>
      {name}
    </span>
  {/each}
</div>
<div class="chart" style:--high={`${HIGH_PX}px`} bind:this={box}>
  <Plot {range} {majors} unit="dB" name="The measurements" data-guide="others-chart">
    {#if answer}
      {#each answer.items as c (c.hash)}
        {#if c !== front}{@render curve(answer, c.vals, lineOf(answer, c))}{/if}
      {/each}
      {#if front}{@render curve(answer, front.vals, "top")}{/if}
      {#if mean.length > 1}{@render curve(answer, meanOf(mean), "average")}{/if}
    {/if}
  </Plot>
</div>

<style>
  .names {
    display: flex;
    flex-wrap: wrap;
    flex: none;
    gap: 2px 22px;
    color: var(--ink2);
    font-size: 12px;
    line-height: 20px;
  }
  .names:empty {
    display: none;
  }
  .one {
    display: inline-flex;
    align-items: center;
    gap: 8px;
  }
  .one > svg {
    flex: none;
  }
  .chart {
    flex: 1 1 var(--high);
    min-height: 90px;
    max-height: var(--high);
    padding-top: 6px;
  }
  .chart > :global(.graph) {
    height: 100%;
  }
  path {
    fill: none;
    stroke-linejoin: round;
    vector-effect: non-scaling-stroke;
  }
</style>
