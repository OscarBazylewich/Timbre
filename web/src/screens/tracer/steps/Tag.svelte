<!-- The tag after a setting: "default" (its tooltip: how the app set the value), or "custom ↺", clicked to set it back. -->
<script lang="ts">
  import { guideName } from "../../../lib/api/conventions";
  import type { TraceTags } from "../../../lib/api/types/TraceTags.gen";
  import { tip } from "../../../lib/ui/tooltip";
  import type { Tracer } from "../tracer.svelte";

  let { tracer, of }: { tracer: Tracer; of: keyof TraceTags } = $props();
  const tag = $derived(tracer.state?.tags[of]);
</script>

{#if tag?.shown}
  {#if tag.yours}
    <button
      type="button"
      class="custom-tag"
      data-guide={guideName("trace-tag", of)}
      use:tip={tag.tip}
      onclick={() => tracer.go("trace_set", { what: "default", value: of })}>custom ↺</button
    >
  {:else}
    <span class="default-tag" data-guide={guideName("trace-tag", of)} use:tip={tag.tip}>default</span>
  {/if}
{/if}

<style>
  /* (Form.svelte's tags: the same height and room round the words, so nothing moves when one becomes the other) */
  .default-tag,
  .custom-tag {
    flex: none;
    padding: 0 6px;
    line-height: 22px;
    white-space: nowrap;
  }
  .custom-tag {
    height: 22px;
    border: 0;
    border-radius: 11px;
    background: none;
    color: var(--accent-text);
    font: inherit;
    font-size: 11px;
    cursor: default;
  }
  .custom-tag:hover {
    background: var(--field-hover);
  }
</style>
