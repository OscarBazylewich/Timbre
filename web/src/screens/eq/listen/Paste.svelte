<!-- Paste filters (demo J's small dialog): a name for the EQ, and its filters as text. -->
<script lang="ts">
  import { onMount, tick } from "svelte";
  import { Button, Field } from "../../../lib/ui";
  import Frame from "../../main/settings/Frame.svelte";
  import { PASTE_HINT } from "./pins";

  interface Props {
    onadd: (name: string, text: string) => void;
    onclose: () => void;
  }
  let { onadd, onclose }: Props = $props();

  let name = $state("");
  let text = $state("");
  let nameBox = $state<HTMLInputElement>();
  let add = $state<HTMLButtonElement>();
  // (after the dialog has opened, which gives the focus to its main button)
  onMount(() => void tick().then(() => nameBox?.focus()));

  function done(): void {
    onclose();
    onadd(name, text);
  }
</script>

<Frame title="Paste filters" guide="listen-paste" width={440} main={() => add} {onclose}>
  <div class="paste">
    <label>
      <span>Name</span>
      <Field bind:el={nameBox} bind:value={name} name="Name" placeholder="e.g., Crinacle's EQ" class="whole" data-guide="listen-paste-name" />
    </label>
    <label>
      <span class="muted">{PASTE_HINT}</span>
      <textarea bind:value={text} class="textbox" aria-label="Filters" spellcheck="false" data-guide="listen-paste-filters"
      ></textarea>
    </label>
  </div>
  {#snippet foot()}
    <Button data-guide="listen-paste-cancel" onclick={onclose}>Cancel</Button>
    <Button bind:el={add} kind="accent" data-guide="listen-paste-add" onclick={done}>Add</Button>
  {/snippet}
</Frame>

<style>
  .paste,
  label {
    display: grid;
    gap: 14px;
  }
  label {
    gap: 6px;
  }
  .paste :global(.whole) {
    width: 100%;
  }
  textarea {
    display: block;
    width: 100%;
    height: 140px;
    padding: 6px 10px;
    overflow: auto;
    line-height: 20px;
    white-space: pre-wrap;
    resize: none;
  }
</style>
