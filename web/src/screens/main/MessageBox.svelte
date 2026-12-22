<!-- A box that says one thing and has only OK (Enter, Esc and ✕ too), in the look of lib\ui's Dialog. Its words are
     shown as they are, with their line breaks. Closed, it gives the focus back (`beside`: to a neighbour, when the control
     it came from is gone or off). -->
<script lang="ts">
  import { enterPresses, Icon, tip } from "../../lib/ui";
  import { focusBack } from "../../lib/ui/focus-back";
  import { popupOpened } from "../../lib/ui/popups";

  interface Props {
    title: string;
    words: string;
    onok: () => void;
    beside?: () => void;
  }
  let { title, words, onok, beside }: Props = $props();
  let dlg = $state<HTMLDialogElement>();
  let ok = $state<HTMLButtonElement>();

  $effect(() => {
    const d = dlg;
    if (!d) return;
    const back = focusBack(d, () => beside?.());
    d.showModal();
    const closed = popupOpened(d);
    ok?.focus();
    return () => {
      closed();
      if (d.open) d.close();
      back();
    };
  });
</script>

<dialog
  bind:this={dlg}
  class="win dialog"
  aria-label={title}
  aria-describedby="box-words"
  oncancel={(e) => {
    e.preventDefault();
    onok();
  }}
  use:enterPresses={{ button: () => ok, boxes: true }}
>
  <div class="win-bar">
    <span class="win-title">{title}</span>
    <button type="button" class="win-x" aria-label="Close" data-guide="box-close" use:tip={"Close"} onclick={onok}
      ><Icon name="close" /></button
    >
  </div>
  <div class="win-body"><p class="words" id="box-words">{words}</p></div>
  <div class="win-foot">
    <span class="grow"></span>
    <button bind:this={ok} type="button" class="btn accent" data-guide="box-ok" onclick={onok}>OK</button>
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
    white-space: pre-line;
    overflow-wrap: anywhere;
  }
</style>
