<!-- A stand-in part for the redraw counter's checks: `loop` puts in the mistake the Svelte trial made (an effect that
     reads a value and writes it again, here a turn later, so Svelte's own guard never sees it); without it, a click
     changes one line once. -->
<script lang="ts">
  let { loop = false }: { loop?: boolean } = $props();
  let count = $state(0);
  let clicks = $state(0);

  $effect(() => {
    const n = count;
    if (!loop) return;
    const t = setTimeout(() => (count = n + 1), 0);
    return () => clearTimeout(t);
  });
</script>

<button type="button" onclick={() => clicks++}>Add filter</button>
<p>{clicks} filters</p>
<p data-drawn>{loop ? count : 0}</p>
