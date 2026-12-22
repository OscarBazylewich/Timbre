<!-- A part of the page made by another unit (slots.ts). One that fails says so in its own place: the rest works on. -->
<script lang="ts">
  import { fault } from "../../../lib/api/faults";
  import type { Range } from "../../../lib/graph/scales";
  import { notOpened } from "../../main/shell.svelte";
  import { words, type MakeEq } from "./eq.svelte";
  import type { Part } from "./slots";

  interface Props {
    eq: MakeEq;
    part: Part | undefined;
    /** what it is called where it says that it couldn't open */
    title: string;
    range?: Range;
    plot?: HTMLDivElement;
  }
  let { eq, part, title, range = [0, 0], plot }: Props = $props();

  const code = $derived(part && "code" in part ? part.code : null);
  let failure = $state.raw<unknown>();
  const broken = (e: unknown) => {
    fault(`Couldn't open ${title}`, e);
    failure = e ?? new Error(title);
  };

  $effect(() => {
    if (part && "error" in part) broken(part.error);
  });
</script>

{#if failure !== undefined}
  <p class="muted failed" role="alert">{notOpened(title, words(failure), eq.shell.log)}</p>
{:else if code}
  {@const Part = code}
  <svelte:boundary onerror={broken}>
    <Part {eq} {range} {plot} />
    {#snippet failed()}{/snippet}
  </svelte:boundary>
{/if}

<style>
  .failed {
    white-space: pre-line;
    overflow-wrap: anywhere;
  }
</style>
