<!-- A message box over the window: its title, its words and OK (Enter, Esc and ✕ close it too). -->
<script lang="ts">
  import Icon from "../../lib/ui/Icon.svelte";
  import { popupOpened } from "../../lib/ui/popups";

  let { title, words, onclose }: { title: string; words: string; onclose: () => void } = $props();
  let dialog = $state<HTMLDialogElement>();
  let ok = $state<HTMLButtonElement>();

  $effect(() => {
    const d = dialog;
    if (!d) return;
    if (!d.open) d.showModal();
    ok?.focus();
    const closed = popupOpened(d);
    return () => {
      closed();
      if (d.open) d.close();
    };
  });
</script>

<dialog
  bind:this={dialog}
  class="win dialog"
  aria-label={title}
  oncancel={(e) => {
    e.preventDefault();
    onclose();
  }}
>
  <div class="win-bar">
    <span class="win-title">{title}</span>
    <button type="button" class="win-x" aria-label="Close" data-guide="trace-box-close" onclick={onclose}><Icon name="close" /></button>
  </div>
  <div class="win-body"><p class="words">{words}</p></div>
  <div class="win-foot">
    <span class="grow"></span>
    <button bind:this={ok} type="button" class="btn accent" data-guide="trace-box-ok" onclick={onclose}>OK</button>
  </div>
</dialog>

<style>
  dialog {
    width: 420px;
    max-width: calc(100vw - 32px);
    max-height: calc(100vh - 32px);
    padding: 0;
  }
  dialog:not([open]) {
    display: none;
  }
  dialog::backdrop {
    background: rgb(0 0 0 / 0.3);
  }
  .words {
    overflow-wrap: anywhere;
    white-space: pre-line;
  }
</style>
