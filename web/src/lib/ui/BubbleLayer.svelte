<!-- The window's bubbles, one of each kind, and the polite live region a screen reader hears them from. -->
<script lang="ts">
  import Bubble from "./Bubble.svelte";
  import { announced, bubbles } from "./bubbles.svelte";
</script>

<Bubble data={bubbles.tell} />
<Bubble data={bubbles.info} />
<Bubble data={bubbles.say} />
<div class="announce" role="status" aria-live="polite">{announced.words}</div>

<style>
  .announce {
    position: fixed;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }
</style>
