<!-- A slider of the bar (Volume, Tone): it acts while it moves, the arrow keys and the mouse wheel move it too, and it
     is kept as it is let go. -->
<script lang="ts">
  import type { DataAttributes } from "../../../lib/ui/attrs";
  import { tip } from "../../../lib/ui";
  import { notches, WHEEL_STEPS } from "../filters/values";

  interface Props extends DataAttributes {
    name: string;
    min: number;
    max: number;
    value: number;
    /** the value in words */
    text: string;
    tooltip?: string;
    onslide: (value: number) => void;
    onkeep: () => void;
  }
  let { name, min, max, value, text, tooltip, onslide, onkeep, ...data }: Props = $props();

  let turned = 0;
  function wheel(e: WheelEvent): void {
    const by = notches(e);
    if (!by || e.ctrlKey) return;
    e.preventDefault();
    if (by * turned < 0) turned = 0; // (the other way: from here)
    turned += by * WHEEL_STEPS;
    const steps = Math.trunc(turned);
    turned -= steps;
    const next = Math.min(max, Math.max(min, value + steps));
    if (next === value) return;
    onslide(next);
    onkeep();
  }
</script>

<input
  type="range"
  class="slider"
  {min}
  {max}
  step="1"
  {value}
  aria-label={name}
  aria-valuetext={text}
  style:--v={`${((value - min) / (max - min)) * 100}%`}
  use:tip={tooltip}
  oninput={(e) => onslide(e.currentTarget.valueAsNumber)}
  onchange={onkeep}
  onwheel={wheel}
  {...data}
/>
