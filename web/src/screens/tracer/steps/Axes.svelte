<!-- 1 Axes: the values of the two red and two blue lines, how the lines follow the grid, and what the app read. -->
<script lang="ts">
  import { helpOf } from "../../../lib/help";
  import Button from "../../../lib/ui/Button.svelte";
  import Check from "../../../lib/ui/Check.svelte";
  import type { Tracer } from "../tracer.svelte";
  import TypedBox from "./TypedBox.svelte";
  import { leave, rangeTip, set } from "./values";

  let { tracer }: { tracer: Tracer } = $props();
  const s = $derived(tracer.state);

  const ROWS = [
    { words: "Red lines (dB)", boxes: [["d1", "Top", "Top red line (dB)"], ["d2", "Bottom", "Bottom red line (dB)"]] },
    { words: "Blue lines (Hz)", boxes: [["f1", "Left", "Left blue line (Hz)"], ["f2", "Right", "Right blue line (Hz)"]] },
  ] as const;
</script>

{#if s}
  <p class="ink2">
    Align red lines to two dB grid lines and blue lines to two frequency grid lines, then enter their values
  </p>
  <div class="t-grid" data-guide="trace-values">
    {#each ROWS as row (row.words)}
      <span class="ink2">{row.words}</span>
      {#each row.boxes as [key, words, name] (key)}
        {@const db = key === "d1" || key === "d2"}
        <span class="ink2 side-word">{words}</span>
        <TypedBox
          value={s.values[key]}
          rev={s.rev}
          typed={(text) => set(tracer, key, text)}
          left={(text) => leave(tracer, key, text)}
          {name}
          placeholder={tracer.hasPicture ? (db ? "Enter dB" : "Enter Hz") : ""}
          tooltip={rangeTip(`#tr-${key}`, db ? s.values.allowed_db : s.values.allowed_hz)}
          data-guide={`trace-${key}`}
          data-help={`#tr-${key}`}
        />
      {/each}
    {/each}
  </div>
  <div class="checks">
    <Check
      bind:checked={() => s.values.snap, (on) => set(tracer, "snap", on)}
      text="Align with grid lines"
      data-guide="trace-snap"
      data-help="#tr-snap"
    />
    <Check
      bind:checked={() => s.values.every, (on) => set(tracer, "every", on)}
      text="Follow all grid lines"
      tooltip={helpOf("#tr-every").line}
      data-guide="trace-every"
      data-help="#tr-every"
    />
  </div>
  <div class="row">
    <Button
      tooltip="Move the red and blue lines to the grid again"
      disabled={!tracer.hasPicture}
      data-guide="trace-detect"
      onclick={() => tracer.go("trace_detect", {})}>Find axes again</Button
    >
    <Button
      tooltip="Fill the 4 values from the axis labels"
      disabled={!tracer.hasPicture || s.reading_labels}
      data-guide="trace-read-labels"
      onclick={() => tracer.go("trace_read_labels", {})}>Read labels</Button
    >
  </div>
  {#if s.axis_note}<p class="note ink2 small" data-guide="trace-axis-note">{s.axis_note}</p>{/if}
{/if}

<style>
  .t-grid {
    display: grid;
    grid-template-columns: auto auto minmax(0, 1fr) auto minmax(0, 1fr);
    gap: 8px;
    align-items: center;
    margin: 14px 0 10px;
    white-space: nowrap;
  }
  .t-grid :global(.textbox) {
    width: 100%;
  }
  .checks {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 2px;
    margin-bottom: 12px;
  }
  .note {
    margin-top: 12px;
    overflow-wrap: anywhere;
    white-space: pre-line;
  }
</style>
