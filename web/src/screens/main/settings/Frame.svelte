<!-- A dialog of Settings in demo J's look (lib\ui's Dialog has two buttons and closes itself on either; these have one
     to three, and stay open while Rust works or after an error). `main` is Enter's button. busy: nothing closes it. In
     a low window its middle scrolls, so its buttons stay in sight. Closed, it gives the focus back. -->
<script lang="ts">
  import { onMount, type Snippet } from "svelte";
  import { enterPresses, Icon, tip } from "../../../lib/ui";
  import { focusBack } from "../../../lib/ui/focus-back";
  import { popupOpened } from "../../../lib/ui/popups";
  import { frames } from "./frames.svelte";

  interface Props {
    title: string;
    /** the names of its parts for the Guide start with it */
    guide: string;
    width?: number;
    busy?: boolean;
    main?: () => HTMLElement | null | undefined;
    onclose: () => void;
    /** gives the focus to a neighbour: once it closed, when the control it was opened from is gone or off */
    beside?: () => void;
    describedby?: string;
    children: Snippet;
    foot?: Snippet;
  }
  let { title, guide, width = 420, busy = false, main, onclose, beside, describedby, children, foot }: Props = $props();
  let dlg = $state<HTMLDialogElement>();
  let gone = false;

  onMount(() => {
    const d = dlg!;
    const back = focusBack(d, () => beside?.());
    d.showModal();
    const closed = popupOpened(d);
    frames.open++;
    (main?.() ?? d).focus();
    return () => {
      gone = true;
      closed();
      frames.open--;
      if (d.open) d.close();
      back();
    };
  });

  const shut = () => {
    if (!busy) onclose();
  };
</script>

<dialog
  bind:this={dlg}
  class="win dialog"
  tabindex="-1"
  style:width={`${width}px`}
  aria-label={title}
  aria-describedby={describedby}
  aria-busy={busy || undefined}
  oncancel={(e) => {
    e.preventDefault();
    shut();
  }}
  onclose={() => {
    // (the engine closes a dialog itself at a second Esc in a row, whatever its cancel event was told)
    if (gone) return;
    dlg?.showModal();
    shut();
  }}
  use:enterPresses={{ button: () => main?.(), boxes: true }}
>
  <div class="win-bar">
    <span class="win-title">{title}</span>
    <button
      type="button"
      class="win-x"
      aria-label="Close"
      data-guide={`${guide}-close`}
      disabled={busy}
      use:tip={"Close"}
      onclick={shut}><Icon name="close" /></button
    >
  </div>
  <div class="win-body">{@render children()}</div>
  {#if foot}
    <div class="win-foot">
      <span class="grow"></span>
      {@render foot()}
    </div>
  {/if}
</dialog>

<style>
  dialog {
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
  .win-body {
    overflow-y: auto;
  }
  .win-foot {
    flex-wrap: wrap;
  }
  .win-x:disabled {
    color: var(--disabled);
    background: none;
  }
</style>
