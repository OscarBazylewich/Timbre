<!-- Manual's own rows: Start from, and Pasted filters' two boxes. -->
<script lang="ts">
  import { tick } from "svelte";
  import { Field, InfoMark, LongSelect } from "../../../lib/ui";
  import type { Method } from "./way.svelte";
  import { PASTE_HINT, sourceNote } from "./sources";

  let { method, start }: { method: Method; start: () => HTMLElement | undefined } = $props();
  let text = $state<HTMLTextAreaElement>();
  const { source } = $derived(method.seen);

  /** The focus to the pasted text, which is empty or has to be put right. */
  export function focusText(): void {
    void tick().then(() => text?.focus());
  }
</script>

<div class="field">
  <span class="label"
    >Start from<InfoMark words={sourceNote(source)} name="Start from" data-guide="hand-source-about" /></span
  >
  <LongSelect
    choices={method.sources}
    value={source}
    name="Start from"
    onchoose={(key) => method.choose(key, start())}
    data-guide="hand-source"
    data-help="#by-hand"
  />
</div>
{#if source === "paste"}
  <div class="field">
    <span class="label">Name</span>
    <Field bind:value={method.name} name="Name" class="whole" data-guide="hand-paste-name" data-help="#hand-paste" />
  </div>
  <div class="field">
    <span class="label">Filters<InfoMark words={PASTE_HINT} name="Filters" data-guide="hand-paste-about" /></span>
    <textarea
      bind:this={text}
      bind:value={method.text}
      class="textbox"
      placeholder="e.g., Filter 1: ON PK Fc 100 Hz Gain 3 dB Q 1"
      aria-label="Filters"
      spellcheck="false"
      data-guide="hand-paste"
      data-help="#hand-paste"
    ></textarea>
  </div>
{/if}

<style>
  .field :global(.whole) {
    width: 100%;
  }
  textarea {
    display: block;
    width: 100%;
    height: 110px;
    padding: 6px 10px;
    overflow: auto;
    line-height: 20px;
    white-space: pre-wrap;
    resize: none;
  }
</style>
