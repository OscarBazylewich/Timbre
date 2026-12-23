<!-- The graph column (demo I's stage): the title with "Error without EQ" and History, the curves' names with View, Y
     range and Channels, the values under the pointer, the graph, the EQ graph, and the Filters fold while an EQ is
     shown. The graph takes the height the window has. -->
<script lang="ts">
  import { tick, untrack } from "svelte";
  import CurveNames from "../../../lib/graph/CurveNames.svelte";
  import EqGraph from "../../../lib/graph/EqGraph.svelte";
  import Graph from "../../../lib/graph/Graph.svelte";
  import { readout } from "../../../lib/graph/drawing";
  import { Button, Check, Fold, Select } from "../../../lib/ui";
  import type { MakeEq } from "./eq.svelte";
  import Slot from "./Slot.svelte";
  import type { Parts } from "./slots";

  let { eq, parts }: { eq: MakeEq; parts: Parts | null } = $props();

  const VIEWS = [
    { value: "rel", text: "Difference from target" },
    { value: "abs", text: "Frequency response" },
  ];
  const Y_RANGES = [
    { value: "auto", text: "Automatic" },
    ...["30", "40", "50", "60"].map((db) => ({ value: db, text: `${db} dB` })),
  ];
  const EQ_TIP =
    "Drag handle: frequency & gain · Scroll on handle: Q · Right-click: filter type or remove · Double-click graph: add filter";

  const curves = $derived(eq.curves);
  const several = $derived((curves?.channels.length ?? 0) > 1);
  const files = $derived(curves && curves.channel_names.length === curves.channels.length ? curves.channel_names : []);
  const shown = $derived(eq.onPage.shown);
  const numbers = $derived(shown ? eq.onPage.numbers : null);
  const gain = $derived(numbers?.eq ?? null);
  /** What a double-click on the EQ graph does, while it has no filter (the same features as Handles.svelte's). */
  const doubleClick = $derived.by(() => {
    if (!shown) return eq.shows("manual") ? "Double-click here to add a filter and start a manual EQ" : "";
    return !shown.filters.length && (eq.shows("manual") || eq.shows("handles")) ? "Double-click here to add a filter" : "";
  });

  // (only the values under the pointer change as it moves: nothing is drawn again)
  let hz = $state<number | null>(null);
  const pointed = $derived(eq.guided?.hz ?? hz);
  const values = $derived(pointed === null ? "" : readout(eq.drawing, pointed));

  let opened = $state(false);
  const filtersOpen = $derived(eq.guided?.filtersOpen ?? opened);
  /** The title was pressed to open it: only then does the column scroll. */
  let pressed = false;
  /** (a fold says so too when it is opened for the Guide) */
  function toggled(open: boolean): void {
    const byYou = pressed;
    pressed = false;
    if (eq.guided?.filtersOpen !== undefined) return;
    opened = open;
    if (open && byYou) void slidersInSight();
  }
  /** The column scrolled down until the sliders show, never past the Filters title. No further than that: with less
   * than half of the graph in sight its floating copy comes, over the filters. */
  async function slidersInSight(): Promise<void> {
    await tick(); // (the graph gets lower as the fold opens)
    const fold = stage?.querySelector(".filters");
    const to = fold?.querySelector("[data-guide^='filter-slider:']") ?? fold?.querySelector("[data-guide='filter-tools']");
    if (!stage || !fold || !to) return;
    const seen = stage.getBoundingClientRect();
    const down = Math.min(to.getBoundingClientRect().bottom - seen.bottom, fold.getBoundingClientRect().top - seen.top);
    if (down > 0) stage.scrollTop += Math.ceil(down);
  }
  // (a new EQ with no filters: its words say to click Add filter, which is in the fold. Only then, not after the last
  // filter of an EQ is removed)
  const shownId = $derived(eq.shown?.id);
  $effect(() => {
    if (shownId === undefined) return;
    untrack(() => {
      if (!eq.shown?.filters.length) opened = true;
    });
  });
  const summary = $derived(
    shown ? `${shown.filters.length}${numbers ? ` · Pre-amp ${numbers.preamp.toFixed(1)} dB` : ""}` : "",
  );

  let stage = $state<HTMLElement>();
  let graph = $state<HTMLElement>();
  $effect(() => {
    if (!stage || !graph || typeof IntersectionObserver === "undefined") return;
    const watch = new IntersectionObserver(
      (seen) => {
        const now = seen.at(-1);
        if (now) untrack(() => (eq.graphSeen = now.intersectionRatio));
      },
      { root: stage, threshold: [0, 0.25, 0.5, 0.75, 1] },
    );
    watch.observe(graph);
    return () => watch.disconnect();
  });
</script>

<section class="stage" bind:this={stage} aria-label="Graph">
  <div class="head">
    <h2 class="title">
      {#if eq.title}<span>{eq.title[0]}</span> <span><span class="arrow">→</span> {eq.title[1]}</span>{/if}
    </h2>
    {#if curves && curves.no_eq_rms !== null}
      <span class="tag" class:elsewhere={eq.front === "result" && shown} data-guide="error-without-eq"
        >Error without EQ&nbsp; {curves.no_eq_rms.toFixed(2)} dB</span
      >
    {/if}
    {#if eq.shows("history")}
      <Button icon="history" tooltip="History" data-guide="history" onclick={() => void eq.openHistory(false)} />
    {/if}
  </div>

  <div class="view-line">
    <CurveNames
      curves={eq.drawing.curves}
      ontoggle={(key) => eq.toggleCurve(key)}
      onremove={(curve) => eq.removeCurve(curve)}
      data-guide="curve-names"
      data-help="#curve-names"
    />
    <div class="views">
      {#if eq.previews.length}
        <Button kind="quiet" icon="hide" data-guide="hide-previews" onclick={() => (eq.previews = [])}>Hide previews</Button>
      {/if}
      {#if eq.shows("graph_views")}
        <span class="pair">
          <span class="ink2">View</span>
          <Select
            name="View"
            items={VIEWS}
            value={eq.view.view === "rel" ? "rel" : "abs"}
            onchoose={(view) => eq.setView({ view })}
            data-guide="graph-view"
            data-help="#opt-view"
          />
        </span>
        <span class="pair">
          <span class="ink2">Y range</span>
          <Select
            name="Y range"
            items={Y_RANGES}
            value={Y_RANGES.some((y) => y.value === eq.view.y) ? eq.view.y : "auto"}
            onchoose={(y) => eq.setView({ y })}
            data-guide="graph-y-range"
            data-help="#opt-y"
          />
        </span>
        {#if several}
          <Check
            text="Channels"
            tooltip="Each file (L, R, seatings) behind the average"
            checked={eq.view.channels}
            onchange={(e) => eq.setView({ channels: e.currentTarget.checked })}
            data-guide="graph-channels"
            data-help="#opt-ch"
          />
          {#if eq.view.channels && files.length}
            <Button
              kind="quiet"
              tooltip="Select which files Channels shows"
              menu={files.map((name) => {
                const on = !eq.filesOff.has(name);
                return { text: name, checked: on, stays: true, onclick: () => eq.showFile(name, !on) };
              })}
              data-guide="graph-files"
              data-help="#opt-files">Files</Button
            >
          {/if}
        {/if}
      {/if}
    </div>
  </div>
  <p class="values" data-guide="graph-values">{values}</p>

  <div class="main" class:small={filtersOpen && shown} bind:this={graph}>
    <Graph
      drawing={eq.drawing}
      marker={eq.marker}
      empty={eq.empty}
      onpoint={(at) => (hz = at)}
      onleave={() => (hz = null)}
      data-guide="graph"
    />
  </div>
  <div class="eq">
    <EqGraph
      f={numbers?.f ?? []}
      {gain}
      tops={eq.tops}
      held={eq.held?.top ?? null}
      tooltip={eq.shows("handles") ? EQ_TIP : undefined}
      empty={doubleClick}
      data-guide="eq-graph"
      data-help="#eq-graph"
    >
      {#snippet handles({ range, plot })}
        <Slot {eq} part={parts?.handles} title="Handles" {range} {plot} />
      {/snippet}
    </EqGraph>
  </div>
  {#if eq.note}<p class="muted note">{eq.note}</p>{/if}

  {#if shown}
    <div class="filters">
      <Fold
        title="Filters"
        {summary}
        bind:open={() => filtersOpen, toggled}
        onpress={(open) => (pressed = open)}
        data-guide="filters-fold"
      >
        <Slot {eq} part={parts?.filters} title="Filters" />
      </Fold>
    </div>
  {/if}
</section>

<style>
  .stage {
    display: flex;
    flex-direction: column;
    min-width: 0;
    padding: 16px 24px 12px;
    overflow: hidden auto;
    scrollbar-width: thin;
    scrollbar-color: var(--scroll) transparent;
  }
  .stage > * {
    flex: none;
  }
  .head {
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: 32px;
    margin-bottom: 8px;
  }
  /* (the target goes to a line of its own when the two don't fit in one; neither is cut) */
  .title {
    display: flex;
    flex: 1;
    flex-wrap: wrap;
    gap: 0 8px;
    min-width: 0;
    font-size: 15px;
    font-weight: 600;
    line-height: 20px;
  }
  .title > span {
    min-width: 0;
    overflow-wrap: anywhere;
  }
  .arrow {
    margin-right: 4px;
  }
  /* (Your result shows it under the EQ's error. Its room stays: the title and the graph don't move as you change tabs) */
  .tag.elsewhere {
    visibility: hidden;
  }
  .view-line {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 4px 16px;
    font-size: 12px;
  }
  .views {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 4px 8px;
    margin-left: auto;
  }
  .pair {
    display: inline-flex;
    align-items: center;
    gap: 4px;
  }
  .views :global(.combo) {
    height: 28px;
    padding: 0 6px;
    background: none;
  }
  .views :global(.combo:hover) {
    background: var(--field);
  }
  .views :global(.btn) {
    height: 28px;
    padding: 0 8px;
  }
  .views :global(.check input) {
    width: 16px;
    height: 16px;
  }
  /* (its line is always there: the graph doesn't move as the pointer comes and goes) */
  .values {
    height: 16px;
    margin: 2px 0 4px;
    overflow: hidden;
    color: var(--ink2);
    font-size: 11.5px;
    line-height: 16px;
    text-align: right;
    text-overflow: ellipsis;
    white-space: pre;
    font-variant-numeric: tabular-nums;
  }
  .main {
    display: grid;
    flex: 1 0 260px;
    max-height: 680px;
  }
  .main.small {
    flex: none;
    height: 190px;
  }
  .eq {
    display: grid;
    height: 112px;
    margin-top: 8px;
  }
  .note {
    margin-top: 6px;
    font-size: 12px;
    overflow-wrap: anywhere;
  }
  .filters {
    margin-top: 10px;
    padding-top: 6px;
    border-top: 1px solid var(--line);
  }
  @media (max-width: 1099px) {
    .stage {
      padding: 16px 16px 12px;
    }
  }
  /* (near the smallest window the title has the whole width, the rest a line under it: beside them a long name took ten
     lines, all of the graph's room) */
  @media (max-width: 840px) {
    .head {
      flex-wrap: wrap;
      justify-content: flex-end;
      gap: 4px 12px;
    }
    .title {
      flex-basis: 100%;
    }
  }
</style>
