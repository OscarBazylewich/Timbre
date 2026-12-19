<!-- A window's last row (demo J's windows): its extra actions at the left, its message line, its main action at the
     right. No Close in it: the title bar's X closes the window (the owner's choice for the demos), and Esc. -->
<script lang="ts">
  import type { Snippet } from "svelte";
  import MessageLine from "./MessageLine.svelte";
  import type { DataAttributes } from "./attrs";

  let { extras, main, ...data }: { extras?: Snippet; main?: Snippet } & DataAttributes = $props();
  let line = $state<MessageLine>();

  export function say(words: string, ms?: number | null, undo?: () => void) {
    line?.say(words, ms, undo);
  }
</script>

<div class="win-foot" {...data}>
  {#if extras}<div class="extras">{@render extras()}</div>{/if}
  <div class="line"><MessageLine bind:this={line} /></div>
  {#if main}<div class="main">{@render main()}</div>{/if}
</div>

<style>
  .extras,
  .main {
    display: flex;
    align-items: center;
    gap: 8px;
    flex: none;
  }
  .extras {
    margin-right: 8px;
  }
  .line {
    flex: 1;
    min-width: 0;
  }
</style>
