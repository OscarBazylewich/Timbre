<!-- The box of a Talk (talk.svelte.ts). -->
<script lang="ts">
  import { newId } from "../../../lib/ui/dom";
  import Frame from "./Frame.svelte";
  import type { Talk } from "./talk.svelte";

  let { talk }: { talk: Talk } = $props();
  const id = newId("talk");
  let row = $state<HTMLElement>();
  const main = () => row?.querySelector<HTMLElement>(".accent");

  // (its next words: the focus on their main button, as a new box has it)
  let first = true;
  $effect(() => {
    void talk.said;
    if (first) first = false;
    else main()?.focus();
  });
</script>

{#if talk.said}
  {@const said = talk.said}
  <Frame
    title={said.title}
    guide="talk"
    width={said.width}
    busy={talk.busy}
    {main}
    onclose={() => talk.answer(said.cancel)}
    describedby={id}
  >
    <div {id} class="words">
      {#if said.lead}<p class="strong">{said.lead}</p>{/if}
      {#if said.words}<p class={{ ink2: !!said.lead }}>{said.words}</p>{/if}
    </div>
    {#snippet foot()}
      <div class="buttons" bind:this={row}>
        {#each said.buttons as b, i (b.value)}
          <button
            type="button"
            class={["btn", i === said.buttons.length - 1 && "accent"]}
            data-guide={`talk-${b.value}`}
            disabled={talk.busy}
            onclick={() => talk.answer(b.value)}>{b.text}</button
          >
        {/each}
      </div>
    {/snippet}
  </Frame>
{/if}

<style>
  .words {
    display: grid;
    gap: 12px;
    white-space: pre-line;
    overflow-wrap: anywhere;
  }
  .buttons {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: 8px;
  }
</style>
