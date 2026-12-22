<!-- The picture's name and size, Remove image beside them, then Open image… and Guide at the right. -->
<script lang="ts">
  import Button from "../../lib/ui/Button.svelte";
  import { tip } from "../../lib/ui/tooltip";
  import type { Tracer } from "./tracer.svelte";

  let { tracer, onguide }: { tracer: Tracer; onguide: () => void } = $props();
  const s = $derived(tracer.state);

  // (a long name is cut in its middle: its last characters always show, the ones before them as the room allows)
  const TAIL = 10;
  const letters = $derived([...(s?.name ?? "")]);
  const head = $derived(letters.slice(0, -TAIL).join(""));
  const tail = $derived(letters.slice(-TAIL).join(""));

  let open = $state<HTMLButtonElement>();
  let remove = $state<HTMLButtonElement>();
  $effect(() => {
    tracer.openTop = open ?? null;
    tracer.removeButton = remove ?? null;
    return () => {
      tracer.openTop = tracer.removeButton = null;
    };
  });

  // Only your own move of the focus counts (Tracer.went): the page's own, and one of a program that reads the screen,
  // come with no press and no Tab before them.
  let yours = false;
  function press() {
    yours = true;
    setTimeout(() => (yours = false));
  }
  const went = (e: FocusEvent) => {
    if (yours) tracer.went(e.currentTarget as HTMLElement);
  };
</script>

<svelte:window onpointerdowncapture={press} onkeydowncapture={(e) => e.key === "Tab" && press()} />

<header class="top">
  {#if s}
    <h1 class="name" class:none={!s.picture} aria-label={s.name} use:tip={s.picture ? s.name : ""}>
      <span class="head">{head}</span><span class="tail">{tail}</span>
    </h1>
    {#if s.picture}
      <span class="muted size">{s.width}×{s.height}</span>
      <Button
        icon="close"
        tooltip="Remove image"
        bind:el={remove}
        data-guide="trace-remove"
        onfocus={went}
        onclick={() => tracer.remove()}
      />
      <span class="grow"></span>
      <Button icon="open" bind:el={open} data-guide="trace-open" onfocus={went} onclick={() => tracer.choose()}
        >Open image…</Button
      >
    {:else}
      <span class="grow"></span>
    {/if}
    <Button
      icon="guide"
      tooltip="Uses a sample graph if none is open"
      disabled={tracer.busy}
      data-guide="trace-guide"
      onclick={onguide}>Guide</Button
    >
  {/if}
</header>

<style>
  .top {
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: var(--ctl-h);
  }
  .top > :global(.btn) {
    flex: none;
  }
  .grow {
    flex: 1 0 12px;
  }
  .name {
    display: flex;
    flex: 0 1 auto;
    min-width: 0;
    font-size: 15px;
    font-weight: 600;
    white-space: pre;
  }
  .name.none {
    color: var(--ink2);
  }
  .head {
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .tail {
    flex: none;
  }
  .size {
    flex: none;
    font-variant-numeric: tabular-nums;
  }
</style>
