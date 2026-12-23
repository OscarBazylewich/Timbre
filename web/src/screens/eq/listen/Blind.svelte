<!-- The blind test's buttons, only those of its state: Blind test; or, while it runs, This one sounds best (the names
     hidden) or Try again (the names shown), and End test. -->
<script lang="ts">
  import { tick } from "svelte";
  import { Button, tell } from "../../../lib/ui";
  import type { Listen } from "./listen.svelte";

  let { listen }: { listen: Listen } = $props();
  const versions = $derived(listen.versions);
  const { order, revealed } = $derived(versions.seen);

  let el = $state<HTMLElement>();
  let begin = $state<HTMLButtonElement>();

  // (a button that goes with the focus gives it to the one in its place)
  $effect.pre(() => {
    void [order === null, revealed];
    if (!el?.contains(document.activeElement)) return;
    void tick().then(() => {
      if (!el?.contains(document.activeElement)) el?.querySelector("button")?.focus();
    });
  });

  async function start(begins: () => boolean): Promise<void> {
    if (begins()) return;
    // (Try again: the test ended, and Blind test is there again)
    await tick();
    const more = "Calculate an EQ, create a manual EQ, or add an EQ to compare.";
    tell(begin ?? null, `Blind test requires two different versions. ${more}`);
  }
</script>

<div class="blind" data-help="#snd-blind" bind:this={el}>
  {#if !order}
    <Button bind:el={begin} tooltip="Shuffles and hides names as A, B, C…" data-guide="listen-blind" onclick={() => void start(() => versions.beginBlind())}>
      Blind test
    </Button>
  {:else}
    {#if revealed}
      <Button data-guide="listen-blind-again" onclick={() => void start(() => versions.again())}>Try again</Button>
    {:else}
      <Button data-guide="listen-blind-best" onclick={() => versions.pick()}>This one sounds best</Button>
    {/if}
    <Button data-guide="listen-blind-stop" onclick={() => versions.endBlind()}>End test</Button>
  {/if}
</div>

<style>
  .blind {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
</style>
