<!-- The page of every window: the screen its label picks (router.ts), the window's bubbles, and the focus ring's
     rules (which window the keys are in use in). -->
<script lang="ts">
  import { onMount } from "svelte";
  import { focusRing } from "./lib/api/focus-ring";
  import { bubbleLayer } from "./lib/ui/bubbles.svelte";
  import { screenFor } from "./router";

  let { label }: { label: string } = $props();
  const screen = $derived(screenFor(label));

  onMount(() => {
    bubbleLayer();
    return focusRing();
  });
</script>

{#await screen then s}
  <s.component {...s.props} />
{/await}
