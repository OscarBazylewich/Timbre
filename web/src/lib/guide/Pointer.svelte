<!-- Over all the rest of a Guide: a demo's numbered markers, a click's ripple, and the pointer with its "demo" tag and
     what goes with it (a key's cap, a file's name). -->
<script lang="ts">
  import Icon from "../ui/Icon.svelte";
  import type { Guide } from "./guide.svelte";

  let { guide }: { guide: Guide } = $props();

  const pointer = $derived(guide.playing ? guide.pointer : null);
  const held = $derived(guide.things.filter((t) => t.what.kind === "key" || t.what.kind === "file"));
</script>

<div class="marks" aria-hidden="true">
  {#each guide.marks as m (m.n)}
    <span class="marker" data-marker={m.n} style:left={`${m.at.x}px`} style:top={`${m.at.y}px`}>{m.n}</span>
  {/each}
  <svg>
    {#if guide.ripple !== null && pointer}
      {@const r = 6 + 18 * guide.ripple}
      <g opacity={0.8 * (1 - guide.ripple)} data-ripple>
        <!-- (the halo: a click on a button in the accent shows too) -->
        <circle class="halo" cx={pointer.x} cy={pointer.y} r={r + 2.25} />
        <circle class="wave" cx={pointer.x} cy={pointer.y} {r} />
      </g>
    {/if}
  </svg>
  {#if pointer}
    <div class="pointer" style:transform={`translate3d(${pointer.x}px, ${pointer.y}px, 0)`} data-pointer>
      <svg class="arrow" width="17" height="26" viewBox="-1 -1 17 26">
        <polygon points="0,0 0,17 4.5,13 7.5,20 10,19 7,12.5 12.5,12.5" transform="scale(1.15)" />
      </svg>
      <div class="beside">
        <span class="tag">demo</span>
        {#each held as t (t.id)}
          <span bind:this={t.el} class={t.what.kind} data-shown={t.what.kind}>
            {#if t.what.kind === "file"}<Icon name="trace" />{/if}
            {"text" in t.what ? t.what.text : ""}
          </span>
        {/each}
      </div>
    </div>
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
  .marker {
    position: absolute;
    display: grid;
    place-items: center;
    width: 26px;
    height: 26px;
    margin: -13px 0 0 -13px;
    color: var(--on-accent);
    font-size: 12px;
    font-weight: 600;
    line-height: 1;
    background: var(--accent);
    border: 2px solid var(--bg);
    border-radius: 50%;
  }
  .wave,
  .halo {
    fill: none;
    stroke: var(--accent);
    stroke-width: 3;
    stroke-linecap: round;
  }
  .halo {
    stroke: var(--bg);
    stroke-width: 1.5;
  }
  .pointer {
    position: absolute;
    left: 0;
    top: 0;
    will-change: transform;
  }
  .arrow {
    position: absolute;
    left: -1px;
    top: -1px;
    fill: #fff;
    stroke: #000;
    stroke-width: 1.3;
  }
  .beside {
    position: absolute;
    left: 14px;
    top: 20px;
    display: flex;
    align-items: center;
    gap: 6px;
    white-space: nowrap;
  }
  .tag {
    padding: 0 6px;
    color: var(--on-accent);
    font-size: 10px;
    font-weight: 600;
    line-height: 15px;
    background: var(--accent);
    border-radius: 8px;
  }
  .key,
  .file {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 2px 8px;
    color: var(--ink);
    font-size: 12px;
    background: var(--menu);
    border: 1px solid var(--line);
    border-radius: 6px;
    box-shadow: var(--shadow-tip);
  }
  .key {
    font-weight: 600;
    border-color: var(--accent);
  }
</style>
