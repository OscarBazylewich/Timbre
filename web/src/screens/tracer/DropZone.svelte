<!-- With no picture: where a graph is dropped, or opened. -->
<script lang="ts">
  import Button from "../../lib/ui/Button.svelte";
  import type { Tracer } from "./tracer.svelte";

  let { tracer }: { tracer: Tracer } = $props();
  let open = $state<HTMLButtonElement>();

  $effect(() => {
    const el = open ?? null;
    tracer.openDrop = el;
    return () => {
      if (tracer.openDrop === el) tracer.openDrop = null;
    };
  });
</script>

<div class="drop">
  <div class="dashed">
    <p class="strong">Drag a frequency response graph here</p>
    <div class="row gap">
      <span>or paste (Ctrl+V), or</span>
      <Button
        kind="accent"
        icon="open"
        bind:el={open}
        disabled={tracer.busy}
        data-guide="trace-open"
        onclick={() => tracer.choose()}>Open image…</Button
      >
    </div>
    <p class="muted">PNG, JPG, WebP, BMP, GIF, or TIFF</p>
  </div>
</div>

<style>
  .drop {
    display: grid;
    min-width: 0;
    min-height: 0;
    padding: 12px;
    background: var(--field-disabled);
    border-radius: var(--radius-card);
  }
  .dashed {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 10px;
    min-width: 0;
    padding: 12px;
    text-align: center;
    border: 1.5px dashed var(--strong);
    border-radius: 6px;
  }
  .row {
    justify-content: center;
  }
</style>
