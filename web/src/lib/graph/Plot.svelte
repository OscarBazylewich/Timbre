<!-- One plot of Make an EQ in demo I's look: its axes (20 Hz to 20 kHz, dB), its grid, and the curves given as its
     children, drawn in a box of UNITS each way that is stretched to the plot. `over` is HTML on the plot (the handles,
     the gray words). Both graphs' plots start at the same place, whatever their dB say: their edges line up. -->
<script lang="ts">
  import type { Snippet } from "svelte";
  import type { DataAttributes } from "../ui/attrs";
  import { tip } from "../ui/tooltip";
  import { across, HZ_MARKS, hzAt, UNITS, type Range } from "./scales";

  interface Props extends DataAttributes {
    range: Range;
    /** the dB with a line and a number, and those with only a fainter line */
    majors: readonly number[];
    minors?: readonly number[];
    unit: string;
    /** its screen-reader name */
    name: string;
    tooltip?: string;
    /** the plot itself, inside its axes */
    el?: HTMLDivElement;
    /** the frequency (Hz) under the pointer, and null when it leaves */
    onpoint?: (hz: number) => void;
    onleave?: () => void;
    children?: Snippet;
    over?: Snippet;
  }
  let {
    range,
    majors,
    minors = [],
    unit,
    name,
    tooltip,
    el = $bindable(),
    onpoint,
    onleave,
    children,
    over,
    ...data
  }: Props = $props();

  const place = (db: number) => (range[1] - db) / (range[1] - range[0]);
</script>

<div class="graph" role="group" aria-label={name} use:tip={tooltip} {...data}>
  <div class="axis-y" aria-hidden="true">
    <span class="unit">{unit}</span>
    {#each majors as db (db)}<span class="num" style:top={`${place(db) * 100}%`}>{db}</span>{/each}
  </div>
  <div
    bind:this={el}
    class="plot"
    role="presentation"
    onpointermove={(e) => {
      const r = e.currentTarget.getBoundingClientRect();
      const part = (e.clientX - r.left) / r.width;
      if (part >= 0 && part <= 1) onpoint?.(hzAt(part));
      else onleave?.();
    }}
    onpointerleave={() => onleave?.()}
  >
    <svg viewBox={`0 0 ${UNITS} ${UNITS}`} preserveAspectRatio="none" aria-hidden="true">
      <g class="grid">
        {#each minors as db (db)}
          <line class="minor" x1="0" x2={UNITS} y1={place(db) * UNITS} y2={place(db) * UNITS} />
        {/each}
        {#each majors as db (db)}
          <line x1="0" x2={UNITS} y1={place(db) * UNITS} y2={place(db) * UNITS} />
        {/each}
        {#each HZ_MARKS.slice(1, -1) as [hz] (hz)}
          <line x1={across(hz) * UNITS} x2={across(hz) * UNITS} y1="0" y2={UNITS} />
        {/each}
      </g>
      {@render children?.()}
    </svg>
    {@render over?.()}
  </div>
  <div class="axis-x" aria-hidden="true">
    {#each HZ_MARKS as [hz, words] (hz)}<span style:left={`${across(hz) * 100}%`}>{words}</span>{/each}
  </div>
</div>

<style>
  .graph {
    position: relative;
    padding: 0 0 20px 48px;
  }
  .plot {
    position: relative;
    height: 100%;
    border: solid var(--g-axis);
    border-width: 0 0 1px 1px;
  }
  svg {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    overflow: hidden;
  }
  .grid line {
    stroke: var(--g-grid);
    stroke-width: 1;
    vector-effect: non-scaling-stroke;
  }
  .grid .minor {
    stroke: var(--g-minor);
  }
  .axis-y,
  .axis-x {
    position: absolute;
    color: var(--muted);
    font-size: 10.5px;
    line-height: 12px;
  }
  .axis-y {
    inset: 0 auto 20px 0;
    width: 42px;
  }
  .axis-y > span {
    position: absolute;
    right: 0;
    transform: translateY(-50%);
  }
  .axis-y > .unit {
    /* (turned round its own middle, at the axis's left edge) */
    right: auto;
    left: 6px;
    top: 50%;
    white-space: nowrap;
    transform: translate(-50%, -50%) rotate(-90deg);
  }
  .axis-x {
    inset: auto 0 0 48px;
    height: 20px;
  }
  .axis-x > span {
    position: absolute;
    top: 4px;
    transform: translateX(-50%);
  }
</style>
