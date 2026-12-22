<!-- Words on one line that end in "…" when their place is too narrow for them; their tooltip has them whole while they
     are cut, or `tooltip` always. -->
<script lang="ts">
  import { tip } from "../../../lib/ui";

  let { words, tooltip }: { words: string; tooltip?: string } = $props();
  let el = $state<HTMLElement>();
  let cut = $state(false);

  $effect(() => {
    void words;
    const span = el;
    if (!span) return;
    const measure = () => {
      cut = span.scrollWidth > span.clientWidth;
    };
    measure();
    if (typeof ResizeObserver === "undefined") return;
    const watch = new ResizeObserver(measure);
    watch.observe(span);
    return () => watch.disconnect();
  });
</script>

<span class="cut" bind:this={el} use:tip={tooltip ?? (cut ? words : "")}>{words}</span>

<style>
  .cut {
    display: block;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
