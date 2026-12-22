<!-- What a demo draws on the page, under the card: the ring round the control pointed at, text typed over a field, a
     drag's trail. In the accent, or in Windows' highlight colour in a contrast theme. -->
<script lang="ts">
  import type { Guide, Typed } from "./guide.svelte";
  import { height, width } from "./place";

  let { guide }: { guide: Guide } = $props();

  /** The field's own font and the place where its words start. */
  function field(t: Typed): string {
    const s = getComputedStyle(t.el);
    const pad = `calc(${s.paddingLeft} + ${s.borderLeftWidth})`;
    return `left: ${t.at.left}px; top: ${t.at.top}px; width: ${width(t.at)}px; height: ${height(t.at)}px; font: ${s.font}; padding-left: max(6px, ${pad}); justify-content: ${s.textAlign === "center" ? "center" : "start"}`;
  }
</script>

<div class="marks" aria-hidden="true">
  {#if guide.ringed}
    {@const r = guide.ringed}
    <span
      class="ring"
      style:left={`${r.left}px`}
      style:top={`${r.top}px`}
      style:width={`${width(r)}px`}
      style:height={`${height(r)}px`}
    ></span>
  {/if}
  {#each guide.typed as t (t.el)}
    {#if width(t.at) > 0 && height(t.at) > 0}
      <span class="field" style={field(t)}><span class="text">{t.text}</span><span class="caret"></span></span>
    {/if}
  {/each}
  {#if guide.trail}
    {@const [a, b] = guide.trail}
    <svg><line x1={a.x} y1={a.y} x2={b.x} y2={b.y} /></svg>
  {/if}
</div>

<style>
  .marks,
  .marks > svg {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    pointer-events: none;
    forced-color-adjust: none;
  }
  .ring {
    position: absolute;
    border: 2px dashed var(--accent);
    border-radius: 8px;
  }
  .field {
    position: absolute;
    display: flex;
    align-items: center;
    overflow: hidden;
    color: var(--ink);
    white-space: pre;
    background: linear-gradient(var(--field), var(--field)) var(--bg);
    border-radius: var(--radius-ctl);
    box-shadow: inset 0 0 0 1.5px var(--accent);
  }
  .caret {
    flex: none;
    width: 1px;
    height: 1.2em;
    margin-left: 1px;
    background: var(--ink);
  }
  line {
    stroke: var(--accent);
    stroke-width: 3;
    stroke-linecap: round;
  }
</style>
