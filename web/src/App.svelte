<!-- The page of every window: the screen its label picks (router.ts), and the window's bubbles. -->
<script lang="ts">
  import { onMount } from "svelte";
  import { bubbleLayer } from "./lib/ui/bubbles.svelte";
  import { screenFor } from "./router";

  let { label }: { label: string } = $props();
  const screen = $derived(screenFor(label));

  onMount(() => bubbleLayer());
</script>

{#await screen then s}
  <s.component {...s.props} />
{/await}
