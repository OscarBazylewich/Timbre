<!-- A window of the app for the Guide's demos in the tests: a search box over rows that scroll, each with a button. -->
<script lang="ts">
  let { count, onuse }: { count: number; onuse?: () => void } = $props();
</script>

<div class="rows-window">
  <input class="textbox" aria-label="Search" data-guide="rows-search" />
  <div class="rows" data-guide="rows">
    {#each Array.from({ length: count }, (_, i) => i) as i (i)}
      <div class="one"><span>Target {i + 1}</span><button class="btn" data-guide={`rows-use:${i}`} onclick={onuse}>Use</button></div>
    {/each}
  </div>
</div>

<style>
  .rows-window {
    display: flex;
    flex-direction: column;
    gap: 12px;
    height: 100%;
    padding: 6px 18px 18px;
  }
  .rows {
    flex: 1;
    min-height: 100px;
    overflow-y: auto;
  }
  .one {
    display: flex;
    align-items: center;
    justify-content: space-between;
    height: 44px;
    padding-right: 8px;
  }
</style>
