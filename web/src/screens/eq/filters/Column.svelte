<!-- One filter in the editor: its number (as its handle's), its gain's box and slider, the knobs and boxes of its
     frequency and Q, its type, On and ✕. Off: gray, its values still shown. -->
<script lang="ts">
  import type { EqFilter } from "../../../lib/api/types/EqFilter.gen";
  import { Button, Check, Select } from "../../../lib/ui";
  import type { Editing } from "./editing.svelte";
  import Knob from "./Knob.svelte";
  import Slider from "./Slider.svelte";
  import { limitText, typeOf, TYPES } from "./values";
  import ValueBox from "./ValueBox.svelte";

  let { editing, filter, i }: { editing: Editing; filter: EqFilter; i: number } = $props();

  const n = $derived(i + 1);
  const off = $derived(!filter.enabled);
  const [gain, freq, q] = $derived([editing.limit("gain"), editing.limit("freq"), editing.limit("q")]);
</script>

<div class="column" class:off role="group" aria-label={`Filter ${n}`}>
  <span class="number" aria-hidden="true">{n}</span>
  <ValueBox
    {editing}
    {i}
    of="gain"
    value={filter.gain}
    disabled={off}
    name={`Filter ${n} gain (dB)`}
    tooltip={`Filter ${n} gain (${limitText(gain)})`}
    guide="filter-gain"
  />
  <Slider
    {n}
    gain={filter.gain}
    top={editing.seenTop}
    limit={gain}
    disabled={off}
    onslide={(v) => editing.change(i, { gain: v })}
  />
  <div class="pair" aria-hidden="true"><span>Hz</span><span>Q</span></div>
  <div class="pair">
    <Knob
      {n}
      what="frequency"
      value={filter.freq}
      limit={freq}
      disabled={off}
      guide="filter-freq-knob"
      onturn={(v) => editing.change(i, { freq: v })}
    />
    <Knob
      {n}
      what="Q"
      value={filter.q}
      limit={q}
      disabled={off}
      guide="filter-q-knob"
      onturn={(v) => editing.change(i, { q: v })}
    />
  </div>
  <div class="pair">
    <ValueBox
      {editing}
      {i}
      of="freq"
      value={filter.freq}
      disabled={off}
      name={`Filter ${n} frequency (Hz)`}
      tooltip={`Filter ${n} frequency (${limitText(freq)})`}
      guide="filter-freq"
    />
    <ValueBox
      {editing}
      {i}
      of="q"
      value={filter.q}
      disabled={off}
      name={`Filter ${n} Q`}
      tooltip={`Filter ${n} Q (${limitText(q)})`}
      guide="filter-q"
    />
  </div>
  <Select
    name={`Filter ${n} type`}
    items={TYPES}
    value={typeOf(filter)}
    disabled={off}
    onchoose={(type) => editing.change(i, { type })}
    data-guide={`filter-type:${n}`}
    data-help="#sliders"
  />
  <div class="pair">
    <Check
      checked={filter.enabled}
      aria-label={`Filter ${n} on`}
      onchange={(e) => editing.change(i, { enabled: e.currentTarget.checked })}
      data-guide={`filter-on:${n}`}
      data-help="#sliders"
    />
    <Button
      kind="quiet"
      icon="close"
      name={`Remove filter ${n}`}
      onclick={() => editing.remove(i)}
      data-guide={`filter-remove:${n}`}
      data-help="#sliders"
    />
  </div>
</div>

<style>
  .column {
    display: grid;
    flex: none;
    width: 138px;
    grid-template-rows: subgrid;
    grid-row: 1 / -1;
    place-items: center;
    border-radius: 8px;
    color: var(--ink2);
    font-size: 12px;
    transition: background 0.15s;
  }
  .column:hover {
    background: var(--subtle);
  }
  .number::before {
    content: "";
    display: inline-block;
    box-sizing: border-box;
    width: 5px;
    height: 5px;
    margin: 0 6px 2px 0;
    border-radius: 50%;
    background: var(--g-eq);
  }
  .off .number::before {
    width: 6px;
    height: 6px;
    border: 1px solid var(--muted);
    background: none;
  }
  .pair {
    display: grid;
    grid-template-columns: 62px 62px;
    column-gap: 6px;
    place-items: center;
  }
  .column :global(.textbox) {
    padding: 0 4px;
    font-weight: 500;
    text-align: center;
    background: none;
    transition: background 0.15s;
  }
  .column:hover :global(.textbox),
  .column :global(.textbox:focus) {
    background: var(--field);
  }
  .column :global(.numberbox > .textbox) {
    padding: 0 4px;
  }
  /* (as wide as the type it shows) */
  .column :global(.combo) {
    color: var(--ink2);
    background: none;
  }
  .column :global(.combo:hover) {
    background: var(--field);
  }
  .column :global(.combo[aria-disabled="true"]) {
    color: var(--disabled);
  }
  .column :global(.combo .t:not(.shown)) {
    display: none;
  }
  .pair :global(.check) {
    gap: 0;
  }
  .pair :global(.btn) {
    color: var(--ink2);
  }
  .pair :global(.btn svg) {
    width: 12px;
    height: 12px;
  }
  @media (forced-colors: active) {
    .number::before {
      forced-color-adjust: none;
    }
  }
</style>
