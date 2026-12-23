<!-- The filters of the EQ shown, as a graphic EQ (demo I): the tools, then the dB at the left, the pre-amp (set for
     you) and a column for each filter, with a line across at each dB marked. The columns scroll sideways, the dB
     stay. -->
<script lang="ts">
  import { tick, untrack } from "svelte";
  import { moveFocusOff } from "../../../lib/api/focus-ring";
  import { Button, Check } from "../../../lib/ui";
  import type { PartProps } from "../layout/slots";
  import Column from "./Column.svelte";
  import { editingOf } from "./editing.svelte";
  import { down, marksOf, markText } from "./values";

  let { eq }: PartProps = $props();
  const editing = untrack(() => editingOf(eq));

  $effect.pre(() => {
    void eq.shown;
    untrack(() => editing.follow());
  });

  const top = $derived(editing.seenTop);
  const marks = $derived(marksOf(top));
  const preamp = $derived((eq.onPage.numbers?.preamp ?? 0).toFixed(1));
  const place = (db: number) => down(db, top) * 156;

  let undoAll = $state<HTMLButtonElement>();

  async function add(): Promise<void> {
    editing.add();
    await tick();
    if (editing.strip) editing.strip.scrollLeft = editing.strip.scrollWidth;
  }
</script>

<div class="editor" bind:this={editing.editor} data-guide="filters-editor">
  <div class="tools" data-guide="filter-tools">
    <Button bind:el={editing.addButton as HTMLButtonElement} onclick={add} data-guide="filter-add" data-help="#sliders">
      Add filter
    </Button>
    <Button
      tooltip="Sort filters by frequency"
      onclick={() => editing.sort()}
      data-guide="filter-sort"
      data-help="#sliders">Sort</Button
    >
    <Button
      bind:el={undoAll}
      disabled={!editing.seenEdited}
      onclick={() => {
        if (undoAll) moveFocusOff(undoAll);
        editing.undoAll();
      }}
      data-guide="filter-undo-all"
      data-help="#sliders">Undo all</Button
    >
    <div class="live">
      <Check
        text="Show the graph while you edit"
        tooltip="Only when the graph is scrolled out of view"
        bind:el={editing.liveBox as HTMLInputElement}
        bind:checked={() => editing.live, (on) => editing.setLive(on)}
        data-guide="live-graph-on"
        data-help="#live-graph"
      />
      {#if editing.undoChanges}
        <Button
          tooltip="Restore the EQ from before the changes, here and on the device"
          onclick={editing.undoChanges}
          data-guide="undo-changes"
          data-help="#live-apply">Undo changes</Button
        >
      {/if}
    </div>
  </div>

  <div class="strip" bind:this={editing.strip}>
    <div class="labels">
      <span></span>
      <span>Gain (dB)</span>
      <span class="scale" aria-hidden="true">
        {#each marks as db (db)}<span style:top={`${19 + place(db)}px`}>{markText(db)}</span>{/each}
      </span>
      <span></span><span></span><span></span>
      <span>Type</span>
      <span>On</span>
    </div>
    <div class="columns">
      {#each marks as db (db)}
        <span class="line" class:zero={db === 0} style:top={`${36 + 32 + 19 + place(db)}px`}></span>
      {/each}
      <div class="preamp">
        <span class="head">Pre-amp<br />automatic</span>
        <span>{preamp}</span>
        <div
          class="meter"
          role="meter"
          aria-label="Pre-amp"
          aria-valuemin={-top}
          aria-valuemax={top}
          aria-valuenow={Number(preamp)}
          aria-valuetext={`${preamp} dB`}
        >
          <span class="fill" style:top="78px" style:height={`${Math.max(0, place(Number(preamp)) - 78)}px`}></span>
        </div>
      </div>
      {#each editing.seen as filter, i (i)}
        <Column {editing} {filter} {i} />
      {:else}
        <p class="none">No filters. Click Add filter.</p>
      {/each}
    </div>
  </div>
</div>

<style>
  .tools {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px 6px;
    padding: 8px 0 12px;
  }
  .live {
    display: flex;
    flex: 1 0 auto;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    max-width: 100%;
    margin-left: 12px;
  }
  .strip {
    display: flex;
    margin: 0 -3px;
    padding: 0 3px 3px 0;
    overflow: auto hidden;
    /* (a control that gets the focus comes out from under the dB) */
    scroll-padding: 0 8px 0 80px;
    scrollbar-width: thin;
    scrollbar-color: var(--scroll) transparent;
  }
  .labels,
  .columns {
    display: grid;
    flex: none;
    grid-template-rows: 36px 32px 194px 20px 44px 36px 40px 36px;
  }
  .labels {
    position: sticky;
    left: 0;
    z-index: 2;
    place-items: center end;
    width: 75px;
    padding: 0 8px 0 3px;
    color: var(--ink2);
    font-size: 12px;
    background: var(--bg);
  }
  .scale {
    position: relative;
    width: 100%;
    height: 100%;
    font-variant-numeric: tabular-nums;
  }
  .scale > span {
    position: absolute;
    right: 0;
    line-height: 16px;
    transform: translateY(-50%);
  }
  .columns {
    position: relative;
    grid-auto-flow: column;
  }
  .line {
    position: absolute;
    right: 0;
    left: 0;
    height: 1px;
    background: var(--line);
    pointer-events: none;
  }
  .line.zero {
    background: var(--g-axis);
  }
  .preamp {
    position: relative;
    display: grid;
    grid-row: 1 / 4;
    grid-template-rows: subgrid;
    place-items: center;
    width: 84px;
    border-right: 1px solid var(--line);
    color: var(--ink2);
    font-size: 12px;
    font-variant-numeric: tabular-nums;
  }
  .head {
    line-height: 18px;
    text-align: center;
  }
  .meter {
    position: relative;
    align-self: start;
    width: 3px;
    height: 156px;
    margin-top: 19px;
    border-radius: 2px;
    background: var(--track);
  }
  .meter .fill {
    position: absolute;
    right: 0;
    left: 0;
    border-radius: 2px;
    background: var(--strong);
  }
  .none {
    position: relative;
    grid-row: 1 / 4;
    align-self: center;
    padding: 2px 10px;
    margin-left: 24px;
    color: var(--muted);
    white-space: nowrap;
    background: var(--bg);
  }
  @media (forced-colors: active) {
    .line.zero {
      background: var(--line);
    }
    .meter,
    .meter .fill {
      forced-color-adjust: none;
    }
  }
</style>
