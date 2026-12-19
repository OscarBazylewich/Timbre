<!-- A part that scrolls up and down only (the Settings screen, a device's card). Its scroll bar goes in its right
     margin (`side` px: the bar and the rest beside it, at least 2 px; the demos' thin bar is 10 px in Edge, so 4 px),
     so its cards stay where they are when the bar comes; and its smallest width is what its content needs, so the
     window's smallest width never cuts a card. -->
<script lang="ts">
  import type { Snippet } from "svelte";
  import type { DataAttributes } from "./attrs";

  let { side = 14, children, ...data }: { side?: number; children?: Snippet } & DataAttributes = $props();
  let el = $state<HTMLDivElement>();
  let bar = $state(0);

  $effect(() => {
    const area = el;
    if (!area) return;
    // (the room the engine keeps for the bar, with or without one: its width at this zoom)
    const measure = () => {
      const s = getComputedStyle(area);
      bar = Math.max(0, area.offsetWidth - area.clientWidth - parseFloat(s.borderLeftWidth) - parseFloat(s.borderRightWidth));
    };
    measure();
    if (typeof ResizeObserver === "undefined") return;
    const watch = new ResizeObserver(measure);
    watch.observe(area);
    return () => watch.disconnect();
  });
</script>

<div bind:this={el} class="scroll-area" style:padding-right={`${Math.max(2, side - bar)}px`} {...data}>
  {#if children}{@render children()}{/if}
</div>

<style>
  .scroll-area {
    overflow: hidden auto;
    scrollbar-gutter: stable;
    min-width: min-content;
    min-height: 0;
  }
</style>
