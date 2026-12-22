<!-- Close: an EQ made by hand off the page, back to what was there before it. It shows only with such an EQ. -->
<script lang="ts">
  import { Button } from "../../../lib/ui";
  import type { Runs } from "./runs.svelte";

  let { runs }: { runs: Runs } = $props();
</script>

{#if runs.run?.mode === "manual"}
  <Button
    icon="close"
    tooltip="Return to previous EQ (edits stay in the list)"
    data-guide="hand-close"
    data-help="#hand-close"
    onclick={() => runs.close()}>Close</Button
  >
{/if}
