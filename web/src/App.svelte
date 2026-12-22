<!-- The page of every window: the screen its label picks (router.ts), the window's bubbles, the focus ring's rules
     (which window the keys are in use in), its faults told to the app's log, and F1's rule (Help at the setting under
     the pointer or with the focus). -->
<script lang="ts">
  import { onMount } from "svelte";
  import { focusRing } from "./lib/api/focus-ring";
  import { watchFaults } from "./lib/api/faults";
  import { f1Keys } from "./lib/help/f1";
  import { bubbleLayer } from "./lib/ui/bubbles.svelte";
  import { screenFor } from "./router";

  let { label }: { label: string } = $props();
  const screen = $derived(screenFor(label));

  onMount(() => {
    const faults = watchFaults();
    bubbleLayer();
    const ring = focusRing();
    // (before the screen's own: the screen comes after the router's promise, and a second f1Keys does nothing)
    const f1 = f1Keys(label);
    return () => {
      f1();
      ring();
      faults();
    };
  });
</script>

{#await screen then s}
  <s.component {...s.props} />
{/await}
